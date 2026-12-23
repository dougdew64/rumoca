//! **Selecting text with the mouse.** GPUI draws text and does not select it, so this does:
//! press, drag and release over text made with an [`Area`], and what was dragged across is
//! marked. Ctrl+C copies it; a right click on it offers to copy it or to point at it.
//!
//! **One selection, and where it is kept.** The texts on screen belong to many views, and
//! selecting in one must end a selection in another. So it is a GPUI *global*: one value of
//! a type, kept by the [`App`], which any code holding `cx` can read (`cx.try_global`) and
//! change. `cx.refresh_windows()` then draws everything again.
//!
//! An area is a list of lines. A selection goes from a place in one line to a place in
//! another, so it can run over lines that are scrolled out of sight.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, ClipboardItem, Div, Global, HighlightStyle, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, SharedString, StyledText, TextLayout, combine_highlights, div, prelude::*, rgb,
};

use crate::theme;

type Lines = Rc<RefCell<Vec<SharedString>>>;

/// Text that is selected as one: a panel's, or a page's.
#[derive(Clone)]
pub struct Area {
    name: SharedString,
    lines: Lines,
}

/// A place in an area: the line, and the byte in it.
type Place = (usize, usize);

#[derive(Default)]
pub struct Selection {
    area: SharedString,
    lines: Lines,
    /// Where the button was pressed, and where the pointer has got to.
    from: Place,
    to: Place,
    dragging: bool,
    /// The menu of a right click on it.
    pub menu: Option<Point<Pixels>>,
}

impl Global for Selection {}

impl Selection {
    fn ends(&self) -> (Place, Place) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    /// Where the selection is: its area and its two ends, earlier first (line, byte).
    pub fn place(cx: &App) -> Option<(SharedString, Place, Place)> {
        let this = cx.try_global::<Self>()?;
        let (from, to) = this.ends();
        Some((this.area.clone(), from, to))
    }

    /// What is selected; empty when nothing is.
    pub fn text(cx: &App) -> String {
        let Some(this) = cx.try_global::<Self>() else {
            return String::new();
        };
        let lines = this.lines.borrow();
        let (from, to) = this.ends();
        let parts = (from.0..=to.0).filter_map(|i| {
            let range = this.within(i, lines.get(i)?.len());
            lines[i].get(range)
        });
        parts.collect::<Vec<_>>().join("\n")
    }

    /// The area it is in.
    pub fn area(cx: &App) -> SharedString {
        cx.try_global::<Self>()
            .map(|this| this.area.clone())
            .unwrap_or_default()
    }

    /// The part of line `i` it covers, of `len` bytes.
    fn within(&self, i: usize, len: usize) -> Range<usize> {
        let (from, to) = self.ends();
        let start = if i == from.0 { from.1 } else { 0 };
        let end = if i == to.0 { to.1 } else { len };
        if i < from.0 || i > to.0 {
            return 0..0;
        }
        start.min(len)..end.min(len)
    }

    fn change(cx: &mut App, change: impl FnOnce(&mut Self)) {
        change(cx.default_global::<Self>());
        cx.refresh_windows();
    }

    pub fn clear(cx: &mut App) {
        if cx.has_global::<Self>() {
            Self::change(cx, |this| *this = Self::default());
        }
    }

    /// Open the selection's menu at `at`, as a right click on selected text does.
    pub fn open_menu(at: Point<Pixels>, cx: &mut App) {
        Self::change(cx, |this| this.menu = Some(at));
    }

    pub fn close_menu(cx: &mut App) {
        Self::change(cx, |this| this.menu = None);
    }

    /// Select from one place to another, as a drag would. For pictures.
    pub fn select(area: &Area, from: (usize, usize), to: (usize, usize), cx: &mut App) {
        let (name, lines) = (area.name.clone(), area.lines.clone());
        Self::change(cx, |this| {
            *this = Self {
                area: name,
                lines,
                from,
                to,
                ..Self::default()
            };
        });
    }

    /// Copy what is selected. Does nothing when nothing is.
    pub fn copy(cx: &mut App) {
        let text = Self::text(cx);
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
}

impl Area {
    /// An area whose lines are added as they are drawn ([`words`](Self::words)).
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self::of(name, [])
    }

    /// An area whose lines are known at once, of which only some may be drawn.
    pub fn of(
        name: impl Into<SharedString>,
        lines: impl IntoIterator<Item = SharedString>,
    ) -> Self {
        Self {
            name: name.into(),
            lines: Rc::new(RefCell::new(lines.into_iter().collect())),
        }
    }

    /// Add a line; returns its number, from 0.
    pub fn push(&self, line: SharedString) -> usize {
        let mut lines = self.lines.borrow_mut();
        lines.push(line);
        lines.len() - 1
    }

