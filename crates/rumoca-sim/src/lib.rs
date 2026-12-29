//! High-level simulation facade for Rumoca.
//!
//! Re-exports the primitives crate `rumoca-solver` plus, when the
//! corresponding features are enabled, the diffsol/rk45 solver entry points
//! and the scheduled simulation module that drives scheduled scenario simulations.

use rumoca_core::Span;
use rumoca_ir_solve as solve;
use serde::{Deserialize, Serialize};

#[cfg(feature = "native-fmi-ls")]
mod native_fmi_ls;
#[cfg(all(not(target_arch = "wasm32"), feature = "native-fmi-ls-build"))]
pub use native_fmi_ls::LinkedNativeFmiLsComponent;
#[cfg(feature = "native-fmi-ls")]
pub use native_fmi_ls::{NativeFmiLsPreparationError, PreparedNativeFmiLsModel};

/// Checked Solve-only preparation and replay, plus runtime non-finite tracing.
pub use rumoca_eval_solve::{
    artifacts::lower_solve_artifacts,
    fmi_wire::{deserialize_fmi_component, retained_fmi_component_wire},
    model_wire::{deserialize_solve_model, solve_model_wire},
    nan_trace,
};
use rumoca_ir_dae as dae;
pub use rumoca_phase_solve::{fmi::finish_fmi_component, lower_solve_package, lower_solve_problem};

/// Refinement of a checked GALEC package into the Solve algorithm block an
/// `algorithm-block` target prints its C from (#483).
pub mod algorithm_block {
    pub use rumoca_phase_solve::{AlgorithmBlockLowerError, lower_algorithm_block};
}

pub use rumoca_solver::{
    BackendOptions, BackendOptionsError, DataSeries, HostStopGuard, HotpathStatsSnapshot,
    NumericalBackend, ObjectiveGradient, ProjectionFallback, ProjectionFallbackCounts,
    ProjectionFallbackReport, ProjectionSite, RunningKind, RunningTerm, RuntimeProgressSnapshot,
    RuntimeStopSchedule, RuntimeTraceContext, SimBackend, SimExecutionEngine, SimExecutionPolicy,
    SimExecutionReceipt, SimNativeDecline, SimNativeRefusal, SimOptions, SimPacingMode, SimResult,
    SimSolverMode, SimVariableMeta, SimulationRequestSummary, SimulationRunMetrics,
    SolverDeadlineGuard, TerminalTerm, TimeoutBudget, TimeoutExceeded, TrajectoryObjective,
    build_simulation_metrics_value, build_simulation_payload, is_solver_timeout_panic,
    panic_on_expired_solver_deadline, projection_fallbacks, projection_fallbacks_value,
    reset_projection_fallbacks, reset_step_counts, run_timeout_result, run_timeout_step,
    run_timeout_step_result, runtime_progress_snapshot, shared_value_proof_failures, step_counts,
    stop_time_reached_with_tol, time_advanced_with_tol, time_match_with_tol, trace_runtime_done,
    trace_runtime_progress, trace_runtime_start, trace_runtime_step_fail, trace_runtime_timeout,
};

macro_rules! scheduled_executor_items {
    ($($item:item)*) => {
        $(
            #[cfg(all(
                feature = "scheduled-sim",
                feature = "scenario-config",
                feature = "input-keyboard",
                feature = "transport-udp",
                feature = "transport-zenoh",
                feature = "viewer-web",
                feature = "process-control"
            ))]
            $item
        )*
    };
}

mod build_timing;
pub mod bulk;
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod error;
#[cfg(all(test, feature = "solver-rk45"))]
mod fixed_step_session_tests;
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod me_backend;
#[cfg(all(test, feature = "solver-rk45"))]
mod numerical_observation_tests;
#[cfg(feature = "precompiled-runtime")]
mod precompiled_runtime;
pub mod row_eval_trace;
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod session_cache;
#[cfg(feature = "precompiled-runtime")]
pub use precompiled_runtime::{export_precompiled_runtime, load_precompiled_runtime};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod session_protocol;
pub mod sim_trace_compare;
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod simulation_session;
scheduled_executor_items! {
    mod simulation_session_api;
}

#[cfg(feature = "solver-diffsol")]
mod diffsol;
#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "solver-rk45", feature = "solver-diffsol")
))]
mod native_execution;
#[cfg(all(
    target_arch = "wasm32",
    any(feature = "solver-rk45", feature = "solver-diffsol")
))]
use wasm_execution as native_execution;

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "solver-rk45", feature = "solver-diffsol")
))]
pub use native_execution::{
    NativeComputeInventory, native_compute_inventory, native_initialization_inventory,
};
/// Host-owned, in-process reuse of Cranelift compilation during fresh session construction.
#[cfg(not(target_arch = "wasm32"))]
pub mod native_compilation {
    pub use rumoca_exec_cranelift::compiler_cache::{
        NativeCompilationCache, NativeCompilationUsage,
    };
}
/// Opt-in calling-thread native emission diagnostics. No generated code reads
/// these counters, and machine-code worker execution is outside their scope.
#[cfg(not(target_arch = "wasm32"))]
pub mod native_expansion {
    pub use rumoca_exec_cranelift::{
        EXPANSION_FLOOR, ExpansionCopy, ExpansionEntry, ExpansionReport, ExpansionSource,
        ForcedExpansion, record_expansion_report,
    };
}

