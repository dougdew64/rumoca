//! **What the window is looking at**: the worker, the model being compiled, the log, and
//! the run. No drawing and no GPUI here, so all of it can be tested without a window.
//!
//! The worker compiles and simulates on its own thread. The window asks with
//! [`Session::open`] (which also compiles a model again) and [`Session::simulate`], and
//! passes each answer to [`Session::hear`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hrw::compiled::Compiled;
use hrw::simulation_view::ReportSimulation;
use hrw::worker::{
    Answer, DEFAULT_SIM_T_END, FromWorker, LogEntry, Outcome, StageBundle, StageKind, ToWorker,
    Worker,
};
use serde_json::Value;

/// What was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    File(PathBuf),
    /// A class in a loaded library, by qualified name.
    Library(String),
}

impl Asked {
    /// The identity the worker's answers carry: a file's path, or a library model's name.
    pub fn id(&self) -> PathBuf {
        match self {
            Self::File(path) => path.clone(),
            Self::Library(name) => PathBuf::from(name),
        }
    }

    /// What to call it on screen: the file's name, or the model's.
    pub fn name(&self) -> String {
        match self {
            Self::File(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            Self::Library(name) => name.clone(),
        }
    }
}

/// A file's path as one absolute path with no `.` or `..` in it, so that a path typed on
/// the command line (`../test-models/X.mo`) equals the one a link finds for the same file.
/// Two spellings of one file would count as two models, and a link to the model on
/// screen would compile it again.
///
/// Worked out from the text, not with `std::fs::canonicalize`: on Windows that adds a
/// `\\?\` prefix no other path here has, and it follows links that HRW's own paths do not.
pub fn tidy_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut tidy = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                tidy.pop();
            }
            other => tidy.push(other),
        }
    }
    tidy
}

/// A stage as the tab row needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageState {
    pub kind: StageKind,
    pub outcome: Outcome,
    pub has_value: bool,
    pub note: Option<String>,
}

/// The simulation, if any.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Run {
    #[default]
    None,
    Going,
    /// Finished, as the page data's `simulation` object, whether it succeeded or failed.
    Done(Arc<Value>),
}

/// The data for a page, ready to be built away from the window's thread: a large model's
/// takes long enough to notice.
pub struct PageJob {
    pub compiled: Arc<Compiled>,
    pub source: Option<String>,
}

impl PageJob {
    pub fn build(&self) -> Value {
        self.compiled.page_data(self.source.as_deref(), None)
    }
}

pub struct Session {
    /// `None` in tests that supply the worker's messages themselves.
    worker: Option<Worker>,
    pub asked: Option<Asked>,
    pub compiling: bool,
    /// What the libraries are doing, for the status line.
    pub libraries: String,
    pub loading_libraries: bool,
    pub log: Vec<LogEntry>,
    pub stages: Vec<StageState>,
    pub compiled: Option<Arc<Compiled>>,
    /// Everything the compile has to show. Arrives a moment after the compile.
    pub page: Option<Arc<Value>>,
    /// The source panel's content (`compile_report::source_panel_json`), or why there is
    /// none. Present as soon as a file is opened, before its compile finishes.
    pub source: Option<Result<Arc<Value>, String>>,
    source_text: Option<String>,
    pub run: Run,
    /// The finished run, as the report carries it.
    pub ran: Option<ReportSimulation>,
    /// The settings of the run now going, which may no longer be the ones on screen.
    run_settings: (f64, Option<f64>),
    pub t_end: f64,
    /// `None`: whatever the model declares.
    pub tolerance: Option<f64>,
    tracing: bool,
    /// How many requests have been sent to the worker: the number of the last one. The
    /// worker numbers what it receives the same way (`hrw::worker::Answer`).
    sent: u64,
    /// The number of the compile request of the model on screen.
    compile_request: u64,
    /// The number of the request of the run now going.
    run_request: u64,
    /// The flag that stops the batch run going ([`Self::stop_simulation`]).
    run_stop: Arc<std::sync::atomic::AtomicBool>,
    /// **Which of a file's models the reader chose** (2026-12-25), and for which file. A
    /// file may declare several; without a choice the worker compiles the one Rumoca
    /// infers. Kept while the same file is compiled again, so an edit and a save do not
    /// put the reader back on the inferred model.
    pub chosen_model: Option<(PathBuf, String)>,
    /// **The scenario the model on screen was opened from** (File → Open scenario…,
    /// `docs/cosimulation-plan.md`), or `None` for a model opened by itself. A scenario's
    /// run is a co-simulation, so its Simulation tab starts one instead of a batch run.
    pub scenario: Option<PathBuf>,
    /// The scenario's text as it was opened and compiled: a co-simulation starts only
    /// while the file still says this ([`Self::cosimulate`]), and the run keeps it.
    scenario_text: Option<String>,
    /// What the open scenario lacks for a controller to reach it, read when it was opened
    /// (`hrw::cosim::missing_for_controller`); `None` when one can.
    lacks_for_controller: Option<Vec<&'static str>>,
    /// The pacing the next co-simulation runs with: one of Rumoca's own
    /// (`hrw::cosim::PACINGS`).
    pub pacing: hrw::cosim::SimPacingMode,
    /// The co-simulation started from this window, while it runs and after it ends.
    cosim: Option<CoSim>,
    /// A co-simulation's passes or its end arrived since the window last looked: the
    /// plots are grown or made from [`Self::run`]. The window clears it.
    pub cosim_updated: bool,
    /// Passes or an end have arrived since the window last looked, drawn or not.
    pub cosim_news: bool,
    /// Passes have arrived that are not in [`Self::run`] yet.
    pub cosim_behind: bool,
    /// When the drawing under way began.
    cosim_drawing: Option<Instant>,
    /// When the passes were last drawn, and how long it took.
    cosim_draw_cost: Option<(Instant, Duration)>,
    /// The batch run going, as far as it has got; `None` once it has ended.
    pub so_far: Option<Arc<Value>>,
    /// Whether [`Self::so_far`] is newer than the plots.
    pub so_far_updated: bool,
    run_facts: Option<Arc<hrw::simulation_view::RunFacts>>,
}

