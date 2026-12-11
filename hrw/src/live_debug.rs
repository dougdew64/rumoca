//! **Live debugging, without the window**: which replays can be run live, the handshake
//! that puts a breakpoint in VS Code, and a live run's steps as page data.
//!
//! A live session runs the real phase again, on a thread, under the reader's own debugger.
//! After each step the thread sends the step, waits long enough for the window to draw it,
//! and calls `live_trace::live_trace_breakpoint`, where VS Code stops the whole program.
//! So the window shows the step the reader is standing at, and F5 goes to the next.
//!
//! The order is: [`Breakpoint::arm`], [`Breakpoint::answer`] until it answers, then
//! [`LiveReplay::start`], then [`LiveReplay::news`] until it says it has finished.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::LiveState;
use crate::bridge::{self, BreakpointAck};
use crate::compiled::Compiled;
use crate::incidence_view::IncidenceMatrix;
use crate::playback::Animated;
use crate::worker::{StageKind, ToWorker};

/// How long to wait for VS Code's answer before running without a breakpoint, so that a
/// missing extension cannot leave the reader waiting. It is not evidence that a breakpoint
/// was set.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);

/// The replays that can be run live. `pre()` lowering is not one: Rumoca does it inside
/// DAE construction, where there is no point to stop at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveKind {
    Matching,
    Tarjan,
    Tearing,
    Reduction,
    Connections,
}

impl LiveKind {
    pub const ALL: [Self; 5] = [
        Self::Matching,
        Self::Tarjan,
        Self::Tearing,
        Self::Reduction,
        Self::Connections,
    ];

    /// The stage and sub-tab its replay is on.
    pub fn place(self) -> (StageKind, &'static str) {
        match self {
            Self::Matching => (StageKind::Structural, "MatchingAnim"),
            Self::Tarjan => (StageKind::Structural, "TarjanAnim"),
            Self::Tearing => (StageKind::Structural, "TearingAnim"),
            Self::Reduction => (StageKind::IndexReduction, "Animate"),
            Self::Connections => (StageKind::Flatten, "Connections"),
        }
    }

    pub fn of_view(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.place().1 == slug)
    }

    /// Why this compile cannot run it live, or `None` when it can.
    pub fn refusal(self, compiled: &Compiled) -> Option<&'static str> {
        match self {
            // The worker compiles the file again, and a library model has none of its own.
            Self::Connections if compiled.library_text.is_some() => {
                Some("A library model's connections can only be replayed, not run live")
            }
            Self::Connections => compiled
                .model
                .is_none()
                .then_some("This compile named no model to run again"),
            _ => compiled
                .dae
                .is_none()
                .then_some("This compile made no DAE to run the phase on"),
        }
    }
}

/// What a live run has done since it was last asked.
#[derive(Debug, Default)]
pub struct News {
    /// New steps, as entries of the replay's `frames`.
    pub steps: Vec<Value>,
    /// The run is over, and `steps` holds the last of them.
    pub finished: bool,
}

/// A phase being run live.
pub struct LiveReplay {
    run: Box<dyn Animated>,
    sent: usize,
    /// The replay before its first step: names, colours, and an empty `frames`.
    pub opening: Value,
}

impl LiveReplay {
    /// Start the run. `armed` is whether VS Code said a breakpoint exists: a run that will
    /// be stopped waits longer after each step, so the window has drawn it before the
    /// stop. `send` reaches the compiler thread, which connection expansion runs on.
    /// `None` when there is nothing to run, or no thread to run it on.
    pub fn start(
        kind: LiveKind,
        compiled: &Compiled,
        armed: bool,
        send: impl FnOnce(ToWorker),
    ) -> Option<Self> {
        let delay = crate::live_frame_delay(armed);
        let names = compiled.followable();
        let structural = compiled.stages.structural.value.as_ref();
        let matrix = || structural.and_then(IncidenceMatrix::from_report);
        let dae = || compiled.dae.clone();
        let (run, opening): (Box<dyn Animated>, Value) = match kind {
            LiveKind::Matching => {
                let run =
                    crate::matching_anim::MatchingAnimation::start_live(&matrix()?, dae()?, delay)?;
                let opening = run.to_json(&names);
                (Box::new(run), opening)
            }
            LiveKind::Tarjan => {
                let run = crate::tarjan_anim::TarjanAnimation::start_live(
                    &matrix()?,
                    &compiled.structural.matching,
                    dae()?,
                    delay,
                )?;
                let opening = run.to_json(&names);
                (Box::new(run), opening)
            }
            LiveKind::Tearing => {
                let run =
                    crate::tearing_anim::TearingAnimation::start_live(structural?, dae()?, delay)?;
                let opening = run.to_json();
                (Box::new(run), opening)
            }
            LiveKind::Reduction => {
                let run = crate::reduction_anim::ReductionAnimation::start_live(&dae()?, delay)?;
                let opening = run.to_json();
                (Box::new(run), opening)
            }
            LiveKind::Connections => {
                // The compiler thread makes the steps: what this pass needs is there.
                let (trace, steps) = crate::live_trace::LiveTrace::new();
                let done = Arc::new(AtomicBool::new(false));
                send(ToWorker::LiveDebugConnections {
                    path: compiled.path.clone(),
                    model: compiled.model.clone()?,
                    trace: trace.with_frame_delay(delay),
                    done: Arc::clone(&done),
                });
                let run = crate::connection_anim::ConnectionAnimation::start_live(steps, done);
                let opening = run.to_json();
                (Box::new(run), opening)
            }
        };
        Some(Self {
            run,
            sent: 0,
            opening: crate::report_replay::labelled(opening),
        })
    }

