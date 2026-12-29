#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use instant::Instant;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::Instant;

pub type WallClockInstant = Instant;

#[inline]
pub fn wall_clock_now() -> WallClockInstant {
    Instant::now()
}

#[inline]
fn wall_clock_deadline_after(seconds: f64) -> Option<WallClockInstant> {
    let duration = Duration::try_from_secs_f64(seconds).ok()?;
    wall_clock_now().checked_add(duration)
}

#[inline]
fn wall_clock_expired(deadline: WallClockInstant) -> bool {
    wall_clock_now() >= deadline
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeoutBudget {
    deadline: Option<WallClockInstant>,
    seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("timeout after {seconds:.3}s")]
pub struct TimeoutExceeded {
    pub seconds: f64,
}

impl TimeoutBudget {
    pub fn new(max_wall_seconds: Option<f64>) -> Self {
        let requested = max_wall_seconds.filter(|s| s.is_finite() && *s > 0.0);
        let deadline = requested.and_then(wall_clock_deadline_after);
        let seconds = requested;
        Self { deadline, seconds }
    }

    /// Refuses once the deadline has passed, or once the host's stop flag is
    /// set ([`HostStopGuard`]). Both end the run as an exhausted budget.
    #[inline]
    pub fn check(&self) -> Result<(), TimeoutExceeded> {
        if self.deadline.is_some_and(wall_clock_expired) || host_stop_requested() {
            return Err(self.timeout_error());
        }
        Ok(())
    }

    #[inline]
    pub fn timeout_error(&self) -> TimeoutExceeded {
        TimeoutExceeded {
            seconds: self.seconds.unwrap_or(0.0),
        }
    }

    #[inline]
    pub fn deadline(&self) -> Option<WallClockInstant> {
        self.deadline
    }
}

thread_local! {
    static HOST_STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Lets a host end a batch run on this thread before its stop time, by setting
/// `stop` from another thread.
///
/// While the guard lives, every [`TimeoutBudget::check`] on the installing
/// thread also reads the flag, so a run ends where a wall-clock limit would end
/// it, with the same error. The host tells the two apart because it knows
/// whether it set the flag. An observed run keeps what it had recorded instead
/// (`MeSimulationSession::run_to_stop_or_host_stop`). A flag never set changes
/// nothing about the run.
pub struct HostStopGuard {
    prev: Option<Arc<AtomicBool>>,
}

impl HostStopGuard {
    #[must_use]
    pub fn install(stop: Arc<AtomicBool>) -> Self {
        Self {
            prev: HOST_STOP.with(|cell| cell.replace(Some(stop))),
        }
    }
}

impl Drop for HostStopGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        HOST_STOP.with(|cell| cell.replace(prev));
    }
}

/// Whether the flag of the guard installed on this thread, if any, is set.
#[inline]
pub(crate) fn host_stop_requested() -> bool {
    HOST_STOP.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|stop| stop.load(Ordering::Relaxed))
    })
}

#[derive(Debug)]
pub struct SolverTimeoutPanic;

thread_local! {
    static SOLVER_DEADLINE: Cell<Option<WallClockInstant>> = const { Cell::new(None) };
}

pub struct SolverDeadlineGuard {
    prev: Option<WallClockInstant>,
}

impl SolverDeadlineGuard {
    pub fn install(deadline: Option<WallClockInstant>) -> Self {
        let prev = SOLVER_DEADLINE.with(|cell| {
            let prev = cell.get();
            cell.set(deadline);
            prev
        });
        Self { prev }
    }
}

impl Drop for SolverDeadlineGuard {
    fn drop(&mut self) {
        SOLVER_DEADLINE.with(|cell| cell.set(self.prev));
    }
}

#[inline]
pub fn panic_on_expired_solver_deadline() {
    let expired = SOLVER_DEADLINE.with(|cell| cell.get().is_some_and(wall_clock_expired));
    if expired {
        std::panic::panic_any(SolverTimeoutPanic);
    }
}

#[inline]
pub fn is_solver_timeout_panic(payload: &(dyn Any + Send + 'static)) -> bool {
    payload.is::<SolverTimeoutPanic>()
}

pub fn run_timeout_step<E, F>(budget: &TimeoutBudget, step: F) -> Result<(), E>
where
    E: From<TimeoutExceeded>,
    F: FnOnce(),
{
    budget.check().map_err(E::from)?;
    step();
    budget.check().map_err(E::from)
}

pub fn run_timeout_step_result<E, F>(budget: &TimeoutBudget, step: F) -> Result<(), E>
where
    E: From<TimeoutExceeded>,
    F: FnOnce() -> Result<(), E>,
{
    budget.check().map_err(E::from)?;
    step()?;
    budget.check().map_err(E::from)
}

pub fn run_timeout_result<T, E, F>(budget: &TimeoutBudget, step: F) -> Result<T, E>
where
    E: From<TimeoutExceeded>,
    F: FnOnce() -> Result<T, E>,
{
    budget.check().map_err(E::from)?;
    let value = step()?;
    budget.check().map_err(E::from)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_timeout_does_not_panic() {
        let budget = TimeoutBudget::new(Some(f64::MAX));
        assert_eq!(budget.deadline(), None);
        assert_eq!(budget.timeout_error().seconds, f64::MAX);
        assert_eq!(budget.check(), Ok(()));
    }

    /// A budget with no deadline is exhausted by the host's flag, only while the
    /// guard lives, and an inner guard gives way to the outer one.
    #[test]
    fn a_host_stop_exhausts_the_budget_while_its_guard_lives() {
        let budget = TimeoutBudget::new(None);
        let stop = Arc::new(AtomicBool::new(false));
        let guard = HostStopGuard::install(Arc::clone(&stop));
        assert_eq!(budget.check(), Ok(()), "a flag not set changes nothing");
        stop.store(true, Ordering::Relaxed);
        assert!(budget.check().is_err());
        {
            let _inner = HostStopGuard::install(Arc::new(AtomicBool::new(false)));
            assert_eq!(budget.check(), Ok(()));
        }
        assert!(budget.check().is_err());
        drop(guard);
        assert_eq!(budget.check(), Ok(()));
    }
}
