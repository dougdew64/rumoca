//! Report accepted steps to an optional observer without changing the solve.

use super::*;
use crate::fmi_me::step_observation::{
    MeEventRecord, MeStepEvent, MeStepObserver, MeStepRecord, MeTraceSoFar,
};
use crate::runtime::timeout::host_stop_requested;

impl<'plugin> MeSimulationSession<'_, 'plugin> {
    /// Watch this session's accepted steps.
    ///
    /// Observation only: the observer is handed facts the session already holds,
    /// cannot return anything, and cannot change what the solver does. A session
    /// with no observer pays one `Option` branch per accepted step.
    ///
    /// **Why this is a setter rather than a constructor parameter.** Every
    /// existing caller of [`MeComponentHost::into_session`] keeps its signature,
    /// so adding observation to this crate changed no call site — which is the
    /// property that makes the seam safe to carry and easy to accept. A caller
    /// that wants records installs
    /// [`MeStepRecorder`](crate::fmi_me::step_observation::MeStepRecorder) and
    /// takes them afterwards.
    ///
    /// Replaces any observer already installed; the previous one is returned so
    /// that a caller nesting observation can put it back.
    pub fn observe_steps(
        &mut self,
        observer: Box<dyn MeStepObserver + 'plugin>,
    ) -> Option<Box<dyn MeStepObserver + 'plugin>> {
        self.step_observer.replace(observer)
    }

    /// [`Self::run_to_stop`], keeping the run when the host stops it.
    ///
    /// A host's stop ([`HostStopGuard`](crate::runtime::timeout::HostStopGuard))
    /// exhausts the budget, which `run_to_stop` reports as a timeout. Here it ends
    /// the run normally, so the caller can [`finish`](Self::finish) with the rows
    /// recorded so far, and the observer is told where it ended
    /// ([`MeStepObserver::observe_host_stop`]). **Without an observer the timeout
    /// is returned**: a partial result nobody was told about would pass for the
    /// whole run. Every other failure is returned as it is.
    pub fn run_to_stop_or_host_stop(
        &mut self,
        cursor: &mut MeOutputCursor,
    ) -> Result<(), MeSessionError> {
        let Err(error) = self.run_to_stop(cursor) else {
            return Ok(());
        };
        let time = self.time();
        match self.step_observer.as_mut() {
            Some(observer) if error.is_timeout() && host_stop_requested() => {
                observer.observe_host_stop(time);
                Ok(())
            }
            _ => Err(error),
        }
    }
}

impl MeSimulationSession<'_, '_> {
    /// Hand one proved accepted step to the observer, if there is one.
    ///
    /// Takes the **proposal**, not the plugin's candidate: a candidate that
    /// fails its §6 obligations never happened as far as the trajectory is
    /// concerned, and reporting one would draw a step the solver did not take.
    ///
    /// Called after `MeStepProposal::bind` and before the step is consumed. The
    /// session's accepted-step path has no rollback proof from `advance`
    /// onward, so this must not be able to fail — and it cannot:
    /// `MeStepObserver::observe` returns `()`.
    ///
    /// Nothing for a model with no continuous states: its time-only plugin moves
    /// the time and integrates nothing, and the order it declares is vacuous.
    pub(super) fn report_accepted_step(&mut self, proposal: &MeStepProposal) {
        if self.host.state_count == 0 {
            return;
        }
        let Some(observer) = self.step_observer.as_mut() else {
            return;
        };
        let step = MeStepRecord {
            start_time: proposal.previous().time(),
            accepted_time: proposal.accepted().time(),
            order: proposal.order(),
        };
        observer.observe(MeStepEvent::Accepted {
            start_time: step.start_time,
            accepted_time: step.accepted_time,
            order: step.order,
        });
        observer.observe_accepted_states(&step, proposal.accepted().states());
    }