    /// Whatever the run has done since the last call.
    pub fn news(&mut self) -> News {
        // Asked first: a run that had finished before its steps were taken in has no more.
        let finished = self.run.live_state(false) == LiveState::Finished;
        self.run.sync_live();
        let steps: Vec<_> = (self.sent..)
            .map_while(|i| self.run.frame_json(i))
            .collect();
        self.sent += steps.len();
        News { steps, finished }
    }

    /// Every step again. Some sentences count all the steps there are, which is known only
    /// when the run is over.
    pub fn all_steps(&self) -> Vec<Value> {
        (0..self.sent)
            .filter_map(|i| self.run.frame_json(i))
            .collect()
    }
}

/// The breakpoint in VS Code, which the HRW extension sets when asked by a file.
pub struct Breakpoint {
    request: PathBuf,
    /// When it was asked for, while there is no answer yet.
    asked: Option<Instant>,
    armed: bool,
}

impl Default for Breakpoint {
    fn default() -> Self {
        Self::at(bridge::BREAKPOINT_REQUEST_FILE.into())
    }
}

/// VS Code's answer, or that it gave none in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What to tell the reader; `None` when the breakpoint is there, as they expect.
    pub notice: Option<String>,
}

impl Breakpoint {
    /// One whose request is written to `request`, with the answer expected beside it. For
    /// tests: the extension watches the real file.
    pub(crate) fn at(request: PathBuf) -> Self {
        Self {
            request,
            asked: None,
            armed: false,
        }
    }

    /// Whether VS Code said a breakpoint exists.
    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// Whether an answer is awaited.
    pub fn is_asked(&self) -> bool {
        self.asked.is_some()
    }

    /// Ask for it.
    pub fn arm(&mut self, model: Option<&str>) -> std::io::Result<()> {
        bridge::arm_live_trace_breakpoint_to(&self.request, model)?;
        self.asked = Some(Instant::now());
        Ok(())
    }

    /// The answer, once there is one or the time is up. `None`: keep waiting.
    pub fn answer(&mut self) -> Option<Answer> {
        let asked = self.asked?;
        let ack = bridge::check_breakpoint_ack_at(&self.request.with_file_name(ACK));
        if !ack.replied() && asked.elapsed() < ANSWER_TIMEOUT {
            return None;
        }
        self.asked = None;
        // Only `Armed` means there is one. A timeout is not an answer, and an answer may
        // say that nothing was set.
        self.armed = ack.is_armed();
        Some(Answer {
            notice: no_breakpoint(&ack),
        })
    }

    /// Take it away, if one is there or may be about to be: another model is being opened,
    /// the run could not start, or HRW is closing. **Not when a run ends**: a debugger may
    /// not set the same breakpoint twice in a session, so the next run would not stop.
    pub fn release(&mut self) {
        if self.armed || self.asked.is_some() {
            self.remove();
        }
    }

    /// Take it away, whatever was answered.
    pub fn remove(&mut self) {
        (self.armed, self.asked) = (false, None);
        let _ = bridge::remove_live_trace_breakpoint_to(&self.request);
    }
}

const ACK: &str = "breakpoint-ack.json";