/// **A finished co-simulation on screen** ([`Session::finished_cosim`]), borrowed.
pub struct FinishedCoSim<'a> {
    /// The scenario open now, whose folder a walk's writer may read.
    pub scenario: &'a std::path::Path,
    /// The scenario's file name and text as the run was made with them.
    pub scenario_name: &'a str,
    pub scenario_text: Option<&'a str>,
    pub pacing: hrw::cosim::SimPacingMode,
    pub passes: &'a [hrw::cosim::Pass],
    pub ended: &'a Result<u64, String>,
}

impl FinishedCoSim<'_> {
    /// The run, owned, for work on another thread.
    pub fn kept(&self) -> hrw::compiled::KeptCoSim {
        hrw::compiled::KeptCoSim {
            scenario: self.scenario.to_path_buf(),
            scenario_name: self.scenario_name.to_owned(),
            scenario_text: self.scenario_text.map(str::to_owned),
            pacing: self.pacing,
            passes: self.passes.to_vec(),
            ended: self.ended.clone(),
        }
    }

    /// What a walk of it keeps (`hrw::cosim::recording_json`).
    pub fn recording(&self) -> serde_json::Value {
        hrw::cosim::recording_json(
            self.scenario_name,
            self.scenario_text,
            self.pacing,
            self.passes,
            self.ended,
        )
    }
}

/// A file's name, for a recording.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A co-simulation drawn faster than this is drawn whenever passes arrive.
const DRAWN_AT_ONCE: Duration = Duration::from_millis(50);

/// A co-simulation the window started: what stops it, and what it has sent so far.
struct CoSim {
    /// The number of the request that started it; its passes and its end carry it. A
    /// run put back from a walk's recording has none ([`Session::show_recorded_cosim`]).
    request: Option<u64>,
    /// The pacing it ran with, which the chooser may since have changed.
    pacing: hrw::cosim::SimPacingMode,
    /// The scenario's file name and text it ran with.
    scenario_name: String,
    scenario_text: Option<String>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    passes: Vec<hrw::cosim::Pass>,
    /// How it ended, once it has.
    ended: Option<Result<u64, String>>,
}

impl Session {
    /// Start the worker and load the Modelica libraries. `wake` is called on the
    /// worker's thread whenever an answer is waiting.
    pub fn start(libraries: Vec<PathBuf>, wake: impl Fn() + Send + 'static) -> Self {
        let mut session = Self::with_worker(Worker::spawn_waking(wake));
        session.load_libraries(libraries);
        session
    }

    /// Load the Modelica libraries in these folders, in place of those there are.
    pub fn load_libraries(&mut self, roots: Vec<PathBuf>) {
        self.libraries = "Loading the Modelica libraries\u{2026}".to_owned();
        self.loading_libraries = true;
        self.send(ToWorker::SetLibraries(roots));
    }

    /// A session that talks to this worker. Tests use it to hand in one that has died
    /// ([`Worker::disconnected`]).
    pub fn with_worker(worker: Worker) -> Self {
        let mut session = Self::without_worker();
        session.worker = Some(worker);
        session
    }

    /// A session whose answers the caller supplies.
    pub fn without_worker() -> Self {
        Self {
            worker: None,
            asked: None,
            compiling: false,
            libraries: String::new(),
            loading_libraries: false,
            log: Vec::new(),
            stages: Vec::new(),
            compiled: None,
            page: None,
            source: None,
            source_text: None,
            run: Run::None,
            ran: None,
            run_settings: (DEFAULT_SIM_T_END, None),
            t_end: DEFAULT_SIM_T_END,
            tolerance: None,
            tracing: false,
            sent: 0,
            compile_request: 0,
            run_request: 0,
            run_stop: Arc::default(),
            chosen_model: None,
            scenario: None,
            pacing: hrw::cosim::SimPacingMode::Lockstep,
            scenario_text: None,
            lacks_for_controller: None,
            cosim: None,
            cosim_updated: false,
            cosim_news: false,
            cosim_behind: false,
            cosim_drawing: None,
            cosim_draw_cost: None,
            so_far: None,
            so_far_updated: false,
            run_facts: None,
        }
    }

