//! **A walk-through**: stops Claude writes through one model's compile and run, each a place
//! with a few sentences about it, stepped with ◀ ▶ in the middle column, so the source, plots
//! or trees a stop talks about keep the right side. The report's page carries the same walks (`hrw --report --walk`); this is the
//! window's form of it.
//!
//! The walk is checked exactly as the page checks it (`hrw::compile_report::check_walk`):
//! every place must exist, every number is read from the run on screen, and every source
//! link must find its one line. **If any fails, the panel shows what failed and no stop**,
//! as the page refuses to be written. A walk that reads the run is checked again whenever
//! a new run finishes, so a run with other settings cannot leave numbers from the last one
//! on screen.
//!
//! A walk's moments in the modelled system (`hrw::compile_report::Moment`) are marked on
//! the plots for as long as the walk is open and checked (`mark_moments`).

use super::*;
use crate::markdown::{LinkClicked, Note};
use crate::plots::Marker;
use crate::views::film::Film;
use hrw::compile_report::{
    CheckedMoment, CheckedStop, ProseForm, Walk, check_moments, check_walk, read_walk,
};
use hrw::walk_sections::Place;
use links::Then;

mod draft;

/// The selection areas of a walk's text, one per section, so a drag in one section selects
/// nothing in another (`markdown::Note::named`).
const WALK_SYSTEM_AREA: &str = "walk-system";
const WALK_QUESTION_AREA: &str = "walk-question";

/// The area of the text about one place, and of the *Why* when it continues that text.
fn text_area(place: Place) -> String {
    format!("walk-{}", place.key())
}
fn why_area(place: Place) -> String {
    format!("walk-why-{}", place.key())
}

/// **The section a selection in a walk came from**, by its area, for the question's
/// context: `None` when the area is not a walk's.
pub fn walk_section(area: &str) -> Option<&'static str> {
    match area {
        WALK_SYSTEM_AREA => Some("In the system"),
        WALK_QUESTION_AREA => Some("the question"),
        // The *Why* continues the last section, so its text is that section's.
        _ => Place::ALL
            .into_iter()
            .find(|&place| area == text_area(place) || area == why_area(place))
            .map(Place::heading),
    }
}

/// **The walks an export carries**, each with its label (`Model`, `Run`), and
/// where the page opens: which of them, and at which stop (`None`: at its question).
pub(super) type ExportedWalks = (Vec<(Walk, String)>, (usize, Option<usize>));

/// A walk the window is showing.
pub(super) struct Walking {
    file: PathBuf,
    walk: Walk,
    /// How the chooser names its kind: *Model* or *Run*; `None` for one HRW did not write.
    label: Option<&'static str>,
    state: WalkState,
    /// The stop on screen, from 0; `None` before the first, when the question is shown.
    at: Option<usize>,
    /// The question, or the parts of the stop's prose, drawn; each part with the place it
    /// is about (`hrw::walk_sections`), the question with none.
    prose: Vec<(Option<Place>, Entity<Note>)>,
    /// The stop's *Why*, drawn.
    why: Option<Entity<Note>>,
    /// The stop's story, what the modelled system is doing (`hrw::compile_report::Story`),
    /// drawn, with the sources it names.
    story: Option<(Entity<Note>, String)>,
    /// The stop's figure or film (`hrw::figure`), with the frame it is at.
    film: Option<Entity<Film>>,
    /// Where the prose is scrolled to. Each new stop starts at its top.
    scroll: gpui::ScrollHandle,
    /// What the walk must say about itself: written for an earlier version of the
    /// model's text (`hrw::walk_writer::Fit::EditedSince`).
    warning: Option<String>,
    /// A run was started for this walk, so it is not started again if it fails.
    ran: bool,
    /// Its moments in the system, checked against the run with the stops: empty until
    /// the walk is ready.
    moments: Vec<CheckedMoment>,
    /// **For a co-simulation walk, the run it kept** (`hrw::walk_writer::RECORDING`), read
    /// when it opened, or why it could not be: the walk is checked against that run and no
    /// other, so it is put on the Simulation tab once its scenario is open.
    recording: Option<Result<hrw::cosim::Recording, String>>,
    /// The kept run is the one on screen.
    recording_shown: bool,
    /// Where it stands with its file, which may be edited while it is open.
    draft: draft::Draft,
}

/// Where a walk's check stands.
#[derive(Debug, Clone, PartialEq)]
pub enum WalkState {
    /// Not checked yet: the compile, or the run, is still to come.
    Waiting(String),
    /// Every stop resolved.
    Ready(Vec<CheckedStop>),
    /// It could not be checked, or some stop failed: why, every failure named.
    Refused(String),
}

impl Walking {
    /// Whether any stop reads the run: a plot stop, or a number in its prose.
    /// A `param` mark reads the compile, not the run (`walk_marks::reads_the_run`), so a
    /// model walk that only quotes parameters starts no run.
    fn reads_the_run(&self) -> bool {
        use hrw::walk_marks::reads_the_run as marks;
        !self.walk.moments.is_empty()
            || self.walk.stops.iter().any(|stop| {
                stop.stage == "simulation"
                    || stop.figure.is_some()
                    || marks(&stop.text)
                    || stop.why.as_deref().is_some_and(marks)
                    || stop.story.as_ref().is_some_and(|s| marks(&s.text))
            })
    }

    fn stops(&self) -> &[CheckedStop] {
        match &self.state {
            WalkState::Ready(stops) => stops,
            _ => &[],
        }
    }
}

