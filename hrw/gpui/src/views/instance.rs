//! Instantiate → the instances it made: on the left the tree of declarations, on the right
//! a card for the one chosen, with the class body made for it (`hrw::instance_view`).
//! Every name in a card that has a card of its own is a link to it.

use std::collections::HashSet;

use gpui::{
    AnyElement, ScrollHandle, ScrollStrategy, UniformListScrollHandle, Window, div, px, rgb,
    uniform_list,
};

use super::*;
use crate::widgets::tip;

/// What can be chosen: the model itself, or one component instance by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chosen {
    Root,
    Component(u64),
}

/// One row of the tree.
enum Row {
    Root,
    Component {
        id: u64,
        depth: usize,
    },
    /// Declared, but its condition is false, so nothing was made.
    Disabled {
        name: String,
        depth: usize,
    },
}

pub struct Instances {
    view: Value,
    model: String,
    open: HashSet<Chosen>,
    chosen: Chosen,
    tree_scroll: UniformListScrollHandle,
    card_scroll: ScrollHandle,
}

impl Instances {
    pub fn new(view: &Value, model: &str) -> Self {
        Self {
            view: view.clone(),
            model: model.to_owned(),
            open: HashSet::from([Chosen::Root]),
            chosen: Chosen::Root,
            tree_scroll: UniformListScrollHandle::new(),
            card_scroll: ScrollHandle::new(),
        }
    }

    pub fn chosen(&self) -> Chosen {
        self.chosen
    }

    fn component(&self, id: u64) -> &Value {
        &self.view["components"][id.to_string()]
    }

    /// The class body made for a component, or for the model itself.
    fn class_of(&self, chosen: Chosen) -> &Value {
        let class = match chosen {
            Chosen::Root => self.view["root"].as_u64(),
            Chosen::Component(id) => self.component(id)["class"].as_u64(),
        };
        class.map_or(&Value::Null, |id| &self.view["classes"][id.to_string()])
    }

    fn opens(&self, chosen: Chosen) -> bool {
        let class = self.class_of(chosen);
        !items(&class["members"]).is_empty() || !items(&class["disabled"]).is_empty()
    }

    /// The component whose class body declares this one; `None` at the top.
    fn owner(&self, id: u64) -> Option<u64> {
        let class = self.component(id)["owner"].as_u64()?;
        self.view["classes"][class.to_string()]["owner"].as_u64()
    }

