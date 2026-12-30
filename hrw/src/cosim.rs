//! **A scenario's co-simulation, run by HRW as Rumoca's own scheduled loop**
//! (`docs/cosimulation-plan.md`, step 3).
//!
//! HRW never runs a loop of its own. [`run`] hands the scenario to
//! `rumoca_sim::scheduled_sim::run_hosted`, the function `rumoca sim -c` runs, with HRW
//! as its host: no terminal features and no browser viewer (the window is the viewer),
//! a stop flag the window's Stop button sets, and an observer that receives every pass
//! (`PassRecord`). The controller is its own process and talks to Rumoca exactly as it
//! does on the command line.
//!
//! [`sim_data`] turns the passes into a run's trajectories, so the Simulation view draws
//! a co-simulation as it draws a batch run, growing as passes arrive.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub use rumoca_sim::SimPacingMode;
use rumoca_sim::scheduled_sim::ScheduledSimArgs;
use rumoca_sim::scheduled_sim::executor::LoopHost;
use rumoca_sim::scheduled_sim::executor::{AcceptedStep, PassRecord, StepWatcher};
use rumoca_sim::scheduled_sim::scenario::{ResolvedScenario, ScenarioOverrides, ViewerScene};
use serde_json::{Value, json};

pub use crate::plot_labels::StepRow;
use crate::simulation_view::{ReportSimulation, RunFacts};
use crate::worker::{MeEventCause, SimData, SimEvent};

/// What the Simulation view says before the first pass: the loop waits for the
/// controller's first packet in lockstep, so this is where a run sits until one starts.
pub const WAITING: &str = "The co-simulation is running and has made no pass yet. In \
     lockstep, the plant waits for the controller's first command: start the controller.";

/// Rumoca's three pacings, by Rumoca's own names (`SimPacingMode::label`). The window
/// offers these; a controller pacing itself with a timer is the controller's setting.
pub const PACINGS: [SimPacingMode; 3] = [
    SimPacingMode::Lockstep,
    SimPacingMode::Realtime,
    SimPacingMode::AsFastAsPossible,
];

/// What each pacing does, for the window's chooser.
pub fn pacing_note(mode: SimPacingMode) -> &'static str {
    match mode {
        SimPacingMode::Lockstep => {
            "lockstep: the plant waits for each controller packet, then advances one step"
        }
        SimPacingMode::Realtime => {
            "realtime: the plant keeps wall-clock pace and uses whatever packets have arrived"
        }
        SimPacingMode::AsFastAsPossible => {
            "as_fast_as_possible: the plant never waits, for packets or for the clock"
        }
    }
}

/// How often the passes made since the last time are handed over: a lockstep run as fast
/// as it can go makes thousands of passes a second, far more often than a window needs to
/// redraw.
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

/// The passes made and not yet handed over. The run's own thread adds them, and the
/// thread that hands them over ([`hand_over`]) takes them.
type Batch = Mutex<Vec<Pass>>;

/// The batch, also after a thread panicked while holding it: a list of passes has no
/// half-made state to protect a reader from.
fn lock(batch: &Batch) -> MutexGuard<'_, Vec<Pass>> {
    batch.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hand over the passes made so far, every [`BATCH_INTERVAL`], until `running` closes, and
/// then the rest.
///
/// **On a thread of its own, because the run cannot be relied on to do it.** In lockstep
/// Rumoca waits inside a pass for the controller's next packet. When the run itself handed
/// the passes over, those before such a wait stayed behind: a controller that had finished
/// 600 passes left the window saying about 400 until *Stop* was pressed (Doug, 2026-12-29).
///
/// The batch stays locked while it is delivered, so the run cannot send a later step
/// ([`Stepping::tell`]) ahead of these passes.
fn hand_over(batch: &Batch, running: &mpsc::Receiver<()>, mut deliver: impl FnMut(Vec<Pass>)) {
    loop {
        let ended = running.recv_timeout(BATCH_INTERVAL) != Err(RecvTimeoutError::Timeout);
        let mut made = lock(batch);
        if !made.is_empty() {
            deliver(std::mem::take(&mut *made));
        }
        drop(made);
        if ended {
            return;
        }
    }
}

/// A scenario resolved as HRW opens it, or why HRW does not.
///
/// Refused: a scenario Rumoca runs as a **batch** simulation (`requires_scheduled_loop()`
/// is false), whose model is opened with File → Open… instead; and a solver other than
/// `auto`, because `prepare_runtime_observed`, through which the stage tabs observe the
/// run's preparation, observes only that one (`docs/cosimulation-plan.md`, finding 5).
pub fn scheduled_args(scenario: &Path) -> Result<ScheduledSimArgs, String> {
    let resolved = ResolvedScenario::load(scenario, &ScenarioOverrides::default())
        .map_err(|error| format!("{error:#}"))?;
    if !resolved.config.requires_scheduled_loop() {
        return Err(
            "rumoca sim -c runs this scenario as a batch simulation: it configures no \
             coupling, I/O, signals, locals or trace. Open its model with File → Open…"
                .to_owned(),
        );
    }
    if resolved.solver_mode != rumoca_sim::SimSolverMode::Auto {
        return Err(format!(
            "the scenario's solver is `{}`; HRW observes only the `auto` preparation \
             (rumoca_sim::prepare_runtime_observed refuses others)",
            resolved.solver_label
        ));
    }
    Ok(resolved.into_scheduled_args(ViewerScene::default(), false))
}

/// The model file a scenario names, so the window can show its source as soon as the
/// scenario is opened, before the compile finishes.
pub fn model_file(scenario: &Path) -> Result<PathBuf, String> {
    let args = scheduled_args(scenario)?;
    args.model_path
        .ok_or_else(|| "the resolved scenario names no model file".to_owned())
}

/// **The sections a scenario lacks to connect to a controller**, or `None` when Rumoca will
/// connect it to one (and for a scenario that does not resolve, whose error is shown
/// instead).
///
/// The test is Rumoca's own, `SimulationConfig::has_fb`. Rumoca refuses a scenario with only
/// one or two of `[schema]`, `[receive]` and `[send]`, and one with all three and no
/// transport. With **none** of the three it runs the loop standalone, `[transport.udp]` or
/// not, and says so only in its log; that silent case is the one this finds (2026-12-29: the
/// Rumoca extension's form had written such a scenario for a new controller).
pub fn missing_for_controller(scenario: &Path) -> Option<Vec<&'static str>> {
    let config = scheduled_args(scenario).ok()?.config;
    if config.has_fb() {
        return None;
    }
    let transport = config.transport.as_ref();
    let connected = transport.is_some_and(|t| t.udp.is_some() || t.zenoh.is_some());
    let sections = [
        ("[transport.udp]", connected),
        ("[schema]", config.schema.is_some()),
        ("[receive]", config.receive.is_some()),
        ("[send]", config.send.is_some()),
    ];
    Some(
        sections
            .into_iter()
            .filter(|(_, present)| !present)
            .map(|(name, _)| name)
            .collect(),
    )
}

