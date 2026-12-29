//! **Choosing which curves to plot** (Doug, 2026-12-23): *"The list of variables above the
//! plot window takes up a lot of space. And, it's difficult to find a variable in the list.
//! I usually don't even know which variable to look for."* Computed once here; the window
//! (`gpui/src/plots.rs`) and the report's page (`crate::report_plot`) draw it.
//!
//! Three things replace the flat list of every variable:
//!
//! - **A tree in the model's own structure** ([`tree`]): `soviet.kin.reactivity.rho` sits
//!   under `soviet` › `kin` › `reactivity`, each level sorted, numbers in their order
//!   (`c[2]` before `c[10]`). A model of thousands of variables costs nothing until a
//!   branch is opened.
//! - **Marks, each a fact of the run or of Rumoca** ([`marks`]), never a guess from a name:
//!   *state* (the solver says it integrates it, `SimVariableMeta::is_state`), *in a
//!   condition* (a root condition's program loads it, read from Solve lowering:
//!   [`condition_variables`]), and *constant* (its samples never changed in this run).
//! - **Start here** ([`start_here`]): the states that move and the variables Rumoca's root
//!   conditions read, the two places a run's behaviour is decided.
//!
//! Filtering by typed text is a reader's search through a list, not a decision about
//! identity, so a plain case-insensitive substring is right for it
//! (`docs/identity-and-provenance.md` forbids the other kind).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::worker::SimData;

/// The mark for a variable the solver integrates.
pub const STATE: &str = "state";
/// The mark for a variable a root condition reads.
pub const CONDITION: &str = "condition";
/// The mark for a variable whose samples never changed.
pub const CONSTANT: &str = "constant";

/// What each mark means, for its tooltip on both surfaces.
pub fn mark_meaning(mark: &str) -> &'static str {
    match mark {
        STATE => "a state: the solver integrates it (Rumoca's is_state)",
        CONDITION => {
            "read by a root condition, so its value can cause an event \
                      (Solve lowering's events.root_conditions)"
        }
        CONSTANT => "constant: every sample of this run has the same value",
        _ => "",
    }
}

/// The heading over the browser, on both surfaces.
pub fn browser_heading(variables: usize) -> String {
    format!(
        "Add a curve: {variables} variable{} in this run, in the model's structure",
        if variables == 1 { "" } else { "s" }
    )
}

/// The filter field's hint.
pub const FILTER_HINT: &str = "filter by name";
/// The *Start here* group's heading.
pub const START_HERE: &str = "Start here: the states that move, and what the event conditions read";
/// The check box that folds constant variables away.
pub const HIDE_CONSTANT: &str = "Hide constants";
/// How many filtered matches are listed before the rest are counted.
pub const MATCHES_LISTED: usize = 200;

/// The heading over the whole tree, beneath *Start here*, on both surfaces.
pub const EVERYTHING: &str = "Everything";

/// What follows the filter's last listed match, on both surfaces: `n` more not listed.
pub fn more_matches(n: usize) -> String {
    format!("and {n} more: type more of the name")
}

/// [`more_matches`] without its count, as the page builds it: `and ` + n + this.
const MORE_MATCHES_TAIL: &str = " more: type more of the name";

/// **The variables Rumoca's root conditions read**, by name: every `LoadY` in a program of
/// Solve lowering's `events.root_conditions`, its index turned into a name through the
/// lowering's own layout (`layout.bindings`, with `layout.shapes` for an array, whose
/// elements are numbered from 1 in row-major order, as Modelica numbers them). An index no
/// binding covers names nothing.
pub fn condition_variables(solve_lowering: Option<&Value>) -> BTreeSet<String> {
    let Some(record) = solve_lowering else {
        return BTreeSet::new();
    };
    let mut loaded = BTreeSet::new();
    for program in record["events"]["root_conditions"]["programs"]
        .as_array()
        .into_iter()
        .flatten()
    {
        for op in program.as_array().into_iter().flatten() {
            if let Some(index) = op["LoadY"]["index"].as_u64() {
                loaded.insert(index as usize);
            }
        }
    }
    let layout = &record["layout"];
    let mut names = BTreeSet::new();
    for (name, binding) in layout["bindings"].as_object().into_iter().flatten() {
        let Some(base) = binding["Y"]["index"].as_u64().map(|i| i as usize) else {
            continue;
        };
        let dims: Vec<usize> = layout["shapes"][name]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| d.as_u64().map(|d| d as usize))
            .collect();
        let size: usize = dims.iter().product();
        if dims.is_empty() {
            if loaded.contains(&base) {
                names.insert(name.clone());
            }
            continue;
        }
        for offset in 0..size {
            if loaded.contains(&(base + offset)) {
                names.insert(format!("{name}[{}]", subscripts(offset, &dims)));
            }
        }
    }
    names
}

