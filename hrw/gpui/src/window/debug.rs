//! **Live debugging**: Debug on a ▶ view sets a breakpoint in VS Code, runs that phase
//! again, and draws each step as the reader steps the debugger. `hrw::live_debug` does the
//! work; this file decides when, and gives the steps to the view.
//!
//! **The waiting is a task.** `cx.spawn` runs an `async` block on the window's own thread.
//! Each `.await` on a timer gives the thread back to drawing, so the loops below never hold
//! it, and the window's state can be used between the waits with no lock. While VS Code has
//! the program stopped, this thread is stopped too; it goes on where it was.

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

#[derive(Default)]
pub(super) struct Live {
    breakpoint: Breakpoint,
    /// What is being run, from the click to its last step.
    kind: Option<LiveKind>,
    /// The waiting. Dropping it, or putting another in its place, ends it.
    task: Option<Task<()>>,
}

impl Live {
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
