//! **Walks Claude writes for the window, on request** (Doug, 2026-12-18).
//!
//! The GPUI window asks for a walk through the model (*Write a model walk*),
//! or through the model and run on screen (*Write a walk for the run*); a stage's Summary asks
//! for a walk of how that stage works (*Write a walk of Parse*, `WalkKind::Stage`, 2026-12-24). Nobody types a
//! question and nobody chooses a file: the window
//! saves what the walk is to be about in a **job folder**, starts a separate Claude in the
//! background, and opens the walk when it is ready. Walk files are this module's business,
//! not Doug's.
//!
//! **A walk lives in two places** (Doug, 2026-12-23). The finished walk is HRW's data and
//! is committed; what it was written from can be made again, or is waiting to be used up:
//!
//! - **the walk's folder**, `hrw/walks/<project>/<Model>/<Model>-<key>/`
//!   ([`crate::bridge::WALKS_DIR`]; a model walk's, `<Model>-model-<key>/`; `<project>` is the
//!   model's project's short name, or `plain`), committed: `walk.json`; `source.mo`, the
//!   model's text it was written for; `job.json`, what it is about (model, kind, key, stop
//!   time); `done.json`, that it passed the review and the check; and `usage.json`, the
//!   tokens and Claude Code's cost estimate of each pass ([`USAGE_FILE`]);
//! - **the job folder**, `.hrw-bridge/walks/written/<Model>-<key>/`, gitignored: the same
//!   files while the walk is written, and `report.json` (the report's data, run included:
//!   the one source the walk is written from and checked against), `walk.draft.json` (the
//!   writer's own before the review), `write.log` and `review.log`.
//!
//! A walk written again is written beside its job folder, in `<folder>.next`, **revising the
//! walk it replaces** (`walk.previous.json`); once it has passed it is published over the old
//! one ([`Job::staged`], [`Job::carry_forward`], [`Job::replace_with`]).
//!
//! **A walk improved from the conversation** (Doug, 2026-12-24): Doug asks questions in the
//! chat, and when he chooses, asks for the questions and their answers to improve the walk.
//! Nothing is recorded meanwhile. The answering session edits the job folder's walk under the
//! guide's rules, then [`review_and_publish`] runs the review pass and the check, and publishes
//! it (`tools/revise_walk`). The guide's section *Improving a walk from the conversation*.
//!
//! **A run's walk is keyed by the model's name, its text, and the run's stop time and
//! tolerance; a model walk by the name and text alone**, so a walk is written once per
//! version of what it describes. Editing the model changes the key; the old walk stays
//! with the old text, where it is still true.
//!
//! **Two passes, each a headless `claude -p`** following `docs/walk-writing.md`: one
//! writes the walk, a second rereads every sentence against `report.json` and removes or
//! hedges what the data does not show. After each, the walk is checked here
//! ([`check_dir`]): every place resolves and every number is read from the run
//! (`compile_report::check_walk`). **The check proves the numbers, lines and links, not the
//! sentences**; the review is what the sentences get, and the window says so.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::compile_report::{ProseForm, check_walk, read_walk};

/// The folder under `.hrw-bridge/walks/` that written walks' job folders live in.
pub const WRITTEN: &str = "written";

/// **The run a co-simulation walk is about**, kept in its folders
/// (`cosim::recording_json`; [`Job::keep_recording`], [`written_recording`]).
pub const RECORDING: &str = "run.json";

/// The walk a rewrite revises, copied into the rewrite's job folder ([`Job::carry_forward`]).
pub const PREVIOUS: &str = "walk.previous.json";

/// **The committed walks' root for a bridge folder**: [`crate::bridge::WALKS_DIR`] for HRW's
/// own bridge, and a folder inside any other (a test's), so a test never writes into the
/// repository's walks.
pub fn walks_store(bridge: &Path) -> PathBuf {
    if bridge == Path::new(crate::bridge::BRIDGE_DIR) {
        PathBuf::from(crate::bridge::WALKS_DIR)
    } else {
        bridge.join("walks-store")
    }
}

/// What a job folder's name ends with while a walk that will replace it is written
/// ([`Job::staged`]); [`written_walks`] lists no such folder.
const NEXT: &str = ".next";

/// How long one pass may take before it is stopped. A pass that hangs would otherwise
/// leave "Writing a walk…" on screen for ever.
pub const PASS_LIMIT: Duration = Duration::from_secs(20 * 60);

/// An executable used in place of Claude, for tests: it is run as
/// `<exe> <pass> <job folder> <checker>`, where `pass` is `write` or `review`.
pub const WRITER_ENV: &str = "HRW_WALK_WRITER";

/// **The key of a walk**: what it is about. FNV-1a over the model's name, its text, and
/// the run's stop time and tolerance, as 16 hex digits. FNV rather than std's hasher,
/// whose output may change between Rust releases, which would orphan every written walk.
pub fn key(model: &str, source_text: Option<&str>, t_end: f64, tolerance: Option<f64>) -> String {
    fnv(&[
        model.as_bytes(),
        source_text.unwrap_or_default().as_bytes(),
        &t_end.to_bits().to_le_bytes(),
        &tolerance.map_or(u64::MAX, f64::to_bits).to_le_bytes(),
    ])
}

/// FNV-1a over `parts`, each followed by a separator, as 16 hex digits.
pub(crate) fn fnv(parts: &[&[u8]]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for byte in *part {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // A separator, so ("ab", "c") and ("a", "bc") differ.
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// **A file's text, fingerprinted** (FNV-1a, 16 hex digits), as `parse_view::FileFacts`
/// records it for each file Parse covered. Line endings are read as `\n`, so a Windows
/// checkout that writes `\r\n` fingerprints the same as this one: Doug works on both.
pub fn fingerprint(text: &str) -> String {
    fnv(&[text.replace("\r\n", "\n").as_bytes()])
}

/// **The fingerprint of a compile unit's other files** (Doug, 2026-12-24): each file's
/// path and [`fingerprint`], in path order, hashed together. A walk records it, so an edit
/// to `Rbmk.mo` marks `Night`'s walks as written for an earlier version, as an edit to
/// `Night.mo` does: a parameter in a neighbour changes the run as much as one in the
/// model's own file. A file added to the unit or taken out of it changes it too. The
/// paths are the caller's to make portable: [`crate::compiled::Compiled::unit_key`] gives
/// them relative to the model's folder, so the key is the same on every machine.
pub fn unit_key<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut files: Vec<(&str, &str)> = files.into_iter().collect();
    files.sort_unstable();
    let parts: Vec<&[u8]> = files
        .iter()
        .flat_map(|(path, print)| [path.as_bytes(), print.as_bytes()])
        .collect();
    fnv(&parts)
}

/// **What a walk is about** (Doug, 2026-12-23; stage walks 2026-12-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkKind {
    /// What happened in one run: the curves, the events, the solver.
    Simulation,
    /// What the model says, why, and where each part comes from: its structure, its
    /// equations, its parameters and their sources, its assumptions. Needs no run.
    Model,
    /// **How one compilation stage works, taught on this model** (Doug, 2026-12-24): each
    /// stop a place in the window, its prose explaining the concept and linking the
    /// Rumoca code that produced it (`hrw://src`). Started from the stage's Summary, whose
    /// narrative is its outline. Needs no run. Parse's first.
    Stage(crate::worker::StageKind),
    /// **What happened in one co-simulation run** (2026-12-27): the plant, the controller's
    /// commands, and the solver between them, pass by pass. The run cannot be made again
    /// to the same result, so the walk keeps it ([`RECORDING`]).
    CoSimulation,
}

impl WalkKind {
    /// As `job.json` records it: `simulation`, `model`, or `stage:<key>` (`stage:parse`).
    pub fn word(self) -> String {
        match self {
            WalkKind::Simulation => "simulation".to_owned(),
            WalkKind::Model => "model".to_owned(),
            WalkKind::Stage(stage) => format!("stage:{}", stage.notebook_key()),
            WalkKind::CoSimulation => "cosimulation".to_owned(),
        }
    }

    /// **How a walk of this kind is named where walks are chosen** (Doug, 2026-12-23):
    /// *Model*, *Run*, or the stage's name, before its title, on the page and in the
    /// window alike.
    pub fn label(self) -> &'static str {
        match self {
            WalkKind::Simulation => "Run",
            WalkKind::CoSimulation => "Co-simulation",
            WalkKind::Model => "Model",
            WalkKind::Stage(stage) => stage.name(),
        }
    }

    /// Whether a walk of this kind is about the compile alone, and so needs no run.
    pub fn about_the_compile(self) -> bool {
        !matches!(self, WalkKind::Simulation | WalkKind::CoSimulation)
    }

    fn from_word(word: &str) -> Self {
        if word == "model" {
            return WalkKind::Model;
        }
        if word == "cosimulation" {
            return WalkKind::CoSimulation;
        }
        let stage = word.strip_prefix("stage:").and_then(|key| {
            crate::worker::StageKind::ALL
                .iter()
                .find(|s| s.notebook_key() == key)
        });
        match stage {
            Some(stage) => WalkKind::Stage(*stage),
            None => WalkKind::Simulation,
        }
    }

    /// Where the contents list it when no `contents.json` places it: model walks first, then stage walks, then runs.
    fn order(self) -> u8 {
        match self {
            WalkKind::Model => 0,
            WalkKind::Stage(_) => 1,
            WalkKind::Simulation => 2,
            WalkKind::CoSimulation => 3,
        }
    }
}

/// One walk to be written, or already written: its job folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub model: String,
    pub key: String,
    pub dir: PathBuf,
    /// The model's file, when it has one: its project is what the writer may read for
    /// what the model is *for* ([`Job::project`]).
    pub model_file: Option<PathBuf>,
    pub kind: WalkKind,
    /// The committed walks' root ([`walks_store`]); the walk's own folder under it is
    /// [`Job::store_dir`].
    pub store_root: PathBuf,
    /// The fingerprint of the compile unit's other files ([`unit_key`]), when the compile
    /// recorded them: saved in `job.json`, so [`fit`] can tell an edit to a neighbour.
    pub unit_key: Option<String>,
    /// For a co-simulation walk, the scenario the run was made from: the writer may read
    /// its folder, where the controller's source is.
    pub scenario: Option<PathBuf>,
}

impl Job {
    /// The job for a model and run, under the bridge folder `bridge`.
    pub fn new(
        bridge: &Path,
        model: &str,
        source_text: Option<&str>,
        t_end: f64,
        tolerance: Option<f64>,
    ) -> Self {
        let key = key(model, source_text, t_end, tolerance);
        let dir = bridge
            .join("walks")
            .join(WRITTEN)
            .join(format!("{model}-{key}"));
        Self {
            model: model.to_owned(),
            key,
            dir,
            model_file: None,
            kind: WalkKind::Simulation,
            store_root: walks_store(bridge),
            unit_key: None,
            scenario: None,
        }
    }

