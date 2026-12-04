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
        StageKind::Events => events(value),
        StageKind::SolveLowering => solve_lowering(value),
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

/// **Events: the model's event structure** — recorded by DAE construction and lowered by
/// solve lowering (Events is a tab, not a phase of its own), as the stage publishes it.
fn events(v: &Value) -> Option<Vec<String>> {
    let summary = v.get("summary")?;
    let count = |key: &str| summary[key].as_u64().unwrap_or_default() as usize;
    let mut parts = Vec::new();
    for (key, one, many) in [
        ("relations", "relation", "relations"),
        ("roots", "root surface", "root surfaces"),
        ("conditions", "condition", "conditions"),
        ("time_events", "time event", "time events"),
        ("event_actions", "event action", "event actions"),
        ("clocks", "clock", "clocks"),
        ("previous_values", "previous value", "previous values"),
        ("structured_roots", "structured root", "structured roots"),
        ("terminals", "terminal() use", "terminal() uses"),
        (
            "discrete_real_equations",
            "discrete Real equation",
            "discrete Real equations",
        ),
        (
            "discrete_value_definitions",
            "discrete-value definition",
            "discrete-value definitions",
        ),
    ] {
        let n = count(key);
        if n > 0 {
            parts.push(plural(n, one, many));
        }
    }
    let mut out = Vec::new();
    if parts.is_empty() {
        out.push(
            "No event structure: DAE construction recorded nothing in this model that can \
             trigger an event."
                .to_owned(),
        );
        return Some(out);
    }
    out.push(format!(
        "DAE construction recorded this model's event structure, and solve lowering lowered \
         it: {}.",
        parts.join(", ")
    ));
    for relation in v["relations"].as_array().into_iter().flatten() {
        out.push(format!(
            "Relation {}: `{}`, which can trigger a state event when its truth changes during \
             integration.",
            relation["id"].as_str().unwrap_or("?"),
            relation["expression"].as_str().unwrap_or("?")
        ));
    }
    for action in v["event_actions"].as_array().into_iter().flatten() {
        out.push(format!(
            "Event action ({}): {}, triggered {}{}.",
            action["kind"].as_str().unwrap_or("?"),
            action["detail"].as_str().unwrap_or("?"),
            match action["trigger"].as_str() {
                Some("always") => "at every event".to_owned(),
                Some(t) => format!("by `{t}`"),
                None => "by an unrecorded trigger".to_owned(),
            },
            action["guard"]
                .as_str()
                .map(|g| format!(", when `{g}`"))
                .unwrap_or_default()
        ));
    }
    Some(out)
}

fn len_of(v: &Value) -> usize {
    v.as_array().map_or(0, Vec::len)
}

/// The program count of a lowered `ScalarProgramBlock` (`{programs, ..}`).
fn programs_of(v: &Value) -> usize {
    len_of(&v["programs"])
}

/// The name solve lowering's layout binds to solver-Y index `y`: the binding itself, or
/// an element of an array binding whose shape covers it.
fn y_name(layout: &Value, y: u64) -> String {
    let Some(bindings) = layout["bindings"].as_object() else {
        return format!("y[{y}]");
    };
    for (name, binding) in bindings {
        let Some(start) = binding["Y"]["index"].as_u64() else {
            continue;
        };
        if start == y {
            return name.clone();
        }
        let size: u64 = layout["shapes"][name]
            .as_array()
            .map(|dims| dims.iter().filter_map(Value::as_u64).product())
            .unwrap_or(1);
        if start < y && y < start + size {
            return format!("{name}[{}]", y - start + 1);
        }
    }
    format!("y[{y}]")
}

