//! **What went wrong, as a list of things to draw.** A stage that refused leaves an
//! `error` object in its value; [`blocks`] turns it into headings, facts and diagnostics.
//! The GPUI window (`hrw/gpui/src/window/stage.rs`) draws this list; until 2026-12-11 the
//! egui window drew it too, so the two could not describe one failure differently.
//!
//! Nothing is synthesised: a key the compiler did not write makes no block.

use serde_json::Value;

use crate::worker::{Stage, StageBundle, StageKind};

/// One thing to draw, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(String),
    /// The compiler's own message.
    Message(String),
    /// A named value. `code`: it is a name or a number from the model. `alarming`: it is
    /// the failure itself.
    Fact {
        label: &'static str,
        value: String,
        code: bool,
        alarming: bool,
    },
    Text(String),
    Diagnostic {
        severity: String,
        is_error: bool,
        code: Option<String>,
        message: String,
        notes: Vec<String>,
    },
    /// A title and the names under it.
    List {
        title: String,
        items: Vec<String>,
    },
    /// What to do about it, last.
    Guidance(String),
}

/// A stage's `error`, when it has one to explain: present, and the stage's outcome says
/// it is an error rather than a step the compiler recovered from silently.
pub fn error_of(stage: &Stage) -> Option<&Value> {
    if !stage.note_is_error() {
        return None;
    }
    stage.value.as_ref()?.get("error")
}

/// Does this stage's value carry anything besides its error payload?
///
/// **The question that decides "beside" from "instead of"**, split out of the pane so it
/// can be asserted without painting: `true` means a real IR is present and the summary
/// folds above it, `false` means the value *is* the error and the summary fills the pane.
///
/// A stage with no value at all answers `false` — there is nothing to draw beside.
pub fn has_content_beside_the_error(stage: &Stage) -> bool {
    stage
        .value
        .as_ref()
        .and_then(Value::as_object)
        .is_some_and(|o| o.keys().any(|k| k != "error"))
}

/// Everything to say about `error`, which `stage` left behind.
pub fn blocks(error: &Value, stage: StageKind) -> Vec<Block> {
    let text = |key: &str| error.get(key).and_then(Value::as_str);
    let fact = |label, value: String, code| Block::Fact {
        label,
        value,
        code,
        alarming: false,
    };
    let kind = text("kind").unwrap_or("error");
    let singular = kind == "singular";
    let mut out = vec![Block::Heading(match (singular, stage) {
        (true, StageKind::Initialization) => "Initialization singularity".to_owned(),
        (true, StageKind::IndexReduction) => "Still singular after index reduction".to_owned(),
        (true, _) => "Structural singularity".to_owned(),
        (false, _) => format!("{} error", stage.name()),
    })];
    // The counts below tell a singular system's story; its raw message repeats them at
    // length.
    if !singular {
        let message = text("message").unwrap_or("(unknown error)");
        out.push(Block::Message(message.to_owned()));
    }
    if let Some(code) = text("error_code") {
        out.push(fact("Error code", code.to_owned(), true));
    }
    if let Some(detail) = text("detail") {
        out.push(Block::Text(detail.to_owned()));
    }
    if kind == "mass_matrix" {
        if let Some(name) = text("state_name") {
            out.push(fact("State variable", name.to_owned(), true));
        }
        if let Some(row) = error.get("row").and_then(Value::as_u64) {
            out.push(fact("Matrix row", row.to_string(), false));
        }
        if let Some(reason) = text("reason") {
            out.push(fact("Reason", reason.to_owned(), false));
        }
    }
    if kind == "evaluation"
        && let Some(context) = text("context")
    {
        out.push(fact("Context", context.to_owned(), false));
    }
    let diagnostics = error.get("diagnostics").and_then(Value::as_array);
    if let Some(found) = diagnostics.filter(|d| !d.is_empty()) {
        out.push(Block::List {
            title: format!("Diagnostics ({})", found.len()),
            items: Vec::new(),
        });
        out.extend(found.iter().map(diagnostic));
    }
    if singular {
        out.extend(singularity(error));
    }
    if let Some(guidance) = text("guidance") {
        out.push(Block::Guidance(guidance.to_owned()));
    }
    out
}

/// **The source lines a model's trouble comes from**, with why: the unknowns no equation
/// determines, when index reduction could not rescue the system either. `(line, reason)`.
///
/// A model that is only high-index (its Structural tab says singular, and index reduction
/// then succeeds) is a good model, and none of its lines is blamed.
pub fn blamed_lines(stages: &StageBundle) -> Vec<(u32, String)> {
    let error = |stage: &Stage| stage.value.as_ref().and_then(|v| v.get("error")).cloned();
    if error(&stages.structural).is_none() {
        return Vec::new();
    }
    let Some(error) = error(&stages.index_reduction) else {
        return Vec::new();
    };
    let places = error
        .get("unmatched_unknown_locations")
        .and_then(Value::as_array);
    places
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            // No place in the source means a variable the compiler made. There is no line
            // to blame, and inventing one would be worse than silence.
            let line = entry.pointer("/location/line").and_then(Value::as_u64)?;
            let unknown = entry.get("unknown").and_then(Value::as_str).unwrap_or("?");
            let why = format!(
                "No equation determines `{unknown}`, and index reduction could not fix it \
                 \u{2014} this model is ill-posed, not merely high-index. See the Structural and \
                 Index Reduction tabs."
            );
            Some((line as u32, why))
        })
        .collect()
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}

