//! **The MSL survey report** — its schema, its CSV codec, and the statistics
//! computed from it.
//!
//! One definition, three consumers: `tools/survey_msl.rs` writes it, the
//! planned Test mode (`docs/ideas.md` #52) reads it, and the published
//! capability map is generated from it. A second copy of the row shape or the
//! failure clustering would be a second thing to keep in sync, and the two bugs
//! the fidelity work found on 2026-07-31 were both exactly that — a
//! reimplementation drifting from its original.
//!
//! # Statistics are computed, never stored
//!
//! [`Summary`] is derived from the rows every time it is asked for. Storing the
//! numbers alongside the table would let them disagree with it, which is the
//! `end_to_end_lab.md` failure — stored prose describing a 7x7 incidence matrix
//! on a tab showing 48 equations, uncaught because nothing checked it.
//!
//! **The statistics are a noun; the statements about them are a verb.** HRW
//! computes the noun exactly; Claude supplies the interpretation when asked. So
//! there is no prose in this module, and none in the report.

use std::collections::BTreeMap;

/// One model's survey row.
///
/// Shape columns are `Option` and render blank: in a published table a `0`
/// meaning "not applicable" is indistinguishable from a `0` meaning "measured
/// zero".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurveyRow {
    // --- the four columns EVERY report shares, so Test mode has one loader
    //     (`docs/ideas.md` #52) ---
    pub name: String,
    pub kind: String,
    pub outcome: String,
    pub message: String,

    /// Top-level MSL package (`Electrical`, `Fluid`, …) — the grouping the LHS
    /// list needs, and cheaper to store than to re-derive per frame.
    pub package: String,
    /// Wall-clock seconds for this model. **Runtime only — not serialised**, so
    /// not round-tripped: raw timings differ every run, and a column that churns
    /// 2,595 of 2,626 rows destroys the one property a checked-in report needs,
    /// which is that a diff means something.
    pub secs: f64,
    /// `fast` / `slow` / `very_slow` — the *stable* form of [`Self::secs`].
    ///
    /// Keeps what a reader needs (do not casually click a model that takes a
    /// minute to compile) without the churn. A model changes bucket only when
    /// its cost genuinely moves, which is itself worth seeing in a diff.
    pub compile_cost: String,

    // --- shape, when the compile succeeded ---
    pub n_equations: Option<usize>,
    pub n_states: Option<usize>,
    pub n_algebraic: Option<usize>,
    pub n_discrete: Option<usize>,
    pub n_parameters: Option<usize>,

    /// Structural analysis of the **raw** DAE: `ok`, `singular`, `error:…`.
    pub structural: String,
    /// Structural analysis **after index reduction**: `ok`,
    /// `singular`, or empty when the raw system was already `ok`.
    ///
    /// **The column the first survey lacked, and its absence made the headline
    /// unreportable.** Without it `singular` conflates "high-index and fine once
    /// reduced" with "genuinely ill-posed" — 1,209 rows that could not be
    /// characterised either way. It is the same raw-vs-reduced distinction that
    /// broke F1's first tearing draft.
    pub index_reduced: String,

    pub n_blocks: Option<usize>,
    pub n_coupled: Option<usize>,
    pub largest_coupled: Option<usize>,

    // --- phenomena HRW has views for, so the sample can cover them ---
    /// Equations from `connect()` — the connection-expansion animation's subject.
    pub n_connect_eq: Option<usize>,
    /// Flow-sum equations, the other half of connection expansion.
    pub n_flow_eq: Option<usize>,
    /// What *triggers* an event: zero-crossing root conditions, condition
    /// equations and relations.
    ///
    /// **Replaces an `n_event_eq` that was always zero.** That column counted
    /// `when`/`reinit` in `continuous.equations`, and events do not live there —
    /// they live in `dae.conditions`, `dae.discrete` and `dae.events`. It
    /// silently asserted that no MSL model has events while 1,089 models had
    /// discrete variables, and survived because nothing checked that a column
    /// was ever non-zero. See `all_zero_columns`.
    pub n_event_conditions: Option<usize>,
    /// What *happens* at an event: real (`f_z`) and valued (`f_m`) updates.
    pub n_discrete_updates: Option<usize>,

    pub has_arrays: bool,
    pub max_depth: usize,
    pub n_functions: Option<usize>,
}

impl SurveyRow {
    pub const HEADER: &'static str = "name,kind,outcome,message,package,compile_cost,\
        n_equations,n_states,n_algebraic,n_discrete,n_parameters,structural,index_reduced,\
        n_blocks,n_coupled,largest_coupled,n_connect_eq,n_flow_eq,n_event_conditions,\
        n_discrete_updates,has_arrays,max_depth,n_functions";

