//! **What Index reduction did with the system Structural analysed** — the stage's
//! transformation (charter Decision 22), as aggregates over Rumoca's record of the real
//! preparation (Decision 21): what it was given, how the reducer's search went, what
//! state selection chose to integrate, and what it hands on.
//!
//! Read from the Index reduction stage's value (`worker::preparation::index_reduction_stage`):
//! the reducer's `search` records (rounds, attempts, selections, the stop), the route
//! solve lowering took, the states it integrates, the `FormalDerivatives` alias quotient,
//! and the prepared system's shape. The detailed round-by-round view below it is
//! `crate::reduction_view`; this module states the transformation in a few sentences,
//! computed once for the window and the report (Decision 20). Rumoca's names are kept (`direct`,
//! `holonomic`, `residue`); the stage publishes what each means.

use serde_json::{Value, json};

use crate::stage_summaries::plural;

fn usize_of(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}

/// One reduction the reducer kept: the source equation it acted on, as Rumoca recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptReduction {
    pub lane: String,
    /// The equation's text where it is declared.
    pub excerpt: String,
    /// `File.mo, line N`, where Rumoca located it.
    pub place: String,
}

impl KeptReduction {
    /// Where it acted and in which lane, as both surfaces print it under the excerpt.
    pub fn where_line(&self) -> String {
        format!("{} \u{00b7} {} lane", self.place, self.lane)
    }
}

/// The heading over the kept reductions, on both surfaces.
pub const KEPT_HEADING: &str = "The reductions it kept";

/// The stage's transformation, read from its record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexReductionView {
    pub given_equations: usize,
    /// How many equations the given system's matching left over (0 when it sorted).
    pub given_left_over: usize,
    pub given_states: usize,
    /// The state derivatives among the unknowns of the system it was given (`der(…)` in
    /// its incidence), when published: the count of state *scalars*, which is what the
    /// integrated coordinates are compared with.
    pub given_state_scalars: Option<usize>,
    /// Whether the stage published its integrated coordinates at all (an empty list is a
    /// fact; a missing one is not).
    pub integrated_published: bool,
    /// The residue at the start of each round, with its lane.
    pub rounds: Vec<(String, usize)>,
    /// How the search stopped, in Rumoca's word (`sorted`), if it said.
    pub stopped: Option<String>,
    pub attempts: usize,
    pub kept: Vec<KeptReduction>,
    pub route: Vec<String>,
    pub integrated: Vec<String>,
    /// Each `FormalDerivatives` quotient state selection ran, in order. More than one
    /// when state selection prepared alternate charts beside the primary one: systems
    /// the run may switch to, each made by the same construction
    /// (`rumoca_phase_solve::state_selection`, `prepare_alternate_charts`).
    pub formal_quotients: Vec<FormalQuotient>,
    /// The prepared system: equations, unknowns, blocks, coupled blocks.
    pub handed_on: Option<(usize, usize, usize, usize)>,
}

