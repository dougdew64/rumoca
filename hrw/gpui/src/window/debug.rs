//! **Live debugging**: Debug on a ▶ view sets a breakpoint in VS Code, runs that phase
//! again, and draws each step as the reader steps the debugger. `hrw::live_debug` does the
//! work; this file decides when, and gives the steps to the view.
//!
//! **The waiting is a task** (`cx.spawn`, explained in `HrwWindow::new`). Each `.await`
//! on a timer gives the thread back to drawing, so the loops below never hold it. While VS
//! Code has the program stopped, this thread is stopped too; it goes on where it was.

use std::time::Duration;

use super::*;
use crate::views::LiveNews;
use gpui::Task;
use hrw::live_debug::{Breakpoint, LiveKind, LiveReplay};

/// How often to look for VS Code's answer.
const ANSWER_EVERY: Duration = Duration::from_millis(25);
/// How often to look for a new step. The run waits 150 ms after each before it stops, and
/// the step must be on screen by then.
const STEP_EVERY: Duration = Duration::from_millis(8);

pub(super) struct Live {
    breakpoint: Breakpoint,
    /// What is being run, from the click to its last step.
    kind: Option<LiveKind>,
    /// The waiting. Dropping it, or putting another in its place, ends it.
    task: Option<Task<()>>,
    /// Where the time a debugged co-simulation starts to stop at is typed.
    pub(super) from: Entity<TextField>,
}

/// The model time typed, when it is one: 0 or later.
fn model_time(text: &str) -> Option<f64> {
    let time: f64 = text.trim().parse().ok()?;
    (time.is_finite() && time >= 0.0).then_some(time)
}

impl Live {
    pub(super) fn new(cx: &mut Context<HrwWindow>) -> Self {
        let from = cx.new(|cx| {
            let mut field = TextField::new("cosim-debug-from", "seconds", cx);
            field.set_text("0".to_owned(), cx);
            field
        });
        // Typing changes whether *Debug* can be pressed.
        cx.subscribe(&from, |_, _, _: &FieldEvent, cx| cx.notify())
            .detach();
        Self {
            breakpoint: Breakpoint::default(),
            kind: None,
            task: None,
            from,
        }
    }

    /// The time after which a debugged co-simulation stops at each solver step.
    pub(super) fn debug_from(&self, cx: &gpui::App) -> Option<f64> {
        model_time(self.from.read(cx).text())
    }

    /// Whether VS Code has been asked and has not answered.
    pub(super) fn is_waiting(&self) -> bool {
        self.breakpoint.is_asked()
    }
}

