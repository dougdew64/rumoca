//! **A transformation summary above a tree-only stage's tree** (charter Decision 22): what
//! the stage did, in a few sentences, as aggregates over the stage's own record (Decision
//! 21). Computed once here and drawn by live HRW above the tree and by the report at the
//! top of the stage (Decision 20).
//!
//! Every stage's Summary tab draws these (Doug, 2026-12-04), except DAE (DAE
//! construction's summary), Simplify (its view's), and Structural and Index reduction
//! (their views'): one function per stage, each reading only what the stage publishes
//! and, where the transformation is best stated as a change, the record of the stage it
//! was handed (`input_of`). A stage with no function here has no Summary tab.

use serde_json::Value;

use crate::worker::{StageBundle, StageKind};

/// `n` and its noun, singular for one: `plural(1, "block", "blocks")` is "1 block". The
/// summaries' one counting helper (`index_reduction_view` uses it too).
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}

/// The stage whose record a stage's summary compares against: the tree that stage was
/// handed, when the transformation is best stated as what changed in it.
fn input_of(kind: StageKind) -> Option<StageKind> {
    match kind {
        StageKind::Resolve => Some(StageKind::Parse),
        StageKind::Flatten => Some(StageKind::Typecheck),
        StageKind::Typecheck => Some(StageKind::Instantiate),
        _ => None,
    }
}

/// The summary for one stage of a compile, if this module has one for that stage.
pub fn for_stage(kind: StageKind, stages: &StageBundle) -> Option<Vec<String>> {
    if kind == StageKind::Simulation {
        return None;
    }
    let input = input_of(kind).and_then(|input| stages.get(input).value.as_ref());
    summarise(kind, stages.get(kind).value.as_ref(), input)
}

/// The summary for one stage's value, given the record of the stage it was handed
/// ([`input_of`]) where it has one.
fn summarise(kind: StageKind, value: Option<&Value>, input: Option<&Value>) -> Option<Vec<String>> {
    let value = value?;
    match kind {
        StageKind::Parse => parse(value),
        StageKind::Instantiate => instantiate(value),
        StageKind::Flatten => flatten(value, input),
        StageKind::Resolve => resolve(value, input),
        StageKind::Typecheck => typecheck(value, input),
        StageKind::Initialization => initialization(value),
        StageKind::Events => events(value),
        StageKind::SolveLowering => solve_lowering(value),
        _ => None,
    }
}

/// Whether a stage's record carries Rumoca's refusal. Summaries state *that* a stage
/// refused and leave *why* to the error the stage shows beside them (live HRW's error
/// summary, the report's note and tree), so the diagnostic is never drawn twice.
fn refused(v: &Value) -> bool {
    v.get("error").is_some()
}

fn object_len(v: &Value) -> usize {
    v.as_object().map_or(0, serde_json::Map::len)
}

/// **Parse: the classes it read from the document**, as the session's parse publishes
/// its tree.
fn parse(v: &Value) -> Option<Vec<String>> {
    if refused(v) {
        return Some(vec![
            "Parse refused the document; its diagnostic is shown with the stage.".to_owned(),
        ]);
    }
    let classes = v["classes"].as_object()?;
    let mut out = vec![format!(
        "Parse read the document into {}{}.",
        plural(classes.len(), "top-level class", "top-level classes"),
        v["within"]
            .as_str()
            .map(|w| format!(", within {w}"))
            .unwrap_or_default()
    )];
    for (name, class) in classes {
        let mut parts = vec![
            plural(object_len(&class["components"]), "component", "components"),
            plural(len_of(&class["equations"]), "equation", "equations"),
        ];
        for (key, one, many) in [
            ("initial_equations", "initial equation", "initial equations"),
            ("algorithms", "algorithm section", "algorithm sections"),
            (
                "initial_algorithms",
                "initial algorithm section",
                "initial algorithm sections",
            ),
            ("extends", "extends clause", "extends clauses"),
            ("imports", "import", "imports"),
        ] {
            let n = len_of(&class[key]);
            if n > 0 {
                parts.push(plural(n, one, many));
            }
        }
        let nested = object_len(&class["classes"]);
        if nested > 0 {
            parts.push(plural(nested, "nested class", "nested classes"));
        }
        out.push(format!(
            "{} {name}: {}.",
            class["class_type_token"]["text"]
                .as_str()
                .unwrap_or("class"),
            parts.join(", ")
        ));
    }
    Some(out)
}