    /// The stable bucket for a wall-clock measurement.
    ///
    /// Thresholds picked from the corpus: at 800-equation reduction the median
    /// model is under a second, and the handful worth warning about run tens of
    /// seconds.
    pub fn cost_bucket(secs: f64) -> &'static str {
        if secs >= 30.0 {
            "very_slow"
        } else if secs >= 5.0 {
            "slow"
        } else {
            "fast"
        }
    }

    pub fn to_csv(&self) -> String {
        let n = |v: Option<usize>| v.map_or(String::new(), |x| x.to_string());
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            csv_field(&self.name),
            csv_field(&self.kind),
            csv_field(&self.outcome),
            csv_field(&self.message),
            csv_field(&self.package),
            csv_field(&self.compile_cost),
            n(self.n_equations),
            n(self.n_states),
            n(self.n_algebraic),
            n(self.n_discrete),
            n(self.n_parameters),
            csv_field(&self.structural),
            csv_field(&self.index_reduced),
            n(self.n_blocks),
            n(self.n_coupled),
            n(self.largest_coupled),
            n(self.n_connect_eq),
            n(self.n_flow_eq),
            n(self.n_event_conditions),
            n(self.n_discrete_updates),
            self.has_arrays,
            self.max_depth,
            n(self.n_functions),
        )
    }

    /// Did the model reach a solvable system, by whatever route?
    ///
    /// **The honest reading of "usable"**, and not the same as `outcome ==
    /// "success"`: a compile that produces no equations, or a singular system
    /// index reduction cannot fix, has compiled without being simulatable.
    ///
    /// **The reduction route is open only to a singular raw system.** `prepare_for_solve`
    /// admits an empty system trivially, so an `index_reduced == "ok"` on any other
    /// row would say nothing about solvability — and on 2026-11-07 the survey wrote
    /// exactly that on 629 empty systems. The survey no longer does; this reader no
    /// longer depends on it.
    fn is_solvable(&self) -> bool {
        self.outcome == "success"
            && (self.structural == "ok"
                || (self.structural == "singular" && self.index_reduced == "ok"))
    }

    /// The row for a model the survey process did not finish: killed by the
    /// watchdog, crashed, or exited without writing a row.
    ///
    /// **`outcome` is the watchdog's verdict** (`aborted:proc-ceiling`,
    /// `crashed:exit-101`, `no-row`…), so the survey stays one row per model and
    /// says why a row has no measurements, rather than leaving a gap the merge
    /// would read as a smaller corpus. Added 2026-11-28, when one MSL model grew to
    /// 7 GB in five seconds and took a six-shard survey and VS Code down with it.
    /// (That memory was HRW's own capture keeping every analysis's steps, not
    /// Rumoca; see `preparation_trace::StepCapture`.)
    pub fn unmeasured(name: &str, outcome: &str) -> SurveyRow {
        SurveyRow {
            name: name.to_owned(),
            kind: classify(name),
            package: package_of(name),
            outcome: outcome.to_owned(),
            ..Default::default()
        }
    }
}

/// The marker for a model above the survey's size cap, whose preparation was not run.
pub const SKIPPED: &str = "skipped:too-large";

/// The survey's structural columns, **read from the run that simulates**.
///
/// # Why these come from `prepare_runtime_observed` since 2026-11-28
///
/// Until then the survey called `build_structural_report` and `prepare_for_solve`
/// on the DAE as compiled. Neither is a run Rumoca makes: solve lowering first
/// folds parameters, inlines calls, quotients aliases and folds constants, and
/// only then analyses and reduces. It is the defect the tabs had until 2026-11-26
/// (`DECISIONS.md`, *the tabs show one real preparation*), still standing in the
/// one artifact meant for Rumoca's maintainers, and in the columns the fidelity
/// sample is stratified by. `CartesianPendulum` read `singular` / `singular`
/// while it simulates.
///
/// - **`structural`** is the outcome of the run's first `Source` analysis, the
///   one the Structural tab shows: `ok`, `singular`, or `error:<message>`. When
///   preparation stopped before any analysis, it is that error.
/// - **`index_reduced`** is measured only when that analysis was singular, as
///   before: `ok` when the run went on to lower a model, otherwise
///   `error:<the preparation's error>`. Empty otherwise.
/// - **The block columns** describe the prepared system the run lowered, the one
///   Index reduction's `after` shows, and are absent when it lowered none.
///
/// This is a second run of the compile's own call, with the same default
/// options [`crate::fidelity::RealRunOracles::of`] uses, for the same reason.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunColumns {
    /// The `structural` column.
    pub structural: String,
    /// The `index_reduced` column.
    pub index_reduced: String,
    /// `(n_blocks, n_coupled, largest_coupled)` of the prepared system lowered.
    pub blocks: Option<(usize, usize, usize)>,
}

impl RunColumns {
    /// Run Rumoca's real simulation preparation of `dae` and read the columns.
    pub fn of(dae: &rumoca_ir_dae::Dae) -> Self {
        use rumoca_phase_structural::preparation_trace::{
            self as trace, AnalysisContext, PreparationEvent,
        };
        // No steps: the columns read outcomes only. Keeping every analysis's steps
        // made the survey measure HRW's capture instead of Rumoca: 9 MSL models
        // passed 9 GB that Rumoca prepares in under 1 GB (2026-11-28).
        trace::start_capture_with(trace::StepCapture::None);
        let mut blocks = None;
        let mut lowered = false;
        let result = rumoca_sim::prepare_runtime_observed(
            dae,
            &rumoca_sim::SimOptions::default(),
            |model| {
                lowered = true;
                let prepared = model.prepared();
                // Same guard as the Index reduction tab's `after`: a prepared
                // system with no structural result has no report to read.
                if prepared.inspect(|system| system.structural.is_some()) {
                    blocks = Some(block_counts(&prepared.structural_report()));
                }
            },
        );
        let source = trace::take_capture()
            .into_iter()
            .find_map(|event| match event {
                PreparationEvent::StructuralAnalysis {
                    context: AnalysisContext::Source,
                    outcome,
                    ..
                } => Some(outcome),
                _ => None,
            });
        let prep_error = result.err().map(|e| first_line(&e.to_string()));
        Self::from_run(source.as_ref(), lowered, prep_error, blocks)
    }

    /// The columns, from what the run reported. Separate from [`Self::of`] so the
    /// rules are testable without compiling a model.
    fn from_run(
        source: Option<
            &Result<
                rumoca_phase_structural::StructuralReport,
                rumoca_phase_structural::StructuralError,
            >,
        >,
        lowered: bool,
        prep_error: Option<String>,
        blocks: Option<(usize, usize, usize)>,
    ) -> Self {
        use rumoca_phase_structural::StructuralError;
        let failed = || format!("error:{}", prep_error.clone().unwrap_or_default());
        let structural = match source {
            Some(Ok(_)) => "ok".to_owned(),
            Some(Err(StructuralError::Singular { .. })) => "singular".to_owned(),
            Some(Err(other)) => format!("error:{}", first_line(&other.to_string())),
            None if prep_error.is_some() => failed(),
            // No analysis and no error would be a preparation that reported
            // nothing; say so rather than guess.
            None => "error:no source analysis was recorded".to_owned(),
        };
        let index_reduced = if structural != "singular" {
            String::new()
        } else if lowered {
            "ok".to_owned()
        } else {
            failed()
        };
        RunColumns {
            structural,
            index_reduced,
            blocks: if lowered { blocks } else { None },
        }
    }
}

