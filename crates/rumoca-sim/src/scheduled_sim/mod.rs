//! Scheduled simulation loop driven by a `SimulationConfig` TOML.
//!
//! Axis crates (input, transport, codec, solver) are composed here into a
//! running app. Optionally couples to an external process over UDP with
//! a configured codec; otherwise runs standalone.

pub mod devices;
pub mod executor;
mod initialization;
pub mod scenario;

use std::path::PathBuf;
use std::thread;

use crate::scenario_config::SimulationConfig;
use crate::{SimOptions, SimSolverMode, SimulationDiagnosticError, SimulationSession};
use anyhow::{Context, Result};
use rumoca_compile::compile::{DaeCompilationResult, Session, SourceRootKind};
use rumoca_compile::source_roots::{
    parse_source_root_with_cache, resolve_source_root_cache_dir, source_root_source_set_key,
};
use rumoca_core::{Diagnostic, SourceMap};

#[derive(Debug, thiserror::Error)]
pub enum ScheduledSimError {
    #[error(transparent)]
    Other(#[from] anyhow::Error),

    #[error("{context}\n\nCaused by:\n  {error}")]
    SimulationDiagnostic {
        context: String,
        #[source]
        error: Box<SimulationDiagnosticError>,
        source_map: Option<Box<SourceMap>>,
    },
}

impl ScheduledSimError {
    pub fn simulation_diagnostic(
        context: impl Into<String>,
        error: SimulationDiagnosticError,
        source_map: Option<SourceMap>,
    ) -> Self {
        Self::SimulationDiagnostic {
            context: context.into(),
            error: Box::new(error),
            source_map: source_map.map(Box::new),
        }
    }

