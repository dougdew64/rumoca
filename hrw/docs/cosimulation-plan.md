# Co-simulation in HRW — the plan

**Purpose:** how HRW comes to open a scenario, run Rumoca's scheduled simulation in lockstep with
a C++ controller, and plot it live; the findings that shaped the design, the Rumoca and HRW
changes in order, and what is still open.
**Status:** plan, agreed with Doug 2026-12-26. Steps 1–5 are live; step 6 (Chernobyl) is later.
**Doug's rulings for this effort (2026-12-26):** build straight through steps 2–5 until the tank
co-simulation runs in HRW, controller work included (*"do not wait for me to write controller
code"*); **do not wait for discussion or agreement with James** (upstreaming comes later, as pull
requests); and **commit and push as the work goes**, without asking, for this effort only.
**Read when:** working on any of steps 1–5, on `hrw/examples/cosim/`, or on `ideas.md` #106.

## The goal, in Doug's words and order

*"I very much want to draw the plot in HRW."* From the window he opens a scenario, starts a
co-simulation with one of three pacings, and watches the plant live while his C++ controller runs.
Ultimately: *"run a Chernobyl plant with an interactive controller … inserting or withdrawing
control rods."* Steps 1–5 are what he needs to begin writing C++ controller code; step 6 waits.