/// What resolution fills in on a class tree: DefIds on classes and components, each
/// component's type bound to a definition, and binders on iteration indices.
#[derive(Default)]
struct Resolved {
    classes: usize,
    classes_with_def: usize,
    components: usize,
    components_with_def: usize,
    types_bound: usize,
    binders: usize,
}

fn resolved(class: &Value, into: &mut Resolved) {
    into.classes += 1;
    into.classes_with_def += usize::from(!class["def_id"].is_null());
    for component in class["components"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, c)| c)
    {
        into.components += 1;
        into.components_with_def += usize::from(!component["def_id"].is_null());
        into.types_bound += usize::from(!component["type_def_id"].is_null());
    }
    for nested in class["classes"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, c)| c)
    {
        resolved(nested, into);
    }
}

fn binders(v: &Value) -> usize {
    match v {
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| {
                if key == "binder" {
                    usize::from(!value.is_null())
                } else {
                    binders(value)
                }
            })
            .sum(),
        Value::Array(items) => items.iter().map(binders).sum(),
        _ => 0,
    }
}

/// **Resolve: what it filled in on the tree Parse built** — the strict compile's
/// resolved root class, compared with Parse's class of the same name.
fn resolve(v: &Value, parse: Option<&Value>) -> Option<Vec<String>> {
    let name = v["name"]["text"].as_str()?;
    let mut after = Resolved::default();
    resolved(v, &mut after);
    after.binders = binders(v);
    let before = parse.and_then(|p| p["classes"].get(name)).map(|class| {
        let mut before = Resolved::default();
        resolved(class, &mut before);
        before.binders = binders(class);
        before
    });
    let refused_here = refused(v);
    let mut out = Vec::new();
    if refused_here {
        out.push(
            "Resolve refused, so the compile stops here; its diagnostics are shown with the \
             stage. What follows is what the tree it recovered carries."
                .to_owned(),
        );
    }
    out.push(format!(
        "{} {name}: it gave {} of {} a DefId and {} of {} a DefId, and bound {} of their {} to \
         definitions{}.",
        if refused_here {
            "In"
        } else {
            "Resolve resolved"
        },
        after.classes_with_def,
        plural(after.classes, "class", "classes"),
        after.components_with_def,
        plural(after.components, "component", "components"),
        after.types_bound,
        plural(after.components, "type name", "type names"),
        if after.binders > 0 {
            format!(
                "; {} got a binder",
                plural(after.binders, "iteration index", "iteration indices")
            )
        } else {
            String::new()
        },
    ));
    if let Some(before) = before {
        let carried = before.classes_with_def
            + before.components_with_def
            + before.types_bound
            + before.binders;
        out.push(if carried == 0 {
            "Parse's tree carried none of these.".to_owned()
        } else {
            format!(
                "Parse's tree already carried {carried} of them (DefIds on {} classes and {} \
                 components, {} type bindings, {} binders).",
                before.classes_with_def,
                before.components_with_def,
                before.types_bound,
                before.binders
            )
        });
    }
    // **Not "references carry no DefId"**, which this said until the 2026-12-05 sweep:
    // Resolve does record a reference's target, on each part it can reach statically
    // (`rumoca_ir_ast::ComponentRefPart::def_id`), but that field is `#[serde(skip)]`, so
    // the tree cannot show it. The tree's silence is a fact about serialization.
    out.push(RESOLVE_REFERENCES_NOTE.to_owned());
    Some(out)
}

