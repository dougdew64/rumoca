//! The stage tabs, each stage's sub-tabs, and what they show.

use super::*;
use hrw::error_blocks::{Block, blocks, error_of, has_content_beside_the_error};
use hrw::stage_view::UNIT_VIEW as UNIT;
use hrw::structural_view::DAE_LINK;

impl HrwWindow {
    pub(super) fn tab_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let can_run = self.session.can_simulate();
        // While a view has lit lines of the source, the tab says which, and opens at them.
        let lit = self.lit_lines().to_vec();
        let count = |text: String, colour| {
            div()
                .text_size(theme::size(12.0))
                .text_color(colour)
                .child(text)
        };
        let state = &self.find.state;
        let found = (state.name.is_some() && state.source_known).then_some(state.source.len());
        let source =
            tab(
                "tab-source",
                "Source",
                "Source",
                self.tab == Tab::Source,
                rgb(theme::TEXT),
            )
            // While a variable is followed, how often the source mentions it, as on a stage.
            .children(found.map(|n| {
                let colour = if n == 0 {
                    rgb(theme::WEAK)
                } else {
                    theme::followed()
                };
                count(n.to_string(), colour).debug_selector(|| "found:Source".into())
            }))
            .children(lines_lit(&lit).map(|says| {
                count(says, rgb(theme::QUOTED)).debug_selector(|| "lit-in-source".into())
            }))
            .tooltip(tip(
                "The model\u{2019}s Modelica source, and what the model is for",
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                let view = if this.tab != Tab::Source && !lit.is_empty() {
                    SourceView::Modelica
                } else {
                    this.source_view
                };
                this.show_source(view, cx);
                this.forget_stage_point(cx);
            }));
        let log = tab(
            "tab-log",
            "Log",
            "Log",
            self.tab == Tab::Log,
            rgb(theme::TEXT),
        )
        .on_click(cx.listener(|this, _, _, cx| this.select(Tab::Log, cx)));
        let stages = StageKind::COMPILATION.iter().enumerate().map(|(i, kind)| {
            let kind = *kind;
            let colour = self
                .session
                .stage(kind)
                .map_or(rgb(theme::WEAK), |s| theme::outcome(s.outcome, s.has_value));
            tab(
                ("tab-stage", i),
                kind.name(),
                kind.name(),
                self.tab == Tab::Stage(kind),
                colour,
            )
            // While a variable is followed, how often this stage mentions it.
            .children(self.found_in(kind).map(|n| {
                div()
                    .debug_selector(move || format!("found:{}", kind.name()))
                    .text_size(theme::size(12.0))
                    .text_color(if n == 0 {
                        rgb(theme::WEAK)
                    } else {
                        theme::followed()
                    })
                    .child(n.to_string())
            }))
            .when_some(stage_hover(kind), |t, text| t.tooltip(tip(text)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select(Tab::Stage(kind), cx);
                // Opening a stage makes it the subject, until a row in it is.
                this.point_at(PointKind::Stage, None, cx);
            }))
        });
        let simulation = StageKind::Simulation;
        let colour = match &self.session.run {
            Run::None | Run::Going => rgb(theme::WEAK),
            Run::Done(run) if run["simulated"] == true => {
                theme::outcome(hrw::worker::Outcome::Ok, true)
            }
            Run::Done(_) => theme::outcome(hrw::worker::Outcome::Failed, false),
        };
        let run = tab(
            "tab-simulation",
            simulation.name(),
            simulation.name(),
            self.tab == Tab::Stage(simulation),
            colour,
        )
        .when_some(stage_hover(simulation), |t, text| t.tooltip(tip(text)))
        .on_click(cx.listener(move |this, _, _, cx| this.select(Tab::Stage(simulation), cx)));
        let play = button("run", "\u{25b6}", can_run)
            .tooltip(tip(if can_run {
                "Run the simulation (F5)"
            } else if self.session.run == Run::Going {
                "The simulation is running"
            } else {
                "A model can be run once it has compiled through Solve lowering"
            }))
            .when(can_run, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.simulate(cx)))
            });
        div()
            .debug_selector(|| "tabs".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .p_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(source)
            .child(log)
            .children(stages)
            .child(run)
            .child(play)
    }

    /// The sub-tabs a stage offers: `(slug, label, hover)`, from the page data, so they
    /// are the report's. Empty where the stage has only one view.
    pub fn sub_views(&self, kind: StageKind) -> Vec<(String, String, Option<String>)> {
        if kind == StageKind::Simulation {
            // A run without plots has only its summary, so no sub-tabs.
            if self.plots.is_none() {
                return Vec::new();
            }
            let tab = |name: &str| (name.to_owned(), name.to_owned(), None);
            return vec![tab("Summary"), tab("Plots")];
        }
        let Some(page) = &self.session.page else {
            return Vec::new();
        };
        page["tabs"][kind.notebook_key()]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                (
                    t["view"].as_str().unwrap_or_default().to_owned(),
                    t["label"].as_str().unwrap_or_default().to_owned(),
                    t["hover"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }

    /// The view a stage is showing: the reader's choice where it is still offered, else
    /// the first, which is the Summary wherever there is one (Doug, 2026-12-04).
    pub fn view(&self, kind: StageKind) -> String {
        let offered = self.sub_views(kind);
        if let Some(chosen) = self.views.get(&kind)
            && offered.iter().any(|(slug, ..)| slug == chosen)
        {
            return chosen.clone();
        }
        offered
            .first()
            .map_or_else(|| "Tree".to_owned(), |(slug, ..)| slug.clone())
    }

    pub(super) fn sub_tab_row(
        &self,
        kind: StageKind,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let offered = self.sub_views(kind);
        if offered.is_empty() {
            return None;
        }
        let shown = self.view(kind);
        Some(
            sub_tab_bar()
                .children(
                    offered
                        .into_iter()
                        .enumerate()
                        .map(|(i, (slug, label, hover))| {
                            let selected = slug == shown;
                            tab(
                                ("sub-tab", i),
                                &format!("view:{slug}"),
                                label,
                                selected,
                                rgb(theme::TEXT),
                            )
                            .when_some(hover, |t, text| t.tooltip(tip(text)))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.views.insert(kind, slug.clone());
                                    cx.notify();
                                },
                            ))
                        }),
                )
                .into_any_element(),
        )
    }

    /// The Summary lines of a compile stage, from the page data: the report's lines.
    pub fn summary(&self, kind: StageKind) -> Vec<String> {
        let Some(page) = &self.session.page else {
            return Vec::new();
        };
        let lines = match kind {
            StageKind::Structural => &page["structural_view"]["summary"],
            StageKind::IndexReduction => &page["index_reduction_view"]["summary"],
            other => &page["stage_summaries"][other.notebook_key()],
        };
        strings(lines)
    }

    /// What the report lists under a stage's Summary: the equations and unknowns matching
    /// left over, and the equations index reduction kept.
    fn below_summary(
        &self,
        kind: StageKind,
        area: &Area,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let page = self.session.page.as_ref()?;
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let app: &App = cx;
        let code = |s: String| {
            let words = area.words(s, app);
            words.font_family(theme::MONO).text_size(theme::size(14.0))
        };
        let list = || {
            div()
                .debug_selector(|| "below-summary".into())
                .flex()
                .flex_col()
                .gap_1()
        };
        match kind {
            StageKind::Structural => {
                let view = &page["structural_view"];
                let left_over = view["unmatched_equations"]
                    .as_array()
                    .filter(|equations| !equations.is_empty())?;
                Some(
                    list()
                        .child(text(&view["equations_heading"]))
                        .children(left_over.iter().enumerate().map(|(i, u)| {
                            let back = u["dae_owner"].as_u64().map(|equation| {
                                crate::widgets::small_link(("dae-equation", i), DAE_LINK)
                                    .tooltip(tip("Select the DAE equation this one descends from"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.show_dae_equation(equation as usize, cx);
                                    }))
                            });
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(code(text(&u["id"])).text_color(rgb(theme::WEAK)))
                                .child(code(text(&u["text"])))
                                .children(back)
                        }))
                        .child(div().pt_2().child(text(&view["unknowns_heading"])))
                        .child(code(strings(&view["unmatched_unknowns"]).join(", ")))
                        .into_any_element(),
                )
            }
            StageKind::IndexReduction => {
                let view = &page["index_reduction_view"];
                let kept = view["kept"].as_array().filter(|kept| !kept.is_empty())?;
                Some(
                    list()
                        .child(text(&view["kept_heading"]))
                        .children(kept.iter().map(|k| {
                            div()
                                .pb_1()
                                .child(code(text(&k["excerpt"])))
                                .child(weak(text(&k["where"])).text_size(theme::size(13.0)))
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    /// Go back to the DAE's equations, to this one.
    pub(super) fn show_dae_equation(&mut self, equation: usize, cx: &mut Context<Self>) {
        let (stage, slug) = (StageKind::Dae, "EquationSheet");
        self.show(Tab::Stage(stage), Some(slug), cx);
        if let Some(sheet) = self.stage_view(stage, slug, cx) {
            sheet.aim(equation, cx);
        }
    }

    pub(super) fn stage_body(
        &mut self,
        kind: StageKind,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tree = self.tree(kind, cx);
        let Some(stage) = self.session.stage(kind) else {
            let text = if self.session.compiling {
                "The compile has not reached this stage yet."
            } else {
                "No model is open."
            };
            return page_of().child(weak(text)).into_any_element();
        };
        let view = self.view(kind);
        let outcome = stage.outcome;
        let colour = if outcome == hrw::worker::Outcome::Ok {
            rgb(theme::WEAK)
        } else {
            theme::outcome(outcome, stage.has_value)
        };
        let area = Area::new(format!("page:{}", kind.name()));
        let note = stage.note.clone().map(|note| {
            area.words(note, cx)
                .debug_selector(|| "stage-note".into())
                .text_color(colour)
        });
        let heading = div().text_lg().child(kind.name());
        if self.session.page.is_none() {
            return page_of()
                .child(heading)
                .children(note)
                .child(weak(if self.session.compiling {
                    "Compiling\u{2026}"
                } else {
                    "Preparing this compile\u{2019}s views\u{2026}"
                }))
                .into_any_element();
        }
        let errors = self.what_went_wrong(kind, &area, cx);
        let search = (kind == StageKind::IndexReduction)
            .then(|| self.search(cx))
            .flatten();
        // Parse's Summary is a table and an account of the stage (`hrw::parse_view`),
        // drawn as a note, with links that open the source in VS Code.
        let parse_note = (kind == StageKind::Parse && view == "Summary")
            .then(|| self.parse_note(cx))
            .flatten();
        match view.as_str() {
            "Summary" if parse_note.is_some() => page_of()
                .child(heading)
                .children(note)
                .child(self.stage_walk_bar(kind, cx))
                .children(parse_note)
                .children(errors)
                .into_any_element(),
            "Summary" => page_of()
                .child(heading)
                .children(note)
                .children(paragraphs(self.summary(kind), &area, cx))
                .children(self.below_summary(kind, &area, cx))
                .children(search)
                .children(errors)
                .into_any_element(),
            "Tree" => self.tree_body(kind, note, errors, tree),
            // Parse's compile unit: every file's tree, in the same tree view.
            UNIT => {
                let unit = self.unit_tree(cx);
                self.tree_body(kind, note, errors, unit)
            }
            _ => {
                if let Some(drawn) = self.stage_view(kind, &view, cx) {
                    let element = drawn.element();
                    return div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .child(element)
                        .into_any_element();
                }
                let offered = self.sub_views(kind);
                let label = offered.into_iter().find(|(slug, ..)| *slug == view);
                let label = label.map_or(view, |(_, label, _)| label);
                page_of()
                    .child(heading)
                    .children(note)
                    .child(not_in_this_window(&label))
                    .into_any_element()
            }
        }
    }

    /// **Parse's Summary as a note**, made the first time it is shown from the page's
    /// Markdown (`hrw::parse_view::ParseView::markdown`); `None` when the page has none.
    ///
    /// A note is an `Entity` (GPUI's handle to state it owns), and it tells the window
    /// about a click by *emitting* `LinkClicked`; `cx.subscribe` is where the window
    /// says what to do then, as the Source tab's Summary does.
    fn parse_note(&mut self, cx: &mut Context<Self>) -> Option<Entity<crate::markdown::Note>> {
        if self.parse_note.is_none() {
            let page = self.session.page.as_ref()?;
            let markdown = page["parse_view"]["markdown"].as_str()?.to_owned();
            let note = cx.new(|_| crate::markdown::Note::new(&markdown));
            cx.subscribe(
                &note,
                |this, _, crate::markdown::LinkClicked(target), cx| {
                    this.open_source_link(target, cx);
                },
            )
            .detach();
            self.parse_note = Some(note);
        }
        self.parse_note.clone()
    }

    /// **The stage walk's buttons, above a stage's Summary** (Doug, 2026-12-24): the
    /// Summary says what the stage did; the walk teaches how it works, on this model,
    /// stop by stop with the Rumoca code behind each (`walk_writer::WalkKind::Stage`).
    /// *Write a walk of Parse* until one is written for the model's text; then *Open the
    /// walk of Parse* and *Write it again*. While Claude writes it, the button says so.
    fn stage_walk_bar(&self, kind: StageKind, cx: &mut Context<Self>) -> gpui::Div {
        use hrw::walk_writer::WalkKind;
        let walk = WalkKind::Stage(kind);
        let bar = super::walk::WalkBar {
            id: "stage-walk",
            again_id: "stage-walk-again",
            write_words: format!("Write a walk of {}", kind.name()),
            open_words: format!("Open the walk of {}", kind.name()),
            writing_words: format!("Claude is writing a walk of {}\u{2026}", kind.name()),
            about: "A walk that teaches how this stage works, on this model: each stop a place \
                    in this window, with links to the Rumoca code that made it. Claude writes it \
                    in the background in a few minutes; ask questions about it in the chat.",
            writing: self.writing_compile_walk(walk),
            written: self.compile_walk_written(walk),
        };
        self.walk_bar(
            bar,
            move |this: &mut HrwWindow, again, cx: &mut Context<HrwWindow>| {
                this.write_stage_walk(kind, again, cx);
            },
            cx,
        )
    }

    /// The note Parse's Summary is drawn with, once it has been shown (for tests).
    pub fn parse_summary(&self) -> Option<Entity<crate::markdown::Note>> {
        self.parse_note.clone()
    }

    /// The file a link from Parse's Summary names, on this machine: the link holds a
    /// path relative to the repository or to the opened model's folder
    /// (`hrw::parse_view::resolve`), and the compile knows where the model's file is.
    pub fn source_link_file(&self, target: &str) -> Option<(std::path::PathBuf, Option<usize>)> {
        let (base, path, line) = hrw::parse_view::link_source(target)?;
        let compiled = self.session.compiled.as_ref()?;
        let opened = compiled.parse_facts.as_ref()?.files.first()?;
        let file = hrw::parse_view::resolve(base, &path, std::path::Path::new(&opened.path))?;
        Some((file, line))
    }

    /// Open a link from Parse's Summary in VS Code, at its line
    /// (`hrw::links::open_in_vscode` opens it).
    pub fn open_source_link(&mut self, target: &str, cx: &mut Context<Self>) {
        self.notice = match self.source_link_file(target) {
            Some((path, line)) => hrw::links::open_in_vscode(&path, line)
                .err()
                .map(|e| format!("could not open {}: {e}", path.display())),
            None => Some(format!("not a link to a file: {target}")),
        };
        cx.notify();
    }

    /// The reducer's search, made the first time it is shown.
    fn search(&mut self, cx: &mut Context<Self>) -> Option<Entity<Search>> {
        if self.search.is_none() {
            let search = Search::new(&self.session.page.as_ref()?["reduction_view"])?;
            let search = cx.new(|_| search);
            views::ViewHandle::follow(&search, &self.followed_names(), cx);
            self.search = Some(search);
        }
        self.search.clone()
    }

    /// The tree fills what the note and the error leave. Where the error is all the stage
    /// left behind, a tree of it would only repeat it, so there is none.
    fn tree_body(
        &self,
        kind: StageKind,
        note: Option<gpui::Div>,
        errors: Option<gpui::Div>,
        tree: Option<Entity<TreeView>>,
    ) -> gpui::AnyElement {
        let only_an_error = errors.is_some()
            && self
                .session
                .compiled
                .as_ref()
                .is_some_and(|c| !has_content_beside_the_error(c.stages.get(kind)));
        if only_an_error {
            return page_of().children(note).children(errors).into_any_element();
        }
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .children(note.map(|note| div().flex_none().px_3().pt_2().child(note)))
            // A long error scrolls in at most a third of the window, so the tree below
            // it always has room.
            .children(errors.map(|errors| {
                div()
                    .id("errors")
                    .flex_none()
                    .max_h(gpui::relative(0.33))
                    .overflow_y_scroll()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(errors)
            }))
            .child(match tree {
                Some(tree) => div().flex_1().min_h_0().w_full().py_2().child(tree),
                None => div()
                    .p_3()
                    .debug_selector(|| "no-tree".into())
                    .child(weak("(no output for this stage)")),
            })
            .into_any_element()
    }

    /// *What went wrong*, which folds: the compiler's own error, laid out
    /// (`hrw::error_blocks`). `None` for a stage without one.
    fn what_went_wrong(
        &self,
        kind: StageKind,
        area: &Area,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let compiled = self.session.compiled.as_ref()?;
        let error = error_of(compiled.stages.get(kind))?;
        let open = self.show_errors;
        let title = div()
            .id("errors-title")
            .debug_selector(|| "errors-title".into())
            .cursor_pointer()
            .child(if open {
                "\u{25be} What went wrong"
            } else {
                "\u{25b8} What went wrong"
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.show_errors = !open;
                cx.notify();
            }));
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(title)
                .when(open, |d| {
                    d.child(
                        div()
                            .debug_selector(|| "errors-body".into())
                            .pl_4()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(
                                blocks(error, kind)
                                    .into_iter()
                                    .map(|block| error_block(block, area, cx)),
                            ),
                    )
                }),
        )
    }
}

/// The row a tab's sub-tabs stand in.
pub(super) fn sub_tab_bar() -> gpui::Div {
    div()
        .debug_selector(|| "sub-tabs".into())
        .flex_none()
        .w_full()
        .flex()
        .flex_wrap()
        .gap_1()
        .px_2()
        .py_1()
        .border_b_1()
        .border_color(rgb(theme::LINE))
        .text_size(theme::size(14.0))
}

/// What the Source tab says of the lines a view lit: `line 9`, or `line 9 +2` for three.
fn lines_lit(lines: &[u32]) -> Option<String> {
    let first = lines.first()?;
    Some(match lines.len() {
        1 => format!("line {first}"),
        n => format!("line {first} +{}", n - 1),
    })
}

fn not_in_this_window(label: &str) -> gpui::Div {
    div()
        .debug_selector(|| "not-yet".into())
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_color(rgb(theme::WEAK))
        .child(format!(
            "The {label} view is not in this window yet. The report has it."
        ))
}

/// One piece of an error.
fn error_block(block: Block, area: &Area, cx: &App) -> gpui::Div {
    let words = |text: String| area.words(text, cx);
    let faint = |text: String| words(text).text_color(rgb(theme::WEAK));
    let code = |text: String| {
        words(text)
            .font_family(theme::MONO)
            .text_size(theme::size(14.0))
    };
    match block {
        Block::Heading(text) => words(text).text_lg(),
        Block::Message(text) => words(text).text_color(rgb(theme::ERROR)),
        Block::Text(text) => words(text),
        Block::Guidance(text) => faint(text).pt_2(),
        Block::Fact {
            label,
            value,
            code: is_code,
            alarming,
        } => div()
            .flex()
            .flex_wrap()
            .gap_3()
            .child(faint(label.to_owned()))
            .child(if is_code { code(value) } else { words(value) })
            .when(alarming, |d| d.text_color(rgb(theme::ERROR))),
        Block::List { title, items } => div()
            .pt_2()
            .child(words(title))
            .children(items.into_iter().map(|item| code(item).pl_4())),
        Block::Diagnostic {
            severity,
            is_error,
            code: number,
            message,
            notes,
        } => div()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(words(severity).text_color(if is_error {
                        rgb(theme::ERROR)
                    } else {
                        theme::outcome(hrw::worker::Outcome::Flagged, true)
                    }))
                    .children(number.map(|number| code(format!("[{number}]"))))
                    .child(words(message).min_w_0()),
            )
            .children(
                notes
                    .into_iter()
                    .map(|note| faint(format!("note: {note}")).pl_4()),
            ),
    }
}
