//! The small pieces the window is built from. GPUI has boxes and text; these add the
//! look and the behaviour of a button, a menu row, a slider and a tooltip.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyView, App, Bounds, Context, DispatchPhase, Div, ElementId, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Render, SharedString, Stateful, Window, canvas, div, prelude::*,
    px, rgb,
};

use crate::theme;

/// A button. Give it `.on_click(…)`. With `enabled` false it is drawn weak and has no
/// hover; the caller must then not attach a click.
///
/// Its test name is `button:<id>`.
pub fn button(id: &'static str, label: impl Into<SharedString>, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("button:{id}"))
        .flex_none()
        .px_2()
        .py_0p5()
        .rounded_md()
        .bg(rgb(theme::LINE))
        .whitespace_nowrap()
        .map(|b| {
            if enabled {
                b.cursor_pointer()
                    .hover(|b| b.bg(rgb(theme::HOVER)))
                    .active(|b| b.bg(rgb(theme::SELECTED)))
            } else {
                b.text_color(rgb(theme::WEAK)).opacity(0.6)
            }
        })
        .child(label.into())
}

/// A button of which there are many, so it has no name of its own for tests but its place.
pub fn small_button(id: (&'static str, usize), label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("button:{}:{}", id.0, id.1))
        .flex_none()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|b| b.bg(rgb(theme::HOVER)))
        .child(label)
}

/// One row of an open menu: its name, and its keyboard shortcut if it has one.
///
/// Its test name is `menu-item:<id>`.
pub fn menu_item(
    id: &'static str,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("menu-item:{id}"))
        .flex()
        .justify_between()
        .gap_8()
        .px_3()
        .py_1()
        .whitespace_nowrap()
        .map(|row| {
            if enabled {
                row.cursor_pointer()
                    .hover(|row| row.bg(rgb(theme::SELECTED)))
            } else {
                row.text_color(rgb(theme::WEAK)).opacity(0.6)
            }
        })
        .child(label.into())
        .children(shortcut.map(|keys| div().text_color(rgb(theme::WEAK)).child(keys)))
}

/// The box a menu's entries are in. Give it `.on_mouse_down_out(…)` to close it.
///
/// `occlude` keeps the pointer from reaching what lies under the menu.
pub fn menu_box(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .occlude()
        .py_1()
        .max_h(theme::size(420.0))
        .overflow_y_scroll()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::HOVER))
        .bg(rgb(theme::RAISED))
        .shadow_lg()
        .font_family(theme::SANS)
        .text_size(theme::size(15.0))
        .text_color(rgb(theme::TEXT))
}

/// A tab: selected or not, in the colour that says something about what it opens.
///
/// Its test name is `tab:<name>`.
pub fn tab(
    id: impl Into<ElementId>,
    name: &str,
    label: impl Into<SharedString>,
    selected: bool,
    colour: gpui::Rgba,
) -> Stateful<Div> {
    let selector = format!("tab:{name}");
    div()
        .id(id)
        .debug_selector(move || selector)
        .flex_none()
        .flex()
        .gap_1()
        .px_2()
        .py_0p5()
        .rounded_md()
        .cursor_pointer()
        .whitespace_nowrap()
        .text_color(if selected { rgb(0xffffff) } else { colour })
        .when(selected, |tab| tab.bg(rgb(theme::SELECTED)))
        .when(!selected, |tab| tab.hover(|t| t.bg(rgb(theme::LINE))))
        .child(label.into())
}

/// Text that leads somewhere.
pub fn link(id: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("link:{id}"))
        .cursor_pointer()
        .text_color(rgb(theme::QUOTED))
        .hover(|d| d.underline())
        .child(label.into())
}

/// A link of which there are many; see [`small_button`].
pub fn small_link(id: (&'static str, usize), label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("link:{}:{}", id.0, id.1))
        .cursor_pointer()
        .text_color(rgb(theme::QUOTED))
        .hover(|d| d.underline())
        .child(label)
}

/// The heading of something that folds. Give it `.on_click(…)`.
pub fn fold(heading: impl Into<SharedString>, open: bool) -> Stateful<Div> {
    let heading = heading.into();
    let selector = format!("fold:{heading}");
    div()
        .id(heading.clone())
        .debug_selector(move || selector)
        .flex()
        .gap_1()
        .cursor_pointer()
        .child(
            div()
                .w(theme::size(14.0))
                .flex_none()
                .text_color(rgb(theme::WEAK))
                .child(if open { "\u{25be}" } else { "\u{25b8}" }),
        )
        .child(div().min_w_0().child(heading))
}

/// The square of a check box. The row it sits in takes the click.
pub fn checkbox(on: bool) -> Div {
    div()
        .size(theme::size(15.0))
        .flex_none()
        .rounded_sm()
        .border_1()
        .border_color(rgb(theme::WEAK))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |square| {
            square
                .bg(rgb(theme::SELECTED))
                .child(div().size(theme::size(7.0)).rounded_xs().bg(rgb(0xffffff)))
        })
}

