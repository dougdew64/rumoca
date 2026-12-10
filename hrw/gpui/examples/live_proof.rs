//! **Does a GPUI window show each step while a debugger holds the program?**
//!
//! Live stepping stops the whole process at `hrw::live_trace::live_trace_breakpoint`, once
//! per step of the algorithm. Between two stops the window has only a few milliseconds to
//! take the step in and draw it, and the desktop must not drop a window that was frozen
//! for a minute. Neither can be tested without a real desktop and a real debugger, so
//! this is an example, run by `scripts/live_proof.sh` on an invisible GNOME desktop.
//!
//! It steps Rumoca's real matching of a model, and prints `drew N` when N steps have
//! been drawn. The script checks that `drew N` comes before the debugger's stop N + 1.

use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{App, Context, QuitMode, Render, Window, WindowOptions, div, prelude::*, rgb};
use hrw::worker::FromWorker;
use rumoca_phase_structural::{MatchingRecord, StructuralRecord};

struct Steps {
    taken_in: Vec<MatchingRecord>,
    drawn: usize,
}

impl Render for Steps {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.taken_in.len();
        if n != self.drawn {
            self.drawn = n;
            // Runs when the desktop asks for the frame after this one, so this one has
            // been handed over by then.
            cx.on_next_frame(window, move |_, _, _| eprintln!("drew {n}"));
        }
        div()
            .size_full()
            .bg(rgb(0x1b1b1b))
            .text_color(rgb(0xd8d8d8))
            .text_xl()
            .p_4()
            .child(format!("{n} steps: {:?}", self.taken_in.last()))
    }
}

fn main() {
    let file = std::env::args().nth(1).expect("a model file");
    let compiled = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || hrw::worker::compile_specimen(file.as_ref(), Vec::new()))
        .expect("a thread")
        .join()
        .expect("the compile did not panic");
    let Ok(FromWorker::Compiled { dae: Some(dae), .. }) = compiled else {
        panic!("the model has a DAE");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.open_window(WindowOptions::default(), |_, cx| {
                cx.new(|cx: &mut Context<Steps>| {
                    let delay = Duration::from_millis(60);
                    let matching = |record| match record {
                        StructuralRecord::Matching(step) => Some(step),
                        _ => None,
                    };
                    let (steps, done) =
                        hrw::live_trace::spawn_structural_live(dae, delay, "live-proof", matching)
                            .expect("a thread");
                    cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(8))
                                .await;
                            let finished = done.load(Ordering::Acquire);
                            let new: Vec<_> = steps.try_iter().collect();
                            let _ = this.update(cx, |this, cx| {
                                if !new.is_empty() {
                                    this.taken_in.extend(new);
                                    cx.notify();
                                }
                            });
                            if finished {
                                eprintln!("finished");
                                cx.background_executor()
                                    .timer(Duration::from_millis(500))
                                    .await;
                                cx.update(|cx| cx.quit());
                                return;
                            }
                        }
                    })
                    .detach();
                    Steps {
                        taken_in: Vec::new(),
                        drawn: 0,
                    }
                })
            })
            .detach();
        });
}
