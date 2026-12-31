//! **The report: one model's compile, written as a single HTML page.**
//!
//! `hrw --report --file <Model.mo>` (or `--msl <Qualified.Name>`, or `--scenario
//! <rumoca-scenario.toml>` for a model as a scheduled scenario runs it) compiles the model
//! on the same path the app's worker runs ([`crate::worker::compile_file`],
//! [`crate::worker::WorkerState::compile_model_by_name`]) and writes what every
//! compilation stage produced into one self-contained page, laid out as live HRW's
//! stage tabs and sub-view tabs (`DECISIONS.md`, 2026-12-04 night): each stage's
//! outcome, note and provenance, its Summary, its value as an expandable tree, the
//! stage-specific views and replays, the Simulation tab's run, and an embedded source
//! panel. No window opens.
//!
//! # Why a report, and why it is shaped like Rumoca's
//!
//! Doug, 2026-12-02: a browser page in a VS Code tab gives far better text selection
//! than HRW's egui window had then, and keeps the question and its context in one
//! window. Rumoca already writes its simulation results the same way
//! (`rumoca sim --output`, built by
//! `rumoca_sim::web::build_results_html_document`): the data is embedded in the page,
//! so the file needs no server and can be kept, attached or compared. The VS Code
//! command *HRW: Open Report* (`hrw/vscode-extension`) runs this
//! mode on the open `.mo` file and shows the result in a tab.
//!
//! # What it shows, and what it must not claim
//!
//! The values are the stages' own [`crate::worker::Stage::value`]s, the same JSON the
//! app's tree inspector and the bridge's stage files show, so this page adds no fact
//! of its own. The outcome and provenance are copied from the stage, never inferred,
//! and a stage that was not reached says so in its note
//! ([`crate::worker::Stage::says_not_reached`]) rather than looking empty.
//!
//! # Exporting from live HRW
//!
//! *File → Export report* in the app writes the compile on screen
//! through [`export_report`], the same writer `--report` uses, and then asks the
//! extension to open the page ([`request_open`], answered through
//! [`read_open_ack`]). Nothing is compiled again, so the page is the run Doug
//! was looking at (his decision, 2026-12-03: an export is a fuller context
//! capture, and questions are asked from it).
//!
//! # Gathering items for a question
//!
//! In a VS Code tab, every stage and tree row has a `+`, and selected text has an
//! *Add to question* button. The page keeps the gathered items in a tray and posts
//! the whole set to the extension on every change, which writes
//! `.hrw-bridge/report-items.json`. Doug then types his question in the Claude
//! chat, and the prompt hook prints the items with that message, once
//! (`context_hook::report_items`). Doug chose this split on 2026-12-03: the page
//! assembles the noun, the chat carries the verb (charter Decision 8).
//!
//! **An item names a node; it does not copy one.** The page sends a stage key and a
//! path, and the hook looks the value up in Rust ([`value_at`]) in the JSON written
//! beside the page ([`data_path`]), so the lookup is tested code and the page only
//! draws. Both files carry the same `report_id`, so an item gathered from an older
//! report is detected rather than resolved against a newer one, where its path may
//! name a different node. Opened outside VS Code no `+` is shown, since nothing
//! would receive it.

use std::path::{Path, PathBuf};

use crate::worker::{FromWorker, Outcome, Provenance, Stage, StageBundle, StageKind, WorkerState};

/// Which model to compile: a file, or a class in the loaded libraries.
///
/// Two explicit forms, never guessed from the string's shape (`docs/identity-and-provenance.md`
/// forbids deciding identity from what a name looks like).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A `.mo` file; the worker compiles the model it declares.
    File(PathBuf),
    /// A fully qualified class name in the libraries, such as an MSL example.
    Msl(String),
    /// A scenario (`rumoca-scenario.toml`), opened as `rumoca sim -c` runs it: the model
    /// it names, with stages 7–12 from the scheduled run's preparation
    /// (`worker::compile_scenario`).
    Scenario(PathBuf),
}

/// A parsed `--report` command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportArgs {
    pub target: Target,
    /// Which of the file's models to compile (`--model`, as `rumoca` takes it). `None`
    /// lets Rumoca's inference choose; only a `--file` target takes one.
    pub model: Option<String>,
    /// Where to write the page. Defaults to `.hrw-bridge/reports/<model>.html`, or
    /// `<model>.<walk>.html` with a walk, so an answer never overwrites the plain report.
    pub out: Option<PathBuf>,
    /// A walk-through to embed ([`Walk`]): every stop is checked against the report's
    /// data before anything is written.
    pub walk: Option<PathBuf>,
    /// Ask VS Code to open the page once written, and wait for it to say so.
    pub open: bool,
}

const USAGE: &str = "usage: hrw --report (--file <Model.mo> [--model <Name>] | --msl <Qualified.Name> \
     | --scenario <rumoca-scenario.toml>) [--walk <walk.json>] [--out <page.html>] [--open]";

/// Parse the arguments after the program name.
///
/// `Ok(None)` when `--report` is absent, so the app starts as usual; `Err` carries
/// the usage message when `--report` is present but its target is missing or doubled.
pub fn parse_args(args: &[String]) -> Result<Option<ReportArgs>, String> {
    if !args.iter().any(|a| a == "--report") {
        return Ok(None);
    }
    let value = |flag: &str| -> Result<Option<String>, String> {
        match args.iter().position(|a| a == flag) {
            None => Ok(None),
            Some(i) => args
                .get(i + 1)
                .filter(|v| !v.starts_with("--"))
                .cloned()
                .map(Some)
                .ok_or_else(|| format!("{flag} needs a value\n{USAGE}")),
        }
    };
    let target = match (value("--file")?, value("--msl")?, value("--scenario")?) {
        (Some(file), None, None) => Target::File(PathBuf::from(file)),
        (None, Some(name), None) => Target::Msl(name),
        (None, None, Some(scenario)) => Target::Scenario(PathBuf::from(scenario)),
        (None, None, None) => {
            return Err(format!(
                "--report needs --file, --msl or --scenario\n{USAGE}"
            ));
        }
        _ => return Err(format!("give one of --file, --msl and --scenario\n{USAGE}")),
    };
    let model = value("--model")?;
    if model.is_some() && !matches!(target, Target::File(_)) {
        return Err(format!("--model names a class of a --file\n{USAGE}"));
    }
    Ok(Some(ReportArgs {
        target,
        model,
        out: value("--out")?.map(PathBuf::from),
        walk: value("--walk")?.map(PathBuf::from),
        open: args.iter().any(|a| a == "--open"),
    }))
}

/// Run `--report` if the command line asks for it: `None` when it does not, so the
/// caller starts the app; otherwise the process exit code (0 written, 1 failed, 2 usage).
pub fn run_from_args(args: &[String]) -> Option<i32> {
    let parsed = match parse_args(args) {
        Ok(None) => return None,
        Ok(Some(parsed)) => parsed,
        Err(usage) => {
            eprintln!("{usage}");
            return Some(2);
        }
    };
    match write_report(&parsed) {
        Ok(path) => {
            if parsed.open {
                // Said either way, on stderr: a page that silently did not open would
                // read as "nothing to show".
                match open_in_vscode(Path::new(crate::bridge::BRIDGE_DIR), &path) {
                    Ok(()) => eprintln!("opened in VS Code"),
                    Err(why) => eprintln!("written, but not opened in VS Code: {why}"),
                }
            }
            // The last stdout line is the page's path, for the VS Code command to open.
            println!("{}", path.display());
            Some(0)
        }
        Err(error) => {
            eprintln!("report failed: {error}");
            Some(1)
        }
    }
}

/// **The stop time of the report's run**, by the window's rule (`take_model_stop_time` in
/// `gpui/src/window/run.rs`): a walk's own `t_end` first, then the model's
/// `experiment(StopTime = …)`, then the default. Until 2026-12-23 the report skipped the
/// model's, so a report of HCF's `Night` showed 2 of the 50 seconds it declares.
///
/// A declared stop time HRW cannot run is not used, and the second value says so, as the
/// window's notice does; a walk's out-of-range `t_end` is refused by the caller instead.
pub fn report_stop_time(walk: Option<f64>, declared: Option<f64>) -> (f64, Option<String>) {
    if let Some(t) = walk {
        return (t, None);
    }
    let default = crate::worker::DEFAULT_SIM_T_END;
    match declared {
        Some(t) if crate::links::refuse_stop_time(t).is_none() => (t, None),
        Some(t) => {
            let range = crate::simulation_view::SIM_T_END_RANGE;
            (
                default,
                Some(format!(
                    "The model declares experiment(StopTime = {t}), outside the {} to {} s \
                     HRW can run, so the report's run stops at {default} s",
                    range.start(),
                    range.end(),
                )),
            )
        }
        None => (default, None),
    }
}

/// Compile the target and write its page; returns where the page was written.
///
/// A compile that stops at some stage still produces a page: the stopping stage
/// shows `failed` with Rumoca's error, which is the point of looking. Only a failure
/// to load the libraries or to write the file is an `Err`.
pub fn write_report(args: &ReportArgs) -> Result<PathBuf, String> {
    let (result, source) = match &args.target {
        // `compile_file` is the app worker's compile minus the thread, as
        // `tools/gen_trace` uses it.
        Target::File(file) => (
            crate::worker::compile_file_as(file, args.model.as_deref(), crate::msl_roots())?,
            file.display().to_string(),
        ),
        Target::Msl(name) => {
            let mut state = WorkerState::new();
            state.load_libraries(crate::msl_roots())?;
            (
                state.compile_model_by_name(name, &|_: FromWorker| {}),
                name.clone(),
            )
        }
        // The reply names the scenario's model file, which is what the source panel shows.
        Target::Scenario(scenario) => {
            let result = crate::worker::compile_scenario(scenario, crate::msl_roots())?;
            let source = match &result {
                FromWorker::Compiled { path, .. } => path.display().to_string(),
                _ => scenario.display().to_string(),
            };
            (result, source)
        }
    };
    let compiled = crate::compiled::Compiled::from_message(result)
        .map_err(|_| "the worker returned no compilation result".to_owned())?;
    let model = compiled.model.clone().unwrap_or_else(|| source.clone());
    let walk = match &args.walk {
        Some(file) => Some(read_walk(file)?),
        None => None,
    };
    // The Simulation tab's run, on this thread right after the compile: to the walk's
    // stop time when it names one, as a tour of a long run needs.
    let (t_end, stop_note) = report_stop_time(
        walk.as_ref().and_then(|w| w.t_end),
        compiled.experiment_stop_time,
    );
    if let Some(note) = stop_note {
        eprintln!("{note}");
    }
    if !crate::simulation_view::SIM_T_END_RANGE.contains(&t_end) {
        return Err(format!(
            "the walk's t_end {t_end} is outside the stop times a run accepts ({:?})",
            crate::simulation_view::SIM_T_END_RANGE
        ));
    }
    let simulation = simulate_for_report(&args.target, &model, &compiled.stages, t_end);
    let out = args.out.clone().or_else(|| {
        let stem = args
            .walk
            .as_ref()?
            .file_stem()?
            .to_string_lossy()
            .into_owned();
        Some(
            Path::new(crate::bridge::BRIDGE_DIR)
                .join("reports")
                .join(format!("{model}.{stem}.html")),
        )
    });
    let mut data = page_data(
        &model,
        &source,
        // Just compiled from this file, so reading it now reads what was compiled. (A
        // library model names no file here, so its page has no source panel.)
        None,
        &compiled.stages,
        compiled.sheet.as_ref(),
        &compiled.captures(),
        compiled.construction.as_ref(),
        &compiled.references,
        simulation.as_ref(),
    );
    // A scenario's run is a co-simulation, which this command does not make: its
    // Simulation tab says why there is no run, as not run rather than failed.
    if matches!(args.target, Target::Scenario(_)) && compiled.stages.solve_lowering.value.is_some()
    {
        mark_not_run(&mut data, SCENARIO_RUN_NOT_SHOWN);
    }
    let walks: Vec<(&Walk, String)> = walk.iter().map(|w| (w, String::new())).collect();
    write_page(data, &model, &source, &walks, (0, None), out)
}

/// **Say on a page that its model was not run, and why**: its Simulation tab is drawn
/// as not run, never as a failure, since nothing failed.
pub fn mark_not_run(data: &mut serde_json::Value, why: &str) {
    data["simulation"] = crate::simulation_view::to_json(None, Some(why));
}

/// **What the compile captured, for the report's views and replays**: connection
/// expansion (the Flatten view, Connections ▶), the structural searches (Matching ▶, BLT ▶,
/// Tearing ▶) and the history-operator sites (pre() lowering ▶) — each from the run the
/// stages came from, exactly as live HRW holds them.
pub struct ReportCaptures<'a> {
    pub connection: &'a [rumoca_phase_flatten::connections::trace::ConnectionFrame],
    pub structural: &'a crate::worker::StructuralFrames,
    pub pre_lowering: &'a [crate::pre_lowering_anim::PreLoweringSite],
    /// What Parse did (`crate::parse_view`): Parse's Summary table and narrative.
    pub parse: Option<&'a crate::parse_view::ParseFacts>,
}

/// The variables a report offers for following: every variable the equation
/// sheet classifies, which is the list live HRW offers (`App::known_variables`,
/// built from the same sheet). Empty when the compile stopped before the sheet.
pub fn followable_names(sheet: Option<&crate::equation_sheet::EquationSheet>) -> Vec<String> {
    sheet
        .map(|s| s.variables.iter().map(|v| v.name.clone()).collect())
        .unwrap_or_default()
}

/// Write the page and its JSON for a compile that has already run; returns the
/// page's path. **The one writer of reports**: `--report` calls it after compiling,
/// and live HRW's *Export report* calls it with the stages on screen,
/// so an export is exactly the run Doug was looking at, never a recompile.
/// `out` defaults to `.hrw-bridge/reports/<model>.html`.
pub fn export_report(
    model: &str,
    source: &str,
    source_text: Option<&str>,
    stages: &StageBundle,
    sheet: Option<&crate::equation_sheet::EquationSheet>,
    captures: &ReportCaptures<'_>,
    construction: Option<&crate::dae_construction::DaeConstruction>,
    references: &crate::source_mentions::SourceReferences,
    simulation: Option<&crate::simulation_view::ReportSimulation>,
    out: Option<PathBuf>,
) -> Result<PathBuf, String> {
    export_report_with_walk(
        model,
        source,
        source_text,
        stages,
        sheet,
        captures,
        construction,
        references,
        simulation,
        &[],
        (0, None),
        out,
    )
}

/// **Everything a compile has to show, as data**: each stage's outcome and IR, every
/// view's contents, the tabs that offer them, and the run. The report page is drawn from
/// this and nothing else, and so is the GPUI window (charter v1.24), which is what holds
/// the two to the same facts: neither computes, both draw.
///
/// `source_text` is the text to show when the caller has it; otherwise the file is read.
#[allow(
    clippy::too_many_arguments,
    reason = "one argument per record the compile hands over; a struct would only rename them"
)]
pub fn page_data(
    model: &str,
    source: &str,
    source_text: Option<&str>,
    stages: &StageBundle,
    sheet: Option<&crate::equation_sheet::EquationSheet>,
    captures: &ReportCaptures<'_>,
    construction: Option<&crate::dae_construction::DaeConstruction>,
    references: &crate::source_mentions::SourceReferences,
    simulation: Option<&crate::simulation_view::ReportSimulation>,
) -> serde_json::Value {
    // The names offered for following: the sheet's variables, as live HRW offers.
    let followable = &followable_names(sheet)[..];
    let mut data = report_data(model, source, stages, followable);
    // What Simplify did (`crate::simplify_view`), from the Simplify stage's own record:
    // its Summary tab's lines, and the evidence its Transforms tab draws.
    let simplify = stages
        .simplify
        .value
        .as_ref()
        .and_then(crate::simplify_view::SimplifyView::build);
    if let Some(view) = &simplify {
        data["simplify_view"] = view.to_json();
    }
    // **Every stage's Summary** (Doug, 2026-12-04), from the builders live HRW's Summary
    // tab uses (`App::summary_lines`): DAE construction's for DAE, Simplify's view for
    // Simplify, `crate::stage_summaries` for the rest. Structural and Index Reduction
    // draw their own (`structural_view`, `index_reduction_view`).
    let mut summaries = serde_json::Map::new();
    for &kind in StageKind::COMPILATION {
        let lines = match kind {
            StageKind::Structural | StageKind::IndexReduction => None,
            StageKind::Dae => construction.map(crate::dae_construction::DaeConstruction::summary),
            StageKind::Simplify => simplify
                .as_ref()
                .map(crate::simplify_view::SimplifyView::summary),
            other => crate::stage_summaries::for_stage(other, stages),
        };
        if let Some(lines) = lines {
            summaries.insert(kind.notebook_key(), serde_json::json!(lines));
        }
    }
    data["stage_summaries"] = serde_json::Value::Object(summaries);
    // **Parse's Summary: a table, then the stage's account for this model**
    // (`crate::parse_view`, Doug 2026-12-24), from what the worker saw Parse do. A
    // compile that carries no facts keeps the plain lines above.
    if let Some(facts) = captures.parse
        && let Some(view) = crate::parse_view::ParseView::build(facts, model)
    {
        data["parse_view"] = view.to_json();
        // Every file's tree, for the *Compile unit* view and the walk stops on it.
        data["parse_unit"] = crate::parse_view::unit_tree(&view, facts);
        // What the parser did with each file, for the token and derivation diagrams.
        data["parse_traces"] = crate::parse_view::traces_json(&view, facts);
    }
    // What Index reduction did (`crate::index_reduction_view`): its Summary tab.
    if let Some(view) = stages
        .index_reduction
        .value
        .as_ref()
        .and_then(crate::index_reduction_view::IndexReductionView::build)
    {
        data["index_reduction_view"] = view.to_json();
    }
    // The reducer's search, round by round (`crate::reduction_view`), drawn under that
    // summary, as the window draws it too.
    if let Some(view) = stages
        .index_reduction
        .value
        .as_ref()
        .and_then(crate::reduction_view::ReductionView::from_report)
    {
        data["reduction_view"] = view.to_json();
    }
    // What Structural found (`crate::structural_view`): its Summary tab.
    if let Some(view) = stages
        .structural
        .value
        .as_ref()
        .and_then(|v| crate::structural_view::StructuralView::build(v, simplify.as_ref()))
    {
        data["structural_view"] = view.to_json();
    }
    // The model's source, for the page's source panel (Doug, 2026-12-04: the report
    // takes the window's left-hand source pane, egui's then). A library model's page
    // names no file, so it has none. The text is the caller's when it has it (live HRW's source pane, so the
    // panel is the text that window showed), else the file's.
    let text = source_text
        .map(str::to_owned)
        .or_else(|| std::fs::read_to_string(source).ok());
    // The Simulation tab (`crate::simulation_view`): the run this report carries, or why
    // there is none, with each crossed root named by its source (Solve lowering's spans,
    // in the compile unit's files as the run compiled them).
    let unit: &[(String, String)] = match simulation.map(|s| &s.result) {
        Some(Ok(run)) => &run.unit_sources,
        _ => &[],
    };
    let facts = crate::simulation_view::RunFacts::read(stages.solve_lowering.value.as_ref(), unit);
    data["simulation"] = crate::simulation_view::to_json_with_facts(
        simulation,
        stages
            .solve_lowering
            .value
            .is_none()
            .then_some(NOT_SIMULATED_NO_LOWERING),
        &facts,
    );
    // Spy-plot and Incidence (`crate::report_matrix`), offered by
    // `stage_view::structural_view_offered_by_record`, from the report
    // `stage_view::matrix_reports` picks (the reduced system on Index Reduction, with
    // the raw one beside it when both exist).
    data["matrices"] = matrices_json(stages, followable);
    // The replays (`crate::report_replay`), each where the compile recorded what it plays
    // (`replays_json` says when).
    data["replays"] = replays_json(stages, captures, followable);
    // The compile's own tree of the source, to colour it from (HRW never parses to colour).
    let tree = text
        .as_deref()
        .and_then(|text| parse_tree_of(stages, captures.parse, text));
    if let Some(text) = text.as_deref() {
        data["source_panel"] = source_panel_json(source, text, tree.as_ref());
        // *Find variable*'s first stop: each name's occurrences in that source, by
        // name resolution (`crate::source_mentions`). Absent when the compile
        // reported no resolution for the file, so the page does not claim "none".
        if !references.is_empty() {
            data["follow"]["source_note"] =
                serde_json::json!(crate::source_mentions::SOURCE_COUNT_HOVER);
            data["follow"]["source"] = serde_json::Value::Object(
                crate::source_mentions::mentions_json(references, text, followable)
                    .into_iter()
                    .collect(),
            );
        }
    }
    // The readable Flatten view (`crate::flatten_view`): the equations, linked through
    // Rumoca's own connection sets to the connect lines of the source panel. `frames`
    // are the ones captured during this compile, so the view describes the run on the
    // page.
    let mut flatten_view = None;
    if let Some(flatten) = stages.flatten.value.as_ref() {
        let mut view = crate::flatten_view::build(
            flatten,
            captures.connection,
            stages.resolve.value.as_ref(),
            text.as_deref(),
            tree.as_ref(),
        );
        // The tree Flatten was given (`crate::instance_tree`), from Instantiate's own
        // owner links, beside what Flatten made of it.
        view.tree = stages
            .instantiate
            .value
            .as_ref()
            .and_then(|i| crate::instance_tree::build(i, Some(flatten), model));
        data["flatten_view"] = view.to_json();
        flatten_view = Some(view);
    }
    // The DAE's equation sheet (`equation_sheet_view::sheet_json`), with what DAE
    // construction made each equation from (`sheet_origins`, the builder live HRW uses),
    // each flat equation's text from the Flatten view above.
    if let Some(sheet) = sheet {
        let origins = construction.map(|c| {
            crate::equation_sheet_view::sheet_origins(c, |row| {
                flatten_view
                    .as_ref()
                    .and_then(|v| v.equations.get(row))
                    .map(|e| e.text.clone())
            })
        });
        data["sheet"] = crate::equation_sheet_view::sheet_json(sheet, origins.as_ref(), followable);
    }
    // The readable Instantiate view (`crate::instance_view`): each part's component
    // instance, the class instance it owns, and that body's equations quoted from the
    // files the DAE stage's index names.
    if let Some(instantiate) = stages.instantiate.value.as_ref() {
        let files = stages.dae.value.as_ref().map_or_else(
            crate::instance_view::SourceFiles::default,
            |dae| {
                crate::instance_view::SourceFiles::from_dae(dae, &crate::bridge::workspace_root())
            },
        );
        if let Some(view) = crate::instance_view::build(instantiate, &files) {
            data["instance_view"] = view;
        }
    }
    // The sub-view tabs, in the JSON as on the page (`render_html` derives the same
    // roster), so the JSON beside the page stays the page's own data.
    data["tabs"] = sub_view_tabs(&data);
    data["summary_label"] = serde_json::json!(crate::stage_view::SUMMARY_LABEL);
    data["plots_label"] = serde_json::json!(crate::simulation_view::PLOTS_LABEL);
    // The model's place in its project (`crate::project`): `null` for a plain model or a
    // library model, whose `source` is a name rather than a file.
    data["project"] = crate::project::find(Path::new(source)).to_json();
    // A fresh identity per write: the page and its JSON share it, and the hook
    // refuses to resolve an item whose report_id the JSON no longer carries.
    data["report_id"] = serde_json::Value::String(format!("{model}@{}", now_ms()));
    data
}

/// [`export_report`] with walk-throughs embedded, each `(walk, label)`, opening at walk
/// `start.0`, stop `start.1`. **One walk is checked whole first** ([`attach_walk`]): if any
/// stop fails, nothing is written and the error names each one. **Several** go to
/// [`attach_walks`], where one that fails is left out and named on the page, and only the
/// walk to open at must pass.
#[allow(clippy::too_many_arguments)]
pub fn export_report_with_walk(
    model: &str,
    source: &str,
    source_text: Option<&str>,
    stages: &StageBundle,
    sheet: Option<&crate::equation_sheet::EquationSheet>,
    captures: &ReportCaptures<'_>,
    construction: Option<&crate::dae_construction::DaeConstruction>,
    references: &crate::source_mentions::SourceReferences,
    simulation: Option<&crate::simulation_view::ReportSimulation>,
    walks: &[(&Walk, String)],
    start: (usize, Option<usize>),
    out: Option<PathBuf>,
) -> Result<PathBuf, String> {
    let data = page_data(
        model,
        source,
        source_text,
        stages,
        sheet,
        captures,
        construction,
        references,
        simulation,
    );
    write_page(data, model, source, walks, start, out)
}

/// **Write a report's page and the JSON beside it** from its page data, with walks
/// embedded as [`export_report_with_walk`] says. The page data may be a batch run's or a
/// co-simulation's (`Compiled::export_cosimulation`): only what it carries differs.
pub fn write_page(
    mut data: serde_json::Value,
    model: &str,
    source: &str,
    walks: &[(&Walk, String)],
    start: (usize, Option<usize>),
    out: Option<PathBuf>,
) -> Result<PathBuf, String> {
    match walks {
        [] => {}
        [(walk, _)] => attach_walk_at(&mut data, walk, start.1)?,
        several => attach_walks(&mut data, several, start)?,
    }
    let out = out.unwrap_or_else(|| {
        Path::new(crate::bridge::BRIDGE_DIR)
            .join("reports")
            .join(format!("{model}.html"))
    });
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    // **The page carries the file's name, never its path** (Doug, 2026-12-23: the pages
    // are to be shared, and a path names the machine and its user, and goes stale when a
    // project moves). The full path stays in the JSON beside the page, which stays on this
    // machine and is what the hook reads (`source_path`).
    let json = data_path(&out);
    data["source_path"] = source.into();
    data["source"] = source_file_name(source).into();
    std::fs::write(&json, data.to_string())
        .map_err(|e| format!("write {}: {e}", json.display()))?;
    if let Some(fields) = data.as_object_mut() {
        fields.remove("source_path");
    }
    std::fs::write(&out, render_html(&data))
        .map_err(|e| format!("write {}: {e}", out.display()))?;
    Ok(out)
}

/// A model's source as a shared page names it: the last part of a file's path
/// (`Night.mo`), or a library model's qualified name unchanged, which holds no path.
pub fn source_file_name(source: &str) -> &str {
    source.rsplit(['/', '\\']).next().unwrap_or(source)
}

/// Why a report carries no simulation when the compile stopped short of one.
pub const NOT_SIMULATED_NO_LOWERING: &str =
    "Not simulated: the compile did not reach solve lowering, so there is nothing to integrate.";

/// What a scenario's Simulation tab says in a report with no co-simulation (`hrw --report
/// --scenario`, or an export before one has run): its run is a scheduled co-simulation,
/// which only the window runs, and a batch run of its model would show a run Rumoca never
/// makes for it.
pub const SCENARIO_RUN_NOT_SHOWN: &str = "This model was opened from a scenario, which \
     rumoca sim -c runs as a scheduled co-simulation with its controller. A batch run would \
     not be the scenario's run: start a co-simulation in HRW's window (Start co-simulation), \
     and export the report from there once it has stopped.";

/// **Simulate what a report compiled**, headlessly, to `t_end` (the default, or a walk's) with the
/// model's own tolerance. Called on the compile's thread right after the compile, so the run
/// integrates the preparation the stage tabs show (the retained runtime,
/// `worker::simulate`). `None` when the compile did not reach solve lowering.
fn simulate_for_report(
    target: &Target,
    model: &str,
    stages: &StageBundle,
    t_end: f64,
) -> Option<crate::simulation_view::ReportSimulation> {
    stages.solve_lowering.value.as_ref()?;
    let result = match target {
        Target::File(file) => crate::worker::simulate_file(file, model, t_end, crate::msl_roots()),
        Target::Msl(name) => crate::worker::simulate_library_model(name, t_end, crate::msl_roots()),
        // A batch run here would be a run Rumoca never makes for a scenario, so there is
        // none: the page says why (`mark_not_run`).
        Target::Scenario(_) => return None,
    };
    Some(crate::simulation_view::ReportSimulation {
        result,
        settings: Some((t_end, None)),
    })
}

/// **The replays, as the page and the window play them**: per stage, per sub-view slug,
/// the animation's frames (its `to_json`) with their frame labels. A replay is present
/// where its stage offers it **and** the capture builds an animation; where the capture
/// does not build one, there is no tab. (egui offered the tab on a non-empty capture
/// alone and said in the pane when the animation refused it.)
pub fn replays_json(
    stages: &StageBundle,
    captures: &ReportCaptures<'_>,
    followable: &[String],
) -> serde_json::Value {
    use crate::stage_view::{StructuralView, structural_view_name};
    let mut out = serde_json::Map::new();
    // A replay under its stage and its sub-view's slug (`stage_view::*_view_name`).
    let mut put = |stage: StageKind, view: &str, replay: serde_json::Value| {
        out.entry(stage.notebook_key())
            .or_insert_with(|| serde_json::json!({}))
            .as_object_mut()
            .expect("an object")
            .insert(view.to_owned(), crate::report_replay::labelled(replay));
    };
    // The structural replays, on Structural: offered by the stage half of the offer rule
    // (`stage_view::structural_view_offered_by_stage`) and present when the compile
    // captured frames that build an animation over the Structural incidence matrix.
    let structural = stages.structural.value.as_ref();
    let offered = |v: StructuralView| {
        crate::stage_view::structural_view_offered_by_stage(
            v,
            false,
            crate::stage_view::note_says_singular(stages.structural.note.as_deref()),
        )
    };
    let incidence = structural.and_then(crate::incidence_view::IncidenceMatrix::from_report);
    if offered(StructuralView::MatchingAnim)
        && !captures.structural.matching.is_empty()
        && let Some(anim) = incidence.as_ref().and_then(|m| {
            crate::matching_anim::MatchingAnimation::from_captured_frames(
                m,
                &captures.structural.matching,
            )
        })
    {
        put(
            StageKind::Structural,
            structural_view_name(StructuralView::MatchingAnim),
            anim.to_json(followable),
        );
    }
    if offered(StructuralView::TarjanAnim)
        && !captures.structural.tarjan.is_empty()
        && let Some(anim) = incidence.as_ref().and_then(|m| {
            crate::tarjan_anim::TarjanAnimation::from_captured_frames(
                m,
                &captures.structural.matching,
                &captures.structural.tarjan,
            )
        })
    {
        put(
            StageKind::Structural,
            structural_view_name(StructuralView::TarjanAnim),
            anim.to_json(followable),
        );
    }
    if offered(StructuralView::TearingAnim)
        && !captures.structural.tearing.is_empty()
        && let Some(anim) = structural.and_then(|report| {
            crate::tearing_anim::TearingAnimation::from_captured(
                report,
                &captures.structural.tearing,
            )
        })
    {
        put(
            StageKind::Structural,
            structural_view_name(StructuralView::TearingAnim),
            anim.to_json(),
        );
    }
    // Connections ▶, on Flatten, where the compile captured connection expansion.
    if !captures.connection.is_empty() {
        let anim =
            crate::connection_anim::ConnectionAnimation::from_frames(captures.connection.to_vec());
        put(
            StageKind::Flatten,
            crate::stage_view::flatten_view_name(crate::stage_view::FlattenView::Connections),
            anim.to_json(),
        );
    }
    // pre() lowering ▶, on Events, where the compile lowered history operators.
    if !captures.pre_lowering.is_empty() {
        let anim = crate::pre_lowering_anim::PreLoweringAnimation::from_sites(
            captures.pre_lowering.to_vec(),
        );
        put(
            StageKind::Events,
            crate::stage_view::events_view_name(crate::stage_view::EventsView::PreLowering),
            anim.to_json(),
        );
    }
    // Reduction ▶, on Index Reduction, where the stage published a search to step.
    if let Some(value) = stages.index_reduction.value.as_ref()
        && value["search"].as_array().is_some_and(|a| !a.is_empty())
        && let Some(anim) = crate::reduction_anim::ReductionAnimation::from_report(value)
    {
        put(
            StageKind::IndexReduction,
            structural_view_name(StructuralView::Animate),
            anim.to_json(),
        );
    }
    serde_json::Value::Object(out)
}

// What the matrix views say around a matrix, and instead of one that is missing.
const BEFORE_HEADING: &str = "Before (raw DAE)";
const AFTER_HEADING: &str = "After (reduced)";
const SPY_BEFORE_NOTE: &str =
    "Spy-plot unavailable (structurally singular \u{2014} no BLT decomposition)";
const NO_SPY: &str = "(the structural report has no BLT blocks to plot)";
const NO_INCIDENCE: &str = "(no incidence data in this report)";
const NO_BEFORE_INCIDENCE: &str = "(no before incidence data)";
const NO_AFTER_INCIDENCE: &str = "(no after incidence data)";

/// **Spy-plot and Incidence for Structural and Index Reduction**, for the page and the
/// window to draw. A stage's entry has `spy` and `incidence` exactly when
/// `stage_view::structural_view_offered_by_record` offers those tabs; each is the view's
/// Rust form, or `{ "absent": <a sentence> }` when the tab is offered and its report has
/// nothing to draw. On Index Reduction with both systems published, `split` holds the
/// Before half drawn beside the reduced one.
pub fn matrices_json(stages: &StageBundle, followable: &[String]) -> serde_json::Value {
    use crate::stage_view::StructuralView;
    let mut out = serde_json::Map::new();
    for stage in [StageKind::Structural, StageKind::IndexReduction] {
        if stages.get(stage).value.is_none() {
            continue;
        }
        let (after, before) = crate::stage_view::matrix_reports(stages, stage);
        let offered = |v| {
            crate::stage_view::structural_view_offered_by_record(stages, stage, v) == Some(true)
        };
        let reduced = stage == StageKind::IndexReduction;
        let absent = |text: &str| serde_json::json!({ "absent": text });
        let mut entry = serde_json::Map::new();
        entry.insert(
            "path".into(),
            serde_json::json!(if reduced { vec!["after"] } else { Vec::new() }),
        );
        if offered(StructuralView::SpyPlot) {
            entry.insert(
                "spy".into(),
                after
                    .and_then(crate::spyplot::Plot::from_report)
                    .map_or_else(|| absent(NO_SPY), |p| p.to_json(followable)),
            );
        }
        let split = reduced && after.is_some() && before.is_some();
        if offered(StructuralView::Incidence) {
            let incidence =
                |report: Option<&serde_json::Value>, missing: &str, follow: &[String]| {
                    report
                        .and_then(crate::incidence_view::IncidenceMatrix::from_report)
                        .map_or_else(|| absent(missing), |m| m.to_report_json(follow))
                };
            if split {
                entry.insert(
                    "incidence".into(),
                    incidence(after, NO_AFTER_INCIDENCE, followable),
                );
                // **No column follows in Before**: a followed name is a
                // name in the reduced model, and a column index belongs to one matrix.
                entry.insert(
                    "before_incidence".into(),
                    incidence(before, NO_BEFORE_INCIDENCE, &[]),
                );
            } else {
                entry.insert(
                    "incidence".into(),
                    incidence(after, NO_INCIDENCE, followable),
                );
            }
        }
        if split {
            entry.insert(
                "split".into(),
                serde_json::json!({
                    "before_heading": BEFORE_HEADING,
                    "after_heading": AFTER_HEADING,
                    "spy_before_note": SPY_BEFORE_NOTE,
                    "before_path": ["before"],
                }),
            );
        }
        out.insert(stage.notebook_key(), serde_json::Value::Object(entry));
    }
    serde_json::Value::Object(out)
}

/// The source panel's data: the file's name, its lines, and their colouring
/// (`source_tokens::colour_lines`, the colouring HRW's own source pane paints), from
/// `tree`, the compile's tree of exactly `text`, or the lexer's alone without one.
pub fn source_panel_json(
    file: &str,
    text: &str,
    tree: Option<&rumoca_ir_ast::StoredDefinition>,
) -> serde_json::Value {
    serde_json::json!({
        "file": Path::new(file).file_name().map_or_else(
            || file.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        ),
        "lines": text.lines().collect::<Vec<_>>(),
        "colours": crate::source_tokens::colours_json(&crate::source_tokens::colour_lines(
            text, tree,
        )),
    })
}

/// **The compile's tree of `text`**, for colouring it: the Parse stage's value, the session's
/// own parse, when that parse was of exactly this text. Parse's facts say so: the opened
/// file was not rewritten before parsing, and the session's text has `text`'s length.
/// Without the facts (a record from before 2026-12-24) there is no telling, so none.
fn parse_tree_of(
    stages: &StageBundle,
    facts: Option<&crate::parse_view::ParseFacts>,
    text: &str,
) -> Option<rumoca_ir_ast::StoredDefinition> {
    let opened = facts?.files.first()?;
    if opened.expanded || opened.bytes != text.len() {
        return None;
    }
    serde_json::from_value(stages.parse.value.clone()?).ok()
}

