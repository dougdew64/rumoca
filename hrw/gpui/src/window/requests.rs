//! **Claude's requests to be shown something** (`.hrw-bridge/screenshot-request.json`): a
//! list of `hrw://` links, followed as clicks on them would be, so an answer in the chat
//! can bring the reader's own window to the place it speaks of. The reply says what was
//! followed, what is on screen, and any refusal.
//!
//! The reply has no picture. On Linux a program cannot photograph its own window through
//! GPUI; `examples/shot.rs` draws the same views, from the same links, without one.

use std::time::{Duration, Instant, SystemTime};

use super::*;
use hrw::bridge::{ScreenshotRequest, ShotResult};

/// How often the request file is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How long a compile on the way may take before the request is given up.
const GIVE_UP: Duration = Duration::from_secs(120);

const NO_PICTURE: &str = "the links were followed in the live window, which cannot be \
     photographed on this desktop. Draw the same view with `cargo run --example shot -- \
     <Model.mo> <folder> 1280x800 <hrw:// link>` in hrw/gpui";

impl HrwWindow {
    pub(super) fn watch_requests(&mut self, cx: &mut Context<Self>) {
        let mut answered = bridge::last_answered_screenshot();
        let mut seen: Option<SystemTime> = None;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let Some((request, written)) = bridge::read_screenshot_request() else {
                    continue;
                };
                if seen.replace(written) == Some(written) {
                    continue;
                }
                let done = match request {
                    Ok(request) if answered.is_some_and(|last| request.seq <= last) => continue,
                    Ok(request) => {
                        answered = Some(request.seq);
                        show(&this, request, cx).await
                    }
                    Err(why) => this.update(cx, |this, cx| this.reply(None, &[], &why, cx)),
                };
                if done.is_err() {
                    return; // the window has closed
                }
            }
        })
        .detach();
    }

    /// Whether what the last link asked for is still being made.
    fn is_busy(&self) -> bool {
        let compiled = self.session.compiled.is_some();
        // The stage files count: the reply sends Claude to read them.
        self.session.compiling || compiled && self.session.page.is_none() || self.writing_stages()
    }

    fn reply(
        &mut self,
        request: Option<&ScreenshotRequest>,
        followed: &[String],
        error: &str,
        cx: &mut Context<Self>,
    ) {
        let screen = self.screen(cx);
        let compiled = self.session.compiled.as_ref();
        let result = ShotResult {
            seq: request.map(|r| r.seq),
            why: request.and_then(|r| r.why.as_deref()),
            followed,
            image: None,
            region: bridge::ShotRegion::Window,
            showing: Some(&screen.view()),
            specimen: compiled.and_then(|c| c.model.as_deref()),
            stage: self.stage.name(),
            notice: self.notice.as_deref(),
            error: Some(error),
        };
        if let Err(e) = bridge::write_screenshot_result(&result) {
            self.notice = Some(format!("The reply to Claude was not written: {e}"));
            cx.notify();
        }
    }
}

/// Follow a request's links one after another, each when the one before has had its effect.
async fn show(
    this: &gpui::WeakEntity<HrwWindow>,
    request: ScreenshotRequest,
    cx: &mut gpui::AsyncApp,
) -> gpui::Result<()> {
    let started = Instant::now();
    let mut followed: Vec<String> = Vec::new();
    for link in &request.follow {
        let known = this.update(cx, |this, cx| this.follow_link(link, cx))?;
        if !known {
            let why = format!("`{link}` is not a link HRW can follow");
            return this.update(cx, |this, cx| {
                this.reply(Some(&request), &followed, &why, cx)
            });
        }
        followed.push(link.clone());
        loop {
            cx.background_executor().timer(request.settle).await;
            if !this.update(cx, |this, _| this.is_busy())? {
                break;
            }
            if started.elapsed() > GIVE_UP {
                let why = format!("still compiling after {} s", GIVE_UP.as_secs());
                return this.update(cx, |this, cx| {
                    this.reply(Some(&request), &followed, &why, cx);
                });
            }
        }
    }
    this.update(cx, |this, cx| {
        this.reply(Some(&request), &followed, NO_PICTURE, cx);
    })
}
