//! Simplify → Transforms: each equation the four transforms rewrote, before and after, and
//! the variables they merged (`hrw::simplify_view`).

use std::collections::HashSet;

use gpui::{Window, div, rgb};

use super::*;
use crate::widgets::{fold, small_link, tip};
use hrw::structural_view::DAE_LINK;

/// Something that folds: a heading, and what is under it.
struct Section {
    heading: String,
    body: Body,
    note: Option<String>,
}

enum Body {
    /// What a transform made of each equation.
    Rewritten(Vec<Rewritten>),
    Equations(Vec<String>),
}

/// An equation a transform rewrote.
struct Rewritten {
    label: String,
    before: String,
    after: String,
    /// The DAE equation it descends from, where it descends from one.
    dae_equation: Option<usize>,
}

pub struct Transforms {
    /// What to say when nothing was done at all.
    nothing: Option<String>,
    transforms: Vec<Section>,
    classes_heading: String,
    classes_note: String,
    classes: Vec<Section>,
    unchanged_heading: String,
    unchanged: Vec<String>,
    open: HashSet<String>,
}

impl Transforms {
    pub fn new(view: &Value) -> Self {
        let transforms = items(&view["transforms"])
            .iter()
            .filter(|t| t["changed"] == true && !items(&t["rewritten"]).is_empty())
            .map(|t| Section {
                heading: text(&t["heading"]),
                body: Body::Rewritten(
                    items(&t["rewritten"])
                        .iter()
                        .map(|r| Rewritten {
                            label: text(&r["label"]),
                            before: text(&r["before"]),
                            after: text(&r["after"]),
                            dae_equation: r["dae_owner"].as_u64().map(|n| n as usize),
                        })
                        .collect(),
                ),
                note: None,
            })
            .collect();
        let classes = items(&view["classes"])
            .iter()
            .map(|c| Section {
                heading: text(&c["heading"]),
                body: Body::Equations(strings(&c["equations"])),
                note: c["retained"].as_str().map(str::to_owned),
            })
            .collect();
        Self {
            nothing: view["nothing"].as_str().map(str::to_owned),
            transforms,
            classes_heading: text(&view["classes_heading"]),
            classes_note: text(&view["classes_note"]),
            classes,
            unchanged_heading: text(&view["unchanged_heading"]),
            unchanged: strings(&view["unchanged"]),
            open: HashSet::new(),
        }
    }

    fn section(&self, section: &Section, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let heading = section.heading.clone();
        let open = self.open.contains(&heading);
        let code = |text: &str| div().font_family(theme::MONO).child(text.to_owned());
        let title = fold(heading.clone(), open).on_click(cx.listener(move |this, _, _, cx| {
            if !this.open.remove(&heading) {
                this.open.insert(heading.clone());
            }
            cx.notify();
        }));
        div().child(title).when(open, |d| {
            let body = div().pl_6().py_1().flex().flex_col().gap_1();
            d.child(match &section.body {
                Body::Rewritten(equations) => {
                    body.gap_2()
                        .children(equations.iter().enumerate().map(|(i, eq)| {
                            let back = eq.dae_equation.map(|equation| {
                                small_link(("in-dae", i), DAE_LINK)
                                    .tooltip(tip("Select the DAE equation this one descends from"))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(ViewEvent::ShowDaeEquation(equation));
                                    }))
                            });
                            let label = div().text_color(rgb(theme::WEAK)).child(eq.label.clone());
                            let place = SharedString::from(format!("{}-{i}", section.heading));
                            div()
                                .id(place)
                                .child(div().flex().gap_3().child(label).children(back))
                                .child(code(&eq.before).text_color(rgb(theme::WEAK)))
                                .child(code(&format!("\u{2192} {}", eq.after)))
                        }))
                }
                Body::Equations(equations) => {
                    body.children(equations.iter().map(|eq| code(eq))).children(
                        section
                            .note
                            .clone()
                            .map(|note| div().text_color(rgb(theme::WEAK)).child(note)),
                    )
                }
            })
        })
    }
}

impl EventEmitter<ViewEvent> for Transforms {}
impl StageView for Transforms {}

impl Render for Transforms {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = |text: String| div().text_color(rgb(theme::WEAK)).child(text);
        let title = |text: String| div().pt_3().text_size(theme::size(16.0)).child(text);
        let transforms: Vec<_> = self
            .transforms
            .iter()
            .map(|s| self.section(s, cx))
            .collect();
        let classes: Vec<_> = self.classes.iter().map(|s| self.section(s, cx)).collect();
        div()
            .id("transforms")
            .debug_selector(|| "transforms".into())
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .text_size(theme::size(14.0))
            .children(self.nothing.clone().map(weak))
            .children(transforms)
            .when(!classes.is_empty(), |page| {
                page.child(title(self.classes_heading.clone()))
                    .child(weak(self.classes_note.clone()))
                    .children(classes)
            })
            .when(!self.unchanged.is_empty(), |page| {
                page.child(title(self.unchanged_heading.clone()))
                    .children(self.unchanged.clone())
            })
    }
}
