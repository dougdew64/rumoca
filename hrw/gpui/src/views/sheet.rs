//! DAE → Equations: every equation of the DAE by what made it, and every variable by its
//! kind (`hrw::equation_sheet_view`). A click on an equation shows what it was made from
//! and lights the source lines it was written on.

use std::collections::HashSet;

use gpui::{ListAlignment, ListState, Window, div, list, px, rgb};

use super::*;
use crate::widgets::tip;

struct Equation {
    index: usize,
    code: Code,
    hover: String,
    source_lines: Vec<u32>,
    origin: Option<String>,
    /// The flat equation it was made from, by row.
    flat: Option<(usize, Code)>,
    indented: bool,
}

struct Variable {
    name: String,
    cells: [String; 4],
    why: Option<String>,
}

/// One row of the sheet, from top to bottom.
enum Row {
    /// Text, how it is set, and whether it belongs under a family of equations.
    Title(String, bool),
    Note(String, bool),
    Equation(Equation),
    Columns(Vec<String>, String),
    Variable(Variable),
}

pub struct Sheet {
    rows: Vec<Row>,
    flat_link: String,
    links: Vec<(u32, String, Vec<usize>)>,
    selected: Option<usize>,
    /// The equations written on the source line that was clicked.
    lit: HashSet<usize>,
    followed: Option<String>,
    list: ListState,
}

impl Sheet {
    pub fn new(sheet: &Value) -> Option<Self> {
        sheet.as_object()?;
        let mut rows = vec![Row::Title(text(&sheet["header"]), false)];
        rows.extend(
            sheet["extras"]
                .as_str()
                .map(|t| Row::Note(t.to_owned(), false)),
        );
        rows.push(Row::Note(text(&sheet["hint"]), false));
        for group in items(&sheet["groups"]) {
            if let Some(family) = group["family"].as_str() {
                rows.push(Row::Title(family.to_owned(), false));
                rows.push(Row::Note(text(&group["family_note"]), false));
            }
            let indented = group["in_family"] == true;
            rows.push(Row::Title(text(&group["label"]), indented));
            rows.push(Row::Note(text(&group["description"]), indented));
            rows.extend(items(&group["equations"]).iter().map(|eq| {
                Row::Equation(Equation {
                    index: number(&eq["index"]),
                    code: Code::new(eq),
                    hover: text(&eq["hover"]),
                    source_lines: items(&eq["source_lines"])
                        .iter()
                        .map(|l| number(l) as u32)
                        .collect(),
                    origin: eq["origin"].as_str().map(str::to_owned),
                    flat: eq["flat"]
                        .is_object()
                        .then(|| (number(&eq["flat"]["row"]), Code::new(&eq["flat"]))),
                    indented,
                })
            }));
        }
        rows.push(Row::Title(text(&sheet["variables_heading"]), false));
        rows.push(Row::Columns(
            strings(&sheet["columns"]),
            text(&sheet["why_hover"]),
        ));
        rows.extend(items(&sheet["variables"]).iter().map(|v| {
            Row::Variable(Variable {
                name: text(&v["name"]),
                cells: ["kind", "why", "start", "unit"].map(|key| text(&v[key])),
                why: v["kind_hover"].as_str().map(str::to_owned),
            })
        }));
        let links = items(&sheet["line_links"])
            .iter()
            .map(|l| {
                let equations = items(&l["equations"]).iter().map(number).collect();
                (number(&l["line"]) as u32, text(&l["title"]), equations)
            })
            .collect();
        Some(Self {
            list: ListState::new(rows.len(), ListAlignment::Top, px(400.0)),
            rows,
            flat_link: text(&sheet["flat_link"]),
            links,
            selected: None,
            lit: HashSet::new(),
            followed: None,
        })
    }

    fn position(&self, index: usize) -> Option<usize> {
        let is_it = |row: &Row| matches!(row, Row::Equation(eq) if eq.index == index);
        self.rows.iter().position(is_it)
    }

    /// Select an equation, or none.
    fn choose(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        // Both rows change height: what an equation was made from is drawn under it.
        for changed in [self.selected, index].into_iter().flatten() {
            if let Some(row) = self.position(changed) {
                self.list.remeasure_items(row..row + 1);
            }
        }
        self.selected = index;
        self.lit.clear();
        let lines = self.rows.iter().find_map(|row| match row {
            Row::Equation(eq) if Some(eq.index) == index => Some(eq.source_lines.clone()),
            _ => None,
        });
        cx.emit(ViewEvent::LightSource(lines.unwrap_or_default()));
        cx.notify();
    }

    /// The selected equation's index, and the lit ones.
    pub fn marked(&self) -> (Option<usize>, Vec<usize>) {
        let mut lit: Vec<usize> = self.lit.iter().copied().collect();
        lit.sort_unstable();
        (self.selected, lit)
    }

