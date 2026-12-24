//! **Parse's Summary: a table of statistics, then an account of the stage for this
//! model** (Doug, 2026-12-24; the template is `docs/stage-narratives/parse.md`).
//!
//! Two halves, kept apart so the facts can be checked without the prose:
//!
//! - [`ParseFacts`] is what the worker read from Rumoca's session as the compile ran:
//!   every file Parse covered (the opened file and its compile unit), each file's tree
//!   counted, whether Rumoca really parsed it on this compile, and the libraries the
//!   session held. Nothing here parses anything; it reads the trees the session made.
//! - [`ParseView`] turns those facts into the table and the narrative. The narrative
//!   is the template's fixed text with the facts filled in, and its links to Rumoca's
//!   source are found **by name at build time** ([`CODE`]), so a rebase that moves a
//!   function moves the link with it, and one that removes it fails
//!   `every_code_link_resolves`.
//!
//! The report and the window both draw [`ParseView::to_json`] and compute nothing.

use std::path::{Path, PathBuf};

use rumoca_ir_ast::{ClassDef, StoredDefinition};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What Parse did on one compile, as the worker observed it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParseFacts {
    /// The library roots the session held (`WorkerState::load_libraries`).
    pub libraries: Vec<String>,
    /// How many library files those roots loaded into the session.
    pub library_documents: usize,
    /// How each root's trees were got, in `libraries`' order: from Rumoca's on-disk cache,
    /// parsed, or reused from HRW's own memo (`worker::parsed_source_root`).
    #[serde(default)]
    pub library_loads: Vec<LibraryLoad>,
    /// A library model, asked for by name: its file was parsed with its library, so
    /// nothing was parsed for this compile.
    pub library_model: bool,
    /// Every file Parse covered, the opened file first.
    pub files: Vec<FileFacts>,
}

/// **How a library root's trees were got** when HRW loaded it (2026-12-24: the Summary
/// had to say it could not tell). The first three are Rumoca's own word
/// (`SourceRootCacheStatus`); the last is HRW's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryLoad {
    /// Rumoca found the trees in its on-disk cache and parsed nothing (`Hit`).
    FromCache,
    /// The cache held no current trees, so Rumoca parsed the files (`Miss`).
    Parsed,
    /// Rumoca's cache was turned off, so it parsed the files (`Disabled`).
    CacheDisabled,
    /// HRW had loaded the same root earlier in this process and reused those trees,
    /// asking Rumoca for nothing.
    Memo,
}

impl LibraryLoad {
    /// The words for it, after "its trees were".
    fn words(self) -> &'static str {
        match self {
            LibraryLoad::FromCache => "read from Rumoca's on-disk cache, without parsing",
            LibraryLoad::Parsed => "parsed, as Rumoca's on-disk cache held none for them",
            LibraryLoad::CacheDisabled => "parsed, with Rumoca's on-disk cache turned off",
            LibraryLoad::Memo => {
                "reused from an earlier load in this run of HRW, which asked Rumoca for nothing"
            }
        }
    }
}

/// One file Parse covered.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FileFacts {
    pub path: String,
    /// The file that was opened, rather than one of its compile unit.
    pub opened: bool,
    /// Whether `Session::update_document` parsed it on this compile. It does not when
    /// the session already holds the same text (an earlier compile's), and keeps that
    /// tree. Read from the session's revision, which a parse advances.
    pub parsed_now: bool,
    /// How long that `update_document` call took, in microseconds, when HRW made it.
    pub update_micros: Option<u64>,
    /// The text the session holds for the file, which the tree's spans point into.
    pub bytes: usize,
    pub lines: usize,
    /// That text's fingerprint (`walk_writer::fingerprint`), from which a walk tells
    /// that a file of its compile unit has changed since it was written
    /// (`walk_writer::unit_key`).
    #[serde(default)]
    pub fingerprint: String,
    /// The session's text differs from the file's: Rumoca rewrote an extension
    /// construct before parsing (`expanded_document_source`).
    pub expanded: bool,
    /// Rumoca's parse errors for the file.
    pub errors: usize,
    /// Only a recovered, best-effort tree stands for the file (it had errors).
    pub recovered_only: bool,
    pub counts: TreeCounts,
    /// The top-level classes, as `(keyword, name)`: `("model", "Night")`.
    pub top_classes: Vec<(String, String)>,
    /// Every distinct type name the file's declarations and `extends` clauses use, as
    /// written. Parse records these as names; Resolve finds what each one names.
    pub type_names: Vec<String>,
    /// The first component of the file's first top-level class, as `(type, name)`:
    /// the narrative's example of a name Parse leaves unresolved.
    pub first_component: Option<(String, String)>,
    /// The file's tree, as the session holds it: the Parse stage's for the opened file,
    /// and the only view of the others' (`unit_tree`).
    #[serde(default)]
    pub tree: Value,
    /// What the parser did with the file, token by token and rule by rule
    /// (`rumoca_phase_parse::parse_trace`), for the token and derivation diagrams;
    /// `None` for a library model's file, parsed with its library.
    #[serde(skip)]
    pub trace: Option<std::sync::Arc<rumoca_phase_parse::parse_trace::ParseTrace>>,
}