/// What Resolve's tree cannot show about the references in equations, stated so its
/// absence there is not read as Resolve leaving them unresolved.
pub(crate) const RESOLVE_REFERENCES_NOTE: &str = "Resolve also records, on each part of a \
     component reference whose declaration it can reach statically, that declaration's \
     DefId; Rumoca does not serialize that field (ComponentRefPart::def_id), so the tree \
     does not show it.";

/// `TypeId::UNKNOWN` (`u32::MAX`), the sentinel for an unresolved type.
const UNKNOWN_TYPE: u64 = u32::MAX as u64;

/// How many of a tree's components carry a type id that names an entry in that tree's
/// own type table (`type_roots`).
fn typed_components(tree: &Value) -> usize {
    let table = &tree["type_roots"];
    tree["components"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, c)| {
            c["type_id"]
                .as_u64()
                .is_some_and(|t| table.get(t.to_string()).is_some())
        })
        .count()
}

/// **Typecheck: what it changed on the instance tree Instantiate built**, compared field
/// by field with Instantiate's record, and the type tables it built.
///
/// When Typecheck refused, the stage shows Instantiate's tree beside the diagnostics
/// (Typecheck produced none), so there is no change to state: only the refusal.
fn typecheck(v: &Value, instantiate: Option<&Value>) -> Option<Vec<String>> {
    if refused(v) {
        return Some(vec![
            "Typecheck refused; its diagnostics are shown with the stage. It produced no \
             tree: the tree below is Instantiate's, the last good state."
                .to_owned(),
        ]);
    }
    let components = v["components"].as_object()?;
    let mut type_names: Vec<&str> = components
        .values()
        .filter_map(|c| c["type_name"].as_str())
        .collect();
    type_names.sort_unstable();
    type_names.dedup();
    let primitive = components
        .values()
        .filter(|c| c["is_primitive"].as_bool() == Some(true))
        .count();
    let tables: Vec<String> = [
        (object_len(&v["type_roots"]), "type root", "type roots"),
        (
            object_len(&v["effective_types"]),
            "effective type",
            "effective types",
        ),
        (
            len_of(&v["enumeration_types"]),
            "enumeration type",
            "enumeration types",
        ),
    ]
    .into_iter()
    .map(|(n, one, many)| plural(n, one, many))
    .collect();
    let mut out = vec![
        format!(
            "Typecheck checked the instance tree Instantiate built, and built its type \
             tables: {}.",
            tables.join(", ")
        ),
        format!(
            "{} of {} component type ids now name an entry in those tables; the components \
             declare {} ({} of a primitive type).",
            typed_components(v),
            components.len(),
            plural(type_names.len(), "distinct type", "distinct types"),
            primitive,
        ),
    ];
    if let Some(before) = instantiate {
        let old = before["components"].as_object();
        let unknown = old
            .into_iter()
            .flatten()
            .filter(|(_, c)| c["type_id"].as_u64() == Some(UNKNOWN_TYPE))
            .count();
        let total = old.map_or(0, serde_json::Map::len);
        let entries = object_len(&before["type_roots"]);
        out.push(if entries == 0 {
            format!(
                "In Instantiate's tree the type table was empty, so none of its type ids \
                 named an entry: {unknown} were the unknown-type sentinel and {} another id.",
                total - unknown
            )
        } else {
            format!(
                "In Instantiate's tree the type table had {}, and {} of its {total} type ids \
                 named one ({unknown} were the unknown-type sentinel).",
                plural(entries, "entry", "entries"),
                typed_components(before),
            )
        });
        // Every field of every component and class, and every top-level field
        // outside the type tables, compared with Instantiate's.
        let type_tables = [
            "type_roots",
            "type_ids_by_def_id",
            "enumeration_type_roots",
            "effective_types",
            "enumeration_types",
            "next_id",
            "error",
        ];
        let mut changed: Vec<(String, usize)> = Vec::new();
        let mut note = |field: String| match changed.iter_mut().find(|(f, _)| *f == field) {
            Some((_, n)) => *n += 1,
            None => changed.push((field, 1)),
        };
        // Keys are taken from both trees, so a field or node Typecheck removed is a
        // change too, not only one it wrote.
        let keys = |a: &Value, b: &Value| -> std::collections::BTreeSet<String> {
            a.as_object()
                .into_iter()
                .chain(b.as_object())
                .flat_map(|m| m.keys().cloned())
                .collect()
        };
        for section in ["components", "classes"] {
            let (old, new) = (&before[section], &v[section]);
            for id in keys(old, new) {
                for field in keys(&old[&id], &new[&id]) {
                    if old[&id].get(&field) != new[&id].get(&field) {
                        note(format!("{section}.{field}"));
                    }
                }
            }
            if object_len(old) != object_len(new) {
                note(format!("{section} (count)"));
            }
        }
        for field in keys(before, v) {
            if !["components", "classes"].contains(&field.as_str())
                && !type_tables.contains(&field.as_str())
                && before.get(&field) != v.get(&field)
            {
                note(field);
            }
        }
        let others: Vec<String> = changed
            .iter()
            .filter(|(f, _)| f != "components.type_id")
            .map(|(f, n)| format!("{f} ({n})"))
            .collect();
        let retyped = changed
            .iter()
            .find(|(f, _)| f == "components.type_id")
            .map_or(0, |(_, n)| *n);
        let ids = if retyped == 0 {
            "no type id".to_owned()
        } else {
            format!(
                "type ids, on {}",
                plural(retyped, "component", "components")
            )
        };
        out.push(if others.is_empty() {
            format!("Besides building the tables, Typecheck changed {ids}, and nothing else in the tree.")
        } else {
            format!(
                "Besides building the tables, Typecheck changed {ids}, and also {}.",
                others.join(", ")
            )
        });
    }
    Some(out)
}

