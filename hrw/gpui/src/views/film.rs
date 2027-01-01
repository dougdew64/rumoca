//! **A walk's figure or film, painted and played** (Doug, 2026-12-27).
//!
//! Everything here was worked out in shared Rust (`hrw::figure`): each frame's shapes, its
//! words, and how long it is held. This file keeps which frame is on screen, moves it on
//! while the film plays, and paints. The report's page plays the same frames.
//!
//! **Scaling a picture to its room.** The figure's shapes are placed in units, 560 across.
//! The canvas is as wide as the Explanations column and keeps the figure's proportions
//! (`aspect_ratio`), so one number, the canvas's width over 560, turns units into pixels.
//!
//! **Playing** is a task that waits, moves to the next frame, and asks to be drawn again, as
//! `replay.rs` explains; dropping the task stops it.

use std::time::Duration;

use gpui::{
    Bounds, ContentMask, PathBuilder, Pixels, Rgba, Task, TextAlign, TextRun, Window, canvas, div,
    fill, font, point, px, rgb, size,
};
use hrw::figure::{Anchor, Figure, FigureShape, Ink, Paint, WIDTH};

use super::*;
use crate::theme;
use crate::widgets::{SliderState, button, slider};

/// Room kept for a film's words, so the picture below does not jump as they change. Words
/// that need more push the picture down rather than being cut off.
const WORDS_HEIGHT: f32 = 92.0;
/// A figure is no wider than this, however wide the Explanations column is made.
const MOST_WIDTH: f32 = 760.0;
/// A film's slider goes from 0 to 1 whatever its length, in steps this small.
const SLIDER_STEP: f64 = 0.001;

pub struct Film {
    figure: Figure,
    /// The frame on screen. A film stands on its last frame, the whole picture, until it is
    /// played.
    cursor: usize,
    scrub: SliderState,
    playing: Option<Task<()>>,
}

impl Film {
    pub fn new(figure: Figure) -> Self {
        Self {
            cursor: figure.frames.len().saturating_sub(1),
            figure,
            scrub: SliderState::default(),
            playing: None,
        }
    }

    /// The frame on screen, from 0.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    fn last(&self) -> usize {
        self.figure.frames.len().saturating_sub(1)
    }

    /// Put a frame on screen, for the examples and tests that look at one.
    pub fn seek(&mut self, to: usize, cx: &mut Context<Self>) {
        self.cursor = to.min(self.last());
        cx.notify();
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        // From the end, it starts again.
        if self.cursor >= self.last() {
            self.cursor = 0;
        }
        self.playing = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) =
                    this.read_with(cx, |this, _| this.figure.frames[this.cursor].hold_ms)
                else {
                    return; // the walk has moved on, and the film with it
                };
                let wait = Duration::from_millis(u64::from(wait));
                cx.background_executor().timer(wait).await;
                let more = this.update(cx, |this, cx| {
                    let more = this.cursor < this.last();
                    if more {
                        this.cursor += 1;
                    } else {
                        this.playing = None;
                    }
                    cx.notify();
                    more
                });
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn pause(&mut self, cx: &mut Context<Self>) {
        self.playing = None;
        cx.notify();
    }

    fn controls(&self, cx: &mut Context<Self>) -> gpui::Div {
        let play = if self.is_playing() {
            button("film-play", "\u{23f8} Pause", true)
                .on_click(cx.listener(|this, _, _, cx| this.pause(cx)))
        } else {
            button("film-play", "\u{25b6} Play", true)
                .on_click(cx.listener(|this, _, _, cx| this.play(cx)))
        };
        let share = self.cursor as f64 / self.last().max(1) as f64;
        let scrub = slider(
            "film-scrub",
            share,
            (0.0, 1.0),
            SLIDER_STEP,
            |this: &mut Self| &mut this.scrub,
            |this: &mut Self, share| {
                this.playing = None;
                this.cursor = (share * this.last() as f64).round() as usize;
            },
            &self.scrub,
            cx,
        );
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(play)
            .child(scrub)
            .child(
                div()
                    .text_size(theme::size(12.0))
                    .text_color(rgb(theme::WEAK))
                    .child(format!("{} of {}", self.cursor + 1, self.last() + 1)),
            )
    }

    /// The picture: what never moves, each layer up to its edge, then this frame's shapes.
    fn picture(&self) -> impl IntoElement + use<> {
        let frame = &self.figure.frames[self.cursor];
        // Copied, because painting happens after this function has returned.
        let base = self.figure.base.clone();
        let layers: Vec<(Vec<FigureShape>, f32)> = self
            .figure
            .layers
            .iter()
            .cloned()
            .zip(frame.edges.iter().copied())
            .collect();
        let shapes = frame.shapes.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                paint(&base, bounds, window, cx);
                for (layer, edge) in &layers {
                    let scale = f32::from(bounds.size.width) / WIDTH;
                    let open = Bounds {
                        origin: bounds.origin,
                        size: size(px(edge * scale), bounds.size.height),
                    };
                    // Nothing outside the mask is painted.
                    window.with_content_mask(Some(ContentMask { bounds: open }), |window| {
                        paint(layer, bounds, window, cx);
                    });
                }
                paint(&shapes, bounds, window, cx);
            },
        )
        .w_full()
        .aspect_ratio(WIDTH / self.figure.height)
    }
}

