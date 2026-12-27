//! **A finished compile, with everything needed to show it.**
//!
//! The worker's `FromWorker::Compiled` message is a list of records. To show a compile,
//! those records have to be combined: the references placed against the right source
//! file, DAE construction's steps joined to the DAE and the flat model, the captures
//! gathered. [`Compiled`] does that once. The report (`compile_report::write_report`)
//! and the GPUI window (charter v1.24) both start from it, so they cannot combine the
//! same records differently.

use std::path::PathBuf;

use crate::compile_report::{ReportCaptures, page_data};
use crate::dae_construction::DaeConstruction;
use crate::equation_sheet::EquationSheet;
use crate::simulation_view::ReportSimulation;
use crate::source_mentions::SourceReferences;
use crate::tree_facts::{TreeOptions, TreeSource};
use crate::worker::{FromWorker, StageBundle, StageKind, StructuralFrames};

/// A file's models and the one Rumoca infers (`rumoca_compile`'s inference, the rules
/// `rumoca` uses without `--model`), for the window's model chooser.
pub use rumoca_compile::parsing::ModelCandidates;

/// See the module doc.
pub struct Compiled {
    /// What was asked for: a file, or a library model's qualified name.
    pub path: PathBuf,
    pub model: Option<String>,
    pub stages: StageBundle,
    pub sheet: Option<EquationSheet>,
    pub structural: StructuralFrames,
    pub connection: Vec<rumoca_phase_flatten::connections::trace::ConnectionFrame>,
    pub pre_lowering: Vec<crate::pre_lowering_anim::PreLoweringSite>,
    pub construction: Option<DaeConstruction>,
    /// Rumoca's own DAE, for a live run of the phases after it (`crate::live_debug`).
    pub dae: Option<std::sync::Arc<rumoca_ir_dae::Dae>>,
    pub references: SourceReferences,
    /// What this compile tells its trees (`crate::tree_facts`).
    pub trees: TreeSource,
    /// The source this compile's positions refer to: the declaring file's text for a
    /// library model, or why it could not be read. `None` for a file, whose text the
    /// caller reads itself.
    pub library_text: Option<Result<String, String>>,
    /// That file, for a library model.
    pub library_file: Option<String>,
    /// The line a library model is declared on, in that text.
    pub library_line: Option<u32>,
    /// The model's `experiment(StopTime = …)`, as Rumoca read it, when it declares a
    /// usable one: where the window's stop time starts.
    pub experiment_stop_time: Option<f64>,
    /// The project the model's file belongs to, by its manifest (`crate::project`);
    /// `Plain` for a library model, which is asked for by name and has no file of its own.
    pub project: crate::project::Membership,
    /// What Parse did on this compile (`crate::parse_view`), for its Summary.
    pub parse_facts: Option<crate::parse_view::ParseFacts>,
    /// The file's models and the one Rumoca infers, from this compile's parse: what
    /// the window's model chooser offers. `None` for a library model.
    pub model_choice: Option<ModelCandidates>,
}

/// **A co-simulation run, as a walk of it needs it** (`Compiled::cosim_page_data`): the
/// scenario it was made from, the pacing it ran with, its passes, and how it ended.
pub struct CoSimRun<'a> {
    /// The scenario open now, whose folder a walk's writer may read.
    pub scenario: &'a std::path::Path,
    /// The scenario's file name and text as the run was made with them.
    pub scenario_name: &'a str,
    pub scenario_text: Option<&'a str>,
    pub pacing: crate::cosim::SimPacingMode,
    pub passes: &'a [crate::cosim::Pass],
    pub ended: &'a Result<u64, String>,
}

/// **A co-simulation run, owned**: what [`CoSimRun`] borrows, for work done on another
/// thread (a report written, a walk's data made).
#[derive(Debug, Clone)]
pub struct KeptCoSim {
    pub scenario: std::path::PathBuf,
    pub scenario_name: String,
    pub scenario_text: Option<String>,
    pub pacing: crate::cosim::SimPacingMode,
    pub passes: Vec<crate::cosim::Pass>,
    pub ended: Result<u64, String>,
}

