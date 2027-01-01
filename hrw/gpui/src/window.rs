//! The window: three columns (Doug, 2026-12-24): the chat on the left, the walk
//! in the middle (they changed places on 2026-12-29), the model's source and what the compiler made of it on the right. The
//! first two can be hidden (View → Explanations, View → Chat); `crate::settings::Layout` keeps what is shown and how wide.
//!
//! **How GPUI draws**, for a reader who knows Qt. `render` is called when the
//! state changed (`cx.notify()`), and returns a *description* of the whole window. GPUI
//! computes every position and size from that description, with CSS flexbox rules, and
//! only then draws. So nothing here reads a size back from the frame before, which is
//! what the panels of HRW's egui window (deleted 2026-12-11) did, and what made that
//! window's left panel width so hard to fix.
//!
//! **The layout rule that matters:** each divider decides the width of the column before it
//! ([`column_widths`]), and a column's contents fit themselves into it. `min_w_0` says a
//! column may be narrower than its contents want, and `flex_none` that nothing may stretch
//! it. The right side takes the rest.
//!
//! **Handlers.** `cx.listener(|this, event, window, cx| …)` is a callback that gets
//! `&mut` access to this window's state. A `debug_selector` names an element so a test
//! can ask where it was drawn (`tests/`).
//!
//! This file holds the window's state, its frame and the divider. Each panel is a file
//! beside it: `menus`, `chat`, `classes`, `dialogs`, `links`, `export`,
//! `requests`, `source`, `source_summary`, `log`, `stage`, `run`, `find`,
//! `question`, `walk` and `walk_writing`. They are all `impl HrwWindow`: Rust lets one type's methods be spread over several files of the same module.

mod chat;
mod classes;
mod dialogs;
mod export;
mod find;
mod links;
mod log;
mod menus;
mod question;
mod requests;
mod run;
mod source;
mod source_summary;
mod stage;
mod walk;
mod walk_writing;

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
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
use hrw::worker::{Answer, FromWorker, LogLevel, StageKind};
use serde_json::Value;

use crate::frame;
use crate::plots::{Plots, PointAtCurve, Showing};
use crate::selection::{Area, Selection};
use crate::session::{self, Asked, PageJob, Run, Session};
use crate::settings::{Recent, Settings};
use crate::text_field::{self, FieldEvent, TextField};
use crate::theme;
use crate::tree_view::{self, TreeEvent, TreeView};
use crate::views::{self, ViewEvent, ViewHandle, search::Search};
use crate::widgets::{SliderState, button, checkbox, menu_box, menu_item, slider, tab, tip};
use classes::Classes;
use dialogs::Dialogs;
use find::Finder;
use links::Goal;
use log::LogRow;
use question::Asking;
pub use run::StopTimeFrom;
use source::PreparedSource;
pub use source::coloured;
use source_summary::SourceSummary;
pub use source_summary::SourceView;
pub use walk::{WalkState, walk_section};

/// The chat column's share of the window when nothing has been dragged.
pub const OPENING_SPLIT: f32 = crate::settings::OPENING_CHAT_SPLIT;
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
        /// Show or hide the chat's column.
        ToggleChat,
        /// Show or hide the Explanations column.
        ToggleWalk,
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
        KeyBinding::new("ctrl-b", ToggleChat, None),
        KeyBinding::new("ctrl-j", ToggleWalk, None),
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
    /// The model's source, and what it is for (`source.rs`, `source_summary.rs`).
    Source,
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
    /// A co-simulation's pacing, on a scenario's Simulation tab.
    Pacing,
}