/// An array element's subscripts from its offset in row-major order, from 1: offset 4 of a
/// 2×3 array is `2,2`.
fn subscripts(mut offset: usize, dims: &[usize]) -> String {
    let mut out = vec![0; dims.len()];
    for (slot, dim) in out.iter_mut().zip(dims).rev() {
        *slot = offset % dim + 1;
        offset /= dim;
    }
    out.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// A name's parts, split at each `.` that is not inside `[…]`, `(…)` or a quoted
/// identifier: `soviet.kin.c[1]` is `soviet`, `kin`, `c[1]`; `der(a.b)` is one part.
pub fn name_parts(name: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut depth = 0usize;
    let mut quoted = false;
    for c in name.chars() {
        match c {
            '\'' => quoted = !quoted,
            '[' | '(' if !quoted => depth += 1,
            ']' | ')' if !quoted => depth = depth.saturating_sub(1),
            '.' if depth == 0 && !quoted => {
                parts.push(std::mem::take(&mut part));
                continue;
            }
            _ => {}
        }
        part.push(c);
    }
    parts.push(part);
    parts
}

/// **Names in a reader's order**: case aside, and each run of digits by its number, so
/// `c[2]` comes before `c[10]`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |s: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut n = String::new();
                    while let Some(d) = s.peek().copied().filter(char::is_ascii_digit) {
                        n.push(d);
                        s.next();
                    }
                    n
                };
                let (m, n) = (take(&mut a), take(&mut b));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                match m.len().cmp(&n.len()).then_with(|| m.cmp(n)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(x), Some(y)) => match x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase()) {
                Ordering::Equal => {
                    a.next();
                    b.next();
                }
                other => return other,
            },
        }
    }
}

/// **Each variable's marks**, aligned with `data.names`.
pub fn marks(data: &SimData, in_conditions: &BTreeSet<String>) -> Vec<Vec<&'static str>> {
    data.names
        .iter()
        .zip(&data.data)
        .enumerate()
        .map(|(i, (name, values))| {
            let mut marks = Vec::new();
            if data.is_state.get(i).copied().unwrap_or(false) {
                marks.push(STATE);
            }
            if in_conditions.contains(name) {
                marks.push(CONDITION);
            }
            if is_constant(values) {
                marks.push(CONSTANT);
            }
            marks
        })
        .collect()
}

/// Every sample finite and the same, and at least one: a curve that is a flat line.
fn is_constant(values: &[f64]) -> bool {
    // Every sample, finite and the same: a run with a NaN or an infinity in it is not
    // "the same value throughout", and *Hide constants* must not hide the variable the
    // run's warning is about (sweep, 2026-12-23).
    match values.split_first() {
        Some((first, rest)) => first.is_finite() && rest.iter().all(|v| v == first),
        None => false,
    }
}

/// **Start here**: the variables marked *state* and not *constant*, and those marked *in a
/// condition*, as indices into the run's names, in [`natural_cmp`] order.
pub fn start_here(names: &[String], marks: &[Vec<&'static str>]) -> Vec<usize> {
    let mut chosen: Vec<usize> = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| (m.contains(&STATE) && !m.contains(&CONSTANT)) || m.contains(&CONDITION))
        .map(|(i, _)| i)
        .collect();
    chosen.sort_by(|a, b| natural_cmp(&names[*a], &names[*b]));
    chosen
}

/// One branch or leaf of the tree, as it is built.
#[derive(Default)]
struct Node {
    children: BTreeMap<String, Node>,
    series: Option<usize>,
}

