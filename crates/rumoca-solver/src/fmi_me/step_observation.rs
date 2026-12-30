//! Observation-only reporting of accepted numerical steps.
//!
//! A simulation's `SimResult` carries the trajectory it was asked for: samples
//! at the output grid. It says nothing about *how* the integrator got there —
//! what step size it chose, and what order its continuous extension reached.
//! Those are properties of the solve rather than of the model, and they are
//! what a reader needs to tell a stiff interval from a smooth one, or to see a
//! BDF method raise its order as the solution settles.
//!
//! # The shape, and why it is this one
//!
//! Modelled on [`crate::fmi_me::session::MeSimulationSession`]'s own
//! discipline: nothing here can change what the solver does.
//!
//! - The event is **borrowed** and names only values the session already holds
//!   at the moment it holds them, so emitting one allocates nothing and copies
//!   nothing.
//! - [`MeStepObserver::observe`] returns `()`. **It cannot fail**, which is
//!   load-bearing rather than convenient: the session's accepted-step path has
//!   no rollback proof past the plugin's `advance`, so a hook that could return
//!   an error would be a new way to lose a live session. The only thing an
//!   observer can do is be slow.
//! - `()` implements the trait with an empty body, so a session that installs
//!   no observer pays one `Option` branch per accepted step and nothing else.
//! - The owned [`MeStepRecord`] is a separate type, because a caller wants the
//!   steps *after* the run while the event borrows state that only exists
//!   during it.
//!
//! # What it deliberately does not report
//!
//! Only **accepted** steps. A BDF implementation may try and reject several
//! candidate sizes before one succeeds, and those attempts are the library's
//! internal business — `MeIntegratorBackend::advance` returns once per accepted
//! step and the session never sees the rest. Reporting "steps" that silently
//! meant accepted ones would be the more useful-sounding and less true choice,
//! so the name says which.

/// One fact about the solve, borrowed from the session that holds it.
///
/// Non-exhaustive: a later release may report more about a step, and a consumer
/// matching on this should not break when it does.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum MeStepEvent {
    /// The integrator accepted a step, and the host proved its coordinates.
    ///
    /// Emitted once the step exists as a proved proposal, not when the plugin
    /// returns a candidate: a candidate that fails its obligations never
    /// happened as far as the trajectory is concerned, and reporting one would
    /// put a step on a plot that the solver did not take. A model with no
    /// continuous states has nothing to integrate, so none is emitted for it.
    ///
    /// Both endpoints are reported rather than a step size, because the
    /// endpoints are what the session holds. A `size` field would be a second
    /// representation of the same fact and could disagree with it;
    /// [`MeStepRecord::step_size`] derives it instead.
    Accepted {
        /// The time the step started from — the host-issued current coordinate.
        start_time: f64,
        /// The time the step reached.
        accepted_time: f64,
        /// The order of the plugin's local continuous extension, always ≥ 1.
        order: u32,
    },
}

/// What the session concluded one published trace row is.
///
/// A read-only copy of the session's own row roles (SPEC_0044 §6, SPEC_0050),
/// published so a consumer can tell an event's two sides apart without
/// guessing from the values. At an event the trace carries an
/// [`EventLeft`](Self::EventLeft) row, the left limit, followed by a
/// [`Settled`](Self::Settled) row a few ulps later, the value after the discrete
/// iteration converged; a plot that joins the two with a line draws a slope the
/// trajectory never had.
///
/// **Reading a role cannot mint one.** The session's recorder decides roles from
/// its own private type, and nothing converts this type back into it, so a
/// client holding these values cannot hand the recorder evidence the master
/// algorithm never concluded.
///
/// Non-exhaustive: SPEC_0050 may define more roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeTraceRole {
    /// Produced by the initial event iteration at `startTime`.
    Initialization,
    /// A soft output-grid sample of the continuous trajectory.
    Nominal,
    /// The left limit of an event instant, observed before Event Mode.
    EventLeft,
    /// The settled value at an event instant, observed after the discrete
    /// iteration converged.
    Settled,
}

