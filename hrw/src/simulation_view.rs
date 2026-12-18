//! **The Simulation tab's content, computed once for live HRW and the compilation report**
//! (charter Decision 20; Doug, 2026-12-04: the report takes the window's tabs, egui's
//! then, Simulation included).
//!
//! Both surfaces draw the trajectories and solver diagnostics from [`to_json`]: the
//! report in `crate::report_plot`, the GPUI window in `gpui/src/plots.rs`. The sentences
//! either surface shows — the non-finite warning, the no-diagnostics note, the hover
//! labels — are here or in `crate::plot_labels`. What differs is what is live: the
//! window's stop-time slider, tolerance menu and ▶ start runs, and the report, which
//! starts nothing, states the settings its run used.
//!
//! **The report's run is a real one.** `hrw --report` compiles and then simulates on the
//! same thread, so the run integrates the preparation the stage tabs show (the retained
//! runtime, `worker::simulate`); live HRW's export uses the run on screen, or starts one
//! exactly as ▶ does and writes the page when it lands.

use serde_json::{Value, json};

use crate::worker::SimData;

/// A simulation as a report carries it: the run's result and the settings it ran with.
#[derive(Clone)]
pub struct ReportSimulation {
    pub result: Result<SimData, String>,
    /// The stop time and tolerance override the run used, when known. A successful run
    /// carries its own (`SimData::t_end`, `SimData::tolerance`); a failed one carries them
    /// only where the caller knew what it asked for.
    pub settings: Option<(f64, Option<f64>)>,
}

/// Stop times a simulation will accept, in seconds.
///
/// **One home, because two consumers now disagree if it has two.** The slider offers this
/// range and `hrw://simulate/<seconds>` is checked against it; a link accepting what the
/// slider cannot show, or refusing what it can, is a contradiction a reader meets rather
/// than a test. `the_simulate_link_and_the_slider_share_one_range` pins them together.
pub const SIM_T_END_RANGE: std::ops::RangeInclusive<f64> = 0.1..=300.0;

/// The tolerances the Simulation pane offers, as powers of ten.
///
/// **Spans the four rows of lecture 1 §4's table** — `1e-4`, `1e-6`, `1e-9`, `1e-12` — with the
/// decades between them, so the exercise that lecture sets can be run from the pane rather than by
/// editing copies of the specimen. Stops at `1e-3` because looser than that is not error control
/// in any useful sense, and at `1e-14` because `f64` runs out of room to tell steps apart.
pub const SIM_TOLERANCE_DECADES: [i32; 12] = [-3, -4, -5, -6, -7, -8, -9, -10, -11, -12, -13, -14];

/// The note shown where solver diagnostics would be, when the backend reports no steps.
pub(crate) const NO_DIAGNOSTICS: &str = "This run used a backend that reports no per-step \
     record. Step size and BDF order come from the Model Exchange session, which the \
     BDF/diffsol integrator drives and the rk45 path does not. The trajectory above is \
     unaffected.";

/// The Simulation tab's plots tab, beside its Summary, on both surfaces.
pub(crate) const PLOTS_LABEL: &str = "Plots";

/// The diagnostics heading, on both surfaces.
pub(crate) const DIAGNOSTICS_HEADING: &str = "Solver diagnostics";

/// The step-size plot's y-axis label, and its series name, on both surfaces.
pub(crate) const STEP_AXIS: &str = "step size h  (log)";
/// The BDF-order plot's y-axis label and series name, on both surfaces.
pub(crate) const ORDER_AXIS: &str = "BDF order k";

/// The legend heading over `n` trajectories, on both surfaces. (It began as the report's
/// alone: egui's legend was its plot library's, which needed no heading.)
pub(crate) fn legend_heading(n: usize) -> String {
    format!(
        "{n} variable{} \u{2014} click a name to hide or show its curve",
        if n == 1 { "" } else { "s" }
    )
}

