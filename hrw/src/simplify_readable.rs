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

use crate::simplify_view::{AliasClass, SimplifyView, Transform};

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
            for (ordinal, t) in view.transforms.iter().enumerate() {
                if t.changed && !t.rewritten.is_empty() {
                    transform_ui(ui, ordinal, t, &mut clicked);
                }
            }
            if !view.classes.is_empty() {
                ui.add_space(8.0);
                ui.strong(format!(
                    "The alias classes quotient_aliases merged ({})",
                    view.classes.len()
                ));
                ui.weak(
                    "Each class is a set of variables Rumoca found equal or opposite, through \
                     equations of the form a = b or a = \u{2212}b. One representative stays; \
                     each other member is read through it.",
                );
                for (ordinal, class) in view.classes.iter().enumerate() {
                    class_ui(ui, ordinal, class);
                }
            }
            if !view.unchanged.is_empty() {
                ui.add_space(8.0);
                ui.strong(format!(
                    "Alias classes left unchanged ({})",
                    view.unchanged.len()
                ));
                for (members, reason) in &view.unchanged {
                    ui.label(format!("{} \u{2014} {reason}", members.join(", ")));
                }
            }
        });
    clicked
}

/// One transform's rewritten equations, each before and after, in a collapsing section.
fn transform_ui(ui: &mut egui::Ui, ordinal: usize, t: &Transform, clicked: &mut Option<usize>) {
    egui::CollapsingHeader::new(format!(
        "{}: the {} equations it rewrote",
        t.name,
        t.rewritten.len()
    ))
    .id_salt(("simplify_transform", ordinal))
    .show(ui, |ui| {
        for r in &t.rewritten {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("f_x[{}]", r.owner))
                        .monospace()
                        .weak(),
                );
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
    egui::CollapsingHeader::new(format!(
        "{} stands for {} other variable{}",
        class.representative,
        class.members.len(),
        if class.members.len() == 1 { "" } else { "s" }
    ))
    .id_salt(("simplify_class", ordinal))
    .show(ui, |ui| {
        for equation in class.member_equations() {
            ui.label(egui::RichText::new(equation).monospace());
        }
        if !class.retained_states.is_empty() {
            ui.weak(format!(
                "States that keep their role and their defining equation: {}",
                class.retained_states.join(", ")
            ));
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
        h.get_by_label(DAE_LINK).click();
        h.run_steps(2);
        assert_eq!(h.state().1, Some(1), "the link reports the DAE owner");

        h.get_by_label("L.i stands for 1 other variable").click();
        h.run_steps(2);
        assert!(h.query_by_label("src.i = \u{2212}L.i").is_some());
    }
}
