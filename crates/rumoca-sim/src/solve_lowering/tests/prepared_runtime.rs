//! `prepare_runtime_observed` + `simulate_prepared_runtime_with_optional_step_records`
//! is `simulate_with_optional_step_records`'s `Auto` arm split in two, so a
//! caller can inspect the lowering and then integrate that same artifact.
//! These pin that splitting it changes nothing about the run.

use super::*;
use crate::SimResult;

const OSCILLATOR: &str = r#"
model PreparedOscillator
  parameter Real omega = 2.0;
  Real x(start = 1.0);
  Real v(start = 0.0);
equation
  der(x) = v;
  der(v) = -omega ^ 2 * x;
end PreparedOscillator;
"#;

fn auto_options() -> SimOptions {
    SimOptions {
        t_end: 1.0,
        solver_mode: SimSolverMode::Auto,
        ..SimOptions::default()
    }
}

#[test]
fn a_prepared_runtime_integrates_exactly_as_the_combined_entry() {
    let model = compile(OSCILLATOR, "PreparedOscillator");
    let opts = auto_options();

    let (combined, combined_steps) =
        crate::simulate_with_optional_step_records(&model, &opts).unwrap();

    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let (split, split_steps) =
        crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts).unwrap();

    assert_eq!(split.names, combined.names);
    assert_eq!(
        split.times, combined.times,
        "the split run sampled different times"
    );
    assert_eq!(
        split.data, combined.data,
        "the split run integrated differently"
    );
    assert_eq!(
        split_steps.map(|steps| steps.len()),
        combined_steps.map(|steps| steps.len()),
        "the split run reported a different step count",
    );
}

#[test]
fn the_split_entry_refuses_a_mode_it_cannot_honour() {
    let model = compile(OSCILLATOR, "PreparedOscillator");
    for mode in [
        SimSolverMode::Bdf,
        SimSolverMode::RkLike,
        SimSolverMode::VelImplicit,
        SimSolverMode::FixedStep,
    ] {
        let opts = SimOptions {
            solver_mode: mode,
            ..auto_options()
        };
        let mut observed = false;
        let refused = crate::prepare_runtime_observed(&model, &opts, |_| observed = true);
        assert!(
            matches!(
                refused,
                Err(crate::SimulationDiagnosticError::RuntimePreparation { .. })
            ),
            "{mode:?}: preparation must refuse, not run Auto in its place",
        );
        assert!(!observed, "{mode:?}: refused before any lowering");

        let runtime = crate::prepare_runtime_observed(&model, &auto_options(), |_| {}).unwrap();
        assert!(
            matches!(
                crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts),
                Err(crate::SimulationDiagnosticError::RuntimePreparation { .. })
            ),
            "{mode:?}: integration must refuse, not run Auto in its place",
        );
    }
}

/// The split entry against the **unobserved** run, `simulate_with_diagnostics`.
///
/// [`a_prepared_runtime_integrates_exactly_as_the_combined_entry`] compares the
/// split entry with `simulate_with_optional_step_records`, whose `Auto` arm *is*
/// the split entry, so it cannot see the split drift from what an ordinary
/// caller gets. This compares it with the entry no observation touches.
///
/// Two models take `Auto`'s BDF path and one its RK-like fallback:
/// `UndefinedInitialLinearization` is upstream's own trigger
/// (`auto_selects_explicit_host_for_undefined_initial_directional_derivative`),
/// whose initial BDF linearization is unavailable, so `select_auto_integrator`
/// returns `RkLike` and the split entry must integrate it as the unobserved
/// run does.
#[test]
fn the_split_entry_integrates_exactly_as_the_unobserved_run() {
    let mut paths = Vec::new();
    for (source, name) in [
        (OSCILLATOR, "PreparedOscillator"),
        (ALIASED_DECAY, "AliasedDecay"),
        (
            UNDEFINED_INITIAL_LINEARIZATION,
            "UndefinedInitialLinearization",
        ),
    ] {
        let model = compile(source, name);
        let opts = auto_options();
        let unobserved = crate::simulate_with_diagnostics(&model, &opts).unwrap();
        let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
        let (split, steps) =
            crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts).unwrap();
        assert_eq!(split.names, unobserved.names, "{name}");
        assert_eq!(
            split.times, unobserved.times,
            "{name}: different sample times"
        );
        assert_eq!(
            split.data, unobserved.data,
            "{name}: integrated differently"
        );
        paths.push((name, steps.is_some()));
    }
    // Non-vacuity: step records exist only on the BDF path (the RK-like host
    // reports none), so this pins which path was compared.
    assert_eq!(
        paths,
        vec![
            ("PreparedOscillator", true),
            ("AliasedDecay", true),
            ("UndefinedInitialLinearization", false),
        ],
        "the first two models must take the BDF path, the third the RK-like one",
    );
}

