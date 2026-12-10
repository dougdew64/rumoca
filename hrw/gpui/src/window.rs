//! The window: the model's source on the left, what the compiler did on the right.
//!
//! **How GPUI draws**, for a reader who knows egui or Qt. `render` is called when the
//! state changed (`cx.notify()`), and returns a *description* of the whole window. GPUI
//! computes every position and size from that description, with CSS flexbox rules, and
//! only then draws. So nothing here reads a size back from the frame before, which is
//! what egui's panels do, and what made the egui left panel's width so hard to fix.
//!
//! **The layout rule that matters:** the divider decides the left panel's width, and the
//! panel's contents fit themselves into it. `min_w_0` says a panel may be narrower than
//! its contents want, and `flex_none` that nothing may stretch it.
//!
//! **Handlers.** `cx.listener(|this, event, window, cx| …)` is a callback that gets
//! `&mut` access to this window's state. A `debug_selector` names an element so a test
//! can ask where it was drawn (`tests/`).

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Context, Decorations, Entity, FocusHandle, FontWeight, HighlightStyle, KeyBinding,
    ListHorizontalSizingBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PathPromptOptions, Render, SharedString, StyledText, UniformListScrollHandle, Window, actions,
    div, prelude::*, px, rgb, uniform_list,
};
use hrw::log_view::level_prefix;
use hrw::simulation_view::{SIM_T_END_RANGE, SIM_TOLERANCE_DECADES};
use hrw::stage_hovers::stage_hover;
use hrw::worker::{FromWorker, LogLevel, StageKind};
use serde_json::Value;

use crate::frame;
use crate::plots::Plots;
use crate::session::{Asked, PageJob, Run, Session};
use crate::theme;
use crate::widgets::{SliderState, button, checkbox, menu_item, slider, tab, tip};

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
        /// Compile the open model again, from its file.
        Reload,
        /// Run the compiled model.
        Simulate,
        /// Show or hide the source.
        ToggleLeftPanel,
        /// Leave HRW.
        Quit,
    ]
);

/// The keyboard shortcuts. Call once, before opening a window.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Open, None),
        KeyBinding::new("ctrl-r", Reload, None),
        KeyBinding::new("f5", Simulate, None),
        KeyBinding::new("ctrl-b", ToggleLeftPanel, None),
        KeyBinding::new("ctrl-q", Quit, None),
    ]);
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

/// Menu entries that egui's window has and this one does not yet: shown, but disabled,
/// so nothing goes missing without being seen. Each goes when its function is ported.
const FILE_NOT_YET: [(&str, &str); 4] = [
    ("open-library", "Open library model\u{2026}"),
    ("point-at-model", "Point at this model"),
    ("export-report", "Export compilation report"),
    ("settings", "Settings\u{2026}"),
];
const HELP_NOT_YET: [(&str, &str); 3] = [
    ("using-hrw", "Using HRW\u{2026}"),
    ("about", "About HRW\u{2026}"),
    ("snapshot", "Write diagnostic snapshot"),
];
const NOT_YET: &str = "Not in this window yet. The egui window has it: `cargo run -p hrw`.";

/// One source line, ready to draw: its text, and byte ranges with their colours.
type ColouredLine = (SharedString, Vec<(Range<usize>, HighlightStyle)>);

/// The source, prepared once when it changes rather than each time it is drawn.
struct PreparedSource {
    of: Arc<Value>,
    lines: Arc<Vec<ColouredLine>>,
    longest: usize,
}

/// One line of the log as drawn. A message of several lines becomes several rows,
/// because the list draws only the rows on screen, and needs them equally high for that.
struct LogRow {
    level: LogLevel,
    text: SharedString,
}

pub struct HrwWindow {
    pub session: Session,
    tab: Tab,
    /// The reader picked the Log while the compile ran, so its end must not take them
    /// away from it.
    stay_on_log: bool,
    /// The sub-tab chosen on each stage, by its slug.
    views: HashMap<StageKind, String>,
    /// The left panel's share of the window, changed only by dragging the divider.
    split: f32,
    dragging: bool,
    show_source: bool,
    menu: Option<Menu>,
    t_end_slider: SliderState,
    source: Option<PreparedSource>,
    log_rows: Vec<LogRow>,
    log_entries_taken: usize,
    log_longest: usize,
    log_scroll: UniformListScrollHandle,
    plots: Option<Entity<Plots>>,
    focus: FocusHandle,
    /// Draw as if the desktop had said this, for pictures; `None` asks the desktop.
    pretend: Option<Decorations>,
}