/// **A trajectory HRW cannot faithfully draw is reported, not quietly rendered**: the
/// series holding non-finite values, and how many each, in the sentence both surfaces
/// show above the plot. `None` when every value is finite.
pub(crate) fn non_finite_sentence(data: &SimData) -> Option<String> {
    let non_finite = data.non_finite_series();
    if non_finite.is_empty() {
        return None;
    }
    let listed: Vec<String> = non_finite
        .iter()
        .map(|(name, n)| format!("{name} ({n})"))
        .collect();
    Some(format!(
        "\u{26a0} non-finite values in: {} \u{2014} the solver returned these, so the curve \
         below is not the whole trajectory",
        listed.join(", "),
    ))
}

/// **One x span for every plot**: the trajectory's samples and the solver's steps
/// together, because BDF steps past the end and interpolates back, so the two disagree
/// (see `App::simulation_pane`). `None` when there is nothing finite to span.
pub(crate) fn x_span(data: &SimData) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for t in data.times.iter().copied() {
        lo = lo.min(t);
        hi = hi.max(t);
    }
    for s in &data.solver_steps {
        lo = lo.min(s.t);
        hi = hi.max(s.t);
    }
    (lo.is_finite() && hi.is_finite() && lo < hi).then_some((lo, hi))
}

/// **A run the model ended with `terminate()`, said where the plots are**: when, and the
/// model's own message. `None` when the run went to its stop time. Rumoca counts a
/// terminate as a normal end, so nothing else on either surface would say why the curves
/// stop short of the stop time.
pub(crate) fn termination_sentence(data: &SimData) -> Option<String> {
    let stop = data.termination.as_ref()?;
    Some(format!(
        "The model called terminate() at t = {}, before the stop time {}, so the run ends \
         there: \u{201c}{}\u{201d}",
        stop.time, data.t_end, stop.message
    ))
}

/// What the run used. The report shows it in place of the window's controls; the window
/// shows it too, on the Simulation tab's Summary.
pub(crate) fn settings_sentence(t_end: f64, tolerance: Option<f64>) -> String {
    format!(
        "Simulated to t = {t_end}, with {}.",
        tolerance_phrase(tolerance)
    )
}

/// What a run that failed was asked to do: its settings, without claiming it simulated.
pub(crate) fn failed_settings_sentence(t_end: f64, tolerance: Option<f64>) -> String {
    format!(
        "Asked to simulate to t = {t_end}, with {}.",
        tolerance_phrase(tolerance)
    )
}

fn tolerance_phrase(tolerance: Option<f64>) -> String {
    match tolerance {
        None => "the model's tolerance (its experiment annotation, or the solver default when \
                 it declares none)"
            .to_owned(),
        Some(t) => format!("tolerance {t:e}, overriding the model's"),
    }
}

/// **What the run did, in a few sentences** (the Simulation tab's Summary, on both
/// surfaces): the samples and variables, the states Rumoca reports, and the solver's
/// steps — their count, the range of step sizes and orders, and how often integration
/// restarted (`plot_labels::step_runs`).
pub(crate) fn summary_lines(data: &SimData) -> Vec<String> {
    let states = data.is_state.iter().filter(|s| **s).count();
    let t_last = data.times.last().copied().unwrap_or_default();
    let mut out = vec![format!(
        "The run integrated to t = {t_last} (stop time {}): {} samples of {} variables, {} of \
         them states.",
        data.t_end,
        data.times.len(),
        data.names.len(),
        states,
    )];
    out.extend(termination_sentence(data));
    let steps = &data.solver_steps;
    if steps.is_empty() {
        out.push(NO_DIAGNOSTICS.to_owned());
        return out;
    }
    let (h_lo, h_hi) = steps
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
            (lo.min(s.h), hi.max(s.h))
        });
    let (k_lo, k_hi) = steps.iter().fold((usize::MAX, 0), |(lo, hi), s| {
        (lo.min(s.order), hi.max(s.order))
    });
    let restarts = crate::plot_labels::step_runs(steps).len().saturating_sub(1);
    out.push(format!(
        "The solver took {} steps, of size {h_lo:.3e} to {h_hi:.3e}, at BDF order {k_lo} to \
         {k_hi}.",
        steps.len()
    ));
    out.push(if restarts == 0 {
        "No step began inside a step already taken: integration never went back.".to_owned()
    } else {
        format!(
            "Integration restarted {restarts} time{}: each time, a step began inside a step \
             already taken.",
            if restarts == 1 { "" } else { "s" }
        )
    });
    if let Some(warning) = non_finite_sentence(data) {
        out.push(warning);
    }
    out
}