/// `(n_blocks, n_coupled, largest_coupled)` of a structural report.
///
/// **A structured-scalar family is not a coupled block.** Rumoca reports a whole
/// regular equation family as one compact block whose rows are each their own
/// scalar block, so counting it as coupled would report an algebraic loop on a
/// model that has none.
fn block_counts(report: &rumoca_phase_structural::StructuralReport) -> (usize, usize, usize) {
    use rumoca_phase_structural::BlockReport;
    let coupled: Vec<usize> = report
        .blocks
        .iter()
        .filter_map(|block| match block {
            BlockReport::Coupled { unknowns, .. } => Some(unknowns.len()),
            BlockReport::StructuredScalar { .. } | BlockReport::Scalar { .. } => None,
        })
        .collect();
    (
        report.blocks.len(),
        coupled.len(),
        coupled.into_iter().max().unwrap_or(0),
    )
}

/// The first line of a message, at most 200 characters, for a CSV cell.
pub fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(200).collect()
}

/// Cluster a failure message into a root cause.
///
/// **The clustering is the analysis**, so it lives in code where it is one
/// definition and re-runnable, rather than in prose that would age against the
/// data. Order matters: the specific patterns must precede the generic ones.
pub fn cause(message: &str) -> &'static str {
    if message.is_empty() {
        "(no message)"
    } else if message.contains("Connections.branch")
        || message.contains("Connections.root")
        || message.contains("Connections.isRoot")
    {
        "Connections.* — overdetermined connectors (MLS 9.4)"
    } else if message.contains("PartialMedium")
        || message.contains("BaseProperties")
        || message.contains("Medium.")
    {
        "Media partial-package pattern"
    } else if message.starts_with("unbalanced model") {
        "unbalanced model"
    } else if message.starts_with("unresolved function call") {
        "unresolved function call (other)"
    } else if message.starts_with("unsupported equation form") {
        "unsupported equation form (other)"
    } else if message.starts_with("unresolved reference") {
        "unresolved reference"
    } else if message.starts_with("unresolved component dimension") {
        "unresolved dimension"
    } else if message.contains("array dimension mismatch") {
        "array dimension mismatch"
    } else if message.contains("algorithm") {
        "algorithm / assignment form"
    } else {
        "other"
    }
}

/// The top-level MSL package a qualified name sits in.
pub fn package_of(name: &str) -> String {
    let mut segs = name.split('.');
    match (segs.next(), segs.next()) {
        (Some("Modelica"), Some(p)) => p.to_owned(),
        (Some(root), _) => root.to_owned(),
        _ => String::new(),
    }
}

/// Which MSL sub-package a name sits in — a fairness signal, not a verdict.
///
/// An `Interfaces` class is usually partial and not meant to compile alone, so
/// counting its failure against Rumoca would be the misattribution
/// `docs/upstream-strategy.md` warns turns a capability map into a scorecard.
/// Recorded as raw data so the analysis has to show its working.
pub fn classify(name: &str) -> String {
    for marker in [
        "Examples",
        "Interfaces",
        "BaseClasses",
        "Internal",
        "Types",
        "Icons",
        "Tests",
    ] {
        if name.split('.').any(|seg| seg == marker) {
            return marker.to_owned();
        }
    }
    "Component".to_owned()
}

/// Statistics derived from a set of rows. **Always computed, never stored.**
#[derive(Debug, Default, Clone)]
pub struct Summary {
    pub total: usize,
    /// `success` / `failed:Flatten` / … , descending by count.
    pub outcomes: Vec<(String, usize)>,
    /// Root cause → count, over failures only, descending.
    pub causes: Vec<(String, usize)>,
    /// Structural verdict among successes, descending: the real run's first source
    /// analysis since 2026-11-28 ([`RunColumns`]), the raw DAE's before.
    pub structural: Vec<(String, usize)>,
    /// Compiled **and** reached a solvable system — see [`SurveyRow::is_solvable`].
    pub solvable: usize,
    /// Singular raw, then `ok` after index reduction: healthy high-index models.
    pub rescued_by_reduction: usize,
    /// Singular raw and still singular reduced.
    pub still_singular: usize,
    /// Compiled to no equations at all.
    pub empty: usize,
    /// `kind` → (successes, total).
    pub by_kind: Vec<(String, usize, usize)>,
}

impl Summary {
    pub fn of(rows: &[SurveyRow]) -> Summary {
        let mut s = Summary {
            total: rows.len(),
            ..Default::default()
        };
        let mut outcomes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut causes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut structural: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_kind: BTreeMap<&str, (usize, usize)> = BTreeMap::new();

        for r in rows {
            *outcomes.entry(r.outcome.as_str()).or_default() += 1;
            let e = by_kind.entry(r.kind.as_str()).or_default();
            e.1 += 1;
            if r.outcome == "success" {
                e.0 += 1;
                let verdict = if r.structural.starts_with("error:empty") {
                    "empty".to_owned()
                } else {
                    r.structural.clone()
                };
                if verdict == "empty" {
                    s.empty += 1;
                }
                if r.structural == "singular" {
                    if r.index_reduced == "ok" {
                        s.rescued_by_reduction += 1;
                    } else if !r.index_reduced.is_empty() {
                        s.still_singular += 1;
                    }
                }
                *structural.entry(verdict).or_default() += 1;
            } else {
                *causes.entry(cause(&r.message)).or_default() += 1;
            }
            if r.is_solvable() {
                s.solvable += 1;
            }
        }

        // Descending by count, then by name — a stable order, so a rendered
        // summary does not reshuffle between frames.
        let rank = |m: BTreeMap<String, usize>| {
            let mut v: Vec<(String, usize)> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            v
        };
        s.outcomes = rank(
            outcomes
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        );
        s.causes = rank(causes.into_iter().map(|(k, v)| (k.to_owned(), v)).collect());
        s.structural = rank(structural);
        s.by_kind = {
            let mut v: Vec<(String, usize, usize)> = by_kind
                .into_iter()
                .map(|(k, (ok, n))| (k.to_owned(), ok, n))
                .collect();
            v.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
            v
        };
        s
    }
}

