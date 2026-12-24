//! **Walks Claude writes for the window, on request** (Doug, 2026-12-18).
//!
//! The GPUI window's walk chooser asks for a walk through the model (*Write a model walk*),
//! or through the model and run on screen (*Write a walk for the run*). Nobody types a
//! question and nobody chooses a file: the window
//! saves what the walk is to be about in a **job folder**, starts a separate Claude in the
//! background, and opens the walk when it is ready. Walk files are this module's business,
//! not Doug's.
//!
//! A job folder, under `.hrw-bridge/walks/written/<Model>-<key>/` (a model walk's,
//! `<Model>-model-<key>/`), holds:
//!
//! - `report.json` — the report's data (`compile_report::page_data`), run included: the
//!   one source the walk is written from and checked against;
//! - `source.mo` — the model's text, when the window has it;
//! - `job.json` — the model's name, the stop time and the key;
//! - `walk.json` — the walk, once written; `walk.draft.json`, the writer's own before the
//!   review;
//! - `write.log`, `review.log` — what each pass said;
//! - `done.json` — written last, when the walk passed the review and the check;
//! - `questions.md` — Doug's questions about the walk, recorded in the chat ([`QUESTIONS`]).
//!
//! A walk written again is written beside its folder, in `<folder>.next`, and replaces it
//! only once it has passed ([`Job::staged`], [`Job::replace_with`]).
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

/// **Doug's questions about a walk**, in its job folder: each one asked in the chat, under
/// the stop it was asked at, with what the answer said (Doug, 2026-12-23: walks should get
/// better from the questions asked about them). *Write it again* hands them to the writer.
/// The form is the guide's section *Questions asked about a walk*.
pub const QUESTIONS: &str = "questions.md";

/// The questions file beside a walk.
pub fn questions_file(walk_file: &Path) -> PathBuf {
    walk_file.with_file_name(QUESTIONS)
}

/// How many questions are recorded about the walk in `walk_file`: one `## ` heading each.
pub fn question_count(walk_file: &Path) -> usize {
    std::fs::read_to_string(questions_file(walk_file))
        .map(|text| text.lines().filter(|line| line.starts_with("## ")).count())
        .unwrap_or(0)
}

/// `, answering 3 questions`: what *Write it again* adds to its words when questions are
/// recorded about the walk, so it is seen that the next version will answer them.
pub fn answering(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => ", answering 1 question".to_owned(),
        n => format!(", answering {n} questions"),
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
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // A separator, so ("ab", "c") and ("a", "bc") differ.
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    eat(model.as_bytes());
    eat(source_text.unwrap_or_default().as_bytes());
    eat(&t_end.to_bits().to_le_bytes());
    eat(&tolerance.map_or(u64::MAX, f64::to_bits).to_le_bytes());
    format!("{hash:016x}")
}

/// **What a walk is about** (Doug, 2026-12-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkKind {
    /// What happened in one run: the curves, the events, the solver.
    Simulation,
    /// What the model says, why, and where each part comes from: its structure, its
    /// equations, its parameters and their sources, its assumptions. Needs no run.
    Model,
}

impl WalkKind {
    /// As `job.json` records it.
    pub fn word(self) -> &'static str {
        match self {
            WalkKind::Simulation => "simulation",
            WalkKind::Model => "model",
        }
    }

    /// **How a walk of this kind is named where walks are chosen** (Doug, 2026-12-23):
    /// *Model* or *Run*, before its title, on the page and in the window alike.
    pub fn label(self) -> &'static str {
        match self {
            WalkKind::Simulation => "Run",
            WalkKind::Model => "Model",
        }
    }

    fn from_word(word: &str) -> Self {
        if word == "model" {
            WalkKind::Model
        } else {
            WalkKind::Simulation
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
        }
    }

    /// The same job, for the model in `file`.
    pub fn of_file(mut self, file: &Path) -> Self {
        self.model_file = Some(file.to_path_buf());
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

    pub fn walk_file(&self) -> PathBuf {
        self.dir.join("walk.json")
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

    /// **Carry the questions asked about this job's walk to `staged`**, prepared already,
    /// so the walk written again answers them and keeps them for the next time.
    pub fn carry_questions(&self, staged: &Job) -> Result<(), String> {
        let from = self.dir.join(QUESTIONS);
        if !from.is_file() {
            return Ok(());
        }
        std::fs::copy(&from, staged.dir.join(QUESTIONS))
            .map(|_| ())
            .map_err(|e| format!("carry the questions: {e}"))
    }

    /// **Put a finished `staged` walk in this job's place**, the old one removed, and return
    /// the walk's file.
    ///
    /// The questions are carried again first: one asked about the old walk while the new
    /// one was written (minutes) was appended to the old folder's file, which is a
    /// superset of the copy taken at the start. And the old folder is moved aside, not
    /// removed, until the new one is in place, so a rename that fails loses neither walk.
    pub fn replace_with(&self, staged: &Job) -> Result<PathBuf, String> {
        self.carry_questions(staged)?;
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

    /// Whether the walk was written, reviewed and checked: `done.json` is written last.
    pub fn done(&self) -> bool {
        self.dir.join("done.json").is_file() && self.walk_file().is_file()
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
    /// Written for this model's source as it was before an edit.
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
                "Written for an earlier version of this model's source: some statements may \
                 no longer hold. Write it again from the walk chooser to get a current one.",
            ),
            _ => None,
        }
    }
}