/// One event the session entered Event Mode for, as it decided it: while
/// integrating, or when a host's input write needed an input event (cause
/// `InputEvent`, with no crossings). A write the session admits in
/// Continuous-Time Mode enters no Event Mode and reports nothing.
///
/// Reported when the session is about to enter Event Mode, so a consumer can say
/// *why* a trajectory jumps where it does: the cause, and for a located crossing
/// which event indicators crossed, named by what each reads. Owned, because a
/// consumer wants the events after the run.
///
/// Non-exhaustive: a later release may report more about an event.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MeEventRecord {
    /// The instant the event is applied at.
    pub time: f64,
    /// Why the session entered Event Mode.
    pub cause: crate::fmi_me::MeEventCause,
    /// For a located crossing, the root indices whose indicators changed sign,
    /// as the indicator plan reads them (`IndicatorReading::RootValue`): a
    /// position in the runtime root-condition vector (the Solve IR's
    /// `events.root_conditions` outputs), or, past its end, a delay
    /// discontinuity the plan appends after the model's roots. Empty when no
    /// crossing was located: a time event, a basis change, or an event the
    /// component asked for at the end of a step; and empty for a `StateEvent`
    /// whose plan could not be read.
    pub crossed_roots: Vec<usize>,
    /// For a located crossing, the dynamic-time deadlines whose indicators
    /// changed sign, by their position in the deadline rows.
    pub crossed_deadlines: Vec<usize>,
}

/// Something that watches a simulation's accepted steps.
///
/// `()` is the production implementation and its `observe` body is empty.
pub trait MeStepObserver {
    /// Receive one fact. Must not panic, and cannot fail.
    fn observe(&mut self, event: MeStepEvent);

    /// Receive the step just reported to [`Self::observe`] again, with the
    /// continuous states at its accepted endpoint, in the solver's own order
    /// ([`MeSimulationSession::state_names`](crate::fmi_me::session::MeSimulationSession::state_names)).
    ///
    /// These are the integrator's values, lent before the host scans the step
    /// for events: a located event may still end the step earlier, and a live
    /// session may yield before the endpoint and truncate the step there. The
    /// default ignores them, so an observer written before this method existed
    /// is unchanged.
    fn observe_accepted_states(&mut self, step: &MeStepRecord, states: &[f64]) {
        let _ = (step, states);
    }

    /// Receive one event, as the session is about to enter Event Mode for it.
    /// The default ignores it, so an observer written before this method existed
    /// is unchanged.
    fn observe_event(&mut self, event: &MeEventRecord) {
        let _ = event;
    }

    /// Receive the role of every row of the published trace, once, when the
    /// session finishes, in row order.
    ///
    /// At the end rather than per row because a row's role is not final until
    /// then: a [`MeTraceRole::Settled`] row may replace the row before it at the
    /// same coordinate. The default ignores them, so an observer written before
    /// this method existed is unchanged.
    fn observe_trace_roles(&mut self, roles: &[MeTraceRole]) {
        let _ = roles;
    }

    /// Look at the trace recorded so far, lent before each step the session
    /// takes. The default ignores it. Lending copies nothing; an observer that
    /// copies the rows chooses how often.
    fn observe_trace(&mut self, trace: &MeTraceSoFar<'_>) {
        let _ = trace;
    }

    /// The host stopped the run
    /// ([`HostStopGuard`](crate::runtime::timeout::HostStopGuard)) with the
    /// session standing at `time`, before the experiment's stop time. The result
    /// that follows is the run up to there. The default ignores it.
    fn observe_host_stop(&mut self, time: f64) {
        let _ = time;
    }
}

impl MeStepObserver for () {
    fn observe(&mut self, _event: MeStepEvent) {}
}

