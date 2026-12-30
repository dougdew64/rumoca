//! **The chat**: the conversation in VS Code, seen from HRW (charter Decision 26). The
//! left column shows the questions asked here and Claude's answers; the box under them is
//! where the next question is typed, with a line above it that says what goes with it. The
//! source and the stages are beside it, so an answer is read next to what it is about.
//!
//! `hrw::chat` owns the files and says who writes each; this file draws them, and does one
//! thing more: **a click on what a question was asked about goes back there**
//! ([`HrwWindow::go_back`]), or says why it cannot. It never lands somewhere that only
//! looks like the place.

use std::time::{Duration, SystemTime};

use super::*;
use crate::markdown::{LinkClicked, Note};
use hrw::chat::{Chat, Claude, ModelAt, Place, PlotsAt, PointAt, Turn, WalkAt};
use hrw::compile_report::CheckedStop;
use links::Then;

/// How often the conversation's folder is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How many questions are drawn until the reader asks for the earlier ones.
const SHOWN_AT_FIRST: usize = 30;

/// A turn's text is selected in an area of its own: `chat-question:7`, `chat-answer:7`.
const QUESTION_AREA: &str = "chat-question:";
const ANSWER_AREA: &str = "chat-answer:";

/// The question a selection in the chat came from, by its area, and whether it is in the
/// answer: `None` when the area is not the chat's.
pub(super) fn chat_area(area: &str) -> Option<(u64, bool)> {
    let (number, answer) = match area.strip_prefix(ANSWER_AREA) {
        Some(number) => (number, true),
        None => (area.strip_prefix(QUESTION_AREA)?, false),
    };
    Some((number.parse().ok()?, answer))
}

/// The chat, as the window holds it.
pub(super) struct Talk {
    chat: Chat,
    /// Each answer, drawn.
    answers: HashMap<u64, Entity<Note>>,
    scroll: gpui::ScrollHandle,
    /// Every question is drawn, not only the latest.
    all: bool,
    /// How many times the folder has been looked at, up to two. An answer is taken in at its
    /// second look, so what the first two find is history, not news.
    looks: u8,
    /// Where a click is taking the reader, while a compile or a run it needs is going.
    returning: Option<Place>,
}

impl Talk {
    pub(super) fn new() -> Self {
        Self {
            chat: Chat::new(PathBuf::from(bridge::CHAT_DIR)),
            answers: HashMap::new(),
            scroll: gpui::ScrollHandle::new(),
            all: false,
            looks: 0,
            returning: None,
        }
    }

    pub(super) fn folder(&self) -> &std::path::Path {
        &self.chat.folder
    }

    /// The questions drawn now.
    fn shown(&self) -> &[Turn] {
        let turns = &self.chat.turns;
        let hidden = turns.len().saturating_sub(SHOWN_AT_FIRST);
        if self.all { turns } else { &turns[hidden..] }
    }

    /// Scroll to a question, so its answer is read from the start.
    fn show_turn(&mut self, number: u64) {
        if self.shown().iter().all(|turn| turn.number != number) {
            self.all = true;
        }
        if let Some(i) = self.shown().iter().position(|turn| turn.number == number) {
            // The first child is the space that keeps a short conversation at the bottom.
            self.scroll.scroll_to_top_of_item(i + 1);
        }
    }

    pub(super) fn forget_return(&mut self) {
        self.returning = None;
    }
}

impl HrwWindow {
    // ---- Taking the conversation in ----