impl IndexReductionView {
    /// Build from the Index reduction stage's value. `None` when it carries no search
    /// (the stage did not run).
    pub fn build(stage: &Value) -> Option<Self> {
        let search = stage["search"].as_array()?;
        let before = &stage["before"];
        let given_equations = before["n_equations"]
            .as_u64()
            .map(|n| n as usize)
            .or_else(|| before["incidence"]["rows"].as_array().map(Vec::len))
            .unwrap_or_default();
        let given_left_over = before["error"]["unmatched_equation_ids"]
            .as_array()
            .map_or(0, Vec::len);
        let mut view = IndexReductionView {
            given_equations,
            given_left_over,
            given_states: usize_of(&before["n_states"]),
            given_state_scalars: before["incidence"]["unknown_names"]
                .as_array()
                .map(|names| {
                    names
                        .iter()
                        .filter(|n| n.as_str().is_some_and(|n| n.starts_with("der(")))
                        .count()
                }),
            integrated_published: stage["integrated"].is_array(),
            route: stage["route"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| r.as_str().map(str::to_owned))
                .collect(),
            integrated: stage["integrated"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| r.as_str().map(str::to_owned))
                .collect(),
            ..Default::default()
        };
        for record in search {
            match record["kind"].as_str() {
                Some("round") => view.rounds.push((
                    record["lane"].as_str().unwrap_or_default().to_owned(),
                    usize_of(&record["residue"]),
                )),
                Some("attempt") => view.attempts += 1,
                Some("selected") => {
                    let at = &record["identity"]["declared_at"];
                    let file = at["file"]
                        .as_str()
                        .and_then(|f| f.rsplit('/').next())
                        .unwrap_or("?");
                    view.kept.push(KeptReduction {
                        lane: record["lane"].as_str().unwrap_or_default().to_owned(),
                        excerpt: at["excerpt"].as_str().unwrap_or_default().to_owned(),
                        place: format!("{file}, line {}", usize_of(&at["line"])),
                    });
                }
                Some("stopped") => {
                    view.stopped = record["outcome"]["kind"].as_str().map(str::to_owned);
                }
                _ => {}
            }
        }
        view.formal_quotients = stage["alias_quotients"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|q| {
                let classes = q["classes"].as_array().map_or(0, |c| {
                    c.iter().filter(|c| c.get("quotiented").is_some()).count()
                });
                FormalQuotient {
                    merged: usize_of(&q["eliminated"]),
                    classes,
                    chart: q["chart"].as_str().map(str::to_owned),
                }
            })
            .collect();
        let after = &stage["after"];
        if after.is_object() {
            view.handed_on = Some((
                usize_of(&after["n_equations"]),
                usize_of(&after["n_unknowns"]),
                after["blocks"].as_array().map_or(0, Vec::len),
                usize_of(&after["coupled_block_count"]),
            ));
        }
        Some(view)
    }