#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod backend_options;
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use backend_options::{fixed_step_backend_options, fixed_step_semi_implicit_backend_options};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
mod prepared_vectors;
mod solve_lowering;
#[cfg(all(
    any(target_arch = "wasm32", test),
    any(feature = "solver-rk45", feature = "solver-diffsol")
))]
mod wasm_execution;
pub use build_timing::BuildSimulationTimings;
#[cfg(feature = "solver-diffsol")]
pub use diffsol::{
    PreparedSimulation, build_simulation, build_simulation_with_stage_timing,
    build_simulation_with_stage_timing_and_lowered_model, check_initialization,
    check_prepared_initialization, run_prepared_simulation, simulate, simulate_dae,
};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use error::{SimError, SimFailureStage};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use prepared_vectors::{PreparedVectorError, refresh_prepared_vectors};
#[cfg(all(not(feature = "solver-diffsol"), feature = "solver-rk45"))]
pub use rk45::{simulate, simulate_dae};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use session_cache::{SimulationSessionCache, SimulationSessionLease};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use session_protocol::{
    SESSION_MAX_LINE_BYTES, SESSION_PARENT_DISCONNECTED_EXIT_CODE,
    SESSION_PROTOCOL_MISMATCH_EXIT_CODE, SESSION_PROTOCOL_VERSION, SessionCommand, SessionEvent,
    SessionServeExit, serve_session,
};
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use simulation_session::{PreparedSimulationComponent, SessionState, SimulationSession};
scheduled_executor_items! {
    pub(crate) use simulation_session_api::SimulationSessionApi;
}
// The inspection/debug facade (probes + their named report types) is surfaced
// through `solve_lowering` so the root stays a curated same-crate facade; the
// report types are re-exported from there rather than as root cross-crate uses.
pub use solve_lowering::{
    BlockReport, EX010_SESSION_PROTOCOL_VERSION, EX011_SESSION_MALFORMED_COMMAND,
    EX012_SESSION_INVALID_ARGUMENT, EvalAtProbe, EvalAtReport, EvalAtSlot, JacobianProbe,
    JacobianReport, ObjectiveGradientProbe, ParameterJacobianProbe, SimulationDiagnosticError,
    SingularityDiagnosis, StateAndParameterJacobianProbe, SteadyStateSensitivityProbe,
    StructuralReport, TearingReport, UnmatchedEquationDiagnosis, UnmatchedUnknownDiagnosis,
    diagnose_structural_singularity, eval_dae_at, jacobian_for_dae,
    lower_correlated_for_native_execution_with_overrides,
    lower_correlated_for_simulation_with_overrides, lower_dae_for_gpu_preparation,
    lower_dae_for_native_preparation, lower_dae_for_simulation,
    lower_for_differentiation_with_overrides, lower_for_simulation_with_overrides,
    parameter_jacobian_for_dae, state_and_parameter_jacobian_for_dae,
    steady_state_adjoint_objective_gradient_for_dae, steady_state_objective_gradient_for_dae,
    steady_state_parameter_sensitivity_for_dae, structural_report_for_dae,
};
pub use solve_lowering::{
    ExcludedParameter, ExclusionReason, Linearization, ParameterClassification,
    independent_tunable_parameters, linearization_for_dae, select_sensitivity_parameters,
};
#[cfg(feature = "fmi")]
pub use solve_lowering::{
    lower_fmi_c_export_component, lower_fmi_c_export_component_with_call_arithmetic,
    lower_fmi_component, lower_fmi_export_component, lower_fmi_ls_dae_export_component,
};

#[cfg(feature = "scenario-config")]
pub mod scenario_config;

#[cfg(feature = "solver-rk45")]
pub mod rk45;
#[cfg(feature = "solver-rk45")]
mod trajectory_sensitivity;
#[cfg(feature = "solver-rk45")]
pub use trajectory_sensitivity::{
    TrajectoryPlugin, TrajectorySession, trajectory_objective_gradient_for_dae,
    trajectory_sensitivity_for_dae,
};

scheduled_executor_items! {
    pub mod scheduled_sim;
}

#[cfg(feature = "report")]
pub mod report;

#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_with_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_with_observation(dae_model, opts, None)
}

/// Observe the same selected ME numerical path as `simulate_with_diagnostics`.
/// Unsupported readback affects only snapshot completeness, not integration.
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_with_numerical_observation(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: &rumoca_solver::fmi_me::numerical_observation::SettingsCollector,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_with_observation(dae_model, opts, Some(observation))
}

#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
fn simulate_with_observation(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    backend_options::validate(opts)?;
    match opts.solver_mode {
        SimSolverMode::Auto => simulate_with_auto_diagnostics(dae_model, opts, observation),
        SimSolverMode::RkLike | SimSolverMode::VelImplicit | SimSolverMode::FixedStep => {
            simulate_with_rk45_diagnostics(dae_model, opts, observation)
        }
        SimSolverMode::Bdf => simulate_with_diffsol_diagnostics(dae_model, opts, observation),
    }
}