/// **Each stage's sub-view tabs** (Doug, 2026-12-04: the report takes the window's tabs,
/// egui's then; the GPUI window now reads its sub-tabs from this list). Each tab is
/// `{view, label, hover}`: `view` is the sub-view's slug (`stage_view::*_view_name`, the
/// name `hrw://` links and captures use), `label` and `hover` are what the tab says
/// (`stage_view::*_view_label`). A stage with fewer than two tabs has no row, where a
/// lone tab would offer a choice that does not exist; such a stage shows its pane
/// directly.
///
/// **A sub-view is listed where the page has its data**: every tab has a report form
/// and a replay is listed where [`replays_json`] built one.
pub fn sub_view_tabs(data: &serde_json::Value) -> serde_json::Value {
    use crate::stage_view::*;
    let has = |key: &str| !data[key].is_null();
    let tab = |view: &str, label: &str, hover: Option<&str>| serde_json::json!({ "view": view, "label": label, "hover": hover });
    let tree = || tab("Tree", "Tree", None);
    let mut rows: Vec<(StageKind, Vec<serde_json::Value>)> = Vec::new();
    // Parse: Tree (the opened file's), then every file's tree where the compile carried
    // them (`parse_view::unit_tree`, 2026-12-24).
    if has("parse_unit") {
        rows.push((
            StageKind::Parse,
            vec![tree(), tab(UNIT_VIEW, UNIT_LABEL, Some(UNIT_HOVER))],
        ));
    }
    // A readable view's row: the view, when present, then Tree.
    let readable = |first: Option<serde_json::Value>| -> Vec<serde_json::Value> {
        first.into_iter().chain([tree()]).collect()
    };
    rows.push((
        StageKind::Instantiate,
        readable(has("instance_view").then(|| {
            let v = InstantiateView::Anatomy;
            tab(
                instantiate_view_name(v),
                instantiate_view_label(v),
                Some(INSTANCES_HOVER),
            )
        })),
    ));
    // Flatten: Flat equations, Connections ▶ where the compile captured connection
    // expansion, Tree.
    let mut row = Vec::new();
    if has("flatten_view") {
        let v = FlattenView::FlatEquations;
        row.push(tab(
            flatten_view_name(v),
            flatten_view_label(v),
            Some(FLAT_EQUATIONS_HOVER),
        ));
    }
    if !data["replays"]["flatten"][flatten_view_name(FlattenView::Connections)].is_null() {
        let v = FlattenView::Connections;
        row.push(tab(
            flatten_view_name(v),
            flatten_view_label(v),
            Some(CONNECTIONS_HOVER),
        ));
    }
    row.push(tree());
    rows.push((StageKind::Flatten, row));
    // DAE: Equations on the sheet's presence, then Tree.
    rows.push((
        StageKind::Dae,
        readable(has("sheet").then(|| {
            let v = DaeView::Equations;
            tab(dae_view_name(v), dae_view_label(v), None)
        })),
    ));
    rows.push((
        StageKind::Simplify,
        readable(has("simplify_view").then(|| {
            let v = SimplifyView::Transforms;
            tab(
                simplify_view_name(v),
                simplify_view_label(v),
                Some(TRANSFORMS_HOVER),
            )
        })),
    ));
    // Events: Tree, then pre() lowering ▶ where the compile lowered history operators —
    // a row that opens on Tree.
    if !data["replays"]["events"][events_view_name(EventsView::PreLowering)].is_null() {
        let v = EventsView::PreLowering;
        rows.push((
            StageKind::Events,
            vec![
                tree(),
                tab(
                    events_view_name(v),
                    events_view_label(v),
                    Some(PRE_LOWERING_HOVER),
                ),
            ],
        ));
    }
    // Structural and Index Reduction share one row, in the order below.
    for (stage, key) in [
        (StageKind::Structural, "structural_view"),
        (StageKind::IndexReduction, "index_reduction_view"),
    ] {
        let mut row = Vec::new();
        let matrices = &data["matrices"][stage.notebook_key()];
        let replays = &data["replays"][stage.notebook_key()];
        let replay = |v: StructuralView| !replays[structural_view_name(v)].is_null();
        for (v, present) in [
            (StructuralView::Summary, has(key)),
            (StructuralView::Animate, replay(StructuralView::Animate)),
            (StructuralView::SpyPlot, !matrices["spy"].is_null()),
            (StructuralView::Incidence, !matrices["incidence"].is_null()),
            (
                StructuralView::MatchingAnim,
                replay(StructuralView::MatchingAnim),
            ),
            (
                StructuralView::TarjanAnim,
                replay(StructuralView::TarjanAnim),
            ),
            (
                StructuralView::TearingAnim,
                replay(StructuralView::TearingAnim),
            ),
        ] {
            if present {
                row.push(tab(structural_view_name(v), structural_view_label(v), None));
            }
        }
        row.push(tree());
        rows.push((stage, row));
    }
    // **Summary first, on every stage that has one** (Doug, 2026-12-04); a stage with no row of its own gets `Summary | Tree`. Structural and Index
    // Reduction carry theirs in the row above.
    for &stage in StageKind::COMPILATION {
        if matches!(stage, StageKind::Structural | StageKind::IndexReduction)
            || data["stage_summaries"][stage.notebook_key()].is_null()
        {
            continue;
        }
        let summary = tab("Summary", SUMMARY_LABEL, None);
        match rows.iter_mut().find(|(s, _)| *s == stage) {
            Some((_, row)) => row.insert(0, summary),
            None => rows.push((stage, vec![summary, tree()])),
        }
    }
    serde_json::Value::Object(
        rows.into_iter()
            .filter(|(_, row)| row.len() > 1)
            .map(|(stage, row)| (stage.notebook_key(), serde_json::Value::Array(row)))
            .collect(),
    )
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// HRW asks the VS Code extension to open an exported report by writing this file
/// in the bridge directory (`hrw/vscode-extension/src/extension.ts` watches it).
pub const OPEN_REQUEST_FILE: &str = "report-open-request.json";
/// The extension's reply to an open request, carrying the request's `seq`.
pub const OPEN_ACK_FILE: &str = "report-open-ack.json";

/// Ask VS Code to open `page` in a tab. `seq` identifies this request, so its
/// reply can be told from an older one.
pub fn request_open(
    bridge: &Path,
    page: &Path,
    model: &str,
    source: &str,
    seq: u64,
) -> Result<(), String> {
    let request = serde_json::json!({
        "version": 1,
        "seq": seq,
        "page": page.display().to_string(),
        "model": model,
        "source": source,
    });
    std::fs::create_dir_all(bridge).map_err(|e| format!("create {}: {e}", bridge.display()))?;
    let file = bridge.join(OPEN_REQUEST_FILE);
    std::fs::write(&file, request.to_string()).map_err(|e| format!("write {}: {e}", file.display()))
}

/// What the extension said about open request `seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenAck {
    /// No reply to this request yet (or only a reply to an older one).
    Pending,
    /// The report is open in a VS Code tab.
    Opened,
    /// The extension could not open it, and says why.
    Failed(String),
}

/// Read the extension's reply to request `seq`, consuming it when it is this
/// request's. A reply to another `seq` is left alone and reads as `Pending`.
pub fn read_open_ack(bridge: &Path, seq: u64) -> OpenAck {
    let file = bridge.join(OPEN_ACK_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return OpenAck::Pending;
    };
    let Ok(ack) = serde_json::from_str::<serde_json::Value>(&text) else {
        return OpenAck::Pending;
    };
    if ack["seq"].as_u64() != Some(seq) {
        return OpenAck::Pending;
    }
    let _ = std::fs::remove_file(&file);
    if ack["opened"] == true {
        OpenAck::Opened
    } else {
        OpenAck::Failed(
            ack["error"]
                .as_str()
                .unwrap_or("the extension gave no reason")
                .to_owned(),
        )
    }
}

/// The JSON written beside a page: `Rover.html` → `Rover.json`. It holds exactly
/// the data the page embeds, so the hook can look an item's value up in Rust.
pub fn data_path(page: &Path) -> PathBuf {
    page.with_extension("json")
}

/// One stage of a report's data, by its key (`"dae"`, `"typecheck"`, …).
pub fn stage_in<'a>(data: &'a serde_json::Value, stage_key: &str) -> Option<&'a serde_json::Value> {
    data["stages"]
        .as_array()?
        .iter()
        .find(|s| s["key"].as_str() == Some(stage_key))
}

/// The node an item names: the stage's value, walked key by key along `path`, as
/// the page's `data-path` spells it (object keys, and array indices as decimal
/// strings). `None` when the stage or any step is absent, never a nearby node.
pub fn value_at<'a>(
    data: &'a serde_json::Value,
    stage_key: &str,
    path: &[String],
) -> Option<&'a serde_json::Value> {
    let mut node = stage_in(data, stage_key)?.get("value")?;
    for step in path {
        node = match node {
            serde_json::Value::Object(map) => map.get(step)?,
            serde_json::Value::Array(items) => items.get(step.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(node)
}

/// Rumoca's own word for each outcome, as the page shows it.
fn outcome_word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Ok => "ok",
        Outcome::Flagged => "flagged",
        Outcome::Failed => "failed",
    }
}

fn provenance_word(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Empty => "empty",
        Provenance::Compiler => "compiler",
        Provenance::Hrw => "hrw",
    }
}

/// The page's data: the model, every compilation stage in pipeline order, and
/// where each followable variable is mentioned ([`follow_data`]).
///
/// The roster is [`StageKind::COMPILATION`], so a stage added to the pipeline appears
/// here without an edit, and `every_compilation_stage_is_in_the_report` holds that.
pub fn report_data(
    model: &str,
    source: &str,
    stages: &StageBundle,
    followable: &[String],
) -> serde_json::Value {
    let stage_json = |kind: StageKind, stage: &Stage| {
        serde_json::json!({
            "key": kind.notebook_key(),
            "name": kind.name(),
            "outcome": outcome_word(stage.outcome),
            "provenance": provenance_word(stage.provenance),
            "not_reached": stage.says_not_reached(),
            "note": stage.note,
            "what_went_wrong": crate::error_blocks::error_of(stage)
                .map(|error| what_went_wrong_html(&crate::error_blocks::blocks(error, kind))),
            "value": stage.value,
        })
    };
    serde_json::json!({
        "model": model,
        "source": source,
        "rumoca_version": option_env!("HRW_RUMOCA_VERSION").unwrap_or("unknown"),
        "rumoca_rev": option_env!("HRW_RUMOCA_REV").unwrap_or("unknown"),
        "stages": StageKind::COMPILATION
            .iter()
            .map(|&kind| stage_json(kind, stages.get(kind)))
            .collect::<Vec<_>>(),
        "follow": follow_data(stages, followable),
    })
}

/// **What went wrong**, as the page draws it above a failed stage: the window's summary
/// (`gpui/src/window/stage.rs`, `what_went_wrong`), from the same
/// [`crate::error_blocks::blocks`], so the two surfaces cannot describe one failure
/// differently. Composed here rather than in the page's script, which only inserts it.
///
/// A `<details>` open by default, as the window's fold starts open. Every piece of text
/// is the compiler's or `error_blocks`'s and is escaped; the markup is this function's.
/// Added 2026-12-17: until then a report of a failing model showed the stage's note and
/// tree only.
pub fn what_went_wrong_html(blocks: &[crate::error_blocks::Block]) -> String {
    use crate::error_blocks::Block;
    let e = |text: &str| escape_html(text);
    let mut out = String::from(
        "<details class=\"what-went-wrong\" open><summary>What went wrong</summary>\
         <div class=\"www-body\">",
    );
    for block in blocks {
        let piece = match block {
            Block::Heading(text) => format!("<div class=\"www-heading\">{}</div>", e(text)),
            Block::Message(text) => format!("<div class=\"www-message\">{}</div>", e(text)),
            Block::Text(text) => format!("<div class=\"www-text\">{}</div>", e(text)),
            Block::Guidance(text) => format!("<div class=\"www-guidance\">{}</div>", e(text)),
            Block::Fact {
                label,
                value,
                code,
                alarming,
            } => format!(
                "<div class=\"www-fact{}\"><span class=\"www-label\">{}</span> {}</div>",
                if *alarming { " www-alarming" } else { "" },
                e(label),
                if *code {
                    format!("<code>{}</code>", e(value))
                } else {
                    format!("<span>{}</span>", e(value))
                },
            ),
            Block::List { title, items } => format!(
                "<div class=\"www-list\"><div>{}</div>{}</div>",
                e(title),
                items
                    .iter()
                    .map(|item| format!("<div class=\"www-item\"><code>{}</code></div>", e(item)))
                    .collect::<String>(),
            ),
            Block::Diagnostic {
                severity,
                is_error,
                code,
                message,
                notes,
            } => format!(
                "<div class=\"www-diagnostic\"><div><span class=\"{}\">{}</span>{} {}</div>{}</div>",
                if *is_error { "failed" } else { "flagged" },
                e(severity),
                code.as_deref()
                    .map(|c| format!(" <code>[{}]</code>", e(c)))
                    .unwrap_or_default(),
                e(message),
                notes
                    .iter()
                    .map(|note| format!("<div class=\"www-note\">note: {}</div>", e(note)))
                    .collect::<String>(),
            ),
        };
        out.push_str(&piece);
    }
    out.push_str("</div></details>");
    out
}

/// Following, computed here so the page only draws it: the names offered, and
/// for each stage with a value, each name's mentions as the page's `data-path`s
/// (object keys, and array indices as decimal strings).
///
/// The mentions are [`mentions_by_stage`]'s, which the window's *Find variable* asks
/// too, so the report and the window highlight the same nodes. A stage
/// with no value has no entry, which the page shows as "no IR"; a name a stage
/// never mentions has no entry in that stage, shown as "not mentioned". The
/// difference is the point: a variable vanishing between stages is often the
/// story (`bridge::build_tracking` emits absence for the same reason).
pub fn follow_data(stages: &StageBundle, followable: &[String]) -> serde_json::Value {
    use crate::bridge::Seg;
    let mut names = followable.to_vec();
    names.sort();
    names.dedup();
    let page_path = |path: &[Seg]| -> Vec<String> {
        path.iter()
            .map(|seg| match seg {
                Seg::Key(k) => k.clone(),
                Seg::Index(i) => i.to_string(),
            })
            .collect()
    };
    let mut mentions = serde_json::Map::new();
    for (kind, found) in mentions_by_stage(stages, &names) {
        let Some(found) = found else {
            continue;
        };
        let by_name: serde_json::Map<String, serde_json::Value> = found
            .into_iter()
            .map(|(name, paths)| {
                let paths: Vec<Vec<String>> = paths.iter().map(|p| page_path(p)).collect();
                (name, serde_json::json!(paths))
            })
            .collect();
        mentions.insert(kind.notebook_key(), serde_json::Value::Object(by_name));
    }
    serde_json::json!({ "names": names, "mentions": mentions })
}

/// One stage's mentions: each name it mentions, with the paths where it does.
pub type Mentions = std::collections::BTreeMap<String, Vec<Vec<crate::bridge::Seg>>>;

/// Where each of `names` is mentioned, stage by stage, over every compilation
/// stage in pipeline order: `None` for a stage with no value ("no IR"), and for a
/// stage with one, each name it mentions mapped to its paths (a name it never
/// mentions is absent: "none found").
///
/// **The one computation behind finding a variable, in the report and in HRW.**
/// [`follow_data`] serializes it for the page; the window's *Find variable*
/// (`crate::finding`) calls it with the one name being found. Two drawings, one
/// computation, so the counts and the matches cannot differ between them. The index
/// it builds is held equal to [`crate::bridge::mention_paths`], the plain definition.
pub fn mentions_by_stage(
    stages: &StageBundle,
    names: &[String],
) -> Vec<(StageKind, Option<Mentions>)> {
    StageKind::COMPILATION
        .iter()
        .map(|&kind| {
            // A stage that numbers its variables (the DAE's `storage.variables`)
            // also counts references by number; any other stage, names only.
            let found = stages.get(kind).value.as_ref().map(|value| {
                let numbering = crate::bridge::dae_variable_numbering(value);
                crate::bridge::mention_index_numbered(value, names, numbering.as_deref())
            });
            (kind, found)
        })
        .collect()
}

// ---- Walk-throughs ----

/// **A walk-through**: an ordered list of stops through one report, each a place in
/// the compile with a few sentences about it. Claude writes one in answer to a
/// question (or as a tour, written ahead of time); the page steps through it with
/// ◀ ▶ and opens the tree to each stop (`docs/ideas.md` #94).
///
/// Read from JSON:
///
/// ```json
/// { "title": "Where wheelbase goes",
///   "question": "Why does wheelbase appear twice in the DAE?",
///   "stops": [ { "stage": "dae", "path": ["storage", "variables", 0],
///                "text": "Its row in the variables table…" } ] }
/// ```
///
/// A path is the page's `data-path`: object keys, and array indices as numbers or
/// strings. A stop with an empty path is the whole stage.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Walk {
    pub title: String,
    #[serde(default)]
    pub question: Option<String>,
    /// The stop time the report's run uses, when the walk has plot stops that need a
    /// longer run than the model declares (or the default, `worker::DEFAULT_SIM_T_END`).
    /// Read by `--report` (`report_stop_time`).
    #[serde(default)]
    pub t_end: Option<f64>,
    pub stops: Vec<WalkStop>,
    /// Moments in the modelled system, marked on every plot stop. See [`Moment`].
    #[serde(default)]
    pub moments: Vec<Moment>,
    /// **What the walk builds on, and where to read it first** (Doug, 2026-12-24):
    /// drawn as *Before you start* with the question, each reading from HRW's verified
    /// list ([`crate::prerequisites`]), which the check holds it to.
    #[serde(default)]
    pub prerequisites: Vec<crate::prerequisites::Prerequisite>,
    /// **What the page must say above the walk**: set by the window when it exports a walk
    /// it warns about (written for an earlier text of the model, or about another run),
    /// so a shared page does not present it as current (sweep, 2026-12-23). Never read
    /// from a walk file: a walk cannot vouch for or against itself.
    #[serde(skip)]
    pub warning: Option<String>,
}

impl Walk {
    /// **What the window shows before the first stop**: the question, then *Before you
    /// start* ([`crate::prerequisites`]), as one Markdown note. The page draws the same two
    /// from `question_html` and `before_html`. The check refuses a walk whose prerequisites
    /// do not resolve; since the list can change after the check, the block says what is
    /// wrong rather than go missing.
    pub fn opening_markdown(&self) -> Option<String> {
        let before = match crate::prerequisites::resolve(&self.prerequisites) {
            Ok(list) => crate::prerequisites::to_markdown(&list),
            Err(problems) => Some(format!(
                "**{}**\n\n{}",
                crate::prerequisites::HEADING,
                problems.join("\n\n")
            )),
        };
        match (self.question.clone(), before) {
            (Some(question), Some(before)) => Some(format!("{question}\n\n{before}")),
            (question, None) => question,
            (None, before) => before,
        }
    }
}

/// **A moment in the modelled system, marked on the plots** (Doug, 2026-12-23: *"not
/// only Rumoca event markers but also System event markers"*): what the project's record
/// says happened, and when, in the run's time. Drawn as a solid labelled line beside
/// Rumoca's dashed event markers, so a reader sees which moments the model imposes (a
/// time event at the same instant) and which it computes (a state event nearby, or none).
///
/// Like a [`Story`] it is the project's claim, so it must say where it comes from, and
/// the walk is refused without that. `at` is an expression ([`crate::walk_marks`]), most
/// often a plain number taken from the model's own statement of its time base (`Night.mo`:
/// *"Time zero is 01:23:00"*), and must fall inside the run.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Moment {
    pub at: String,
    /// A few words, drawn on the plot: `"01:23:40 EPS-5 button"`.
    pub label: String,
    /// Where it comes from, as a story's `from`.
    pub from: Vec<String>,
}

/// A [`Moment`] whose time was evaluated against the run.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedMoment {
    pub t: f64,
    pub label: String,
    pub from: Vec<String>,
}

impl CheckedMoment {
    /// What the pointer shows on the moment's line, on both surfaces.
    pub fn detail(&self) -> String {
        format!(
            "In the system: {}\nt = {}\nfrom {}",
            self.label,
            six_figures(self.t),
            self.from.join("; ")
        )
    }
}

/// **Check a walk's moments against a run** (the page data's `simulation` object): each
/// has a label and a source, and its time evaluates inside the run. Every failure is
/// named; [`check_walk`] refuses the whole walk on any of them.
pub fn check_moments(
    simulation: &serde_json::Value,
    walk: &Walk,
) -> Result<Vec<CheckedMoment>, Vec<String>> {
    if walk.moments.is_empty() {
        return Ok(Vec::new());
    }
    let run = crate::walk_marks::Run::from_report(simulation);
    let mut problems = Vec::new();
    let mut moments = Vec::new();
    for (i, moment) in walk.moments.iter().enumerate() {
        let n = i + 1;
        if moment.label.trim().is_empty() {
            problems.push(format!("moment {n}: a moment needs a `label`"));
        }
        if moment.from.iter().all(|f| f.trim().is_empty()) {
            problems.push(format!(
                "moment {n}: a moment must say where it comes from (`from`)"
            ));
        }
        let Some(run) = run.as_ref() else {
            problems.push(format!("moment {n}: the report has no successful run"));
            continue;
        };
        let Some((start, end)) = run.span() else {
            problems.push(format!("moment {n}: the run has no samples"));
            continue;
        };
        match crate::walk_marks::evaluate(&moment.at, run) {
            Ok(t) if t >= start && t <= end => moments.push(CheckedMoment {
                t,
                label: moment.label.clone(),
                from: moment.from.clone(),
            }),
            Ok(t) => problems.push(format!(
                "moment {n}: t = {t} is outside the run ({start} to {end})"
            )),
            Err(error) => problems.push(format!("moment {n}: `{}`: {error}", moment.at)),
        }
    }
    if problems.is_empty() {
        Ok(moments)
    } else {
        Err(problems)
    }
}

/// One stop of a [`Walk`].
#[derive(Debug, Clone, serde::Deserialize)]
pub struct WalkStop {
    /// The stage's key, as the report spells it (`"dae"`, `"flatten"`, …).
    pub stage: String,
    #[serde(default)]
    pub path: Vec<serde_json::Value>,
    /// A node of the Flatten view's instance tree (`crate::instance_tree`), by its
    /// instance path (`"R.p"`; `""` is the root). The stop opens the tree tab with
    /// that node and its ancestors expanded, so the reader sees the tree's shape
    /// rather than a row of the raw tables. Only on a `flatten` stop with no `path`.
    #[serde(default)]
    pub tree: Option<String>,
    /// **A file of Parse's compile unit** (`"Rbmk.mo"`, as the Summary's table names it),
    /// for a `parse` stop on a file other than the opened one: `path` is then in that
    /// file's tree, and the stop opens Parse's *Compile unit* view there (2026-12-24).
    #[serde(default)]
    pub file: Option<String>,
    /// **A diagram drawn from the compile's data** under the stop's prose (2026-12-24):
    /// see [`DiagramSpec`].
    #[serde(default)]
    pub diagram: Option<DiagramSpec>,
    /// **A figure or a film drawn from the run** under the stop's prose (2026-12-27), on
    /// any stop of a walk that has a run: see [`crate::figure::FigureSpec`].
    #[serde(default)]
    pub figure: Option<crate::figure::FigureSpec>,
    /// The Simulation tab's plots, set up for this stop: which curves, over which times.
    /// Only on a `simulation` stop with no `path`. See [`PlotStop`].
    #[serde(default)]
    pub plot: Option<PlotStop>,
    /// Prose: blank lines separate paragraphs, `code` and **bold** are marked. Three
    /// further marks are resolved against the report before the page is written
    /// ([`crate::walk_marks`]): `{{expression}}` is a number read from the run (its
    /// trajectories, solver steps and events), `[[src: text]]` links the one source line
    /// holding `text`, and `[[hrw://… | words]]` links a stage or a node of one.
    pub text: String,
    /// The explanation behind the stop — the mathematics or physics of what `text` points
    /// at — shown beneath it, open, and collapsible. The same marks as `text`.
    #[serde(default)]
    pub why: Option<String>,
    /// What the modelled system is doing at this stop, from the model's own project
    /// (Doug, 2026-12-22: HCF's chapters for `Night`). Shown above `text`. See [`Story`].
    #[serde(default)]
    pub story: Option<Story>,
}

/// **A diagram a stop asks for** (`crate::diagram`): its kind, and where in the compile it
/// is drawn from. The walk names the place; HRW draws what the data holds there.
///
/// - `kind`: `"tree"`, a subtree of a stage's IR, a box per node; `"tokens"`, every token
///   the scanner made on one line; `"derivation"`, the grammar rules the parser applied to
///   one construct. The last two are drawn from the parser's own record of this compile
///   (`parse_view::traces_json`), on a `parse` stop.
/// - `path`: a tree's root, in the stop's stage (or in `file`'s tree).
/// - `file`: a file of Parse's compile unit, on a `parse` stop; the opened file when absent.
/// - `line`: the line of a `tokens` or `derivation` diagram, from 1.
/// - `rule`: a derivation's grammar rule, as `modelica.par` names it (`component_clause`).
/// - `depth`: how many levels below the root to draw (defaults
///   [`crate::diagram::DEFAULT_DEPTH`], [`crate::diagram::DEFAULT_DERIVATION_DEPTH`]).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DiagramSpec {
    pub kind: String,
    #[serde(default)]
    pub path: Vec<serde_json::Value>,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub depth: Option<usize>,
    #[serde(default)]
    pub line: Option<u64>,
    #[serde(default)]
    pub rule: Option<String>,
}

/// **Draw the diagram a stop asks for**, from the report's data: the stage's value (or the
/// compile-unit file's tree) at `spec.path`. Every way it can fail is a refusal naming why.
fn draw_diagram(
    data: &serde_json::Value,
    stage: &str,
    spec: &DiagramSpec,
) -> Result<crate::diagram::Diagram, String> {
    if matches!(spec.kind.as_str(), "tokens" | "derivation") {
        if stage != "parse" {
            return Err(format!("a `{}` diagram is on a `parse` stop", spec.kind));
        }
        // The opened file, as the Summary's table lists it first, unless one is named.
        let opened = data["parse_view"]["files"][0]["path"].as_str();
        let file = spec
            .file
            .as_deref()
            .or(opened)
            .ok_or("no parse trace in the report")?;
        let trace = data["parse_traces"]
            .get(file)
            .ok_or_else(|| format!("no parse trace of `{file}` in the report"))?;
        let line = spec
            .line
            .ok_or_else(|| format!("a `{}` diagram names its `line`", spec.kind))?;
        return if spec.kind == "tokens" {
            crate::diagram::Diagram::tokens(trace, line)
        } else {
            let rule = spec
                .rule
                .as_deref()
                .ok_or("a `derivation` diagram names its `rule`")?;
            let depth = spec
                .depth
                .unwrap_or(crate::diagram::DEFAULT_DERIVATION_DEPTH);
            crate::diagram::Diagram::derivation(trace, line, rule, depth)
        };
    }
    if spec.kind != "tree" {
        return Err(format!(
            "no diagram of kind `{}`: the kinds are `tree`, `tokens` and `derivation`",
            spec.kind
        ));
    }
    let root = match &spec.file {
        Some(file) if stage != "parse" => {
            return Err(format!("a diagram of `{file}` is on a `parse` stop"));
        }
        Some(file) => data["parse_unit"]
            .get(file)
            .ok_or_else(|| format!("no file `{file}` in Parse's compile unit"))?,
        None => stage_in(data, stage)
            .map(|s| &s["value"])
            .filter(|v| !v.is_null())
            .ok_or_else(|| format!("no stage `{stage}` with a tree in the report"))?,
    };
    let path: Vec<String> = spec.path.iter().map(path_step).collect();
    let segs = crate::bridge::segs_of(root, &path)
        .ok_or_else(|| format!("the diagram's path `{}` does not resolve", path.join(" > ")))?;
    let value = crate::bridge::navigate(root, &segs)
        .ok_or_else(|| "the diagram's path does not resolve".to_owned())?;
    let label = path
        .last()
        .cloned()
        .or_else(|| spec.file.clone())
        .unwrap_or_else(|| stage.to_owned());
    crate::diagram::Diagram::tree(
        &label,
        value,
        spec.depth.unwrap_or(crate::diagram::DEFAULT_DEPTH),
    )
}

/// **The engineering layer of a stop**: what the system the model represents is doing
/// here, as the model's project tells it, beside `text`'s account of what Rumoca did.
///
/// It exists because a walk chosen from the mathematics alone misses what the model is
/// for: in `Night` the curves that carry the account are reactivity and the six cores'
/// powers, and nothing mathematical marks them out from the other 270. The two layers
/// stay apart so that each claim keeps its owner: `text` is checked against the run,
/// and `story` is the project's claim, carried with where the project got it.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Story {
    /// The same marks as `text`, so a number in it is still read from the run.
    pub text: String,
    /// Where it comes from: the project's file, and the source that file cites
    /// (`"hcf/chapters/ep2-ch12-the-last-minute.txt; INSAG-7, Annex I, p. 71"`). At least
    /// one, or the walk is refused: an unsourced story is a claim from memory.
    pub from: Vec<String>,
}

/// **What a stop with no story says under *In the system*.** Every stop shows both
/// headings, so a missing story is seen rather than unnoticed (Doug, 2026-12-23: *"It's
/// actually informational to be made aware that nothing was available for a section"*).
pub const NO_STORY: &str = "No story for this stop: the walk cites nothing from the \
                            model's project here.";

/// **What a page says about how far its walks are checked** (Doug, 2026-12-23: a page shared
/// with someone else must not let them read a cited story as a verified one). Shown under
/// the walk panel's head on every page that carries a walk.
pub const WALK_CHECKED_NOTE: &str = "Written by Claude. Its numbers, source lines and links \
     are checked against the compile and run on this page; its sentences, including the In \
     the system stories and what they cite, are not.";

/// A [`Story`] whose marks resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedStory {
    pub prose: String,
    pub from: Vec<String>,
}

/// **A plot stop**: the curves to show and the time window, so the y-axis fits the
/// curves the stop is about (Doug, 2026-12-17: one y-axis for 22 variables of very
/// different sizes shows none of them). `from` and `to` are expressions
/// ([`crate::walk_marks`]), so a window can follow an event the run located — `"first(low.rho_dollars >= 1) - 0.1"` — rather than a time typed in that goes
/// stale when the model changes.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PlotStop {
    pub show: Vec<String>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

/// Whether the page's tree (`TreeNode::to_json`) has a node at `path`.
fn tree_has(node: &serde_json::Value, path: &str) -> bool {
    node["path"] == path
        || node["children"]
            .as_array()
            .is_some_and(|c| c.iter().any(|child| tree_has(child, path)))
}

/// Read a walk file.
pub fn read_walk(file: &Path) -> Result<Walk, String> {
    let text =
        std::fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not a walk: {e}", file.display()))
}

/// A path element as the page spells it: a key, or an index as decimal digits.
fn path_step(step: &serde_json::Value) -> String {
    match step {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Which form a checked walk's prose is written in: HTML for the report's page, Markdown
/// for HRW's window, which draws Markdown notes. The marks resolve the same in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProseForm {
    Html,
    Markdown,
}

impl ProseForm {
    fn render(
        self,
        text: &str,
        run: Option<&crate::walk_marks::Run>,
        source: Option<&[String]>,
        places: crate::walk_marks::Places<'_>,
    ) -> Result<String, Vec<String>> {
        match self {
            Self::Html => crate::walk_marks::render(text, run, source, Some(places)),
            Self::Markdown => crate::walk_marks::render_markdown(text, run, source, Some(places)),
        }
    }
}

/// **Where a walk's `hrw://` link leads in the report's data**, or why it leads nowhere.
/// A link may name a stage (`hrw://stage/Events`) or a node of one
/// (`hrw://stage/Events/node/root_conditions[0]`), parsed by the window's own
/// `links::parse_hrw_link`, so a link that passes here is one the window follows. The node
/// must be in the stage's value ([`value_at`]).
fn place_of(data: &serde_json::Value, url: &str) -> Result<crate::walk_marks::Target, String> {
    use crate::links::HrwLink;
    use crate::walk_marks::Target;
    let (kind, segs) = match crate::links::parse_hrw_link(url) {
        Some(HrwLink::SwitchStage(kind, _)) => (kind, Vec::new()),
        Some(HrwLink::PointAtNode(kind, _, segs)) => (kind, segs),
        // **A link into the code** (a stage walk's, 2026-12-24): a file under the
        // repository and, after `#`, a symbol defined in it. Refused unless both resolve
        // in this checkout, so a walk cannot send Doug to code that is not there.
        Some(HrwLink::OpenSource(target)) => {
            let found = crate::bridge::resolve_source(&target).ok_or_else(|| {
                format!(
                    "no such code in this repository: `{target}` (the path must be a file \
                     under the repository, a `#symbol` must be defined in it, and a \
                     `#line:text` must be on exactly one line)"
                )
            })?;
            let path = target.split('#').next().unwrap_or_default().to_owned();
            return Ok(Target::Code {
                path,
                line: found.line,
            });
        }
        // **A moment on a page of recorded runs** (2026-12-31): refused unless the page has it.
        Some(HrwLink::OpenPage(target)) => {
            crate::bridge::resolve_page(&target)?;
            return Ok(Target::Page);
        }
        // **A breakpoint at a function** (`docs/ideas.md` #103): a Rust or C++ file under the
        // repository and a symbol defined in it, refused unless both resolve.
        Some(HrwLink::ArmBreakpointInCode(target)) => {
            let (_, line) = crate::bridge::resolve_breakpoint(&target).ok_or_else(|| {
                format!(
                    "no breakpoint can go at `{target}` (a Rust or C++ file under the repository, \
                     with the `#symbol` defined in it)"
                )
            })?;
            let path = target.split('#').next().unwrap_or_default().to_owned();
            return Ok(Target::Breakpoint { path, line });
        }
        Some(_) => {
            return Err(
                "a walk links to a stage, a node of one, code (`hrw://src/…`), a breakpoint \
                 (`hrw://breakpoint/src/…`) or a page (`hrw://page/…`)"
                    .to_owned(),
            );
        }
        None => return Err("not a link HRW can follow".to_owned()),
    };
    let stage = kind.notebook_key().to_owned();
    let path: Vec<String> = segs
        .iter()
        .map(|seg| match seg {
            crate::bridge::Seg::Key(key) => key.clone(),
            crate::bridge::Seg::Index(i) => i.to_string(),
        })
        .collect();
    if value_at(data, &stage, &path).is_none() {
        return Err(format!("no such place in {} in this report", kind.name()));
    }
    Ok(Target::Place(crate::walk_marks::Place { stage, path }))
}

/// **A stop that resolved**: where it leads, and its prose with every mark read.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedStop {
    /// The stage's key, as the report spells it (`"dae"`), or `"simulation"`.
    pub stage: String,
    /// The stage's name as the tabs show it.
    pub stage_name: String,
    /// The path in the stage's value, as the page's `data-path` spells it.
    pub path: Vec<String>,
    /// A node of the Flatten view's instance tree.
    pub tree: Option<String>,
    /// A file of Parse's compile unit, whose tree `path` is in.
    pub file: Option<String>,
    /// The diagram drawn under the prose.
    pub diagram: Option<crate::diagram::Diagram>,
    /// The figure drawn from the run, under the prose.
    pub figure: Option<crate::figure::Figure>,
    /// A plot stop's curves and window.
    pub plot: Option<CheckedPlot>,
    /// The prose, in the form asked for.
    pub prose: String,
    pub why: Option<String>,
    /// The engineering layer, shown above the prose.
    pub story: Option<CheckedStory>,
}

/// A plot stop's curves, and its window with the expressions evaluated.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedPlot {
    pub show: Vec<String>,
    pub from: f64,
    pub to: f64,
}

impl CheckedStop {
    /// Whether two stops open the same place, whatever they say about it: a walk whose
    /// prose alone was edited need not move the reader's stages or plots.
    pub fn same_place(&self, other: &Self) -> bool {
        self.stage == other.stage
            && self.path == other.path
            && self.tree == other.tree
            && self.file == other.file
            && self.plot == other.plot
    }