fn diagnostic(d: &Value) -> Block {
    let text = |key: &str| d.get(key).and_then(Value::as_str);
    let severity = text("severity").unwrap_or("Error").to_owned();
    Block::Diagnostic {
        is_error: severity.contains("Error"),
        severity,
        code: text("code").map(str::to_owned),
        message: text("message").unwrap_or_default().to_owned(),
        notes: names(&d["notes"]),
    }
}

/// The four counts, **all or none**: from three of them a reader would work out the
/// fourth, and a number HRW did not get from Rumoca must not appear to come from it.
fn singularity(error: &Value) -> Vec<Block> {
    let count = |key: &str| error[key].as_u64();
    let (Some(equations), Some(unknowns), Some(matched), Some(deficiency)) = (
        count("n_equations"),
        count("n_unknowns"),
        count("n_matched"),
        count("rank_deficiency"),
    ) else {
        return Vec::new();
    };
    let fact = |label, n: u64, alarming| Block::Fact {
        label,
        value: n.to_string(),
        code: false,
        alarming,
    };
    let mut out = vec![
        fact("Equations", equations, false),
        fact("Unknowns", unknowns, false),
        fact("Matched", matched, false),
        fact("Rank deficiency", deficiency, true),
    ];
    for (title, key) in [
        ("Unmatched equations", "unmatched_equations"),
        ("Unmatched unknowns", "unmatched_unknowns"),
    ] {
        let items = names(&error[key]);
        if !items.is_empty() {
            out.push(Block::List {
                title: title.to_owned(),
                items,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn heading(error: &Value, stage: StageKind) -> String {
        match blocks(error, stage).remove(0) {
            Block::Heading(text) => text,
            other => panic!("the first block is {other:?}"),
        }
    }

    /// *Singular* is a different failure in each stage, and is named for it.
    #[test]
    fn a_singularity_is_named_for_its_stage() {
        let error = json!({ "kind": "singular" });
        for (stage, says) in [
            (StageKind::Structural, "Structural singularity"),
            (StageKind::Initialization, "Initialization singularity"),
            (
                StageKind::IndexReduction,
                "Still singular after index reduction",
            ),
        ] {
            assert_eq!(heading(&error, stage), says);
        }
        assert_eq!(heading(&json!({}), StageKind::Flatten), "Flatten error");
    }

    /// Three of a singularity's four counts invite the reader to work out the fourth,
    /// which would be a number the compiler never gave: all four, or none.
    #[test]
    fn the_four_counts_come_together_or_not_at_all() {
        let mut error = json!({
            "kind": "singular", "n_equations": 5, "n_unknowns": 6, "n_matched": 5,
            "rank_deficiency": 1,
        });
        let labels = |error: &Value| -> Vec<&'static str> {
            let label = |b| match b {
                Block::Fact { label, .. } => Some(label),
                _ => None,
            };
            let all = blocks(error, StageKind::Structural);
            all.into_iter().filter_map(label).collect()
        };
        let whole = labels(&error);
        for label in ["Equations", "Unknowns", "Matched", "Rank deficiency"] {
            assert!(whole.contains(&label), "{label}: {whole:?}");
        }
        error
            .as_object_mut()
            .expect("an object")
            .remove("rank_deficiency");
        assert_eq!(labels(&error), [""; 0]);
    }

    /// What the compiler did not write makes no block.
    #[test]
    fn nothing_is_made_up() {
        let error = json!({ "kind": "typecheck", "message": "unknown component `x`" });
        assert_eq!(
            blocks(&error, StageKind::Flatten),
            [
                Block::Heading("Flatten error".to_owned()),
                Block::Message("unknown component `x`".to_owned()),
            ]
        );
    }

    /// Only a stage that has an error to explain is explained.
    #[test]
    fn a_stage_without_an_error_has_none_to_show() {
        let failed = Stage::err_with_details(json!({ "kind": "singular" }), "boom");
        assert!(error_of(&failed).is_some());
        assert!(!has_content_beside_the_error(&failed));
        assert!(error_of(&Stage::ok(json!({ "blocks": [] }))).is_none());
        assert!(error_of(&Stage::default()).is_none());
    }

    /// A model index reduction made solvable is a good model, and no line of it is blamed.
    #[test]
    fn only_a_model_beyond_rescue_is_blamed() {
        let mut stages = StageBundle {
            structural: Stage::ok(json!({ "error": { "kind": "singular" } })),
            index_reduction: Stage::ok(json!({ "blocks": [] })),
            ..Default::default()
        };
        assert_eq!(blamed_lines(&stages), []);
        stages.index_reduction = Stage::ok(json!({ "error": {
            "kind": "singular",
            "unmatched_unknown_locations": [
                { "unknown": "gnd.p.i", "location": { "line": 9 } },
            ],
        }}));
        let blamed = blamed_lines(&stages);
        assert_eq!(blamed.len(), 1);
        assert!(
            blamed[0].0 == 9 && blamed[0].1.contains("ill-posed"),
            "{blamed:?}"
        );
    }

    /// The predicate that decides between the two panes above, asserted without painting.
    #[test]
    fn only_a_value_with_more_than_an_error_has_content_beside_it() {
        assert!(
            has_content_beside_the_error(&Stage::recovered(
                json!({ "error": {}, "equations": [] }),
                "flagged",
            )),
            "an IR alongside the error is content to draw beside it",
        );
        assert!(
            !has_content_beside_the_error(&Stage::err_with_details(json!({}), "failed")),
            "a value that is only the error is not",
        );
        assert!(
            !has_content_beside_the_error(&Stage::info("did not run")),
            "and a stage with no value at all has nothing to draw beside",
        );
    }
}