#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub use simulate_with_diagnostics as simulate_dae_with_diagnostics;

/// Simulate on the BDF backend, reporting every accepted step.
///
/// The same numerical run as [`simulate_with_diagnostics`] with
/// `SimSolverMode::Bdf`, observed: the step records describe the *solve* — the
/// size the integrator chose and the order its continuous extension reached —
/// which `SimResult` does not carry because it describes the trajectory.
///
/// # Why this is BDF-only rather than dispatching
///
/// The observation seam lives in the ME session
/// ([`rumoca_solver::fmi_me::step_observation`]), and only the diffsol backend
/// drives it with a method that has a step size and an order to report at all.
/// **Dispatching and returning an empty `Vec` for the other modes would be the
/// worse choice**: an empty step list reads as a solve that took no steps,
/// which is a false claim about a run that integrated normally. So this names
/// its backend, and a caller asking for another one is told rather than shown
/// nothing.
#[cfg(feature = "solver-diffsol")]
pub fn simulate_with_step_records(
    dae_model: &dae::Dae,
    opts: &SimOptions,
) -> Result<
    (
        SimResult,
        Vec<rumoca_solver::fmi_me::step_observation::MeStepRecord>,
    ),
    SimulationDiagnosticError,
> {
    diffsol::simulate_with_step_records(dae_model, opts)
}

/// Simulate by `opts.solver_mode`, reporting accepted steps **when the backend
/// that ran has them to report**.
///
/// `None` and `Some(vec![])` mean different things, and the difference is the
/// reason for the `Option`. `None` is *this backend does not report steps* —
/// the RK-like run's steps are not reported (it runs in the same ME session,
/// whose recorder sees its accepted steps; [`simulate_prepared_runtime_observed`]
/// reports that run's events and trace roles and drops its steps, so this
/// entry's `steps` contract is unchanged).
/// `Some(empty)` would be *it reported none*, a claim about a solve that took
/// no steps. A single `Vec` would have collapsed the two and told a reader the
/// false one.
///
/// This is the entry a caller wants when it does not choose the backend.
/// `Auto` resolves through `select_auto_integrator`, which is the unobserved
/// path's `select_auto_integrator_with_observation` with no settings
/// collector, so observation never changes which integrator runs.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_with_optional_step_records(
    dae_model: &dae::Dae,
    opts: &SimOptions,
) -> Result<
    (
        SimResult,
        Option<Vec<rumoca_solver::fmi_me::step_observation::MeStepRecord>>,
    ),
    SimulationDiagnosticError,
> {
    // The same option check, and the same dispatch, as `simulate_with_observation`:
    // an observed run must refuse what the unobserved one refuses.
    backend_options::validate(opts)?;
    match opts.solver_mode {
        SimSolverMode::Bdf => {
            let (result, records) = diffsol::simulate_with_step_records(dae_model, opts)?;
            Ok((result, Some(records)))
        }
        SimSolverMode::RkLike | SimSolverMode::VelImplicit | SimSolverMode::FixedStep => {
            simulate_with_rk45_diagnostics(dae_model, opts, None).map(|result| (result, None))
        }
        SimSolverMode::Auto => {
            let runtime = prepare_runtime_observed(dae_model, opts, |_| {})?;
            simulate_prepared_runtime_with_optional_step_records(runtime, opts)
        }
    }
}

/// A model lowered for an `Auto` simulation and not yet integrated.
///
/// It is the runtime artifact [`simulate_with_optional_step_records`] builds
/// and then integrates, held between the two so a caller can inspect the
/// lowering (through [`prepare_runtime_observed`]'s observer) and then run
/// **that same artifact** rather than lowering the model a second time.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub struct PreparedRuntime {
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
}

/// Lower `dae_model` for an `Auto` simulation, lending the lowered model to
/// `observe` before it becomes the runtime artifact.
///
/// This is the lowering half of [`simulate_with_optional_step_records`]'s
/// `Auto` arm, which is now exactly this call followed by
/// [`simulate_prepared_runtime_with_optional_step_records`]. Observation-only:
/// `observe` gets a shared borrow of the value the artifact is then built from.
///
/// Options are validated first, as [`simulate_with_diagnostics`] validates them
/// before it lowers, so a caller that prepares and then integrates is refused
/// exactly where a caller of the combined entry would be.
///
/// **Only `SimSolverMode::Auto` is accepted.** This always lowers as `Auto`
/// does; the `Bdf` path lowers differently (its overrides are applied
/// separately), so a caller passing another mode would observe a run that mode
/// never makes. Any other mode is refused with
/// [`SimulationDiagnosticError::RuntimePreparation`] before any lowering. Use
/// [`simulate_with_optional_step_records`] to run a chosen mode.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn prepare_runtime_observed(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observe: impl FnMut(&rumoca_phase_solve::LoweredSolveModel<'_>),
) -> Result<PreparedRuntime, SimulationDiagnosticError> {
    backend_options::validate(opts)?;
    refuse_non_auto_preparation(opts)?;
    let (artifact, execution_backend) =
        solve_lowering::lower_runtime_fmi_artifact_observed(dae_model, opts, observe)?;
    Ok(PreparedRuntime {
        artifact,
        execution_backend,
    })
}