/// What a file's tree holds, counted over every class in it, nested ones included.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeCounts {
    pub classes: usize,
    pub components: usize,
    pub equations: usize,
    pub initial_equations: usize,
    pub algorithm_sections: usize,
    pub extends: usize,
    pub imports: usize,
}

impl TreeCounts {
    /// Count one Parse tree.
    pub fn of(tree: &StoredDefinition) -> Self {
        let mut counts = Self::default();
        for class in tree.classes.values() {
            counts.add(class);
        }
        counts
    }

    fn add(&mut self, class: &ClassDef) {
        self.classes += 1;
        self.components += class.components.len();
        self.equations += class.equations.len();
        self.initial_equations += class.initial_equations.len();
        self.algorithm_sections += class.algorithms.len() + class.initial_algorithms.len();
        self.extends += class.extends.len();
        self.imports += class.imports.len();
        for nested in class.classes.values() {
            self.add(nested);
        }
    }
}

impl FileFacts {
    /// The facts a tree gives on its own; the caller fills in what the session says.
    pub fn from_tree(path: &str, tree: &StoredDefinition) -> Self {
        let mut names = std::collections::BTreeSet::new();
        for class in tree.classes.values() {
            type_names(class, &mut names);
        }
        let first_component = tree.classes.values().next().and_then(|class| {
            class
                .components
                .values()
                .next()
                .map(|c| (c.type_name.to_string(), c.name.clone()))
        });
        Self {
            path: path.to_owned(),
            counts: TreeCounts::of(tree),
            top_classes: tree
                .classes
                .values()
                .map(|c| (c.class_type_token.text.to_string(), c.name.text.to_string()))
                .collect(),
            type_names: names.into_iter().collect(),
            first_component,
            ..Self::default()
        }
    }

    /// The file's name, for headings.
    pub fn name(&self) -> String {
        Path::new(&self.path)
            .file_name()
            .map_or_else(|| self.path.clone(), |n| n.to_string_lossy().into_owned())
    }
}

/// The type names one class and its nested classes use.
fn type_names(class: &ClassDef, into: &mut std::collections::BTreeSet<String>) {
    for component in class.components.values() {
        into.insert(component.type_name.to_string());
    }
    for extend in &class.extends {
        into.insert(extend.base_name.to_string());
    }
    for nested in class.classes.values() {
        type_names(nested, into);
    }
}

/// The places in Rumoca and HRW the narrative links to: `(key, file from the
/// repository root, text that starts the line)`. The line is found when the page is
/// built, never written down. `None` links the file itself.
pub const CODE: &[(&str, &str, Option<&str>)] = &[
    (
        "load_libraries",
        "hrw/src/worker.rs",
        Some("pub fn load_libraries("),
    ),
    (
        "parse_source_root_with_cache",
        "crates/rumoca-compile/src/source_root_cache.rs",
        Some("pub fn parse_source_root_with_cache("),
    ),
    (
        "register_specimen",
        "hrw/src/worker.rs",
        Some("fn register_specimen("),
    ),
    (
        "collect_compile_unit_source_files",
        "crates/rumoca-compile/src/package_layout.rs",
        Some("pub fn collect_compile_unit_source_files("),
    ),
    (
        "update_document",
        "crates/rumoca-compile/src/session/session_impl.rs",
        Some("pub fn update_document("),
    ),
    (
        "expanded_document_source",
        "crates/rumoca-compile/src/parse.rs",
        Some("pub(crate) fn expanded_document_source<"),
    ),
    (
        "modelica.par",
        "crates/rumoca-phase-parse/src/modelica.par",
        None,
    ),
    (
        "parse_to_syntax",
        "crates/rumoca-phase-parse/src/lib.rs",
        Some("pub fn parse_to_syntax("),
    ),
    (
        "StoredDefinition",
        "crates/rumoca-ir-ast/src/nodes.rs",
        Some("pub struct StoredDefinition"),
    ),
];