/// What to say when a live run will not stop, for each reason. `None` when it will. Silence
/// would look the same as a phase with nothing to stop at.
pub fn no_breakpoint(ack: &BreakpointAck) -> Option<String> {
    Some(match ack {
        BreakpointAck::Armed => return None,
        BreakpointAck::Pending => "no reply from the HRW Debugger Bridge \u{2014} running without \
             a breakpoint. Is the extension built and installed? See \
             hrw/vscode-extension/README.md"
            .to_owned(),
        BreakpointAck::NotArmed(why) => {
            format!("the breakpoint was NOT armed, so this run will not stop: {why}")
        }
        BreakpointAck::Unreportable => "the HRW Debugger Bridge replied in an old format and \
             cannot say whether it armed anything \u{2014} running without a breakpoint. \
             Rebuild it: cd hrw/vscode-extension && npm run build, then reload the VS Code \
             window."
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A breakpoint whose files are in an empty folder of this test's own.
    fn breakpoint(test: &str) -> (Breakpoint, PathBuf) {
        let folder = std::env::temp_dir().join(format!("hrw-live-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        (Breakpoint::at(folder.join("request.json")), folder)
    }

    fn removal_asked(folder: &std::path::Path) -> bool {
        let text = std::fs::read_to_string(folder.join("request.json")).unwrap_or_default();
        text.contains("\"remove\"")
    }

    /// Only VS Code saying so makes it armed, and every other answer says why not.
    #[test]
    fn only_an_armed_answer_is_armed() {
        for (reply, armed, says) in [
            (r#"{"breakpointPresent": true}"#, true, None),
            (
                r#"{"breakpointPresent": false, "reason": "breakpoints are off"}"#,
                false,
                Some("breakpoints are off"),
            ),
            (r#"{"acked": true}"#, false, Some("npm run build")),
        ] {
            let (mut breakpoint, folder) = breakpoint("answers");
            breakpoint.arm(Some("M")).expect("a request");
            assert_eq!(breakpoint.answer(), None, "nothing has replied");
            std::fs::write(folder.join(ACK), reply).expect("a reply");
            let notice = breakpoint.answer().expect("an answer").notice;
            assert_eq!(breakpoint.is_armed(), armed, "{reply}");
            match says {
                Some(says) => assert!(notice.is_some_and(|n| n.contains(says)), "{reply}"),
                None => assert_eq!(notice, None),
            }
            assert!(!breakpoint.is_asked());
        }
    }

    /// No reply ends the wait, claims nothing, and is said.
    #[test]
    fn silence_is_not_an_answer() {
        let (mut breakpoint, _) = breakpoint("silence");
        breakpoint.arm(None).expect("a request");
        breakpoint.asked = Instant::now().checked_sub(ANSWER_TIMEOUT);
        let notice = breakpoint.answer().expect("the time is up").notice;
        assert!(notice.is_some_and(|n| n.contains("no reply")));
        assert!(!breakpoint.is_armed());
    }

    /// Released when there is one, or one was just asked for; otherwise nothing is written.
    #[test]
    fn release_removes_only_what_may_be_there() {
        let (mut breakpoint, folder) = breakpoint("release");
        breakpoint.release();
        assert!(!removal_asked(&folder), "nothing to remove");
        breakpoint.arm(None).expect("a request");
        breakpoint.release();
        assert!(removal_asked(&folder), "it may be about to be set");
        breakpoint.arm(None).expect("a request");
        std::fs::write(folder.join(ACK), r#"{"breakpointPresent": true}"#).expect("a reply");
        breakpoint.answer().expect("an answer");
        breakpoint.release();
        assert!(removal_asked(&folder) && !breakpoint.is_armed());
    }

    /// Each kind is on the sub-tab its replay is on, by the name the page data uses.
    #[test]
    fn every_kind_names_its_replay() {
        use crate::stage_view::{
            FlattenView, StructuralView, flatten_view_name, structural_view_name,
        };
        for (kind, slug) in [
            (
                LiveKind::Matching,
                structural_view_name(StructuralView::MatchingAnim),
            ),
            (
                LiveKind::Tarjan,
                structural_view_name(StructuralView::TarjanAnim),
            ),
            (
                LiveKind::Tearing,
                structural_view_name(StructuralView::TearingAnim),
            ),
            (
                LiveKind::Reduction,
                structural_view_name(StructuralView::Animate),
            ),
            (
                LiveKind::Connections,
                flatten_view_name(FlattenView::Connections),
            ),
        ] {
            assert_eq!(kind.place().1, slug);
            assert_eq!(LiveKind::of_view(slug), Some(kind));
        }
        assert_eq!(LiveKind::of_view("PreLowering"), None);
    }
}