/// Integrate a [`PreparedRuntime`] under `Auto` integrator selection,
/// reporting accepted steps when the backend that ran has them.
///
/// The integration half of [`simulate_with_optional_step_records`]'s `Auto`
/// arm. `opts` should be the options the runtime was prepared with; the
/// integrator choice is made here, from the artifact, exactly as the combined
/// entry makes it. A `solver_mode` other than `Auto` is refused, as
/// [`prepare_runtime_observed`] refuses it, because this would integrate under
/// `Auto` selection regardless.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_prepared_runtime_with_optional_step_records(
    runtime: PreparedRuntime,
    opts: &SimOptions,
) -> Result<
    (
        SimResult,
        Option<Vec<rumoca_solver::fmi_me::step_observation::MeStepRecord>>,
    ),
    SimulationDiagnosticError,
> {
    simulate_prepared_runtime_observed(runtime, opts).map(|(result, run)| (result, run.steps))
}

/// What an observed run reports beside its `SimResult`.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
#[derive(Debug)]
#[non_exhaustive]
pub struct RunObservation {
    /// The accepted steps, when the backend that ran reports them; see
    /// [`simulate_with_optional_step_records`] for why `None` differs from an
    /// empty list.
    pub steps: Option<Vec<rumoca_solver::fmi_me::step_observation::MeStepRecord>>,
    /// The role of each row of `SimResult::times`
    /// ([`MeTraceRole`](rumoca_solver::fmi_me::step_observation::MeTraceRole)),
    /// which is how a reader finds an event's left limit and settled value
    /// without guessing from the values. Reported on both integrators, since
    /// both run in the ME session that decides the roles. `None` when the run
    /// ended before a session existed: a model that terminated during
    /// initialization.
    pub trace_roles: Option<Vec<rumoca_solver::fmi_me::step_observation::MeTraceRole>>,
    /// Every event the session entered Event Mode for, in order:
    /// its time, its cause, and for a located crossing which root conditions crossed
    /// ([`MeEventRecord`](rumoca_solver::fmi_me::step_observation::MeEventRecord)).
    /// Reported on both integrators. `None` exactly when `trace_roles` is: with
    /// no session finished, an empty list would claim a run with no events.
    pub events: Option<Vec<rumoca_solver::fmi_me::step_observation::MeEventRecord>>,
    /// Where the run stood when the host stopped it ([`HostStopGuard`]), before
    /// its stop time: the result is the run up to there. `None` when the host
    /// did not stop it.
    pub host_stop: Option<f64>,
}

/// [`simulate_prepared_runtime_with_optional_step_records`], also reporting
/// the trace's row roles and the events the session entered Event Mode for.
///
/// The same integrator choice and the same run; the observer is lent to the
/// session after it exists and is handed only what the session already holds.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_prepared_runtime_observed(
    runtime: PreparedRuntime,
    opts: &SimOptions,
) -> Result<(SimResult, RunObservation), SimulationDiagnosticError> {
    simulate_prepared_runtime_watched(runtime, opts, &mut ())
}

/// [`simulate_prepared_runtime_observed`], also telling `watcher` everything as
/// the run goes, the trace so far included
/// ([`MeStepObserver::observe_trace`](rumoca_solver::fmi_me::step_observation::MeStepObserver::observe_trace)),
/// so a host can show a run before it ends. The same run: a watcher is handed
/// only shared borrows and can return nothing.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_prepared_runtime_watched(
    runtime: PreparedRuntime,
    opts: &SimOptions,
    watcher: &mut dyn rumoca_solver::fmi_me::step_observation::MeStepObserver,
) -> Result<(SimResult, RunObservation), SimulationDiagnosticError> {
    use rumoca_solver::fmi_me::step_observation::MeStepRecorder;

    refuse_non_auto_preparation(opts)?;
    let PreparedRuntime {
        artifact,
        execution_backend,
    } = runtime;
    let mut recorder = MeStepRecorder::new();
    let mut observer = (&mut recorder, watcher);
    let (result, backend_reports_steps) =
        match diffsol::select_auto_integrator(&artifact, opts, execution_backend.clone())
            // Converted as `simulate_artifact_auto` converts, so a failure here reads
            // as the same error the unobserved run reports.
            .map_err(SimulationDiagnosticError::from)?
        {
            diffsol::SelectedAutoIntegrator::Bdf(Some(prepared)) => (
                diffsol::simulate_probed_observed(&prepared, &mut observer)
                    .map_err(SimulationDiagnosticError::from)?,
                true,
            ),
            diffsol::SelectedAutoIntegrator::Bdf(None) => (
                diffsol::simulate_artifact_observed(
                    artifact,
                    opts,
                    execution_backend,
                    &mut observer,
                )
                .map_err(SimulationDiagnosticError::from)?,
                true,
            ),
            // The RK-like run runs in the same ME session, so the recorder sees
            // its accepted steps, events and trace roles. Its events and roles
            // are reported; its steps are dropped, as they were before roles
            // were observed, so this entry's `steps` contract is unchanged.
            diffsol::SelectedAutoIntegrator::RkLike => (
                rk45::simulate_artifact_step_observed(
                    artifact,
                    opts,
                    execution_backend,
                    &mut WithoutSteps(&mut observer),
                )
                .map_err(SimulationDiagnosticError::from)?,
                false,
            ),
        };
    let host_stop = recorder.host_stop();
    let events = recorder.take_events();
    let (steps, trace_roles) = recorder.into_parts();
    Ok((
        result,
        RunObservation {
            steps: backend_reports_steps.then_some(steps),
            events: trace_roles.is_some().then_some(events),
            trace_roles,
            host_stop,
        },
    ))
}