pub struct HrwWindow {
    pub session: Session,
    tab: Tab,
    /// The stage last looked at: the one on screen, or behind the Source or the Log.
    stage: StageKind,
    asking: Asking,
    /// The conversation, and where a click in it is going (`chat.rs`).
    talk: chat::Talk,
    find: Finder,
    /// Something that just happened, in the status line until something else does.
    notice: Option<String>,
    /// The files as they were before a reload that has not finished, to say what changed.
    reloading: Option<Files>,
    /// The reader picked the Log while the compile ran, so its end must not take them
    /// away from it.
    stay_on_log: bool,
    /// The sub-tab chosen on each stage, by its slug.
    views: HashMap<StageKind, String>,
    /// The divider being dragged, if one is: the Explanations column's or the chat column's.
    /// What is shown and how wide is `settings.layout`.
    dragging: Option<Divider>,
    /// The Source tab's sub-tab.
    source_view: SourceView,
    source_summary: Option<SourceSummary>,
    menu: Option<Menu>,
    /// File → Open Recent's submenu is open, beside the File menu.
    recent_open: bool,
    /// The variable's name a right click in the source landed on, for the selection menu's
    /// Follow and Add to plot (`source::IdentifierMenu`).
    identifier_menu: Option<source::IdentifierMenu>,
    /// The selection menu's Add to plot submenu is open, and where its item and the menu
    /// were last drawn, so the submenu opens level with its item.
    plot_submenu_open: bool,
    plot_item_at: menus::DrawnAt,
    selection_menu_at: menus::DrawnAt,
    /// Where the Open Recent item and the File menu were last drawn, so the submenu can
    /// open level with the item (`menus::record_bounds`).
    recent_item_at: menus::DrawnAt,
    menu_at: menus::DrawnAt,
    t_end_slider: SliderState,
    /// Where the stop time came from (`run.rs`).
    t_end_from: run::StopTimeFrom,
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
    /// Parse's Summary, drawn as a note from the page's Markdown (`hrw::parse_view`).
    parse_note: Option<Entity<crate::markdown::Note>>,
    /// Parse's *Compile unit* view: every file's tree, made when first shown.
    unit_tree: Option<Entity<TreeView>>,
    /// Source lines a view lit, counted from 1.
    lit_lines: Vec<u32>,
    /// The view that lit them: another view's lines are not its own.
    lit_by: Option<(StageKind, String)>,
    /// Whether *What went wrong* is unfolded.
    show_errors: bool,
    log_rows: Vec<LogRow>,
    log_area: Area,
    log_entries_taken: usize,
    log_longest: usize,
    log_scroll: UniformListScrollHandle,
    plots: Option<Entity<Plots>>,
    /// Whether the plots show a whole run or its end: kept here, so each run's plots start
    /// with the reader's choice.
    showing: Rc<Cell<Showing>>,
    /// The walk-through being shown, if any (`walk.rs`).
    walking: Option<walk::Walking>,
    /// The contents of the model's walks, films and pages, read from disk
    /// (`walk/contents.rs`); `None` before the model has compiled.
    contents: Option<hrw::contents::Contents>,
    /// The subjects many plants share, read with the contents, and the one open over them.
    topics: Vec<hrw::contents::Topic>,
    topic: Option<String>,
    /// Whether the contents are shown over the open walk. With no walk open they always are.
    contents_open: bool,
    /// What the contents were read from, to see when it has changed.
    contents_seen: walk::ContentsSeen,
    /// Whether the model chooser's list is open (`source.rs`): a file's models, when it
    /// declares more than one.
    model_choices_open: bool,
    /// Where the model chooser's button was drawn, so a press on it, which toggles the
    /// list, is not also taken as a press outside the list that closes it.
    model_chooser_at: menus::DrawnAt,
    /// Where the open menu's title (File, View, Help) was drawn, so a press on it, whose
    /// click closes the menu, is not also taken as a press outside it.
    menu_title_at: menus::DrawnAt,
    /// A model was just opened: its model walk opens when its compile is on screen
    /// (`walk::open_model_walk_if_due`).
    model_walk_due: bool,
    /// The keys of the walks Claude is writing now (`walk_writing.rs`).
    walks_writing: Vec<String>,
    /// The job of the co-simulation on screen (`cosim_walk_job_on_screen`), kept because
    /// its key is a fingerprint of the whole run.
    cosim_job: std::cell::RefCell<Option<walk_writing::CosimJob>>,
    /// The wait until late passes are drawn (`draw_late_passes`).
    late_passes: Option<gpui::Task<()>>,
    /// A walk is to be written when the run going now has ended.
    write_walk_after_run: bool,
    /// What writes walks, and the folder their jobs go under, when a test chose them;
    /// otherwise Claude, found when asked, and the bridge folder.
    walk_writer: Option<(hrw::walk_writer::Writer, PathBuf)>,
    /// How long a co-simulation has made no pass (`run.rs`).
    quiet: run::Quiet,
    classes: Classes,
    dialogs: Dialogs,
    settings: Settings,
    /// Where the settings are kept; `None` in a test's window.
    settings_file: Option<PathBuf>,
    /// The settings file could not be read, so the defaults are in use: it is not written
    /// until the reader changes a setting, which the notice says will replace it. Opening
    /// a model (which remembers it for Open Recent) must not replace it first (sweep,
    /// 2026-12-23: it did, before the notice was even shown).
    settings_unreadable: bool,
    /// Where a link is to lead once the compile has something to show there.
    goal: Option<Goal>,
    /// The report is to be written when the run going now has ended.
    export_after_run: bool,
    /// The view on screen when `view.json` was last brought up to date, and of which page.
    /// Only a key, so the file is not rewritten every frame: a view with nothing to publish
    /// (a tree) is kept here too, and its file was deleted, not written.
    published: Option<(String, String)>,
    /// The view `view.json` holds now; `None` when no file is there.
    view_written: Option<String>,
    /// How many writes of the stage files are going now.
    stage_writes_going: u32,
    /// The model whose stage files were last written.
    stages_written: Option<String>,
    focus: FocusHandle,
    /// Draw as if the desktop had said this, for pictures; `None` asks the desktop.
    pretend: Option<Decorations>,
}

