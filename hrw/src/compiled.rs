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
    }

    /// The job for a model walk of this compile (`walk_writer::WalkKind::Model`): about the
    /// model and its text, not a run.
    pub fn model_walk_job(
        &self,
        bridge: &std::path::Path,
        source_text: Option<&str>,
    ) -> crate::walk_writer::Job {
        let source_text = self.page_source(source_text);
        crate::walk_writer::Job::model_walk(bridge, &self.name(), source_text).of_file(&self.path)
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
        let file = crate::manifest_path!("specimens", "BouncingBall.mo");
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
        let file = std::path::Path::new(crate::manifest_path!("specimens", "BouncingBall.mo"));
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
        let file = std::path::Path::new(crate::manifest_path!("specimens", "BouncingBall.mo"));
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
}
