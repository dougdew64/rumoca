//! A stage's result as a tree you open and close.
//!
//! **An entity.** [`TreeView`] is a struct that GPUI owns. Elsewhere you hold an
//! `Entity<TreeView>`, which is a handle to it, much like a `shared_ptr`. To read or change
//! what is inside, you ask through the handle: `tree.read(cx)`, `tree.update(cx, |tree,
//! cx| …)`. Anything that implements [`Render`] can be placed in a window as an element, so
//! the window says `.child(self.tree.clone())` and the tree draws itself.
//!
//! **Events.** The tree does not know the window it is in. When the reader asks for
//! something the window must do, the tree calls `cx.emit(…)`, and the window, which
//! called `cx.subscribe(…)`, hears it.
//!
//! **The rows are HRW's.** `hrw::tree_facts` decides which rows there are, what each
//! says and what can be done with it. This file only draws them.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use gpui::{
    ClipboardItem, Context, EventEmitter, FocusHandle, KeyBinding, ListHorizontalSizingBehavior,
    MouseButton, MouseDownEvent, Pixels, Point, Render, Rgba, ScrollStrategy,
    UniformListScrollHandle, Window, actions, div, point, prelude::*, px, rgb, uniform_list,
};
use hrw::bridge::Seg;
use hrw::colors::{self, rgb24};
use hrw::compiled::Compiled;
use hrw::field_help::FieldHelp;
use hrw::tree_facts::{Row, RowDetails, RowKind, row_details, visible_rows};
use hrw::worker::StageKind;

use crate::theme;
use crate::widgets::{menu_box, menu_item, not_yet_item, tip};

/// How far each level is set in.
const INDENT: f32 = 18.0;

/// Rumoca's own documentation of its fields, read once.
static FIELD_HELP: LazyLock<FieldHelp> = LazyLock::new(FieldHelp::load);

// Keys that work while the tree has the focus (after a click in it).
actions!(tree, [Up, Down, Open, Close]);

/// The tree's keys. They apply only where `key_context("Tree")` is, so the arrows keep
/// their meaning elsewhere.
pub fn keys() -> [KeyBinding; 4] {
    [
        KeyBinding::new("up", Up, Some("Tree")),
        KeyBinding::new("down", Down, Some("Tree")),
        KeyBinding::new("right", Open, Some("Tree")),
        KeyBinding::new("left", Close, Some("Tree")),
    ]
}

/// What the tree asks of the window it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    /// Show this line of the model's source, counted from 1.
    ShowSource(u32),
}

impl EventEmitter<TreeEvent> for TreeView {}

/// A right-clicked row, and where the menu belongs.
struct RowMenu {
    at: Point<Pixels>,
    details: RowDetails,
}

pub struct TreeView {
    compiled: Arc<Compiled>,
    stage: StageKind,
    /// The branches that are open, by address. A branch inside a closed one stays in this
    /// set, so reopening the outer one finds it as it was.
    open: HashSet<Vec<Seg>>,
    /// The rows on display, rebuilt when `open` changes rather than each time it is drawn.
    rows: Vec<Row>,
    widest: usize,
    selected: Option<Vec<Seg>>,
    menu: Option<RowMenu>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl TreeView {
    pub fn new(compiled: Arc<Compiled>, stage: StageKind, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            compiled,
            stage,
            // The root is open: a closed one shows a single useless line.
            open: HashSet::from([Vec::new()]),
            rows: Vec::new(),
            widest: 0,
            selected: None,
            menu: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
        };
        this.list_rows();
        this
    }

    /// Show a new compile of the same model, with the same branches open.
    pub fn show(&mut self, compiled: Arc<Compiled>, cx: &mut Context<Self>) {
        self.compiled = compiled;
        self.menu = None;
        self.list_rows();
        cx.notify();
    }

