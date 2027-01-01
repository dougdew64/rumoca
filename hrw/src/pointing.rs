//! Right-click *"Point at"* on selected text, from any region that opts in.
//!
//! Steps 1 and 2 of the pointing plan (`docs/pointing-plan.md`, deleted 2026-12-23). They land together
//! because a [`PointOrigin`] nobody constructs is dead code.
//!
//! # What this is for, and it is not the gesture
//!
//! Doug, 2026-09-22, choosing this over a menu attached to each panel's background: *"I want to
//! go the shared helper route because it is explicit and seems most likely to be accurate about
//! the source of the text which has been selected."*
//!
//! **A region wrapper knows what region it is.** So a selection's origin is a fact *declared at
//! the call site*, not one inferred afterwards from whichever stage tab happened to be showing —
//! which is what `view.stage_view` gives (an egui-era defect, closed as moot when that window went).
//!
//! # The egui window's one non-obvious constraint, and why the GPUI window does not have it
//!
//! In the egui window (deleted 2026-12-11), **the text had to be grabbed when the menu OPENED,
//! never when the item was chosen.** egui clears a label selection on
//! `any_pressed() && !any_hovered`; clicking a menu item is a press on the menu, so the selection
//! died at that press — before the item's `clicked()` fired at release. A test of that window
//! pinned it, and went with it.
//!
//! The GPUI window keeps the selection itself (`hrw/gpui/src/selection.rs`, a GPUI global), so
//! its *Point at* reads the text when the item is chosen (`point_at_selection`, in
//! `hrw/gpui/src/window/question.rs`), and the region it names is the text area the selection
//! is in.
//!
//! # What is here
//!
//! Only the origins: this module draws nothing and holds no window state.

use crate::worker::StageKind;

/// Where a selection came from, declared by the region that rendered it.
///
/// **Every variant must be constructed somewhere**, which
/// `doc_citations::every_point_origin_is_reachable` enforces: a pane added without a wrapper
/// would otherwise be silently unpointable, and nothing would say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointOrigin {
    // **There was a `LabProse` origin here** — a lab's prose in the lab panel, the only
    // origin with a file, which HRW checked contained the selected text. It went with the
    // lab panel on 2026-12-04 (the labs themselves were deleted on 2026-12-23), and with it
    // `source_file`: no remaining origin names a file.
    // **There was an `Answer` origin here** — Claude's answer document, rendered in the same
    // panel as lab prose and, unlike it, in no file. It went with the HRW Answer on
    // 2026-11-07 (charter Decision 19: answers are given on the platform, never in HRW).
    /// A compile stage's pane — a tree, an animation, a sheet.
    StagePane {
        stage: StageKind,
        /// The sub-view drawing when the selection was made, where the stage has several.
        sub_view: Option<String>,
    },
    /// The Modelica source of the loaded model.
    ///
    /// **No file is named**, although one plainly exists: the capture's top-level `file`
    /// field already carries the path, and repeating it here would be a second claim to keep
    /// true. Reading `.mo` text is also the one case where the origin alone is enough — the
    /// text *is* the source.
    ModelSource,
    /// The Source tab's Summary (`crate::source_summary`), which ends with a test model's
    /// purpose note, `docs/test-model-notebook/<model>/purpose.md`.
    ///
    /// **No file either, and this one is a deliberate restraint.** The path is derivable from
    /// the `model` the capture already carries, but nothing here verifies the text is in it.
    /// Naming an unverified file
    /// is exactly the defect this whole enum exists to prevent, so the origin says which pane
    /// and lets the reader derive the rest.
    SourceSummary,
    // **There was a `ModelList` origin here** — text selected in the left panel's model
    // list. It went with the list on 2026-12-04 (models are opened from the File menu).
    /// The compile log.
    Log,
    /// A section of the open walk-through: `"In the system"`, a place its text names
    /// ([`crate::walk_sections::Place`]; the *Why* included), or
    /// `"the question"`. Added 2026-12-23: until then a walk's text selected as the
    /// model's purpose note, and was reported as coming from it.
    Walk { section: String },
    /// The chat: question `number`, or its answer when `answer` is set. A sentence of an
    /// answer is a natural thing to ask the next question about.
    Chat { number: u64, answer: bool },
}

impl PointOrigin {
    /// One line naming the origin, for the Question Bar and the emitted context.
    pub fn describe(&self) -> String {
        match self {
            Self::StagePane {
                stage,
                sub_view: Some(v),
            } => format!("{} \u{2192} {v}", stage.name()),
            Self::StagePane {
                stage,
                sub_view: None,
            } => stage.name().to_owned(),
            Self::ModelSource => "the model's Modelica source".to_owned(),
            Self::SourceSummary => "the Source tab's Summary (the model's description, its project and its purpose note)".to_owned(),
            Self::Log => "the compile log".to_owned(),
            Self::Walk { section } => format!("the walk-through: {section}"),
            Self::Chat {
                number,
                answer: true,
            } => format!("Claude\u{2019}s answer to question {number} in the chat"),
            Self::Chat {
                number,
                answer: false,
            } => format!("question {number} in the chat"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The description names the sub-view when there is one.**
    ///
    /// This is the string that replaces `view.stage_view` as the answer to *"where did this come
    /// from?"*, so a stage with several panes must not collapse to the stage's name alone.
    #[test]
    fn a_stage_pane_describes_its_sub_view() {
        assert_eq!(
            PointOrigin::StagePane {
                stage: StageKind::Flatten,
                sub_view: Some("Connections".to_owned()),
            }
            .describe(),
            "Flatten \u{2192} Connections",
        );
        assert_eq!(
            PointOrigin::StagePane {
                stage: StageKind::Parse,
                sub_view: None,
            }
            .describe(),
            StageKind::Parse.name(),
        );
    }
}