/// A named column and the accessor that reads it from a row.
///
/// A `type` alias purely so the probe table below reads as a list of columns
/// rather than as a type signature — clippy's `type_complexity` is right that
/// the inline form is hard to take in at a glance.
type ColumnProbe = (&'static str, fn(&SurveyRow) -> Option<usize>);

/// Numeric columns that are **zero for every row that has a value** — a column
/// measuring nothing.
///
/// **The generalised fix for `n_event_eq`.** That column counted `when` and
/// `reinit` in `continuous.equations`, where events do not live, so it was zero
/// across all 2,237 successes — silently asserting that no MSL model has events
/// while 1,089 had discrete variables. It survived a full run, a commit, and a
/// published artifact because **nothing checked that a column was ever
/// non-zero**.
///
/// That is the non-vacuity lesson the fidelity checks already learned
/// (the testing architecture, at the end of `docs/long-runs.md`), applied to the survey: a check — or a column —
/// that can never fire looks exactly like one that passes.
///
/// Reported rather than asserted, because a legitimately all-zero column is
/// possible on a small or filtered corpus. On the full MSL it is a defect.
pub fn all_zero_columns(rows: &[SurveyRow]) -> Vec<&'static str> {
    let probes: [ColumnProbe; 10] = [
        ("n_equations", |r| r.n_equations),
        ("n_states", |r| r.n_states),
        ("n_algebraic", |r| r.n_algebraic),
        ("n_discrete", |r| r.n_discrete),
        ("n_parameters", |r| r.n_parameters),
        ("n_blocks", |r| r.n_blocks),
        ("n_coupled", |r| r.n_coupled),
        ("largest_coupled", |r| r.largest_coupled),
        ("n_connect_eq", |r| r.n_connect_eq),
        ("n_flow_eq", |r| r.n_flow_eq),
    ];
    let mut dead: Vec<&'static str> = probes
        .iter()
        .filter(|(_, get)| {
            let vals: Vec<usize> = rows.iter().filter_map(get).collect();
            !vals.is_empty() && vals.iter().all(|v| *v == 0)
        })
        .map(|(name, _)| *name)
        .collect();
    // The two event columns, checked the same way.
    for (name, get) in [
        (
            "n_event_conditions",
            (|r: &SurveyRow| r.n_event_conditions) as fn(&SurveyRow) -> Option<usize>,
        ),
        ("n_discrete_updates", |r: &SurveyRow| r.n_discrete_updates),
    ] {
        let vals: Vec<usize> = rows.iter().filter_map(get).collect();
        if !vals.is_empty() && vals.iter().all(|v| *v == 0) {
            dead.push(name);
        }
    }
    if !rows.is_empty() && rows.iter().all(|r| !r.has_arrays) {
        dead.push("has_arrays");
    }
    if !rows.is_empty() && rows.iter().all(|r| r.max_depth == 0) {
        dead.push("max_depth");
    }
    dead
}

/// RFC-4180 quoting — messages carry commas and quotes freely.
pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

/// Split one RFC-4180 record into fields, honouring quotes and `""` escapes.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Parse a survey CSV.
///
/// **Column order is read from the header, not assumed**, so a column added in
/// the middle does not silently shift every value one place — which would be a
/// misrepresentation of exactly the kind these reports exist to catch. An
/// unknown column is ignored; a missing one leaves its field default.
pub fn parse_csv(text: &str) -> Vec<SurveyRow> {
    let mut lines = text.lines();
    let Some(header) = lines.next() else {
        return Vec::new();
    };
    let cols: Vec<String> = split_csv_line(header);
    let idx: BTreeMap<&str, usize> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| (c.trim(), i))
        .collect();

    lines
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let f = split_csv_line(line);
            let get = |k: &str| -> String {
                idx.get(k)
                    .and_then(|i| f.get(*i))
                    .cloned()
                    .unwrap_or_default()
            };
            let num = |k: &str| -> Option<usize> { get(k).parse().ok() };
            SurveyRow {
                name: get("name"),
                kind: get("kind"),
                outcome: get("outcome"),
                message: get("message"),
                package: get("package"),
                // Not carried by the CSV — see the field docs.
                secs: 0.0,
                compile_cost: get("compile_cost"),
                n_equations: num("n_equations"),
                n_states: num("n_states"),
                n_algebraic: num("n_algebraic"),
                n_discrete: num("n_discrete"),
                n_parameters: num("n_parameters"),
                structural: get("structural"),
                index_reduced: get("index_reduced"),
                n_blocks: num("n_blocks"),
                n_coupled: num("n_coupled"),
                largest_coupled: num("largest_coupled"),
                n_connect_eq: num("n_connect_eq"),
                n_flow_eq: num("n_flow_eq"),
                n_event_conditions: num("n_event_conditions"),
                n_discrete_updates: num("n_discrete_updates"),
                has_arrays: get("has_arrays") == "true",
                max_depth: num("max_depth").unwrap_or(0),
                n_functions: num("n_functions"),
            }
        })
        .collect()
}

/// The sidecar beside a survey CSV: `part-3.csv` → `part-3.meta.json`. One function,
/// because `survey_msl` writes it and its merge looks for it.
pub fn sidecar_path(csv: &str) -> String {
    csv.replace(".csv", ".meta.json")
}

/// One shard offered to `survey_msl --merge`, as the merge found it on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePart {
    pub path: String,
    /// The part file's modification time, Unix seconds; `None` if it could not be read.
    pub modified_unix: Option<u64>,
    /// The text of its sidecar ([`sidecar_path`]); `None` if there is none.
    pub sidecar: Option<String>,
}