    fn list_rows(&mut self) {
        let Some(value) = &self.compiled.stages.get(self.stage).value else {
            self.rows.clear();
            return;
        };
        self.rows = visible_rows(
            self.stage.name(),
            value,
            self.compiled.previous_value(self.stage),
            self.compiled.trees.def_index(self.stage),
            &self.compiled.tree_options(self.stage, None),
            &self.open,
        );
        let width = |row: &Row| {
            let label = row.annotation.as_ref().map_or(0, |a| a.chars().count() + 4);
            2 * row.path.len() + row.key.chars().count() + row.text.chars().count() + label
        };
        self.widest = (0..self.rows.len())
            .max_by_key(|i| width(&self.rows[*i]))
            .unwrap_or(0);
    }

    /// Open every branch.
    pub fn open_all(&mut self, cx: &mut Context<Self>) {
        // Opening a branch reveals the ones inside it, so repeat until none is new.
        loop {
            let before = self.open.len();
            let branches = |row: &&Row| matches!(row.kind, RowKind::Branch { .. });
            let paths = self
                .rows
                .iter()
                .filter(branches)
                .map(|row| row.path.clone());
            self.open.extend(paths.collect::<Vec<_>>());
            self.list_rows();
            if self.open.len() == before {
                break;
            }
        }
        cx.notify();
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    fn details(&self, row: &Row) -> Option<RowDetails> {
        row_details(
            row,
            self.compiled.stages.get(self.stage).value.as_ref()?,
            self.compiled.trees.def_index(self.stage),
            FIELD_HELP.for_stage(self.stage),
            &self.compiled.tree_options(self.stage, None),
        )
    }

    /// Open a closed branch, or close an open one.
    fn toggle(&mut self, path: &[Seg]) {
        if !self.open.remove(path) {
            self.open.insert(path.to_vec());
        }
        self.list_rows();
    }

    fn click(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(i).cloned() else {
            return;
        };
        window.focus(&self.focus, cx);
        if matches!(row.kind, RowKind::Branch { .. }) {
            self.toggle(&row.path);
        }
        self.selected = Some(row.path);
        cx.notify();
    }

    fn right_click(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(i).cloned() else {
            return;
        };
        self.menu = self.details(&row).map(|details| RowMenu { at, details });
        self.selected = Some(row.path);
        cx.notify();
    }

    // ---- Keys ----

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.path == *selected)
    }

    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(i) {
            self.selected = Some(row.path.clone());
            self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.selected_index() {
            self.select(i.saturating_sub(1), cx);
        }
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        let next = self.selected_index().map_or(0, |i| i + 1);
        self.select(next, cx);
    }

    /// Right arrow: open the row, or step into it when it is open already.
    fn open_selected(&mut self, _: &Open, _: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.selected_index() else {
            return;
        };
        match self.rows[i].kind {
            RowKind::Branch { open: false } => {
                let path = self.rows[i].path.clone();
                self.toggle(&path);
                cx.notify();
            }
            RowKind::Branch { open: true } => self.select(i + 1, cx),
            _ => {}
        }
    }

    /// Left arrow: close the row, or step out to the one it is in.
    fn close_selected(&mut self, _: &Close, _: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.selected_index() else {
            return;
        };
        let path = self.rows[i].path.clone();
        if self.rows[i].kind == (RowKind::Branch { open: true }) {
            self.toggle(&path);
            cx.notify();
        } else if let Some((_, parent)) = path.split_last()
            && let Some(i) = self.rows.iter().position(|row| row.path == parent)
        {
            self.select(i, cx);
        }
    }

    // ---- Drawing ----

    fn row(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let row = &self.rows[i];
        let selected = self.selected.as_ref() == Some(&row.path);
        let documentation = self
            .details(row)
            .map(|details| details.documentation)
            .filter(|text| !text.is_empty());
        let arrow = match row.kind {
            RowKind::Branch { open: true } => "\u{25be}",
            RowKind::Branch { open: false } => "\u{25b8}",
            _ => "",
        };
        let is_branch = !arrow.is_empty();
        div()
            .id(i)
            .debug_selector(move || format!("tree-row:{i}"))
            .flex()
            .items_center()
            .min_w_full()
            .pl(px(8.0 + INDENT * row.path.len() as f32))
            .pr_3()
            .whitespace_nowrap()
            .cursor_pointer()
            .map(|d| {
                if selected {
                    d.bg(rgb(theme::SELECTED))
                } else if row.tracked {
                    d.bg(theme::tracked_fill())
                } else {
                    d.hover(|d| d.bg(rgb(theme::RAISED)))
                }
            })
            .when_some(documentation, |d, text| d.tooltip(tip(text)))
            .on_click(cx.listener(move |this, _, window, cx| this.click(i, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.right_click(i, event.position, cx);
                }),
            )
            .child(
                div()
                    .w(px(INDENT))
                    .flex_none()
                    .text_color(rgb(theme::WEAK))
                    .child(arrow),
            )
            .child(div().flex_none().pr_2().child(if is_branch {
                row.key.clone()
            } else {
                format!("{}:", row.key)
            }))
            .child(
                div()
                    .flex_none()
                    .text_color(value_colour(row))
                    .when(row.followable, |d| d.underline())
                    .child(row.text.clone()),
            )
            .children(row.annotation.clone().map(|label| {
                div()
                    .flex_none()
                    .pl_2()
                    .text_color(rgb(theme::WEAK))
                    .child(format!("\u{2192} {label}"))
            }))
    }

    fn menu(&self, menu: &RowMenu, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let details = &menu.details;
        let text = details.text.clone();
        let show = details.line.map(|line| {
            let label = match &details.follow {
                Some(name) => format!("Show {name} in the Modelica source"),
                None => "Show in the Modelica source".to_owned(),
            };
            menu_item("show-source", label, None, true)
                .tooltip(tip(format!("Line {line}")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    cx.emit(TreeEvent::ShowSource(line));
                    cx.notify();
                }))
        });
        let follow = details
            .follow
            .as_ref()
            .map(|name| not_yet_item("follow", format!("Follow {name}")));
        let go_to = details
            .class
            .as_ref()
            .map(|class| not_yet_item("go-to", format!("Go to {class}")));
        let copy = menu_item("copy", "Copy text", None, true).on_click(cx.listener(
            move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.menu = None;
                cx.notify();
            },
        ));
        let entries = menu_box("row-menu")
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .child(not_yet_item("point-at", "Point at this node"))
            .children(follow)
            .children(show)
            .child(not_yet_item("debug", "Show this being set (debugger)"))
            .children(go_to)
            .child(copy);
        gpui::deferred(
            gpui::anchored()
                .position(menu.at + point(px(2.0), px(2.0)))
                .snap_to_window()
                .child(entries),
        )
    }
}

/// A value's colour: what it is, unless the stage changed it.
fn value_colour(row: &Row) -> Rgba {
    rgb(match row.kind {
        _ if row.changed => rgb24(colors::OK_GREEN),
        RowKind::Branch { .. } | RowKind::Null => theme::WEAK,
        RowKind::Plain => theme::TEXT,
        RowKind::Text => theme::QUOTED,
    })
}

impl Render for TreeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.as_ref().map(|menu| self.menu(menu, cx));
        div()
            .debug_selector(|| "tree".into())
            .size_full()
            .track_focus(&self.focus)
            .key_context("Tree")
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::open_selected))
            .on_action(cx.listener(Self::close_selected))
            .font_family(theme::MONO)
            .text_size(px(14.0))
            // Draws only the rows on screen, so a tree of 50,000 rows scrolls like one
            // of 50. That is why each row must have the same height.
            .child(
                uniform_list(
                    "rows",
                    self.rows.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range.map(|i| this.row(i, cx)).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .with_width_from_item(Some(self.widest))
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .size_full(),
            )
            .children(menu)
    }
}
