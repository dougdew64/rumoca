//! **The left panel's other tab, Purpose**: why a specimen exists (a note in
//! `docs/specimen-notebook/<Model>/purpose.md`). It was the Model tab for a day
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
}

impl LeftTab {
    pub fn name(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Purpose => "Purpose",
        }
    }
}

/// The note, read when the tab is first looked at for a model.
pub(super) struct Purpose {
    model: String,
    note: Option<Entity<Note>>,
}

impl HrwWindow {
    pub(super) fn left_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .debug_selector(|| "left-tabs".into())
            .flex_none()
            .flex()
            .gap_1()
            .children([LeftTab::Source, LeftTab::Purpose].map(|which| {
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

    /// Read the note of the model on screen, unless it is the one already read.
    pub(super) fn read_purpose(&mut self, cx: &mut Context<Self>) {
        let model = self.session.compiled.as_ref().map(|c| c.name());
        if self.left_tab != LeftTab::Purpose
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
            Purpose { model, note }
        });
    }

    /// The bridge folder walks are written under and read from: a test's own, or HRW's.
    pub(super) fn bridge_folder(&self) -> PathBuf {
        match &self.walk_writer {
            Some((_, folder)) => folder.clone(),
            None => PathBuf::from(bridge::BRIDGE_DIR),
        }
    }

    /// **The Purpose tab**: the specimen's purpose note, or where one would be.
    pub(super) fn purpose_body(&self, _cx: &mut Context<Self>) -> gpui::AnyElement {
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
