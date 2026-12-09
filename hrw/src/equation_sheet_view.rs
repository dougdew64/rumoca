//! The **equation sheet** pane — the flattened model's equations and its
//! variable classification, rendered from [`crate::equation_sheet::EquationSheet`].
//!
//! Split out of `app.rs` (see `docs/app-split-plan.md`). The pane renders and
//! *reports*; it owns no policy. Both of its clickable surfaces — an equation
//! row and a variable name — come back to `App` as a single [`SheetClick`],
//! because egui delivers a press to one widget per frame, so two could never
//! be reported together.

use eframe::egui;

use crate::equation_sheet::EquationSheet;

/// What the reader clicked, if anything.
///
/// One value rather than two accumulators: an equation row and a variable name
/// are distinct widgets, and a frame carries at most one press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SheetClick {
    /// An equation row. The payload is the *new* highlight — `None` when the
    /// already-highlighted row was clicked again, which un-highlights it.
    Equation(Option<usize>),
    /// A variable name in the classification grid.
    Variable(String),
    /// The selected equation's backward link: the flat equation it was made from, by row.
    ShowFlatEquation(usize),
}

/// **What DAE construction made each equation from** (charter Decision 22), as the sheet
/// shows it: the transformation's summary above the equations, and under the selected
/// equation its input. Built by `App` from `crate::dae_construction::DaeConstruction`
/// and the flat equations' printed text; `None` when no construction trace was captured.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SheetOrigins {
    /// The summary sentences (`DaeConstruction::summary`).
    pub(crate) summary: Vec<String>,
    /// For each equation by index: its origin sentence, and the flat equation it was made
    /// from (row and printed text), when it was made from one.
    pub(crate) per_equation: Vec<(String, Option<(usize, String)>)>,
}

/// The sheet's fixed sentences, shared with the compilation report's (Decision 20).
pub(crate) const NO_SHEET: &str = "(no equation sheet)";
/// See [`NO_SHEET`].
pub(crate) const SHEET_HINT: &str = "Click an equation to see what it was made from and light \
     the source line it was written on.";
/// [`SHEET_HINT`] when the compile recorded no origins: a click still lights the source
/// line, and shows nothing it was made from, so the hint does not promise it.
pub(crate) const SHEET_HINT_NO_ORIGINS: &str =
    "Click an equation to light the source line it was written on.";

/// The hint the sheet shows, on both surfaces: the full one only when origins exist.
pub(crate) fn sheet_hint(origins: Option<&SheetOrigins>) -> &'static str {
    if origins.is_some() {
        SHEET_HINT
    } else {
        SHEET_HINT_NO_ORIGINS
    }
}
/// See [`NO_SHEET`].
pub(crate) const CONNECTOR_NOTE: &str =
    "Every one of these exists because two connectors were joined.";
/// See [`NO_SHEET`].
pub(crate) const VARIABLES_HEADING: &str = "Variable classification";
/// See [`NO_SHEET`].
pub(crate) const WHY_HOVER: &str = "Why the Kind column says what it says. A variable is a \
     state exactly when some equation differentiates it \u{2014} hover a cell for the equation \
     itself.";

/// The sheet's first line: equations and the variable counts.
///
/// Structured families are named beside the equations when there are any: they are
/// listed in the sheet, and "0 continuous equations" alone over ArrayFamily's one
/// family of 8 rows read as an empty system (2026-12-09).
pub(crate) fn header_line(sheet: &EquationSheet) -> String {
    let families = match sheet.n_families {
        0 => String::new(),
        1 => " and 1 structured family".to_owned(),
        n => format!(" and {n} structured families"),
    };
    format!(
        "{} continuous equations{families}   |   {} states, {} algebraics, {} parameters",
        sheet.n_equations, sheet.n_states, sheet.n_algebraics, sheet.n_parameters,
    )
}