/// [`Fit`] of the walk in `walk_file` to the model `model`, whose source is `source_text`.
pub fn fit(walk_file: &Path, model: &str, source_text: Option<&str>) -> Fit {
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
    match (std::fs::read_to_string(dir.join("source.mo")), source_text) {
        (Ok(then), Some(now)) if then != now => Fit::EditedSince,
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
    pub current: bool,
}

/// **The finished walks written for `model`** under the bridge folder: every job folder
/// whose `job.json` names the model and which is done (`done.json`), model walks first,
/// then the newest. `source_text` is the model's text now, to tell a current walk from one
/// written before an edit ([`fit`]).
pub fn written_walks(bridge: &Path, model: &str, source_text: Option<&str>) -> Vec<WrittenWalk> {
    let root = bridge.join("walks").join(WRITTEN);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, WrittenWalk)> = entries
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            // A walk being written again, or an old one moved aside to be replaced.
            let name = dir.to_string_lossy();
            if name.ends_with(NEXT) || name.ends_with(".old") {
                return None;
            }
            let job: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(dir.join("job.json")).ok()?).ok()?;
            if job["model"].as_str() != Some(model) || !dir.join("done.json").is_file() {
                return None;
            }
            let file = dir.join("walk.json");
            let walk = read_walk(&file).ok()?;
            let when = std::fs::metadata(dir.join("done.json"))
                .and_then(|m| m.modified())
                .ok()?;
            let kind = WalkKind::from_word(job["kind"].as_str().unwrap_or_default());
            let current = fit(&file, model, source_text) == Fit::Fits;
            let walk = WrittenWalk {
                file,
                kind,
                title: walk.title,
                t_end: (kind == WalkKind::Simulation)
                    .then(|| job["t_end"].as_f64())
                    .flatten(),
                current,
            };
            Some((when, walk))
        })
        .collect();
    found.sort_by(|(a_when, a), (b_when, b)| {
        (a.kind != WalkKind::Model)
            .cmp(&(b.kind != WalkKind::Model))
            .then(b_when.cmp(a_when))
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

/// What the window says above a run's walk opened on a run with another stop time: its
/// numbers are read from the run on screen, its sentences describe the other.
pub fn other_run_warning(written_for: f64, on_screen: f64) -> String {
    format!(
        "Written about the run to t = {written_for} s, and the run on screen is to t = \
         {on_screen} s: its numbers are this run's, and its sentences may not fit it. Run to \
         t = {written_for} s to see the run it describes."
    )
}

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
        // Doug's questions about the walk this one replaces, when there are any.
        let questions = if job.dir.join(QUESTIONS).is_file() {
            format!(
                " {dir}/{QUESTIONS} holds Doug's questions about the walk this one replaces, \
                 each under the stop it was asked at: follow the guide's section *Questions \
                 asked about a walk*."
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
                 {project}{questions} Write the walk to {dir}/walk.json and run `{check}` until it \
                 passes. Change no other file. End with one line saying what the walk is about."
            ),
            (Pass::Write, WalkKind::Simulation) => format!(
                "Write a walk-through for the run in the job folder {dir}, following {guide} \
                 (read it first, all of it).{project}{questions} Write the walk to \
                 {dir}/walk.json and run \
                 `{check}` until it passes. Change no other file. End with one line saying \
                 what the walk is about."
            ),
            (Pass::Review, _) => format!(
                "Review the walk-through {dir}/walk.json, following the section *The review \
                 pass* of {guide} (read the whole guide first).{project}{questions} Check every \
                 sentence \
                 against {dir}/report.json and {dir}/source.mo, and every story against the \
                 files its `from` names; remove or hedge whatever they do not show. Then run \
                 `{check}` until it passes. Change no other file. End with one line per \
                 sentence you changed, saying why."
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
/// checked; `done.json` is written only when both passed. `checker` is an executable that
/// takes `--check-walk <job folder>` (the GPUI window's own). Blocks for minutes: call it
/// off the window's thread.
pub fn write(job: &Job, writer: &Writer, checker: &Path) -> Result<PathBuf, String> {
    run_pass(Pass::Write, job, writer, checker)?;
    let walk = job.walk_file();
    let draft = job.dir.join("walk.draft.json");
    std::fs::copy(&walk, &draft).map_err(|e| format!("keep the draft: {e}"))?;
    run_pass(Pass::Review, job, writer, checker)?;
    let done = serde_json::json!({ "reviewed": true });
    std::fs::write(job.dir.join("done.json"), done.to_string())
        .map_err(|e| format!("write done.json: {e}"))?;
    Ok(walk)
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
            fit(&walk, "Night", Some("model Night end Night;")),
            Fit::Fits
        );
        let other = fit(&walk, "Day", Some("model Day end Day;"));
        assert_eq!(
            other,
            Fit::OtherModel {
                written_for: "Night".into()
            }
        );
        assert!(other.refusal("Day").is_some_and(|r| r.contains("`Night`")));
        let edited = fit(&walk, "Night", Some("model Night Real x; end Night;"));
        assert_eq!(edited, Fit::EditedSince);
        assert!(edited.warning().is_some() && edited.refusal("Night").is_none());
        // A hand-written walk, with no job folder around it, is not judged.
        let loose = std::env::temp_dir()
            .join("hrw-no-such-folder")
            .join("walk.json");
        assert_eq!(fit(&loose, "Night", None), Fit::Unknown);
        let _ = std::fs::remove_dir_all(&dir);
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
            std::fs::write(job.walk_file(), walk(title)).unwrap();
            std::fs::write(job.dir.join("done.json"), "{}").unwrap();
        }
        let unfinished = Job::new(&bridge, "Night", Some(text), 2.0, None);
        unfinished.prepare(&data, Some(text), 2.0).unwrap();
        let other = Job::new(&bridge, "Day", Some("model Day end Day;"), 50.0, None);
        other.prepare(&data, None, 50.0).unwrap();
        std::fs::write(other.walk_file(), walk("Day")).unwrap();
        std::fs::write(other.dir.join("done.json"), "{}").unwrap();

        let listed = written_walks(&bridge, "Night", Some(text));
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
        let edited = written_walks(&bridge, "Night", Some("model Night Real x; end Night;"));
        assert!(
            edited.iter().all(|w| !w.current),
            "written for the old text"
        );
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
            std::fs::write(job.walk_file(), walk.to_string()).unwrap();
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
        assert!(!job.walk_file().exists() && !job.dir.join("source.mo").exists());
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

    /// **A walk written again replaces the old one only when it is finished** (Doug,
    /// 2026-12-23): it is written beside it, listed nowhere meanwhile, and put in its place
    /// at the end. Must-fire: while it is written, the old walk is the one listed.
    #[test]
    fn a_walk_written_again_replaces_the_old_only_when_done() {
        let bridge = std::env::temp_dir().join(format!("hrw-walk-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let text = "model M Real x; end M;";
        let job = Job::model_walk(&bridge, "M", Some(text));
        let finish = |job: &Job, title: &str| {
            job.prepare(&serde_json::json!({}), Some(text), 0.0)
                .unwrap();
            let walk = serde_json::json!({ "title": title, "stops": [] });
            std::fs::write(job.walk_file(), walk.to_string()).unwrap();
            std::fs::write(job.dir.join("done.json"), "{}").unwrap();
        };
        finish(&job, "The first");
        // Doug's questions about the first walk (Doug, 2026-12-23).
        std::fs::write(
            questions_file(&job.walk_file()),
            "## Stop 1\n**Asked:** why?\n\n## Before stop 1\n**Asked:** what?\n",
        )
        .unwrap();
        assert_eq!(question_count(&job.walk_file()), 2);
        assert_eq!(answering(2), ", answering 2 questions");
        assert_eq!(answering(1), ", answering 1 question");
        assert_eq!(answering(0), "");
        let staged = job.staged();
        assert_eq!(staged.key, job.key);
        assert!(staged.dir.to_string_lossy().ends_with(".next"));
        finish(&staged, "The second");
        // Carried to the walk written again, whose writer and reviewer are told of them;
        // a walk with none is told nothing.
        let checker = Path::new("/bin/true");
        assert!(!Pass::Write.prompt(&staged, checker).contains(QUESTIONS));
        job.carry_questions(&staged).unwrap();
        for pass in [Pass::Write, Pass::Review] {
            let prompt = pass.prompt(&staged, checker);
            assert!(prompt.contains("Questions asked about a walk"), "{prompt}");
        }
        let titles = |bridge: &Path| -> Vec<String> {
            written_walks(bridge, "M", Some(text))
                .into_iter()
                .map(|w| w.title)
                .collect()
        };
        assert_eq!(titles(&bridge), ["The first"]);
        // A question asked about the old walk while the new one was written (sweep,
        // 2026-12-23: it was lost when the old folder was removed).
        let asked_meanwhile = std::fs::read_to_string(questions_file(&job.walk_file())).unwrap()
            + "\n## Stop 2\n**Asked:** and this?\n";
        std::fs::write(questions_file(&job.walk_file()), asked_meanwhile).unwrap();
        assert_eq!(job.replace_with(&staged), Ok(job.walk_file()));
        assert_eq!(titles(&bridge), ["The second"]);
        assert!(!staged.dir.exists());
        assert_eq!(
            question_count(&job.walk_file()),
            3,
            "kept, with the one asked meanwhile"
        );
        let _ = std::fs::remove_dir_all(&bridge);
    }
}
