//! The window: the model's source on the left, what the compiler did on the right.
//!
//! **How GPUI draws**, for a reader who knows Qt. `render` is called when the
//! state changed (`cx.notify()`), and returns a *description* of the whole window. GPUI
//! computes every position and size from that description, with CSS flexbox rules, and
//! only then draws. So nothing here reads a size back from the frame before, which is
//! what the panels of HRW's egui window (deleted 2026-12-11) did, and what made that
//! window's left panel width so hard to fix.
//!
//! **The layout rule that matters:** the divider decides the left panel's width, and the
//! panel's contents fit themselves into it. `min_w_0` says a panel may be narrower than
//! its contents want, and `flex_none` that nothing may stretch it.
//!
//! **Handlers.** `cx.listener(|this, event, window, cx| …)` is a callback that gets
//! `&mut` access to this window's state. A `debug_selector` names an element so a test
//! can ask where it was drawn (`tests/`).
//!
//! This file holds the window's state, its frame and the divider. Each panel is a file
//! beside it: `menus`, `classes`, `dialogs`, `links`, `export`,
//! `requests`, `purpose`, `source`, `log`, `stage`, `run`, `find`,
//! `question` and `debug`. They are all `impl HrwWindow`: Rust lets one type's methods be spread over several files of the same module.

mod classes;
mod debug;
mod dialogs;
mod export;
mod find;
mod links;
mod log;
mod menus;
mod purpose;
mod question;
mod requests;
mod run;
mod source;
mod stage;

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Context, Decorations, Entity, FocusHandle, Focusable as _, HighlightStyle, KeyBinding,
    ListHorizontalSizingBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PathPromptOptions, Render, ScrollStrategy, SharedString, StyledText, UniformListScrollHandle,
    Window, actions, div, prelude::*, px, rgb, uniform_list,
};
use hrw::asking::PointKind;
use hrw::bridge;
use hrw::log_view::level_prefix;
use hrw::simulation_view::{SIM_T_END_RANGE, SIM_TOLERANCE_DECADES};
use hrw::stage_hovers::stage_hover;
use hrw::worker::{FromWorker, LogLevel, StageKind};
use serde_json::Value;

use crate::frame;
use crate::plots::Plots;
use crate::selection::{Area, Selection};
use crate::session::{Asked, PageJob, Run, Session};
use crate::settings::Settings;
use crate::text_field::{self, FieldEvent, TextField};
use crate::theme;
use crate::tree_view::{self, TreeEvent, TreeView};
use crate::views::{self, ViewEvent, ViewHandle, search::Search};
use crate::widgets::{SliderState, button, checkbox, menu_box, menu_item, slider, tab, tip};
use classes::Classes;
use debug::Live;
use dialogs::Dialogs;
use find::Finder;
use links::Goal;
use log::LogRow;
pub use purpose::LeftTab;
use purpose::Purpose;
use question::Asking;
use source::PreparedSource;
pub use source::coloured;

/// The left panel's share of the window when it opens.
pub const OPENING_SPLIT: f32 = 0.38;
/// The narrowest either side may get: what is useful to look at, not a number the
/// contents force.
pub const MIN_PANEL: f32 = 160.0;
/// The divider's own width.
pub const DIVIDER: f32 = 6.0;

actions!(
    hrw,
    [
        /// Choose a Modelica file and compile it.
        Open,
        /// Go to the box that finds a variable.
        Find,
        /// The next mention of the followed variable.
        FindNext,
        /// The mention before.
        FindPrevious,
        /// Compile the open model again, from its file.
        Reload,
        /// Run the compiled model.
        Simulate,
        /// Show or hide the source.
        ToggleLeftPanel,
        /// Larger text.
        Larger,
        /// Smaller text.
        Smaller,
        /// Text of the normal size.
        NormalSize,
        /// Close the dialog or the menu that is open.
        Close,
        /// Copy the selected text.
        Copy,
        /// Leave HRW.
        Quit,
    ]
);