/// A variability as Rumoca serializes it: `"Empty"`, or a one-key object such as
/// `{"Parameter": token}`. Its keyword in lower case, or `None` for none.
fn variability(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if s == "Empty" => None,
        Value::String(s) => Some(s.to_lowercase()),
        Value::Object(map) => map.keys().next().map(|k| k.to_lowercase()),
        _ => None,
    }
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Counts of variability keywords, worded "1 parameter", "27 parameters" (`discrete` has
/// no plural).
fn tally_variability(keys: impl Iterator<Item = String>) -> Vec<String> {
    counts(keys)
        .into_iter()
        .map(|(k, n)| {
            if n == 1 || k == "discrete" {
                format!("{n} {k}")
            } else {
                format!("{n} {k}s")
            }
        })
        .collect()
}

/// Counts by key, in first-seen order.
fn counts(keys: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for key in keys {
        match counts.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => counts.push((key, 1)),
        }
    }
    counts
}

/// Counts by key, in first-seen order, worded as "N key" — for Rumoca's own names (such
/// as an equation origin), which are not pluralised.
fn tally(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for key in keys {
        match counts.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => counts.push((key, 1)),
        }
    }
    counts
        .into_iter()
        .map(|(k, n)| format!("{n} {k}"))
        .collect()
}