    /// From the model down to a component.
    fn chain(&self, id: u64) -> Vec<u64> {
        let mut chain = vec![id];
        while let Some(owner) = self.owner(chain[0]) {
            chain.insert(0, owner);
        }
        chain
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Root];
        self.rows_inside(Chosen::Root, 1, &mut rows);
        rows
    }

    fn rows_inside(&self, of: Chosen, depth: usize, rows: &mut Vec<Row>) {
        if !self.open.contains(&of) {
            return;
        }
        let class = self.class_of(of);
        for id in items(&class["members"]).iter().filter_map(Value::as_u64) {
            rows.push(Row::Component { id, depth });
            self.rows_inside(Chosen::Component(id), depth + 1, rows);
        }
        for path in strings(&class["disabled"]) {
            rows.push(Row::Disabled {
                name: last_name(&path),
                depth,
            });
        }
    }

    /// Show a component's card, and open the tree down to it.
    pub fn choose(&mut self, chosen: Chosen, cx: &mut Context<Self>) {
        if let Chosen::Component(id) = chosen {
            let chain = self.chain(id);
            let around = &chain[..chain.len() - 1];
            self.open.insert(Chosen::Root);
            self.open
                .extend(around.iter().map(|id| Chosen::Component(*id)));
        }
        self.chosen = chosen;
        let is_it = |row: &Row| match (row, chosen) {
            (Row::Root, Chosen::Root) => true,
            (Row::Component { id, .. }, Chosen::Component(wanted)) => *id == wanted,
            _ => false,
        };
        if let Some(i) = self.rows().iter().position(is_it) {
            self.tree_scroll.scroll_to_item(i, ScrollStrategy::Nearest);
        }
        self.card_scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// Choose a component by its path in the model, such as `R.p`.
    pub fn choose_path(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let found = self.view["components"].as_object().and_then(|all| {
            let found = all.values().find(|c| c["path"] == path)?;
            found["id"].as_u64()
        });
        if let Some(id) = found {
            self.choose(Chosen::Component(id), cx);
        }
        found.is_some()
    }

    // ---- The tree ----

    fn tree_row(&self, i: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let (chosen, depth, name, kind) = match row {
            Row::Disabled { name, depth } => {
                return div()
                    .pl(theme::size(26.0 + 18.0 * *depth as f32))
                    .flex()
                    .gap_2()
                    .whitespace_nowrap()
                    .text_color(rgb(theme::WEAK))
                    .child(
                        div()
                            .font_family(theme::MONO)
                            .line_through()
                            .child(name.clone()),
                    )
                    .child("disabled")
                    .into_any_element();
            }
            Row::Root => (Chosen::Root, 0, self.model.clone(), "the model".to_owned()),
            Row::Component { id, depth } => {
                let c = self.component(*id);
                (
                    Chosen::Component(*id),
                    *depth,
                    text(&c["name"]),
                    text(&c["type"]),
                )
            }
        };
        let equations = items(&self.class_of(chosen)["equations"]).len();
        let (opens, open) = (self.opens(chosen), self.open.contains(&chosen));
        let selector = match chosen {
            Chosen::Root => "instance:".to_owned(),
            Chosen::Component(id) => format!("instance:{}", text(&self.component(id)["path"])),
        };
        // The arrow opens; the rest of the row chooses.
        let arrow = div()
            .id("arrow")
            .debug_selector({
                let selector = selector.clone();
                move || format!("open-{selector}")
            })
            .w(theme::size(16.0))
            .flex_none()
            .text_color(rgb(theme::WEAK))
            .when(opens, |d| {
                d.child(if open { "\u{25be}" } else { "\u{25b8}" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.open.remove(&chosen) {
                            this.open.insert(chosen);
                        }
                        cx.notify();
                    }))
            });
        div()
            .id(i)
            .debug_selector(move || selector)
            .min_w_full()
            .pl(theme::size(8.0 + 18.0 * depth as f32))
            .pr_3()
            .flex()
            .gap_2()
            .whitespace_nowrap()
            .cursor_pointer()
            .map(|d| {
                if self.chosen == chosen {
                    d.bg(rgb(theme::SELECTED))
                } else {
                    d.hover(|d| d.bg(rgb(theme::RAISED)))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open.insert(chosen);
                this.choose(chosen, cx);
            }))
            .child(arrow)
            .child(div().font_family(theme::MONO).child(name))
            .child(class_name(&kind))
            .when(equations > 0, |d| {
                let noun = if equations == 1 {
                    "equation"
                } else {
                    "equations"
                };
                d.child(dim(format!("\u{b7} {equations} {noun}")))
            })
            .into_any_element()
    }

    // ---- The card ----

    /// A name that leads to another card.
    fn go(&self, label: String, to: Chosen, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id(gpui::ElementId::Name(format!("{to:?}{label}").into()))
            .cursor_pointer()
            .text_color(rgb(theme::QUOTED))
            .hover(|d| d.underline())
            .on_click(cx.listener(move |this, _, _, cx| this.choose(to, cx)))
            .child(label)
            .into_any_element()
    }

    fn crumbs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut crumbs = vec![self.go(self.model.clone(), Chosen::Root, cx)];
        if let Chosen::Component(id) = self.chosen {
            for id in self.chain(id) {
                crumbs.push(dim("\u{203a}").into_any_element());
                let name = text(&self.component(id)["name"]);
                crumbs.push(self.go(name, Chosen::Component(id), cx));
            }
        }
        div().flex().flex_wrap().gap_2().children(crumbs)
    }

    fn hint(&self, key: &str) -> gpui::Div {
        dim(text(&self.view["hints"][key]))
    }

    fn modification(&self) -> AnyElement {
        div()
            .id("modification")
            .px_1()
            .rounded_sm()
            .bg(rgb(theme::LINE))
            .tooltip(tip(text(&self.view["hints"]["modification_flag"])))
            .child("binding_from_modification")
            .into_any_element()
    }

    fn component_card(&self, id: u64, cx: &mut Context<Self>) -> gpui::Div {
        let c = self.component(id);
        let owner = c["owner"].as_u64().map(|class| {
            let body = &self.view["classes"][class.to_string()];
            match body["owner"].as_u64() {
                None => self.go(
                    format!("{class} ({}\u{2019}s body)", self.model),
                    Chosen::Root,
                    cx,
                ),
                Some(owner) => self.go(
                    format!("{class} (the body made for {})", text(&body["path"])),
                    Chosen::Component(owner),
                    cx,
                ),
            }
        });
        let binding = c["binding"].is_object().then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(quoted(&c["binding"]))
                .child(place(&c["binding"]))
                .when(c["binding"]["from_modification"] == true, |d| {
                    d.child(self.modification())
                })
                .into_any_element()
        });
        let said = |key: &str| c[key].as_str().map(|t| t.to_owned().into_any_element());
        let yes = |key: &str| (c[key] == true).then(|| "true".into_any_element());
        let class = Chosen::Component(id);
        let body = if c["class"].is_null() {
            self.hint(if c["primitive"] == true {
                "primitive"
            } else {
                "no_class"
            })
        } else {
            self.class_card(class, cx)
        };
        boxed(
            format!("component instance {id}: {}", text(&c["path"])),
            "InstanceData",
        )
        .child(self.hint("component"))
        .children(facts([
            ("type_name", said("type")),
            ("declared", Some(place(&c["declared"]))),
            ("owner_class_id", owner),
            ("variability", said("variability")),
            ("causality", said("causality")),
            ("flow", yes("flow")),
            ("is_connector_type", yes("connector")),
            ("is_protected", yes("protected")),
            ("binding", binding),
        ]))
        .children(strings(&c["reasons"]).into_iter().map(dim))
        .child(body)
    }

    fn class_card(&self, of: Chosen, cx: &mut Context<Self>) -> gpui::Div {
        let class = self.class_of(of);
        let is_root = of == Chosen::Root;
        let title = if is_root {
            format!(
                "class instance {}: {}\u{2019}s own body",
                class["id"], self.model
            )
        } else {
            format!(
                "class instance {}: the class body made for {}",
                class["id"],
                text(&class["path"])
            )
        };
        let imports: Vec<String> = items(&class["imports"])
            .iter()
            .map(|p| match p.as_array().map(Vec::as_slice) {
                Some([name, of]) => format!("{} = {}", text(name), text(of)),
                _ => p.to_string(),
            })
            .collect();
        let owner = if is_root {
            "none".to_owned()
        } else {
            class["owner"].to_string()
        };
        let some = |t: String| (!t.is_empty()).then(|| t.into_any_element());
        let section = |title: &str, n: usize| div().pt_2().child(format!("{title} ({n})"));
        let list = |key: &str| items(&class[key]);
        let mut card = boxed(title, "ClassInstanceData")
            .child(self.hint(if is_root { "root" } else { "class" }))
            .children(facts([
                ("owner_component_id", some(owner)),
                ("class_def_id", some(text(&class["def_note"]))),
                ("source_scope", some(text(&class["scope"]))),
                ("resolved_imports", some(imports.join(", "))),
            ]))
            .child(section("equations", list("equations").len()))
            .children(list("equations").iter().map(written))
            .children(class["no_equations"].as_str().map(|t| dim(t.to_owned())));
        let initial = list("initial_equations");
        if !initial.is_empty() {
            card = card
                .child(section("initial_equations", initial.len()))
                .children(initial.iter().map(written));
        }
        for key in ["algorithms", "initial_algorithms"] {
            let n = number(&class[key]);
            if n > 0 {
                card = card.child(section(key, n));
            }
        }
        let connections = list("connections");
        if !connections.is_empty() {
            card = card
                .child(section("connections", connections.len()))
                .children(connections.iter().map(|c| {
                    let ends = format!("a: {}   b: {}", text(&c["a"]), text(&c["b"]));
                    side_by_side(code(ends), place(c))
                }));
        }
        let branches = list("branches");
        if !branches.is_empty() {
            card = card
                .child(section("parameter_branch_selections", branches.len()))
                .children(branches.iter().map(|b| {
                    let left = div()
                        .flex()
                        .gap_2()
                        .child("a branch chosen on")
                        .child(quoted(b));
                    side_by_side(left, place(b))
                }));
        }
        let members: Vec<u64> = list("members").iter().filter_map(Value::as_u64).collect();
        let rows: Vec<gpui::Div> = members.iter().map(|id| self.member(*id, cx)).collect();
        card.child(section("members", members.len()))
            .children(rows)
            .children(strings(&class["disabled"]).into_iter().map(|path| {
                dim(format!(
                    "{}: disabled, its condition is false (disabled_components)",
                    last_name(&path)
                ))
            }))
    }

    fn member(&self, id: u64, cx: &mut Context<Self>) -> gpui::Div {
        let c = self.component(id);
        let binding = &c["binding"];
        let left = div()
            .flex()
            .flex_wrap()
            .gap_x_2()
            .min_w_0()
            .child(self.go(text(&c["name"]), Chosen::Component(id), cx))
            .child(div().text_color(rgb(theme::QUOTED)).child(text(&c["type"])))
            .children(c["variability"].as_str().map(|v| dim(v.to_owned())))
            .children(binding["text"].as_str().map(|t| code(format!("= {t}"))))
            .when(binding["from_modification"] == true, |d| {
                d.child(self.modification())
            })
            .when(
                binding["from_modification"] != true && binding["in_declaration"] == false,
                |d| d.child(dim("set outside its declaration")),
            );
        let right = if binding.is_object() {
            place(binding)
        } else {
            match c["class"].as_u64() {
                Some(class) => dim(format!("has class instance {class}")).into_any_element(),
                None => div().into_any_element(),
            }
        };
        side_by_side(left, right)
    }
}

