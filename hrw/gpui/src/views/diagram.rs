//! **A walk's diagram, painted** (Doug, 2026-12-24).
//!
//! The diagram is laid out in shared Rust (`hrw::diagram`): every box's place and text, and
//! every line, in pixels at the normal text size. This file only paints that list, so the
//! window and the report (which draws the same list as SVG) show the same diagram.
//!
//! Two GPUI ideas, both used once here:
//! - **Absolute positioning.** A `div` marked `.relative()` is a frame, and a child marked
//!   `.absolute()` is placed at `.left(…)` and `.top(…)` inside it, like CSS. Each box is
//!   one such child.
//! - **A canvas** (`gpui::canvas`) for the lines, as `plots.rs` explains: a box you paint
//!   yourself, in window coordinates, so each point is offset by where the canvas is.

use gpui::{AnyElement, FontWeight, PathBuilder, canvas, div, point, prelude::*, px, rgb};
use hrw::diagram::{BoxKind, Diagram};

use crate::theme;

/// The diagram under a walk stop's text, with the sentence saying what it leaves out. It
/// scrolls sideways when it is wider than the panel.
pub fn draw(diagram: &Diagram) -> AnyElement {
    let (width, height) = (diagram.width, diagram.height);
    // The lines, copied so the paint step owns them (it runs later, after this returns).
    let lines: Vec<((f32, f32), (f32, f32))> =
        diagram.lines.iter().map(|l| (l.from, l.to)).collect();
    let edges = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // Lengths grow with the text size, as `theme::size` does for the boxes.
            let s = theme::scale(window);
            let at =
                |(x, y): (f32, f32)| point(bounds.left() + px(x * s), bounds.top() + px(y * s));
            for (from, to) in &lines {
                let mut path = PathBuilder::stroke(px(1.2));
                path.move_to(at(*from));
                path.line_to(at(*to));
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(theme::LINE));
                }
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();
    let boxes = diagram.boxes.iter().map(|b| {
        let border = match b.kind {
            BoxKind::Branch => rgb(theme::WEAK),
            BoxKind::Leaf | BoxKind::Cut | BoxKind::Skipped => rgb(theme::LINE),
        };
        // Whitespace and comments, which the parser skips, are drawn faint.
        let faint = b.kind == BoxKind::Skipped;
        div()
            .absolute()
            .left(theme::size(b.x))
            .top(theme::size(b.y))
            .w(theme::size(b.w))
            .h(theme::size(b.h))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .rounded_md()
            .border_1()
            .border_color(border)
            .bg(rgb(theme::PANEL))
            .font_family(theme::MONO)
            .text_size(theme::size(13.0))
            .when(faint, |d| d.opacity(0.45))
            .children(b.lines.iter().enumerate().map(|(i, line)| {
                let text = div().whitespace_nowrap().child(line.clone());
                if i == 0 {
                    text.font_weight(FontWeight::BOLD)
                        .text_color(rgb(theme::TEXT))
                } else {
                    text.text_color(rgb(theme::CODE))
                }
            }))
    });
    let frame = div()
        .relative()
        .flex_none()
        .w(theme::size(width))
        .h(theme::size(height))
        .child(edges)
        .children(boxes);
    div()
        .debug_selector(|| "walk-diagram".into())
        .mt_2()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .id("walk-diagram-scroll")
                .w_full()
                .overflow_x_scroll()
                .pb_1()
                .child(frame),
        )
        .child(
            div()
                .text_size(theme::size(12.0))
                .text_color(rgb(theme::WEAK))
                .child(diagram.caption.clone()),
        )
        .into_any_element()
}