/// **Instantiate: the instance tree it built**, as aggregates over its record: component
/// and class instances, the components a false condition disabled, and what the class
/// instances' equation sections carry.
fn instantiate(v: &Value) -> Option<Vec<String>> {
    let components = v["components"].as_object()?;
    let classes = v["classes"].as_object()?;
    let primitive = components
        .values()
        .filter(|c| c["is_primitive"].as_bool() == Some(true))
        .count();
    let mut out = vec![format!(
        "Instantiate built the instance tree: {} ({primitive} of a primitive type, {} of a \
         class type) in {}.",
        plural(
            components.len(),
            "component instance",
            "component instances"
        ),
        components.len() - primitive,
        plural(classes.len(), "class instance", "class instances"),
    )];
    let prefixed = tally_variability(
        components
            .values()
            .filter_map(|c| variability(&c["variability"])),
    );
    if !prefixed.is_empty() {
        out.push(format!(
            "By variability: {}; the other {} carry no variability prefix.",
            prefixed.join(", "),
            components
                .values()
                .filter(|c| variability(&c["variability"]).is_none())
                .count()
        ));
    }
    let disabled = names(&v["disabled_components"]);
    if !disabled.is_empty() {
        out.push(format!(
            "{}: {}.",
            plural(
                disabled.len(),
                "component is disabled, its condition false",
                "components are disabled, their condition false"
            ),
            disabled.join(", ")
        ));
    }
    let sum = |key: &str| classes.values().map(|c| len_of(&c[key])).sum::<usize>();
    let mut sections = vec![
        plural(sum("equations"), "equation", "equations"),
        plural(
            sum("connections"),
            "connect statement",
            "connect statements",
        ),
    ];
    for (key, one, many) in [
        ("initial_equations", "initial equation", "initial equations"),
        ("algorithms", "algorithm section", "algorithm sections"),
        (
            "initial_algorithms",
            "initial algorithm section",
            "initial algorithm sections",
        ),
    ] {
        let n = sum(key);
        if n > 0 {
            sections.push(plural(n, one, many));
        }
    }
    out.push(format!(
        "The class instances' equation sections carry {}, for Flatten to turn into the flat \
         model.",
        and_list(&sections)
    ));
    Some(out)
}