/// A value for the page: finite as a number, otherwise `null` (JSON has no infinity),
/// which the page leaves out of the curve, as the window does.
fn finite(v: f64) -> Value {
    if v.is_finite() { json!(v) } else { Value::Null }
}

/// **The Simulation tab's data for the report.** `not_run` is why there is no run, when
/// there is none (the compile stopped before solve lowering, say).
///
/// - `settings`, `error`, `non_finite`, `termination`: sentences, as above.
/// - `times`, and per series its `name`, its `color` (`colors::series_color`), its
///   `values`, and the `segments` it is drawn in (broken only where Rumoca published an
///   event's two sides, `worker::event_segments`).
/// - `x_span`, and `diagnostics`: per step its interval and hover label
///   (`plot_labels::solver_step_label`), and the drawn runs of step size (on a log axis,
///   `plot_labels::log_step`) and BDF order (`plot_labels::run_drawings`); or `null` and
///   the note, when the backend reported no steps.
/// - `label`: the trajectory hover's format (`plot_labels::trajectory_label`), as decimal
///   places, so the page prints exactly what the window prints.
pub fn to_json(sim: Option<&ReportSimulation>, not_run: Option<&str>) -> Value {
    let Some(sim) = sim else {
        return json!({
            "simulated": false,
            "not_run": not_run.unwrap_or("This report was written without a simulation run."),
        });
    };
    let settings = match &sim.result {
        // A terminated run did not simulate to its stop time, so it is not said to.
        Ok(data) if data.termination.is_some() => {
            Some(failed_settings_sentence(data.t_end, data.tolerance))
        }
        Ok(data) => Some(settings_sentence(data.t_end, data.tolerance)),
        Err(_) => sim
            .settings
            .map(|(t_end, tolerance)| failed_settings_sentence(t_end, tolerance)),
    };
    let data = match &sim.result {
        Err(e) => {
            return json!({ "simulated": false, "settings": settings, "error": e });
        }
        Ok(data) => data,
    };
    let series: Vec<Value> = data
        .names
        .iter()
        .zip(&data.data)
        .enumerate()
        .map(|(i, (name, values))| {
            let segments: Vec<[usize; 2]> =
                crate::worker::event_segments(data.trace_roles.as_deref(), values.len())
                    .into_iter()
                    .map(|r| [r.start, r.end])
                    .collect();
            json!({
                "name": name,
                "color": crate::colors::series_color(i).hex(),
                "values": values.iter().copied().map(finite).collect::<Vec<_>>(),
                "segments": segments,
            })
        })
        .collect();
    let rows = &data.solver_steps;
    let diagnostics = (!rows.is_empty()).then(|| {
        let runs = |value: &dyn Fn(&crate::plot_labels::StepRow) -> f64| {
            crate::plot_labels::run_drawings(rows, value)
                .into_iter()
                .map(|run| json!({ "kept": run.kept, "discarded": run.discarded }))
                .collect::<Vec<_>>()
        };
        json!({
            "steps": rows.iter().enumerate().map(|(i, r)| json!({
                "start": r.start,
                "t": r.t,
                "label": crate::plot_labels::solver_step_label(rows, Some(i), (r.t, r.h)),
            })).collect::<Vec<_>>(),
            "step_size": runs(&|r| crate::plot_labels::log_step(r.h)),
            "order": runs(&|r| r.order as f64),
            "step_axis": STEP_AXIS,
            "order_axis": ORDER_AXIS,
            "step_color": crate::colors::SOLVER_STEP_SIZE.hex(),
            "order_color": crate::colors::SOLVER_BDF_ORDER.hex(),
        })
    });
    json!({
        "simulated": true,
        "settings": settings,
        "summary": summary_lines(data),
        "non_finite": non_finite_sentence(data),
        "termination": termination_sentence(data),
        "times": data.times,
        "legend": legend_heading(series.len()),
        "series": series,
        "x_span": x_span(data),
        "diagnostics_heading": DIAGNOSTICS_HEADING,
        "diagnostics": diagnostics,
        "no_diagnostics": NO_DIAGNOSTICS,
        "label": {
            "t_decimals": crate::plot_labels::TRAJECTORY_T_DECIMALS,
            "value_decimals": crate::plot_labels::TRAJECTORY_VALUE_DECIMALS,
        },
        "tracked_color": crate::colors::TRACKED_GOLD.hex(),
    })
}

