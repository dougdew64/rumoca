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
    ///
    /// `watcher` is also called at each accepted step, as the session takes it.
    fn record_steps(&mut self, watcher: Option<StepWatcher>) -> Option<StepLog> {
        let _ = watcher;
        None
    }
}

/// **One accepted step, as a host is told of it while the solver takes it.**
#[derive(Debug, Clone, Copy)]
pub struct AcceptedStep<'a> {
    /// Where the step started and ended, and its order: the record the pass will
    /// carry.
    pub step: MeStepRecord,
    /// The name of each continuous state; `None` for one the model left private.
    pub state_names: &'a [Option<String>],
    /// The integrator's value of each state at the step's end, in the order of
    /// `state_names`. A pass may end before that: the session then yields inside
    /// the step, and an input that changes there truncates it.
    pub states: &'a [f64],
}

/// A host's watcher of each accepted step (`LoopHost::step_watcher`). Owned, because
/// the session keeps it. It cannot change the solve; it can only be slow, and the
/// whole run waits for it, so a host may hold the run at a step.
pub type StepWatcher = Box<dyn FnMut(&AcceptedStep<'_>)>;

/// A [`StepWatcher`] as an observer of the session.
pub(crate) struct StepWatch {
    pub(crate) watcher: StepWatcher,
    pub(crate) names: Vec<Option<String>>,
}

impl MeStepObserver for StepWatch {
    fn observe(&mut self, _event: MeStepEvent) {}

    fn observe_accepted_states(&mut self, step: &MeStepRecord, states: &[f64]) {
        (self.watcher)(&AcceptedStep {
            step: *step,
            state_names: &self.names,
            states,
        });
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
