//! **Find variable**: choose one variable, and every stage says how often it mentions it;
//! the arrows visit each mention in pipeline order, the source first. Where the mentions
//! are is `hrw::finding`'s answer, the same one the report gives.
//!
//! This is navigation. Nothing here reaches Claude, and a question about a variable is
//! asked by pointing at it.

use super::*;
use hrw::finding::{Declaration, FindHit, FindState, listed_names};

/// The most names the list shows at once; typing narrows it.
const LISTED: usize = 200;

/// The finder: HRW's state, and this window's field.
pub(super) struct Finder {
    pub(super) field: Entity<TextField>,
    pub(super) state: FindState,
}

impl Finder {
    pub(super) fn new(cx: &mut Context<HrwWindow>) -> Self {
        let field = cx.new(|cx| TextField::new("find", "variable name", cx));
        cx.subscribe(&field, |this, field, event: &FieldEvent, cx| {
            let typed = field.read(cx).text().to_owned();
            match event {
                FieldEvent::Submitted => {
                    this.find.state.list_open = false;
                    this.find_typed(typed.trim(), cx);
                }
                FieldEvent::Changed => {
                    // `write_field` sets `draft` before the field, so a difference here
                    // means that someone typed, and typing opens the list again.
                    if this.find.state.draft != typed {
                        this.find.state.draft = typed;
                        this.find.state.list_open = true;
                    }
                    cx.notify();
                }
            }
        })
        .detach();
        Self {
            field,
            state: FindState::default(),
        }
    }
}

impl HrwWindow {
    /// The variable being followed, if any; when several are, the first.
    pub fn followed(&self) -> Option<&str> {
        self.find.state.name.as_deref()
    }

    /// Every variable being followed: one, or each instance of a declaration followed from
    /// the source.
    pub fn followed_names(&self) -> Vec<String> {
        self.find.state.followed_names()
    }

    /// A stage's count of mentions of what is followed, as its tab shows it, for tests.
    pub fn find_count(&self, kind: StageKind) -> Option<Option<usize>> {
        self.find.state.count_for(kind)
    }

    /// What the Find box says, for tests.
    pub fn find_field_text(&self, cx: &App) -> String {
        self.find.field.read(cx).text().to_owned()
    }

    /// The finder's line: how many were found, or which one this is.
    pub fn find_status(&self) -> String {
        self.find.state.status()
    }

    /// Follow a name if the model has it, and say so if it does not. A typed name is never
    /// guessed at.
    fn find_typed(&mut self, name: &str, cx: &mut Context<Self>) {
        if name.is_empty() {
            return;
        }
        if self.find.state.names.iter().any(|n| n == name) {
            self.follow(Some(name), cx);
        } else {
            let message = format!("\"{name}\" is not a variable of this model");
            self.find.state.message = Some(message);
            cx.notify();
        }
    }

    /// Open the list of names: the box was clicked, or Ctrl+F pressed. With nothing typed
    /// it lists every variable, so a name need not be known to be found.
    pub fn open_names(&mut self, cx: &mut Context<Self>) {
        self.find.state.list_open = true;
        cx.notify();
    }

    pub(super) fn close_names(&mut self, cx: &mut Context<Self>) {
        self.find.state.list_open = false;
        cx.notify();
    }

    /// Put `text` in the box without opening the list, as typing would.
    fn write_field(&mut self, text: String, cx: &mut Context<Self>) {
        self.find.state.draft = text.clone();
        let field = self.find.field.clone();
        field.update(cx, |field, cx| field.set_text(text, cx));
    }