/// What a model is compiled from, as a reload compares it.
struct Files {
    model: Option<String>,
    scenario: Option<String>,
    /// Of every file of the project the compile read ([`hrw::walk_writer::unit_key`]).
    all: Option<String>,
}

impl Files {
    fn of(session: &Session) -> Self {
        Self {
            model: session.source_text().map(str::to_owned),
            scenario: session.scenario_text().map(str::to_owned),
            all: session.compiled.as_ref().and_then(|c| c.unit_key()),
        }
    }

    /// What differs from `before`, for the status line.
    fn changed_since(&self, before: &Self) -> &'static str {
        match (self.model != before.model, self.scenario != before.scenario) {
            (true, true) => "the model and its scenario have changed",
            (true, false) => "the model\u{2019}s text has changed",
            (false, true) => "the scenario has changed",
            // A compile that failed early may not say what it read.
            (false, false) => match (&self.all, &before.all) {
                (Some(now), Some(then)) if now != then => "another file it reads has changed",
                _ => "its text has not changed",
            },
        }
    }
}

/// The two dividers: the one after the chat column, and the one after the Explanations column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    Chat,
    Walk,
}

/// A column's width, wanting `want`, in `room`: the space for it and everything to its right
/// less the divider after it and the narrowest the stages may get. Never narrower than
/// [`MIN_PANEL`] while the room allows.
fn fit(want: f32, room: f32) -> f32 {
    let widest = (room - DIVIDER - MIN_PANEL).max(0.0);
    want.min(widest).max(MIN_PANEL.min(widest))
}

/// One column's width in a window `window` wide, alone before the stages: the reader's
/// share, kept inside the two minimums. The Explanations column's when the chat's is hidden.
pub fn left_width(split: f32, window: f32) -> f32 {
    fit(split * window, window)
}

/// **The chat and Explanations columns' widths**, left to right, in a window `total` wide, each `None` when
/// hidden: each the reader's share of the window, kept so that every shown column and the
/// stages keep [`MIN_PANEL`] while the window allows. Computed every time and never
/// stored, so a narrow window cannot overwrite the reader's own shares (the egui window's
/// defect of 2026-08-16).
pub fn column_widths(layout: &crate::settings::Layout, total: f32) -> (Option<f32>, Option<f32>) {
    // The chat column leaves room for the Explanations column, when it is shown, as well as the
    // stages: its divider and its narrowest.
    let after_chat = if layout.show_walk {
        DIVIDER + MIN_PANEL
    } else {
        0.0
    };
    let chat = layout
        .show_chat
        .then(|| fit(layout.chat_split * total, total - after_chat));
    let used = chat.map_or(0.0, |w| w + DIVIDER);
    let walk = layout
        .show_walk
        .then(|| fit(layout.walk_split * total, total - used));
    (chat, walk)
}

