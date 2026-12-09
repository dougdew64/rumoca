//! **Live HRW's Simplify view** — what Simplify did to DAE construction's system (charter
//! Decision 22), drawn from [`crate::simplify_view::SimplifyView`], the struct whose
//! `to_json` the compilation report draws (Decision 20). This file only lays it out.
//!
//! # Reading this file (written for Doug's Scenario 2: he may edit it)
//!
//! A straight sequence of egui calls, top to bottom (the summary sentences are the
//! stage's Summary tab): one collapsing section per transform that changed the system (its rewritten equations,
//! before and after), then one per alias class. A rewritten equation's link back to the
//! DAE equation it descends from is reported to the caller, which performs the jump.

use eframe::egui;

use crate::simplify_view::{AliasClass, CLASSES_NOTE, NOTHING_REWRITTEN, SimplifyView, Transform};

/// The link from a rewritten equation back to the DAE equation it descends from.
pub(crate) const DAE_LINK: &str = "\u{2190} in DAE";

/// Draw the view. Returns the DAE owner ordinal whose link was clicked, if one was.
pub(crate) fn simplify_view_ui(ui: &mut egui::Ui, view: &SimplifyView) -> Option<usize> {
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .id_salt("simplify_view")
        .auto_shrink(false)
        .show(ui, |ui| {
            // The narrative is the stage's Summary tab (Doug, 2026-12-04); this view is
            // the evidence under it.
            if !view.has_rewrites() {
                ui.weak(NOTHING_REWRITTEN);
            }
            for (ordinal, t) in view.transforms.iter().enumerate() {
                if t.changed && !t.rewritten.is_empty() {
                    transform_ui(ui, ordinal, t, &mut clicked);
                }
            }
            if !view.classes.is_empty() {
                ui.add_space(8.0);
                ui.strong(view.classes_heading());
                ui.weak(CLASSES_NOTE);
                for (ordinal, class) in view.classes.iter().enumerate() {
                    class_ui(ui, ordinal, class);
                }
            }
            if !view.unchanged.is_empty() {
                ui.add_space(8.0);
                ui.strong(view.unchanged_heading());
                for (members, reason) in &view.unchanged {
                    ui.label(SimplifyView::unchanged_line(members, reason));
                }
            }
        });
    clicked
}

/// One transform's rewritten equations, each before and after, in a collapsing section.
fn transform_ui(ui: &mut egui::Ui, ordinal: usize, t: &Transform, clicked: &mut Option<usize>) {
    egui::CollapsingHeader::new(t.heading())
        .id_salt(("simplify_transform", ordinal))
        .show(ui, |ui| {
            for r in &t.rewritten {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(r.label()).monospace().weak());
                    if let Some(owner) = r.dae_owner
                        && ui
                            .link(DAE_LINK)
                            .on_hover_text("Select the DAE equation this one descends from")
                            .clicked()
                    {
                        *clicked = Some(owner);
                    }
                });
                ui.indent(("simplify_rewrite", ordinal, r.owner), |ui| {
                    ui.label(egui::RichText::new(&r.before).monospace().weak());
                    ui.label(egui::RichText::new(format!("\u{2192} {}", r.after)).monospace());
                });
            }
        });
}

/// One alias class: the representative, and each member as the equation that makes it
/// an alias.
fn class_ui(ui: &mut egui::Ui, ordinal: usize, class: &AliasClass) {
    egui::CollapsingHeader::new(class.heading())
        .id_salt(("simplify_class", ordinal))
        .show(ui, |ui| {
            for equation in class.member_equations() {
                ui.label(egui::RichText::new(equation).monospace());
            }
            if let Some(line) = class.retained_line() {
                ui.weak(line);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simplify_view::Rewritten;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn view() -> SimplifyView {
        SimplifyView {
            transforms: vec![Transform {
                name: "quotient_aliases".to_owned(),
                meaning: "merges aliases".to_owned(),
                changed: true,
                recorded: true,
                equations: (2, Some(2)),
                rewritten: vec![Rewritten {
                    owner: 1,
                    // A row that is not the owner ordinal, as after a family: the
                    // label must name the row (`f_x[3]`), never `f_x[1]`.
                    row: Some(3),
                    dae_owner: Some(1),
                    before: "0 = R.i - src.i".to_owned(),
                    after: "0 = L.i + L.i".to_owned(),
                }],
            }],
            classes: vec![AliasClass {
                representative: "L.i".to_owned(),
                members: vec![("src.i".to_owned(), true)],
                retained_states: Vec::new(),
            }],
            unchanged: Vec::new(),
            to_dae: Some(vec![0, 1]),
        }
    }

    /// **The view shows each rewrite before and after, and its link leads back to the DAE
    /// equation it descends from**; an alias class shows each member's equation.
    #[test]
    fn a_rewrite_shows_both_sides_and_links_back() {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, (view, clicked): &mut (SimplifyView, Option<usize>)| {
                    if let Some(owner) = simplify_view_ui(ui, view) {
                        *clicked = Some(owner);
                    }
                },
                (view(), None),
            );
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("1 of them changed it").is_none(),
            "the narrative is Simplify's Summary tab, not this view's header (Doug, 2026-12-04)"
        );
        h.get_by_label("quotient_aliases: the 1 equations it rewrote")
            .click();
        h.run_steps(2);
        assert!(h.query_by_label("0 = R.i - src.i").is_some());
        assert!(h.query_by_label("\u{2192} 0 = L.i + L.i").is_some());
        assert!(
            h.query_by_label("f_x[3]").is_some() && h.query_by_label("f_x[1]").is_none(),
            "a rewrite is named by its scalar row, not its owner ordinal"
        );
        h.get_by_label(DAE_LINK).click();
        h.run_steps(2);
        assert_eq!(h.state().1, Some(1), "the link reports the DAE owner");

        h.get_by_label("L.i stands for 1 other variable").click();
        h.run_steps(2);
        assert!(h.query_by_label("src.i = \u{2212}L.i").is_some());
    }

    /// **A Simplify that rewrote nothing says so** rather than drawing a blank view, and
    /// the report carries the same sentence (`SimplifyView::to_json`'s `nothing`); a view
    /// with rewrites carries none, and its headings are the ones egui draws.
    #[test]
    fn a_simplify_that_rewrote_nothing_says_so_on_both_surfaces() {
        let mut idle = view();
        idle.transforms[0].changed = false;
        idle.transforms[0].rewritten.clear();
        idle.classes.clear();
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, v: &mut SimplifyView| {
                    simplify_view_ui(ui, v);
                },
                idle.clone(),
            );
        h.run_steps(2);
        assert!(h.query_by_label(NOTHING_REWRITTEN).is_some());
        assert_eq!(idle.to_json()["nothing"], NOTHING_REWRITTEN);

        let busy = view().to_json();
        assert!(busy["nothing"].is_null());
        assert_eq!(
            busy["transforms"][0]["heading"],
            "quotient_aliases: the 1 equations it rewrote"
        );
        assert_eq!(
            busy["classes"][0]["heading"],
            "L.i stands for 1 other variable"
        );
        assert_eq!(busy["classes_note"], CLASSES_NOTE);
    }
}