impl KeptCoSim {
    /// The run, borrowed, as the report and walk data take it.
    pub fn as_run(&self) -> CoSimRun<'_> {
        CoSimRun {
            scenario: &self.scenario,
            scenario_name: &self.scenario_name,
            scenario_text: self.scenario_text.as_deref(),
            pacing: self.pacing,
            passes: &self.passes,
            ended: &self.ended,
        }
    }
}

impl Compiled {
    /// Combine a `FromWorker::Compiled` message's records; any other message is given
    /// back unchanged.
    pub fn from_message(message: FromWorker) -> Result<Self, Box<FromWorker>> {
        let FromWorker::Compiled {
            path,
            model,
            stages,
            equation_sheet,
            connection_frames,
            construction_steps,
            resolved_references,
            flat,
            dae,
            matching_frames,
            tarjan_frames,
            tearing_frames,
            pre_lowering_sites,
            library_source,
            def_index,
            identifier_index,
            experiment_stop_time,
            parse_facts,
            model_choice,
        } = message
        else {
            return Err(Box::new(message));
        };
        // The records for the file being shown, which the session registered under this
        // name (`source_id_for_name`): the file itself, or a library model's declaring
        // file.
        let shown = library_source
            .as_ref()
            .map_or_else(|| path.to_string_lossy().into_owned(), |l| l.uri.clone());
        let project = crate::project::find(&path);
        Ok(Self {
            project,
            trees: TreeSource::new(
                &stages,
                equation_sheet.as_ref(),
                identifier_index,
                def_index,
            ),
            references: SourceReferences::new(
                &resolved_references,
                rumoca_core::source_id_for_name(&shown),
            ),
            construction: DaeConstruction::from_compile(
                dae.as_deref(),
                flat.as_ref(),
                &construction_steps,
            ),
            dae,
            library_line: library_source.as_ref().and_then(|l| l.decl_line),
            library_file: library_source.as_ref().map(|l| l.uri.clone()),
            library_text: library_source.map(|l| l.text),
            path,
            model,
            stages,
            sheet: equation_sheet,
            structural: StructuralFrames {
                matching: matching_frames,
                tarjan: tarjan_frames,
                tearing: tearing_frames,
            },
            connection: connection_frames,
            pre_lowering: pre_lowering_sites,
            experiment_stop_time,
            parse_facts,
            model_choice,
        })
    }

    /// The model's name, or what was asked for when the compile named no model.
    pub fn name(&self) -> String {
        self.model
            .clone()
            .unwrap_or_else(|| self.path.to_string_lossy().into_owned())
    }

    /// The names that can be followed.
    pub fn followable(&self) -> Vec<String> {
        crate::compile_report::followable_names(self.sheet.as_ref())
    }

    /// What a stage's tree knows about its rows, with `tracked` the followed variables.
    pub fn tree_options<'a>(&'a self, stage: StageKind, tracked: &'a [String]) -> TreeOptions<'a> {
        self.trees
            .options(stage, &self.stages, self.sheet.as_ref(), tracked)
    }

    /// What the stage before `stage` held, where the two can be compared.
    pub fn previous_value(&self, stage: StageKind) -> Option<&serde_json::Value> {
        crate::tree_facts::previous_value(stage, &self.stages, self.model.as_deref())
    }