    /// Follow `name` everywhere, or nothing. `der(x)` follows `x`.
    pub fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        let names: Vec<String> = name.into_iter().map(str::to_owned).collect();
        self.follow_all(names, cx);
    }

    /// **Follow several variables together**: every instance of one declaration, followed
    /// from the source (Doug, 2026-12-23: *"following all six is at least not arbitrary"*).
    /// One name is an ordinary follow; none stops following. The box shows the shared name
    /// and how many (`FindState::label`), and every view marks them all.
    pub fn follow_all(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        let mut names: Vec<String> = names
            .iter()
            .map(|n| hrw::identifier_index::strip_der(n).to_owned())
            .collect();
        names.dedup();
        let name = names.first().cloned();
        let members = if names.len() > 1 { names } else { Vec::new() };
        self.find.state.message = None;
        self.find.state.list_open = false;
        let changed = self.find.state.name != name || self.find.state.members != members;
        let together = members.len();
        self.find.state.members = members;
        if changed {
            hrw::diagnostics::record_action(
                "follow",
                match (&name, &self.find.state.name) {
                    (Some(name), _) if together > 1 => format!(
                        "follow {together} instances, from {name} (in {})",
                        self.stage.name()
                    ),
                    (Some(name), _) => format!("follow {name} (in {})", self.stage.name()),
                    (None, old) => {
                        format!("stop following {}", old.as_deref().unwrap_or_default())
                    }
                },
            );
            self.find.state.name = name;
            self.refresh_found(cx);
            // Show where it is declared, so that following from a tree answers "where did
            // this come from?" at once.
            if let Declaration::Line(line) = self.declaration() {
                self.scroll_source_to(line);
            }
        }
        // The box holds a name it can find again (the first followed); how many instances
        // are followed is said in the status beside it (sweep, 2026-12-23: the box held
        // `h (2 instances)`, which Enter then refused as no variable of the model).
        let name = self.find.state.name.clone().unwrap_or_default();
        self.write_field(name, cx);
        cx.notify();
    }

    /// Follow a name, or stop if it is the one being followed: a click on a name.
    pub(super) fn toggle_follow(&mut self, name: &str, cx: &mut Context<Self>) {
        // Any one of the names followed stops them all: a tree's menu says "Stop
        // following" for each of them (sweep, 2026-12-23: one of several narrowed the
        // follow to that one instead).
        let bare = hrw::identifier_index::strip_der(name);
        if self.followed_names().iter().any(|n| n == bare) {
            self.follow(None, cx);
        } else {
            self.follow(Some(name), cx);
        }
    }

    /// Follow every instance a name in the source can mean, or stop if exactly those are
    /// followed: a click on a name in the source. One instance is an ordinary follow.
    pub(super) fn toggle_follow_all(&mut self, names: &[String], cx: &mut Context<Self>) {
        let following: Vec<String> = names
            .iter()
            .map(|n| hrw::identifier_index::strip_der(n).to_owned())
            .collect();
        if self.followed_names() == following {
            self.follow(None, cx);
        } else {
            self.follow_all(names.to_vec(), cx);
        }
    }

    /// A new compile: its names, its references, and the matches in it.
    pub(super) fn renew_found(&mut self, cx: &mut Context<Self>) {
        let Some(compiled) = self.session.compiled.clone() else {
            return;
        };
        let state = &mut self.find.state;
        state.references = compiled.references.clone();
        state.names = hrw::compile_report::followable_names(compiled.sheet.as_ref());
        state.names.sort();
        state.names.dedup();
        state.invalidate();
        // A name the edited model no longer has cannot be followed.
        if let Some(name) = state.name.clone()
            && !state.names.contains(&name)
        {
            self.follow(None, cx);
            let message = format!("\"{name}\" is not a variable of this model any more");
            self.find.state.message = Some(message);
        }
        self.refresh_found(cx);
    }

    /// Find the matches again, and tell the trees and the plots what to mark.
    fn refresh_found(&mut self, cx: &mut Context<Self>) {
        if let Some(compiled) = self.session.compiled.clone() {
            self.find.state.refresh(&compiled.stages);
        }
        self.source_mark = None;
        self.prepare_mentions();
        let names = self.followed_names();
        for tree in self.trees.values() {
            tree.update(cx, |tree, cx| tree.follow(names.clone(), cx));
        }
        for view in self.drawn.values() {
            view.follow(&names, cx);
        }
        if let Some(search) = &self.search {
            views::ViewHandle::follow(search, &names, cx);
        }
        if let Some(plots) = &self.plots {
            plots.update(cx, |plots, cx| plots.follow(names, cx));
        }
    }

    /// Go to the next mention, or the one before, switching tabs to get there.
    pub fn step_find(&mut self, forward: bool, cx: &mut Context<Self>) {
        let hit = self.find.state.step(forward);
        let place = match hit {
            None => return,
            Some(FindHit::Source(mention)) => {
                let text = self.session.source_text().unwrap_or_default();
                // Counted in bytes, not by slicing the string: a slice that ends inside a
                // letter of several bytes panics, and an offset from another reading of
                // the file can land there.
                let before = &text.as_bytes()[..mention.start.min(text.len())];
                let line = before.iter().filter(|byte| **byte == b'\n').count() as u32 + 1;
                self.show_source_line(line, cx);
                "the source"
            }
            Some(FindHit::Stage(kind, path)) => {
                self.show(Tab::Stage(kind), Some("Tree"), cx);
                if let Some(tree) = self.tree(kind, cx) {
                    tree.update(cx, |tree, cx| tree.reveal(&path, cx));
                }
                kind.name()
            }
        };
        hrw::diagnostics::record_action(
            "find-step",
            format!(
                "{} for {} in {place}",
                self.find.state.status(),
                self.followed().unwrap_or("?"),
            ),
        );
        cx.notify();
    }

    fn declaration(&self) -> Declaration {
        match (&self.session.compiled, self.followed()) {
            (Some(compiled), Some(name)) => Declaration::of(
                name,
                compiled.trees.identifiers(),
                compiled.trees.declaring_classes(),
            ),
            _ => Declaration::Nowhere,
        }
    }

    /// How many times a stage mentions the followed variable, for its tab. `None` when
    /// nothing is followed, or the stage has no result.
    pub(super) fn found_in(&self, kind: StageKind) -> Option<usize> {
        self.find.state.count_for(kind).flatten()
    }

    // ---- The bar ----

    pub(super) fn find_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = &self.find.state;
        let any = !state.hits.is_empty();
        let arrow =
            |id, sign: &'static str, hover: &'static str, forward: bool, cx: &mut Context<Self>| {
                button(id, sign, any).tooltip(tip(hover)).when(any, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| this.step_find(forward, cx)))
                })
            };
        let back = arrow("find-back", "\u{2190}", "Previous match", false, cx);
        let next = arrow(
            "find-next",
            "\u{2192}",
            "Next match, in pipeline order",
            true,
            cx,
        );
        let can_clear = state.name.is_some() || !state.draft.is_empty();
        let clear = button("find-clear", "\u{d7}", can_clear)
            .tooltip(tip("Clear"))
            .when(can_clear, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.follow(None, cx)))
            });
        let status = state.status();
        let declared = state.name.is_some().then(|| self.declaration());
        let declared = declared.map(|d| {
            let class = match &d {
                Declaration::Class(class) => Some(class.clone()),
                _ => None,
            };
            let link = class.map(|class| {
                let name = class.clone();
                crate::widgets::link("declaring-class", class)
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_class(&name, cx)))
            });
            div()
                .id("declared")
                .flex()
                .gap_1()
                .text_color(rgb(theme::WEAK))
                .when_some(d.hover(), |t, hover| t.tooltip(tip(hover)))
                .child(d.label())
                .children(link)
        });
        div()
            .debug_selector(|| "find-bar".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_size(theme::size(14.0))
            .child("Find variable")
            .child(
                div()
                    .w(theme::size(200.0))
                    .flex_none()
                    .child(
                        // The field takes the click first, and then it arrives here.
                        div()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.open_names(cx)),
                            )
                            .child(self.find.field.clone()),
                    )
                    .children(self.name_list(cx)),
            )
            .child(back)
            .child(next)
            .child(clear)
            .when(!status.is_empty(), |bar| {
                let colour = match state.message {
                    Some(_) => theme::outcome(hrw::worker::Outcome::Flagged, true),
                    None => rgb(theme::WEAK),
                };
                bar.child(
                    div()
                        .id("find-status")
                        .debug_selector(|| "find-status".into())
                        .text_color(colour)
                        .tooltip(tip(hrw::finding::COUNT_HOVER))
                        .child(status),
                )
            })
            .children(declared)
    }

    /// Under the field: every name, or those that contain what has been typed.
    fn name_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.find.state.list_open {
            return None;
        }
        let followed = self.followed();
        let listed = listed_names(&self.find.state);
        let more = listed.len().saturating_sub(LISTED);
        let rows = listed
            .into_iter()
            .take(LISTED)
            .enumerate()
            .map(|(i, name)| {
                let (shown, chosen) = (name.clone(), name.clone());
                let selector = format!("name:{name}");
                let current = followed == Some(name.as_str());
                div()
                    .id(i)
                    .debug_selector(move || selector)
                    .px_3()
                    .py_0p5()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .when(current, |d| d.bg(rgb(theme::HOVER)))
                    .hover(|d| d.bg(rgb(theme::SELECTED)))
                    .on_click(cx.listener(move |this, _, _, cx| this.follow(Some(&chosen), cx)))
                    .child(shown)
            });
        let rows: Vec<_> = rows.collect();
        let note = match (rows.is_empty(), more) {
            _ if self.find.state.names.is_empty() => Some("no variables to find".to_owned()),
            (true, _) => Some("no variable contains that".to_owned()),
            (_, 0) => None,
            (_, more) => Some(format!("and {more} more: type to narrow the list")),
        };
        let list = menu_box("name-list")
            .mt_1()
            .min_w(theme::size(200.0))
            .text_size(theme::size(14.0))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_names(cx)))
            .children(rows)
            .children(note.map(|note| weak(note).px_3().py_1()));
        Some(gpui::deferred(
            gpui::anchored().snap_to_window().child(list),
        ))
    }
}