/// The other variable counts, when there are any.
pub(crate) fn extras_line(sheet: &EquationSheet) -> Option<String> {
    let extras: Vec<String> = [
        (sheet.n_constants, "constants"),
        (sheet.n_discrete, "discrete"),
        (sheet.n_inputs, "inputs"),
        (sheet.n_outputs, "outputs"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} {what}"))
    .collect();
    (!extras.is_empty()).then(|| extras.join(", "))
}

/// An equation row's hover: its id and origin.
pub(crate) fn equation_hover(eq: &crate::equation_sheet::FormattedEquation) -> String {
    format!("{} \u{2014} {}", eq.rows_label(), &eq.origin)
}

/// The hover on a source line number that links into the sheet.
pub(crate) fn line_link_title(n: usize) -> String {
    format!(
        "Light the {n} DAE equation{} written on this line",
        if n == 1 { "" } else { "s" }
    )
}

/// **What DAE construction made each equation from**, for the sheet: one builder for live
/// HRW and the compilation report. `flat_text` gives a flat equation's printed text by row
/// (Flatten's readable view).
pub(crate) fn sheet_origins(
    construction: &crate::dae_construction::DaeConstruction,
    flat_text: impl Fn(usize) -> Option<String>,
) -> SheetOrigins {
    use crate::dae_construction::EquationSource;
    let per_equation = construction
        .sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let flat = match source {
                EquationSource::FlatEquation { row } => flat_text(*row).map(|text| (*row, text)),
                _ => None,
            };
            (construction.origin_sentence(index), flat)
        })
        .collect();
    SheetOrigins {
        summary: construction.summary(),
        per_equation,
    }
}

