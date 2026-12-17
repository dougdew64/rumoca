//! BDF runs with a step observer lent to the session.
//!
//! Each entry point here is the same run as its unobserved twin in the parent
//! module, with an observer installed after the session exists and before it is
//! driven.

use rumoca_ir_dae as dae;
use rumoca_solver::fmi_me::step_observation::{MeStepObserver, MeStepRecord, MeStepRecorder};

use super::{
    BDF_INTEGRATOR, PreparedSimulation, SimError, SimFailureStage, build_simulation,
    instantiate_prepared_simulation,
};
use crate::me_backend::{batch_options, plugin_for_host};
use crate::solve_lowering::SimulationDiagnosticError;

/// [`simulate_artifact`](super::simulate_artifact) with an observer lent to
/// the session for the run.
pub(crate) fn simulate_artifact_observed(
    artifact: rumoca_solver::fmi_me::MeModelArtifact,
    opts: &rumoca_solver::SimOptions,
    execution_backend: Option<rumoca_solver::fmi_me::MeExecutionBackend>,
    observer: &mut (impl MeStepObserver + 'static),
) -> Result<rumoca_solver::SimResult, SimError> {
    let prepared = instantiate_prepared_simulation(artifact, opts, execution_backend)
        .map_err(|error| error.at_stage(SimFailureStage::BackendBuild))?;
    simulate_prepared_observed(&prepared, observer)
}

/// `simulate_probed` with an observer lent to the session for the run.
///
/// The probed component is **reused, not rebuilt**, exactly as the unobserved
/// path reuses it. Rebuilding here instead would have the observed run
/// instantiate a component the real run does not, which is observation
/// changing what it observes.
#[cfg(all(feature = "solver-diffsol", feature = "solver-rk45"))]
pub(crate) fn simulate_probed_observed(
    prepared: &PreparedSimulation,
    observer: &mut (impl MeStepObserver + 'static),
) -> Result<rumoca_solver::SimResult, SimError> {
    simulate_prepared_observed(prepared, observer)
}

/// `simulate_prepared` with an observer lent to the session for the run.
///
/// The observer is installed **after** the session exists and before it is
/// driven, so nothing about construction changes. The borrow ends when the
/// session is consumed by `finish`, which is what lets the caller read its
/// recorder afterwards.
fn simulate_prepared_observed(
    prepared: &PreparedSimulation,
    observer: &mut (impl MeStepObserver + 'static),
) -> Result<rumoca_solver::SimResult, SimError> {
    let options = batch_options(&prepared.root_location, &prepared.opts)?;
    let mut cursor = rumoca_solver::fmi_me::driver::batch_output_cursor(&options)?;
    let mut retained =
        prepared
            .retained
            .try_borrow_mut()
            .map_err(|_| SimError::RuntimeContract {
                reason: "a prepared FMI component already has an active simulation lease"
                    .to_owned(),
            })?;
    let host = retained.lease(options)?;
    if host.is_terminated() {
        return Ok(host.finish());
    }
    let plugin = plugin_for_host(&host, &prepared.opts, BDF_INTEGRATOR)?;
    let mut session = host.into_session(plugin)?;
    session.observe_steps(Box::new(observer));
    session.run_to_stop(&mut cursor)?;
    Ok(session.finish())
}

/// Simulate, and report every accepted step the integrator took.
///
/// The same run as `simulate_with_diagnostics`, observed. The trajectory is
/// unaffected: the observer is handed facts the session already holds and can
/// return nothing, so this is the same numerical path with a recorder borrowed
/// into it.
///
/// **Why the step records are not simply added to `SimResult`.** They describe
/// the *solve*, not the model, and every caller that wants a trajectory would
/// pay to carry them. Returning a pair keeps the cost where the interest is —
/// the same shape `rumoca_phase_structural::inspect_sort` uses for the same
/// reason.
///
/// Accepted steps only; see [`rumoca_solver::fmi_me::step_observation`] for why
/// rejected candidates are not reported and should not be inferred from this.
pub(crate) fn simulate_with_step_records(
    dae_model: &dae::Dae,
    opts: &rumoca_solver::SimOptions,
) -> Result<(rumoca_solver::SimResult, Vec<MeStepRecord>), SimulationDiagnosticError> {
    // Errors convert exactly as `simulate_with_diagnostics`'s do, so an observed
    // run that fails reports the same error the unobserved one would.
    let prepared = build_simulation(dae_model, opts).map_err(SimulationDiagnosticError::from)?;
    let mut recorder = MeStepRecorder::new();
    let result = simulate_prepared_observed(&prepared, &mut recorder)
        .map_err(SimulationDiagnosticError::from)?;
    Ok((result, recorder.into_records()))
}
