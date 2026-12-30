//! **Writing walks**, from the buttons beside what each walk is about (`walk.rs`, `walk_bar`):
//! *Write a model walk* on the Source tab, *Write a walk for the run* on the Simulation tab, and
//! *Write a walk of Parse* on its Summary. Claude writes a walk through the model, or through the model and run on screen, in
//! the background, and the window opens it when it is ready (Doug, 2026-12-18; model walks
//! 2026-12-23). The writing is `hrw::walk_writer`'s; this file only starts it, remembers
//! what is being written, and opens the result.
//!
//! **One deliberate click per walk, never automatic.** A walk is keyed to the model's text
//! (and a run's walk to the run's settings too), and while a model is being edited every
//! run would start a write the next edit makes stale. So a walk is written only when asked
//! for. Once one is written, its *Write it again* button writes it again, and the new walk replaces
//! it only after it has passed (`Job::staged`); asked for otherwise (after a run), the one
//! already written opens.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use hrw::walk_writer::{self, Job, WalkKind};

/// Added to the status line when a walk is written again.
const REPLACES: &str = " It replaces the walk written before once it has passed; until then \
     that one stays.";

/// What the status line says when a written walk opens: how far it was checked, and what
/// was not proven.
pub const WRITTEN_NOTE: &str = "Walk written by Claude and reread by a second pass. Its \
     numbers, source lines and links are checked against this run; its sentences are not proven.";

/// What the status line says when the walk in `file` opens: [`WRITTEN_NOTE`], and what
/// writing it used, when that was recorded (`walk_writer::usage_summary`).
fn written_note(file: &std::path::Path) -> String {
    match file.parent().and_then(walk_writer::usage_summary) {
        Some(used) => format!("{WRITTEN_NOTE} {used}"),
        None => WRITTEN_NOTE.to_owned(),
    }
}

/// A co-simulation walk's job, and what it was worked out from.
pub(super) struct CosimJob {
    run: Arc<Value>,
    compiled: Arc<hrw::compiled::Compiled>,
    source: Option<String>,
    folder: PathBuf,
    job: Job,
}

impl HrwWindow {
    /// The walk job for the model and run on screen: `None` without a finished compile and
    /// a successful run.
    fn walk_job_on_screen(&self) -> Option<Job> {
        let compiled = self
            .session
            .compiled
            .as_ref()
            .filter(|_| !self.session.compiling)?;
        let ran = self.session.ran.as_ref().filter(|r| {
            // A walk is about a whole run: its job is named by the run's stop time.
            r.result
                .as_ref()
                .is_ok_and(|run| run.end == hrw::worker::RunEnd::Whole)
        })?;
        Some(compiled.walk_job(&self.bridge_folder(), self.session.source_text(), ran))
    }

    /// The walk file a walk about the run on screen has, written or not.
    pub(super) fn walk_job_file_on_screen(&self) -> Option<PathBuf> {
        self.walk_job_on_screen().map(|job| job.walk_file())
    }

    /// Whether a walk for the model and run on screen is being written now; the walk
    /// chooser says so.
    pub fn writing_walk(&self) -> bool {
        self.walk_job_on_screen()
            .is_some_and(|job| self.walks_writing.contains(&job.key))
    }

    /// **Write a walk for the model and run on screen**, or open the one written before.
    /// With no run yet, the run is made first and the walk asked for when it ends.
    pub fn write_walk(&mut self, cx: &mut Context<Self>) {
        self.write_run_walk(false, cx);
    }

    /// **Write the run's walk again** (Doug, 2026-12-23): a new walk replaces the one
    /// written for this run, once it has passed; until then the old one stays.
    pub fn write_walk_again(&mut self, cx: &mut Context<Self>) {
        self.write_run_walk(true, cx);
    }

    /// Whether a walk is written for the run on screen, made with the settings shown: the
    /// chooser then offers to write it again.
    pub(super) fn run_walk_written(&self) -> bool {
        self.session.ran_with_current_settings()
            && self.walk_job_on_screen().is_some_and(|job| job.done())
    }

    /// Whether a model walk is written for the model's text as it is.
    pub(super) fn model_walk_written(&self) -> bool {
        self.compile_walk_written(WalkKind::Model)
    }