| Step | What | Section |
|---|---|---|
| 1 | Prove the co-simulation's stages are the run Rumoca makes | [Step 1](#step-1--the-same-preparation-by-construction) |
| 2 | A Rumoca API for embedding the scheduled loop, and a capture scope of each pass | [Step 2](#step-2--embedding-rumocas-scheduled-loop) |
| 3 | HRW: *Open scenario…*, *Start co-simulation*, pacing, live plot | [Step 3](#step-3--hrws-co-simulation-view) |
| 4 | The controller paces itself with a 10 Hz timer | [Steps 4 and 5](#steps-4-and-5--the-controller) |
| 5 | The controller takes operator input | [Steps 4 and 5](#steps-4-and-5--the-controller) |
| 6 | The Chernobyl plant with HCF's controller | later; `ideas.md` #106 |

The worked example everything is built and tested on is `hrw/examples/cosim/tank-level`
(`TankLevel.mo`, `tank.fbs`, `rumoca-scenario.toml`, a C++20 PI controller), which runs today
from the command line. Its skills are the ones [`controller-testing.md`](controller-testing.md)
lists.

## Findings that shape the design

Each was checked in the code or by a run on 2026-12-26.

1. **A batch run and a scheduled run share the compile but not the preparation.** HRW's stages
   1–6 (Parse → DAE) are the compile; stages 7–12 (Simplify → Solve lowering) are one call,
   `rumoca_sim::prepare_runtime_observed(dae, options)` (`hrw/src/worker/preparation.rs`). The
   scheduled run lowers through the same function — `lower_runtime_fmi_artifact` is
   `lower_runtime_fmi_artifact_observed` with an empty observer
   (`crates/rumoca-sim/src/solve_lowering/fmi.rs`) — but with the scenario's options, and lowering
   reads them throughout. For `TankLevel`, HRW's batch preparation fails at stage 12 (*"input `q_in`
   has neither a checked default nor a runtime value"*), as `rumoca sim TankLevel.mo` does, so HRW
   is accurate for batch; the scenario succeeds because it supplies `q_in = 0` as an initial input.
   That the compile (DAE) is the same was proven in step 1
   (`a_scenarios_model_compiles_to_the_same_dae_as_its_file`).
2. **Pacing does not affect preparation.** `SimOptions::pacing_mode` is read only by the session
   cache's key (`rumoca-sim/src/session_cache/options_key.rs`) and the Python binding's labels;
   nothing in lowering, the solver or the session reads it. The scheduled loop takes its pacing
   from the scenario (`cfg.effective_pacing_mode()`, `scheduled_sim/executor.rs`), not from the
   options. **So the pacing can be chosen when the run starts, without preparing again** — but it
   must reach the loop through the config or the API, not through `SimOptions`.
3. **A scenario does not always mean a scheduled run.** The CLI runs the scheduled loop only when
   `SimulationConfig::requires_scheduled_loop()` is true (`scenario_config/mod.rs`: FlatBuffers
   coupling, an external interface, transports, input, signals, locals, derive, debug log or
   reset); otherwise it runs a batch simulation with the scenario's `t_end`, `dt` and solver.
   HRW follows the same rule.
4. **Resolving a scenario into run arguments lives in the CLI binary**, not a library:
   `run_configured_simulation` in `crates/rumoca/src/cli.rs` resolves the model path and source
   roots against the scenario's folder, infers the model name and the solver label, and builds
   `ScheduledSimArgs`. The run's compile and `SimOptions` are then built inside
   `scheduled_sim::run` (`scheduled_sim/mod.rs`). Neither was callable by HRW; R1 and R2 (step 1)
   moved both into `rumoca-sim`.
5. **HRW observes only an `Auto` preparation.** `prepare_runtime_observed` refuses any other solver
   mode, because `Bdf` and the RK family lower differently. A scenario may name `bdf` or `rk-like`
   in `[sim] solver`; HRW refuses such a scenario with that reason until those paths are observed.
   The tank scenario names none, so it is `Auto`.
6. **The scheduled loop was written for a terminal program, not for embedding** (R3, step 2,
   added `run_hosted` and `LoopHost`). It installs a
   SIGINT/SIGTERM handler, puts the terminal in raw mode, starts an HTTP and a WebSocket server,
   prints status to stderr, and stops only on a key, a signal or the viewer's quit
   (`scheduled_sim/executor.rs`, `run_sim_loop`).
7. **Lockstep has no clock; the 10 Hz pacing belongs to the controller.** The tank's 60 s ran in
   39 ms. Rumoca's `[external_interface] command` launches a controller with no arguments
   (`Command::new(&self.command)`), so a period would travel by environment variable or file.
8. **What running the tank taught about the coupling** — the input routed through a local, the
   fixed-layout FlatBuffers codec, the controller speaking first, S2 — is in `ideas.md` #106.

## Decisions agreed with Doug, 2026-12-26

- **File → Open scenario…** opens a `rumoca-scenario.toml` alone; the model comes from its
  `[model]` section, as `rumoca sim -c` does. **File → Open…** stays the batch workflow, unchanged.
  The kind of run is chosen when opening because stages 7–12 depend on it.
- **One start button, meaning the run that was opened**: a batch run for a model, *Start
  co-simulation* for a scheduled scenario, with the pacing choice beside it. The window says which
  run it shows (for example *TankLevel, from rumoca-scenario.toml*).
- **Three pacings:** lockstep as fast as possible, lockstep paced by the controller's timer, and
  realtime. The first and third are Rumoca's `[sim] mode`; the second is lockstep plus a
  controller setting (finding 7). *As built, HRW's chooser offers Rumoca's own three modes by
  their names, and the controller's timer is set on the controller (`TANK_PERIOD_MS`); step 3's
  note says why.*
- **HRW embeds Rumoca's scheduled loop; it does not run `rumoca sim` as a child process.** Reasons:
  breakpoints in the running loop (charter Decision 6's reason for linking Rumoca), one build of
  Rumoca and one compile (a child runs whatever binary is on disk, stale twice on 2026-12-26), any
  detail observed as Rust data, and control by method call. A child reading the viewer's WebSocket
  was weighed as a faster first version and not chosen.
- **HRW never runs a loop of its own.** The co-simulation it shows is `scheduled_sim`'s loop,
  observed, so learning it is learning Rumoca (`ideas.md` #106, route 2).
- **Operator interaction lives in the controller; HRW observes.** On an RBMK the operator console
  and the automatic regulators are both control, so both are the C++ side's; HRW stays an
  observatory. Interactive runs are paced (realtime or the controller's timer).

## Step 1 — the same preparation, by construction

**R1 and R2 are done** (`ed5f3c9ee`, 2026-12-26): `scheduled_sim::scenario::ResolvedScenario::load`
(the CLI's `run_configured_simulation` now calls it) and `scheduled_sim::prepare`, returning
`ScheduledPreparation { compiled, options }` (`run` is now `prepare` followed by the loop). Tests:
three on resolution, and `prepare_carries_the_scenarios_initial_inputs_into_the_session`, which
also shows batch options refused for the same model. `b52566091` added the tolerances and
`ResolvedScenario::into_scheduled_args`, so neither the CLI nor HRW assembles the run's arguments.

**H1 and H2 are done** (2026-12-26; `DECISIONS.md`, *A scenario opens with the scheduled run's
preparation*): `ToWorker::CompileScenario`, `worker::compile_scenario`, `hrw --report --scenario`,
and HRW building rumoca-sim with the seven scheduled features. Tests in `worker/tests.rs`:
`a_scenario_opens_with_the_scheduled_runs_preparation`,
`a_scenarios_model_compiles_to_the_same_dae_as_its_file`,
`a_scenario_hrw_cannot_observe_is_refused_with_the_reason`. A scenario that does not require the
scheduled loop is refused (open its model with File → Open…) rather than opened as a batch run
with the scenario's options, as H1 first said; the window's menu item is H3. **Step 1 is done.**

**Rumoca (crates-only commit, no Claude co-author, clippy with the seven scheduled features):**

- **R1. Move scenario resolution into `rumoca-sim`.** A public function, beside
  `ScheduledSimArgs`, that turns a scenario path (plus the CLI's overrides) into the resolved run:
  model path and source, model name, source roots, solver label and mode, tolerances, and whether
  the scheduled loop is required. `run_configured_simulation` calls it, so the CLI and HRW resolve
  a scenario with one function.
- **R2. Split `scheduled_sim::run` into prepare and run.** A public `prepare` that compiles the
  model and builds the run's `SimOptions` (including `initial_inputs` from
  `initialization::initial_inputs`), and the loop that takes its result. `run` becomes `prepare`
  followed by the loop, so what HRW prepares is what `run` prepares.

**HRW:**

- **H1. Open a scenario.** A worker request that resolves the scenario through R1, compiles through
  R2 and observes the preparation with R2's options (`preparation::observe(dae, &options)`), so
  stages 7–12 are the scheduled run's. A scenario that does not require the scheduled loop (finding
  3) opens as a batch run with the scenario's options; a non-`Auto` solver is refused (finding 5).
  `hrw --report --scenario <file>` follows, as every surface draws the same data (Decision 24).
- **H2. Tests**, against the tank scenario: (a) its preparation succeeds and HRW's stage 12 is
  `ok`; (b) the DAE HRW compiles from `TankLevel.mo` by **File → Open…** equals the one R2
  compiles, which proves stages 1–6 are shared; (c) a Rumoca-side test that `run` prepares through
  `prepare`, so (a) observes the run and not a copy.

## Step 2 — embedding Rumoca's scheduled loop

**Rumoca** (built without waiting for James, by Doug's ruling; offered upstream afterwards):

- **R3. An embedding API for the loop:** a stop handle, a pacing override (finding 2), and the
  terminal features made optional — the signal handler, raw mode, stderr status, and the viewer's
  servers (finding 6). The CLI keeps today's behaviour by turning them all on.
- **R4. A capture scope of each pass**, in the shape of the existing preparation and parse capture
  scopes: the packet received and the inputs it set, the `advance_to(t + dt)` call and the solver
  steps taken inside it, and the packet sent. Observation-only; a candidate pull request.

**Step 2 is done** (`8fd4d881c`, `4b82e8abe`, 2026-12-26). R3 is `scheduled_sim::run_hosted(args,
executor::LoopHost)`: a stop flag, a pacing override, and `terminal` and `viewer` switches; `run`
is `run_hosted` with `LoopHost::command_line()`. `Devices::without_terminal` reads no keys from the
host's terminal. R4 is an observer rather than a thread-local scope (a host passes a closure):
`PassRecord` carries what was received (by route), the inputs set, what was sent, and every model
variable at the end of the pass. **Since 2026-12-27 it also carries the solver's own steps inside
each `dt`** (`PassRecord::steps`, `PassRecord::events`): `SimulationSession::observe_steps` lends the
live session the observer the batch runs already use (`rumoca_solver::fmi_me::step_observation`),
and the loop drains it once per pass. What it shows on the plant of the tests: BDF starting at
order 1 and climbing to 5, and steps that run past a pass's end, the value at the pass's time then
interpolated, so a pass can end with no step of its own. HRW joins the steps into the Simulation
tab's step-size and order plots (`cosim::sim_data`), which grow with the run. Test:
`each_pass_carries_the_integrators_accepted_steps`. The
scenario's schema and trace paths now resolve against its folder, like its model file. Tests in
`scheduled_sim`: `an_embedded_run_is_observed_each_pass_and_stops_on_request`,
`a_waiting_lockstep_run_stops_when_its_host_says_so`,
`schema_and_trace_paths_resolve_against_the_scenario`.

## Step 3 — HRW's co-simulation view

- **H3.** **File → Open scenario…** in the menu; *Start co-simulation* and a pacing choice on the
  Simulation tab; a stop button; a live plot drawn from R4's passes as they arrive (computed in
  shared Rust, drawn by the window, Decision 24). The run happens on the worker thread, never the
  window's.
- **Later surfaces:** the report of a co-simulation run, and a walk of it (the walk writer reads
  the passes). Neither comes first. **The walk is built (2026-12-27; `DECISIONS.md`, *A
  co-simulation's solver steps, and a walk that keeps its run*)**: *Write a walk for the
  co-simulation* beside the controls, once a run has stopped; the walk keeps its run
  (`run.json`) and puts it back when opened. Its report is built too (same day): *File → Export report* on a scenario writes the
  co-simulation on screen as the Simulation tab, with its walk, once it has stopped.

**Step 3 is done** (2026-12-26; `DECISIONS.md`, *The window runs a scenario's co-simulation*).
`hrw::cosim` runs the scenario through `run_hosted` with HRW as host (`cosim::run`), batches the
passes for the window, and turns them into a `SimData` (`cosim::sim_data`) and the Simulation
view's data (`cosim::simulation_json`); `compile_scenario` takes its refusals from there.
`ToWorker::CoSimulate` runs on a thread of its own (`spawn_cosimulation`), streaming
`FromWorker::CoSimPasses` and ending with `FromWorker::CoSimEnded`. The window: **File → Open
scenario…**, and on a scenario's Simulation tab a pacing dropdown, *Start co-simulation*, *Stop*
and a pass count in place of a model's stop time, tolerance and *Start simulation*; the plot grows as passes arrive
(`Plots::grow`) without losing the reader's curves or zoom. **The pacing chooser offers Rumoca's
three modes by Rumoca's names** (`lockstep`, `realtime`, `as_fast_as_possible`); pacing by the
controller's timer is the controller's setting (step 4), so HRW does not present it as its own.
Tests: `cosim::tests::the_tank_co_simulation_runs_in_lockstep_with_a_controller` (real UDP, the test
as controller, the tank's compiled schema committed as `tests/fixtures/tank.bfbs`), and the
window's `a_scenario_is_co_simulated_with_a_growing_plot`. Checked by hand: HRW hosting the
tank's scenario (`hrw/examples/cosim/tank-level`) with the real C++ controller paced at 20 ms (40 passes, stopped cleanly).

**Debugging the solver (2026-12-29).** *Debug* beside *Start co-simulation* runs the same
co-simulation and stops in VS Code after each solver step past a time the reader types. Rumoca
tells its host of each accepted step, with the states at its end, before the pass it belongs to
has ended (`LoopHost::step_watcher`); `cosim::Stepping` sends that step to the window
(`FromWorker::CoSimStep`), waits for it to be drawn, and calls `live_trace_breakpoint` on the
solver's own thread. Only the states have values at a step, so the other curves wait for the pass
(`cosim::stepped_json`). Using it: [`debug-set-sites.md`](debug-set-sites.md), *A co-simulation's
solver, step by step*. Tests: `scheduled_sim`'s `a_step_watcher_is_told_each_step_before_its_pass_ends`,
`cosim::tests::a_debugged_run_is_held_at_each_solver_step`, and the window's
`a_debugged_co_simulation_draws_each_solver_step`.

## Steps 4 and 5 — the controller

In `hrw/examples/cosim/tank-level/controller`, C++20, independent of steps 1–3 and usable from the
command line today.

- **C1. Pace the loop with a 10 Hz timer:** `clock_nanosleep` with `TIMER_ABSTIME` so lateness does
  not accumulate; the period from an environment variable (finding 7); each wake-up's lateness
  logged, which leads to `SCHED_FIFO` and PREEMPT_RT.
- **C2. Operator input:** the controller reads keys while holding its period — for the tank, raise
  or lower the setpoint, and switch to manual pump control. The tank's stand-ins for withdrawing and
  inserting rods.

Doug writes his own example (the heated mass) after learning from these; trying C++23 there, with
`std::expected` in place of exceptions, was suggested on 2026-12-26.

**Steps 4 and 5 are done** (2026-12-26). C1: `TANK_PERIOD_MS` and `periodic_timer.hpp`; a run
paced at 100 ms took 2.91 s of wall time for 3 s of plant time, waking 78 µs late at the median
and 221 µs at worst on this desktop kernel, logged per row (`late_us`). C2:
`operator_console.hpp` and keys `+ - a m u d q`, with `TANK_DURATION=0` to run until `q`; the
switch back from manual is bumpless (`PiController::take_over_from`, unit-tested; the pump
command moved 0.4785 to 0.4791 at the handover in a typed run).

## Open questions

- **Where R1 and R2 belong**: built in `rumoca-sim`. If James prefers another shape when they are
  offered upstream, H1 follows it.
- **Who launches the controller** in HRW's co-simulation: Doug in a terminal, as today, or HRW
  through the scenario's `[external_interface]`.
- **Whether HRW shows Rumoca's browser viewer** alongside its own plot, or turns it off (R3).
- **Realtime pacing and HRW's drawing rate**: a pass every 10 ms is faster than the window needs to
  draw; decimation is the window's job, and the capture must not drop passes.
- **Zenoh transport** is out of scope until a controller needs it.

## Rules that bind this work

The Rumoca changes follow the workspace `CLAUDE.md`'s instrumentation discipline: additive,
upstreamable, crates-only commits with no Claude co-author line, and clippy run with the features
CI uses (`scheduled-sim,scenario-config,input-keyboard,transport-udp,transport-zenoh,viewer-web,
process-control`; without them `scheduled_sim`'s executor does not compile). A crates change costs
Doug one MSL re-parse. Each Rumoca change that a walk offers breakpoints in is built steppable
(`hrw/CLAUDE.md`, *Debugging conventions*).
