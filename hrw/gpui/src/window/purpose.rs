//! The left panel's other tab: why the specimen on screen exists, a note in
//! `docs/specimen-notebook/<Model>/purpose.md`.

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

/// The note, read when it is first looked at.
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
        let model = self.session.compiled.as_ref().and_then(|c| c.model.clone());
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

    pub(super) fn purpose_body(&self) -> gpui::AnyElement {
        if let Some(Purpose {
            note: Some(note), ..
        }) = &self.purpose
        {
            return note.clone().into_any_element();
        }
        let model = self.purpose.as_ref().map(|p| p.model.as_str());
        let opened = self.session.asked.as_ref().map(Asked::id);
        div()
            .debug_selector(|| "no-purpose".into())
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .children(no_purpose(model, opened.as_deref()).into_iter().map(weak))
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