/// The keyboard shortcuts. Call once, before opening a window.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Open, None),
        KeyBinding::new("ctrl-f", Find, None),
        KeyBinding::new("f3", FindNext, None),
        KeyBinding::new("shift-f3", FindPrevious, None),
        KeyBinding::new("ctrl-r", Reload, None),
        KeyBinding::new("f5", Simulate, None),
        KeyBinding::new("ctrl-b", ToggleLeftPanel, None),
        KeyBinding::new("ctrl-=", Larger, None),
        KeyBinding::new("ctrl-+", Larger, None),
        KeyBinding::new("ctrl--", Smaller, None),
        KeyBinding::new("ctrl-0", NormalSize, None),
        KeyBinding::new("ctrl-c", Copy, None),
        KeyBinding::new("escape", Close, None),
        KeyBinding::new("ctrl-q", Quit, None),
    ]);
    cx.bind_keys(tree_view::keys());
    cx.bind_keys(text_field::keys());
}

/// What the right side shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Log,
    /// A compile stage, or `StageKind::Simulation`.
    Stage(StageKind),
}

/// An open drop-down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    File,
    View,
    Help,
    Tolerance,
}

pub struct HrwWindow {
    pub session: Session,
    tab: Tab,
    /// The stage last looked at: the one on screen, or behind the Log.
    stage: StageKind,
    asking: Asking,
    find: Finder,
    /// Something that just happened, in the status line until something else does.
    notice: Option<String>,
    /// The reader picked the Log while the compile ran, so its end must not take them
    /// away from it.
    stay_on_log: bool,
    /// The sub-tab chosen on each stage, by its slug.
    views: HashMap<StageKind, String>,
    /// The left panel's share of the window, changed only by dragging the divider.
    split: f32,
    dragging: bool,
    show_source: bool,
    left_tab: LeftTab,
    purpose: Option<Purpose>,
    menu: Option<Menu>,
    t_end_slider: SliderState,
    source: Option<PreparedSource>,
    source_scroll: UniformListScrollHandle,
    /// The source line something led to, counted from 1; drawn marked.
    source_mark: Option<u32>,
    /// Each stage's tree, made when it is first looked at and kept, so its open branches
    /// are as the reader left them.
    trees: HashMap<StageKind, Entity<TreeView>>,
    /// Each sub-tab's view, made when it is first looked at. Dropped with the page it draws.
    drawn: HashMap<(StageKind, String), Box<dyn ViewHandle>>,
    /// Index reduction's search, which is part of that stage's Summary.
    search: Option<Entity<Search>>,
    /// Source lines a view lit, counted from 1.
    lit_lines: Vec<u32>,
    /// Whether *What went wrong* is unfolded.
    show_errors: bool,
    log_rows: Vec<LogRow>,
    log_area: Area,
    log_entries_taken: usize,
    log_longest: usize,
    log_scroll: UniformListScrollHandle,
    plots: Option<Entity<Plots>>,
    live: Live,
    classes: Classes,
    dialogs: Dialogs,
    settings: Settings,
    /// Where the settings are kept; `None` in a test's window.
    settings_file: Option<PathBuf>,
    /// Where a link is to lead once the compile has something to show there.
    goal: Option<Goal>,
    /// The report is to be written when the run going now has ended.
    export_after_run: bool,
    /// The view `view.json` was last written for, and of which page.
    published: Option<(String, String)>,
    focus: FocusHandle,
    /// Draw as if the desktop had said this, for pictures; `None` asks the desktop.
    pretend: Option<Decorations>,
}

/// The left panel's width in a window `window` wide: the reader's fraction, kept inside
/// the two minimums. Computed every time and never stored, so a narrow window cannot
/// overwrite the reader's own split (the egui window's defect of 2026-08-16).
pub fn left_width(split: f32, window: f32) -> f32 {
    let widest = (window - DIVIDER - MIN_PANEL).max(0.0);
    (split * window).min(widest).max(MIN_PANEL.min(widest))
}