/// The left panel's width in a window `window` wide: the reader's fraction, kept inside
/// the two minimums. Computed every time and never stored, so a narrow window cannot
/// overwrite the reader's own split (egui's defect of 2026-08-16).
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
        let session = Session::start(move || {
            let _ = wake.unbounded_send(());
        });
        let mut this = Self::with_session(session, window, cx);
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
            stay_on_log: false,
            views: HashMap::new(),
            split: OPENING_SPLIT,
            dragging: false,
            show_source: true,
            menu: None,
            t_end_slider: SliderState::default(),
            source: None,
            log_rows: Vec::new(),
            log_entries_taken: 0,
            log_longest: 0,
            log_scroll: UniformListScrollHandle::new(),
            plots: None,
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
        }
        self.stay_on_log = false;
        self.plots = None;
        self.log_rows.clear();
        self.log_entries_taken = 0;
        self.log_longest = 0;
        self.session.open(asked);
        cx.notify();
    }

    /// Take in one of the worker's answers.
    pub fn hear(&mut self, answer: FromWorker, cx: &mut Context<Self>) {
        let was_running = self.session.run == Run::Going;
        if let Some(job) = self.session.hear(answer) {
            if self.tab == Tab::Log && !self.stay_on_log {
                self.tab = Tab::Stage(self.session.furthest_stage());
            }
            self.build_page(job, cx);
        }
        if let (true, Run::Done(run)) = (was_running, &self.session.run) {
            self.plots = Plots::new(run).map(|plots| cx.new(|_| plots));
        }
        self.take_in_log();
        cx.notify();
    }

    /// Build the page's data away from this thread, so a large model does not freeze the
    /// window, then show it.
    fn build_page(&mut self, job: PageJob, cx: &mut Context<Self>) {
        let of = job.compiled.clone();
        let building = cx.background_spawn(async move { job.build() });
        cx.spawn(async move |this, cx| {
            let page = building.await;
            let _ = this.update(cx, |this, cx| {
                this.session.accept_page(&of, page);
                cx.notify();
            });
        })
        .detach();
    }

    /// Turn new log entries into rows, and follow the end of the log unless the reader
    /// has scrolled away from it.
    fn take_in_log(&mut self) {
        let new = &self.session.log[self.log_entries_taken.min(self.session.log.len())..];
        if new.is_empty() {
            return;
        }
        let follow = self.log_scroll.is_scrolled_to_end().unwrap_or(true);
        for entry in new {
            let indent = "  ".repeat(entry.depth as usize);
            let mut lead = format!(
                "{:>8.1}ms {} {indent}",
                entry.elapsed_secs * 1000.0,
                level_prefix(entry.level),
            );
            for line in entry.message.split('\n') {
                let text = format!("{lead}{line}");
                let longest = self.log_rows.get(self.log_longest);
                if longest.is_none_or(|row| row.text.len() < text.len()) {
                    self.log_longest = self.log_rows.len();
                }
                self.log_rows.push(LogRow {
                    level: entry.level,
                    text: text.into(),
                });
                // A message's later lines sit under its first, without its time.
                lead = " ".repeat(lead.chars().count());
            }
        }
        self.log_entries_taken = self.session.log.len();
        if follow {
            self.log_scroll.scroll_to_bottom();
        }
    }

    /// The log as drawn, one string per row.
    pub fn log_text(&self) -> Vec<String> {
        self.log_rows.iter().map(|r| r.text.to_string()).collect()
    }

    fn select(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.stay_on_log = tab == Tab::Log;
        cx.notify();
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
                    this.session.libraries = format!("No file chooser: {problem}");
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

    /// A button that opens a drop-down under itself.
    fn dropdown(
        &self,
        menu: Menu,
        button: gpui::Stateful<gpui::Div>,
        entries: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = self.menu == Some(menu);
        let trigger = button.on_click(cx.listener(move |this, _, _, cx| {
            this.menu = if open { None } else { Some(menu) };
            cx.notify();
        }));
        div().child(trigger).when(open, |d| {
            // `deferred` draws it after, and so above, everything else; `anchored`
            // keeps it inside the window.
            d.child(gpui::deferred(
                gpui::anchored().snap_to_window().child(
                    div()
                        .id("menu")
                        .debug_selector(|| "menu".into())
                        .occlude()
                        .mt_1()
                        .py_1()
                        .max_h(px(420.0))
                        .overflow_y_scroll()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(theme::HOVER))
                        .bg(rgb(theme::RAISED))
                        .shadow_lg()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            cx.notify();
                        }))
                        .children(entries),
                ),
            ))
        })
    }

    /// An entry that does `act` and closes the menu; disabled when `enabled` is false.
    fn entry(
        id: &'static str,
        label: &'static str,
        keys: Option<&'static str>,
        enabled: bool,
        act: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        menu_item(id, label, keys, enabled)
            .when(enabled, |item| {
                item.on_click(cx.listener(move |this, _, window, cx| {
                    this.menu = None;
                    act(this, window, cx);
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    fn not_yet(entries: &[(&'static str, &'static str)]) -> Vec<gpui::AnyElement> {
        entries
            .iter()
            .map(|(id, label)| {
                menu_item(id, label, None, false)
                    .tooltip(tip(NOT_YET))
                    .into_any_element()
            })
            .collect()
    }

    fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let can_reload = self.session.asked.is_some() && !self.session.compiling;
        let mut file = vec![
            Self::entry(
                "open",
                "Open\u{2026}",
                Some("Ctrl+O"),
                true,
                |this, _, cx| this.choose_file(cx),
                cx,
            ),
            Self::entry(
                "reload",
                "Reload",
                Some("Ctrl+R"),
                can_reload,
                |this, _, cx| this.reload(cx),
                cx,
            ),
        ];
        file.extend(Self::not_yet(&FILE_NOT_YET));
        file.push(Self::entry(
            "quit",
            "Quit",
            Some("Ctrl+Q"),
            true,
            |_, _, cx| cx.quit(),
            cx,
        ));
        let view = vec![Self::entry(
            "left-panel",
            if self.show_source {
                "\u{2713} Left panel"
            } else {
                "\u{2003} Left panel"
            },
            Some("Ctrl+B"),
            true,
            |this, _, _| this.show_source = !this.show_source,
            cx,
        )];
        let title = |id, label: &'static str| {
            div()
                .id(id)
                .debug_selector(move || format!("menu:{label}"))
                .px_2()
                .py_0p5()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::LINE)))
                .child(label)
        };
        div()
            .debug_selector(|| "menu-bar".into())
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .bg(rgb(theme::PANEL))
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(self.dropdown(Menu::File, title("file", "File"), file, cx))
            .child(self.dropdown(Menu::View, title("view", "View"), view, cx))
            .child(self.dropdown(
                Menu::Help,
                title("help", "Help"),
                Self::not_yet(&HELP_NOT_YET),
                cx,
            ))
    }

    // ---- The left panel ----

    fn prepare_source(&mut self) {
        let Some(Ok(panel)) = &self.session.source else {
            self.source = None;
            return;
        };
        if self
            .source
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(&s.of, panel))
        {
            return;
        }
        let lines: Vec<ColouredLine> = panel["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, line)| coloured(line.as_str().unwrap_or_default(), &panel["colours"][i]))
            .collect();
        self.source = Some(PreparedSource {
            of: panel.clone(),
            longest: (0..lines.len())
                .max_by_key(|i| lines[*i].0.chars().count())
                .unwrap_or(0),
            lines: Arc::new(lines),
        });
    }

    fn source_panel(&self) -> impl IntoElement + use<> {
        let name = match &self.session.source {
            Some(Ok(panel)) => panel["file"].as_str().unwrap_or_default().to_owned(),
            _ => "Source".to_owned(),
        };
        let body = match (&self.session.source, &self.source) {
            (Some(Err(problem)), _) => div()
                .p_3()
                .text_color(rgb(theme::ERROR))
                .child(problem.clone())
                .into_any_element(),
            (_, Some(source)) => {
                let lines = source.lines.clone();
                uniform_list("source", lines.len(), move |range, _, _| {
                    range.map(|i| source_row(i, &lines[i])).collect()
                })
                .with_width_from_item(Some(source.longest))
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .size_full()
                .font_family(theme::MONO)
                .text_size(px(14.0))
                .into_any_element()
            }
            _ => div()
                .p_3()
                .text_color(rgb(theme::WEAK))
                .child("No model is open. File \u{2192} Open\u{2026} chooses one.")
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector(|| "source-name".into())
                    .flex_none()
                    .w_full()
                    .truncate()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .text_color(rgb(theme::WEAK))
                    .child(name),
            )
            .child(
                div()
                    .debug_selector(|| "source-body".into())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
    }

    // ---- The right side ----

    fn tab_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let can_run = self.session.can_simulate();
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
            .when_some(stage_hover(kind), |t, text| t.tooltip(tip(text)))
            .on_click(cx.listener(move |this, _, _, cx| this.select(Tab::Stage(kind), cx)))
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
            .child(log)
            .children(stages)
            .child(run)
            .child(play)
    }

    /// The sub-tabs a stage offers: `(slug, label, hover)`, from the page data, so they
    /// are the report's. Empty where the stage has only one view.
    pub fn sub_views(&self, kind: StageKind) -> Vec<(String, String, Option<String>)> {
        if kind == StageKind::Simulation {
            let has_plots = self.plots.is_some();
            return [("Summary", true), ("Plots", has_plots)]
                .into_iter()
                .filter(|_| has_plots)
                .map(|(name, _)| (name.to_owned(), name.to_owned(), None))
                .collect();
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

    fn sub_tab_row(
        &self,
        kind: StageKind,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let offered = self.sub_views(kind);
        if offered.is_empty() {
            return None;
        }
        let shown = self.view(kind);
        Some(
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
                .text_size(px(14.0))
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
                ),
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
    fn below_summary(&self, kind: StageKind) -> Option<gpui::AnyElement> {
        let page = self.session.page.as_ref()?;
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let code = |s: String| div().font_family(theme::MONO).text_size(px(14.0)).child(s);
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
                        .children(left_over.iter().map(|u| {
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(code(text(&u["id"])).text_color(rgb(theme::WEAK)))
                                .child(code(text(&u["text"])))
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
                                .child(weak(text(&k["where"])).text_size(px(13.0)))
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    fn stage_body(&self, kind: StageKind) -> gpui::AnyElement {
        let Some(stage) = self.session.stage(kind) else {
            let text = if self.session.compiling {
                "The compile has not reached this stage yet."
            } else {
                "No model is open."
            };
            return page_of().child(weak(text)).into_any_element();
        };
        let view = self.view(kind);
        let body = page_of()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child(kind.name()),
            )
            .children(stage.note.clone().map(|note| {
                div()
                    .debug_selector(|| "stage-note".into())
                    .text_color(if stage.outcome == hrw::worker::Outcome::Ok {
                        rgb(theme::WEAK)
                    } else {
                        theme::outcome(stage.outcome, stage.has_value)
                    })
                    .child(note)
            }));
        if self.session.page.is_none() {
            return body
                .child(weak(if self.session.compiling {
                    "Compiling\u{2026}"
                } else {
                    "Preparing this compile\u{2019}s views\u{2026}"
                }))
                .into_any_element();
        }
        if view == "Summary" {
            return body
                .children(paragraphs(self.summary(kind)))
                .children(self.below_summary(kind))
                .into_any_element();
        }
        let label = self
            .sub_views(kind)
            .into_iter()
            .find(|(slug, ..)| *slug == view)
            .map_or(view, |(_, label, _)| label);
        body.child(
            div()
                .debug_selector(|| "not-yet".into())
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_color(rgb(theme::WEAK))
                .child(format!(
                    "The {label} view is not in this window yet. The compilation report and the \
                     egui window have it."
                )),
        )
        .into_any_element()
    }

    fn simulation_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let content = match &self.session.run {
            Run::Going => page_of()
                .child(weak("simulating\u{2026}").debug_selector(|| "simulating".into()))
                .into_any_element(),
            Run::None => page_of()
                .child(weak(if self.session.can_simulate() {
                    "Press \u{25b6} to run the model."
                } else {
                    "A model can be run once it has compiled through Solve lowering."
                }))
                .into_any_element(),
            Run::Done(run) => {
                let settings = run["settings"].as_str().map(str::to_owned);
                if let Some(error) = run["error"].as_str() {
                    page_of()
                        .children(settings.map(|s| div().child(s)))
                        .child(
                            div()
                                .debug_selector(|| "run-error".into())
                                .text_color(rgb(theme::ERROR))
                                .child(error.to_owned()),
                        )
                        .into_any_element()
                } else if self.view(StageKind::Simulation) == "Plots"
                    && let Some(plots) = &self.plots
                {
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .p_3()
                        .child(plots.clone())
                        .into_any_element()
                } else {
                    page_of()
                        .children(settings.map(|s| div().child(s)))
                        .children(paragraphs(strings(&run["summary"])))
                        .into_any_element()
                }
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(self.run_controls(cx))
            .child(content)
            .into_any_element()
    }

    /// Stop time and tolerance. Changing them does not run anything; ▶ does.
    fn run_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tolerance = self
            .session
            .tolerance
            .map_or_else(|| "from model".to_owned(), |t| format!("{t:e}"));
        let mut choices = vec![
            menu_item("tolerance-model", "from model", None, true)
                .tooltip(tip(
                    "Use the model's experiment(Tolerance = \u{2026}), or the solver default when it \
                     declares none. The Log pane reports which applied.",
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.session.tolerance = None;
                    this.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        choices.extend(
            SIM_TOLERANCE_DECADES
                .into_iter()
                .enumerate()
                .map(|(i, exp)| {
                    let selector = format!("tolerance:1e{exp}");
                    div()
                        .id(("tolerance", i))
                        .debug_selector(move || selector)
                        .px_3()
                        .py_1()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::SELECTED)))
                        .child(format!("1e{exp}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session.tolerance = Some(10_f64.powi(exp));
                            this.menu = None;
                            cx.notify();
                        }))
                        .into_any_element()
                }),
        );
        // A label stays beside its control when the row wraps.
        let together = || div().flex().flex_none().items_center().gap_3();
        div()
            .debug_selector(|| "run-controls".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                together()
                    .child("stop time")
                    .child(slider(
                        "t-end",
                        self.session.t_end,
                        (*SIM_T_END_RANGE.start(), *SIM_T_END_RANGE.end()),
                        0.1,
                        |this: &mut Self| &mut this.t_end_slider,
                        |this: &mut Self, value| this.session.t_end = value,
                        &self.t_end_slider,
                        cx,
                    ))
                    .child(
                        div()
                            .debug_selector(|| "t-end-value".into())
                            .w(px(44.0))
                            .child(format!("{:.1}", self.session.t_end)),
                    ),
            )
            .child(together().child("tolerance").child(self.dropdown(
                Menu::Tolerance,
                button("tolerance", format!("{tolerance} \u{25be}"), true).tooltip(tip(
                    "Overrides the model, as Rumoca's own --rtol/--atol do. Re-run to apply.",
                )),
                choices,
                cx,
            )))
    }

    fn log_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tracing = self.session.tracing();
        let toggle = div()
            .id("tracing")
            .debug_selector(|| "button:tracing".into())
            .flex_none()
            .px_3()
            .py_2()
            .cursor_pointer()
            .tooltip(tip(
                "Enable Rumoca\u{2019}s internal tracing (debug-level events from structural \
                 analysis, flatten, DAE construction, solvers). Toggle before compiling a \
                 model to see the trace.",
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session.set_tracing(!tracing);
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap_2()
            .child(checkbox(tracing))
            .child("Rumoca tracing");
        let rows = if self.log_rows.is_empty() {
            div()
                .p_3()
                .child(weak(match (self.session.compiling, &self.session.asked) {
                    (true, _) => "Waiting for the compiler\u{2026}",
                    (false, None) => "Open a model to see its compilation log.",
                    (false, Some(_)) => "This compile logged nothing.",
                }))
                .into_any_element()
        } else {
            uniform_list(
                "log",
                self.log_rows.len(),
                cx.processor(|this, range: Range<usize>, _, _| {
                    range
                        .map(|i| {
                            let row = &this.log_rows[i];
                            div()
                                .debug_selector(move || format!("log-row:{i}"))
                                .px_3()
                                .whitespace_nowrap()
                                .text_color(theme::log(row.level))
                                .child(row.text.clone())
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.log_scroll)
            .with_width_from_item(Some(self.log_longest))
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .size_full()
            .font_family(theme::MONO)
            .text_size(px(14.0))
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(toggle)
            .child(
                div()
                    .debug_selector(|| "log-body".into())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(rows),
            )
            .into_any_element()
    }

    /// What is happening now, in one line.
    pub fn status(&self) -> String {
        if self.session.worker_died() {
            return "The compiler thread has stopped. Restart HRW.".to_owned();
        }
        let doing = match (&self.session.asked, self.session.compiling) {
            (Some(asked), true) => format!("Compiling {}\u{2026}", asked.name()),
            (Some(_), false) if self.session.run == Run::Going => "Simulating\u{2026}".to_owned(),
            (Some(_), false) => self
                .session
                .compiled
                .as_ref()
                .map(|c| format!("{} compiled", c.name()))
                .unwrap_or_default(),
            (None, _) => "No model is open".to_owned(),
        };
        [doing, self.session.libraries.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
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
        self.prepare_source();
        let title = self.title();
        window.set_window_title(&title);
        let (_, total) = inside(self.decorations(window), window);
        let left = px(left_width(self.split, total));
        let (sub_tabs, body) = match self.tab {
            Tab::Log => (None, self.log_body(cx)),
            Tab::Stage(StageKind::Simulation) => (
                self.sub_tab_row(StageKind::Simulation, cx),
                self.simulation_body(cx),
            ),
            Tab::Stage(kind) => (self.sub_tab_row(kind, cx), self.stage_body(kind)),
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
                        .child(self.source_panel()),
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
                    .child(self.tab_row(cx))
                    .children(sub_tabs)
                    .child(body),
            );
        let content = div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Open, _, cx| this.choose_file(cx)))
            .on_action(cx.listener(|this, _: &Reload, _, cx| this.reload(cx)))
            .on_action(cx.listener(|this, _: &Simulate, _, cx| this.simulate(cx)))
            .on_action(cx.listener(|this, _: &ToggleLeftPanel, _, cx| {
                this.show_source = !this.show_source;
                cx.notify();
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
            .font_family(theme::SANS)
            .text_size(px(15.0))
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
                    .text_size(px(13.0))
                    .text_color(rgb(theme::WEAK))
                    .child(self.status()),
            );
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
fn paragraphs(lines: Vec<String>) -> Vec<gpui::Div> {
    lines
        .into_iter()
        .map(|line| div().max_w(px(860.0)).child(line))
        .collect()
}

fn source_row(i: usize, (text, colours): &ColouredLine) -> gpui::Div {
    div()
        .flex()
        .gap_3()
        .px_2()
        .whitespace_nowrap()
        .child(
            div()
                .w(px(40.0))
                .flex_none()
                .text_right()
                .text_color(rgb(theme::WEAK))
                .child((i + 1).to_string()),
        )
        .child(
            div()
                .flex_none()
                .child(StyledText::new(text.clone()).with_highlights(colours.clone())),
        )
}

/// A source line and its colours. **The page data counts in UTF-16 units** (it is made
/// for a web page, and JavaScript counts that way); GPUI wants bytes. The three agree
/// only on plain ASCII, so a line with `°` or `é` would be coloured askew without this.
pub fn coloured(text: &str, spans: &Value) -> ColouredLine {
    let byte = |units: u64| {
        let mut seen = 0;
        for (at, c) in text.char_indices() {
            if seen >= units {
                return at;
            }
            seen += c.len_utf16() as u64;
        }
        text.len()
    };
    let colours = spans
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|span| {
            let range = byte(span[0].as_u64()?)..byte(span[1].as_u64()?);
            let colour = theme::token(span[2].as_str()?)?;
            (!range.is_empty()).then(|| {
                (
                    range,
                    HighlightStyle {
                        color: Some(colour.into()),
                        ..Default::default()
                    },
                )
            })
        })
        .collect();
    (text.to_owned().into(), colours)
}
