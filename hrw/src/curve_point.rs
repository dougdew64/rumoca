//! **What a pointed-at place on a plot carries to Claude** (2026-12-27; `docs/ideas.md`
//! #90): the samples there, the events Rumoca recorded there, and the equation the run
//! uses for that variable, with how much everything the equation reads changed.
//!
//! It answers *"why did this variable suddenly increase?"* with facts and leaves the why to
//! the reader: it never names a cause. An equation says what must hold together, so when a
//! loop's variables are solved at once, none of them is the cause of another.
//!
//! **Where each fact comes from.** Samples and events are the run's own (`SimData`). The
//! equations are those of the *prepared* system, the one the simulation integrates
//! (`Index reduction`'s `after`, written by `worker::preparation`), and which of them
//! determines a variable is Rumoca's matching. What an equation reads is Rumoca's
//! variable identities (`reads`), never names found in its text.

use serde_json::{Value, json};

use crate::worker::SimData;

/// A run and the records of the preparation it integrated.
pub struct Run<'a> {
    pub data: &'a SimData,
    /// The run's events as the page data has them (`simulation_view`, key `events`), whose
    /// crossed conditions are already named. `Null` when Rumoca reported none.
    pub events: &'a Value,
    /// Index reduction's value and Events' value, from the same compile.
    pub index_reduction: Option<&'a Value>,
    pub events_stage: Option<&'a Value>,
}

/// How many samples are given on each side of one moment, and at most over a stretch.
const AROUND: usize = 3;
const OVER: usize = 40;
/// How many of a loop's equations are given; the rest are counted.
const EQUATIONS: usize = 12;
/// How many variables behind the one pointed at are followed; the rest are named.
const BEHIND: usize = 16;

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// The name of every plotted variable in the `reads` lists anywhere in `facts`.
fn names_read(facts: &Value, out: &mut Vec<String>) {
    match facts {
        Value::Array(items) => items.iter().for_each(|item| names_read(item, out)),
        Value::Object(fields) => {
            for read in fields
                .get("reads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let (Some(name), Some(_)) = (read["name"].as_str(), read.get("varied")) {
                    out.push(name.to_owned());
                }
            }
            fields.values().for_each(|field| names_read(field, out));
        }
        _ => {}
    }
}

/// What a pointed-at place is called: `h at t = 0.45`, or `h, t = 0.4 to 0.5`.
pub fn describe(name: &str, from: f64, to: f64) -> String {
    let six = crate::compile_report::six_figures;
    if from == to {
        format!("{name} at t = {}", six(from))
    } else {
        format!("{name}, t = {} to {}", six(from), six(to))
    }
}

/// The facts of a run whose preparation HRW did not record, a co-simulation's: the samples
/// alone, saying so. `samples` are times and values as drawn.
pub fn samples_only(name: &str, samples: &[(f64, Option<f64>)]) -> Value {
    json!({
        "variable": name,
        "samples": samples.iter().map(|(t, v)| json!({ "t": t, "value": v })).collect::<Vec<_>>(),
        "how_its_value_is_found": "not recorded: this is a co-simulation, which Rumoca \
            prepares itself, so the equations of the stage tabs are not claimed to be its own",
    })
}