/// UTF-16 offset of a byte offset, for the page's painter.
fn utf16(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

/// **The report's form of the sheet** (Decision 20): every sentence the egui pane draws,
/// from the same functions; each equation's lexical colouring
/// (`source_tokens::colour_lines`); and, for each followable name, the identifier tokens
/// egui highlights when it is followed (`source_view::identifier_is`, egui's rule), by
/// equation, as UTF-16 spans.
pub(crate) fn sheet_json(
    sheet: &EquationSheet,
    origins: Option<&SheetOrigins>,
    followable: &[String],
) -> serde_json::Value {
    use serde_json::json;
    let mut follow: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
    let mut family_shown: Option<&'static str> = None;
    let groups: Vec<serde_json::Value> = sheet
        .groups
        .iter()
        .map(|(cat, eqs)| {
            let family = cat
                .family()
                .filter(|f| family_shown != Some(*f))
                .map(|family| {
                    let total: usize = sheet
                        .groups
                        .iter()
                        .filter(|(c, _)| c.family() == Some(family))
                        .map(|(_, e)| e.len())
                        .sum();
                    format!("{family} ({total})")
                });
            family_shown = cat.family();
            let equations: Vec<serde_json::Value> = eqs
                .iter()
                .map(|eq| {
                    for token in crate::modelica_lex::tokenize(&eq.text) {
                        if token.kind != crate::modelica_lex::TokenKind::Identifier {
                            continue;
                        }
                        let slice = &eq.text[token.start..token.end];
                        for name in followable {
                            if crate::source_view::identifier_is(slice, name) {
                                let spans = follow.entry(name.clone()).or_insert_with(|| json!({}));
                                let at = spans
                                    .as_object_mut()
                                    .unwrap()
                                    .entry(eq.index.to_string())
                                    .or_insert_with(|| json!([]));
                                at.as_array_mut().unwrap().push(json!([
                                    utf16(&eq.text, token.start),
                                    utf16(&eq.text, token.end)
                                ]));
                            }
                        }
                    }
                    let origin = origins.and_then(|o| o.per_equation.get(eq.index));
                    json!({
                        "index": eq.index,
                        "text": eq.text,
                        "colours": crate::source_tokens::colours_json(
                            &crate::source_tokens::colour_lines(&eq.text)
                        )[0].clone(),
                        "hover": equation_hover(eq),
                        "source_lines": eq.source_lines,
                        "origin": origin.map(|(sentence, _)| sentence),
                        "flat": origin.and_then(|(_, flat)| flat.as_ref()).map(|(row, text)| json!({
                            "row": row,
                            "text": text,
                            "colours": crate::source_tokens::colours_json(
                                &crate::source_tokens::colour_lines(text)
                            )[0].clone(),
                        })),
                    })
                })
                .collect();
            json!({
                "family": family,
                "family_note": family.as_ref().map(|_| CONNECTOR_NOTE),
                "in_family": cat.family().is_some(),
                "label": format!("{} ({})", cat.label(), eqs.len()),
                "description": cat.description(),
                "equations": equations,
            })
        })
        .collect();
    json!({
        "header": header_line(sheet),
        "extras": extras_line(sheet),
        "hint": sheet_hint(origins),
        "groups": groups,
        "flat_link": FLAT_EQUATION_LINK,
        "variables_heading": VARIABLES_HEADING,
        "columns": ["Name", "Kind", "Why", "Start", "Unit"],
        "why_hover": WHY_HOVER,
        "variables": sheet.variables.iter().map(|v| json!({
            "name": v.name,
            "kind": v.kind,
            "kind_hover": v.kind_explanation(),
            "why": v.why_short(),
            "start": v.start.as_deref().unwrap_or("\u{2014}"),
            "unit": v.unit.as_deref().unwrap_or(""),
        })).collect::<Vec<_>>(),
        "line_links": sheet.source_lines.iter()
            .filter(|l| !l.equation_indices.is_empty())
            .map(|l| json!({
                "line": l.line_number,
                "title": line_link_title(l.equation_indices.len()),
                "equations": l.equation_indices,
            }))
            .collect::<Vec<_>>(),
        "follow": follow,
    })
}

/// The selected equation's link back to its input, in Flatten.
pub(crate) const FLAT_EQUATION_LINK: &str = "\u{2190} this flat equation in Flatten";

/// Draw the equation sheet.
///
/// A click on an equation row selects it, in place. **There is no link to a later stage**
/// (charter Decision 22): the sheet shows what DAE construction made, and a click that went
/// forward to Structural, first unannounced and then as an explicit link, did not help
/// with that. Both went on 2026-12-04.
///
/// `lit` are the equations to light ([`crate::colors::LIT_FILL`]): those written on the
/// source line the reader clicked in the left-hand source (2026-12-04, when that view
/// replaced the Source Map's copy of the source).
pub(crate) fn equation_sheet_ui(
    ui: &mut egui::Ui,
    sheet: Option<&EquationSheet>,
    tracked: Option<&str>,
    highlighted_eq_row: Option<usize>,
    lit: &[usize],
    origins: Option<&SheetOrigins>,
) -> Option<SheetClick> {
    let Some(sheet) = sheet else {
        ui.weak(NO_SHEET);
        return None;
    };

    let mut click = None;

    egui::ScrollArea::both()
        .id_salt("equation_sheet")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(header_line(sheet)).strong());
            if let Some(extras) = extras_line(sheet) {
                ui.weak(extras);
            }

            // What DAE construction made of Flatten's equations is the stage's Summary tab
            // (Doug, 2026-12-04); the sheet is the evidence under it.
            ui.weak(sheet_hint(origins));

            ui.add_space(8.0);

            // **The family heading, drawn once above a contiguous run.** The three
            // `connect`-derived groups share a cause, and rendering them as flat
            // siblings of `Component equations` implied they did not — Doug,
            // 2026-08-13: *"the flow variables are presented as though they create
            // some other kind of equations which are not connection equations."*
            // `cmp_key` keeps the run contiguous, so tracking the previous family
            // is enough; no grouping pass is needed.
            let mut family_shown: Option<&'static str> = None;
            for (cat, eqs) in &sheet.groups {
                ui.add_space(6.0);
                if let Some(family) = cat.family()
                    && family_shown != Some(family)
                {
                    let total: usize = sheet
                        .groups
                        .iter()
                        .filter(|(c, _)| c.family() == Some(family))
                        .map(|(_, e)| e.len())
                        .sum();
                    ui.label(
                        egui::RichText::new(format!("{family} ({total})"))
                            .strong()
                            .size(15.0),
                    );
                    ui.weak(CONNECTOR_NOTE);
                    ui.add_space(2.0);
                }
                family_shown = cat.family();
                // Indented under the family heading when there is one, so the
                // nesting is visible rather than merely asserted.
                let indent = if cat.family().is_some() { 16.0 } else { 0.0 };
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    ui.label(
                        egui::RichText::new(format!("{} ({})", cat.label(), eqs.len())).strong(),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    ui.weak(cat.description());
                });
                ui.add_space(2.0);
                // Equations are Modelica-shaped text, so they get the same
                // syntax colouring as the specimen source view. The tracked
                // identifier is highlighted per token rather than by tinting
                // the whole row — `eq.text.contains(t)` used to match
                // `height` when tracking `h`, and then shade the entire
                // equation rather than the mention within it.
                let modelica = crate::source_view::ModelicaText::new(ui)
                    .tracked(tracked.map(|t| (t, crate::colors::TRACKED_FILL_MEDIUM)));
                for eq in eqs {
                    let selected = highlighted_eq_row == Some(eq.index);
                    let text = modelica.job(&eq.text);
                    let frame = if lit.contains(&eq.index) {
                        egui::Frame::NONE.fill(crate::colors::LIT_FILL)
                    } else {
                        egui::Frame::NONE
                    };
                    frame.show(ui, |ui| {
                        let resp = ui.selectable_label(selected, text);
                        if resp.clicked() {
                            click = Some(SheetClick::Equation(if selected {
                                None
                            } else {
                                Some(eq.index)
                            }));
                        }
                        resp.on_hover_text(equation_hover(eq));
                    });
                    // Under the selected equation, its input: what DAE construction made
                    // it from, and the way back to it.
                    if selected
                        && let Some((sentence, flat)) =
                            origins.and_then(|o| o.per_equation.get(eq.index))
                    {
                        ui.indent(("sheet_origin", eq.index), |ui| {
                            ui.weak(sentence);
                            if let Some((row, text)) = flat {
                                ui.label(modelica.job(text));
                                if ui.link(FLAT_EQUATION_LINK).clicked() {
                                    click = Some(SheetClick::ShowFlatEquation(*row));
                                }
                            }
                        });
                    }
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(egui::RichText::new(VARIABLES_HEADING).strong());
            ui.add_space(2.0);

            egui::Grid::new("var_grid")
                .striped(true)
                .num_columns(5)
                .spacing([12.0, 2.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Name").strong());
                    ui.label(egui::RichText::new("Kind").strong());
                    // **A hover is not a hint.** The first version of this put the
                    // reason behind a tooltip on the Kind cell, and Doug reported
                    // the identical complaint that prompted it: "I don't see what
                    // you've added to enable me to understand why h is a state."
                    // Nothing on screen suggested there was anything to hover.
                    // The column is the hint; the tooltip is the detail.
                    ui.label(egui::RichText::new("Why").strong())
                        .on_hover_text(WHY_HOVER);
                    ui.label(egui::RichText::new("Start").strong());
                    ui.label(egui::RichText::new("Unit").strong());
                    ui.end_row();

                    for v in &sheet.variables {
                        let is_tracked = tracked == Some(v.name.as_str());
                        let mut name_rt = egui::RichText::new(&v.name).monospace();
                        if is_tracked {
                            name_rt = name_rt
                                .strong()
                                .background_color(crate::colors::TRACKED_FILL_MEDIUM);
                        }
                        // Reverse tracking (#37): clicking a variable here
                        // tracks it, and the source view scrolls to its
                        // declaration. Clicking the tracked one again clears
                        // it, matching the source view's toggle behaviour.
                        let resp = ui.add(egui::Label::new(name_rt).sense(egui::Sense::click()));
                        if resp.clicked() {
                            click = Some(SheetClick::Variable(v.name.clone()));
                        }
                        // One vocabulary with every other follow surface, via
                        // the shared helper. Two hand-written variants of
                        // the same sentence drift, and this one still said
                        // "track" after the rename.
                        resp.on_hover_text(crate::follow_hover(&v.name, is_tracked));
                        // **The classification says why it holds.** Doug,
                        // 2026-08-16: "There's no hint provided in the HRW UI
                        // as to why this is a state instead of an algebraic."
                        // Both the short reason and the full sentence are
                        // computed in `equation_sheet`, not here — the paint
                        // path renders strings and decides nothing, so every
                        // claim it makes is unit-testable.
                        let why = v.kind_explanation();
                        let kind_label = ui.label(v.kind);
                        if let Some(text) = &why {
                            kind_label.on_hover_text(text.clone());
                        }

                        // The visible reason. `Sense::hover()` is explicit
                        // because the tooltip is the whole point of the cell and
                        // a bare `ui.label` leaves that to the widget default.
                        let cell =
                            egui::Label::new(egui::RichText::new(v.why_short()).monospace().weak())
                                .sense(egui::Sense::hover());
                        let resp = ui.add(cell);
                        if let Some(text) = &why {
                            resp.on_hover_text(text.clone());
                        }

                        ui.label(v.start.as_deref().unwrap_or("—"));
                        ui.label(v.unit.as_deref().unwrap_or(""));
                        ui.end_row();
                    }
                });
        });

    click
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equation_sheet::{ClassifiedVariable, EquationCategory, FormattedEquation};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn eq(index: usize, text: &str, category: EquationCategory) -> FormattedEquation {
        FormattedEquation {
            index,
            row: index,
            rows: 1,
            structured: false,
            text: text.to_string(),
            origin: "test".to_string(),
            category,
            source_lines: Vec::new(),
        }
    }

    fn var(name: &str, kind: &'static str) -> ClassifiedVariable {
        ClassifiedVariable {
            name: name.to_string(),
            kind,
            unit: None,
            description: None,
            start: None,
            derivative_evidence: None,
        }
    }

    /// A sheet with **two** of the three connector-derived groups, so the family
    /// heading has something to be wrong about.
    fn connector_sheet() -> EquationSheet {
        EquationSheet {
            groups: vec![
                (
                    EquationCategory::Component,
                    vec![eq(0, "der(h) = v", EquationCategory::Component)],
                ),
                (
                    EquationCategory::Connection,
                    vec![
                        eq(1, "p1.v = p2.v", EquationCategory::Connection),
                        eq(2, "p2.v = p3.v", EquationCategory::Connection),
                    ],
                ),
                (
                    EquationCategory::FlowSum,
                    vec![eq(3, "p1.i + p2.i = 0", EquationCategory::FlowSum)],
                ),
            ],
            n_equations: 4,
            variables: vec![var("h", "state"), var("v", "algebraic")],
            n_states: 1,
            n_algebraics: 1,
            ..Default::default()
        }
    }

    /// Render once and return the harness, so a test can query what reached the screen.
    ///
    /// **Sized like a real pane, not like a widget.** The body is a `ScrollArea`, and a
    /// clipped widget stays in the accessibility tree while refusing clicks — the trap
    /// `stage_tabs` recorded, where the failure reads as "the pane did not report the
    /// press".
    fn draw(sheet: EquationSheet) -> Harness<'static, ()> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui(move |ui| {
                equation_sheet_ui(ui, Some(&sheet), None, None, &[], None);
            });
        h.run_steps(2);
        h
    }

    /// The inputs the click tests vary, plus the press the pane reported.
    struct Pane {
        sheet: EquationSheet,
        highlighted: Option<usize>,
        reported: Option<SheetClick>,
    }

    /// **Accumulate the report rather than overwrite it.** egui delivers the press on
    /// one frame and the harness runs several; assigning the return value on every
    /// frame throws the press away on the next one.
    fn click_harness(highlighted: Option<usize>) -> Harness<'static, Pane> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, p: &mut Pane| {
                    let click =
                        equation_sheet_ui(ui, Some(&p.sheet), None, p.highlighted, &[], None);
                    if click.is_some() {
                        p.reported = click;
                    }
                },
                Pane {
                    sheet: connector_sheet(),
                    highlighted,
                    reported: None,
                },
            );
        h.run_steps(2);
        h
    }

    /// **The family heading counts the whole family, not the group under it.**
    ///
    /// Doug, 2026-08-13: the three `connect`-derived groups share a cause, and drawing
    /// them as flat siblings of `Component equations` said they did not. The heading
    /// that fixed it sums *every* group in the family — here 2 potential equalities plus
    /// 1 flow conservation — so a heading that reported its own group's length would say
    /// `(2)` and quietly under-count the connector's contribution to the model.
    #[test]
    fn the_family_heading_totals_every_group_in_the_family() {
        let h = draw(connector_sheet());

        assert!(
            h.query_by_label_contains("Connector equations (3)")
                .is_some(),
            "the family heading must total all three connector-derived equations"
        );
        // Non-vacuity: the children are on screen under it, with their own counts.
        assert!(
            h.query_by_label_contains("Potential equality (2)")
                .is_some(),
            "the child groups must still carry their own labels and counts"
        );
        assert!(
            h.query_by_label_contains("Flow conservation (1)").is_some(),
            "the second child of the family must render too"
        );
    }

    /// **Drawn once above the contiguous run, not once per group.** The render tracks
    /// only the previous family because `cmp_key` keeps the run contiguous; a heading
    /// per group would repeat it and re-imply the separateness it exists to deny.
    #[test]
    fn the_family_heading_is_drawn_once_for_the_whole_run() {
        let h = draw(connector_sheet());

        assert_eq!(
            h.get_all_by_label_contains("Connector equations").count(),
            1,
            "two groups in one family must share a single heading"
        );
    }

    /// **Clicking a row reports the index; clicking the highlighted row reports
    /// `None`.** The toggle is the pane's whole click contract, and it lived in a
    /// local that only `App` could observe.
    #[test]
    fn an_equation_row_reports_its_index_and_toggles_off_when_already_highlighted() {
        for (highlighted, expected) in [(None, Some(2)), (Some(2), None)] {
            let mut h = click_harness(highlighted);
            h.get_by_label_contains("p2.v = p3.v").click();
            h.run_steps(2);

            assert_eq!(
                h.state().reported,
                Some(SheetClick::Equation(expected)),
                "a row highlighted={highlighted:?} must report {expected:?}"
            );
        }
    }

    /// **Clicking a variable name reports the name** — reverse tracking (#37). What
    /// `App` then does with it is policy and stays there.
    #[test]
    fn a_variable_name_reports_itself() {
        let mut h = click_harness(None);
        h.get_by_label("h").click();
        h.run_steps(2);

        assert_eq!(
            h.state().reported,
            Some(SheetClick::Variable("h".to_string())),
            "a click on a variable name must come back as that name"
        );
    }

    /// **No sheet says so**, rather than drawing an empty pane. (The Source Map's test
    /// covered this message until that view went on 2026-12-04.)
    #[test]
    fn no_sheet_says_so() {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(600.0, 400.0))
            .build_ui(|ui| {
                equation_sheet_ui(ui, None, None, None, &[], None);
            });
        h.run_steps(2);
        assert!(h.query_by_label("(no equation sheet)").is_some());
    }

    /// **A selected equation shows what DAE construction made it from**, and its link
    /// back to that input reports the flat equation (charter Decision 22). The summary of
    /// the transformation is drawn above the equations.
    #[test]
    fn a_selected_equation_shows_its_input_and_links_back_to_it() {
        let origins = SheetOrigins {
            summary: vec!["Flatten gave DAE construction 3 equations.".to_owned()],
            per_equation: vec![
                (
                    "Made from flat equation 0:".to_owned(),
                    Some((0, "0 = der(h) - v".to_owned())),
                ),
                (
                    "Made from flat equation 1:".to_owned(),
                    Some((1, "0 = p1.v - p2.v".to_owned())),
                ),
                (
                    "Made from flat equation 2:".to_owned(),
                    Some((2, "0 = p2.v - p3.v".to_owned())),
                ),
                (
                    "Added by DAE construction from the binding of `x`.".to_owned(),
                    None,
                ),
            ],
        };
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                move |ui, p: &mut Pane| {
                    let click = equation_sheet_ui(
                        ui,
                        Some(&p.sheet),
                        None,
                        p.highlighted,
                        &[],
                        Some(&origins),
                    );
                    if click.is_some() {
                        p.reported = click;
                    }
                },
                Pane {
                    sheet: connector_sheet(),
                    highlighted: Some(2),
                    reported: None,
                },
            );
        h.run_steps(2);
        assert!(
            h.query_by_label("Flatten gave DAE construction 3 equations.")
                .is_none(),
            "the narrative is DAE's Summary tab, not the sheet's header (Doug, 2026-12-04)"
        );
        assert!(h.query_by_label("Made from flat equation 2:").is_some());
        assert!(
            h.query_by_label("Made from flat equation 1:").is_none(),
            "only the selected equation shows its input",
        );
        h.get_by_label(FLAT_EQUATION_LINK).click();
        h.run_steps(2);
        assert_eq!(h.state().reported, Some(SheetClick::ShowFlatEquation(2)));
        assert!(
            h.query_by_label(SHEET_HINT).is_some(),
            "with origins, the full hint"
        );
    }

    /// **Without origins the hint promises only what a click does**: it lights the source
    /// line, and there is nothing it was made from to show. The report's hint is the same
    /// function's.
    #[test]
    fn without_origins_the_hint_does_not_promise_them() {
        let h = draw(connector_sheet());
        assert!(h.query_by_label(SHEET_HINT_NO_ORIGINS).is_some());
        assert!(h.query_by_label(SHEET_HINT).is_none());
        assert_eq!(
            sheet_json(&connector_sheet(), None, &[])["hint"],
            SHEET_HINT_NO_ORIGINS
        );
    }
}
