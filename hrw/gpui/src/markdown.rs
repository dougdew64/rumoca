//! **A Markdown note, drawn.** `pulldown-cmark` turns the text into events (a paragraph
//! begins, here is some text, it ends); [`parse`] gathers them into [`Block`]s once, and
//! [`Note`] draws those. A link is an event to the window, which knows where links lead.

use std::ops::Range;

use gpui::{
    Context, EventEmitter, FontStyle, FontWeight, HighlightStyle, InteractiveText, Render,
    SharedString, StyledText, UnderlineStyle, Window, div, prelude::*, px, rgb,
};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::selection::Area;
use crate::theme;

/// A note, as a place text is selected in.
pub const NOTE_AREA: &str = "note";

/// Text with its styles, and the parts of it that are links.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Rich {
    pub text: String,
    styles: Vec<(Range<usize>, Style)>,
    pub links: Vec<(Range<usize>, String)>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    link: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// 1 is the largest.
    Heading(usize, Rich),
    Paragraph(Rich),
    /// How deep the list is, from 1, and the bullet or the number.
    Item(usize, String, Rich),
    Quote(Rich),
    Code(String),
    /// Rows of cells; the first is the heading.
    Table(Vec<Vec<Rich>>),
    Rule,
}

/// The blocks of a note, in order.
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut rich = Rich::default();
    let mut style = Style::default();
    let mut link: Option<(usize, String)> = None;
    // For each open list, the next number, or none when it has bullets.
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut marker: Option<String> = None;
    let (mut quoted, mut code, mut heading) = (false, false, 0);
    let mut table: Vec<Vec<Rich>> = Vec::new();
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        // The text so far, as whatever kind of block it is in.
        let mut close = |rich: &mut Rich, marker: &mut Option<String>, lists: &[Option<u64>]| {
            let rich = std::mem::take(rich);
            if rich.text.trim().is_empty() {
                return;
            }
            blocks.push(match marker.take() {
                Some(marker) => Block::Item(lists.len().max(1), marker, rich),
                // A second paragraph of an item stands under the first.
                None if !lists.is_empty() => Block::Item(lists.len(), String::new(), rich),
                None if quoted => Block::Quote(rich),
                None => Block::Paragraph(rich),
            });
        };
        match event {
            Event::Start(Tag::Heading { level, .. }) => heading = level_of(level),
            Event::End(TagEnd::Heading(_)) => {
                blocks.push(Block::Heading(heading, std::mem::take(&mut rich)));
            }
            Event::Start(Tag::List(first)) => {
                close(&mut rich, &mut marker, &lists); // a list inside an item
                lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                marker = Some(match lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1)
                    }
                    _ => "\u{2022}".to_owned(),
                });
            }
            Event::End(TagEnd::Item | TagEnd::Paragraph) => close(&mut rich, &mut marker, &lists),
            Event::Start(Tag::BlockQuote(_)) => quoted = true,
            Event::End(TagEnd::BlockQuote(_)) => quoted = false,
            Event::Start(Tag::CodeBlock(_)) => {
                close(&mut rich, &mut marker, &lists);
                code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                code = false;
                let text = std::mem::take(&mut rich).text;
                blocks.push(Block::Code(text.trim_end().to_owned()));
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => table.push(Vec::new()),
            Event::End(TagEnd::TableCell) => {
                if let Some(row) = table.last_mut() {
                    row.push(std::mem::take(&mut rich));
                }
            }
            Event::End(TagEnd::Table) => blocks.push(Block::Table(std::mem::take(&mut table))),
            Event::Start(Tag::Strong) => style.bold = true,
            Event::End(TagEnd::Strong) => style.bold = false,
            Event::Start(Tag::Emphasis) => style.italic = true,
            Event::End(TagEnd::Emphasis) => style.italic = false,
            Event::Start(Tag::Link { dest_url, .. }) => {
                style.link = true;
                link = Some((rich.text.len(), dest_url.into_string()));
            }
            Event::End(TagEnd::Link) => {
                style.link = false;
                if let Some((from, to)) = link.take() {
                    rich.links.push((from..rich.text.len(), to));
                }
            }
            Event::Text(text) if code => rich.text.push_str(&text),
            Event::Text(text) => rich.push(&text, style),
            Event::Code(text) => rich.push(
                &text,
                Style {
                    code: true,
                    ..style
                },
            ),
            Event::SoftBreak => rich.push(" ", style),
            Event::HardBreak => rich.push("\n", style),
            Event::Rule => blocks.push(Block::Rule),
            // What is not drawn specially is shown as it was written.
            Event::Html(text) | Event::InlineHtml(text) if !text.starts_with("<!--") => {
                rich.push(&text, style);
            }
            _ => {}
        }
    }
    blocks
}