    /// **The job for a model walk**: keyed by the model's name and text alone, since it is
    /// about no run, in `written/<Model>-model-<key>/`.
    pub fn model_walk(bridge: &Path, model: &str, source_text: Option<&str>) -> Self {
        let key = key(&format!("{model}\u{0}model"), source_text, 0.0, None);
        let dir = bridge
            .join("walks")
            .join(WRITTEN)
            .join(format!("{model}-model-{key}"));
        Self {
            model: model.to_owned(),
            key,
            dir,
            model_file: None,
            kind: WalkKind::Model,
            store_root: walks_store(bridge),
            unit_key: None,
            scenario: None,
        }
    }

    /// **The job for a stage walk** (2026-12-24): keyed by the model's name and text and
    /// the stage, in `written/<Model>-<stage>-<key>/` (`Night-parse-…`).
    pub fn stage_walk(
        bridge: &Path,
        model: &str,
        source_text: Option<&str>,
        stage: crate::worker::StageKind,
    ) -> Self {
        let stage_key = stage.notebook_key();
        let key = key(
            &format!("{model}\u{0}stage:{stage_key}"),
            source_text,
            0.0,
            None,
        );
        let dir = bridge
            .join("walks")
            .join(WRITTEN)
            .join(format!("{model}-{stage_key}-{key}"));
        Self {
            model: model.to_owned(),
            key,
            dir,
            model_file: None,
            kind: WalkKind::Stage(stage),
            store_root: walks_store(bridge),
            unit_key: None,
            scenario: None,
        }
    }

    /// **The job for a co-simulation walk** (2026-12-27): keyed by the model's name and
    /// text and the run it keeps (`recording`, `cosim::recording_json`), since no two
    /// co-simulation runs need be alike, in `written/<Model>-cosim-<key>/`.
    pub fn cosimulation(
        bridge: &Path,
        model: &str,
        source_text: Option<&str>,
        recording: &serde_json::Value,
    ) -> Self {
        let key = fnv(&[
            format!("{model}\u{0}cosimulation").as_bytes(),
            source_text.unwrap_or_default().as_bytes(),
            fingerprint(&recording.to_string()).as_bytes(),
        ]);
        let dir = bridge
            .join("walks")
            .join(WRITTEN)
            .join(format!("{model}-cosim-{key}"));
        Self {
            model: model.to_owned(),
            key,
            dir,
            model_file: None,
            kind: WalkKind::CoSimulation,
            store_root: walks_store(bridge),
            unit_key: None,
            scenario: None,
        }
    }

    /// The same job, about a run of the scenario in `file`.
    pub fn of_scenario(mut self, file: &Path) -> Self {
        self.scenario = Some(file.to_path_buf());
        self
    }

    /// **Keep the run a co-simulation walk is about** in the job folder, as [`RECORDING`]:
    /// published with the walk, and put back on the Simulation tab when it opens. Call it
    /// after [`Job::prepare`], which empties the folder.
    pub fn keep_recording(&self, recording: &serde_json::Value) -> Result<(), String> {
        let file = self.dir.join(RECORDING);
        std::fs::write(&file, recording.to_string())
            .map_err(|e| format!("write {}: {e}", file.display()))
    }

    /// The same job, for the model in `file`.
    pub fn of_file(mut self, file: &Path) -> Self {
        self.model_file = Some(file.to_path_buf());
        self
    }

    /// The same job, written from a compile whose unit's other files have `unit_key`.
    pub fn of_unit(mut self, unit_key: Option<String>) -> Self {
        self.unit_key = unit_key;
        self
    }

    /// **The model's project: the folder the writer may read for what the model is for**
    /// (Doug, 2026-12-22). A walk chosen from the mathematics alone misses it: `Night`'s
    /// reactivity and six core powers are what its account is about, and only HCF's
    /// README, chapters and component models say so. The project is the one whose
    /// manifest claims the model's folder (`crate::project::find`, since 2026-12-23; it
    /// was the git repository holding the model, a guess the manifest replaced). A plain
    /// model has none, and its walk has no stories. Read only: the writer writes nothing
    /// outside the job folder.
    pub fn project(&self) -> Option<PathBuf> {
        crate::project::find(self.model_file.as_ref()?)
            .root()
            .map(Path::to_path_buf)
    }

    /// **The walk's committed folder**: `<root>/<project>/<Model>/<name>/`, where `<project>`
    /// is the short name of the project whose manifest lists or holds the model's file
    /// (`crate::project`), or `plain`, and `<name>` is the job folder's own name. Named from
    /// the key, not from `dir`, so a rewrite in `<folder>.next` publishes to the same place.
    pub fn store_dir(&self) -> PathBuf {
        use crate::project::Membership;
        let project = match self.model_file.as_deref().map(crate::project::find) {
            Some(Membership::Listed { manifest, .. } | Membership::Unlisted { manifest, .. }) => {
                manifest
                    .project
                    .short
                    .clone()
                    .unwrap_or_else(|| manifest.project.name.clone())
            }
            _ => "plain".to_owned(),
        };
        let name = match self.kind {
            WalkKind::Model => format!("{}-model-{}", self.model, self.key),
            WalkKind::Stage(stage) => {
                format!("{}-{}-{}", self.model, stage.notebook_key(), self.key)
            }
            WalkKind::Simulation => format!("{}-{}", self.model, self.key),
            WalkKind::CoSimulation => format!("{}-cosim-{}", self.model, self.key),
        };
        self.store_root.join(project).join(&self.model).join(name)
    }

    /// **The finished walk**, as the window opens it: the committed one.
    pub fn walk_file(&self) -> PathBuf {
        self.store_dir().join("walk.json")
    }

    /// The walk in the job folder, where the passes write and check it.
    pub fn work_walk(&self) -> PathBuf {
        self.dir.join("walk.json")
    }

    /// **Publish the job folder's finished walk** to [`Job::store_dir`]: the walk, the text it
    /// was written for, `done.json`, and a `job.json` of what it is about. The job folder's
    /// `job.json` also names the model's file and project by absolute path, which belong to
    /// one machine, so the committed one leaves them out.
    pub fn publish(&self) -> Result<PathBuf, String> {
        let to = self.store_dir();
        if to.exists() {
            std::fs::remove_dir_all(&to).map_err(|e| format!("clear {}: {e}", to.display()))?;
        }
        std::fs::create_dir_all(&to).map_err(|e| format!("create {}: {e}", to.display()))?;
        for name in ["walk.json", "source.mo", "done.json", USAGE_FILE, RECORDING] {
            let from = self.dir.join(name);
            if from.is_file() {
                std::fs::copy(&from, to.join(name)).map_err(|e| format!("publish {name}: {e}"))?;
            }
        }
        let job: serde_json::Value = std::fs::read_to_string(self.dir.join("job.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let kept = serde_json::json!({
            "model": self.model,
            "kind": self.kind.word(),
            "key": self.key,
            "t_end": job["t_end"],
            // What `fit` compares the compile unit by: a hash, so it carries no paths.
            "unit_key": self.unit_key,
        });
        std::fs::write(
            to.join("job.json"),
            serde_json::to_string_pretty(&kept).unwrap_or_default(),
        )
        .map_err(|e| format!("publish job.json: {e}"))?;
        Ok(to.join("walk.json"))
    }

    /// **The same job, written beside the walk it will replace** (Doug, 2026-12-23: *Write
    /// it again*). The new walk is written and checked in `<folder>.next`; only when it has
    /// passed does [`Job::replace_with`] put it where the old one was, so a rewrite that
    /// fails leaves the old walk as it was.
    pub fn staged(&self) -> Self {
        let mut staged = self.clone();
        let mut name = self.dir.file_name().unwrap_or_default().to_os_string();
        name.push(NEXT);
        staged.dir = self.dir.with_file_name(name);
        staged
    }

    /// **Carry this walk forward to `staged`**, prepared already: the committed walk, as
    /// [`PREVIOUS`], for the rewrite to revise rather than start again.
    pub fn carry_forward(&self, staged: &Job) -> Result<(), String> {
        let walk = self.walk_file();
        if walk.is_file() {
            std::fs::copy(&walk, staged.dir.join(PREVIOUS))
                .map_err(|e| format!("carry the walk forward: {e}"))?;
        }
        Ok(())
    }

    /// **Put a finished `staged` job folder in this job's place**, the old one removed, and
    /// return the walk's (committed) file. The old folder is moved aside, not removed, until
    /// the new one is in place, so a rename that fails loses neither.
    pub fn replace_with(&self, staged: &Job) -> Result<PathBuf, String> {
        let mut aside = self.dir.file_name().unwrap_or_default().to_os_string();
        aside.push(".old");
        let aside = self.dir.with_file_name(aside);
        if aside.exists() {
            std::fs::remove_dir_all(&aside)
                .map_err(|e| format!("clear {}: {e}", aside.display()))?;
        }
        if self.dir.exists() {
            std::fs::rename(&self.dir, &aside)
                .map_err(|e| format!("move the old walk aside: {e}"))?;
        }
        if let Err(e) = std::fs::rename(&staged.dir, &self.dir) {
            // Put the old walk back; the new one stays where it was written.
            let _ = std::fs::rename(&aside, &self.dir);
            return Err(format!("put the new walk in place of the old: {e}"));
        }
        let _ = std::fs::remove_dir_all(&aside);
        Ok(self.walk_file())
    }

    /// Whether the walk was written, reviewed, checked and published: the committed folder's
    /// `done.json` is written with it.
    pub fn done(&self) -> bool {
        self.store_dir().join("done.json").is_file() && self.walk_file().is_file()
    }

    /// **Save what the walk is about**: the report's data, the source, and the job's
    /// description. Anything from an earlier attempt that did not finish is removed, so
    /// the writer starts from nothing.
    pub fn prepare(
        &self,
        data: &serde_json::Value,
        source_text: Option<&str>,
        t_end: f64,
    ) -> Result<(), String> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)
                .map_err(|e| format!("clear {}: {e}", self.dir.display()))?;
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("create {}: {e}", self.dir.display()))?;
        let write = |name: &str, text: &str| {
            let file = self.dir.join(name);
            std::fs::write(&file, text).map_err(|e| format!("write {}: {e}", file.display()))
        };
        write("report.json", &data.to_string())?;
        if let Some(text) = source_text {
            write("source.mo", text)?;
        }
        let job = serde_json::json!({
            "model": self.model,
            "kind": self.kind.word(),
            "key": self.key,
            "t_end": t_end,
            "has_source": source_text.is_some(),
            "model_file": self.model_file,
            "project": self.project(),
            "unit_key": self.unit_key,
            "scenario": self.scenario,
        });
        write(
            "job.json",
            &serde_json::to_string_pretty(&job).unwrap_or_default(),
        )
    }
}