/// **Why a merge must not publish, or an empty list if it may** (2026-12-17).
///
/// The merge used to concatenate whatever part files it was named, and that once
/// published three months of stale data: the shards had died at start-up, and the
/// merge picked up the part files an earlier run had left (`load_msl` carries that
/// account). Each refusal below names one way a part can be stale or short:
///
/// - **No sidecar.** A shard writes its sidecar when it finishes, so a part without
///   one is a shard that died, or a file no shard of this run touched.
/// - **Older than the run.** `since_unix` is when the shards were started; a part file
///   or a sidecar (`generated_unix`) from before then belongs to an earlier run.
/// - **Short of the corpus.** Every sidecar records `models_available`, the corpus the
///   shard sliced; the shards must agree on it, and the merged rows must number exactly
///   that. A model the watchdog stopped still has a row, so a short merge is a lost
///   shard or a lost model, never a legitimate outcome.
///
/// **What this cannot see:** a stale row inside a fresh file. A part a resumed shard
/// appended to keeps its old rows with a new modification time, which is why the
/// recipes in `docs/long-runs.md` delete the old parts before a run.
pub fn merge_refusals(parts: &[MergePart], since_unix: u64, merged_rows: usize) -> Vec<String> {
    let mut why = Vec::new();
    let mut available: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
    for part in parts {
        let path = part.path.as_str();
        match part.modified_unix {
            Some(t) if t >= since_unix => {}
            Some(t) => why.push(format!(
                "{path}: last written at {t}, before this run started at {since_unix} \
                 — a part from an earlier run"
            )),
            None => why.push(format!("{path}: cannot read its modification time")),
        }
        let Some(text) = part.sidecar.as_deref() else {
            why.push(format!(
                "{path}: no sidecar ({}) — its shard did not finish, or never ran",
                sidecar_path(path)
            ));
            continue;
        };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(text) else {
            why.push(format!("{path}: its sidecar is not JSON"));
            continue;
        };
        match meta["generated_unix"].as_u64() {
            Some(t) if t >= since_unix => {}
            Some(t) => why.push(format!(
                "{path}: its sidecar was written at {t}, before this run started at \
                 {since_unix} — a shard from an earlier run"
            )),
            None => why.push(format!("{path}: its sidecar has no generated_unix")),
        }
        match meta["models_available"].as_u64() {
            Some(n) => available.entry(n).or_default().push(path),
            None => why.push(format!("{path}: its sidecar has no models_available")),
        }
    }
    match available.len() {
        0 => {}
        1 => {
            let n = *available.keys().next().expect("one entry");
            if merged_rows as u64 != n {
                why.push(format!(
                    "the parts hold {merged_rows} distinct models, but the corpus the shards \
                     sliced has {n} — a shard or a model is missing"
                ));
            }
        }
        _ => why.push(format!(
            "the shards disagree on the corpus size: {}",
            available
                .iter()
                .map(|(n, paths)| format!("{n} in {}", paths.join(", ")))
                .collect::<Vec<_>>()
                .join("; ")
        )),
    }
    why
}

/// The flags `tools/survey_msl` takes a value after.
pub const SURVEY_VALUE_FLAGS: &[&str] = &[
    "--out",
    "--merge",
    "--since",
    "--limit",
    "--slice",
    "--models",
    "--max-reduce-eq",
    "--rebuild-every",
    "--slow-secs",
    "--window",
];

/// The flags `tools/survey_msl` takes alone.
pub const SURVEY_SWITCHES: &[&str] = &["--resume", "--only-skipped"];

