//! The **equation sheet** pane — the flattened model's equations and its
//! variable classification, rendered from [`crate::equation_sheet::EquationSheet`].
//!
//! Split out of the egui window's `app.rs` (see `docs/app-split-plan.md`; that window
//! was deleted on 2026-12-11). What is here is the sheet's words and its page data
//! ([`sheet_json`]); the GPUI window draws the sheet from that data
//! (`hrw/gpui/src/views/sheet.rs`), and so does the compilation report.

use crate::equation_sheet::EquationSheet;

/// **What DAE construction made each equation from** (charter Decision 22), as the sheet
/// shows it: the transformation's summary above the equations, and under the selected
/// equation its input. Built by [`sheet_origins`] from `crate::dae_construction::DaeConstruction`
/// and the flat equations' printed text; `None` when no construction trace was captured.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SheetOrigins {
    /// The summary sentences (`DaeConstruction::summary`).
    pub(crate) summary: Vec<String>,
    /// For each equation by index: its origin sentence, and the flat equation it was made
    /// from (row and printed text), when it was made from one.
    pub(crate) per_equation: Vec<(String, Option<(usize, String)>)>,
}

/// A fixed sentence of the sheet, the same in the window and the compilation report.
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
/// A fixed sentence of the sheet, the same in the window and the compilation report.
pub(crate) const CONNECTOR_NOTE: &str =
    "Every one of these exists because two connectors were joined.";
/// A fixed sentence of the sheet, the same in the window and the compilation report.
pub(crate) const VARIABLES_HEADING: &str = "Variable classification";
/// A fixed sentence of the sheet, the same in the window and the compilation report.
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

/// **The report's form of the sheet** (Decision 20): every sentence the sheet shows,
/// from the same functions; each equation's lexical colouring
/// (`source_tokens::colour_lines`); and, for each followable name, the identifier tokens
/// highlighted when it is followed (`source_view::identifier_is`, the rule the window's
/// `source_view::name_ranges` also uses), by equation, as UTF-16 spans.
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
                            // A snippet, not a file: the lexer colours it.
                            &crate::source_tokens::colour_lines(&eq.text, None)
                        )[0].clone(),
                        "hover": equation_hover(eq),
                        "source_lines": eq.source_lines,
                        "origin": origin.map(|(sentence, _)| sentence),
                        "flat": origin.and_then(|(_, flat)| flat.as_ref()).map(|(row, text)| json!({
                            "row": row,
                            "text": text,
                            "colours": crate::source_tokens::colours_json(
                                &crate::source_tokens::colour_lines(text, None)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equation_sheet::{ClassifiedVariable, EquationCategory, FormattedEquation};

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

    /// **The family heading counts the whole family, once, above its first group.** The
    /// `connect`-derived groups share a cause (Doug, 2026-08-13), and a heading with its
    /// own group's count would say 2 and under-count what the connectors contribute.
    #[test]
    fn the_family_heading_totals_every_group_in_the_family() {
        let sheet = sheet_json(&connector_sheet(), None, &[]);
        let groups = sheet["groups"].as_array().expect("groups");
        let families: Vec<&str> = groups.iter().filter_map(|g| g["family"].as_str()).collect();
        assert_eq!(families, ["Connector equations (3)"]);
        assert!(groups[1]["family"].is_string(), "above the first of them");
        let headings: Vec<&str> = groups.iter().filter_map(|g| g["label"].as_str()).collect();
        assert!(
            headings
                .iter()
                .any(|h| h.contains("Potential equality (2)")),
            "{headings:?}"
        );
        assert!(
            headings.iter().any(|h| h.contains("Flow conservation (1)")),
            "{headings:?}"
        );
    }

    /// **Without origins the hint promises only what a click does**: it lights the source
    /// line, and there is nothing it was made from to show.
    #[test]
    fn without_origins_the_hint_does_not_promise_them() {
        assert_eq!(
            sheet_json(&connector_sheet(), None, &[])["hint"],
            SHEET_HINT_NO_ORIGINS
        );
    }
}
