//! Index reduction's search, round by round (`hrw::reduction_view`): drawn under that
//! stage's Summary.

use std::collections::HashSet;

use gpui::{Window, div, rgb};

use super::*;
use crate::widgets::fold;

pub struct Search {
    view: Value,
    /// The rounds that are unfolded, by number.
    open: HashSet<usize>,
    followed: Option<String>,
}

impl Search {
    /// `None` when there was no search to show.
    pub fn new(view: &Value) -> Option<Self> {
        view.as_object()?;
        let open = items(&view["rounds"])
            .iter()
            .enumerate()
            .filter(|(_, round)| round["open"] == true)
            .map(|(i, _)| i)
            .collect();
        Some(Self {
            view: view.clone(),
            open,
            followed: None,
        })
    }

    /// The system's size before and after, as a small table. A dash where it is not known.
    fn sizes(&self) -> impl IntoElement + use<> {
        const COLUMNS: [&str; 4] = ["states", "algebraics", "equations", "manifold"];
        let cell = |text: String, weak: bool| {
            div()
                .w(theme::size(92.0))
                .flex_none()
                .when(weak, |d| d.text_color(rgb(theme::WEAK)))
                .child(text)
        };
        let head = div()
            .flex()
            .child(cell(String::new(), true))
            .children(COLUMNS.map(|c| cell(c.to_owned(), true)));
        div().child(head).children(["before", "after"].map(|when| {
            div()
                .flex()
                .child(cell(when.to_owned(), true))
                .children(COLUMNS.map(|c| match self.view[when][c].as_u64() {
                    Some(n) => cell(n.to_string(), false),
                    None => cell("\u{2014}".to_owned(), true),
                }))
        }))
    }

    fn round(&self, i: usize, round: &Value, cx: &mut Context<Self>) -> gpui::Div {
        let open = self.open.contains(&i);
        let title = fold(text(&round["header"]), open)
            .debug_selector(move || format!("round:{i}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&i) {
                    this.open.insert(i);
                }
                cx.notify();
            }));
        if !open {
            return div().child(title);
        }
        let weak = |t: &Value| t.as_str().map(|t| dim(t.to_owned()));
        // A place in the source and what is written there, under the line it explains.
        let place = |v: &Value| {
            div()
                .pl_5()
                .children(v["at"].as_str().map(|at| dim(format!("at {at}"))))
                .children(
                    v["excerpt"]
                        .as_str()
                        .map(|e| div().font_family(theme::MONO).child(e.to_owned())),
                )
        };
        let unmatched = items(&round["unmatched"])
            .iter()
            .filter(|u| !items(&u["names"]).is_empty())
            .map(|u| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_3()
                    .child(dim(format!("{}:", text(&u["label"]))))
                    .children(strings(&u["names"]).into_iter().map(|name| {
                        let followed = self.names_followed(&name);
                        div()
                            .font_family(theme::MONO)
                            .when(followed, |d| {
                                d.bg(theme::tracked_fill()).text_color(theme::followed())
                            })
                            .child(name)
                    }))
            });
        let groups = items(&round["groups"]).iter().map(|g| {
            div()
                .when(g["weak"] == true, |d| d.text_color(rgb(theme::WEAK)))
                .child(text(&g["line"]))
        });
        let attempts = items(&round["attempts"]).iter().map(|a| {
            div()
                .child(
                    div()
                        .when(a["strong"] != true, |d| d.text_color(rgb(theme::WEAK)))
                        .child(text(&a["line"])),
                )
                .child(place(a))
        });
        let selection = &round["selection"];
        let selected = selection.is_object().then(|| {
            div()
                .child(
                    div()
                        .text_color(theme::outcome(hrw::worker::Outcome::Ok, true))
                        .child(text(&selection["line"])),
                )
                .child(place(selection))
        });
        div().child(title).child(
            div()
                .pl_6()
                .pb_2()
                .flex()
                .flex_col()
                .gap_1()
                .children(weak(&round["retried"]))
                .children(unmatched)
                .children(groups)
                .children(weak(&round["nothing_tried"]))
                .children(attempts)
                .children(selected),
        )
    }

    /// The name itself, or the name with a note after it: never a part of a longer name.
    fn names_followed(&self, shown: &str) -> bool {
        self.followed
            .as_deref()
            .is_some_and(|f| shown.split(' ').next() == Some(f))
    }
}

fn dim(text: String) -> gpui::Div {
    div().text_color(rgb(theme::WEAK)).child(text)
}

impl EventEmitter<ViewEvent> for Search {}

impl StageView for Search {
    fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        self.followed = name.map(str::to_owned);
        cx.notify();
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = &self.view;
        let line = |key: &str| view[key].as_str().map(|t| div().child(t.to_owned()));
        let weak = |key: &str| view[key].as_str().map(|t| dim(t.to_owned()));
        let warn = |t: String| {
            div()
                .text_color(theme::outcome(hrw::worker::Outcome::Flagged, true))
                .child(t)
        };
        let problems = strings(&view["problems"]);
        let rounds: Vec<_> = items(&view["rounds"])
            .iter()
            .enumerate()
            .map(|(i, round)| self.round(i, round, cx))
            .collect();
        let verdict = text(&view["verdict"]);
        div()
            .debug_selector(|| "search".into())
            .flex()
            .flex_col()
            .gap_2()
            .text_size(theme::size(14.0))
            .children(problems.into_iter().map(|p| warn(format!("\u{26a0} {p}"))))
            .child(if view["admitted"] == true {
                div().child(verdict)
            } else {
                warn(verdict)
            })
            .children(line("meaning"))
            .children(weak("tally"))
            .child(self.sizes())
            .children(if view["sizes_note_weak"] == true {
                weak("sizes_note")
            } else {
                line("sizes_note")
            })
            .map(|page| match weak("no_round") {
                Some(none) => page.child(none),
                None => page
                    .child(
                        div()
                            .pt_2()
                            .text_size(theme::size(16.0))
                            .child("The search"),
                    )
                    .children(weak("residue_definition"))
                    .children(weak("ordinals_note"))
                    .children(rounds)
                    .children(view["stalled"].as_str().map(|s| warn(s.to_owned()))),
            })
    }
}