    /// The captures, as the report's builders take them.
    pub fn captures(&self) -> ReportCaptures<'_> {
        ReportCaptures {
            connection: &self.connection,
            structural: &self.structural,
            pre_lowering: &self.pre_lowering,
            parse: self.parse_facts.as_ref(),
        }
    }

    /// Write this compile's report page, with the run it carries, to `out`; returns the
    /// page's path. Nothing is compiled again. `walks`: the walk-throughs to carry, each
    /// `(walk, label)`, opening at walk `start.0`, stop `start.1` (from 0)
    /// (`compile_report::export_report_with_walk`).
    pub fn export(
        &self,
        source_text: Option<&str>,
        simulation: Option<&ReportSimulation>,
        walks: &[(&crate::compile_report::Walk, String)],
        start: (usize, Option<usize>),
        out: PathBuf,
    ) -> Result<PathBuf, String> {
        crate::compile_report::export_report_with_walk(
            &self.name(),
            &self.path.to_string_lossy(),
            self.page_source(source_text),
            &self.stages,
            self.sheet.as_ref(),
            &self.captures(),
            self.construction.as_ref(),
            &self.references,
            simulation,
            walks,
            start,
            Some(out),
        )
    }

    /// The source text a page shows: none for a library model, whose text is its declaring
    /// file's, which the page does not name. A walk's job saves this as its `source.mo`,
    /// so the writer quotes only what the page can check.
    pub fn page_source<'a>(&self, source_text: Option<&'a str>) -> Option<&'a str> {
        source_text.filter(|_| self.library_text.is_none())
    }

    /// **The job for a walk Claude writes about this compile and `simulation`**
    /// (`walk_writer`), under the bridge folder: keyed by the model, the text the page
    /// shows, and the run's stop time and tolerance.
    pub fn walk_job(
        &self,
        bridge: &std::path::Path,
        source_text: Option<&str>,
        simulation: &ReportSimulation,
    ) -> crate::walk_writer::Job {
        // A successful run carries its own settings; a failed one, what was asked of it.
        let (t_end, tolerance) = match &simulation.result {
            Ok(run) => (run.t_end, run.tolerance),
            Err(_) => simulation.settings.unwrap_or((0.0, None)),
        };
        let source_text = self.page_source(source_text);
        crate::walk_writer::Job::new(bridge, &self.name(), source_text, t_end, tolerance)
            .of_file(&self.path)
            .of_unit(self.unit_key())
    }

    /// The job for a model walk of this compile (`walk_writer::WalkKind::Model`): about the
    /// model and its text, not a run.
    pub fn model_walk_job(
        &self,
        bridge: &std::path::Path,
        source_text: Option<&str>,
    ) -> crate::walk_writer::Job {
        let source_text = self.page_source(source_text);
        crate::walk_writer::Job::model_walk(bridge, &self.name(), source_text)
            .of_file(&self.path)
            .of_unit(self.unit_key())
    }

    /// The job for a stage walk of this compile (`walk_writer::WalkKind::Stage`): how
    /// `stage` works, taught on this model and its text; no run.
    pub fn stage_walk_job(
        &self,
        bridge: &std::path::Path,
        source_text: Option<&str>,
        stage: StageKind,
    ) -> crate::walk_writer::Job {
        let source_text = self.page_source(source_text);
        crate::walk_writer::Job::stage_walk(bridge, &self.name(), source_text, stage)
            .of_file(&self.path)
            .of_unit(self.unit_key())
    }

    /// **The fingerprint of this compile's unit, the opened file aside**
    /// (`walk_writer::unit_key`), from the files Parse covered. A walk records it, and the
    /// window compares it, so an edit to a neighbour marks the model's walks as written
    /// for an earlier version. `None` when the compile recorded no Parse facts.
    ///
    /// **Each path is relative to the model's folder**, with `/` between parts: the key is
    /// committed with the walk, and an absolute path would differ on Doug's other machine
    /// and mark every walk out of date there.
    pub fn unit_key(&self) -> Option<String> {
        let facts = self.parse_facts.as_ref()?;
        let folder = facts.files.iter().find(|f| f.opened).and_then(|f| {
            std::path::Path::new(&f.path)
                .parent()
                .map(|p| p.to_path_buf())
        });
        let relative = |path: &str| -> String {
            let path = std::path::Path::new(path);
            let rel = folder
                .as_deref()
                .and_then(|folder| path.strip_prefix(folder).ok())
                .unwrap_or(path);
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        };
        let files: Vec<(String, &str)> = facts
            .files
            .iter()
            .filter(|f| !f.opened)
            .map(|f| (relative(&f.path), f.fingerprint.as_str()))
            .collect();
        Some(crate::walk_writer::unit_key(
            files.iter().map(|(path, print)| (path.as_str(), *print)),
        ))
    }

    /// The report data a model walk or a stage walk is written from: the page's own, with
    /// no run.
    pub fn model_walk_data(&self, source_text: Option<&str>) -> serde_json::Value {
        self.page_data(self.page_source(source_text), None)
    }

    /// The report data a walk about this compile and `simulation` is written from: the
    /// page's own, so the walk is checked against what the window and the page show.
    pub fn walk_job_data(
        &self,
        source_text: Option<&str>,
        simulation: &ReportSimulation,
    ) -> serde_json::Value {
        self.page_data(self.page_source(source_text), Some(simulation))
    }

    /// The job for a co-simulation walk of this compile (`walk_writer::WalkKind::CoSimulation`):
    /// about the run `recording` keeps (`cosim::recording_json`), made from `scenario`.
    pub fn cosim_walk_job(
        &self,
        bridge: &std::path::Path,
        source_text: Option<&str>,
        recording: &serde_json::Value,
        scenario: &std::path::Path,
    ) -> crate::walk_writer::Job {
        let source_text = self.page_source(source_text);
        crate::walk_writer::Job::cosimulation(bridge, &self.name(), source_text, recording)
            .of_file(&self.path)
            .of_unit(self.unit_key())
            .of_scenario(scenario)
    }

    /// **A co-simulation's report** (2026-12-27): the page as for a batch run, its
    /// Simulation tab the co-simulation ([`Self::cosim_page_data`]), with its walks.
    pub fn export_cosimulation(
        &self,
        source_text: Option<&str>,
        run: &CoSimRun<'_>,
        walks: &[(&crate::compile_report::Walk, String)],
        start: (usize, Option<usize>),
        out: PathBuf,
    ) -> Result<PathBuf, String> {
        crate::compile_report::write_page(
            self.cosim_page_data(source_text, run),
            &self.name(),
            &self.path.to_string_lossy(),
            walks,
            start,
            Some(out),
        )
    }

    /// **A report with no run, saying why** (`compile_report::mark_not_run`): a scenario
    /// exported before any co-simulation has run.
    pub fn export_without_run(
        &self,
        source_text: Option<&str>,
        why: &str,
        walks: &[(&crate::compile_report::Walk, String)],
        start: (usize, Option<usize>),
        out: PathBuf,
    ) -> Result<PathBuf, String> {
        let mut data = self.page_data(self.page_source(source_text), None);
        crate::compile_report::mark_not_run(&mut data, why);
        crate::compile_report::write_page(
            data,
            &self.name(),
            &self.path.to_string_lossy(),
            walks,
            start,
            Some(out),
        )
    }

    /// **A co-simulation's page data**, which its report draws and its walk is written
    /// from: the compile's, with the co-simulation as its
    /// `simulation` (`cosim::simulation_json`, as the window draws it) and a `cosimulation`
    /// section: the scenario's file name and text, the pacing, how the run ended, and what
    /// each pass received, set and sent, with its solver steps (`cosim::exchange_json`).
    /// The page draws the first; the second is in the JSON beside it, for the
    /// conversation and a walk's writer.
    pub fn cosim_page_data(
        &self,
        source_text: Option<&str>,
        run: &CoSimRun<'_>,
    ) -> serde_json::Value {
        let mut data = self.page_data(self.page_source(source_text), None);
        data["simulation"] = crate::cosim::simulation_json(run.passes, Some(run.ended), run.pacing);
        data["cosimulation"] = serde_json::json!({
            "scenario": run.scenario_name,
            "scenario_text": run.scenario_text,
            "pacing": run.pacing.label(),
            "ended": match run.ended {
                Ok(passes) => serde_json::json!({ "passes": passes }),
                Err(why) => serde_json::json!({ "error": why }),
            },
            "passes": crate::cosim::exchange_json(run.passes),
        });
        data
    }

    /// Everything this compile has to show (`compile_report::page_data`), with
    /// `source_text` as its source when the caller has it.
    pub fn page_data(
        &self,
        source_text: Option<&str>,
        simulation: Option<&ReportSimulation>,
    ) -> serde_json::Value {
        page_data(
            &self.name(),
            &self.path.to_string_lossy(),
            source_text,
            &self.stages,
            self.sheet.as_ref(),
            &self.captures(),
            self.construction.as_ref(),
            &self.references,
            simulation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any message that is not a finished compile comes back as it was.
    #[test]
    fn another_message_is_handed_back() {
        let Err(message) = Compiled::from_message(FromWorker::Libraries(Ok(7))) else {
            panic!("a library load is not a compile");
        };
        assert!(matches!(*message, FromWorker::Libraries(Ok(7))));
    }

    /// The page data carries the source it was given and one entry per compile stage.
    #[test]
    fn a_compile_becomes_the_page_it_shows() {
        let file = crate::manifest_path!("test-models", "BouncingBall.mo");
        let message = crate::worker::compile_specimen(std::path::Path::new(file), Vec::new())
            .expect("no libraries to load");
        let compiled = Compiled::from_message(message)
            .unwrap_or_else(|_| panic!("compile_specimen answers with a compile"));
        assert_eq!(compiled.name(), "BouncingBall");
        let page = compiled.page_data(Some("model text"), None);
        assert_eq!(page["source_panel"]["lines"][0], "model text");
        assert_eq!(
            page["stages"].as_array().map(Vec::len),
            Some(crate::worker::StageKind::COMPILATION.len()),
        );
        assert_eq!(page["simulation"]["simulated"], false);
    }

    /// **The page names the root each event crossed, from a real compile and run**:
    /// BouncingBall's six events (three bounces, each followed by its condition turning
    /// back) are Rumoca's `StateEvent`s crossing root 0, which Solve lowering's span puts at
    /// `h <= 0`, on the model's line 10. Must-fire: a caller that passed no roots, or a
    /// span resolved against the wrong text, names no line.
    #[test]
    fn the_page_names_the_root_each_event_crossed() {
        let file = std::path::Path::new(crate::manifest_path!("test-models", "BouncingBall.mo"));
        let message = crate::worker::compile_specimen(file, Vec::new()).expect("a compile");
        let compiled = Compiled::from_message(message)
            .unwrap_or_else(|_| panic!("compile_specimen answers with a compile"));
        let run = crate::worker::simulate_specimen(file, "BouncingBall", 2.0, Vec::new());
        let sim = crate::simulation_view::ReportSimulation {
            result: run,
            settings: None,
        };
        let page = compiled.page_data(None, Some(&sim));
        let events = page["simulation"]["events"].as_array().expect("events");
        assert_eq!(events.len(), 6, "{events:?}");
        for event in events {
            assert_eq!(event["cause"], "StateEvent");
            assert_eq!(
                event["roots"],
                // `file` is null: the root is in the model's own file.
                serde_json::json!([{ "index": 0, "line": 10, "text": "h <= 0", "file": null }])
            );
        }
        let source = std::fs::read_to_string(file).unwrap();
        assert!(
            source.lines().nth(9).unwrap().contains("when h <= 0"),
            "line 10"
        );
        // The browser marks `h` from Rumoca's facts: a state, and what root 0's program
        // loads (`variable_browser::condition_variables`, by Solve lowering's layout).
        let names: Vec<&str> = page["simulation"]["series"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        let h = names.iter().position(|n| *n == "h").expect("h is plotted");
        let marks = &page["simulation"]["browser"]["marks"][h];
        assert_eq!(
            marks,
            &serde_json::json!(["state", "condition"]),
            "{names:?}"
        );
        assert!(
            page["simulation"]["browser"]["start_here"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(h)),
            "h starts the list"
        );
    }

    /// `docs/walk-writing.md`'s worked example is a walk a written walk could be: it
    /// checks, as the window's job folder checks it (`walk_writer::check_dir`), against a
    /// real compile and run of BouncingBall to t = 2, and the job is keyed by the run's
    /// own stop time.
    #[test]
    fn the_worked_example_walk_checks_against_a_real_run() {
        let file = std::path::Path::new(crate::manifest_path!("test-models", "BouncingBall.mo"));
        let message = crate::worker::compile_specimen(file, Vec::new()).expect("a compile");
        let compiled = Compiled::from_message(message)
            .unwrap_or_else(|_| panic!("compile_specimen answers with a compile"));
        let run = crate::worker::simulate_specimen(file, "BouncingBall", 2.0, Vec::new());
        let sim = crate::simulation_view::ReportSimulation {
            result: run,
            settings: None,
        };
        let source = std::fs::read_to_string(file).unwrap();
        let bridge = std::env::temp_dir().join(format!("hrw-worked-walk-{}", std::process::id()));
        let job = compiled.walk_job(&bridge, Some(&source), &sim);
        assert_eq!(
            job.key,
            crate::walk_writer::key("BouncingBall", Some(&source), 2.0, None)
        );
        let data = compiled.walk_job_data(Some(&source), &sim);
        job.prepare(&data, Some(&source), 2.0).unwrap();
        std::fs::copy(
            crate::manifest_path!("docs", "walk-examples", "bouncing-ball.json"),
            job.work_walk(),
        )
        .unwrap();
        let checked = crate::walk_writer::check_dir(&job.dir);
        let _ = std::fs::remove_dir_all(&bridge);
        assert_eq!(checked, Ok(5));
    }

    /// **A neighbour's edit changes the compile's `unit_key`**, on real compiles: a model
    /// whose component lives in a second file of its folder (Rumoca's compile unit) is
    /// compiled, the second file's parameter is changed, and it is compiled again. The
    /// opened file's own edit is `source.mo`'s business, so it leaves the key alone, and
    /// so do the folder and the line endings, which differ on Doug's other machine.
    #[test]
    fn a_neighbours_edit_changes_the_compiles_unit_key() {
        let dir = std::env::temp_dir().join(format!("hrw-unit-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let key_in = |dir: &std::path::Path, top_text: &str, part_text: &str| {
            std::fs::create_dir_all(dir).unwrap();
            let top = dir.join("Top.mo");
            let part = dir.join("Part.mo");
            std::fs::write(&top, top_text).unwrap();
            std::fs::write(&part, part_text).unwrap();
            let message = crate::worker::compile_specimen(&top, Vec::new()).expect("a compile");
            let compiled = Compiled::from_message(message)
                .unwrap_or_else(|_| panic!("compile_specimen answers with a compile"));
            let facts = compiled.parse_facts.as_ref().expect("Parse facts");
            assert!(
                facts
                    .files
                    .iter()
                    .any(|f| !f.opened && f.path.ends_with("Part.mo")),
                "Part.mo is in the compile unit: {:?}",
                facts.files.iter().map(|f| &f.path).collect::<Vec<_>>()
            );
            assert!(facts.files.iter().all(|f| f.fingerprint.len() == 16));
            compiled.unit_key().expect("a unit key")
        };
        let key_of = |top_text: &str, part_text: &str| key_in(&dir, top_text, part_text);
        let top_text = "model Top\n  Part p;\nend Top;\n";
        let before = key_of(
            top_text,
            "model Part\n  parameter Real k = 1;\n  Real x = k;\nend Part;\n",
        );
        let after = key_of(
            top_text,
            "model Part\n  parameter Real k = 2;\n  Real x = k;\nend Part;\n",
        );
        let own_edit = key_of(
            "model Top\n  Part p;\n  Real y = 1;\nend Top;\n",
            "model Part\n  parameter Real k = 2;\n  Real x = k;\nend Part;\n",
        );
        // The same files in another folder, as on Doug's other machine, with Windows line
        // endings: the key is committed with the walk, so it must not change.
        let elsewhere = key_in(
            &dir.join("another").join("machine"),
            "model Top\r\n  Part p;\r\n  Real y = 1;\r\nend Top;\r\n",
            "model Part\r\n  parameter Real k = 2;\r\n  Real x = k;\r\nend Part;\r\n",
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_ne!(before, after, "a neighbour's edit changes the key");
        assert_eq!(after, own_edit, "the opened file's edit does not");
        assert_eq!(after, elsewhere, "nor the folder, nor the line endings");
    }
}