    pub fn tracing(&self) -> bool {
        self.tracing
    }

    /// Whether the next compile's log carries Rumoca's own trace events.
    pub fn set_tracing(&mut self, on: bool) {
        self.tracing = on;
        self.send(ToWorker::SetTracing(on));
    }

    /// Send a request, and return its number. Counted with no worker too, so a test
    /// numbers its answers as the worker would.
    fn send(&mut self, message: ToWorker) -> u64 {
        self.sent += 1;
        if let Some(worker) = &mut self.worker {
            worker.send(message);
        }
        self.sent
    }

    /// The next answer waiting, if any.
    pub fn next_answer(&self) -> Option<Answer> {
        self.worker.as_ref()?.try_recv()
    }

    /// Whether the worker's thread is gone, so nothing asked will ever be answered.
    pub fn worker_died(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| w.send_failed)
    }

    /// Open a model and compile it. What was on screen for the last one is dropped at
    /// once: a new model must never be shown beside another's results.
    pub fn open(&mut self, asked: Asked) {
        self.clear_for_open();
        self.scenario = None;
        self.compile_request = match &asked {
            Asked::File(path) => {
                self.read_source(path);
                match self.model_chosen_for(path) {
                    Some(model) => self.send(ToWorker::CompileFileAs {
                        path: path.clone(),
                        model,
                    }),
                    None => self.send(ToWorker::Compile(path.clone())),
                }
            }
            Asked::Library(name) => self.send(ToWorker::CompileLibraryModel(name.clone())),
        };
        self.asked = Some(asked);
    }

    /// **Open a scenario** (`rumoca-scenario.toml`) and compile the model it names, with
    /// stages 7–12 from the scheduled run's preparation (`ToWorker::CompileScenario`).
    /// The model's source shows at once; a scenario HRW cannot open says why on every
    /// stage when the worker answers.
    pub fn open_scenario(&mut self, scenario: PathBuf) {
        self.clear_for_open();
        let model = hrw::cosim::model_file(&scenario);
        match &model {
            Ok(path) => self.read_source(path),
            Err(problem) => self.source = Some(Err(problem.clone())),
        }
        self.compile_request = self.send(ToWorker::CompileScenario(scenario.clone()));
        // The worker's answer names the model file, or the scenario when it names none.
        self.asked = Some(Asked::File(model.unwrap_or_else(|_| scenario.clone())));
        self.scenario_text = std::fs::read_to_string(&scenario).ok();
        self.lacks_for_controller = hrw::cosim::missing_for_controller(&scenario);
        self.scenario = Some(scenario);
    }

    /// What every open drops: the last model's compile, log and run. A run still going is
    /// stopped, batch or co-simulated; the worker would finish a batch run before it
    /// began this compile.
    fn clear_for_open(&mut self) {
        self.stop_simulation();
        self.stop_cosimulation();
        self.cosim = None;
        self.cosim_updated = false;
        self.cosim_behind = false;
        self.so_far = None;
        self.so_far_updated = false;
        self.scenario_text = None;
        self.lacks_for_controller = None;
        self.compiling = true;
        self.log.clear();
        self.stages.clear();
        self.compiled = None;
        self.page = None;
        self.run = Run::None;
        self.ran = None;
        self.source = None;
        self.source_text = None;
    }

    /// Whether *Start co-simulation* may start one: a scenario compiled through Solve
    /// lowering, and none going.
    pub fn can_cosimulate(&self) -> bool {
        self.scenario.is_some()
            && !self.compiling
            && !self.cosim_running()
            && self
                .compiled
                .as_ref()
                .is_some_and(|c| c.stages.solve_lowering.value.is_some())
    }

    /// The warning that no controller can reach the open scenario, under the pacing chosen.
    pub fn no_controller_note(&self) -> Option<String> {
        let missing = self.lacks_for_controller.as_ref()?;
        Some(hrw::cosim::no_controller_note(missing, self.pacing))
    }

    /// Whether a co-simulation started here is still going.
    pub fn cosim_running(&self) -> bool {
        self.cosim.as_ref().is_some_and(|c| c.ended.is_none())
    }

    /// Whether the co-simulation is one that can wait for its controller for ever: a
    /// lockstep run that has made a pass and has not been asked to stop. Rumoca cannot tell a controller that has finished from one
    /// that is paused, because UDP has no connection to close.
    pub fn cosim_can_wait(&self) -> bool {
        self.cosim.as_ref().is_some_and(|cosim| {
            cosim.ended.is_none()
                && cosim.pacing == hrw::cosim::SimPacingMode::Lockstep
                && !cosim.passes.is_empty()
                && !cosim.stop.load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    /// Start the scenario's co-simulation with the pacing chosen. It runs on a thread of
    /// the worker's own until [`Self::stop_cosimulation`], and its passes arrive as
    /// answers numbered as this request.
    ///
    /// Refused when the scenario or its model has changed on disk since it was compiled:
    /// the run would prepare the files as they are now, and the stage tabs show them as
    /// they were.
    pub fn cosimulate(&mut self) -> Result<(), String> {
        if !self.can_cosimulate() {
            return Ok(());
        }
        let Some(scenario) = self.scenario.clone() else {
            return Ok(());
        };
        let model = match &self.asked {
            Some(Asked::File(model)) => Some(model.clone()),
            _ => None,
        };
        let changed =
            |file: &Path, then: Option<&str>| std::fs::read_to_string(file).ok().as_deref() != then;
        let edited = if changed(&scenario, self.scenario_text.as_deref()) {
            Some(scenario.clone())
        } else {
            model.filter(|model| changed(model, self.source_text.as_deref()))
        };
        if let Some(file) = edited {
            return Err(format!(
                "{} has changed since it was compiled: reload it (File \u{2192} Reload) so the \
                 co-simulation runs what the stage tabs show",
                file.display()
            ));
        }
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let scenario_name = file_name(&scenario);
        let request = self.send(ToWorker::CoSimulate {
            scenario,
            pacing: Some(self.pacing),
            stop: Arc::clone(&stop),
        });
        self.cosim = Some(CoSim {
            request: Some(request),
            pacing: self.pacing,
            scenario_name,
            scenario_text: self.scenario_text.clone(),
            stop,
            passes: Vec::new(),
            ended: None,
        });
        self.ran = None;
        self.run = Run::Done(Arc::new(hrw::cosim::simulation_json(
            &[],
            None,
            self.pacing,
        )));
        self.cosim_updated = true;
        self.cosim_news = true;
        self.cosim_behind = false;
        self.cosim_draw_cost = None;
        Ok(())
    }

    /// Ask the co-simulation going to stop. It ends within the transport's receive
    /// timeout, and its end arrives as an answer.
    pub fn stop_cosimulation(&mut self) {
        if let Some(cosim) = &self.cosim
            && cosim.ended.is_none()
        {
            cosim.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Put the co-simulation's passes so far on screen.
    fn draw_cosim(&mut self) {
        if let Some(cosim) = &self.cosim {
            self.cosim_drawing = Some(Instant::now());
            self.run = Run::Done(Arc::new(hrw::cosim::simulation_json(
                &cosim.passes,
                cosim.ended.as_ref(),
                cosim.pacing,
            )));
            self.cosim_updated = true;
            self.cosim_behind = false;
        }
    }

    /// The window has drawn the passes [`Self::draw_cosim`] gave it: how long both took
    /// says how soon the next are worth drawing ([`Self::cosim_wait`]).
    pub fn cosim_drawn(&mut self) {
        if let Some(began) = self.cosim_drawing.take() {
            self.cosim_draw_cost = Some((Instant::now(), began.elapsed()));
        }
    }

    /// As if drawing the passes took this long, for tests.
    pub fn drawing_takes(&mut self, cost: Duration) {
        self.cosim_draw_cost = Some((Instant::now(), cost));
    }

    /// **How long until the passes are drawn again**, so that drawing a long run takes at
    /// most about a fifth of the window's time. Every drawing rebuilds the whole run, which
    /// takes milliseconds for hundreds of passes and seconds for tens of thousands; drawn
    /// at each arrival, a long run left the window no time to answer the mouse.
    pub fn cosim_wait(&self) -> Duration {
        match self.cosim_draw_cost {
            Some((at, cost)) if cost > DRAWN_AT_ONCE => (cost * 4).saturating_sub(at.elapsed()),
            _ => Duration::ZERO,
        }
    }

    /// Draw the passes that arrived too soon after the last drawing. A run stopped at a
    /// breakpoint sends no more, so the window calls this when the wait is over.
    pub fn catch_up_cosim(&mut self) {
        if self.cosim_behind {
            self.draw_cosim();
        }
    }

    /// How many passes the co-simulation on screen has made.
    pub fn cosim_passes(&self) -> usize {
        self.cosim.as_ref().map_or(0, |c| c.passes.len())
    }

    /// **The co-simulation on screen, once it has ended with passes**: what a walk of it
    /// keeps (`hrw::cosim::recording_json`). `None` while it runs, and before it has made
    /// a pass.
    pub fn finished_cosim(&self) -> Option<FinishedCoSim<'_>> {
        let cosim = self.cosim.as_ref()?;
        let ended = cosim.ended.as_ref()?;
        let scenario = self.scenario.as_deref()?;
        (!cosim.passes.is_empty()).then_some(FinishedCoSim {
            scenario,
            scenario_name: &cosim.scenario_name,
            scenario_text: cosim.scenario_text.as_deref(),
            pacing: cosim.pacing,
            passes: &cosim.passes,
            ended,
        })
    }

    /// **Put a recorded co-simulation on screen**: the run a co-simulation walk kept
    /// (`hrw::walk_writer::RECORDING`), shown as the run it was, ended. Refused while a
    /// co-simulation is going, which it would replace.
    ///
    /// Refused too when the run was made from a scenario of another name than the one
    /// open: the stage tabs would then show another preparation than the run's.
    pub fn show_recorded_cosim(&mut self, run: hrw::cosim::Recording) -> Result<(), String> {
        if self.cosim_running() {
            return Err(
                "A co-simulation is running: stop it to see the run this walk is about".to_owned(),
            );
        }
        let open = self.scenario.as_deref().map(file_name).unwrap_or_default();
        if run.scenario != open {
            return Err(format!(
                "This walk's run was made from the scenario {}, and {open} is open",
                run.scenario
            ));
        }
        self.run = Run::Done(Arc::new(hrw::cosim::simulation_json(
            &run.passes,
            Some(&run.ended),
            run.pacing,
        )));
        self.ran = None;
        self.cosim = Some(CoSim {
            request: None,
            pacing: run.pacing,
            scenario_name: run.scenario,
            scenario_text: run.scenario_text,
            stop: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            passes: run.passes,
            ended: Some(run.ended),
        });
        self.cosim_updated = true;
        self.cosim_behind = false;
        Ok(())
    }

    /// The model the reader chose in this file, if the choice was made for it.
    fn model_chosen_for(&self, path: &Path) -> Option<String> {
        let (file, model) = self.chosen_model.as_ref()?;
        (file == path).then(|| model.clone())
    }

    /// The file's models to choose among, from the compile on screen: shown only when
    /// there is a choice to make, that is when the file declares more than one. Never for
    /// a scenario, which names its model: choosing another would open a plain model in
    /// its place.
    pub fn model_choice(&self) -> Option<&hrw::compiled::ModelCandidates> {
        if self.scenario.is_some() {
            return None;
        }
        self.compiled
            .as_ref()?
            .model_choice
            .as_ref()
            .filter(|choice| choice.candidates.len() > 1)
    }

    fn read_source(&mut self, path: &Path) {
        match std::fs::read_to_string(path) {
            Ok(text) => self.show_source(&path.to_string_lossy(), text),
            Err(problem) => {
                self.source = Some(Err(format!("{}: {problem}", path.display())));
            }
        }
    }

    /// Show a file's text at once, coloured by HRW's lexer: Rumoca's colours come from the
    /// compile's own tree of it, which arrives with the page ([`Self::accept_page`]). HRW
    /// never parses to colour (2026-12-24), so a breakpoint in Rumoca's parser stops only
    /// in the compile's parse.
    fn show_source(&mut self, name: &str, text: String) {
        self.source = Some(Ok(Arc::new(hrw::compile_report::source_panel_json(
            name, &text, None,
        ))));
        self.source_text = Some(text);
    }

    /// The source on screen, as text.
    pub fn source_text(&self) -> Option<&str> {
        self.source_text.as_deref()
    }

    /// The scenario's text as it was when it was opened.
    pub fn scenario_text(&self) -> Option<&str> {
        self.scenario_text.as_deref()
    }

    /// Whether *Start simulation* may start a run: compiled, lowered, and nothing going.
    pub fn can_simulate(&self) -> bool {
        // A scenario's run is a co-simulation (`can_cosimulate`); a batch run of its
        // model would be a run Rumoca never makes for it.
        self.scenario.is_none()
            && !self.compiling
            && self.run != Run::Going
            && self
                .compiled
                .as_ref()
                .is_some_and(|c| c.model.is_some() && c.stages.solve_lowering.value.is_some())
    }

    /// Run the compiled model with the settings on screen.
    pub fn simulate(&mut self) {
        if !self.can_simulate() {
            return;
        }
        let (Some(asked), Some(model)) = (
            self.asked.clone(),
            self.compiled.as_ref().and_then(|c| c.model.clone()),
        ) else {
            return;
        };
        self.run = Run::Going;
        self.ran = None;
        self.so_far = None;
        self.run_facts = None;
        self.run_settings = (self.t_end, self.tolerance);
        self.run_stop = Arc::default();
        self.run_request = self.send(ToWorker::Simulate {
            path: asked.id(),
            model,
            t_end: self.t_end,
            tolerance: self.tolerance,
            is_library: matches!(asked, Asked::Library(_)),
            stop: Arc::clone(&self.run_stop),
        });
    }

    /// What Solve lowering says about this run's variables and events, read once a run.
    /// Each root an event crossed is named by its source, as the report names it: Solve
    /// lowering's span, in the compile unit's files as the run compiled them
    /// (`SimData::unit_sources`). With the variables the root conditions read, for the
    /// plots' browser.
    fn facts_of(&mut self, data: &hrw::worker::SimData) -> Arc<hrw::simulation_view::RunFacts> {
        let lowering = self
            .compiled
            .as_ref()
            .and_then(|c| c.stages.solve_lowering.value.as_ref());
        self.run_facts
            .get_or_insert_with(|| {
                Arc::new(hrw::simulation_view::RunFacts::read(
                    lowering,
                    &data.unit_sources,
                ))
            })
            .clone()
    }

    /// The stop time of the run going or last made, which the slider may have left.
    pub fn run_stop_time(&self) -> f64 {
        self.run_settings.0
    }

    /// The run to show: the finished one, or the one going as far as it has got.
    pub fn run_shown(&self) -> Option<&Arc<Value>> {
        match &self.run {
            Run::Done(run) => Some(run),
            Run::Going => self.so_far.as_ref(),
            Run::None => None,
        }
    }

    /// Whether *Stop* may stop a batch run: one is going, and has not been told to.
    pub fn can_stop_simulation(&self) -> bool {
        self.run == Run::Going && !self.run_stop.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Ask the batch run going to stop. Its end arrives as an answer, as a
    /// co-simulation's does.
    pub fn stop_simulation(&mut self) {
        self.run_stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether the run on screen was made with the stop time and tolerance set now, and
    /// not stopped before that stop time. A
    /// walk is written about the run those settings describe, so with other settings the
    /// model is run again first.
    pub fn ran_with_current_settings(&self) -> bool {
        let whole = |run: &ReportSimulation| match &run.result {
            Ok(data) => data.end == hrw::worker::RunEnd::Whole,
            Err(_) => true,
        };
        self.ran.as_ref().is_some_and(whole) && self.run_settings == (self.t_end, self.tolerance)
    }

    /// Ask for a class's IR; `FromWorker::DefTree` answers.
    pub fn ask_for_class(&mut self, name: &str) {
        self.send(ToWorker::OpenDef(name.to_owned()));
    }

    /// The number of the last request sent.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    /// Take in an answer to the last request sent. Tests that supply the worker's
    /// answers themselves use it; the window takes numbered ones ([`Self::hear`]).
    pub fn hear_last(&mut self, message: FromWorker) -> Option<PageJob> {
        let request = self.sent;
        self.hear(Answer { request, message })
    }

    /// Is this answer about the model on screen? One for a model since replaced is not.
    fn is_current(&self, path: &Path) -> bool {
        self.asked.as_ref().is_some_and(|a| a.id() == path)
    }

    /// Take in one answer. Returns the page to build when a compile has finished.
    ///
    /// **An answer is matched to its request by number, and to its model by path.**
    /// The path alone once let a compile be taken for the one after it: a model opened
    /// again while it is still compiling has the same path.
    pub fn hear(&mut self, answer: Answer) -> Option<PageJob> {
        let Answer { request, message } = answer;
        let this_compile = request == self.compile_request;
        match message {
            FromWorker::Libraries(result) => {
                self.loading_libraries = false;
                self.libraries = match result {
                    Ok(n) => format!("{n} library documents loaded"),
                    Err(problem) => format!("The libraries did not load: {problem}"),
                };
            }
            FromWorker::Log(entry) => {
                // Copied into the crash file's buffer as it arrives, so a crash report
                // carries the compile's log.
                hrw::diagnostics::record_log(entry.level.label(), &entry.message);
                // A line about a model, written for a request sent before this model
                // was opened (even the same model, opened again), belongs to none of
                // what is on screen: the log was cleared then. A line about no model,
                // such as the libraries', is kept.
                let about_this_model = match &entry.model {
                    Some(model) => request >= self.compile_request && self.is_current(model),
                    None => true,
                };
                if about_this_model {
                    self.log.push(entry);
                }
            }
            FromWorker::CompileProgress { path, stages }
                if this_compile && self.is_current(&path) =>
            {
                self.stages = stage_states(&stages);
            }
            // The run going, as far as it has got. It stays `Run::Going`: what waits for
            // the run waits for all of it.
            FromWorker::SimulatedSoFar { path, data, .. }
                if request == self.run_request
                    && self.is_current(&path)
                    && self.run == Run::Going =>
            {
                let facts = self.facts_of(&data);
                let so_far = ReportSimulation {
                    result: Ok(*data),
                    settings: Some(self.run_settings),
                };
                self.so_far = Some(Arc::new(hrw::simulation_view::to_json_with_facts(
                    Some(&so_far),
                    None,
                    &facts,
                )));
                self.so_far_updated = true;
            }
            // Stopped before Rumoca began integrating: there is nothing to show.
            FromWorker::Simulated { path, result }
                if request == self.run_request
                    && self.is_current(&path)
                    && self.run == Run::Going
                    && matches!(&result, Err(why) if why == hrw::worker::RUN_STOPPED) =>
            {
                self.so_far = None;
                self.run = Run::Done(Arc::new(serde_json::json!({
                    "simulated": false,
                    "not_run": "The simulation was stopped before it began.",
                })));
            }
            // Only the run this session is waiting for. The path alone is not enough: a
            // model compiled again (Ctrl+R) keeps its path, and the run started before
            // that belongs to the compile before.
            FromWorker::Simulated { path, result }
                if request == self.run_request
                    && self.is_current(&path)
                    && self.run == Run::Going =>
            {
                let run = ReportSimulation {
                    result,
                    settings: Some(self.run_settings),
                };
                let facts = match &run.result {
                    Ok(data) => self.facts_of(data),
                    Err(_) => Arc::default(),
                };
                self.so_far = None;
                self.run = Run::Done(Arc::new(hrw::simulation_view::to_json_with_facts(
                    Some(&run),
                    None,
                    &facts,
                )));
                self.ran = Some(run);
            }
            answer @ FromWorker::Compiled { .. } => {
                let Ok(compiled) = Compiled::from_message(answer) else {
                    return None;
                };
                if !this_compile || !self.is_current(&compiled.path) {
                    return None;
                }
                self.compiling = false;
                self.stages = stage_states(&compiled.stages);
                // A library model's source is the file that declares it, which the
                // worker read; a file's was read when it was opened.
                match &compiled.library_text {
                    Some(Ok(text)) => {
                        let file = compiled.library_file.clone();
                        self.show_source(&file.unwrap_or_default(), text.clone());
                    }
                    Some(Err(problem)) => self.source = Some(Err(problem.clone())),
                    None => {}
                }
                let compiled = Arc::new(compiled);
                self.compiled = Some(compiled.clone());
                return Some(PageJob {
                    compiled,
                    source: self.source_text.clone(),
                });
            }
            // A co-simulation's passes and its end, matched by the request that started
            // it: one from before the model was opened again is not this one.
            FromWorker::CoSimPasses { passes, .. } => {
                if let Some(cosim) = self.cosim.as_mut().filter(|c| c.request == Some(request)) {
                    cosim.passes.extend(passes);
                    self.cosim_news = true;
                    if self.cosim_wait().is_zero() {
                        self.draw_cosim();
                    } else {
                        self.cosim_behind = true;
                    }
                }
            }
            FromWorker::CoSimEnded { result, .. } => {
                if let Some(cosim) = self.cosim.as_mut().filter(|c| c.request == Some(request)) {
                    cosim.ended = Some(result);
                    self.cosim_news = true;
                    self.draw_cosim();
                }
            }
            // About a model no longer on screen, or a run no longer waited for. A class's
            // IR (`DefTree`) is taken by the window before it reaches here.
            FromWorker::CompileProgress { .. }
            | FromWorker::Simulated { .. }
            | FromWorker::SimulatedSoFar { .. }
            | FromWorker::DefTree { .. } => {}
        }
        None
    }

    /// Take in a finished page, unless another model was opened meanwhile. `false`: the
    /// page was for a compile no longer on screen, and was dropped.
    pub fn accept_page(&mut self, of: &Arc<Compiled>, page: Value) -> bool {
        let current = self.compiled.as_ref().is_some_and(|c| Arc::ptr_eq(c, of));
        if current {
            // The page colours the same text from the compile's tree: its colours replace
            // the lexer's, line for line. The panel keeps its own file name (a library
            // model's page names the model, not its declaring file).
            if let (Some(Ok(shown)), Some(colours)) =
                (&self.source, page["source_panel"].get("colours"))
                && shown["lines"] == page["source_panel"]["lines"]
            {
                let mut panel = Value::clone(shown);
                panel["colours"] = colours.clone();
                self.source = Some(Ok(Arc::new(panel)));
            }
            self.page = Some(Arc::new(page));
        }
        current
    }

    pub fn stage(&self, kind: StageKind) -> Option<&StageState> {
        self.stages.iter().find(|s| s.kind == kind)
    }

    /// The stage that stopped the pipeline, if one did. At most one can.
    pub fn stopped_at(&self) -> Option<StageKind> {
        let failed = |s: &&StageState| s.outcome == Outcome::Failed;
        self.stages.iter().find(failed).map(|s| s.kind)
    }

    /// The last stage that produced something and did not fail: where a finished compile
    /// opens.
    pub fn furthest_stage(&self) -> StageKind {
        self.stages
            .iter()
            .rev()
            .find(|s| s.has_value && s.outcome != Outcome::Failed)
            .map_or(StageKind::Parse, |s| s.kind)
    }
}

fn stage_states(stages: &StageBundle) -> Vec<StageState> {
    StageKind::COMPILATION
        .iter()
        .map(|kind| {
            let stage = stages.get(*kind);
            StageState {
                kind: *kind,
                outcome: stage.outcome,
                has_value: stage.value.is_some(),
                note: stage.note.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(kind: StageKind, outcome: Outcome, has_value: bool) -> StageState {
        StageState {
            kind,
            outcome,
            has_value,
            note: None,
        }
    }

    /// A finished compile opens on the furthest stage with something to show: a flagged
    /// one counts, the one that stopped the pipeline does not.
    #[test]
    fn a_compile_lands_on_the_furthest_good_stage() {
        let mut session = Session::without_worker();
        assert_eq!(session.furthest_stage(), StageKind::Parse, "nothing yet");
        session.stages = vec![
            stage(StageKind::Parse, Outcome::Ok, true),
            stage(StageKind::Resolve, Outcome::Flagged, true),
            stage(StageKind::Instantiate, Outcome::Failed, true),
            stage(StageKind::Typecheck, Outcome::Ok, false),
        ];
        assert_eq!(session.furthest_stage(), StageKind::Resolve);
    }

    #[test]
    fn library_loading_is_reported() {
        let mut session = Session::without_worker();
        session.hear_last(FromWorker::Libraries(Ok(12)));
        assert!(session.libraries.contains("12"), "{}", session.libraries);
        session.hear_last(FromWorker::Libraries(Err("no such folder".to_owned())));
        assert!(session.libraries.contains("no such folder"));
    }

    /// Progress fills in the stages of the model on screen, does not claim the compile
    /// has finished, and is ignored for any other model.
    #[test]
    fn progress_is_only_for_the_model_on_screen() {
        let mut session = Session::without_worker();
        session.open(Asked::File("/one.mo".into()));
        let progress = |path: &str| FromWorker::CompileProgress {
            path: path.into(),
            stages: StageBundle::default(),
        };
        session.hear_last(progress("/other.mo"));
        assert!(session.stages.is_empty());
        session.hear_last(progress("/one.mo"));
        assert_eq!(session.stages.len(), StageKind::COMPILATION.len());
        assert!(session.compiling);
        assert!(!session.can_simulate());
    }

    /// A log line from a compile of the model opened before this one is dropped: the
    /// log was cleared when this one was opened, and the line is not about it. A line
    /// about this model, and one about no model, are kept.
    #[test]
    fn the_log_is_only_for_the_model_on_screen() {
        let mut session = Session::without_worker();
        session.open(Asked::File("/one.mo".into()));
        let line = |model: Option<&str>, message: &str| {
            FromWorker::Log(hrw::worker::LogEntry {
                elapsed_secs: 0.0,
                level: hrw::worker::LogLevel::Info,
                message: message.to_owned(),
                depth: 0,
                model: model.map(PathBuf::from),
            })
        };
        session.hear_last(line(Some("/old.mo"), "from the model before"));
        session.hear_last(line(Some("/one.mo"), "about this model"));
        session.hear_last(line(None, "about no model"));
        let kept: Vec<&str> = session.log.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(kept, ["about this model", "about no model"]);
    }

    /// **A model opened again while it is still compiling takes only the second
    /// compile's answers.** Both have the same path, so only the request number tells
    /// the first compile's log lines and progress from the second's.
    #[test]
    fn a_model_opened_again_takes_only_its_second_compiles_answers() {
        let mut session = Session::without_worker();
        session.open(Asked::File("/one.mo".into()));
        let first = session.sent();
        session.open(Asked::File("/one.mo".into()));
        let second = session.sent();
        assert!(second > first);
        let line = |request: u64, message: &str| Answer {
            request,
            message: FromWorker::Log(hrw::worker::LogEntry {
                elapsed_secs: 0.0,
                level: hrw::worker::LogLevel::Info,
                message: message.to_owned(),
                depth: 0,
                model: Some("/one.mo".into()),
            }),
        };
        let progress = |request: u64| Answer {
            request,
            message: FromWorker::CompileProgress {
                path: "/one.mo".into(),
                stages: StageBundle::default(),
            },
        };
        session.hear(line(first, "from the first compile"));
        session.hear(progress(first));
        assert!(
            session.log.is_empty(),
            "the first compile's line is dropped"
        );
        assert!(
            session.stages.is_empty(),
            "the first compile's progress is dropped"
        );
        session.hear(line(second, "from the second compile"));
        session.hear(progress(second));
        let kept: Vec<&str> = session.log.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(kept, ["from the second compile"]);
        assert_eq!(session.stages.len(), StageKind::COMPILATION.len());
    }

    /// A file that cannot be read says so where its source would be.
    #[test]
    fn an_unreadable_file_says_why() {
        let mut session = Session::without_worker();
        session.open(Asked::File("/no/such/model.mo".into()));
        let Some(Err(problem)) = &session.source else {
            panic!("no source, and a reason");
        };
        assert!(problem.contains("/no/such/model.mo"));
    }

    /// A run's answer that arrives when no run is waited for is dropped: after Ctrl+R the
    /// model has the same path, and the run belongs to the compile before.
    #[test]
    fn a_run_nobody_waits_for_is_dropped() {
        let mut session = Session::without_worker();
        session.open(Asked::File("/one.mo".into()));
        session.hear_last(FromWorker::Simulated {
            path: "/one.mo".into(),
            result: Err("the run of the compile before".to_owned()),
        });
        assert_eq!(session.run, Run::None);
        assert!(session.ran.is_none());
    }

    /// `..` and `.` are folded away, so two spellings of one file are one path.
    #[test]
    fn a_path_is_tidied() {
        // Built from a real folder, so the test reads the same on Linux and on Windows.
        let base = tidy_path(&std::env::temp_dir());
        let roundabout = base.join("b").join("..").join("c").join(".").join("d.mo");
        assert_eq!(tidy_path(&roundabout), base.join("c").join("d.mo"));
        assert!(tidy_path(Path::new("x.mo")).is_absolute());
    }
}