/// What the Simulation tab says of a scenario with no controller connection
/// ([`missing_for_controller`]), under the pacing chosen. Not a refusal: a plant driven by
/// the scenario's own inputs is a run Rumoca supports, in the pacings that do not wait.
pub fn no_controller_note(missing: &[&str], pacing: SimPacingMode) -> String {
    let effect = match pacing {
        SimPacingMode::Lockstep => {
            "In lockstep the plant waits for a controller's packet, so this run cannot advance."
        }
        SimPacingMode::Realtime | SimPacingMode::AsFastAsPossible => {
            "The plant will run without one."
        }
    };
    format!(
        "No controller can connect to this scenario: it has no {}. {effect}",
        missing.join(", ")
    )
}

/// **One pass of the loop, as HRW keeps it**: Rumoca's [`PassRecord`], field for field,
/// with its steps as the rows the solver plots draw ([`StepRow`]) and its events as
/// [`SimEvent`]s.
///
/// HRW's own type because a co-simulation cannot be run again to the same result (the
/// controller and its operator decide it), so a walk of one keeps the run it describes
/// ([`recording_json`]) and must be able to read it back; Rumoca's event record cannot be
/// made outside Rumoca (`#[non_exhaustive]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pass {
    /// Passes so far, counting this one (`PassRecord::pass`).
    pub pass: u64,
    /// Model time at the end of the pass.
    pub time: f64,
    /// What the packets received for this pass decoded to, by route.
    pub received: Vec<(String, f64)>,
    /// The inputs set on the model before it advanced.
    pub inputs: Vec<(String, f64)>,
    /// What the packet sent at the end of the pass carried.
    pub sent: Vec<(String, f64)>,
    /// Every model variable at the end of the pass.
    pub values: Vec<(String, f64)>,
    /// The integrator's accepted steps during the pass (`PassRecord::steps`).
    pub steps: Vec<StepRow>,
    /// The events the session entered Event Mode for during the pass.
    pub events: Vec<SimEvent>,
}

impl From<&PassRecord> for Pass {
    fn from(record: &PassRecord) -> Self {
        Self {
            pass: record.pass,
            time: record.time,
            received: record.received.clone(),
            inputs: record.inputs.clone(),
            sent: record.sent.clone(),
            values: record.values.clone(),
            steps: crate::worker::solver_steps_from_integrator(Some(&record.steps)),
            events: record.events.iter().map(SimEvent::from).collect(),
        }
    }
}

/// **One solver step, as the solver takes it**, for a run being debugged step by step:
/// the pass it belongs to has not ended. The pass carries the same step when it ends.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveStep {
    pub step: StepRow,
    /// The integrator's value of each state at the step's end. The other variables have
    /// none there: Rumoca computes them when a pass ends.
    pub states: Vec<(String, f64)>,
}

impl From<&AcceptedStep<'_>> for LiveStep {
    fn from(accepted: &AcceptedStep<'_>) -> Self {
        let step = &accepted.step;
        Self {
            step: StepRow {
                start: step.start_time,
                t: step.accepted_time,
                h: step.step_size(),
                order: step.order as usize,
            },
            states: accepted
                .state_names
                .iter()
                .zip(accepted.states)
                .filter_map(|(name, value)| Some((name.clone()?, *value)))
                .collect(),
        }
    }
}

/// What the window asks for when a co-simulation is to stop in the debugger at each
/// solver step ([`Stepping`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebugSteps {
    /// The model time after which the steps stop.
    pub from: f64,
    /// Whether VS Code said the breakpoint is there.
    pub armed: bool,
}

/// **A run that stops in the debugger at each solver step** past `from`: the step is told
/// first, with the passes that ended before it, then the window gets time to draw it, and
/// then `hold` is called on the solver's own thread, inside Rumoca's call stack.
pub struct Stepping {
    pub steps: DebugSteps,
    /// Told of each step just before the run is held at it.
    pub tell: Box<dyn FnMut(Vec<Pass>, LiveStep)>,
    /// Where the debugger stops: `live_trace::live_trace_breakpoint`, given how many steps
    /// came before this one. A test holds the run its own way.
    pub hold: Box<dyn FnMut(usize)>,
}

/// A call of [`Stepping::hold`] that took this long was held by a debugger; the function
/// itself takes well under a microsecond.
const HELD: Duration = Duration::from_millis(10);

impl Stepping {
    /// The watcher Rumoca calls at every accepted step.
    ///
    /// **It goes at full speed whenever nothing stops it**: a breakpoint switched off in
    /// VS Code is noticed at the next step, by how soon `hold` returns, and from then on
    /// the steps are not told one by one, only with their passes. `hold` is still called,
    /// so a breakpoint switched on again stops the run, and is noticed the same way.
    fn watcher(self, batch: Arc<Batch>, stop: Arc<AtomicBool>) -> StepWatcher {
        let Self {
            steps,
            mut tell,
            mut hold,
        } = self;
        let mut stopping = steps.armed;
        let mut held = 0_usize;
        Box::new(move |accepted: &AcceptedStep<'_>| {
            let stopped = || stop.load(Ordering::Relaxed);
            if accepted.step.accepted_time <= steps.from || stopped() {
                return;
            }
            if stopping {
                let before = std::mem::take(&mut *lock(&batch));
                tell(before, LiveStep::from(accepted));
                std::thread::sleep(crate::live_frame_delay(true));
                // The reader may have pressed Stop meanwhile.
                if stopped() {
                    return;
                }
            }
            let since = Instant::now();
            hold(held);
            held += 1;
            stopping = since.elapsed() >= HELD;
        })
    }
}

