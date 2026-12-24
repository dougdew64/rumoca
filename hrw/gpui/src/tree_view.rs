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

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use gpui::{
    ClipboardItem, Context, EventEmitter, FocusHandle, KeyBinding, ListHorizontalSizingBehavior,
    MouseButton, MouseDownEvent, Pixels, Point, Render, Rgba, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, actions, div, point, prelude::*, px, rgb, uniform_list,
};
use hrw::bridge::Seg;
use hrw::colors::{self, rgb24};
use hrw::compiled::Compiled;
use hrw::field_help::FieldHelp;
use hrw::tree_facts::{ClassIr, Row, RowDetails, RowKind, TreeOptions, row_details, visible_rows};
use hrw::worker::{DefInfo, StageKind};
use serde_json::Value;

use crate::theme;
use crate::widgets::{menu_box, menu_item, tip};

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
    /// Make this node the subject of the next question.
    PointAt(Vec<Seg>),
    /// The same, for the debugger: where does Rumoca set it?
    Debug(Vec<Seg>),
    /// Follow this variable through every stage, or stop following it.
    Follow(String),
    /// Open this class, by its qualified name.
    GoTo(String),
}

impl EventEmitter<TreeEvent> for TreeView {}

/// A right-clicked row, and where the menu belongs.
struct RowMenu {
    at: Point<Pixels>,
    path: Vec<Seg>,
    details: RowDetails,
}

/// What a tree is of.
#[derive(Clone)]
pub enum Of {
    /// A stage's result.
    Stage(Arc<Compiled>, StageKind),
    /// A class gone to from another tree.
    Class(Arc<ClassIr>),
    /// **Parse's compile unit** (2026-12-24): every file's tree, from the page's
    /// `parse_unit` (`hrw::parse_view::unit_tree`), keyed by file.
    Unit(Arc<Value>),
}

/// No definitions: a compile unit's trees are Parse's, which resolves nothing.
static NO_DEFINITIONS: BTreeMap<u64, DefInfo> = BTreeMap::new();

impl Of {
    fn label(&self) -> &str {
        match self {
            Self::Stage(_, stage) => stage.name(),
            Self::Class(class) => &class.name,
            Self::Unit(_) => hrw::stage_view::UNIT_LABEL,
        }
    }

    fn value(&self) -> Option<&Value> {
        match self {
            Self::Stage(compiled, stage) => compiled.stages.get(*stage).value.as_ref(),
            Self::Class(class) => Some(&class.value),
            Self::Unit(page) => page.get("parse_unit"),
        }
    }

    /// What the stage before made of it, to show what changed.
    fn previous(&self) -> Option<&Value> {
        match self {
            Self::Stage(compiled, stage) => compiled.previous_value(*stage),
            Self::Class(_) | Self::Unit(_) => None,
        }
    }

    fn definitions(&self) -> &BTreeMap<u64, DefInfo> {
        match self {
            Self::Stage(compiled, stage) => compiled.trees.def_index(*stage),
            Self::Class(class) => &class.definitions,
            Self::Unit(_) => &NO_DEFINITIONS,
        }
    }

    fn options<'a>(&'a self, followed: &'a [String]) -> TreeOptions<'a> {
        match self {
            Self::Stage(compiled, stage) => compiled.tree_options(*stage, followed),
            Self::Class(_) | Self::Unit(_) => TreeOptions::default(),
        }
    }

    /// Rumoca's own words for a field. A class's IR is the Resolve stage's.
    fn help(&self) -> &'static HashMap<String, String> {
        FIELD_HELP.for_stage(match self {
            Self::Stage(_, stage) => *stage,
            Self::Class(_) => StageKind::Resolve,
            Self::Unit(_) => StageKind::Parse,
        })
    }
}

pub struct TreeView {
    of: Of,
    /// The branches that are open, by address. A branch inside a closed one stays in this
    /// set, so reopening the outer one finds it as it was.
    open: HashSet<Vec<Seg>>,
    /// The rows on display, rebuilt when `open` changes rather than each time it is drawn.
    rows: Vec<Row>,
    widest: usize,
    selected: Option<Vec<Seg>>,
    /// The followed variables; rows that mention any of them are marked.
    followed: Vec<String>,
    /// The row the arrows of *Find variable* went to.
    found: Option<Vec<Seg>>,
    menu: Option<RowMenu>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl TreeView {
    pub fn new(of: Of, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            of,
            // The root is open: a closed one shows a single useless line.
            open: HashSet::from([Vec::new()]),
            rows: Vec::new(),
            widest: 0,
            selected: None,
            followed: Vec::new(),
            found: None,
            menu: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
        };
        this.list_rows();
        this
    }

    /// Show a new compile of the same model, with the same branches open.
    pub fn show(&mut self, compiled: Arc<Compiled>, cx: &mut Context<Self>) {
        if let Of::Stage(shown, _) = &mut self.of {
            *shown = compiled;
        }
        self.menu = None;
        self.list_rows();
        cx.notify();
    }