/// **The variables as a tree in the model's structure**: each node `{label, path, series,
/// count, children}`, `series` the index of the run's variable at that path (or `null` for
/// a branch only), `count` the variables under it, and the children sorted by
/// [`natural_cmp`].
pub fn tree(names: &[String]) -> Value {
    let mut root = Node::default();
    for (i, name) in names.iter().enumerate() {
        let mut node = &mut root;
        for part in name_parts(name) {
            node = node.children.entry(part).or_default();
        }
        node.series = Some(i);
    }
    children_json(&root, "")
}

fn children_json(node: &Node, prefix: &str) -> Value {
    let mut labels: Vec<&String> = node.children.keys().collect();
    labels.sort_by(|a, b| natural_cmp(a, b));
    labels
        .into_iter()
        .map(|label| {
            let child = &node.children[label];
            let path = if prefix.is_empty() {
                label.clone()
            } else {
                format!("{prefix}.{label}")
            };
            json!({
                "label": label,
                "path": path,
                "series": child.series,
                "count": count(child),
                "children": children_json(child, &path),
            })
        })
        .collect()
}

fn count(node: &Node) -> usize {
    usize::from(node.series.is_some()) + node.children.values().map(count).sum::<usize>()
}

/// **The browser as the page data carries it**: the tree, *Start here*, each variable's
/// marks (aligned with `series`), and the words both surfaces show.
pub fn browser_json(data: &SimData, in_conditions: &BTreeSet<String>) -> Value {
    let marks = marks(data, in_conditions);
    let meanings: BTreeMap<&str, &str> = [STATE, CONDITION, CONSTANT]
        .into_iter()
        .map(|m| (m, mark_meaning(m)))
        .collect();
    json!({
        "heading": browser_heading(data.names.len()),
        "filter_hint": FILTER_HINT,
        "start_here_heading": START_HERE,
        "hide_constant": HIDE_CONSTANT,
        "matches_listed": MATCHES_LISTED,
        "everything_heading": EVERYTHING,
        "more_matches_tail": MORE_MATCHES_TAIL,
        "tree": tree(&data.names),
        // Every variable in `natural_cmp` order, so the page's filter lists matches in the
        // order this module's `filtered` does, without a second sort written in JS.
        "order": filtered(&data.names, &[], "", false),
        "start_here": start_here(&data.names, &marks),
        "marks": marks,
        "meanings": meanings,
    })
}

