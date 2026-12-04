//! **A transformation summary above a tree-only stage's tree** (charter Decision 22): what
//! the stage did, in a few sentences, as aggregates over the stage's own record (Decision
//! 21). Computed once here and drawn by live HRW above the tree and by the report at the
//! top of the stage (Decision 20).
//!
//! The stages with readable views of their own (Instantiate, Flatten, DAE, Simplify,
//! Structural, Index reduction) state their transformation there; this module serves the
//! rest, one function per stage, each reading only what the stage publishes. A stage with
//! no function here draws its tree as before.

use serde_json::Value;

use crate::worker::StageKind;

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}

/// The summary for one stage's value, if this module has one for that stage.
pub fn for_stage(kind: StageKind, value: Option<&Value>) -> Option<Vec<String>> {
    let value = value?;
    match kind {
        StageKind::Initialization => initialization(value),
        _ => None,
    }
}

/// **Initialization: the plan solve lowering lowered for the initial instant** (MLS §8.6),
/// as the stage publishes it from `SolveProblem::initialization`.
fn initialization(v: &Value) -> Option<Vec<String>> {
    let rows = v["rows"].as_array()?;
    let unknowns = names(&v["unknowns"]);
    let assignments = names(&v["update_targets"]);
    let given = names(&v["given_states"]);
    let manifold = v["manifold_rows"].as_u64().unwrap_or_default() as usize;
    let mut out = Vec::new();
    if rows.is_empty() {
        out.push(format!(
            "Initialization's plan, as solve lowering lowered it, has no residual row: it \
             solves nothing at the initial instant{}.",
            if assignments.is_empty() {
                String::new()
            } else {
                format!(
                    ", and evaluates {} ({})",
                    plural(
                        assignments.len(),
                        "explicit assignment",
                        "explicit assignments"
                    ),
                    assignments.join(", ")
                )
            }
        ));
    } else {
        let roles: Vec<String> = v["summary"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                format!(
                    "{} {}",
                    r["rows"].as_u64().unwrap_or_default(),
                    r["role"].as_str().unwrap_or("?")
                )
            })
            .collect();
        out.push(format!(
            "Initialization's plan, as solve lowering lowered it, has {} ({}), solved for {}.",
            plural(rows.len(), "residual row", "residual rows"),
            roles.join(", "),
            if unknowns.is_empty() {
                "no unknown".to_owned()
            } else {
                unknowns.join(", ")
            }
        ));
        if !assignments.is_empty() {
            out.push(format!(
                "It also evaluates {} ({}).",
                plural(
                    assignments.len(),
                    "explicit assignment",
                    "explicit assignments"
                ),
                assignments.join(", ")
            ));
        }
        for row in rows {
            let at = &row["at"];
            let place = match (at["file"].as_str(), at["line"].as_u64()) {
                (Some(file), Some(line)) => format!(
                    " \u{2014} `{}` ({}, line {line})",
                    at["excerpt"].as_str().unwrap_or_default(),
                    file.rsplit('/').next().unwrap_or(file)
                ),
                _ => String::new(),
            };
            out.push(format!(
                "Row {} ({}){}{}.",
                row["row"].as_u64().unwrap_or_default(),
                row["role"].as_str().unwrap_or("?"),
                row["solves"]
                    .as_str()
                    .map(|s| format!(" solves {s}"))
                    .unwrap_or_default(),
                place
            ));
        }
    }
    if !given.is_empty() {
        out.push(format!(
            "{} given by a fixed start that nothing else writes: {}.",
            plural(given.len(), "state is", "states are"),
            given.join(", ")
        ));
    }
    if manifold > 0 {
        out.push(format!(
            "{} at the end of the residual {} retained manifold rows.",
            plural(manifold, "row", "rows"),
            if manifold == 1 { "is a" } else { "are" }
        ));
    }
    out.push(
        "Values this plan does not determine, such as states without a fixed start and the \
         algebraics that follow from them, are settled at run time, outside this plan."
            .to_owned(),
    );
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// **An empty plan says it solves nothing, and names what it evaluates** — the
    /// Drivetrain case: no residual row, one explicit assignment.
    #[test]
    fn an_empty_plan_says_it_solves_nothing() {
        let v = json!({ "rows": [], "summary": [], "unknowns": [], "given_states": [],
                        "manifold_rows": 0, "update_targets": ["R.T"] });
        let s = for_stage(StageKind::Initialization, Some(&v))
            .unwrap()
            .join("\n");
        assert!(s.contains("has no residual row: it solves nothing at the initial instant, and evaluates 1 explicit assignment (R.T)"), "{s}");
        assert!(s.contains("settled at run time, outside this plan"), "{s}");
    }

    /// **A plan with rows names each row's role, what it solves and where it was written.**
    #[test]
    fn a_plan_with_rows_names_each_row() {
        let v = json!({
            "rows": [
                { "row": 0, "role": "Solved", "solves": "C.v",
                  "at": { "file": "hrw/specimens/OverInitRc.mo", "line": 13, "excerpt": "C.v = 0" } },
                { "row": 1, "role": "SurplusAlgebraicCheck", "solves": null, "at": null },
            ],
            "summary": [{ "role": "Solved", "rows": 1 }, { "role": "SurplusAlgebraicCheck", "rows": 1 }],
            "unknowns": ["C.v"], "given_states": [], "manifold_rows": 0, "update_targets": [],
        });
        let s = for_stage(StageKind::Initialization, Some(&v))
            .unwrap()
            .join("\n");
        assert!(
            s.contains("has 2 residual rows (1 Solved, 1 SurplusAlgebraicCheck), solved for C.v"),
            "{s}"
        );
        assert!(
            s.contains("Row 0 (Solved) solves C.v \u{2014} `C.v = 0` (OverInitRc.mo, line 13)."),
            "{s}"
        );
        assert!(s.contains("Row 1 (SurplusAlgebraicCheck)."), "{s}");
    }

    #[test]
    fn a_stage_without_a_summary_draws_none() {
        assert!(for_stage(StageKind::Parse, Some(&json!({}))).is_none());
    }
}
