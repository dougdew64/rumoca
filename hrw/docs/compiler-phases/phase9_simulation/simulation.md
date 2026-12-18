# Phase 9: Simulation

*Refreshed for Rumoca 0.11.0 on 2026-12-17, against the source. The 0.9.20 version described a
mass-matrix DAE handed to diffsol, an IC plan, and `f_m`/`f_z` event settling; none of that is
how 0.11.0 runs, and the account is in git history.*

## Overview

Simulation takes a `Dae` (phase 6), lowers it through solve lowering (phase 8) into a checked
**FMI 3.0 Model Exchange component**, and integrates that component. The one design decision to
take from this document: **every integrator reaches the model only through the FMI 3.0 Model
Exchange interface** (`rumoca-solver/src/fmi_me.rs`, SPEC_0038). An integrator asks for state
derivatives, directional derivatives and event indicators; it never sees equations, Solve rows
or layouts.

The crates:

- `crates/rumoca-sim/` — the facade: entry points, option validation, solver dispatch,
  `SimulationSession`, the scheduled (SIL) loop.
- `crates/rumoca-solver/` — backend-neutral contracts and the host: `SimOptions`, `SimResult`,
  `SimSolverMode`, the internal FMI ME contract (`fmi_me`), and the host-owned lifecycle, event
  location and event handling every integrator shares.
- `crates/rumoca-solver-diffsol/` — diffsol's **BDF**, behind the ME integrator interface.
  `DiffsolMethod` has one variant, `Bdf`.
- `crates/rumoca-solver-rk45/` — explicit Runge–Kutta: adaptive Dormand–Prince 5(4), and
  fixed-step methods of order 1, 2 and 4.
- `crates/rumoca-solver-velimplicit/`, `crates/rumoca-solver-semiimplicit/` — opt-in fixed-step
  profiles (linearly implicit Euler with a reused Jacobian; semi-implicit Euler).
- `crates/rumoca-eval-solve/` — the Solve-IR interpreter, and `nan_trace`.
- `crates/rumoca-exec-cranelift/` — compiles lowered Solve-IR to native residual and
  Jacobian-vector-product functions.

---

## Big picture

```
  Dae (phase 6)
     │  lower_correlated_for_simulation_with_overrides   (solve lowering, phase 8,
     ▼                                                     with the experiment's overrides)
  LoweredSolveModel
     │  finish_component → admit_runtime_component        (choose the execution backend)
     ▼
  MeModelArtifact  (an FmiComponent + its execution receipt)
     │  Auto: probe BDF, choose once
     ▼
  integrator ⇄ FMI 3.0 ME kernel ⇄ host (roots, events, output)
     ▼
  SimResult
```

The lowering half is `lower_runtime_fmi_artifact_observed` in
`rumoca-sim/src/solve_lowering/fmi.rs`.

---

## Entry points (`rumoca-sim/src/lib.rs`)

- **`simulate_with_diagnostics(dae, opts)`** — the ordinary entry. It validates the options
  (`backend_options::validate`), then dispatches on `opts.solver_mode`: `Auto` lowers and then
  selects an integrator; `RkLike`, `VelImplicit` and `FixedStep` go to the Runge–Kutta path;
  `Bdf` goes to diffsol.
- **`simulate_fmi_component(component, opts)`** — for an already-built component, e.g. one
  deserialized from the wire. A bare Solve model is deliberately not an entry: it carries no
  proof that its FMI inventory came from the same source construction.
- **`simulate_with_diagnostics_auto_nan_trace`** — if a run fails with an error that suggests a
  non-finite value, runs again once with `nan_trace` on to name the offending variables.
- **`PreparedSimulation`** (`build_simulation`, `run_prepared_simulation`,
  `refresh_prepared_vectors`) — build once and run many times, for repeated runs and parameter
  sweeps.

