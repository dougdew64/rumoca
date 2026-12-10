//! **The structured error summary** — what a compiler stage says when it *refused* to
//! produce a result, rendered as headings, grids and diagnostics instead of raw JSON.
//!
//! Lifted out of `impl App` on 2026-08-19. See
//! [`docs/app-split-plan.md`](../docs/app-split-plan.md).
//!
//! # Why this one was free
//!
//! Every extraction before it had to establish *what state the pane touches* and then
//! design a signature around the answer. **These two functions touch none.** They sat
//! inside `impl App` as associated functions — `Self::generic_error_summary(ui, err,
//! stage)` — and never mentioned `self` in 228 lines. An associated function with no
//! `self` is a free function wearing an `impl` block, so the move is a rename of the
//! call sites and nothing else: no callback enum, no `&mut` parameter, no deferred press.
//!
//! **Found by a sweep, not by looking harder at the expensive ones.** The five iterations
//! before this went hunting for seams in methods with real coupling; one `awk` pass over
//! `impl App` for bodies containing no `self` found this pair immediately. The census is
//! in `app-split-plan.md` — three of the remaining `self`-free bodies are under 30 lines
//! and belong where they are.
//!
//! # What the two functions divide between them
//!
//! [`structural_singular_summary`] is the Structural stage's *entry* to the general
//! renderer: it digs `error` out of the stage value and states the absence itself when
//! there is none (`"(no structural error details)"`), rather than rendering an empty
//! summary. That is `CLAUDE.md`'s **absence is stated, never filled** in its smallest
//! form.
//!
//! [`generic_error_summary`] draws the blocks `crate::error_blocks` makes of the error
//! object, where the rules about what is said live since 2026-12-10.

use eframe::egui;

use crate::worker::StageKind;

/// Render a structured summary for a singular Structural stage.
pub(crate) fn structural_singular_summary(ui: &mut egui::Ui, stage: &crate::worker::Stage) {
    let error_json = stage.value.as_ref().and_then(|v| v.get("error"));
    let Some(err) = error_json else {
        ui.weak("(no structural error details)");
        return;
    };
    generic_error_summary(ui, err, StageKind::Structural);
}

