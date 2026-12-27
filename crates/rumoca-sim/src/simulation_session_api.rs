use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use indexmap::IndexMap;
use rumoca_solver::fmi_me::step_observation::{
    MeEventRecord, MeStepEvent, MeStepObserver, MeStepRecord, MeStepRecorder,
};
pub(crate) trait SimulationSessionApi {
    type Error: Error + Send + Sync + 'static;

    fn reset(&mut self, t_start: f64) -> Result<(), Self::Error>;
    fn set_inputs(&mut self, inputs: &[(&str, f64)]) -> Result<(), Self::Error>;
    fn ensure_end_time(&mut self, target_time: f64);
    fn advance_to(&mut self, target_time: f64) -> Result<(), Self::Error>;
    fn time(&self) -> f64;
    fn get(&self, name: &str) -> Result<Option<f64>, Self::Error>;

    fn values_for(&self, _names: &[String]) -> Result<Option<IndexMap<String, f64>>, Self::Error> {
        Ok(None)
    }

    fn max_schedule_advance_dt(&self) -> Option<f64> {
        Some(0.002)
    }

    /// Every variable the session exposes by name, for a host observing each pass.
    fn variable_names(&self) -> Vec<String> {
        Vec::new()
    }

    /// Start recording the integrator's accepted steps and events into a log the
    /// loop drains once per pass, for a host observing each pass. `None` when the
    /// session cannot report them.
    fn record_steps(&mut self) -> Option<StepLog> {
        None
    }
}

/// **The accepted steps and events a live session reports**, shared between the
/// observer lent to the session and the loop that reads them once per pass.
///
/// Both hold a clone; the lock is taken once per accepted step and once per pass,
/// on the loop's own thread, so it is never contended.
#[derive(Clone, Default)]
pub(crate) struct StepLog(Arc<Mutex<MeStepRecorder>>);

impl StepLog {
    /// Take what was recorded since the last call: the accepted steps in the order
    /// the integrator took them, and the events it entered Event Mode for.
    pub(crate) fn take(&self) -> (Vec<MeStepRecord>, Vec<MeEventRecord>) {
        let mut recorder = self.lock();
        let events = recorder.take_events();
        let steps = std::mem::take(&mut *recorder).into_records();
        (steps, events)
    }

    /// The recorder, even if a panic elsewhere poisoned the lock: an observer must
    /// not panic (`MeStepObserver::observe`), and the records are plain data.
    fn lock(&self) -> std::sync::MutexGuard<'_, MeStepRecorder> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl MeStepObserver for StepLog {
    fn observe(&mut self, event: MeStepEvent) {
        self.lock().observe(event);
    }

    fn observe_event(&mut self, event: &MeEventRecord) {
        self.lock().observe_event(event);
    }
}