**This fork adds observation-only entries** (not upstream): `simulate_with_step_records` and
`simulate_with_optional_step_records` report each accepted step, and the latter's `Auto` arm is
split into `prepare_runtime_observed` (lower, lending the lowered model to an observer) and
`simulate_prepared_runtime_with_optional_step_records` (integrate that same artifact).
`simulate_prepared_runtime_observed` is that integration reporting, beside the steps, the role
the ME session gave each sample row (`MeTraceRole`: `Initialization`, `Nominal`, `EventLeft`,
`Settled`), so a plot can find an event's two sides without guessing from the values. It also
reports each event the session entered Event Mode for (`MeEventRecord`): the time, the cause
(`MeEventCause`), and for a located crossing the root conditions whose indicators changed
sign, by their position in Solve lowering's `events.root_conditions`. HRW names each root by
that program's source span (`simulation_view::root_sources`) and lists the events on the
Simulation tab's Summary.

---

## Solver modes

`SimOptions::default()` is `SimSolverMode::Auto`.

| Mode | Integrator |
|---|---|
| `Auto` | BDF if the initial BDF linearization is available, otherwise the adaptive RK path |
| `Bdf` | diffsol BDF |
| `RkLike` | adaptive Dormand–Prince 5(4) |
| `FixedStep` | fixed-step explicit RK (1 ms, classical 4th order by default) |
| `VelImplicit` | fixed-step linearly implicit Euler, Jacobian reused (1 ms, reuse 200) |

**How `Auto` chooses** (`select_auto_integrator_with_observation`, `rumoca-sim/src/diffsol.rs`):
it builds the BDF component and probes it. If the probe fails because the directional derivative
is unavailable (`MeError::DirectionalDerivativeUnavailable`), it selects RK; any other failure is
an error. **The choice is final for the run**: a later integration failure is never permission
to switch solvers.

ESDIRK34 and TR-BDF2 names still parse into the `Bdf` family (`SimSolverMode::from_external_name`),
but the diffsol adapter implements BDF only.

---

## Execution: compiled or interpreted

`SimOptions::execution_policy` defaults to `SimExecutionPolicy::NativeRequired`: the component's
programs must be compiled (`SimExecutionEngine::Cranelift`) and preparation complete before
anything runs. `Interpreter` forces the Solve-IR interpreter — the reference side of the backend
differential oracle — and `Auto` is the legacy selection. What was chosen, and why compiled
execution was refused if it was, is recorded in the artifact's execution receipt
(`rumoca-sim/src/native_execution.rs`).

---

## What the BDF integrator sees (`rumoca-solver-diffsol/src/me_integrator.rs`)

**An ODE in the continuous states, with no mass matrix.** diffsol's problem has a right-hand side
(the component's state derivatives), a Jacobian supplied as a **Jacobian-vector product**, and
empty mass and root operations. diffsol assembles the Jacobian by applying that product to one
seeded column at a time, and the coloring comes from the component's certified state-Jacobian
sparsity, so the BDF adapter derives no structure itself. Algebraic variables are not integrator
unknowns: the component computes them when it evaluates derivatives.

Two things the FMI standard does not have, which Rumoca's component needs (both listed in
`fmi_me.rs` as non-standard operations scheduled for removal):

- **`project_continuous_states`** — an index-reduced DAE carries a constraint manifold, and an
  accepted point is projected back onto it. It is a separate call so the host sees the state
  change explicitly.
- **`MeTime::event_boundary`** — the integrator must not step across a known event instant, and
  the component must evaluate the left limit there.

---

## Events (`rumoca-solver/src/fmi_me/root.rs`)

**Event location belongs to the host, not the integrator.** After each accepted step the host
samples the integrator's own continuous extension across the step and classifies the event
indicators with FMI's exact domains, `z > 0` versus `z <= 0` (the method is Shampine, Gladwell
and Brankin, ACM TOMS 17(1), 1991 — cited in the module). Crossing, arming and simultaneous-event
policy live only there.

At an event the host enters Event Mode with an `MeEventEntry` — the cause (a state event or a
scheduled instant), the located time, and the horizon it will not integrate past — and the
component runs its event iteration (`update_discrete_states`). Which storage an event may write,
`reinit` targets included, is fixed at lowering (`rumoca-ir-solve/src/event_writes.rs`).

