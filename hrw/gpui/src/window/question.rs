//! **Asking Claude**: pointing at things, the box a question is typed in, and the files that
//! carry both to the conversation. `hrw::asking` says what a question carries; this file
//! decides when, and draws the box. `chat.rs` draws the conversation.
//!
//! HRW never answers a question itself (charter Decision 26): Claude, in the conversation
//! in VS Code, does.

use super::*;
use crate::plots::CurvePlace;
use hrw::asking::{
    Capture, PointedAt, always_summary, emit, point_json, question_outcome, stage_ir_count,
    status_line, take_question,
};
use hrw::bridge::{self, AskRequest, Seg};
use hrw::chat::{Place, PointAt, Pointed};
use hrw::colors::{self, rgb24};
use hrw::diagnostics;
use hrw::pointing::PointOrigin;
use serde_json::json;

/// What goes with the next question.
pub(super) struct Asking {
    pub(super) field: Entity<TextField>,
    pointed_at: Option<PointedAt>,
    /// Where the reader was when they pointed at it. `None` for a whole stage or the model,
    /// which are wherever the reader is when they ask.
    pointed_from: Option<Place>,
    /// One counter for points and questions, so a question's number and its context's can
    /// be compared.
    seq: u64,
    /// Why the last context could not be written. Shown, because the bar would otherwise
    /// claim something Claude does not have.
    error: Option<String>,
    /// Whether the plot is marked at what is pointed at (`keep_mark_with_point`).
    curve_marked: bool,
}

/// What is on screen, as the files that describe it want it.
pub(super) struct Screen {
    sub_view: Option<String>,
    source: Option<SourceView>,
    log: bool,
    shown: Option<views::Shown>,
}

impl Screen {
    pub(super) fn view(&self) -> bridge::View<'_> {
        bridge::View {
            stage_view: self.sub_view.as_deref(),
            source_view: self.source.map(SourceView::name),
            viewing_log: self.log,
            animation: self.shown.as_ref().map(|shown| bridge::AnimationView {
                which: shown.which,
                frame: shown.step,
                frame_count: shown.steps,
                frame_context: shown.says.clone(),
            }),
        }
    }
}

impl Asking {
    pub(super) fn new(cx: &mut Context<HrwWindow>) -> Self {
        let field = cx.new(|cx| TextField::new("question", "Ask Claude\u{2026}", cx).wrapped());
        cx.subscribe(&field, |this, _, event: &FieldEvent, cx| {
            if *event == FieldEvent::Submitted {
                this.ask(cx);
            }
        })
        .detach();
        Self {
            field,
            pointed_at: None,
            pointed_from: None,
            seq: 0,
            error: None,
            curve_marked: false,
        }
    }

    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }
}

impl HrwWindow {
    /// What is pointed at, if anything.
    pub fn pointed_at(&self) -> Option<&PointedAt> {
        self.asking.pointed_at.as_ref()
    }

    /// Make something the subject of the next question, and write it for Claude to read.
    /// `request` is a verb only where the gesture named one; a click names none.
    pub fn point_at(
        &mut self,
        kind: PointKind,
        request: Option<AskRequest>,
        cx: &mut Context<Self>,
    ) {
        if self.session.compiled.is_none() {
            return;
        }
        // Opening a stage is only going there: it does not replace something pointed at on
        // purpose (2026-12-27; every question says which tab it was asked on).
        let opens_a_stage = matches!(kind, PointKind::Stage);
        let on_purpose = |point: &PointedAt| !matches!(point.kind, PointKind::Stage);
        if opens_a_stage && self.asking.pointed_at.as_ref().is_some_and(on_purpose) {
            return;
        }
        let target = match &kind {
            PointKind::Node(path) => bridge::describe_path(path),
            PointKind::ClassNode { class, path } => {
                format!("{} in {}", bridge::describe_path(path), class.name)
            }
            PointKind::Stage => format!("stage \u{201c}{}\u{201d}", self.stage.name()),
            _ => format!(
                "model \u{201c}{}\u{201d}",
                self.session
                    .asked
                    .as_ref()
                    .map(Asked::name)
                    .unwrap_or_default()
            ),
        };
        diagnostics::record_action("point-at", format!("in {}", self.stage.name()));
        let stage = (!matches!(kind, PointKind::ClassNode { .. })).then_some(self.stage);
        let shown = target.clone();
        let at = match &kind {
            PointKind::Node(path) => Some(PointAt::Node {
                stage: self.stage.slug().to_owned(),
                path: bridge::describe_path(path),
            }),
            PointKind::ClassNode { class, .. } => Some(PointAt::Class {
                name: class.name.clone(),
            }),
            _ => None,
        };
        let from = at.map(|at| self.pointed_place(shown.clone(), at, cx));
        self.set_point(target, &shown, kind, stage, request, from, cx);
        if !opens_a_stage {
            // What it is pointed at for is typed in that column.
            self.reveal_chat();
        }
    }