/// Why `survey_msl` should refuse these arguments (the program name excluded), or `None`.
///
/// **Found 2026-12-23**: the survey ignored anything it did not recognise, so `survey_msl
/// --help` began an unguarded, in-process survey of all 2,791 models — the run
/// `docs/long-runs.md` forbids on Linux — and, with no `--out`, wrote over the committed
/// `docs/reports/msl-survey.csv`. So an unknown argument is refused, and `--out` is
/// required: every recipe and the per-model runner already pass it, and a mistyped flag
/// must not be able to replace the corpus file.
pub fn survey_args_refusal(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if SURVEY_VALUE_FLAGS.contains(&a) {
            if args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
                return Some(format!("{a} needs a value"));
            }
            i += 2;
        } else if SURVEY_SWITCHES.contains(&a) {
            i += 1;
        } else {
            return Some(format!("unknown argument {a:?}"));
        }
    }
    if !args.iter().any(|a| a == "--out") {
        return Some(
            "--out <csv> is required, so no run can overwrite the committed survey by default"
                .to_owned(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unknown flag, `--help` included, and a missing `--out` are refused; the recipes'
    /// own argument lists are accepted. Must-fire: the defect this exists for began a full
    /// survey on `--help`.
    #[test]
    fn the_survey_refuses_what_it_does_not_understand() {
        let v = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        for refused in [
            "--help",
            "--out a.csv --hlep",
            "",
            "--models X",
            "--out",
            "--out --resume",
        ] {
            assert!(survey_args_refusal(&v(refused)).is_some(), "{refused:?}");
        }
        for accepted in [
            "--slice 0/6 --rebuild-every 200 --out p.csv",
            "--models Modelica.A,Modelica.B --out p.csv",
            "--merge a.csv,b.csv --since 1 --out m.csv",
            "--only-skipped --out m.csv",
        ] {
            assert_eq!(survey_args_refusal(&v(accepted)), None, "{accepted:?}");
        }
    }

    fn row(name: &str, outcome: &str, structural: &str, reduced: &str) -> SurveyRow {
        SurveyRow {
            name: name.to_owned(),
            kind: classify(name),
            package: package_of(name),
            outcome: outcome.to_owned(),
            structural: structural.to_owned(),
            index_reduced: reduced.to_owned(),
            ..Default::default()
        }
    }

    /// A row survives the CSV round trip, including a message full of the
    /// characters CSV reserves.
    #[test]
    fn a_row_round_trips_through_csv() {
        let mut r = row("Modelica.Fluid.Examples.Tank", "failed:Flatten", "", "");
        r.message = "unsupported equation form: Connections.branch(a.r, \"b\"), see [1,2]".into();
        r.n_equations = Some(42);
        r.largest_coupled = Some(7);
        r.has_arrays = true;
        r.max_depth = 3;

        let text = format!("{}\n{}\n", SurveyRow::HEADER, r.to_csv());
        let back = parse_csv(&text);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0], r, "the row did not survive the CSV round trip");
    }

    /// **Columns are located by name.** A column inserted in the middle must not
    /// shift every later value one place — a misrepresentation of exactly the
    /// kind these reports exist to catch.
    #[test]
    fn a_column_inserted_in_the_middle_does_not_shift_the_others() {
        let text = "name,SOMETHING_NEW,outcome,n_equations\n\
                    Modelica.A,ignored,success,17\n";
        let rows = parse_csv(text);
        assert_eq!(rows[0].name, "Modelica.A");
        assert_eq!(
            rows[0].outcome, "success",
            "outcome read from the wrong column"
        );
        assert_eq!(rows[0].n_equations, Some(17));
        assert_eq!(
            rows[0].kind, "",
            "a missing column leaves its field default"
        );
    }

    /// "Compiled" is not "usable", and `is_solvable` is where that lives.
    #[test]
    fn solvable_means_reached_a_solvable_system_not_merely_compiled() {
        // Compiles, but has no equations at all.
        assert!(!row("M.A", "success", "error:empty system: no equations", "").is_solvable());
        // Compiles to a sound system directly.
        assert!(row("M.B", "success", "ok", "").is_solvable());
        // High-index: singular raw, solvable once reduced. THIS IS HEALTHY.
        assert!(row("M.C", "success", "singular", "ok").is_solvable());
        // Singular and index reduction could not fix it.
        assert!(!row("M.D", "success", "singular", "singular").is_solvable());
        // Did not compile.
        assert!(!row("M.E", "failed:Flatten", "", "").is_solvable());
        // **The 2026-11-07 defect's shape**: an empty system that `prepare_for_solve`
        // admitted trivially. Reduction rescued nothing here, so it is not solvable.
        assert!(
            !row(
                "M.F",
                "success",
                "error:empty system: no equations or unknowns",
                "ok"
            )
            .is_solvable(),
            "an empty system is not made solvable by a reduction that had nothing to do"
        );
    }

    /// **`index_reduced` is measured only on a singular raw system — in the
    /// committed artifact, not just in the code that writes it.**
    ///
    /// The 2026-11-07 survey ran `prepare_for_solve` in every structural-error arm.
    /// It admits an empty system trivially, so 629 empty systems were published as
    /// `index_reduced = ok` with zero blocks beside 105 genuine reductions, and the
    /// column read as reduction rescuing six times what it did. A test of the writer
    /// alone could not see it: the writer is an example binary, and the defect lived
    /// in which arm a call sat in. So this reads the file HRW reads. The floor keeps
    /// it from passing on a missing or truncated artifact, and the second assertion
    /// keeps it from passing on a column that was never measured at all — the state
    /// that column was in from the v0.10.0 rebase until 2026-11-07.
    #[test]
    fn the_committed_survey_reduces_only_singular_systems() {
        let path = crate::manifest_path!("docs", "reports", "msl-survey.csv");
        let text = std::fs::read_to_string(path).expect("the survey artifact is committed");
        let rows = parse_csv(&text);
        assert!(
            rows.len() > 2000,
            "only {} rows; truncated survey",
            rows.len()
        );

        let stray: Vec<String> = rows
            .iter()
            .filter(|r| !r.index_reduced.is_empty() && r.structural != "singular")
            .map(|r| {
                format!(
                    "{} (structural {:?}, index_reduced {:?})",
                    r.name, r.structural, r.index_reduced
                )
            })
            .collect();
        assert!(
            stray.is_empty(),
            "{} rows report an index-reduction result on a system that was not singular, e.g. {:?}",
            stray.len(),
            stray.iter().take(3).collect::<Vec<_>>(),
        );
        assert!(
            rows.iter().any(|r| r.index_reduced == "ok"),
            "no row reports a reduction admitted, so the column measured nothing"
        );
    }

    /// The summary separates the three fates of a singular raw system, because
    /// lumping them is what made the first survey's headline unreportable.
    #[test]
    fn the_summary_separates_rescued_from_still_singular() {
        let rows = vec![
            row("M.A", "success", "ok", ""),
            row("M.B", "success", "singular", "ok"),
            row("M.C", "success", "singular", "ok"),
            row("M.D", "success", "singular", "singular"),
            row("M.E", "success", "error:empty system: no equations", ""),
            row("M.F", "failed:ToDae", "", ""),
        ];
        let s = Summary::of(&rows);
        assert_eq!(s.total, 6);
        assert_eq!(
            s.rescued_by_reduction, 2,
            "two high-index models were rescued"
        );
        assert_eq!(s.still_singular, 1);
        assert_eq!(s.empty, 1);
        assert_eq!(
            s.solvable, 3,
            "ok + the two rescued — not the five that compiled"
        );
        assert_eq!(s.outcomes[0], ("success".to_owned(), 5));
    }

    /// Failure clustering is stable and specific-before-generic.
    #[test]
    fn causes_cluster_specific_before_generic() {
        assert_eq!(
            cause("unsupported equation form: Connections.branch(port_p.reference, x)"),
            "Connections.* — overdetermined connectors (MLS 9.4)",
            "the generic `unsupported equation form` arm must not win",
        );
        assert_eq!(
            cause("unresolved function call: Modelica.Media.Interfaces.PartialMedium.foo"),
            "Media partial-package pattern",
        );
        assert_eq!(
            cause("unresolved reference: states"),
            "unresolved reference"
        );
        assert_eq!(cause(""), "(no message)");
        assert_eq!(cause("something nobody predicted"), "other");
    }

    /// **A torn final line is recognisable**, which is what `--resume` relies on.
    ///
    /// Rows are flushed individually, so a kill mid-write can leave a partial
    /// last line. The survey's `load_partial` drops any row missing its `name` or
    /// `outcome` and re-surveys it — a resumed run that trusted a half-written
    /// row would carry a corrupt row into a published report.
    #[test]
    fn a_truncated_final_line_parses_as_incomplete_rather_than_plausible() {
        let text = format!(
            "{}\nModelica.A,Component,success,,Blocks,0.5,3,1,0,0,8,ok,,3,0,0,0,0,0,false,0,0\n\
             Modelica.B,Compon",
            SurveyRow::HEADER,
        );
        let rows = parse_csv(&text);
        assert_eq!(
            rows.len(),
            2,
            "both lines parse; the torn one is filtered by its emptiness"
        );
        assert_eq!(rows[0].outcome, "success");
        assert_eq!(rows[0].n_equations, Some(3));

        let complete: Vec<&SurveyRow> = rows
            .iter()
            .filter(|r| !r.name.is_empty() && !r.outcome.is_empty())
            .collect();
        assert_eq!(
            complete.len(),
            1,
            "the torn row must not survive the filter"
        );
        assert_eq!(complete[0].name, "Modelica.A");
    }

    /// **A column that measures nothing is reported.**
    ///
    /// This is the `n_event_eq` defect, generalised: that column was zero across
    /// 2,237 successes because it counted events where events do not live, and
    /// it survived into a published artifact because nothing asked whether any
    /// column ever fired.
    #[test]
    fn a_column_that_is_always_zero_is_reported() {
        let mut a = row("M.A", "success", "ok", "");
        let mut b = row("M.B", "success", "ok", "");
        for r in [&mut a, &mut b] {
            r.n_equations = Some(7);
            r.n_coupled = Some(3);
            // The defect's shape: present on every row, and always zero.
            r.n_event_conditions = Some(0);
            r.n_discrete_updates = Some(0);
        }
        let dead = all_zero_columns(&[a.clone(), b.clone()]);
        assert!(dead.contains(&"n_event_conditions"), "{dead:?}");
        assert!(dead.contains(&"n_discrete_updates"), "{dead:?}");
        assert!(
            !dead.contains(&"n_equations"),
            "a measuring column must not be flagged: {dead:?}"
        );
        assert!(!dead.contains(&"n_coupled"), "{dead:?}");

        // One non-zero row is enough to clear it — the check asks whether the
        // column *can* fire, not whether it usually does.
        b.n_event_conditions = Some(1);
        let dead = all_zero_columns(&[a, b]);
        assert!(!dead.contains(&"n_event_conditions"), "{dead:?}");

        // A column nobody measured is absent, not dead: `None` everywhere means
        // "not applicable to this corpus", which is different from "always zero".
        let bare = row("M.C", "failed:Flatten", "", "");
        assert!(!all_zero_columns(&[bare]).contains(&"n_equations"));
    }

    #[test]
    fn names_yield_their_package_and_kind() {
        assert_eq!(package_of("Modelica.Fluid.Examples.Tank"), "Fluid");
        assert_eq!(package_of("Complex"), "Complex");
        assert_eq!(classify("Modelica.Fluid.Examples.Tank"), "Examples");
        assert_eq!(
            classify("Modelica.Fluid.Interfaces.PartialTwoPort"),
            "Interfaces"
        );
        assert_eq!(
            classify("Modelica.Electrical.Analog.Basic.Resistor"),
            "Component"
        );
    }

    /// The column rules that need no compiled model: a source analysis that is not
    /// singular measures no reduction, a preparation that stopped before any
    /// analysis reports its own error, and blocks exist only for a lowered system.
    #[test]
    fn run_columns_follow_the_rules_without_a_model() {
        use rumoca_phase_structural::StructuralError;
        let empty: Result<rumoca_phase_structural::StructuralReport, StructuralError> =
            Err(StructuralError::EmptySystem);
        let cols =
            RunColumns::from_run(Some(&empty), false, Some("refused".into()), Some((1, 0, 0)));
        assert_eq!(
            cols.structural,
            "error:empty system: no equations or unknowns"
        );
        assert_eq!(
            cols.index_reduced, "",
            "only a singular analysis measures reduction"
        );
        assert_eq!(cols.blocks, None, "no lowered system, so no blocks");

        let cols = RunColumns::from_run(None, false, Some("a transform refused".into()), None);
        assert_eq!(cols.structural, "error:a transform refused");

        let cols = RunColumns::from_run(None, true, None, Some((3, 1, 2)));
        assert_eq!(cols.structural, "error:no source analysis was recorded");
        assert_eq!(cols.blocks, Some((3, 1, 2)));
    }

    /// **The survey's structural columns describe the run that simulates.**
    ///
    /// Every test model that reaches a DAE goes through [`RunColumns::of`], and two
    /// things must hold against evidence the survey did not write:
    ///
    /// 1. **A model that integrates is never called unsolvable.** The integration
    ///    is Rumoca's, recorded in the committed manifest's `simulation.simulated`.
    ///    The survey before 2026-11-28 failed this on `CartesianPendulum`, which
    ///    read `singular` / `singular` from `prepare_for_solve` on the DAE as
    ///    compiled while the real run's state selection recovers and integrates it.
    /// 2. **The block columns are the prepared system's**, compared with the Index
    ///    reduction tab's `after`, which the worker's real-path tests tie to the
    ///    run the simulation integrates.
    ///
    /// Must-fire: run on 2026-11-28 with [`RunColumns::of`] reading the DAE as
    /// compiled again (`build_structural_report` and `prepare_for_solve`), it failed
    /// on `CartesianPendulum`.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn the_survey_columns_describe_the_run_that_simulates() {
        let notebook = std::path::Path::new(crate::manifest_path!("docs", "test-model-notebook"));
        let mut checked = 0usize;
        let mut problems = Vec::new();
        let mut names: Vec<String> = std::fs::read_dir(notebook)
            .expect("test-model notebook")
            .flatten()
            .filter(|e| e.path().join("trace/manifest.json").is_file())
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .collect();
        names.sort();
        for name in names {
            let manifest: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(notebook.join(&name).join("trace/manifest.json"))
                    .expect("manifest"),
            )
            .expect("manifest json");
            let simulated = manifest["simulation"]["simulated"].as_bool() == Some(true);
            let crate::worker::FromWorker::Compiled { stages, dae, .. } =
                crate::worker::test_msl::compile_test_model_shared(&name)
            else {
                continue;
            };
            let Some(dae) = dae else { continue };
            checked += 1;
            let cols = RunColumns::of(&dae);
            let row = SurveyRow {
                outcome: "success".to_owned(),
                structural: cols.structural.clone(),
                index_reduced: cols.index_reduced.clone(),
                ..Default::default()
            };
            if simulated && !row.is_solvable() {
                problems.push(format!(
                    "{name}: integrates, but the survey says structural {:?}, index_reduced {:?}",
                    cols.structural, cols.index_reduced
                ));
            }
            let after_blocks = stages
                .index_reduction
                .value
                .as_ref()
                .and_then(|v| v["after"]["blocks"].as_array())
                .map(Vec::len);
            if cols.blocks.map(|(n, _, _)| n) != after_blocks {
                problems.push(format!(
                    "{name}: survey blocks {:?}, Index reduction's after {:?}",
                    cols.blocks, after_blocks
                ));
            }
        }
        assert!(checked >= 20, "only {checked} test models reached a DAE");
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// A row for a model the watchdog stopped says why, round-trips, and never
    /// counts as solvable.
    #[test]
    fn an_unmeasured_row_says_why_and_is_not_solvable() {
        let row = SurveyRow::unmeasured(
            "Modelica.Blocks.Examples.Noise.Utilities.Parts.MotorWithCurrentControl",
            "aborted:proc-ceiling",
        );
        assert_eq!(row.package, "Blocks");
        assert!(!row.is_solvable());
        let text = format!("{}\n{}\n", SurveyRow::HEADER, row.to_csv());
        let parsed = parse_csv(&text);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].outcome, "aborted:proc-ceiling");
        assert_eq!(parsed[0].name, row.name);
    }

    /// **The merge refuses every stale or short part, and passes a clean run.**
    ///
    /// Each refusal is provoked on its own against a clean baseline, so a guard that
    /// went quiet fails by name: a part with no sidecar (its shard died), a part file
    /// and a sidecar older than the run's start (an earlier run's leftovers — the
    /// 2026-11-06 failure), shards that disagree on the corpus, and a merge short of it.
    #[test]
    fn the_merge_refuses_stale_or_short_parts() {
        let since = 1_000;
        let sidecar = |generated: u64, available: u64| {
            Some(format!(
                "{{\"generated_unix\": {generated}, \"models_available\": {available}}}"
            ))
        };
        let part = |path: &str, modified: u64, meta: Option<String>| MergePart {
            path: path.to_owned(),
            modified_unix: Some(modified),
            sidecar: meta,
        };
        let clean = vec![
            part("part-0.csv", 1_100, sidecar(1_100, 10)),
            part("part-1.csv", 1_200, sidecar(1_200, 10)),
        ];
        assert_eq!(merge_refusals(&clean, since, 10), Vec::<String>::new());

        let refused = |parts: Vec<MergePart>, rows: usize, needle: &str| {
            let why = merge_refusals(&parts, since, rows);
            assert!(
                why.iter().any(|w| w.contains(needle)),
                "expected a refusal containing {needle:?}, got {why:?}"
            );
        };
        let mut no_sidecar = clean.clone();
        no_sidecar[1].sidecar = None;
        refused(no_sidecar, 10, "part-1.csv: no sidecar (part-1.meta.json)");

        let mut old_file = clean.clone();
        old_file[0].modified_unix = Some(999);
        refused(old_file, 10, "part-0.csv: last written at 999");

        let mut old_sidecar = clean.clone();
        old_sidecar[0].sidecar = sidecar(500, 10);
        refused(old_sidecar, 10, "sidecar was written at 500");

        let mut disagree = clean.clone();
        disagree[1].sidecar = sidecar(1_200, 9);
        refused(disagree, 10, "disagree on the corpus size");

        refused(clean.clone(), 9, "9 distinct models, but the corpus");
        refused(clean, 11, "11 distinct models");
    }
}