/// **What a filter shows**: the variables whose name holds `filter` (case aside), as
/// indices in [`natural_cmp`] order, with constants left out when `hide_constant`. The
/// window and the page filter alike.
pub fn filtered(
    names: &[String],
    marks: &[Vec<&str>],
    filter: &str,
    hide_constant: bool,
) -> Vec<usize> {
    let filter = filter.trim().to_lowercase();
    let mut found: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(i, name)| {
            name.to_lowercase().contains(&filter)
                && !(hide_constant && marks.get(*i).is_some_and(|m| m.contains(&CONSTANT)))
        })
        .map(|(i, _)| i)
        .collect();
    found.sort_by(|a, b| natural_cmp(&names[*a], &names[*b]));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_at_their_dots_and_sort_as_a_reader_reads() {
        assert_eq!(name_parts("soviet.kin.c[1]"), ["soviet", "kin", "c[1]"]);
        assert_eq!(name_parts("der(a.b)"), ["der(a.b)"]);
        assert_eq!(name_parts("m.'odd.name'.x"), ["m", "'odd.name'", "x"]);
        assert_eq!(name_parts("a[1].b"), ["a[1]", "b"]);
        let mut names = vec!["c[10]", "c[2]", "B", "a", "c[1]"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, ["a", "B", "c[1]", "c[2]", "c[10]"]);
        assert_eq!(subscripts(4, &[2, 3]), "2,2");
        assert_eq!(subscripts(0, &[6]), "1");
    }

    /// **The tree follows the names' structure**, sorted at every level, with each
    /// branch counting the variables under it.
    #[test]
    fn the_tree_groups_by_structure() {
        let names: Vec<String> = ["s.kin.c[10]", "s.kin.c[2]", "s.P", "g.P", "time_x"]
            .map(String::from)
            .to_vec();
        let t = tree(&names);
        let labels = |v: &Value| -> Vec<String> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|n| n["label"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(labels(&t), ["g", "s", "time_x"]);
        let s = &t[1];
        assert_eq!(s["count"], 3);
        assert_eq!(s["series"], Value::Null, "a branch only");
        assert_eq!(labels(&s["children"]), ["kin", "P"]);
        let kin = &s["children"][0];
        assert_eq!(kin["path"], "s.kin");
        assert_eq!(labels(&kin["children"]), ["c[2]", "c[10]"]);
        assert_eq!(kin["children"][1]["series"], 0, "c[10] is the run's first");
        assert_eq!(t[2]["series"], 4);
    }

    /// **The condition variables are those Solve lowering's root programs load**, by the
    /// lowering's own layout: a scalar by its binding, an array element by its offset.
    #[test]
    fn condition_variables_are_what_the_root_programs_load() {
        let record = json!({
            "layout": {
                "bindings": {
                    "a.P": { "Y": { "index": 3 } },
                    "a.c": { "Y": { "index": 4 } },
                    "p": { "P": { "index": 0 } },
                    "b.h": { "Y": { "index": 0 } },
                },
                "shapes": { "a.c": [2, 2] },
            },
            "events": { "root_conditions": { "programs": [
                [ { "LoadY": { "dst": 0, "index": 3 } }, { "StoreOutput": { "src": 0 } } ],
                [ { "LoadY": { "dst": 0, "index": 6 } }, { "LoadP": { "dst": 1, "index": 0 } } ],
            ] } },
        });
        let names: Vec<String> = condition_variables(Some(&record)).into_iter().collect();
        assert_eq!(names, ["a.P", "a.c[2,1]"]);
        assert!(condition_variables(None).is_empty());
    }

    /// **Marks are facts, Start here is built from them, and the filter is a plain search.**
    #[test]
    fn marks_and_start_here_come_from_the_run() {
        let data = SimData {
            times: vec![0.0, 1.0],
            names: ["x", "flat", "trigger", "y"].map(String::from).to_vec(),
            data: vec![
                vec![1.0, 2.0],
                vec![5.0, 5.0],
                vec![0.0, 1.0],
                vec![3.0, 4.0],
            ],
            n_states: 1,
            is_state: vec![true, true, false, false],
            state_coordinate: vec![None; 4],
            has_discontinuities: false,
            solver_steps: Vec::new(),
            t_end: 1.0,
            tolerance: None,
            termination: None,
            end: crate::worker::RunEnd::Whole,
            trace_roles: None,
            unit_sources: Vec::new(),
            events: None,
        };
        let conditions: BTreeSet<String> = ["trigger".to_owned()].into();
        let m = marks(&data, &conditions);
        assert_eq!(m[0], [STATE]);
        assert_eq!(m[1], [STATE, CONSTANT]);
        assert_eq!(m[2], [CONDITION]);
        assert!(m[3].is_empty());
        assert_eq!(
            start_here(&data.names, &m),
            [2, 0],
            "a moving state and a condition's variable, sorted; not the constant state"
        );
        assert_eq!(filtered(&data.names, &m, "T", false), [1, 2], "case aside");
        assert_eq!(
            filtered(&data.names, &m, "", true),
            [2, 0, 3],
            "constants folded"
        );
        let j = browser_json(&data, &conditions);
        assert_eq!(j["marks"][1], json!(["state", "constant"]));
        assert_eq!(j["start_here"], json!([2, 0]));
        assert_eq!(j["heading"], browser_heading(4));
        // The page builds the filter's tail from these, as `more_matches` words it.
        let tail = j["more_matches_tail"].as_str().unwrap();
        assert_eq!(format!("and 3{tail}"), more_matches(3));
        assert_eq!(j["everything_heading"], EVERYTHING);
        // A run with a NaN in it is not a constant one, whatever its other samples.
        assert!(!is_constant(&[1.0, f64::NAN, 1.0]));
        assert!(!is_constant(&[f64::NAN, f64::NAN]));
        assert!(is_constant(&[2.0, 2.0]));
    }
}