    /// **Make a place on a plotted curve the subject of the next question**, with what the
    /// run and its records say there (`hrw::curve_point`).
    pub fn point_at_curve(&mut self, place: CurvePlace, cx: &mut Context<Self>) {
        let (Some(plots), Some(compiled)) = (&self.plots, &self.session.compiled) else {
            return;
        };
        let samples = plots.read(cx).samples(&place);
        let reach = plots.read(cx).mark_reach();
        let (Some(first), Some(last)) = (samples.first(), samples.last()) else {
            return;
        };
        let (from, to) = (first.0, last.0);
        let events = match &self.session.run {
            Run::Done(run) => run["events"].clone(),
            _ => Value::Null,
        };
        let data = self
            .session
            .ran
            .as_ref()
            .and_then(|r| r.result.as_ref().ok());
        let facts = data.and_then(|data| {
            // The plot's samples are the run's, in its order.
            let same = |i: usize, t: f64| data.times.get(i) == Some(&t);
            if !(same(place.from, from) && same(place.to, to)) {
                return None;
            }
            let run = hrw::curve_point::Run {
                data,
                events: &events,
                index_reduction: compiled.stages.index_reduction.value.as_ref(),
                events_stage: compiled.stages.events.value.as_ref(),
            };
            run.facts(&place.name, place.from, place.to, reach)
        });
        let facts = facts.unwrap_or_else(|| hrw::curve_point::samples_only(&place.name, &samples));
        let says = hrw::curve_point::describe(&place.name, from, to);
        let at = PointAt::Curve {
            name: place.name.clone(),
            from,
            to,
        };
        let from = Some(self.pointed_place(says.clone(), at, cx));
        diagnostics::record_action("point-at-curve", says.clone());
        self.set_point(
            says.clone(),
            &says,
            PointKind::Curve {
                facts: std::sync::Arc::new(facts),
            },
            Some(StageKind::Simulation),
            None,
            from,
            cx,
        );
        self.reveal_chat();
    }

    /// Whether what is pointed at is a place on a curve.
    fn points_at_curve(&self) -> bool {
        let point = self.asking.pointed_at.as_ref();
        point.is_some_and(|p| matches!(p.kind, PointKind::Curve { .. }))
    }

    /// Drop a point on a curve whose run is going away.
    pub(super) fn forget_curve_point(&mut self, cx: &App) {
        if self.points_at_curve() {
            self.forget_point(cx);
        }
    }

    /// The plot's mark goes when the point does. Called as the window is drawn, because a
    /// point is dropped in several places.
    pub(super) fn keep_mark_with_point(&mut self, cx: &mut Context<Self>) {
        let points = self.points_at_curve();
        if self.asking.curve_marked
            && !points
            && let Some(plots) = &self.plots
        {
            plots.update(cx, |plots, cx| plots.mark(None, cx));
        }
        self.asking.curve_marked = points;
    }

    /// Where the reader is, with what they pointed at there.
    fn pointed_place(&self, says: String, at: PointAt, cx: &App) -> Place {
        Place {
            point: Some(Pointed { says, at }),
            ..self.place_now(cx)
        }
    }