impl HrwWindow {
    /// Open a walk-through from its file, for the model on screen (or the one opening).
    /// Its stop time, if it names one, becomes the run's.
    pub fn open_walk(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let walk = match read_walk(&file) {
            Ok(walk) => walk,
            Err(problem) => {
                self.notice = Some(problem);
                cx.notify();
                return;
            }
        };
        hrw::diagnostics::record_action("walk", file.display().to_string());
        // A walk asked for is a walk to read: its column is shown (Doug, 2026-12-24).
        self.reveal_walk();
        // A run's walk HRW wrote is about the run its job recorded: run to that, so its
        // sentences describe the run on screen (sweep, 2026-12-23).
        let mut walk = walk;
        if walk.t_end.is_none() {
            walk.t_end = hrw::walk_writer::written_run_t_end(&file);
        }
        if let Some(t_end) = walk.t_end {
            match hrw::links::refuse_stop_time(t_end) {
                Some(why) => self.notice = Some(format!("the walk's t_end: {why}")),
                None => self.choose_stop_time(t_end),
            }
        }
        let label = hrw::walk_writer::walk_kind(&file).map(|kind| kind.label());
        let recording = hrw::walk_writer::written_recording(&file)
            .map(|read| read.and_then(|value| hrw::cosim::read_recording(&value)));
        self.walking = Some(Walking {
            draft: draft::Draft::opened(&file),
            file,
            walk,
            label,
            state: WalkState::Waiting(String::new()),
            at: None,
            prose: Vec::new(),
            why: None,
            story: None,
            film: None,
            scroll: gpui::ScrollHandle::new(),
            warning: None,
            ran: false,
            moments: Vec::new(),
            recording,
            recording_shown: false,
        });
        self.check_walk(cx);
    }

    /// A model is being opened. A walk opened before any model waits for it; a walk
    /// through another model does not describe it, and goes. The same model compiled
    /// again may have changed, so the walk may start a run of it again.
    pub(super) fn walk_meets_model(&mut self, same_model: bool) {
        if self.session.asked.is_some() && !same_model {
            self.walking = None;
        }
        // A model newly opened shows its model walk, if one is written (no walk was
        // opened before it, as `--walk` does).
        self.model_walk_due = !same_model && self.walking.is_none();
        if let Some(walking) = &mut self.walking {
            walking.ran = false;
            // Opening clears the run on screen, so a kept run goes back again.
            walking.recording_shown = false;
        }
    }

