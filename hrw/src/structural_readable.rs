//! **Live HRW's Structural summary** — what Structural found (`crate::structural_view`),
//! drawn above the singular-system details the stage already showed. The report draws the
//! same struct (charter Decision 20). This file only lays it out.

use eframe::egui;

use crate::structural_view::StructuralView;

/// The link from an unmatched equation back to the DAE equation it descends from.
pub(crate) const DAE_LINK: &str = "\u{2190} in DAE";

/// Draw the summary and the unmatched equations and unknowns. Returns the DAE owner whose
/// link was clicked, if one was.
pub(crate) fn structural_summary_ui(ui: &mut egui::Ui, view: &StructuralView) -> Option<usize> {
    let mut clicked = None;
    for line in view.summary() {
        ui.label(line);
    }
    if !view.unmatched_equations.is_empty() {
        ui.add_space(6.0);
        ui.strong(crate::structural_view::EQUATIONS_LEFT_OVER);
        for u in &view.unmatched_equations {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&u.id).monospace().weak());
                ui.label(egui::RichText::new(&u.text).monospace());
                if let Some(owner) = u.dae_owner
                    && ui
                        .link(DAE_LINK)
                        .on_hover_text("Select the DAE equation this one descends from")
                        .clicked()
                {
                    clicked = Some(owner);
                }
            });
        }
        ui.add_space(4.0);
        ui.strong(crate::structural_view::UNKNOWNS_LEFT_OVER);
        ui.label(egui::RichText::new(view.unmatched_unknowns.join(", ")).monospace());
    }
    ui.add_space(8.0);
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structural_view::Unmatched;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// **The summary shows what was left over, and an unmatched equation's link leads back
    /// to its DAE equation.**
    #[test]
    fn an_unmatched_equation_links_back() {
        let view = StructuralView {
            equations: 2,
            unknowns: 2,
            matched: 1,
            unmatched_equations: vec![Unmatched {
                id: "f_x[1]".to_owned(),
                text: "0 = y - 2*x".to_owned(),
                dae_owner: Some(1),
            }],
            unmatched_unknowns: vec!["z".to_owned()],
            ..Default::default()
        };
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(
                |ui, (view, clicked): &mut (StructuralView, Option<usize>)| {
                    if let Some(owner) = structural_summary_ui(ui, view) {
                        *clicked = Some(owner);
                    }
                },
                (view, None),
            );
        h.run_steps(2);
        assert!(h.query_by_label("0 = y - 2*x").is_some());
        assert!(h.query_by_label("z").is_some());
        h.get_by_label(DAE_LINK).click();
        h.run_steps(2);
        assert_eq!(h.state().1, Some(1));
    }
}