impl HrwWindow {
    /// Have VS Code set the breakpoint once and take it away again. The first time, the
    /// debugger has to read all of HRW's line numbers, which takes seconds; after this the
    /// reader's own Debug finds them ready.
    pub(super) fn warm_debugger(&mut self, cx: &mut Context<Self>) {
        if self.live.breakpoint.arm(None).is_err() {
            return; // nowhere to write it, so Debug cannot work either, and will say so
        }
        self.live.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ANSWER_EVERY).await;
                let answered = this.update(cx, |this, _| {
                    let answered = this.live.breakpoint.answer().is_some();
                    if answered {
                        this.live.breakpoint.remove();
                    }
                    answered
                });
                if answered.unwrap_or(true) {
                    return;
                }
            }
        }));
        cx.on_app_quit(|this, _| {
            this.live.breakpoint.release();
            async {}
        })
        .detach();
    }

    /// Run a phase live: ask for the breakpoint, and start when VS Code has answered.
    pub fn debug(&mut self, kind: LiveKind, cx: &mut Context<Self>) {
        cx.notify();
        if let Some(going) = self.live.kind {
            let (stage, _) = going.place();
            self.notice = Some(format!(
                "A live run is going on the {} tab. Step it to its end first.",
                stage.name()
            ));
            return;
        }
        let Some(compiled) = self.session.compiled.clone() else {
            return;
        };
        if let Some(why) = kind.refusal(&compiled) {
            self.notice = Some(why.to_owned());
            return;
        }
        if let Err(problem) = self.live.breakpoint.arm(compiled.model.as_deref()) {
            self.notice = Some(format!(
                "The breakpoint could not be asked for, so nothing was run: {problem}"
            ));
            return;
        }
        hrw::diagnostics::record_action("live-debug", format!("{kind:?}"));
        self.notice = None;
        self.live.kind = Some(kind);
        self.tell(kind, LiveNews::Arming, cx);
        self.live.task = Some(cx.spawn(async move |this, cx| {
            let run = loop {
                cx.background_executor().timer(ANSWER_EVERY).await;
                let answered = this.update(cx, |this, cx| {
                    let answer = this.live.breakpoint.answer()?;
                    this.notice = answer.notice;
                    Some(this.start_live(kind, cx))
                });
                match answered {
                    Ok(None) => {}
                    Ok(Some(Some(run))) => break run,
                    Ok(Some(None)) | Err(_) => return,
                }
            };
            step(this, kind, run, cx).await;
        }));
    }

    /// Whether *Debug* can start the scenario's co-simulation.
    pub(super) fn can_debug_cosimulation(&self, cx: &gpui::App) -> bool {
        self.session.can_cosimulate()
            && self.live.kind.is_none()
            && !self.live.is_waiting()
            && self.live.debug_from(cx).is_some()
    }

    /// **Start the scenario's co-simulation, stopping at each solver step** past the time
    /// typed (`hrw::cosim::Stepping`): ask for the breakpoint, and start when VS Code has
    /// answered. The run is Rumoca's one run, not a second one, and its passes and steps
    /// arrive as any co-simulation's do.
    pub fn debug_cosimulation(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if !self.can_debug_cosimulation(cx) {
            return;
        }
        let Some(from) = self.live.debug_from(cx) else {
            return;
        };
        let model = self.session.compiled.as_ref().and_then(|c| c.model.clone());
        if let Err(problem) = self.live.breakpoint.arm(model.as_deref()) {
            self.notice = Some(format!(
                "The breakpoint could not be asked for, so nothing was run: {problem}"
            ));
            return;
        }
        hrw::diagnostics::record_action("live-debug", format!("co-simulation from t = {from}"));
        self.notice = None;
        self.live.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ANSWER_EVERY).await;
                let started = this.update(cx, |this, cx| {
                    let Some(answer) = this.live.breakpoint.answer() else {
                        return false;
                    };
                    let armed = this.live.breakpoint.is_armed();
                    let steps = hrw::cosim::DebugSteps { from, armed };
                    this.start_cosimulation(Some(steps), cx);
                    if let Some(notice) = answer.notice {
                        this.notice = Some(both(notice, this.notice.take()));
                    }
                    cx.notify();
                    true
                });
                if started.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    fn start_live(&mut self, kind: LiveKind, cx: &mut Context<Self>) -> Option<LiveReplay> {
        let run = self.session.run_live(kind, self.live.breakpoint.is_armed());
        match &run {
            Some(run) => self.tell(kind, LiveNews::Started(run.opening.clone()), cx),
            None => {
                self.live.breakpoint.release();
                self.live.kind = None;
                self.notice = Some("The live run could not be started.".to_owned());
                self.tell(kind, LiveNews::NotStarted, cx);
            }
        }
        cx.notify();
        run
    }

    /// Give the view its news.
    fn tell(&mut self, kind: LiveKind, news: LiveNews, cx: &mut Context<Self>) {
        let (stage, slug) = kind.place();
        if let Some(view) = self.stage_view(stage, slug, cx) {
            // `view` borrows this window, and `cx` is this window's too: GPUI lends them
            // apart, so both can be used here.
            view.live(news, cx);
        }
    }

    /// End whatever is going on, when another model is opened. The thread of a run that has
    /// started goes to its end by itself, with nobody listening and no breakpoint.
    pub(super) fn end_live(&mut self) {
        if self.live.kind.is_none() && !self.live.breakpoint.is_armed() {
            return; // nothing, or the warming, which is about no model
        }
        self.live.task = None;
        self.live.kind = None;
        self.live.breakpoint.release();
    }

    /// Where the time to debug a co-simulation from is typed, for tests.
    pub fn debug_from_field(&self) -> Entity<TextField> {
        self.live.from.clone()
    }

    /// Whether VS Code said the breakpoint is there, and whether its answer is awaited.
    pub fn breakpoint(&self) -> (bool, bool) {
        let breakpoint = &self.live.breakpoint;
        (breakpoint.is_armed(), breakpoint.is_asked())
    }
}

/// Give the view each step as it comes, until the run is over. `this` is weak: the window
/// may close while this waits.
async fn step(
    this: gpui::WeakEntity<HrwWindow>,
    kind: LiveKind,
    mut run: LiveReplay,
    cx: &mut gpui::AsyncApp,
) {
    loop {
        cx.background_executor().timer(STEP_EVERY).await;
        let news = run.news();
        let finished = news.finished;
        let told = this.update(cx, |this, cx| {
            if finished {
                this.live.kind = None;
                this.tell(kind, LiveNews::Finished(run.all_steps()), cx);
            } else if !news.steps.is_empty() {
                this.tell(kind, LiveNews::Steps(news.steps), cx);
            }
        });
        if finished || told.is_err() {
            return;
        }
    }
}