fn level_of(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        _ => 3,
    }
}

impl Rich {
    fn push(&mut self, text: &str, style: Style) {
        let from = self.text.len();
        self.text.push_str(text);
        if style != Style::default() {
            self.styles.push((from..self.text.len(), style));
        }
    }
}

/// A link in the note was clicked: where it leads, as written.
pub struct LinkClicked(pub String);

impl EventEmitter<LinkClicked> for Note {}

/// A note on screen.
pub struct Note {
    blocks: Vec<Block>,
    /// Made anew with each drawing: its lines are the texts, in order.
    area: Area,
    /// The area's name. **Two notes on screen at once need two names**: a selection is a
    /// place in a named area (line, byte), so notes sharing a name share their lines, and
    /// a drag in one lit the same lines in the others (Doug, 2026-12-23, in a walk's
    /// three sections).
    area_name: SharedString,
    /// As tall as its text, in something that scrolls for it; otherwise it fills the
    /// space it is given and scrolls itself.
    fitted: bool,
    /// The blocks drawn with a bar beside them, as new ([`Note::marked_against`]).
    changed: Vec<usize>,
}

/// **The bar beside what an edit changed**, drawn in the margin so the text does not move.
pub fn changed_bar(whole: gpui::Div) -> gpui::Div {
    whole.relative().child(
        div()
            .debug_selector(|| "changed".into())
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(-8.0))
            .w(px(3.0))
            .bg(rgb(theme::CODE)),
    )
}

impl Note {
    pub fn new(markdown: &str) -> Self {
        Self {
            blocks: parse(markdown),
            area: Area::new(NOTE_AREA),
            area_name: NOTE_AREA.into(),
            fitted: false,
            changed: Vec::new(),
        }
    }

    /// The same note, with a bar beside every block that is not among `earlier`: what an
    /// edit wrote. A rule says nothing, so it is never marked.
    #[must_use]
    pub fn marked_against(mut self, earlier: &[Block]) -> Self {
        self.changed = (0..self.blocks.len())
            .filter(|&i| self.blocks[i] != Block::Rule && !earlier.contains(&self.blocks[i]))
            .collect();
        self
    }

    /// The blocks marked as changed, for tests.
    pub fn changed(&self) -> &[usize] {
        &self.changed
    }

    /// The same note, selecting in an area of its own (`area_name`).
    #[must_use]
    pub fn named(mut self, area: impl Into<SharedString>) -> Self {
        self.area_name = area.into();
        self.area = Area::new(self.area_name.clone());
        self
    }