/// The repository this HRW was built from: its sources are the ones the links open.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Where a [`CODE`] key points: the file, and the 1-based line its text starts, or
/// `None` when the file or the text is not there.
pub fn locate(key: &str) -> Option<(PathBuf, Option<usize>)> {
    let (_, file, anchor) = CODE.iter().find(|(k, ..)| *k == key)?;
    let path = repo_root().join(file);
    let Some(anchor) = anchor else {
        return path.is_file().then_some((path, None));
    };
    let text = std::fs::read_to_string(&path).ok()?;
    let line = text
        .lines()
        .position(|l| l.trim_start().starts_with(anchor))?;
    Some((path, Some(line + 1)))
}

/// **What a link's path is relative to.** A report page is shared, so it holds no
/// absolute path (Doug, 2026-12-23): a link names a base and a path under it, and each
/// surface resolves it on its own machine ([`resolve`]; the extension's `openFileTarget`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The repository HRW was built from: Rumoca's and HRW's sources.
    Repo,
    /// The opened model's folder: the files of its compile unit.
    Model,
}

impl Base {
    pub fn name(self) -> &'static str {
        match self {
            Base::Repo => "repo",
            Base::Model => "model",
        }
    }

    fn named(name: &str) -> Option<Self> {
        match name {
            "repo" => Some(Base::Repo),
            "model" => Some(Base::Model),
            _ => None,
        }
    }
}

/// A link to a file, as the Markdown form writes it: `<repo:crates/x/src/lib.rs#L12>`,
/// the angle brackets so a path with a space survives. Not `hrw://`: it is not a place
/// in HRW.
pub fn link_target(base: Base, path: &str, line: Option<usize>) -> String {
    match line {
        Some(n) => format!("<{}:{path}#L{n}>", base.name()),
        None => format!("<{}:{path}>", base.name()),
    }
}

/// The base, path and line a clicked [`link_target`] names (the brackets are gone by
/// then), or `None` for any other link.
pub fn link_source(target: &str) -> Option<(Base, String, Option<usize>)> {
    let target = target.trim_start_matches('<').trim_end_matches('>');
    let (base, rest) = target.split_once(':')?;
    let base = Base::named(base)?;
    let (path, line) = match rest.rsplit_once("#L") {
        Some((path, n)) => (path, Some(n.parse().ok()?)),
        None => (rest, None),
    };
    Some((base, path.to_owned(), line))
}

/// **The file a link names, on this machine**: `path` under the repository or under the
/// folder of `model_file`, the opened model's file. `None` for a path that is absolute
/// or climbs out of its base with `..`.
pub fn resolve(base: Base, path: &str, model_file: &Path) -> Option<PathBuf> {
    let relative = Path::new(path);
    let plain = relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !plain {
        return None;
    }
    let root = match base {
        Base::Repo => repo_root(),
        Base::Model => model_file.parent()?.to_path_buf(),
    };
    Some(root.join(relative))
}

/// One run of a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub enum Span {
    Text(String),
    /// Emphasised: the paragraph's lead.
    Strong(String),
    /// A name from the code or the model, in a fixed-width face.
    Code(String),
    /// A file to open in VS Code, at a line when there is one: `path` under `base`.
    Link {
        label: String,
        base: Base,
        path: String,
        line: Option<usize>,
    },
}

impl Span {
    fn to_json(&self) -> Value {
        match self {
            Span::Text(s) => json!({ "text": s }),
            Span::Strong(s) => json!({ "strong": s }),
            Span::Code(s) => json!({ "code": s }),
            Span::Link {
                label,
                base,
                path,
                line,
            } => json!({ "link": label, "base": base.name(), "path": path, "line": line }),
        }
    }
}

/// A link to a [`CODE`] place, labelled with its key; plain code text if the place
/// cannot be found, so a moved function costs the link and never the sentence.
fn code(key: &str) -> Span {
    let file = CODE
        .iter()
        .find(|(k, ..)| *k == key)
        .map(|(_, file, _)| file);
    match (locate(key), file) {
        (Some((_, line)), Some(file)) => Span::Link {
            label: key.to_owned(),
            base: Base::Repo,
            path: (*file).to_owned(),
            line,
        },
        _ => Span::Code(key.to_owned()),
    }
}

fn text(s: impl Into<String>) -> Span {
    Span::Text(s.into())
}

/// A link to one of the compile unit's files. The view's files carry paths relative to
/// the opened file's folder (`ParseView::build`).
fn file_link(file: &FileFacts) -> Span {
    Span::Link {
        label: file.name(),
        base: Base::Model,
        path: file.path.clone(),
        line: None,
    }
}

/// `a`, `a and b`, `a, b and c`, as spans with `sep` text between.
fn listed(items: Vec<Span>) -> Vec<Span> {
    let n = items.len();
    let mut out = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(text(if i + 1 == n { " and " } else { ", " }));
        }
        out.push(item);
    }
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    crate::stage_summaries::plural(n, one, many)
}