impl Render for Film {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = &self.figure.frames[self.cursor];
        let film = self.figure.is_film();
        let words = div()
            .debug_selector(|| "film-words".into())
            .min_h(theme::size(WORDS_HEIGHT))
            .text_size(theme::size(15.0))
            .child(frame.words.clone());
        div()
            .debug_selector(|| "walk-figure".into())
            .my_3()
            .p_3()
            .w_full()
            .max_w(px(MOST_WIDTH))
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::CANVAS))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "film-heading".into())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(frame.heading.clone()),
            )
            .children(film.then_some(words))
            .child(self.picture())
            .children(film.then(|| self.controls(cx)))
            .child(
                div()
                    .text_size(theme::size(12.0))
                    .text_color(rgb(theme::WEAK))
                    .child(self.figure.note.clone()),
            )
    }
}

/// A figure's colour in this window.
fn colour(paint: Paint) -> Rgba {
    let mut colour = match paint.ink {
        Ink::Text => rgb(theme::TEXT),
        Ink::Ground => rgb(theme::CANVAS),
        Ink::Rgb(value) => rgb(value),
    };
    colour.a = paint.alpha;
    colour
}

/// Paint shapes into a canvas, from the figure's units to the window's pixels.
fn paint(shapes: &[FigureShape], bounds: Bounds<Pixels>, window: &mut Window, cx: &mut gpui::App) {
    let scale = f32::from(bounds.size.width) / WIDTH;
    let at = |x: f32, y: f32| point(bounds.left() + px(x * scale), bounds.top() + px(y * scale));
    for shape in shapes {
        match shape {
            FigureShape::Line {
                points,
                width,
                paint,
                dashed,
            } => {
                let mut path = PathBuilder::stroke(px(width * scale));
                if *dashed {
                    path = path.dash_array(&[px(4.0 * scale), px(3.0 * scale)]);
                }
                for (i, (x, y)) in points.iter().enumerate() {
                    if i == 0 {
                        path.move_to(at(*x, *y));
                    } else {
                        path.line_to(at(*x, *y));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour(*paint));
                }
            }
            FigureShape::Bar { x, y, w, h, paint } => {
                let bar = Bounds {
                    origin: at(*x, *y),
                    size: size(px(w * scale), px(h * scale)),
                };
                window.paint_quad(fill(bar, colour(*paint)));
            }
            FigureShape::Dot {
                x,
                y,
                r,
                paint,
                hollow,
            } => {
                // A circle is a square whose corners are rounded by half its side.
                let radius = px(r * scale);
                let square = Bounds {
                    origin: at(x - r, y - r),
                    size: size(radius * 2.0, radius * 2.0),
                };
                let quad = if *hollow {
                    fill(square, gpui::transparent_black())
                        .border_widths(px(scale))
                        .border_color(colour(*paint))
                } else {
                    fill(square, colour(*paint))
                };
                window.paint_quad(quad.corner_radii(radius));
            }
            FigureShape::Words {
                x,
                y,
                text,
                size,
                anchor,
                paint,
                bold,
            } => {
                let mut face = font(theme::SANS);
                if *bold {
                    face = face.bold();
                }
                let run = TextRun {
                    len: text.len(),
                    font: face,
                    color: colour(*paint).into(),
                    ..Default::default()
                };
                let size = px(size * scale);
                let line = window
                    .text_system()
                    .shape_line(text.clone().into(), size, &[run], None);
                let height = size * 1.4;
                let left = match anchor {
                    Anchor::Start => px(0.0),
                    Anchor::Middle => line.width / 2.0,
                    Anchor::End => line.width,
                };
                let origin = at(*x, *y) - point(left, height / 2.0);
                // Words that cannot be drawn leave the rest of the picture intact.
                let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
            }
        }
    }
}