/// A mutable borrow observes by forwarding.
///
/// This is what lets a caller keep its recorder on the stack and lend it for
/// the run: `session.observe_steps(Box::new(&mut recorder))` installs a borrow
/// rather than moving the recorder in, so the records are readable afterwards
/// without the session having to hand anything back.
///
/// The alternative was interior mutability — an `Rc<RefCell<…>>` shared between
/// caller and session — which would have cost a runtime borrow check per step
/// and made the observer `!Send` for no reason.
impl<T: MeStepObserver + ?Sized> MeStepObserver for &mut T {
    fn observe(&mut self, event: MeStepEvent) {
        (**self).observe(event);
    }

    fn observe_accepted_states(&mut self, step: &MeStepRecord, states: &[f64]) {
        (**self).observe_accepted_states(step, states);
    }

    fn observe_trace_roles(&mut self, roles: &[MeTraceRole]) {
        (**self).observe_trace_roles(roles);
    }

    fn observe_event(&mut self, event: &MeEventRecord) {
        (**self).observe_event(event);
    }

    fn observe_trace(&mut self, trace: &MeTraceSoFar<'_>) {
        (**self).observe_trace(trace);
    }

    fn observe_host_stop(&mut self, time: f64) {
        (**self).observe_host_stop(time);
    }
}

/// Two observers of one session, each told everything, the first one first.
impl<A: MeStepObserver, B: MeStepObserver> MeStepObserver for (A, B) {
    fn observe(&mut self, event: MeStepEvent) {
        self.0.observe(event);
        self.1.observe(event);
    }

    fn observe_accepted_states(&mut self, step: &MeStepRecord, states: &[f64]) {
        self.0.observe_accepted_states(step, states);
        self.1.observe_accepted_states(step, states);
    }

    fn observe_trace_roles(&mut self, roles: &[MeTraceRole]) {
        self.0.observe_trace_roles(roles);
        self.1.observe_trace_roles(roles);
    }

    fn observe_event(&mut self, event: &MeEventRecord) {
        self.0.observe_event(event);
        self.1.observe_event(event);
    }

    fn observe_trace(&mut self, trace: &MeTraceSoFar<'_>) {
        self.0.observe_trace(trace);
        self.1.observe_trace(trace);
    }

    fn observe_host_stop(&mut self, time: f64) {
        self.0.observe_host_stop(time);
        self.1.observe_host_stop(time);
    }
}

/// The trace a running session has recorded so far, borrowed from it.
///
/// Lent to [`MeStepObserver::observe_trace`], so a host can show a run while it
/// goes. Reading it costs nothing until [`Self::to_result`] copies it, and
/// nothing here can change it.
///
/// **The last row may still change.** An event's settled row replaces a row
/// already recorded at the same coordinate, so a consumer that keeps rows
/// between calls must take the last one again.
#[derive(Clone, Copy)]
pub struct MeTraceSoFar<'a> {
    trace: &'a super::trace::MeTraceRecorder,
}

impl<'a> MeTraceSoFar<'a> {
    pub(super) fn new(trace: &'a super::trace::MeTraceRecorder) -> Self {
        Self { trace }
    }

    /// The coordinate of each row.
    #[must_use]
    pub fn times(&self) -> &'a [f64] {
        self.trace.times()
    }

    /// The role of each row, aligned with [`Self::times`].
    pub fn roles(&self) -> impl Iterator<Item = MeTraceRole> + 'a {
        self.trace.published_roles()
    }

    /// A copy of the rows as a `SimResult`, with no termination and no
    /// diagnostics: the run has not ended.
    #[must_use]
    pub fn to_result(&self) -> crate::solver::SimResult {
        self.trace.copied_result()
    }
}

/// One accepted step, owned, so it outlives the session that reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeStepRecord {
    /// The time the step started from.
    pub start_time: f64,
    /// The time the step reached.
    pub accepted_time: f64,
    /// The order of the local continuous extension over this step.
    pub order: u32,
}