/// Run the scenario's co-simulation until `stop` is set, handing the passes to
/// `deliver` in batches as they happen, on another thread ([`hand_over`]). Returns how many
/// passes the run made.
///
/// `stepping` makes it stop in the debugger at each solver step.
///
/// `pacing` overrides the scenario's `[sim] mode`; preparation does not read the
/// pacing (`docs/cosimulation-plan.md`, finding 2), so the run is the one the stage
/// tabs show whichever is chosen.
pub fn run(
    scenario: &Path,
    pacing: Option<SimPacingMode>,
    stop: Arc<AtomicBool>,
    stepping: Option<Stepping>,
    deliver: impl FnMut(Vec<Pass>) + Send,
) -> Result<u64, String> {
    let args = scheduled_args(scenario)?;
    // Shared with the step watcher, which hands over the passes before its step.
    let batch: Arc<Batch> = Arc::default();
    let step_watcher = stepping.map(|s| s.watcher(Arc::clone(&batch), Arc::clone(&stop)));
    let mut passes = 0_u64;
    let mut observe = |pass: &PassRecord| {
        passes = pass.pass;
        lock(&batch).push(Pass::from(pass));
    };
    let host = LoopHost {
        stop,
        pacing,
        terminal: false,
        viewer: false,
        observer: Some(&mut observe),
        step_watcher,
    };
    // The scope returns when both threads have finished, so every pass is delivered by then.
    let ended = std::thread::scope(|scope| {
        let (_going, running) = mpsc::channel();
        let batch = &batch;
        scope.spawn(move || hand_over(batch, &running, deliver));
        rumoca_sim::scheduled_sim::run_hosted(args, host).map_err(|e| e.to_string())
        // `_going` is dropped here, also by a panic, which closes `running`.
    });
    ended.map(|()| passes)
}

/// The passes as a run's trajectories: one sample per pass, at the time the pass
/// ended, for every variable the session exposed. A variable missing from a pass (none
/// should be) is a gap, not a zero.
pub fn sim_data(passes: &[Pass]) -> SimData {
    let names: Vec<String> = passes
        .first()
        .map(|pass| pass.values.iter().map(|(name, _)| name.clone()).collect())
        .unwrap_or_default();
    let mut data: Vec<Vec<f64>> = vec![Vec::with_capacity(passes.len()); names.len()];
    for pass in passes {
        for (column, name) in data.iter_mut().zip(&names) {
            let value = pass
                .values
                .iter()
                .find(|(n, _)| n == name)
                .map_or(f64::NAN, |(_, v)| *v);
            column.push(value);
        }
    }
    // The integrator's accepted steps and events, which each pass carries for the
    // time it covered, joined into the run's: the same diagnostics a batch run shows.
    let steps: Vec<StepRow> = passes.iter().flat_map(|pass| pass.steps.clone()).collect();
    let events = passes.iter().flat_map(|pass| pass.events.clone()).collect();
    SimData {
        times: passes.iter().map(|pass| pass.time).collect(),
        n_states: 0,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: steps,
        t_end: passes.last().map_or(0.0, |pass| pass.time),
        tolerance: None,
        termination: None,
        end: crate::worker::RunEnd::Whole,
        trace_roles: None,
        events: Some(events),
        unit_sources: Vec::new(),
        names,
        data,
    }
}

/// The page data's `simulation` object for a co-simulation, so the Simulation view draws
/// it as it draws a batch run: its passes as samples ([`sim_data`]), with a first line
/// saying how far it has got and whether it is still going. `ended` is `None` while it
/// runs.
pub fn simulation_json(
    passes: &[Pass],
    ended: Option<&Result<u64, String>>,
    pacing: SimPacingMode,
) -> Value {
    if passes.is_empty() {
        return match ended {
            Some(Err(why)) => json!({ "simulated": false, "error": why }),
            Some(Ok(_)) => json!({
                "simulated": false,
                "not_run": "The co-simulation was stopped before it made a pass.",
            }),
            None => json!({ "simulated": false, "not_run": WAITING }),
        };
    }
    let run = ReportSimulation {
        result: Ok(sim_data(passes)),
        settings: None,
    };
    let mut value =
        crate::simulation_view::to_json_with_facts(Some(&run), None, &RunFacts::default());
    let reached = passes.last().map_or(0.0, |pass| pass.time);
    let state = match ended {
        None => "running".to_owned(),
        Some(Ok(_)) => "stopped".to_owned(),
        Some(Err(why)) => format!("ended with an error: {why}"),
    };
    value["settings"] = Value::String(format!(
        "Co-simulation ({}), {state}: {} passes, to t = {reached:.3} s.",
        pacing.label(),
        passes.len()
    ));
    // The Summary's first sentence is a batch run's: a stop time, and how many variables
    // are states. A co-simulation has no stop time (it runs until stopped), and its passes
    // do not say which variables are states, so it gets its own.
    if let Some(first) = value["summary"].get_mut(0) {
        *first = Value::String(first_summary_line(passes, reached));
    }
    value
}

/// [`simulation_json`] of a run held inside a pass, with the steps the solver has taken in
/// it so far: they join the step-size and order plots, and each state's curve goes on
/// through its values at their ends. The other variables' curves wait for the pass to end.
///
/// **The last step of a pass goes past its end**, and Rumoca then answers the pass inside
/// it, so a state's curve reaches a little further than the pass will.
///
/// The steps' samples join the finished page data rather than the run ([`sim_data`]),
/// because a variable with no value at a step is not a value the solver got wrong, which is
/// what the run's non-finite warning would say of it.
pub fn stepped_json(passes: &[Pass], steps: &[LiveStep], pacing: SimPacingMode) -> Value {
    let Some(last) = steps.last() else {
        return simulation_json(passes, None, pacing);
    };
    let mut data = sim_data(passes);
    if passes.is_empty() {
        // Held in the first pass: only the states are known by name yet.
        data.names = last.states.iter().map(|(name, _)| name.clone()).collect();
        data.data = vec![Vec::new(); data.names.len()];
    }
    data.solver_steps.extend(steps.iter().map(|live| live.step));
    let run = ReportSimulation {
        result: Ok(data),
        settings: None,
    };
    let mut value =
        crate::simulation_view::to_json_with_facts(Some(&run), None, &RunFacts::default());
    let samples = passes.len() + steps.len();
    if let Some(times) = value["times"].as_array_mut() {
        times.extend(steps.iter().map(|live| json!(live.step.t)));
    }
    for series in value["series"].as_array_mut().into_iter().flatten() {
        let name = series["name"].as_str().unwrap_or_default().to_owned();
        if let Some(values) = series["values"].as_array_mut() {
            values.extend(steps.iter().map(|live| {
                let state = live.states.iter().find(|(state, _)| *state == name);
                json!(state.map(|(_, value)| *value))
            }));
        }
        series["segments"] = json!([[0, samples]]);
    }
    value["settings"] = Value::String(format!(
        "Co-simulation ({}), held in pass {}: the solver is at t = {}, after a step of {:.3e} s \
         at order {}.",
        pacing.label(),
        passes.len() + 1,
        last.step.t,
        last.step.h,
        last.step.order,
    ));
    let reached = passes.last().map_or(0.0, |pass| pass.time);
    if let Some(first) = value["summary"].get_mut(0) {
        *first = Value::String(first_summary_line(passes, reached));
    }
    value
}