    fn write_run_walk(&mut self, again: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(compiled) = self
            .session
            .compiled
            .clone()
            .filter(|c| !self.session.compiling && c.model.is_some())
        else {
            self.notice = Some(
                "Nothing to walk through: load a model and let it finish compiling".to_owned(),
            );
            return;
        };
        let name = compiled.name();
        // The walk is about the run the stop time and tolerance set now describe: with
        // none yet, or one made with other settings, the model runs first.
        if self.session.run == Run::Going
            || !self.session.ran_with_current_settings() && self.session.can_simulate()
        {
            if self.session.run != Run::Going {
                self.simulate(cx);
            }
            self.write_walk_after_run = true;
            self.notice = Some(format!(
                "Simulating {name} to t = {} s; a walk will be written about the run when it ends",
                self.session.t_end
            ));
            return;
        }
        let Some(ran) = self.session.ran.clone().filter(|r| r.result.is_ok()) else {
            self.notice = Some(format!(
                "No walk: {name} has no successful run to walk through"
            ));
            return;
        };
        let Some(job) = self.walk_job_on_screen() else {
            return;
        };
        if job.done() && !again {
            self.open_walk(job.walk_file(), cx);
            self.notice = Some(format!(
                "The walk written earlier for this run. {}",
                written_note(&job.walk_file())
            ));
            return;
        }
        if self.walks_writing.contains(&job.key) {
            self.notice = Some(format!(
                "A walk for {name}\u{2019}s run is being written; it opens here when ready"
            ));
            return;
        }
        let found = match self.walk_writer.clone() {
            Some((writer, _)) => Ok(writer),
            None => walk_writer::find_writer(),
        };
        let writer = match found {
            Ok(writer) => writer,
            Err(problem) => {
                self.notice = Some(problem);
                return;
            }
        };
        // The pass's Claude checks its walk with this program's `--check-walk`.
        let checker = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(problem) => {
                self.notice = Some(format!(
                    "No walk: this program cannot find itself: {problem}"
                ));
                return;
            }
        };
        hrw::diagnostics::record_action("write-walk", name.clone());
        // The text the page shows (none for a library model): the walk is written and
        // checked against it, and its job saves it as `source.mo`.
        let source = compiled
            .page_source(self.session.source_text())
            .map(str::to_owned);
        let t_end = ran.result.as_ref().map_or(0.0, |run| run.t_end);
        self.notice = Some(format!(
            "Claude is writing a walk about {name}\u{2019}s run to t = {t_end} s, in the \
             background. It takes a few minutes and opens here when ready.{}",
            if again { REPLACES } else { "" }
        ));
        let saved = source.clone();
        let data = move || compiled.walk_job_data(source.as_deref(), &ran);
        self.start_writing(
            job, again, name, data, saved, t_end, None, writer, checker, cx,
        );
    }

    /// **The co-simulation walk's job for the finished co-simulation on screen**: `None`
    /// without a finished compile, or while the co-simulation runs or before it has made a
    /// pass. Worked out once per run, since the job is named by a fingerprint of all of it
    /// and every drawing of the tab asks.
    pub(super) fn cosim_walk_job_on_screen(&self) -> Option<Job> {
        let compiled = self
            .session
            .compiled
            .as_ref()
            .filter(|_| !self.session.compiling)?;
        let finished = self.session.finished_cosim()?;
        let Run::Done(run) = &self.session.run else {
            return None;
        };
        let folder = self.bridge_folder();
        let kept = self.cosim_job.borrow().as_ref().and_then(|kept| {
            let same = Arc::ptr_eq(&kept.run, run)
                && Arc::ptr_eq(&kept.compiled, compiled)
                && kept.folder == folder
                && kept.source.as_deref() == self.session.source_text();
            same.then(|| kept.job.clone())
        });
        if kept.is_some() {
            return kept;
        }
        let job = compiled.cosim_walk_job(
            &folder,
            self.session.source_text(),
            &finished.recording(),
            finished.scenario,
        );
        *self.cosim_job.borrow_mut() = Some(CosimJob {
            run: run.clone(),
            compiled: compiled.clone(),
            source: self.session.source_text().map(str::to_owned),
            folder,
            job: job.clone(),
        });
        Some(job)
    }

    /// Whether a walk of the co-simulation on screen is being written now.
    pub fn writing_cosim_walk(&self) -> bool {
        self.cosim_walk_job_on_screen()
            .is_some_and(|job| self.walks_writing.contains(&job.key))
    }

    /// Whether a walk is written for the co-simulation on screen.
    pub(super) fn cosim_walk_written(&self) -> bool {
        self.cosim_walk_job_on_screen()
            .is_some_and(|job| job.done())
    }

    /// **Write a walk of the co-simulation on screen** (2026-12-27), once it has ended, or
    /// open the one written for it before. The walk keeps the run (`Job::keep_recording`),
    /// since a co-simulation cannot be run again to the same result.
    pub fn write_cosim_walk(&mut self, again: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(compiled) = self
            .session
            .compiled
            .clone()
            .filter(|c| !self.session.compiling && c.model.is_some())
        else {
            self.notice = Some(
                "Nothing to walk through: open a scenario and let it finish compiling".to_owned(),
            );
            return;
        };
        let name = compiled.name();
        let Some(job) = self.cosim_walk_job_on_screen() else {
            self.notice = Some(if self.session.cosim_running() {
                "Stop the co-simulation first: a walk is about a run that has ended".to_owned()
            } else {
                format!("No walk: {name} has no co-simulation with passes to walk through")
            });
            return;
        };
        if job.done() && !again {
            self.open_walk(job.walk_file(), cx);
            self.notice = Some(format!(
                "The walk written earlier for this co-simulation. {}",
                written_note(&job.walk_file())
            ));
            return;
        }
        if self.walks_writing.contains(&job.key) {
            self.notice = Some(format!(
                "A walk for {name}\u{2019}s co-simulation is being written; it opens here when \
                 ready"
            ));
            return;
        }
        let found = match self.walk_writer.clone() {
            Some((writer, _)) => Ok(writer),
            None => walk_writer::find_writer(),
        };
        let (writer, checker) = match (found, std::env::current_exe()) {
            (Ok(writer), Ok(exe)) => (writer, exe),
            (Err(problem), _) => {
                self.notice = Some(problem);
                return;
            }
            (_, Err(problem)) => {
                self.notice = Some(format!(
                    "No walk: this program cannot find itself: {problem}"
                ));
                return;
            }
        };
        let Some(finished) = self.session.finished_cosim() else {
            return;
        };
        let recording = finished.recording();
        let run = finished.kept();
        let t_end = run.passes.last().map_or(0.0, |pass| pass.time);
        hrw::diagnostics::record_action("write-cosim-walk", name.clone());
        self.notice = Some(format!(
            "Claude is writing a walk about {name}\u{2019}s co-simulation, {} passes to t = \
             {t_end:.3} s, in the background. It takes a few minutes and opens here when \
             ready.{}",
            run.passes.len(),
            if again { REPLACES } else { "" }
        ));
        let source = compiled
            .page_source(self.session.source_text())
            .map(str::to_owned);
        let saved = source.clone();
        let data = move || compiled.cosim_page_data(source.as_deref(), &run.as_run());
        self.start_writing(
            job,
            again,
            name,
            data,
            saved,
            t_end,
            Some(recording),
            writer,
            checker,
            cx,
        );
    }

    /// **Write a model walk of the model on screen** (2026-12-23), or open the one written
    /// for its text before. It needs a compile and no run: a model walk is about what the
    /// model says, and is checked against the compile (`param` marks, source quotes).
    pub fn write_model_walk(&mut self, cx: &mut Context<Self>) {
        self.write_compile_walk(WalkKind::Model, false, cx);
    }

    /// **Write the model walk again**: a new one replaces the one written for this text,
    /// once it has passed.
    pub fn write_model_walk_again(&mut self, cx: &mut Context<Self>) {
        self.write_compile_walk(WalkKind::Model, true, cx);
    }

    /// **Write a walk of how `stage` works, on the model on screen** (Doug, 2026-12-24),
    /// or open the one written for its text before; asked for from the stage's Summary.
    /// Like a model walk it needs a compile and no run.
    pub fn write_stage_walk(&mut self, stage: StageKind, again: bool, cx: &mut Context<Self>) {
        self.write_compile_walk(WalkKind::Stage(stage), again, cx);
    }

    /// How the status line names a walk about the compile.
    fn compile_walk_words(kind: WalkKind, name: &str) -> String {
        match kind {
            WalkKind::Stage(stage) => format!("a walk of {} on {name}", stage.name()),
            _ => format!("a model walk of {name}"),
        }
    }

    /// Write a walk about the compile alone, a model walk or a stage walk: the two differ
    /// only in their job (`Compiled::model_walk_job`, `Compiled::stage_walk_job`).
    fn write_compile_walk(&mut self, kind: WalkKind, again: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(compiled) = self
            .session
            .compiled
            .clone()
            .filter(|c| !self.session.compiling && c.model.is_some())
        else {
            self.notice = Some(
                "Nothing to walk through: load a model and let it finish compiling".to_owned(),
            );
            return;
        };
        let name = compiled.name();
        let words = Self::compile_walk_words(kind, &name);
        let Some(job) = self.compile_walk_job_on_screen(kind) else {
            return;
        };
        if job.done() && !again {
            self.open_walk(job.walk_file(), cx);
            self.notice = Some(format!(
                "The walk written earlier for this text. {}",
                written_note(&job.walk_file())
            ));
            return;
        }
        if self.walks_writing.contains(&job.key) {
            self.notice = Some(format!(
                "Claude is writing {words}; it opens here when ready"
            ));
            return;
        }
        let found = match self.walk_writer.clone() {
            Some((writer, _)) => Ok(writer),
            None => walk_writer::find_writer(),
        };
        let (writer, checker) = match (found, std::env::current_exe()) {
            (Ok(writer), Ok(exe)) => (writer, exe),
            (Err(problem), _) => {
                self.notice = Some(problem);
                return;
            }
            (_, Err(problem)) => {
                self.notice = Some(format!(
                    "No walk: this program cannot find itself: {problem}"
                ));
                return;
            }
        };
        let action = match kind {
            WalkKind::Stage(_) => "write-stage-walk",
            _ => "write-model-walk",
        };
        hrw::diagnostics::record_action(action, name.clone());
        self.notice = Some(format!(
            "Claude is writing {words}, in the background. It takes a few minutes and opens \
             here when ready.{}",
            if again { REPLACES } else { "" }
        ));
        // As for a run's walk: the text the page shows, none for a library model.
        let source = compiled
            .page_source(self.session.source_text())
            .map(str::to_owned);
        let saved = source.clone();
        let data = move || compiled.model_walk_data(source.as_deref());
        self.start_writing(
            job, again, name, data, saved, 0.0, None, writer, checker, cx,
        );
    }

    /// The job of a walk about the compile on screen, of `kind`: `None` without a finished
    /// compile, or for a run's walk.
    fn compile_walk_job_on_screen(&self, kind: WalkKind) -> Option<Job> {
        let compiled = self
            .session
            .compiled
            .as_ref()
            .filter(|_| !self.session.compiling)?;
        let bridge = self.bridge_folder();
        let text = self.session.source_text();
        match kind {
            WalkKind::Model => Some(compiled.model_walk_job(&bridge, text)),
            WalkKind::Stage(stage) => Some(compiled.stage_walk_job(&bridge, text, stage)),
            WalkKind::Simulation | WalkKind::CoSimulation => None,
        }
    }

    /// Whether a model walk of the model on screen is being written now.
    pub fn writing_model_walk(&self) -> bool {
        self.writing_compile_walk(WalkKind::Model)
    }

    /// Whether a walk about the compile on screen, of `kind`, is being written now.
    pub fn writing_compile_walk(&self, kind: WalkKind) -> bool {
        self.compile_walk_job_on_screen(kind)
            .is_some_and(|job| self.walks_writing.contains(&job.key))
    }

    /// Whether a walk about the compile on screen, of `kind`, is written for its text.
    pub fn compile_walk_written(&self, kind: WalkKind) -> bool {
        self.compile_walk_job_on_screen(kind)
            .is_some_and(|job| job.done())
    }

    /// **Start writing a prepared job's walk** on a thread of its own (the writing blocks for
    /// minutes, so not one of GPUI's background threads), and open it when it is done.
    /// `data` makes the report data the walk is written from, on that thread. Written
    /// `again`, it is written beside the old walk and replaces it only when it has passed
    /// (`Job::staged`), so a rewrite that fails leaves the old walk as it was.
    #[allow(clippy::too_many_arguments)]
    fn start_writing(
        &mut self,
        job: Job,
        again: bool,
        name: String,
        data: impl FnOnce() -> Value + Send + 'static,
        source: Option<String>,
        t_end: f64,
        recording: Option<Value>,
        writer: walk_writer::Writer,
        checker: PathBuf,
        cx: &mut Context<Self>,
    ) {
        // Writing clears the job folder, and a draft is work kept nowhere else.
        if job.dir.join(walk_writer::DRAFT).is_file() {
            self.notice = Some(
                "Not written: this walk has a draft that is not published. Ask Claude in the \
                 chat to publish it or drop it first"
                    .to_owned(),
            );
            return;
        }
        self.walks_writing.push(job.key.clone());
        let result: Arc<Mutex<Option<Result<PathBuf, String>>>> = Arc::new(Mutex::new(None));
        let slot = result.clone();
        let thread_job = job.clone();
        std::thread::spawn(move || {
            let data = data();
            let into = if again {
                thread_job.staged()
            } else {
                thread_job.clone()
            };
            // Step by step, stopping at the first that fails: prepare the folder, carry
            // the old walk and its questions to a rewrite (which revises it), write and
            // publish, and put a rewrite in place (which uses up the questions it answered).
            let mut written = into.prepare(&data, source.as_deref(), t_end);
            // A co-simulation walk keeps the run it is about.
            if let (Some(recording), Ok(())) = (&recording, &written) {
                written = into.keep_recording(recording);
            }
            if again && written.is_ok() {
                written = thread_job.carry_forward(&into);
            }
            let mut written = written.and_then(|()| walk_writer::write(&into, &writer, &checker));
            if again && written.is_ok() {
                written = thread_job.replace_with(&into);
            }
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(written);
            }
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let done = result.lock().ok().and_then(|mut slot| slot.take());
                if let Some(written) = done {
                    let _ = this.update(cx, |this, cx| this.walk_written(job, name, written, cx));
                    return;
                }
            }
        })
        .detach();
    }

    /// A walk's writing ended. It opens if its model and run are still on screen; if not,
    /// it is kept, and asking again with them on screen opens it.
    pub fn walk_written(
        &mut self,
        job: Job,
        name: String,
        written: Result<PathBuf, String>,
        cx: &mut Context<Self>,
    ) {
        self.walks_writing.retain(|key| *key != job.key);
        // The chooser lists it from now on; an open list is read again.
        if self.walk_choices.is_some() {
            self.walk_choices = None;
            self.toggle_walk_choices(cx);
        }
        match written {
            Ok(file) => {
                let on_screen = self.walk_job_on_screen().is_some_and(|j| j.key == job.key)
                    || self
                        .cosim_walk_job_on_screen()
                        .is_some_and(|j| j.key == job.key)
                    || self
                        .compile_walk_job_on_screen(job.kind)
                        .is_some_and(|j| j.key == job.key);
                if on_screen {
                    let note = written_note(&file);
                    self.open_walk(file, cx);
                    self.notice = Some(note);
                } else {
                    self.notice = Some(format!(
                        "The walk for {name} is ready: open {name}, and choose it in the \
                         walk chooser at the top of the walk\u{2019}s column."
                    ));
                }
            }
            Err(problem) => {
                self.notice = Some(format!("The walk for {name} was not written: {problem}"));
            }
        }
        cx.notify();
    }

    /// Write walks with `writer` rather than Claude, their jobs under `folder` rather than
    /// the bridge folder: for tests, which must not touch the walks written for Doug.
    pub fn use_walk_writer(&mut self, writer: walk_writer::Writer, folder: PathBuf) {
        self.walk_writer = Some((writer, folder));
    }

    /// Every walk an export would carry, as `label: title`, and which it opens at: for tests.
    pub fn exported_walks(&self) -> (Vec<String>, usize) {
        let (walks, (at, _)) = self.walks_for_export();
        let named = walks
            .iter()
            .map(|(walk, label)| format!("{label}: {}", walk.title));
        (named.collect(), at)
    }

    /// The walk an export would carry, and the stop it opens at: for tests.
    pub fn exported_walk(&self) -> Option<(String, Option<usize>)> {
        self.walk_for_export().map(|(walk, at)| (walk.title, at))
    }

    /// What the walk an export would carry warns of, for tests.
    pub fn exported_walk_warning(&self) -> Option<String> {
        self.walk_for_export().and_then(|(walk, _)| walk.warning)
    }

    /// A run has ended; a walk may have been waiting for it.
    pub(super) fn walk_run_ended(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.write_walk_after_run) {
            self.write_walk(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **An opened walk says what writing it used, when that was recorded** (2026-12-25),
    /// and says nothing about cost when it was not.
    #[test]
    fn an_opened_walk_says_what_writing_it_used() {
        let dir = std::env::temp_dir().join(format!("hrw-gpui-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let walk = dir.join("walk.json");
        assert_eq!(
            written_note(&walk),
            WRITTEN_NOTE,
            "nothing recorded, nothing said"
        );
        let usage = serde_json::json!({ "write": {
            "input_tokens": 10, "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 1_000, "output_tokens": 50,
            "total_cost_usd": 0.25, "duration_ms": 60_000,
        }});
        std::fs::write(dir.join(walk_writer::USAGE_FILE), usage.to_string()).unwrap();
        let note = written_note(&walk);
        assert!(note.starts_with(WRITTEN_NOTE), "{note}");
        assert!(
            note.contains("1,010 tokens in") && note.contains("$0.25"),
            "{note}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