    /// The next line of the area: plain text.
    pub fn words(&self, text: impl Into<SharedString>, cx: &App) -> Div {
        let text = text.into();
        let line = self.push(text.clone());
        let styled = StyledText::new(text).with_highlights(self.marked(line, Vec::new(), cx));
        self.holding(line, styled.layout().clone()).child(styled)
    }

    /// Line `i`'s styles, with the selection marked over them.
    pub fn marked(
        &self,
        line: usize,
        styles: Vec<(Range<usize>, HighlightStyle)>,
        cx: &App,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let selection = cx.try_global::<Selection>();
        let Some(selection) = selection.filter(|s| s.area == self.name) else {
            return styles;
        };
        let len = self.lines.borrow().get(line).map_or(0, |l| l.len());
        let range = selection.within(line, len);
        if range.is_empty() {
            return styles;
        }
        let mark = HighlightStyle {
            background_color: Some(rgb(theme::SELECTED).into()),
            ..Default::default()
        };
        combine_highlights(styles, [(range, mark)]).collect()
    }

    /// The box to put line `i`'s text in, which hears the mouse. `layout` is the text's own
    /// (`StyledText::layout`): it says which letter is under the pointer.
    pub fn holding(&self, line: usize, layout: TextLayout) -> Div {
        let (pressed, dragged, asked) = (self.clone(), self.clone(), self.clone());
        let (at_press, at_drag) = (layout.clone(), layout);
        let letter = |layout: &TextLayout, at| match layout.index_for_position(at) {
            Ok(i) | Err(i) => i,
        };
        div()
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                let at = letter(&at_press, event.position);
                let lines = pressed.lines.clone();
                let word = match event.click_count {
                    2 => word_at(&lines.borrow()[line], at),
                    3 => 0..lines.borrow()[line].len(),
                    _ => at..at,
                };
                Selection::change(cx, |selection| {
                    *selection = Selection {
                        area: pressed.name.clone(),
                        lines,
                        from: (line, word.start),
                        to: (line, word.end),
                        dragging: event.click_count == 1,
                        menu: None,
                    };
                });
            })
            .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
                let Some(selection) = cx.try_global::<Selection>() else {
                    return;
                };
                if !selection.dragging || selection.area != dragged.name {
                    return;
                }
                // Released where no text heard it.
                if event.pressed_button != Some(MouseButton::Left) {
                    Selection::change(cx, |selection| selection.dragging = false);
                    return;
                }
                let to = (line, letter(&at_drag, event.position));
                if selection.to != to {
                    Selection::change(cx, |selection| selection.to = to);
                }
            })
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                if Selection::area(cx) == asked.name && !Selection::text(cx).is_empty() {
                    let at = event.position;
                    Selection::change(cx, |selection| selection.menu = Some(at));
                    cx.stop_propagation();
                }
            })
    }
}

/// The word around a byte, for a double click: a name with its dots, or a run of spaces or
/// signs.
fn word_at(line: &str, at: usize) -> Range<usize> {
    let kind = |c: char| match c {
        c if c.is_alphanumeric() || c == '_' || c == '.' => 0,
        c if c.is_whitespace() => 1,
        _ => 2,
    };
    let at = at.min(line.len());
    let Some(here) = line[at..].chars().next().map(kind) else {
        return at..at;
    };
    let before = line[..at].chars().rev().take_while(|c| kind(*c) == here);
    let after = line[at..].chars().take_while(|c| kind(*c) == here);
    at - before.map(char::len_utf8).sum::<usize>()..at + after.map(char::len_utf8).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_takes_a_whole_name() {
        let line = "der(R.p.v) = \u{3b1}1";
        assert_eq!(&line[word_at(line, 6)], "R.p.v");
        assert_eq!(&line[word_at(line, 3)], "(");
        assert_eq!(&line[word_at(line, 13)], "\u{3b1}1");
        assert_eq!(word_at(line, 99), line.len()..line.len());
    }

    /// Dragged either way, over lines between and to the ends of short ones.
    #[test]
    fn a_selection_is_the_text_between_its_ends() {
        let mut selection = Selection {
            from: (2, 3),
            to: (0, 2),
            ..Default::default()
        };
        assert_eq!(selection.within(0, 5), 2..5);
        assert_eq!(selection.within(1, 4), 0..4);
        assert_eq!(selection.within(2, 2), 0..2, "shorter than where it ended");
        assert!(selection.within(3, 9).is_empty());
        selection.from = (0, 2);
        assert!((0..4).all(|i| selection.within(i, 9).is_empty()), "a click");
    }
}