/// The first sentence of a co-simulation's Summary ([`simulation_json`]).
fn first_summary_line(passes: &[Pass], reached: f64) -> String {
    let variables = passes.first().map_or(0, |pass| pass.values.len());
    format!(
        "The co-simulation made {} passes, to t = {reached}: one sample of each of its {variables} \
         variables per pass, taken as the pass ended. The passes do not record which variables \
         are states.",
        passes.len()
    )
}

/// **A co-simulation run, kept**: what a co-simulation walk is about (`run.json` in its
/// folder, `walk_writer::RECORDING`). A co-simulation cannot be run again to the same
/// result, so the walk keeps the run it was written from, and opening the walk puts that
/// run back on the Simulation tab ([`read_recording`]).
///
/// Its fields are Rumoca's names: each pass's `received`, `inputs`, `sent` and `values`
/// (`PassRecord`), each step's `start_time`, `accepted_time` and `order` (`MeStepRecord`),
/// and each event's `time`, `cause`, `crossed_roots` and `crossed_deadlines`
/// (`MeEventRecord`), its cause by Rumoca's variant name.
///
/// **A run read back must be written again exactly as it was kept**: a co-simulation walk
/// is found by a hash of this text (`walk_writer::Job::cosimulation`). So a run without a
/// `scenario_text` leaves the field out, as recordings did before it was added; writing it
/// as `null` hid the tank's walk from its own button (2026-12-28). A field added later must
/// be left out the same way when a recording lacks it.
pub fn recording_json(
    scenario: &str,
    scenario_text: Option<&str>,
    pacing: SimPacingMode,
    passes: &[Pass],
    ended: &Result<u64, String>,
) -> Value {
    let recorded: Vec<RecordedPass> = passes.iter().map(RecordedPass::from).collect();
    // Built field by field, in this order: the walk's key hashes this text.
    let mut recording = serde_json::Map::new();
    recording.insert("format".to_owned(), json!(RECORDING_FORMAT));
    recording.insert("scenario".to_owned(), json!(scenario));
    if let Some(text) = scenario_text {
        recording.insert("scenario_text".to_owned(), json!(text));
    }
    recording.insert("pacing".to_owned(), json!(pacing.label()));
    let ended = match ended {
        Ok(passes) => json!({ "passes": passes }),
        Err(why) => json!({ "error": why }),
    };
    recording.insert("ended".to_owned(), ended);
    recording.insert("passes".to_owned(), json!(recorded));
    Value::Object(recording)
}

/// What a recording's `format` says: the shape [`recording_json`] writes.
pub const RECORDING_FORMAT: &str = "hrw-cosimulation-run/1";

/// **A co-simulation run read back from its recording** ([`read_recording`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// The scenario's file name, and its text as the run was made with it (`None` in a
    /// recording made before 2026-12-27, which kept only the name).
    pub scenario: String,
    pub scenario_text: Option<String>,
    /// The pacing it ran with.
    pub pacing: SimPacingMode,
    pub passes: Vec<Pass>,
    /// How it ended: the passes it made, or why it stopped.
    pub ended: Result<u64, String>,
}