    /// **Open the model's walk by itself**, once its compile is on screen, when the model
    /// was just opened and no walk is open (Doug, 2026-12-23: walks are HRW's data, not
    /// files to find). The newest model walk written for the text as it is, at its
    /// question. A run's walk never opens by itself: opening one sets the stop time and
    /// starts a run, which waits for a click.
    pub(super) fn open_model_walk_if_due(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.model_walk_due) || self.walking.is_some() {
            return;
        }
        let Some(compiled) = &self.session.compiled else {
            return;
        };
        let written = hrw::walk_writer::written_walks(
            &self.bridge_folder(),
            &compiled.name(),
            self.session.source_text(),
            compiled.unit_key().as_deref(),
        );
        let newest = written
            .into_iter()
            .find(|w| w.kind == hrw::walk_writer::WalkKind::Model && w.current && !w.draft);
        if let Some(walk) = newest {
            self.open_walk(walk.file, cx);
        }
    }

    /// The bridge folder walks are written under and read from: a test's own, or HRW's.
    pub(super) fn bridge_folder(&self) -> PathBuf {
        match &self.walk_writer {
            Some((_, folder)) => folder.clone(),
            None => PathBuf::from(bridge::BRIDGE_DIR),
        }
    }

    /// Put the walk away, and its moments with it.
    pub fn close_walk(&mut self, cx: &mut Context<Self>) {
        self.walking = None;
        self.walk_choices = None;
        self.mark_moments(cx);
        cx.notify();
    }

    /// **Open or close the walk chooser** (Doug, 2026-12-23: only the walk opened last could
    /// be seen). It lists every walk written for the model on screen, read from disk as it
    /// opens, so a walk finished a moment ago is there.
    pub(super) fn toggle_walk_choices(&mut self, cx: &mut Context<Self>) {
        self.walk_choices = match (&self.walk_choices, &self.session.compiled) {
            (None, Some(compiled)) => Some(hrw::walk_writer::written_walks(
                &self.bridge_folder(),
                &compiled.name(),
                self.session.source_text(),
                compiled.unit_key().as_deref(),
            )),
            _ => None,
        };
        cx.notify();
    }

    /// Open the walk chosen from the list, which then closes.
    fn choose_listed_walk(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.walk_choices = None;
        self.open_walk(file, cx);
    }

    /// The chooser's entries as drawn, for tests: `Model: title`, `Run: title`.
    pub fn walk_choice_labels(&self) -> Vec<String> {
        self.walk_choices
            .iter()
            .flatten()
            .map(|w| format!("{}: {}", w.kind.label(), w.title))
            .collect()
    }

    /// The film of the stop on screen, for tests and `examples/shot.rs`.
    pub fn walk_film(&self) -> Option<Entity<Film>> {
        self.walking.as_ref()?.film.clone()
    }

    /// The files of the chooser's entries while it is open, for tests.
    pub fn walks_written_for_test(&self) -> Vec<PathBuf> {
        self.walk_choices
            .iter()
            .flatten()
            .map(|w| w.file.clone())
            .collect()
    }

    /// **A walk's two buttons, beside what the walk is about** (Doug, 2026-12-25: the same in
    /// every view, and only walks in the chooser). The first writes the walk, or opens it once
    /// it is written; the second, shown once it is written, writes it again, and the new walk
    /// replaces the old only after it has passed. While Claude writes it, the first says so and
    /// cannot be pressed. `act` is what a press does: `again` is false for the first button and
    /// true for the second. Used by the stage Summary (a stage walk), the Source tab (the model
    /// walk) and the Simulation tab (the run's walk).
    pub(super) fn walk_bar(
        &self,
        bar: WalkBar,
        act: impl Fn(&mut HrwWindow, bool, &mut Context<HrwWindow>) + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let first_words = if bar.writing {
            bar.writing_words
        } else if bar.written {
            bar.open_words
        } else {
            bar.write_words
        };
        let first_act = act.clone();
        let first = button(bar.id, first_words, !bar.writing)
            .tooltip(tip(bar.about))
            .when(!bar.writing, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| first_act(this, false, cx)))
            });
        let again = (bar.written && !bar.writing).then(|| {
            button(bar.again_id, "Write it again", true)
                .tooltip(tip(
                    "Write the walk again; the new one replaces it once it has passed",
                ))
                .on_click(cx.listener(move |this, _, _, cx| act(this, true, cx)))
        });
        div()
            .debug_selector(move || format!("{}-bar", bar.id))
            .flex()
            .flex_wrap()
            .gap_2()
            .child(first)
            .children(again)
    }

    /// **The model walk's buttons**, on the Source tab's Summary: a model walk is about what the
    /// model says, so it is asked for where the model is read.
    pub(super) fn model_walk_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let bar = WalkBar {
            id: "model-walk",
            again_id: "model-walk-again",
            write_words: "Write a model walk".to_owned(),
            open_words: "Open the model walk".to_owned(),
            writing_words: "Claude is writing a model walk\u{2026}".to_owned(),
            about: "Claude writes a walk through the model itself: what it is for, its parts, \
                    its equations, its parameters and their sources, its assumptions. It needs \
                    no run, takes a few minutes in the background, and opens when ready.",
            writing: self.writing_model_walk(),
            written: self.model_walk_written(),
        };
        self.walk_bar(
            bar,
            |this: &mut HrwWindow, again, cx: &mut Context<HrwWindow>| {
                if again {
                    this.write_model_walk_again(cx);
                } else {
                    this.write_model_walk(cx);
                }
            },
            cx,
        )
    }

    /// **The run's walk buttons**, on the Simulation tab. The stop time is in the words, so
    /// the run a walk will be about is seen before minutes are spent on it; with no run made
    /// with the settings shown, the model runs first.
    pub(super) fn run_walk_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let t_end = self.session.t_end;
        let bar = WalkBar {
            id: "run-walk",
            again_id: "run-walk-again",
            write_words: format!("Write a walk for the run to t = {t_end} s"),
            open_words: format!("Open the walk for the run to t = {t_end} s"),
            writing_words: "Claude is writing a walk for the run\u{2026}".to_owned(),
            about: "Claude writes a walk through the run: its curves, events and solver. It \
                    takes a few minutes in the background and opens when ready.",
            writing: self.writing_walk(),
            written: self.run_walk_written(),
        };
        self.walk_bar(
            bar,
            |this: &mut HrwWindow, again, cx: &mut Context<HrwWindow>| {
                if again {
                    this.write_walk_again(cx);
                } else {
                    this.write_walk(cx);
                }
            },
            cx,
        )
    }

    /// **The co-simulation's walk buttons**, beside its controls (2026-12-27). A walk is
    /// about a run that has ended: pressed while one runs, it says to stop it first. The
    /// walk keeps the run it is about.
    pub(super) fn cosim_walk_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let bar = WalkBar {
            id: "cosim-walk",
            again_id: "cosim-walk-again",
            write_words: "Write a walk for the co-simulation".to_owned(),
            open_words: "Open the walk for the co-simulation".to_owned(),
            writing_words: "Claude is writing a walk for the co-simulation\u{2026}".to_owned(),
            about: "Claude writes a walk through the co-simulation on screen, once it has \
                    stopped: what the controller sent, what the plant did, and how the solver \
                    covered each pass. The walk keeps the run, since no two co-simulations need be alike. \
                    It takes a few minutes in the background and opens when ready.",
            writing: self.writing_cosim_walk(),
            written: self.cosim_walk_written(),
        };
        self.walk_bar(
            bar,
            |this: &mut HrwWindow, again, cx: &mut Context<HrwWindow>| {
                this.write_cosim_walk(again, cx);
            },
            cx,
        )
    }

    /// **The list under the chooser**: each walk by its kind and title, the open one marked,
    /// and one written before the model's text changed says so.
    fn walk_choice_list(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let choices = self.walk_choices.as_ref()?;
        let open = self.walking.as_ref().map(|w| w.file.clone());
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (i, choice) in choices.iter().enumerate() {
            let file = choice.file.clone();
            let is_open = open.as_ref() == Some(&choice.file);
            let row = div()
                .id(("walk-choice", i))
                .debug_selector(move || format!("walk-choice:{i}"))
                .px_3()
                .py_0p5()
                .whitespace_nowrap()
                .cursor_pointer()
                .when(is_open, |d| d.bg(rgb(theme::HOVER)))
                .hover(|d| d.bg(rgb(theme::SELECTED)))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.choose_listed_walk(file.clone(), cx)),
                )
                .child(format!("{}: {}", choice.kind.label(), choice.title))
                .when(choice.draft, |d| {
                    d.child(weak(" \u{2014} draft, not published".to_owned()))
                })
                .when(!choice.current, |d| {
                    d.child(weak(" \u{2014} written for an earlier text".to_owned()))
                });
            rows.push(row.into_any_element());
        }
        let list = menu_box("walk-list")
            .mt_1()
            .min_w(theme::size(200.0))
            .text_size(theme::size(14.0))
            // A press outside closes the list, unless it is on the chooser itself, whose
            // click then closes it (with this too, the click would open it again).
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                if !this.walk_chooser_at.get().contains(&event.position) {
                    this.walk_choices = None;
                    cx.notify();
                }
            }))
            .when(rows.is_empty(), |list| {
                list.child(
                    weak("No walks written for this model yet.".to_owned())
                        .px_3()
                        .py_1(),
                )
            })
            .children(rows);
        Some(gpui::deferred(gpui::anchored().snap_to_window().child(list)).into_any_element())
    }

    /// **Mark the walk's moments on the plots**: those of a walk whose check passed, or
    /// none. Called whenever the walk's check changes and whenever new plots are made.
    pub(super) fn mark_moments(&mut self, cx: &mut Context<Self>) {
        let moments: Vec<Marker> = match &self.walking {
            Some(walking) if matches!(walking.state, WalkState::Ready(_)) => walking
                .moments
                .iter()
                .map(|m| Marker {
                    t: m.t,
                    label: m.label.clone(),
                    detail: m.detail(),
                })
                .collect(),
            _ => Vec::new(),
        };
        if let Some(plots) = &self.plots {
            plots.update(cx, |plots, cx| plots.set_moments(moments, cx));
        }
    }

    /// The walk an export carries, and the stop on screen (from 0): only a walk whose
    /// every stop resolved, since the page refuses any other.
    pub(super) fn walk_for_export(&self) -> Option<(Walk, Option<usize>)> {
        let walking = self.walking.as_ref()?;
        match walking.state {
            // With what the window warns of, so a shared page says it too.
            WalkState::Ready(_) => {
                let mut walk = walking.walk.clone();
                walk.warning = walking.warning.clone();
                Some((walk, walking.at))
            }
            _ => None,
        }
    }

    /// **Every walk an export carries** (Doug, 2026-12-23), each with its label, and where the
    /// page opens: the walk open here, at its stop, with each finished walk written for this
    /// model that describes what the page shows. A model walk does when it was written for
    /// the model's text as it is; a run's walk only when it was written for the run on
    /// screen (its own job), since its numbers are read from the run the page carries.
    pub(super) fn walks_for_export(&self) -> ExportedWalks {
        use hrw::walk_writer::written_walks;
        let mut walks: Vec<(PathBuf, Walk, String)> = Vec::new();
        let Some(compiled) = self.session.compiled.as_ref() else {
            return (Vec::new(), (0, None));
        };
        // The run's walk: a batch run's, or the co-simulation's on screen.
        let this_run = self
            .walk_job_file_on_screen()
            .or_else(|| self.cosim_walk_job_on_screen().map(|job| job.walk_file()));
        let written = written_walks(
            &self.bridge_folder(),
            &compiled.name(),
            self.session.source_text(),
            compiled.unit_key().as_deref(),
        );
        for found in &written {
            let belongs = found.current
                && !found.draft
                && (found.kind.about_the_compile() || this_run.as_ref() == Some(&found.file));
            if !belongs {
                continue;
            }
            if let Ok(walk) = read_walk(&found.file) {
                walks.push((found.file.clone(), walk, found.kind.label().to_owned()));
            }
        }
        let mut start = (0, None);
        if let Some((walk, at)) = self.walk_for_export() {
            let file = self
                .walking
                .as_ref()
                .map(|w| w.file.clone())
                .unwrap_or_default();
            match walks.iter().position(|(f, _, _)| *f == file) {
                // The open one, as the window holds it (with its warning).
                Some(i) => {
                    walks[i].1 = walk;
                    start = (i, at);
                }
                None => {
                    // A walk opened from a file HRW did not write is neither kind it knows.
                    let named = written.iter().find(|w| w.file == file);
                    let label = named.map_or("", |w| w.kind.label()).to_owned();
                    walks.insert(0, (file, walk, label));
                    start = (0, at);
                }
            }
        }
        let walks = walks
            .into_iter()
            .map(|(_, walk, label)| (walk, label))
            .collect();
        (walks, start)
    }

    /// **The walk on screen, for `session.json`**: which walk, which stop, and where the
    /// stop is, so a question asked in the chat about "this" reaches Claude with the stop
    /// it was asked at (Doug, 2026-12-18). `Null` with no walk open.
    pub(super) fn walk_snapshot(&self) -> Value {
        let Some(walking) = &self.walking else {
            return Value::Null;
        };
        let stop = walking.at.and_then(|i| walking.stops().get(i));
        let state = match &walking.state {
            WalkState::Ready(_) => "ready",
            WalkState::Waiting(_) => "waiting",
            WalkState::Refused(_) => "refused",
        };
        serde_json::json!({
            "file": walking.file.display().to_string(),
            "title": walking.walk.title,
            "state": state,
            "stops": walking.stops().len(),
            "stop": walking.at.map(|i| i + 1),
            "place": stop.map(CheckedStop::place),
            "draft": walking.draft.snapshot(),
        })
    }

    /// The open walk and its stop, as a question keeps where it was asked.
    pub(super) fn walk_at(&self) -> Option<hrw::chat::WalkAt> {
        let walking = self.walking.as_ref()?;
        let stop = walking.at.and_then(|i| walking.stops().get(i));
        Some(hrw::chat::WalkAt {
            file: walking.file.clone(),
            stop: walking.at.map(|i| i + 1),
            place: stop.map(CheckedStop::place),
        })
    }

    /// Where the walk's check stands, and the stop on screen, for tests.
    pub fn walk_state(&self) -> Option<(&WalkState, Option<usize>)> {
        self.walking.as_ref().map(|w| (&w.state, w.at))
    }

    /// The note drawn for the question or the first part of the stop's prose, for tests.
    pub fn walk_prose_note(&self) -> Option<Entity<Note>> {
        self.walking
            .as_ref()
            .and_then(|w| w.prose.first().map(|(_, note)| note.clone()))
    }

    /// Whether the open walk is a co-simulation walk, which a new co-simulation would
    /// put another run under.
    pub(super) fn closes_with_a_new_cosimulation(&self) -> bool {
        self.walking.as_ref().is_some_and(|w| w.recording.is_some())
    }

    /// The open walk's title, for tests.
    pub fn walk_title(&self) -> Option<&str> {
        self.walking.as_ref().map(|w| w.walk.title.as_str())
    }

    /// **Put a co-simulation walk's kept run on the Simulation tab**, once: when the walk
    /// has one, a scenario is compiled, and the run is not on screen yet. `Some` with why
    /// it cannot be: the recording does not read, or a co-simulation is running.
    fn show_walks_recording(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let walking = self.walking.as_ref()?;
        let recording = walking.recording.clone()?;
        if walking.recording_shown || self.session.scenario.is_none() || self.session.compiling {
            return None;
        }
        // Another model's walk is refused below, and its run must not be on this model's
        // Simulation tab first. The scenario's name does not tell them apart: every one is
        // `rumoca-scenario.toml`.
        let model = self.session.compiled.as_ref().and_then(|c| c.model.clone());
        if let Some(model) = model
            && let hrw::walk_writer::Fit::OtherModel { .. } =
                hrw::walk_writer::fit(&walking.file, &model, None, None)
        {
            return None;
        }
        let shown = recording.and_then(|run| self.session.show_recorded_cosim(run));
        match shown {
            Ok(()) => {
                if let Some(walking) = &mut self.walking {
                    walking.recording_shown = true;
                }
                self.session.cosim_updated = false;
                self.show_run(cx);
                None
            }
            Err(problem) => Some(problem),
        }
    }

    /// **Check the walk against what is on screen now**, and start the run it needs if
    /// there is none. Called when a walk opens, when a compile's page arrives, and when a
    /// run ends. The stop on screen stays, shown again from the new check.
    pub(super) fn check_walk(&mut self, cx: &mut Context<Self>) {
        // A co-simulation walk is checked against the run it kept and no other (2026-12-27):
        // once its scenario is compiled, that run goes on the Simulation tab. It never starts
        // a run of its own.
        let recording_problem = self.show_walks_recording(cx);
        let Some(walking) = &self.walking else {
            return;
        };
        let cosim_walk = walking.recording.is_some();
        let needs_run = walking.reads_the_run();
        let ran = walking.ran;
        let simulation = match &self.session.run {
            Run::Done(run) => Some(run.clone()),
            _ => None,
        };
        // A run that suits the walk: it succeeded, and ran to the walk's stop time when
        // the walk names one.
        // The stop time the run reached, which a written walk's job records; what was asked
        // of it when it did not succeed.
        let ran_to = self.session.ran.as_ref().and_then(|r| match &r.result {
            Ok(run) => Some(match run.end {
                hrw::worker::RunEnd::Stopped { at } => at,
                _ => run.t_end,
            }),
            Err(_) => r.settings.map(|s| s.0),
        });
        let suits = simulation
            .as_ref()
            .is_some_and(|run| run["simulated"] == true)
            && walking
                .walk
                .t_end
                .is_none_or(|wanted| ran_to.is_some_and(|t| (t - wanted).abs() < 1e-9));
        // A walk that has met its run has had it: a run the reader starts later, with other
        // settings, is checked as it is (and warned of below), never replaced by the
        // walk's own again.
        let ran = ran || suits;
        if suits && let Some(walking) = &mut self.walking {
            walking.ran = true;
        }
        // What the walk must say about itself, and its moments, decided below with the
        // check.
        let mut warning = None;
        let mut moments = Vec::new();
        let state = if self.session.page.is_none() {
            WalkState::Waiting(if self.session.asked.is_none() {
                "Open the model this walk is about.".to_owned()
            } else {
                "Waiting for the compile\u{2026}".to_owned()
            })
        } else if let Some(problem) = recording_problem {
            WalkState::Refused(problem)
        } else if cosim_walk && !self.walking.as_ref().is_some_and(|w| w.recording_shown) {
            WalkState::Waiting(
                "This walk is about a co-simulation run it kept: open the scenario the run was \
                 made from (File \u{2192} Open scenario\u{2026}) to see it."
                    .to_owned(),
            )
        } else if needs_run && self.session.run == Run::Going {
            WalkState::Waiting("Waiting for the run\u{2026}".to_owned())
        } else if needs_run && !suits && !ran && !cosim_walk && self.session.can_simulate() {
            // The walk reads the run, so it starts one, once. A run the reader starts
            // later, with other settings, is checked as it is: the numbers are its own.
            if let Some(walking) = &mut self.walking {
                walking.ran = true;
            }
            self.simulate(cx);
            WalkState::Waiting("Waiting for the run\u{2026}".to_owned())
        } else {
            let page = self.session.page.clone().unwrap_or_default();
            let null = Value::Null;
            let run: &Value = simulation.as_deref().unwrap_or(&null);
            // A written walk's folder says which model and which text it was written for
            // (`hrw::walk_writer::fit`): another model's walk is refused before its stops
            // are checked, since its places may happen to resolve here too.
            let open = self.session.compiled.as_ref().map(|c| c.name());
            let unit = self.session.compiled.as_ref().and_then(|c| c.unit_key());
            let fit = match (self.walking.as_ref(), open.as_deref()) {
                (Some(walking), Some(open)) => hrw::walk_writer::fit(
                    &walking.file,
                    open,
                    self.session.source_text(),
                    unit.as_deref(),
                ),
                _ => hrw::walk_writer::Fit::Unknown,
            };
            warning = fit.warning().map(str::to_owned);
            // A run's walk checked against a run with another stop time: its numbers are
            // this run's, its sentences the other's, and the window says so.
            let wanted = self.walking.as_ref().and_then(|w| w.walk.t_end);
            let other_run = match (needs_run, wanted, ran_to) {
                (true, Some(wanted), Some(on_screen)) if (on_screen - wanted).abs() >= 1e-9 => {
                    Some(hrw::walk_writer::other_run_warning(wanted, on_screen))
                }
                _ => None,
            };
            // A scenario's run is its co-simulation, which has no stop time to compare.
            let other_run = other_run.or_else(|| {
                (needs_run && wanted.is_some() && self.session.scenario.is_some())
                    .then(|| hrw::walk_writer::OTHER_KIND_OF_RUN.to_owned())
            });
            if let Some(other) = other_run {
                warning = Some(match warning {
                    Some(first) => format!("{first} {other}"),
                    None => other,
                });
            }
            match (
                self.walking.as_ref(),
                fit.refusal(open.as_deref().unwrap_or_default()),
            ) {
                (Some(_), Some(refusal)) => WalkState::Refused(refusal),
                (Some(walking), None) => {
                    match check_walk(&page, run, &walking.walk, ProseForm::Markdown) {
                        Ok(stops) => {
                            // Checked with the stops, so these cannot fail here.
                            moments = check_moments(run, &walking.walk).unwrap_or_default();
                            WalkState::Ready(stops)
                        }
                        Err(problem) => WalkState::Refused(problem),
                    }
                }
                (None, _) => return,
            }
        };
        let Some(walking) = &mut self.walking else {
            return;
        };
        walking.state = state;
        walking.warning = warning;
        // An edit refused for what was on screen then is tried again on what is now.
        walking.draft.try_again();
        walking.moments = moments;
        self.mark_moments(cx);
        let Some(walking) = &mut self.walking else {
            return;
        };
        let at = walking.at.filter(|i| *i < walking.stops().len());
        if matches!(walking.state, WalkState::Ready(_)) {
            self.show_walk_stop(at, cx);
        } else {
            self.walk_notes(None, cx);
        }
        cx.notify();
    }

    /// Show a stop, or with `None` the walk's question. The stop's place is opened: the
    /// plots set up for it, its stage's tree opened to its node, or its part of the model.
    pub fn show_walk_stop(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(walking) = &mut self.walking else {
            return;
        };
        walking.at = at;
        // The panel keeps its height, so a long stop scrolls; the next starts at the top.
        walking.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        let count = walking.stops().len();
        let stop = at.and_then(|i| walking.stops().get(i).cloned());
        // An action, so `session.json` is written again and says which stop is on screen.
        let shown = match at {
            Some(i) => format!("stop {} of {count}", i + 1),
            None => "the opening page".to_owned(),
        };
        hrw::diagnostics::record_action("walk-stop", shown);
        self.walk_notes(stop.as_ref(), cx);
        let Some(stop) = stop else {
            cx.notify();
            return;
        };
        if let Some(plot) = &stop.plot {
            self.views.insert(StageKind::Simulation, "Plots".to_owned());
            self.select(Tab::Stage(StageKind::Simulation), cx);
            if let Some(plots) = &self.plots {
                plots.update(cx, |plots, cx| {
                    plots.show_stop(&plot.show, plot.from, plot.to, cx);
                });
            }
        } else if let Some(kind) = StageKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.notebook_key() == stop.stage)
        {
            if let Some(part) = stop.tree.clone() {
                self.go(kind, Some("FlatEquations".to_owned()), Then::Part(part), cx);
            } else if let Some(file) = stop.file.clone() {
                // A file of Parse's compile unit: its node in the *Compile unit* view.
                let steps: Vec<String> = std::iter::once(file).chain(stop.path.clone()).collect();
                let segs = self
                    .session
                    .page
                    .as_ref()
                    .and_then(|page| bridge::segs_of(page.get("parse_unit")?, &steps));
                match segs {
                    Some(segs) => self.go(
                        kind,
                        Some(hrw::stage_view::UNIT_VIEW.to_owned()),
                        Then::Node(segs),
                        cx,
                    ),
                    None => {
                        self.notice = Some(format!(
                            "this window has no node at {} in the compile unit",
                            steps.join(" > ")
                        ));
                    }
                }
            } else if stop.path.is_empty() {
                self.go(kind, None, Then::Look, cx);
            } else {
                let value = self.session.compiled.as_ref().and_then(|c| {
                    let value = c.stages.get(kind).value.as_ref()?;
                    bridge::segs_of(value, &stop.path)
                });
                match value {
                    Some(segs) => self.go(kind, Some("Tree".to_owned()), Then::Node(segs), cx),
                    None => {
                        self.notice = Some(format!(
                            "this window has no node at {} in {}",
                            stop.path.join(" > "),
                            kind.name()
                        ));
                    }
                }
            }
        }
        cx.notify();
    }

    /// Draw the question (`None`) or a stop's prose and *Why* as notes, whose links the
    /// window follows: a source link lights its line.
    fn walk_notes(&mut self, stop: Option<&CheckedStop>, cx: &mut Context<Self>) {
        let Some(walking) = &self.walking else {
            return;
        };
        let why = stop.and_then(|stop| stop.why.clone());
        let story = stop.and_then(|stop| stop.story.clone());
        // Each section selects in an area of its own (`WALK_AREAS`), so a drag in one
        // selects nothing in another.
        let note = |text: Option<String>, area: String, cx: &mut Context<Self>| {
            text.map(|text| {
                let note = walking.draft.mark(Note::new(&text).fitted().named(area));
                let note = cx.new(|_| note);
                cx.subscribe(&note, |this, _, LinkClicked(target), cx| {
                    this.follow_note_link(target, cx);
                })
                .detach();
                note
            })
        };
        let mut prose = Vec::new();
        match stop {
            Some(stop) => {
                for (place, text) in &stop.sections {
                    let drawn = note(Some(text.clone()), text_area(*place), cx);
                    prose.extend(drawn.map(|n| (Some(*place), n)));
                }
            }
            // Before the first stop: the question, then what to read first.
            None => {
                let opening = walking.walk.opening_markdown();
                let drawn = note(opening, WALK_QUESTION_AREA.to_owned(), cx);
                prose.extend(drawn.map(|n| (None, n)));
            }
        }
        // The *Why* continues the last section.
        let last = stop.and_then(|stop| stop.sections.last());
        let last = last.map_or(Place::Rumoca, |(place, _)| *place);
        let why = note(why, why_area(last), cx);
        // The story's note, and its sources joined into one line to show beneath it.
        let story = match story {
            Some(story) => note(Some(story.prose), WALK_SYSTEM_AREA.to_owned(), cx)
                .map(|n| (n, story.from.join("; "))),
            None => None,
        };
        // A new stop's film starts afresh; the last stop's, and its playing, is dropped.
        let film = stop
            .and_then(|stop| stop.figure.clone())
            .map(|figure| cx.new(|_| Film::new(figure)));
        if let Some(walking) = &mut self.walking {
            walking.film = film;
            walking.prose = prose;
            walking.why = why;
            walking.story = story;
        }
    }

    /// The next stop, or the one before, as on the page. **The opening page is one of the
    /// places**, between the last stop and the first: it holds the walk's question and
    /// *Before you start*, which a reader goes back to (Doug, 2026-12-28: the arrows went
    /// round the stops and never returned to it).
    fn step_walk(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(walking) = &self.walking else {
            return;
        };
        let count = walking.stops().len();
        if count == 0 {
            return;
        }
        let at = match (walking.at, forward) {
            (None, true) => Some(0),
            (None, false) => Some(count - 1),
            (Some(i), true) => (i + 1 < count).then_some(i + 1),
            // `None`, the opening page, from the first stop.
            (Some(i), false) => i.checked_sub(1),
        };
        self.show_walk_stop(at, cx);
    }

    /// **With a model and no walk open, the panel is only its chooser row** (Doug,
    /// 2026-12-23): the walks written for the model are one click away, and nothing else
    /// takes room from it. Walks are written from what they are about (`walk_bar`).
    fn no_walk_panel(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.session.compiled.is_none() {
            // The column is there before a model is: say what it is for.
            return Some(
                div()
                    .debug_selector(|| "walk-empty".into())
                    .p_3()
                    .child(weak("Walks: open a model to choose one or write one."))
                    .into_any_element(),
            );
        }
        Some(
            div()
                .debug_selector(|| "walk-empty".into())
                .flex_none()
                .w_full()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .child(self.walk_chooser_row("Choose a walk".to_owned(), false, cx))
                .into_any_element(),
        )
    }

    /// **The chooser row** (Doug, 2026-12-23): *Walk*, set like *Find variable*, then the
    /// open walk's name, which a click opens a list beneath of the model's walks: only walks,
    /// since 2026-12-25 (Doug), when writing them moved beside what each is about. Then ✕, when a walk is open (`closable`), which closes it
    /// and deletes nothing. A long title is cut short rather than pushing ✕ onto a line of
    /// its own.
    fn walk_chooser_row(&self, named: String, closable: bool, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_none().text_size(theme::size(14.0)).child("Walk"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("walk-chooser")
                            .debug_selector(|| "walk-chooser".into())
                            .relative()
                            .flex()
                            .gap_1()
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::SELECTED)))
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(div().flex_1().min_w_0().truncate().child(named))
                            .child(div().flex_none().child("\u{25be}"))
                            .child(super::menus::record_bounds(self.walk_chooser_at.clone()))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_walk_choices(cx))),
                    )
                    .children(self.walk_choice_list(cx)),
            )
            .children(closable.then(|| {
                // Closing, not deleting (Doug asked, 2026-12-23): the walk stays in the list.
                button("walk-close", "\u{2715}", true)
                    .tooltip(tip("Close this walk (it stays in the walk list)"))
                    .on_click(cx.listener(|this, _, _, cx| this.close_walk(cx)))
            }))
    }

    /// The walk's column: the chooser, ◀ ▶, where the stop is, and its prose, filling the
    /// column (Doug, 2026-12-24: a column of its own).
    pub(super) fn walk_panel(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let Some(walking) = self.walking.as_ref() else {
            return self.no_walk_panel(cx);
        };
        let count = walking.stops().len();
        let status = match (&walking.state, walking.at) {
            (WalkState::Ready(_), Some(i)) => format!("Stop {} of {count}", i + 1),
            (WalkState::Ready(_), None) => {
                let stops = if count == 1 { "stop" } else { "stops" };
                format!("{count} {stops} \u{2014} press \u{25b6} to begin")
            }
            (WalkState::Waiting(why), _) => why.clone(),
            (WalkState::Refused(_), _) => "Refused".to_owned(),
        };
        let stop = walking.at.and_then(|i| walking.stops().get(i));
        let place = stop.map(CheckedStop::place);
        let refused = match &walking.state {
            WalkState::Refused(problem) => Some(problem.clone()),
            _ => None,
        };
        let area = Area::new("walk");
        // The walk's name, how it was written (`Model: `, `Run: `) before its title; just
        // the title for a walk HRW did not write.
        let named = match walking.label {
            // A title that already starts with the label is not given it twice.
            Some(kind) if walking.walk.title.starts_with(&format!("{kind}:")) => {
                walking.walk.title.clone()
            }
            Some(kind) => format!("{kind}: {}", walking.walk.title),
            None => walking.walk.title.clone(),
        };
        let chooser_row = self.walk_chooser_row(named, true, cx);
        let step_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                button("walk-prev", "\u{25c0}", count > 0)
                    .tooltip(tip("Previous stop"))
                    .on_click(cx.listener(|this, _, _, cx| this.step_walk(false, cx))),
            )
            .child(
                button("walk-next", "\u{25b6}", count > 0)
                    .tooltip(tip("Next stop"))
                    .on_click(cx.listener(|this, _, _, cx| this.step_walk(true, cx))),
            )
            .child(
                div()
                    .debug_selector(|| "walk-status".into())
                    .text_color(rgb(theme::WEAK))
                    .child(status),
            );
        let head = div()
            .debug_selector(|| "walk-head".into())
            .py_2()
            .mb_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(chooser_row)
            .child(step_row);
        // **The *Why* is more of the last section**, not one of its own (Doug,
        // 2026-12-23): it is the mathematics behind that section's text, so it simply
        // continues it, a paragraph's space below, with no heading.
        let why = walking.why.clone().map(|note| {
            div()
                .debug_selector(|| "walk-why".into())
                .mt_2()
                .child(note)
        });
        // The story, what the modelled system is doing, comes first in its own band, and
        // Rumoca's account follows under its own heading: problem before mechanism, the
        // order Doug chose on 2026-12-22. **Every stop has both headings** (Doug,
        // 2026-12-23): a stop with no story says so, because knowing there is nothing
        // to say about the system there is itself information. The question, before the
        // first stop, has neither. **A walk that names the places its text is about shows
        // only the headings it uses** (Doug, 2026-12-31; `hrw::walk_sections`).
        //
        // **Headings bright, text muted** (Doug, 2026-12-23): the headings are what the eye
        // finds first, and the text below them is `theme::MUTED`, set once on the box that
        // holds every section.
        //
        // **A heading outranks a bold lead-in in the text** (Doug, 2026-12-23: "In Rumoca"
        // read weaker than **The run.** beneath it). So it is white, a little larger than
        // the text, in capitals, with a rule beneath it across the section.
        let layer = |name: &str, key: &str| {
            let selector = format!("walk-layer-{key}");
            div()
                .debug_selector(move || selector)
                .mb_2()
                .pb_1()
                .border_b_1()
                .border_color(rgb(theme::LINE))
                // 25 % smaller than the 17 it was (Doug, 2026-12-23); still larger than the
                // text, and the rule and capitals carry the rest.
                .text_size(theme::size(13.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .child(name.to_uppercase())
        };
        // **On screen**: where the stop points, under a heading like the others (Doug,
        // 2026-12-23: the line was valuable but said nothing of what it was).
        let place = place.map(|place| {
            div().child(layer("On screen", "place")).child(
                div()
                    .debug_selector(|| "walk-place".into())
                    .font_family(theme::MONO)
                    .text_size(theme::size(13.0))
                    .child(place),
            )
        });
        // A small grey line: the story's sources, or the sentence saying there is none.
        let small = |selector: &'static str, words: String| {
            div()
                .debug_selector(move || selector.into())
                .mt_1()
                .text_size(theme::size(12.0))
                .text_color(rgb(theme::WEAK))
                .child(words)
        };
        // A plain section like Rumoca's: no bar and no tint (Doug, 2026-12-23).
        let has_band = stop.is_some_and(|stop| stop.story.is_some() || !stop.named);
        let story = has_band.then(|| {
            let band = div()
                .debug_selector(|| "walk-story".into())
                .child(layer("In the system", "system"));
            match walking.story.clone() {
                Some((note, from)) => band
                    .child(note)
                    .child(small("walk-story-from", format!("from {from}"))),
                None => band.child(small(
                    "walk-no-story",
                    hrw::compile_report::NO_STORY.to_owned(),
                )),
            }
        });
        // A diagram drawn from the compile's data, under the text it illustrates, then the
        // run's figure or film, then the *Why*: all in the last section.
        let pictures = div()
            .when(
                stop.is_some_and(|stop| walking.draft.picture_changed(stop)),
                crate::markdown::changed_bar,
            )
            .children(
                stop.and_then(|stop| stop.diagram.as_ref())
                    .map(crate::views::diagram::draw),
            )
            .children(walking.film.clone());
        // Each part of the text under the place it is about. The question, before the first
        // stop, is the text alone.
        let mut sections: Vec<gpui::Div> = Vec::new();
        for (place, note) in &walking.prose {
            let key = place.map_or("question", Place::key);
            sections.push(
                div()
                    .debug_selector(move || format!("walk-{key}"))
                    .children(place.map(|place| layer(place.heading(), place.key())))
                    .child(note.clone()),
            );
        }
        let last = sections.pop().unwrap_or_else(div);
        sections.push(last.child(pictures).children(why));
        Some(
            div()
                .debug_selector(|| "walk".into())
                .w_full()
                // The whole column, whatever the stop's length: a long stop scrolls inside
                // (`walk-prose`), so the column never changes size as the walk steps.
                .flex_1()
                .min_h_0()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .flex()
                .flex_col()
                .gap_1()
                .child(head)
                .children(refused.map(|problem| {
                    area.words(problem, cx)
                        .debug_selector(|| "walk-refused".into())
                        .text_color(rgb(theme::ERROR))
                }))
                // Written for an earlier text of this model: said above every stop, so
                // no stop is read as current without it.
                .children(walking.warning.clone().map(|warning| {
                    div()
                        .debug_selector(|| "walk-warning".into())
                        .text_color(rgb(theme::CODE))
                        .child(format!("\u{26a0} {warning}"))
                }))
                // A draft says it is one, and an edit that did not check says why it is not
                // what is on screen (`draft`).
                .children(walking.draft.line().map(|line| {
                    div()
                        .debug_selector(|| "walk-draft".into())
                        .mb_2()
                        .text_size(theme::size(13.0))
                        .text_color(rgb(theme::CODE))
                        .child(line)
                }))
                .children(walking.draft.problem().map(|problem| {
                    Area::new("walk-edit")
                        .words(problem, cx)
                        .debug_selector(|| "walk-edit-refused".into())
                        .text_color(rgb(theme::ERROR))
                }))
                .child(
                    // The prose scrolls inside the panel when it is longer than the room.
                    div()
                        .id("walk-prose")
                        .debug_selector(|| "walk-prose".into())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&walking.scroll)
                        // Out into the panel's margin and back: what scrolls is cut off at
                        // its box, and the bar beside an edit is drawn in the margin.
                        .ml(px(-10.0))
                        .pl(px(10.0))
                        // The sections one above the other, with room between them.
                        .flex()
                        .flex_col()
                        .gap_4()
                        .text_color(rgb(theme::MUTED))
                        .children(place)
                        .children(story)
                        .children(sections),
                )
                .into_any_element(),
        )
    }
}

/// What a walk's buttons say and do not yet know ([`HrwWindow::walk_bar`]).
pub(super) struct WalkBar {
    /// The first button's test name (`button:<id>`); its row is `<id>-bar`.
    pub id: &'static str,
    /// The second button's, *Write it again*.
    pub again_id: &'static str,
    /// The first button before the walk is written, once it is, and while it is written.
    pub write_words: String,
    pub open_words: String,
    pub writing_words: String,
    /// The first button's tooltip.
    pub about: &'static str,
    pub writing: bool,
    pub written: bool,
}