impl MeStepRecord {
    /// The step size the integrator chose.
    ///
    /// Derived rather than stored, so it cannot disagree with the endpoints it
    /// is computed from.
    #[must_use]
    pub fn step_size(&self) -> f64 {
        self.accepted_time - self.start_time
    }
}

/// Collects every accepted step into a `Vec`.
///
/// The obvious observer, provided here so that each consumer does not write it
/// again. A consumer wanting to stream instead implements the trait directly.
///
/// It also keeps the trace's row roles when the session reports them.
#[derive(Debug, Default)]
pub struct MeStepRecorder {
    records: Vec<MeStepRecord>,
    trace_roles: Option<Vec<MeTraceRole>>,
    events: Vec<MeEventRecord>,
    host_stop: Option<f64>,
}

impl MeStepRecorder {
    /// A recorder holding no steps yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The steps recorded so far, in the order the solver took them.
    #[must_use]
    pub fn records(&self) -> &[MeStepRecord] {
        &self.records
    }

    /// Take the steps, leaving the recorder empty.
    #[must_use]
    pub fn into_records(self) -> Vec<MeStepRecord> {
        self.records
    }

    /// The role of each published trace row, aligned with `SimResult::times`.
    ///
    /// `None` until a session finishes with this recorder installed. A run that
    /// ended before a session existed (a model terminating during
    /// initialization) reports none, and `None` says so rather than an empty
    /// list claiming a trace with no rows.
    #[must_use]
    pub fn trace_roles(&self) -> Option<&[MeTraceRole]> {
        self.trace_roles.as_deref()
    }

    /// Take the steps and the trace roles together.
    #[must_use]
    pub fn into_parts(self) -> (Vec<MeStepRecord>, Option<Vec<MeTraceRole>>) {
        (self.records, self.trace_roles)
    }

    /// The events the session entered Event Mode for, in order, input events
    /// included.
    #[must_use]
    pub fn events(&self) -> &[MeEventRecord] {
        &self.events
    }

    /// Where the session stood when the host stopped the run, or `None` when
    /// the host did not stop it.
    #[must_use]
    pub fn host_stop(&self) -> Option<f64> {
        self.host_stop
    }

    /// Take the events, leaving the recorder with none.
    #[must_use]
    pub fn take_events(&mut self) -> Vec<MeEventRecord> {
        std::mem::take(&mut self.events)
    }
}

impl MeStepObserver for MeStepRecorder {
    fn observe(&mut self, event: MeStepEvent) {
        match event {
            MeStepEvent::Accepted {
                start_time,
                accepted_time,
                order,
            } => self.records.push(MeStepRecord {
                start_time,
                accepted_time,
                order,
            }),
        }
    }

    fn observe_trace_roles(&mut self, roles: &[MeTraceRole]) {
        self.trace_roles = Some(roles.to_vec());
    }

    fn observe_event(&mut self, event: &MeEventRecord) {
        self.events.push(event.clone());
    }