fn last_name(path: &str) -> String {
    path.rsplit('.').next().unwrap_or(path).to_owned()
}

fn dim(text: impl Into<SharedString>) -> gpui::Div {
    div().text_color(rgb(theme::WEAK)).child(text.into())
}

fn code(text: String) -> gpui::Div {
    div().font_family(theme::MONO).child(text)
}

/// What the source says at a place, or that it could not be read.
fn quoted(v: &Value) -> gpui::Div {
    match v["text"].as_str() {
        Some(t) => code(t.to_owned()),
        None => dim("(source not readable)"),
    }
}

/// "OnePort.mo, line 7", with the whole path on hover.
fn place(v: &Value) -> AnyElement {
    let Some(file) = v["file"].as_str() else {
        return dim("file not known").into_any_element();
    };
    let written = match v["line"].as_u64() {
        Some(line) => format!("{file}, line {line}"),
        None => file.to_owned(),
    };
    let path = v["path"].as_str().unwrap_or(file).to_owned();
    div()
        .id(gpui::ElementId::Name(format!("{path}{written}").into()))
        .flex_none()
        .text_color(rgb(theme::WEAK))
        .tooltip(tip(path))
        .child(written)
        .into_any_element()
}

/// An equation as it was written, the class it was written in, and where.
fn written(v: &Value) -> gpui::Div {
    let from = v["written_in"]
        .as_str()
        .map(|class| dim(format!("{class} \u{b7}")));
    let right = div()
        .flex()
        .flex_none()
        .gap_1()
        .children(from)
        .child(place(v));
    side_by_side(quoted(v), right)
}