    /// Make the selected text the subject of the next question.
    pub fn point_at_selection(&mut self, cx: &mut Context<Self>) {
        let text = Selection::text(cx);
        if text.trim().is_empty() {
            return;
        }
        let area = Selection::area(cx);
        let origin = match area.as_ref() {
            source::SOURCE_AREA => PointOrigin::ModelSource,
            log::LOG_AREA => PointOrigin::Log,
            source_summary::SUMMARY_AREA => PointOrigin::SourceSummary,
            // A walk's sections each select in their own area, and say which they are.
            other if walk::walk_section(other).is_some() => PointOrigin::Walk {
                section: walk::walk_section(other).unwrap_or_default().to_owned(),
            },
            other => match chat::chat_area(other) {
                Some((number, answer)) => PointOrigin::Chat { number, answer },
                None => PointOrigin::StagePane {
                    stage: self.stage,
                    sub_view: self.sub_view_slug(),
                },
            },
        };
        let shown = quoted(&text);
        let (says, at) = match &origin {
            PointOrigin::ModelSource => {
                let line = Selection::place(cx).map_or(1, |(_, from, _)| from.0 as u32 + 1);
                let first = text.lines().next().unwrap_or_default().trim().to_owned();
                (
                    format!("line {line}: {shown}"),
                    PointAt::Source { line, text: first },
                )
            }
            PointOrigin::Chat { number, .. } => (shown.clone(), PointAt::Chat { number: *number }),
            _ => (shown.clone(), PointAt::Here),
        };
        let from = Some(self.pointed_place(says, at, cx));
        diagnostics::record_action("point-at-selection", origin.describe());
        Selection::close_menu(cx);
        // It is in no stage's result, so it claims none.
        self.set_point(
            text,
            &shown,
            PointKind::Selection { origin },
            None,
            None,
            from,
            cx,
        );
        self.reveal_chat();
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "each is one independent fact about the point; a struct would only rename them"
    )]
    fn set_point(
        &mut self,
        target: String,
        shown: &str,
        kind: PointKind,
        stage: Option<StageKind>,
        request: Option<AskRequest>,
        from: Option<Place>,
        cx: &mut Context<Self>,
    ) {
        let seq = self.asking.next_seq();
        self.asking.pointed_from = from;
        self.asking.pointed_at = Some(PointedAt {
            seq,
            target,
            kind,
            stage,
            request,
        });
        self.write_context(None, cx);
        // Success is silent: the box names the point. A failure, and the debugger's next
        // step, are said.
        let result = match &self.asking.error {
            Some(e) => Err(std::io::Error::other(e.clone())),
            None => Ok(PathBuf::new()),
        };
        self.notice = status_line(seq, shown, request, result);
        cx.notify();
    }

    /// What a right click on selected text offers.
    pub(super) fn selection_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let at = cx.try_global::<Selection>()?.menu?;
        // A variable's name in the source, right-clicked: the name's own entries too.
        let identifier = self.identifier_menu.clone().filter(|menu| {
            let (line, range) = &menu.at;
            Selection::place(cx).is_some_and(|(area, from, to)| {
                area == super::source::SOURCE_AREA
                    && from == (*line, range.start)
                    && to == (*line, range.end)
            })
        });
        let mut entries = menu_box("selection-menu")
            .relative()
            .child(super::menus::record_bounds(self.selection_menu_at.clone()))
            .child(
                menu_item("copy-selection", "Copy", Some("Ctrl+C"), true)
                    .on_hover(cx.listener(Self::close_plot_submenu))
                    .on_click(|_, _, cx| {
                        Selection::copy(cx);
                        Selection::close_menu(cx);
                    }),
            )
            .child(
                menu_item("point-at-selection", "Point at selection", None, true)
                    .tooltip(tip(
                        "Make this text the subject of your next question, and type it below.",
                    ))
                    .on_hover(cx.listener(Self::close_plot_submenu))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.point_at_selection(cx);
                        // The next thing the reader does is type.
                        let field = this.asking.field.focus_handle(cx);
                        window.focus(&field, cx);
                    })),
            );
        let mut submenu = None;
        if let Some(menu) = &identifier {
            // As a click on the name does: every instance, or the one.
            let follows = if menu.instances.is_empty() {
                vec![menu.name.clone()]
            } else {
                menu.instances.clone()
            };
            let label = match follows.len() {
                1 => format!("Follow {}", follows[0]),
                n => format!("Follow all {n} instances"),
            };
            entries = entries
                .child(
                    menu_item("follow-identifier", label, None, true)
                        .tooltip(tip(
                            "Follow through every stage, as a click on the name does",
                        ))
                        .on_hover(cx.listener(Self::close_plot_submenu))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            Selection::close_menu(cx);
                            this.follow_all(follows.clone(), cx);
                        })),
                )
                .child(match self.why_not_plottable(&menu.instances, cx) {
                    // Nothing to offer: the item says why, rather than opening a submenu of
                    // greyed entries that reads as broken (Doug, 2026-12-23, on a parameter).
                    Some(why) => menu_item(
                        "plot-identifier",
                        format!("Add to plot: {why}"),
                        None,
                        false,
                    )
                    .on_hover(cx.listener(Self::close_plot_submenu))
                    .into_any_element(),
                    None => menu_item("plot-identifier", "Add to plot", Some("\u{25b8}"), true)
                        .relative()
                        .when(self.plot_submenu_open, |item| item.bg(rgb(theme::SELECTED)))
                        .child(super::menus::record_bounds(self.plot_item_at.clone()))
                        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            if *hovered && !this.plot_submenu_open {
                                this.plot_submenu_open = true;
                                cx.notify();
                            }
                        }))
                        // Opens, never closes: the pointer opened it on its way here.
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.plot_submenu_open = true;
                            cx.notify();
                        }))
                        .into_any_element(),
                });
            if self.plot_submenu_open && self.why_not_plottable(&menu.instances, cx).is_none() {
                submenu = Some(self.plot_submenu(&menu.instances, cx));
            }
        }
        // One row holds the menu and its submenu, so a click in either is inside.
        Some(gpui::deferred(
            gpui::anchored()
                .position(at + gpui::point(px(2.0), px(2.0)))
                .snap_to_window()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            Selection::close_menu(cx);
                            this.plot_submenu_open = false;
                        }))
                        .child(entries)
                        .children(submenu),
                ),
        ))
    }

    /// **Why none of a name's instances can be plotted**, or `None` when one can. Rumoca's
    /// run publishes a curve for each variable it integrates or computes, and none for a
    /// parameter or a constant, whose value is fixed for the run.
    fn why_not_plottable(&self, instances: &[String], cx: &App) -> Option<&'static str> {
        let Some(plots) = &self.plots else {
            return Some("run the model first");
        };
        let missing = plots.read(cx).missing(instances);
        if missing.len() < instances.len() {
            return None;
        }
        // Why, only when the DAE says so: a parameter or constant is not integrated, so it
        // has no curve. Anything else the run does not plot is said without a cause
        // (sweep, 2026-12-23: the cause was asserted for every name).
        let identifiers = self
            .session
            .compiled
            .as_ref()
            .and_then(|c| c.trees.identifiers());
        let fixed = !instances.is_empty()
            && instances.iter().all(|name| {
                identifiers
                    .and_then(|known| known.variables.get(name))
                    .is_some_and(|v| v.kind == "parameter" || v.kind == "constant")
            });
        Some(if fixed {
            "the run has no curve for it: the DAE makes it a parameter or constant"
        } else {
            "the run has no curve for it"
        })
    }

    /// [`Self::why_not_plottable`], for tests.
    pub fn why_not_plottable_for_test(
        &self,
        instances: &[String],
        cx: &App,
    ) -> Option<&'static str> {
        self.why_not_plottable(instances, cx)
    }

    /// The pointer on another entry closes the Add to plot submenu.
    fn close_plot_submenu(&mut self, hovered: &bool, _: &mut Window, cx: &mut Context<Self>) {
        if *hovered && self.plot_submenu_open {
            self.plot_submenu_open = false;
            cx.notify();
        }
    }

    /// **The Add to plot submenu**: *All* first when there are several instances, then each
    /// instance; one the run does not plot is greyed with the reason. Opened only when
    /// one can be plotted (`why_not_plottable`). Level with its item, beside the menu.
    fn plot_submenu(&self, instances: &[String], cx: &mut Context<Self>) -> gpui::AnyElement {
        let plotted: Vec<bool> = match &self.plots {
            Some(plots) => {
                let missing = plots.read(cx).missing(instances);
                instances.iter().map(|n| !missing.contains(n)).collect()
            }
            None => vec![false; instances.len()],
        };
        let mut items = Vec::new();
        let available: Vec<String> = instances
            .iter()
            .zip(&plotted)
            .filter(|(_, on)| **on)
            .map(|(n, _)| n.clone())
            .collect();
        if instances.len() > 1 {
            let all = available.clone();
            items.push(
                menu_item(
                    "plot-all",
                    // Counts what it adds: the instances the run plots.
                    format!("All {} plotted instances", available.len()),
                    None,
                    !all.is_empty(),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.add_to_plot(&all, cx)))
                .into_any_element(),
            );
        }
        // GPUI wants each element's id to live as long as the program, so each instance
        // takes its id from its name.
        for (name, on) in instances.iter().zip(&plotted) {
            let one = vec![name.clone()];
            items.push(
                div()
                    .id(SharedString::from(format!("plot-instance:{name}")))
                    .debug_selector({
                        let name = name.clone();
                        move || format!("menu-item:plot-instance:{name}")
                    })
                    .px_3()
                    .py_1()
                    .whitespace_nowrap()
                    .map(|row| {
                        if *on {
                            row.cursor_pointer()
                                .hover(|row| row.bg(rgb(theme::SELECTED)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.add_to_plot(&one, cx);
                                }))
                        } else {
                            row.text_color(rgb(theme::WEAK)).opacity(0.6)
                        }
                    })
                    .when(!*on && self.plots.is_some(), |row| {
                        row.tooltip(tip("Not one of the run's curves"))
                    })
                    .child(name.clone())
                    .into_any_element(),
            );
        }
        let drop = (self.plot_item_at.get().top() - self.selection_menu_at.get().top() - px(4.0))
            .max(px(0.0));
        div()
            .mt(drop)
            .child(menu_box("plot-submenu").children(items))
            .into_any_element()
    }

    /// Put these curves on the plot, keeping those already there, and show the plots.
    pub(super) fn add_to_plot(&mut self, names: &[String], cx: &mut Context<Self>) {
        Selection::close_menu(cx);
        self.plot_submenu_open = false;
        let Some(plots) = self.plots.clone() else {
            return;
        };
        self.views.insert(StageKind::Simulation, "Plots".to_owned());
        self.select(Tab::Stage(StageKind::Simulation), cx);
        plots.update(cx, |p, cx| p.add_curves(names, cx));
    }

    /// Stop pointing. Claude keeps the standing context only.
    pub fn clear_point(&mut self, cx: &mut Context<Self>) {
        if let Some(point) = self.asking.pointed_at.take() {
            let detail = format!("{} (cleared with its \u{d7})", point.target);
            diagnostics::record_action("point-dropped", detail);
        }
        self.asking.error = None;
        self.asking.next_seq();
        self.write_context(None, cx);
        cx.notify();
    }

    /// The reader has left the stages for the source: a stage that was the subject only
    /// because its tab was opened no longer is.
    pub(super) fn forget_stage_point(&mut self, cx: &mut Context<Self>) {
        let point = self.asking.pointed_at.as_ref();
        if point.is_some_and(|p| matches!(p.kind, PointKind::Stage)) {
            self.clear_point(cx);
        }
    }

    /// Send the question in the field, with the context as it is now.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        let mut draft = self.asking.field.read(cx).text().to_owned();
        let Some(question) = take_question(&mut draft) else {
            return;
        };
        let seq = self.asking.next_seq();
        let place = self.question_place(cx);
        let asked = self.write_context(Some((seq, &question, &place)), cx);
        match question_outcome(asked) {
            Ok(number) => {
                let field = self.asking.field.clone();
                field.update(cx, |field, cx| field.set_text("", cx));
                // What was pointed at stays with the question, and the next starts afresh
                // (Doug, 2026-12-27).
                if let Some(point) = self.asking.pointed_at.take() {
                    let detail = format!("{} (sent with question {number})", point.target);
                    diagnostics::record_action("point-dropped", detail);
                }
                self.asking.next_seq();
                self.write_context(None, cx);
                self.notice = None;
                self.chat_sent(cx);
            }
            // The question stays in the field: nothing is lost but a retry.
            Err(notice) => self.notice = Some(notice),
        }
        cx.notify();
    }

    /// Where the next question is asked: where something was pointed at, if it was, else
    /// where the reader is.
    pub fn question_place(&self, cx: &App) -> Place {
        let Some(point) = &self.asking.pointed_at else {
            return self.place_now(cx);
        };
        match (&point.kind, &self.asking.pointed_from) {
            (PointKind::File, _) => self.pointed_place(point.target.clone(), PointAt::Here, cx),
            (PointKind::Stage, _) | (_, None) => self.place_now(cx),
            (_, Some(from)) => from.clone(),
        }
    }

    /// Write `focus.json`, and the question's own file when there is one.
    fn write_context(
        &mut self,
        question: Option<(u64, &str, &Place)>,
        cx: &App,
    ) -> Option<std::io::Result<u64>> {
        let compiled = self.session.compiled.clone();
        let (no_stages, no_definitions) = (Default::default(), Default::default());
        let screen = self.screen(cx);
        let capture = Capture {
            opened_file: compiled.as_ref().map(|c| c.path.as_path()),
            unit: compiled
                .as_ref()
                .and_then(|c| c.parse_facts.as_ref())
                .map_or(&[], |facts| &facts.files),
            model: compiled.as_ref().and_then(|c| c.model.as_deref()),
            stages: compiled.as_ref().map_or(&no_stages, |c| &c.stages),
            def_index: compiled
                .as_ref()
                .map_or(&no_definitions, |c| c.trees.definitions()),
            libraries: self
                .settings
                .libraries
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            stage: self.stage,
            view: screen.view(),
        };
        let point = self.asking.pointed_at.as_ref();
        let question = question.map(|(seq, text, place)| bridge::Question {
            seq,
            text,
            place,
            folder: self.talk.folder(),
        });
        let emitted = emit(capture, point, self.asking.seq, question.as_ref());
        if let Some(written) = emitted.written {
            self.asking.error = written.err();
        }
        emitted.asked
    }

    /// What is on screen now.
    pub(super) fn screen(&self, cx: &App) -> Screen {
        Screen {
            sub_view: self.sub_view_slug().filter(|_| self.tab != Tab::Source),
            source: (self.tab == Tab::Source).then_some(self.source_view),
            log: self.tab == Tab::Log,
            shown: self.view_on_screen().and_then(|view| view.shown(cx)),
        }
    }

    /// The sub-tab on screen, when the stage has several.
    fn sub_view_slug(&self) -> Option<String> {
        (!self.sub_views(self.stage).is_empty()).then(|| self.view(self.stage))
    }

    /// A new compile has come in. A point that still names something is written again,
    /// with the new values; one that no longer does is dropped, and the reader is told.
    pub(super) fn renew_point(&mut self, cx: &App) {
        let Some(point) = &self.asking.pointed_at else {
            return;
        };
        let gone = match (&point.kind, point.stage, &self.session.compiled) {
            (PointKind::Node(path), Some(stage), Some(compiled)) => {
                let value = &compiled.stages.get(stage).value;
                !value.as_ref().is_some_and(|v| bridge::node_exists(v, path))
            }
            // The run it is on belongs to the last compile, and so do a class's own tree
            // and the selected text, which the point carries as they were.
            (
                PointKind::Curve { .. } | PointKind::ClassNode { .. } | PointKind::Selection { .. },
                ..,
            ) => true,
            _ => false,
        };
        if gone {
            let target = point.target.clone();
            self.asking.pointed_at = None;
            self.notice = Some(format!(
                "point dropped \u{2014} {target} is from before this compile; point at it again"
            ));
            diagnostics::record_action("point-dropped", target);
            // The file says so too: Claude's prompt hook reads it on every message, and
            // would otherwise go on naming the point the box no longer shows.
            self.asking.next_seq();
        }
        self.write_context(None, cx);
    }

    /// Forget what was pointed at, when another model is opened, and say so in
    /// `focus.json`, which would otherwise go on naming the last model's point.
    pub(super) fn forget_point(&mut self, cx: &App) {
        let had_point = self.asking.pointed_at.take().is_some();
        self.asking.error = None;
        if had_point {
            self.asking.next_seq();
            self.write_context(None, cx);
        }
    }

    // ---- What the prompt hook and a crash file read ----

    /// What this window is showing, as `session.json` and a crash file have it.
    pub fn snapshot(&self) -> Value {
        let compiled = self.session.compiled.as_ref();
        let model = compiled.and_then(|c| c.model.clone());
        // The view whose file was written, not the one on screen: a tree publishes none.
        let published = self.view_written.clone();
        let stages = compiled.map(|c| {
            c.stages
                .as_stage_pairs()
                .iter()
                .map(|(name, value)| json!({ "stage": name, "has_ir": value.is_some() }))
                .collect::<Vec<_>>()
        });
        json!({
            "window": "gpui",
            "opened": self.session.asked.as_ref().map(Asked::id),
            "model": model,
            "chat_open": self.settings.layout.show_chat,
            "walk_column_open": self.settings.layout.show_walk,
            "source_view": (self.tab == Tab::Source).then(|| self.source_view.name()),
            "stage_tab": self.stage.name(),
            "sub_view": self.sub_view_slug(),
            "view_published": published,
            "viewing_log": self.tab == Tab::Log,
            "compiling": self.session.compiling,
            "navigation": self.class_trail(),
            "context": {
                "seq": self.asking.seq,
                "pointing_at": self.asking.pointed_at.as_ref().map(point_json),
                "last_emission_error": self.asking.error,
                "status_line": self.notice,
            },
            "simulation": {
                "running": self.session.run == Run::Going,
                "has_data": self.plots.is_some(),
                "t_end": self.session.t_end,
                // The curves on the trajectories plot and its time window, filled in by
                // `snapshot_with_plots`, which can read the plots.
                "shown": Value::Null,
                "window": Value::Null,
            },
            "walk": self.walk_snapshot(),
            "stages": stages,
            "counts": { "log_entries": self.session.log.len() },
        })
    }

    /// [`snapshot`](Self::snapshot), with the curves on the trajectories plot and its time
    /// window, which only a `cx` can read from the plots.
    pub fn snapshot_with_plots(&self, cx: &App) -> Value {
        let mut snapshot = self.snapshot();
        if let Some(plots) = &self.plots {
            let (shown, x, _) = plots.read(cx).on_screen();
            snapshot["simulation"]["shown"] = json!(shown);
            snapshot["simulation"]["window"] = json!([x.0, x.1]);
        }
        snapshot
    }

    /// Keep `session.json` describing this window. Called as the window is drawn; it
    /// writes only when something was done since the last time.
    pub(super) fn record_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.publish_view();
        self.keep_mark_with_point(cx);
        diagnostics::set_snapshot(self.snapshot_with_plots(cx));
        let compiled = self.session.compiled.as_ref();
        let model = compiled.and_then(|c| c.model.clone());
        // Written before drawing, so that a death while drawing leaves a record of what
        // was being drawn.
        diagnostics::begin_render(format!(
            "gpui {:?}/{} model={}",
            self.tab,
            self.sub_view_slug().as_deref().unwrap_or("-"),
            model.as_deref().unwrap_or("-"),
        ));
        cx.on_next_frame(window, |_, _, _| diagnostics::end_render());
        diagnostics::flush_session();
    }

    /// Keep `view.json` holding what the view on screen is drawn from. A view with none
    /// (the Log, a tree, whose stage is a file of its own) leaves no file, because an old
    /// one would pass for a current one.
    fn publish_view(&mut self) {
        let slug = self.sub_view_slug();
        let shown = match (self.tab, &self.session.page, slug) {
            (Tab::Stage(stage), Some(page), Some(slug)) if stage != StageKind::Simulation => {
                let of = page["report_id"].as_str().unwrap_or_default().to_owned();
                Some((format!("{}/{slug}", stage.slug()), of, stage, slug))
            }
            _ => None,
        };
        let wanted = shown
            .as_ref()
            .map(|(view, of, ..)| (view.clone(), of.clone()));
        if self.published == wanted {
            return;
        }
        let content = shown.and_then(|(_, _, stage, slug)| match slug.as_str() {
            "Summary" => Some(json!({ "summary": self.summary(stage) })),
            "Tree" => None,
            slug => views::published(stage, slug, self.session.page.as_ref()?),
        });
        let view = wanted.as_ref().map(|(view, _)| view.as_str());
        let view = view.filter(|_| content.is_some());
        match bridge::write_view(view, content.as_ref()) {
            Ok(()) => self.view_written = view.map(str::to_owned),
            Err(e) => {
                // Whether the old file is still there is not known, so name none.
                self.view_written = None;
                self.asking.error = Some(format!("view.json: {e}"));
            }
        }
        self.published = wanted;
    }

    // ---- The box ----

    /// The name of the tab on screen.
    pub(super) fn tab_name(&self) -> &'static str {
        match self.tab {
            Tab::Source => "Source",
            Tab::Log => "Log",
            Tab::Stage(stage) => stage.name(),
        }
    }

    /// **Where a question is typed**, under the conversation, with a line above it
    /// that says what goes with it: where the reader is, and what they pointed at.
    pub(super) fn question_box(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let compiled = self.session.compiled.as_ref();
        let always = always_summary(
            compiled.and_then(|c| c.model.as_deref()),
            self.session.asked.is_some().then(|| self.tab_name()),
            compiled.map_or(0, |c| stage_ir_count(&c.stages)),
            compiled.map_or(0, |c| c.trees.definitions().len()),
        );
        let place = self.question_place(cx);
        let point_colour = rgb24(colors::CONTEXT_POINT);
        let point = self
            .asking
            .pointed_at
            .as_ref()
            // The tab's own name says a stage, unless it is not the one on screen.
            .filter(|p| {
                let on_screen = self.tab != Tab::Source && p.stage == Some(self.stage);
                !matches!(p.kind, PointKind::Stage) || !on_screen
            })
            .map(|point| {
                let says = place.point.as_ref().map(|p| p.says.clone());
                div()
                    .debug_selector(|| "pointing-at".into())
                    .max_w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(point_colour))
                    .text_color(rgb(point_colour))
                    .child(div().min_w_0().truncate().child(format!(
                        "\u{2316} {}",
                        says.unwrap_or_else(|| point.target.clone())
                    )))
                    .when(point.request.is_some(), |chip| {
                        chip.child(weak("for the debugger").flex_none())
                    })
                    .child(
                        button("clear-point", "\u{d7}", true)
                            .tooltip(tip("Stop pointing at this"))
                            .on_click(cx.listener(|this, _, _, cx| this.clear_point(cx))),
                    )
            });
        let error = self.asking.error.as_ref().map(|e| {
            div()
                .debug_selector(|| "context-error".into())
                .text_color(rgb(theme::ERROR))
                .child(format!("\u{26a0} not emitted \u{2014} {e}"))
        });
        div()
            .debug_selector(|| "question-box".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(theme::size(13.0))
            .child(
                div()
                    .id("goes-with")
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_2()
                    .gap_y_1()
                    .tooltip(tip(format!(
                        "What Claude gets with your next question. Always: {always}."
                    )))
                    .child(weak("With your question:").flex_none())
                    .child(
                        div()
                            .debug_selector(|| "question-place".into())
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(rgb24(colors::CONTEXT_ALWAYS)))
                            .child(place.says),
                    )
                    .children(point),
            )
            .children(error)
            .child(self.asking.field.clone())
    }
}

/// Selected text on one line, and no longer than the bar has room for. Claude gets all of it.
fn quoted(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = flat.chars().take(60).collect();
    let more = if short.len() < flat.len() {
        "\u{2026}"
    } else {
        ""
    };
    format!("\u{201c}{short}{more}\u{201d}")
}

/// The tree's own clicks, as points.
pub(super) fn node(path: &[Seg]) -> PointKind {
    PointKind::Node(path.to_vec())
}