    /// Where the stop is, in a line: `Simulation: low.n, low.a, t = 72.1 to 120`,
    /// `Flatten: the tree > R.p`, `DAE: storage > variables > 0`.
    pub fn place(&self) -> String {
        let at = match (&self.plot, &self.tree) {
            (Some(plot), _) => format!(
                "{}, t = {} to {}",
                plot.show.join(", "),
                six_figures(plot.from),
                six_figures(plot.to)
            ),
            (None, Some(node)) if node.is_empty() => "the tree > (root)".to_owned(),
            (None, Some(node)) => format!("the tree > {node}"),
            (None, None) => {
                let path = if self.path.is_empty() {
                    "(whole stage)".to_owned()
                } else {
                    self.path.join(" > ")
                };
                match &self.file {
                    Some(file) => format!("{file} > {path}"),
                    None => path,
                }
            }
        };
        format!("{}: {at}", self.stage_name)
    }
}

/// A number to six significant figures, trailing zeros dropped: what the page's
/// `+x.toPrecision(6)` writes.
pub(crate) fn six_figures(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return value.to_string();
    }
    let places = (5 - value.abs().log10().floor() as i64).max(0) as usize;
    let text = format!("{value:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Check every stop against the report's data and embed the walk, with its prose
/// rendered. **Refuses the whole walk if any stop does not resolve**, naming each
/// failure: a stop that pointed at nothing, or at the wrong node, is the exact
/// failure the old HRW Answer had (right numbers, wrong places), and the page must
/// never carry one. The checking is [`check_walk`], which HRW's window uses too.
pub fn attach_walk(data: &mut serde_json::Value, walk: &Walk) -> Result<(), String> {
    data["walk"] = walk_json(data, walk)?;
    Ok(())
}

/// **Several walks on one page** (Doug, 2026-12-23: the page carries the model walk and the
/// run's walk alike): each `(walk, label)` checked as [`attach_walk`] checks one, the page
/// offering a choice among those that pass (`walks`, each with its label), opening at walk
/// `start.0`, stop `start.1`. A walk that fails is left out and named, with why, in
/// `walks_left_out`, which the page shows: a shared page must not drop one silently. The
/// walk to open at is no exception (sweep, 2026-12-23: one failing walk failed the whole
/// export); when it is left out, the page opens at the first that passed, at its question.
pub fn attach_walks(
    data: &mut serde_json::Value,
    walks: &[(&Walk, String)],
    start: (usize, Option<usize>),
) -> Result<(), String> {
    let mut list = Vec::new();
    let mut left_out = Vec::new();
    let mut opening = None;
    for (i, (walk, label)) in walks.iter().enumerate() {
        match walk_json(data, walk) {
            Ok(json) => {
                if i == start.0 {
                    opening = Some(list.len());
                }
                list.push(serde_json::json!({ "label": label, "title": walk.title, "walk": json }));
            }
            Err(why) => {
                let first = why.lines().nth(1).unwrap_or(&why).trim().to_owned();
                left_out.push(if label.is_empty() {
                    format!("{}: {first}", walk.title)
                } else {
                    format!("{} ({label}): {first}", walk.title)
                });
            }
        }
    }
    // The walk to open at, or, when it was left out, the first that passed.
    let stop = if opening.is_some() { start.1 } else { None };
    if let Some(at) = opening.or((!list.is_empty()).then_some(0)) {
        let mut walk = list[at]["walk"].clone();
        if let Some(stop) = stop.filter(|s| *s < walk["stops"].as_array().map_or(0, Vec::len)) {
            walk["start"] = stop.into();
        }
        data["walk"] = walk;
        data["walk_index"] = at.into();
    }
    data["walks"] = list.into();
    data["walks_left_out"] = left_out.into();
    Ok(())
}

/// A checked walk as the page carries it.
fn walk_json(data: &serde_json::Value, walk: &Walk) -> Result<serde_json::Value, String> {
    let stops = check_walk(data, &data["simulation"], walk, ProseForm::Html)?;
    let stops: Vec<serde_json::Value> = stops
        .into_iter()
        .map(|stop| {
            serde_json::json!({
                "stage": stop.stage,
                "stage_name": stop.stage_name,
                "path": stop.path,
                "tree": stop.tree,
                "file": stop.file,
                "diagram_svg": stop.diagram.as_ref().map(crate::diagram::Diagram::to_svg),
                "diagram_caption": stop.diagram.as_ref().map(|d| d.caption.clone()),
                "figure": stop.figure.as_ref().map(crate::figure::Figure::to_json),
                "plot": stop.plot.map(|p| serde_json::json!({
                    "show": p.show, "from": p.from, "to": p.to,
                })),
                "html": stop.prose,
                "why_html": stop.why,
                "story": stop.story.map(|s| serde_json::json!({
                    "html": s.prose, "from": s.from,
                })),
            })
        })
        .collect();
    // Checked already, with the stops: a walk whose moments fail never reaches here.
    let moments: Vec<serde_json::Value> = check_moments(&data["simulation"], walk)
        .unwrap_or_default()
        .into_iter()
        .map(|m| serde_json::json!({ "t": m.t, "label": m.label, "detail": m.detail() }))
        .collect();
    // Checked with the stops above; looked up again here, so refused again if the list has
    // changed since.
    let before = crate::prerequisites::resolve(&walk.prerequisites)
        .map_err(|problems| problems.join("\n"))?;
    Ok(serde_json::json!({
        "title": walk.title,
        "question_html": walk.question.as_deref().map(prose_html),
        "before_html": crate::prerequisites::to_html(&before),
        "no_story": NO_STORY,
        "checked_note": WALK_CHECKED_NOTE,
        "warning": walk.warning,
        "stops": stops,
        "moments": moments,
    }))
}

/// [`attach_walk`], opening the page at stop `start` (from 0) rather than at the question:
/// the stop the window was showing when it exported. A stop past the end is ignored.
pub fn attach_walk_at(
    data: &mut serde_json::Value,
    walk: &Walk,
    start: Option<usize>,
) -> Result<(), String> {
    attach_walk(data, walk)?;
    if let Some(start) = start.filter(|i| *i < walk.stops.len()) {
        data["walk"]["start"] = start.into();
    }
    Ok(())
}

/// **Check every stop of a walk** against a report's data (`page_data`) and a run (the
/// page data's `simulation` object, `Null` when there is none), and resolve its prose in
/// `form`. Every failure is named in the error, and one failure refuses the whole walk.
/// Resolution is [`value_at`], the lookup the hook uses.
pub fn check_walk(
    data: &serde_json::Value,
    simulation: &serde_json::Value,
    walk: &Walk,
    form: ProseForm,
) -> Result<Vec<CheckedStop>, String> {
    let mut problems = Vec::new();
    let mut stops = Vec::new();
    if walk.stops.is_empty() {
        problems.push("the walk has no stops".to_owned());
    }
    // Its prerequisites cite only verified readings (`prerequisites::resolve`).
    if let Err(more) = crate::prerequisites::resolve(&walk.prerequisites) {
        problems.extend(more);
    }
    // What the prose's marks are resolved against (`walk_marks`): the run, and the
    // source's lines.
    // With no run, an empty one, so a model walk's `param` marks still read the compile;
    // a plot stop still needs a real run (`plot_stop`).
    let flatten = stage_in(data, "flatten").map_or(&serde_json::Value::Null, |s| &s["value"]);
    let run = Some(
        crate::walk_marks::Run::from_report(simulation)
            .unwrap_or_else(crate::walk_marks::Run::empty)
            .with_parameters(flatten),
    );
    let source: Option<Vec<String>> = data["source_panel"]["lines"].as_array().map(|lines| {
        lines
            .iter()
            .map(|l| l.as_str().unwrap_or_default().to_owned())
            .collect()
    });
    let places = |url: &str| place_of(data, url);
    let prose = |text: &str, problems: &mut Vec<String>, stop: usize| {
        form.render(text, run.as_ref(), source.as_deref(), &places)
            .unwrap_or_else(|errors| {
                problems.extend(errors.into_iter().map(|e| format!("stop {stop}: {e}")));
                String::new()
            })
    };
    // A story's marks resolve like the prose's; one with no source is refused, because
    // the layer is the project's claim and must say where the project got it.
    let story = |stop: &WalkStop, problems: &mut Vec<String>, n: usize| {
        let story = stop.story.as_ref()?;
        if story.from.iter().all(|f| f.trim().is_empty()) {
            problems.push(format!(
                "stop {n}: a story must say where it comes from (`from`)"
            ));
        }
        Some(CheckedStory {
            prose: prose(&story.text, problems, n),
            from: story.from.clone(),
        })
    };
    let events_stage = stage_in(data, "events").map(|s| &s["value"]);
    for (i, stop) in walk.stops.iter().enumerate() {
        let path: Vec<String> = stop.path.iter().map(path_step).collect();
        // A figure is drawn now, like a diagram, so a walk whose figure cannot be drawn from
        // this run is refused.
        let figure = match (&stop.figure, run.as_ref()) {
            (Some(spec), Some(run)) => {
                match crate::figure::draw(spec, run, simulation, events_stage) {
                    Ok(figure) => Some(figure),
                    Err(problem) => {
                        problems.push(format!("stop {}: its figure: {problem}", i + 1));
                        None
                    }
                }
            }
            _ => None,
        };
        if stop.stage == "simulation" {
            // The Simulation tab is not one of the compile's stages: a stop there is a
            // plot stop, checked against the run.
            match plot_stop(stop, run.as_ref()) {
                Ok(plot) => {
                    let prose_text = prose(&stop.text, &mut problems, i + 1);
                    let why = stop.why.as_deref().map(|w| prose(w, &mut problems, i + 1));
                    let story = story(stop, &mut problems, i + 1);
                    stops.push(CheckedStop {
                        stage: "simulation".to_owned(),
                        stage_name: "Simulation".to_owned(),
                        path: Vec::new(),
                        tree: None,
                        file: None,
                        diagram: None,
                        figure,
                        plot: Some(plot),
                        prose: prose_text,
                        why,
                        story,
                    });
                }
                Err(problem) => problems.push(format!("stop {}: {problem}", i + 1)),
            }
            continue;
        }
        if stop.plot.is_some() {
            problems.push(format!(
                "stop {}: a plot stop is a `simulation` stop",
                i + 1
            ));
            continue;
        }
        let Some(stage) = stage_in(data, &stop.stage) else {
            problems.push(format!(
                "stop {}: no stage `{}` in the report",
                i + 1,
                stop.stage
            ));
            continue;
        };
        // A diagram is drawn now, so a walk whose diagram cannot be drawn is refused.
        let diagram = match &stop.diagram {
            Some(spec) => match draw_diagram(data, &stop.stage, spec) {
                Ok(diagram) => Some(diagram),
                Err(problem) => {
                    problems.push(format!("stop {}: {problem}", i + 1));
                    continue;
                }
            },
            None => None,
        };
        // **A stop on a compile-unit file** (2026-12-24): its path is in that file's tree.
        if let Some(file) = &stop.file {
            let problem = if stop.stage != "parse" {
                Some("a stop on a `file` is a `parse` stop".to_owned())
            } else {
                match data["parse_unit"].get(file) {
                    None => Some(format!("no file `{file}` in Parse's compile unit")),
                    Some(tree) => crate::bridge::segs_of(tree, &path)
                        .is_none()
                        .then(|| format!("`{}` does not resolve in {file}", path.join(" > "))),
                }
            };
            if let Some(problem) = problem {
                problems.push(format!("stop {}: {problem}", i + 1));
                continue;
            }
            let prose_text = prose(&stop.text, &mut problems, i + 1);
            let why = stop.why.as_deref().map(|w| prose(w, &mut problems, i + 1));
            let story = story(stop, &mut problems, i + 1);
            stops.push(CheckedStop {
                stage: stop.stage.clone(),
                stage_name: stage["name"].as_str().unwrap_or(&stop.stage).to_owned(),
                path,
                tree: None,
                file: Some(file.clone()),
                diagram,
                figure,
                plot: None,
                prose: prose_text,
                why,
                story,
            });
            continue;
        }
        if value_at(data, &stop.stage, &path).is_none() {
            problems.push(format!(
                "stop {}: `{}` does not resolve in {}",
                i + 1,
                if path.is_empty() {
                    "(whole stage)".to_owned()
                } else {
                    path.join(" > ")
                },
                stage["name"].as_str().unwrap_or(&stop.stage),
            ));
            continue;
        }
        if let Some(node) = &stop.tree {
            let problem = if stop.stage != "flatten" || !path.is_empty() {
                Some("a tree stop is a `flatten` stop with no `path`".to_owned())
            } else if !tree_has(&data["flatten_view"]["tree"], node) {
                Some(format!("no node `{node}` in the Flatten view's tree"))
            } else {
                None
            };
            if let Some(problem) = problem {
                problems.push(format!("stop {}: {problem}", i + 1));
                continue;
            }
        }
        let stage_name = stage["name"].as_str().unwrap_or(&stop.stage).to_owned();
        let prose_text = prose(&stop.text, &mut problems, i + 1);
        let why = stop.why.as_deref().map(|w| prose(w, &mut problems, i + 1));
        let story = story(stop, &mut problems, i + 1);
        stops.push(CheckedStop {
            stage: stop.stage.clone(),
            stage_name,
            path,
            tree: stop.tree.clone(),
            file: None,
            diagram,
            figure,
            plot: None,
            prose: prose_text,
            why,
            story,
        });
    }
    if let Err(moment_problems) = check_moments(simulation, walk) {
        problems.extend(moment_problems);
    }
    if !problems.is_empty() {
        return Err(format!(
            "the walk was not written:\n  {}",
            problems.join("\n  ")
        ));
    }
    Ok(stops)
}

/// **A plot stop, checked against the run**: every curve it shows is a variable of the
/// run, and its window, evaluated (`walk_marks::evaluate`), is a non-empty span that
/// overlaps the run.
fn plot_stop(stop: &WalkStop, run: Option<&crate::walk_marks::Run>) -> Result<CheckedPlot, String> {
    let plot = stop
        .plot
        .as_ref()
        .ok_or("a `simulation` stop needs a `plot`")?;
    if !stop.path.is_empty() || stop.tree.is_some() {
        return Err("a plot stop has no `path` or `tree`".to_owned());
    }
    let run = run
        .filter(|run| run.simulated())
        .ok_or("the report has no successful run to plot")?;
    let (start, end) = run.span().ok_or("the run has no samples")?;
    if plot.show.is_empty() {
        return Err("a plot stop shows at least one curve".to_owned());
    }
    let missing: Vec<&str> = plot
        .show
        .iter()
        .filter(|name| !run.has(name))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(format!("no variable {missing:?} in the run"));
    }
    let at = |expression: &Option<String>, default: f64| match expression {
        None => Ok(default),
        Some(e) => crate::walk_marks::evaluate(e, run).map_err(|error| format!("`{e}`: {error}")),
    };
    let (from, to) = (at(&plot.from, start)?, at(&plot.to, end)?);
    if from >= to || to <= start || from >= end {
        return Err(format!(
            "the window {from} to {to} is empty or outside the run ({start} to {end})"
        ));
    }
    Ok(CheckedPlot {
        show: plot.show.clone(),
        from,
        to,
    })
}

/// Prose to HTML, safely: everything is escaped first, then blank lines become
/// paragraphs, `` `code` `` becomes `<code>` and `**bold**` becomes `<strong>`.
/// Done here rather than on the page so the page inserts markup it did not build.
pub fn prose_html(text: &str) -> String {
    text.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p>{}</p>", inline_marks(&escape_html(p))))
        .collect()
}

/// `` `code` `` and `**bold**` on already-escaped text. An unclosed mark is left as
/// it was typed.
pub(crate) fn inline_marks(escaped: &str) -> String {
    fn wrap(text: &str, mark: &str, tag: &str) -> String {
        let parts: Vec<&str> = text.split(mark).collect();
        // Marks pair up left to right; with an odd number, the last is unpaired
        // and stays as typed.
        let marks = parts.len() - 1;
        let paired = marks - marks % 2;
        let mut out = String::from(parts[0]);
        for (i, part) in parts.iter().enumerate().skip(1) {
            if i <= paired {
                let slash = if i % 2 == 1 { "" } else { "/" };
                out.push_str(&format!("<{slash}{tag}>"));
            } else {
                out.push_str(mark);
            }
            out.push_str(part);
        }
        out
    }
    wrap(&wrap(escaped, "`", "code"), "**", "strong")
}

