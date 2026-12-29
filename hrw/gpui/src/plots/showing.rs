//! **How much of a run the plots show while it goes** (Doug, 2026-12-29): all of it, or only
//! the last few seconds of its time, sliding along with it as an oscilloscope's roll mode
//! does. Only the view changes: every sample is kept, and all three plots slide together.
//!
//! Zooming or moving the plots holds them where the reader put them; choosing either view
//! again, or a double click, goes back to following the run.

use super::*;

/// The reader's choice. The window keeps it (`HrwWindow::showing`) in an `Rc<Cell<_>>`, which
/// is one value with two owners, so the next run's plots start with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Showing {
    /// Whether only the end of the run is shown.
    pub on: bool,
    /// How much of the end, in the model's seconds: not in solver steps, whose sizes vary.
    pub seconds: f64,
}

impl Default for Showing {
    fn default() -> Self {
        Self {
            on: false,
            seconds: 10.0,
        }
    }
}

/// The number typed, when it is a length of time.
fn seconds(text: &str) -> Option<f64> {
    let seconds: f64 = text.trim().parse().ok()?;
    (seconds.is_finite() && seconds > 0.0).then_some(seconds)
}

impl Plots {
    /// Share the window's choice, start with it, and make the field its number is typed in.
    pub fn attach_showing(&mut self, showing: Rc<Cell<Showing>>, cx: &mut Context<Self>) {
        self.showing = showing;
        let field = cx.new(|cx| {
            let mut field = TextField::new("plot-showing", "seconds", cx);
            field.set_text(self.showing.get().seconds.to_string(), cx);
            field
        });
        cx.subscribe(&field, |this, field, event: &FieldEvent, cx| {
            // Typing a length asks for that view. What is not a length changes nothing, and
            // the row says so.
            if matches!(event, FieldEvent::Changed)
                && let Some(seconds) = seconds(field.read(cx).text())
            {
                this.choose_showing(Showing { on: true, seconds }, cx);
            }
            cx.notify();
        })
        .detach();
        self.showing_field = Some(field);
        self.x = self.followed_span();
    }

    /// Show the whole run, or its end, and follow it from now on.
    pub fn choose_showing(&mut self, showing: Showing, cx: &mut Context<Self>) {
        self.showing.set(showing);
        self.follow_the_run();
        cx.notify();
    }

    /// Back to the view chosen, with every height fitted.
    pub(super) fn follow_the_run(&mut self) {
        self.x = self.followed_span();
        self.y = [None; 3];
        self.fit_to = None;
        self.grabbed = None;
    }

    /// The time the chosen view covers now. A run shorter than the length chosen is shown
    /// whole.
    pub(super) fn followed_span(&self) -> Span {
        let Showing { on, seconds } = self.showing.get();
        let (start, end) = self.full_x;
        if on {
            (start.max(end - seconds), end)
        } else {
            (start, end)
        }
    }

    /// Whether the plots still show the view chosen: not once the reader has zoomed or moved
    /// them, or a walk's stop has. The end of a run also needs its heights fitted, since what
    /// is in view changes.
    pub fn following(&self) -> bool {
        self.x == self.followed_span()
            && (!self.showing.get().on || self.y.iter().all(Option::is_none))
    }

    /// Before the reader moves a sliding view: keep every plot's height as it is drawn.
    pub(super) fn hold(&mut self) {
        if self.showing.get().on && self.following() {
            for panel in [Panel::Trajectories, Panel::StepSize, Panel::Order] {
                self.y[panel as usize] = Some(self.y_span(panel));
            }
        }
    }

    /// *Show*: the whole run, or its last seconds.
    pub(super) fn showing_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let showing = self.showing.get();
        let following = self.following();
        let choice = |selector: &'static str, on: bool, label: &'static str| {
            div()
                .id(selector)
                .debug_selector(move || selector.into())
                .flex()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .child(checkbox(on).rounded_full())
                .child(label)
        };
        let typed = self
            .showing_field
            .as_ref()
            .is_none_or(|field| seconds(field.read(cx).text()).is_some());
        let note = if !typed {
            Some("type a number above 0")
        } else if showing.on && !following {
            Some("paused: click \u{201c}last\u{201d} to follow the run again")
        } else {
            None
        };
        div()
            .debug_selector(|| "plot-show".into())
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .text_sm()
            .text_color(rgb(theme::WEAK))
            .child("Show")
            .child(
                choice("plot-whole", !showing.on && following, "whole run")
                    .tooltip(tip("Show all of the run, from its start"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let showing = this.showing.get();
                        this.choose_showing(
                            Showing {
                                on: false,
                                ..showing
                            },
                            cx,
                        );
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        choice("plot-last", showing.on && following, "last")
                            .tooltip(tip(
                                "Show only the end of the run, sliding along as it goes, with \
                                 the height fitted to what is in view. The rest is kept. \
                                 Zooming or moving the plots pauses it.",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let showing = this.showing.get();
                                this.choose_showing(
                                    Showing {
                                        on: true,
                                        ..showing
                                    },
                                    cx,
                                );
                            })),
                    )
                    .children(
                        self.showing_field
                            .clone()
                            .map(|field| div().w(theme::size(64.0)).child(field)),
                    )
                    .child("s"),
            )
            .children(note.map(|note| div().debug_selector(|| "plot-show-note".into()).child(note)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A run of `end` seconds, one sample a second: 1000 at the start, then its time.
    fn run(end: usize) -> Plots {
        let times: Vec<f64> = (0..=end).map(|t| t as f64).collect();
        let mut values = times.clone();
        values[0] = 1000.0;
        Plots::new(&json!({
            "simulated": true,
            "times": times,
            "series": [{ "name": "n", "color": "#ffffff", "values": values,
                         "segments": [[0, end + 1]] }],
            "x_span": [0.0, end as f64],
        }))
        .expect("a run")
    }

    /// The end of a run is shown with its height fitted to it alone, a run shorter than the
    /// length chosen whole, and moving the plots keeps the height they had.
    #[test]
    fn the_end_of_a_run_is_fitted_and_a_move_pauses_it() {
        let mut plots = run(100);
        assert!(plots.y_span(Panel::Trajectories).1 > 1000.0);
        plots.showing.set(Showing {
            on: true,
            seconds: 10.0,
        });
        plots.follow_the_run();
        assert_eq!(plots.x, (90.0, 100.0));
        let height = plots.y_span(Panel::Trajectories);
        assert!(height.0 > 89.0 && height.1 < 101.0, "{height:?}");

        plots.areas[0].set(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(500.0), px(200.0)),
        ));
        plots.move_in_time(Panel::Trajectories, -100.0);
        assert!(!plots.following(), "paused");
        assert_eq!(plots.y_span(Panel::Trajectories), height, "height kept");
        plots.follow_the_run();
        assert!(plots.following());

        let short = run(4);
        short.showing.set(plots.showing.get());
        assert_eq!(short.followed_span(), (0.0, 4.0));
    }

    #[test]
    fn only_a_length_of_time_is_taken() {
        assert_eq!(seconds(" 2.5 "), Some(2.5));
        for not in ["", "0", "-1", "ten", "inf", "NaN"] {
            assert_eq!(seconds(not), None, "{not}");
        }
    }
}