    fn observe_host_stop(&mut self, time: f64) {
        self.host_stop = Some(time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The unit observer records nothing and the recorder records everything.**
    ///
    /// Both halves matter: `()` compiling to an empty body is what makes the
    /// seam free in production, and a recorder that dropped an event would make
    /// every plot built on it quietly short.
    #[test]
    fn the_recorder_keeps_each_step_and_the_unit_observer_keeps_none() {
        let events = [
            MeStepEvent::Accepted {
                start_time: 0.0,
                accepted_time: 0.125,
                order: 1,
            },
            MeStepEvent::Accepted {
                start_time: 0.125,
                accepted_time: 0.5,
                order: 3,
            },
        ];

        let mut unit = ();
        let mut recorder = MeStepRecorder::new();
        for event in events {
            unit.observe(event);
            recorder.observe(event);
        }

        assert_eq!(recorder.records().len(), 2, "both steps are kept");
        assert_eq!(recorder.records()[1].order, 3, "and in the order taken");
        let sizes: Vec<f64> = recorder
            .records()
            .iter()
            .map(MeStepRecord::step_size)
            .collect();
        assert_eq!(
            sizes,
            vec![0.125, 0.375],
            "step size is the interval the solver covered, derived from its endpoints",
        );
        assert!(
            recorder.into_records().len() == 2,
            "taking the records yields the same two",
        );
    }

    /// A step size is the difference of the endpoints, including when the
    /// solver takes a very small one.
    ///
    /// The small case matters most: a reader shown a 1e-4 step as `0.000`
    /// cannot check a claim about it, so a step size that reaches a reader as
    /// zero is the failure this type sits upstream of.
    #[test]
    fn a_tiny_step_keeps_its_magnitude() {
        let record = MeStepRecord {
            start_time: 1.0,
            accepted_time: 1.000_1,
            order: 2,
        };
        assert!(
            (record.step_size() - 1e-4).abs() < 1e-12,
            "a 1e-4 step must survive as 1e-4, not round to nothing: {}",
            record.step_size(),
        );
    }

    /// The recorder keeps the trace roles it is given, a borrow forwards them,
    /// and a recorder that was never given any says `None`, not an empty list.
    #[test]
    fn the_recorder_keeps_the_trace_roles_through_a_borrow() {
        let mut recorder = MeStepRecorder::new();
        assert_eq!(recorder.trace_roles(), None, "no session has finished yet");

        let roles = [
            MeTraceRole::Initialization,
            MeTraceRole::EventLeft,
            MeTraceRole::Settled,
        ];
        let mut borrow = &mut recorder;
        MeStepObserver::observe_trace_roles(&mut borrow, &roles);

        assert_eq!(recorder.trace_roles(), Some(&roles[..]));
        let (steps, kept) = recorder.into_parts();
        assert!(steps.is_empty());
        assert_eq!(kept.as_deref(), Some(&roles[..]));
    }

    /// A pair tells both observers everything, through a borrow too.
    #[test]
    fn a_pair_tells_both_observers() {
        let (mut first, mut second) = (MeStepRecorder::new(), MeStepRecorder::new());
        let mut pair = (&mut first, &mut second);
        let mut borrow = &mut pair;
        MeStepObserver::observe(
            &mut borrow,
            MeStepEvent::Accepted {
                start_time: 0.0,
                accepted_time: 0.5,
                order: 1,
            },
        );
        MeStepObserver::observe_trace_roles(&mut borrow, &[MeTraceRole::Nominal]);
        MeStepObserver::observe_host_stop(&mut borrow, 0.5);
        for recorder in [&first, &second] {
            assert_eq!(recorder.records().len(), 1);
            assert_eq!(recorder.trace_roles(), Some(&[MeTraceRole::Nominal][..]));
            assert_eq!(recorder.host_stop(), Some(0.5));
        }
    }

    /// The recorder keeps each event it is given, in order, through a borrow; the
    /// unit observer's default ignores them.
    #[test]
    fn the_recorder_keeps_the_events_through_a_borrow() {
        let event = |time, roots: Vec<usize>| MeEventRecord {
            time,
            cause: crate::fmi_me::MeEventCause::StateEvent,
            crossed_roots: roots,
            crossed_deadlines: Vec::new(),
        };
        let mut recorder = MeStepRecorder::new();
        let mut borrow = &mut recorder;
        MeStepObserver::observe_event(&mut borrow, &event(0.45, vec![0]));
        MeStepObserver::observe_event(&mut borrow, &event(0.45, vec![0]));
        MeStepObserver::observe_event(&mut (), &event(1.0, vec![1]));
        assert_eq!(recorder.events().len(), 2);
        assert_eq!(recorder.events()[0].crossed_roots, [0]);
        assert_eq!(recorder.take_events().len(), 2);
        assert!(recorder.events().is_empty(), "taken");
    }
}