fn side_by_side(left: gpui::Div, right: impl IntoElement) -> gpui::Div {
    div()
        .pl_3()
        .flex()
        .flex_wrap()
        .justify_between()
        .gap_x_4()
        .child(left.min_w_0())
        .child(right)
}

/// A card's frame: its title, and the name of Rumoca's type for what it shows.
fn boxed(title: String, kind: &'static str) -> gpui::Div {
    div()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_between()
                .gap_x_4()
                .text_size(theme::size(16.0))
                .child(title)
                .child(
                    dim(kind)
                        .font_family(theme::MONO)
                        .text_size(theme::size(13.0)),
                ),
        )
}

/// Named facts, leaving out the ones with nothing to say.
fn facts<const N: usize>(rows: [(&'static str, Option<AnyElement>); N]) -> Vec<gpui::Div> {
    rows.into_iter()
        .filter_map(|(name, value)| {
            Some(
                div()
                    .flex()
                    .gap_3()
                    .child(dim(name).w(theme::size(170.0)).flex_none())
                    .child(div().flex_1().min_w_0().child(value?)),
            )
        })
        .collect()
}

impl EventEmitter<ViewEvent> for Instances {}
impl StageView for Instances {}

impl Render for Instances {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows();
        let widest = (0..rows.len()).max_by_key(|i| match &rows[*i] {
            Row::Component { id, depth } => {
                let c = self.component(*id);
                2 * depth + text(&c["name"]).len() + short(&text(&c["type"])).len()
            }
            _ => 0,
        });
        let card = match self.chosen {
            Chosen::Root => self.class_card(Chosen::Root, cx),
            Chosen::Component(id) => self.component_card(id, cx),
        };
        div()
            .debug_selector(|| "instances".into())
            .size_full()
            .flex()
            .text_size(theme::size(14.0))
            .child(
                div()
                    .w(gpui::relative(0.4))
                    .flex_none()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(rgb(theme::LINE))
                    .child(
                        div()
                            .flex_none()
                            .px_3()
                            .pt_2()
                            .text_size(theme::size(16.0))
                            .child("The instance tree"),
                    )
                    .child(self.hint("tree").flex_none().px_3().pb_1())
                    .child(
                        div().flex_1().min_h_0().child(
                            uniform_list(
                                "instances",
                                rows.len(),
                                cx.processor(|this, range: Range<usize>, _, cx| {
                                    let rows = this.rows();
                                    range
                                        .filter_map(|i| Some(this.tree_row(i, rows.get(i)?, cx)))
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
            .child(
                div()
                    .id("card")
                    .debug_selector(|| "card".into())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.card_scroll)
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.crumbs(cx))
                    .child(card),
            )
    }
}