/// Does this row match the filter text?
///
/// **Deliberately simple, and the reason is who the filter is for.** Claude
/// queries the survey CSV directly with real tooling when composing a
/// just-in-time curriculum (`docs/ideas.md` #53) — it does not need a UI. This
/// filter exists so *Doug* can find a model by mouse among 2,626, which wants
/// substring search and little else. Building every curriculum axis as a control
/// would be building the curriculum feature #53 says not to build, one widget at
/// a time.
///
/// Case-insensitive, and matches the **name or the outcome**, so `failed` and
/// `Spice3` are both useful queries. Whitespace-separated terms must **all**
/// match, which makes `spice3 success` a narrowing rather than a widening.
pub fn matches_filter(row: &SurveyRow, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    let name = row.name.to_lowercase();
    let outcome = row.outcome.to_lowercase();
    needle
        .split_whitespace()
        .all(|term| name.contains(term) || outcome.contains(term))
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn row(name: &str, outcome: &str) -> SurveyRow {
        SurveyRow {
            name: name.into(),
            outcome: outcome.into(),
            ..Default::default()
        }
    }

    /// The filter narrows, reports both verdicts, and treats terms as AND.
    ///
    /// **Must-fire:** a filter that matched everything would look identical to no
    /// filter at all, and a list of 2,626 rows reads as "search is broken".
    #[test]
    fn the_filter_narrows_and_both_verdicts_fire() {
        let rows = [
            row("Modelica.Electrical.Spice3.Examples.Oscillator", "success"),
            row("Modelica.Electrical.Analog.Basic.Resistor", "success"),
            row("Modelica.Fluid.Examples.Tank", "failed:Flatten"),
        ];

        assert_eq!(
            rows.iter().filter(|r| matches_filter(r, "")).count(),
            3,
            "an empty filter matches everything"
        );
        assert_eq!(
            rows.iter().filter(|r| matches_filter(r, "spice3")).count(),
            1,
            "a name substring narrows"
        );
        assert_eq!(
            rows.iter().filter(|r| matches_filter(r, "SPICE3")).count(),
            1,
            "and is case-insensitive"
        );
        assert_eq!(
            rows.iter().filter(|r| matches_filter(r, "failed")).count(),
            1,
            "the outcome is searchable, which is how you find what broke"
        );
        assert_eq!(
            rows.iter()
                .filter(|r| matches_filter(r, "electrical success"))
                .count(),
            2,
            "terms are AND, so adding one narrows"
        );
        assert_eq!(
            rows.iter()
                .filter(|r| matches_filter(r, "spice3 fluid"))
                .count(),
            0,
            "and a contradictory pair matches nothing rather than everything"
        );
    }
}