/// `root^3 = x` at `x = 0`: a finite value with an infinite sensitivity, so
/// the initial BDF linearization is unavailable and `Auto` selects RK-like.
const UNDEFINED_INITIAL_LINEARIZATION: &str = r#"
model UndefinedInitialLinearization
  Real x(start = 0, fixed = true);
  output Real root;
equation
  root^3 = x;
  der(x) = root;
end UndefinedInitialLinearization;
"#;

const ALIASED_DECAY: &str = r#"
model AliasedDecay
  Real x(start = 1.0);
  Real y;
equation
  der(x) = -x;
  y = x;
end AliasedDecay;
"#;

#[test]
fn both_preparation_traces_record_the_run_that_was_integrated() {
    use rumoca_phase_solve::preparation_trace::{self as solve_trace, SolvePreparationEvent};
    use rumoca_phase_structural::preparation_trace::{
        self as structural_trace, AnalysisContext, PreparationEvent,
    };

    let model = compile(ALIASED_DECAY, "AliasedDecay");
    let opts = auto_options();

    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let (unobserved, _) =
        crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts).unwrap();

    structural_trace::start_capture();
    solve_trace::start_capture();
    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let solve_events = solve_trace::take_capture();
    let structural_events = structural_trace::take_capture();
    let (observed, _) =
        crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts).unwrap();

    assert_eq!(
        observed.data, unobserved.data,
        "capturing preparation changed the simulation it observed",
    );

    // The four source transforms, in the order the solve path runs them, and
    // the alias quotient is the one that fires on `y = x`.
    let transforms: Vec<_> = solve_events
        .iter()
        .filter_map(|event| match event {
            SolvePreparationEvent::Transform {
                transform, after, ..
            } => Some((*transform, after.is_some())),
            _ => None,
        })
        .collect();
    use solve_trace::SourceTransform as T;
    assert_eq!(
        transforms,
        vec![
            (T::FoldEvaluableParameters, false),
            (T::InlineAnnotatedCalls, false),
            (T::QuotientAliases, true),
            (T::FoldConstantValues, false),
        ],
    );
    assert!(
        solve_events
            .iter()
            .any(|event| matches!(event, SolvePreparationEvent::Route(_))),
        "no selection route was recorded: {solve_events:?}",
    );
    assert!(
        matches!(
            solve_events.last(),
            Some(SolvePreparationEvent::Selected { integrated, .. }) if integrated == &["x"]
        ),
        "the selection must be recorded last and integrate x: {solve_events:?}",
    );

    // The structural side saw the quotient and then analysed the source.
    assert!(
        structural_events
            .iter()
            .any(|event| matches!(event, PreparationEvent::AliasQuotient { report, .. } if report.eliminated_count() == 1)),
        "the alias quotient that eliminated y was not recorded",
    );
    let (report, source_incidence) = structural_events
        .iter()
        .find_map(|event| match event {
            PreparationEvent::StructuralAnalysis {
                context: AnalysisContext::Source,
                outcome: Ok(report),
                incidence: Some(incidence),
                ..
            } => Some((report, incidence)),
            _ => None,
        })
        .expect("the source analysis the reducer started from was not recorded");
    // The captured incidence is the system the report matched: one row per
    // matched equation, and every matched unknown is one of its columns. (The
    // quotient keeps `y` with `y = x` as its definition, so both remain.)
    assert_eq!(source_incidence.rows.len(), report.n_equations);
    assert_eq!(source_incidence.unknowns.len(), report.n_unknowns);
    for (_, unknown) in &report.matching {
        assert!(
            source_incidence.unknowns.contains(unknown),
            "matched unknown {unknown} is not a column of the captured incidence",
        );
    }
}