impl HrwWindow {
    /// The real window: starts the worker, loads the libraries, and opens `first`.
    pub fn new(first: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The worker answers on its own thread, and calls `wake` after each answer. The
        // channel carries that call to this thread; the task below takes the answers in.
        let (wake, mut woken) = mpsc::unbounded::<()>();
        let (settings, _) = Settings::read(&Settings::file());
        let session = Session::start(settings.libraries.clone(), move || {
            let _ = wake.unbounded_send(());
        });
        let mut this = Self::with_session(session, window, cx);
        let unreadable = this.read_settings_from(Settings::file());
        // **A task.** `cx.spawn` runs an `async` block on this window's own thread, a piece
        // at a time: at each `.await` it gives the thread back to drawing, and it goes on
        // when what it waits for is ready. So it can use the window's state between waits
        // with no lock. `this` is a weak handle, because the window may close meanwhile;
        // `this.update(…)` fails then, and the task ends. `.detach()` lets it run on by
        // itself rather than end when the returned handle is dropped.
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
        this.watch_requests(cx);
        this.watch_walk_file(cx);
        this.watch_chat(cx);
        if let Some(path) = first {
            this.open(Asked::File(path), cx);
        }
        // After `open`, which clears the status line.
        if unreadable.is_some() {
            this.notice = unreadable;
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
            talk: chat::Talk::new(),
            find: Finder::new(cx),
            notice: None,
            reloading: None,
            stay_on_log: false,
            views: HashMap::new(),
            dragging: None,
            source_view: SourceView::default(),
            source_summary: None,
            menu: None,
            recent_open: false,
            identifier_menu: None,
            plot_submenu_open: false,
            plot_item_at: Default::default(),
            selection_menu_at: Default::default(),
            recent_item_at: Default::default(),
            menu_at: Default::default(),
            t_end_slider: SliderState::default(),
            t_end_from: run::StopTimeFrom::Default,
            source: None,
            source_scroll: UniformListScrollHandle::new(),
            source_mark: None,
            trees: HashMap::new(),
            drawn: HashMap::new(),
            search: None,
            parse_note: None,
            unit_tree: None,
            lit_lines: Vec::new(),
            lit_by: None,
            show_errors: true,
            log_rows: Vec::new(),
            log_area: Area::new(log::LOG_AREA),
            log_entries_taken: 0,
            log_longest: 0,
            log_scroll: UniformListScrollHandle::new(),
            plots: None,
            showing: Default::default(),
            walking: None,
            contents: None,
            topics: Vec::new(),
            topic: None,
            contents_open: false,
            contents_seen: Default::default(),
            model_choices_open: false,
            model_chooser_at: Default::default(),
            menu_title_at: Default::default(),
            model_walk_due: false,
            walks_writing: Vec::new(),
            cosim_job: Default::default(),
            late_passes: None,
            write_walk_after_run: false,
            walk_writer: None,
            quiet: run::Quiet::default(),
            classes: Classes::default(),
            dialogs: Dialogs::new(cx),
            settings: Settings::default(),
            settings_file: None,
            settings_unreadable: false,
            goal: None,
            export_after_run: false,
            published: None,
            view_written: None,
            stage_writes_going: 0,
            stages_written: None,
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

    /// The run's plots, when there is a successful run.
    pub fn plots(&self) -> Option<Entity<Plots>> {
        self.plots.clone()
    }

    /// Open a model and compile it, or compile the one on screen again.
    pub fn open(&mut self, asked: Asked, cx: &mut Context<Self>) {
        let same_model = self.session.asked.as_ref() == Some(&asked);
        self.open_as(asked, same_model, cx);
    }

    /// **Compile another of the file's models** (2026-12-25), chosen from the model
    /// chooser. The file is the same, but the model is not, so nothing of the last one's
    /// place (tab, trees, followed name) is kept.
    pub fn choose_model(&mut self, model: String, cx: &mut Context<Self>) {
        // Only a file has models to choose among; a library model is named in full.
        let Some(Asked::File(path)) = self.session.asked.clone() else {
            return;
        };
        self.model_choices_open = false;
        self.session.chosen_model = Some((path.clone(), model));
        self.open_as(Asked::File(path), false, cx);
    }

    fn open_as(&mut self, asked: Asked, same_model: bool, cx: &mut Context<Self>) {
        self.walk_meets_model(same_model);
        hrw::diagnostics::record_action("open", asked.id().display().to_string());
        self.remember_opened(Recent::Model(asked.clone()));
        self.session.open(asked);
        self.forget_model(same_model, cx);
        self.check_walk(cx);
        cx.notify();
    }

    /// **File → Open Recent lists it from now on**, a model or a scenario, however it was
    /// opened. Kept in memory only while the settings file could not be read
    /// (`settings_unreadable`).
    fn remember_opened(&mut self, opened: Recent) {
        self.settings.remember(opened);
        if !self.settings_unreadable {
            self.keep_settings();
        }
    }

    /// Drop everything the window holds about the compile that was on screen, once a new
    /// one has been asked for. `same_model`: it is the same model compiled again, so the
    /// reader's place in it (tab, sub-tabs, trees, point, followed name) is kept.
    ///
    /// **One function, on purpose.** Every field below once showed the last compile's
    /// result beside the new one when a copy of this list forgot it (a class view, a text
    /// selection, a link's goal). A new field that belongs to a compile is added here.
    fn forget_model(&mut self, same_model: bool, cx: &mut Context<Self>) {
        // Read for the model as it was: its text may have changed, or another opened
        // (sweep, 2026-12-23: the walk list and a name's menu outlived their model).
        self.contents = None;
        self.topic = None;
        self.contents_open = false;
        self.model_choices_open = false;
        self.identifier_menu = None;
        if !same_model {
            // A new model's own stop time may apply; the reader's choice was for the last.
            if self.t_end_from == run::StopTimeFrom::Reader {
                self.t_end_from = run::StopTimeFrom::Default;
            }
            self.tab = Tab::Log;
            self.source_view = SourceView::default();
            self.views.clear();
            self.trees.clear();
            self.follow(None, cx);
            self.find.state = Default::default();
            self.forget_point(cx);
        }
        // Where the followed name is, and how often, was found in the last compile. Until
        // the new one comes, the source claims no count, not even "none".
        self.find.state.invalidate();
        self.find.state.source_known = false;
        self.goal = None;
        self.talk.forget_return();
        self.export_after_run = false;
        self.write_walk_after_run = false;
        self.source_mark = None;
        self.stay_on_log = false;
        self.plots = None;
        self.log_rows.clear();
        self.log_area = Area::new(log::LOG_AREA);
        self.log_entries_taken = 0;
        self.log_longest = 0;
        // The status line is cleared, unless the old run's file could not be taken away.
        self.notice = self.write_run(None);
        self.reloading = None;
        self.drop_views();
        // A class's IR, shown or asked for, was read for the last compile.
        self.leave_classes();
        // Selected text holds the last compile's lines; copying it would give those.
        Selection::clear(cx);
    }

    /// Take in an answer to the last request sent. Tests that supply the worker's
    /// answers themselves use it.
    pub fn hear_last(&mut self, message: FromWorker, cx: &mut Context<Self>) {
        let request = self.session.sent();
        self.hear(Answer { request, message }, cx);
    }

    /// Take in one of the worker's answers.
    pub fn hear(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let answer = match answer.message {
            FromWorker::DefTree { name, result } => return self.class_arrived(name, result, cx),
            message => Answer { message, ..answer },
        };
        let was_running = self.session.run == Run::Going;
        if let Some(job) = self.session.hear(answer) {
            self.take_model_stop_time(job.compiled.experiment_stop_time);
            if self.tab == Tab::Log && !self.stay_on_log {
                self.stage = self.session.furthest_stage();
                // Rumoca cannot tell which of the file's models is meant: nothing was
                // compiled, and the models are chosen from on the Source tab.
                let choose = self.session.model_choice().is_some()
                    && self
                        .session
                        .compiled
                        .as_ref()
                        .is_some_and(|c| c.model.is_none());
                self.tab = match choose {
                    true => Tab::Source,
                    false => Tab::Stage(self.stage),
                };
            }
            hrw::diagnostics::record_action("compiled", self.status());
            // Said in the status line, which every tab shows: only the Log tab showed that
            // a reload had happened (Doug, 2026-12-29).
            if let Some(before) = self.reloading.take() {
                let changed = Files::of(&self.session).changed_since(&before);
                let said = format!("Reloaded: {}; {changed}", self.compile_status());
                self.notice = Some(match self.notice.take() {
                    Some(problem) => both(problem, Some(said)),
                    None => said,
                });
            }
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
        let ended = was_running && self.session.run != Run::Going;
        let batch_news = std::mem::take(&mut self.session.so_far_updated) || ended;
        let cosim_news = std::mem::take(&mut self.session.cosim_updated);
        if std::mem::take(&mut self.session.cosim_news) {
            self.watch_for_quiet(cx);
        }
        if cosim_news || batch_news {
            self.show_run(cx);
        }
        self.session.cosim_drawn();
        self.draw_late_passes(cx);
        if was_running && self.session.run != Run::Going {
            let ran = self.session.ran.clone();
            let unwritten = self.write_run(ran.as_ref().and_then(|ran| ran.result.as_ref().ok()));
            self.run_ended(cx);
            // Said after `run_ended`, whose report would otherwise replace it.
            if let Some(problem) = unwritten {
                self.notice = Some(both(problem, self.notice.take()));
            }
            // A walk reads its numbers from the run on screen, so it is checked again.
            self.check_walk(cx);
        }
        // A question's place may have waited for this run.
        self.continue_return(cx);
        self.take_in_log();
        cx.notify();
    }

    /// Keep the bridge's `simulation.json` in step with the run: there is one exactly when
    /// the model on screen has a finished, successful run. Claude reads runs there, and the
    /// last model's would pass for this one's. Returns what to say in the status line when
    /// the file could not be written; the caller says it, beside whatever else it says.
    fn write_run(&self, run: Option<&hrw::worker::SimData>) -> Option<String> {
        let body = run.map(|run| run.to_bridge_json(run.t_end));
        let written = bridge::write_stages(&[("simulation", body.as_ref())]);
        written
            .err()
            .map(|problem| format!("The run was not written for Claude: {problem}"))
    }

    /// Build the page's data away from this thread, so a large model does not freeze the
    /// window, then show it.
    fn build_page(&mut self, job: PageJob, cx: &mut Context<Self>) {
        let of = job.compiled.clone();
        let building = cx.background_spawn(async move { job.build() });
        cx.spawn(async move |this, cx| {
            let page = building.await;
            let _ = this.update(cx, |this, cx| {
                // Another model was opened while this page was built. Nothing here is
                // for it: not a link's goal, which waits for its own page, and not the
                // stage files, which would pass for the new model's.
                if !this.session.accept_page(&of, page) {
                    return;
                }
                this.write_stages(of, cx);
                this.drop_views();
                this.reach_goal(cx);
                this.check_walk(cx);
                this.open_model_walk_if_due(cx);
                this.continue_return(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Write each stage's result where Claude can read and compare them, away from this
    /// thread. Started only for the compile on screen, once its page is accepted.
    ///
    /// Nothing in this window reads the files back; Claude does. A request from Claude
    /// to show a view (`requests.rs`) waits while a write is going (`is_busy`), so its
    /// reply is never read before the files it points to are there.
    fn write_stages(&mut self, compiled: Arc<hrw::compiled::Compiled>, cx: &mut Context<Self>) {
        self.stage_writes_going += 1;
        let name = compiled.name();
        let writing =
            cx.background_spawn(
                async move { bridge::write_stages(&compiled.stages.as_stage_pairs()) },
            );
        cx.spawn(async move |this, cx| {
            let written = writing.await;
            let _ = this.update(cx, |this, cx| {
                this.stage_writes_going -= 1;
                match written {
                    Ok(()) => this.stages_written = Some(name),
                    Err(problem) => {
                        this.notice = Some(format!("The stages were not written: {problem}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The model whose stage files were last written, for tests.
    pub fn stages_written(&self) -> Option<&str> {
        self.stages_written.as_deref()
    }

    /// Whether stage files are being written now.
    pub(super) fn writing_stages(&self) -> bool {
        self.stage_writes_going > 0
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

    /// Show the Source tab, on one of its sub-tabs. The stage behind it keeps its place, so
    /// its tab goes back to exactly what was on screen.
    pub fn show_source(&mut self, view: SourceView, cx: &mut Context<Self>) {
        self.source_view = view;
        self.select(Tab::Source, cx);
    }

    /// The Source tab's sub-tab.
    pub fn source_view(&self) -> SourceView {
        self.source_view
    }

    /// Show a line of the source, counted from 1, and mark it.
    pub fn show_source_line(&mut self, line: u32, cx: &mut Context<Self>) {
        self.show_source(SourceView::Modelica, cx);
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
        let followed = self.followed_names();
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

    /// **Parse's compile-unit tree** (2026-12-24), made the first time it is shown, from
    /// the page's `parse_unit`; `None` when the page has none.
    pub fn unit_tree(&mut self, cx: &mut Context<Self>) -> Option<Entity<TreeView>> {
        if let Some(tree) = &self.unit_tree {
            return Some(tree.clone());
        }
        let page = self.session.page.clone()?;
        page.get("parse_unit")?;
        let tree = cx.new(|cx| TreeView::new(tree_view::Of::Unit(page), cx));
        // **Only what does not depend on where a row is.** The source pane holds the opened
        // file, and a question points at a node of the stage on screen; a row of another
        // file of the unit would light a line of the wrong file, or name a node the Parse
        // stage does not have. So those are refused here, and following a name or opening
        // a class, which do not depend on it, are kept.
        cx.subscribe(&tree, |this, _, event: &TreeEvent, cx| match event {
            TreeEvent::Follow(_) | TreeEvent::GoTo(_) => this.hear_tree(event, cx),
            TreeEvent::ShowSource(_) | TreeEvent::PointAt(_) | TreeEvent::Debug(_) => {
                this.notice = Some(
                    "Not from the compile unit view: the source pane and the question are \
                     about the opened file. Use Parse's Tree for its rows."
                        .to_owned(),
                );
                cx.notify();
            }
        })
        .detach();
        self.unit_tree = Some(tree.clone());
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
        self.parse_note = None;
        self.unit_tree = None;
        self.lit_lines.clear();
        self.lit_by = None;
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
            view.follow(&self.followed_names(), cx);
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

    /// The view of the stage on screen, or of the one behind the Source tab: what the
    /// source's lit lines and line links are about.
    fn view_beside_source(&self) -> Option<&dyn ViewHandle> {
        if self.tab == Tab::Log {
            return None;
        }
        let key = (self.stage, self.view(self.stage));
        self.drawn.get(&key).map(|v| v.as_ref())
    }

    /// The source lines that view lit.
    pub fn lit_lines(&self) -> &[u32] {
        let lit_by = self.lit_by.as_ref();
        let its_own =
            lit_by.is_some_and(|(kind, view)| *kind == self.stage && *view == self.view(*kind));
        match self.view_beside_source() {
            Some(_) if its_own => &self.lit_lines,
            _ => &[],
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
            ViewEvent::LightSource(lines) => {
                self.lit_lines.clone_from(lines);
                self.lit_by = Some((self.stage, self.view(self.stage)));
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

    /// Stop the batch run going. A report or a walk that waited for the run is not made:
    /// there will be no result to make it from.
    pub fn stop_simulation(&mut self, cx: &mut Context<Self>) {
        self.session.stop_simulation();
        self.export_after_run = false;
        self.write_walk_after_run = false;
        cx.notify();
    }

    /// F5: start whichever run the thing on screen has, a scenario's or a model's.
    fn start_run(&mut self, cx: &mut Context<Self>) {
        if self.session.scenario.is_some() {
            self.cosimulate(cx);
        } else {
            self.simulate(cx);
        }
    }

    pub fn simulate(&mut self, cx: &mut Context<Self>) {
        if self.session.can_simulate() {
            self.session.simulate();
            if let Some(problem) = self.write_run(None) {
                self.notice = Some(problem);
            }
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

    /// File → Open scenario…: choose a `rumoca-scenario.toml`. The dialog shows only
    /// `.toml` files (`scenario_chooser` says why it is not GPUI's own).
    fn choose_scenario(&mut self, cx: &mut Context<Self>) {
        let chosen = crate::scenario_chooser::choose(cx);
        cx.spawn(async move |this, cx| {
            let answer = chosen.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(Some(path)) => this.open_scenario(path, cx),
                Ok(None) => {}
                Err(problem) => {
                    this.notice = Some(format!("No file chooser: {problem}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// **Open a scenario** and compile the model it names, as `rumoca sim -c` would run
    /// it (`docs/cosimulation-plan.md`): its Simulation tab then starts a co-simulation.
    pub fn open_scenario(&mut self, scenario: PathBuf, cx: &mut Context<Self>) {
        let scenario = session::tidy_path(&scenario);
        let same_model = self.session.scenario.as_ref() == Some(&scenario);
        self.walk_meets_model(same_model);
        hrw::diagnostics::record_action("scenario", scenario.display().to_string());
        self.remember_opened(Recent::Scenario(scenario.clone()));
        self.session.open_scenario(scenario);
        self.forget_model(same_model, cx);
        self.check_walk(cx);
        cx.notify();
    }

    /// Whether there is a model to compile again, and no compile going.
    fn can_reload(&self) -> bool {
        self.session.asked.is_some() && !self.session.compiling
    }

    /// Compile the model on screen again, from its file as it is now: from its scenario
    /// again when it was opened from one.
    fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.can_reload() {
            return;
        }
        let before = Files::of(&self.session);
        if let Some(scenario) = self.session.scenario.clone() {
            self.open_scenario(scenario, cx);
        } else if let Some(asked) = self.session.asked.clone() {
            self.open(asked, cx);
        }
        // After the open, which forgets everything about the last compile.
        self.reloading = Some(before);
    }

    /// Start the scenario's co-simulation, and show the Simulation tab, where it is drawn.
    pub fn cosimulate(&mut self, cx: &mut Context<Self>) {
        if !self.session.can_cosimulate() {
            return;
        }
        if let Err(why) = self.session.cosimulate() {
            self.notice = Some(why);
            cx.notify();
            return;
        }
        // An open co-simulation walk is about the run it kept, which the new run
        // replaces on screen: it closes rather than be read against this one.
        if self.closes_with_a_new_cosimulation() {
            self.close_walk(cx);
            self.notice = Some(
                "The co-simulation walk closed: it is about the run it kept, not this one. \
                 Open it again from the contents to see that run."
                    .to_owned(),
            );
        }
        self.plots = None;
        self.select(Tab::Stage(StageKind::Simulation), cx);
    }

    /// The co-simulation's passes or its end arrived: grow the plots it is drawn in, or
    /// make them once it has its first pass. Their curves, browser and zoom are kept as
    /// passes arrive (`Plots::grow`).
    fn show_run(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.session.run_shown().cloned() else {
            return;
        };
        if let Some(plots) = &self.plots
            && plots.update(cx, |plots, cx| plots.grow(&run, cx))
        {
            return;
        }
        self.set_plots(Plots::new(&run), cx);
        let followed = self.followed_names();
        if let Some(plots) = &self.plots {
            plots.update(cx, |plots, cx| plots.follow(followed, cx));
        }
    }

    /// Show another run's plots. A place pointed at on the last run's is not on this one's.
    fn set_plots(&mut self, plots: Option<Plots>, cx: &mut Context<Self>) {
        self.forget_curve_point(cx);
        let showing = self.showing.clone();
        self.plots = plots.map(|plots| {
            cx.new(|cx| {
                let mut plots = plots;
                plots.attach_filter(cx);
                plots.attach_showing(showing, cx);
                plots
            })
        });
        if let Some(plots) = &self.plots {
            cx.subscribe(plots, |this, _, event: &PointAtCurve, cx| {
                this.point_at_curve(event.0.clone(), cx);
            })
            .detach();
        }
    }

    // ---- The divider ----

    fn decorations(&self, window: &Window) -> Decorations {
        self.pretend.unwrap_or_else(|| window.window_decorations())
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(divider) = self.dragging else {
            return;
        };
        // The button can be released outside the window, where no event reaches us.
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_drag(cx);
            return;
        }
        let (offset, total) = inside(self.decorations(window), window);
        let x = f32::from(event.position.x) - offset;
        let layout = &mut self.settings.layout;
        match divider {
            Divider::Chat => layout.chat_split = (x / total).clamp(0.0, 1.0),
            // The Explanations column starts after the chat column and its divider.
            Divider::Walk => {
                let (chat, _) = column_widths(layout, total);
                let start = chat.map_or(0.0, |w| w + DIVIDER);
                layout.walk_split = ((x - start) / total).clamp(0.0, 1.0);
            }
        }
        cx.notify();
    }

    /// The drag is over: the new width is kept with the settings.
    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.dragging.take().is_some() {
            self.keep_settings();
        }
        cx.notify();
    }

    /// **Show or hide the Explanations column** (View → Explanations, Ctrl+J). The contents are part of
    /// it, so hiding it hides them too (Doug, 2026-12-24).
    pub fn toggle_walk_column(&mut self, cx: &mut Context<Self>) {
        self.settings.layout.show_walk = !self.settings.layout.show_walk;
        self.keep_settings();
        cx.notify();
    }

    /// **Show or hide the chat's column** (View → Chat, Ctrl+B).
    pub fn toggle_chat_column(&mut self, cx: &mut Context<Self>) {
        self.settings.layout.show_chat = !self.settings.layout.show_chat;
        self.keep_settings();
        cx.notify();
    }

    /// Show the chat's column, for something that is asked about or read in it.
    pub(super) fn reveal_chat(&mut self) {
        if !self.settings.layout.show_chat {
            self.settings.layout.show_chat = true;
            self.keep_settings();
        }
    }

    /// Show the Explanations column, for a walk that has just been opened.
    pub(super) fn reveal_walk(&mut self) {
        if !self.settings.layout.show_walk {
            self.settings.layout.show_walk = true;
            self.keep_settings();
        }
    }

    /// A divider, which a drag moves: `which` decides the width of the column before it.
    fn divider(&self, which: Divider, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let (id, selector) = match which {
            Divider::Walk => ("walk-divider", "walk-divider"),
            Divider::Chat => ("chat-divider", "chat-divider"),
        };
        div()
            .id(id)
            .debug_selector(move || selector.into())
            .w(px(DIVIDER))
            .h_full()
            .flex_none()
            .cursor_col_resize()
            .bg(rgb(if self.dragging == Some(which) {
                theme::SELECTED
            } else {
                theme::LINE
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.dragging = Some(which);
                    cx.notify();
                }),
            )
    }

    /// What is happening now, in one line.
    pub fn status(&self) -> String {
        if self.session.worker_died() {
            return "The compiler thread has stopped. Restart HRW.".to_owned();
        }
        [self.compile_status(), self.session.libraries.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// How the model on screen stands: compiling, simulating, compiled, or where it stopped.
    fn compile_status(&self) -> String {
        match (&self.session.asked, self.session.compiling) {
            (Some(asked), true) => format!("Compiling {}\u{2026}", asked.name()),
            (Some(_), false) if self.session.run == Run::Going => "Simulating\u{2026}".to_owned(),
            (Some(asked), false) => match (self.session.stopped_at(), &self.session.compiled) {
                (Some(stage), _) => format!("{} stopped at {}", asked.name(), stage.name()),
                (None, Some(compiled)) => format!("{} compiled", compiled.name()),
                (None, None) => String::new(),
            },
            (None, _) => "No model is open".to_owned(),
        }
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
        self.read_source_summary(cx);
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
        let (chat_width, walk_width) = column_widths(&self.settings.layout, total);
        let (sub_tabs, body) = match self.tab {
            _ if self.classes.on_screen() => (None, self.class_body(cx)),
            Tab::Source => (Some(self.source_tabs(cx)), self.source_body(cx)),
            Tab::Log => (None, self.log_body(cx)),
            Tab::Stage(StageKind::Simulation) => (
                self.sub_tab_row(StageKind::Simulation, cx),
                self.simulation_body(cx),
            ),
            Tab::Stage(kind) => (self.sub_tab_row(kind, cx), self.stage_body(kind, cx)),
        };
        // A side column: the width its divider decides, its contents fitted inside.
        let column = |selector: &'static str, width: f32| {
            div()
                .debug_selector(move || selector.into())
                .w(px(width))
                .h_full()
                .flex_none()
                .min_w_0()
                .overflow_hidden()
                .bg(rgb(theme::PANEL))
                .flex()
                .flex_col()
        };
        // The Explanations column: the contents, or the open walk, the whole height, so a stop's
        // text and diagram have room.
        let walk_column =
            walk_width.map(|width| column("walk-column", width).children(self.walk_panel(cx)));
        let chat_column = chat_width.map(|width| {
            column("chat-column", width)
                .child(self.chat_heading())
                .child(div().flex_1().min_h_0().child(self.chat_body(cx)))
                .child(self.question_box(cx))
        });
        let panels = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .children(chat_column.map(|c| c.into_any_element()))
            .children(chat_width.map(|_| self.divider(Divider::Chat, cx)))
            .children(walk_column.map(|c| c.into_any_element()))
            .children(walk_width.map(|_| self.divider(Divider::Walk, cx)))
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
            .on_action(cx.listener(|this, _: &Simulate, _, cx| this.start_run(cx)))
            .on_action(cx.listener(|this, _: &ToggleChat, _, cx| this.toggle_chat_column(cx)))
            .on_action(cx.listener(|this, _: &ToggleWalk, _, cx| this.toggle_walk_column(cx)))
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
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)),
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

/// Two things for the status line, the first a problem that must not be replaced by the
/// second.
fn both(first: String, then: Option<String>) -> String {
    match then {
        Some(then) => format!("{first}. {then}"),
        None => first,
    }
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