/// An observer told everything but the accepted steps: the RK-like run's are not
/// part of what this entry reports, so its watcher is not shown them either.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
struct WithoutSteps<T>(T);

#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
impl<T: rumoca_solver::fmi_me::step_observation::MeStepObserver>
    rumoca_solver::fmi_me::step_observation::MeStepObserver for WithoutSteps<T>
{
    fn observe(&mut self, _event: rumoca_solver::fmi_me::step_observation::MeStepEvent) {}

    fn observe_event(&mut self, event: &rumoca_solver::fmi_me::step_observation::MeEventRecord) {
        self.0.observe_event(event);
    }

    fn observe_trace_roles(
        &mut self,
        roles: &[rumoca_solver::fmi_me::step_observation::MeTraceRole],
    ) {
        self.0.observe_trace_roles(roles);
    }

    fn observe_trace(&mut self, trace: &rumoca_solver::fmi_me::step_observation::MeTraceSoFar<'_>) {
        self.0.observe_trace(trace);
    }

    fn observe_host_stop(&mut self, time: f64) {
        self.0.observe_host_stop(time);
    }
}

/// Refuse a split `Auto` entry asked to honour a mode it cannot.
///
/// [`prepare_runtime_observed`] and
/// [`simulate_prepared_runtime_with_optional_step_records`] lower and integrate
/// as `Auto` does whatever `opts.solver_mode` says, so any other mode would be
/// silently replaced by `Auto`'s run. Refusing makes that impossible rather
/// than documented.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
fn refuse_non_auto_preparation(opts: &SimOptions) -> Result<(), SimulationDiagnosticError> {
    if opts.solver_mode == SimSolverMode::Auto {
        return Ok(());
    }
    Err(SimulationDiagnosticError::RuntimePreparation {
        message: format!(
            "the prepared-runtime entry runs only Auto integrator selection, but solver mode \
             {:?} was requested; use simulate_with_optional_step_records to run a chosen mode",
            opts.solver_mode
        ),
        span: None,
    })
}

/// Simulate one already-constructed correlated FMI component, dispatching by
/// `opts.solver_mode`.
///
/// Wire callers replay through `rumoca_eval_solve::fmi_wire::deserialize_fmi_component`;
/// a bare Solve root is deliberately not a simulation entry because it carries
/// no proof that its FMI inventory came from the same source construction.
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_fmi_component(
    component: rumoca_ir_solve::fmi::FmiComponent,
    opts: &SimOptions,
) -> Result<SimResult, SimulationDiagnosticError> {
    backend_options::validate(opts)?;
    let execution_backend = native_execution::admitted_native_execution_backend(
        opts,
        component.runtime_view().model(),
    )?;
    let receipt = native_execution::execution_receipt(opts, component.runtime_view().model());
    let artifact =
        rumoca_solver::fmi_me::MeModelArtifact::new(component).with_execution_receipt(receipt);
    match opts.solver_mode {
        SimSolverMode::Auto => simulate_artifact_auto(artifact, opts, execution_backend, None),
        SimSolverMode::RkLike | SimSolverMode::VelImplicit | SimSolverMode::FixedStep => {
            simulate_artifact_rk45(artifact, opts, execution_backend, None)
        }
        SimSolverMode::Bdf => simulate_artifact_diffsol(artifact, opts, execution_backend, None),
    }
}

#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
fn simulate_artifact_auto(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    match diffsol::select_auto_integrator_with_observation(
        &artifact,
        opts,
        execution_backend.clone(),
        observation,
    )
    .map_err(SimulationDiagnosticError::from)?
    {
        diffsol::SelectedAutoIntegrator::Bdf(Some(prepared)) => {
            diffsol::simulate_prepared_with_observation(&prepared, observation)
                .map_err(SimulationDiagnosticError::from)
        }
        diffsol::SelectedAutoIntegrator::Bdf(None) => {
            simulate_artifact_diffsol(artifact, opts, execution_backend, observation)
        }
        diffsol::SelectedAutoIntegrator::RkLike => {
            simulate_artifact_rk45(artifact, opts, execution_backend, observation)
        }
    }
}

#[cfg(all(feature = "solver-diffsol", not(feature = "solver-rk45")))]
fn simulate_artifact_auto(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_artifact_diffsol(artifact, opts, execution_backend, observation)
}

#[cfg(all(not(feature = "solver-diffsol"), feature = "solver-rk45"))]
fn simulate_artifact_auto(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_artifact_rk45(artifact, opts, execution_backend, observation)
}

#[cfg(feature = "solver-rk45")]
fn simulate_artifact_rk45(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    rk45::simulate_artifact_with_observation(artifact, opts, execution_backend, observation)
        .map_err(SimulationDiagnosticError::from)
}

