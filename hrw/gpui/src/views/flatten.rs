//! Flatten → Flat equations: on the left the tree Instantiate gives Flatten, on the right
//! the equations Flatten makes of it (`hrw::flatten_view`). A part of the tree lights the
//! equations that came from it; an equation from a `connect` lights its whole set, and the
//! `connect` lines in the source.

use std::collections::{HashMap, HashSet};

use gpui::{
    ListAlignment, ListState, UniformListScrollHandle, Window, div, list, px, rgb, uniform_list,
};

use super::*;
use crate::widgets::tip;

struct Equation {
    index: usize,
    code: Code,
    note: String,
    /// The connection set it came from.
    set: Option<usize>,
}

enum Row {
    Title(String),
    Group(String),
    Equation(Equation),
}

/// A component of the model, with the parts it has.
struct Part {
    name: String,
    path: String,
    kind: String,
    disabled: bool,
    /// The sentence about it, around the count that can be clicked.
    before: String,
    link: String,
    after: String,
    equations: Vec<usize>,
    children: Vec<Part>,
}

impl Part {
    fn new(v: &Value) -> Self {
        Self {
            name: text(&v["name"]),
            path: text(&v["path"]),
            kind: text(&v["type"]),
            disabled: v["disabled"] == true,
            before: text(&v["facts"]["before"]),
            link: text(&v["facts"]["link"]),
            after: text(&v["facts"]["after"]),
            equations: items(&v["flat_equations"]).iter().map(number).collect(),
            children: items(&v["children"]).iter().map(Self::new).collect(),
        }
    }

    /// The parts from this one down to the one at `path`, in order; `None` when there is
    /// no such part below this one.
    fn chain(&self, path: &str) -> Option<Vec<&Self>> {
        if self.path == path {
            return Some(vec![self]);
        }
        for child in &self.children {
            if let Some(mut below) = child.chain(path) {
                below.insert(0, self);
                return Some(below);
            }
        }
        None
    }

    /// The parts on display, each with its depth: this one, and those inside open ones.
    fn rows<'a>(&'a self, depth: usize, open: &HashSet<String>, out: &mut Vec<(usize, &'a Self)>) {
        out.push((depth, self));
        if open.contains(&self.path) {
            for child in &self.children {
                child.rows(depth + 1, open, out);
            }
        }
    }
}

/// A `connect` in the source: its line, and the sets it belongs to.
struct Connect {
    line: u32,
    sets: Vec<usize>,
}

pub struct FlatEquations {
    tree: Option<Part>,
    tree_title: String,
    tree_hint: String,
    rows: Vec<Row>,
    /// Where each equation is in `rows`, by its index.
    places: HashMap<usize, usize>,
    connects: Vec<Connect>,
    open: HashSet<String>,
    /// The part of the tree whose equations are lit.
    chosen: Option<String>,
    lit: HashSet<usize>,
    followed: Option<String>,
    /// The equations' rows, drawn by `list`. **`list` is `uniform_list` (see
    /// `tree_view.rs`) for rows of different heights**: a group's heading is shorter than
    /// an equation, and a long equation wraps. It still draws only the rows on screen, but
    /// it must measure each row to know where the next one goes, and the `ListState`
    /// remembers those heights and where the list is scrolled to. The view keeps it, so
    /// the place survives a redraw; `remeasure_items` is how a row says it changed height.
    list: ListState,
    tree_scroll: UniformListScrollHandle,
}

impl FlatEquations {
    pub fn new(view: &Value) -> Self {
        let mut rows = vec![Row::Title(text(&view["title"]))];
        for group in items(&view["groups"]) {
            let made: Vec<&Value> = items(&view["equations"])
                .iter()
                .filter(|e| e["origin"] == group[0])
                .collect();
            if made.is_empty() {
                continue;
            }
            rows.push(Row::Group(format!("{} ({})", text(&group[1]), made.len())));
            rows.extend(made.into_iter().map(|e| {
                Row::Equation(Equation {
                    index: number(&e["index"]),
                    code: Code::new(e),
                    note: text(&e["note"]),
                    set: e["set"].as_u64().map(|s| s as usize),
                })
            }));
        }
        let place = |(i, row): (usize, &Row)| match row {
            Row::Equation(eq) => Some((eq.index, i)),
            _ => None,
        };
        let connects = items(&view["connects"])
            .iter()
            .map(|c| Connect {
                line: number(&c["line"]) as u32,
                sets: items(&c["sets"]).iter().map(number).collect(),
            })
            .filter(|c| !c.sets.is_empty())
            .collect();
        Self {
            tree: view["tree"].is_object().then(|| Part::new(&view["tree"])),
            tree_title: text(&view["hints"]["tree_title"]),
            tree_hint: text(&view["hints"]["tree"]),
            places: rows.iter().enumerate().filter_map(place).collect(),
            list: ListState::new(rows.len(), ListAlignment::Top, px(400.0)),
            rows,
            connects,
            // The root's path is empty; it opens by itself.
            open: HashSet::from([String::new()]),
            chosen: None,
            lit: HashSet::new(),
            followed: None,
            tree_scroll: UniformListScrollHandle::new(),
        }
    }