/// **The run a recording kept** ([`recording_json`]): `Err` for a file that is not a
/// recording of this format, so a walk is never opened on a run it misread.
pub fn read_recording(recording: &Value) -> Result<Recording, String> {
    if recording["format"] != RECORDING_FORMAT {
        return Err(format!(
            "not a co-simulation run of the format {RECORDING_FORMAT}: {}",
            recording["format"]
        ));
    }
    let recorded: Vec<RecordedPass> = serde_json::from_value(recording["passes"].clone())
        .map_err(|e| format!("the recorded passes: {e}"))?;
    let passes = recorded
        .into_iter()
        .map(Pass::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let pacing = PACINGS
        .into_iter()
        .find(|mode| recording["pacing"] == mode.label())
        .ok_or_else(|| format!("a pacing Rumoca does not have: {}", recording["pacing"]))?;
    let ended = match (&recording["ended"]["passes"], &recording["ended"]["error"]) {
        (Value::Number(n), _) => Ok(n.as_u64().unwrap_or_default()),
        (_, Value::String(why)) => Err(why.clone()),
        _ => return Err("the recording does not say how the run ended".to_owned()),
    };
    Ok(Recording {
        scenario: recording["scenario"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        scenario_text: recording["scenario_text"].as_str().map(str::to_owned),
        pacing,
        passes,
        ended,
    })
}

/// **What each pass exchanged, for a walk's writer**: the passes as [`recording_json`]
/// keeps them, without each pass's every variable (`values`), which the run's series
/// already carry as `.simulation.series`.
pub fn exchange_json(passes: &[Pass]) -> Value {
    let recorded: Vec<RecordedPass> = passes
        .iter()
        .map(|pass| {
            let mut recorded = RecordedPass::from(pass);
            recorded.values.clear();
            recorded
        })
        .collect();
    serde_json::to_value(recorded).unwrap_or_default()
}

/// One pass as a recording keeps it ([`recording_json`]).
#[derive(serde::Serialize, serde::Deserialize)]
struct RecordedPass {
    pass: u64,
    time: f64,
    received: Vec<(String, f64)>,
    inputs: Vec<(String, f64)>,
    sent: Vec<(String, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    values: Vec<(String, f64)>,
    steps: Vec<RecordedStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    events: Vec<RecordedEvent>,
}

/// One accepted step, by `MeStepRecord`'s field names.
#[derive(serde::Serialize, serde::Deserialize)]
struct RecordedStep {
    start_time: f64,
    accepted_time: f64,
    order: usize,
}

/// One event, by `MeEventRecord`'s field names; its cause by Rumoca's variant name.
#[derive(serde::Serialize, serde::Deserialize)]
struct RecordedEvent {
    time: f64,
    cause: String,
    crossed_roots: Vec<usize>,
    crossed_deadlines: Vec<usize>,
}

impl From<&Pass> for RecordedPass {
    fn from(pass: &Pass) -> Self {
        Self {
            pass: pass.pass,
            time: pass.time,
            received: pass.received.clone(),
            inputs: pass.inputs.clone(),
            sent: pass.sent.clone(),
            values: pass.values.clone(),
            steps: pass
                .steps
                .iter()
                .map(|step| RecordedStep {
                    start_time: step.start,
                    accepted_time: step.t,
                    order: step.order,
                })
                .collect(),
            events: pass
                .events
                .iter()
                .map(|event| RecordedEvent {
                    time: event.time,
                    cause: cause_name(event.cause).to_owned(),
                    crossed_roots: event.crossed_roots.clone(),
                    crossed_deadlines: event.crossed_deadlines.clone(),
                })
                .collect(),
        }
    }
}

impl TryFrom<RecordedPass> for Pass {
    type Error = String;

    fn try_from(recorded: RecordedPass) -> Result<Self, String> {
        let mut events = Vec::new();
        for event in recorded.events {
            let Some(cause) = cause_from_name(&event.cause) else {
                return Err(format!(
                    "an event cause Rumoca does not have: {}",
                    event.cause
                ));
            };
            events.push(SimEvent {
                time: event.time,
                cause,
                crossed_roots: event.crossed_roots,
                crossed_deadlines: event.crossed_deadlines,
            });
        }
        Ok(Self {
            pass: recorded.pass,
            time: recorded.time,
            received: recorded.received,
            inputs: recorded.inputs,
            sent: recorded.sent,
            values: recorded.values,
            // The step's size is derived from its two ends, as `MeStepRecord::step_size`
            // derives it.
            steps: recorded
                .steps
                .into_iter()
                .map(|step| StepRow {
                    start: step.start_time,
                    t: step.accepted_time,
                    h: step.accepted_time - step.start_time,
                    order: step.order,
                })
                .collect(),
            events,
        })
    }
}

/// Rumoca's name for an event's cause (`MeEventCause`'s variant). A match, so a cause
/// Rumoca adds fails to compile here rather than being saved under a wrong name.
fn cause_name(cause: MeEventCause) -> &'static str {
    match cause {
        MeEventCause::InputEvent => "InputEvent",
        MeEventCause::StateEvent => "StateEvent",
        MeEventCause::TimeEvent => "TimeEvent",
        MeEventCause::BasisChange => "BasisChange",
    }
}

/// The cause [`cause_name`] names.
fn cause_from_name(name: &str) -> Option<MeEventCause> {
    [
        MeEventCause::InputEvent,
        MeEventCause::StateEvent,
        MeEventCause::TimeEvent,
        MeEventCause::BasisChange,
    ]
    .into_iter()
    .find(|cause| cause_name(*cause) == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The view's data says how far the run has got and whether it is still going, and
    /// before any pass it says what the run is waiting for.
    #[test]
    fn the_views_data_says_how_far_the_run_has_got() {
        let waiting = simulation_json(&[], None, SimPacingMode::Lockstep);
        assert_eq!(waiting["simulated"], false);
        assert_eq!(waiting["not_run"], WAITING);

        let passes = [pass(1, 0.1, 0.49), pass(2, 0.2, 0.48)];
        let running = simulation_json(&passes, None, SimPacingMode::Lockstep);
        assert_eq!(running["simulated"], true);
        assert_eq!(
            running["settings"],
            "Co-simulation (lockstep), running: 2 passes, to t = 0.200 s."
        );
        assert_eq!(running["times"], json!([0.1, 0.2]));
        // Its Summary claims no stop time and no count of states it was not told.
        let first = running["summary"][0].as_str().unwrap_or_default();
        assert!(
            first.starts_with("The co-simulation made 2 passes"),
            "{first}"
        );
        assert!(
            !first.contains("stop time") && !first.contains("0 of them"),
            "{first}"
        );
        let stopped = simulation_json(&passes, Some(&Ok(2)), SimPacingMode::Lockstep);
        assert!(stopped["settings"].as_str().unwrap().contains("stopped"));

        let refused = simulation_json(
            &[],
            Some(&Err("no plant".to_owned())),
            SimPacingMode::Lockstep,
        );
        assert_eq!(refused["error"], "no plant");
    }

    fn record(n: u64, time: f64, h: f64) -> PassRecord {
        PassRecord {
            pass: n,
            time,
            values: vec![("h".to_owned(), h), ("q_in".to_owned(), 0.1 * n as f64)],
            ..PassRecord::default()
        }
    }

    fn pass(n: u64, time: f64, h: f64) -> Pass {
        Pass::from(&record(n, time, h))
    }

    /// Each pass is one sample, at the time it ended, for every variable it carried.
    #[test]
    fn passes_become_a_runs_trajectories() {
        let data = sim_data(&[pass(1, 0.1, 0.49), pass(2, 0.2, 0.48), pass(3, 0.3, 0.47)]);
        assert_eq!(data.times, [0.1, 0.2, 0.3]);
        assert_eq!(data.names, ["h", "q_in"]);
        assert_eq!(data.data[0], [0.49, 0.48, 0.47]);
        assert_eq!(data.data[1].len(), 3);
        assert_eq!(data.t_end, 0.3);
        assert!(sim_data(&[]).times.is_empty(), "no passes, no samples");
    }

    /// The steps each pass carries become the run's solver diagnostics, in order and
    /// across passes, so the view's step-size and order plots draw a co-simulation.
    #[test]
    fn the_passes_steps_become_the_runs_solver_diagnostics() {
        use rumoca_solver::fmi_me::step_observation::MeStepRecord;
        let step = |start_time, accepted_time, order| MeStepRecord {
            start_time,
            accepted_time,
            order,
        };
        let mut first = record(1, 0.1, 0.49);
        first.steps = vec![step(0.0, 0.04, 1), step(0.04, 0.12, 2)];
        // The solver stepped past the second pass's end: it has no step of its own.
        let second = record(2, 0.2, 0.48);
        let mut third = record(3, 0.3, 0.47);
        third.steps = vec![step(0.12, 0.32, 2)];

        let passes: Vec<Pass> = [first, second, third].iter().map(Pass::from).collect();
        let data = sim_data(&passes);
        let ends: Vec<f64> = data.solver_steps.iter().map(|row| row.t).collect();
        assert_eq!(ends, [0.04, 0.12, 0.32]);
        assert_eq!(data.solver_steps[1].order, 2);
        assert!((data.solver_steps[2].h - 0.2).abs() < 1e-12);
        let mut with_steps = record(1, 0.1, 0.49);
        with_steps.steps = vec![step(0.0, 0.1, 1)];
        let json = simulation_json(&[Pass::from(&with_steps)], None, SimPacingMode::Lockstep);
        assert_eq!(json["diagnostics"]["steps"][0]["order"], 1);
        let json = simulation_json(&[pass(1, 0.1, 0.49)], None, SimPacingMode::Lockstep);
        assert!(
            json["diagnostics"].is_null(),
            "no steps, no diagnostics plot"
        );
    }

    const TANK: &str = "model TankLevel
  parameter Real A = 2.0;
  parameter Real k = 0.4;
  input Real q_in;
  Real h(start = 0.5, fixed = true);
  Real q_out;
equation
  q_out = k * sqrt(max(h, 0));
  A * der(h) = q_in - q_out;
end TankLevel;
";

    /// **HRW runs the tank's co-simulation through Rumoca's own loop, over real UDP**,
    /// with this test as the controller: it packs each command with Rumoca's codec and
    /// the tank's compiled schema, waits for the sensor packet, and stops the run after
    /// 30 of them. Every pass records the command it received, the input it set, the
    /// sensor it sent and the model's state, and the passes become a run's samples one
    /// `dt` apart.
    #[test]
    fn the_tank_co_simulation_runs_in_lockstep_with_a_controller() {
        use rumoca_codec::config::{MessageConfig, SchemaConfig};
        use std::net::UdpSocket;
        use std::sync::atomic::Ordering;

        let schema = SchemaConfig {
            bfbs: vec![crate::manifest_path!("tests", "fixtures", "tank.bfbs").to_owned()],
        };
        let dir = std::env::temp_dir().join(format!("hrw-cosim-tank-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scenario folder");
        std::fs::write(dir.join("TankLevel.mo"), TANK).expect("model");
        let scenario = dir.join("rumoca-scenario.toml");
        std::fs::write(
            &scenario,
            format!(
                r#"
[rumoca]
version = "1"
[model]
file = "TankLevel.mo"
name = "TankLevel"
[sim]
dt = 0.1
mode = "lockstep"
[transport.udp]
listen = "127.0.0.1:47244"
send = "127.0.0.1:47242"
[schema]
bfbs = ['{}']
[receive]
root_type = "tank.Command"
[receive.route]
"inflow" = {{ to = "local:inflow" }}
[locals.inflow]
type = "float"
default = 0.0
[signals.model_inputs]
q_in = "local:inflow"
[send]
root_type = "tank.Sensor"
[send.route]
"level" = {{ key = "level" }}
[signals.send]
level = "model:h"
[input]
mode = "keyboard"
"#,
                schema.bfbs[0]
            ),
        )
        .expect("scenario");

        // A message's routing, as a scenario's `[send]` or `[receive]` table spells it.
        let message = |root_type: &str, field: &str| -> MessageConfig {
            serde_json::from_value(serde_json::json!({
                "root_type": root_type,
                "route": { field: field },
            }))
            .expect("a message config")
        };
        let command = rumoca_codec::build_pack(&schema, &message("tank.Command", "inflow"))
            .expect("the command codec");
        let sensor = rumoca_codec::build_unpack(&schema, &message("tank.Sensor", "level"))
            .expect("the sensor codec");

        let stop = Arc::new(AtomicBool::new(false));
        let controller_stop = Arc::clone(&stop);
        let passes: Arc<Batch> = Arc::default();
        let delivered = Arc::clone(&passes);
        let controller = std::thread::spawn(move || {
            let socket = UdpSocket::bind("127.0.0.1:47242").expect("the controller's port");
            socket
                .set_read_timeout(Some(Duration::from_millis(500)))
                .expect("a timeout");
            let mut frame = rumoca_codec::SignalFrame::new();
            frame.insert("inflow", 0.3);
            let packet = command.pack(&frame);
            let mut levels = Vec::new();
            let mut buffer = [0u8; 512];
            let started = Instant::now();
            // The controller speaks first; until Rumoca answers (it is still compiling),
            // a lost command is sent again, as the C++ controller does.
            while levels.len() < 30 && started.elapsed() < Duration::from_secs(60) {
                socket.send_to(&packet, "127.0.0.1:47244").expect("send");
                if let Ok(n) = socket.recv(&mut buffer) {
                    let values = sensor.unpack(&buffer[..n]);
                    levels.push(*values.get("level").expect("a level"));
                }
            }
            // The controller has finished, and Rumoca waits for a packet that will not come.
            std::thread::sleep(Duration::from_millis(500));
            let before_stop = lock(&delivered).len();
            controller_stop.store(true, Ordering::Relaxed);
            (levels, before_stop)
        });

        let ran = run(&scenario, None, stop, None, |batch| {
            lock(&passes).extend(batch);
        });
        let (levels, before_stop) = controller.join().expect("the controller");
        let passes = std::mem::take(&mut *lock(&passes));
        let _ = std::fs::remove_dir_all(&dir);

        let made = ran.expect("the run ends when the controller stops it");
        assert_eq!(levels.len(), 30, "the controller heard 30 sensor packets");
        assert_eq!(made as usize, passes.len(), "every pass was delivered");
        assert!(passes.len() >= 30, "{} passes", passes.len());
        assert_eq!(
            before_stop,
            passes.len(),
            "every pass was delivered while the run waited, before it was stopped"
        );
        let pass = &passes[5];
        let inflow = pass
            .received
            .iter()
            .find(|(key, _)| key == "local:inflow")
            .map(|(_, v)| *v)
            .expect("the pass received a command");
        assert!((inflow - 0.3).abs() < 1e-6, "{inflow}");
        assert!(
            pass.inputs
                .iter()
                .any(|(name, value)| name == "q_in" && (value - 0.3).abs() < 1e-6),
            "{:?}",
            pass.inputs
        );
        assert!(pass.sent.iter().any(|(key, _)| key == "level"));
        let data = sim_data(&passes);
        assert!(data.names.iter().any(|name| name == "h"));
        for pair in data.times.windows(2).take(29) {
            assert!(((pair[1] - pair[0]) - 0.1).abs() < 1e-9, "{pair:?}");
        }
        // The solver's own steps came through the real run, one chain across passes.
        assert!(
            !data.solver_steps.is_empty(),
            "the passes carried solver steps"
        );
        for pair in data.solver_steps.windows(2) {
            assert_eq!(pair[1].start, pair[0].t, "{pair:?}");
        }
    }

    /// **A run being debugged is held at each solver step of the real run**, from the time
    /// asked for. A stand-in for the debugger holds it by taking its time. Each step told
    /// is one its pass then carries; every pass that ended before it was handed over
    /// first; and the tank's level lies between the levels of the passes around it.
    /// Released (the breakpoint switched off), the run goes on without telling steps, and
    /// loses no pass.
    #[test]
    fn a_debugged_run_is_held_at_each_solver_step() {
        let dir = std::env::temp_dir().join(format!("hrw-cosim-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scenario folder");
        std::fs::write(dir.join("TankLevel.mo"), TANK).expect("model");
        let scenario = dir.join("rumoca-scenario.toml");
        std::fs::write(
            &scenario,
            r#"
[rumoca]
version = "1"
[model]
file = "TankLevel.mo"
name = "TankLevel"
[sim]
dt = 0.1
mode = "lockstep"
[locals.inflow]
type = "float"
default = 0.3
[signals.model_inputs]
q_in = "local:inflow"
[input]
mode = "keyboard"
"#,
        )
        .expect("scenario");
        const HOLDS: usize = 4;
        let stop = Arc::new(AtomicBool::new(false));
        // In the order they were told or handed over.
        let passes: Arc<Batch> = Arc::default();
        let told: Arc<Mutex<Vec<(LiveStep, usize)>>> = Arc::default();
        let (all, steps) = (Arc::clone(&passes), Arc::clone(&told));
        let stepping = Stepping {
            steps: DebugSteps {
                from: 0.25,
                armed: true,
            },
            tell: Box::new(move |before, step| {
                let mut all = lock(&all);
                all.extend(before);
                steps.lock().expect("the steps").push((step, all.len()));
            }),
            hold: Box::new(|index| {
                if index < HOLDS {
                    std::thread::sleep(HELD * 2);
                }
            }),
        };
        let (all, stopper) = (Arc::clone(&passes), Arc::clone(&stop));
        let ran = run(
            &scenario,
            Some(SimPacingMode::AsFastAsPossible),
            stop,
            Some(stepping),
            |batch| {
                let mut all = lock(&all);
                all.extend(batch);
                if all.len() > 40 {
                    stopper.store(true, Ordering::Relaxed);
                }
            },
        );
        let _ = std::fs::remove_dir_all(&dir);
        let made = ran.expect("the run ends when stopped");
        let (passes, told) = (lock(&passes), told.lock().expect("the steps"));
        let numbers: Vec<u64> = passes.iter().map(|pass| pass.pass).collect();
        assert_eq!(numbers, (1..=made).collect::<Vec<_>>(), "no pass is lost");

        // One more than the holds: only that one showed that nothing holds the run now.
        assert_eq!(told.len(), HOLDS + 1);
        assert!(told[0].0.step.t > 0.25, "nothing is told before the time");
        let carried: Vec<&StepRow> = passes
            .iter()
            .flat_map(|pass| &pass.steps)
            .filter(|step| step.t > 0.25)
            .take(HOLDS + 1)
            .collect();
        assert_eq!(
            told.iter().map(|(live, _)| &live.step).collect::<Vec<_>>(),
            carried,
            "the steps told are the run's own, in order"
        );
        let level = |pass: &Pass| pass.values.iter().find(|(n, _)| n == "h").unwrap().1;
        for (live, before) in told.iter() {
            assert!(
                passes[*before].steps.contains(&live.step),
                "told in its own pass: {live:?}"
            );
            let [(name, h)] = live.states.as_slice() else {
                panic!("one state: {live:?}");
            };
            assert_eq!(name, "h");
            // The tank fills or drains one way under a constant inflow, so its level at
            // the step lies between two passes' levels.
            let after = passes
                .iter()
                .position(|pass| pass.time >= live.step.t)
                .expect("the run went on past the step");
            let (low, high) = (level(&passes[after - 1]), level(&passes[after]));
            assert!(
                (low.min(high) - 1e-6..=low.max(high) + 1e-6).contains(h),
                "h = {h} at t = {}, not between {low} and {high}",
                live.step.t
            );
        }
    }

    /// Held inside a pass, the page data goes on through the steps taken so far: in the
    /// step plots, and in the states' curves only. A variable that has no value at a step
    /// is not reported as one the solver got wrong. Held in the first pass, the states are
    /// all there is to draw.
    #[test]
    fn a_held_runs_data_goes_on_through_its_steps() {
        let live = |start: f64, t: f64, h: f64| LiveStep {
            step: StepRow {
                start,
                t,
                h: t - start,
                order: 1,
            },
            states: vec![("h".to_owned(), h)],
        };
        let steps = [live(0.1, 0.12, 0.488), live(0.12, 0.16, 0.486)];
        let value = stepped_json(&[pass(1, 0.1, 0.49)], &steps, SimPacingMode::Lockstep);
        assert_eq!(value["times"], json!([0.1, 0.12, 0.16]));
        assert_eq!(value["series"][0]["values"], json!([0.49, 0.488, 0.486]));
        assert_eq!(value["series"][1]["values"], json!([0.1, null, null]));
        assert_eq!(value["series"][0]["segments"], json!([[0, 3]]));
        assert_eq!(
            value["diagnostics"]["steps"].as_array().map(Vec::len),
            Some(2)
        );
        assert!(value["non_finite"].is_null(), "{}", value["non_finite"]);
        let said = value["settings"].as_str().unwrap_or_default();
        assert!(said.contains("held in pass 2"), "{said}");

        let first = stepped_json(&[], &steps[..1], SimPacingMode::Lockstep);
        assert_eq!(first["simulated"], true);
        assert_eq!(first["times"], json!([0.12]));
        assert_eq!(first["series"][0]["name"], "h");
        assert_eq!(first["series"][0]["values"], json!([0.488]));
    }

    /// **A scenario no controller can reach says so, and names what it lacks** (Doug,
    /// 2026-12-29). `[transport.udp]` alone is not a connection to Rumoca, so it is not one
    /// here; the tank's scenario, which has every section, gets no note.
    #[test]
    fn a_scenario_no_controller_can_reach_names_what_it_lacks() {
        let dir = std::env::temp_dir().join(format!("hrw-cosim-lacks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scenario folder");
        std::fs::write(dir.join("TankLevel.mo"), TANK).expect("model");
        let scenario = dir.join("rumoca-scenario.toml");
        let alone = "[rumoca]\nversion = \"1\"\n[model]\nfile = \"TankLevel.mo\"\n\
                     name = \"TankLevel\"\n[sim]\ndt = 0.1\nmode = \"lockstep\"\n\
                     [input]\nmode = \"keyboard\"\n";
        std::fs::write(&scenario, alone).expect("scenario");
        let all = vec!["[transport.udp]", "[schema]", "[receive]", "[send]"];
        assert_eq!(missing_for_controller(&scenario), Some(all.clone()));

        let udp = "[transport.udp]\nlisten = \"127.0.0.1:4244\"\nsend = \"127.0.0.1:4242\"\n";
        std::fs::write(&scenario, format!("{alone}{udp}")).expect("scenario");
        assert_eq!(missing_for_controller(&scenario), Some(all[1..].to_vec()));

        // Some of the three is Rumoca's error to report, not a warning of HRW's.
        std::fs::write(&scenario, format!("{alone}[schema]\nbfbs = []\n")).expect("scenario");
        let refused = scheduled_args(&scenario)
            .err()
            .expect("a partial connection is refused");
        assert!(refused.contains("missing [receive, send]"), "{refused}");
        assert_eq!(missing_for_controller(&scenario), None);
        let _ = std::fs::remove_dir_all(&dir);

        let tank = crate::manifest_path!("examples", "cosim", "tank-level", "rumoca-scenario.toml");
        assert!(
            scheduled_args(Path::new(&tank)).is_ok(),
            "the tank resolves"
        );
        assert_eq!(missing_for_controller(Path::new(&tank)), None);

        let waits = no_controller_note(&all, SimPacingMode::Lockstep);
        assert!(waits.contains("[schema], [receive]") && waits.contains("cannot advance"));
        let runs = no_controller_note(&all, SimPacingMode::Realtime);
        assert!(!runs.contains("cannot advance"), "{runs}");
    }

    /// **A recording reads back as the run it kept**: every field of every pass, its steps
    /// and its events, and how the run ended. A file of another format is refused.
    #[test]
    fn a_recorded_run_reads_back_as_it_was() {
        let mut first = pass(1, 0.1, 0.49);
        first.received = vec![("local:inflow".to_owned(), 0.3)];
        first.inputs = vec![("q_in".to_owned(), 0.3)];
        first.sent = vec![("level".to_owned(), 0.49)];
        first.steps = vec![StepRow {
            start: 0.0,
            t: 0.125,
            h: 0.125,
            order: 1,
        }];
        first.events = vec![SimEvent {
            time: 0.05,
            cause: MeEventCause::StateEvent,
            crossed_roots: vec![0],
            crossed_deadlines: Vec::new(),
        }];
        let passes = vec![first, pass(2, 0.2, 0.48)];
        let recording = recording_json(
            "rumoca-scenario.toml",
            Some("[sim]\ndt = 0.1\n"),
            SimPacingMode::Lockstep,
            &passes,
            &Ok(2),
        );
        assert_eq!(recording["pacing"], "lockstep");
        assert_eq!(recording["passes"][0]["steps"][0]["accepted_time"], 0.125);
        assert_eq!(recording["passes"][0]["events"][0]["cause"], "StateEvent");

        // Through text, as the walk's folder keeps it.
        let text = recording.to_string();
        let read: Value = serde_json::from_str(&text).expect("json");
        let back = read_recording(&read).expect("reads back");
        assert_eq!(back.passes, passes);
        assert_eq!(back.ended, Ok(2));
        assert_eq!(back.pacing, SimPacingMode::Lockstep);
        assert_eq!(back.scenario, "rumoca-scenario.toml");
        assert_eq!(back.scenario_text.as_deref(), Some("[sim]\ndt = 0.1\n"));

        let stopped_with_error = recording_json(
            "s.toml",
            None,
            SimPacingMode::Realtime,
            &[],
            &Err("no".into()),
        );
        let back = read_recording(&stopped_with_error).expect("reads");
        assert_eq!(back.ended, Err("no".to_owned()));
        assert_eq!(back.pacing, SimPacingMode::Realtime);
        assert!(read_recording(&json!({ "format": "other" })).is_err());
        assert!(
            exchange_json(&passes)[0].get("values").is_none(),
            "the series carry them"
        );
    }

    /// **Every committed co-simulation walk is found again from the run it keeps**: read
    /// back and recorded again, the run gives the key its folder is named by, which is how
    /// the Simulation tab knows the walk is written. The tank's was kept before
    /// `scenario_text` was, and stopped being found when that field was added.
    #[test]
    fn a_committed_co_simulation_walk_is_found_from_its_kept_run() {
        use crate::walk_writer::{Job, RECORDING};
        let walks = Path::new(env!("CARGO_MANIFEST_DIR")).join("walks");
        let folders = |dir: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(dir)
                .expect("a folder of walks")
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect()
        };
        let mut checked = 0;
        for project in folders(&walks) {
            for model in folders(&project) {
                for walk in folders(&model) {
                    let Ok(kept) = std::fs::read_to_string(walk.join(RECORDING)) else {
                        continue;
                    };
                    let kept: Value = serde_json::from_str(&kept).expect("json");
                    let run = read_recording(&kept).expect("reads back");
                    let again = recording_json(
                        &run.scenario,
                        run.scenario_text.as_deref(),
                        run.pacing,
                        &run.passes,
                        &run.ended,
                    );
                    let source = std::fs::read_to_string(walk.join("source.mo"))
                        .expect("the walk's source")
                        .replace("\r\n", "\n");
                    let name = model.file_name().unwrap().to_string_lossy();
                    let job = Job::cosimulation(Path::new("."), &name, Some(&source), &again);
                    assert_eq!(
                        walk.file_name().unwrap().to_string_lossy(),
                        format!("{name}-cosim-{}", job.key),
                        "the walk is not found from its own run"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "the tank's co-simulation walk is committed");
    }

    /// A scenario HRW cannot observe is refused with the reason, before anything runs.
    #[test]
    fn a_missing_scenario_is_refused_with_the_reason() {
        let error = scheduled_args(Path::new("/no/such/rumoca-scenario.toml"))
            .err()
            .expect("refused");
        assert!(error.contains("no/such"), "{error}");
    }
}