/// One statistic: a label, a hover saying where the number comes from, and one value
/// per file. **Drawn as a column**: the table has a row per file, because a compile unit
/// can hold dozens of files (HRW's specimens share one folder) and only a handful of
/// statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub label: &'static str,
    pub hover: &'static str,
    pub cells: Vec<String>,
}

/// Parse's Summary, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseView {
    /// The table's rows: one per file, the opened one first, each `path` relative to
    /// the opened file's folder, as the page may hold no absolute path.
    pub files: Vec<FileFacts>,
    /// Its columns, after the file's name.
    pub stats: Vec<Stat>,
    /// A line under the table about the libraries.
    pub libraries: String,
    /// The narrative, paragraph by paragraph.
    pub narrative: Vec<Vec<Span>>,
}

impl ParseView {
    /// The view of one compile's Parse. `None` when the compile carried no facts
    /// (a stage that never ran, or a record from before 2026-12-24).
    pub fn build(facts: &ParseFacts, model: &str) -> Option<Self> {
        let folder = Path::new(&facts.files.first()?.path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        // Each file under the opened one's folder, which is where Rumoca's compile unit
        // lives (its folder, or its package's tree); a file anywhere else keeps its name.
        let mut shown = facts.clone();
        for f in &mut shown.files {
            let path = Path::new(&f.path);
            let relative = path
                .strip_prefix(&folder)
                .map_or_else(|_| PathBuf::from(f.name()), Path::to_path_buf);
            f.path = relative.to_string_lossy().replace('\\', "/");
            // The view draws no tree; `unit_tree` takes them from the facts.
            f.tree = Value::Null;
            f.trace = None;
        }
        let opened = shown.files.first()?;
        Some(Self {
            stats: stats(&shown),
            libraries: libraries_line(&shown),
            narrative: narrative(&shown, opened, model),
            files: shown.files.clone(),
        })
    }

    /// **The view as Markdown**, which the window draws with its note widget
    /// (`gpui/src/markdown.rs`): the table, the libraries line, then the narrative.
    /// Links are written by [`link_target`], and the window reads them back with
    /// [`link_source`], so the two cannot disagree.
    pub fn markdown(&self) -> String {
        let cell = |s: &str| s.replace('|', "\\|");
        let mut out = String::from("| File |");
        for stat in &self.stats {
            out.push_str(&format!(" {} |", stat.label));
        }
        out.push('\n');
        out.push_str(&"|---".repeat(self.stats.len() + 1));
        out.push_str("|\n");
        for (i, f) in self.files.iter().enumerate() {
            let opened = if f.opened { " (opened)" } else { "" };
            out.push_str(&format!(
                "| [{}]({}){opened} |",
                f.name(),
                link_target(Base::Model, &f.path, None)
            ));
            for stat in &self.stats {
                out.push_str(&format!(" {} |", cell(&stat.cells[i])));
            }
            out.push('\n');
        }
        out.push('\n');
        out.push_str(&format!("*{}*\n", self.libraries));
        for paragraph in &self.narrative {
            out.push('\n');
            for span in paragraph {
                match span {
                    Span::Text(t) => out.push_str(t),
                    Span::Strong(t) => out.push_str(&format!("**{t}**")),
                    Span::Code(t) => out.push_str(&format!("`{t}`")),
                    Span::Link {
                        label,
                        base,
                        path,
                        line,
                    } => {
                        let target = link_target(*base, path, *line);
                        out.push_str(&format!("[`{label}`]({target})"));
                    }
                }
            }
            out.push('\n');
        }
        out
    }

    /// The form the report and the window draw.
    pub fn to_json(&self) -> Value {
        json!({
            "markdown": self.markdown(),
            "files": self.files.iter().map(|f| json!({
                "name": f.name(),
                "base": Base::Model.name(),
                "path": f.path,
                "opened": f.opened,
            })).collect::<Vec<_>>(),
            "stats": self.stats.iter().map(|r| json!({
                "label": r.label, "hover": r.hover, "cells": r.cells,
            })).collect::<Vec<_>>(),
            "libraries": self.libraries,
            "narrative": self.narrative.iter()
                .map(|p| p.iter().map(Span::to_json).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
        })
    }
}

fn stats(facts: &ParseFacts) -> Vec<Stat> {
    let cell = |f: &dyn Fn(&FileFacts) -> String| facts.files.iter().map(f).collect();
    let count = |n: usize| n.to_string();
    vec![
        Stat {
            label: "Parsed",
            hover: "Whether Session::update_document parsed the file now, read from the \
                    session's revision. \"kept\": the session already held this text and \
                    kept its tree.",
            cells: cell(&|f| match (facts.library_model, f.parsed_now) {
                (true, _) => "with its library".to_owned(),
                (false, true) => "yes".to_owned(),
                (false, false) => "kept".to_owned(),
            }),
        },
        Stat {
            label: "update_document",
            hover: "How long HRW's call to Session::update_document took for this file: \
                    expansion, the parse, and the session's bookkeeping.",
            cells: cell(&|f| match (f.parsed_now, f.update_micros) {
                (true, Some(us)) => format!("{:.2} ms", us as f64 / 1000.0),
                _ => "\u{2014}".to_owned(),
            }),
        },
        Stat {
            label: "Lines",
            hover: "Lines of the text the session holds for the file.",
            cells: cell(&|f| count(f.lines)),
        },
        Stat {
            label: "Bytes",
            hover: "Bytes of the text the session holds for the file.",
            cells: cell(&|f| count(f.bytes)),
        },
        Stat {
            label: "Expanded",
            hover: "Whether Rumoca rewrote an extension construct in the text before \
                    parsing it (expanded_document_source).",
            cells: cell(&|f| if f.expanded { "yes" } else { "no" }.to_owned()),
        },
        Stat {
            label: "Errors",
            hover: "Rumoca's parse errors for the file. With errors, only a recovered \
                    tree stands for it.",
            cells: cell(&|f| match (f.errors, f.recovered_only) {
                (0, _) => "0".to_owned(),
                (n, true) => format!("{n} (recovered tree)"),
                (n, false) => n.to_string(),
            }),
        },
        Stat {
            label: "Classes",
            hover: "Every class in the tree, nested ones included.",
            cells: cell(&|f| count(f.counts.classes)),
        },
        Stat {
            label: "Components",
            hover: "Component declarations, over every class.",
            cells: cell(&|f| count(f.counts.components)),
        },
        Stat {
            label: "Equations",
            hover: "Equations in equation sections, over every class.",
            cells: cell(&|f| count(f.counts.equations)),
        },
        Stat {
            label: "Initial eqs",
            hover: "Equations in initial equation sections.",
            cells: cell(&|f| count(f.counts.initial_equations)),
        },
        Stat {
            label: "Algorithms",
            hover: "Algorithm and initial algorithm sections.",
            cells: cell(&|f| count(f.counts.algorithm_sections)),
        },
        Stat {
            label: "Extends",
            hover: "extends clauses, over every class.",
            cells: cell(&|f| count(f.counts.extends)),
        },
        Stat {
            label: "Imports",
            hover: "import clauses, over every class.",
            cells: cell(&|f| count(f.counts.imports)),
        },
        Stat {
            label: "Type names",
            hover: "Distinct type names in declarations and extends clauses. Parse keeps \
                    each as a name; Resolve finds the class it names.",
            cells: cell(&|f| count(f.type_names.len())),
        },
    ]
}

/// The library roots by their folder names, each with how its trees were got: "msl
/// (read from Rumoca's on-disk cache, without parsing)". A root with no record says
/// nothing about how.
fn library_roots(facts: &ParseFacts) -> Vec<String> {
    facts
        .libraries
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let name = Path::new(r)
                .file_name()
                .map_or_else(|| r.clone(), |n| n.to_string_lossy().into_owned());
            match facts.library_loads.get(i) {
                Some(load) => format!("{name} ({})", load.words()),
                None => name,
            }
        })
        .collect()
}