impl HrwWindow {
    /// The real window: starts the worker, loads the libraries, and opens `first`.
    pub fn new(first: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The worker answers on its own thread, and calls `wake` after each answer. The
        // channel carries that call to this thread; the task below takes the answers in.
        let (wake, mut woken) = mpsc::unbounded::<()>();
        let settings = Settings::read(&Settings::file());
        let session = Session::start(settings.libraries.clone(), move || {
            let _ = wake.unbounded_send(());
        });
        let mut this = Self::with_session(session, window, cx);
        this.settings = settings;
        this.settings_file = Some(Settings::file());
        cx.spawn(async move |this, cx| {
            while woken.next().await.is_some() {
                let taken_in = this.update(cx, |this, cx| {
                    while let Some(answer) = this.session.next_answer() {
                        this.hear(answer, cx);
                    }
                });
                if taken_in.is_err() {
                    return; // the window has closed
                }
            }
        })
        .detach();
        this.warm_debugger(cx);
        this.watch_requests(cx);
        if let Some(path) = first {
            this.open(Asked::File(path), cx);
        }
        this
    }

    /// The window around a session the caller made. Tests use this, and supply the
    /// worker's answers with [`hear`](Self::hear).
    pub fn with_session(session: Session, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Redraw when the desktop changes who draws the frame or which edges touch
        // something (maximize, snap). GPUI announces it; it does not redraw by itself.
        cx.observe_window_appearance(window, |_, window, _| window.refresh())
            .detach();
        // Keyboard shortcuts reach this window only while something in it has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            session,
            tab: Tab::Log,
            stage: StageKind::Parse,
            asking: Asking::new(cx),
            find: Finder::new(cx),
            notice: None,
            stay_on_log: false,
            views: HashMap::new(),
            split: OPENING_SPLIT,
            dragging: false,
            show_source: true,
            left_tab: LeftTab::default(),
            purpose: None,
            menu: None,
            t_end_slider: SliderState::default(),
            source: None,
            source_scroll: UniformListScrollHandle::new(),
            source_mark: None,
            trees: HashMap::new(),
            drawn: HashMap::new(),
            search: None,
            lit_lines: Vec::new(),
            show_errors: true,
            log_rows: Vec::new(),
            log_area: Area::new(log::LOG_AREA),
            log_entries_taken: 0,
            log_longest: 0,
            log_scroll: UniformListScrollHandle::new(),
            plots: None,
            live: Live::default(),
            classes: Classes::default(),
            dialogs: Dialogs::new(cx),
            settings: Settings::default(),
            settings_file: None,
            goal: None,
            export_after_run: false,
            published: None,
            focus,
            pretend: None,
        }
    }

    /// The window with the frame it draws on GNOME, for pictures.
    #[must_use]
    pub fn framed(mut self) -> Self {
        self.pretend = Some(Decorations::Client {
            tiling: gpui::Tiling::default(),
        });
        self
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn open(&mut self, asked: Asked, cx: &mut Context<Self>) {
        // Reading the same model again keeps the reader's place in it.
        if self.session.asked.as_ref() != Some(&asked) {
            self.tab = Tab::Log;
            self.views.clear();
            self.trees.clear();
            self.forget_point();
            self.follow(None, cx);
            self.find.state = Default::default();
        }
        self.notice = None;
        self.goal = None;
        self.export_after_run = false;
        hrw::diagnostics::record_action("specimen", asked.id().display().to_string());
        self.source_mark = None;
        self.stay_on_log = false;
        self.plots = None;
        self.log_rows.clear();
        self.log_area = Area::new(log::LOG_AREA);
        self.log_entries_taken = 0;
        self.log_longest = 0;
        self.write_run(None);
        self.end_live();
        self.drop_views();
        self.session.open(asked);
        cx.notify();
    }

    /// Take in one of the worker's answers.
    pub fn hear(&mut self, answer: FromWorker, cx: &mut Context<Self>) {
        if let FromWorker::DefTree { name, result } = answer {
            return self.class_arrived(name, result, cx);
        }
        let was_running = self.session.run == Run::Going;
        if let Some(job) = self.session.hear(answer) {
            if self.tab == Tab::Log && !self.stay_on_log {
                self.stage = self.session.furthest_stage();
                self.tab = Tab::Stage(self.stage);
            }
            hrw::diagnostics::record_action("compiled", self.status());
            self.renew_point(cx);
            self.renew_found(cx);
            // A library file holds many classes, so it opens at the one asked for.
            if let Some(line) = job.compiled.library_line {
                self.source_mark = Some(line);
                self.scroll_source_to(line);
            }
            for tree in self.trees.values() {
                tree.update(cx, |tree, cx| tree.show(job.compiled.clone(), cx));
            }
            self.build_page(job, cx);
        }
        if let (true, Run::Done(run)) = (was_running, &self.session.run) {
            let followed = self.followed().map(str::to_owned);
            self.plots = Plots::new(run).map(|plots| {
                cx.new(|cx| {
                    let mut plots = plots;
                    plots.follow(followed, cx);
                    plots
                })
            });
        }
        if was_running && self.session.run != Run::Going {
            let ran = self.session.ran.clone();
            self.write_run(ran.as_ref().and_then(|ran| ran.result.as_ref().ok()));
            self.run_ended(cx);
        }
        self.take_in_log();
        cx.notify();
    }

    /// Keep the bridge's `simulation.json` in step with the run: there is one exactly when
    /// the model on screen has a finished, successful run. Claude reads runs there, and the
    /// last model's would pass for this one's.
    fn write_run(&mut self, run: Option<&hrw::worker::SimData>) {
        let body = run.map(|run| run.to_bridge_json(run.t_end));
        if let Err(problem) = bridge::write_stages(&[("simulation", body.as_ref())]) {
            self.notice = Some(format!("The run was not written for Claude: {problem}"));
        }
    }

    /// Build the page's data away from this thread, so a large model does not freeze the
    /// window, then show it.
    fn build_page(&mut self, job: PageJob, cx: &mut Context<Self>) {
        let of = job.compiled.clone();
        let building = cx.background_spawn(async move {
            // Each stage's result, where Claude can read and compare them.
            let written = bridge::write_stages(&job.compiled.stages.as_stage_pairs());
            (job.build(), written)
        });
        cx.spawn(async move |this, cx| {
            let (page, written) = building.await;
            let _ = this.update(cx, |this, cx| {
                if let Err(problem) = written {
                    this.notice = Some(format!("The stages were not written: {problem}"));
                }
                this.session.accept_page(&of, page);
                this.drop_views();
                this.reach_goal(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn select(&mut self, tab: Tab, cx: &mut Context<Self>) {
        // The reader has gone elsewhere.
        Selection::clear(cx);
        self.goal = None;
        self.leave_classes();
        self.tab = tab;
        self.stay_on_log = tab == Tab::Log;
        if let Tab::Stage(stage) = tab {
            self.stage = stage;
        }
        cx.notify();
    }

    /// Show a line of the source, counted from 1, and mark it.
    pub fn show_source_line(&mut self, line: u32, cx: &mut Context<Self>) {
        self.show_source = true;
        self.left_tab = LeftTab::Source;
        self.source_mark = Some(line);
        self.scroll_source_to(line);
        cx.notify();
    }

    fn scroll_source_to(&self, line: u32) {
        let row = line.saturating_sub(1) as usize;
        self.source_scroll
            .scroll_to_item(row, ScrollStrategy::Center);
    }

    /// The marked source line, if any.
    pub fn source_mark(&self) -> Option<u32> {
        self.source_mark
    }

    /// A stage's tree, made the first time it is asked for.
    pub fn tree(&mut self, kind: StageKind, cx: &mut Context<Self>) -> Option<Entity<TreeView>> {
        if let Some(tree) = self.trees.get(&kind) {
            return Some(tree.clone());
        }
        let compiled = self.session.compiled.clone()?;
        compiled.stages.get(kind).value.as_ref()?;
        let followed = self.followed().map(str::to_owned);
        let tree = cx.new(|cx| {
            let mut tree = TreeView::new(tree_view::Of::Stage(compiled, kind), cx);
            tree.follow(followed, cx);
            tree
        });
        cx.subscribe(&tree, |this, _, event: &TreeEvent, cx| {
            this.hear_tree(event, cx);
        })
        .detach();
        self.trees.insert(kind, tree.clone());
        Some(tree)
    }

    /// Do what a tree asks for.
    fn hear_tree(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        let point = |this: &Self, path: &[bridge::Seg]| {
            let in_class = this.class_point(path);
            in_class.unwrap_or_else(|| PointKind::Node(path.to_vec()))
        };
        match event {
            TreeEvent::ShowSource(line) => self.show_source_line(*line, cx),
            TreeEvent::PointAt(path) => self.point_at(point(self, path), None, cx),
            TreeEvent::Debug(path) => {
                let request = Some(bridge::AskRequest::DebugWhereSet);
                self.point_at(point(self, path), request, cx);
            }
            TreeEvent::Follow(name) => self.toggle_follow(name, cx),
            TreeEvent::GoTo(class) => self.go_to_class(class, cx),
        }
    }

    /// Forget the views of the last page.
    fn drop_views(&mut self) {
        self.drawn.clear();
        self.search = None;
        self.lit_lines.clear();
    }

    /// The view a sub-tab shows, made the first time it is asked for; `None` when this
    /// window does not have it.
    pub fn stage_view(
        &mut self,
        kind: StageKind,
        slug: &str,
        cx: &mut Context<Self>,
    ) -> Option<&dyn ViewHandle> {
        let key = (kind, slug.to_owned());
        if !self.drawn.contains_key(&key) {
            let page = self.session.page.clone()?;
            let view = views::make(kind, slug, &page, cx, Self::hear_view)?;
            view.follow(self.followed(), cx);
            self.drawn.insert(key.clone(), view);
        }
        self.drawn.get(&key).map(|view| view.as_ref())
    }

    /// The view on screen, if it is one.
    fn view_on_screen(&self) -> Option<&dyn ViewHandle> {
        let Tab::Stage(kind) = self.tab else {
            return None;
        };
        self.drawn.get(&(kind, self.view(kind))).map(|v| v.as_ref())
    }

    /// The source lines the view on screen lit.
    pub fn lit_lines(&self) -> &[u32] {
        match self.view_on_screen() {
            Some(_) => &self.lit_lines,
            None => &[],
        }
    }

    /// Where the replay on screen stands: its step from 0, how many there are, and whether
    /// it is playing.
    pub fn replay_position(&mut self, cx: &mut Context<Self>) -> Option<(usize, usize, bool)> {
        self.view_on_screen()?.position(cx)
    }

    /// What the replay on screen is showing.
    pub fn shown(&self, cx: &App) -> Option<views::Shown> {
        self.view_on_screen()?.shown(cx)
    }

    /// Do what a view asks for.
    fn hear_view(&mut self, event: &ViewEvent, cx: &mut Context<Self>) {
        match event {
            ViewEvent::Follow(name) => self.toggle_follow(name, cx),
            ViewEvent::PointAt(path) => self.point_at(question::node(path), None, cx),
            ViewEvent::ShowDaeEquation(equation) => self.show_dae_equation(*equation, cx),
            ViewEvent::Debug(kind) => self.debug(*kind, cx),
            ViewEvent::LightSource(lines) => {
                self.lit_lines.clone_from(lines);
                if let Some(first) = lines.first() {
                    self.scroll_source_to(*first);
                }
                cx.notify();
            }
            ViewEvent::ShowFlatEquation(row) => {
                let (kind, slug) = (StageKind::Flatten, "FlatEquations");
                self.show(Tab::Stage(kind), Some(slug), cx);
                if let Some(view) = self.stage_view(kind, slug, cx) {
                    let row = *row;
                    // `view` borrows this window, so it is shown its row from here.
                    view.show_row(row, cx);
                }
            }
        }
    }

    /// Show a tab, and one of its sub-tabs by slug.
    pub fn show(&mut self, tab: Tab, view: Option<&str>, cx: &mut Context<Self>) {
        if let (Tab::Stage(kind), Some(view)) = (tab, view) {
            self.views.insert(kind, view.to_owned());
        }
        self.select(tab, cx);
    }

    pub fn simulate(&mut self, cx: &mut Context<Self>) {
        if self.session.can_simulate() {
            self.session.simulate();
            self.write_run(None);
            self.plots = None;
            self.select(Tab::Stage(StageKind::Simulation), cx);
        }
    }

    fn choose_file(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a Modelica model".into()),
        });
        cx.spawn(async move |this, cx| {
            // Cancelled, or the desktop has no file chooser: nothing to open.
            let Ok(answer) = chosen.await else { return };
            let _ = this.update(cx, |this, cx| match answer {
                Ok(Some(paths)) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.open(Asked::File(path), cx);
                    }
                }
                Ok(None) => {}
                Err(problem) => {
                    this.notice = Some(format!("No file chooser: {problem}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(asked) = self
            .session
            .asked
            .clone()
            .filter(|_| !self.session.compiling)
        {
            self.open(asked, cx);
        }
    }

    // ---- The divider ----

    fn decorations(&self, window: &Window) -> Decorations {
        self.pretend.unwrap_or_else(|| window.window_decorations())
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        // The button can be released outside the window, where no event reaches us.
        if event.pressed_button != Some(MouseButton::Left) {
            self.dragging = false;
            cx.notify();
            return;
        }
        let (offset, total) = inside(self.decorations(window), window);
        self.split = ((f32::from(event.position.x) - offset) / total).clamp(0.0, 1.0);
        cx.notify();
    }

    // ---- Menus ----

    // ---- The left panel ----

    // ---- The right side ----

    /// What is happening now, in one line.
    pub fn status(&self) -> String {
        if self.session.worker_died() {
            return "The compiler thread has stopped. Restart HRW.".to_owned();
        }
        let doing = match (&self.session.asked, self.session.compiling) {
            (Some(asked), true) => format!("Compiling {}\u{2026}", asked.name()),
            (Some(_), false) if self.session.run == Run::Going => "Simulating\u{2026}".to_owned(),
            (Some(asked), false) => match (self.session.stopped_at(), &self.session.compiled) {
                (Some(stage), _) => format!("{} stopped at {}", asked.name(), stage.name()),
                (None, Some(compiled)) => format!("{} compiled", compiled.name()),
                (None, None) => String::new(),
            },
            (None, _) => "No model is open".to_owned(),
        };
        [doing, self.session.libraries.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// What the status line says happened last, if it says so now.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The question field.
    pub fn question_field(&self) -> Entity<TextField> {
        self.asking.field.clone()
    }

    fn title(&self) -> String {
        match &self.session.asked {
            Some(asked) => format!("{} \u{2014} HRW", asked.name()),
            None => "HRW".to_owned(),
        }
    }
}

impl Render for HrwWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Everything that is measured in rems follows this.
        window.set_rem_size(px(theme::BASE * self.settings.scale as f32));
        self.prepare_source();
        self.read_purpose(cx);
        self.record_session(window, cx);
        // Shortcuts travel from the focused element up to the window's root. If what had
        // the focus is no longer drawn (a tree on a tab just left), they would go nowhere,
        // so the window takes the focus back.
        if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        // After that: the dialog's own field is drawn for the first time only now.
        self.focus_dialog(window, cx);
        let title = self.title();
        window.set_window_title(&title);
        let (_, total) = inside(self.decorations(window), window);
        let left = px(left_width(self.split, total));
        let (sub_tabs, body) = match self.tab {
            _ if self.classes.on_screen() => (None, self.class_body(cx)),
            Tab::Log => (None, self.log_body(cx)),
            Tab::Stage(StageKind::Simulation) => (
                self.sub_tab_row(StageKind::Simulation, cx),
                self.simulation_body(cx),
            ),
            Tab::Stage(kind) => (self.sub_tab_row(kind, cx), self.stage_body(kind, cx)),
        };
        let panels = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .when(self.show_source, |row| {
                row.child(
                    div()
                        .debug_selector(|| "left".into())
                        .w(left)
                        .h_full()
                        .flex_none()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(rgb(theme::PANEL))
                        .child(self.source_panel(cx)),
                )
                .child(
                    div()
                        .id("divider")
                        .debug_selector(|| "divider".into())
                        .w(px(DIVIDER))
                        .h_full()
                        .flex_none()
                        .cursor_col_resize()
                        .bg(rgb(if self.dragging {
                            theme::SELECTED
                        } else {
                            theme::LINE
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.dragging = true;
                                cx.notify();
                            }),
                        ),
                )
            })
            .child(
                div()
                    .debug_selector(|| "right".into())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(self.find_bar(cx))
                    .child(self.tab_row(cx))
                    .children(sub_tabs)
                    .child(body),
            );
        let content = div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, _, cx| this.choose_file(cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                let field = this.find.field.focus_handle(cx);
                window.focus(&field, cx);
                this.open_names(cx);
            }))
            .on_action(cx.listener(|this, _: &FindNext, _, cx| this.step_find(true, cx)))
            .on_action(cx.listener(|this, _: &FindPrevious, _, cx| this.step_find(false, cx)))
            .on_action(cx.listener(|this, _: &Reload, _, cx| this.reload(cx)))
            .on_action(cx.listener(|this, _: &Simulate, _, cx| this.simulate(cx)))
            .on_action(cx.listener(|this, _: &ToggleLeftPanel, _, cx| {
                this.show_source = !this.show_source;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Larger, _, cx| this.change_scale(Some(0.05), cx)))
            .on_action(cx.listener(|this, _: &Smaller, _, cx| this.change_scale(Some(-0.05), cx)))
            .on_action(cx.listener(|this, _: &NormalSize, _, cx| this.change_scale(None, cx)))
            .on_action(|_: &Copy, _, cx| Selection::copy(cx))
            .on_action(cx.listener(|this, _: &Close, _, cx| {
                this.show_dialog(None, cx);
                this.close_names(cx);
                Selection::clear(cx);
            }))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.dragging = false;
                    cx.notify();
                }),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BACKGROUND))
            .text_color(rgb(theme::TEXT))
            .font(theme::window_font())
            .text_size(theme::size(15.0))
            .child(self.menu_bar(cx))
            .child(panels)
            .child(self.question_bar(cx))
            .child(
                div()
                    .debug_selector(|| "status".into())
                    .flex_none()
                    .w_full()
                    .truncate()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .text_size(theme::size(13.0))
                    // What just happened is not drawn weak: in grey it reads as background,
                    // and a refusal looks like nothing happening.
                    .map(|line| match &self.notice {
                        Some(notice) => line.child(notice.clone()),
                        None => line.text_color(rgb(theme::WEAK)).child(self.status()),
                    }),
            )
            .children(self.selection_menu(cx))
            .children(self.dialog_body(cx));
        frame::around(
            self.decorations(window),
            title.into(),
            content.into_any_element(),
            window,
        )
    }
}

/// Where the space inside the window's frame starts, and how wide it is. The frame's
/// one-pixel border counts only when there is a frame.
fn inside(decorations: Decorations, window: &Window) -> (f32, f32) {
    let m = frame::Margins::of(decorations);
    let border = match decorations {
        Decorations::Server => 0.0,
        Decorations::Client { .. } => 1.0,
    };
    let total = f32::from(window.viewport_size().width);
    (
        m.left + border,
        (total - m.left - m.right - 2.0 * border).max(1.0),
    )
}

/// A scrolling page of text.
fn page_of() -> gpui::Stateful<gpui::Div> {
    div()
        .id("page")
        .debug_selector(|| "page".into())
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
}

fn weak(text: impl Into<SharedString>) -> gpui::Div {
    div().text_color(rgb(theme::WEAK)).child(text.into())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// One paragraph per line, narrow enough to read.
fn paragraphs(lines: Vec<String>, area: &Area, cx: &App) -> Vec<gpui::Div> {
    lines
        .into_iter()
        .map(|line| area.words(line, cx).max_w(theme::size(860.0)))
        .collect()
}
