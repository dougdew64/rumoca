//! **The Simulation tab's content, computed once for live HRW and the report**
//! (charter Decision 20; Doug, 2026-12-04: the report takes the window's tabs, egui's
//! then, Simulation included).
//!
//! Both surfaces draw the trajectories and solver diagnostics from [`to_json`]: the
//! report in `crate::report_plot`, the GPUI window in `gpui/src/plots.rs`. The sentences
//! either surface shows — the non-finite warning, the no-diagnostics note, the hover
//! labels — are here or in `crate::plot_labels`. What differs is what is live: the
//! window's stop-time slider, tolerance menu and *Start simulation* start runs, and the report, which
//! starts nothing, states the settings its run used.
//!
//! **The report's run is a real one.** `hrw --report` compiles and then simulates on the
//! same thread, so the run integrates the preparation the stage tabs show (the retained
//! runtime, `worker::simulate`); live HRW's export uses the run on screen, or starts one
//! exactly as *Start simulation* does and writes the page when it lands.

use serde_json::{Value, json};

use crate::worker::{RunEnd, SimData};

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
/// editing copies of the model. Stops at `1e-3` because looser than that is not error control
/// in any useful sense, and at `1e-14` because `f64` runs out of room to tell steps apart.
pub const SIM_TOLERANCE_DECADES: [i32; 12] = [-3, -4, -5, -6, -7, -8, -9, -10, -11, -12, -13, -14];

/// The note shown where solver diagnostics would be, when the backend reports no steps.
pub(crate) const NO_DIAGNOSTICS: &str = "This run used a backend that reports no per-step \
     record. Rumoca reports step size and BDF order for the BDF/diffsol integrator; the \
     RK-like run's steps pass through the same Model Exchange session, but Rumoca's entry \
     for that run does not report them. The trajectory above is unaffected.";

/// The same, for a model with no continuous states.
const NOTHING_INTEGRATED: &str = "This model has no continuous states, so there was nothing to \
     integrate: the run evaluates its equations at each output time, and no solver steps or \
     BDF orders exist.";

/// Why no solver steps are shown: there was nothing to integrate, the backend reports none, or a run still going has taken
/// too many to draw at every update (`worker::RunEnd::Going`).
fn no_steps_note(data: &SimData) -> String {
    match data.end {
        RunEnd::Going { steps } if steps > 0 => format!(
            "The solver has taken {steps} steps so far, too many to draw while the run goes. \
             They are drawn when it ends."
        ),
        _ if data.n_states == 0 => NOTHING_INTEGRATED.to_owned(),
        _ => NO_DIAGNOSTICS.to_owned(),
    }
}

/// The Simulation tab's plots tab, beside its Summary, on both surfaces.
pub(crate) const PLOTS_LABEL: &str = "Plots";

/// The diagnostics heading, on both surfaces.
pub(crate) const DIAGNOSTICS_HEADING: &str = "Solver diagnostics";

/// The step-size plot's y-axis label, and its series name, on both surfaces.
pub(crate) const STEP_AXIS: &str = "step size h  (log)";
/// The BDF-order plot's y-axis label and series name, on both surfaces.
pub(crate) const ORDER_AXIS: &str = "BDF order k";

/// The legend heading on the report's page. **Since 2026-12-23 the legend lists only the
/// curves on the plot** (Doug: the list of every variable took the room and hid what
/// mattered); the rest are added from the browser beneath (`variable_browser`).
pub(crate) const LEGEND_HEADING: &str = "On the plot \u{2014} click a name to take its curve off";

/// The legend heading in the GPUI window, whose names are text to select and copy, so
/// a name can go into a question, and whose dots take the curves off (2026-12-18).
pub const WINDOW_LEGEND_HEADING: &str = "On the plot \u{2014} click a dot to take its curve \
     off; drag across a name, or double-click it, to select it";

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

