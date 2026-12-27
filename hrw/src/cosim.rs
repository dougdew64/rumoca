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
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

pub use rumoca_sim::SimPacingMode;
use rumoca_sim::scheduled_sim::ScheduledSimArgs;
use rumoca_sim::scheduled_sim::executor::LoopHost;
/// One pass of the loop, as Rumoca records it; re-exported so the window need not name
/// Rumoca's crate.
pub use rumoca_sim::scheduled_sim::executor::PassRecord;
use rumoca_sim::scheduled_sim::scenario::{ResolvedScenario, ScenarioOverrides, ViewerScene};
/// One accepted solver step, as a pass records it (`PassRecord::steps`).
pub use rumoca_solver::fmi_me::step_observation::MeStepRecord;
use serde_json::{Value, json};

use crate::simulation_view::{ReportSimulation, RunFacts};
use crate::worker::{SimData, SimEvent};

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

/// How many passes, or how long, the observer gathers before handing a batch over: a
/// lockstep run as fast as it can go makes thousands of passes a second, far more
/// often than a window needs to redraw.
const BATCH_PASSES: usize = 200;
const BATCH_INTERVAL: Duration = Duration::from_millis(50);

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

/// Run the scenario's co-simulation until `stop` is set, handing the passes to
/// `deliver` in batches as they happen. Returns how many passes the run made.
///
/// `pacing` overrides the scenario's `[sim] mode`; preparation does not read the
/// pacing (`docs/cosimulation-plan.md`, finding 2), so the run is the one the stage
/// tabs show whichever is chosen.
pub fn run(
    scenario: &Path,
    pacing: Option<SimPacingMode>,
    stop: Arc<AtomicBool>,
    mut deliver: impl FnMut(Vec<PassRecord>),
) -> Result<u64, String> {
    let args = scheduled_args(scenario)?;
    let mut batch: Vec<PassRecord> = Vec::new();
    let mut last_batch = Instant::now();
    let mut passes = 0_u64;
    let mut observe = |pass: &PassRecord| {
        passes = pass.pass;
        batch.push(pass.clone());
        if batch.len() >= BATCH_PASSES || last_batch.elapsed() >= BATCH_INTERVAL {
            deliver(std::mem::take(&mut batch));
            last_batch = Instant::now();
        }
    };
    let host = LoopHost {
        stop,
        pacing,
        terminal: false,
        viewer: false,
        observer: Some(&mut observe),
    };
    let ended = rumoca_sim::scheduled_sim::run_hosted(args, host).map_err(|e| e.to_string());
    if !batch.is_empty() {
        deliver(batch);
    }
    ended.map(|()| passes)
}

/// The passes as a run's trajectories: one sample per pass, at the time the pass
/// ended, for every variable the session exposed. A variable missing from a pass (none
/// should be) is a gap, not a zero.
pub fn sim_data(passes: &[PassRecord]) -> SimData {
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
    let steps: Vec<_> = passes.iter().flat_map(|pass| pass.steps.clone()).collect();
    let events = passes
        .iter()
        .flat_map(|pass| pass.events.iter().map(SimEvent::from))
        .collect();
    SimData {
        times: passes.iter().map(|pass| pass.time).collect(),
        n_states: 0,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: crate::worker::solver_steps_from_integrator(Some(&steps)),
        t_end: passes.last().map_or(0.0, |pass| pass.time),
        tolerance: None,
        termination: None,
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
pub fn simulation_json(passes: &[PassRecord], ended: Option<&Result<u64, String>>) -> Value {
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
        "Co-simulation, {state}: {} passes, to t = {reached:.3} s.",
        passes.len()
    ));
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The view's data says how far the run has got and whether it is still going, and
    /// before any pass it says what the run is waiting for.
    #[test]
    fn the_views_data_says_how_far_the_run_has_got() {
        let waiting = simulation_json(&[], None);
        assert_eq!(waiting["simulated"], false);
        assert_eq!(waiting["not_run"], WAITING);

        let passes = [pass(1, 0.1, 0.49), pass(2, 0.2, 0.48)];
        let running = simulation_json(&passes, None);
        assert_eq!(running["simulated"], true);
        assert_eq!(
            running["settings"],
            "Co-simulation, running: 2 passes, to t = 0.200 s."
        );
        assert_eq!(running["times"], json!([0.1, 0.2]));
        let stopped = simulation_json(&passes, Some(&Ok(2)));
        assert!(stopped["settings"].as_str().unwrap().contains("stopped"));

        let refused = simulation_json(&[], Some(&Err("no plant".to_owned())));
        assert_eq!(refused["error"], "no plant");
    }

    fn pass(n: u64, time: f64, h: f64) -> PassRecord {
        PassRecord {
            pass: n,
            time,
            values: vec![("h".to_owned(), h), ("q_in".to_owned(), 0.1 * n as f64)],
            ..PassRecord::default()
        }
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
        let mut first = pass(1, 0.1, 0.49);
        first.steps = vec![step(0.0, 0.04, 1), step(0.04, 0.12, 2)];
        // The solver stepped past the second pass's end: it has no step of its own.
        let second = pass(2, 0.2, 0.48);
        let mut third = pass(3, 0.3, 0.47);
        third.steps = vec![step(0.12, 0.32, 2)];

        let data = sim_data(&[first, second, third]);
        let ends: Vec<f64> = data.solver_steps.iter().map(|row| row.t).collect();
        assert_eq!(ends, [0.04, 0.12, 0.32]);
        assert_eq!(data.solver_steps[1].order, 2);
        assert!((data.solver_steps[2].h - 0.2).abs() < 1e-12);
        let mut with_steps = pass(1, 0.1, 0.49);
        with_steps.steps = vec![step(0.0, 0.1, 1)];
        let json = simulation_json(&[with_steps], None);
        assert_eq!(json["diagnostics"]["steps"][0]["order"], 1);
        let json = simulation_json(&[pass(1, 0.1, 0.49)], None);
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
            controller_stop.store(true, Ordering::Relaxed);
            levels
        });

        let mut passes: Vec<PassRecord> = Vec::new();
        let ran = run(&scenario, None, stop, |batch| passes.extend(batch));
        let levels = controller.join().expect("the controller");
        let _ = std::fs::remove_dir_all(&dir);

        let made = ran.expect("the run ends when the controller stops it");
        assert_eq!(levels.len(), 30, "the controller heard 30 sensor packets");
        assert_eq!(made as usize, passes.len(), "every pass was delivered");
        assert!(passes.len() >= 30, "{} passes", passes.len());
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

    /// A scenario HRW cannot observe is refused with the reason, before anything runs.
    #[test]
    fn a_missing_scenario_is_refused_with_the_reason() {
        let error = scheduled_args(Path::new("/no/such/rumoca-scenario.toml"))
            .err()
            .expect("refused");
        assert!(error.contains("no/such"), "{error}");
    }
}
