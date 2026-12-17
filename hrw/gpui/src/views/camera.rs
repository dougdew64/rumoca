//! Panning and zooming, for the views that paint a picture larger than their pane.
//!
//! A picture is laid out in its own units (one matrix cell is 1 by 1), and the camera says
//! where those land on the screen: `screen = pane corner + offset + scale * picture`.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent,
    Size, Stateful, point, prelude::*, px, size,
};

/// The smallest scale, in pixels per unit, whether fitted or zoomed.
const LEAST_SCALE: f32 = 0.2;
/// Fitting never makes a unit larger than this: a tiny picture is not blown up to fill a
/// large pane.
const LARGEST_FITTED: f32 = 80.0;
/// The wheel zooms in no further than this.
const LARGEST_ZOOMED: f32 = 200.0;
/// Room left around a fitted picture, in pixels.
const SLACK: f32 = 12.0;
/// How fast the wheel zooms: the scale is multiplied by `exp(pixels scrolled * this)`.
const WHEEL_RATE: f32 = 0.004;
/// How far the pointer must move with the button down to be a drag, not a click, in
/// pixels (across plus down).
const DRAG_FROM: f32 = 4.0;

#[derive(Clone)]
pub(crate) struct Camera {
    /// Pixels per unit.
    pub(crate) scale: f32,
    offset: Point<Pixels>,
    /// Where the picture was last painted.
    pub(crate) pane: Rc<Cell<Bounds<Pixels>>>,
    /// The whole picture is to be shown: at first, and after a double click. It stays so
    /// while the pane changes size, until the reader pans or zooms.
    fitted: bool,
    grabbed: Option<(Point<Pixels>, Point<Pixels>)>,
    /// A place to bring to the middle when the picture is next painted, and the smallest
    /// scale to show it at. Where the middle is, is known only then.
    aim: Option<(f32, f32, f32)>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset: point(px(0.0), px(0.0)),
            pane: Rc::default(),
            fitted: true,
            grabbed: None,
            aim: None,
        }
    }
}

impl Camera {
    pub(crate) fn fit(&mut self) {
        self.fitted = true;
        self.grabbed = None;
    }

    /// Before painting into `pane`: if the whole picture is to be shown, work out how.
    /// `picture` is its size in units; `margin` the room to leave on the left and above,
    /// in pixels, when one unit is `scale` pixels.
    pub(crate) fn settle(
        &mut self,
        pane: Bounds<Pixels>,
        picture: Size<f32>,
        margin: impl Fn(f32) -> Size<f32>,
    ) {
        self.pane.set(pane);
        if let Some((x, y, scale)) = self.aim.take() {
            self.fitted = false;
            self.scale = self.scale.max(scale);
            self.offset = point(pane.size.width / 2.0, pane.size.height / 2.0)
                - point(px(x * self.scale), px(y * self.scale));
        }
        if !self.fitted {
            return;
        }
        let (w, h) = (f32::from(pane.size.width), f32::from(pane.size.height));
        let scale_with = |margin: Size<f32>| {
            let across = (w - margin.width - SLACK) / picture.width.max(1.0);
            let down = (h - margin.height - SLACK) / picture.height.max(1.0);
            across.min(down).clamp(LEAST_SCALE, LARGEST_FITTED)
        };
        // The margin depends on the scale and the scale on the margin: names need room only
        // once cells are large enough to name, and more of it the closer the columns are.
        // A few rounds settle it; each leaves the picture no larger than the last.
        self.scale = scale_with(size(SLACK, SLACK));
        for _ in 0..4 {
            self.scale = self.scale.min(scale_with(margin(self.scale)));
        }
        let margin = margin(self.scale);
        let spare = |whole: f32, margin: f32, units: f32| {
            margin + ((whole - margin - units * self.scale) / 2.0).max(0.0)
        };
        self.offset = point(
            px(spare(w, margin.width, picture.width)),
            px(spare(h, margin.height, picture.height)),
        );
    }