/// Ask VS Code to open `page`, and wait up to ten seconds for the extension's
/// answer. `Err` says why it did not open, so `--open` is never silent.
pub fn open_in_vscode(bridge: &Path, page: &Path) -> Result<(), String> {
    let seq = u64::try_from(now_ms()).unwrap_or(u64::MAX);
    let name = page
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    // The page is its own tab key, so an answer opens beside the plain report.
    request_open(bridge, page, &name, &page.display().to_string(), seq)?;
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        match read_open_ack(bridge, seq) {
            OpenAck::Opened => return Ok(()),
            OpenAck::Failed(why) => return Err(why),
            OpenAck::Pending => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    Err("VS Code did not answer in 10 s; is the HRW Bridge extension running?".to_owned())
}

/// The data as JSON safe to embed in a `<script>` element.
///
/// Every `<` is written as the JSON escape `<`, so no value can contain
/// `</script>` and end the element early. The JSON means the same either way.
fn embeddable_json(data: &serde_json::Value) -> String {
    data.to_string().replace('<', "\\u003c")
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The whole page: styles, the embedded data, and the script that draws it.
///
/// The sub-view tabs (`sub_view_tabs`) are derived here from the views the data carries,
/// so no page can be drawn without them or with a roster that disagrees with its views.
pub fn render_html(data: &serde_json::Value) -> String {
    let mut data = data.clone();
    data["tabs"] = sub_view_tabs(&data);
    data["summary_label"] = serde_json::json!(crate::stage_view::SUMMARY_LABEL);
    data["plots_label"] = serde_json::json!(crate::simulation_view::PLOTS_LABEL);
    let data = &data;
    let title = data["model"].as_str().unwrap_or("model");
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Report: {title}</title>\n<style>{CSS}{source_css}{matrix_css}{plot_css}{replay_css}{view_css}{instance_css}{token_css}</style>\n</head>\n<body>\n\
         <main id=\"report\"></main>\n\
         <script type=\"application/json\" id=\"report-data\">{data}</script>\n\
         <script>{source_js}</script>\n<script>{matrix_js}</script>\n<script>{plot_js}</script>\n<script>{replay_js}</script>\n<script>{view_js}</script>\n<script>{instance_js}</script>\n<script>{JS}</script>\n<script>{GATHER_JS}</script>\n</body>\n</html>\n",
        title = escape_html(title),
        data = embeddable_json(data),
        source_css = crate::report_source::SOURCE_PANEL_CSS,
        matrix_css = crate::report_matrix::matrix_css(),
        matrix_js = crate::report_matrix::MATRIX_JS,
        plot_css = crate::report_plot::PLOT_CSS,
        plot_js = crate::report_plot::PLOT_JS,
        replay_css = crate::report_replay::REPLAY_CSS,
        replay_js = crate::report_replay::REPLAY_JS,
        source_js = crate::report_source::SOURCE_PANEL_JS,
        view_css = crate::flatten_view::FLATTEN_VIEW_CSS,
        instance_css = crate::instance_view::INSTANCE_VIEW_CSS,
        token_css = crate::source_tokens::page_css(),
        view_js = crate::flatten_view::FLATTEN_VIEW_JS,
        instance_js = crate::instance_view::INSTANCE_VIEW_JS,
    )
}

/// Styles. VS Code's theme variables where the page sits in a VS Code tab, plain
/// colours elsewhere.
pub(crate) const CSS: &str = r#"
/* Dark in any browser, as in VS Code's dark themes (Doug, 2026-12-23); a light VS Code
   theme brings its own colours and marks the body vscode-light. */
:root { color-scheme: dark; --page-bg: var(--vscode-editor-background, #000); }
body.vscode-light { color-scheme: light; }
body { font: 14px/1.5 var(--vscode-font-family, system-ui, sans-serif);
  color: var(--vscode-foreground, CanvasText); background: var(--page-bg);
  margin: 0; }
/* The page fills its tab (Doug, 2026-12-03). */
main { max-width: none; margin: 0; padding: 1rem 1.5rem 3rem; }
/* Links look like links (Doug, 2026-12-04): the theme's link colour and a solid underline,
   one rule for every link the report draws. Most are <a> without href, which
   a browser leaves unstyled, so this says it explicitly. */
a[href], a.fv-link, a.iv-go { color: var(--vscode-textLink-foreground, LinkText);
  text-decoration: underline; cursor: pointer; }
a[href]:hover, a.fv-link:hover, a.iv-go:hover {
  color: var(--vscode-textLink-activeForeground, LinkText); }
/* A stage's transformation, in its own sub-view (Summary, Transforms). */
.dc-summary { margin: 0.5rem 0 0.75rem; }
.dc-summary p { margin: 0.25rem 0; }
/* Parse's Summary (`parse_view`): a row per file, then the narrative. */
.pv-table { border-collapse: collapse; margin: 0.25rem 0 0.5rem; }
.pv-table th, .pv-table td { border-bottom: 1px solid #8884; padding: 0.15rem 0.6rem; text-align: left; vertical-align: top; }
.pv-table td, .pv-table th { white-space: nowrap; }
.pv-table .pv-label { cursor: help; }
.pv-scroll { overflow-x: auto; }
/* A walk's diagram (`diagram::Diagram::to_svg`): boxes and lines in the editor's colours. */
.walk-diagram { margin: 0.5rem 0; overflow-x: auto; }
.walk-diagram figcaption { font-size: 0.85em; opacity: 0.7; margin-top: 0.2rem; }
/* A walk's figure or film (`figure::Figure::to_json`). The words keep their height, so the
   picture does not jump as they change. */
.walk-figure { margin: 0.75rem 0; max-width: 760px; }
.walk-figure-heading { font-weight: 600; white-space: pre-wrap; font-variant-numeric: tabular-nums; }
.walk-figure-words { min-height: 4.2em; line-height: 1.4; margin: 0.2rem 0; }
.walk-figure-picture svg.film { display: block; width: 100%; height: auto; font-family: var(--vscode-font-family, sans-serif); }
.walk-figure-controls { display: flex; gap: 0.6rem; align-items: center; margin-top: 0.3rem; }
.walk-figure-controls input { flex: 1; }
.walk-figure figcaption { font-size: 0.85em; opacity: 0.7; margin-top: 0.3rem; }
svg.diagram line { stroke: currentColor; stroke-opacity: 0.45; stroke-width: 1.2; }
svg.diagram rect { fill: var(--vscode-editor-background, #1e1e1e); stroke: currentColor; stroke-opacity: 0.5; }
svg.diagram g.leaf rect { stroke-opacity: 0.3; }
svg.diagram g.cut rect { stroke-dasharray: 4 3; }
svg.diagram g.skipped { opacity: 0.45; }
svg.diagram text { fill: currentColor; font-size: 13px; text-anchor: middle; font-family: var(--vscode-editor-font-family, monospace); }
svg.diagram text.key { font-weight: 600; }
.pv-opened, .pv-weak { opacity: 0.7; }
.pv p { max-width: 52rem; line-height: 1.45; }
a.source-link { font-family: var(--vscode-editor-font-family, monospace); cursor: pointer; }
.dc-summary details { margin: 0.3rem 0; }
.sv-rewrite { margin: 0.3rem 0 0.3rem 1rem; }
.mx-heading { font-weight: 600; margin: 0.4rem 0 0.2rem; }
/* The equation sheet (`equation_sheet_view`). */
.sheet p { margin: 0.2rem 0; }
.sheet .rv-weak { opacity: 0.65; }
.sheet .sh-header { font-weight: 600; }
.sheet .sh-family { font-weight: 600; font-size: 1.07em; margin-top: 0.6rem; }
.sheet .sh-label { font-weight: 600; margin-top: 0.4rem; }
.sheet .sh-in-family { margin-left: 1rem; }
.sheet .sh-eq { font: 12.5px/1.5 var(--vscode-editor-font-family, ui-monospace, monospace); padding: 0 0.4rem;
  border-radius: 3px; cursor: pointer; }
.sheet .sh-eq:hover { background: #8882; }
.sheet .sh-eq.on { background: var(--vscode-list-activeSelectionBackground, #8884); }
.sheet .sh-eq.lit { background: #c9644233; }
.sheet .sh-origin { margin: 0.1rem 0 0.4rem 1.5rem; }
.sheet .sh-flat { font: 12.5px/1.5 var(--vscode-editor-font-family, ui-monospace, monospace); }
.sheet mark.sh-followed, .sheet a.sh-var.sh-followed { color: inherit; background: #ffd54f70; border-radius: 2px; font-weight: 600; }
.sheet table.sh-vars { border-collapse: collapse; margin-top: 0.3rem; }
.sheet table.sh-vars th, .sheet table.sh-vars td { padding: 0.05rem 0.75rem 0.05rem 0; text-align: left; }
.sheet table.sh-vars tr:nth-child(even) { background: #8881; }
.sheet .sh-why { font-family: var(--vscode-editor-font-family, ui-monospace, monospace); opacity: 0.65; }
.mx-heading.before { color: #d14343; } .mx-heading.after { color: #2e9d57; }
.mx-split { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 0.75rem; }
/* The reducer's search (`reduction_view`). */
.rv p { margin: 0.25rem 0; }
.rv .rv-weak { opacity: 0.65; }
.rv .rv-warn { color: #c98a00; }
.rv .rv-verdict, .rv .rv-heading, .rv .rv-selected { font-weight: 600; }
.rv .rv-heading { margin-top: 0.75rem; }
.rv table.rv-sizes { border-collapse: collapse; margin: 0.5rem 0; }
.rv table.rv-sizes th, .rv table.rv-sizes td { padding: 0.1rem 0.75rem; text-align: right; }
.rv table.rv-sizes td:first-child { text-align: left; }
.rv table.rv-sizes tr:nth-child(even) { background: #8881; }
.rv details.rv-round { margin: 0.3rem 0; }
.rv details.rv-round > summary { cursor: pointer; }
.rv details.rv-round > div { margin-left: 1.2rem; }
.rv .rv-attempt { margin-left: 2rem !important; }
.rv .rv-indent { margin-left: 3.5rem !important; }
.rv .rv-code { font-family: var(--vscode-editor-font-family, ui-monospace, monospace); }
.rv .rv-name { margin-right: 0.9rem; border-bottom: 1px dotted #8886; }
.rv .rv-name.rv-followed { font-weight: 600; color: var(--vscode-textLink-foreground, LinkText); }
.sv-rewrite .sv-id { font-size: 0.85em; opacity: 0.6; }
.sv-rewrite code { display: block; }
.sv-rewrite .sv-before { opacity: 0.65; }
h1 { font-size: 1.4rem; margin: 0.5rem 0 0.2rem; }
.meta { opacity: 0.75; font-size: 0.9em; margin-bottom: 1rem; }
/* The frame (Doug, 2026-12-04: the window's layout, egui's then): the source panel on
   the left, the stage tabs, sub-view tabs and pane on the right. */
.frame { display: grid; grid-template-columns: var(--side-w, 32%) 0.9rem minmax(0, 1fr); align-items: stretch; }
.frame.no-side { grid-template-columns: minmax(0, 1fr); }
.frame.no-side > .source-panel, .frame.no-side > .splitter { display: none; }
.frame > .source-panel { align-self: start; min-width: 0; }
/* The divider between the source panel and the stage panes: drag to resize, double-click to
   restore the default width. */
.splitter { cursor: col-resize; position: relative; }
.splitter::before { content: ''; position: absolute; top: 0; bottom: 0; left: calc(50% - 1px); width: 2px;
  border-radius: 1px; background: var(--vscode-panel-border, #8884); }
.splitter:hover::before, .splitter.dragging::before { background: var(--vscode-focusBorder, #c96442); }
body.resizing { cursor: col-resize; user-select: none; }
.stage-tabs, .sub-tabs { display: flex; flex-wrap: wrap; gap: 0.25rem; align-items: center; }
.stage-tabs { padding-bottom: 0.4rem; border-bottom: 1px solid var(--vscode-panel-border, #8884); }
.sub-tabs { margin: 0.25rem 0 0.5rem; padding-bottom: 0.3rem; border-bottom: 1px solid var(--vscode-panel-border, #8884); }
.stage-tabs .stage-tab, .stage-tabs button, .sub-tabs button { font: inherit; color: inherit; background: none; cursor: pointer;
  border: 1px solid transparent; border-radius: 4px; padding: 0.15rem 0.55rem; display: inline-flex; gap: 0.35rem; align-items: center; }
.stage-tabs .stage-tab.on, .stage-tabs button.on, .sub-tabs button.on { border-color: var(--vscode-focusBorder, #8888);
  background: var(--vscode-list-activeSelectionBackground, #8882); font-weight: 600; }
.stage-tabs button.side-toggle { margin-right: 0.5rem; opacity: 0.6; }
.stage-tabs button.side-toggle.on { opacity: 1; }
.stage-tab .dot { width: 0.55rem; height: 0.55rem; border-radius: 50%; background: currentColor; }
.stage-tab.none .dot { color: #8888; }
.stage-tab.ok .dot { color: #2e9d57; } .stage-tab.flagged .dot { color: #c98a00; } .stage-tab.failed .dot { color: #d14343; }
.stage-tab .name { color: var(--vscode-foreground, CanvasText); }
.stage { margin: 0.5rem 0; }
.stage-head { display: flex; gap: 0.75rem; align-items: baseline; padding: 0.25rem 0; }
.stage-head .name { font-weight: 600; }
.badge { font-size: 0.8em; padding: 0.05rem 0.5rem; border-radius: 999px; border: 1px solid currentColor; }
.ok { color: #2e9d57; } .flagged { color: #c98a00; } .failed { color: #d14343; }
.provenance { font-size: 0.8em; opacity: 0.7; }
.note { padding: 0 0 0.5rem; white-space: pre-wrap; }
.what-went-wrong { margin: 0 0 0.75rem; padding: 0.25rem 0.75rem 0.5rem; border: 1px solid var(--vscode-panel-border, #8884); border-radius: 4px; }
.what-went-wrong > summary { cursor: pointer; font-weight: 600; }
.www-body { display: flex; flex-direction: column; gap: 0.25rem; padding: 0.25rem 0 0 1rem; }
.www-heading { font-size: 1.1em; font-weight: 600; }
.www-message, .www-alarming { color: #d14343; }
.www-label, .www-guidance, .www-note { opacity: 0.7; }
.www-guidance { padding-top: 0.5rem; }
.www-item, .www-note { padding-left: 1rem; }
.body { padding: 0 0 0.75rem; }
.tree { font: 12.5px/1.45 var(--vscode-editor-font-family, ui-monospace, monospace); }
.tree details { margin-left: 1rem; }
.tree summary { cursor: pointer; }
.tree .leaf { margin-left: 2rem; }
.tree .key { color: var(--vscode-symbolIcon-propertyForeground, #3b7ccf); }
.tree .count { opacity: 0.6; }
.tree .str { color: var(--vscode-debugTokenExpression-string, #b35c00); }
.tree .num { color: var(--vscode-debugTokenExpression-number, #2b8a3e); }
.empty { opacity: 0.6; font-style: italic; }
button.more { margin: 0.2rem 0 0.2rem 2rem; }
.bars { position: sticky; top: 0; z-index: 5; padding: 0.5rem 0; margin: 0 0 0.75rem;
  background: var(--page-bg); border-bottom: 1px solid var(--vscode-panel-border, #8884); }
.follow { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
.walk { margin-bottom: 0.5rem; padding-bottom: 0.5rem; border-bottom: 1px dashed var(--vscode-panel-border, #8884); }
/* Room between the chooser and the stop's first heading (Doug, 2026-12-23). */
.walk .walk-head { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; padding: 0.5rem 0; margin-bottom: 0.75rem; }
.walk .walk-title { font-weight: 600; margin-right: 0.5rem; }
.walk .walk-chooser { font: inherit; font-weight: 600; margin-right: 0.5rem; color: inherit;
  background: var(--vscode-dropdown-background, transparent); border: 1px solid var(--vscode-panel-border, #8886); border-radius: 4px; }
.walk .walk-warning { color: #e5c07b; margin: -0.25rem 0 0.75rem; }
.walk .walk-warning:empty { display: none; }
.walk .walk-checked { font-size: 0.85em; opacity: 0.7; margin: -0.5rem 0 0.75rem; }
.walk .walk-left-out { opacity: 0.75; font-size: 0.9em; margin-top: 0.25rem; }
.walk .walk-where { font: 12px/1.4 var(--vscode-editor-font-family, ui-monospace, monospace); opacity: 0.8; }
.walk .walk-prose { max-height: 30vh; overflow: auto; }
.walk .walk-prose p { margin: 0.35rem 0; }
/* The Why continues Rumoca's text, a paragraph below, with no heading (Doug, 2026-12-23). */
.walk .walk-why { margin-top: 0.5rem; }
.walk .walk-prose .walk-where { margin-bottom: 1rem; }
.walk .walk-story { margin-bottom: 1rem; }
.walk .walk-before { margin-top: 0.75rem; }
.walk .walk-before ul { margin: 0.25rem 0 0 1.2rem; padding: 0; }
.walk .walk-before li { margin-bottom: 0.35rem; }
/* Headings bright and text muted (Doug, 2026-12-23), as in the window. */
/* A heading outranks a bold lead-in in the text: larger, in capitals, a rule beneath. */
.walk .walk-layer { font-size: 0.8em; font-weight: 700; letter-spacing: 0.03em; text-transform: uppercase; margin-bottom: 0.4rem; padding-bottom: 0.15rem; border-bottom: 1px solid var(--vscode-panel-border, #8886); }
.walk .walk-text, .walk .walk-body { opacity: 0.8; }
.walk .walk-from { font-size: 0.85em; opacity: 0.7; margin-top: 0.3rem; }
.walk a.walk-src { text-decoration: none; border-bottom: 1px dotted currentColor; }
/* The walk chooser's label is set like Find variable's (Doug, 2026-12-23). */
.follow .label, .walk .label { font-weight: 600; }
.follow input { min-width: 16rem; }
.follow-status { opacity: 0.8; font-size: 0.9em; }
.follow-count { font-size: 0.8em; padding: 0.05rem 0.5rem; border-radius: 999px; cursor: pointer;
  background: #c9644222; display: none; }
.following .follow-count { display: inline; }
.follow-count:empty { display: none !important; }
.leaf.hit, details.hit > summary { background: #f2c94c55; border-radius: 3px; }
details.holds-hit:not([open]) > summary .count::after { content: ' \25cf'; color: #c96442; }
.current { outline: 2px solid #c96442; outline-offset: 1px; }
button.add { display: none; margin-left: 0.4rem; padding: 0 0.4rem; border: 1px solid #c96442;
  border-radius: 4px; font: 12px/1.3 system-ui, sans-serif; color: #c96442; background: transparent;
  cursor: pointer; visibility: hidden; }
.gather button.add { display: inline; }
button.add::before { content: '+'; }
.gather .leaf:hover > button.add, .gather summary:hover > button.add,
.gather .stage-tab:hover > button.add, .gather .stage-tab:focus-within > button.add { visibility: visible; }
.stage-tab:focus-visible, .sub-tabs button:focus-visible { outline: 2px solid var(--vscode-focusBorder, #c96442); }
/* Weak text, wherever a view uses it. */
.rv-weak { opacity: 0.65; }
button.add-text { position: fixed; display: none; z-index: 10; padding: 3px 10px; border: 0; border-radius: 4px;
  font: 13px/1.4 system-ui, sans-serif; color: #fff; background: #c96442; cursor: pointer;
  box-shadow: 0 2px 6px rgba(0,0,0,.3); }
.tray { position: fixed; display: none; right: 16px; bottom: 16px; z-index: 11; width: 360px;
  max-height: 45vh; overflow: auto; padding: 8px 12px; border-radius: 6px;
  font: 13px/1.4 system-ui, sans-serif; color: var(--vscode-foreground, CanvasText);
  background: var(--vscode-editorWidget-background, Canvas); border: 1px solid #c96442;
  box-shadow: 0 2px 10px rgba(0,0,0,.3); }
.tray .head { display: flex; justify-content: space-between; align-items: center; font-weight: 600; }
.tray ol { margin: 0.4rem 0; padding-left: 1.4rem; }
.tray li { margin: 0.15rem 0; word-break: break-word; }
.tray li button { margin-left: 0.4rem; padding: 0 0.35rem; cursor: pointer; }
.tray .status { font-size: 0.9em; opacity: 0.85; }
.tray.delivered ol { opacity: 0.55; }
"#;

/// The script: reads the embedded data and draws the stage list. A stage's tree is
/// built only when it is opened, and a node's children only when that node is
/// opened, so a large DAE costs nothing until someone looks at it.
const JS: &str = r#"
(function () {
  'use strict';
  const data = JSON.parse(document.getElementById('report-data').textContent);
  const root = document.getElementById('report');
  const CHUNK = 200;

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  // A key's own value, never an inherited one: a Modelica name such as `valueOf` or
  // `constructor` must not find `Object.prototype`'s.
  const own = (o, k) => (o && Object.prototype.hasOwnProperty.call(o, k) ? o[k] : undefined);

  // The `+` that adds a row to the question. Hidden by CSS unless the page is in
  // a VS Code tab (`body.gather`); one delegated handler below serves them all.
  function addButton() {
    // The `+` is CSS content, not text, so a selection across rows does not pick it up.
    const b = el('button', 'add');
    b.title = 'Add to question';
    return b;
  }

  // Every row carries its position in the stage's value as `data-path` (a JSON
  // array of keys), so an item can say exactly which node it names.
  function leaf(key, value, path) {
    const row = el('div', 'leaf');
    row.dataset.path = JSON.stringify(path);
    if (key !== null) { row.append(el('span', 'key', key), ': '); }
    const cls = typeof value === 'string' ? 'str' : typeof value === 'number' ? 'num' : '';
    row.append(el('span', cls, JSON.stringify(value)), addButton());
    return row;
  }

  // A node's children are built when it is first opened, CHUNK at a time. `_fill`
  // builds the first chunk and `_showKey` builds as far as one child, so a jump to
  // a match deep in a collapsed tree can open its way there (`reveal`).
  function node(key, value, path) {
    if (value === null || typeof value !== 'object') return leaf(key, value, path);
    const entries = Array.isArray(value) ? value.map((v, i) => [String(i), v]) : Object.entries(value);
    const d = el('details');
    d.dataset.path = JSON.stringify(path);
    const s = el('summary');
    if (key !== null) s.append(el('span', 'key', key), ' ');
    s.append(el('span', 'count', Array.isArray(value) ? `[${entries.length}]` : `{${entries.length}}`),
      addButton());
    d.append(s);
    let shown = 0;
    let filled = false;
    let button = null;
    function more() {
      const next = entries.slice(shown, shown + CHUNK);
      for (const [k, v] of next) d.insertBefore(node(k, v, path.concat([k])), button);
      shown += next.length;
      if (button && shown >= entries.length) { button.remove(); button = null; }
      markWithin(d);
    }
    d._fill = function () {
      if (filled) return;
      filled = true;
      if (entries.length > CHUNK) {
        button = el('button', 'more', 'show more');
        button.addEventListener('click', more);
        d.append(button);
      }
      more();
    };
    d._showKey = function (k) {
      d._fill();
      const i = entries.findIndex(([ek]) => ek === k);
      while (i >= shown && shown < entries.length) more();
    };
    d.addEventListener('toggle', () => { if (d.open) d._fill(); });
    return d;
  }

  root.append(el('h1', null, data.model));
  root.append(el('div', 'meta', `${data.source} · Rumoca ${data.rumoca_version} (${data.rumoca_rev})`));
  // The sticky header: the walk panel when the report carries a walk, then the find
  // bar, so Find variable sits just above the tabs it marks (Doug, 2026-12-23). Both
  // stay on screen while their arrows scroll the page.
  const bars = el('div', 'bars');
  root.append(bars);
  const followBar = el('div', 'follow');
  bars.append(followBar);
  // The source panel sits below the bars, so it needs their height (the walk panel
  // makes it vary).
  const barsHeight = () => document.documentElement.style.setProperty('--bars-h', bars.offsetHeight + 'px');
  if (window.ResizeObserver) new ResizeObserver(barsHeight).observe(bars);
  barsHeight();

  // ---- The frame: the window's layout (Doug, 2026-12-04, egui's then) ----
  //
  // The source on the left (`report_source`, live HRW's left-hand pane), and on the
  // right the stage tabs, the chosen stage's sub-view tabs (`data.tabs`, the names and
  // order from `compile_report::sub_view_tabs`, which the GPUI window reads too), and
  // its pane. One stage and one sub-view at a time, as in the window.
  const frame = el('div', 'frame');
  root.append(frame);
  const side = el('aside', 'source-panel');
  const area = el('section', 'stage-area');
  // **The divider** (Doug, 2026-12-04): drag to share the width between the source and
  // the stage panes; double-click for the default. The width is remembered in this tab
  // (and across reports, where the page may keep local storage).
  const splitter = el('div', 'splitter');
  splitter.title = 'Drag to resize the source panel; double-click to restore its width';
  splitter.setAttribute('role', 'separator');
  splitter.setAttribute('aria-orientation', 'vertical');
  splitter.tabIndex = 0;
  // The keyboard's way to resize: arrows move the boundary 24px.
  splitter.addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    setSideWidth(side.getBoundingClientRect().width + (e.key === 'ArrowLeft' ? -24 : 24));
    remember(side.getBoundingClientRect().width);
  });
  frame.append(side, splitter, area);
  const SIDE_KEY = 'hrw-report-side-width';
  const SIDE_MIN = 160, AREA_MIN = 320;
  function setSideWidth(px) {
    if (px === null) {
      frame.style.removeProperty('--side-w');
      return;
    }
    const max = frame.clientWidth - AREA_MIN;
    frame.style.setProperty('--side-w', Math.round(Math.max(SIDE_MIN, Math.min(max, px))) + 'px');
  }
  const remember = (px) => { try { if (px === null) localStorage.removeItem(SIDE_KEY); else localStorage.setItem(SIDE_KEY, String(px)); } catch (e) { /* no storage */ } };
  try { const saved = Number(localStorage.getItem(SIDE_KEY)); if (saved > 0) setSideWidth(saved); } catch (e) { /* no storage */ }
  splitter.addEventListener('pointerdown', (ev) => {
    ev.preventDefault();
    try { splitter.setPointerCapture(ev.pointerId); } catch (e) { /* a synthetic pointer */ }
    splitter.classList.add('dragging');
    document.body.classList.add('resizing');
    const left = frame.getBoundingClientRect().left;
    const move = (e) => setSideWidth(e.clientX - left);
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      splitter.classList.remove('dragging');
      document.body.classList.remove('resizing');
      remember(side.getBoundingClientRect().width);
    };
    // On the window, so a fast drag that leaves the divider keeps resizing.
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  });
  splitter.addEventListener('dblclick', () => { setSideWidth(null); remember(null); });
  const panel = window.hrwSourcePanel(side, data.source_panel || null, data.follow || {});
  const stageTabs = el('nav', 'stage-tabs');
  stageTabs.setAttribute('role', 'tablist');
  // The window's View → Left panel.
  const sideToggle = el('button', 'side-toggle', 'Source');
  sideToggle.title = 'Show or hide the source panel (live HRW: View → Left panel)';
  sideToggle.classList.add('on');
  sideToggle.setAttribute('aria-pressed', 'true');
  sideToggle.addEventListener('click', () => showSide(frame.classList.contains('no-side')));
  function showSide(on) {
    frame.classList.toggle('no-side', !on);
    sideToggle.classList.toggle('on', on);
    sideToggle.setAttribute('aria-pressed', String(on));
  }
  stageTabs.append(sideToggle);
  area.append(stageTabs);

  // A summary box: lines of prose Rust worded. A stage with no summary has no Summary
  // tab (`sub_view_tabs`); the guard keeps a missing one from stopping the page.
  function summaryBox(lines) {
    const box = el('div', 'dc-summary');
    for (const line of lines || []) box.append(el('p', null, line));
    return box;
  }

  // **A file to open in VS Code** (`parse_view`'s links): `path` under `base`, the
  // repository or the model's folder, since a shared page holds no absolute path. Inside
  // VS Code the extension resolves it and opens it at its line (`open-file`); in a
  // browser there is no machine to resolve it on, so it is only named.
  function sourceLink(label, base, path, line) {
    const a = el('a', 'source-link', label);
    const where = path + (line ? ':' + line : '');
    a.title = (base === 'repo' ? 'Rumoca: ' : '') + where;
    a.href = '#';
    a.addEventListener('click', ev => {
      ev.preventDefault();
      const api = window.hrwVscode;
      if (api) api.postMessage({ kind: 'open-file', base, path, line: line || null });
    });
    return a;
  }

  // **Parse's Summary** (`parse_view::to_json`): the statistics, one row per file and
  // a column per statistic, then the stage's account for this model. Every word and
  // number is Rust's.
  function drawParseView(pv) {
    const box = el('div', 'dc-summary pv');
    const table = el('table', 'pv-table');
    const head = el('tr');
    head.append(el('th', null, 'File'));
    for (const s of pv.stats) {
      const th = el('th', 'pv-label', s.label);
      th.title = s.hover;
      head.append(th);
    }
    table.append(head);
    pv.files.forEach((f, i) => {
      const tr = el('tr');
      const name = el('td');
      name.append(sourceLink(f.name, f.base, f.path, null));
      if (f.opened) name.append(el('span', 'pv-opened', ' (opened)'));
      tr.append(name);
      for (const s of pv.stats) tr.append(el('td', null, s.cells[i]));
      table.append(tr);
    });
    const scroll = el('div', 'pv-scroll');
    scroll.append(table);
    box.append(scroll);
    box.append(el('p', 'pv-weak', pv.libraries));
    for (const para of pv.narrative) {
      const p = el('p');
      for (const s of para) {
        if (s.link !== undefined) p.append(sourceLink(s.link, s.base, s.path, s.line));
        else if (s.strong !== undefined) p.append(el('strong', null, s.strong));
        else if (s.code !== undefined) p.append(el('code', null, s.code));
        else p.append(document.createTextNode(s.text));
      }
      box.append(p);
    }
    return box;
  }

  // **The reducer's search** (`reduction_view::to_json`): every sentence comes from
  // that Rust, which the window's search view draws too; this lays them out.
  function drawReduction(rv) {
    const box = el('div', 'rv');
    for (const p of rv.problems) box.append(el('p', 'rv-warn', '\u26a0 ' + p));
    box.append(el('p', 'rv-verdict' + (rv.admitted ? '' : ' rv-warn'), rv.verdict));
    if (rv.meaning) box.append(el('p', null, rv.meaning));
    box.append(el('p', 'rv-weak', rv.tally));
    const table = el('table', 'rv-sizes');
    const head = el('tr');
    for (const h of ['', 'states', 'algebraics', 'equations', 'manifold']) head.append(el('th', null, h));
    table.append(head);
    for (const [label, size] of [['before', rv.before], ['after', rv.after]]) {
      const row = el('tr');
      row.append(el('td', null, label));
      for (const k of ['states', 'algebraics', 'equations', 'manifold']) {
        const v = size ? size[k] : null;
        row.append(el('td', v === null || v === undefined ? 'rv-weak' : null,
          v === null || v === undefined ? '\u2014' : String(v)));
      }
      table.append(row);
    }
    box.append(table);
    if (rv.sizes_note) box.append(el('p', rv.sizes_note_weak ? 'rv-weak' : null, rv.sizes_note));
    if (rv.no_round) {
      box.append(el('p', 'rv-weak', rv.no_round));
      return box;
    }
    box.append(el('p', 'rv-heading', 'The search'));
    if (rv.residue_definition) box.append(el('p', 'rv-weak', rv.residue_definition));
    if (rv.ordinals_note) box.append(el('p', 'rv-weak', rv.ordinals_note));
    const indented = (cls, text) => el('div', 'rv-indent' + (cls ? ' ' + cls : ''), text);
    for (const r of rv.rounds) {
      const d = el('details', 'rv-round');
      d.open = r.open;
      d.append(el('summary', null, r.header));
      if (r.retried) d.append(el('div', 'rv-weak', r.retried));
      for (const u of r.unmatched) {
        if (!u.names.length) continue;
        const line = el('div', 'rv-unmatched');
        line.append(el('span', 'rv-weak', u.label + ':'));
        for (const name of u.names) {
          const n = el('span', 'rv-name', name);
          n.dataset.name = name;
          line.append(' ', n);
        }
        d.append(line);
      }
      for (const g of r.groups) d.append(el('div', g.weak ? 'rv-weak' : null, g.line));
      if (r.nothing_tried) d.append(el('div', 'rv-weak', r.nothing_tried));
      for (const a of r.attempts) {
        d.append(el('div', 'rv-attempt' + (a.strong ? '' : ' rv-weak'), a.line));
        if (a.at) d.append(indented('rv-weak', 'at ' + a.at));
        if (a.excerpt) d.append(indented('rv-code', a.excerpt));
      }
      if (r.selection) {
        d.append(el('div', 'rv-selected', r.selection.line));
        if (r.selection.at) d.append(indented('rv-weak', 'at ' + r.selection.at));
        if (r.selection.excerpt) d.append(indented('rv-code', r.selection.excerpt));
      }
      box.append(d);
    }
    if (rv.stalled) box.append(el('p', 'rv-warn', rv.stalled));
    markNames(box);
    return box;
  }

  // *Find variable* in the search's unmatched lists, by the window's rule: the name itself
  // or its leading token, never a substring (`a.v` must not light `a.vx`).
  function markNames(container) {
    for (const n of container.querySelectorAll('.rv-name')) {
      const name = n.dataset.name;
      n.classList.toggle('rv-followed', !!followed && (name === followed || name.split(' ')[0] === followed));
    }
  }

  // **Spy-plot and Incidence** (`report_matrix`): on Index
  // Reduction with both systems, the raw system's half beside the reduced one.
  function drawMatrices(body, stage, kind) {
    const m = data.matrices[stage.key];
    const one = (into, matrix, path) => {
      if (matrix.absent) { into.append(el('p', 'rv-weak', matrix.absent)); return; }
      const box = el('div');
      into.append(box);
      window.hrwDrawMatrix(box, kind, matrix, { path, stage: stage.key, stageName: stage.name });
      if (box._follow) box._follow(followed);
    };
    const heading = (text, cls) => el('p', 'mx-heading ' + cls, text);
    if (!m.split) { one(body, m[kind], m.path); return; }
    if (kind === 'spy') {
      body.append(heading(m.split.before_heading, 'before'), el('p', 'rv-weak', m.split.spy_before_note),
        heading(m.split.after_heading, 'after'));
      one(body, m.spy, m.path);
      return;
    }
    const cols = el('div', 'mx-split');
    const left = el('div'), right = el('div');
    cols.append(left, right);
    body.append(cols);
    left.append(heading(m.split.before_heading, 'before'));
    one(left, m.before_incidence, m.split.before_path);
    right.append(heading(m.split.after_heading, 'after'));
    one(right, m.incidence, m.path);
  }

  // **The DAE's equation sheet** (`equation_sheet_view::sheet_json`): every sentence
  // comes from that Rust, which the window's sheet draws too. A click on an equation selects it in place, shows what
  // it was made from and lights the source lines it was written on; the flat equation's
  // link goes back to Flatten (charter Decision 22: back, never forward). The source
  // panel's linked line numbers light the equations written on that line.
  function drawSheet(sh) {
    const box = el('div', 'sheet');
    box.append(el('p', 'sh-header', sh.header));
    if (sh.extras) box.append(el('p', 'rv-weak', sh.extras));
    box.append(el('p', 'rv-weak', sh.hint));
    const rows = new Map();
    let selected = null;
    let followSpans = {};
    function drawText(into, text, colours, marks) {
      into.textContent = '';
      window.hrwPaint(into, text, colours || [], 0, text.length, marks || []);
    }
    function drawRow(eq) {
      const row = rows.get(eq.index);
      const marks = (followSpans[eq.index] || []).map(([s, e]) => ({ s, e, cls: 'sh-followed', title: '' }));
      drawText(row._text, eq.text, eq.colours, marks);
    }
    for (const g of sh.groups) {
      if (g.family) {
        box.append(el('p', 'sh-family', g.family));
        box.append(el('p', 'rv-weak', g.family_note));
      }
      const group = el('div', 'sh-group' + (g.in_family ? ' sh-in-family' : ''));
      group.append(el('p', 'sh-label', g.label), el('p', 'rv-weak', g.description));
      for (const eq of g.equations) {
        const row = el('div', 'sh-eq');
        row.dataset.index = String(eq.index);
        row.title = eq.hover;
        row._text = el('span', 'sh-text');
        row.append(row._text);
        const under = el('div', 'sh-origin');
        under.hidden = true;
        if (eq.origin) under.append(el('div', 'rv-weak', eq.origin));
        if (eq.flat) {
          const flat = el('div', 'sh-flat');
          drawText(flat, eq.flat.text, eq.flat.colours);
          const link = el('a', 'code', sh.flat_link);
          link.addEventListener('click', (ev) => {
            ev.stopPropagation();
            const stage = select('flatten', 'FlatEquations');
            if (stage && stage._flattenView && stage._flattenView._lightEquation) {
              stage._flattenView._lightEquation(eq.flat.row);
            }
          });
          under.append(flat, link);
        }
        row._under = under;
        row.addEventListener('click', () => choose(selected === eq.index ? null : eq.index));
        rows.set(eq.index, row);
        group.append(row, under);
        row._eq = eq;
        drawRow(eq);
      }
      box.append(group);
    }
    // Select one equation (or none): it and its origin show; its source lines light.
    function choose(index) {
      selected = index;
      for (const [i, row] of rows) {
        row.classList.toggle('on', i === index);
        row._under.hidden = i !== index;
        row.classList.remove('lit');
      }
      panel.light(index === null ? [] : rows.get(index)._eq.source_lines);
    }
    box._relight = function () {
      if (selected !== null && rows.has(selected)) panel.light(rows.get(selected)._eq.source_lines);
    };
    // The source panel's line numbers that link here (the sheet's `line_links`, which
    // the window's source panel links too).
    box._lineLinks = function () {
      const links = new Map();
      for (const l of sh.line_links) {
        links.set(l.line, {
          title: l.title,
          click: () => {
            choose(null);
            for (const i of l.equations) if (rows.has(i)) rows.get(i).classList.add('lit');
            panel.light([l.line]);
            const first = l.equations.map((i) => rows.get(i)).find(Boolean);
            if (first) first.scrollIntoView({ block: 'nearest' });
          },
        });
      }
      return links;
    };
    // *Find variable*: the sheet's tokens for the followed name (`sh.follow`), and its
    // row in the table.
    box._follow = function (name) {
      followSpans = (name && own(sh.follow, name)) || {};
      for (const row of rows.values()) drawRow(row._eq);
      for (const n of box.querySelectorAll('.sh-var')) n.classList.toggle('sh-followed', n.dataset.name === name);
    };
    box.append(el('hr'));
    box.append(el('p', 'sh-label', sh.variables_heading));
    const table = el('table', 'sh-vars');
    const head = el('tr');
    sh.columns.forEach((c, i) => { const th = el('th', null, c); if (i === 2) th.title = sh.why_hover; head.append(th); });
    table.append(head);
    for (const v of sh.variables) {
      const tr = el('tr');
      const name = el('a', 'sh-var code', v.name);
      name.dataset.name = v.name;
      name.title = `Find ${v.name}`;
      name.addEventListener('click', () => { input.value = v.name; setFollow(v.name); });
      const nameCell = el('td');
      nameCell.append(name);
      const kind = el('td', null, v.kind);
      const why = el('td', 'sh-why', v.why);
      if (v.kind_hover) { kind.title = v.kind_hover; why.title = v.kind_hover; }
      tr.append(nameCell, kind, why, el('td', null, v.start), el('td', null, v.unit));
      table.append(tr);
    }
    box.append(table);
    box._follow(followed);
    return box;
  }

  // **A replay** (`report_replay`): the player over the frames Rust composed, and the
  // view's renderer.
  function drawReplay(body, stage, d, view) {
    const replay = data.replays[stage.key][view];
    const box = el('div');
    body.append(box);
    // Never empty: `replays_json` offers a replay only where its capture is.
    window.hrwReplay(box, replay, (i, into, keep) => window.hrwReplayRenderers[view](replay, i, into, keep));
  }

  // Each sub-view's content, by its slug (`stage_view::*_view_name`). `Tree` is every
  // stage's own: the summary of a stage without a readable view, then the raw tree.
  const draws = {
    Anatomy(body, stage, d) {
      const view = el('div');
      body.append(view);
      window.hrwDrawInstanceView(view, data.instance_view, data.model);
      d._instanceView = view;
    },
    FlatEquations(body, stage, d) {
      const view = el('div');
      body.append(view);
      window.hrwDrawFlattenView(view, data.flatten_view, { paths: true, source: panel });
      d._flattenView = view;
    },
    // DAE: the equation sheet (`equation_sheet_view::sheet_json`).
    EquationSheet(body, stage, d) {
      const box = drawSheet(data.sheet);
      body.append(box);
      d._sheet = box;
    },
    // Simplify: the four transforms, each rewritten equation before and after, and
    // the alias classes (`simplify_view`).
    Transforms(body) {
      const sv = data.simplify_view;
      // The narrative is Simplify's Summary tab; this is the evidence under it.
      const box = el('div', 'dc-summary');
      if (sv.nothing) box.append(el('p', 'rv-weak', sv.nothing));
      for (const t of sv.transforms) {
        if (!t.changed || !t.rewritten.length) continue;
        const d = el('details');
        d.append(el('summary', null, t.heading));
        for (const r of t.rewritten) {
          const row = el('div', 'sv-rewrite');
          row.append(el('div', 'sv-id', r.label));
          row.append(el('code', 'sv-before', r.before));
          row.append(el('code', 'sv-after', '→ ' + r.after));
          d.append(row);
        }
        box.append(d);
      }
      if (sv.classes.length) {
        { const h = el('p'); h.append(el('strong', null, sv.classes_heading)); box.append(h); }
        box.append(el('p', 'rv-weak', sv.classes_note));
        for (const c of sv.classes) {
          const d = el('details');
          d.append(el('summary', null, c.heading));
          for (const eq of c.equations) {
            const line = el('div');
            line.append(el('code', null, eq));
            d.append(line);
          }
          if (c.retained) d.append(el('p', 'rv-weak', c.retained));
          box.append(d);
        }
      }
      // As in the window: the classes the quotient found and left alone, with Rumoca's
      // reason.
      if (sv.unchanged.length) {
        { const h = el('p'); h.append(el('strong', null, sv.unchanged_heading)); box.append(h); }
        for (const line of sv.unchanged) box.append(el('div', null, line));
      }
      body.append(box);
    },
    // Structural: what it found (`structural_view`); Index reduction: what it did
    // (`index_reduction_view`). One slug, where both stages share the row.
    Summary(body, stage) {
      // **Every stage's Summary** (Doug, 2026-12-04): Structural and Index Reduction
      // draw their own below; Simulation's is its run's; the rest are `stage_summaries`.
      if (stage.simulation) { body.append(summaryBox(sim.summary)); return; }
      if (stage.key === 'parse' && data.parse_view) {
        body.append(drawParseView(data.parse_view));
        return;
      }
      if (stage.key !== 'index_reduction' && stage.key !== 'structural') {
        body.append(summaryBox(data.stage_summaries[stage.key]));
        return;
      }
      if (stage.key === 'index_reduction') {
        const iv = data.index_reduction_view;
        const box = summaryBox(iv.summary);
        if (iv.kept.length) {
          box.append(el('p', null, iv.kept_heading));
          for (const k of iv.kept) {
            const row = el('div', 'sv-rewrite');
            row.append(el('code', null, k.excerpt));
            row.append(el('div', 'sv-id', k.where));
            box.append(row);
          }
        }
        body.append(box);
        if (data.reduction_view) body.append(drawReduction(data.reduction_view));
        return;
      }
      const sv = data.structural_view;
      const box = summaryBox(sv.summary);
      if (sv.unmatched_equations.length) {
        box.append(el('p', null, sv.equations_heading));
        for (const u of sv.unmatched_equations) {
          const row = el('div', 'sv-rewrite');
          row.append(el('div', 'sv-id', u.id));
          row.append(el('code', null, u.text));
          box.append(row);
        }
        box.append(el('p', null, sv.unknowns_heading));
        box.append(el('code', null, sv.unmatched_unknowns.join(', ')));
      }
      body.append(box);
    },
    // The Simulation tab (`report_plot`).
    Plots(body) {
      const box = el('div');
      body.append(box);
      window.hrwDrawSimulation(box, sim);
      if (box._follow) box._follow(followed);
      // A walk's moments in the system, marked on the plots beside Rumoca's events.
      if (box._moments && data.walk) box._moments(data.walk.moments);
    },
    SpyPlot(body, stage) { drawMatrices(body, stage, 'spy'); },
    Incidence(body, stage) { drawMatrices(body, stage, 'incidence'); },
    Tree(body, stage) {
      if (stage.value === null || stage.value === undefined) {
        body.append(el('div', 'empty', stage.not_reached ? 'not reached' : 'no value'));
        return;
      }
      // The stage's narrative is its Summary tab, not part of the tree.
      const tree = node(null, stage.value, []);
      tree.classList.add('tree');
      body.append(tree);
      tree.open = true;
      tree._fill();
    },
    // **Parse's compile unit** (`parse_view::unit_tree`): every file Parse covered, each
    // with its tree. Its rows are not the Parse stage's, so an item gathered here names
    // `parse_unit` rather than a path the stage does not have.
    Unit(body) {
      const tree = node(null, data.parse_unit, []);
      tree.classList.add('tree');
      tree.dataset.stage = 'parse_unit';
      body.append(tree);
      tree.open = true;
      tree._fill();
    },
  };

  const stageEls = {};
  let shown = null;
  // **The Simulation tab**, after the compilation stages as in the window: the run this report
  // carries (`simulation_view::to_json`). Its dot says whether it ran, failed or was not
  // run.
  const sim = data.simulation || { simulated: false, not_run: 'This report was written without a simulation run.' };
  const simulationTab = {
    key: 'simulation', name: 'Simulation', simulation: true,
    outcome: sim.simulated ? 'ok' : sim.error ? 'failed' : 'none',
    provenance: '', note: null, value: null,
  };
  for (const stage of data.stages.concat([simulationTab])) {
    // A focusable tab rather than a <button>, so the `+` inside it is not a button
    // nested in a button (which HTML forbids and assistive technology misreads).
    const tab = el('div', 'stage-tab ' + stage.outcome);
    tab.setAttribute('role', 'tab');
    tab.tabIndex = 0;
    tab.dataset.stage = stage.key;
    tab.dataset.stageName = stage.name;
    tab.title = stage.outcome + (stage.note ? ` — ${stage.note}` : '');
    const chip = el('span', 'follow-count');
    // No `+` on Simulation yet: an item names a node of a stage's value, which the run
    // is not.
    tab.append(el('span', 'dot'), el('span', 'name', stage.name), chip);
    if (!stage.simulation) tab.append(addButton());
    stageTabs.append(tab);

    const d = el('div', 'stage');
    d.id = 'stage-' + stage.key;
    d.dataset.stage = stage.key;
    d.dataset.stageName = stage.name;
    d.hidden = true;
    const head = el('div', 'stage-head');
    head.append(el('span', 'name', stage.name), el('span', 'badge ' + stage.outcome, stage.outcome),
      el('span', 'provenance', stage.provenance));
    d.append(head);
    if (stage.note) d.append(el('div', 'note', stage.note));
    // What went wrong: composed and escaped in Rust (`what_went_wrong_html`), inserted here.
    if (stage.what_went_wrong) d.insertAdjacentHTML('beforeend', stage.what_went_wrong);
    // The sub-view row, only when there are two or more tabs.
    const row = stage.simulation
      ? (sim.summary ? [{ view: 'Summary', label: data.summary_label }, { view: 'Plots', label: data.plots_label }]
        : [{ view: 'Plots', label: data.plots_label }])
      : (data.tabs && data.tabs[stage.key]) || [{ view: 'Tree', label: 'Tree' }];
    const subTabs = el('div', 'sub-tabs');
    subTabs.setAttribute('role', 'tablist');
    if (row.length > 1) d.append(subTabs);
    const bodies = {};
    for (const t of row) {
      const button = el('button', 'sub-tab', t.label);
      button.setAttribute('role', 'tab');
      button.dataset.view = t.view;
      if (t.hover) button.title = t.hover;
      subTabs.append(button);
      const body = el('div', 'body sub');
      body.dataset.view = t.view;
      body.hidden = true;
      d.append(body);
      bodies[t.view] = { body, filled: false };
    }
    let view = row[0].view;
    // Show one sub-view, drawing it the first time.
    d._view = function (name) {
      if (!bodies[name]) name = row[0].view;
      view = name;
      for (const [k, b] of Object.entries(bodies)) {
        b.body.hidden = k !== name;
        if (k === name && !b.filled) {
          b.filled = true;
          (draws[k] || drawReplay)(b.body, stage, d, k);
          markWithin(b.body);
        }
      }
      for (const b of subTabs.children) {
        b.classList.toggle('on', b.dataset.view === name);
        b.setAttribute('aria-selected', String(b.dataset.view === name));
      }
      // The source panel's links belong to the view on screen, as in the window.
      if (shown === stage.key) linkSource();
      if (shown === stage.key && window.hrwReportPosition) window.hrwReportPosition();
    };
    d._current = () => view;
    // The sub-view's label as its tab shows it, for the position the page reports.
    d._label = () => (row.find((t) => t.view === view) || { label: view }).label;
    d._fill = () => d._view(view);
    d._tree = () => (bodies.Tree ? bodies.Tree.body.querySelector(':scope > details') : null);
    d._unitTree = () => (bodies.Unit ? bodies.Unit.body.querySelector(':scope > details') : null);
    d._chip = chip;
    subTabs.addEventListener('click', (e) => {
      const b = e.target.closest('button.sub-tab');
      if (b) d._view(b.dataset.view);
    });
    tab.addEventListener('click', (e) => {
      if (e.target.closest('button.add, .follow-count')) return;
      select(stage.key);
    });
    tab.addEventListener('keydown', (e) => {
      if ((e.key === 'Enter' || e.key === ' ') && e.target === tab) { e.preventDefault(); select(stage.key); }
    });
    stageEls[stage.key] = { stage, d, tab };
    area.append(d);
  }

  // The source panel's line links and lit lines come from the view on screen:
  // Flatten's flat equations link its connect lines; no other view does yet.
  function linkSource() {
    const at = stageEls[shown];
    const view = at && at.d._current();
    const flatten = view === 'FlatEquations' && at.d._flattenView;
    const sheet = view === 'EquationSheet' && at.d._sheet;
    panel.setLinks(flatten ? flatten._lineLinks() : sheet ? sheet._lineLinks() : null);
    // Setting links clears what the last view lit; a sheet coming back re-lights its
    // selection.
    if (sheet && sheet._relight) sheet._relight();
  }

  // **Show one stage**, on its sub-view `view` if given, else the one it was on.
  function select(key, view) {
    const at = stageEls[key];
    if (!at) return null;
    shown = key;
    for (const [k, other] of Object.entries(stageEls)) {
      other.d.hidden = k !== key;
      other.tab.classList.toggle('on', k === key);
      other.tab.setAttribute('aria-selected', String(k === key));
    }
    at.d._view(view || at.d._current());
    if (window.hrwReportPosition) window.hrwReportPosition();
    return at.d;
  }


  // ---- Following a variable ----
  //
  // Pick a variable; every stage says how many places its IR names it, matching
  // rows are highlighted, collapsed nodes holding a match are marked, and the
  // arrows step through every match in pipeline order. **Which rows match is
  // computed in Rust** (`follow_data`, the same matcher live HRW uses); this only
  // draws it. The DAE's references by number are counted too
  // (`bridge::mention_index_numbered`); other numbered references are not, and the
  // chip's hover says so.
  const follow = data.follow || { names: [], mentions: {} };
  let followed = null;   // the name, or null
  let hits = [];         // [{ stage, path }] in pipeline order
  let hitIndex = -1;
  let hitSets = {};      // stage key -> Set of JSON paths that match
  let holdSets = {};     // stage key -> Set of JSON paths that contain a match
  // The source's matches for the variable being found, [line, start16, end16, via],
  // or null when the page has no name resolution for its source (no claim of none).
  function sourceFound() {
    if (!followed || !follow.source) return null;
    return own(follow.source, followed) || [];
  }

  const input = el('input');
  input.setAttribute('list', 'follow-names');
  input.placeholder = follow.names.length ? 'variable name' : 'no variables to follow';
  input.disabled = !follow.names.length;
  const options = el('datalist');
  options.id = 'follow-names';
  for (const name of follow.names) { const o = el('option'); o.value = name; options.append(o); }
  const followStatus = el('span', 'follow-status');
  const prev = el('button', null, '◀');
  prev.title = 'Previous match';
  const next = el('button', null, '▶');
  next.title = 'Next match';
  const stop = el('button', null, '×');
  stop.title = 'Clear';
  // "Find variable", not "Find": this matches references to one variable by
  // identity, not text, so `v` does not find the v in `v_max` (Doug, 2026-12-03).
  // The bar is sticky, so it stays on screen while the arrows scroll the page.
  followBar.append(el('span', 'label', 'Find variable'), input, options, prev, next, stop, followStatus);

  function markWithin(container) {
    if (!followed) return;
    const own = container.closest ? container.closest('[data-stage]') : null;
    const rows = container.querySelectorAll('[data-path]');
    for (const row of [container].concat(Array.from(rows))) {
      if (!row.dataset || row.dataset.path === undefined) continue;
      const stage = (own && own.contains(row) ? own : row.closest('[data-stage]'));
      const key = stage ? stage.dataset.stage : null;
      row.classList.toggle('hit', !!(hitSets[key] && hitSets[key].has(row.dataset.path)));
      row.classList.toggle('holds-hit', !!(holdSets[key] && holdSets[key].has(row.dataset.path)));
    }
  }

  function clearMarks() {
    for (const row of root.querySelectorAll('.hit, .holds-hit')) row.classList.remove('hit', 'holds-hit', 'current');
  }

  function setFollow(name) {
    clearMarks();
    followed = name && follow.names.includes(name) ? name : null;
    hits = []; hitIndex = -1; hitSets = {}; holdSets = {};
    // The source first (`source_mentions`): where name resolution put the variable,
    // or a component holding it, in the model as written.
    const inSource = sourceFound();
    (inSource || []).forEach((m, k) => hits.push({ source: true, k }));
    panel.mark(followed, inSource, null);
    for (const stage of data.stages) {
      const d = document.getElementById('stage-' + stage.key);
      const byName = follow.mentions[stage.key];
      if (!followed) { d._chip.textContent = ''; d._chip.title = ''; continue; }
      const paths = byName ? (own(byName, followed) || []) : null;
      if (paths === null) {
        d._chip.textContent = 'no IR';
        d._chip.title = 'This stage produced no value to search';
        continue;
      }
      hitSets[stage.key] = new Set(paths.map((p) => JSON.stringify(p)));
      holdSets[stage.key] = new Set();
      for (const p of paths) {
        for (let i = 0; i < p.length; i++) holdSets[stage.key].add(JSON.stringify(p.slice(0, i)));
        hits.push({ stage: stage.key, path: p });
      }
      d._chip.textContent = paths.length ? `${paths.length} found` : 'none found';
      d._chip.title = 'Places this stage’s IR refers to the variable: by name, or, in the ' +
        'DAE, by its number in the variables table. Other numbered references (such as the ' +
        'DAE’s discrete-equation targets, and later stages’ registers) are not counted.';
    }
    root.classList.toggle('following', !!followed);
    // For views drawn later (a replay's canvas), which mark the name as they appear.
    window.hrwFollowed = followed;
    markNames(root);
    for (const box of root.querySelectorAll('.mx, .sheet, .sim')) if (box._follow) box._follow(followed);
    if (followed) {
      const inStages = hits.filter((h) => !h.source);
      const stages = new Set(inStages.map((h) => h.stage)).size;
      followStatus.textContent = inSource
        ? `${inSource.length} in the source, ${inStages.length} in ${stages} stage(s)`
        : `${inStages.length} found in ${stages} stage(s)`;
      // What the source count counts, and what it does not yet (`SOURCE_COUNT_HOVER`).
      followStatus.title = inSource ? (follow.source_note || '') : '';
      markWithin(root);
    } else {
      followStatus.textContent = name ? `"${name}" is not a variable of this model` : '';
    }
  }

  // Show `stageKey`'s Tree sub-view (or Parse's compile unit, `view` 'Unit') and open it
  // along `path`, building only what lies on the way.
  function reveal(stageKey, path, view) {
    const unit = view === 'Unit';
    const stage = select(stageKey, unit ? 'Unit' : 'Tree');
    if (!stage) return null;
    let at = unit ? stage._unitTree() : stage._tree();
    if (!at) return null;
    for (let i = 0; i < path.length; i++) {
      at.open = true;
      at._showKey(path[i]);
      const want = JSON.stringify(path.slice(0, i + 1));
      const child = Array.from(at.children).find((c) => c.dataset && c.dataset.path === want);
      if (!child) return null;
      at = child;
    }
    return at;
  }

  function jump(step) {
    if (!hits.length) return;
    hitIndex = (hitIndex + step + hits.length) % hits.length;
    const h = hits[hitIndex];
    for (const c of root.querySelectorAll('.current')) c.classList.remove('current');
    if (h.source) {
      // The source panel, shown if it was hidden, with this match current.
      showSide(true);
      panel.mark(followed, sourceFound(), h.k);
    } else {
      panel.mark(followed, sourceFound(), null);
      const row = reveal(h.stage, h.path);
      if (row) {
        row.classList.add('current');
        row.scrollIntoView({ block: 'center' });
      }
    }
    followStatus.textContent = `match ${hitIndex + 1} of ${hits.length}`;
  }

  input.addEventListener('change', () => setFollow(input.value.trim()));
  next.addEventListener('click', () => jump(1));
  prev.addEventListener('click', () => jump(-1));
  stop.addEventListener('click', () => { input.value = ''; setFollow(null); });
  // A name in the source panel finds that variable, as a click on a name in live
  // HRW's source pane follows it.
  panel.onName = (name) => { input.value = name; setFollow(name); };
  // A count on a stage jumps to that stage's first match.
  root.addEventListener('click', (e) => {
    const chip = e.target.closest('.follow-count');
    if (!chip || !followed) return;
    e.preventDefault();
    const stage = chip.closest('[data-stage]').dataset.stage;
    const first = hits.findIndex((h) => h.stage === stage);
    if (first >= 0) { hitIndex = first - 1; jump(1); }
  });

  // ---- A walk-through ----
  //
  // An ordered list of stops Claude wrote through this report, in answer to a
  // question or as a tour. ◀ ▶ step through them, each opening the tree to its node
  // (`reveal`, the find bar's own) and showing its prose. Rust checked every stop
  // resolves before writing the page and rendered the prose (`attach_walk`), so
  // this only draws.
  // The walk on screen. A page may carry several (`attach_walks`): the model walk and the
  // run's, chosen in the panel's head; `let`, because choosing another replaces it.
  let walk = data.walk;
  let walkAt = -1;
  const walkView = {};

  // **Where the page is, told to the extension** (Doug, 2026-12-24: Claude could not see
  // the report tab): the stage, its sub-view, and the walk's stop. The extension writes it
  // to `report-view.json` and the prompt hook prints it. Set on `window` here, after the
  // walk's variables exist, so a call before this line (the first `select`) is a no-op;
  // the page's other script calls it once VS Code's API is in hand.
  window.hrwReportPosition = function () {
    const api = window.hrwVscode;
    if (!api || !shown || !stageEls[shown]) return;
    const d = stageEls[shown].d;
    const onStop = walk && walkAt >= 0;
    api.postMessage({
      kind: 'position',
      stage: shown,
      stageName: d.dataset.stageName || null,
      view: d._label ? d._label() : null,
      walk: walk ? walk.title : null,
      stop: onStop ? walkAt + 1 : null,
      stops: walk ? walk.stops.length : null,
      where: onStop && walkView.where ? walkView.where.textContent : null,
    });
  };
  if (walk) {
    const walkPanel = el('div', 'walk');
    const head = el('div', 'walk-head');
    walkView.prev = el('button', null, '\u25c0');
    walkView.prev.title = 'Previous stop';
    walkView.next = el('button', null, '\u25b6');
    walkView.next.title = 'Next stop';
    walkView.status = el('span', 'walk-status');
    walkView.title = el('span', 'walk-title', walk.title);
    const choices = data.walks || [];
    if (choices.length > 1) {
      // Each walk by its label and title; choosing one starts it at its question.
      const chooser = document.createElement('select');
      chooser.className = 'walk-chooser';
      choices.forEach((c, i) => {
        const option = document.createElement('option');
        option.value = i;
        // A walk HRW did not write has no kind, and is named by its title alone.
        option.textContent = c.label ? `${c.label}: ${c.title}` : c.title;
        chooser.append(option);
      });
      chooser.value = data.walk_index || 0;
      chooser.addEventListener('change', () => {
        walk = choices[+chooser.value].walk;
        walkView.title.textContent = walk.title;
        walkView.warning.textContent = walk.warning ? '\u26a0 ' + walk.warning : '';
        showOpening();
        window.hrwReportPosition();
        // The plots mark this walk's moments, not the last one's.
        const box = root.querySelector('.sim');
        if (box && box._moments) box._moments(walk.moments);
      });
      head.append(el('span', 'label', 'Walk'), chooser);
    } else {
      head.append(walkView.title);
    }
    head.append(walkView.prev, walkView.next, walkView.status);
    walkView.where = el('div', 'walk-where');
    walkView.prose = el('div', 'walk-prose');
    // How far the walk is checked, said on the page itself, since a page may be read by
    // someone who has not been told (`WALK_CHECKED_NOTE`).
    // What the window warned of when it exported the walk (`Walk::warning`), said where
    // the window says it; drawn for each walk the chooser picks.
    walkView.warning = el('div', 'walk-warning', walk.warning ? '\u26a0 ' + walk.warning : '');
    walkPanel.append(head, el('div', 'walk-checked', walk.checked_note || ''), walkView.warning, walkView.where, walkView.prose);
    // A walk that failed its check is named, not silently missing from a shared page.
    for (const missing of data.walks_left_out || []) {
      walkPanel.append(el('div', 'walk-left-out', 'Not included: ' + missing));
    }
    bars.insertBefore(walkPanel, followBar);

    // **A figure or a film drawn from the run** (`figure::Figure::to_json`). Rust drew every
    // frame, as SVG; this shows one at a time, and uncovers each layer up to the frame's
    // edge by the width of the nested <svg> that holds it, which clips what is inside.
    let filmTimer = null;
    function stopFilm() { clearTimeout(filmTimer); filmTimer = null; }
    function walkFigure(fig) {
      const box = el('figure', 'walk-figure');
      const heading = el('div', 'walk-figure-heading');
      const words = el('div', 'walk-figure-words');
      const picture = el('div', 'walk-figure-picture');
      const layers = fig.layers.map((svg) =>
        `<svg class="film-layer" x="0" y="0" width="${fig.width}" height="${fig.height}">${svg}</svg>`).join('');
      picture.innerHTML = `<svg class="film" viewBox="0 0 ${fig.width} ${fig.height}" role="img">`
        + fig.base + layers + '<g class="film-frame"></g></svg>';
      const layerEls = [...picture.querySelectorAll('.film-layer')];
      const frameEl = picture.querySelector('.film-frame');
      const last = fig.frames.length - 1;
      let at = last;
      const range = document.createElement('input');
      const play = el('button', null, '\u25b6 Play');
      function show(i) {
        at = i;
        const f = fig.frames[i];
        heading.textContent = f.heading;
        words.textContent = f.words;
        layerEls.forEach((l, k) => l.setAttribute('width', f.edges[k]));
        frameEl.innerHTML = f.svg;
        range.value = i;
      }
      function pause() { stopFilm(); play.textContent = '\u25b6 Play'; }
      function next() {
        filmTimer = setTimeout(() => {
          if (at >= last) { pause(); return; }
          show(at + 1);
          next();
        }, fig.frames[at].ms);
      }
      box.append(heading);
      if (last > 0) {
        box.append(words, picture);
        const controls = el('div', 'walk-figure-controls');
        range.type = 'range'; range.min = 0; range.max = last; range.step = 1;
        range.addEventListener('input', () => { pause(); show(+range.value); });
        play.addEventListener('click', () => {
          if (filmTimer !== null) { pause(); return; }
          if (at >= last) show(0);
          play.textContent = '\u23f8 Pause';
          next();
        });
        controls.append(play, range);
        box.append(controls);
      } else {
        box.append(picture);
      }
      box.append(el('figcaption', null, fig.note));
      show(last);
      return box;
    }

    // **The opening page**: the walk's question, *Before you start*, and how to begin. It is
    // one of the places the arrows visit, between the last stop and the first, since a
    // reader goes back to it (Doug, 2026-12-28).
    function showOpening() {
      stopFilm();
      walkAt = -1;
      walkView.status.textContent = `${walk.stops.length} stops \u2014 press \u25b6 to begin`;
      walkView.prose.innerHTML = (walk.question_html || '') + (walk.before_html || '');
      for (const c of root.querySelectorAll('.current')) c.classList.remove('current');
    }
    // One place on or back, as the window's `step_walk`: -1 is the opening page.
    function stepWalk(by) {
      const count = walk.stops.length;
      let to = walkAt + by;
      if (to < -1) to = count - 1;
      if (to < 0 || to >= count) showOpening(); else showStop(to);
      window.hrwReportPosition();
    }
    function showStop(i) {
      walkAt = i;
      const stop = walk.stops[walkAt];
      walkView.status.textContent = `Stop ${walkAt + 1} of ${walk.stops.length}`;
      const tree = typeof stop.tree === 'string';
      const plot = stop.plot;
      walkView.where.textContent = `${stop.stage_name}: ` + (plot
        ? `${plot.show.join(', ')}, t = ${+plot.from.toPrecision(6)} to ${+plot.to.toPrecision(6)}`
        : tree
        ? `the tree > ${stop.tree || '(root)'}`
        : (stop.file ? stop.file + ' > ' : '')
          + (stop.path.length ? stop.path.join(' > ') : '(whole stage)'));
      // The stop's own text in its own box, beneath the headings added before it.
      walkView.prose.innerHTML = '';
      const text = el('div', 'walk-text');
      text.innerHTML = stop.html;
      walkView.prose.append(text);
      // A diagram drawn from the compile's data (`diagram::Diagram::to_svg`), under the
      // text it illustrates, with what it leaves out.
      if (stop.diagram_svg) {
        const figure = el('figure', 'walk-diagram');
        figure.innerHTML = stop.diagram_svg;
        figure.append(el('figcaption', null, stop.diagram_caption || ''));
        walkView.prose.append(figure);
      }
      stopFilm();
      if (stop.figure) walkView.prose.append(walkFigure(stop.figure));
      // The engineering layer first, in its own band with its sources, then Rumoca's
      // account under its own heading: problem before mechanism (Doug, 2026-12-22).
      // Both headings on every stop: a stop with no story says so (`NO_STORY`).
      const band = el('div', 'walk-story');
      band.append(el('div', 'walk-layer', 'In the system'));
      if (stop.story) {
        const body = el('div', 'walk-body');
        body.innerHTML = stop.story.html;
        band.append(body, el('div', 'walk-from', 'from ' + stop.story.from.join('; ')));
      } else {
        band.append(el('div', 'walk-from', walk.no_story));
      }
      // Where the stop points, under a heading like the others (Doug, 2026-12-23).
      walkView.prose.prepend(el('div', 'walk-layer', 'On screen'), walkView.where,
        band, el('div', 'walk-layer', 'In Rumoca'));
      // The Why continues Rumoca's account, a paragraph below it, with no heading of its
      // own (Doug, 2026-12-23).
      if (stop.why_html) {
        const why = el('div', 'walk-why walk-body');
        why.innerHTML = stop.why_html;
        walkView.prose.append(why);
      }
      for (const c of root.querySelectorAll('.current')) c.classList.remove('current');
      if (plot) {
        // The Simulation tab's plots, showing only the stop's curves over its window.
        const stage = select('simulation', 'Plots');
        const box = stage && stage.querySelector('.sim');
        if (box && box._show) box._show(plot.show, plot.from, plot.to);
        if (stage) {
          stage.scrollIntoView({ block: 'start' });
          window.scrollBy(0, -bars.offsetHeight - 8);
        }
        return;
      }
      if (tree) {
        // A node of the instance tree: open Flatten, bring its view under the bars,
        // and let the view expand the tree down to the node (`_revealTree`).
        const stage = select(stop.stage, 'FlatEquations');
        const view = stage._flattenView;
        view.scrollIntoView({ block: 'start' });
        window.scrollBy(0, -bars.offsetHeight - 8);
        view._revealTree(stop.tree);
        return;
      }
      if (!stop.path.length) {
        // A whole stage: its top, where a stage's view (Flatten's source beside its
        // equations) sits above the raw tree, just below the sticky bars.
        const stage = select(stop.stage);
        stage.scrollIntoView({ block: 'start' });
        window.scrollBy(0, -bars.offsetHeight - 8);
        return;
      }
      // A stop on a file of Parse's compile unit opens that view, at that file's node.
      const row = stop.file
        ? reveal(stop.stage, [stop.file, ...stop.path], 'Unit')
        : reveal(stop.stage, stop.path);
      if (row) {
        row.classList.add('current');
        row.scrollIntoView({ block: 'center' });
      }
    }
    showOpening();
    // Each step tells the extension where the page now is (`hrwReportPosition`).
    walkView.next.addEventListener('click', () => stepWalk(1));
    walkView.prev.addEventListener('click', () => stepWalk(-1));
    // Exported from the window mid-walk: open at the stop that was on screen.
    if (Number.isInteger(walk.start)) showStop(walk.start);
    // A source link in the prose (`walk_marks`, `[[src: …]]`): light its line in the
    // source panel, shown if it was hidden.
    walkView.prose.addEventListener('click', (ev) => {
      // A link into the compile (`walk_marks`, `[[hrw://… | words]]`): its stage, or the
      // node in the stage's tree, opened and marked as a node stop is.
      const place = ev.target.closest('a.walk-place');
      if (place) {
        ev.preventDefault();
        const path = JSON.parse(place.dataset.path);
        if (!path.length) {
          const stage = select(place.dataset.stage);
          stage.scrollIntoView({ block: 'start' });
          window.scrollBy(0, -bars.offsetHeight - 8);
          return;
        }
        for (const c of root.querySelectorAll('.current')) c.classList.remove('current');
        const row = reveal(place.dataset.stage, path);
        if (row) {
          row.classList.add('current');
          row.scrollIntoView({ block: 'center' });
        }
        return;
      }
      // A link into Rumoca's code (`walk_marks::Link::Code`): opened in an editor tab by
      // the extension, under the repository, as Parse's Summary's links are.
      // A breakpoint at a function (`walk_marks::Link::Breakpoint`): armed by the
      // extension, as HRW's window arms one; it stops when that code next runs under the
      // debugger.
      const brk = ev.target.closest('a.walk-break');
      if (brk) {
        ev.preventDefault();
        const api = window.hrwVscode;
        if (api) api.postMessage({ kind: 'arm-breakpoint', base: 'repo', path: brk.dataset.file, line: Number(brk.dataset.line) });
        return;
      }
      const code = ev.target.closest('a.walk-code');
      if (code) {
        ev.preventDefault();
        const api = window.hrwVscode;
        const line = Number(code.dataset.line) || null;
        if (api) api.postMessage({ kind: 'open-file', base: 'repo', path: code.dataset.file, line });
        return;
      }
      const link = ev.target.closest('a.walk-src');
      if (!link) return;
      ev.preventDefault();
      showSide(true);
      panel.light([Number(link.dataset.line)]);
    });
  }

  // ---- Gathering items for a question ----
  //
  // The tray is `GATHER_JS`; this tells it about the
  // report: where its `+` buttons are, what a gathered item is part of, and what to
  // send with the set.
  // What an element is part of: its stage, and the innermost tree row holding it.
  function locate(e) {
    const row = e.closest('[data-path]');
    const stage = e.closest('[data-stage]');
    return {
      stage_key: stage ? stage.dataset.stage : null,
      stage_name: stage ? stage.dataset.stageName : null,
      path: row ? JSON.parse(row.dataset.path) : [],
    };
  }

  // The first stage shown: the first that failed, where the reader will look, else
  // the first. Last, because drawing a pane marks *Find variable*'s state.
  const failed = data.stages.find((s) => s.outcome === 'failed');
  select((failed || data.stages[0]).key);

  window.hrwGather = {
    root,
    locate,
    meta: () => ({ model: data.model, source: data.source,
      report_id: data.report_id || null, following: followed }),
  };
})();
"#;

/// **The tray for gathering items for a question** (shared with the guide's pages until
/// the guide was deleted on 2026-12-23).
///
/// Doug adds report rows (`+`) and text selections (*Add to question*) to a tray, then
/// types his question in the Claude chat. Every change posts the whole set to the HRW
/// extension, which writes `.hrw-bridge/report-items.json`; the prompt hook prints it
/// with his next message, once (`context_hook::report_items`), and the extension then
/// reports `items-delivered`. One implementation for both pages, so the tray cannot
/// behave differently in one of them. The page tells it what it needs through
/// `window.hrwGather`: `root` (where `+` buttons are), `locate(element)` (what an item
/// is part of) and `meta()` (what to send with the set). Opened outside VS Code there is
/// no extension to receive anything, so nothing is offered rather than shown and
/// silently ignored.
pub(crate) const GATHER_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  const page = window.hrwGather;
  const vscode = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : null;
  // VS Code hands its API out once per page, so the page's other script (the Parse
  // Summary's links to source, `openSource`) borrows it from here.
  window.hrwVscode = vscode;
  // Where the page is, now that the extension can be told (`hrwReportPosition`).
  if (vscode && window.hrwReportPosition) window.hrwReportPosition();
  if (vscode) {
    // Record this page's own file (the extension marks it in <head>), so VS Code can
    // reopen the tab on it after a reload.
    const marker = document.querySelector('meta[name="hrw-page"]');
    if (marker) vscode.setState({ page: marker.content });
  }
  if (!page || !vscode) return;
  document.body.classList.add('gather');

  const addText = el('button', 'add-text', 'Add to question');
  const tray = el('aside', 'tray');
  const head = el('div', 'head');
  const title = el('span');
  const clear = el('button', null, 'Clear');
  head.append(title, clear);
  const list = el('ol');
  const status = el('div', 'status');
  tray.append(head, list, status);
  document.body.append(addText, tray);

  let items = [];
  // True once the set went with a message (or was replaced from another report):
  // the next add starts a new set instead of growing one already asked about.
  let spent = false;
  let pendingText = null;

  function label(item) {
    // An item with no stage path (selected text outside a stage) is named by its page.
    const where = item.path.length ? item.path.join(' > ') : '(whole stage)';
    const base = item.stage_key ? `${item.stage_name || '?'}: ${where}` : (item.stage_name || 'this page');
    if (item.kind !== 'text') return base;
    const t = item.text.length > 60 ? item.text.slice(0, 57) + '...' : item.text;
    return `"${t}" in ${base}`;
  }

  function draw(message) {
    tray.style.display = items.length || message ? 'block' : 'none';
    tray.classList.toggle('delivered', spent);
    title.textContent = `Question items (${items.length})`;
    list.replaceChildren(...items.map((item, i) => {
      const li = el('li', null, label(item));
      const x = el('button', null, '×');
      x.title = 'Remove';
      x.addEventListener('click', () => { items.splice(i, 1); save(); });
      li.append(x);
      return li;
    }));
    if (message !== undefined) status.textContent = message;
  }

  function save() {
    spent = false;
    draw(items.length ? 'Saving...' : 'Cleared.');
    vscode.postMessage(Object.assign({ kind: 'items' }, page.meta(), { items }));
  }

  function add(item) {
    if (spent) { items = []; spent = false; }
    const same = (a) => a.kind === item.kind && a.stage_key === item.stage_key &&
      JSON.stringify(a.path) === JSON.stringify(item.path) && a.text === item.text;
    if (!items.some(same)) items.push(item);
    save();
  }

  // The matrices add a block or row by click rather than by a `+` (`report_matrix`).
  window.hrwAddItem = add;

  clear.addEventListener('click', () => { items = []; save(); });

  page.root.addEventListener('click', (e) => {
    const button = e.target.closest('button.add');
    if (!button) return;
    e.preventDefault(); // inside a <summary>, a click would also open or close it
    e.stopPropagation();
    add(Object.assign({ kind: 'node' }, page.locate(button)));
  });

  addText.addEventListener('mousedown', (e) => e.preventDefault()); // keep the selection
  addText.addEventListener('click', () => {
    if (pendingText) add(pendingText);
    pendingText = null;
    addText.style.display = 'none';
    window.getSelection().removeAllRanges();
  });

  document.addEventListener('mouseup', (e) => {
    if (e.target === addText || tray.contains(e.target)) return;
    setTimeout(() => {
      const sel = window.getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed || !sel.toString().trim()) {
        addText.style.display = 'none';
        pendingText = null;
        return;
      }
      const range = sel.getRangeAt(0);
      let e = range.commonAncestorContainer;
      if (e.nodeType !== 1) e = e.parentElement;
      pendingText = Object.assign({ kind: 'text', text: range.toString() }, page.locate(e));
      const rects = range.getClientRects();
      const last = rects.length ? rects[rects.length - 1] : range.getBoundingClientRect();
      addText.style.left = Math.max(4, Math.min(last.right + 6, window.innerWidth - 140)) + 'px';
      addText.style.top = Math.max(4, Math.min(last.bottom + 4, window.innerHeight - 34)) + 'px';
      addText.style.display = 'block';
    }, 0);
  });
  document.addEventListener('scroll', () => { addText.style.display = 'none'; }, true);

  // The extension answers every save, so a failed write is never silent.
  window.addEventListener('message', (event) => {
    const reply = event.data || {};
    if (reply.kind === 'items-saved') {
      draw(items.length ? 'Your next message in the Claude chat carries these. Type your question there.' : 'Cleared.');
    } else if (reply.kind === 'items-failed') {
      draw('Not saved: ' + reply.error);
    } else if (reply.kind === 'items-delivered') {
      spent = true;
      draw('Delivered with your message. Adding an item starts a new set.');
    } else if (reply.kind === 'items-replaced' && items.length) {
      spent = true;
      draw('Items gathered in another report replaced these; they will not be delivered.');
    }
  });
})();
"#;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn without_report_the_app_starts() {
        assert_eq!(parse_args(&args(&["--half"])), Ok(None));
    }

    /// **The report runs to the model's declared stop time**, as the window does; a walk's
    /// own `t_end` wins, and a declared time HRW cannot run falls back to the default and
    /// says so (silence there would be a report quietly shorter than its model).
    #[test]
    fn the_report_runs_to_the_models_stop_time() {
        let default = crate::worker::DEFAULT_SIM_T_END;
        assert_eq!(report_stop_time(None, Some(50.0)), (50.0, None));
        assert_eq!(report_stop_time(Some(10.0), Some(50.0)), (10.0, None));
        assert_eq!(report_stop_time(None, None), (default, None));
        let (t, note) = report_stop_time(None, Some(900.0));
        assert_eq!(t, default);
        let note = note.expect("an unusable stop time must be reported");
        assert!(note.contains("StopTime = 900"), "{note}");
    }

    #[test]
    fn report_takes_exactly_one_target() {
        assert_eq!(
            parse_args(&args(&["--report", "--file", "Rover.mo"])),
            Ok(Some(ReportArgs {
                target: Target::File("Rover.mo".into()),
                model: None,
                out: None,
                walk: None,
                open: false,
            }))
        );
        assert_eq!(
            parse_args(&args(&[
                "--report",
                "--file",
                "Day.mo",
                "--model",
                "DayWhatIf"
            ]))
            .map(|parsed| parsed.and_then(|p| p.model)),
            Ok(Some("DayWhatIf".to_owned())),
            "--model names which of the file's classes to compile"
        );
        assert_eq!(
            parse_args(&args(&[
                "--report",
                "--msl",
                "Modelica.Blocks.Examples.PID_Controller",
                "--out",
                "p.html"
            ])),
            Ok(Some(ReportArgs {
                target: Target::Msl("Modelica.Blocks.Examples.PID_Controller".into()),
                model: None,
                out: Some("p.html".into()),
                walk: None,
                open: false,
            }))
        );
        assert_eq!(
            parse_args(&args(&["--report", "--scenario", "rumoca-scenario.toml"]))
                .map(|parsed| parsed.map(|p| p.target)),
            Ok(Some(Target::Scenario("rumoca-scenario.toml".into()))),
            "a scenario is a target of its own; the model comes from it"
        );
        for bad in [
            &["--report"][..],
            &["--report", "--file"],
            &["--report", "--file", "--out", "p.html"],
            &["--report", "--file", "A.mo", "--msl", "B"],
            &["--report", "--msl", "B", "--model", "M"],
            &["--report", "--file", "A.mo", "--scenario", "s.toml"],
            &["--report", "--scenario", "s.toml", "--model", "M"],
        ] {
            assert!(
                parse_args(&args(bad)).is_err(),
                "{bad:?} must be refused with the usage"
            );
        }
    }

    /// The roster is `StageKind::COMPILATION`; a stage missing from the page would be
    /// a stage silently absent from the report.
    #[test]
    fn every_compilation_stage_is_in_the_report() {
        let data = report_data("M", "M.mo", &StageBundle::default(), &[]);
        let keys: Vec<String> = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["key"].as_str().unwrap().to_owned())
            .collect();
        let expected: Vec<String> = StageKind::COMPILATION
            .iter()
            .map(|k| k.notebook_key())
            .collect();
        assert_eq!(keys, expected);
    }

    /// The outcome and provenance are the stage's own, not a default.
    #[test]
    fn a_stage_reports_its_own_outcome_and_value() {
        let stages = StageBundle {
            dae: Stage::ok(serde_json::json!({ "x": 1 })),
            ..Default::default()
        };
        let data = report_data("M", "M.mo", &stages, &[]);
        let dae = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "dae")
            .unwrap();
        assert_eq!(dae["outcome"], "ok");
        assert_eq!(dae["provenance"], "compiler");
        assert_eq!(dae["value"]["x"], 1);
        let parse = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "parse")
            .unwrap();
        assert_eq!(
            parse["provenance"], "empty",
            "an unset stage must not claim the compiler's content"
        );
    }

    /// **A failed stage carries the window's "What went wrong", and the page draws it.**
    ///
    /// On `UndefinedRef`'s real compile, the stage that stopped carries the summary
    /// composed from the same `error_blocks::blocks` the GPUI window draws — its heading
    /// and the compiler's message, escaped — and no stage without an error carries one.
    /// Then, in headless Chromium, the failed stage's pane shows it open above the
    /// sub-views. Must-fire: before 2026-12-17 the stage carried no summary at all.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn a_failed_stage_carries_what_went_wrong() {
        let crate::worker::FromWorker::Compiled { stages, .. } =
            crate::worker::test_msl::compile_test_model_shared("UndefinedRef")
        else {
            panic!("UndefinedRef: expected Compiled");
        };
        let data = report_data("UndefinedRef", "UndefinedRef.mo", &stages, &[]);
        let mut with_summary = Vec::new();
        for (&kind, json) in StageKind::COMPILATION
            .iter()
            .zip(data["stages"].as_array().expect("stages"))
        {
            let stage = stages.get(kind);
            let Some(html) = json["what_went_wrong"].as_str() else {
                assert!(
                    crate::error_blocks::error_of(stage).is_none(),
                    "{kind:?} has an error and no summary"
                );
                continue;
            };
            let error = crate::error_blocks::error_of(stage).expect("a summary needs an error");
            assert!(
                html.starts_with("<details class=\"what-went-wrong\" open>"),
                "{html}"
            );
            assert!(
                html.contains("<summary>What went wrong</summary>"),
                "{html}"
            );
            let crate::error_blocks::Block::Heading(heading) =
                &crate::error_blocks::blocks(error, kind)[0]
            else {
                panic!("the first block is the heading");
            };
            assert!(html.contains(&escape_html(heading)), "{html}");
            let message = error["message"].as_str().expect("the compiler's message");
            assert!(
                html.contains(&escape_html(message)),
                "the compiler's own message, escaped: {html}"
            );
            with_summary.push(json["key"].as_str().unwrap_or_default().to_owned());
        }
        assert_eq!(
            with_summary,
            vec!["resolve".to_owned()],
            "UndefinedRef stops at Resolve, and only that stage explains a failure"
        );

        let page = render_html(&data);
        let driver = r#"<script>
        (function () {
          const pane = document.getElementById('stage-resolve');
          const box = pane.querySelector(':scope > details.what-went-wrong');
          const out = {
            present: !!box,
            open: box ? box.open : null,
            heading: box ? box.querySelector('.www-heading').textContent : null,
            message: box ? box.querySelector('.www-message').textContent : null,
            elsewhere: document.querySelectorAll('.what-went-wrong').length,
          };
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let error = crate::error_blocks::error_of(&stages.resolve).expect("Resolve's error");
        assert_eq!(
            out["present"], true,
            "the failed stage's pane shows the summary"
        );
        assert_eq!(out["open"], true, "open, as the window's fold starts");
        assert_eq!(out["heading"], "Resolve error");
        assert_eq!(out["message"], error["message"]);
        assert_eq!(out["elsewhere"], 1, "no other stage shows one");
    }

    /// A value containing `</script>` must not end the data element early, or the
    /// rest of the page would be read as markup and the report would show nothing.
    #[test]
    fn a_value_cannot_close_the_data_element() {
        let stages = StageBundle {
            parse: Stage::ok(serde_json::json!({ "text": "</script><b>x</b>" })),
            ..Default::default()
        };
        let page = render_html(&report_data("M", "M.mo", &stages, &[]));
        let data_start = page.find("id=\"report-data\">").unwrap();
        let data_end = page[data_start..].find("</script>").unwrap() + data_start;
        let embedded = &page[data_start + "id=\"report-data\">".len()..data_end];
        let parsed: serde_json::Value =
            serde_json::from_str(embedded).expect("embedded data parses");
        assert_eq!(parsed["stages"][0]["value"]["text"], "</script><b>x</b>");
    }

    /// End to end on a curated test model: the real compile, every stage present, and
    /// the page written where asked.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn a_test_model_report_holds_the_real_compile() {
        let test_model = PathBuf::from(crate::manifest_path!("test-models", "RcCircuit.mo"));
        let out = std::env::temp_dir().join(format!("hrw-report-{}.html", std::process::id()));
        let written = write_report(&ReportArgs {
            target: Target::File(test_model),
            model: None,
            out: Some(out.clone()),
            walk: None,
            open: false,
        })
        .expect("report written");
        assert_eq!(written, out);
        let page = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(page.contains("<title>Report: RcCircuit</title>"));
        let start = page.find("id=\"report-data\">").unwrap() + "id=\"report-data\">".len();
        let end = page[start..].find("</script>").unwrap() + start;
        let data: serde_json::Value = serde_json::from_str(&page[start..end]).unwrap();
        let stages = data["stages"].as_array().unwrap();
        assert_eq!(stages.len(), StageKind::COMPILATION.len());
        let dae = stages.iter().find(|s| s["key"] == "dae").unwrap();
        assert_eq!(
            dae["provenance"], "compiler",
            "RcCircuit compiles through DAE construction"
        );
        assert!(dae["value"].is_object());
        // **The report simulates what it compiled**, on the compile's thread, to the
        // stop time the model declares (RcCircuit's `experiment(StopTime = 1)`, which the
        // report ignored until 2026-12-23): a real run, with real samples and the settings
        // it used.
        let sim = &data["simulation"];
        assert_eq!(sim["simulated"], true, "{sim}");
        assert!(sim["times"].as_array().is_some_and(|t| t.len() > 2));
        assert!(
            sim["settings"]
                .as_str()
                .is_some_and(|s| s.starts_with("Simulated to t = 1,")),
            "{}",
            sim["settings"]
        );

        // **Every stage opens on its Summary** (Doug, 2026-12-04), in the report as in
        // the window: on a compile that reached every stage, each row starts with Summary, and
        // the Simulation tab carries its run's.
        for &kind in StageKind::COMPILATION {
            assert_eq!(
                data["tabs"][kind.notebook_key()][0]["label"],
                crate::stage_view::SUMMARY_LABEL,
                "{kind:?}: {}",
                data["tabs"][kind.notebook_key()]
            );
        }
        assert!(sim["summary"].as_array().is_some_and(|l| !l.is_empty()));

        // The JSON beside the page is the page's own data, so the hook resolves
        // an item against exactly what Doug was looking at.
        let json = data_path(&out);
        let beside: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&json).expect("JSON written beside the page"),
        )
        .unwrap();
        let _ = std::fs::remove_file(&json);
        // The page names the file and holds no path, so it can be shared (Doug,
        // 2026-12-23); the JSON beside it, which stays on this machine, keeps the path.
        assert_eq!(data["source"], "RcCircuit.mo");
        assert!(
            !page.contains(crate::manifest_path!("test-models")),
            "no path in the page"
        );
        assert!(
            beside["source_path"]
                .as_str()
                .is_some_and(|p| p.ends_with("test-models/RcCircuit.mo")),
            "{}",
            beside["source_path"]
        );
        let mut beside = beside;
        beside.as_object_mut().unwrap().remove("source_path");
        assert_eq!(beside, data, "otherwise the JSON is the embedded data");
        assert!(
            data["report_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("RcCircuit@")),
            "every write carries a report_id: {}",
            data["report_id"]
        );
    }

    /// **An item's path resolves to exactly the node it names, or to nothing.** The
    /// paths are the page's `data-path`s: object keys, and array indices as strings.
    /// A path that misses must give `None`, never a neighbouring node, or the hook
    /// would print a value Doug never pointed at.
    #[test]
    fn an_item_path_names_one_node_or_none() {
        let stages = StageBundle {
            dae: Stage::ok(serde_json::json!({
                "equations": [{ "rhs": "a" }, { "rhs": "b" }],
                "n": 2
            })),
            ..Default::default()
        };
        let data = report_data("M", "M.mo", &stages, &[]);
        let p = |steps: &[&str]| steps.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            value_at(&data, "dae", &p(&[])),
            Some(&stage_in(&data, "dae").unwrap()["value"])
        );
        assert_eq!(
            value_at(&data, "dae", &p(&["equations", "1", "rhs"])),
            Some(&serde_json::json!("b"))
        );
        assert_eq!(
            value_at(&data, "dae", &p(&["n"])),
            Some(&serde_json::json!(2))
        );
        for missing in [
            &["equations", "2"][..],
            &["equations", "x"],
            &["n", "0"],
            &["nope"],
        ] {
            assert_eq!(value_at(&data, "dae", &p(missing)), None, "{missing:?}");
        }
        assert_eq!(value_at(&data, "no-such-stage", &p(&[])), None);
        assert_eq!(
            data_path(Path::new("/r/Rover.html")),
            PathBuf::from("/r/Rover.json")
        );
    }

    /// The installed Chromium, for driving a page headless: `HRW_CHROMIUM`, else the
    /// first of the usual names that answers `--version`.
    pub(crate) fn chromium() -> Option<String> {
        if let Ok(path) = std::env::var("HRW_CHROMIUM") {
            return Some(path);
        }
        ["chromium-browser", "chromium", "google-chrome"]
            .into_iter()
            .find(|name| {
                std::process::Command::new(name)
                    .arg("--version")
                    .output()
                    .is_ok_and(|o| o.status.success())
            })
            .map(str::to_owned)
    }

    /// Load `page` in headless Chromium with `before` inserted ahead of the page's
    /// script and `after` behind it; return the text `after` writes into
    /// `#test-result`. Virtual time lets the page's timers and `toggle` events run.
    pub(crate) fn drive_page(page: &str, before: &str, after: &str) -> String {
        let browser = chromium().expect(
            "headless Chromium is needed to test the report page: install it \
             (Fedora: sudo dnf install chromium) or set HRW_CHROMIUM",
        );
        let script_at = page.rfind("<script>").expect("the page has its script");
        let harness = format!(
            "{}{before}{}<pre id=\"test-result\"></pre>{after}",
            &page[..script_at],
            &page[script_at..]
        );
        let file = std::env::temp_dir().join(format!(
            "hrw-report-page-{}-{}.html",
            std::process::id(),
            harness.len()
        ));
        std::fs::write(&file, harness).unwrap();
        let out = std::process::Command::new(&browser)
            .args([
                "--headless",
                "--no-sandbox",
                "--disable-gpu",
                "--virtual-time-budget=10000",
                "--dump-dom",
            ])
            .arg(format!("file://{}", file.display()))
            .output()
            .expect("Chromium runs");
        let _ = std::fs::remove_file(&file);
        let dom = String::from_utf8_lossy(&out.stdout);
        let start = dom
            .find("<pre id=\"test-result\">")
            .expect("the result element survives")
            + "<pre id=\"test-result\">".len();
        let end = dom[start..].find("</pre>").unwrap() + start;
        dom[start..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    }

    /// **The page gathers items and reports them to the extension.** Driven in real
    /// Chromium with a stand-in for VS Code's `acquireVsCodeApi`. Must-fire: a `+`
    /// that posted nothing would leave Doug's question without its subject while
    /// the tray looked fine, and the result element would stay empty here.
    ///
    /// Also checked: a `+` in a `<summary>` does not open or close the stage; the
    /// extension's replies change the tray's status; after delivery the next `+`
    /// starts a new set; and outside VS Code no `+` is offered at all.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_gathers_items_for_a_question() {
        let stages = StageBundle {
            dae: Stage::ok(serde_json::json!({ "equations": ["x = 1", "y = 2"] })),
            ..Default::default()
        };
        let mut data = report_data("M", "M.mo", &stages, &[]);
        data["report_id"] = serde_json::json!("M@1");
        let page = render_html(&data);

        let stub = r#"<script>
          window.__posted = [];
          function acquireVsCodeApi() {
            return { postMessage: (m) => window.__posted.push(JSON.parse(JSON.stringify(m))) };
          }
        </script>"#;
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const stage = document.getElementById('stage-dae');
          document.querySelector('.stage-tab[data-stage="dae"]').click(); await wait(50);
          stage.querySelector('details[data-path=\'["equations"]\']').open = true; await wait(50);
          const row = stage.querySelector('[data-path=\'["equations","1"]\']');
          row.querySelector('button.add').click();
          // The + on another stage's tab adds that whole stage, and does not switch to it.
          document.querySelector('.stage-tab[data-stage="parse"] button.add').click();
          out.stage_still_shown = !stage.hidden;
          out.first = window.__posted[window.__posted.length - 1];
          window.postMessage({ kind: 'items-saved' }, '*'); await wait(50);
          out.saved_status = document.querySelector('.tray .status').textContent;
          window.postMessage({ kind: 'items-delivered' }, '*'); await wait(50);
          out.delivered_status = document.querySelector('.tray .status').textContent;
          row.querySelector('button.add').click();
          out.after_delivery = window.__posted[window.__posted.length - 1];
          // A stage tab is a focusable tab, not a button around a button: focused, its
          // `+` shows (as on hover), and Enter selects it.
          const parseTab = document.querySelector('.stage-tab[data-stage="parse"]');
          out.tab_role = [parseTab.tagName, parseTab.getAttribute('role')];
          out.nested_buttons = document.querySelectorAll('button button').length;
          parseTab.focus();
          out.focused_add = getComputedStyle(parseTab.querySelector('button.add')).visibility;
          out.unfocused_add = getComputedStyle(
            document.querySelector('.stage-tab[data-stage="flatten"] button.add')).visibility;
          parseTab.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
          await wait(20);
          out.enter_selects = [!document.getElementById('stage-parse').hidden,
                               parseTab.getAttribute('aria-selected')];
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, stub, driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));

        assert_eq!(
            out["stage_still_shown"], true,
            "a + on a stage tab must not switch to that stage"
        );
        let first = &out["first"];
        assert_eq!(first["kind"], "items");
        assert_eq!(first["report_id"], "M@1");
        assert_eq!(first["model"], "M");
        assert_eq!(
            first["items"],
            serde_json::json!([
                { "kind": "node", "stage_key": "dae", "stage_name": "DAE", "path": ["equations", "1"] },
                { "kind": "node", "stage_key": "parse", "stage_name": "Parse", "path": [] },
            ])
        );
        assert!(
            out["saved_status"]
                .as_str()
                .unwrap()
                .contains("Claude chat"),
            "{}",
            out["saved_status"]
        );
        assert!(
            out["delivered_status"]
                .as_str()
                .unwrap()
                .starts_with("Delivered"),
            "{}",
            out["delivered_status"]
        );
        assert_eq!(
            out["after_delivery"]["items"].as_array().map(Vec::len),
            Some(1),
            "after delivery a + starts a new set: {}",
            out["after_delivery"]
        );
        assert_eq!(out["tab_role"], serde_json::json!(["DIV", "tab"]));
        assert_eq!(
            out["nested_buttons"], 0,
            "HTML forbids a button inside a button"
        );
        assert_eq!(out["focused_add"], "visible");
        assert_eq!(out["unfocused_add"], "hidden");
        assert_eq!(out["enter_selects"], serde_json::json!([true, "true"]));

        // Outside VS Code: the report draws, and offers nothing it cannot deliver.
        let plain = drive_page(
            &page,
            "",
            r#"<script>
              document.getElementById('test-result').textContent = JSON.stringify({
                stages: document.querySelectorAll('.stage-tab').length,
                gather: document.body.classList.contains('gather'),
                add_shown: getComputedStyle(document.querySelector('button.add')).display !== 'none',
              });
            </script>"#,
        );
        let plain: serde_json::Value = serde_json::from_str(&plain).unwrap();
        assert_eq!(
            plain["stages"],
            StageKind::COMPILATION.len() + 1,
            "the compilation stages and Simulation"
        );
        assert_eq!(plain["gather"], false);
        assert_eq!(plain["add_shown"], false);
    }

    /// A small bundle for following: `x` named in Flatten as a key and inside an
    /// equation string, `y` only in the equation, and no value at all for DAE.
    fn follow_fixture() -> serde_json::Value {
        let stages = StageBundle {
            flatten: Stage::ok(serde_json::json!({
                "variables": { "x": { "description": "not x, prose" } },
                "equations": [{ "text": "der(x) = -y" }, { "text": "z = 1" }]
            })),
            ..Default::default()
        };
        let names = ["y".to_owned(), "x".to_owned(), "z".to_owned()];
        let mut data = report_data("M", "M.mo", &stages, &names);
        data["report_id"] = serde_json::json!("M@1");
        data
    }

    /// **A model walk reads parameters from the compile, with no run** (2026-12-23):
    /// `param(NAME)` is the literal Flatten recorded, following a binding that names
    /// another variable; an expression is refused, not evaluated; a plot stop still needs a
    /// run.
    #[test]
    fn a_model_walk_reads_parameters_from_the_compile() {
        let lit = |v: f64| serde_json::json!({ "Literal": { "value": { "Real": v } } });
        let stages = StageBundle {
            flatten: Stage::ok(serde_json::json!({
                "variables": {
                    "core.beta": { "binding": lit(0.0048) },
                    "core.kin.beta": { "binding": { "VarRef": { "name": { "name": "core.beta" } } } },
                    "core.two_beta": { "binding": { "Binary": { "op": "Mul" } } },
                },
                "equations": []
            })),
            ..Default::default()
        };
        let data = report_data("M", "M.mo", &stages, &[]);
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["variables", "core.kin.beta"],
              "text": "beta is {{param(core.kin.beta):.4}}, read through core.beta." },
        ]));
        let stops = check_walk(&data, &serde_json::Value::Null, &walk, ProseForm::Markdown)
            .expect("a parameter needs no run");
        assert_eq!(stops[0].prose, "beta is 0.0048, read through core.beta.");
        let bad = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["variables", "core.beta"],
              "text": "{{param(core.two_beta)}} {{param(core.gone)}} {{max(x)}}" },
            { "stage": "simulation", "plot": { "show": ["x"] }, "text": "a" },
        ]));
        let error =
            check_walk(&data, &serde_json::Value::Null, &bad, ProseForm::Markdown).unwrap_err();
        for says in [
            "is an expression, not a number",
            "no variable `core.gone` in Flatten",
            "the report has no successful run",
            "stop 2: the report has no successful run to plot",
        ] {
            assert!(error.contains(says), "{says}\nin:\n{error}");
        }
    }

    /// **Following data says where each variable is named, stage by stage, and
    /// tells "no IR" from "not mentioned".** The paths are spelled as the page's
    /// `data-path`s, so the page can match rows without computing anything.
    #[test]
    fn follow_data_locates_each_name_and_keeps_absence() {
        let data = follow_fixture();
        let follow = &data["follow"];
        assert_eq!(
            follow["names"],
            serde_json::json!(["x", "y", "z"]),
            "sorted"
        );
        let flatten = &follow["mentions"]["flatten"];
        assert_eq!(
            flatten["x"],
            serde_json::json!([["variables", "x"], ["equations", "0", "text"]]),
            "a key that is the name, and a lexed reference; the prose under the key is not searched"
        );
        assert_eq!(
            flatten["y"],
            serde_json::json!([["equations", "0", "text"]])
        );
        assert_eq!(
            flatten["z"],
            serde_json::json!([["equations", "1", "text"]])
        );
        assert!(
            follow["mentions"].get("dae").is_none(),
            "a stage with no value has no entry, which the page shows as \"no IR\""
        );
        assert!(
            follow["mentions"]["parse"].is_null(),
            "the default bundle's Parse has no value either"
        );
    }

    /// **A film plays on the page**, in real Chromium, from a real run: it stands on its last
    /// frame with every layer uncovered, starts again from the first when played, moves on by
    /// itself, and stops when paused. Must-fire: a page that drew no figure has none of these
    /// parts, and one that did not play stays at frame 0.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn a_walks_film_plays_on_the_page() {
        let mut data = crate::figure::tests::pair_page("page");
        let walk: Walk = serde_json::from_value(serde_json::json!({
            "title": "t",
            "stops": [{ "stage": "simulation", "plot": { "show": ["slow.x"] }, "text": "x",
                        "figure": { "kind": "solver", "show": ["slow.x"] } }],
        }))
        .unwrap();
        attach_walk(&mut data, &walk).unwrap();
        let frames = data["walk"]["stops"][0]["figure"]["frames"]
            .as_array()
            .map_or(0, Vec::len);
        assert!(frames > 10, "{frames}");
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          document.querySelector('.walk-head button[title="Next stop"]').click(); await wait(20);
          const fig = document.querySelector('.walk-figure');
          const range = fig.querySelector('input'), play = fig.querySelector('button');
          const width = () => fig.querySelector('.film-layer').getAttribute('width');
          const out = { last: +range.value, open: width() };
          play.click();
          out.first = +range.value; out.shut = width();
          await wait(400);
          out.later = +range.value;
          play.click();
          const paused = +range.value;
          await wait(200);
          out.held = +range.value === paused;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["last"], frames - 1);
        assert_eq!(out["open"], "548");
        assert_eq!(out["first"], 0);
        assert_ne!(
            out["shut"], out["open"],
            "the first frame covers the curves"
        );
        assert!(out["later"].as_u64().unwrap() > 0, "it did not play: {out}");
        assert_eq!(out["held"], true, "{out}");
    }

    /// **A Modelica name that is also a JavaScript built-in finds only its own entries.**
    /// `constructor` is a legal variable name, and `mentions[stage]["constructor"]` on a
    /// plain object finds `Object`, whose `length` is 1: before the page's `own()` lookup,
    /// following such a variable counted a phantom match in every stage.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn following_a_name_shaped_like_a_builtin_counts_only_real_matches() {
        let mut data = follow_fixture();
        data["follow"]["names"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("constructor"));
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const input = document.querySelector('.follow input');
          input.value = 'constructor'; input.dispatchEvent(new Event('change')); await wait(20);
          const chips = {};
          for (const t of document.querySelectorAll('.stage-tab')) {
            chips[t.dataset.stage] = t.querySelector('.follow-count').textContent;
          }
          document.getElementById('test-result').textContent = JSON.stringify({
            status: document.querySelector('.follow-status').textContent, chips,
          });
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert!(
            out["status"].as_str().unwrap().starts_with("0 found"),
            "{}",
            out["status"]
        );
        for (stage, chip) in out["chips"].as_object().unwrap() {
            assert!(
                !chip.as_str().unwrap().starts_with('1'),
                "{stage} counted a phantom match: {chip}"
            );
        }
    }

    /// **Following on the page**, in real Chromium: choosing a name labels every
    /// stage, marks a collapsed node that holds a match, and the arrow opens the
    /// tree to the first match and outlines it. An unknown name is said to be one.
    /// Must-fire: a page that drew no counts or opened nothing would leave these
    /// fields empty.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_follows_a_variable() {
        let page = render_html(&follow_fixture());
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          // Open Flatten first: rows already on screen must be marked when a
          // name is chosen, not only rows built afterwards.
          const flatten = document.getElementById('stage-flatten');
          document.querySelector('.stage-tab[data-stage="flatten"]').click(); await wait(20);
          const input = document.querySelector('.follow input');
          input.value = 'nope'; input.dispatchEvent(new Event('change')); await wait(20);
          out.unknown = document.querySelector('.follow-status').textContent;
          input.value = 'x'; input.dispatchEvent(new Event('change')); await wait(20);
          out.status = document.querySelector('.follow-status').textContent;
          out.chips = {};
          for (const t of document.querySelectorAll('.stage-tab')) {
            out.chips[t.dataset.stage] = t.querySelector('.follow-count').textContent;
          }
          const vars = flatten.querySelector('details[data-path=\'["variables"]\']');
          out.collapsed_marked = vars.classList.contains('holds-hit') && !vars.open;
          // A tall gap under the sticky header, so reaching the match scrolls the
          // page; the find bar, inside the header, must still be on screen after.
          const bar = document.querySelector('.follow');
          const gap = document.createElement('div');
          gap.style.height = '4000px';
          document.querySelector('.bars').after(gap);
          document.querySelector('.follow button[title="Next match"]').click(); await wait(20);
          const r = bar.getBoundingClientRect();
          out.scrolled = window.scrollY > 1000;
          out.bar_on_screen = r.top >= 0 && r.bottom <= window.innerHeight;
          out.label = bar.querySelector('.label').textContent;
          const current = document.querySelector('.current');
          out.current_path = current ? current.dataset.path : null;
          out.current_is_hit = !!current && current.classList.contains('hit');
          out.after_jump = document.querySelector('.follow-status').textContent;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["unknown"], "\"nope\" is not a variable of this model");
        assert_eq!(out["status"], "2 found in 1 stage(s)");
        assert_eq!(out["chips"]["flatten"], "2 found");
        assert_eq!(
            out["chips"]["dae"], "no IR",
            "a stage with no value is not 'none'"
        );
        assert_eq!(
            out["collapsed_marked"], true,
            "a closed node holding a match is marked"
        );
        assert_eq!(
            out["current_path"], r#"["variables","x"]"#,
            "the first match, opened to"
        );
        assert_eq!(out["current_is_hit"], true);
        assert_eq!(out["after_jump"], "match 1 of 2");
        assert_eq!(
            out["scrolled"], true,
            "the jump scrolled the page, or the next check proves nothing"
        );
        assert_eq!(
            out["bar_on_screen"], true,
            "the find bar stays on screen while jumping"
        );
        assert_eq!(out["label"], "Find variable");
    }

    /// **The source is Find variable's first stop on the page**: its matches are
    /// marked in the source panel (a component's lighter, with a "via component"
    /// hover), counted apart from the stages', and visited first — including a match on
    /// a connect line whose number links into Flatten. A name the panel marks is also a
    /// link that finds it, as a click on a name follows it in live HRW.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_finds_a_variable_in_the_source_first() {
        let mut data = follow_fixture();
        // From the Rust type, so the fixture carries every field `to_json` writes.
        data["flatten_view"] = crate::flatten_view::FlattenView::default().to_json();
        data["flatten_view"]["sets"] =
            serde_json::json!([{ "kind": "potential", "scope": "", "variables": [] }]);
        data["flatten_view"]["connects"] = serde_json::json!([{ "line": 2, "sets": [0] }]);
        data["source_panel"] =
            source_panel_json("M.mo", "Real x;\n  connect(a.p, R.p);\nend M;", None);
        data["follow"]["source"] = serde_json::json!({ "x": [[1, 5, 6, null], [2, 15, 16, "R"]] });
        data["follow"]["source_note"] =
            serde_json::json!(crate::source_mentions::SOURCE_COUNT_HOVER);
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          out.title = document.querySelector('.source-panel .sp-title').textContent;
          // Hidden, so the first stop must bring the panel back.
          document.querySelector('.side-toggle').click(); await wait(20);
          const input = document.querySelector('.follow input');
          input.value = 'x'; input.dispatchEvent(new Event('change')); await wait(20);
          out.status = document.querySelector('.follow-status').textContent;
          out.status_title = document.querySelector('.follow-status').title;
          const next = document.querySelector('.follow button[title="Next match"]');
          next.click(); await wait(20);
          out.panel_shown = !document.querySelector('.frame').classList.contains('no-side');
          const cur = () => document.querySelector('.source-panel mark.fv-found.current');
          out.first = cur() ? cur().textContent : null;
          out.marks = Array.from(document.querySelectorAll('.source-panel mark.fv-found'))
            .map((m) => [m.textContent, m.classList.contains('via')]);
          // Flatten's flat equations on screen: line 2's number links into them.
          document.querySelector('.stage-tab[data-stage="flatten"]').click(); await wait(20);
          out.linked = Array.from(document.querySelectorAll('.source-panel a.no')).map((a) => a.textContent);
          next.click(); await wait(20);
          out.second = cur() ? cur().textContent : null;
          out.second_line = cur() ? cur().closest('.sp-line').dataset.line : null;
          out.second_title = cur() ? cur().title : null;
          next.click(); await wait(20);
          out.third_in_source = !!cur();
          out.third = document.querySelector('.follow-status').textContent;
          // Clearing, then clicking the name in the source, finds it again.
          document.querySelector('.follow button[title="Clear"]').click(); await wait(20);
          const name = document.querySelector('.source-panel a.sp-name');
          out.name_link = name ? name.textContent : null;
          if (name) name.click();
          await wait(20);
          out.after_name = document.querySelector('.follow-status').textContent;
          out.input = input.value;
          // Leaving Flatten takes its links away.
          document.querySelector('.stage-tab[data-stage="parse"]').click(); await wait(20);
          out.linked_after = document.querySelectorAll('.source-panel a.no').length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["title"], "M.mo");
        assert_eq!(out["status"], "2 in the source, 2 in 1 stage(s)");
        assert_eq!(
            out["status_title"],
            crate::source_mentions::SOURCE_COUNT_HOVER,
            "the source count says what it leaves out"
        );
        assert_eq!(out["panel_shown"], true, "a source stop shows the panel");
        assert_eq!(
            out["first"], "x",
            "the first stop is the source's first match"
        );
        assert_eq!(out["marks"], serde_json::json!([["x", false], ["R", true]]));
        assert_eq!(
            out["linked"],
            serde_json::json!(["2"]),
            "the connect line's number links"
        );
        assert_eq!(out["second"], "R");
        assert_eq!(out["second_line"], "2", "marked on the linked connect line");
        assert_eq!(
            out["second_title"],
            "via component R: Rumoca resolved this name to R, and x belongs to it"
        );
        assert_eq!(out["third_in_source"], false, "then on to the stages");
        assert_eq!(out["third"], "match 3 of 4");
        assert_eq!(
            out["name_link"], "x",
            "only the variable itself is a link, not R"
        );
        assert_eq!(out["input"], "x");
        assert_eq!(out["after_name"], "2 in the source, 2 in 1 stage(s)");
        assert_eq!(
            out["linked_after"], 0,
            "the links belong to the view on screen"
        );
    }

    /// **The page takes the window's layout** (Doug, 2026-12-04, egui's then): one stage
    /// at a time under stage tabs, the first failed stage shown first; a sub-view row
    /// only where a stage has two or more tabs, with the labels and order of
    /// [`sub_view_tabs`] (`stage_view::*_view_label`; the GPUI window reads the same
    /// list); each sub-view drawn when first chosen; and the source panel hidden and
    /// shown by its toggle. Must-fire: a page still stacking its stages would show more
    /// than one, and one without rows would find no sub-tabs.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_shows_one_stage_under_stage_tabs() {
        let mut data = follow_fixture();
        data["flatten_view"] = crate::flatten_view::FlattenView::default().to_json();
        data["stages"][7]["outcome"] = serde_json::json!("failed");
        let roster = sub_view_tabs(&data);
        assert_eq!(
            roster["flatten"],
            serde_json::json!([
                { "view": "FlatEquations", "label": crate::stage_view::flatten_view_label(crate::stage_view::FlattenView::FlatEquations),
                  "hover": crate::stage_view::FLAT_EQUATIONS_HOVER },
                { "view": "Tree", "label": "Tree", "hover": null },
            ])
        );
        assert!(
            roster.get("parse").is_none(),
            "no row for a lone Tree tab, which offers no choice"
        );
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const shown = () => Array.from(document.querySelectorAll('.stage')).filter((d) => !d.hidden)
            .map((d) => d.dataset.stage);
          out.first = shown();
          out.on_tab = Array.from(document.querySelectorAll('.stage-tab.on')).map((t) => t.dataset.stage);
          document.querySelector('.stage-tab[data-stage="parse"]').click(); await wait(20);
          out.parse = shown();
          out.parse_sub_tabs = document.querySelectorAll('#stage-parse .sub-tabs button').length;
          const parseBody = document.querySelector('#stage-parse .sub[data-view="Tree"]');
          out.parse_pane = !parseBody.hidden ? parseBody.textContent : null;
          document.querySelector('.stage-tab[data-stage="flatten"]').click(); await wait(20);
          const sub = Array.from(document.querySelectorAll('#stage-flatten .sub-tabs button'));
          out.flatten_tabs = sub.map((b) => b.textContent);
          out.flatten_on = sub.filter((b) => b.classList.contains('on')).map((b) => b.textContent);
          out.view_drawn = !!document.querySelector('#stage-flatten .flatten-view');
          out.tree_drawn_early = !!document.querySelector('#stage-flatten .tree');
          sub[1].click(); await wait(20);
          const body = (v) => document.querySelector(`#stage-flatten .sub[data-view="${v}"]`);
          out.after_tree = { flat: body('FlatEquations').hidden, tree: body('Tree').hidden };
          // Leaving and coming back finds the same sub-view, as the window keeps it.
          document.querySelector('.stage-tab[data-stage="parse"]').click(); await wait(20);
          document.querySelector('.stage-tab[data-stage="flatten"]').click(); await wait(20);
          out.kept = document.querySelector('#stage-flatten .sub-tabs button.on').textContent;
          const toggle = document.querySelector('.side-toggle');
          toggle.click(); await wait(20);
          out.side_hidden = getComputedStyle(document.querySelector('.source-panel')).display === 'none';
          toggle.click(); await wait(20);
          out.side_back = getComputedStyle(document.querySelector('.source-panel')).display !== 'none';
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let failed = data["stages"][7]["key"].clone();
        assert_eq!(
            out["first"],
            serde_json::json!([failed]),
            "the failed stage first"
        );
        assert_eq!(out["on_tab"], serde_json::json!([failed]));
        assert_eq!(
            out["parse"],
            serde_json::json!(["parse"]),
            "one stage at a time"
        );
        assert_eq!(out["parse_sub_tabs"], 0);
        assert_eq!(
            out["parse_pane"], "no value",
            "a stage without a row shows its pane (here, that it has no value)"
        );
        assert_eq!(
            out["flatten_tabs"],
            serde_json::json!(["Flat equations", "Tree"])
        );
        assert_eq!(
            out["flatten_on"],
            serde_json::json!(["Flat equations"]),
            "the first tab, as in the window"
        );
        assert_eq!(out["view_drawn"], true);
        assert_eq!(
            out["tree_drawn_early"], false,
            "a sub-view is drawn when chosen"
        );
        assert_eq!(
            out["after_tree"],
            serde_json::json!({ "flat": true, "tree": false })
        );
        assert_eq!(out["kept"], "Tree");
        assert_eq!(out["side_hidden"], true);
        assert_eq!(out["side_back"], true);
    }

    /// **Index reduction's Summary carries the reducer's search**: on Drivetrain's real
    /// record (the notebook trace), the page draws one section per round with the
    /// headers `reduction_view::to_json` composes (the data the window's search view
    /// reads too), opens the first and the last, and marks the followed name in the
    /// unmatched lists by the window's rule (the name or its leading token).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_index_reduction_summary_draws_the_search() {
        let record: serde_json::Value = serde_json::from_str(include_str!(
            "../docs/test-model-notebook/Drivetrain/trace/index_reduction.json"
        ))
        .unwrap();
        let view = crate::reduction_view::ReductionView::from_report(&record).unwrap();
        let mut data = follow_fixture();
        data["index_reduction_view"] =
            crate::index_reduction_view::IndexReductionView::build(&record)
                .unwrap()
                .to_json();
        data["reduction_view"] = view.to_json();
        data["follow"]["names"] = serde_json::json!(["load.a"]);
        let headers: Vec<serde_json::Value> = data["reduction_view"]["rounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["header"].clone())
            .collect();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          document.querySelector('.stage-tab[data-stage="index_reduction"]').click(); await wait(20);
          const rounds = Array.from(document.querySelectorAll('#stage-index_reduction details.rv-round'));
          out.headers = rounds.map((d) => d.querySelector('summary').textContent);
          out.open = rounds.map((d) => d.open);
          out.verdict = document.querySelector('.rv-verdict').textContent;
          const input = document.querySelector('.follow input');
          input.value = 'load.a'; input.dispatchEvent(new Event('change')); await wait(20);
          out.followed = Array.from(document.querySelectorAll('.rv-name.rv-followed')).map((n) => n.textContent);
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["headers"], serde_json::Value::Array(headers.clone()));
        assert_eq!(headers.len(), 6, "Drivetrain's six rounds");
        assert_eq!(
            out["open"],
            serde_json::json!([true, false, false, false, false, true]),
            "the first and the last open, as the data says"
        );
        assert_eq!(out["verdict"], "Admitted \u{2014} sorted");
        assert!(
            out["followed"]
                .as_array()
                .is_some_and(|f| !f.is_empty()
                    && f.iter().all(|n| n.as_str().unwrap().starts_with("load.a "))),
            "the followed name, by its leading token: {}",
            out["followed"]
        );
    }

    /// **Spy-plot and Incidence draw on the page**, on Drivetrain's real Index
    /// Reduction record: the tabs `stage_view::structural_view_offered_by_record` offers,
    /// in the row's order; Incidence split into the raw and reduced systems; hovering a
    /// block shows the Rust-composed tooltip; labels appear only once zoomed past the
    /// label threshold; a click adds the block's node to the question in VS Code; and
    /// *Find variable* outlines the blocks the data names for the followed name.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_matrices_draw_on_the_page() {
        let record: serde_json::Value = serde_json::from_str(include_str!(
            "../docs/test-model-notebook/Drivetrain/trace/index_reduction.json"
        ))
        .unwrap();
        let stages = StageBundle {
            index_reduction: Stage::ok(record),
            ..Default::default()
        };
        let names = ["load.a".to_owned()];
        let mut data = report_data("M", "M.mo", &stages, &names);
        data["matrices"] = matrices_json(&stages, &names);
        let m = &data["matrices"]["index_reduction"];
        assert!(
            m["split"].is_object(),
            "both systems published, so the view splits"
        );
        let followed_blocks = m["spy"]["follow"]["load.a"].clone();
        assert!(followed_blocks.as_array().is_some_and(|b| !b.is_empty()));
        // The block under the test's pointer: the first coupled one.
        let coupled = m["spy"]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["coupled"] == true)
            .unwrap()
            .clone();
        let page = render_html(&data);
        let stub = r#"<script>
          window.__posted = [];
          function acquireVsCodeApi() { return { postMessage: (m) => window.__posted.push(JSON.parse(JSON.stringify(m))), setState() {} }; }
        </script>"#;
        let driver = format!(
            r#"<script>
        (async function () {{
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {{}};
          const block = {block};
          document.querySelector('.stage-tab[data-stage="index_reduction"]').click(); await wait(20);
          out.tabs = Array.from(document.querySelectorAll('#stage-index_reduction .sub-tab')).map((b) => b.textContent);
          document.querySelector('#stage-index_reduction .sub-tab[data-view="Incidence"]').click(); await wait(50);
          out.incidence_headings = Array.from(document.querySelectorAll('#stage-index_reduction .sub[data-view="Incidence"] .mx-heading')).map((h) => h.textContent);
          out.incidence_frames = document.querySelectorAll('#stage-index_reduction .sub[data-view="Incidence"] .mx-frame').length;
          document.querySelector('#stage-index_reduction .sub-tab[data-view="SpyPlot"]').click(); await wait(50);
          const box = document.querySelector('#stage-index_reduction .sub[data-view="SpyPlot"] .mx');
          const frame = box.querySelector('.mx-frame');
          const labelsShown = () => box.querySelector('.mx-labels').style.display !== 'none';
          out.labels_at_fit = labelsShown();
          // Point at the coupled block's first diagonal cell, from the drawn transform.
          const t = box.querySelector('svg > g').getAttribute('transform');
          const [, tx, ty, s] = t.match(/translate\(([-\d.e]+),([-\d.e]+)\) scale\(([-\d.e]+)\)/).map(Number);
          const r = frame.getBoundingClientRect();
          const at = {{ clientX: r.left + tx + (block.start + 0.5) * s, clientY: r.top + ty + (block.start + 0.5) * s, bubbles: true }};
          frame.dispatchEvent(new MouseEvent('mousemove', at)); await wait(20);
          const tip = box.querySelector('.mx-tip');
          out.tip_hidden = tip.hidden;
          out.tip_first = tip.firstChild ? tip.firstChild.textContent : null;
          out.tip_last = tip.lastChild ? tip.lastChild.textContent : null;
          frame.dispatchEvent(new MouseEvent('click', at)); await wait(20);
          out.posted = window.__posted.length ? window.__posted[window.__posted.length - 1].items : null;
          for (let i = 0; i < 12; i++) frame.dispatchEvent(new WheelEvent('wheel', {{ deltaY: -120, clientX: r.left + 10, clientY: r.top + 10, bubbles: true, cancelable: true }}));
          await wait(20);
          out.labels_zoomed = labelsShown();
          const input = document.querySelector('.follow input');
          input.value = 'load.a'; input.dispatchEvent(new Event('change')); await wait(20);
          out.tracked = box.querySelectorAll('rect.tracked').length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        }})();
        </script>"#,
            block = coupled
        );
        let result = drive_page(&page, stub, &driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["tabs"],
            serde_json::json!(["Spy-plot", "Incidence", "Tree"]),
            "the row's order, without Summary here (no index_reduction_view in this data)"
        );
        assert_eq!(
            out["incidence_headings"],
            serde_json::json!([BEFORE_HEADING, AFTER_HEADING])
        );
        assert_eq!(out["incidence_frames"], 2);
        assert_eq!(
            out["labels_at_fit"], false,
            "122 rows fit below the label threshold"
        );
        assert_eq!(out["tip_hidden"], false);
        assert_eq!(
            out["tip_first"], coupled["tooltip"][0]["text"],
            "the Rust-composed tooltip"
        );
        assert_eq!(out["tip_last"], "click to add this block to the question");
        assert_eq!(
            out["posted"],
            serde_json::json!([{ "kind": "node", "stage_key": "index_reduction", "stage_name": "Index reduction",
                "path": ["after", "blocks", coupled["report_index"].to_string()] }])
        );
        assert_eq!(out["labels_zoomed"], true);
        assert_eq!(
            out["tracked"],
            followed_blocks.as_array().unwrap().len(),
            "the blocks the data names for the followed name"
        );
    }

    /// **The DAE's equation sheet behaves on the page** (`equation_sheet_view`): the
    /// Equations tab where the sheet exists; a click selects an equation in place, shows
    /// what it was made from and lights its source line; the flat equation's link goes
    /// back to Flatten and lights that equation there; a source line's linked number
    /// lights the equations written on it; *Find variable* marks the followed name's
    /// tokens (not the same letter inside other names); and a variable's name finds it.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_equation_sheet_behaves_on_the_page() {
        use crate::equation_sheet::{
            ClassifiedVariable, EquationCategory, EquationSheet, FormattedEquation, SourceLine,
        };
        let eq = |index: usize, text: &str, line: u32| FormattedEquation {
            index,
            row: index,
            rows: 1,
            structured: false,
            text: text.to_owned(),
            origin: "equation from M".to_owned(),
            category: EquationCategory::Component,
            source_lines: vec![line],
        };
        let sheet = EquationSheet {
            groups: vec![(
                EquationCategory::Component,
                vec![eq(0, "der(h) = v", 3), eq(1, "der(v) = -g", 4)],
            )],
            n_equations: 2,
            n_states: 2,
            variables: vec![ClassifiedVariable {
                name: "h".to_owned(),
                kind: "state",
                unit: Some("m".to_owned()),
                description: None,
                start: Some("1".to_owned()),
                derivative_evidence: None,
            }],
            source_lines: vec![SourceLine {
                line_number: 3,
                text: "  der(h) = v;".to_owned(),
                equation_indices: vec![0],
                category: Some(EquationCategory::Component),
            }],
            ..Default::default()
        };
        let origins = crate::equation_sheet_view::SheetOrigins {
            summary: vec!["Flatten gave DAE construction 2 equations.".to_owned()],
            per_equation: vec![
                (
                    "Made from flat equation 1:".to_owned(),
                    Some((1, "der(h) = v".to_owned())),
                ),
                (
                    "Made from flat equation 0:".to_owned(),
                    Some((0, "der(v) = -g".to_owned())),
                ),
            ],
        };
        let names = ["h".to_owned()];
        let mut data = follow_fixture();
        data["follow"]["names"] = serde_json::json!(names);
        data["sheet"] = crate::equation_sheet_view::sheet_json(&sheet, Some(&origins), &names);
        let mut flatten = crate::flatten_view::FlattenView::default().to_json();
        flatten["equations"] = serde_json::json!([
            { "index": 0, "text": "der(v) = -g", "origin": "component", "colours": [], "note": null, "set": null },
            { "index": 1, "text": "der(h) = v", "origin": "component", "colours": [], "note": null, "set": null },
        ]);
        flatten["groups"] = serde_json::json!([["component", "Component equations"]]);
        data["flatten_view"] = flatten;
        data["source_panel"] = source_panel_json(
            "M.mo",
            "model M\n  Real h, v;\n  der(h) = v;\n  der(v) = -g;\nend M;",
            None,
        );
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const lit = () => Array.from(document.querySelectorAll('.source-panel .sp-line.lit')).map((l) => l.dataset.line);
          document.querySelector('.stage-tab[data-stage="dae"]').click(); await wait(20);
          out.tabs = Array.from(document.querySelectorAll('#stage-dae .sub-tab')).map((b) => b.textContent);
          out.header = document.querySelector('#stage-dae .sh-header').textContent;
          out.links = Array.from(document.querySelectorAll('.source-panel a.no')).map((a) => a.textContent);
          const rows = document.querySelectorAll('#stage-dae .sh-eq');
          rows[0].click(); await wait(20);
          out.selected = Array.from(document.querySelectorAll('#stage-dae .sh-eq.on')).map((r) => r.dataset.index);
          out.origin_shown = !rows[0].nextElementSibling.hidden;
          out.lit_after_eq = lit();
          rows[0].click(); await wait(20);
          out.deselected = document.querySelectorAll('#stage-dae .sh-eq.on').length;
          document.querySelector('.source-panel a.no').click(); await wait(20);
          out.lit_eqs = Array.from(document.querySelectorAll('#stage-dae .sh-eq.lit')).map((r) => r.dataset.index);
          const input = document.querySelector('.follow input');
          input.value = 'h'; input.dispatchEvent(new Event('change')); await wait(20);
          out.marked = Array.from(document.querySelectorAll('#stage-dae mark.sh-followed')).map((m) => m.textContent);
          out.var_marked = document.querySelector('#stage-dae a.sh-var').classList.contains('sh-followed');
          document.querySelector('.follow button[title="Clear"]').click(); await wait(20);
          document.querySelector('#stage-dae a.sh-var').click(); await wait(20);
          out.found = input.value;
          rows[0].click(); await wait(20);
          rows[0].nextElementSibling.querySelector('a').click(); await wait(20);
          out.after_link = Array.from(document.querySelectorAll('.stage')).filter((d) => !d.hidden).map((d) => d.dataset.stage);
          out.flat_lit = Array.from(document.querySelectorAll('#stage-flatten .fv-eq.lit')).map((r) => r.dataset.index);
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["tabs"], serde_json::json!(["Equations", "Tree"]));
        assert_eq!(
            out["header"],
            crate::equation_sheet_view::header_line(&sheet)
        );
        assert_eq!(out["links"], serde_json::json!(["3"]), "the sheet's link");
        assert_eq!(out["selected"], serde_json::json!(["0"]));
        assert_eq!(out["origin_shown"], true);
        assert_eq!(out["lit_after_eq"], serde_json::json!(["3"]));
        assert_eq!(out["deselected"], 0, "a second click deselects");
        assert_eq!(out["lit_eqs"], serde_json::json!(["0"]));
        assert_eq!(
            out["marked"],
            serde_json::json!(["h"]),
            "the name's own token, not the h in other names"
        );
        assert_eq!(out["var_marked"], true);
        assert_eq!(out["found"], "h");
        assert_eq!(
            out["after_link"],
            serde_json::json!(["flatten"]),
            "the link goes back"
        );
        assert_eq!(out["flat_lit"], serde_json::json!(["1"]));
    }

    /// **The Simulation tab draws on the page**: the tab after the compilation
    /// stages; the settings the run used; the trajectory plot and, below *Solver
    /// diagnostics*, the step-size and order plots; a step's hover is its Rust label; the
    /// legend hides a curve; *Find variable* draws the followed series gold and three wide;
    /// and the three x axes move together. A report with no run says why.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_simulation_tab_draws_on_the_page() {
        use crate::plot_labels::StepRow;
        let steps = vec![
            StepRow {
                start: 0.0,
                t: 0.4,
                h: 0.4,
                order: 1,
            },
            StepRow {
                start: 0.4,
                t: 1.0,
                h: 0.6,
                order: 2,
            },
        ];
        let sim = crate::simulation_view::ReportSimulation {
            result: Ok(crate::worker::SimData {
                times: vec![0.0, 0.5, 1.0],
                names: vec!["x".to_owned(), "y".to_owned()],
                data: vec![vec![0.0, 1.0, 2.0], vec![2.0, 1.0, 0.0]],
                n_states: 1,
                is_state: vec![true, false],
                state_coordinate: vec![None, None],
                has_discontinuities: false,
                solver_steps: steps.clone(),
                t_end: 1.0,
                tolerance: None,
                termination: None,
                end: crate::worker::RunEnd::Whole,
                trace_roles: None,
                unit_sources: Vec::new(),
                events: None,
            }),
            settings: None,
        };
        let mut data = follow_fixture();
        data["simulation"] = crate::simulation_view::to_json(Some(&sim), None);
        let label = crate::plot_labels::solver_step_label(&steps, Some(1), (1.0, 0.6));
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const tabs = Array.from(document.querySelectorAll('.stage-tab'));
          out.last_tab = tabs[tabs.length - 1].textContent;
          tabs[tabs.length - 1].click(); await wait(50);
          // The tab opens on its Summary (Doug, 2026-12-04); the plots are the next tab.
          out.summary_first = document.querySelector('#stage-simulation .sub-tab.on').textContent;
          out.summary = document.querySelector('#stage-simulation .sub[data-view="Summary"]').textContent;
          document.querySelector('#stage-simulation .sub-tab[data-view="Plots"]').click(); await wait(50);
          const box = document.querySelector('#stage-simulation .sim');
          out.settings = box.querySelector('p').textContent;
          out.plots = box.querySelectorAll('.sim-plot').length;
          out.heading = box.querySelector('.sim-heading').textContent;
          const curves = () => box.querySelectorAll('.sim-plot')[0].querySelectorAll('path.curve').length;
          out.curves = curves();
          // The legend takes a curve off; the browser beneath the plot puts it back.
          const first = box.querySelector('.sim-legend-items span');
          const name = first.dataset.name;
          first.click(); await wait(20);
          out.curves_hidden = curves();
          out.legend_after = box.querySelectorAll('.sim-legend-items span').length;
          box.querySelector(`.sim-browse-var[data-name="${name}"]`).click(); await wait(20);
          out.curves_back = curves();
          const input = document.querySelector('.follow input');
          input.value = 'x'; input.dispatchEvent(new Event('change')); await wait(20);
          out.gold = Array.from(box.querySelectorAll('.sim-plot')[0].querySelectorAll('path.curve'))
            .filter((p) => p.getAttribute('stroke-width') === '3').length;
          // Hover the step-size plot at t = 0.7, inside step 1.
          const h = box.querySelectorAll('.sim-plot')[1];
          const r = h.getBoundingClientRect();
          const px = 64 + 0.7 * (r.width - 64 - 12);
          h.dispatchEvent(new MouseEvent('mousemove', { clientX: r.left + px, clientY: r.top + 40, bubbles: true }));
          await wait(20);
          out.tip = h.querySelector('.sim-tip').textContent;
          // Zoom one plot; all three x axes follow.
          const firstTick = (i) => box.querySelectorAll('.sim-plot')[i].querySelector('.axis text').textContent;
          h.dispatchEvent(new WheelEvent('wheel', { deltaY: -600, clientX: r.left + px, clientY: r.top + 40, bubbles: true, cancelable: true }));
          await wait(20);
          out.ticks = [0, 1, 2].map(firstTick);
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["last_tab"], "Simulation");
        assert_eq!(out["summary_first"], "Summary");
        let summary = crate::simulation_view::summary_lines(match &sim.result {
            Ok(d) => d,
            Err(_) => unreachable!(),
        });
        assert!(
            out["summary"].as_str().unwrap().starts_with(&summary[0]),
            "{}",
            out["summary"]
        );
        assert_eq!(
            out["settings"],
            crate::simulation_view::settings_sentence(1.0, None)
        );
        assert_eq!(out["plots"], 3);
        assert_eq!(out["heading"], crate::simulation_view::DIAGNOSTICS_HEADING);
        assert_eq!(out["curves"], 2);
        assert_eq!(
            out["curves_hidden"], 1,
            "the legend takes a curve off, as the window's does"
        );
        assert_eq!(out["legend_after"], 1, "and lists only what is plotted");
        assert_eq!(out["curves_back"], 2, "the browser puts it back");
        assert_eq!(out["gold"], 1, "the followed series, three wide");
        assert_eq!(out["tip"], label, "the step's Rust label");
        assert!(
            out["ticks"][0] == out["ticks"][1] && out["ticks"][1] == out["ticks"][2],
            "linked x axes: {}",
            out["ticks"]
        );
        assert_ne!(out["ticks"][0], "0", "the zoom moved them");

        // No run: the tab says why.
        let mut data = follow_fixture();
        data["simulation"] = crate::simulation_view::to_json(None, Some(NOT_SIMULATED_NO_LOWERING));
        let page = render_html(&data);
        let result = drive_page(
            &page,
            "",
            r#"<script>
              (async function () {
                document.querySelector('.stage-tab[data-stage="simulation"]').click();
                await new Promise((r) => setTimeout(r, 30));
                document.getElementById('test-result').textContent = JSON.stringify({
                  text: document.querySelector('#stage-simulation .sim').textContent,
                  dot: document.querySelector('.stage-tab[data-stage="simulation"]').className,
                });
              })();
            </script>"#,
        );
        let out: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(out["text"], NOT_SIMULATED_NO_LOWERING);
        assert!(out["dot"].as_str().unwrap().contains("none"));
    }

    /// **A scenario's report with no co-simulation says its model was not run, not that
    /// it failed** (sweep, 2026-12-27: it was passed as an error and drawn red). The test
    /// above shows a `not_run` tab is drawn as not run.
    #[test]
    fn a_scenario_without_a_run_is_marked_not_run() {
        let mut data = serde_json::json!({ "simulation": { "error": "stale" } });
        mark_not_run(&mut data, SCENARIO_RUN_NOT_SHOWN);
        assert_eq!(data["simulation"]["simulated"], false);
        assert_eq!(data["simulation"]["not_run"], SCENARIO_RUN_NOT_SHOWN);
        assert!(data["simulation"]["error"].is_null());
    }

    /// **Reduction ▶ replays the reducer's search**, on Drivetrain's real record: the
    /// tab sits after Summary; the player opens on the frame before the search; Step and
    /// Back move one record, each frame's text the one Rust composes
    /// (`ReductionAnimation::frame_text`); and Play runs to the last frame and stops.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_reduction_replay_plays_the_search() {
        let record: serde_json::Value = serde_json::from_str(include_str!(
            "../docs/test-model-notebook/Drivetrain/trace/index_reduction.json"
        ))
        .unwrap();
        let anim = crate::reduction_anim::ReductionAnimation::from_report(&record).unwrap();
        let first = anim.frame_text(0).heading;
        let second = anim.frame_text(1).heading;
        let n = record["search"].as_array().unwrap().len() + 1;
        let stages = StageBundle {
            index_reduction: Stage::ok(record.clone()),
            ..Default::default()
        };
        let mut data = report_data("M", "M.mo", &stages, &[]);
        data["index_reduction_view"] =
            crate::index_reduction_view::IndexReductionView::build(&record)
                .unwrap()
                .to_json();
        data["replays"] = replays_json(
            &stages,
            &ReportCaptures {
                connection: &[],
                structural: &crate::worker::StructuralFrames::default(),
                pre_lowering: &[],
                parse: None,
            },
            &[],
        );
        data["matrices"] = matrices_json(&stages, &[]);
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          document.querySelector('.stage-tab[data-stage="index_reduction"]').click(); await wait(20);
          out.tabs = Array.from(document.querySelectorAll('#stage-index_reduction .sub-tab')).map((b) => b.textContent);
          document.querySelector('#stage-index_reduction .sub-tab[data-view="Animate"]').click(); await wait(20);
          const box = document.querySelector('#stage-index_reduction .sub[data-view="Animate"]');
          const buttons = box.querySelectorAll('.rp-controls button');
          const heading = () => box.querySelector('.rp-frame p').textContent;
          out.first = heading();
          out.label = box.querySelector('.rp-label').textContent;
          out.back_disabled = buttons[2].disabled;
          buttons[3].click(); await wait(10);
          out.second = heading();
          buttons[2].click(); await wait(10);
          out.back_again = heading();
          box.querySelector('input[type=range]').value = 50;
          buttons[0].click();
          await wait(4000);
          out.end_label = box.querySelector('.rp-label').textContent;
          out.playing = buttons[0].textContent;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["tabs"],
            serde_json::json!([
                "Summary",
                "Reduction \u{25b6}",
                "Spy-plot",
                "Incidence",
                "Tree"
            ]),
            "the row's order"
        );
        assert_eq!(out["first"], first);
        assert_eq!(out["label"], format!("Frame 1/{n}"));
        assert_eq!(out["back_disabled"], true);
        let icon_and = |h: &str| h.to_owned();
        assert!(
            out["second"]
                .as_str()
                .unwrap()
                .ends_with(&icon_and(&second)),
            "{}",
            out["second"]
        );
        assert_eq!(out["back_again"], first);
        assert_eq!(
            out["end_label"],
            format!("Frame {n}/{n}"),
            "played to the end"
        );
        assert_eq!(out["playing"], "\u{25b6} Play", "and stopped there");
    }

    /// **Matching ▶ replays the compile's own matching search**, on Drivetrain's real
    /// compile (its captured frames, not a re-run): the tab where Structural offers it;
    /// each frame's step text and matched count from Rust; the pairing drawn
    /// with Rust's pair marks under the step's marks; and the canvas kept across frames.
    #[test]
    #[ignore = "compiles Drivetrain against the MSL (slow)"]
    fn the_matching_replay_plays_the_compiles_search() {
        let FromWorker::Compiled {
            model,
            stages,
            matching_frames,
            ..
        } = crate::worker::compile_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("test-models/Drivetrain.mo"),
            crate::msl_roots(),
        )
        .unwrap()
        else {
            panic!("no compile")
        };
        let structural = crate::worker::StructuralFrames {
            matching: matching_frames,
            ..Default::default()
        };
        let mut data = report_data(
            model.as_deref().unwrap_or("Drivetrain"),
            "Drivetrain.mo",
            &stages,
            &[],
        );
        data["replays"] = replays_json(
            &stages,
            &ReportCaptures {
                connection: &[],
                structural: &structural,
                pre_lowering: &[],
                parse: None,
            },
            &[],
        );
        let replay = data["replays"]["structural"]["MatchingAnim"].clone();
        let n = replay["frames"].as_array().unwrap().len();
        assert_eq!(
            n,
            structural.matching.len(),
            "one frame per captured record"
        );
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          document.querySelector('.stage-tab[data-stage="structural"]').click(); await wait(20);
          out.tabs = Array.from(document.querySelectorAll('#stage-structural .sub-tab')).map((b) => b.textContent);
          document.querySelector('#stage-structural .sub-tab[data-view="MatchingAnim"]').click(); await wait(30);
          const sub = document.querySelector('#stage-structural .sub[data-view="MatchingAnim"]');
          const canvas = sub.querySelector('.mx');
          sub.firstChild._seek(330); await wait(20);
          out.heading = sub.querySelector('.rp-frame p').textContent;
          out.matched = sub.querySelector('.rp-frame .rp-strong').textContent;
          out.same_canvas = sub.querySelector('.mx') === canvas;
          out.markers = canvas.querySelectorAll('circle').length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let frame = &replay["frames"][330];
        assert!(
            out["tabs"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("Matching \u{25b6}"))
        );
        assert_eq!(
            out["heading"],
            format!(
                "{}{}",
                frame["icon"].as_str().unwrap(),
                frame["heading"].as_str().unwrap()
            )
        );
        assert_eq!(out["matched"], frame["matched"]);
        assert_eq!(
            out["same_canvas"], true,
            "the canvas persists across frames"
        );
        let pairs = frame["match_eq"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| !c.is_null())
            .count();
        let step_markers = frame["marks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["k"] == "marker")
            .count();
        assert_eq!(
            out["markers"],
            pairs + step_markers,
            "each pair marked, then the step"
        );
    }

    /// **BLT ▶ replays the compile's own SCC search**, on RcCircuit's real compile (a
    /// system with a full matching, where Structural offers the tab): the tab in the
    /// row's order; each frame's text from Rust; every node of a closed block coloured,
    /// and only those, as `scc_membership` assigns them.
    #[test]
    #[ignore = "compiles RcCircuit against the MSL (slow)"]
    fn the_blt_replay_plays_the_compiles_search() {
        let FromWorker::Compiled {
            stages,
            matching_frames,
            tarjan_frames,
            ..
        } = crate::worker::compile_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("test-models/RcCircuit.mo"),
            crate::msl_roots(),
        )
        .unwrap()
        else {
            panic!("no compile")
        };
        let structural = crate::worker::StructuralFrames {
            matching: matching_frames,
            tarjan: tarjan_frames,
            ..Default::default()
        };
        let mut data = report_data("RcCircuit", "RcCircuit.mo", &stages, &[]);
        data["matrices"] = matrices_json(&stages, &[]);
        data["replays"] = replays_json(
            &stages,
            &ReportCaptures {
                connection: &[],
                structural: &structural,
                pre_lowering: &[],
                parse: None,
            },
            &[],
        );
        let replay = data["replays"]["structural"]["TarjanAnim"].clone();
        let n = replay["frames"].as_array().unwrap().len();
        let at = n / 2;
        let frame = replay["frames"][at].clone();
        let closed = frame["state"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s.as_i64().is_some_and(|k| k >= 0))
            .count();
        let page = render_html(&data);
        let driver = format!(
            r#"<script>
        (async function () {{
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {{}};
          document.querySelector('.stage-tab[data-stage="structural"]').click(); await wait(20);
          out.tabs = Array.from(document.querySelectorAll('#stage-structural .sub-tab')).map((b) => b.textContent);
          document.querySelector('#stage-structural .sub-tab[data-view="TarjanAnim"]').click(); await wait(30);
          const sub = document.querySelector('#stage-structural .sub[data-view="TarjanAnim"]');
          sub.firstChild._seek({at}); await wait(20);
          out.heading = sub.querySelector('.rp-frame p').textContent;
          out.closed = sub.querySelector('.rp-frame .rp-strong').textContent;
          const palette = {palette};
          out.coloured = Array.from(sub.querySelectorAll('circle.rp-node'))
            .filter((c) => c.style.fill && c.style.fill !== '{stack}' && !c.style.fill.startsWith('rgba')).length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        }})();
        </script>"#,
            at = at,
            palette = replay["palette"],
            stack = replay["stack_fill"].as_str().unwrap()
        );
        let result = drive_page(&page, "", &driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["tabs"],
            serde_json::json!([
                "Spy-plot",
                "Incidence",
                "Matching \u{25b6}",
                "BLT \u{25b6}",
                "Tree"
            ]),
            "the row's order (no Summary: this data carries no structural_view; Tearing ▶ \
             only where a block was torn)"
        );
        assert_eq!(
            out["heading"],
            format!(
                "{}{}",
                frame["icon"].as_str().unwrap(),
                frame["heading"].as_str().unwrap()
            )
        );
        assert_eq!(out["closed"], frame["closed"]);
        assert_eq!(
            out["coloured"], closed,
            "exactly the nodes of closed blocks"
        );
    }

    /// **Tearing ▶ replays the compile's own tearing**, on TwoLoops' real compile (two
    /// coupled blocks): offered where Structural offers it; one frame per captured
    /// record across both blocks; each frame's step line and solve sequence as Rust
    /// composes them.
    #[test]
    #[ignore = "compiles TwoLoops (slow)"]
    fn the_tearing_replay_plays_the_compiles_tearing() {
        let FromWorker::Compiled {
            stages,
            tearing_frames,
            ..
        } = crate::worker::compile_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("test-models/TwoLoops.mo"),
            crate::msl_roots(),
        )
        .unwrap()
        else {
            panic!("no compile")
        };
        let records: usize = tearing_frames.iter().map(Vec::len).sum();
        let structural = crate::worker::StructuralFrames {
            tearing: tearing_frames,
            ..Default::default()
        };
        let mut data = report_data("TwoLoops", "TwoLoops.mo", &stages, &[]);
        data["replays"] = replays_json(
            &stages,
            &ReportCaptures {
                connection: &[],
                structural: &structural,
                pre_lowering: &[],
                parse: None,
            },
            &[],
        );
        let replay = data["replays"]["structural"]["TearingAnim"].clone();
        assert_eq!(
            replay["frames"].as_array().unwrap().len(),
            records,
            "one frame per record"
        );
        let last = replay["frames"].as_array().unwrap().len() - 1;
        let frame = replay["frames"][last].clone();
        let page = render_html(&data);
        let driver = format!(
            r#"<script>
        (async function () {{
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {{}};
          document.querySelector('.stage-tab[data-stage="structural"]').click(); await wait(20);
          document.querySelector('#stage-structural .sub-tab[data-view="TearingAnim"]').click(); await wait(30);
          const sub = document.querySelector('#stage-structural .sub[data-view="TearingAnim"]');
          sub.firstChild._seek({last}); await wait(20);
          out.heading = sub.querySelector('.rp-frame p').textContent;
          out.rows = sub.querySelectorAll('.rp-sequence tr').length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        }})();
        </script>"#
        );
        let result = drive_page(&page, "", &driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["heading"],
            format!(
                "{}{}",
                frame["icon"].as_str().unwrap(),
                frame["heading"].as_str().unwrap()
            )
        );
        assert_eq!(out["rows"], frame["sequence"].as_array().unwrap().len());
    }

    /// **Connections ▶ and pre() lowering ▶ replay the compile's captures**, on
    /// ThresholdCounter's real compile (it lowers `edge`, `change` and `pre`): each tab
    /// in its row and place; one frame per captured connection step, and an opening
    /// frame plus one per lowered node; each frame's text the one Rust composes.
    #[test]
    #[ignore = "compiles ThresholdCounter (slow)"]
    fn the_connection_and_pre_lowering_replays_play_the_compiles_captures() {
        let FromWorker::Compiled {
            stages,
            connection_frames,
            pre_lowering_sites,
            ..
        } = crate::worker::compile_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("test-models/ThresholdCounter.mo"),
            crate::msl_roots(),
        )
        .unwrap()
        else {
            panic!("no compile")
        };
        let structural = crate::worker::StructuralFrames::default();
        let mut data = report_data("ThresholdCounter", "ThresholdCounter.mo", &stages, &[]);
        data["replays"] = replays_json(
            &stages,
            &ReportCaptures {
                connection: &connection_frames,
                structural: &structural,
                pre_lowering: &pre_lowering_sites,
                parse: None,
            },
            &[],
        );
        let connections = data["replays"]["flatten"]["Connections"].clone();
        let pre = data["replays"]["events"]["PreLowering"].clone();
        assert_eq!(
            connections["frames"].as_array().unwrap().len(),
            connection_frames.len()
        );
        let nodes: usize = pre_lowering_sites.iter().map(|s| s.steps.len()).sum();
        assert_eq!(
            pre["frames"].as_array().unwrap().len(),
            nodes + 1,
            "an opening frame, then one per node"
        );
        let tabs = sub_view_tabs(&data);
        assert_eq!(
            tabs["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["label"].clone())
                .collect::<Vec<_>>(),
            vec![
                serde_json::json!("Tree"),
                serde_json::json!("pre() lowering \u{25b6}")
            ],
            "Events' row, Tree first"
        );
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          document.querySelector('.stage-tab[data-stage="events"]').click(); await wait(20);
          out.events_on = document.querySelector('#stage-events .sub-tab.on').textContent;
          document.querySelector('#stage-events .sub-tab[data-view="PreLowering"]').click(); await wait(20);
          const sub = document.querySelector('#stage-events .sub[data-view="PreLowering"]');
          sub.firstChild._seek(1); await wait(20);
          out.pre_heading = sub.querySelector('.rp-frame .rp-strong').textContent;
          document.querySelector('.stage-tab[data-stage="flatten"]').click(); await wait(20);
          document.querySelector('#stage-flatten .sub-tab[data-view="Connections"]').click(); await wait(20);
          const c = document.querySelector('#stage-flatten .sub[data-view="Connections"]');
          out.conn_heading = c.querySelector('.rp-frame p').textContent;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["events_on"], "Tree", "Events opens on Tree");
        assert_eq!(out["pre_heading"], pre["frames"][1]["heading"]);
        let first = &connections["frames"][0];
        assert_eq!(
            out["conn_heading"],
            format!(
                "{}{}",
                first["icon"].as_str().unwrap(),
                first["heading"].as_str().unwrap()
            )
        );
    }

    /// **The divider resizes the source panel** (Doug, 2026-12-04): dragging it moves the
    /// boundary to the pointer, within limits that keep both sides usable; the width
    /// survives a reload of the page; double-click restores the default; hiding the source
    /// hides the divider too.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_divider_resizes_the_source_panel() {
        let mut data = follow_fixture();
        data["source_panel"] = source_panel_json("M.mo", "model M\nend M;", None);
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          try { localStorage.clear(); } catch (e) {}
          const out = {};
          const side = document.querySelector('.source-panel');
          const splitter = document.querySelector('.splitter');
          const frame = document.querySelector('.frame');
          const left = frame.getBoundingClientRect().left;
          out.before = Math.round(side.getBoundingClientRect().width);
          const drag = (x) => {
            splitter.dispatchEvent(new PointerEvent('pointerdown', { clientX: left + 300, pointerId: 1, bubbles: true }));
            window.dispatchEvent(new PointerEvent('pointermove', { clientX: left + x, pointerId: 1, bubbles: true }));
            window.dispatchEvent(new PointerEvent('pointerup', { clientX: left + x, pointerId: 1, bubbles: true }));
          };
          drag(300); await wait(20);
          out.dragged = Math.round(side.getBoundingClientRect().width);
          drag(20); await wait(20);
          out.clamped_small = Math.round(side.getBoundingClientRect().width);
          drag(frame.clientWidth); await wait(20);
          out.clamped_large = frame.clientWidth - Math.round(side.getBoundingClientRect().width);
          drag(250); await wait(20);
          try { out.saved = localStorage.getItem('hrw-report-side-width'); } catch (e) { out.saved = 'no storage'; }
          splitter.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); await wait(20);
          out.reset = Math.round(side.getBoundingClientRect().width) === out.before;
          document.querySelector('.side-toggle').click(); await wait(20);
          out.hidden = getComputedStyle(splitter).display === 'none';
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["dragged"], 300,
            "the boundary follows the pointer: {out}"
        );
        assert_eq!(out["clamped_small"], 160, "the source keeps a usable width");
        assert!(
            out["clamped_large"].as_i64().unwrap() >= 320,
            "the stage panes keep theirs: {out}"
        );
        assert!(
            out["saved"] == "250" || out["saved"] == "no storage",
            "remembered: {out}"
        );
        assert_eq!(out["reset"], true, "double-click restores the default");
        assert_eq!(out["hidden"], true, "no divider without the source");
    }

    /// `--walk <file>` and `--open` are read; neither is required.
    #[test]
    fn a_report_can_carry_a_walk_and_ask_to_open() {
        let parsed = parse_args(&args(&[
            "--report", "--file", "M.mo", "--walk", "why.json", "--open",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(parsed.walk, Some(PathBuf::from("why.json")));
        assert!(parsed.open);
        assert!(parse_args(&args(&["--report", "--file", "M.mo", "--walk"])).is_err());
    }

    fn walk_of(stops: serde_json::Value) -> Walk {
        serde_json::from_value(serde_json::json!({
            "title": "Where x goes",
            "question": "Why is `x` here?",
            "stops": stops,
        }))
        .unwrap()
    }

    /// **A walk is embedded only if every stop resolves**, and a refusal names each
    /// stop that failed, so a page never carries a pointer into nothing (the old
    /// Answer's failure: right numbers, wrong places). Numeric path steps are read
    /// as indices, as the page spells them.
    #[test]
    fn a_walk_is_refused_unless_every_stop_resolves() {
        let mut data = follow_fixture();
        let good = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["equations", 0, "text"], "text": "The **equation**." },
            { "stage": "flatten", "text": "The whole stage." },
        ]));
        attach_walk(&mut data, &good).expect("both stops resolve");
        let stops = data["walk"]["stops"].as_array().unwrap();
        assert_eq!(
            stops[0]["path"],
            serde_json::json!(["equations", "0", "text"])
        );
        assert_eq!(stops[0]["stage_name"], "Flatten");
        assert_eq!(stops[0]["html"], "<p>The <strong>equation</strong>.</p>");
        assert_eq!(
            data["walk"]["question_html"],
            "<p>Why is <code>x</code> here?</p>"
        );

        let mut data = follow_fixture();
        let bad = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["equations", 7], "text": "gone" },
            { "stage": "nowhere", "text": "no such stage" },
            { "stage": "flatten", "path": ["variables", "x"], "text": "fine" },
        ]));
        let error = attach_walk(&mut data, &bad).unwrap_err();
        assert!(
            error.contains("stop 1: `equations > 7` does not resolve in Flatten"),
            "{error}"
        );
        assert!(error.contains("stop 2: no stage `nowhere`"), "{error}");
        assert!(
            !error.contains("stop 3"),
            "a good stop is not reported: {error}"
        );
        assert!(
            data.get("walk").is_none(),
            "nothing is embedded from a refused walk"
        );
        assert!(attach_walk(&mut follow_fixture(), &walk_of(serde_json::json!([]))).is_err());
    }

    /// **A tree stop must name a node the Flatten view's tree has**, on a `flatten`
    /// stop with no `path`; the node is carried to the page for `_revealTree`.
    #[test]
    fn a_tree_stop_is_refused_unless_its_node_exists() {
        let with_tree = || {
            let mut data = follow_fixture();
            data["flatten_view"]["tree"] = serde_json::json!({
                "path": "", "children": [{ "path": "R", "children": [{ "path": "R.v", "children": [] }] }]
            });
            data
        };
        let mut data = with_tree();
        let good = walk_of(serde_json::json!([
            { "stage": "flatten", "tree": "", "text": "root" },
            { "stage": "flatten", "tree": "R.v", "text": "leaf" },
        ]));
        attach_walk(&mut data, &good).expect("both nodes exist");
        assert_eq!(data["walk"]["stops"][1]["tree"], "R.v");
        assert!(
            data["walk"]["stops"][1]["path"]
                .as_array()
                .unwrap()
                .is_empty()
        );

        let bad = walk_of(serde_json::json!([
            { "stage": "flatten", "tree": "R.w", "text": "no such node" },
            { "stage": "dae", "tree": "R", "text": "wrong stage" },
            { "stage": "flatten", "path": ["equations"], "tree": "R", "text": "both" },
        ]));
        let error = attach_walk(&mut with_tree(), &bad).unwrap_err();
        assert!(
            error.contains("stop 1: no node `R.w` in the Flatten view's tree"),
            "{error}"
        );
        assert!(
            error.contains("stop 3: a tree stop is a `flatten` stop with no `path`"),
            "{error}"
        );
        let mut no_tree = follow_fixture();
        let error = attach_walk(
            &mut no_tree,
            &walk_of(serde_json::json!([{ "stage": "flatten", "tree": "", "text": "x" }])),
        )
        .unwrap_err();
        assert!(
            error.contains("no node ``"),
            "a report with no tree: {error}"
        );
    }

    /// **Prose is escaped before it is marked up**, so a stop's text cannot inject
    /// markup into the page; paragraphs, `code` and **bold** are the only marks, and
    /// an unclosed mark stays as typed.
    #[test]
    fn walk_prose_is_escaped_then_marked() {
        assert_eq!(
            prose_html("a < b & `c > d`\n\nnext **para**"),
            "<p>a &lt; b &amp; <code>c &gt; d</code></p><p>next <strong>para</strong></p>"
        );
        assert_eq!(
            prose_html("<script>x</script>"),
            "<p>&lt;script&gt;x&lt;/script&gt;</p>"
        );
        assert_eq!(prose_html("one ` tick"), "<p>one ` tick</p>");
        assert_eq!(
            prose_html("`a` and `b` and `"),
            "<p><code>a</code> and <code>b</code> and `</p>"
        );
    }

    /// **`--open` waits for VS Code's answer and says what happened**: opened, refused
    /// with a reason, or no answer at all. A reply to another request is not this
    /// one's. Driven against a temporary bridge, with a thread playing the extension.
    #[test]
    fn opening_a_page_reports_vscodes_answer() {
        let bridge = std::env::temp_dir().join(format!("hrw-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        std::fs::create_dir_all(&bridge).unwrap();
        let reply = |bridge: PathBuf, opened: bool| {
            std::thread::spawn(move || {
                let request = bridge.join(OPEN_REQUEST_FILE);
                for _ in 0..100 {
                    if let Ok(text) = std::fs::read_to_string(&request)
                        && let Ok(r) = serde_json::from_str::<serde_json::Value>(&text)
                    {
                        let ack = if opened {
                            serde_json::json!({ "seq": r["seq"], "opened": true })
                        } else {
                            serde_json::json!({ "seq": r["seq"], "opened": false, "error": "no tab" })
                        };
                        let _ = std::fs::remove_file(&request);
                        std::fs::write(bridge.join(OPEN_ACK_FILE), ack.to_string()).unwrap();
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            })
        };
        let page = Path::new("/r/M.why.html");
        let t = reply(bridge.clone(), true);
        assert_eq!(open_in_vscode(&bridge, page), Ok(()));
        t.join().unwrap();
        let t = reply(bridge.clone(), false);
        assert_eq!(open_in_vscode(&bridge, page), Err("no tab".to_owned()));
        t.join().unwrap();
        let _ = std::fs::remove_dir_all(&bridge);
    }

    /// **The walk on the page**, in real Chromium: before the first stop it shows the
    /// question; ▶ goes to stop 1, opening the tree to its node, outlining it, and
    /// showing its prose and place; ▶ again goes on. The question is one of the places:
    /// ◀ from the first stop returns to it, ◀ again goes to the last stop, and ▶ from the
    /// last returns to it. Must-fire: a panel that drew nothing or opened nothing leaves these empty.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_walks_its_stops() {
        let mut data = follow_fixture();
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["equations", 0, "text"],
              "text": "First, the **equation**. See [[hrw://stage/Flatten/node/variables.x | its variable]]." },
            { "stage": "flatten", "path": ["variables", "x"], "text": "Then its declaration." },
        ]));
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const panel = document.querySelector('.walk');
          const next = panel.querySelector('button[title="Next stop"]');
          const prev = panel.querySelector('button[title="Previous stop"]');
          out.before = panel.querySelector('.walk-status').textContent;
          out.checked = panel.querySelector('.walk-checked').textContent;
          // The walk comes first; Find variable sits between it and the tabs.
          out.walk_first = !!(panel
            .compareDocumentPosition(document.querySelector('.follow')) & Node.DOCUMENT_POSITION_FOLLOWING);
          out.question = panel.querySelector('.walk-prose').innerHTML;
          next.click(); await wait(20);
          out.status1 = panel.querySelector('.walk-status').textContent;
          out.where1 = panel.querySelector('.walk-where').textContent;
          out.prose1 = panel.querySelector('.walk-text').innerHTML;
          // Both headings, even with no story, and the sentence saying so.
          out.layers1 = [...panel.querySelectorAll('.walk-layer')].map((l) => l.textContent);
          out.no_story1 = panel.querySelector('.walk-story .walk-from').textContent;
          const c1 = document.querySelector('.current');
          out.current1 = c1 ? c1.dataset.path : null;
          // A link into the compile in the prose opens its node.
          panel.querySelector('a.walk-place').click(); await wait(20);
          const linked = document.querySelectorAll('.current');
          out.linked = linked.length === 1 ? linked[0].dataset.path : linked.length;
          next.click(); await wait(20);
          out.current2 = document.querySelector('.current').dataset.path;
          const status = () => panel.querySelector('.walk-status').textContent;
          prev.click(); prev.click(); await wait(20);
          out.status3 = status();
          out.question3 = panel.querySelector('.walk-prose').innerHTML;
          prev.click(); await wait(20);
          out.status4 = status();
          next.click(); await wait(20);
          out.status5 = status();
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["before"], "2 stops \u{2014} press \u{25b6} to begin");
        // Must-fire: a shared page says how far its walk is checked.
        assert_eq!(out["checked"], WALK_CHECKED_NOTE);
        assert_eq!(out["walk_first"], true, "Find variable sits below the walk");
        assert_eq!(out["question"], "<p>Why is <code>x</code> here?</p>");
        assert_eq!(out["status1"], "Stop 1 of 2");
        assert_eq!(
            out["layers1"],
            serde_json::json!(["On screen", "In the system", "In Rumoca"])
        );
        assert_eq!(out["no_story1"], NO_STORY);
        assert_eq!(out["where1"], "Flatten: equations > 0 > text");
        assert!(
            out["prose1"].as_str().unwrap().starts_with(
                "<p>First, the <strong>equation</strong>. See <a class=\"walk-place\""
            ),
            "{}",
            out["prose1"]
        );
        assert_eq!(
            out["current1"], r#"["equations","0","text"]"#,
            "the tree opened to stop 1"
        );
        assert_eq!(
            out["linked"], r#"["variables","x"]"#,
            "the link opened its node, and it alone is marked"
        );
        assert_eq!(out["current2"], r#"["variables","x"]"#);
        assert_eq!(out["status3"], out["before"], "back from the first");
        assert_eq!(out["question3"], out["question"], "the question again");
        assert_eq!(out["status4"], "Stop 2 of 2", "back from the question");
        assert_eq!(out["status5"], out["before"], "on from the last");
    }

    /// **The page tells the extension where it is** (Doug, 2026-12-24), for
    /// `report-view.json` and the prompt hook: once VS Code's API is in hand, then on a
    /// stage tab, a sub-view, and each walk step, with the stop and its place. Must-fire:
    /// each gesture posts a position, and outside VS Code nothing is posted or broken.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_tells_the_extension_where_it_is() {
        let mut data = follow_fixture();
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["equations", 0, "text"], "text": "First." },
            { "stage": "flatten", "path": ["variables", "x"], "text": "Then." },
        ]));
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let stub = r#"<script>
          window.__posted = [];
          function acquireVsCodeApi() { return { postMessage: (m) => window.__posted.push(JSON.parse(JSON.stringify(m))), setState() {} }; }
        </script>"#;
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const last = () => window.__posted.filter((m) => m.kind === 'position').pop() || null;
          const out = {};
          await wait(20);
          out.opened = last();
          document.querySelector('.stage-tab[data-stage="dae"]').click(); await wait(20);
          out.tab = last();
          const next = document.querySelector('.walk button[title="Next stop"]');
          next.click(); await wait(20);
          out.stop1 = last();
          next.click(); await wait(20);
          out.stop2 = last();
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, stub, driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let title = walk.title.as_str();
        assert_eq!(out["opened"]["kind"], "position", "{out}");
        assert_eq!(out["opened"]["walk"], title);
        assert_eq!(
            out["opened"]["stop"],
            serde_json::Value::Null,
            "at its question"
        );
        assert_eq!(out["opened"]["stops"], 2);
        assert_eq!(out["tab"]["stage"], "dae");
        assert_eq!(out["tab"]["stageName"], "DAE");
        assert!(out["tab"]["view"].is_string(), "{out}");
        assert_eq!(out["stop1"]["stage"], "flatten");
        assert_eq!(out["stop1"]["stop"], 1);
        assert_eq!(out["stop1"]["where"], "Flatten: equations > 0 > text");
        assert_eq!(out["stop2"]["stop"], 2);
        assert_eq!(out["stop2"]["where"], "Flatten: variables > x");
    }

    /// **The page opens a walk with what to read first** (Doug, 2026-12-24): under the
    /// question, *Before you start*, each reading a link from HRW's verified list; it goes
    /// when the first stop is shown. And a walk citing a reading not on the list is refused
    /// by name. Must-fire: a lost block leaves the question alone, and this reads the page.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_opens_a_walk_with_what_to_read_first() {
        let mut data = follow_fixture();
        let mut walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["variables", "x"], "text": "Its declaration." },
        ]));
        walk.prerequisites = serde_json::from_value(serde_json::json!([
            { "concept": "Scanning", "why": "The walk shows tokens.", "read": "crafting-interpreters-4" },
        ]))
        .unwrap();
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const panel = document.querySelector('.walk');
          const before = panel.querySelector('.walk-before');
          out.heading = before ? before.querySelector('.walk-layer').textContent : null;
          out.link = before ? before.querySelector('a').getAttribute('href') : null;
          out.item = before ? before.querySelector('li').textContent : null;
          panel.querySelector('button[title="Next stop"]').click(); await wait(20);
          out.after = !!panel.querySelector('.walk-before');
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["heading"], crate::prerequisites::HEADING);
        assert_eq!(
            out["link"],
            "https://craftinginterpreters.com/scanning.html"
        );
        assert_eq!(
            out["item"],
            "Scanning: The walk shows tokens. Read: Crafting Interpreters, Chapter 4, Scanning (Robert Nystrom)."
        );
        assert_eq!(out["after"], false, "the first stop replaces it");

        walk.prerequisites[0].read = Some("dragon-book-ch4".to_owned());
        let refused = attach_walk(&mut follow_fixture(), &walk).unwrap_err();
        assert!(
            refused.contains("`dragon-book-ch4` is not on HRW's list"),
            "{refused}"
        );
    }

    /// A page exported from the window mid-walk opens at the stop the window showed, its
    /// node marked, rather than at the question; a stop past the end is not kept.
    #[test]
    fn a_page_exported_mid_walk_opens_at_that_stop() {
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": ["equations", 0, "text"], "text": "First." },
            { "stage": "flatten", "path": ["variables", "x"], "text": "Second." },
        ]));
        let mut past = follow_fixture();
        attach_walk_at(&mut past, &walk, Some(2)).unwrap();
        assert_eq!(past["walk"]["start"], serde_json::Value::Null);
        let mut data = follow_fixture();
        attach_walk_at(&mut data, &walk, Some(1)).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          await new Promise((r) => setTimeout(r, 20));
          const panel = document.querySelector('.walk');
          const current = document.querySelector('.current');
          document.getElementById('test-result').textContent = JSON.stringify({
            status: panel.querySelector('.walk-status').textContent,
            prose: panel.querySelector('.walk-text').textContent,
            current: current ? current.dataset.path : null,
          });
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["status"], "Stop 2 of 2");
        assert_eq!(out["prose"], "Second.");
        assert_eq!(out["current"], r#"["variables","x"]"#);
    }

    /// A report's data with a run and a source, for plot stops: `n` rises through 1 at
    /// t = 2 (an event, sampled before and after) and `big` dwarfs it.
    fn plot_fixture() -> serde_json::Value {
        let mut data = follow_fixture();
        let sim = crate::simulation_view::ReportSimulation {
            result: Ok(crate::worker::SimData {
                times: vec![0.0, 1.0, 2.0, 2.0, 3.0],
                names: vec!["n".to_owned(), "big".to_owned()],
                data: vec![vec![0.1, 0.5, 0.99, 1.0, 1.5], vec![500.0; 5]],
                n_states: 1,
                is_state: vec![true, false],
                state_coordinate: vec![None, None],
                has_discontinuities: false,
                solver_steps: Vec::new(),
                t_end: 3.0,
                tolerance: None,
                termination: None,
                end: crate::worker::RunEnd::Whole,
                trace_roles: None,
                unit_sources: Vec::new(),
                events: None,
            }),
            settings: None,
        };
        data["simulation"] = crate::simulation_view::to_json(Some(&sim), None);
        data["source_panel"] = source_panel_json(
            "M.mo",
            "model M\n  der(n) = n;\n  big = 500;\nend M;\n",
            None,
        );
        data
    }

    /// **A plot stop is checked against the run, and so are the numbers and source
    /// links in any stop's prose** (Doug, 2026-12-17: a narrated tour of a run). The
    /// window may follow an event the run located; every curve must be the run's; and a
    /// refusal names each stop and each mark that failed.
    #[test]
    fn a_plot_stop_is_checked_against_the_run() {
        let mut data = plot_fixture();
        let good = walk_of(serde_json::json!([
            { "stage": "simulation",
              "plot": { "show": ["n"], "from": "first(n >= 1) - 1", "to": "end" },
              "text": "It crosses 1 at t = {{first(n >= 1)}}.",
              "why": "Because [[src: der(n) = n]]." },
            { "stage": "flatten", "path": ["variables", "x"],
              "text": "Peak {{max(n):.1}}." },
        ]));
        attach_walk(&mut data, &good).expect("every stop resolves");
        let stop = &data["walk"]["stops"][0];
        assert_eq!(
            stop["plot"],
            serde_json::json!({ "show": ["n"], "from": 1.0, "to": 3.0 })
        );
        assert_eq!(stop["html"], "<p>It crosses 1 at t = 2.</p>");
        assert!(
            stop["why_html"]
                .as_str()
                .unwrap()
                .contains("data-line=\"2\"")
        );
        assert_eq!(data["walk"]["stops"][1]["html"], "<p>Peak 1.5.</p>");

        let bad = walk_of(serde_json::json!([
            { "stage": "simulation", "plot": { "show": ["n", "gone"] }, "text": "a" },
            { "stage": "simulation", "plot": { "show": ["n"], "from": "5" }, "text": "b" },
            { "stage": "simulation", "text": "no plot" },
            { "stage": "flatten", "path": ["variables", "x"], "plot": { "show": ["n"] }, "text": "c" },
            { "stage": "flatten", "path": ["variables", "x"], "text": "{{first(n > 9)}} [[src: n]]" },
        ]));
        let error = attach_walk(&mut plot_fixture(), &bad).unwrap_err();
        for says in [
            "stop 1: no variable [\"gone\"]",
            "stop 2: the window 5 to 3",
            "stop 3: a `simulation` stop needs a `plot`",
            "stop 4: a plot stop is a `simulation` stop",
            "stop 5: `{{first(n > 9)}}`: `n` is never > 9",
            "stop 5: `[[src: n]]`: on 2 lines",
        ] {
            assert!(error.contains(says), "{says}\nin:\n{error}");
        }
        let mut no_run = follow_fixture();
        let error = attach_walk(
            &mut no_run,
            &walk_of(serde_json::json!([
                { "stage": "simulation", "plot": { "show": ["n"] }, "text": "a" }
            ])),
        )
        .unwrap_err();
        assert!(error.contains("no successful run"), "{error}");
    }

    /// **A stop's story is checked like its prose, and must say where it comes from**
    /// (Doug, 2026-12-22). The engineering layer is the model's project's claim, so a
    /// story with no `from` is a claim from memory and the walk is refused; its numbers
    /// are still read from the run, and the page carries the story with its sources.
    #[test]
    fn a_story_reads_the_run_and_names_its_sources() {
        let mut data = plot_fixture();
        let good = walk_of(serde_json::json!([
            { "stage": "simulation",
              "plot": { "show": ["n"] },
              "story": { "text": "The count passes 1 at t = {{first(n >= 1)}}.",
                         "from": ["project/chapter.txt", "Report, p. 3"] },
              "text": "It crosses 1." },
        ]));
        attach_walk(&mut data, &good).expect("the story resolves");
        let story = &data["walk"]["stops"][0]["story"];
        assert_eq!(story["html"], "<p>The count passes 1 at t = 2.</p>");
        assert_eq!(
            story["from"],
            serde_json::json!(["project/chapter.txt", "Report, p. 3"])
        );
        // A stop with no story carries none, and the page has the sentence it shows in
        // its place, so every stop keeps both headings (Doug, 2026-12-23).
        let mut plain = plot_fixture();
        attach_walk(
            &mut plain,
            &walk_of(serde_json::json!([
                { "stage": "simulation", "plot": { "show": ["n"] }, "text": "a" }
            ])),
        )
        .unwrap();
        assert!(plain["walk"]["stops"][0]["story"].is_null());
        assert_eq!(plain["walk"]["no_story"], NO_STORY);

        let unsourced = walk_of(serde_json::json!([
            { "stage": "simulation", "plot": { "show": ["n"] },
              "story": { "text": "It is what it is.", "from": [] }, "text": "a" },
            { "stage": "flatten", "path": ["variables", "x"],
              "story": { "text": "{{first(n > 9)}}", "from": ["x"] }, "text": "b" },
        ]));
        let error = attach_walk(&mut plot_fixture(), &unsourced).unwrap_err();
        assert!(
            error.contains("stop 1: a story must say where it comes from"),
            "{error}"
        );
        assert!(
            error.contains("stop 2:"),
            "a story's marks are checked: {error}"
        );
    }

    /// **A walk's moments in the system are checked like its stories** (Doug, 2026-12-23):
    /// each needs a label and a source, and its time, an expression, must fall inside the
    /// run. The page carries each with its time and the detail the pointer shows.
    #[test]
    fn a_moment_in_the_system_is_sourced_and_inside_the_run() {
        let with_moments = |moments: serde_json::Value| -> Walk {
            serde_json::from_value(serde_json::json!({
                "title": "t",
                "stops": [{ "stage": "simulation", "plot": { "show": ["n"] }, "text": "a" }],
                "moments": moments,
            }))
            .unwrap()
        };
        let mut data = plot_fixture();
        let good = with_moments(serde_json::json!([
            { "at": "1", "label": "00:01 valve shut", "from": ["project/log.txt, p. 2"] },
            { "at": "first(n >= 1)", "label": "the count passes 1", "from": ["model header"] },
        ]));
        attach_walk(&mut data, &good).expect("both moments resolve");
        let moments = &data["walk"]["moments"];
        assert_eq!(moments[0]["t"], 1.0);
        assert_eq!(moments[1]["t"], 2.0);
        assert_eq!(moments[0]["label"], "00:01 valve shut");
        assert_eq!(
            moments[0]["detail"],
            "In the system: 00:01 valve shut\nt = 1\nfrom project/log.txt, p. 2"
        );
        let mut plain = plot_fixture();
        attach_walk(&mut plain, &with_moments(serde_json::json!([]))).unwrap();
        assert_eq!(plain["walk"]["moments"], serde_json::json!([]));

        let bad = with_moments(serde_json::json!([
            { "at": "1", "label": "unsourced", "from": [] },
            { "at": "9", "label": "too late", "from": ["x"] },
            { "at": "first(n > 9)", "label": "never", "from": ["x"] },
            { "at": "1", "label": " ", "from": ["x"] },
        ]));
        let error = attach_walk(&mut plot_fixture(), &bad).unwrap_err();
        for says in [
            "moment 1: a moment must say where it comes from",
            "moment 2: t = 9 is outside the run (0 to 3)",
            "moment 3: `first(n > 9)`",
            "moment 4: a moment needs a `label`",
        ] {
            assert!(error.contains(says), "{says}\nin:\n{error}");
        }
    }

    /// **HRW's window checks a walk exactly as the page does**, with its prose in Markdown
    /// and a source link it can follow; and each stop says where it is in one line.
    #[test]
    fn the_window_checks_a_walk_as_the_page_does() {
        let data = plot_fixture();
        let walk = walk_of(serde_json::json!([
            { "stage": "simulation",
              "plot": { "show": ["n"], "from": "first(n >= 1) - 1", "to": "end" },
              "text": "It crosses 1 at t = {{first(n >= 1)}}.",
              "why": "Because [[src: der(n) = n]]." },
            { "stage": "flatten", "path": ["variables", "x"], "text": "**Peak** {{max(n):.1}}." },
        ]));
        let stops = check_walk(&data, &data["simulation"], &walk, ProseForm::Markdown)
            .expect("every stop resolves");
        assert_eq!(stops[0].prose, "It crosses 1 at t = 2.");
        assert!(
            stops[0]
                .why
                .as_deref()
                .is_some_and(|why| why.contains("](hrw://source/2)")),
            "{:?}",
            stops[0].why
        );
        assert_eq!(stops[0].place(), "Simulation: n, t = 1 to 3");
        assert_eq!(stops[1].prose, "**Peak** 1.5.");
        assert!(
            stops[1].place().ends_with(": variables > x"),
            "{}",
            stops[1].place()
        );
        // No run: the window's check refuses what the page's would.
        let error =
            check_walk(&data, &serde_json::Value::Null, &walk, ProseForm::Markdown).unwrap_err();
        assert!(error.contains("no successful run"), "{error}");
    }

    /// **A plot stop on the page**, in real Chromium: ▶ opens the Simulation tab's plots
    /// with only the stop's curves on (the legend says so), the window set, and the
    /// vertical span fitted to them — `n` fills the plot rather than lying flat under
    /// `big`. The Why is shown open beneath the prose, and its source link lights its
    /// line. Must-fire: a stop that set up nothing leaves every one of these unchanged.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_walks_to_a_plot_stop() {
        let mut data = plot_fixture();
        let walk = walk_of(serde_json::json!([
            { "stage": "simulation",
              "plot": { "show": ["n"], "from": "1", "to": "3" },
              "text": "Watch `n`.",
              "why": "It grows: [[src: der(n) = n]]." },
        ]));
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const panel = document.querySelector('.walk');
          panel.querySelector('button[title="Next stop"]').click(); await wait(50);
          out.where = panel.querySelector('.walk-where').textContent;
          const sim = document.querySelector('.sim');
          out.visible = !!sim && sim.offsetParent !== null;
          out.off = [...document.querySelectorAll('.sim-browse-var:not(.on)')].map((s) => s.dataset.name);
          out.on = [...document.querySelectorAll('.sim-legend-items span')].map((s) => s.dataset.name);
          // The y-axis labels of the trajectory plot: fitted to n (0.1 to 1.5), not to 500.
          const plot = sim.querySelector('.sim-plot');
          out.y_labels = [...plot.querySelectorAll('.axis text')].map((t) => t.textContent);
          // The x axis starts at the window, not at the run's start.
          // The Why continues Rumoca's text, shown, with no fold of its own.
          const why = panel.querySelector('.walk-why');
          out.why_shown = !!why && why.offsetParent !== null && !panel.querySelector('details');
          const link = panel.querySelector('a.walk-src');
          link.click(); await wait(20);
          const lit = document.querySelector('.sp-line.lit');
          out.lit = lit ? lit.textContent : null;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["where"], "Simulation: n, t = 1 to 3");
        assert_eq!(out["visible"], true, "the plots are on screen");
        assert_eq!(
            out["on"],
            serde_json::json!(["n"]),
            "the legend: only the stop's curve"
        );
        // `big` is 500 throughout, so *Hide constants* folds it out of the browser too.
        assert_eq!(out["off"], serde_json::json!([]));
        let labels: Vec<&str> = out["y_labels"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(labels.contains(&"1"), "n's scale: {labels:?}");
        assert!(
            !labels.iter().any(|l| l.starts_with("500")),
            "not big's: {labels:?}"
        );
        // Fitted to n inside the window (0.5 to 1.5), not over the whole run, where n
        // starts at 0.1 and the axis would reach down to 0.
        assert!(!labels.contains(&"0"), "fitted to the window: {labels:?}");
        assert!(
            labels.first() == Some(&"1"),
            "the time axis starts at the window: {labels:?}"
        );
        assert_eq!(out["why_shown"], true);
        assert!(
            out["lit"]
                .as_str()
                .is_some_and(|l| l.contains("der(n) = n")),
            "the source link lit its line: {}",
            out["lit"]
        );
    }

    /// **The page marks Rumoca's events and the walk's moments as the window does**
    /// (Doug, 2026-12-23): each event dashed in every plot, each moment solid with its label
    /// on the trajectories, the events only once their *Events* box is checked, and the pointer on a
    /// moment's line showing its detail. Must-fire: the counts come from the data, and the
    /// box changes them.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_page_marks_events_and_moments() {
        let mut data = plot_fixture();
        data["simulation"]["markers"] = serde_json::json!([
            { "t": 2.0, "label": "n >= 1", "detail": "Rumoca event, t = 2\nStateEvent" },
        ]);
        let walk: Walk = serde_json::from_value(serde_json::json!({
            "title": "t",
            "stops": [{ "stage": "simulation", "plot": { "show": ["n"] }, "text": "a" }],
            "moments": [{ "at": "1.5", "label": "valve shut", "from": ["log, p. 2"] }],
        }))
        .unwrap();
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          document.querySelector('.walk button[title="Next stop"]').click(); await wait(50);
          const sim = document.querySelector('.sim');
          const plots = sim.querySelectorAll('.sim-plot');
          out.plots = plots.length;
          out.events_at_first = sim.querySelectorAll('.marker.event').length;
          sim.querySelector('.sim-events input').click(); await wait(20);
          out.events = sim.querySelectorAll('.marker.event').length;
          out.moments = sim.querySelectorAll('.marker.moment').length;
          out.labels = [...sim.querySelectorAll('.moment-label')].map((t) => t.textContent);
          // The pointer on the moment's line, in the trajectories.
          const line = plots[0].querySelector('.marker.moment');
          const box = plots[0].getBoundingClientRect();
          plots[0].dispatchEvent(new MouseEvent('mousemove', { bubbles: true,
            clientX: box.left + Number(line.getAttribute('x1')), clientY: box.top + 60 }));
          out.tip = plots[0].querySelector('.sim-tip').textContent;
          sim.querySelector('.sim-events input').click(); await wait(20);
          out.events_hidden = sim.querySelectorAll('.marker.event').length;
          out.moments_kept = sim.querySelectorAll('.marker.moment').length;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let plots = out["plots"].as_u64().unwrap();
        assert!(plots >= 1, "{out}");
        assert_eq!(out["events_at_first"], 0, "none until asked for: {out}");
        assert_eq!(out["events"], plots, "the event in every plot: {out}");
        assert_eq!(out["moments"], plots, "the moment in every plot: {out}");
        assert_eq!(
            out["labels"],
            serde_json::json!(["valve shut"]),
            "labelled once"
        );
        assert!(
            out["tip"]
                .as_str()
                .is_some_and(|t| t.starts_with("In the system: valve shut")),
            "{out}"
        );
        assert_eq!(out["events_hidden"], 0, "the box hides the events");
        assert_eq!(out["moments_kept"], plots, "and not the moments");
    }

    /// **A page carries several walks, chosen in the panel** (Doug, 2026-12-23: the model
    /// walk and the run's walk on one shareable page). It opens at the walk and stop asked
    /// for; the chooser swaps walks, each starting at its question, with its own moments on
    /// the plots; a walk that fails its check is left out and named. Must-fire: the walk to
    /// open at must itself pass.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn a_page_offers_its_walks_and_names_one_left_out() {
        let mut data = plot_fixture();
        let model: Walk = serde_json::from_value(serde_json::json!({
            "title": "What M is",
            "stops": [{ "stage": "flatten", "path": ["variables", "x"], "text": "x is declared." }],
        }))
        .unwrap();
        let run: Walk = serde_json::from_value(serde_json::json!({
            "title": "The run",
            "stops": [
                { "stage": "simulation", "plot": { "show": ["n"] }, "text": "a" },
                { "stage": "simulation", "plot": { "show": ["n"] }, "text": "b" },
            ],
            "moments": [{ "at": "1.5", "label": "valve shut", "from": ["log"] }],
        }))
        .unwrap();
        let broken: Walk = serde_json::from_value(serde_json::json!({
            "title": "Broken",
            "stops": [{ "stage": "flatten", "path": ["nowhere"], "text": "x" }],
        }))
        .unwrap();
        let walks = [
            (&model, "Model".to_owned()),
            (&run, "Run".to_owned()),
            (&broken, "Run".to_owned()),
        ];
        // The walk to open at failing is left out like the rest, and the page opens at the
        // first that passed, at its question.
        let mut opened_elsewhere = plot_fixture();
        attach_walks(&mut opened_elsewhere, &walks, (2, Some(1))).unwrap();
        assert_eq!(opened_elsewhere["walk_index"], 0);
        assert!(opened_elsewhere["walk"]["start"].is_null());
        assert_eq!(
            opened_elsewhere["walks_left_out"].as_array().map(Vec::len),
            Some(1)
        );
        attach_walks(&mut data, &walks, (1, Some(1))).unwrap();
        assert_eq!(data["walks"].as_array().map(Vec::len), Some(2));
        let left_out = data["walks_left_out"][0].as_str().unwrap();
        assert!(left_out.starts_with("Broken (Run):"), "{left_out}");
        assert_eq!(data["walk"]["title"], "The run");
        assert_eq!(data["walk"]["start"], 1);
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const panel = document.querySelector('.walk');
          const chooser = panel.querySelector('.walk-chooser');
          out.options = [...chooser.options].map((o) => o.textContent);
          out.chosen = chooser.value;
          out.status = panel.querySelector('.walk-status').textContent;
          out.left_out = panel.querySelector('.walk-left-out').textContent;
          chooser.value = '0';
          chooser.dispatchEvent(new Event('change')); await wait(20);
          out.after = panel.querySelector('.walk-status').textContent;
          panel.querySelector('button[title="Next stop"]').click(); await wait(20);
          out.where = panel.querySelector('.walk-where').textContent;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(
            out["options"],
            serde_json::json!(["Model: What M is", "Run: The run"])
        );
        assert_eq!(out["chosen"], "1");
        assert_eq!(out["status"], "Stop 2 of 2", "opened at the stop asked for");
        assert!(
            out["left_out"].as_str().unwrap().contains("Broken"),
            "{out}"
        );
        assert!(
            out["after"].as_str().unwrap().starts_with("1 stops"),
            "{out}"
        );
        assert!(
            out["where"].as_str().unwrap().contains("variables > x"),
            "{out}"
        );
    }

    /// **Every kind of link the pages draw looks like a link, and the same** (Doug,
    /// 2026-12-04): Flatten's links, the Instantiate card's links and an ordinary
    /// `href` all get a solid underline, the link colour (not the text colour) and a
    /// pointer. Must-fire: a view's own style, such as the dotted underline these
    /// replaced, makes one differ. *(The guide's code links were a fifth kind until the
    /// guide was deleted on 2026-12-23.)*
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn every_link_looks_like_a_link() {
        let page = format!(
            "<!doctype html><html><head><style>{CSS}{}{}</style></head><body><main>\
             <p id=\"text\">plain</p><a class=\"fv-link\">flat</a>\
             <div class=\"instance-view\"><a class=\"iv-go\">go</a></div>\
             <div class=\"flatten-view\"><a class=\"fv-link\">fv</a></div><a href=\"#x\">href</a></main><script></script></body></html>",
            crate::flatten_view::FLATTEN_VIEW_CSS,
            crate::instance_view::INSTANCE_VIEW_CSS,
        );
        let driver = r#"<script>
          const look = (e) => { const s = getComputedStyle(e);
            return [s.textDecorationLine, s.textDecorationStyle, s.color, s.cursor].join(' | '); };
          const out = { text: getComputedStyle(document.getElementById('text')).color,
                        links: Array.from(document.querySelectorAll('a')).map(look) };
          document.getElementById('test-result').textContent = JSON.stringify(out);
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        let links: Vec<&str> = out["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect();
        assert_eq!(links.len(), 4);
        assert!(
            links.iter().all(|l| *l == links[0]),
            "every link alike: {links:?}"
        );
        assert!(links[0].starts_with("underline | solid | "), "{}", links[0]);
        assert!(links[0].ends_with(" | pointer"), "{}", links[0]);
        assert!(
            !links[0].contains(out["text"].as_str().unwrap()),
            "a link is not the text colour: {}",
            links[0]
        );
    }

    /// **A tree stop opens Flatten's tree tab down to its node** and says where it is:
    /// the walk calls the view's `_revealTree`, so the node is marked current and the
    /// place reads `Flatten: the tree > R.v`. Must-fire: a stop that only scrolled to
    /// the stage leaves no current node and the tree tab hidden.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn a_tree_stop_opens_the_flatten_tree() {
        let mut data = follow_fixture();
        // From the Rust types, so the fixture carries every field `to_json` writes.
        let node = |name: &str, path: &str, children: Vec<crate::instance_tree::TreeNode>| {
            crate::instance_tree::TreeNode {
                name: name.to_owned(),
                path: path.to_owned(),
                type_name: "T".to_owned(),
                class_equations: None,
                class_connections: 0,
                flat_equations: Vec::new(),
                flat_asserts: 0,
                flat_variables: 1,
                disabled: false,
                children,
            }
        };
        let view = crate::flatten_view::FlattenView {
            tree: Some(node(
                "M",
                "",
                vec![node("R", "R", vec![node("v", "R.v", Vec::new())])],
            )),
            ..Default::default()
        };
        data["flatten_view"] = view.to_json();
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "tree": "R.v", "text": "A leaf." },
        ]));
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          const panel = document.querySelector('.walk');
          panel.querySelector('button[title="Next stop"]').click(); await wait(20);
          out.where = panel.querySelector('.walk-where').textContent;
          out.current = Array.from(document.querySelectorAll('.current')).map((c) => c.dataset.path);
          const pane = document.querySelector('.fv-pane[data-pane="tree"]');
          out.tree_shown = !!pane && !pane.hidden;
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["where"], "Flatten: the tree > R.v");
        assert_eq!(out["current"], serde_json::json!(["R.v"]));
        assert_eq!(out["tree_shown"], true);
    }

    /// **A stop on a whole stage shows that stage and lands on its top**, just below
    /// the sticky bars; it marks no tree row. (The guide's
    /// Flatten chapter opens Drivetrain's report this way.)
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn a_whole_stage_stop_lands_on_the_stage_top() {
        let mut data = follow_fixture();
        let walk = walk_of(serde_json::json!([
            { "stage": "flatten", "path": [], "text": "The whole stage." },
        ]));
        attach_walk(&mut data, &walk).unwrap();
        let page = render_html(&data);
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          // Room above and below, so landing on the stage needs a scroll.
          const gap = document.createElement('div');
          gap.style.height = '3000px';
          document.querySelector('.bars').after(gap);
          document.body.append(Object.assign(document.createElement('div'), { style: 'height:3000px' }));
          document.querySelector('.walk button[title="Next stop"]').click(); await wait(20);
          const stage = document.getElementById('stage-flatten');
          const bars = document.querySelector('.bars').getBoundingClientRect();
          const top = stage.getBoundingClientRect().top;
          out.open = !stage.hidden;
          out.below_bars = top >= bars.bottom - 1;
          out.near_bars = top - bars.bottom < 40;
          out.where = document.querySelector('.walk-where').textContent;
          out.current = !!document.querySelector('.current');
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = drive_page(&page, "", driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["open"], true);
        assert_eq!(out["below_bars"], true, "not hidden under the sticky bars");
        assert_eq!(
            out["near_bars"], true,
            "the stage's top, not somewhere inside it"
        );
        assert_eq!(out["where"], "Flatten: (whole stage)");
        assert_eq!(out["current"], false, "no tree row is marked");
    }

    /// **A walk links only to code that is there** (a stage walk's code links,
    /// 2026-12-24): the file under the repository and the symbol defined in it, both read
    /// in this checkout. A symbol renamed away, a missing file or a path that climbs out
    /// refuses the walk, so it is caught when the walk is written, not under Doug's cursor.
    #[test]
    fn a_walk_links_only_to_code_that_is_there() {
        use crate::walk_marks::Target;
        let data = serde_json::json!({});
        let found = place_of(
            &data,
            "hrw://src/crates/rumoca-compile/src/parse.rs#expanded_document_source",
        );
        match found {
            Ok(Target::Code { path, line }) => {
                assert_eq!(path, "crates/rumoca-compile/src/parse.rs");
                let text = std::fs::read_to_string(crate::bridge::workspace_root().join(&path))
                    .expect("the file");
                let at = line.expect("the symbol's line");
                assert!(
                    text.lines()
                        .nth(at - 1)
                        .unwrap()
                        .contains("fn expanded_document_source"),
                    "line {at}"
                );
            }
            other => panic!("not a code link: {other:?}"),
        }
        // A grammar rule is found by its name opening the line.
        assert!(matches!(
            place_of(
                &data,
                "hrw://src/crates/rumoca-phase-parse/src/modelica.par#component_clause"
            ),
            Ok(Target::Code { line: Some(_), .. })
        ));
        for wrong in [
            "hrw://src/crates/rumoca-compile/src/parse.rs#no_such_function",
            "hrw://src/crates/rumoca-compile/src/no_such_file.rs",
            "hrw://src/../etc/passwd",
        ] {
            assert!(place_of(&data, wrong).is_err(), "{wrong} was accepted");
        }
    }

    /// **A walk opens a page only at a moment the page has** (2026-12-31).
    #[test]
    fn a_walk_opens_a_page_only_at_a_moment_it_has() {
        use crate::walk_marks::Target;
        let place = |at: &str| {
            let url = format!("hrw://page/examples/cosim/timelines.html{at}");
            place_of(&serde_json::json!({}), &url)
        };
        for good in ["", "#frozen", "#frozen/first-missed-deadline"] {
            assert!(matches!(place(good), Ok(Target::Page)), "{good}");
        }
        for wrong in ["#nowhere", "#frozen/no-such-moment"] {
            assert!(place(wrong).is_err(), "{wrong} was accepted");
        }
        for wrong in [
            "../Cargo.toml",
            "examples/cosim/record_timelines.py",
            "x.html",
        ] {
            assert!(crate::bridge::resolve_page(wrong).is_err(), "{wrong}");
        }
        let url = crate::bridge::resolve_page("examples/cosim/timelines.html#frozen/reads-S8");
        let url = url.unwrap();
        assert!(url.starts_with("file:///") && url.ends_with("timelines.html#frozen/reads-S8"));
    }

    /// **A walk's breakpoint goes only on code that is there, Rust or C++**
    /// (`docs/ideas.md` #103): the link resolves to the line the symbol is defined on, and
    /// the window and the report both render it as a link that arms it.
    #[test]
    fn a_walk_breakpoint_resolves_to_code_that_is_there() {
        use crate::walk_marks::Target;
        let data = serde_json::json!({});
        let link = "hrw://breakpoint/src/crates/rumoca-compile/src/session/session_impl.rs#update_document";
        match place_of(&data, link) {
            Ok(Target::Breakpoint { path, line }) => {
                assert_eq!(path, "crates/rumoca-compile/src/session/session_impl.rs");
                let text =
                    std::fs::read_to_string(crate::bridge::workspace_root().join(&path)).unwrap();
                assert!(
                    text.lines()
                        .nth(line - 1)
                        .unwrap()
                        .contains("fn update_document"),
                    "line {line}"
                );
            }
            other => panic!("not a breakpoint: {other:?}"),
        }
        // C++ too, at a line named by its text: the tank lesson's own breakpoint.
        let line = "hrw://breakpoint/src/hrw/examples/cosim/tank-level/controller/\
                    pi_controller.hpp#line:constboolpinned_high";
        assert!(matches!(
            place_of(&data, line),
            Ok(Target::Breakpoint { .. })
        ));
        for wrong in [
            "hrw://breakpoint/src/crates/rumoca-phase-parse/src/modelica.par#component_clause",
            "hrw://breakpoint/src/crates/rumoca-compile/src/parse.rs#no_such_function",
        ] {
            assert!(place_of(&data, wrong).is_err(), "{wrong} was accepted");
        }
        let places = |url: &str| place_of(&data, url);
        let text = format!("Step in: [[{link} | update_document]].");
        let html = crate::walk_marks::render(&text, None, None, Some(&places)).unwrap();
        assert!(html.contains("class=\"walk-break\""), "{html}");
        let markdown =
            crate::walk_marks::render_markdown(&text, None, None, Some(&places)).unwrap();
        assert!(markdown.contains(&format!("({link})")), "{markdown}");
        assert_eq!(
            crate::links::parse_hrw_link(link).map(|l| l.describe()),
            Some(link.trim_start_matches("hrw://").to_owned())
        );
    }

    /// **The source is coloured from the compile's own tree, exactly as a parse of the
    /// same text would colour it** (2026-12-24: HRW never parses to colour). The page's
    /// source panel, built from a real compile, against the panel a fresh parse makes, line
    /// by line, with Rumoca's own kinds in it.
    #[test]
    fn the_source_is_coloured_from_the_compiles_tree() {
        let file = PathBuf::from(crate::manifest_path!("test-models", "BouncingBall.mo"));
        let text = std::fs::read_to_string(&file).expect("the test model");
        let compiled = crate::compiled::Compiled::from_message(
            crate::worker::compile_file(&file, Vec::new()).expect("compiles"),
        )
        .ok()
        .expect("a compile");
        let data = compiled.page_data(Some(&text), None);
        let parsed = rumoca_phase_parse::parse_to_ast(&text, "BouncingBall.mo").expect("parses");
        let fresh = source_panel_json("BouncingBall.mo", &text, Some(&parsed));
        assert_eq!(data["source_panel"]["colours"], fresh["colours"]);
        // Rumoca's kinds are there, not only the lexer's: `der` is its keyword.
        let lexer_only = source_panel_json("BouncingBall.mo", &text, None);
        assert_ne!(
            data["source_panel"]["colours"], lexer_only["colours"],
            "the compile's tree adds Rumoca's colours to the lexer's"
        );
    }

    /// **A walk may stop on any file Parse covered, and draw a diagram from the data**
    /// (2026-12-24): a `file` stop's path is in that file's tree, and a `diagram` is laid
    /// out when the walk is checked, so either refuses the walk when its place is not
    /// there. The page carries the stop's file and the diagram as SVG.
    #[test]
    fn a_walk_stops_on_a_compile_unit_file_and_draws_a_diagram() {
        let token = |t: &str| serde_json::json!({ "text": t, "location": {}, "token_number": 1, "token_type": 64 });
        let data = serde_json::json!({
            "stages": [{ "key": "parse", "name": "Parse", "value": {
                "classes": { "Top": { "components": { "d": {
                    "name": "d", "type_name": { "name": [token("Parts"), token("Decay")] } } } } } } }],
            "parse_unit": {
                "Top.mo": { "classes": { "Top": {} } },
                "Parts.mo": { "classes": { "Parts": { "classes": { "Decay": { "name": token("Decay") } } } } } },
            "simulation": null,
        });
        let walk = |stop: serde_json::Value| -> Walk {
            serde_json::from_value(serde_json::json!({ "title": "t", "stops": [stop] })).unwrap()
        };
        let good = walk(serde_json::json!({
            "stage": "parse", "file": "Parts.mo", "path": ["classes", "Parts", "classes", "Decay"],
            "text": "The model it names.",
            "diagram": { "kind": "tree", "path": ["classes", "Top", "components", "d"] },
        }));
        let stops = check_walk(&data, &serde_json::Value::Null, &good, ProseForm::Html)
            .expect("the walk checks");
        assert_eq!(stops[0].file.as_deref(), Some("Parts.mo"));
        assert_eq!(
            stops[0].place(),
            "Parse: Parts.mo > classes > Parts > classes > Decay"
        );
        let diagram = stops[0].diagram.as_ref().expect("a diagram");
        let texts: Vec<String> = diagram.boxes.iter().map(|b| b.lines.join(" | ")).collect();
        assert!(
            texts.contains(&"type_name | Parts.Decay".to_owned()),
            "{texts:?}"
        );
        let json = walk_json(&data, &good).expect("its page form");
        assert_eq!(json["stops"][0]["file"], "Parts.mo");
        assert!(
            json["stops"][0]["diagram_svg"]
                .as_str()
                .unwrap()
                .starts_with("<svg")
        );

        for (stop, why) in [
            (
                serde_json::json!({ "stage": "parse", "file": "Gone.mo", "path": [], "text": "x" }),
                "no file `Gone.mo`",
            ),
            (
                serde_json::json!({ "stage": "parse", "file": "Parts.mo", "path": ["classes", "Nope"], "text": "x" }),
                "does not resolve in Parts.mo",
            ),
            (
                serde_json::json!({ "stage": "parse", "path": [], "text": "x",
                "diagram": { "kind": "tree", "path": ["classes", "Nope"] } }),
                "does not resolve",
            ),
            (
                serde_json::json!({ "stage": "parse", "path": [], "text": "x",
                "diagram": { "kind": "flowchart", "path": [] } }),
                "no diagram of kind",
            ),
        ] {
            let refused = check_walk(
                &data,
                &serde_json::Value::Null,
                &walk(stop),
                ProseForm::Html,
            )
            .unwrap_err();
            assert!(refused.contains(why), "{refused}");
        }
    }
}