    /// The lit equations, in order.
    pub fn lit(&self) -> Vec<usize> {
        let mut lit: Vec<usize> = self.lit.iter().copied().collect();
        lit.sort_unstable();
        lit
    }

    fn light(&mut self, equations: impl IntoIterator<Item = usize>, cx: &mut Context<Self>) {
        self.lit = equations.into_iter().collect();
        let first = self.lit.iter().filter_map(|e| self.places.get(e)).min();
        if let Some(row) = first {
            self.list.scroll_to_reveal_item(*row);
        }
        cx.notify();
    }

    /// Every equation that came from these connection sets.
    fn of_sets(&self, sets: &[usize]) -> Vec<usize> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                Row::Equation(eq) if eq.set.is_some_and(|s| sets.contains(&s)) => Some(eq.index),
                _ => None,
            })
            .collect()
    }

    fn light_set(&mut self, set: usize, cx: &mut Context<Self>) {
        self.chosen = None;
        let lines = self.connects.iter().filter(|c| c.sets.contains(&set));
        cx.emit(ViewEvent::LightSource(lines.map(|c| c.line).collect()));
        self.lit = self.of_sets(&[set]).into_iter().collect();
        cx.notify();
    }

    fn equation_row(&mut self, i: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        match &self.rows[i] {
            Row::Title(title) => div()
                .px_3()
                .pt_2()
                .text_size(theme::size(16.0))
                .child(title.clone())
                .into_any_element(),
            Row::Group(title) => div()
                .px_3()
                .pt_3()
                .pb_1()
                .text_color(rgb(theme::WEAK))
                .child(title.clone())
                .into_any_element(),
            Row::Equation(eq) => {
                let (index, set) = (eq.index, eq.set);
                div()
                    .id(i)
                    .debug_selector(move || format!("flat:{index}"))
                    .w_full()
                    .px_3()
                    .flex()
                    .gap_3()
                    .when(self.lit.contains(&index), |d| d.bg(theme::jump_fill()))
                    .when_some(set, |d, set| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::RAISED)))
                            .on_click(cx.listener(move |this, _, _, cx| this.light_set(set, cx)))
                    })
                    .child(
                        div()
                            .w(theme::size(32.0))
                            .flex_none()
                            .text_right()
                            .text_color(rgb(theme::WEAK))
                            .child(index.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(theme::MONO)
                            .child(eq.code.styled(self.followed.as_deref())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .max_w(gpui::relative(0.35))
                            .truncate()
                            .text_color(rgb(theme::WEAK))
                            .child(eq.note.clone()),
                    )
                    .into_any_element()
            }
        }
    }

    fn part_row(
        &self,
        i: usize,
        depth: usize,
        part: &Part,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (path, opens) = (part.path.clone(), !part.children.is_empty());
        let open = self.open.contains(&path);
        let chosen = self.chosen.as_deref() == Some(&path);
        let equations = part.equations.clone();
        let selector = format!("part:{path}");
        let toggled = path.clone();
        let count = crate::widgets::link("count", part.link.clone())
            .debug_selector({
                let path = path.clone();
                move || format!("count:{path}")
            })
            .tooltip(tip(
                "Light the equations Flatten made from this part of the tree",
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.chosen = Some(path.clone());
                cx.emit(ViewEvent::LightSource(Vec::new()));
                this.light(equations.clone(), cx);
            }));
        div()
            .id(i)
            .debug_selector(move || selector)
            .min_w_full()
            .pl(theme::size(8.0 + 18.0 * depth as f32))
            .pr_3()
            .flex()
            .gap_2()
            .whitespace_nowrap()
            .when(chosen, |d| d.bg(rgb(theme::SELECTED)))
            .when(opens, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.open.remove(&toggled) {
                            this.open.insert(toggled.clone());
                        }
                        cx.notify();
                    }))
            })
            .child(
                div()
                    .w(theme::size(12.0))
                    .flex_none()
                    .text_color(rgb(theme::WEAK))
                    .child(match (opens, open) {
                        (false, _) => "",
                        (true, true) => "\u{25be}",
                        (true, false) => "\u{25b8}",
                    }),
            )
            .child(
                div()
                    .font_family(theme::MONO)
                    .when(part.disabled, |d| d.line_through())
                    .child(part.name.clone()),
            )
            .child(class_name(&part.kind))
            .child(
                div()
                    .flex()
                    .text_color(rgb(theme::WEAK))
                    .child(part.before.clone())
                    .when(!part.link.is_empty(), |d| d.child(count))
                    .child(part.after.clone()),
            )
            .into_any_element()
    }

    fn tree(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let mut rows = Vec::new();
        self.tree.as_ref()?.rows(0, &self.open, &mut rows);
        let widest = (0..rows.len()).max_by_key(|i| {
            let (depth, p) = rows[*i];
            let said = p.before.len() + p.link.len() + p.after.len();
            2 * depth + p.name.len() + short(&p.kind).len() + said
        });
        let count = rows.len();
        Some(
            div()
                .debug_selector(|| "parts".into())
                .flex_1()
                .flex_basis(px(0.0))
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .border_r_1()
                .border_color(rgb(theme::LINE))
                .child(
                    div()
                        .id("tree-title")
                        .flex_none()
                        .px_3()
                        .pt_2()
                        .text_size(theme::size(16.0))
                        .tooltip(tip(self.tree_hint.clone()))
                        .child(self.tree_title.clone()),
                )
                .child(
                    div().flex_1().min_h_0().child(
                        uniform_list(
                            "parts",
                            count,
                            cx.processor(|this, range: Range<usize>, _, cx| {
                                let mut rows = Vec::new();
                                if let Some(tree) = &this.tree {
                                    tree.rows(0, &this.open, &mut rows);
                                }
                                range
                                    .filter_map(|i| {
                                        let (depth, part) = rows.get(i)?;
                                        Some(this.part_row(i, *depth, part, cx))
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .track_scroll(&self.tree_scroll)
                        .with_width_from_item(widest)
                        .with_horizontal_sizing_behavior(
                            gpui::ListHorizontalSizingBehavior::Unconstrained,
                        )
                        .size_full(),
                    ),
                ),
        )
    }
}

impl EventEmitter<ViewEvent> for FlatEquations {}

impl StageView for FlatEquations {
    fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        self.followed = name.map(str::to_owned);
        cx.notify();
    }

    fn source_links(&self) -> Vec<(u32, String)> {
        let title = "Light the equations of the connection set(s) this connect belongs to";
        let link = |c: &Connect| (c.line, title.to_owned());
        self.connects.iter().map(link).collect()
    }

    fn open_source_line(&mut self, line: u32, cx: &mut Context<Self>) {
        let on_line = self.connects.iter().filter(|c| c.line == line);
        let sets: Vec<usize> = on_line.flat_map(|c| c.sets.clone()).collect();
        self.chosen = None;
        self.light(self.of_sets(&sets), cx);
        cx.emit(ViewEvent::LightSource(vec![line]));
    }

    fn show_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.chosen = None;
        self.light([row], cx);
    }

    /// A walk's tree stop, as the report's page does it (`_revealTree`): every branch
    /// from the root down to the part is open and every other branch closed, so the stop
    /// shows the tree's shape around its own part; the part is chosen, and its equations
    /// are lit as a click on its count would light them.
    fn reveal_part(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let Some(chain) = self.tree.as_ref().and_then(|tree| tree.chain(path)) else {
            return false;
        };
        let open: HashSet<String> = chain.iter().map(|part| part.path.clone()).collect();
        let equations = chain.last().map(|part| part.equations.clone());
        self.open = open;
        self.chosen = Some(path.to_owned());
        let mut rows = Vec::new();
        if let Some(tree) = &self.tree {
            tree.rows(0, &self.open, &mut rows);
        }
        if let Some(row) = rows.iter().position(|(_, part)| part.path == path) {
            self.tree_scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Center);
        }
        self.light(equations.unwrap_or_default(), cx);
        true
    }
}

impl Render for FlatEquations {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = cx.processor(|this, i: usize, _, cx| this.equation_row(i, cx));
        div()
            .debug_selector(|| "flat-equations".into())
            .size_full()
            .flex()
            .text_size(theme::size(14.0))
            .children(self.tree(cx))
            .child(div().flex_1().flex_basis(px(0.0)).min_w_0().h_full().child(
                list(self.list.clone(), move |i, window, cx| row(i, window, cx)).size_full(),
            ))
    }
}