    /// Look at the conversation for as long as the window is open. The real window starts
    /// this (`HrwWindow::new`); a test calls [`Self::look_at_chat`] itself.
    pub(super) fn watch_chat(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, Self::look_at_chat).is_err() {
                    return; // the window has closed
                }
                cx.background_executor().timer(LOOK_EVERY).await;
            }
        })
        .detach();
    }

    /// Take in what is new in the conversation's folder.
    pub fn look_at_chat(&mut self, cx: &mut Context<Self>) {
        let (changed, answered) = self.talk.chat.look(SystemTime::now());
        for &number in &answered {
            let answer = self.talk.chat.turn(number).and_then(|t| t.answer.clone());
            let Some(answer) = answer else {
                self.talk.answers.remove(&number);
                continue;
            };
            let area = format!("{ANSWER_AREA}{number}");
            let note = cx.new(|_| Note::new(&answer).fitted().named(area));
            cx.subscribe(&note, move |this, _, LinkClicked(target), cx| {
                this.follow_answer_link(number, target, cx);
            })
            .detach();
            self.talk.answers.insert(number, note);
        }
        if self.talk.looks < 2 {
            self.talk.looks += 1;
            self.talk.scroll.scroll_to_bottom();
        } else if let Some(&number) = answered.last() {
            hrw::diagnostics::record_action("chat-answer", format!("question {number}"));
            self.talk.show_turn(number);
            if !self.settings.layout.show_chat {
                self.notice = Some(format!(
                    "Claude has answered question {number}. View \u{2192} Chat (Ctrl+B) shows it."
                ));
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Keep the conversation in this folder: a test's own, not HRW's.
    pub fn use_chat_folder(&mut self, folder: PathBuf) {
        self.talk = Talk::new();
        self.talk.chat = Chat::new(folder);
    }

    /// A question has been written: show it.
    pub(super) fn chat_sent(&mut self, cx: &mut Context<Self>) {
        self.talk.looks = 2;
        self.look_at_chat(cx);
        self.reveal_chat();
        self.talk.scroll.scroll_to_bottom();
    }

    /// Bring a question of the conversation into view.
    pub fn show_question(&mut self, number: u64, cx: &mut Context<Self>) {
        self.reveal_chat();
        self.talk.show_turn(number);
        cx.notify();
    }

    /// The conversation as the window has it, for tests.
    pub fn chat(&self) -> &Chat {
        &self.talk.chat
    }

    /// An answer as it is drawn, for tests.
    pub fn answer_note(&self, number: u64) -> Option<Entity<Note>> {
        self.talk.answers.get(&number).cloned()
    }

    /// Follow a link in an answer. **A link into a model is followed only while the model
    /// the question was about is on screen**: in another model the same path or line is
    /// something else.
    pub fn follow_answer_link(&mut self, number: u64, target: &str, cx: &mut Context<Self>) {
        if target.contains("://") && !target.starts_with("hrw://") {
            cx.open_url(target);
            return;
        }
        let about = self.talk.chat.turn(number).and_then(|t| t.place.as_ref());
        let about = about.and_then(|place| place.model.clone());
        let asked_text = about.as_ref().and_then(|model| model.text.clone());
        let text_now = self.session.source_text().map(hrw::chat::text_key);
        let into_a_model =
            hrw::links::parse_hrw_link(target).is_some_and(|link| link.requires_model());
        if let Some(model) = about.filter(|m| into_a_model && !self.is_on_screen(m)) {
            self.notice = Some(format!(
                "This link is about {}, which is not the model on screen. Click what question \
                 {number} was asked about to go there first.",
                name_of(&model)
            ));
            cx.notify();
            return;
        }
        self.follow_link(target, cx);
        // The lines and nodes the answer named are those of the text it was asked about.
        if into_a_model && asked_text.is_some() && asked_text != text_now && self.notice.is_none() {
            self.notice = Some(format!(
                "This model's source has changed since question {number} was asked, so the link \
                 may show another line or node than the answer meant."
            ));
            cx.notify();
        }
    }

    // ---- Where a question is asked ----

    /// The model on screen, as a place keeps it.
    fn model_now(&self) -> Option<ModelAt> {
        let (file, library) = match self.session.asked.clone()? {
            Asked::File(file) => (Some(file), None),
            Asked::Library(name) => (None, Some(name)),
        };
        Some(ModelAt {
            file,
            library,
            scenario: self.session.scenario.clone(),
            name: self.session.compiled.as_ref().and_then(|c| c.model.clone()),
            text: self.session.source_text().map(hrw::chat::text_key),
        })
    }

    /// **Where the reader is now**: the model, the walk's stop, the tab and what it shows.
    pub fn place_now(&self, cx: &App) -> Place {
        let stage = match self.tab {
            Tab::Source | Tab::Log => None,
            Tab::Stage(stage) => Some(stage),
        };
        let views = stage.map(|s| self.sub_views(s)).unwrap_or_default();
        let in_source = (self.tab == Tab::Source).then(|| self.source_view.name());
        let view = match in_source {
            Some(name) => Some(name.to_owned()),
            None => stage.filter(|_| !views.is_empty()).map(|s| self.view(s)),
        };
        let label = views
            .iter()
            .find(|(slug, ..)| Some(slug) == view.as_ref())
            .map(|(_, label, _)| label.as_str())
            .or(in_source);
        let plots = self
            .plots
            .as_ref()
            .filter(|_| stage == Some(StageKind::Simulation) && view.as_deref() == Some("Plots"))
            .map(|plots| {
                let plots = plots.read(cx);
                let (curves, (from, to), _) = plots.on_screen();
                PlotsAt {
                    curves,
                    from,
                    to,
                    run_end: plots.full_span().1,
                }
            });
        let walk = self.walk_at();
        let says = Place::describe(
            walk.as_ref().and_then(|walk| walk.stop),
            self.tab_name(),
            label,
            plots.as_ref().map(|p| (p.from, p.to)),
        );
        Place {
            says,
            model: self.model_now(),
            stage: match in_source {
                Some(_) => Some(hrw::chat::SOURCE_TAB.to_owned()),
                None => stage.map(|s| s.slug().to_owned()),
            },
            view,
            step: self.shown(cx).map(|shown| shown.step),
            walk,
            plots,
            point: None,
        }
    }

    // ---- Going back ----

    /// Whether the model a place is in is the one on screen.
    fn is_on_screen(&self, model: &ModelAt) -> bool {
        self.model_now().is_some_and(|now| {
            now.file == model.file
                && now.library == model.library
                && now.scenario == model.scenario
                // A file of several models: the one compiled then.
                && (model.name.is_none() || now.name.is_none() || now.name == model.name)
        })
    }

    /// **Go back to where a question was asked.** Its model is opened first when another is
    /// on screen, and its walk; [`Self::continue_return`] goes on once they are ready.
    pub fn go_back(&mut self, number: u64, cx: &mut Context<Self>) {
        let place = self.talk.chat.turn(number).and_then(|t| t.place.clone());
        let Some(place) = place else {
            return;
        };
        hrw::diagnostics::record_action(
            "chat-go-back",
            format!("question {number}: {}", place.says),
        );
        self.show_dialog(None, cx);
        self.notice = None;
        self.goal = None;
        if let Some(model) = place.model.as_ref().filter(|m| !self.is_on_screen(m)) {
            let on_disk = model.scenario.as_ref().or(model.file.as_ref());
            if let Some(gone) = on_disk.filter(|file| !file.exists()) {
                self.notice = Some(format!("{} is no longer there", gone.display()));
                cx.notify();
                return;
            }
            match (&model.scenario, &model.file, &model.library) {
                (Some(scenario), ..) => self.open_scenario(scenario.clone(), cx),
                (None, Some(file), _) => {
                    if let Some(name) = &model.name {
                        self.session.chosen_model = Some((file.clone(), name.clone()));
                    }
                    self.open_as(Asked::File(file.clone()), false, cx);
                }
                (None, None, Some(name)) => self.open(Asked::Library(name.clone()), cx),
                (None, None, None) => {}
            }
        }
        // After opening, which forgets a return that was going on.
        self.talk.returning = Some(place);
        self.continue_return(cx);
        cx.notify();
    }

    /// Whether a click is still taking the reader somewhere, for tests.
    pub fn is_returning(&self) -> bool {
        self.talk.returning.is_some()
    }

    /// Go on with a return as far as what is on screen allows: called again when a compile's
    /// page or a run arrives.
    pub(super) fn continue_return(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.talk.returning.clone() else {
            return;
        };
        if place.model.is_some() && (self.session.compiling || self.session.page.is_none()) {
            return;
        }
        let mut problems = Vec::new();
        if let Some(walk) = &place.walk {
            if self.walk_at().is_none_or(|open| open.file != walk.file) {
                if walk.file.exists() {
                    self.open_walk(walk.file.clone(), cx);
                } else {
                    problems.push("The walk it was asked in is no longer there.".to_owned());
                }
            }
            // The walk started the run it is about.
            let waiting = matches!(self.walk_state(), Some((WalkState::Waiting(_), _)));
            if waiting && self.session.run == Run::Going {
                return;
            }
        }
        self.talk.returning = None;
        self.arrive_back(&place, problems, cx);
    }

    /// The model, the walk and its run are on screen, or cannot be: go to the place itself,
    /// and say everything about it that is not as it was.
    fn arrive_back(&mut self, place: &Place, mut problems: Vec<String>, cx: &mut Context<Self>) {
        let same_text = match (&place.model, self.model_now()) {
            (Some(then), Some(now)) => then.text == now.text,
            (None, None) => true,
            _ => false,
        };
        // Each step reports in the status line, as a link does; they are gathered here.
        let mut said = |this: &mut Self| problems.extend(this.notice.take());
        said(self);
        if let Some(walk) = &place.walk
            && let Some(problem) = self.return_to_stop(walk, cx)
        {
            self.notice = Some(problem);
        }
        said(self);
        let in_source = place.stage.as_deref() == Some(hrw::chat::SOURCE_TAB);
        let stage = |slug: &str| StageKind::ALL.iter().copied().find(|s| s.slug() == slug);
        match place.stage.as_deref().map(stage) {
            _ if in_source => {
                let view = place.view.as_deref().and_then(SourceView::named);
                self.show_source(view.unwrap_or_default(), cx);
            }
            None => self.select(Tab::Log, cx),
            Some(Some(StageKind::Simulation)) => self.return_to_run(place, cx),
            Some(Some(stage)) => {
                // A step of a replay is a step of the text that was compiled.
                let then = match place.step.filter(|_| same_text) {
                    Some(step) => Then::Step(step),
                    None => Then::Look,
                };
                self.go(stage, place.view.clone(), then, cx);
            }
            Some(None) => self.notice = Some("Its stage is no longer one of HRW\u{2019}s".into()),
        }
        said(self);
        if let Some(point) = &place.point {
            self.return_to_point(&point.at, place, same_text, cx);
            said(self);
        }
        if !same_text {
            problems.push("The model\u{2019}s text has changed since this was asked.".to_owned());
        }
        self.notice = (!problems.is_empty()).then(|| problems.join(" "));
        cx.notify();
    }

    /// Show the walk's stop, if it is still the same stop. Returns what is wrong if not.
    fn return_to_stop(&mut self, walk: &WalkAt, cx: &mut Context<Self>) -> Option<String> {
        let stops = match self.walk_state()? {
            (WalkState::Ready(stops), _) => stops,
            (WalkState::Waiting(why) | WalkState::Refused(why), _) => return Some(why.clone()),
        };
        let at = walk.stop.map(|stop| stop - 1);
        let now = at.and_then(|i| stops.get(i)).map(CheckedStop::place);
        if now != walk.place {
            return Some(format!(
                "The walk was edited: its stop {} is not the one this was asked at.",
                walk.stop.unwrap_or_default()
            ));
        }
        self.show_walk_stop(at, cx);
        None
    }

    /// Show the run's tab as it was: the same curves over the same time.
    fn return_to_run(&mut self, place: &Place, cx: &mut Context<Self>) {
        self.show(Tab::Stage(StageKind::Simulation), place.view.as_deref(), cx);
        let Some(then) = &place.plots else {
            return;
        };
        let end = self.plots.as_ref().map(|p| p.read(cx).full_span().1);
        match end {
            None => {
                self.notice = Some(
                    "The run this was asked about is not on screen. Run the model (F5), then \
                     click again."
                        .to_owned(),
                );
            }
            Some(end) if (end - then.run_end).abs() > 1e-9 => {
                self.notice = Some(format!(
                    "The run on screen ends at t = {end}; this was asked about one that ended \
                     at t = {}.",
                    then.run_end
                ));
            }
            // No curve was shown, so there is no window to fit.
            Some(_) if then.curves.is_empty() => {}
            Some(_) => {
                let (from, to) = (Some(then.from), Some(then.to));
                self.plot_from_link(then.curves.clone(), from, to, cx);
            }
        }
    }

    /// Show what was pointed at, where the place alone does not.
    fn return_to_point(
        &mut self,
        at: &PointAt,
        place: &Place,
        same_text: bool,
        cx: &mut Context<Self>,
    ) {
        match at {
            // In another text the same path may be another equation, so only its tab is
            // shown. In a view other than the tree, the view is where it was pointed at.
            PointAt::Node { stage, path } if same_text && place.view.as_deref() == Some("Tree") => {
                let stage = StageKind::ALL.iter().copied().find(|s| s.slug() == stage);
                if let (Some(stage), Some(path)) = (stage, bridge::parse_path(path)) {
                    self.go(stage, Some("Tree".to_owned()), Then::Node(path), cx);
                }
            }
            PointAt::Node { .. } | PointAt::Here => {}
            // Marked only on the very samples it was asked about.
            PointAt::Curve { name, from, to } => {
                let Some(plots) = self.plots.clone() else {
                    return; // `return_to_run` has said there is no run.
                };
                let place = plots.read(cx).place_at(name, *from, *to);
                if place.is_none() && self.notice.is_none() {
                    self.notice = Some(format!(
                        "The run on screen has no sample of {name} at that time."
                    ));
                }
                plots.update(cx, |plots, cx| plots.mark(place, cx));
            }
            PointAt::Class { name } => self.go_to_class(name, cx),
            PointAt::Source { line, text } => {
                let there = self
                    .session
                    .source_text()
                    .and_then(|source| source.lines().nth(*line as usize - 1))
                    .is_some_and(|now| now.contains(text.as_str()));
                if there {
                    self.show_source_line(*line, cx);
                } else {
                    self.notice = Some(format!("Line {line} no longer says that."));
                }
            }
            PointAt::Chat { number } => self.show_question(*number, cx),
        }
    }

    // ---- Drawing ----

    /// The column's heading: what it is, and whether Claude is listening.
    pub(super) fn chat_heading(&self) -> gpui::Div {
        div()
            .debug_selector(|| "chat-heading".into())
            .flex_none()
            .w_full()
            .flex()
            // In a narrow column the status goes to a line of its own.
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(div().flex_1().child("Chat"))
            .child(self.chat_status())
    }

    /// Whether a question asked now reaches Claude.
    fn chat_status(&self) -> impl IntoElement + use<> {
        let claude = self.talk.chat.claude;
        let (colour, says) = match claude {
            Claude::Listening => (
                0x4ec95d,
                "A question asked here wakes Claude, who answers here and in VS Code.",
            ),
            Claude::Answering => (theme::CODE, "A question has reached Claude."),
            Claude::Away => (
                theme::HOVER,
                "A question asked here waits. Type ? in the VS Code chat to have it answered.",
            ),
        };
        div()
            .id("chat-status")
            .debug_selector(|| "chat-status".into())
            .flex_none()
            .max_w_full()
            .flex()
            .items_center()
            .gap_1()
            .text_size(theme::size(13.0))
            .text_color(rgb(theme::WEAK))
            .tooltip(tip(says))
            .child(
                div()
                    .size(theme::size(8.0))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(colour)),
            )
            .child(div().min_w_0().truncate().child(claude.says()))
    }

    /// **The conversation**: the questions and their answers, the latest at the bottom.
    pub(super) fn chat_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let shown = self.talk.shown();
        let earlier = self.talk.chat.turns.len() - shown.len();
        let first = if shown.is_empty() {
            div().p_1().child(weak(
                "Ask about anything on screen in the box below. Right-click selected text or a \
                 plotted curve, or click a tree row, to point at it. The answers appear here and in \
                 VS Code.",
            ))
        } else {
            div().children((earlier > 0).then(|| {
                button("earlier-questions", format!("Show {earlier} earlier"), true).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.talk.all = true;
                        cx.notify();
                    }),
                )
            }))
        };
        div()
            .id("chat")
            .debug_selector(|| "chat".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.talk.scroll)
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(theme::size(14.0))
            // It takes the space a short conversation leaves, so that stands at the bottom.
            .child(first.flex_1().flex_shrink_0())
            .children(shown.iter().map(|turn| self.turn(turn, cx)))
            .into_any_element()
    }

    /// One question, what it was asked about, and its answer or what it waits for.
    fn turn(&self, turn: &Turn, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let number = turn.number;
        let question = Area::new(format!("{QUESTION_AREA}{number}"));
        let place = turn.place.as_ref().map(|place| {
            div()
                .id("place")
                .debug_selector(move || format!("turn-place:{number}"))
                .max_w_full()
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(theme::QUOTED))
                .text_size(theme::size(12.0))
                .text_color(rgb(theme::QUOTED))
                .cursor_pointer()
                .hover(|chip| chip.bg(rgb(theme::SELECTED)))
                .truncate()
                .tooltip(tip("Go back to where this was asked"))
                .child(self.place_label(place))
                .on_click(cx.listener(move |this, _, _, cx| this.go_back(number, cx)))
        });
        let answer = match self.talk.answers.get(&number) {
            Some(note) => div()
                .debug_selector(move || format!("turn-answer:{number}"))
                .w_full()
                .child(note.clone()),
            None => div()
                .debug_selector(move || format!("turn-waits:{number}"))
                .child(weak(self.talk.chat.waits(turn))),
        };
        // An id of its own, so that two answers' links and tables are not taken for one.
        div()
            .id(("turn", number))
            .debug_selector(move || format!("turn:{number}"))
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().w_full().flex().justify_end().child(
                    div()
                        .max_w(gpui::relative(0.92))
                        .min_w_0()
                        .p_2()
                        .rounded_md()
                        .bg(rgb(theme::ASKED))
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_1()
                        .child(question.words(turn.question.clone(), cx).max_w_full())
                        .children(place),
                ),
            )
            .child(answer)
    }

    /// A place in the words of its chip: what was pointed at first, and the model's name
    /// when it is not the one on screen.
    fn place_label(&self, place: &Place) -> String {
        let elsewhere = place.model.as_ref().filter(|m| !self.is_on_screen(m));
        let point = place.point.as_ref().map(|p| format!("\u{2316} {}", p.says));
        point
            .into_iter()
            .chain(elsewhere.map(name_of))
            .chain([place.says.clone()])
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }
}

/// What to call a place's model.
fn name_of(model: &ModelAt) -> String {
    let file = model.file.as_ref().and_then(|f| f.file_stem());
    model
        .name
        .clone()
        .or_else(|| model.library.clone())
        .or_else(|| file.map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "another model".to_owned())
}