    fn equation(&self, i: usize, eq: &Equation, cx: &mut Context<Self>) -> gpui::AnyElement {
        let index = eq.index;
        let selected = self.selected == Some(index);
        let lit = self.lit.contains(&index);
        let line = div()
            .id(i)
            .debug_selector(move || format!("equation:{index}"))
            .px_2()
            .rounded_sm()
            .cursor_pointer()
            .font_family(theme::MONO)
            .map(|d| match (selected, lit) {
                (true, _) => d.bg(rgb(theme::SELECTED)),
                (false, true) => d.bg(theme::jump_fill()),
                _ => d.hover(|d| d.bg(rgb(theme::RAISED))),
            })
            .tooltip(tip(eq.hover.clone()))
            .on_click(cx.listener(move |this, _, _, cx| {
                let next = (this.selected != Some(index)).then_some(index);
                this.choose(next, cx);
            }))
            .child(eq.code.styled(self.followed.as_deref()));
        let made_from = selected.then(|| {
            div()
                .debug_selector(|| "made-from".into())
                .pl_6()
                .pb_2()
                .text_color(rgb(theme::WEAK))
                .children(eq.origin.clone())
                .children(eq.flat.as_ref().map(|(row, code)| {
                    let row = *row;
                    div()
                        .child(
                            div()
                                .font_family(theme::MONO)
                                .child(code.styled(self.followed.as_deref())),
                        )
                        .child(
                            crate::widgets::link("flat-equation", self.flat_link.clone()).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.emit(ViewEvent::ShowFlatEquation(row));
                                }),
                            ),
                        )
                }))
        });
        div()
            .px_3()
            .when(eq.indented, |d| d.pl_8())
            .child(line)
            .children(made_from)
            .into_any_element()
    }

    fn row(&mut self, i: usize, _: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let set_in = |indented: bool| theme::size(if indented { 32.0 } else { 12.0 });
        match &self.rows[i] {
            Row::Title(title, indented) => div()
                .pl(set_in(*indented))
                .pt_3()
                .text_size(theme::size(16.0))
                .child(title.clone())
                .into_any_element(),
            Row::Note(note, indented) => div()
                .pl(set_in(*indented))
                .pr_3()
                .pb_1()
                .text_color(rgb(theme::WEAK))
                .child(note.clone())
                .into_any_element(),
            Row::Equation(eq) => self.equation(i, eq, cx),
            Row::Columns(names, why) => {
                let names = names.clone();
                let why = why.clone();
                columns(names.into_iter().enumerate().map(|(i, name)| {
                    div()
                        .id(i)
                        .when(i == 2, |d| d.tooltip(tip(why.clone())))
                        .text_color(rgb(theme::WEAK))
                        .child(name)
                        .into_any_element()
                }))
                .into_any_element()
            }
            Row::Variable(v) => {
                let name = v.name.clone();
                let followed = self.followed.as_deref() == Some(&v.name);
                let cell = |j: usize, t: &String| {
                    div()
                        .id(j + 1)
                        .when_some(v.why.clone().filter(|_| j < 2), |d, why| {
                            d.tooltip(tip(why))
                        })
                        .when(j == 1, |d| {
                            d.font_family(theme::MONO).text_color(rgb(theme::WEAK))
                        })
                        .child(t.clone())
                        .into_any_element()
                };
                let named = crate::widgets::link("name", v.name.clone())
                    .debug_selector({
                        let name = v.name.clone();
                        move || format!("variable:{name}")
                    })
                    .font_family(theme::MONO)
                    .when(followed, |d| {
                        d.bg(theme::tracked_fill()).text_color(theme::followed())
                    })
                    .tooltip(tip(format!("Follow {name}")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ViewEvent::Follow(name.clone()));
                    }))
                    .into_any_element();
                let cells = v.cells.iter().enumerate().map(|(j, t)| cell(j, t));
                columns(std::iter::once(named).chain(cells))
                    .id(i)
                    .into_any_element()
            }
        }
    }
}

/// Five cells side by side. The widths are shares of the row, so the columns line up from
/// row to row without any row knowing the others.
fn columns(cells: impl Iterator<Item = gpui::AnyElement>) -> gpui::Div {
    const SHARES: [f32; 5] = [0.34, 0.16, 0.28, 0.12, 0.10];
    div()
        .w_full()
        .px_3()
        .flex()
        .children(cells.zip(SHARES).map(|(cell, share)| {
            div()
                .w(gpui::relative(share))
                .flex_none()
                .min_w_0()
                .overflow_hidden()
                .pr_2()
                .child(cell)
        }))
}

impl EventEmitter<ViewEvent> for Sheet {}

impl StageView for Sheet {
    fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        self.followed = name.map(str::to_owned);
        cx.notify();
    }

    fn aim(&mut self, equation: usize, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.position(equation) else {
            return false;
        };
        self.choose(Some(equation), cx);
        self.list.scroll_to_reveal_item(row);
        true
    }

    fn source_links(&self) -> Vec<(u32, String)> {
        self.links
            .iter()
            .map(|(line, title, _)| (*line, title.clone()))
            .collect()
    }

    fn open_source_line(&mut self, line: u32, cx: &mut Context<Self>) {
        let Some((_, _, equations)) = self.links.iter().find(|(l, ..)| *l == line) else {
            return;
        };
        let equations = equations.clone();
        self.choose(None, cx);
        if let Some(row) = equations.first().and_then(|e| self.position(*e)) {
            self.list.scroll_to_reveal_item(row);
        }
        self.lit = equations.into_iter().collect();
        cx.emit(ViewEvent::LightSource(vec![line]));
    }
}

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = cx.processor(|this, i: usize, window, cx| this.row(i, window, cx));
        div()
            .debug_selector(|| "sheet".into())
            .size_full()
            .text_size(theme::size(14.0))
            .child(list(self.list.clone(), move |i, window, cx| row(i, window, cx)).size_full())
    }
}