    pub fn source_diagnostic(&self) -> Option<(Diagnostic, SourceMap)> {
        let Self::SimulationDiagnostic {
            context,
            error,
            source_map,
        } = self
        else {
            return None;
        };
        let diagnostic = error.source_diagnostic(format!("{context}: {error}"))?;
        Some((diagnostic, source_map.as_deref()?.clone()))
    }
}

/// Arguments for the `rumoca sim --config` command.
pub struct ScheduledSimArgs {
    /// Modelica source code content.
    pub model_source: String,
    /// Path to the source file that supplied `model_source`.
    pub model_path: Option<PathBuf>,
    /// Model name to simulate.
    pub model_name: String,
    /// Parsed simulation app configuration.
    pub config: SimulationConfig,
    /// Solver selected by CLI override or `[sim].solver`.
    pub solver_mode: SimSolverMode,
    /// Original solver label, used for BDF-family method selection.
    pub solver_label: String,
    /// Optional absolute tolerance selected by CLI or `[sim].atol`.
    pub atol: Option<f64>,
    /// Optional relative tolerance selected by CLI or `[sim].rtol`.
    pub rtol: Option<f64>,
    /// HTTP server port.
    pub http_port: u16,
    /// WebSocket viz port.
    pub ws_port: u16,
    /// Scene script content (None = minimal placeholder scene).
    pub scene_script: Option<String>,
    /// Directory used to serve scene-relative `/assets/...` files.
    pub scene_asset_dir: Option<PathBuf>,
    /// Additional Modelica package roots.
    pub source_roots: Vec<PathBuf>,
    /// Enable debug features (overlays, log downloads).
    pub debug: bool,
}

pub(super) fn load_source_roots_into_session(
    session: &mut Session,
    source_roots: &[PathBuf],
) -> Result<()> {
    for source_root in source_roots {
        let parsed = parse_source_root_with_cache(source_root)
            .with_context(|| format!("Load source root: {}", source_root.display()))?;
        let source_root_path = source_root.to_string_lossy();
        let source_root_key = source_root_source_set_key(source_root_path.as_ref());
        session.replace_parsed_source_set(
            &source_root_key,
            SourceRootKind::External,
            parsed.documents,
            None,
        );
        let cache_dir = resolve_source_root_cache_dir();
        let _ = session.sync_source_root_semantic_summary_cache(
            &source_root_key,
            source_root,
            cache_dir.as_deref(),
        );
    }
    Ok(())
}

pub(super) fn compile_model_with_diagnostics(
    session: &mut Session,
    model_name: &str,
    context: &str,
) -> Result<Box<DaeCompilationResult>> {
    match session.compile_model_dae_strict_reachable_uncached_with_recovery(model_name) {
        Ok(result) => Ok(result),
        Err(failure_summary) => {
            eprintln!("  {context}:");
            for line in failure_summary.lines() {
                eprintln!("    {line}");
            }
            Err(anyhow::anyhow!("{context}:\n{failure_summary}"))
        }
    }
}

/// What a scheduled run prepares before its loop starts: the compiled model
/// and the options its simulation session is built with.
pub struct ScheduledPreparation {
    /// The model, compiled as the scheduled run compiles it.
    pub compiled: Box<DaeCompilationResult>,
    /// The session's options, including the initial inputs the scenario routes
    /// into the model before any packet arrives.
    pub options: SimOptions,
}

/// Compile the model and build the session options exactly as [`run`] does,
/// without starting the loop.
///
/// [`run`] is this followed by the loop, so a host that prepares through this
/// function lowers and observes the same model, with the same options, as the
/// run the CLI makes. The pacing is not part of preparation: lowering does not
/// read `SimOptions::pacing_mode`, and the loop takes its pacing from the
/// scenario, or from the host's override (`executor::LoopHost::pacing`).
pub fn prepare(
    args: &ScheduledSimArgs,
) -> std::result::Result<ScheduledPreparation, ScheduledSimError> {
    let mut session = Session::default();
    load_source_roots_into_session(&mut session, &args.source_roots)?;
    let model_uri = args
        .model_path
        .as_ref()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{}.mo", args.model_name));
    session
        .add_document(&model_uri, &args.model_source)
        .map_err(|e| anyhow::anyhow!("Parse error: {}", e))?;
    while session.load_next_embedded_package()?.is_some() {}
    let compiled = compile_model_with_diagnostics(
        &mut session,
        &args.model_name,
        "Failed to compile Modelica model",
    )?;

    validate_solver_label(&args.solver_label)?;
    let mut options = SimOptions {
        t_end: args.config.sim.t_end,
        dt: Some(args.config.sim.dt),
        solver_mode: args.solver_mode,
        backend_options: None,
        pacing_mode: args.config.effective_pacing_mode(),
        ..Default::default()
    };
    if let Some(atol) = args.atol {
        options.atol = atol;
    }
    if let Some(rtol) = args.rtol {
        options.rtol = rtol;
    }
    options.initial_inputs = initialization::initial_inputs(&args.config)?;
    Ok(ScheduledPreparation { compiled, options })
}

/// Run the scheduled scenario simulation loop.
pub fn run(args: ScheduledSimArgs) -> std::result::Result<(), ScheduledSimError> {
    eprintln!("rumoca sim");
    eprintln!("  Model: {}", args.model_name);
    eprintln!("  Solver: {}", solver_mode_label(args.solver_mode));
    eprintln!("  HTTP:  http://localhost:{}", args.http_port);
    eprintln!("  WS:   ws://localhost:{}", args.ws_port);
    if args.scene_script.is_some() {
        eprintln!("  Scene: custom");
    } else {
        eprintln!("  Scene: placeholder (pass --scene to render a vehicle)");
    }

    if let Some(schema) = &args.config.schema {
        for path_str in &schema.bfbs {
            eprintln!("  Schema: {path_str}");
        }
    } else {
        eprintln!("  Mode:   standalone (no external interface)");
    }

    eprintln!("  Compiling model...");
    run_hosted(args, executor::LoopHost::command_line())
}

/// Prepare the run and drive its loop for `host` ([`executor::LoopHost`]), until the
/// host stops it or a quit arrives.
///
/// [`run`] is this with every terminal feature and the viewer on. A host that embeds
/// the scheduled simulation turns them off, keeps the stop flag, and observes each
/// pass; it then runs the same preparation ([`prepare`]) and the same loop as the
/// command line.
pub fn run_hosted(
    args: ScheduledSimArgs,
    host: executor::LoopHost<'_>,
) -> std::result::Result<(), ScheduledSimError> {
    let ScheduledPreparation { compiled, options } = prepare(&args)?;
    let mut session = SimulationSession::new_with_diagnostics(compiled.dae.as_ref(), options)
        .map_err(|error| {
            ScheduledSimError::simulation_diagnostic(
                "Failed to create simulation session",
                error,
                compiled.source_map.clone(),
            )
        })?;
    eprintln!("  Inputs: {:?}", session.input_names());

    if host.viewer {
        let http_port = args.http_port;
        let ws_port = args.ws_port;
        let scene_script = args.scene_script.clone();
        let scene_asset_dir = args.scene_asset_dir.clone();
        let debug = args.debug;
        let viewer_config = args
            .config
            .viewer
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .context("Serialize viewer config")?
            .unwrap_or_else(|| serde_json::json!({}));
        thread::spawn(move || {
            if let Err(e) = crate::web::start_viewer_server(
                http_port,
                ws_port,
                scene_script.as_deref(),
                scene_asset_dir.as_deref(),
                &viewer_config,
                debug,
            ) {
                eprintln!("HTTP server error: {e}");
            }
        });
    }

    // Run main sim loop (blocks)
    Ok(executor::run_sim_loop(
        &mut session,
        executor::SimLoopArgs {
            cfg: &args.config,
            http_port: args.http_port,
            ws_port: args.ws_port,
            debug: args.debug,
            host,
        },
    )?)
}

/// Check that the scheduled run's solver label names a solver this tree runs.
///
/// The label comes from the scenario config as free text, so a name we cannot
/// run is reported here instead of being dropped in favour of whatever solver
/// was already in effect — which is what this site used to do via
/// `unwrap_or_default()`.
fn validate_solver_label(solver_label: &str) -> anyhow::Result<()> {
    rumoca_core::canonical_solver_name(solver_label)
        .map(|_| ())
        .map_err(anyhow::Error::from)
}

fn solver_mode_label(mode: SimSolverMode) -> &'static str {
    match mode {
        SimSolverMode::Auto => "auto",
        SimSolverMode::Bdf => "bdf",
        SimSolverMode::RkLike => "rk-like",
        SimSolverMode::VelImplicit => "velimplicit",
        SimSolverMode::FixedStep => "fixed-step",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plant whose only input nothing drives until a controller's first packet.
    const PLANT: &str = "model Plant
  input Real u;
  Real x(start = 1, fixed = true);
equation
  der(x) = u - x;
end Plant;";

    /// Lockstep over UDP, with the command routed through a local whose default
    /// supplies `u` before any packet arrives (the tank-level example's shape).
    const SCENARIO: &str = r#"
[rumoca]
version = "1"

[sim]
dt = 0.1
mode = "lockstep"

[input]
mode = "keyboard"

[locals.command]
type = "float"
default = 0.25

[signals.model_inputs]
u = "local:command"
"#;

    fn args() -> ScheduledSimArgs {
        ScheduledSimArgs {
            model_source: PLANT.to_string(),
            model_path: None,
            model_name: "Plant".to_string(),
            config: toml::from_str(SCENARIO).expect("scenario parses"),
            solver_mode: SimSolverMode::Auto,
            solver_label: "auto".to_string(),
            atol: None,
            rtol: None,
            http_port: 0,
            ws_port: 0,
            scene_script: None,
            scene_asset_dir: None,
            source_roots: Vec::new(),
            debug: false,
        }
    }

    /// `prepare` is what lets a scheduled run build a session for a model with
    /// an undriven input: it carries the scenario's initial inputs, `dt` and
    /// pacing into the options. The same model with batch options is refused,
    /// which is what makes a host that observes a scheduled run need these
    /// options rather than its own.
    #[test]
    fn prepare_carries_the_scenarios_initial_inputs_into_the_session() {
        let ScheduledPreparation { compiled, options } = prepare(&args()).expect("prepares");

        assert_eq!(options.initial_inputs, [("u".to_string(), 0.25)]);
        assert_eq!(options.dt, Some(0.1));
        assert_eq!(options.pacing_mode, crate::SimPacingMode::Lockstep);
        SimulationSession::new_with_diagnostics(compiled.dae.as_ref(), options)
            .expect("the prepared options build a session");

        let batch = SimOptions::default();
        assert!(
            SimulationSession::new_with_diagnostics(compiled.dae.as_ref(), batch).is_err(),
            "without the scenario's initial input, the session must be refused"
        );
    }

    /// A host with no terminal and no viewer, as an embedding window runs the loop.
    fn embedded<'a>(
        stop: &std::sync::Arc<std::sync::atomic::AtomicBool>,
        pacing: Option<crate::SimPacingMode>,
        observer: Option<&'a mut executor::PassObserver<'a>>,
    ) -> executor::LoopHost<'a> {
        executor::LoopHost {
            stop: std::sync::Arc::clone(stop),
            pacing,
            terminal: false,
            viewer: false,
            observer,
            step_watcher: None,
        }
    }

    /// **An embedded run is observed pass by pass and stops when its host says so.**
    ///
    /// The scenario's lockstep is overridden to run as fast as possible (no controller
    /// here), the observer stops the run after 20 passes, and each record carries the
    /// time, the input the scenario routed in, and the model's variables.
    #[test]
    fn an_embedded_run_is_observed_each_pass_and_stops_on_request() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let mut seen: Vec<executor::PassRecord> = Vec::new();
        let stop_after = std::sync::Arc::clone(&stop);
        let mut observe = |pass: &executor::PassRecord| {
            seen.push(pass.clone());
            if seen.len() == 20 {
                stop_after.store(true, Ordering::Relaxed);
            }
        };
        run_hosted(
            args(),
            embedded(
                &stop,
                Some(crate::SimPacingMode::AsFastAsPossible),
                Some(&mut observe),
            ),
        )
        .expect("the run ends when stopped");

        assert_eq!(seen.len(), 20, "the stop takes effect before another pass");
        let last = seen.last().expect("passes");
        assert_eq!(last.pass, 20);
        assert!((last.time - 2.0).abs() < 1e-9, "20 passes of dt = 0.1: {}", last.time);
        assert_eq!(last.inputs, [("u".to_string(), 0.25)]);
        assert!(last.received.is_empty() && last.sent.is_empty(), "no coupling");
        let x = last
            .values
            .iter()
            .find(|(name, _)| name == "x")
            .map(|(_, value)| *value)
            .expect("the record carries the state");
        assert!(
            x < 1.0 && x > 0.25,
            "x falls from 1 toward the input 0.25: {x}"
        );
    }

    /// **A step watcher is told each step as the solver takes it, with the states it
    /// reached**: the same steps the passes carry, in order, every one before its pass
    /// ends, and values on the trajectory (`x` falls from 1 to the input 0.25 as
    /// `0.25 + 0.75 exp(-t)`, which owes nothing to this code).
    #[test]
    fn a_step_watcher_is_told_each_step_before_its_pass_ends() {
        use std::cell::RefCell;
        use std::rc::Rc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        // Each step told, with its value of `x` and how many passes had ended.
        let told = Rc::new(RefCell::new(Vec::new()));
        let passes = Rc::new(RefCell::new(Vec::<executor::PassRecord>::new()));
        let (telling, ended) = (Rc::clone(&told), Rc::clone(&passes));
        let stop_after = std::sync::Arc::clone(&stop);
        let mut observe = |pass: &executor::PassRecord| {
            passes.borrow_mut().push(pass.clone());
            if passes.borrow().len() == 20 {
                stop_after.store(true, Ordering::Relaxed);
            }
        };
        let mut host = embedded(
            &stop,
            Some(crate::SimPacingMode::AsFastAsPossible),
            Some(&mut observe),
        );
        host.step_watcher = Some(Box::new(move |step: &executor::AcceptedStep<'_>| {
            assert_eq!(step.state_names, [Some("x".to_string())]);
            telling
                .borrow_mut()
                .push((step.step, step.states[0], ended.borrow().len()));
        }));
        run_hosted(args(), host).expect("the run ends when stopped");

        let passes = passes.borrow();
        let carried: Vec<_> = passes
            .iter()
            .enumerate()
            .flat_map(|(before, pass)| pass.steps.iter().map(move |step| (*step, before)))
            .collect();
        let told = told.borrow();
        assert!(!told.is_empty(), "no step was told");
        let told_steps: Vec<_> = told.iter().map(|(step, _, before)| (*step, *before)).collect();
        assert_eq!(told_steps, carried, "the watcher and the passes disagree");
        for (step, x, _) in told.iter() {
            let exact = 0.25 + 0.75 * (-step.accepted_time).exp();
            assert!(
                (x - exact).abs() < 1e-3,
                "x at t = {}: {x}, not {exact}",
                step.accepted_time
            );
        }
    }

    /// **Each pass carries the integrator's accepted steps during it**, so a host sees
    /// how the solver covered each `dt`, not only where it ended.
    #[test]
    fn each_pass_carries_the_integrators_accepted_steps() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let mut seen: Vec<executor::PassRecord> = Vec::new();
        let stop_after = std::sync::Arc::clone(&stop);
        let mut observe = |pass: &executor::PassRecord| {
            seen.push(pass.clone());
            if seen.len() == 20 {
                stop_after.store(true, Ordering::Relaxed);
            }
        };
        run_hosted(
            args(),
            embedded(
                &stop,
                Some(crate::SimPacingMode::AsFastAsPossible),
                Some(&mut observe),
            ),
        )
        .expect("the run ends when stopped");

        assert_eq!(seen.len(), 20);
        let steps: Vec<_> = seen.iter().flat_map(|pass| pass.steps.iter()).collect();
        assert!(!steps.is_empty(), "the passes carry no steps at all");
        assert_eq!(steps[0].start_time, 0.0, "the first step starts at t_start");
        for pair in steps.windows(2) {
            assert_eq!(
                pair[1].start_time, pair[0].accepted_time,
                "each step starts where the last was accepted, across passes too"
            );
        }
        // The integrator may step past a pass's end and interpolate back to it, so a
        // pass can end with no step of its own; but never short of its end.
        let mut reached = 0.0_f64;
        for pass in &seen {
            if let Some(last) = pass.steps.last() {
                reached = last.accepted_time;
            }
            assert!(
                reached >= pass.time - 1e-12,
                "pass {} ends at {} with the solver only at {reached}",
                pass.pass,
                pass.time
            );
        }
        assert_eq!(steps[0].order, 1, "a multistep method starts at order 1");
        assert!(
            steps.iter().any(|step| step.order > 1),
            "and raises it as the solution settles"
        );
        assert!(seen.iter().all(|pass| pass.events.is_empty()), "no events here");
    }

    /// **Only an integrator's own steps are reported**: none when there is nothing to
    /// integrate, and none from the RK-like integrator, whose order would be taken for a
    /// BDF order. The plant above, on BDF, reports them.
    #[test]
    fn a_live_session_reports_steps_only_as_a_batch_run_does() {
        use crate::SimulationSessionApi;
        let steps_of = |args: ScheduledSimArgs, mode: crate::SimSolverMode| {
            let ScheduledPreparation { compiled, mut options } = prepare(&args).expect("prepares");
            options.solver_mode = mode;
            let mut session = SimulationSession::new_with_diagnostics(compiled.dae.as_ref(), options)
                .expect("a session");
            let log = session.record_steps(None).expect("the session records steps");
            session.advance_to(0.5).expect("advances");
            log.take().0.len()
        };
        let mut stateless = args();
        stateless.model_source =
            "model Gain\n  input Real u;\n  Real y;\nequation\n  y = 2 * u;\nend Gain;".to_string();
        stateless.model_name = "Gain".to_string();
        assert!(steps_of(args(), crate::SimSolverMode::Auto) > 0);
        assert_eq!(steps_of(args(), crate::SimSolverMode::RkLike), 0);
        assert_eq!(steps_of(stateless, crate::SimSolverMode::Auto), 0);
    }

    /// **An input write that needs an input event is reported to the step observer**,
    /// with the cause `InputEvent` and no crossings; one the session admits in
    /// Continuous-Time Mode reports nothing. Here the input drives a `when` clause, so a
    /// change of it is an event; the same write to the plant above is not.
    #[test]
    fn an_input_event_is_reported_to_the_step_observer() {
        use crate::SimulationSessionApi;
        use rumoca_solver::fmi_me::MeEventCause;
        let switched = "model Switched
  input Real u;
  Real x(start = 0, fixed = true);
  discrete Real level(start = 0, fixed = true);
equation
  der(x) = level - x;
  when u > 0.5 then
    level = 1;
  end when;
end Switched;";
        let mut with_event = args();
        with_event.model_source = switched.to_string();
        with_event.model_name = "Switched".to_string();
        let events_after_write = |args: ScheduledSimArgs| {
            let ScheduledPreparation { compiled, options } = prepare(&args).expect("prepares");
            let mut session = SimulationSession::new_with_diagnostics(compiled.dae.as_ref(), options)
                .expect("a session");
            let log = session.record_steps(None).expect("the session records steps");
            session.advance_to(0.1).expect("advances");
            let _ = log.take();
            session.set_inputs(&[("u", 1.0)]).expect("the input is set");
            session.advance_to(0.2).expect("advances");
            log.take().1
        };

        let events = events_after_write(with_event);
        assert!(
            events
                .iter()
                .any(|e| e.cause == MeEventCause::InputEvent && (e.time - 0.1).abs() < 1e-12),
            "the input event at t = 0.1 is reported: {events:?}"
        );
        let input_events = |events: &[rumoca_solver::fmi_me::step_observation::MeEventRecord]| {
            events
                .iter()
                .filter(|e| e.cause == MeEventCause::InputEvent)
                .count()
        };
        assert_eq!(input_events(&events_after_write(args())), 0, "no event owner, no event");
    }

    /// **A host can stop a lockstep run that is waiting for a packet that never
    /// comes**, and the plant does not advance meanwhile.
    #[test]
    fn a_waiting_lockstep_run_stops_when_its_host_says_so() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stopper = std::sync::Arc::clone(&stop);
        let run = std::thread::spawn(move || {
            let mut passes = 0_u64;
            let mut observe = |_: &executor::PassRecord| passes += 1;
            run_hosted(args(), embedded(&stop, None, Some(&mut observe))).map(|()| passes)
        });
        std::thread::sleep(std::time::Duration::from_millis(1500));
        stopper.store(true, Ordering::Relaxed);
        let passes = run
            .join()
            .expect("the run's thread")
            .expect("the run ends when stopped");
        assert_eq!(passes, 0, "lockstep without packets never advances");
    }
}