---

## Initialization

Initialization is the ME lifecycle's **Initialization Mode** (`enter_initialization_mode` /
`exit_initialization_mode` in `rumoca-solver/src/fmi_me/kernel.rs`). What it solves was decided
by solve lowering: one checked initialization system (`rumoca-ir-solve/src/initialization.rs`),
with the complete initialization residual, a role for every row — solved for an unknown, or a
check over values something else determined — and the blocks of rows solved simultaneously
(MLS §8.6). HRW's Initialization tab shows that plan.

---

## Output: `SimResult` (`rumoca-solver/src/solver.rs`)

`times`, `names`, `data` (`data[variable][time]`), `n_states`, `variable_meta`, an optional
`termination` (time and message of an early stop), and `diagnostics` — non-aborting
diagnostics, each with a code, time, message, span and origin. `SimVariableMeta` carries the
role, `is_state`, attributes (`start`, `min`, `max`, `nominal`, `fixed`, unit, description) and,
for a state chosen by reduced selection, `state_coordinate`: the source scalar that state equals.

---

## Sessions and scheduled simulation

`SimulationSession` (`rumoca-sim/src/simulation_session.rs`) is the step-by-step interface:
`new`, `prepare_component` / `from_prepared_component`, `set_input` / `set_inputs`, `step`,
`advance_to`, `ensure_end_time`, `reset`, `time`, `get`, `selected_values`, `state`,
`input_names`, `variable_names`, and `execution_receipt`. The scheduled SIL loop
(`scheduled_sim`) is compiled only with all of its features: `scheduled-sim`, `scenario-config`,
`input-keyboard`, `transport-udp`, `transport-zenoh`, `viewer-web` and `process-control`.

---

## What HRW calls

- **The compile** prepares the runtime once, under observation:
  `rumoca_sim::prepare_runtime_observed`, in `hrw/src/worker/preparation.rs`. Every tab from
  Simplify to Solve lowering is read from that one preparation.
- **Run** integrates that same artifact:
  `rumoca_sim::simulate_prepared_runtime_observed`, in `hrw/src/worker.rs`
  (`simulate`). Step records exist only when BDF ran; row roles exist on both integrators, and
  the plots break a curve only between an `EventLeft` row and the `Settled` row after it
  (`worker::event_segments`).
- **A NaN retry** re-runs `simulate_with_diagnostics` with `nan_trace` on. That is a second
  preparation, and the log says so.

---

## Key files

| File | Purpose |
|---|---|
| `rumoca-sim/src/lib.rs` | entry points and dispatch |
| `rumoca-sim/src/solve_lowering/fmi.rs` | DAE → lowered model → runtime artifact |
| `rumoca-sim/src/diffsol.rs` | `PreparedSimulation`, `Auto` selection, the BDF host calls |
| `rumoca-sim/src/backend_options.rs` | option validation, fixed-step profiles |
| `rumoca-sim/src/native_execution.rs` | execution backend admission and receipt |
| `rumoca-sim/src/simulation_session.rs` | `SimulationSession` |
| `rumoca-solver/src/solver.rs` | `SimOptions`, `SimSolverMode`, `SimResult`, `SimVariableMeta` |
| `rumoca-solver/src/fmi_me.rs` | the FMI 3.0 ME contract and its operation map |
| `rumoca-solver/src/fmi_me/kernel.rs` | the component kernel's lifecycle |
| `rumoca-solver/src/fmi_me/root.rs` | event location and root application |
| `rumoca-solver/src/fmi_me/step_observation.rs` | accepted-step records (this fork) |
| `rumoca-solver-diffsol/src/me_integrator.rs` | diffsol BDF |
| `rumoca-solver-rk45/src/lib.rs` | Runge–Kutta methods |
| `rumoca-ir-solve/src/initialization.rs` | the initialization system |
| `rumoca-eval-solve/src/nan_trace.rs` | NaN tracing |
| `rumoca-exec-cranelift/src/lib.rs` | compiled residual and JVP functions |