fn libraries_line(facts: &ParseFacts) -> String {
    if facts.libraries.is_empty() {
        return "No libraries were loaded into the session.".to_owned();
    }
    format!(
        "Libraries in the session: {} from {}.",
        plural(facts.library_documents, "file", "files"),
        library_roots(facts).join(", ")
    )
}

/// **What the parser did with each file, for the diagrams** (`crate::diagram`): one entry
/// per file that has a trace, keyed as [`unit_tree`] keys them. Compact, as arrays, since a
/// file of a few hundred lines has thousands of tokens and tens of thousands of rule nodes:
///
/// - `tokens`: `[text, kind, line, column, skipped, kind_index]` each;
/// - `rules`: `[rule, parent, first, last]` each, `parent`, `first` and `last` indices or
///   `null`, in the order the parser opened them; the first is parol's unnamed root.
pub fn traces_json(view: &ParseView, facts: &ParseFacts) -> Value {
    let mut out = serde_json::Map::new();
    for (shown, file) in view.files.iter().zip(&facts.files) {
        let Some(trace) = &file.trace else { continue };
        let tokens: Vec<Value> = trace
            .tokens
            .iter()
            .map(|t| json!([t.text, t.kind, t.line, t.column, t.skipped, t.kind_index]))
            .collect();
        let rules: Vec<Value> = trace
            .rules
            .iter()
            .map(|r| {
                let (first, last) = r.tokens.map_or((None, None), |(a, b)| (Some(a), Some(b)));
                json!([r.rule, r.parent, first, last])
            })
            .collect();
        out.insert(
            shown.path.clone(),
            json!({ "tokens": tokens, "rules": rules, "succeeded": trace.succeeded }),
        );
    }
    Value::Object(out)
}

