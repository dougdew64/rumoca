//! **The Source tab's sub-tabs and its Summary**: what the file says the model is, its
//! place in a project such as HCF, and a test model's purpose note. `hrw::source_summary`
//! writes the words; this file draws them and follows their links. The other sub-tab,
//! *Modelica*, is `source.rs`.
//!
//! The Summary is first, as on every stage's tab (Doug, 2026-12-27).

use super::*;
use crate::markdown::{LinkClicked, Note};
use hrw::links::{open_in_vscode, open_with_os};
use hrw::models::purpose_file;

/// The Source tab's sub-tabs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SourceView {
    #[default]
    Summary,
    /// The text of the file.
    Modelica,
}

impl SourceView {
    pub const ALL: [Self; 2] = [Self::Summary, Self::Modelica];

    pub fn name(self) -> &'static str {
        match self {
            Self::Summary => "Summary",
            Self::Modelica => "Modelica",
        }
    }

    /// The sub-tab of this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| view.name() == name)
    }
}

/// The Summary's text is selected in an area of its own.
pub(super) const SUMMARY_AREA: &str = "source-summary";

/// The Summary, written when it is first looked at for a compile.
pub(super) struct SourceSummary {
    /// The compile it is of: the same model in another file has another Summary.
    of: Arc<hrw::compiled::Compiled>,
    text: String,
    note: Entity<Note>,
}

impl HrwWindow {
    /// The Source tab's row of sub-tabs.
    pub(super) fn source_tabs(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        super::stage::sub_tab_bar()
            .children(SourceView::ALL.map(|view| {
                tab(
                    view.name(),
                    &format!("view:{}", view.name()),
                    view.name(),
                    self.source_view == view,
                    rgb(theme::TEXT),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.source_view = view;
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    /// Write the Summary of the compile on screen, unless it is the one already written.
    pub(super) fn read_source_summary(&mut self, cx: &mut Context<Self>) {
        let Some(compiled) = self.session.compiled.clone() else {
            self.source_summary = None;
            return;
        };
        let shown = self.tab == Tab::Source && self.source_view == SourceView::Summary;
        let written = self.source_summary.as_ref();
        if !shown || written.is_some_and(|s| Arc::ptr_eq(&s.of, &compiled)) {
            return;
        }
        let text = hrw::source_summary::markdown(&compiled);
        let note = cx.new(|_| Note::new(&text).fitted().named(SUMMARY_AREA));
        cx.subscribe(&note, |this, _, LinkClicked(target), cx| {
            this.follow_note_link(target, cx);
        })
        .detach();
        self.source_summary = Some(SourceSummary {
            of: compiled,
            text,
            note,
        });
    }

    /// The Markdown the Summary draws, once it has been looked at.
    pub fn source_summary_text(&self) -> Option<&str> {
        self.source_summary.as_ref().map(|s| s.text.as_str())
    }

    /// **The Source tab's Summary**, with the model walk's button above it, as Parse's walk
    /// is asked for on Parse's Summary.
    pub(super) fn source_summary_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let body = match (&self.source_summary, &self.session.asked) {
            (Some(summary), _) => summary.note.clone().into_any_element(),
            (None, Some(asked)) => weak(format!("Compiling {}\u{2026}", asked.name()))
                .debug_selector(|| "no-summary".into())
                .into_any_element(),
            (None, None) => weak("No model is open. File \u{2192} Open\u{2026} chooses one.")
                .debug_selector(|| "no-summary".into())
                .into_any_element(),
        };
        let model_walk = self.session.asked.is_some();
        page_of()
            .children(model_walk.then(|| self.model_walk_bar(cx)))
            .child(body)
            .into_any_element()
    }

    /// A link in a note: HRW's own, a page on the web, or a file beside the model's purpose
    /// note.
    pub fn follow_note_link(&mut self, target: &str, cx: &mut Context<Self>) {
        if target.starts_with("hrw://") {
            self.follow_link(target, cx);
            return;
        }
        if target.contains("://") {
            cx.open_url(target);
            return;
        }
        let model = self.session.compiled.as_ref().and_then(|c| c.model.clone());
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