/// **Check the walk in a job folder** against the folder's report, as the page and the
/// window will: every stop resolves, every mark reads. Both prose forms are rendered, so a
/// walk that opens in the window also exports. Returns the number of stops.
///
/// A written walk may not name a stop time: it is about the run it was written from, and a
/// `t_end` would have the window start another.
pub fn check_dir(dir: &Path) -> Result<usize, String> {
    let report = dir.join("report.json");
    let data: serde_json::Value = std::fs::read_to_string(&report)
        .map_err(|e| format!("read {}: {e}", report.display()))
        .and_then(|text| {
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", report.display()))
        })?;
    let walk = read_walk(&dir.join("walk.json"))?;
    if walk.t_end.is_some() {
        return Err(
            "the walk names a `t_end`: a written walk is about the run in report.json, so \
             leave it out"
                .to_owned(),
        );
    }
    check_walk(&data, &data["simulation"], &walk, ProseForm::Markdown)?;
    let stops = check_walk(&data, &data["simulation"], &walk, ProseForm::Html)?;
    Ok(stops.len())
}

/// **Whether a walk belongs to the model on screen**, as far as its job folder can say.
///
/// The stop checks (`compile_report::check_walk`) refuse almost every walk opened on the
/// wrong model, but not all: one whose places are whole stages, or variables two models
/// share, resolves and then describes the other model. And a walk of an earlier version
/// of the same model can resolve while its prose describes equations since changed
/// (Doug, 2026-12-23). A written walk's folder records both: `job.json`'s `model`, and
/// `source.mo`, the text it was written from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fit {
    /// Its folder records the model on screen and the text it has.
    Fits,
    /// Not a written walk, or its folder records nothing to compare: the stop checks
    /// are its only protection.
    Unknown,
    /// Written for another model.
    OtherModel { written_for: String },
    /// Written for this model's source as it was before an edit: to its own file, or to
    /// another file of its compile unit.
    EditedSince,
}

impl Fit {
    /// Why a walk is refused outright: written for another model.
    pub fn refusal(&self, open: &str) -> Option<String> {
        match self {
            Fit::OtherModel { written_for } => Some(format!(
                "This walk is for `{written_for}`, and `{open}` is open. Open `{written_for}` \
                 to take it."
            )),
            _ => None,
        }
    }

    /// What a walk that still opens must say about itself: written for older text.
    pub fn warning(&self) -> Option<&'static str> {
        match self {
            Fit::EditedSince => Some(
                "Written for an earlier version of this model's source (its own file or another \
                 file of its compile unit): some statements may no longer hold. Write it again to get a current one.",
            ),
            _ => None,
        }
    }
}

/// [`Fit`] of the walk in `walk_file` to the model `model`, whose source is `source_text`.
///
/// `unit_key` is the compile's [`unit_key`] now. A walk whose `job.json` has none was
/// written before 2026-12-24, when only the model's own file was compared, and is
/// judged by that file alone: nothing recorded its neighbours.
pub fn fit(
    walk_file: &Path,
    model: &str,
    source_text: Option<&str>,
    unit_key: Option<&str>,
) -> Fit {
    let Some(dir) = walk_file.parent() else {
        return Fit::Unknown;
    };
    let job: Option<serde_json::Value> = std::fs::read_to_string(dir.join("job.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    let Some(written_for) = job.as_ref().and_then(|j| j["model"].as_str()) else {
        return Fit::Unknown;
    };
    if written_for != model {
        return Fit::OtherModel {
            written_for: written_for.to_owned(),
        };
    }
    if let (Ok(then), Some(now)) = (std::fs::read_to_string(dir.join("source.mo")), source_text)
        && then != now
    {
        return Fit::EditedSince;
    }
    let unit_then = job.as_ref().and_then(|j| j["unit_key"].as_str());
    match (unit_then, unit_key) {
        (Some(then), Some(now)) if then != now => Fit::EditedSince,
        _ => Fit::Fits,
    }
}

/// **A walk written for a model, found on disk**: its file, its kind, its title, and
/// whether it was written for the model's text as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenWalk {
    pub file: PathBuf,
    pub kind: WalkKind,
    pub title: String,
    /// The run's stop time, for a simulation walk.
    pub t_end: Option<f64>,
    /// How many stops it has.
    pub stops: usize,
    pub current: bool,
    /// Only a draft: it has never been published.
    pub draft: bool,
}

/// **The finished walks written for `model`**, from the committed walks of the bridge folder
/// ([`walks_store`]): every walk folder, under any project, whose `job.json` names the model
/// and which is done (`done.json`), model walks first, then the newest. `source_text` is the
/// model's text now and `unit_key` its compile unit's other files', to tell a current walk
/// from one written before an edit ([`fit`]).
///
/// **A [`DRAFT`] with no published walk behind it is listed too** (Doug, 2026-12-30), from its
/// job folder, so a new walk can be read before it is published. A draft that revises a
/// published walk is not listed apart: opening that walk shows it.
pub fn written_walks(
    bridge: &Path,
    model: &str,
    source_text: Option<&str>,
    unit_key: Option<&str>,
) -> Vec<WrittenWalk> {
    // `<root>/<project>/<model>/<walk>/`: every project's folder for this model.
    let root = walks_store(bridge);
    let folders: Vec<PathBuf> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|project| project.path().join(model))
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .collect();
    let published: Vec<_> = folders
        .iter()
        .filter(|dir| dir.join("done.json").is_file())
        .filter_map(|dir| dir.file_name().map(ToOwned::to_owned))
        .collect();
    let drafts = std::fs::read_dir(bridge.join("walks").join(WRITTEN))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| dir.join(DRAFT).is_file())
        .filter(|dir| !published.iter().any(|name| dir.file_name() == Some(name)));
    let mut found: Vec<(std::time::SystemTime, WrittenWalk)> = folders
        .iter()
        .cloned()
        .map(|dir| (dir, false))
        .chain(drafts.map(|dir| (dir, true)))
        .filter_map(|(dir, draft)| {
            let job: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(dir.join("job.json")).ok()?).ok()?;
            // What says the walk is there: `done.json` when published, or else the draft.
            let sign = dir.join(if draft { DRAFT } else { "done.json" });
            if job["model"].as_str() != Some(model) || !sign.is_file() {
                return None;
            }
            let file = dir.join("walk.json");
            let file = if draft && !file.is_file() {
                sign.clone()
            } else {
                file
            };
            let walk = read_walk(if draft { &sign } else { &file }).ok()?;
            let when = std::fs::metadata(&sign).and_then(|m| m.modified()).ok()?;
            let kind = WalkKind::from_word(job["kind"].as_str().unwrap_or_default());
            let current = fit(&file, model, source_text, unit_key) == Fit::Fits;
            let walk = WrittenWalk {
                file,
                kind,
                stops: walk.stops.len(),
                title: walk.title,
                t_end: (kind == WalkKind::Simulation)
                    .then(|| job["t_end"].as_f64())
                    .flatten(),
                current,
                draft,
            };
            Some((when, walk))
        })
        .collect();
    found.sort_by(|(a_when, a), (b_when, b)| {
        a.kind.order().cmp(&b.kind.order()).then(b_when.cmp(a_when))
    });
    found.into_iter().map(|(_, walk)| walk).collect()
}

/// **The kind of the walk in `file`**, from the `job.json` beside it; `None` for a walk HRW
/// did not write (opened from a file of its own).
pub fn walk_kind(file: &Path) -> Option<WalkKind> {
    let job = std::fs::read_to_string(file.parent()?.join("job.json")).ok()?;
    let job: serde_json::Value = serde_json::from_str(&job).ok()?;
    Some(WalkKind::from_word(
        job["kind"].as_str().unwrap_or_default(),
    ))
}

/// **The stop time of the run a written run's walk is about**, from the `job.json` beside
/// it: `None` for a model walk or a walk HRW did not write. A written walk names no
/// `t_end` itself ([`check_dir`]), so the window reads its run here, to run to it and to
/// say when the run on screen is another (sweep, 2026-12-23).
pub fn written_run_t_end(walk_file: &Path) -> Option<f64> {
    if walk_kind(walk_file)? != WalkKind::Simulation {
        return None;
    }
    let job = std::fs::read_to_string(walk_file.parent()?.join("job.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&job).ok()?["t_end"].as_f64()
}

/// **The run a co-simulation walk kept** ([`RECORDING`]), read from beside its file:
/// `None` for any other walk, and `Err` for a recording that does not read.
pub fn written_recording(walk_file: &Path) -> Option<Result<serde_json::Value, String>> {
    if walk_kind(walk_file)? != WalkKind::CoSimulation {
        return None;
    }
    let file = walk_file.parent()?.join(RECORDING);
    Some(
        std::fs::read_to_string(&file)
            .map_err(|e| format!("read {}: {e}", file.display()))
            .and_then(|text| {
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
            }),
    )
}

/// What the window says above a run's walk opened on a run with another stop time: its
/// numbers are read from the run on screen, its sentences describe the other.
pub fn other_run_warning(written_for: f64, on_screen: f64) -> String {
    format!(
        "Written about the run to t = {written_for} s, and the run on screen is to t = \
         {on_screen} s: its numbers are this run's, and its sentences may not fit it. Run to \
         t = {written_for} s to see the run it describes."
    )
}

/// What the window says above a batch run's walk opened on a scenario.
pub const OTHER_KIND_OF_RUN: &str = "Written about a run of the model alone, and a scenario is \
     open, whose run is a co-simulation: its numbers are that run's, and its sentences may not \
     fit it. Open the model itself to see the run it describes.";

/// What writes the walks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writer {
    /// Claude Code's command line, run headless.
    Claude(PathBuf),
    /// A stand-in (`HRW_WALK_WRITER`), for tests.
    Stand(PathBuf),
}

/// **Find what writes the walks**: `HRW_WALK_WRITER` if set; else `claude` on the PATH;
/// else the one Claude Code's VS Code extension carries, newest version first. The
/// extension installs no `claude` on the PATH, which is why its own is looked for.
pub fn find_writer() -> Result<Writer, String> {
    if let Some(stand) = std::env::var_os(WRITER_ENV) {
        return Ok(Writer::Stand(PathBuf::from(stand)));
    }
    let exe = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Ok(Writer::Claude(candidate));
            }
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    if let Some(home) = home {
        let extensions = PathBuf::from(home).join(".vscode").join("extensions");
        if let Some(claude) = newest_extension_claude(&extensions, exe) {
            return Ok(Writer::Claude(claude));
        }
    }
    Err(
        "no Claude to write the walk: `claude` is not on the PATH, and Claude Code's VS Code \
         extension was not found under ~/.vscode/extensions"
            .to_owned(),
    )
}