#[cfg(all(
    any(feature = "solver-diffsol", feature = "solver-rk45"),
    not(feature = "solver-rk45")
))]
fn simulate_artifact_rk45(
    _artifact: rumoca_solver::fmi_me::MeModelArtifact,
    _opts: &SimOptions,
    _execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    _observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    Err(SimulationDiagnosticError::Solver(
        "rk-like solver requested, but this build does not include the rk45 backend".to_string(),
    ))
}

#[cfg(feature = "solver-diffsol")]
fn simulate_artifact_diffsol(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    diffsol::simulate_artifact_with_observation(artifact, opts, execution_backend, observation)
        .map_err(SimulationDiagnosticError::from)
}

#[cfg(all(
    any(feature = "solver-diffsol", feature = "solver-rk45"),
    not(feature = "solver-diffsol")
))]
fn simulate_artifact_diffsol(
    _artifact: rumoca_solver::fmi_me::MeModelArtifact,
    _opts: &SimOptions,
    _execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    _observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    Err(SimulationDiagnosticError::Solver(
        "bdf/diffsol solver requested, but this build does not include the diffsol backend"
            .to_string(),
    ))
}

/// Simulate, and if it fails with an error that suggests a non-finite
/// (`NaN`/`inf`) value, automatically re-run once with NaN tracing enabled so
/// the offending model variable(s) are reported — turning an opaque
/// "step size too small" into an actionable diagnostic. Intended for
/// scheduled single-model use (the CLI); bulk callers should use
/// [`simulate_with_diagnostics`] to avoid the retry cost.
#[cfg(any(feature = "solver-diffsol", feature = "solver-rk45"))]
pub fn simulate_with_diagnostics_auto_nan_trace(
    dae_model: &dae::Dae,
    opts: &SimOptions,
) -> Result<SimResult, SimulationDiagnosticError> {
    let result = simulate_with_diagnostics(dae_model, opts);
    if let Err(error) = &result
        && !nan_trace::nan_trace_enabled()
        && nan_trace::error_suggests_nonfinite(&error.to_string())
    {
        eprintln!(
            "note: simulation failed with a possible non-finite (NaN/inf) value; \
             re-running with NaN tracing to locate the offending variable(s)..."
        );
        nan_trace::set_nan_trace(true);
        let _ = simulate_with_diagnostics(dae_model, opts);
        nan_trace::set_nan_trace(false);
    }
    result
}

#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
fn simulate_with_auto_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    let (artifact, execution_backend) =
        solve_lowering::lower_runtime_fmi_artifact(dae_model, opts)?;
    simulate_artifact_auto(artifact, opts, execution_backend, observation)
}

#[cfg(all(feature = "solver-diffsol", not(feature = "solver-rk45")))]
fn simulate_with_auto_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_with_diffsol_diagnostics(dae_model, opts, observation)
}

#[cfg(all(not(feature = "solver-diffsol"), feature = "solver-rk45"))]
fn simulate_with_auto_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    simulate_with_rk45_diagnostics(dae_model, opts, observation)
}

#[cfg(all(test, not(feature = "solver-diffsol"), feature = "solver-rk45"))]
mod solver_mode_tests {
    use super::*;

    #[test]
    fn auto_mode_uses_rk45_when_diffsol_is_not_built() {
        let mut source_map = rumoca_core::SourceMap::new();
        let source = source_map.add("solver_mode_test.mo", "Real x(start=0); der(x)=1;");
        let declaration =
            dae::DaeProvenance::source(rumoca_core::Span::from_offsets(source, 0, 15))
                .expect("test declaration has real provenance");
        let owner = dae::DaeProvenance::source(rumoca_core::Span::from_offsets(source, 17, 26))
            .expect("test equation has real provenance");
        let model = dae::Dae::construct(source_map, |construction| {
            let real = construction.types(|types| {
                types.intern(
                    rumoca_core::TypeId::new(0),
                    dae::ValueType::scalar(dae::ScalarType::Real),
                    declaration,
                )
            })?;
            let start = construction.expressions(|expressions| {
                expressions
                    .at(declaration)
                    .literal(dae::DaeLiteral::Real(0.0))
            })?;
            let state = construction.variables(|variables| {
                variables.state(
                    rumoca_core::VarName::new("x"),
                    real,
                    declaration,
                    dae::VariableAttributes {
                        start: Some(start),
                        ..dae::VariableAttributes::default()
                    },
                )
            })?;
            let residual = construction.expressions(|expressions| {
                let derivative = expressions
                    .at(owner)
                    .coordinate(dae::CoordinateInput::Derivative(state))?;
                let one = expressions.at(owner).literal(dae::DaeLiteral::Real(1.0))?;
                expressions
                    .at(owner)
                    .binary(dae::BinaryOperator::Subtract, derivative, one)
            })?;
            construction.continuous(|continuous| continuous.value_equation(owner, residual))
        })
        .expect("test DAE is valid by construction");
        let result = simulate_with_diagnostics(
            &model,
            &SimOptions {
                solver_mode: SimSolverMode::Auto,
                t_end: 0.01,
                dt: Some(0.01),
                ..Default::default()
            },
        );
        assert!(
            !matches!(
                result,
                Err(SimulationDiagnosticError::Solver(ref message))
                    if message.contains("diffsol backend")
            ),
            "auto mode incorrectly selected diffsol stub: {result:?}"
        );
    }
}

