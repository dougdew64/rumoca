//! A one-line text field. GPUI has no such widget: it gives an app the keyboard, the
//! clipboard and shaped text, and leaves the field to the app. This follows GPUI's own
//! `examples/input.rs`.
//!
//! **Two ways keys arrive.** Editing keys (←, Backspace, Ctrl+V) are *actions*, bound in
//! [`keys`]. Ordinary typing is not: the desktop sends finished text, because one letter
//! may take several key presses (é), or a whole input method (as Chinese is typed). It asks and tells the
//! field about its text through [`EntityInputHandler`], counting in UTF-16 units, so that
//! trait's methods convert to and from the bytes Rust strings are indexed by.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Render, ShapedLine, SharedString, TextAlign, TextRun, UTF16Selection,
    UnderlineStyle, Window, actions, canvas, div, fill, point, prelude::*, px, rgb, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::theme;

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Submit,
    ]
);

/// The field's keys, which apply only inside a `key_context("TextField")`.
pub fn keys() -> Vec<KeyBinding> {
    let here = Some("TextField");
    vec![
        KeyBinding::new("backspace", Backspace, here),
        KeyBinding::new("delete", Delete, here),
        KeyBinding::new("left", Left, here),
        KeyBinding::new("right", Right, here),
        KeyBinding::new("shift-left", SelectLeft, here),
        KeyBinding::new("shift-right", SelectRight, here),
        KeyBinding::new("ctrl-a", SelectAll, here),
        KeyBinding::new("home", Home, here),
        KeyBinding::new("end", End, here),
        KeyBinding::new("ctrl-v", Paste, here),
        KeyBinding::new("ctrl-x", Cut, here),
        KeyBinding::new("ctrl-c", Copy, here),
        KeyBinding::new("enter", Submit, here),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldEvent {
    /// The text is different.
    Changed,
    /// Enter was pressed.
    Submitted,
}

impl EventEmitter<FieldEvent> for TextField {}

pub struct TextField {
    /// The field's name in tests: `field:<name>`.
    name: &'static str,
    hint: SharedString,
    text: String,
    /// What is selected, in bytes; empty when there is only a cursor.
    selected: Range<usize>,
    /// The cursor is at the start of the selection, because it was made leftwards.
    reversed: bool,
    /// Text an input method is still composing, drawn underlined.
    composing: Option<Range<usize>>,
    selecting: bool,
    /// How far a text longer than the field has been moved left.
    scroll: Pixels,
    /// Where and how the text was last drawn, to turn a click into a position in it.
    drawn: Option<(Bounds<Pixels>, ShapedLine)>,
    focus: FocusHandle,
}

impl TextField {
    pub fn new(name: &'static str, hint: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            name,
            hint: hint.into(),
            text: String::new(),
            selected: 0..0,
            reversed: false,
            composing: None,
            selecting: false,
            scroll: px(0.0),
            drawn: None,
            focus: cx.focus_handle(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.selected = self.text.len()..self.text.len();
        self.reversed = false;
        self.composing = None;
        cx.emit(FieldEvent::Changed);
        cx.notify();
    }

    // ---- The cursor and the selection ----

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selected = at..at;
        self.reversed = false;
        cx.notify();
    }

    fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = at;
        } else {
            self.selected.end = at;
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        cx.notify();
    }

    /// The position one letter to the left. A letter as a reader sees it (a *grapheme*)
    /// can be several characters, each several bytes.
    fn before(&self, at: usize) -> usize {
        self.text[..at]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..]
            .graphemes(true)
            .next()
            .map_or(at, |letter| at + letter.len())
    }

    fn position_at(&self, at: Point<Pixels>) -> usize {
        self.drawn.as_ref().map_or(0, |(bounds, line)| {
            line.closest_index_for_x(at.x - bounds.left() + self.scroll)
                .min(self.text.len())
        })
    }

    // ---- Keys ----

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let at = if self.selected.is_empty() {
            self.before(self.cursor())
        } else {
            self.selected.start
        };
        self.move_to(at, cx);
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let at = if self.selected.is_empty() {
            self.after(self.cursor())
        } else {
            self.selected.end
        };
        self.move_to(at, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.before(self.cursor()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.after(self.cursor()), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.text.len(), cx);
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), cx);
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.before(self.cursor()), cx);
        }
        self.replace(self.selected.clone(), "", cx);
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.after(self.cursor()), cx);
        }
        self.replace(self.selected.clone(), "", cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            let text = self.text[self.selected.clone()].to_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&Copy, window, cx);
        self.replace(self.selected.clone(), "", cx);
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            // The field is one line.
            let text = text.replace(['\r', '\n'], " ");
            self.replace(self.selected.clone(), &text, cx);
        }
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(FieldEvent::Submitted);
    }

    /// Every edit comes through here: put `new` where `range` was.
    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        if range.is_empty() && new.is_empty() {
            return;
        }
        self.text.replace_range(range.clone(), new);
        let end = range.start + new.len();
        self.selected = end..end;
        self.reversed = false;
        self.composing = None;
        cx.emit(FieldEvent::Changed);
        cx.notify();
    }

    // ---- UTF-16, which the desktop counts in ----

    fn utf16_at(&self, at: usize) -> usize {
        self.text[..at].encode_utf16().count()
    }

    fn bytes_at(&self, units: usize) -> usize {
        let mut seen = 0;
        for (at, letter) in self.text.char_indices() {
            if seen >= units {
                return at;
            }
            seen += letter.len_utf16();
        }
        self.text.len()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_at(range.start)..self.utf16_at(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.bytes_at(range.start)..self.bytes_at(range.end)
    }

    /// What the desktop means to replace: what it says, else what is being composed, else
    /// the selection.
    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|r| self.range_from_utf16(&r))
            .or_else(|| self.composing.clone())
            .unwrap_or_else(|| self.selected.clone())
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range);
        actual.replace(self.range_to_utf16(&range));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = self.range_from_utf16(&range);
        self.reversed = false;
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.utf16_at(self.text.len()))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.composing.as_ref().map(|r| self.range_to_utf16(r))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.composing = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(self.target(range), new, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.target(range.clone()).start;
        self.replace(self.target(range), new, cx);
        self.composing = (!new.is_empty()).then(|| start..start + new.len());
        if let Some(within) = selected {
            let base = self.utf16_at(start);
            self.selected = self.range_from_utf16(&(base + within.start..base + within.end));
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // Where the desktop puts an input method's list of candidates.
        let (_, line) = self.drawn.as_ref()?;
        let range = self.range_from_utf16(&range);
        let x = |at: usize| bounds.left() + line.x_for_index(at) - self.scroll;
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.utf16_at(self.position_at(at)))
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    /// Lay the text out, and move it so that the cursor is inside the field.
    fn lay_out(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> ShapedLine {
        let style = window.text_style();
        let (text, colour): (SharedString, _) = if self.text.is_empty() {
            (self.hint.clone(), rgb(theme::WEAK).into())
        } else {
            (self.text.clone().into(), style.color)
        };
        let run = |len: usize, underlined: bool| TextRun {
            len,
            font: style.font(),
            color: colour,
            underline: underlined.then(|| UnderlineStyle {
                color: Some(colour),
                thickness: px(1.0),
                wavy: false,
            }),
            ..Default::default()
        };
        let composing = self.composing.clone().unwrap_or(0..0);
        let runs: Vec<TextRun> = [
            run(composing.start, false),
            run(composing.len(), true),
            run(text.len() - composing.end, false),
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        let cursor = line.x_for_index(self.cursor());
        let room = (bounds.size.width - px(2.0)).max(px(0.0));
        self.scroll = self.scroll.min(cursor).max(cursor - room).max(px(0.0));
        self.drawn = Some((bounds, line.clone()));
        line
    }

    /// Draw the selection, the text and the cursor, and tell the desktop that typing goes
    /// here while the field has the focus.
    fn paint(
        this: &gpui::Entity<Self>,
        bounds: Bounds<Pixels>,
        line: &ShapedLine,
        window: &mut Window,
        cx: &mut App,
    ) {
        let field = this.read(cx);
        let (focus, selected, scroll) = (field.focus.clone(), field.selected.clone(), field.scroll);
        let cursor = field.cursor();
        window.handle_input(&focus, ElementInputHandler::new(bounds, this.clone()), cx);
        let focused = focus.is_focused(window);
        let x = |at: usize| bounds.left() + line.x_for_index(at) - scroll;
        if !selected.is_empty() {
            let area = Bounds::from_corners(
                point(x(selected.start), bounds.top()),
                point(x(selected.end), bounds.bottom()),
            );
            window.paint_quad(fill(area, rgb(theme::SELECTED)));
        }
        let at = point(bounds.left() - scroll, bounds.top());
        // A line that cannot be drawn leaves the rest of the window intact.
        let _ = line.paint(at, window.line_height(), TextAlign::Left, None, window, cx);
        if focused && selected.is_empty() {
            let bar = size(px(1.5), bounds.size.height);
            window.paint_quad(fill(
                Bounds::new(point(x(cursor), bounds.top()), bar),
                rgb(theme::TEXT),
            ));
        }
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        let focused = self.focus.is_focused(window);
        let (layout, painting) = (cx.entity(), cx.entity());
        div()
            .id(name)
            .debug_selector(move || format!("field:{name}"))
            .w_full()
            .h(theme::size(28.0))
            .px_2()
            .flex()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(if focused {
                theme::SELECTED
            } else {
                theme::HOVER
            }))
            .bg(rgb(theme::BACKGROUND))
            .cursor(CursorStyle::IBeam)
            .key_context("TextField")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.selecting = true;
                    let at = this.position_at(event.position);
                    if event.modifiers.shift {
                        this.select_to(at, cx);
                    } else {
                        this.move_to(at, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    this.selecting = false;
                } else if this.selecting {
                    this.select_to(this.position_at(event.position), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .child(
                div()
                    .w_full()
                    .h(window.line_height())
                    .overflow_hidden()
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                layout.update(cx, |field, _| field.lay_out(bounds, window))
                            },
                            move |bounds, line, window, cx| {
                                Self::paint(&painting, bounds, &line, window, cx);
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}
