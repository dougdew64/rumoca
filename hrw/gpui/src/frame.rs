//! The window's own frame: title bar, minimize / maximize / close, and the edges you
//! drag to resize.
//!
//! **Why an app draws these at all.** Windows, macOS and KDE put a frame around every
//! window. GNOME on Wayland does not: it expects each app to draw its own. The window
//! library of HRW's first window (egui's, deleted 2026-12-11) did that behind the
//! scenes; GPUI reports that a frame is needed
//! (`Decorations::Client`) and leaves the drawing to the app. The first version of
//! this trial missed that, so its window could be neither resized nor closed.
//!
//! Where the system does draw the frame (`Decorations::Server`), this adds nothing.

use gpui::{
    AnyElement, CursorStyle, Decorations, MouseButton, Pixels, ResizeEdge, SharedString, Tiling,
    Window, div, prelude::*, px, rgb, transparent_black,
};

/// The invisible margin around the window. The pointer resizes from here, and the
/// shadow is drawn in it. The desktop is told about it (`set_client_inset`), so it
/// does not count as part of the window when snapping or maximizing.
pub const MARGIN: f32 = 10.0;
/// How far from a corner the diagonal resize reaches.
const CORNER: f32 = 18.0;
/// The title bar's height.
pub const TITLE_BAR: f32 = 38.0;

/// The margin on each side: none where the window touches the screen's edge or
/// another tiled window, and none when the system draws the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Margins {
    pub fn of(decorations: Decorations) -> Self {
        let side = |tiled: bool| if tiled { 0.0 } else { MARGIN };
        match decorations {
            Decorations::Server => Self {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
            Decorations::Client { tiling } => Self {
                top: side(tiling.top),
                right: side(tiling.right),
                bottom: side(tiling.bottom),
                left: side(tiling.left),
            },
        }
    }
}

/// Put the frame around `content`, if this desktop needs the app to draw one.
pub fn around(
    decorations: Decorations,
    title: SharedString,
    content: AnyElement,
    window: &mut Window,
) -> AnyElement {
    let Decorations::Client { tiling } = decorations else {
        return content;
    };
    window.set_client_inset(px(MARGIN));
    let m = Margins::of(decorations);
    let round = !tiling.is_tiled();
    div()
        .size_full()
        .relative()
        .bg(transparent_black())
        .pt(px(m.top))
        .pr(px(m.right))
        .pb(px(m.bottom))
        .pl(px(m.left))
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .border_1()
                .border_color(rgb(0x4a4a4a))
                .when(round, |d| d.rounded_lg().shadow_md())
                .child(title_bar(title, window.is_maximized(), round))
                .child(div().flex_1().min_h_0().w_full().child(content)),
        )
        .children(resize_edges(tiling))
        .into_any_element()
}

fn title_bar(title: SharedString, maximized: bool, round: bool) -> impl IntoElement {
    div()
        .id("title-bar")
        .debug_selector(|| "title-bar".into())
        .h(px(TITLE_BAR))
        .flex_none()
        .w_full()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .bg(rgb(0x2d2d2d))
        .when(round, |d| d.rounded_t_lg())
        .text_color(rgb(0xd8d8d8))
        // Press to move the window, press twice to maximize or restore. The desktop
        // takes over the pointer once a move starts.
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |event, window, _| {
            window.show_window_menu(event.position);
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_center()
                .child(title),
        )
        .child(control("minimize", "\u{2212}").on_click(|_, window, _| window.minimize_window()))
        .child(
            control("maximize", if maximized { "\u{2750}" } else { "\u{25a1}" })
                .on_click(|_, window, _| window.zoom_window()),
        )
        // Closing the last window ends the program (`QuitMode::LastWindowClosed`).
        .child(control("close", "\u{2715}").on_click(|_, window, _| window.remove_window()))
}

fn control(name: &'static str, sign: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(name)
        .debug_selector(move || format!("control:{name}"))
        .size(px(28.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(move |d| d.bg(rgb(if name == "close" { 0xc04040 } else { 0x4a4a4a })))
        // Without this, pressing a button would also start moving the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(sign)
}

/// The eight places to resize from: four sides, then four corners on top of them.
/// Each is a thin element in the margin, so it carries its own pointer shape.
fn resize_edges(tiling: Tiling) -> Vec<AnyElement> {
    let strip = |name: &'static str, edge: ResizeEdge, cursor: CursorStyle| {
        div()
            .id(name)
            .debug_selector(move || format!("edge:{name}"))
            .absolute()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            })
    };
    let (m, corner): (Pixels, Pixels) = (px(MARGIN), px(CORNER));
    let zero = px(0.0);
    use {CursorStyle as C, ResizeEdge as E};
    let mut edges = Vec::new();
    if !tiling.top {
        let d = strip("top", E::Top, C::ResizeUpDown);
        edges.push(d.top(zero).left(zero).right(zero).h(m).into_any_element());
    }
    if !tiling.bottom {
        let d = strip("bottom", E::Bottom, C::ResizeUpDown);
        edges.push(
            d.bottom(zero)
                .left(zero)
                .right(zero)
                .h(m)
                .into_any_element(),
        );
    }
    if !tiling.left {
        let d = strip("left", E::Left, C::ResizeLeftRight);
        edges.push(d.top(zero).bottom(zero).left(zero).w(m).into_any_element());
    }
    if !tiling.right {
        let d = strip("right", E::Right, C::ResizeLeftRight);
        edges.push(d.top(zero).bottom(zero).right(zero).w(m).into_any_element());
    }
    if !(tiling.top || tiling.left) {
        let d = strip("top-left", E::TopLeft, C::ResizeUpLeftDownRight);
        edges.push(d.top(zero).left(zero).size(corner).into_any_element());
    }
    if !(tiling.top || tiling.right) {
        let d = strip("top-right", E::TopRight, C::ResizeUpRightDownLeft);
        edges.push(d.top(zero).right(zero).size(corner).into_any_element());
    }
    if !(tiling.bottom || tiling.left) {
        let d = strip("bottom-left", E::BottomLeft, C::ResizeUpRightDownLeft);
        edges.push(d.bottom(zero).left(zero).size(corner).into_any_element());
    }
    if !(tiling.bottom || tiling.right) {
        let d = strip("bottom-right", E::BottomRight, C::ResizeUpLeftDownRight);
        edges.push(d.bottom(zero).right(zero).size(corner).into_any_element());
    }
    edges
}