    /// Hand an installed step observer the published rows' roles (see
    /// [`MeStepObserver::observe_trace_roles`]). The roles are copied only when an
    /// observer is installed, and nothing it does can reach the trace, which is
    /// published unchanged.
    pub(super) fn report_trace_roles(&mut self) {
        if let Some(observer) = self.step_observer.as_mut() {
            let roles: Vec<_> = self.host.trace.published_roles().collect();
            observer.observe_trace_roles(&roles);
        }
    }

    /// Lend an installed step observer the trace recorded so far.
    pub(super) fn lend_trace(&mut self) {
        if let Some(observer) = self.step_observer.as_mut() {
            observer.observe_trace(&MeTraceSoFar::new(&self.host.trace));
        }
    }

    /// Tell the installed step observer, if any, which event the session is
    /// about to enter Event Mode for: its cause, and for a located crossing the
    /// root conditions and deadlines whose indicators changed (`changed` holds
    /// indicator positions). Observation only: nothing is built without an
    /// observer, and a plan that cannot be read leaves the crossing lists empty
    /// rather than failing the session (so a `StateEvent` with no crossings
    /// means the crossings could not be read, never that there were none).
    pub(super) fn report_event(&mut self, cause: MeEventCause, event_time: f64, changed: &[usize]) {
        let Some(observer) = self.step_observer.as_mut() else {
            return;
        };
        let (crossed_roots, crossed_deadlines) = match self.host.kernel.borrow() {
            Ok(kernel) => crossed_sources(kernel.indicator_plan(), changed),
            Err(_) => (Vec::new(), Vec::new()),
        };
        observer.observe_event(&MeEventRecord {
            time: event_time,
            cause,
            crossed_roots,
            crossed_deadlines,
        });
    }
}

/// The root conditions and deadlines that event-indicator positions `changed`
/// read, in the order given; a position the plan does not have is skipped.
fn crossed_sources(
    plan: &rumoca_ir_solve::fmi::FmiIndicatorPlan,
    changed: &[usize],
) -> (Vec<usize>, Vec<usize>) {
    use rumoca_ir_solve::fmi::IndicatorReading;
    let (mut roots, mut deadlines) = (Vec::new(), Vec::new());
    let entries = plan.entries();
    for entry in changed.iter().filter_map(|&position| entries.get(position)) {
        match entry.reading() {
            IndicatorReading::RootValue { index } => roots.push(index),
            IndicatorReading::DeadlineDistance { index } => deadlines.push(index),
        }
    }
    (roots, deadlines)
}

#[cfg(test)]
mod tests {
    use super::crossed_sources;
    use rumoca_ir_solve::fmi::{FmiEventIndicatorSource, FmiIndicatorPlan, IndicatorPlanInputs};

    /// An indicator's position is not the root it reads once the plan holds
    /// deadlines and delays: two model roots, one deadline, then one delay
    /// discontinuity, whose root index follows the model's roots.
    #[test]
    fn crossings_are_named_by_what_each_indicator_reads() {
        let sources = [
            FmiEventIndicatorSource::RootCondition { index: 0 },
            FmiEventIndicatorSource::RootCondition { index: 1 },
            FmiEventIndicatorSource::DynamicTimeEvent { index: 0 },
            FmiEventIndicatorSource::DelayDiscontinuity { index: 0 },
        ];
        let domains = [rumoca_ir_solve::RootZeroDomain::default(); 3];
        let targets = [None; 3];
        let plan = FmiIndicatorPlan::derive(
            &sources,
            IndicatorPlanInputs {
                root_value_count: 3,
                model_root_count: 2,
                deadline_count: 1,
                root_zero_domains: &domains,
                root_relation_memory_targets: &targets,
            },
        )
        .expect("a valid plan");
        // Positions 3 (the delay), 1 (the second root) and 2 (the deadline), in
        // that order; a position past the plan is skipped.
        assert_eq!(crossed_sources(&plan, &[3, 1, 2, 9]), (vec![2, 1], vec![0]));
        assert_eq!(crossed_sources(&plan, &[]), (vec![], vec![]));
    }
}