/// **The compile unit's trees, for its view**: one entry per file, keyed by the path the
/// view's table shows (relative to the opened file's folder), each the session's tree of
/// that file. A walk stop on a file other than the opened one lands here.
pub fn unit_tree(view: &ParseView, facts: &ParseFacts) -> Value {
    let mut unit = serde_json::Map::new();
    for (shown, file) in view.files.iter().zip(&facts.files) {
        unit.insert(shown.path.clone(), file.tree.clone());
    }
    Value::Object(unit)
}

fn narrative(facts: &ParseFacts, opened: &FileFacts, model: &str) -> Vec<Vec<Span>> {
    let mut out = Vec::new();

    // 1. Before anything is opened.
    let mut p = vec![
        Span::Strong("Before the model was opened.".to_owned()),
        text(" "),
    ];
    if facts.libraries.is_empty() {
        p.push(text(
            "No libraries were loaded, so the session held only this model's files.",
        ));
    } else {
        p.push(text(format!(
            "When HRW loaded the libraries ({}), before this compile, their trees were got \
             through Rumoca's on-disk cache (",
            plural(facts.library_documents, "file", "files")
        )));
        p.push(code("parse_source_root_with_cache"));
        p.push(text("), and the session kept them ("));
        p.push(code("load_libraries"));
        p.push(text(format!(
            "): {}. They were loaded whether or not the model used them.",
            library_roots(facts).join("; ")
        )));
    }
    out.push(p);

    // 2. Opening the model.
    let mut p = vec![Span::Strong("Opening the model.".to_owned()), text(" ")];
    if facts.library_model {
        p.push(text(format!("{model} is a library model: its file, ")));
        p.push(file_link(opened));
        p.push(text(
            ", was parsed with its library, so nothing was parsed for this compile and the \
             stage read the tree the session already held.",
        ));
        out.push(p);
    } else {
        p.push(text("HRW, not Rumoca, read "));
        p.push(file_link(opened));
        p.push(text(" into a string ("));
        p.push(code("register_specimen"));
        p.push(text(")."));
        let others: Vec<&FileFacts> = facts.files.iter().filter(|f| !f.opened).collect();
        if others.is_empty() {
            p.push(text(
                " Its folder held no other file of its compile unit, so Parse covered this \
                 one file.",
            ));
        } else {
            p.push(text(
                " It also read the other files of its compile unit, the files Rumoca \
                 compiled together with it (",
            ));
            p.push(code("collect_compile_unit_source_files"));
            p.push(text("): "));
            p.extend(listed(others.iter().map(|f| file_link(f)).collect()));
            p.push(text(format!(
                ". So Parse covered {}, not one.",
                plural(facts.files.len(), "file", "files")
            )));
        }
        out.push(p);
    }

    // 3. Rumoca's Parse.
    if !facts.library_model {
        let mut p = vec![
            Span::Strong("Rumoca's Parse, file by file.".to_owned()),
            text(" HRW handed each file's text to "),
            code("update_document"),
            text("."),
        ];
        let kept: Vec<&FileFacts> = facts.files.iter().filter(|f| !f.parsed_now).collect();
        if kept.is_empty() {
            p.push(text(format!(
                " It parsed all {} on this compile.",
                plural(facts.files.len(), "file", "files")
            )));
        } else {
            p.push(text(" "));
            p.extend(listed(kept.iter().map(|f| file_link(f)).collect()));
            p.push(text(if kept.len() == 1 { " was" } else { " were" }));
            p.push(text(
                " already in the session with the same text from an earlier compile, so it \
                 kept those trees without parsing again. HRW removed the opened file first, \
                 so that one was parsed again.",
            ));
        }
        out.push(p);

        let expanded: Vec<&FileFacts> = facts.files.iter().filter(|f| f.expanded).collect();
        let mut p = vec![
            text(
                "Before parsing, Rumoca would have rewritten any of its extension constructs into standard Modelica text (",
            ),
            code("expanded_document_source"),
            text(")."),
        ];
        if expanded.is_empty() {
            p.push(text(
                " None of these files used one, so each was parsed as written.",
            ));
        } else {
            p.push(text(" "));
            p.extend(listed(expanded.iter().map(|f| file_link(f)).collect()));
            p.push(text(
                " were rewritten first; the tree was built from the rewritten text, which is the \
                 program Rumoca compiled.",
            ));
        }
        out.push(p);
    }

    let mut p = vec![
        text("Rumoca's parser, which a tool called parol generated from the grammar in "),
        code("modelica.par"),
        text(
            " (an LL(k) parser, in C++ terms a generated recursive-descent parser), made \
             one ",
        ),
        code("StoredDefinition"),
        text(" per file, the tree in the Tree sub-view. "),
        file_link(opened),
        text(" held "),
    ];
    p.extend(listed(
        opened
            .top_classes
            .iter()
            .map(|(kind, name)| Span::Code(format!("{kind} {name}")))
            .collect(),
    ));
    p.push(text("."));
    out.push(p);

    let failing: Vec<&FileFacts> = facts.files.iter().filter(|f| f.errors > 0).collect();
    let mut p = vec![
        text("Parse could not have failed outright ("),
        code("parse_to_syntax"),
        text("): on a syntax error it would have kept the errors and a best-effort tree."),
    ];
    if failing.is_empty() {
        p.push(text(" No file here had one."));
    } else {
        p.push(text(" Here "));
        p.extend(listed(failing.iter().map(|f| file_link(f)).collect()));
        p.push(text(
            " had errors, which Parse kept with a best-effort tree; the table counts them.",
        ));
    }
    out.push(p);

    // 4. What Parse does not do.
    let mut p = vec![
        Span::Strong("What Parse did not do.".to_owned()),
        text(" It did not look up names."),
    ];
    if let Some((type_name, name)) = &opened.first_component {
        p.push(text(" "));
        p.push(file_link(opened));
        p.push(text(" declared "));
        p.push(Span::Code(name.clone()));
        p.push(text(" of type "));
        p.push(Span::Code(type_name.clone()));
        p.push(text(format!(
            "; after Parse, {type_name} was only a name in the tree, and nothing had found \
             the class it names."
        )));
    }
    let names: usize = opened.type_names.len();
    p.push(text(format!(
        " This file's tree used {}; finding the class each names was left to Resolve.",
        plural(names, "distinct type name", "distinct type names")
    )));
    out.push(p);
    if !opened.type_names.is_empty() {
        let mut p = vec![text("Type names in "), file_link(opened), text(": ")];
        p.extend(listed(
            opened
                .type_names
                .iter()
                .map(|n| Span::Code(n.clone()))
                .collect(),
        ));
        p.push(text("."));
        out.push(p);
    }

    out.push(vec![text(
        "So Parse turned each file's text into a tree, file by file, and nothing more.",
    )]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(source: &str) -> StoredDefinition {
        rumoca_phase_parse::parse_to_ast(source, "test.mo").expect("parses")
    }

    /// **Every place the narrative links to is still there**, by the text its line
    /// starts with. A rebase that renames one of these fails here, by key, instead of
    /// the link quietly turning into plain text (which is what `code` does, so the
    /// page never breaks).
    #[test]
    fn every_code_link_resolves() {
        for (key, file, anchor) in CODE {
            let found = locate(key);
            assert!(
                found.is_some(),
                "{key}: {file} has no line starting {anchor:?}"
            );
            if anchor.is_some() {
                assert!(found.unwrap().1.is_some(), "{key}: no line");
            }
        }
    }

    /// The counts walk nested classes, and the names come from both declarations and
    /// `extends`, each once.
    #[test]
    fn a_tree_is_counted_with_its_nested_classes() {
        let t = tree(
            "package P\n  model A\n    extends B;\n    Real x;\n    B b;\n  equation\n    \
             x = 1;\n  end A;\n  model B\n    Real y;\n  initial equation\n    y = 0;\n  \
             algorithm\n    y := 1;\n  end B;\nend P;\n",
        );
        let f = FileFacts::from_tree("/x/P.mo", &t);
        assert_eq!(
            f.counts,
            TreeCounts {
                classes: 3,
                components: 3,
                equations: 1,
                initial_equations: 1,
                algorithm_sections: 1,
                extends: 1,
                imports: 0,
            }
        );
        assert_eq!(f.type_names, vec!["B", "Real"]);
        assert_eq!(f.top_classes, vec![("package".to_owned(), "P".to_owned())]);
        assert_eq!(f.name(), "P.mo");
    }

    fn facts() -> ParseFacts {
        let mut opened = FileFacts::from_tree(
            "/m/Top.mo",
            &tree("model Top\n  Parts.Decay d;\nend Top;\n"),
        );
        opened.opened = true;
        opened.parsed_now = true;
        opened.update_micros = Some(1500);
        let mut parts = FileFacts::from_tree(
            "/m/Parts.mo",
            &tree("package Parts\n  model Decay\n    Real x;\n  end Decay;\nend Parts;\n"),
        );
        parts.parsed_now = false;
        ParseFacts {
            libraries: vec!["/lib/Modelica".to_owned()],
            library_documents: 2553,
            library_loads: vec![LibraryLoad::FromCache],
            library_model: false,
            files: vec![opened, parts],
        }
    }

    fn words(view: &ParseView) -> String {
        view.narrative
            .iter()
            .map(|p| {
                p.iter()
                    .map(|s| match s {
                        Span::Text(t) | Span::Strong(t) | Span::Code(t) => t.clone(),
                        Span::Link { label, .. } => label.clone(),
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// **The narrative says what this compile did**: the unit's other file, the one the
    /// session kept, the example name and the libraries, each from the facts.
    #[test]
    fn the_narrative_is_filled_from_the_facts() {
        let view = ParseView::build(&facts(), "Top").expect("a view");
        let said = words(&view);
        for expected in [
            "2553 files",
            "Modelica (read from Rumoca's on-disk cache, without parsing)",
            "Top.mo into a string",
            "compile unit",
            "Parts.mo",
            "So Parse covered 2 files",
            "Parts.mo was already in the session",
            "declared d of type Parts.Decay",
            "1 distinct type name",
            "model Top",
        ] {
            assert!(said.contains(expected), "missing {expected:?} in:\n{said}");
        }
        // Must-fire on the table too: one cell per file in every row.
        assert!(view.stats.iter().all(|r| r.cells.len() == 2));
        let parsed = &view.stats[0];
        assert_eq!(parsed.cells, vec!["yes", "kept"]);
        assert_eq!(view.stats[1].cells, vec!["1.50 ms", "\u{2014}"]);
        // A link is drawn as a link: the code places resolve in this checkout.
        assert!(
            view.narrative.iter().flatten().any(
                |s| matches!(s, Span::Link { label, line: Some(_), .. } if label == "update_document")
            ),
            "update_document is not a link"
        );
    }

    /// A library model parses nothing now, and the narrative says so instead of
    /// describing a parse that did not happen.
    #[test]
    fn a_library_model_says_it_was_parsed_with_its_library() {
        let mut f = facts();
        f.library_model = true;
        f.files.truncate(1);
        let view = ParseView::build(&f, "Top").expect("a view");
        let said = words(&view);
        assert!(said.contains("is a library model"), "{said}");
        assert!(!said.contains("file by file."), "{said}");
        assert_eq!(view.stats[0].cells, vec!["with its library"]);
    }

    /// **The Markdown the window draws holds the table and every link**, and each
    /// link reads back to the file and line it was written from.
    #[test]
    fn the_markdown_holds_the_table_and_links_that_read_back() {
        let view = ParseView::build(&facts(), "Top").expect("a view");
        let md = view.markdown();
        assert!(md.starts_with("| File | Parsed |"), "{md}");
        assert!(
            md.contains("| [Top.mo](<model:Top.mo>) (opened) | yes | 1.50 ms |"),
            "{md}"
        );
        assert!(
            md.contains("| [Parts.mo](<model:Parts.mo>) | kept |"),
            "{md}"
        );
        assert!(!md.contains("/m/"), "no absolute path: {md}");
        let (path, line) = locate("update_document").expect("found");
        let file = "crates/rumoca-compile/src/session/session_impl.rs";
        let target = link_target(Base::Repo, file, line);
        assert!(
            md.contains(&format!("[`update_document`]({target})")),
            "{md}"
        );
        // As the note hands it over: the destination without its brackets.
        let bare = target.trim_start_matches('<').trim_end_matches('>');
        let (base, relative, at) = link_source(bare).expect("a file link");
        assert_eq!((base, at), (Base::Repo, line));
        let model = Path::new("/m/Top.mo");
        assert_eq!(resolve(base, &relative, model), Some(path));
        assert_eq!(
            resolve(Base::Model, "Parts.mo", model),
            Some("/m/Parts.mo".into())
        );
        assert_eq!(resolve(Base::Model, "../etc/passwd", model), None);
        assert_eq!(resolve(Base::Repo, "/etc/passwd", model), None);
        assert_eq!(link_source("hrw://stage/Parse"), None);
        assert_eq!(link_source("/m/Parts.mo"), None);
    }

    /// The JSON carries every row, file and paragraph the two surfaces draw.
    #[test]
    fn the_json_carries_the_table_and_the_narrative() {
        let view = ParseView::build(&facts(), "Top").expect("a view");
        let j = view.to_json();
        assert_eq!(j["files"].as_array().map(Vec::len), Some(2));
        assert_eq!(j["files"][0]["opened"], true);
        assert_eq!(j["stats"].as_array().map(Vec::len), Some(view.stats.len()));
        assert_eq!(
            j["narrative"].as_array().map(Vec::len),
            Some(view.narrative.len())
        );
        assert!(j["libraries"].as_str().unwrap().contains("Modelica"));
    }
}