    /// Picture units to the screen.
    pub(crate) fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        let corner = self.pane.get().origin + self.offset;
        corner + point(px(x * self.scale), px(y * self.scale))
    }

    /// A box in picture units, on the screen.
    pub(crate) fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::from_corners(self.at(x, y), self.at(x + w, y + h))
    }

    /// The screen to picture units.
    pub(crate) fn units(&self, at: Point<Pixels>) -> (f32, f32) {
        let from = at - self.pane.get().origin - self.offset;
        (
            f32::from(from.x) / self.scale,
            f32::from(from.y) / self.scale,
        )
    }

    /// The rows or columns on screen, of `n` along one axis: `from..to`.
    pub(crate) fn visible(&self, n: usize, rows: bool) -> std::ops::Range<usize> {
        let pane = self.pane.get();
        let (first, last) = (self.units(pane.origin), self.units(pane.bottom_right()));
        let (first, last) = if rows {
            (first.1, last.1)
        } else {
            (first.0, last.0)
        };
        let from = (first.floor().max(0.0) as usize).min(n);
        from..(last.ceil().max(0.0) as usize).clamp(from, n)
    }

    pub(crate) fn zoom(&mut self, at: Point<Pixels>, wheel: Pixels) {
        let (x, y) = self.units(at);
        self.fitted = false;
        let factor = (f32::from(wheel) * WHEEL_RATE).exp();
        self.scale = (self.scale * factor).clamp(LEAST_SCALE, LARGEST_ZOOMED);
        // Keep what is under the pointer under the pointer.
        let corner = at - self.pane.get().origin;
        self.offset = corner - point(px(x * self.scale), px(y * self.scale));
    }

    pub(crate) fn grab(&mut self, at: Point<Pixels>) {
        self.grabbed = Some((at, self.offset));
    }

    /// The pointer moved with the button down. Whether the picture moved with it.
    pub(crate) fn drag(&mut self, to: Point<Pixels>) -> bool {
        let Some((from, offset)) = self.grabbed else {
            return false;
        };
        // A click that trembles is still a click.
        if !self.dragged(to) && self.fitted {
            return false;
        }
        self.fitted = false;
        self.offset = offset + (to - from);
        true
    }

    /// Whether the pointer has gone far enough since it was pressed to be a drag.
    pub(crate) fn dragged(&self, to: Point<Pixels>) -> bool {
        self.grabbed.is_some_and(|(from, _)| {
            let d = to - from;
            f32::from(d.x).abs() + f32::from(d.y).abs() > DRAG_FROM
        })
    }

    pub(crate) fn release(&mut self) {
        self.grabbed = None;
    }

    /// Put a place in the picture in the middle of the pane, at a readable size.
    pub(crate) fn aim(&mut self, x: f32, y: f32, scale: f32) {
        self.aim = Some((x, y, scale));
    }
}

/// Where a view keeps a picture's camera and the pointer over it. `which` picks the
/// picture, for a view with more than one; `None` when there is no such picture now.
pub(crate) type Lens<V> =
    fn(&mut V, which: usize) -> Option<(&mut Camera, &mut Option<Point<Pixels>>)>;

/// The pointer, wired to a picture's camera: the wheel zooms about the pointer, a drag
/// moves the picture, a double click shows all of it, and the pointer's place is kept for
/// what is drawn beside it. Every picture of the views is handled the same way, by this.
///
/// **A GPUI handler is a closure the element calls with the view.** `cx.listener` turns
/// `|view, event, window, cx| …` into one; `lens` then finds the camera inside the view.
pub(crate) fn pan_and_zoom<V: 'static>(
    element: Stateful<Div>,
    which: usize,
    lens: Lens<V>,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    element
        .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
            if let Some((camera, _)) = lens(this, which) {
                let wheel = event.delta.pixel_delta(px(20.0)).y;
                camera.zoom(event.position, wheel);
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if let Some((camera, _)) = lens(this, which) {
                    if event.click_count == 2 {
                        camera.fit();
                    } else {
                        camera.grab(event.position);
                    }
                    cx.notify();
                }
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if let Some((camera, pointer)) = lens(this, which) {
                *pointer = Some(event.position);
                if event.pressed_button == Some(MouseButton::Left) {
                    camera.drag(event.position);
                } else {
                    camera.release();
                }
                cx.notify();
            }
        }))
        .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
            if !*inside && let Some((_, pointer)) = lens(this, which) {
                *pointer = None;
                cx.notify();
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::default();
        let pane = Bounds::new(point(px(100.0), px(50.0)), size(px(400.0), px(300.0)));
        camera.settle(pane, size(10.0, 10.0), |_| size(0.0, 0.0));
        camera
    }

    /// At first all of the picture is inside the pane.
    #[test]
    fn the_whole_picture_is_shown_at_first() {
        let camera = camera();
        let all = camera.area(0.0, 0.0, 10.0, 10.0);
        let pane = camera.pane.get();
        assert!(all.left() >= pane.left() && all.right() <= pane.right());
        assert!(all.top() >= pane.top() && all.bottom() <= pane.bottom());
    }

    /// Zooming keeps what is under the pointer there.
    #[test]
    fn zooming_is_about_the_pointer() {
        let mut camera = camera();
        let at = point(px(230.0), px(140.0));
        let before = camera.units(at);
        camera.zoom(at, px(200.0));
        let after = camera.units(at);
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
        assert!(camera.scale > 30.0);
    }

    /// Only what is on screen is listed, so a large matrix costs what is seen of it.
    #[test]
    fn only_what_is_on_screen_is_visible() {
        let mut camera = camera();
        assert_eq!(camera.visible(10, true), 0..10);
        camera.aim(500.0, 500.0, 40.0);
        // An aim takes effect when the picture is painted, which is when its pane is known.
        let pane = camera.pane.get();
        camera.settle(pane, size(1000.0, 1000.0), |_| size(12.0, 12.0));
        let rows = camera.visible(1000, true);
        assert!(rows.contains(&500) && rows.len() < 12, "{rows:?}");
    }

    /// A press that trembles does not move the picture; a drag does.
    #[test]
    fn a_trembling_click_is_not_a_drag() {
        let mut camera = camera();
        let at = point(px(200.0), px(100.0));
        camera.grab(at);
        assert!(!camera.drag(at + point(px(1.0), px(1.0))));
        assert!(camera.drag(at + point(px(40.0), px(0.0))));
    }
}