/// **A rewriting transform records which input equation each output equation came
/// from**, from the rebuild that copied it rather than by assuming the order is kept:
/// the alias quotient on `y = x` returns both equations, each mapped to the input owner
/// it was rebuilt from. With no equation renderer installed, no rewritten text is
/// recorded (there is nothing to print it with), rather than an empty string.
#[test]
fn a_rewriting_transform_records_where_each_equation_came_from() {
    use rumoca_phase_solve::preparation_trace::{self as solve_trace, SolvePreparationEvent};

    let model = compile(ALIASED_DECAY, "AliasedDecay");
    let opts = auto_options();
    solve_trace::start_capture();
    crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let events = solve_trace::take_capture();

    let quotient = events
        .iter()
        .find_map(|event| match event {
            SolvePreparationEvent::Transform {
                transform: solve_trace::SourceTransform::QuotientAliases,
                after: Some(after),
                sources,
                rewritten,
                ..
            } => Some((
                after.continuous_equations,
                sources.clone(),
                rewritten.clone(),
            )),
            _ => None,
        })
        .expect("the alias quotient rewrites `y = x`");
    let (equations, sources, rewritten) = quotient;
    assert_eq!(
        sources,
        Some((0..equations).collect::<Vec<_>>()),
        "each output equation is mapped to the input equation it was rebuilt from",
    );
    assert!(
        rewritten.is_empty(),
        "no renderer installed, so no text recorded"
    );

    // The transforms that returned nothing record no map.
    assert!(events.iter().all(|event| match event {
        SolvePreparationEvent::Transform {
            after: None,
            sources,
            ..
        } => sources.is_none(),
        _ => true,
    }));
}

#[test]
fn the_observer_sees_the_lowered_model_once_and_before_integration() {
    let model = compile(OSCILLATOR, "PreparedOscillator");
    let opts = auto_options();

    let mut observed_states = Vec::new();
    let runtime = crate::prepare_runtime_observed(&model, &opts, |lowered| {
        observed_states.push(lowered.model().state_scalar_count());
    })
    .unwrap();

    assert_eq!(
        observed_states,
        vec![2],
        "the observer must fire exactly once, with the two states this model integrates",
    );
    let (result, _) =
        crate::simulate_prepared_runtime_with_optional_step_records(runtime, &opts).unwrap();
    assert_eq!(result.n_states, 2);
}

/// Two masses tied by `x1 = x2`: a high-index system, so preparation runs
/// several analyses and the reducer records its search.
const TIED_MASSES: &str = r#"
model TiedMasses
  Real x1(start = 1.0);
  Real x2;
  Real v1;
  Real v2;
  Real f;
equation
  der(x1) = v1;
  der(x2) = v2;
  der(v1) = -x1 + f;
  der(v2) = -f;
  x1 = x2;
end TiedMasses;
"#;