/// **Solve lowering: the numeric problem it built from the prepared system** — the
/// storage layout, the continuous projection plan, and the initialization, discrete and
/// event sections, as the stage publishes `SolveProblem`.
fn solve_lowering(v: &Value) -> Option<Vec<String>> {
    if let Some(message) = v["error"]["message"].as_str() {
        return Some(vec![format!(
            "Solve lowering produced no problem: {message}."
        )]);
    }
    let layout = &v["layout"];
    let solve_layout = v.get("solve_layout")?;
    let mut out = Vec::new();

    // Storage: y and p, by the role of each storage run, then p's named runtime slots.
    let mut y_roles: Vec<(String, u64)> = Vec::new();
    let mut p_roles: Vec<(String, u64)> = Vec::new();
    for run in solve_layout["variable_storage_runs"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let roles = if run["base"].get("Y").is_some() {
            &mut y_roles
        } else {
            &mut p_roles
        };
        let role = run["role"].as_str().unwrap_or("?").to_owned();
        let n = run["scalar_count"].as_u64().unwrap_or_default();
        match roles.iter_mut().find(|(r, _)| *r == role) {
            Some((_, total)) => *total += n,
            None => roles.push((role, n)),
        }
    }
    let events = &v["events"];
    let optional = |key: &str| u64::from(!solve_layout[key].is_null());
    for (n, one, many) in [
        (
            len_of(&events["condition_memory_parameter_indices"]) as u64,
            "condition memory",
            "condition memories",
        ),
        (
            len_of(&solve_layout["relation_memory_parameter_indices"]) as u64,
            "relation memory",
            "relation memories",
        ),
        (
            len_of(&solve_layout["pre_param_bindings"]) as u64,
            "pre() slot",
            "pre() slots",
        ),
        (
            len_of(&v["clocks"]["activation_parameter_indices"]) as u64,
            "clock activation",
            "clock activations",
        ),
        (
            len_of(&events["delays"]["value_parameter_indices"]) as u64,
            "delay value",
            "delay values",
        ),
        (
            optional("initial_event_parameter_index"),
            "initial-event flag",
            "",
        ),
        (
            optional("terminal_event_parameter_index"),
            "terminal-event flag",
            "",
        ),
        (
            optional("initial_homotopy_parameter_index"),
            "homotopy parameter",
            "",
        ),
    ] {
        if n > 0 {
            p_roles.push((if n == 1 { one } else { many }.to_owned(), n));
        }
    }
    let describe = |total: u64, roles: &[(String, u64)]| {
        let named: u64 = roles.iter().map(|(_, n)| n).sum();
        let mut parts: Vec<String> = roles.iter().map(|(r, n)| format!("{n} {r}")).collect();
        if named != total {
            parts.push(format!("{} unattributed", total.abs_diff(named)));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(" ({})", parts.join(", "))
        }
    };
    let y_total = layout["y_scalars"].as_u64().unwrap_or_default();
    let p_total = solve_layout["compiled_parameter_len"]
        .as_u64()
        .unwrap_or_default();
    out.push(format!(
        "Solve lowering laid the prepared system out for the solver: y holds {}{} and p holds \
         {}{}.",
        plural(y_total as usize, "scalar", "scalars"),
        describe(y_total, &y_roles),
        plural(p_total as usize, "slot", "slots"),
        describe(p_total, &p_roles),
    ));

    // The continuous projection plan.
    let continuous = &v["continuous"];
    let blocks: Vec<&Value> = continuous["algebraic_projection_plan"]["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b.as_object().and_then(|o| o.values().next()))
        .collect();
    if blocks.is_empty() {
        out.push("Its algebraic projection plan is empty.".to_owned());
    } else {
        let single = blocks.iter().filter(|b| len_of(&b["rows"]) == 1).count();
        let mut sentence = format!(
            "Its algebraic projection plan solves in {}:",
            plural(blocks.len(), "block", "blocks")
        );
        let coupled: Vec<String> = blocks
            .iter()
            .filter(|b| len_of(&b["rows"]) > 1)
            .map(|b| {
                let rows = len_of(&b["rows"]);
                match b["tearing"].as_object() {
                    Some(t) => {
                        let tears: Vec<String> = t["tear_y_indices"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_u64)
                            .map(|y| y_name(layout, y))
                            .collect();
                        format!(
                            "a {rows}-row block torn to {} ({}) with {}",
                            plural(tears.len(), "tear variable", "tear variables"),
                            tears.join(", "),
                            plural(len_of(&t["causal_steps"]), "causal step", "causal steps"),
                        )
                    }
                    None => format!("a {rows}-row block solved by dense Newton over every unknown"),
                }
            })
            .collect();
        let mut parts = Vec::new();
        if single > 0 {
            parts.push(format!("{single} single-row"));
        }
        parts.extend(coupled);
        sentence.push(' ');
        sentence.push_str(&match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{}; and {last}", rest.join("; ")),
            _ => parts.join(""),
        });
        sentence.push('.');
        out.push(sentence);
    }
    let manifold = len_of(&continuous["manifold_projection_plan"]["blocks"]);
    if manifold > 0 {
        out.push(format!(
            "It keeps {} projecting accepted steps onto the retained manifold residual.",
            plural(manifold, "manifold block", "manifold blocks")
        ));
    }

    // Initialization, discrete and events, as counts of what was lowered.
    let initialization = &v["initialization"];
    out.push(format!(
        "Initialization: {} and {}.",
        plural(
            len_of(&initialization["row_roles"]),
            "residual row",
            "residual rows"
        ),
        plural(
            len_of(&initialization["update_targets"]),
            "explicit update",
            "explicit updates"
        ),
    ));
    let discrete = &v["discrete"];
    let discrete_parts: Vec<String> = [
        (
            len_of(&discrete["update_targets"]),
            "discrete update",
            "discrete updates",
        ),
        (
            len_of(&discrete["guarded_assignments"]),
            "guarded assignment",
            "guarded assignments",
        ),
        (
            len_of(&discrete["runtime_assignment_targets"]),
            "runtime assignment",
            "runtime assignments",
        ),
        (
            len_of(&discrete["post_commit_assignment_targets"]),
            "post-commit assignment",
            "post-commit assignments",
        ),
        (
            len_of(&discrete["event_transactions"]),
            "event transaction",
            "event transactions",
        ),
        (
            len_of(&discrete["clock_partition_order"]),
            "clock partition",
            "clock partitions",
        ),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| plural(n, one, many))
    .collect();
    out.push(if discrete_parts.is_empty() {
        "Discrete: nothing lowered.".to_owned()
    } else {
        format!("Discrete: {}.", discrete_parts.join(", "))
    });
    let mut action_kinds: Vec<(String, usize)> = Vec::new();
    for action in events["actions"].as_array().into_iter().flatten() {
        let kind = action["kind"].as_str().unwrap_or("?").to_owned();
        match action_kinds.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => action_kinds.push((kind, 1)),
        }
    }
    let mut event_parts: Vec<String> = [
        (
            programs_of(&events["root_conditions"]),
            "root-condition program",
            "root-condition programs",
        ),
        (
            len_of(&events["scheduled_time_events"]),
            "scheduled time event",
            "scheduled time events",
        ),
        (
            len_of(&events["dynamic_time_event_names"]),
            "dynamic time event",
            "dynamic time events",
        ),
        (
            programs_of(&events["action_conditions"]),
            "action-condition program",
            "action-condition programs",
        ),
        (
            programs_of(&events["delays"]["source_rhs"]),
            "delay",
            "delays",
        ),
        (
            len_of(&v["clocks"]["periodic_event_schedules"]),
            "periodic clock schedule",
            "periodic clock schedules",
        ),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| plural(n, one, many))
    .collect();
    if !action_kinds.is_empty() {
        let kinds: Vec<String> = action_kinds
            .iter()
            .map(|(k, n)| format!("{n} {k}"))
            .collect();
        event_parts.push(format!(
            "{} ({})",
            plural(len_of(&events["actions"]), "action", "actions"),
            kinds.join(", ")
        ));
    }
    if events["has_terminal_event"].as_bool() == Some(true) {
        event_parts.push("a terminal event".to_owned());
    }
    out.push(if event_parts.is_empty() {
        "Events: nothing lowered.".to_owned()
    } else {
        format!("Events: {}.", event_parts.join(", "))
    });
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

    /// **Events names its structure, each relation and each action** — the BouncingBall
    /// case — and says so when there is none.
    #[test]
    fn events_names_the_structure_relations_and_actions() {
        let v = json!({
            "summary": { "relations": 1, "roots": 1, "conditions": 1, "event_actions": 1 },
            "relations": [{ "id": "r[0]", "expression": "h <= 0" }],
            "event_actions": [{ "kind": "reinitialize", "detail": "v := -(e*pre(v))",
                                "trigger": "h <= 0", "guard": "h <= 0" }],
        });
        let s = for_stage(StageKind::Events, Some(&v)).unwrap().join("\n");
        assert!(
            s.contains("lowered it: 1 relation, 1 root surface, 1 condition, 1 event action."),
            "{s}"
        );
        assert!(s.contains("Relation r[0]: `h <= 0`"), "{s}");
        assert!(s.contains("Event action (reinitialize): v := -(e*pre(v)), triggered by `h <= 0`, when `h <= 0`."), "{s}");
        let none = json!({ "summary": {}, "relations": [], "event_actions": [] });
        let s = for_stage(StageKind::Events, Some(&none))
            .unwrap()
            .join("\n");
        assert!(s.contains("No event structure"), "{s}");
    }

    /// **Solve lowering states its layout by role, names each coupled block's tear
    /// variables, and counts what each section lowered** — a Drivetrain-shaped record.
    #[test]
    fn solve_lowering_states_layout_blocks_and_sections() {
        let v = json!({
            "layout": { "y_scalars": 5, "bindings": {
                "$state_coordinates": { "Y": { "index": 0 } }, "a": { "Y": { "index": 2 } },
                "b": { "Y": { "index": 3 } }, "c": { "Y": { "index": 4 } }, "k": { "P": { "index": 0 } } },
                "shapes": { "$state_coordinates": [2] } },
            "solve_layout": {
                "variable_storage_runs": [
                    { "base": { "Y": {} }, "role": "State", "scalar_count": 2 },
                    { "base": { "Y": {} }, "role": "Algebraic", "scalar_count": 3 },
                    { "base": { "P": {} }, "role": "Parameter", "scalar_count": 1 } ],
                "compiled_parameter_len": 3, "relation_memory_parameter_indices": [1],
                "initial_event_parameter_index": 2, "terminal_event_parameter_index": null,
                "initial_homotopy_parameter_index": null, "pre_param_bindings": [] },
            "continuous": { "algebraic_projection_plan": { "blocks": [
                { "Explicit": { "rows": [0], "tearing": null } },
                { "Explicit": { "rows": [1, 2], "tearing": {
                    "tear_y_indices": [1], "causal_steps": [{}] } } } ] },
                "manifold_projection_plan": { "blocks": [] } },
            "initialization": { "row_roles": [], "update_targets": [{}] },
            "discrete": {},
            "events": { "condition_memory_parameter_indices": [],
                        "root_conditions": { "programs": [[]] },
                        "action_conditions": { "programs": [[]] },
                        "actions": [{ "kind": "Assert" }], "delays": {} },
            "clocks": {},
        });
        let s = for_stage(StageKind::SolveLowering, Some(&v))
            .unwrap()
            .join("\n");
        assert!(s.contains("y holds 5 scalars (2 State, 3 Algebraic) and p holds 3 slots (1 Parameter, 1 relation memory, 1 initial-event flag)."), "{s}");
        assert!(s.contains("solves in 2 blocks: 1 single-row; and a 2-row block torn to 1 tear variable ($state_coordinates[2]) with 1 causal step."), "{s}");
        assert!(
            s.contains("Initialization: 0 residual rows and 1 explicit update."),
            "{s}"
        );
        assert!(s.contains("Discrete: nothing lowered."), "{s}");
        assert!(
            s.contains(
                "Events: 1 root-condition program, 1 action-condition program, 1 action (1 Assert)."
            ),
            "{s}"
        );
        let refused = json!({ "error": { "message": "structurally singular" } });
        let s = for_stage(StageKind::SolveLowering, Some(&refused))
            .unwrap()
            .join("\n");
        assert!(
            s.contains("produced no problem: structurally singular."),
            "{s}"
        );
    }

    /// **Every specimen's real Solve lowering record is fully attributed**: each y scalar
    /// and p slot the compile laid out falls under a role or named slot this summary
    /// knows, so no count in the sentence is a remainder HRW guessed at.
    #[test]
    fn every_specimen_layout_is_fully_attributed() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/specimen-notebook");
        let mut seen = 0;
        for entry in std::fs::read_dir(&root).unwrap().flatten() {
            let path = entry.path().join("trace/solve_lowering.json");
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let v: Value = serde_json::from_str(&text).unwrap();
            let s = for_stage(StageKind::SolveLowering, Some(&v))
                .unwrap()
                .join("\n");
            println!("{}:\n{s}\n", entry.file_name().to_string_lossy());
            assert!(!s.contains("unattributed"), "{}: {s}", path.display());
            assert!(!s.contains("y["), "{}: {s}", path.display());
            seen += 1;
        }
        assert!(seen > 20, "only {seen} specimen records found");
    }

    #[test]
    fn a_stage_without_a_summary_draws_none() {
        assert!(for_stage(StageKind::Parse, Some(&json!({}))).is_none());
    }
}