    /// A note as tall as its text, for a place that holds more than one note and scrolls
    /// them together (a walk-through's prose and its *Why*).
    #[must_use]
    pub fn fitted(mut self) -> Self {
        self.fitted = true;
        self
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    fn rich(&self, rich: &Rich, cx: &mut Context<Self>) -> gpui::Div {
        let styles: Vec<_> = rich
            .styles
            .iter()
            .map(|(r, s)| (r.clone(), s.draw()))
            .collect();
        let words = SharedString::from(rich.text.clone());
        let line = self.area.push(words.clone());
        let text = StyledText::new(words).with_highlights(self.area.marked(line, styles, cx));
        let holding = self.area.holding(line, text.layout().clone());
        let (ranges, targets): (Vec<_>, Vec<_>) = rich.links.iter().cloned().unzip();
        let this = cx.entity();
        let text =
            InteractiveText::new(("text", line), text).on_click(ranges, move |which, _, cx| {
                let target = targets[which].clone();
                this.update(cx, |_, cx| cx.emit(LinkClicked(target)));
            });
        holding.child(text)
    }

    fn block(&self, i: usize, cx: &mut Context<Self>) -> gpui::Div {
        let whole = div().w_full().min_w_0();
        match &self.blocks[i] {
            Block::Heading(level, rich) => whole
                .pt_2()
                .text_size(theme::size(match level {
                    1 => 20.0,
                    2 => 17.0,
                    _ => 15.0,
                }))
                .font_weight(FontWeight::BOLD)
                .child(self.rich(rich, cx)),
            Block::Paragraph(rich) => whole.child(self.rich(rich, cx)),
            Block::Quote(rich) => whole
                .pl_3()
                .border_l_2()
                .border_color(rgb(theme::HOVER))
                .text_color(rgb(theme::WEAK))
                .child(self.rich(rich, cx)),
            Block::Item(depth, marker, rich) => whole
                .flex()
                .pl(theme::size(16.0 * (*depth as f32 - 1.0)))
                .child(
                    div()
                        .w(theme::size(22.0))
                        .flex_none()
                        .text_color(rgb(theme::WEAK))
                        .child(marker.clone()),
                )
                .child(div().flex_1().min_w_0().child(self.rich(rich, cx))),
            Block::Code(text) => whole
                .p_2()
                .rounded_md()
                .bg(rgb(theme::BACKGROUND))
                .font_family(theme::MONO)
                .text_size(theme::size(13.0))
                .child(self.area.words(text.clone(), cx)),
            Block::Table(rows) => {
                // GPUI has no table layout: a row is a flex row. So each column gets a
                // fixed width from its longest text (`column_widths`), the same in every
                // row so the columns line up; a table wider than the note scrolls
                // sideways instead of squeezing its cells.
                let widths = column_widths(rows);
                let total: usize = widths.iter().sum();
                let table = div()
                    .id(("table", i))
                    .w_full()
                    .overflow_x_scroll()
                    .children(rows.iter().enumerate().map(|(r, row)| {
                        div()
                            .flex()
                            .w(theme::size(CHAR_WIDTH * total as f32))
                            .py_1()
                            .border_b_1()
                            .border_color(rgb(theme::LINE))
                            .when(r == 0, |d| d.font_weight(FontWeight::BOLD))
                            .children(row.iter().enumerate().map(|(c, cell)| {
                                let chars = widths.get(c).copied().unwrap_or(1);
                                div()
                                    .flex_none()
                                    .w(theme::size(CHAR_WIDTH * chars as f32))
                                    .pr_2()
                                    .child(self.rich(cell, cx))
                            }))
                    }));
                whole.child(table)
            }
            Block::Rule => whole.h(px(1.0)).my_2().bg(rgb(theme::LINE)),
        }
    }
}

/// About how wide one character of a note's text is, in pixels before scaling: a little
/// over the average for the 14-pixel face, so a column's text fits its width.
const CHAR_WIDTH: f32 = 8.5;

/// **How wide each column of a table is, in characters**: its longest text, heading
/// included, plus three for the space before the next column. A column of prose stops
/// at forty characters and wraps there, so a purpose note's table of sentences stays
/// readable; a column of names and numbers is never that wide, and never wraps.
pub fn column_widths(rows: &[Vec<Rich>]) -> Vec<usize> {
    const PADDING: usize = 3;
    const WIDEST: usize = 40;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut longest = vec![1usize; columns];
    for row in rows {
        for (c, cell) in row.iter().enumerate() {
            longest[c] = longest[c].max(cell.text.chars().count());
        }
    }
    longest.iter().map(|&n| n.min(WIDEST) + PADDING).collect()
}

impl Style {
    fn draw(self) -> HighlightStyle {
        let colour = if self.link {
            Some(theme::QUOTED)
        } else {
            // Bold is brighter too: not every system has a bold face of this font.
            let bright = self.bold.then_some(0xffffff);
            self.code.then_some(theme::CODE).or(bright)
        };
        HighlightStyle {
            color: colour.map(|c| rgb(c).into()),
            font_weight: self.bold.then_some(FontWeight::BOLD),
            font_style: self.italic.then_some(FontStyle::Italic),
            underline: self.link.then(|| UnderlineStyle {
                thickness: px(1.0),
                ..Default::default()
            }),
            ..Default::default()
        }
    }
}

impl Render for Note {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.area = Area::new(self.area_name.clone());
        let blocks: Vec<_> = (0..self.blocks.len())
            .map(|i| {
                self.block(i, cx)
                    .when(self.changed.contains(&i), changed_bar)
            })
            .collect();
        let note = div().debug_selector(|| "note".into());
        let note = if self.fitted {
            note.w_full().py_1()
        } else {
            note.size_full().p_3()
        };
        note.id("note")
            .when(!self.fitted, |note| note.overflow_y_scroll())
            .flex()
            .flex_col()
            .gap_2()
            .text_size(theme::size(14.0))
            // A block keeps its height; the note scrolls.
            .children(blocks.into_iter().map(|block| block.flex_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Why\n\nIt **ends** in `C.v`,\nsee [the trace](trace/).\n\n\
        - one\n- two\n  - inside\n\n1. first\n2. second\n\n> said\n\n```\ncode `x`\n```\n\n\
        | a | b |\n|---|---|\n| 1 | **2** |\n\n---\n";

    #[test]
    fn a_note_becomes_its_blocks() {
        let blocks = parse(NOTE);
        let told: Vec<String> = blocks
            .iter()
            .map(|b| match b {
                Block::Heading(n, r) => format!("h{n} {}", r.text),
                Block::Paragraph(r) => format!("p {}", r.text),
                Block::Item(n, m, r) => format!("{n}{m} {}", r.text),
                Block::Quote(r) => format!("q {}", r.text),
                Block::Code(t) => format!("c {t}"),
                Block::Table(rows) => format!("t {}x{}", rows.len(), rows[0].len()),
                Block::Rule => "-".to_owned(),
            })
            .collect();
        assert_eq!(
            told,
            [
                "h1 Why",
                "p It ends in C.v, see the trace.",
                "1\u{2022} one",
                "1\u{2022} two",
                "2\u{2022} inside",
                "11. first",
                "12. second",
                "q said",
                "c code `x`",
                "t 2x2",
                "-",
            ]
        );
        let Block::Paragraph(rich) = &blocks[1] else {
            panic!("a paragraph");
        };
        let (range, target) = &rich.links[0];
        assert_eq!(
            (&rich.text[range.clone()], target.as_str()),
            ("the trace", "trace/")
        );
        let bold = rich.styles.iter().find(|(_, s)| s.bold).expect("bold");
        assert_eq!(&rich.text[bold.0.clone()], "ends");
    }

    /// A column is as wide as its longest text, heading included, plus its padding.
    #[test]
    fn a_tables_columns_are_as_wide_as_their_text() {
        let Block::Table(rows) = &parse("| File | n |\n|---|---|\n| Rbmk.mo (opened) | 7 |\n")[0]
        else {
            panic!("a table");
        };
        assert_eq!(column_widths(rows), vec![16 + 3, 1 + 3]);
        let long = format!("| a |\n|---|\n| {} |\n", "word ".repeat(30));
        let Block::Table(rows) = &parse(&long)[0] else {
            panic!("a table");
        };
        assert_eq!(column_widths(rows), vec![40 + 3], "prose wraps at forty");
    }

    /// Every purpose note there is, and none of its words lost.
    #[test]
    fn every_purpose_note_is_read_whole() {
        let mut read = 0;
        for model in std::fs::read_dir(hrw::models::NOTEBOOK).expect("the notebook") {
            let file = model.expect("an entry").path().join("purpose.md");
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            read += 1;
            let blocks = format!("{:?}", parse(&text));
            for word in text.split(|c: char| !c.is_alphanumeric()) {
                // A link's target, a comment, and a code block's language are not shown.
                let link = text.contains(&format!("{word}]("))
                    || text.contains("<!--")
                    || text.contains(&format!("```{word}\n"));
                assert!(link || blocks.contains(word), "{}: {word}", file.display());
            }
        }
        assert!(read > 20, "{read} notes");
    }

    /// **A link that names a line by its text keeps the whole of it**, brackets and `&&`
    /// included (`hrw://src/…#line:…`, 2026-12-28).
    #[test]
    fn a_link_to_a_line_of_code_is_drawn_whole() {
        for line in ["while(true)", "if(!pinned_high&&!pinned_low)"] {
            let to = format!("hrw://src/a/main.cpp#line:{line}");
            let blocks = parse(&format!("Round [the `loop`]({to}) again."));
            let [Block::Paragraph(rich)] = &blocks[..] else {
                panic!("{blocks:?}");
            };
            assert_eq!(rich.text, "Round the loop again.");
            assert_eq!(rich.links, [(6..14, to)]);
        }
    }
}