/// **A run the reader stopped, said where the plots are**: the time it had reached and
/// the stop time it was given. `None` for a whole run, and for one still going.
pub(crate) fn stopped_sentence(data: &SimData) -> Option<String> {
    let RunEnd::Stopped { at } = data.end else {
        return None;
    };
    Some(format!(
        "Stopped at t = {} of {}: this is the run up to there.",
        crate::compile_report::six_figures(at),
        data.t_end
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
/// steps — their count, the range of step sizes and orders, and how often and when
/// integration restarted (`plot_labels::step_runs`); then each event Rumoca entered Event
/// Mode for. This form names no root's source: the page's is
/// [`summary_lines_with_roots`].
#[cfg(test)]
pub(crate) fn summary_lines(data: &SimData) -> Vec<String> {
    summary_lines_with_roots(data, &[])
}

/// **A root condition's place in the model's source**: the line it was written on
/// (counted from 1) and its text, read from the span Solve lowering recorded for its
/// program (`events.root_conditions.program_spans`), and the file, when it is not the
/// model's own: `Some("Rbmk.mo")` for a condition written in a neighbour of `Night.mo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSource {
    pub line: u32,
    pub text: String,
    pub file: Option<String>,
}

/// **Each root condition's source, by its position in the runtime root-condition
/// vector** — the position Rumoca reports for a crossing (`MeEventRecord::crossed_roots`).
///
/// `solve_lowering` is Solve lowering's record (the serialized `SolveProblem`), and
/// `files` the compile unit as the run compiled it (`SimData::unit_sources`): each file's
/// URI and text, the model's own first. **A position maps to a program by Rumoca's own
/// answer**: the record's root-condition block is read back as the `ScalarProgramBlock`
/// it was serialized from, and its `program_index_for_output` names the program, so a
/// program with several outputs (a shared call's roots) is counted as Rumoca counts it.
/// HRW once read position i as program i, which named every root after such a program
/// from its neighbour's condition (sweep, 2026-12-23). The positions are the block's
/// `output_count`, the model-root count Rumoca's indicator plan uses; a position no
/// program fills, and a block that does not read back, name nothing. A span is resolved only in the file its source id names (Rumoca's
/// `source_id_for_name` of the URI) — **never against another file**, where it would name
/// a line that exists and is not the right one — so a span from a file outside the unit,
/// such as a library's, stays `None`, as does any span whose bytes are not in the text.
pub fn root_sources(
    solve_lowering: Option<&Value>,
    files: &[(String, String)],
) -> Vec<Option<RootSource>> {
    let Some(record) = solve_lowering else {
        return Vec::new();
    };
    if files.is_empty() {
        return Vec::new();
    }
    let Ok(block) = serde_json::from_value::<rumoca_ir_solve::ScalarProgramBlock>(
        record["events"]["root_conditions"].clone(),
    ) else {
        return Vec::new();
    };
    let spans = block.program_spans();
    // Each file's source id, as Rumoca derives it from the name it was registered under.
    let ids: Vec<u64> = files
        .iter()
        .map(|(name, _)| rumoca_core::source_id_for_name(name).0)
        .collect();
    (0..block.output_count())
        .map(|position| {
            let span = spans.get(block.program_index_for_output(position)?)?;
            let which = ids.iter().position(|id| span.source.0 == *id)?;
            let (name, text) = &files[which];
            let (start, end) = (span.start.0, span.end.0);
            let found = text.get(start..end)?;
            Some(RootSource {
                line: text[..start].matches('\n').count() as u32 + 1,
                text: found.to_owned(),
                file: (which > 0).then(|| file_name(name)),
            })
        })
        .collect()
}

/// **A crossing past the model's root conditions is a delay discontinuity**: Rumoca's
/// indicator plan numbers the delays after the model's roots (`model_root_count + i`), so
/// with the roots known (`roots`, one per root-condition output), index `roots.len() + i`
/// is delay `i`. `None` when it is one of the roots, or the roots are not known (sweep,
/// 2026-12-23: it read as an unnamed root).
fn delay_index(index: usize, roots: &[Option<RootSource>]) -> Option<usize> {
    (!roots.is_empty() && index >= roots.len()).then(|| index - roots.len())
}

/// A URI's last part: `Rbmk.mo` for `/home/…/models/Rbmk.mo`.
fn file_name(uri: &str) -> String {
    uri.rsplit(['/', '\\']).next().unwrap_or(uri).to_owned()
}

/// A crossed root as prose: `root 0, “h <= 0” (line 10)`, `root 1, “h >= h_fail”
/// (Rbmk.mo line 380)` for a neighbour's, or `root 3` when its source is not known.
fn root_phrase(index: usize, roots: &[Option<RootSource>]) -> String {
    if let Some(delay) = delay_index(index, roots) {
        return format!("delay discontinuity {delay}");
    }
    match roots.get(index).and_then(Option::as_ref) {
        // Quotation marks, not backticks: the Summary is plain text on both surfaces.
        Some(root) => format!(
            "root {index}, \u{201c}{}\u{201d} ({}line {})",
            root.text,
            root.file
                .as_deref()
                .map_or(String::new(), |file| format!("{file} ")),
            root.line
        ),
        None => format!("root {index}"),
    }
}

/// **The run's events as markers on the plots** (Doug, 2026-12-23): one per event Rumoca
/// entered Event Mode for, at its time, with a short `label` (the crossed conditions'
/// text, or Rumoca's cause when no condition crossed) and the `detail` the pointer shows:
/// the time, the cause in Rumoca's own name, and each root crossed with its source. Both
/// surfaces draw these as they are; neither words an event itself. Empty when Rumoca
/// reported no events.
fn markers_json(data: &SimData, roots: &[Option<RootSource>]) -> Value {
    let Some(events) = &data.events else {
        return json!([]);
    };
    let mut before = None;
    events
        .iter()
        .map(|event| {
            let at = moment(event.time, before);
            before = Some(event.time);
            let named: Vec<String> = event
                .crossed_roots
                .iter()
                .map(|&index| match roots.get(index).and_then(Option::as_ref) {
                    Some(root) => root.text.clone(),
                    None => match delay_index(index, roots) {
                        Some(delay) => format!("delay discontinuity {delay}"),
                        None => format!("root {index}"),
                    },
                })
                .collect();
            let label = if named.is_empty() {
                format!("{:?}", event.cause)
            } else {
                named.join(" and ")
            };
            let mut detail = format!("Rumoca event, {at}\n{:?}", event.cause);
            for &index in &event.crossed_roots {
                detail.push_str(&format!("\ncrossing {}", root_phrase(index, roots)));
            }
            for index in &event.crossed_deadlines {
                detail.push_str(&format!("\ncrossing deadline {index}"));
            }
            json!({ "t": event.time, "label": label, "detail": detail })
        })
        .collect()
}

/// The check box that shows or hides the run's event markers, on both surfaces.
pub const EVENTS_TOGGLE: &str = "Events";
/// Its tooltip.
pub const EVENTS_TOGGLE_TIP: &str = "Mark each event Rumoca entered Event Mode for with a \
     dashed line; point at one to see its time, cause and the condition that crossed";

/// The events as the page carries them (see [`to_json_with_roots`]); `null` when Rumoca
/// reported none.
fn events_json(data: &SimData, roots: &[Option<RootSource>]) -> Value {
    let Some(events) = &data.events else {
        return Value::Null;
    };
    events
        .iter()
        .map(|event| {
            let crossed: Vec<Value> = event
                .crossed_roots
                .iter()
                .map(|&index| match roots.get(index).and_then(Option::as_ref) {
                    Some(root) => json!({
                        "index": index, "line": root.line, "text": root.text, "file": root.file,
                    }),
                    None => json!({ "index": index }),
                })
                .collect();
            json!({
                "time": event.time,
                "cause": format!("{:?}", event.cause),
                "roots": crossed,
                "deadlines": event.crossed_deadlines,
            })
        })
        .collect()
}

/// How many events the Summary lists one by one; the rest are counted.
const EVENTS_LISTED: usize = 12;

/// **The moments of the run, as Summary lines**: each event Rumoca entered Event Mode for,
/// with its cause in Rumoca's own name and the roots that crossed; and the times the
/// solver restarted integration. The first [`EVENTS_LISTED`] are listed; the rest counted.
fn moment_lines(data: &SimData, roots: &[Option<RootSource>]) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(events) = &data.events {
        if events.is_empty() {
            out.push("Rumoca entered Event Mode at no time during the run.".to_owned());
        } else {
            out.push(format!(
                "Rumoca entered Event Mode {} time{}:",
                events.len(),
                if events.len() == 1 { "" } else { "s" }
            ));
            let mut before: Option<f64> = None;
            for event in events.iter().take(EVENTS_LISTED) {
                let at = moment(event.time, before);
                before = Some(event.time);
                let crossed: Vec<String> = event
                    .crossed_roots
                    .iter()
                    .map(|&index| root_phrase(index, roots))
                    .chain(
                        event
                            .crossed_deadlines
                            .iter()
                            .map(|index| format!("deadline {index}")),
                    )
                    .collect();
                out.push(if crossed.is_empty() {
                    format!("\u{2022} {at}: {:?}", event.cause)
                } else {
                    format!(
                        "\u{2022} {at}: {:?}, crossing {}",
                        event.cause,
                        crossed.join(" and ")
                    )
                });
            }
            if events.len() > EVENTS_LISTED {
                out.push(format!(
                    "\u{2022} and {} more",
                    events.len() - EVENTS_LISTED
                ));
            }
        }
    }
    out
}

/// A moment's time as the Summary writes it: `t = 0.451524`, to six figures. When the
/// moment before it reads the same at six figures, it says how much later this one is,
/// so two events an instant apart (a bounce, then its condition turning back) do not
/// read as one event listed twice.
fn moment(time: f64, before: Option<f64>) -> String {
    let written = crate::compile_report::six_figures(time);
    match before {
        Some(before) if crate::compile_report::six_figures(before) == written => {
            format!("t = {written} (again, {:.1e} s later)", time - before)
        }
        _ => format!("t = {written}"),
    }
}

/// When each integration restart began (`plot_labels::step_runs`), the first
/// [`EVENTS_LISTED`] of them, and how many more there were.
fn restart_times(data: &SimData) -> String {
    let runs = crate::plot_labels::step_runs(&data.solver_steps);
    let mut before = None;
    let starts: Vec<String> = runs
        .iter()
        .skip(1)
        .map(|run| {
            let start = data.solver_steps[run.start].start;
            let at = moment(start, before);
            before = Some(start);
            at.trim_start_matches("t = ").to_owned()
        })
        .collect();
    let more = starts.len().saturating_sub(EVENTS_LISTED);
    let listed: Vec<&str> = starts
        .iter()
        .take(EVENTS_LISTED)
        .map(String::as_str)
        .collect();
    format!(
        "t = {}{}",
        listed.join(", "),
        if more > 0 {
            format!(", and {more} more")
        } else {
            String::new()
        }
    )
}

/// **What the run did, in a few sentences** (the Simulation tab's Summary, on both
/// surfaces): the counts ([`summary_core`]), then the run's moments ([`moment_lines`]),
/// each crossed root named by `roots`.
pub(crate) fn summary_lines_with_roots(
    data: &SimData,
    roots: &[Option<RootSource>],
) -> Vec<String> {
    let mut out = summary_core(data);
    out.extend(moment_lines(data, roots));
    out
}

/// The Summary's counting sentences: samples, states (and which), steps, restarts (and
/// when).
fn summary_core(data: &SimData) -> Vec<String> {
    let states = data.is_state.iter().filter(|s| **s).count();
    let t_last = data.times.last().copied().unwrap_or_default();
    let mut out: Vec<String> = stopped_sentence(data).into_iter().collect();
    let did = match data.end {
        RunEnd::Going { .. } => "is going, and has reached",
        RunEnd::Whole | RunEnd::Stopped { .. } => "integrated to",
    };
    out.push(format!(
        "The run {did} t = {t_last} (stop time {}): {} samples of {} variables, {} of \
         them states.",
        data.t_end,
        data.times.len(),
        data.names.len(),
        states,
    ));
    out.extend(termination_sentence(data));
    let named: Vec<&str> = data
        .names
        .iter()
        .zip(&data.is_state)
        .filter(|(_, s)| **s)
        .map(|(n, _)| n.as_str())
        .collect();
    if !named.is_empty() {
        out.push(format!("The states Rumoca reports: {}.", named.join(", ")));
    }
    let steps = &data.solver_steps;
    if steps.is_empty() {
        out.push(no_steps_note(data));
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
            "Integration restarted {restarts} time{}, at {}: each time, a step began inside \
             a step already taken.",
            if restarts == 1 { "" } else { "s" },
            restart_times(data)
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
/// - `settings`, `error`, `non_finite`, `termination` (the model's `terminate()`, or the
///   reader's stop): sentences, as above.
/// - `times`, and per series its `name`, its `color` (`colors::series_color`), its
///   `values`, and the `segments` it is drawn in (broken only where Rumoca published an
///   event's two sides, `worker::event_segments`).
/// - `x_span`, and `diagnostics`: per step its interval and hover label
///   (`plot_labels::solver_step_labels`), and the drawn runs of step size (on a log axis,
///   `plot_labels::log_step`) and BDF order (`plot_labels::run_drawings`); or `null` and
///   the note, when the backend reported no steps.
/// - `label`: the trajectory hover's format (`plot_labels::trajectory_label`), as decimal
///   places, so the page prints exactly what the window prints.
pub fn to_json(sim: Option<&ReportSimulation>, not_run: Option<&str>) -> Value {
    to_json_with_roots(sim, not_run, &[])
}

/// [`to_json`], naming each root condition an event crossed by its source (`roots`,
/// from [`root_sources`]; a root it does not cover is named by its index alone). Adds:
///
/// - `events`: per event Rumoca entered Event Mode for, its `time`, its `cause` in
///   Rumoca's own name (`MeEventCause`: `StateEvent`, `TimeEvent`, …), and `roots`, each
///   crossed root's `index` with its `line` and `text` where they are known.
/// - `diagnostics.steps[i].h` and `.order`: each step's size and BDF order as numbers,
///   which a walk's marks read (`walk_marks`).
pub fn to_json_with_roots(
    sim: Option<&ReportSimulation>,
    not_run: Option<&str>,
    roots: &[Option<RootSource>],
) -> Value {
    let facts = RunFacts {
        roots: roots.to_vec(),
        in_conditions: Default::default(),
    };
    to_json_with_facts(sim, not_run, &facts)
}

/// **What Solve lowering says about a run's variables and events**, read once for the
/// Simulation tab: each root condition's source ([`root_sources`]) and the variables the
/// root conditions read (`variable_browser::condition_variables`).
#[derive(Debug, Clone, Default)]
pub struct RunFacts {
    pub roots: Vec<Option<RootSource>>,
    pub in_conditions: std::collections::BTreeSet<String>,
}

impl RunFacts {
    /// From Solve lowering's record and the compile unit as the run compiled it
    /// (`SimData::unit_sources`).
    pub fn read(solve_lowering: Option<&Value>, files: &[(String, String)]) -> Self {
        Self {
            roots: root_sources(solve_lowering, files),
            in_conditions: crate::variable_browser::condition_variables(solve_lowering),
        }
    }
}

/// [`to_json_with_roots`], with the variable browser's marks too: `browser`
/// (`variable_browser::browser_json`).
pub fn to_json_with_facts(
    sim: Option<&ReportSimulation>,
    not_run: Option<&str>,
    facts: &RunFacts,
) -> Value {
    let roots = facts.roots.as_slice();
    let Some(sim) = sim else {
        return json!({
            "simulated": false,
            "not_run": not_run.unwrap_or("This report was written without a simulation run."),
        });
    };
    let settings = match &sim.result {
        // A run that ended early, or has not ended, did not simulate to its stop time, so
        // it is not said to.
        Ok(data) if data.termination.is_some() || data.end != RunEnd::Whole => {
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
            "steps": rows.iter().zip(crate::plot_labels::solver_step_labels(rows)).map(|(r, label)| json!({
                "start": r.start,
                "t": r.t,
                "h": r.h,
                "order": r.order,
                "label": label,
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
        "summary": summary_lines_with_roots(data, roots),
        "events": events_json(data, roots),
        "markers": markers_json(data, roots),
        "events_toggle": EVENTS_TOGGLE,
        "events_toggle_tip": EVENTS_TOGGLE_TIP,
        "event_color": crate::colors::EVENT_MARKER.hex(),
        "moment_color": crate::colors::MOMENT_MARKER.hex(),
        "non_finite": non_finite_sentence(data),
        // Why the curves end before the stop time, when they do.
        "termination": stopped_sentence(data).or_else(|| termination_sentence(data)),
        "times": data.times,
        "legend": LEGEND_HEADING,
        // Whether the curves start shown, and what the plot says while none is: the
        // window's rule, so the page and the window open a large run the same way.
        "shown_at_first": shown_at_first(series.len()),
        "none_shown": none_shown_note(series.len(), 0),
        "series": series,
        "browser": crate::variable_browser::browser_json(data, &facts.in_conditions),
        "x_span": x_span(data),
        "diagnostics_heading": DIAGNOSTICS_HEADING,
        "diagnostics": diagnostics,
        "no_diagnostics": no_steps_note(data),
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

/// **The lowest and highest a drawn line gets between two times**, including where it crosses
/// them, so a line that spans the whole window without a point in it still counts. Infinite
/// (`lo > hi`) when none of it is there.
pub fn heights_within(points: &[[f64; 2]], from: f64, to: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut reach = |y: f64| {
        lo = lo.min(y);
        hi = hi.max(y);
    };
    for [t, y] in points {
        if (from..=to).contains(t) {
            reach(*y);
        }
    }
    for pair in points.windows(2) {
        let ([t0, y0], [t1, y1]) = (pair[0], pair[1]);
        for edge in [from, to] {
            if t0 < edge && edge < t1 {
                reach(y0 + (y1 - y0) * (edge - t0) / (t1 - t0));
            }
        }
    }
    (lo, hi)
}

/// **The most curves the window's plot shows before the reader chooses.** One y-axis for
/// `Night`'s 276 variables shows none of them: a few large ones flatten the rest (Doug,
/// 2026-12-22). Up to this many, every curve starts shown, as before; past it, none does,
/// and the reader picks from the legend or opens a walk, whose stops choose for him.
pub const MOST_SHOWN_AT_FIRST: usize = 12;

/// Whether a run's curves start shown, by how many there are ([`MOST_SHOWN_AT_FIRST`]).
pub fn shown_at_first(curves: usize) -> bool {
    curves <= MOST_SHOWN_AT_FIRST
}

/// What the window's plot says while no curve is shown, or `None` when one is.
pub fn none_shown_note(curves: usize, shown: usize) -> Option<String> {
    (curves > 0 && shown == 0).then(|| {
        format!(
            "No curve is shown: {curves} on one axis would hide one another. Add one from \
             the variables beneath the plot (Start here suggests some), or open a walk."
        )
    })
}

/// **A curve on a logarithmic axis**: each value's base-10 logarithm, and `None` where the
/// value is zero or negative, which a logarithm cannot show. Drawn through the same
/// gap-breaking as any curve, so no line is drawn across such a value. Reactivity is
/// negative for much of `Night`, so those stretches are absent on a log axis, and the
/// axis's heading ([`trajectory_axis`]) says so.
pub fn log_values(values: &[Option<f64>]) -> Vec<Option<f64>> {
    values
        .iter()
        .map(|v| v.filter(|v| *v > 0.0).map(f64::log10))
        .collect()
}

/// The trajectories' axis heading, linear or logarithmic.
pub fn trajectory_axis(log: bool) -> &'static str {
    if log {
        "value, log scale (zero and negative values are not drawn)"
    } else {
        "value"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plot_labels::StepRow;

    /// A line that crosses the window with no point inside it still has a height there.
    #[test]
    fn heights_within_a_window_include_its_edges() {
        let line = [[0.0, 0.0], [10.0, 100.0], [20.0, 100.0]];
        assert_eq!(heights_within(&line, 4.0, 6.0), (40.0, 60.0));
        assert_eq!(heights_within(&line, 5.0, 20.0), (50.0, 100.0));
        assert_eq!(
            heights_within(&line, f64::NEG_INFINITY, f64::INFINITY),
            (0.0, 100.0)
        );
        let (lo, hi) = heights_within(&line, 30.0, 40.0);
        assert!(lo > hi, "nothing there");
    }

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

    /// **A large run starts with nothing plotted, a small one with everything**, and the
    /// window says why when nothing is shown (Doug, 2026-12-22: `Night`'s 276 curves on one
    /// axis). A log axis drops what a logarithm cannot show rather than inventing it.
    #[test]
    fn many_curves_start_hidden_and_a_log_axis_drops_what_it_cannot_show() {
        assert!(shown_at_first(2));
        assert!(shown_at_first(MOST_SHOWN_AT_FIRST));
        assert!(!shown_at_first(276));
        assert!(none_shown_note(276, 0).is_some_and(|n| n.contains("276")));
        assert_eq!(none_shown_note(276, 1), None);
        assert_eq!(
            none_shown_note(0, 0),
            None,
            "a run with no curves has nothing to choose"
        );

        let logs = log_values(&[Some(100.0), Some(0.0), Some(-3.0), None, Some(0.01)]);
        assert_eq!(logs, [Some(2.0), None, None, None, Some(-2.0)]);
        assert!(trajectory_axis(true).contains("not drawn"));
        assert_eq!(trajectory_axis(false), "value");
    }

    /// Solve lowering's record, holding two root programs with these spans and placements.
    /// A Solve lowering record whose root conditions are `programs`, each with its
    /// span, built by Rumoca and serialized as the record holds them.
    fn lowering(
        programs: Vec<Vec<rumoca_ir_solve::LinearOp>>,
        spans: Vec<rumoca_core::Span>,
    ) -> Value {
        let block = rumoca_ir_solve::ScalarProgramBlock::with_program_spans(programs, spans)
            .expect("a valid block");
        json!({ "events": { "root_conditions": serde_json::to_value(&block).unwrap() } })
    }

    /// A root program storing `outputs` values.
    fn root_program(outputs: usize) -> Vec<rumoca_ir_solve::LinearOp> {
        use rumoca_ir_solve::LinearOp;
        let mut ops = vec![LinearOp::Const { dst: 0, value: 1.0 }];
        ops.extend((0..outputs).map(|_| LinearOp::StoreOutput { src: 0 }));
        ops
    }

    /// **A root is named by its span, in the file its source id names and only there,
    /// through the program Rumoca says produces it.** A span in a file outside the compile
    /// unit stays unnamed. A program with two outputs (a shared call's roots) gives both
    /// positions its span, and the program after it keeps its own: HRW read position i as
    /// program i until 2026-12-23, naming every later root from its neighbour. A root in a
    /// neighbour of the model's file is named with that file's name (Night's
    /// `h >= h_fail`, written in `Rbmk.mo`).
    #[test]
    fn a_root_is_named_by_its_span_in_its_own_file() {
        use rumoca_core::{Span, source_id_for_name};
        let text = "model M\n  Real h;\nequation\n  when h <= 0 then\n";
        let other = "model N\n  Real g;\nequation\n  when g > 1 then\n";
        let at = text.find("h <= 0").unwrap();
        let near = other.find("g > 1").unwrap();
        let spans = vec![
            Span::from_offsets(source_id_for_name("/m/M.mo"), at, at + 6),
            Span::from_offsets(source_id_for_name("/m/N.mo"), near, near + 5),
        ];
        let unit = [
            ("/m/M.mo".to_owned(), text.to_owned()),
            ("/m/N.mo".to_owned(), other.to_owned()),
        ];
        let named = root_sources(
            Some(&lowering(
                vec![root_program(1), root_program(1)],
                spans.clone(),
            )),
            &unit,
        );
        let first = RootSource {
            line: 4,
            text: "h <= 0".to_owned(),
            file: None,
        };
        let second = RootSource {
            line: 4,
            text: "g > 1".to_owned(),
            file: Some("N.mo".to_owned()),
        };
        assert_eq!(named, [Some(first.clone()), Some(second.clone())]);
        assert_eq!(
            root_phrase(1, &named),
            "root 1, \u{201c}g > 1\u{201d} (N.mo line 4)"
        );
        // Past the two roots, the plan's delays.
        assert_eq!(root_phrase(3, &named), "delay discontinuity 1");
        assert_eq!(root_phrase(3, &[]), "root 3", "roots unknown: not guessed");
        let alone = root_sources(
            Some(&lowering(
                vec![root_program(1), root_program(1)],
                spans.clone(),
            )),
            &unit[..1],
        );
        assert_eq!(
            alone,
            [Some(first.clone()), None],
            "a file outside the unit is not searched"
        );
        // Must-fire: the first program stores two roots, so position 2 is program 1.
        let shared = root_sources(
            Some(&lowering(vec![root_program(2), root_program(1)], spans)),
            &unit,
        );
        assert_eq!(
            shared,
            [Some(first.clone()), Some(first), Some(second)],
            "both of a shared program's roots are its own, and the next keeps its span"
        );
        assert!(
            root_sources(Some(&json!({ "events": { "root_conditions": {} } })), &unit).is_empty(),
            "a block that does not read back names nothing"
        );
    }

    /// **Each event becomes one marker**, at its time, labelled by the condition that
    /// crossed (or Rumoca's cause, for a time event), with the detail the pointer shows;
    /// a run Rumoca reported no events for has none.
    #[test]
    fn each_event_is_a_marker_naming_what_crossed() {
        use crate::worker::{MeEventCause, SimEvent};
        let mut run = data(Vec::new());
        run.events = Some(vec![
            SimEvent {
                time: 4.0,
                cause: MeEventCause::TimeEvent,
                crossed_roots: Vec::new(),
                crossed_deadlines: Vec::new(),
            },
            SimEvent {
                time: 41.168_684,
                cause: MeEventCause::StateEvent,
                crossed_roots: vec![0, 1],
                crossed_deadlines: Vec::new(),
            },
        ]);
        let roots = [
            Some(RootSource {
                line: 231,
                text: "P_MW > 530".to_owned(),
                file: None,
            }),
            None,
        ];
        let markers = markers_json(&run, &roots);
        assert_eq!(markers[0]["t"], 4.0);
        assert_eq!(markers[0]["label"], "TimeEvent");
        assert_eq!(markers[0]["detail"], "Rumoca event, t = 4\nTimeEvent");
        assert_eq!(markers[1]["label"], "P_MW > 530 and root 1");
        assert_eq!(
            markers[1]["detail"],
            "Rumoca event, t = 41.1687\nStateEvent\ncrossing root 0, \u{201c}P_MW > 530\u{201d} \
             (line 231)\ncrossing root 1"
        );
        run.events = None;
        assert_eq!(markers_json(&run, &roots), json!([]));
        let page = to_json_with_roots(
            Some(&ReportSimulation {
                result: Ok(run),
                settings: None,
            }),
            None,
            &roots,
        );
        assert_eq!(page["events_toggle"], EVENTS_TOGGLE);
        assert_eq!(page["event_color"], crate::colors::EVENT_MARKER.hex());
    }

    /// **The Summary lists each event with Rumoca's cause and the root it crossed**, and
    /// says when two events share a time at six figures; the page carries the same events,
    /// and each step's size and order as numbers.
    #[test]
    fn the_summary_lists_each_event_and_the_root_it_crossed() {
        use crate::worker::{MeEventCause, SimEvent};
        let step = |start: f64, t: f64, order| StepRow {
            start,
            t,
            h: t - start,
            order,
        };
        let mut run = data(vec![step(0.0, 0.5, 1), step(0.5, 0.75, 2)]);
        let event = |time, roots: Vec<usize>, cause| SimEvent {
            time,
            cause,
            crossed_roots: roots,
            crossed_deadlines: Vec::new(),
        };
        run.events = Some(vec![
            event(0.451_524, vec![0], MeEventCause::StateEvent),
            event(0.451_524 + 1e-14, vec![0], MeEventCause::StateEvent),
            event(0.6, Vec::new(), MeEventCause::TimeEvent),
        ]);
        let roots = [Some(RootSource {
            line: 10,
            text: "h <= 0".to_owned(),
            file: None,
        })];
        let lines = summary_lines_with_roots(&run, &roots);
        let said = lines.join("\n");
        assert!(said.contains("The states Rumoca reports: x."), "{said}");
        assert!(
            said.contains("Rumoca entered Event Mode 3 times:"),
            "{said}"
        );
        assert!(
            said.contains(
                "\u{2022} t = 0.451524: StateEvent, crossing root 0, \u{201c}h <= 0\u{201d} (line 10)"
            ),
            "{said}"
        );
        assert!(
            said.contains("t = 0.451524 (again, 1.0e-14 s later): StateEvent"),
            "{said}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line == "\u{2022} t = 0.6: TimeEvent"),
            "a time event crosses no root: {said}"
        );
        let j = to_json_with_roots(
            Some(&ReportSimulation {
                result: Ok(run.clone()),
                settings: None,
            }),
            None,
            &roots,
        );
        assert_eq!(j["events"][0]["cause"], "StateEvent");
        assert_eq!(j["events"][0]["roots"][0]["text"], "h <= 0");
        assert_eq!(j["events"][2]["roots"], json!([]));
        assert_eq!(j["diagnostics"]["steps"][1]["order"], 2);
        assert_eq!(j["diagnostics"]["steps"][1]["h"], 0.25);
        // Without roots, a crossed root is named by its index alone.
        let unnamed = summary_lines_with_roots(&run, &[]).join("\n");
        assert!(unnamed.contains("crossing root 0\n"), "{unnamed}");
        // A run Rumoca reported no events for says nothing about events.
        run.events = None;
        assert!(
            !summary_lines_with_roots(&run, &[])
                .join("\n")
                .contains("Event Mode")
        );
    }

    /// **A run the reader stopped says so first, wherever the run is described**, and does
    /// not claim its stop time; one still going says that.
    #[test]
    fn a_stopped_run_says_how_far_it_got() {
        let mut run = data(Vec::new());
        run.t_end = 50.0;
        run.end = RunEnd::Stopped { at: 1.25 };
        let json = |run: &SimData| {
            to_json(
                Some(&ReportSimulation {
                    result: Ok(run.clone()),
                    settings: None,
                }),
                None,
            )
        };
        let said = "Stopped at t = 1.25 of 50: this is the run up to there.";
        let j = json(&run);
        assert_eq!(j["summary"][0], said);
        assert_eq!(j["termination"], said, "beside the plots too");
        let asked = |j: &Value| j["settings"].as_str().unwrap().starts_with("Asked to");
        assert!(asked(&j), "{}", j["settings"]);
        run.end = RunEnd::Going { steps: 30_000 };
        let j = json(&run);
        assert!(asked(&j) && j["termination"].is_null());
        let first = j["summary"][0].as_str().unwrap();
        assert!(first.starts_with("The run is going"), "{first}");
        let note = j["no_diagnostics"].as_str().unwrap();
        assert!(note.contains("30000 steps so far"), "{note}");
        run.end = RunEnd::Whole;
        run.n_states = 0;
        let note = json(&run)["no_diagnostics"].to_string();
        assert!(note.contains("no continuous states"), "{note}");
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
            end: crate::worker::RunEnd::Whole,
            trace_roles: None,
            unit_sources: Vec::new(),
            events: None,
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
        assert_eq!(j["legend"], LEGEND_HEADING);
        // Two curves start shown; the note is there for when the reader hides both.
        assert_eq!(j["shown_at_first"], true);
        assert_eq!(j["none_shown"], none_shown_note(2, 0).unwrap());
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