/// **A live listener watches exactly the run the capture records.** Every
/// analysis it hears begin carries the same steps, in the same order, as the
/// captured analysis at the same position, and its reduction records are the
/// captured ones — so a tool stepping through preparation live and one replaying
/// the capture afterwards cannot disagree about what happened.
#[test]
fn the_live_listener_hears_exactly_the_captured_preparation() {
    use rumoca_phase_structural::preparation_trace::{
        self as structural_trace, AnalysisContext, LiveStep, PreparationEvent,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Heard {
        analyses: Vec<(AnalysisContext, Vec<String>)>,
        reductions: Vec<String>,
    }
    let heard = Rc::new(RefCell::new(Heard::default()));
    let sink = Rc::clone(&heard);

    let model = compile(TIED_MASSES, "TiedMasses");
    structural_trace::start_capture();
    structural_trace::set_live_listener(Some(Box::new(move |step| {
        let mut heard = sink.borrow_mut();
        match step {
            LiveStep::AnalysisBegin(context) => heard.analyses.push((context, Vec::new())),
            LiveStep::Analysis { record, .. } => {
                if let Some((_, steps)) = heard.analyses.last_mut() {
                    steps.push(format!("{record:?}"));
                }
            }
            LiveStep::Reduction(record) => heard.reductions.push(format!("{record:?}")),
            // `LiveStep` is `#[non_exhaustive]`; a step this test does not
            // compare is not heard.
            _ => {}
        }
    })));
    let _ = crate::prepare_runtime_observed(&model, &auto_options(), |_| {});
    structural_trace::set_live_listener(None);
    let captured = structural_trace::take_capture();

    let mut captured_analyses = Vec::new();
    let mut captured_reductions = Vec::new();
    for event in &captured {
        match event {
            PreparationEvent::StructuralAnalysis {
                context,
                incidence: Some(_),
                trace,
                ..
            } => captured_analyses.push((
                *context,
                trace
                    .as_ref()
                    .expect("start_capture keeps every analysis's steps")
                    .records
                    .iter()
                    .map(|record| format!("{record:?}"))
                    .collect::<Vec<_>>(),
            )),
            PreparationEvent::Reduction(record) => captured_reductions.push(format!("{record:?}")),
            _ => {}
        }
    }

    let heard = heard.borrow();
    assert!(
        captured_analyses.len() >= 2 && !captured_reductions.is_empty(),
        "a high-index model must run several analyses and a reduction search, or this \
         compares nothing: {} analyses, {} reduction records",
        captured_analyses.len(),
        captured_reductions.len(),
    );
    assert_eq!(
        heard.analyses, captured_analyses,
        "the live steps differ from the captured analyses"
    );
    assert_eq!(
        heard.reductions, captured_reductions,
        "the live reduction records differ from the captured ones"
    );
}

/// **A step policy changes what is remembered, never what preparation does.**
/// The same high-index model prepared under `StepCapture::All` and under
/// `StepCapture::Only([Source])` runs the same analyses with the same outcomes
/// and the same reduction records; only the steps differ, and only where the
/// policy says. Without this, a cheaper capture could silently show a different
/// run, which is the one thing the capture must never do.
#[test]
fn a_step_policy_changes_only_which_steps_are_kept() {
    use rumoca_phase_structural::preparation_trace::{
        self as structural_trace, AnalysisContext, PreparationEvent, StepCapture,
    };

    let model = compile(TIED_MASSES, "TiedMasses");
    let run = |steps: StepCapture| {
        structural_trace::start_capture_with(steps);
        let _ = crate::prepare_runtime_observed(&model, &auto_options(), |_| {});
        structural_trace::take_capture()
    };
    let summary = |events: &[PreparationEvent]| -> Vec<String> {
        events
            .iter()
            .map(|event| match event {
                PreparationEvent::StructuralAnalysis {
                    context, outcome, ..
                } => format!("{context:?} {outcome:?}"),
                other => format!("{other:?}"),
            })
            .collect()
    };
    let all = run(StepCapture::All);
    let source_only = run(StepCapture::Only(vec![AnalysisContext::Source]));
    assert_eq!(
        summary(&all),
        summary(&source_only),
        "the step policy changed the preparation's analyses or records"
    );

    let mut non_source = 0;
    for event in &source_only {
        if let PreparationEvent::StructuralAnalysis { context, trace, .. } = event {
            if *context == AnalysisContext::Source {
                assert!(
                    trace.as_ref().is_some_and(|t| !t.records.is_empty()),
                    "the Source analysis lost the steps the policy keeps"
                );
            } else {
                non_source += 1;
                assert!(trace.is_none(), "{context:?} kept steps the policy drops");
            }
        }
    }
    assert!(
        non_source > 0,
        "a high-index model must run analyses beyond Source, or this checks nothing"
    );
}

const BOUNCING: &str = r#"
model PreparedBounce
  Real h(start = 1.0, fixed = true);
  Real v(start = 0.0, fixed = true);
equation
  der(h) = v;
  der(v) = -9.81;
  when h < 0 then
    reinit(v, -0.8 * pre(v));
  end when;
end PreparedBounce;
"#;

/// **The trace roles are one per published row, on both integrators, and a
/// bounce publishes its two sides as `EventLeft` then `Settled`.**
///
/// The pair is the claim a plot relies on to break a curve: the left row holds
/// the falling velocity and the settled row the reinitialized one, at one
/// instant. Checking the velocity across each pair is what makes this
/// non-vacuous: roles that were merely the right length would pass the first
/// assertion and fail this one.
///
/// Each bounce is **two** events about 1e-14 s apart: the bounce, then
/// `h < 0` turning false again once `v` points up. The second has a pair of its
/// own and no jump, so a pair is not by itself a discontinuity; it is where
/// one may be.
#[test]
fn the_observed_run_reports_a_role_for_every_row() {
    use rumoca_solver::fmi_me::step_observation::MeTraceRole;

    let model = compile(BOUNCING, "PreparedBounce");
    let opts = SimOptions {
        t_end: 2.0,
        ..auto_options()
    };
    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let (result, run) = crate::simulate_prepared_runtime_observed(runtime, &opts).unwrap();
    let roles = run
        .trace_roles
        .expect("a session ran, so it reported roles");
    assert_eq!(roles.len(), result.times.len(), "one role per row");
    assert_eq!(
        roles[0],
        MeTraceRole::Initialization,
        "row 0 is the initial point"
    );

    let v = result.names.iter().position(|n| n == "v").unwrap();
    let pairs: Vec<usize> = (1..roles.len())
        .filter(|&i| roles[i - 1] == MeTraceRole::EventLeft && roles[i] == MeTraceRole::Settled)
        .collect();
    let mut bounces = 0;
    for &i in &pairs {
        let (left, settled) = (result.data[v][i - 1], result.data[v][i]);
        assert!(
            (result.times[i] - result.times[i - 1]).abs() < 1e-9,
            "row {i}: the two sides are one instant"
        );
        if left < 0.0 && settled > 0.0 {
            bounces += 1;
        } else {
            assert!(
                (left - settled).abs() < 1e-9,
                "row {i}: an event that is not a bounce leaves v alone ({left} -> {settled})"
            );
        }
    }
    // Dropped from 1 m with restitution 0.8: bounces at about 0.45, 1.17 and 1.75 s.
    assert_eq!(bounces, 3, "three bounces within 2 s");
    assert_eq!(
        pairs.len(),
        6,
        "each bounce, then its condition turning false"
    );

    // The RK-like path runs in the same session, so it reports roles too.
    let model = compile(
        UNDEFINED_INITIAL_LINEARIZATION,
        "UndefinedInitialLinearization",
    );
    let opts = auto_options();
    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let (result, run) = crate::simulate_prepared_runtime_observed(runtime, &opts).unwrap();
    assert!(
        run.steps.is_none(),
        "the RK-like path still reports no steps"
    );
    assert_eq!(
        run.trace_roles.map(|roles| roles.len()),
        Some(result.times.len()),
        "and a role for every row"
    );
}

/// **The observed run reports each event it entered Event Mode for, and which
/// root crossed.** The bouncing model has one root condition, `h < 0`, at
/// position 0 of the root-condition vector, so each event is a located state
/// event that crossed root 0, and its time is one of the trace's event
/// instants (an EventLeft row followed by a Settled row).
#[test]
fn the_observed_run_reports_each_event_and_the_root_that_crossed() {
    use rumoca_solver::fmi_me::MeEventCause;
    use rumoca_solver::fmi_me::step_observation::MeTraceRole;

    let model = compile(BOUNCING, "PreparedBounce");
    let opts = SimOptions {
        t_end: 2.0,
        ..auto_options()
    };
    let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
    let (result, run) = crate::simulate_prepared_runtime_observed(runtime, &opts).unwrap();
    let roles = run.trace_roles.expect("a session ran");
    let events = run.events.expect("a session ran, so it reported events");
    let instants: Vec<f64> = (1..roles.len())
        .filter(|&i| roles[i - 1] == MeTraceRole::EventLeft && roles[i] == MeTraceRole::Settled)
        .map(|i| result.times[i])
        .collect();
    assert_eq!(
        events.len(),
        instants.len(),
        "one event per event instant of the trace: {events:?}"
    );
    for (event, instant) in events.iter().zip(&instants) {
        assert!(
            (event.time - instant).abs() < 1e-9,
            "{event:?} is the instant at {instant}"
        );
        assert_eq!(event.cause, MeEventCause::StateEvent, "{event:?}");
        assert_eq!(event.crossed_roots, [0], "the one root crossed: {event:?}");
        assert!(event.crossed_deadlines.is_empty());
    }
}

/// Copies the trace each time it is lent, and sets the host's stop flag once a
/// row at or past `stop_at` is recorded.
struct Watcher {
    lent: Vec<SimResult>,
    steps: usize,
    stop_at: f64,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl rumoca_solver::fmi_me::step_observation::MeStepObserver for Watcher {
    fn observe(&mut self, _: rumoca_solver::fmi_me::step_observation::MeStepEvent) {
        self.steps += 1;
    }

    fn observe_trace(&mut self, trace: &rumoca_solver::fmi_me::step_observation::MeTraceSoFar<'_>) {
        self.lent.push(trace.to_result());
        if trace.times().last().is_some_and(|t| *t >= self.stop_at) {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// The first `rows` rows of two results are the same.
fn assert_same_beginning(part: &SimResult, whole: &SimResult, rows: usize) {
    assert_eq!(part.names, whole.names);
    assert_eq!(part.times[..rows], whole.times[..rows]);
    for (name, (part, whole)) in part.names.iter().zip(part.data.iter().zip(&whole.data)) {
        assert_eq!(part[..rows], whole[..rows], "{name}");
    }
}

/// **A watched run is the unwatched run, and what the watcher is lent is its
/// beginning; a run its host stops keeps the beginning it had.** On both
/// integrators. Only a lent trace's last row may differ from the final one: a
/// settled row may replace it.
#[test]
fn a_watched_run_is_the_same_run_and_a_stopped_one_is_its_beginning() {
    for (source, name, t_end) in [
        (BOUNCING, "PreparedBounce", 2.0),
        (
            UNDEFINED_INITIAL_LINEARIZATION,
            "UndefinedInitialLinearization",
            auto_options().t_end,
        ),
    ] {
        let model = compile(source, name);
        let opts = SimOptions {
            t_end,
            ..auto_options()
        };
        let run = |stop_at: f64| {
            let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
            let mut watcher = Watcher {
                lent: Vec::new(),
                steps: 0,
                stop_at,
                stop: Default::default(),
            };
            let _guard = crate::HostStopGuard::install(watcher.stop.clone());
            let (result, run) =
                crate::simulate_prepared_runtime_watched(runtime, &opts, &mut watcher).unwrap();
            assert_eq!(
                watcher.steps,
                run.steps.as_ref().map_or(0, Vec::len),
                "{name}: told the steps the run reports, and no others"
            );
            (result, run, watcher.lent)
        };
        let runtime = crate::prepare_runtime_observed(&model, &opts, |_| {}).unwrap();
        let (whole, unwatched) = crate::simulate_prepared_runtime_observed(runtime, &opts).unwrap();
        assert_eq!(unwatched.host_stop, None);

        let (watched, observation, lent) = run(f64::INFINITY);
        assert_eq!(watched.times.len(), whole.times.len(), "{name}");
        assert_same_beginning(&watched, &whole, whole.times.len());
        assert_eq!(observation.steps, unwatched.steps, "{name}");
        assert_eq!(observation.trace_roles, unwatched.trace_roles, "{name}");
        assert_eq!(observation.events, unwatched.events, "{name}");
        assert_eq!(observation.host_stop, None, "{name}");
        assert!(lent.len() > 2, "{name}: lent as the run went");
        for part in &lent {
            assert_same_beginning(part, &whole, part.times.len() - 1);
        }

        let (stopped, observation, _) = run(t_end / 2.0);
        let at = observation.host_stop.expect("the host stopped it");
        let rows = stopped.times.len();
        assert!(at < t_end, "{name}: stopped at {at}");
        assert!(rows > 1 && rows < whole.times.len(), "{name}: {rows} rows");
        assert_same_beginning(&stopped, &whole, rows - 1);
        assert_eq!(
            observation.trace_roles.map(|roles| roles.len()),
            Some(rows),
            "{name}"
        );
    }
}

/// Upstream's input-derivative model (`suite_core::index_reduction_input_derivatives`): a
/// level fixed by an input makes the system singular until `der(Hset)` is declared.
const INPUT_DERIVATIVE: &str = r#"
model InputDerivative
  Real H(start = 1);
  Real A;
  Real Qout;
  input Real q = 1;
  input Real Hset = 2;
equation
  A = (0.5 * H + 3) * H;
  der(A) = q - Qout;
  H = Hset;
end InputDerivative;
"#;

/// The input-derivative route is recorded where it runs, before the routes of the
/// preparation it starts, so a reader is told why the reduction reads `der(Hset)`.
/// Here `der(q)` is added and then left unread, so the system is trimmed and
/// prepared a second time: the routes are the two preparations, each opened by
/// the route that started it, and only the second one is integrated.
#[test]
fn the_input_derivative_route_is_recorded() {
    use rumoca_phase_solve::preparation_trace::{
        self as solve_trace, SelectionRoute, SolvePreparationEvent,
    };
    let model = compile(INPUT_DERIVATIVE, "InputDerivative");
    let (prepared, events) =
        solve_trace::capture(|| crate::prepare_runtime_observed(&model, &auto_options(), |_| {}));
    prepared.expect("upstream prepares it");
    let routes: Vec<&SelectionRoute> = events
        .iter()
        .filter_map(|event| match event {
            SolvePreparationEvent::Route(route) => Some(route),
            _ => None,
        })
        .collect();
    assert_eq!(
        routes,
        [
            &SelectionRoute::InputDerivativesAdded,
            &SelectionRoute::ReducerAccepted,
            &SelectionRoute::PreferencesDecided,
            &SelectionRoute::InputDerivativesTrimmed,
            &SelectionRoute::ReducerAccepted,
            &SelectionRoute::PreferencesDecided,
        ],
    );
}