impl Run<'_> {
    fn series(&self, name: &str) -> Option<usize> {
        self.data.names.iter().position(|n| n == name)
    }

    /// One recorded sample. At an event a run records two a rounding error apart, and Rumoca's role
    /// tells the value before it (`EventLeft`) from the value after (`Settled`).
    fn sample(&self, series: usize, i: usize) -> Value {
        let role = self.data.trace_roles.as_ref().and_then(|r| r.get(i));
        json!({
            "t": self.data.times[i],
            "value": self.data.data[series][i],
            "role": role.map(|r| format!("{r:?}")),
        })
    }

    /// How a plotted variable changed from sample `from` to sample `to`. `varied` looks at
    /// every sample between them: a pulse that came and went has a `change` of zero.
    fn change(&self, series: usize, from: usize, to: usize) -> Value {
        let values = &self.data.data[series][from..=to];
        let (a, b) = (values[0], values[to - from]);
        json!({
            "name": self.data.names[series], "from": a, "to": b, "change": b - a,
            "varied": values.iter().any(|v| *v != a),
        })
    }

    /// **The variables side by side through the stretch**, at the samples `shown`: each one
    /// in `names` that varied from sample `from` to sample `to`. The two ends alone hide what
    /// explains a rise when it is in the middle (one variable far ahead of another, say). A
    /// long stretch shows only some samples, so each variable also has its least and greatest
    /// value over all of them, with their times.
    fn side_by_side(&self, names: &[String], shown: &[usize], from: usize, to: usize) -> Value {
        let mut variables = serde_json::Map::new();
        for name in names {
            let Some(series) = self.series(name) else {
                continue;
            };
            let values = &self.data.data[series];
            if (from..=to).all(|i| values[i] == values[from]) {
                continue;
            }
            let by_value = |a: &usize, b: &usize| values[*a].total_cmp(&values[*b]);
            let at = |i: Option<usize>| i.map(|i| self.sample(series, i));
            variables.insert(
                name.clone(),
                json!({
                    "values": shown.iter().map(|&i| values[i]).collect::<Vec<_>>(),
                    "least": at((from..=to).min_by(by_value)),
                    "greatest": at((from..=to).max_by(by_value)),
                }),
            );
        }
        json!({
            "t": shown.iter().map(|&i| self.data.times[i]).collect::<Vec<_>>(),
            "variables": variables,
        })
    }

    /// Each variable an equation reads, with its change where the run plots it. An array is
    /// read under its declared name and plotted element by element (`x[1]`), so its
    /// elements are listed. One that is not plotted, a parameter for instance, says so.
    fn reads(&self, names: &Value, from: usize, to: usize) -> Vec<Value> {
        let mut out = Vec::new();
        for name in strings(names) {
            let plotted: Vec<usize> = match self.series(name) {
                Some(one) => vec![one],
                None => (0..self.data.names.len())
                    .filter(|&i| {
                        let rest = self.data.names[i].strip_prefix(name);
                        rest.is_some_and(|r| r.starts_with('['))
                    })
                    .collect(),
            };
            if plotted.is_empty() {
                out.push(json!({ "name": name, "plotted": false }));
            }
            out.extend(plotted.into_iter().map(|s| self.change(s, from, to)));
        }
        out
    }

    /// The block of the prepared system that determines `unknown`, by Rumoca's matching.
    fn block(&self, unknown: &str) -> Option<&Value> {
        let blocks = self.index_reduction?["after"]["blocks"].as_array()?;
        blocks
            .iter()
            .find(|b| b["unknown"] == unknown || strings(&b["unknowns"]).contains(&unknown))
    }

    /// That block's equations, each with what it reads and how that changed.
    fn equations(&self, block: &Value, from: usize, to: usize) -> Value {
        let ids = match block["id"].as_str() {
            Some(one) => vec![one],
            None => strings(&block["ids"]),
        };
        let rows = self
            .index_reduction
            .and_then(|v| v["after"]["incidence"]["rows"].as_array());
        let equations: Vec<Value> = ids
            .iter()
            .take(EQUATIONS)
            .map(|id| {
                let row = rows.and_then(|rows| rows.iter().find(|r| r["id"] == *id));
                json!({
                    "id": id,
                    "text": row.map(|r| r["equation_text"].clone()),
                    "written_at": row.map(|r| r["written_at"].clone()),
                    "reads": row.map(|r| self.reads(&r["reads"], from, to)),
                })
            })
            .collect();
        json!({
            "solves": block["unknown"].as_str().map_or_else(
                || block["unknowns"].clone(),
                |one| json!([one]),
            ),
            "solved_together": block["kind"] != "scalar",
            "equations": equations,
            "equations_not_listed": ids.len().saturating_sub(EQUATIONS),
        })
    }

    /// **The equations behind these**: for each variable they read, its own equation, and so
    /// on back, nearest first. One equation is often only a renaming
    /// (`rho_void = steam.reactivity.rho`), which explains nothing by itself. A state is
    /// followed through its derivative. Variables that never varied in the stretch are not
    /// followed: they are in `reads` with `varied` false.
    fn behind(&self, name: &str, start: &[&Value], from: usize, to: usize) -> Value {
        let next = |found: &Value| -> Vec<String> {
            let equations = found["equations"].as_array().into_iter().flatten();
            equations
                .flat_map(|e| e["reads"].as_array().into_iter().flatten())
                .filter(|r| r["varied"] == true)
                .filter_map(|r| r["name"].as_str().map(str::to_owned))
                .collect()
        };
        let mut seen = std::collections::HashSet::from([name.to_owned()]);
        // A loop's other variables have the equations already given.
        for found in start {
            seen.extend(strings(&found["solves"]).into_iter().map(str::to_owned));
        }
        let mut waiting: std::collections::VecDeque<String> =
            start.iter().flat_map(|found| next(found)).collect();
        let (mut followed, mut left) = (Vec::new(), Vec::new());
        while let Some(name) = waiting.pop_front() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if followed.len() == BEHIND {
                left.push(name);
                continue;
            }
            let state = self
                .series(&name)
                .and_then(|s| self.data.is_state.get(s).copied());
            let block = self.block(&name);
            let through_derivative = block.is_none();
            let Some(block) = block.or_else(|| self.block(&format!("der({name})"))) else {
                let set = self.set_at_events(&name, from, to);
                if !set.is_empty() {
                    followed.push(json!({ "variable": name, "set_at_events": set }));
                }
                continue;
            };
            let found = self.equations(block, from, to);
            seen.extend(strings(&found["solves"]).into_iter().map(str::to_owned));
            waiting.extend(next(&found));
            followed.push(json!({
                "variable": name,
                "is_state": state,
                "these_are_its_derivatives": through_derivative,
                "found": found,
            }));
        }
        json!({ "followed": followed, "not_followed": left })
    }

    /// The `when` definitions and `reinit`s that set `name`.
    fn set_at_events(&self, name: &str, from: usize, to: usize) -> Vec<Value> {
        let Some(record) = self.events_stage else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for action in record["event_actions"].as_array().into_iter().flatten() {
            if action["state"] == name {
                out.push(
                    json!({ "reinit": action["detail"], "trigger": action["trigger"],
                    "guard": action["guard"], "reads": self.reads(&action["reads"], from, to) }),
                );
            }
        }
        let definitions = record["discrete_value_definitions"].as_array();
        for definition in definitions.into_iter().flatten() {
            let targets = strings(&definition["targets"]);
            let Some(at) = targets.iter().position(|t| *t == name) else {
                continue;
            };
            for branch in definition["branches"].as_array().into_iter().flatten() {
                out.push(
                    json!({ "becomes": branch["values"][at], "trigger": branch["trigger"],
                    "guard": branch["guard"], "reads": self.reads(&branch["reads"], from, to) }),
                );
            }
        }
        // A discrete Real's equation is a residual, which names no one target: every one
        // that reads it is given.
        let residuals = record["discrete_real_equations"].as_array();
        for equation in residuals.into_iter().flatten() {
            if strings(&equation["reads"]).contains(&name) {
                out.push(json!({ "equation": format!("0 = {}", equation["residual"].as_str().unwrap_or("?")),
                    "trigger": equation["trigger"], "guard": equation["guard"],
                    "reads": self.reads(&equation["reads"], from, to) }));
            }
        }
        out
    }

    /// **Everything the run and its records say about `name` from sample `from` to sample
    /// `to`**, the same sample for one moment. `None` when the run does not plot `name` or a
    /// sample does not exist.
    ///
    /// `reach` is how much time the mark covers on screen to each side of one moment, and
    /// the facts cover it too: at a jump several samples share a pixel, so the one clicked
    /// can be just past the event the reader is pointing at.
    pub fn facts(&self, name: &str, from: usize, to: usize, reach: f64) -> Option<Value> {
        let series = self.series(name)?;
        let times = &self.data.times;
        let last = times.len().checked_sub(1)?;
        if from > to || to > last {
            return None;
        }
        let (a, b) = if from == to {
            let first = times.partition_point(|t| *t < times[from] - reach);
            let end = times.partition_point(|t| *t <= times[from] + reach);
            (
                first.min(from.saturating_sub(1)),
                end.saturating_sub(1).max(from + 1).min(last),
            )
        } else {
            (from, to)
        };
        // A few more samples around one moment; evenly spaced over a long stretch, with
        // both ends and, where one was clicked, that one.
        let (first, end) = if from == to {
            (
                a.min(from.saturating_sub(AROUND)),
                b.max(from + AROUND).min(last),
            )
        } else {
            (a, b)
        };
        let step = (end - first).div_ceil(OVER).max(1);
        let mut shown: Vec<usize> = (first..=end).step_by(step).chain([from, to, end]).collect();
        shown.sort_unstable();
        shown.dedup();
        let (start, end) = (self.data.times[a], self.data.times[b]);
        let events: Vec<&Value> = self
            .events
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["time"].as_f64().is_some_and(|t| t >= start && t <= end))
            .collect();
        let state = self.data.is_state.get(series).copied();
        let at_events = self.set_at_events(name, a, b);
        let derivative = format!("der({name})");
        let value = self.block(name).map(|block| self.equations(block, a, b));
        let slope = self
            .block(&derivative)
            .map(|block| self.equations(block, a, b));
        let start: Vec<&Value> = value.iter().chain(slope.iter()).collect();
        let behind = self.behind(name, &start, a, b);
        let how = match (state, &value, &slope, at_events.is_empty()) {
            (_, Some(v), _, _) if v["solved_together"] == true => {
                "solved together with other variables: no one of them is the cause of another"
            }
            (_, Some(_), _, _) => "solved from one equation",
            (Some(true), None, _, _) => {
                "a state: the solver integrates its derivative, and only a reinit changes it at once"
            }
            (_, None, _, false) => "changes only at events",
            _ => "no equation was found for it in Rumoca's records; do not guess one",
        };
        let mut together = vec![name.to_owned()];
        for facts in value.iter().chain(slope.iter()).chain([&behind]) {
            names_read(facts, &mut together);
        }
        at_events
            .iter()
            .for_each(|set| names_read(set, &mut together));
        Some(json!({
            "variable": name,
            "from": self.sample(series, from),
            "to": self.sample(series, to),
            "changes_measured_between": [start, end],
            "samples": shown.iter().map(|&i| self.sample(series, i)).collect::<Vec<_>>(),
            "samples_in_range": to - from + 1,
            "side_by_side": self.side_by_side(&together, &shown, a, b),
            "events": events,
            "is_state": state,
            "stands_for": self.data.state_coordinate.get(series),
            "how_its_value_is_found": how,
            "value_equations": value,
            "derivative_equations": slope,
            "set_at_events": at_events,
            "equations_behind": behind,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::{FromWorker, compile_file, simulate_file};

    /// Compile and run a test model, then hand the run and its records to `check`.
    fn with_run(model: &str, check: impl FnOnce(&Run<'_>)) {
        let file =
            std::path::Path::new(crate::manifest_path!("test-models")).join(format!("{model}.mo"));
        let compiled = compile_file(&file, Vec::new()).expect("compiles");
        let FromWorker::Compiled { stages, .. } = compiled else {
            panic!("{model} did not compile");
        };
        let data = simulate_file(&file, model, 3.0, Vec::new()).expect("simulates");
        let events: Value = data
            .events
            .iter()
            .flatten()
            .map(|e| json!({ "time": e.time }))
            .collect();
        check(&Run {
            data: &data,
            events: &events,
            index_reduction: stages.index_reduction.value.as_ref(),
            events_stage: stages.events.value.as_ref(),
        });
    }

    fn names(reads: &Value) -> Vec<&str> {
        let reads = reads.as_array().into_iter().flatten();
        reads.filter_map(|r| r["name"].as_str()).collect()
    }

    /// **The question this was built for**: at a bounce the ball's velocity jumps, and the
    /// facts give both values at that instant, the event, the `reinit` that did it, and the
    /// derivative's equation. The height's equation names `v`, a state, which the incidence
    /// alone leaves out.
    #[test]
    fn a_bounce_is_explained_by_its_event_and_reinit() {
        with_run("BouncingBall", |run| {
            let v = run.series("v").expect("plotted");
            let speeds = &run.data.data[v];
            let i = (1..speeds.len())
                .find(|&i| speeds[i] - speeds[i - 1] > 1.0)
                .expect("a bounce");
            let facts = run.facts("v", i - 1, i, 0.0).expect("facts");
            // Rumoca records the two a rounding error apart, not at one identical time.
            let t = |end: &str| facts[end]["t"].as_f64().expect("a time");
            assert!((t("to") - t("from")).abs() < 1e-9, "one instant");
            assert_eq!(facts["from"]["role"], "EventLeft");
            assert_eq!(facts["events"].as_array().map(Vec::len), Some(1));
            let set = &facts["set_at_events"][0];
            assert_eq!(set["reinit"], "v := -(e*pre(v))");
            assert_eq!(facts["is_state"], true);
            assert_eq!(facts["value_equations"], Value::Null);

            // Clicked a little past the bounce, which is within the mark's reach.
            let near = run.facts("v", i + 2, i + 2, 0.02).expect("facts");
            // Rumoca enters Event Mode twice: `h <= 0` becomes true, then false again.
            assert_eq!(near["events"].as_array().map(Vec::len), Some(2), "{near}");
            let beyond = run.facts("v", i + 2, i + 2, 0.0).expect("facts");
            assert_eq!(
                beyond["events"].as_array().map(Vec::len),
                Some(1),
                "only its own"
            );

            let facts = run.facts("h", i, i, 0.0).expect("facts");
            let equation = &facts["derivative_equations"]["equations"][0];
            assert_eq!(equation["text"], "0 = der(h) - v");
            assert!(names(&equation["reads"]).contains(&"v"), "{equation}");
            assert!(equation["written_at"]["line"].is_u64(), "{equation}");
            assert_eq!(
                facts["set_at_events"],
                json!([]),
                "h is never reinitialised"
            );
            // One step back: `v`, a state, through its derivative.
            let behind = &facts["equations_behind"]["followed"];
            assert_eq!(behind[0]["variable"], "v", "{behind}");
            assert_eq!(behind[0]["these_are_its_derivatives"], true);
            assert_eq!(behind.as_array().map(Vec::len), Some(1), "each once");
        });
    }

    /// A variable that changes only at events gives the definition that sets it, and what
    /// that definition reads.
    #[test]
    fn a_discrete_variable_gives_the_definition_that_sets_it() {
        with_run("ThresholdCounter", |run| {
            for name in ["above", "rises", "crossings"] {
                let facts = run.facts(name, 5, 9, 0.0).expect("facts");
                assert_eq!(facts["how_its_value_is_found"], "changes only at events");
                let set = &facts["set_at_events"];
                assert!(set[0]["becomes"].is_string(), "{name}: {set}");
            }
            let facts = run.facts("above", 5, 9, 0.0).expect("facts");
            assert!(names(&facts["set_at_events"][0]["reads"]).contains(&"x"));
        });
    }

    /// **Variables solved together are said to be**, so none is taken for the cause.
    #[test]
    fn a_loop_names_no_one_cause() {
        with_run("ProportionalLoop", |run| {
            let mut together = run.data.names.iter().filter_map(|name| {
                let facts = run.facts(name, 0, 5, 0.0)?;
                (facts["value_equations"]["solved_together"] == true).then_some(facts)
            });
            let facts = together.next().expect("a loop variable is plotted");
            let how = facts["how_its_value_is_found"].as_str().expect("words");
            assert!(how.contains("no one of them is the cause"), "{how}");
            let equations = facts["value_equations"]["equations"].as_array();
            assert!(equations.is_some_and(|e| e.len() > 1), "{facts}");
        });
    }

    /// **What the equations read is given all through the stretch**, not only at its ends. From
    /// the start of a fall to a moment after the bounce, the speed's least value is in between.
    #[test]
    fn the_variables_behind_a_curve_are_given_side_by_side() {
        with_run("BouncingBall", |run| {
            let v = run.series("v").expect("plotted");
            let last = run.data.times.len() - 1;
            let facts = run.facts("h", 0, last, 0.0).expect("facts");
            let table = &facts["side_by_side"];
            let times = table["t"].as_array().expect("times");
            assert_eq!(times.len(), facts["samples"].as_array().map_or(0, Vec::len));
            for name in ["h", "v"] {
                let row = table["variables"][name]["values"].as_array();
                assert_eq!(row.map(Vec::len), Some(times.len()), "{name}: {table}");
            }
            let least = run.data.data[v]
                .iter()
                .copied()
                .fold(f64::INFINITY, f64::min);
            let said = &table["variables"]["v"]["least"];
            assert_eq!(said["value"].as_f64(), Some(least), "over every sample");
            assert!(said["t"].is_f64(), "{said}");
        });
    }

    /// **A pulse that came and went still counts as having varied**, so it is followed and
    /// listed though its two ends are equal.
    #[test]
    fn a_pulse_between_equal_ends_is_not_called_unchanged() {
        let run_data = |run: &Run<'_>| {
            let mut data = run.data.clone();
            let v = run.series("v").expect("plotted");
            data.data[v][0..=4].copy_from_slice(&[0.0, 1.0, 2.0, 1.0, 0.0]);
            data
        };
        with_run("BouncingBall", |run| {
            let data = run_data(run);
            let run = Run {
                data: &data,
                events: run.events,
                index_reduction: run.index_reduction,
                events_stage: run.events_stage,
            };
            let facts = run.facts("h", 0, 4, 0.0).expect("facts");
            assert_eq!(facts["equations_behind"]["followed"][0]["variable"], "v");
            let v = &facts["side_by_side"]["variables"]["v"];
            assert_eq!(v["greatest"]["value"], 2.0, "{v}");
        });
    }

    /// Nothing is made up: no such curve, no such sample, and a long stretch keeps its ends.
    #[test]
    fn what_is_not_there_gives_nothing() {
        with_run("BouncingBall", |run| {
            let last = run.data.times.len() - 1;
            assert!(run.facts("nobody", 0, 1, 0.0).is_none());
            assert!(run.facts("h", 0, last + 1, 0.0).is_none());
            assert!(run.facts("h", 2, 1, 0.0).is_none());
            let facts = run.facts("h", 0, last, 0.0).expect("facts");
            let samples = facts["samples"].as_array().expect("samples");
            assert!(samples.len() <= OVER + 3, "{}", samples.len());
            assert_eq!(samples.last(), Some(&facts["to"]));
        });
    }
}