#[cfg(feature = "solver-rk45")]
fn simulate_with_rk45_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    rk45::simulate_with_observation(dae_model, opts, observation)
}

#[cfg(all(
    any(feature = "solver-diffsol", feature = "solver-rk45"),
    not(feature = "solver-rk45")
))]
fn simulate_with_rk45_diagnostics(
    _dae_model: &dae::Dae,
    _opts: &SimOptions,
    _observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    Err(SimulationDiagnosticError::Solver(
        "rk-like solver requested, but this build does not include the rk45 backend".to_string(),
    ))
}

#[cfg(feature = "solver-diffsol")]
fn simulate_with_diffsol_diagnostics(
    dae_model: &dae::Dae,
    opts: &SimOptions,
    observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    diffsol::simulate_with_diagnostics(dae_model, opts, observation)
}

#[cfg(all(
    any(feature = "solver-diffsol", feature = "solver-rk45"),
    not(feature = "solver-diffsol")
))]
fn simulate_with_diffsol_diagnostics(
    _dae_model: &dae::Dae,
    _opts: &SimOptions,
    _observation: Option<&rumoca_solver::fmi_me::numerical_observation::SettingsCollector>,
) -> Result<SimResult, SimulationDiagnosticError> {
    Err(SimulationDiagnosticError::Solver(
        "bdf solver requested, but this build does not include the diffsol backend".to_string(),
    ))
}

#[cfg(feature = "report")]
pub mod web;

pub fn build_variable_meta(
    dae_model: &dae::Dae,
    names: &[String],
) -> Result<Vec<SimVariableMeta>, SimulationDiagnosticError> {
    dae_model.inspect(|view| {
        let causal_definitions = rumoca_phase_structural::CausalDefinitions::derive(view);
        let mut by_name = std::collections::HashMap::new();
        for (id, variable) in view.variables() {
            for scalar in 0..variable.scalar_count() {
                let name = variable
                    .scalar_name(scalar)
                    .expect("checked scalar variable has a name");
                by_name.insert(
                    name.clone(),
                    checked_variable_meta(
                        dae_model,
                        view,
                        variable,
                        causal_definitions.event_holds_variable(id),
                        name,
                    ),
                );
            }
        }
        names
            .iter()
            .map(|name| {
                by_name.get(name).cloned().ok_or_else(|| {
                    SimulationDiagnosticError::RuntimePreparation {
                        message: format!(
                            "Solve output `{name}` has no checked DAE variable identity"
                        ),
                        span: None,
                    }
                })
            })
            .collect()
    })
}

fn checked_variable_meta<'dae>(
    model: &dae::Dae,
    view: dae::DaeView<'dae>,
    variable: dae::VariableView<'dae>,
    event_held: bool,
    name: String,
) -> SimVariableMeta {
    SimVariableMeta {
        name,
        role: variable_role_name(variable.role()).to_string(),
        is_state: variable.role() == dae::VariableRole::State,
        value_type: Some(format!("{:?}", variable.value_type().scalar_type())),
        variability: Some(format!("{:?}", variable.variability())),
        time_domain: Some(variable_time_domain(variable.role(), event_held).to_string()),
        unit: variable.unit().map(str::to_string),
        start: variable
            .start()
            .and_then(|id| expression_source(model, view, id)),
        min: variable
            .minimum()
            .and_then(|id| expression_source(model, view, id)),
        max: variable
            .maximum()
            .and_then(|id| expression_source(model, view, id)),
        nominal: variable
            .nominal()
            .and_then(|id| expression_source(model, view, id)),
        // Reporting metadata only; per-scalar initialization is decided in the
        // solve lowering, not from this reduced flag.
        fixed: variable.fixed_uniform(),
        description: variable.description().map(str::to_string),
        state_coordinate: None,
        phasor: None,
    }
}

fn expression_source<'dae>(
    model: &dae::Dae,
    view: dae::DaeView<'dae>,
    expression: dae::ExprId<'dae>,
) -> Option<String> {
    model
        .source_text(view.expression(expression)?.provenance())
        .map(str::to_string)
}

const fn variable_role_name(role: dae::VariableRole) -> &'static str {
    match role {
        dae::VariableRole::Parameter => "parameter",
        dae::VariableRole::Constant => "constant",
        dae::VariableRole::Input => "input",
        dae::VariableRole::State => "state",
        dae::VariableRole::Algebraic => "algebraic",
        dae::VariableRole::Output => "output",
        dae::VariableRole::DiscreteReal => "discrete-real",
        dae::VariableRole::DiscreteValue => "discrete-valued",
    }
}