/// The `claude` inside the newest `anthropic.claude-code-<version>-<platform>` folder.
fn newest_extension_claude(extensions: &Path, exe: &str) -> Option<PathBuf> {
    let mut found: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(extensions)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rest = name.strip_prefix("anthropic.claude-code-")?;
            let version: Vec<u64> = rest
                .split('-')
                .next()?
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?;
            let claude = entry
                .path()
                .join("resources")
                .join("native-binary")
                .join(exe);
            claude.is_file().then_some((version, claude))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, claude)| claude)
}

/// The two passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    Write,
    Review,
}

impl Pass {
    pub fn name(self) -> &'static str {
        match self {
            Pass::Write => "write",
            Pass::Review => "review",
        }
    }

    /// What the pass's Claude is asked. The method is the guide's; this names the files.
    fn prompt(self, job: &Job, checker: &Path) -> String {
        let guide = crate::manifest_path!("docs", "walk-writing.md");
        let dir = job.dir.display();
        let check = format!("{} --check-walk {dir}", checker.display());
        // Where the model's own account of itself is, when it has a file (the guide's
        // section *The model's project* says what to do with it).
        // A rewrite revises the walk it replaces.
        let previous = if job.dir.join(PREVIOUS).is_file() {
            format!(
                " {dir}/{PREVIOUS} is the walk this one replaces: revise it, as the guide's \
                 section *Writing a walk again* says, rather than starting again."
            )
        } else {
            String::new()
        };
        let project = match (job.project(), &job.model_file) {
            (Some(project), Some(file)) => format!(
                " The model's file is {}, in the project {}: read the project as the guide's \
                 section *The model's project* says, starting from `.project` in report.json.",
                file.display(),
                project.display()
            ),
            _ => String::new(),
        };
        match (self, job.kind) {
            (Pass::Write, WalkKind::Model) => format!(
                "Write a model walk for the model in the job folder {dir}, following {guide} \
                 (read it first, all of it, and its section *Model walks* most closely).\
                 {project}{previous} Write the walk to {dir}/walk.json and run `{check}` until it \
                 passes. Change no other file. End with one line saying what the walk is about."
            ),
            (Pass::Write, WalkKind::Stage(stage)) => format!(
                "Write a stage walk of the {stage} stage for the model in the job folder \
                 {dir}, following {guide} (read it first, all of it, and its section *Stage \
                 walks* most closely). Its outline is the stage's Summary, \
                 `.{key}_view.narrative` in report.json: every fact the walk states about \
                 what the stage did comes from there or from the stage's tree, and every \
                 claim about how Rumoca does it from the Rumoca source you read.{project}\
                 {previous} Write the walk to {dir}/walk.json and run `{check}` until it \
                 passes. Change no other file. End with one line saying what the walk is \
                 about.",
                stage = stage.name(),
                key = stage.notebook_key(),
            ),
            (Pass::Write, WalkKind::CoSimulation) => format!(
                "Write a co-simulation walk for the run in the job folder {dir}, following \
                 {guide} (read it first, all of it, and its section *Co-simulation walks* \
                 most closely).{scenario}{project}{previous} Write the walk to \
                 {dir}/walk.json and run `{check}` until it passes. Change no other file. \
                 End with one line saying what the walk is about.",
                scenario = match &job.scenario {
                    Some(file) => format!(
                        " The run was made from the scenario {}; you may read its folder, \
                         where the controller's source is.",
                        file.display()
                    ),
                    None => String::new(),
                },
            ),
            (Pass::Write, WalkKind::Simulation) => format!(
                "Write a walk-through for the run in the job folder {dir}, following {guide} \
                 (read it first, all of it).{project}{previous} Write the walk to \
                 {dir}/walk.json and run \
                 `{check}` until it passes. Change no other file. End with one line saying \
                 what the walk is about."
            ),
            (Pass::Review, kind) => format!(
                "Review the walk-through {dir}/walk.json, following the section *The review \
                 pass* of {guide} (read the whole guide first).{project} Check every \
                 sentence \
                 against {dir}/report.json and {dir}/source.mo, and every story against the \
                 files its `from` names; remove or hedge whatever they do not show.{code} \
                 Then run \
                 `{check}` until it passes. Change no other file. End with one line per \
                 sentence you changed, saying why.",
                code = if matches!(kind, WalkKind::Stage(_)) {
                    " Check every claim about Rumoca's code against the code each `hrw://src` \
                     link opens: read the function, not its name."
                } else {
                    ""
                },
            ),
        }
    }

    /// The command for this pass.
    fn command(self, writer: &Writer, job: &Job, checker: &Path) -> Command {
        let dir = job.dir.as_path();
        match writer {
            Writer::Stand(exe) => {
                let mut command = Command::new(exe);
                command.arg(self.name()).arg(dir).arg(checker);
                command
            }
            Writer::Claude(claude) => {
                let hrw = Path::new(env!("CARGO_MANIFEST_DIR"));
                let repo = hrw.parent().unwrap_or(hrw);
                // Reading anywhere in the repository; writing only in the job folder; and
                // two commands, the checker and jq for the large report.
                let dir_rule = format!("/{}/**", dir.display());
                let mut command = Command::new(claude);
                command
                    .current_dir(hrw)
                    .arg("-p")
                    .arg(self.prompt(job, checker))
                    // JSON, so the pass's token usage and cost are recorded (`record_usage`).
                    .arg("--output-format")
                    .arg("json")
                    .arg("--permission-mode")
                    .arg("dontAsk")
                    .arg("--add-dir")
                    .arg(repo)
                    .arg(dir);
                // The model's project, readable too, when it lies outside this repository.
                if let Some(project) = job.project()
                    && !project.starts_with(repo)
                {
                    command.arg(project);
                }
                // A co-simulation's scenario folder, where the controller's source is.
                if let Some(folder) = job.scenario.as_deref().and_then(Path::parent)
                    && !folder.starts_with(repo)
                {
                    command.arg(folder);
                }
                command
                    .arg("--strict-mcp-config")
                    .arg("--no-session-persistence")
                    .arg("--allowedTools")
                    .arg("Read")
                    .arg("Grep")
                    .arg("Glob")
                    // An Edit rule covers every file-writing tool; a Write rule is ignored.
                    .arg(format!("Edit({dir_rule})"))
                    .arg("Bash(jq:*)")
                    .arg(format!("Bash({} --check-walk:*)", checker.display()));
                command
            }
        }
    }
}

/// **Write the walk for a prepared job**: the write pass, then the review pass, each
/// checked; `done.json` is written only when both passed, and the walk is then published to
/// its committed folder ([`Job::publish`]), whose `walk.json` is returned. `checker` is an
/// executable that takes `--check-walk <job folder>` (the GPUI window's own). Blocks for
/// minutes: call it off the window's thread.
pub fn write(job: &Job, writer: &Writer, checker: &Path) -> Result<PathBuf, String> {
    run_pass(Pass::Write, job, writer, checker)?;
    let walk = job.work_walk();
    let draft = job.dir.join("walk.draft.json");
    std::fs::copy(&walk, &draft).map_err(|e| format!("keep the draft: {e}"))?;
    run_pass(Pass::Review, job, writer, checker)?;
    let done = serde_json::json!({ "reviewed": true });
    std::fs::write(job.dir.join("done.json"), done.to_string())
        .map_err(|e| format!("write done.json: {e}"))?;
    job.publish()
}

/// **A walk's draft**, in its job folder beside `walk.json`: the walk as it is being improved
/// from the conversation (Doug, 2026-12-27). The window shows it in place of the published
/// walk for as long as it exists ([`live_file`]), and [`review_and_publish`] takes it up.
/// Named apart from `walk.json`, which stays in the folder after publishing and may be older
/// than the committed walk: only a file made to be a draft is ever shown as one.
pub const DRAFT: &str = "draft.json";

/// Where the draft of the walk in `walk_file` is or would be: the job folder has the name of
/// the walk's own folder, whether that is the committed one or the job folder itself.
pub fn draft_file(bridge: &Path, walk_file: &Path) -> Option<PathBuf> {
    let name = walk_file.parent()?.file_name()?;
    Some(bridge.join("walks/written").join(name).join(DRAFT))
}

/// **The file that says what an open walk is now**: its draft while there is one, or else
/// the file it was opened from.
pub fn live_file(bridge: &Path, walk_file: &Path) -> PathBuf {
    draft_file(bridge, walk_file)
        .filter(|draft| draft.is_file())
        .unwrap_or_else(|| walk_file.to_path_buf())
}

/// **Review and publish a walk revised from the conversation** (Doug, 2026-12-24): the job
/// folder's `walk.json` was edited by the answering session, after Doug asked for his
/// questions and their answers to improve it. The previous version is kept as the draft,
/// the review pass rereads every sentence against `report.json` as for any written walk, the
/// check runs, and the walk is published. `done.json` is written only when both passed.
///
/// With a [`DRAFT`] in the folder, that is the revised walk: it becomes `walk.json` first,
/// and is removed once the walk is published, so the window goes back to the published walk.
/// When anything fails, or the draft was edited during the review, it stays.
pub fn review_and_publish(job: &Job, writer: &Writer, checker: &Path) -> Result<PathBuf, String> {
    let live = job.dir.join(DRAFT);
    let taken_up = std::fs::read(&live).ok();
    if let Some(taken_up) = &taken_up {
        std::fs::write(job.work_walk(), taken_up).map_err(|e| format!("take up the draft: {e}"))?;
    }
    check_dir(&job.dir).map_err(|problem| format!("the revised walk does not check: {problem}"))?;
    let draft = job.dir.join("walk.draft.json");
    std::fs::copy(job.work_walk(), &draft).map_err(|e| format!("keep the draft: {e}"))?;
    let _ = std::fs::remove_file(job.dir.join("done.json"));
    run_pass(Pass::Review, job, writer, checker)?;
    let done = serde_json::json!({ "reviewed": true });
    std::fs::write(job.dir.join("done.json"), done.to_string())
        .map_err(|e| format!("write done.json: {e}"))?;
    let published = job.publish()?;
    // A draft edited while the review ran is not what was published: it stays a draft.
    if taken_up.is_some() && std::fs::read(&live).ok() == taken_up {
        std::fs::remove_file(&live).map_err(|e| format!("remove the published draft: {e}"))?;
    }
    Ok(published)
}