    fn list_rows(&mut self) {
        let Some(value) = self.of.value() else {
            self.rows.clear();
            return;
        };
        self.rows = visible_rows(
            self.of.label(),
            value,
            self.of.previous(),
            self.of.definitions(),
            &self.of.options(&self.followed),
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

    /// Mark the rows that mention a variable, or none.
    pub fn follow(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        self.followed = names;
        self.found = None;
        self.list_rows();
        cx.notify();
    }

    /// Open the branches around a node, and bring it to the middle of the view.
    pub fn reveal(&mut self, path: &[Seg], cx: &mut Context<Self>) {
        for depth in 0..path.len() {
            self.open.insert(path[..depth].to_vec());
        }
        self.list_rows();
        if let Some(i) = self.rows.iter().position(|row| row.path == path) {
            self.scroll.scroll_to_item(i, ScrollStrategy::Center);
        }
        self.found = Some(path.to_vec());
        cx.notify();
    }

    /// The row [`reveal`](Self::reveal) last went to.
    pub fn found_row(&self) -> Option<usize> {
        let found = self.found.as_ref()?;
        self.rows.iter().position(|row| row.path == *found)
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
            self.of.value()?,
            self.of.definitions(),
            self.of.help(),
            &self.of.options(&self.followed),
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
        cx.emit(TreeEvent::PointAt(row.path.clone()));
        self.selected = Some(row.path);
        cx.notify();
    }

    fn right_click(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(i).cloned() else {
            return;
        };
        self.menu = self.details(&row).map(|details| RowMenu {
            at,
            path: row.path.clone(),
            details,
        });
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

    /// One row. **`impl IntoElement + use<>`**, a return type seen all through the window,
    /// says "some type that can be drawn, whose exact name the caller need not know" (as
    /// a C++ function returning `auto`). `use<>` adds that it borrows nothing from `self`
    /// or `cx`, so the caller may keep it after both are used for something else.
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
            .pl(theme::size(8.0 + INDENT * row.path.len() as f32))
            .pr_3()
            .whitespace_nowrap()
            .cursor_pointer()
            // Three helpers for a choice in the middle of a chain of calls. `.map(|d| …)`
            // hands the element to a closure and goes on with what it returns, so an
            // `if` can pick the style. `.when(flag, |d| …)` applies the closure only when
            // `flag` is true, and `.when_some(option, |d, value| …)` only when the option
            // holds a value, which it is given.
            .map(|d| {
                if self.found.as_ref() == Some(&row.path) {
                    d.bg(theme::jump_fill())
                } else if selected {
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
                    .w(theme::size(INDENT))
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
                    .when(row.tracked, |d| d.text_color(theme::followed()))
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
        let copy = menu_item("copy", "Copy text", None, true).on_click(cx.listener(
            move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.menu = None;
                cx.notify();
            },
        ));
        // An entry that asks the window for something and closes the menu.
        let ask = |id, label: SharedString, event: TreeEvent, cx: &mut Context<Self>| {
            menu_item(id, label, None, true).on_click(cx.listener(move |this, _, _, cx| {
                this.menu = None;
                cx.emit(event.clone());
                cx.notify();
            }))
        };
        let go_to = details.class.as_ref().map(|class| {
            let label = format!("Go to {class}").into();
            ask("go-to", label, TreeEvent::GoTo(class.clone()), cx)
                .tooltip(tip("Open this class\u{2019}s own IR"))
        });
        let follow = details.follow.as_ref().map(|name| {
            let bare = hrw::identifier_index::strip_der(name);
            let verb = if self.followed.iter().any(|f| f == bare) {
                "Stop following"
            } else {
                "Follow"
            };
            let label = format!("{verb} {name}").into();
            ask("follow", label, TreeEvent::Follow(name.clone()), cx).tooltip(tip(
                "Follow this variable through every stage: mark it wherever it appears, and \
                 count where it does not.",
            ))
        });
        let point_at = ask(
            "point-at",
            "Point at this node".into(),
            TreeEvent::PointAt(menu.path.clone()),
            cx,
        )
        .tooltip(tip(
            "Make this node the subject of your next question, then ask in the chat.",
        ));
        let debug = ask(
            "debug",
            "Show this being set (debugger)".into(),
            TreeEvent::Debug(menu.path.clone()),
            cx,
        )
        .tooltip(tip(
            "Point at this field so Claude can arm a breakpoint where Rumoca sets it.",
        ));
        let entries = menu_box("row-menu")
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .child(point_at)
            .children(follow)
            .children(show)
            .child(debug)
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
            .text_size(theme::size(14.0))
            // **`uniform_list`** draws only the rows on screen, so a tree of 50,000 rows
            // scrolls like one of 50. That is why each row must have the same height: it
            // measures the first, and works out where every other one is from that. It is
            // told how many rows there are, and asks for just the ones it shows, by
            // calling the closure with a range of row numbers. `cx.processor` turns that
            // closure into one that is given `this`, the tree, to read while making them.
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