const fn variable_time_domain(role: dae::VariableRole, event_held: bool) -> &'static str {
    match (role, event_held) {
        (dae::VariableRole::Algebraic | dae::VariableRole::Output, true) => "event-discontinuous",
        (dae::VariableRole::Parameter | dae::VariableRole::Constant, _) => "static",
        (dae::VariableRole::DiscreteReal | dae::VariableRole::DiscreteValue, _) => "event-discrete",
        (
            dae::VariableRole::Input
            | dae::VariableRole::State
            | dae::VariableRole::Algebraic
            | dae::VariableRole::Output,
            _,
        ) => "continuous-time",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunableParameterMeta {
    pub name: String,
    pub default_value: f64,
    pub unit: Option<String>,
    pub start: Option<String>,
    pub min: Option<String>,
    pub max: Option<String>,
    pub nominal: Option<String>,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub fixed: Option<bool>,
    pub description: Option<String>,
}

pub fn build_tunable_parameter_meta(
    dae_model: &dae::Dae,
    solve_model: &solve::SolveModel,
) -> Result<Vec<TunableParameterMeta>, SimulationDiagnosticError> {
    dae_model.inspect(|view| {
        let mut result = Vec::new();
        for (_, variable) in view.variables().filter(|(_, variable)| {
            variable.role() == dae::VariableRole::Parameter && variable.is_tunable()
        }) {
            result.extend(tunable_variable_meta(
                dae_model,
                view,
                solve_model,
                variable,
            )?);
        }
        Ok(result)
    })
}

fn tunable_variable_meta<'dae>(
    dae_model: &dae::Dae,
    view: dae::DaeView<'dae>,
    solve_model: &solve::SolveModel,
    variable: dae::VariableView<'dae>,
) -> Result<Vec<TunableParameterMeta>, SimulationDiagnosticError> {
    let minimum = evaluated_attribute(view, variable, variable.minimum())?;
    let maximum = evaluated_attribute(view, variable, variable.maximum())?;
    let mut result = Vec::with_capacity(variable.scalar_count());
    for scalar in 0..variable.scalar_count() {
        let name = variable
            .scalar_name(scalar)
            .expect("checked scalar variable has a name");
        let index = parameter_slot(solve_model, variable, &name)?;
        let default_value = solve_model.parameters.get(index).copied().ok_or_else(|| {
            runtime_preparation(
                format!("tunable parameter `{name}` has an invalid Solve P slot"),
                variable.declaration().span(),
            )
        })?;
        result.push(TunableParameterMeta {
            name,
            default_value,
            unit: variable.unit().map(str::to_string),
            start: variable
                .start()
                .and_then(|id| expression_source(dae_model, view, id)),
            min: variable
                .minimum()
                .and_then(|id| expression_source(dae_model, view, id)),
            max: variable
                .maximum()
                .and_then(|id| expression_source(dae_model, view, id)),
            nominal: variable
                .nominal()
                .and_then(|id| expression_source(dae_model, view, id)),
            min_value: minimum.as_ref().map(|values| {
                values
                    .value(scalar)
                    .expect("checked attribute covers the variable scalar extent")
            }),
            max_value: maximum.as_ref().map(|values| {
                values
                    .value(scalar)
                    .expect("checked attribute covers the variable scalar extent")
            }),
            fixed: variable.fixed_scalar(scalar),
            description: variable.description().map(str::to_string),
        });
    }
    Ok(result)
}

fn evaluated_attribute<'dae>(
    view: dae::DaeView<'dae>,
    variable: dae::VariableView<'dae>,
    expression: Option<dae::ExprId<'dae>>,
) -> Result<Option<solve::SolveInitialValues>, SimulationDiagnosticError> {
    rumoca_phase_solve::fmi::numeric_attribute_values(view, variable, expression).map_err(|error| {
        SimulationDiagnosticError::RuntimePreparation {
            message: error.to_string(),
            span: error.span(),
        }
    })
}

fn parameter_slot(
    solve_model: &solve::SolveModel,
    variable: dae::VariableView<'_>,
    name: &str,
) -> Result<usize, SimulationDiagnosticError> {
    let Some(solve::ScalarSlot::P { index, .. }) = solve_model.problem.layout.binding(name) else {
        return Err(runtime_preparation(
            format!("tunable parameter `{name}` has no Solve P slot"),
            variable.declaration().span(),
        ));
    };
    Ok(index)
}

fn runtime_preparation(message: String, span: Span) -> SimulationDiagnosticError {
    SimulationDiagnosticError::RuntimePreparation {
        message,
        span: Some(span),
    }
}

pub fn compiled_layout_binding_debug(
    dae_model: &dae::Dae,
    name: &str,
) -> Result<Option<String>, rumoca_phase_solve::LowerError> {
    let layout = rumoca_phase_solve::build_var_layout(dae_model)?;
    Ok(layout.binding(name).map(|slot| format!("{slot:?}")))
}

pub fn compiled_layout_related_bindings_debug(
    dae_model: &dae::Dae,
    prefix: &str,
) -> Result<Vec<(String, String)>, rumoca_phase_solve::LowerError> {
    let layout = rumoca_phase_solve::build_var_layout(dae_model)?;
    Ok(layout
        .scalar_bindings()
        .filter(|(binding_name, _)| {
            binding_name.as_str().starts_with(prefix) && binding_name.as_str() != prefix
        })
        .map(|(binding_name, slot)| (binding_name.to_string(), format!("{slot:?}")))
        .collect())
}