impl Job {
    /// **The job of an existing job folder**, read back from its `job.json`: its model,
    /// kind, key and model file. `bridge` is the bridge folder it is under, which says where
    /// its walk is published ([`walks_store`]).
    ///
    /// The folder is made absolute: a pass runs in `hrw/` and may write only in the folder its
    /// permission rule names, so a relative one named nowhere, and a review's corrections were
    /// refused (2026-12-27).
    pub fn from_dir(bridge: &Path, dir: &Path) -> Result<Self, String> {
        let dir = &std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let file = dir.join("job.json");
        let job: serde_json::Value = std::fs::read_to_string(&file)
            .map_err(|e| format!("read {}: {e}", file.display()))
            .and_then(|text| {
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
            })?;
        let text = |key: &str| {
            job[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{}: no `{key}`", file.display()))
        };
        Ok(Self {
            model: text("model")?,
            key: text("key")?,
            dir: dir.to_path_buf(),
            model_file: job["model_file"].as_str().map(PathBuf::from),
            kind: WalkKind::from_word(job["kind"].as_str().unwrap_or_default()),
            store_root: walks_store(bridge),
            unit_key: job["unit_key"].as_str().map(str::to_owned),
            scenario: job["scenario"].as_str().map(PathBuf::from),
        })
    }
}

/// Run one pass, its output to `<pass>.log`, and check the walk it left.
fn run_pass(pass: Pass, job: &Job, writer: &Writer, checker: &Path) -> Result<(), String> {
    let log_file = job.dir.join(format!("{}.log", pass.name()));
    let log = std::fs::File::create(&log_file)
        .map_err(|e| format!("create {}: {e}", log_file.display()))?;
    let err = log
        .try_clone()
        .map_err(|e| format!("{}: {e}", log_file.display()))?;
    let mut child = pass
        .command(writer, job, checker)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(err)
        .spawn()
        .map_err(|e| format!("the {} pass did not start: {e}", pass.name()))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > PASS_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "the {} pass took longer than {} minutes and was stopped (its log: {})",
                    pass.name(),
                    PASS_LIMIT.as_secs() / 60,
                    log_file.display()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(format!("the {} pass: {e}", pass.name())),
        }
    };
    // Recorded whether or not the pass succeeded: a failed pass was paid for too.
    let refused = record_usage(pass, &job.dir, &log_file);
    if refused > 0 {
        // Its walk checks, being the one it was given: only this says the pass did nothing.
        return Err(format!(
            "the {} pass was not allowed to make {refused} of its edits, so the walk is not \
             what it meant to leave; its log: {}",
            pass.name(),
            log_file.display()
        ));
    }
    if !status.success() {
        return Err(format!(
            "the {} pass failed ({status}); its log: {}",
            pass.name(),
            log_file.display()
        ));
    }
    check_dir(&job.dir).map(|_| ()).map_err(|problem| {
        format!(
            "after the {} pass the walk does not check: {problem} (log: {})",
            pass.name(),
            log_file.display()
        )
    })
}

/// The file in a walk's folder that records what writing it used, pass by pass.
pub const USAGE_FILE: &str = "usage.json";

/// **Record what a pass used** (Doug, 2026-12-25: a walk takes minutes, so what does it
/// cost?). Claude Code's `--output-format json` ends a headless run with one JSON object: the
/// reply (`result`), the tokens (`usage`), its own cost estimate at list price
/// (`total_cost_usd`), turns and time. The reply goes back into `<pass>.log`, as plain text,
/// and the rest into the folder's [`USAGE_FILE`] under the pass's name, beside any other
/// pass's. A log that is not that object (a stand-in writer, a crash) is left as it is.
///
/// Returns how many of the pass's edits were refused (`permission_denials`).
fn record_usage(pass: Pass, dir: &Path, log_file: &Path) -> usize {
    let Ok(text) = std::fs::read_to_string(log_file) else {
        return 0;
    };
    let Ok(run) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
        return 0;
    };
    if run["type"] != "result" {
        return 0;
    }
    let refused = run["permission_denials"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|denied| {
            let tool = denied["tool_name"].as_str().unwrap_or_default();
            // Only the walk itself: a refused note or scratch file costs the walk nothing.
            let file = denied["tool_input"]["file_path"].as_str();
            matches!(tool, "Edit" | "Write" | "MultiEdit")
                && file.is_some_and(|file| file.ends_with("walk.json"))
        })
        .count();
    if let Some(reply) = run["result"].as_str() {
        let _ = std::fs::write(log_file, format!("{reply}\n"));
    }
    let usage = &run["usage"];
    let model = run["modelUsage"]
        .as_object()
        .map(|models| models.keys().cloned().collect::<Vec<_>>().join(", "));
    let entry = serde_json::json!({
        "input_tokens": usage["input_tokens"],
        "cache_creation_input_tokens": usage["cache_creation_input_tokens"],
        "cache_read_input_tokens": usage["cache_read_input_tokens"],
        "output_tokens": usage["output_tokens"],
        "total_cost_usd": run["total_cost_usd"],
        "num_turns": run["num_turns"],
        "duration_ms": run["duration_ms"],
        "model": model,
    });
    let file = dir.join(USAGE_FILE);
    let mut all: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    all[pass.name()] = entry;
    let _ = std::fs::write(
        &file,
        serde_json::to_string_pretty(&all).unwrap_or_default(),
    );
    refused
}

/// **What writing the walk in `dir` used**, in one sentence for the status line: tokens in
/// (how many of them cheaper cached reads) and out, over its passes, and Claude Code's cost
/// estimate at list price, which is not what a subscription is charged. `None` when nothing
/// was recorded (a walk written before 2026-12-25, or by a stand-in).
pub fn usage_summary(dir: &Path) -> Option<String> {
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(USAGE_FILE)).ok()?).ok()?;
    let passes = all.as_object().filter(|p| !p.is_empty())?;
    let sum = |key: &str| -> u64 { passes.values().filter_map(|p| p[key].as_u64()).sum() };
    let cached = sum("cache_read_input_tokens");
    let input = sum("input_tokens") + sum("cache_creation_input_tokens") + cached;
    let output = sum("output_tokens");
    let cost: f64 = passes
        .values()
        .filter_map(|p| p["total_cost_usd"].as_f64())
        .sum();
    let minutes = sum("duration_ms") as f64 / 60_000.0;
    Some(format!(
        "Writing it used {} tokens in ({} of them cached reads) and {} out, over {} \
         pass{} and {minutes:.1} minutes; Claude Code estimates ${cost:.2} at list price.",
        thousands(input),
        thousands(cached),
        thousands(output),
        passes.len(),
        if passes.len() == 1 { "" } else { "es" },
    ))
}