/// **The vertical span that fits some curves inside a time window**, padded by 5 %: what
/// a walk's plot stop sets, so the y-axis fits the curves the stop is about over the
/// times it looks at (Doug, 2026-12-17), not over the whole run. The report's page fits
/// the same way (`report_plot`'s `fitY`). Samples that are `None` are skipped; with no
/// spread, the span is one either side of the value.
pub fn fitted_span<'a>(
    times: &[f64],
    curves: impl IntoIterator<Item = &'a [Option<f64>]>,
    from: f64,
    to: f64,
) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for values in curves {
        for (t, v) in times.iter().zip(values) {
            if let Some(v) = v
                && (from..=to).contains(t)
            {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
    }
    if lo >= hi {
        let middle = if lo.is_finite() { lo } else { 0.0 };
        return (middle - 1.0, middle + 1.0);
    }
    let pad = (hi - lo) * 0.05;
    (lo - pad, hi + pad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plot_labels::StepRow;

    /// Only the samples inside the window count, and a flat or empty window still gets a
    /// span to draw in.
    #[test]
    fn a_span_fits_the_curves_inside_the_window() {
        let times = [0.0, 1.0, 2.0, 3.0];
        let a = [Some(0.0), Some(10.0), Some(20.0), Some(1000.0)];
        let b = [Some(5.0), None, Some(-10.0), Some(0.0)];
        let (lo, hi) = fitted_span(&times, [&a[..], &b[..]], 1.0, 2.0);
        assert!(
            (lo - -11.5).abs() < 1e-9 && (hi - 21.5).abs() < 1e-9,
            "{lo} {hi}"
        );
        assert_eq!(fitted_span(&times, [&a[..]], 0.0, 0.5), (-1.0, 1.0));
        assert_eq!(fitted_span(&times, [&a[..]], 9.0, 10.0), (-1.0, 1.0));
    }

    fn data(steps: Vec<StepRow>) -> SimData {
        SimData {
            times: vec![0.0, 0.5, 1.0],
            names: vec!["x".to_owned(), "y".to_owned()],
            data: vec![vec![0.0, 1.0, 2.0], vec![1.0, f64::INFINITY, 3.0]],
            n_states: 1,
            is_state: vec![true, false],
            state_coordinate: vec![None, None],
            has_discontinuities: false,
            solver_steps: steps,
            t_end: 1.0,
            tolerance: Some(1e-6),
            termination: None,
            trace_roles: None,
        }
    }

    /// **A run the model ended with `terminate()` says so**, with the time and the model's
    /// message, in the summary and above the plots; and its settings no longer claim it
    /// simulated to the stop time. A run that went the whole way says nothing of the kind.
    #[test]
    fn a_terminated_run_says_where_and_why_it_stopped() {
        let mut stopped = data(Vec::new());
        stopped.t_end = 300.0;
        stopped.termination = Some(crate::worker::SimTermination {
            time: 72.5,
            message: "three times its starting power".to_owned(),
        });
        let sim = ReportSimulation {
            result: Ok(stopped.clone()),
            settings: None,
        };
        let j = to_json(Some(&sim), None);
        let said = j["termination"].as_str().expect("the stop is said");
        assert!(said.contains("t = 72.5") && said.contains("three times its starting power"));
        assert!(
            said.contains("300"),
            "beside the stop time it fell short of: {said}"
        );
        assert!(
            j["settings"]
                .as_str()
                .unwrap()
                .starts_with("Asked to simulate to t = 300"),
            "not \"Simulated to\": {}",
            j["settings"]
        );
        assert_eq!(summary_lines(&stopped)[1], said, "the summary says it too");

        let whole = to_json(
            Some(&ReportSimulation {
                result: Ok(data(Vec::new())),
                settings: None,
            }),
            None,
        );
        assert!(whole["termination"].is_null());
        assert!(
            whole["settings"]
                .as_str()
                .unwrap()
                .starts_with("Simulated to")
        );
    }

    /// **The run's data, with its sentences**: the settings the run used, the
    /// non-finite warning (and the value itself left out of the curve), the series
    /// colours, and each step's hover label from `plot_labels`.
    #[test]
    fn a_run_carries_its_settings_sentences_and_labels() {
        let steps = vec![
            StepRow {
                start: 0.0,
                t: 0.4,
                h: 0.4,
                order: 1,
            },
            StepRow {
                start: 0.4,
                t: 1.1,
                h: 0.7,
                order: 2,
            },
        ];
        let sim = ReportSimulation {
            result: Ok(data(steps.clone())),
            settings: None,
        };
        let j = to_json(Some(&sim), None);
        assert_eq!(j["simulated"], true);
        assert_eq!(
            j["settings"],
            "Simulated to t = 1, with tolerance 1e-6, overriding the model's."
        );
        assert_eq!(
            j["non_finite"],
            non_finite_sentence(&data(Vec::new())).unwrap()
        );
        assert!(j["non_finite"].as_str().unwrap().contains("y (1)"));
        assert_eq!(
            j["series"][1]["values"],
            serde_json::json!([1.0, null, 3.0])
        );
        assert_eq!(
            j["series"][0]["color"],
            crate::colors::series_color(0).hex()
        );
        // The page's words are Rust's: the axes, and a legend sentence counting what it draws.
        assert_eq!(j["legend"], legend_heading(2));
        assert_eq!(j["diagnostics"]["step_axis"], STEP_AXIS);
        assert_eq!(j["diagnostics"]["order_axis"], ORDER_AXIS);
        assert_eq!(
            j["x_span"],
            serde_json::json!([0.0, 1.1]),
            "the steps past the end widen it"
        );
        assert_eq!(
            j["diagnostics"]["steps"][1]["label"],
            crate::plot_labels::solver_step_label(&steps, Some(1), (1.1, 0.7))
        );
        let none = ReportSimulation {
            result: Ok(data(Vec::new())),
            settings: None,
        };
        let j = to_json(Some(&none), None);
        assert!(j["diagnostics"].is_null());
        assert_eq!(j["no_diagnostics"], NO_DIAGNOSTICS);
    }

    /// **No run, or a failed one, is said so**, with the reason or the error.
    #[test]
    fn no_run_and_a_failed_run_are_stated() {
        let j = to_json(None, Some("Not simulated: x."));
        assert_eq!(j["simulated"], false);
        assert_eq!(j["not_run"], "Not simulated: x.");
        let failed = ReportSimulation {
            result: Err("diverged".to_owned()),
            settings: Some((2.0, None)),
        };
        let j = to_json(Some(&failed), None);
        assert_eq!(j["error"], "diverged");
        assert!(
            j["settings"]
                .as_str()
                .unwrap()
                .starts_with("Asked to simulate to t = 2, with the model's tolerance")
        );
        let unknown = ReportSimulation {
            result: Err("diverged".to_owned()),
            settings: None,
        };
        assert!(
            to_json(Some(&unknown), None)["settings"].is_null(),
            "unknown settings are not invented"
        );
    }

    /// **The report's lines break where Rumoca's roles say, for every series, and a
    /// steep jump in the values breaks nothing.** `y` leaps from 1 to 1000 between rows 1
    /// and 2 with no event there; the one break is between rows 2 and 3, the event.
    #[test]
    fn the_segments_follow_rumocas_event_rows() {
        use crate::worker::MeTraceRole::{EventLeft, Initialization, Nominal, Settled};
        let mut run = data(Vec::new());
        run.times = vec![0.0, 0.5, 0.75, 0.75, 1.0];
        run.data = vec![
            vec![0.0, 1.0, 2.0, -2.0, -1.0],
            vec![1.0, 1.0, 1000.0, 1000.0, 1001.0],
        ];
        run.trace_roles = Some(vec![Initialization, Nominal, EventLeft, Settled, Nominal]);
        let sim = ReportSimulation {
            result: Ok(run),
            settings: None,
        };
        let j = to_json(Some(&sim), None);
        for series in j["series"].as_array().expect("series") {
            assert_eq!(
                series["segments"],
                json!([[0, 3], [3, 5]]),
                "{}: one break, at the event",
                series["name"]
            );
        }
    }
}