/// **Flatten: the flat model it made from the tree it was given** — Typecheck's tree,
/// whose record is `input` — as aggregates over its record: variables by variability,
/// equations by Rumoca's origin, and the other sections.
fn flatten(v: &Value, typecheck: Option<&Value>) -> Option<Vec<String>> {
    let variables = v["variables"].as_object()?;
    let equations = v["equations"].as_array()?;
    let mut out = Vec::new();
    if let Some(tree) = typecheck
        && let (Some(components), Some(classes)) =
            (tree["components"].as_object(), tree["classes"].as_object())
    {
        let sum = |key: &str| classes.values().map(|c| len_of(&c[key])).sum::<usize>();
        out.push(format!(
            "Flatten was given the instance tree Typecheck checked: {} in {}, whose equation \
             sections carry {} and {}.",
            plural(
                components.len(),
                "component instance",
                "component instances"
            ),
            plural(classes.len(), "class instance", "class instances"),
            plural(sum("equations"), "equation", "equations"),
            plural(
                sum("connections"),
                "connect statement",
                "connect statements"
            ),
        ));
    }
    let prefixed = tally_variability(
        variables
            .values()
            .filter_map(|x| variability(&x["variability"])),
    );
    let unprefixed = variables
        .values()
        .filter(|x| variability(&x["variability"]).is_none())
        .count();
    out.push(format!(
        "It made a flat model of {} ({unprefixed} with no variability prefix{}).",
        plural(variables.len(), "variable", "variables"),
        if prefixed.is_empty() {
            String::new()
        } else {
            format!(", {}", prefixed.join(", "))
        }
    ));
    let origins = tally(equations.iter().map(|e| match &e["origin"] {
        Value::Object(map) => map.keys().next().cloned().unwrap_or_else(|| "?".to_owned()),
        Value::String(s) => s.clone(),
        _ => "?".to_owned(),
    }));
    out.push(format!(
        "{}, by Rumoca's origin: {}.",
        plural(equations.len(), "equation", "equations"),
        origins.join(", ")
    ));
    let others: Vec<String> = [
        (
            "structured_equations",
            "structured equation family",
            "structured equation families",
        ),
        ("assert_equations", "assert", "asserts"),
        ("initial_equations", "initial equation", "initial equations"),
        (
            "initial_structured_equations",
            "initial structured family",
            "initial structured families",
        ),
        (
            "initial_assert_equations",
            "initial assert",
            "initial asserts",
        ),
        ("algorithms", "algorithm section", "algorithm sections"),
        (
            "initial_algorithms",
            "initial algorithm section",
            "initial algorithm sections",
        ),
        ("when_chains", "when-chain", "when-chains"),
    ]
    .into_iter()
    .filter_map(|(key, one, many)| {
        let n = len_of(&v[key]);
        (n > 0).then(|| plural(n, one, many))
    })
    .collect();
    if !others.is_empty() {
        out.push(format!("Besides those: {}.", others.join(", ")));
    }
    Some(out)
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
            "{}.",
            plural(
                manifold,
                "row at the end of the residual is a retained manifold row",
                "rows at the end of the residual are retained manifold rows"
            )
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
    if refused(v) {
        return Some(vec![
            "Solve lowering produced no problem; the reason is shown with the stage.".to_owned(),
        ]);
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
        let s = summarise(StageKind::Initialization, Some(&v), None)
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
                  "at": { "file": "hrw/test-models/OverInitRc.mo", "line": 13, "excerpt": "C.v = 0" } },
                { "row": 1, "role": "SurplusAlgebraicCheck", "solves": null, "at": null },
            ],
            "summary": [{ "role": "Solved", "rows": 1 }, { "role": "SurplusAlgebraicCheck", "rows": 1 }],
            "unknowns": ["C.v"], "given_states": [], "manifold_rows": 0, "update_targets": [],
        });
        let s = summarise(StageKind::Initialization, Some(&v), None)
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
        let s = summarise(StageKind::Events, Some(&v), None)
            .unwrap()
            .join("\n");
        assert!(
            s.contains("lowered it: 1 relation, 1 root surface, 1 condition, 1 event action."),
            "{s}"
        );
        assert!(s.contains("Relation r[0]: `h <= 0`"), "{s}");
        assert!(s.contains("Event action (reinitialize): v := -(e*pre(v)), triggered by `h <= 0`, when `h <= 0`."), "{s}");
        let none = json!({ "summary": {}, "relations": [], "event_actions": [] });
        let s = summarise(StageKind::Events, Some(&none), None)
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
        let s = summarise(StageKind::SolveLowering, Some(&v), None)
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
        let s = summarise(StageKind::SolveLowering, Some(&refused), None)
            .unwrap()
            .join("\n");
        assert!(
            s.contains("produced no problem; the reason is shown with the stage."),
            "{s}"
        );
    }

    /// Every test model's real record of `kind`, with the record of the stage it was
    /// handed, as the notebook traces hold them (regenerated from real compiles).
    fn test_model_records(kind: StageKind) -> Vec<(String, Value, Option<Value>)> {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
        let read = |dir: &std::path::Path, kind: StageKind| {
            std::fs::read_to_string(dir.join(format!("trace/{}.json", kind.notebook_key())))
                .ok()
                .map(|text| serde_json::from_str::<Value>(&text).unwrap())
        };
        let mut records: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter_map(|entry| {
                let dir = entry.path();
                let value = read(&dir, kind)?;
                let input = input_of(kind).and_then(|input| read(&dir, input));
                Some((
                    entry.file_name().to_string_lossy().into_owned(),
                    value,
                    input,
                ))
            })
            .collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(
            records.len() > 20,
            "only {} {kind:?} records found",
            records.len()
        );
        records
    }

    /// **Every test model's real Solve lowering record is fully attributed**: each y scalar
    /// and p slot the compile laid out falls under a role or named slot this summary
    /// knows, so no count in the sentence is a remainder HRW guessed at.
    #[test]
    fn every_test_model_layout_is_fully_attributed() {
        for (name, v, _) in test_model_records(StageKind::SolveLowering) {
            let s = summarise(StageKind::SolveLowering, Some(&v), None)
                .unwrap()
                .join("\n");
            println!("{name}:\n{s}\n");
            assert!(!s.contains("unattributed"), "{name}: {s}");
            assert!(!s.contains("y["), "{name}: {s}");
        }
    }

    /// **On every test model's real records, Instantiate and Flatten state their aggregates**,
    /// Flatten's against the tree it was given (Typecheck's record).
    #[test]
    fn every_test_model_instantiate_and_flatten_summary_reads_its_records() {
        for kind in [StageKind::Instantiate, StageKind::Flatten] {
            for (name, v, input) in test_model_records(kind) {
                let Some(lines) = summarise(kind, Some(&v), input.as_ref()) else {
                    assert!(
                        v.get("error").is_some() || v.is_null(),
                        "{name}: no {kind:?} summary"
                    );
                    continue;
                };
                let s = lines.join("\n");
                println!("{name} {kind:?}:\n{s}\n");
                match kind {
                    StageKind::Instantiate => {
                        assert!(s.contains("component instance"), "{name}: {s}")
                    }
                    _ => assert!(
                        s.contains("by Rumoca's origin") && s.contains("flat model of"),
                        "{name}: {s}"
                    ),
                }
            }
        }
    }

    /// **On every test model's real records, Resolve and Typecheck state a change against
    /// the tree they were handed**, and Parse a class or a refusal.
    #[test]
    fn every_test_model_front_end_summary_reads_its_records() {
        for kind in [StageKind::Parse, StageKind::Resolve, StageKind::Typecheck] {
            for (name, v, input) in test_model_records(kind) {
                let s = summarise(kind, Some(&v), input.as_ref())
                    .unwrap_or_else(|| panic!("{name}: no {kind:?} summary"))
                    .join("\n");
                println!("{name} {kind:?}:\n{s}\n");
                match kind {
                    StageKind::Parse => assert!(
                        s.contains("top-level class") || s.contains("refused"),
                        "{name}: {s}"
                    ),
                    StageKind::Resolve => {
                        assert!(s.contains("Parse's tree"), "{name}: {s}");
                        assert!(s.contains(RESOLVE_REFERENCES_NOTE), "{name}: {s}");
                        // The note's claim, held to the record: no reference part in the
                        // serialized tree carries a `def_id`. If Rumoca starts serializing
                        // it, the note is false and this says so.
                        assert!(
                            !reference_part_has_def_id(&v),
                            "{name}: a reference part now serializes its def_id; \
                             RESOLVE_REFERENCES_NOTE no longer holds"
                        );
                    }
                    _ => assert!(
                        (s.contains("In Instantiate's tree")
                            && s.contains("nothing else in the tree"))
                            || s.contains("It produced no tree"),
                        "{name}: {s}"
                    ),
                }
            }
        }
    }

    /// **A field Typecheck removed is a change too.** The comparison read only the new
    /// tree's fields until the 2026-12-05 sweep, so a field present in Instantiate's tree
    /// and gone from Typecheck's left "nothing else in the tree" standing.
    #[test]
    fn typecheck_reports_a_field_it_removed() {
        let before = serde_json::json!({
            "components": { "1": { "type_id": 0, "binding": "x" } },
            "classes": {},
            "type_roots": {},
        });
        let after = serde_json::json!({
            "components": { "1": { "type_id": 0 } },
            "classes": {},
            "type_roots": {},
        });
        let s = typecheck(&after, Some(&before)).unwrap().join("\n");
        assert!(s.contains("components.binding (1)"), "{s}");
        assert!(!s.contains("nothing else in the tree"), "{s}");
    }

    /// Whether any component reference's part (an element of a `parts` array) carries a
    /// `def_id` key.
    fn reference_part_has_def_id(v: &Value) -> bool {
        match v {
            Value::Object(map) => map.iter().any(|(k, child)| {
                (k == "parts"
                    && child
                        .as_array()
                        .is_some_and(|parts| parts.iter().any(|p| p.get("def_id").is_some())))
                    || reference_part_has_def_id(child)
            }),
            Value::Array(items) => items.iter().any(reference_part_has_def_id),
            _ => false,
        }
    }

    /// A count of one with a plural noun ("1 variables"): the shape tonight's sweep
    /// found on real test models. Nouns these summaries use.
    fn plural_after_one(s: &str) -> Option<String> {
        const NOUNS: &[&str] = &[
            "equations",
            "variables",
            "representatives",
            "components",
            "states",
            "blocks",
            "rows",
            "coordinates",
            "rounds",
            "reductions",
            "unknowns",
            "parameters",
            "derivatives",
            "classes",
            "instances",
            "relations",
            "conditions",
            "actions",
        ];
        let words: Vec<&str> = s
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .collect();
        words
            .windows(2)
            .find_map(|w| (w[0] == "1" && NOUNS.contains(&w[1])).then(|| format!("1 {}", w[1])))
    }

    /// **Every summary builder, on every test model's real records** — Initialization and
    /// Events here, and Simplify's, Structural's and Index reduction's views — reads its
    /// record without a plural error, and without the false sentences the 2026-12-04 sweep
    /// found: Structural calling a structured block "a single equation", Simplify giving
    /// the alias reason when no alias was merged, Index reduction comparing coordinates
    /// with declared state variables.
    #[test]
    fn every_test_model_summary_reads_its_records_accurately() {
        let mut lines: Vec<(String, String)> = Vec::new();
        for kind in [StageKind::Initialization, StageKind::Events] {
            for (name, v, input) in test_model_records(kind) {
                if let Some(l) = summarise(kind, Some(&v), input.as_ref()) {
                    lines.push((format!("{name} {kind:?}"), l.join("\n")));
                }
            }
        }
        for (name, v, _) in test_model_records(StageKind::Simplify) {
            if let Some(view) = crate::simplify_view::SimplifyView::build(&v) {
                let s = view.summary().join("\n");
                if s.contains("a merged variable stays") {
                    assert!(
                        !view.classes.is_empty(),
                        "{name}: the alias reason with no alias merged: {s}"
                    );
                }
                lines.push((format!("{name} Simplify"), s));
            }
        }
        for (name, v, _) in test_model_records(StageKind::Structural) {
            if let Some(view) = crate::structural_view::StructuralView::build(&v, None) {
                let s = view.summary().join("\n");
                if view.block_kinds.iter().any(|k| k != "scalar") {
                    assert!(!s.contains("each a single equation"), "{name}: {s}");
                }
                lines.push((format!("{name} Structural"), s));
            }
        }
        for (name, v, _) in test_model_records(StageKind::IndexReduction) {
            if let Some(view) = crate::index_reduction_view::IndexReductionView::build(&v) {
                let s = view.summary().join("\n");
                assert!(
                    !s.contains("where the DAE declared") || view.given_state_scalars.is_none(),
                    "{name}: {s}"
                );
                lines.push((format!("{name} Index reduction"), s));
            }
        }
        assert!(lines.len() > 80, "only {} summaries read", lines.len());
        for (name, s) in &lines {
            println!("{name}:\n{s}\n");
            assert!(
                plural_after_one(s).is_none(),
                "{name}: {:?} in {s}",
                plural_after_one(s)
            );
        }
    }

    #[test]
    fn a_stage_without_a_summary_draws_none() {
        // DAE's Summary is DAE construction's, not this module's.
        assert!(summarise(StageKind::Dae, Some(&json!({})), None).is_none());
        // A record without the fields a summary reads gives none, rather than zeros.
        assert!(summarise(StageKind::Flatten, Some(&json!({})), None).is_none());
    }
}