/// A box of text beside the pointer, over everything else and inside the window.
pub fn beside(at: Point<Pixels>, content: Div) -> Div {
    div().child(gpui::deferred(
        gpui::anchored()
            .position(at + gpui::point(px(14.0), px(14.0)))
            .snap_to_window()
            .child(
                content
                    .max_w(theme::size(520.0))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme::HOVER))
                    .bg(rgb(theme::RAISED))
                    .text_color(rgb(theme::TEXT))
                    .text_size(theme::size(14.0)),
            ),
    ))
}

/// Text shown while the pointer rests on something: `.tooltip(tip("…"))`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pl_2().pt_3().child(
            div()
                .debug_selector(|| "tooltip".into())
                .max_w(theme::size(480.0))
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(theme::HOVER))
                .bg(rgb(theme::RAISED))
                .text_color(rgb(theme::TEXT))
                .font_family(theme::SANS)
                .text_size(theme::size(14.0))
                .child(self.0.clone()),
        )
    }
}

/// Where a slider was last drawn, and whether it is being dragged. The owner keeps one
/// per slider, because GPUI rebuilds the elements each time it draws.
#[derive(Clone, Default)]
pub struct SliderState {
    track: Rc<Cell<Bounds<Pixels>>>,
    pub dragging: bool,
}

impl SliderState {
    /// The value under a pointer at `at`, in steps of `step`, kept within the range.
    fn value_at(&self, at: Point<Pixels>, range: (f64, f64), step: f64) -> f64 {
        let track = self.track.get();
        let width = f64::from(f32::from(track.size.width)).max(1.0);
        let share = f64::from(f32::from(at.x - track.left())) / width;
        let raw = range.0 + share.clamp(0.0, 1.0) * (range.1 - range.0);
        // Divide by the step's inverse rather than multiply by the step, so 0.1 steps
        // give 2.3 and not 2.3000000000000003.
        let per_unit = (1.0 / step).round();
        ((raw * per_unit).round() / per_unit).clamp(range.0, range.1)
    }
}

/// A slider over `range`. `set` receives the owner and each new value; `state` says where
/// the owner keeps this slider's [`SliderState`].
///
/// Its test name is `slider:<id>`.
pub fn slider<V: 'static>(
    id: &'static str,
    value: f64,
    range: (f64, f64),
    step: f64,
    state: fn(&mut V) -> &mut SliderState,
    set: fn(&mut V, f64),
    current: &SliderState,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    let share = ((value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0) as f32;
    let track = current.track.clone();
    let held = current.dragging;
    let owner = cx.entity();
    div()
        .id(id)
        .debug_selector(move || format!("slider:{id}"))
        .relative()
        .w(theme::size(180.0))
        .h(theme::size(22.0))
        .flex_none()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                state(this).dragging = true;
                let value = state(this).value_at(event.position, range, step);
                set(this, value);
                cx.notify();
            }),
        )
        // Records where the track is, so a pointer position can be read as a value. While
        // the knob is held, it also listens to the whole window: an element's own
        // `on_mouse_move` falls silent once the pointer leaves it, and a drag often does.
        .child(
            canvas(
                move |bounds, _, _| track.set(bounds),
                move |_, (), window, _| {
                    if !held {
                        return;
                    }
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        owner.update(cx, |this, cx| {
                            if event.pressed_button == Some(MouseButton::Left) {
                                let value = state(this).value_at(event.position, range, step);
                                set(this, value);
                            } else {
                                state(this).dragging = false;
                            }
                            cx.notify();
                        });
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(theme::size(9.0))
                .w_full()
                .h(theme::size(4.0))
                .rounded_full()
                .bg(rgb(theme::HOVER)),
        )
        .child(
            div()
                .absolute()
                .top(theme::size(4.0))
                .left(gpui::relative(share))
                .ml(theme::size(-7.0))
                .size(theme::size(14.0))
                .rounded_full()
                .bg(rgb(0x9cc9e8)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn a_slider_reads_the_pointer_in_steps_within_its_range() {
        let state = SliderState::default();
        state.track.set(Bounds::new(
            point(px(100.0), px(0.0)),
            size(px(200.0), px(22.0)),
        ));
        let at = |x: f32| state.value_at(point(px(x), px(5.0)), (0.1, 20.0), 0.1);
        assert_eq!(at(0.0), 0.1, "left of the track");
        assert_eq!(at(900.0), 20.0, "right of it");
        assert_eq!(
            at(250.0),
            15.0,
            "three quarters along, to the nearest tenth"
        );
        assert_eq!(at(122.0).to_string(), "2.3", "no rounding dust");
    }
}
