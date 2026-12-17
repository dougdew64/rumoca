//! **Does HRW's window show each step while a debugger holds the program?**
//!
//! Live stepping stops the whole process at `hrw::live_trace::live_trace_breakpoint`, once
//! per step of the algorithm. Between two stops the window has only a few milliseconds to
//! take the step in and draw it, and the desktop must not drop a window that was frozen
//! for a minute. Neither can be tested without a real desktop and a real debugger, so
//! this is an example, run by `scripts/live_proof.sh` on an invisible GNOME desktop.
//!
//! It opens the real window on Matching ▶ of a model, starts *Debug*, and answers for VS
//! Code that the breakpoint is set, which the script has done. It prints `drew N` when N
//! steps have been drawn. The script checks that `drew N` comes before the debugger's
//! stop N + 1.

use std::time::Duration;

use gpui::{App, Context, Entity, QuitMode, Render, Window, WindowOptions, div, prelude::*};
use hrw::LiveState;
use hrw::live_debug::LiveKind;
use hrw_gpui::session::{Asked, Session};
use hrw_gpui::window::{HrwWindow, Tab, bind_keys};

/// HRW's window, and a note of how many steps it has drawn.
struct Watched {
    hrw: Entity<HrwWindow>,
    drawn: usize,
}

impl Render for Watched {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.hrw.read(cx).shown(cx);
        if let Some(shown) = shown.filter(|s| s.live != LiveState::Arming) {
            let n = shown.steps;
            if shown.live == LiveState::Running && n > self.drawn {
                self.drawn = n;
                // Runs when the desktop asks for the frame after this one, so this one
                // has been handed over by then.
                cx.on_next_frame(window, move |_, _, _| eprintln!("drew {n}"));
            }
            if shown.live == LiveState::Finished {
                cx.on_next_frame(window, |_, _, cx| {
                    eprintln!("finished");
                    cx.quit();
                });
            }
        }
        div().size_full().child(self.hrw.clone())
    }
}

fn main() {
    let file = std::env::args().nth(1).expect("a model file");
    let file = std::path::absolute(file).expect("a path");
    let of = file.clone();
    let compiled = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || hrw::worker::compile_specimen(&of, Vec::new()))
        .expect("a thread")
        .join()
        .expect("the compile did not panic")
        .expect("no libraries to load");
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            bind_keys(cx);
            cx.open_window(WindowOptions::default(), |window, cx| {
                let hrw = cx.new(|cx| {
                    let mut hrw = HrwWindow::with_session(Session::without_worker(), window, cx);
                    hrw.open(Asked::File(file), cx);
                    hrw.hear_last(compiled, cx);
                    hrw
                });
                let window = hrw.downgrade();
                cx.spawn(async move |cx| {
                    let wait = |ms| Duration::from_millis(ms);
                    loop {
                        cx.background_executor().timer(wait(20)).await;
                        let ready = window.update(cx, |w, _| w.session.page.is_some());
                        if ready.expect("the window is open") {
                            break;
                        }
                    }
                    let kind = LiveKind::Matching;
                    let (stage, slug) = kind.place();
                    let _ = window.update(cx, |w, cx| w.show(Tab::Stage(stage), Some(slug), cx));
                    cx.background_executor().timer(wait(500)).await;
                    let _ = window.update(cx, |w, cx| w.debug(kind, cx));
                    let folder = std::path::Path::new(hrw::bridge::BRIDGE_DIR);
                    let reply = r#"{"breakpointPresent": true}"#;
                    std::fs::write(folder.join("breakpoint-ack.json"), reply).expect("a reply");
                })
                .detach();
                cx.new(|_| Watched { hrw, drawn: 0 })
            })
            .detach();
        });
}
