//! **The source column's other tab, Purpose**: why a model exists (a note in
//! `docs/test-model-notebook/<Model>/purpose.md`), and, for a model in a project such as
//! HCF, its place in that project (`hrw::project`, read from the project's manifest). It was the Model tab for a day
//! (2026-12-23), holding the model's walks and the actions that write them, until the
//! walk panel's chooser became the one place for those; Doug means to rework this tab.

use super::*;
use crate::markdown::{LinkClicked, Note};
use hrw::links::{open_in_vscode, open_with_os};
use hrw::models::{no_purpose, purpose_file};

/// What the left panel shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    #[default]
    Source,
    Purpose,
    /// The conversation (`chat.rs`).
    Chat,
}

impl LeftTab {
    pub fn name(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Purpose => "Purpose",
            Self::Chat => "Chat",
        }
    }
}

/// The note, read when the tab is first looked at for a model.
pub(super) struct Purpose {
    model: String,
    /// The compile it was read for: the same name in another file is another model, with
    /// another project.
    compiled: Option<Arc<hrw::compiled::Compiled>>,
    /// What the note draws, kept for tests and for Claude to read back.
    text: Option<String>,
    note: Option<Entity<Note>>,
}

impl HrwWindow {
    pub(super) fn left_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .debug_selector(|| "left-tabs".into())
            .flex_none()
            .flex()
            // In a narrow column the status goes to a line of its own.
            .flex_wrap()
            .items_center()
            .gap_1()
            .children(
                [LeftTab::Source, LeftTab::Purpose, LeftTab::Chat].map(|which| {
                    tab(
                        which.name(),
                        &format!("left:{}", which.name()),
                        match which {
                            LeftTab::Chat => self.chat_tab_label(),
                            _ => which.name(),
                        },
                        self.left_tab == which,
                        rgb(theme::TEXT),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.show_left(which, cx)))
                }),
            )
            .child(div().flex_1())
            .child(self.chat_status())
    }

    pub fn show_left(&mut self, which: LeftTab, cx: &mut Context<Self>) {
        self.reveal_source();
        self.left_tab = which;
        if which == LeftTab::Chat {
            self.chat_seen();
        }
        cx.notify();
    }

    /// Read the note of the model on screen, unless it is the one already read.
    pub(super) fn read_purpose(&mut self, cx: &mut Context<Self>) {
        // The model's name, as before the tab was the Model tab: a compile that names no
        // model has no note to read (sweep, 2026-12-23: its file path was read as a name).
        let compiled = self.session.compiled.clone();
        let model = compiled.as_ref().and_then(|c| c.model.clone());
        let same = |p: &Purpose| {
            Some(&p.model) == model.as_ref()
                && match (&p.compiled, &compiled) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    _ => false,
                }
        };
        if self.left_tab != LeftTab::Purpose || self.purpose.as_ref().is_some_and(same) {
            return;
        }
        self.purpose = model.map(|model| {
            // The project's section first (what the model is for, in its project's
            // words), then the model's own note; either may be missing.
            let project = compiled.as_ref().and_then(|c| c.project.markdown());
            let own = std::fs::read_to_string(purpose_file(&model)).ok();
            let text = match (project, own) {
                (Some(p), Some(o)) => Some(format!("{p}\n{o}")),
                (p, o) => p.or(o),
            };
            let note = text.clone().map(|text| {
                let note = cx.new(|_| Note::new(&text));
                cx.subscribe(&note, |this, _, LinkClicked(target), cx| {
                    this.follow_note_link(target, cx);
                })
                .detach();
                note
            });
            Purpose {
                model,
                compiled: compiled.clone(),
                text,
                note,
            }
        });
    }

    /// The Markdown the Purpose tab draws for the model on screen, once the tab has been
    /// looked at: the project's section and the model's note.
    pub fn purpose_text(&self) -> Option<&str> {
        self.purpose.as_ref()?.text.as_deref()
    }

    /// **The Purpose tab**: the model's purpose note, or where one would be.
    pub(super) fn purpose_body(&self) -> gpui::AnyElement {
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
            .id("purpose-tab")
            .size_full()
            .overflow_y_scroll()
            .p_3()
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