    /// **The transformation in a few sentences**, every count read from the record.
    pub fn summary(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.push(if self.given_left_over > 0 {
            format!(
                "Index reduction was given the system Structural analysed: {}, of which a \
                 maximum matching left {} over, so it cannot be sorted as it stands.",
                plural(self.given_equations, "equation", "equations"),
                self.given_left_over,
            )
        } else {
            format!(
                "Index reduction was given the system Structural analysed: {}, which a \
                 maximum matching already paired completely.",
                plural(self.given_equations, "equation", "equations"),
            )
        });
        if self.rounds.is_empty() {
            out.push("The reducer ran no round: nothing needed reducing.".to_owned());
        } else {
            let lanes: Vec<String> = {
                let mut counts: Vec<(String, usize)> = Vec::new();
                for (lane, _) in &self.rounds {
                    match counts.iter_mut().find(|(l, _)| l == lane) {
                        Some((_, n)) => *n += 1,
                        None => counts.push((lane.clone(), 1)),
                    }
                }
                counts
                    .into_iter()
                    .map(|(lane, n)| format!("{n} in the {lane} lane"))
                    .collect()
            };
            let residues: Vec<String> = self.rounds.iter().map(|(_, r)| r.to_string()).collect();
            let mut search = format!(
                "Rumoca's reducer ran {} ({}); the residue at the start of each round went {}",
                plural(self.rounds.len(), "round", "rounds"),
                lanes.join(", "),
                residues.join(" \u{2192} "),
            );
            match &self.stopped {
                Some(how) => search.push_str(&format!(", and the search stopped: {how}.")),
                None => search.push('.'),
            }
            out.push(search);
            out.push(format!(
                "It tried {} and kept {}.",
                plural(self.attempts, "reduction", "reductions"),
                self.kept.len()
            ));
        }
        if !self.route.is_empty() {
            let mut chose = format!("Solve lowering's route: {}.", self.route.join(", then "));
            if self.integrated_published {
                // Scalars against scalars: the coordinates are scalars, and so are the
                // state derivatives among the given system's unknowns. (`n_states` counts
                // declared variables: one array state is one variable of many scalars.)
                let given = match self.given_state_scalars {
                    Some(n) => format!(
                        ", where the system it was given had {} among its unknowns",
                        plural(n, "state derivative", "state derivatives")
                    ),
                    None if self.given_states > 0 => format!(
                        ", where the DAE declared {}",
                        plural(self.given_states, "state variable", "state variables")
                    ),
                    None => String::new(),
                };
                chose.push_str(&format!(
                    " It integrates {}{}{given}.",
                    plural(self.integrated.len(), "coordinate", "coordinates"),
                    if self.integrated.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", self.integrated.join(", "))
                    },
                ));
            }
            out.push(chose);
        }
        // Every run is stated: until the 2026-12-05 sweep only the first was read, and
        // CartesianPendulum records two.
        let merges = |(merged, classes): (usize, usize)| {
            format!(
                "merged {} onto {}",
                plural(merged, "variable", "variables"),
                plural(classes, "representative", "representatives"),
            )
        };
        let counts = |q: &FormalQuotient| (q.merged, q.classes);
        match self.formal_quotients.as_slice() {
            [] => {}
            [only] => {
                if only.merged > 0 {
                    out.push(format!(
                        "After constructing formal derivatives, state selection's alias \
                         quotient {}.",
                        merges(counts(only))
                    ));
                }
            }
            [first, rest @ ..] if rest.iter().all(|q| counts(q) == counts(first)) => {
                if first.merged > 0 {
                    out.push(format!(
                        "After constructing formal derivatives, state selection's alias \
                         quotient ran {} times ({}), and each time {}.",
                        self.formal_quotients.len(),
                        chart_names(&self.formal_quotients),
                        merges(counts(first))
                    ));
                }
            }
            all => out.push(format!(
                "After constructing formal derivatives, state selection's alias quotient ran \
                 {} times: {}.",
                all.len(),
                all.iter()
                    .enumerate()
                    .map(|(i, q)| format!("{} {}", chart_name(q, i), merges(counts(q))))
                    .collect::<Vec<_>>()
                    .join("; ")
            )),
        }
        if self.handed_on.is_none() {
            out.push(
                "It handed no prepared system on: the reduction was not admitted, so the \
                 compile stops here."
                    .to_owned(),
            );
        }
        if let Some((equations, unknowns, blocks, coupled)) = self.handed_on {
            out.push(format!(
                "It hands on {} in {}, sorted into {} ({} coupled).",
                plural(equations, "equation", "equations"),
                plural(unknowns, "unknown", "unknowns"),
                plural(blocks, "block", "blocks"),
                coupled,
            ));
        }
        out
    }

    /// The report's form.
    pub fn to_json(&self) -> Value {
        json!({
            "summary": self.summary(),
            "kept_heading": KEPT_HEADING,
            "kept": self.kept.iter().map(|k| json!({
                "lane": k.lane, "excerpt": k.excerpt, "place": k.place,
                "where": k.where_line(),
            })).collect::<Vec<_>>(),
        })
    }
}

/// One `FormalDerivatives` alias quotient state selection ran.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormalQuotient {
    /// Variables merged away.
    pub merged: usize,
    /// Classes that kept a representative.
    pub classes: usize,
    /// Rumoca's name for the chart it was prepared for: `Primary`, the one the run
    /// starts in, or `Alternate(k)`, one it may switch to. `None` in a record from
    /// before 2026-12-17, when Rumoca began to say.
    pub chart: Option<String>,
}

/// How a run is named in the summary: by its chart, or by its place when the record
/// has none.
fn chart_name(quotient: &FormalQuotient, index: usize) -> String {
    match quotient.chart.as_deref() {
        Some("Primary") => "for the primary chart it".to_owned(),
        Some(other) => match other
            .strip_prefix("Alternate(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            Some(k) => format!("for alternate chart {k} it"),
            None => format!("for chart {other} it"),
        },
        None => format!("run {}", index + 1),
    }
}