/// `1234567` as `1,234,567`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_changes_with_the_text_and_the_run_but_not_otherwise() {
        let k = key("M", Some("model M end M;"), 2.0, None);
        assert_eq!(k, key("M", Some("model M end M;"), 2.0, None));
        assert_eq!(k.len(), 16);
        assert_ne!(k, key("M", Some("model M  end M;"), 2.0, None));
        assert_ne!(k, key("M", Some("model M end M;"), 3.0, None));
        assert_ne!(k, key("M", Some("model M end M;"), 2.0, Some(1e-6)));
        assert_ne!(k, key("N", Some("model M end M;"), 2.0, None));
        // The separator: the fields do not run into each other.
        assert_ne!(
            key("ab", Some("c"), 1.0, None),
            key("a", Some("bc"), 1.0, None)
        );
    }

    /// **A co-simulation walk is keyed by the run it keeps, and keeps it** (2026-12-27):
    /// two runs of one model get two walks; the run is published with the walk, read back
    /// from beside it, and the contents list the walk as *Co-simulation*. No other kind of
    /// walk reads a kept run.
    #[test]
    fn a_co_simulation_walk_keeps_the_run_it_is_about() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-cosim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let text = Some("model Tank end Tank;");
        let run = |level: f64| serde_json::json!({ "format": "x", "passes": [{ "h": level }] });
        let job = Job::cosimulation(&bridge, "Tank", text, &run(0.5))
            .of_scenario(Path::new("/plants/tank/rumoca-scenario.toml"));
        assert_ne!(
            job.key,
            Job::cosimulation(&bridge, "Tank", text, &run(0.8)).key,
            "another run, another walk"
        );
        assert_ne!(job.key, Job::new(&bridge, "Tank", text, 0.0, None).key);
        assert!(
            job.store_dir()
                .ends_with(format!("Tank/Tank-cosim-{}", job.key))
        );

        job.prepare(&serde_json::json!({}), text, 1.0).unwrap();
        job.keep_recording(&run(0.5)).unwrap();
        let prepared: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(job.dir.join("job.json")).unwrap())
                .unwrap();
        assert_eq!(prepared["kind"], "cosimulation");
        assert_eq!(prepared["scenario"], "/plants/tank/rumoca-scenario.toml");
        std::fs::write(job.work_walk(), r#"{"title": "T", "stops": []}"#).unwrap();
        std::fs::write(job.dir.join("done.json"), "{}").unwrap();
        let file = job.publish().unwrap();

        let kept = written_recording(&file)
            .expect("a co-simulation walk")
            .unwrap();
        assert_eq!(kept, run(0.5));
        assert_eq!(walk_kind(&file), Some(WalkKind::CoSimulation));
        assert_eq!(
            written_run_t_end(&file),
            None,
            "it names no stop time to run to"
        );
        let listed = written_walks(&bridge, "Tank", text, None);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].kind.label(), "Co-simulation");
        assert_eq!(
            Job::from_dir(&bridge, &job.dir).unwrap().scenario,
            job.scenario
        );

        // A run's walk keeps no run.
        let other = Job::new(&bridge, "Tank", text, 1.0, None);
        other.prepare(&serde_json::json!({}), text, 1.0).unwrap();
        std::fs::write(other.work_walk(), r#"{"title": "R", "stops": []}"#).unwrap();
        let other_file = other.publish().unwrap();
        assert!(written_recording(&other_file).is_none());
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **A written walk knows its model and the text it was written from**, so the window
    /// can refuse one for another model and warn about one for an edited model, which the
    /// stop checks alone may let through (Doug, 2026-12-23).
    #[test]
    fn a_walk_knows_which_model_and_which_text_it_was_written_for() {
        let dir = std::env::temp_dir().join(format!("hrw-walk-fit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let walk = dir.join("walk.json");
        std::fs::write(dir.join("job.json"), r#"{"model": "Night"}"#).unwrap();
        std::fs::write(dir.join("source.mo"), "model Night end Night;").unwrap();

        assert_eq!(
            fit(&walk, "Night", Some("model Night end Night;"), None),
            Fit::Fits
        );
        let other = fit(&walk, "Day", Some("model Day end Day;"), None);
        assert_eq!(
            other,
            Fit::OtherModel {
                written_for: "Night".into()
            }
        );
        assert!(other.refusal("Day").is_some_and(|r| r.contains("`Night`")));
        let edited = fit(&walk, "Night", Some("model Night Real x; end Night;"), None);
        assert_eq!(edited, Fit::EditedSince);
        assert!(edited.warning().is_some() && edited.refusal("Night").is_none());
        // A hand-written walk, with no job folder around it, is not judged.
        let loose = std::env::temp_dir()
            .join("hrw-no-such-folder")
            .join("walk.json");
        assert_eq!(fit(&loose, "Night", None, None), Fit::Unknown);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **An edit to another file of the compile unit makes a walk out of date too**
    /// (Doug, 2026-12-24): a parameter changed in `Rbmk.mo` changes `Night`'s run as much
    /// as one in `Night.mo`. The walk records its unit's fingerprint in `job.json` when it
    /// is prepared; one written before that recorded nothing and is judged by its own file.
    #[test]
    fn an_edit_to_a_neighbour_makes_a_walk_out_of_date() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let text = "model Night end Night;";
        let unit = |rbmk: &str| unit_key([("/m/Rbmk.mo", rbmk), ("/m/Push.mo", "p")]);
        let then = unit(&fingerprint("parameter Real beta = 0.0050;"));
        let job = Job::model_walk(&bridge, "Night", Some(text)).of_unit(Some(then.clone()));
        job.prepare(&serde_json::json!({}), Some(text), 0.0)
            .unwrap();
        let walk = job.work_walk();

        assert_eq!(fit(&walk, "Night", Some(text), Some(&then)), Fit::Fits);
        let now = unit(&fingerprint("parameter Real beta = 0.0065;"));
        assert_eq!(
            fit(&walk, "Night", Some(text), Some(&now)),
            Fit::EditedSince
        );
        assert!(
            Fit::EditedSince
                .warning()
                .is_some_and(|w| w.contains("another file of its compile unit"))
        );
        // Order does not matter; a file added or taken out does.
        let rbmk = fingerprint("parameter Real beta = 0.0050;");
        assert_eq!(
            then,
            unit_key([("/m/Push.mo", "p"), ("/m/Rbmk.mo", rbmk.as_str())])
        );
        assert_ne!(then, unit_key([("/m/Push.mo", "p")]));
        // Read back as the job it was written from.
        assert_eq!(
            Job::from_dir(&bridge, &job.dir).unwrap().unit_key,
            Some(then.clone())
        );
        // And published: the window opens the committed walk, whose `job.json` `publish`
        // writes afresh. It dropped the key at first, which this test did not see while it
        // checked only the job folder.
        let published = job.publish().unwrap();
        assert_ne!(published, walk);
        assert_eq!(fit(&published, "Night", Some(text), Some(&then)), Fit::Fits);
        assert_eq!(
            fit(&published, "Night", Some(text), Some(&now)),
            Fit::EditedSince
        );
        // Windows line endings fingerprint as these do.
        assert_eq!(fingerprint("a\r\nb\r\n"), fingerprint("a\nb\n"));

        // A walk from before 2026-12-24: no unit recorded, judged by its own file alone.
        let old = Job::model_walk(&bridge, "Night", Some(text));
        old.prepare(&serde_json::json!({}), Some(text), 0.0)
            .unwrap();
        assert_eq!(
            fit(&old.work_walk(), "Night", Some(text), Some(&now)),
            Fit::Fits
        );
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **A model walk is a job of its own kind** (2026-12-23): keyed by the model and its
    /// text alone, in its own folder, recorded as `"kind": "model"`, and asked for with the
    /// guide's *Model walks*. The model's finished walks are listed model walks first, each
    /// saying whether it was written for the text as it is now; another model's, and an
    /// unfinished one, are not listed.
    #[test]
    fn model_walks_are_their_own_kind_and_are_listed() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-kinds-{}", std::process::id()));
        let text = "model Night end Night;";
        let model = Job::model_walk(&bridge, "Night", Some(text));
        let run = Job::new(&bridge, "Night", Some(text), 50.0, None);
        assert_ne!(model.dir, run.dir, "a model walk is not the run's");
        assert!(model.dir.ends_with(format!("Night-model-{}", model.key)));
        assert_eq!(
            Job::model_walk(&bridge, "Night", Some(text)).dir,
            model.dir,
            "the same model and text, the same job"
        );
        let prompt = Pass::Write.prompt(&model, Path::new("check"));
        assert!(prompt.contains("Model walks"), "{prompt}");
        let data = serde_json::json!({});
        let walk = |title: &str| serde_json::json!({ "title": title, "stops": [] }).to_string();
        for (job, title) in [(&model, "What Night is"), (&run, "The last fifty seconds")] {
            job.prepare(&data, Some(text), 50.0).unwrap();
            std::fs::write(job.work_walk(), walk(title)).unwrap();
            std::fs::write(job.dir.join("done.json"), "{}").unwrap();
            job.publish().unwrap();
        }
        // Published under `plain`, the model having no project, and never under the bridge.
        assert!(
            model
                .walk_file()
                .starts_with(bridge.join("walks-store").join("plain").join("Night"))
        );
        let unfinished = Job::new(&bridge, "Night", Some(text), 2.0, None);
        unfinished.prepare(&data, Some(text), 2.0).unwrap();
        let other = Job::new(&bridge, "Day", Some("model Day end Day;"), 50.0, None);
        other.prepare(&data, None, 50.0).unwrap();
        std::fs::write(other.work_walk(), walk("Day")).unwrap();
        std::fs::write(other.dir.join("done.json"), "{}").unwrap();
        other.publish().unwrap();

        let listed = written_walks(&bridge, "Night", Some(text), None);
        let titles: Vec<&str> = listed.iter().map(|w| w.title.as_str()).collect();
        assert_eq!(titles, ["What Night is", "The last fifty seconds"]);
        assert_eq!(listed[0].kind, WalkKind::Model);
        assert_eq!(listed[1].t_end, Some(50.0));
        assert!(listed.iter().all(|w| w.current));
        // Each is named by its kind where walks are chosen; a walk HRW did not write is not.
        assert_eq!(
            walk_kind(&listed[0].file).map(WalkKind::label),
            Some("Model")
        );
        assert_eq!(walk_kind(&listed[1].file).map(WalkKind::label), Some("Run"));
        assert_eq!(walk_kind(&bridge.join("mine.json")), None);
        let edited = written_walks(
            &bridge,
            "Night",
            Some("model Night Real x; end Night;"),
            None,
        );
        assert!(
            edited.iter().all(|w| !w.current),
            "written for the old text"
        );

        // A draft of a published walk is that walk's; one never published is listed as a
        // draft, until it is published.
        std::fs::write(run.dir.join(DRAFT), walk("Revised")).unwrap();
        std::fs::write(unfinished.dir.join(DRAFT), walk("Two seconds")).unwrap();
        let drafts = || -> Vec<(String, bool)> {
            written_walks(&bridge, "Night", Some(text), None)
                .into_iter()
                .map(|w| (w.title, w.draft))
                .collect()
        };
        let listed = drafts();
        assert_eq!(listed.len(), 3, "{listed:?}");
        assert!(listed.contains(&("Two seconds".to_owned(), true)));
        assert!(!listed.iter().any(|(title, _)| title == "Revised"));
        std::fs::write(unfinished.work_walk(), walk("Two seconds")).unwrap();
        std::fs::write(unfinished.dir.join("done.json"), "{}").unwrap();
        unfinished.publish().unwrap();
        assert!(drafts().contains(&("Two seconds".to_owned(), false)));
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **A stage walk is a job of its own kind** (2026-12-24): keyed by the model, its text
    /// and the stage, recorded as `"kind": "stage:parse"`, named by the stage where walks
    /// are chosen and listed after the model walk and before the runs; its prompt sends the
    /// writer to the guide's *Stage walks* and the Summary's narrative.
    #[test]
    fn stage_walks_are_their_own_kind_and_are_listed() {
        use crate::worker::StageKind;
        let bridge = std::env::temp_dir().join(format!("hrw-stage-walks-{}", std::process::id()));
        let text = "model Night end Night;";
        let stage = Job::stage_walk(&bridge, "Night", Some(text), StageKind::Parse);
        let model = Job::model_walk(&bridge, "Night", Some(text));
        let run = Job::new(&bridge, "Night", Some(text), 50.0, None);
        assert_ne!(stage.key, model.key, "a stage walk is not the model walk");
        assert!(stage.dir.ends_with(format!("Night-parse-{}", stage.key)));
        assert_eq!(stage.kind.word(), "stage:parse");
        assert_eq!(WalkKind::from_word("stage:parse"), stage.kind);
        assert_eq!(stage.kind.label(), "Parse");
        assert!(stage.kind.about_the_compile() && !run.kind.about_the_compile());
        let prompt = Pass::Write.prompt(&stage, Path::new("check"));
        assert!(prompt.contains("Stage walks"), "{prompt}");
        assert!(prompt.contains(".parse_view.narrative"), "{prompt}");
        let review = Pass::Review.prompt(&stage, Path::new("check"));
        assert!(review.contains("hrw://src"), "{review}");
        let data = serde_json::json!({});
        let walk = |title: &str| serde_json::json!({ "title": title, "stops": [] }).to_string();
        for (job, title) in [
            (&run, "The last fifty seconds"),
            (&stage, "How Night was parsed"),
            (&model, "What Night is"),
        ] {
            job.prepare(&data, Some(text), 0.0).unwrap();
            std::fs::write(job.work_walk(), walk(title)).unwrap();
            std::fs::write(job.dir.join("done.json"), "{}").unwrap();
            job.publish().unwrap();
        }
        assert!(stage.done());
        let listed = written_walks(&bridge, "Night", Some(text), None);
        let titles: Vec<&str> = listed.iter().map(|w| w.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "What Night is",
                "How Night was parsed",
                "The last fifty seconds"
            ]
        );
        assert_eq!(
            walk_kind(&listed[1].file),
            Some(WalkKind::Stage(StageKind::Parse))
        );
        assert_eq!(listed[1].t_end, None, "a stage walk is about no run");
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **The writer may read the model's project, and write only its job folder.** The
    /// project is the one whose manifest holds the model (HCF for `Night`), so a walk can
    /// choose its stops from what the model is for, and its stories can cite the files
    /// they come from (Doug, 2026-12-22).
    #[test]
    fn the_writer_reads_the_models_project_and_writes_only_its_job() {
        let root = std::env::temp_dir().join(format!("hrw-walk-project-{}", std::process::id()));
        let models = root.join("models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(
            root.join(crate::project::MANIFEST),
            "[project]\nname = \"Test\"\n[[model]]\nfile = \"models/Night.mo\"\n",
        )
        .unwrap();
        let file = models.join("Night.mo");
        std::fs::write(&file, "model Night end Night;").unwrap();
        let root = root.canonicalize().unwrap();

        let bridge =
            std::env::temp_dir().join(format!("hrw-walk-project-b-{}", std::process::id()));
        let job = Job::new(&bridge, "Night", None, 50.0, None).of_file(&file);
        assert_eq!(job.project(), Some(root.clone()));

        let checker = Path::new("/bin/hrw-gpui");
        let command = Pass::Write.command(&Writer::Claude("claude".into()), &job, checker);
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let after = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        let readable = &args[after("--add-dir") + 1..after("--strict-mcp-config")];
        assert!(
            readable.contains(&root.display().to_string()),
            "the project is not readable: {readable:?}"
        );
        let edits: Vec<&String> = args.iter().filter(|a| a.starts_with("Edit(")).collect();
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(
            edits[0].contains(&job.dir.display().to_string()) && !edits[0].contains("models"),
            "the writer may write only its job folder: {edits:?}"
        );
        let prompt = &args[after("-p") + 1];
        assert!(
            prompt.contains("The model's project") || prompt.contains("*The model's project*"),
            "the prompt does not send the writer to the project: {prompt}"
        );
        // Without a file, there is no project to read; nor for a file no manifest claims,
        // even inside a git repository (the guess the manifest replaced).
        assert_eq!(Job::new(&bridge, "Night", None, 50.0, None).project(), None);
        let plain = std::env::temp_dir().join(format!("hrw-walk-plain-{}", std::process::id()));
        std::fs::create_dir_all(plain.join(".git")).unwrap();
        std::fs::write(plain.join("Plain.mo"), "model Plain end Plain;").unwrap();
        let plain_job =
            Job::new(&bridge, "Plain", None, 1.0, None).of_file(&plain.join("Plain.mo"));
        assert_eq!(plain_job.project(), None);
        let _ = std::fs::remove_dir_all(&plain);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_newest_extension_carries_the_claude_used() {
        let root = std::env::temp_dir().join(format!("hrw-walk-writer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for version in ["2.1.9", "2.1.10", "2.0.99"] {
            let bin = root
                .join(format!("anthropic.claude-code-{version}-linux-x64"))
                .join("resources")
                .join("native-binary");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join("claude"), "").unwrap();
        }
        // A newer one with no binary in it is passed over, as is another extension.
        std::fs::create_dir_all(root.join("anthropic.claude-code-3.0.0-linux-x64")).unwrap();
        std::fs::create_dir_all(root.join("someone.else-9.9.9")).unwrap();
        let found = newest_extension_claude(&root, "claude").expect("one is found");
        assert!(
            found.to_string_lossy().contains("claude-code-2.1.10-"),
            "numeric order, not text order: {}",
            found.display()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_job_saves_its_report_and_a_walk_is_checked_against_it() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let job = Job::new(&bridge, "Tiny", Some("model Tiny end Tiny;"), 1.0, None);
        assert!(job.dir.ends_with(format!("walks/written/Tiny-{}", job.key)));
        let data = serde_json::json!({
            "stages": [{ "key": "dae", "name": "DAE", "value": { "x": 1 } }],
            "simulation": { "simulated": false },
        });
        job.prepare(&data, Some("model Tiny end Tiny;"), 1.0)
            .unwrap();
        assert!(job.dir.join("source.mo").is_file());
        assert!(!job.done());
        // No walk yet: the check says so.
        assert!(check_dir(&job.dir).is_err());
        let walk = |stops: serde_json::Value, t_end: Option<f64>| {
            let mut walk = serde_json::json!({ "title": "t", "stops": stops });
            if let Some(t) = t_end {
                walk["t_end"] = t.into();
            }
            std::fs::write(job.work_walk(), walk.to_string()).unwrap();
        };
        walk(
            serde_json::json!([{ "stage": "dae", "path": ["x"], "text": "x" }]),
            None,
        );
        assert_eq!(check_dir(&job.dir), Ok(1));
        walk(
            serde_json::json!([{ "stage": "dae", "path": ["y"], "text": "y" }]),
            None,
        );
        assert!(
            check_dir(&job.dir)
                .unwrap_err()
                .contains("does not resolve")
        );
        walk(
            serde_json::json!([{ "stage": "dae", "path": ["x"], "text": "x" }]),
            Some(2.0),
        );
        assert!(check_dir(&job.dir).unwrap_err().contains("t_end"));
        // Preparing again starts from nothing.
        job.prepare(&data, None, 1.0).unwrap();
        assert!(!job.work_walk().exists() && !job.dir.join("source.mo").exists());
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **The real writer, by hand**: both passes of Claude on a prepared job folder,
    /// checked with the GPUI window's `--check-walk`. Costs minutes and Claude usage, so
    /// it is ignored unless asked for:
    /// `HRW_REAL_WALK_JOB=<job folder> cargo test -p hrw --lib real_writer -- --ignored`
    /// (with `hrw/gpui` built, `cargo build` there).
    ///
    /// **Without `HRW_REAL_WALK_JOB` it says so and returns.** It is a manual tool, and it
    /// panicked when the ignored set was run as a whole (rebase step 3c, 2026-12-23),
    /// which made that survey of what a release repaired report a failure that was not one.
    #[test]
    #[ignore = "manual: runs Claude on a job folder named by HRW_REAL_WALK_JOB"]
    fn real_writer() {
        let Some(dir) = std::env::var_os("HRW_REAL_WALK_JOB").map(PathBuf::from) else {
            eprintln!("real_writer: HRW_REAL_WALK_JOB is not set, so nothing was run");
            return;
        };
        let model = dir
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.rsplit_once('-'))
            .map_or("Model", |(m, _)| m)
            .to_owned();
        let job = Job {
            model,
            key: String::new(),
            dir,
            model_file: None,
            kind: WalkKind::Simulation,
            store_root: walks_store(Path::new(crate::bridge::BRIDGE_DIR)),
            unit_key: None,
            scenario: None,
        };
        let checker = Path::new(env!("CARGO_MANIFEST_DIR")).join("gpui/target/debug/hrw-gpui");
        let writer = find_writer().expect("a writer");
        let started = Instant::now();
        let written = write(&job, &writer, &checker);
        eprintln!("{:?} after {:?}", written, started.elapsed());
        assert!(written.is_ok());
    }

    /// The passes, run by a stand-in writer: `done.json` comes only after both, and a pass
    /// that leaves a walk failing the check is reported, never silently accepted.
    #[cfg(unix)]
    #[test]
    fn both_passes_must_leave_a_walk_that_checks() {
        use std::os::unix::fs::PermissionsExt;
        let bridge = std::env::temp_dir().join(format!("hrw-walk-pass-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        std::fs::create_dir_all(&bridge).unwrap();
        let data = serde_json::json!({
            "stages": [{ "key": "dae", "name": "DAE", "value": { "x": 1 } }],
            "simulation": { "simulated": false },
        });
        // `write` writes a good walk; `review` puts in the folder's `review-walk.json`.
        let stand = bridge.join("stand.sh");
        std::fs::write(
            &stand,
            "#!/bin/sh\n\
             if [ \"$1\" = write ]; then cp \"$2/write-walk.json\" \"$2/walk.json\"; \
             else cp \"$2/review-walk.json\" \"$2/walk.json\"; fi\n",
        )
        .unwrap();
        std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
        let writer = Writer::Stand(stand);
        let checker = Path::new("/bin/true");

        let good = Job::new(&bridge, "Good", None, 1.0, None);
        good.prepare(&data, None, 1.0).unwrap();
        let walk_at = |path: &str| {
            serde_json::json!({
                "title": "t", "stops": [{ "stage": "dae", "path": [path], "text": "x" }],
            })
            .to_string()
        };
        std::fs::write(good.dir.join("write-walk.json"), walk_at("x")).unwrap();
        std::fs::write(good.dir.join("review-walk.json"), walk_at("x")).unwrap();
        assert_eq!(write(&good, &writer, checker), Ok(good.walk_file()));
        assert!(good.done());
        // Published: the walk, done.json and what it is about, without the working files.
        let published = good.store_dir();
        assert!(published.join("done.json").is_file() && published.join("job.json").is_file());
        assert!(!published.join("report.json").exists() && !published.join("write.log").exists());
        assert!(good.dir.join("walk.draft.json").is_file());
        assert!(good.dir.join("write.log").is_file() && good.dir.join("review.log").is_file());

        let bad = Job::new(&bridge, "Bad", None, 1.0, None);
        bad.prepare(&data, None, 1.0).unwrap();
        std::fs::write(bad.dir.join("write-walk.json"), walk_at("x")).unwrap();
        std::fs::write(bad.dir.join("review-walk.json"), walk_at("nowhere")).unwrap();
        let problem = write(&bad, &writer, checker).unwrap_err();
        assert!(
            problem.contains("after the review pass") && problem.contains("does not resolve"),
            "{problem}"
        );
        assert!(!bad.done());
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **A walk written again revises the old one and replaces it only when it is finished**
    /// (Doug, 2026-12-23): it is written beside it, with the old walk carried forward to
    /// revise, and the old walk stays listed until the new one is published. Must-fire: a
    /// rewrite with nothing to revise is told nothing.
    #[test]
    fn a_walk_written_again_revises_the_old_and_replaces_it_when_done() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let text = "model M Real x; end M;";
        let job = Job::model_walk(&bridge, "M", Some(text));
        let finish = |job: &Job, title: &str| {
            let walk = serde_json::json!({ "title": title, "stops": [] });
            std::fs::write(job.work_walk(), walk.to_string()).unwrap();
            std::fs::write(job.dir.join("done.json"), "{}").unwrap();
        };
        job.prepare(&serde_json::json!({}), Some(text), 0.0)
            .unwrap();
        finish(&job, "The first");
        job.publish().unwrap();

        let staged = job.staged();
        assert_eq!(staged.key, job.key);
        assert_eq!(
            staged.store_dir(),
            job.store_dir(),
            "a rewrite publishes in place"
        );
        assert!(staged.dir.to_string_lossy().ends_with(".next"));
        staged
            .prepare(&serde_json::json!({}), Some(text), 0.0)
            .unwrap();
        let checker = Path::new("/bin/true");
        let told = Pass::Write.prompt(&staged, checker);
        assert!(!told.contains(PREVIOUS), "{told}");
        job.carry_forward(&staged).unwrap();
        assert!(
            staged.dir.join(PREVIOUS).is_file(),
            "the old walk, to revise"
        );
        let prompt = Pass::Write.prompt(&staged, checker);
        assert!(prompt.contains("Writing a walk again"), "{prompt}");
        // The review checks the walk against the run; what it replaced is no concern of it.
        assert!(!Pass::Review.prompt(&staged, checker).contains(PREVIOUS));
        finish(&staged, "The second");
        let titles = |bridge: &Path| -> Vec<String> {
            written_walks(bridge, "M", Some(text), None)
                .into_iter()
                .map(|w| w.title)
                .collect()
        };
        assert_eq!(
            titles(&bridge),
            ["The first"],
            "the old walk, until the new is published"
        );
        staged.publish().unwrap();
        assert_eq!(job.replace_with(&staged), Ok(job.walk_file()));
        assert_eq!(titles(&bridge), ["The second"]);
        assert!(!staged.dir.exists() && job.dir.join(PREVIOUS).is_file());
        // The job folder reads back as the same job, to revise from the conversation.
        assert_eq!(Job::from_dir(&bridge, &job.dir), Ok(job.clone()));
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **A walk revised from the conversation is reviewed, checked and published** (Doug,
    /// 2026-12-24), by a stand-in reviewer here; one that does not check is refused before
    /// any review is spent on it, and the committed walk is left as it was.
    #[cfg(unix)]
    #[test]
    fn a_walk_revised_from_the_conversation_is_reviewed_and_published() {
        use std::os::unix::fs::PermissionsExt;
        let bridge = std::env::temp_dir().join(format!("hrw-walk-revise-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        std::fs::create_dir_all(&bridge).unwrap();
        let stand = bridge.join("stand.sh");
        // The reviewer leaves the walk as it found it.
        std::fs::write(&stand, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
        let writer = Writer::Stand(stand);
        let data = serde_json::json!({
            "stages": [{ "key": "dae", "name": "DAE", "value": { "x": 1 } }],
            "simulation": { "simulated": false },
        });
        let job = Job::new(&bridge, "Rev", None, 1.0, None);
        job.prepare(&data, None, 1.0).unwrap();
        let walk_at = |path: &str, title: &str| {
            serde_json::json!({
                "title": title, "stops": [{ "stage": "dae", "path": [path], "text": "x" }],
            })
            .to_string()
        };
        std::fs::write(job.work_walk(), walk_at("x", "First")).unwrap();
        std::fs::write(job.dir.join("done.json"), "{}").unwrap();
        job.publish().unwrap();
        // Revised in the conversation, wrongly: refused, the committed walk unchanged.
        std::fs::write(job.work_walk(), walk_at("nowhere", "Revised")).unwrap();
        let refused = review_and_publish(&job, &writer, Path::new("/bin/true")).unwrap_err();
        assert!(refused.contains("does not check"), "{refused}");
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "First");
        // Revised rightly: reviewed and published.
        std::fs::write(job.work_walk(), walk_at("x", "Revised")).unwrap();
        assert_eq!(
            review_and_publish(&job, &writer, Path::new("/bin/true")),
            Ok(job.walk_file())
        );
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "Revised");
        assert!(job.dir.join("review.log").is_file() && job.done());
        // A reviewer whose corrections were refused has not reviewed the walk, whatever it
        // exits with, and the walk checks all the same: said, and nothing is published.
        let blocked = bridge.join("blocked.sh");
        std::fs::write(
            &blocked,
            "#!/bin/sh\necho '{\"type\":\"result\",\"result\":\"x\",\"permission_denials\":\
             [{\"tool_name\":\"Edit\",\"tool_input\":{\"file_path\":\"/j/walk.json\"}}]}'\n",
        )
        .unwrap();
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(job.work_walk(), walk_at("x", "Blocked")).unwrap();
        let refused =
            review_and_publish(&job, &Writer::Stand(blocked), Path::new("/bin/true")).unwrap_err();
        assert!(refused.contains("not allowed to make 1"), "{refused}");
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "Revised");
        // Revised as a draft: the live walk while it is there, kept when it is refused, and
        // gone once it is the published one.
        let draft = job.dir.join(DRAFT);
        assert_eq!(live_file(&bridge, &job.walk_file()), job.walk_file());
        std::fs::write(&draft, walk_at("nowhere", "Drafted")).unwrap();
        assert_eq!(live_file(&bridge, &job.walk_file()), draft);
        assert!(review_and_publish(&job, &writer, Path::new("/bin/true")).is_err());
        assert!(draft.is_file(), "a refused draft is kept");
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "Revised");
        std::fs::write(&draft, walk_at("x", "Drafted")).unwrap();
        review_and_publish(&job, &writer, Path::new("/bin/true")).unwrap();
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "Drafted");
        assert_eq!(live_file(&bridge, &job.walk_file()), job.walk_file());
        // A draft edited again while its review runs is still a draft afterwards.
        std::fs::write(&draft, walk_at("x", "Reviewed")).unwrap();
        let later = bridge.join("later.sh");
        std::fs::write(
            &later,
            format!(
                "#!/bin/sh\necho '{}' > '{}'\n",
                walk_at("x", "Later"),
                draft.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&later, std::fs::Permissions::from_mode(0o755)).unwrap();
        review_and_publish(&job, &Writer::Stand(later), Path::new("/bin/true")).unwrap();
        assert_eq!(read_walk(&job.walk_file()).unwrap().title, "Reviewed");
        assert_eq!(read_walk(&draft).unwrap().title, "Later");
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **Every committed walk is whole and reads** (Doug, 2026-12-23: walks are HRW's data,
    /// kept in `hrw/walks/`). Each walk folder, at `<project>/<Model>/<walk>/`, has its walk
    /// (which parses as a walk), the text it was written for, `done.json`, and a `job.json`
    /// naming the model it sits under and no machine's paths, and its prerequisites cite only
    /// verified readings (`prerequisites::resolve`). Read only: it opens the repository's
    /// walks and writes nothing. Checking each walk against a compile is the window's, when
    /// it opens one.
    #[test]
    fn every_committed_walk_is_whole_and_reads() {
        let root = Path::new(crate::manifest_path!("walks"));
        let mut walks = 0;
        for project in std::fs::read_dir(root).into_iter().flatten().flatten() {
            for model in std::fs::read_dir(project.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                for walk in std::fs::read_dir(model.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                {
                    let dir = walk.path();
                    // The model's contents lie beside its walks (`contents`).
                    if dir.ends_with(crate::contents::FILE) {
                        continue;
                    }
                    let at = dir.display();
                    for name in ["walk.json", "source.mo", "done.json", "job.json"] {
                        assert!(dir.join(name).is_file(), "{at}: no {name}");
                    }
                    let read =
                        read_walk(&dir.join("walk.json")).unwrap_or_else(|e| panic!("{at}: {e}"));
                    // Its prerequisites cite only verified readings: checkable with no
                    // compile, so checked here rather than left to the window.
                    if let Err(problems) = crate::prerequisites::resolve(&read.prerequisites) {
                        panic!("{at}: {problems:?}");
                    }
                    let job: serde_json::Value = serde_json::from_str(
                        &std::fs::read_to_string(dir.join("job.json")).unwrap(),
                    )
                    .unwrap_or_else(|e| panic!("{at}: job.json: {e}"));
                    assert_eq!(
                        job["model"].as_str(),
                        model.file_name().to_str(),
                        "{at}: filed under another model"
                    );
                    assert!(
                        job.get("model_file").is_none() && job.get("project").is_none(),
                        "{at}: job.json carries a machine's paths"
                    );
                    walks += 1;
                }
            }
        }
        assert!(
            walks > 0,
            "no committed walks were found under {}",
            root.display()
        );
    }

    /// **A pass's usage is recorded, and the walk says what it used** (2026-12-25). The
    /// JSON here is the shape Claude Code's `--output-format json` printed that day, cut to
    /// the fields read. The reply goes back into the log as text; both passes land in one
    /// file; the summary adds them up. A log that is not that JSON (a stand-in writer) is
    /// left alone and records nothing, so no summary claims a cost nobody measured.
    #[test]
    fn a_passs_tokens_and_cost_are_recorded_and_summed() {
        let dir = std::env::temp_dir().join(format!("hrw-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |result: &str, input: u64, cached: u64, out: u64, cost: f64| {
            serde_json::json!({
                "type": "result", "subtype": "success", "result": result,
                "num_turns": 9, "duration_ms": 120_000, "total_cost_usd": cost,
                "usage": {
                    "input_tokens": input, "cache_creation_input_tokens": 1_000,
                    "cache_read_input_tokens": cached, "output_tokens": out,
                },
                "modelUsage": { "claude-opus-5-6": {} },
            })
            .to_string()
        };
        let write_log = dir.join("write.log");
        std::fs::write(
            &write_log,
            run("The walk is written.", 10, 200_000, 9_000, 1.25),
        )
        .unwrap();
        record_usage(Pass::Write, &dir, &write_log);
        let review_log = dir.join("review.log");
        std::fs::write(
            &review_log,
            run("Two sentences hedged.", 5, 100_000, 3_000, 0.5),
        )
        .unwrap();
        record_usage(Pass::Review, &dir, &review_log);

        assert_eq!(
            std::fs::read_to_string(&write_log).unwrap(),
            "The walk is written.\n",
            "the log keeps the reply, as text"
        );
        let usage: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(USAGE_FILE)).unwrap()).unwrap();
        assert_eq!(usage["write"]["output_tokens"], 9_000);
        assert_eq!(usage["review"]["model"], "claude-opus-5-6");
        let summary = usage_summary(&dir).expect("a recorded walk says what it used");
        assert_eq!(
            summary,
            "Writing it used 302,015 tokens in (300,000 of them cached reads) and 12,000 out, \
             over 2 passes and 4.0 minutes; Claude Code estimates $1.75 at list price."
        );

        // A stand-in's log is not Claude Code's JSON: nothing recorded, nothing claimed.
        let quiet = dir.join("quiet");
        std::fs::create_dir_all(&quiet).unwrap();
        let stand_log = quiet.join("write.log");
        std::fs::write(&stand_log, "wrote walk.json\n").unwrap();
        record_usage(Pass::Write, &quiet, &stand_log);
        assert_eq!(
            std::fs::read_to_string(&stand_log).unwrap(),
            "wrote walk.json\n"
        );
        assert_eq!(usage_summary(&quiet), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
