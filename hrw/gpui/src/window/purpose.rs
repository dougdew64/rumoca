//! **The left panel's other tab, Model** (Purpose until 2026-12-23): the walks written for the
//! model on screen, the actions that write them, and why a specimen exists (a note in
//! `docs/specimen-notebook/<Model>/purpose.md`). Doug, 2026-12-23: the Purpose tab went
//! mostly unused, and model walks need a home. A walk chosen here steps in the walk panel
//! above the source, which its links light.

use super::*;
use crate::markdown::{LinkClicked, Note};
use hrw::links::{open_in_vscode, open_with_os};
use hrw::models::{no_purpose, purpose_file};
use hrw::walk_writer::{WalkKind, WrittenWalk, written_walks};

/// What the left panel shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    #[default]
    Source,
    Model,
}

impl LeftTab {
    pub fn name(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Model => "Model",
        }
    }
}

/// The note and the walks, read when the tab is first looked at for a model.
pub(super) struct Purpose {
    model: String,
    note: Option<Entity<Note>>,
    /// The finished walks written for the model (`walk_writer::written_walks`), read again
    /// when a walk is written.
    walks: Vec<WrittenWalk>,
}

impl HrwWindow {
    pub(super) fn left_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .debug_selector(|| "left-tabs".into())
            .flex_none()
            .flex()
            .gap_1()
            .children([LeftTab::Source, LeftTab::Model].map(|which| {
                tab(
                    which.name(),
                    &format!("left:{}", which.name()),
                    which.name(),
                    self.left_tab == which,
                    rgb(theme::TEXT),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.show_left(which, cx)))
            }))
    }

    pub fn show_left(&mut self, which: LeftTab, cx: &mut Context<Self>) {
        self.show_source = true;
        self.left_tab = which;
        cx.notify();
    }

    /// Read the note and the walks of the model on screen, unless they are the ones
    /// already read.
    pub(super) fn read_purpose(&mut self, cx: &mut Context<Self>) {
        let model = self.session.compiled.as_ref().map(|c| c.name());
        if self.left_tab != LeftTab::Model
            || self.purpose.as_ref().map(|p| &p.model) == model.as_ref()
        {
            return;
        }
        self.purpose = model.map(|model| {
            let text = std::fs::read_to_string(purpose_file(&model)).ok();
            let note = text.map(|text| {
                let note = cx.new(|_| Note::new(&text));
                cx.subscribe(&note, |this, _, LinkClicked(target), cx| {
                    this.follow_note_link(target, cx);
                })
                .detach();
                note
            });
            Purpose {
                model,
                note,
                walks: Vec::new(),
            }
        });
        self.read_walks();
    }

    /// Read again which walks are written for the model on screen: when the tab is read,
    /// and when a walk is written.
    pub(super) fn read_walks(&mut self) {
        let bridge = self.bridge_folder();
        let source = self.session.source_text().map(str::to_owned);
        if let Some(purpose) = &mut self.purpose {
            purpose.walks = written_walks(&bridge, &purpose.model, source.as_deref());
        }
    }

    /// The bridge folder walks are written under: a test's own, or HRW's.
    pub(super) fn bridge_folder(&self) -> PathBuf {
        match &self.walk_writer {
            Some((_, folder)) => folder.clone(),
            None => PathBuf::from(bridge::BRIDGE_DIR),
        }
    }

    /// The walks written for the model, for tests: kind and title, in the order listed.
    pub fn model_tab_walks(&self) -> Vec<(WalkKind, String)> {
        self.purpose
            .iter()
            .flat_map(|p| p.walks.iter().map(|w| (w.kind, w.title.clone())))
            .collect()
    }

    /// **The Model tab**: the two actions that write walks, the walks written for this model
    /// (a click opens one in the walk panel), and then the specimen's purpose note, or where
    /// one would be.
    pub(super) fn purpose_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let compiled = self.session.compiled.is_some() && !self.session.compiling;
        let writing_model = self.writing_model_walk();
        let writing_run = self.writing_walk();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                button(
                    "write-model-walk",
                    if writing_model {
                        "Writing a model walk\u{2026}".to_owned()
                    } else {
                        "Write a model walk".to_owned()
                    },
                    compiled && !writing_model,
                )
                .tooltip(tip(
                    "Claude writes a walk through the model itself: what it is for, its parts, \
                     its equations, its parameters and their sources, its assumptions. It \
                     needs no run.",
                ))
                .when(compiled && !writing_model, |b| {
                    b.on_click(cx.listener(|this, _, _, cx| this.write_model_walk(cx)))
                }),
            )
            .child(
                button(
                    "write-run-walk",
                    if writing_run {
                        "Writing a walk\u{2026}".to_owned()
                    } else {
                        format!("Write a walk for the run to t = {} s", self.session.t_end)
                    },
                    compiled && !writing_run,
                )
                .tooltip(tip(
                    "Claude writes a walk through the run: its curves, events and solver",
                ))
                .when(compiled && !writing_run, |b| {
                    b.on_click(cx.listener(|this, _, _, cx| this.write_walk(cx)))
                }),
            );
        let walks = self.purpose.as_ref().map_or(&[][..], |p| &p.walks[..]);
        let rows: Vec<gpui::AnyElement> = walks
            .iter()
            .enumerate()
            .map(|(i, walk)| {
                let kind = match (walk.kind, walk.t_end) {
                    (WalkKind::Model, _) => "Model walk".to_owned(),
                    (WalkKind::Simulation, Some(t)) => format!("Run to t = {t} s"),
                    (WalkKind::Simulation, None) => "Run".to_owned(),
                };
                let file = walk.file.clone();
                div()
                    .id(("model-walk", i))
                    .debug_selector(move || format!("model-walk:{i}"))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|row| row.bg(rgb(theme::SELECTED)))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::WEAK))
                            .child(if walk.current {
                                kind
                            } else {
                                format!("{kind} \u{2014} written for an earlier text")
                            }),
                    )
                    .child(walk.title.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.open_walk(file.clone(), cx)))
                    .into_any_element()
            })
            .collect();
        let walks_section = div()
            .debug_selector(|| "model-walks".into())
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().text_color(rgb(theme::WEAK)).child("WALKS"))
            .when(rows.is_empty(), |list| {
                list.child(weak("No walks written for this model yet.".to_owned()))
            })
            .children(rows);
        let purpose = match &self.purpose {
            Some(Purpose {
                note: Some(note), ..
            }) => note.clone().into_any_element(),
            _ => {
                let model = self.purpose.as_ref().map(|p| p.model.as_str());
                let opened = self.session.asked.as_ref().map(Asked::id);
                div()
                    .debug_selector(|| "no-purpose".into())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(no_purpose(model, opened.as_deref()).into_iter().map(weak))
                    .into_any_element()
            }
        };
        div()
            .id("model-tab")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_4()
            .child(actions)
            .child(walks_section)
            .child(purpose)
            .into_any_element()
    }

    /// A link in a note: HRW's own, a page on the web, or a file beside the note.
    pub fn follow_note_link(&mut self, target: &str, cx: &mut Context<Self>) {
        if target.starts_with("hrw://") {
            self.follow_link(target, cx);
            return;
        }
        if target.contains("://") {
            cx.open_url(target);
            return;
        }
        let model = self.purpose.as_ref().map(|p| p.model.clone());
        let note = purpose_file(&model.unwrap_or_default());
        // What follows `#` is a heading, which an editor is not told of.
        let file = target.split('#').next().unwrap_or_default();
        let opened = note
            .parent()
            .map(|folder| folder.join(file))
            .and_then(|path| path.canonicalize().ok())
            .map(|path| match path.is_dir() {
                true => open_with_os(&path),
                false => open_in_vscode(&path, None),
            });
        self.notice = match opened {
            Some(Ok(())) => None,
            Some(Err(e)) => Some(format!("could not open {target}: {e}")),
            None => Some(format!("{target} is not there")),
        };
        cx.notify();
    }
}