/// The charts of every run, in order, for the summary's parenthesis.
fn chart_names(quotients: &[FormalQuotient]) -> String {
    let named: Vec<String> = quotients
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let name = chart_name(q, i);
            name.strip_suffix(" it").unwrap_or(&name).to_owned()
        })
        .collect();
    named.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The summary states what the stage was given, how the search went, what state
    /// selection chose and what it hands on**, each from the record.
    #[test]
    fn the_summary_states_the_transformation() {
        let stage = json!({
            "before": { "n_equations": 5, "n_states": 2,
                        "error": { "unmatched_equation_ids": ["f_x[4]"] } },
            "search": [
                { "kind": "round", "lane": "direct", "residue": 2 },
                { "kind": "attempt" },
                { "kind": "attempt" },
                { "kind": "selected", "lane": "direct", "identity": { "declared_at": {
                    "file": "lib/Gear.mo", "line": 16, "excerpt": "phi_a = ratio*phi_b" } } },
                { "kind": "stopped", "outcome": { "kind": "sorted" } },
            ],
            "route": ["reducer accepted the system"],
            "integrated": ["x"],
            "alias_quotients": [{ "eliminated": 3, "classes": [{ "quotiented": {} }] }],
            "after": { "n_equations": 6, "n_unknowns": 6, "blocks": [1, 2], "coupled_block_count": 1 },
        });
        let view = IndexReductionView::build(&stage).unwrap();
        assert_eq!(view.kept[0].place, "Gear.mo, line 16");
        let s = view.summary().join("\n");
        assert!(
            s.contains("5 equations, of which a maximum matching left 1 over"),
            "{s}"
        );
        assert!(s.contains("1 round (1 in the direct lane)"), "{s}");
        assert!(s.contains("the search stopped: sorted"), "{s}");
        assert!(s.contains("It tried 2 reductions and kept 1."), "{s}");
        assert!(
            s.contains("integrates 1 coordinate (x), where the DAE declared 2 state variables"),
            "{s}"
        );
        assert!(
            s.contains("merged 3 variables onto 1 representative"),
            "{s}"
        );
        assert!(
            s.contains("hands on 6 equations in 6 unknowns, sorted into 2 blocks (1 coupled)"),
            "{s}"
        );
    }

    /// **Every formal-derivative quotient run is stated** (CartesianPendulum records two,
    /// identical: an alternate chart's and the primary's): repeated runs say how many,
    /// for which charts, and what each merged, rather than the first reading as the only
    /// one; differing runs are listed by chart.
    #[test]
    fn every_formal_quotient_run_is_stated() {
        let run = |n: usize| json!({ "eliminated": n, "classes": [{ "quotiented": {} }] });
        let summary = |quotients: Value| {
            IndexReductionView::build(&json!({ "search": [], "alias_quotients": quotients }))
                .unwrap()
                .summary()
                .join("\n")
        };
        let twice = summary(json!([run(4), run(4)]));
        assert!(
            twice.contains(
                "ran 2 times (run 1, run 2), and each time merged 4 variables onto 1 \
                 representative"
            ),
            "{twice}"
        );
        // Since 2026-12-17 Rumoca says which chart each run was for.
        let charted = |n: usize, chart: &str| json!({ "eliminated": n, "classes": [{ "quotiented": {} }], "chart": chart });
        let pendulum = summary(json!([charted(4, "Alternate(0)"), charted(4, "Primary")]));
        assert!(
            pendulum.contains("ran 2 times (for alternate chart 0, for the primary chart)"),
            "{pendulum}"
        );
        let apart = summary(json!([charted(4, "Primary"), charted(2, "Alternate(0)")]));
        assert!(
            apart.contains(
                "for the primary chart it merged 4 variables onto 1 representative; for \
                 alternate chart 0 it merged 2 variables onto 1 representative"
            ),
            "{apart}"
        );
        let differing = summary(json!([run(4), run(2)]));
        assert!(
            differing.contains(
                "run 1 merged 4 variables onto 1 representative; run 2 merged \
                                2 variables onto 1 representative"
            ),
            "{differing}"
        );
    }

    /// **The summary says how many equations the matching left over**, and the search and
    /// each kept reduction's source equation are the report's `search_json`.
    #[test]
    fn the_summary_says_what_was_left_over() {
        let view = IndexReductionView {
            given_equations: 5,
            given_left_over: 1,
            ..Default::default()
        };
        assert!(view.summary()[0].contains("left 1 over"));
    }
}