/// Render a structured error summary for any stage with error data.
pub(crate) fn generic_error_summary(
    ui: &mut egui::Ui,
    error: &serde_json::Value,
    stage: StageKind,
) {
    use crate::error_blocks::Block;
    for block in crate::error_blocks::blocks(error, stage) {
        match block {
            Block::Heading(text) => {
                ui.heading(text);
                ui.add_space(4.0);
            }
            Block::Message(text) => {
                let colour = ui.visuals().error_fg_color;
                ui.add(egui::Label::new(egui::RichText::new(text).color(colour)).wrap());
            }
            Block::Fact {
                label,
                value,
                code,
                alarming,
            } => {
                ui.horizontal(|ui| {
                    ui.strong(label);
                    let mut value = egui::RichText::new(value);
                    if code {
                        value = value.monospace();
                    }
                    if alarming {
                        value = value.color(crate::colors::ANIM_FAIL).strong();
                    }
                    ui.label(value);
                });
            }
            Block::Text(text) => {
                ui.label(text);
            }
            Block::Diagnostic {
                severity,
                is_error,
                code,
                message,
                notes,
            } => {
                ui.horizontal(|ui| {
                    let colour = if is_error {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().warn_fg_color
                    };
                    ui.label(egui::RichText::new(severity).color(colour).strong());
                    if let Some(code) = code {
                        ui.monospace(format!("[{code}]"));
                    }
                    ui.label(message);
                });
                for note in notes {
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.weak(format!("note: {note}"));
                    });
                }
            }
            Block::List { title, items } => {
                ui.add_space(4.0);
                ui.strong(title);
                for item in items {
                    ui.label(format!("  {item}"));
                }
            }
            Block::Guidance(text) => {
                ui.add_space(12.0);
                ui.weak(text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    /// **The test this extraction bought.** While these were private associated
    /// functions of `App`, the only way to reach them was to build an `App`, give it a
    /// worker, and drive a compile to a failing stage — so no test ever asserted what
    /// the summary *renders*, only that a failing stage reached the pane. Against a
    /// free function the error object is just an argument.
    fn draw(error: serde_json::Value, stage: StageKind) -> Harness<'static, ()> {
        let mut h = Harness::new_ui(move |ui| generic_error_summary(ui, &error, stage));
        h.run_steps(2);
        h
    }

    /// **Absence is stated, never filled** — the smallest instance of the charter rule.
    /// A Structural stage carrying no `error` object says so; it does not render an
    /// empty summary that a reader would take for a diagnosis.
    #[test]
    fn a_structural_stage_with_no_error_object_states_the_absence() {
        let stage = crate::worker::Stage::ok(json!({ "not_an_error": 1 }));
        let mut h = Harness::new_ui(move |ui| structural_singular_summary(ui, &stage));
        h.run_steps(2);

        assert!(
            h.query_by_label_contains("(no structural error details)")
                .is_some(),
            "the missing error object must be stated"
        );
        assert!(
            h.query_by_label_contains("Structural singularity")
                .is_none(),
            "a stage with no error object must not be given a singularity heading"
        );
    }

    /// The non-vacuity partner: the *same* entry point does render the heading when the
    /// compiler did supply an error. Without this, a `structural_singular_summary` that
    /// printed the absence unconditionally would pass the test above.
    #[test]
    fn a_structural_stage_with_an_error_object_renders_the_summary() {
        let stage = crate::worker::Stage::err_with_details(json!({ "kind": "singular" }), "boom");
        let mut h = Harness::new_ui(move |ui| structural_singular_summary(ui, &stage));
        h.run_steps(2);

        assert!(
            h.query_by_label_contains("Structural singularity")
                .is_some(),
            "an error object must reach the general summary"
        );
        assert!(
            h.query_by_label_contains("(no structural error details)")
                .is_none(),
            "absence must not be claimed when the details are present"
        );
    }

    /// **The singularity grid is all-or-nothing, and that is a correctness property
    /// rather than a layout one.** Three of the four counts on screen invite the reader
    /// to infer the fourth — and a rank deficiency inferred by HRW is precisely the
    /// invented number the charter forbids.
    #[test]
    fn the_singularity_grid_needs_all_four_counts() {
        let complete = json!({
            "kind": "singular",
            "message": "system is structurally singular",
            "n_equations": 5,
            "n_unknowns": 6,
            "n_matched": 5,
            "rank_deficiency": 1,
        });
        let h = draw(complete, StageKind::Structural);
        for label in ["Equations", "Unknowns", "Matched", "Rank deficiency"] {
            assert!(
                h.query_by_label_contains(label).is_some(),
                "the complete grid must render {label}"
            );
        }

        // Drop exactly one count. `query_by_label_contains`, not
        // `get_all_by_label_contains`: the latter PANICS when nothing matches, so it
        // cannot express absence at all (`app-split-plan.md`).
        let partial = json!({
            "kind": "singular",
            "message": "system is structurally singular",
            "n_equations": 5,
            "n_unknowns": 6,
            "n_matched": 5,
        });
        let h = draw(partial, StageKind::Structural);
        assert!(
            h.query_by_label_contains("Rank deficiency").is_none(),
            "a missing count must not be rendered"
        );
        assert!(
            h.query_by_label_contains("Equations").is_none(),
            "and the three counts that ARE present must be withheld with it, \
             or the reader infers the fourth"
        );
    }

    /// **Every block is optional and nothing is synthesised.** An error object carrying
    /// only a kind and a message must produce a heading and that message — and no
    /// guidance, no diagnostics section and no error code invented to fill the pane.
    #[test]
    fn a_minimal_error_renders_no_block_the_compiler_did_not_supply() {
        let h = draw(
            json!({ "kind": "typecheck", "message": "unknown component `x`" }),
            StageKind::Flatten,
        );

        assert!(
            h.query_by_label_contains("unknown component").is_some(),
            "a non-singular error shows its message"
        );
        for absent in ["Guidance", "Diagnostics", "Error code", "Reason", "Verdict"] {
            assert!(
                h.query_by_label_contains(absent).is_none(),
                "{absent} was not in the error object and must not appear"
            );
        }
    }

    /// **The same `kind` is named differently per stage**, because "singular" means a
    /// different failure in each: an unsolvable system, an unsolvable initial condition,
    /// and a reduction that did not fix it. Reading the heading is how a learner tells
    /// them apart.
    #[test]
    fn the_singular_heading_names_the_stage_that_failed() {
        for (stage, heading) in [
            (StageKind::Structural, "Structural singularity"),
            (StageKind::Initialization, "Initialization singularity"),
            (
                StageKind::IndexReduction,
                "Still singular after index reduction",
            ),
        ] {
            let h = draw(json!({ "kind": "singular" }), stage);
            assert!(
                h.query_by_label_contains(heading).is_some(),
                "{stage:?} must be headed {heading:?}"
            );
        }
    }
}
