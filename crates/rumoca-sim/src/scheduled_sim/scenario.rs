//! Resolving a scenario file into the run it describes.
//!
//! `rumoca sim -c <scenario>` and a host that embeds the scheduled simulation
//! must turn a scenario into the same run: relative paths resolve against the
//! scenario's folder, and the model name and solver come from the command
//! line, then the scenario, then a default. Keeping that resolution here,
//! rather than in the CLI, lets a host prepare exactly the run the CLI makes.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::SimSolverMode;
use crate::scenario_config::{ModelConfig, SimulationConfig};

/// Command-line values that take precedence over a scenario's own.
#[derive(Debug, Clone, Default)]
pub struct ScenarioOverrides {
    /// Model file (`rumoca sim <MODELICA_FILE> -c ...`), resolved against the
    /// scenario's folder when relative, as `[model].file` is.
    pub model_file: Option<String>,
    /// Model name (`--model`).
    pub model_name: Option<String>,
    /// Solver label (`--solver`).
    pub solver_label: Option<String>,
    /// Absolute tolerance (`--atol`).
    pub atol: Option<f64>,
    /// Relative tolerance (`--rtol`).
    pub rtol: Option<f64>,
}

/// A scenario resolved against its own folder: the run `rumoca sim -c` makes.
#[derive(Debug)]
pub struct ResolvedScenario {
    /// The parsed and validated scenario.
    pub config: SimulationConfig,
    /// The folder relative paths in the scenario resolve against.
    pub config_dir: PathBuf,
    /// The model file.
    pub model_path: PathBuf,
    /// The model file's contents.
    pub model_source: String,
    /// The model to compile.
    pub model_name: String,
    /// Additional Modelica package roots, resolved.
    pub source_roots: Vec<PathBuf>,
    /// The solver label as given, used for BDF-family method selection.
    pub solver_label: String,
    /// The solver mode the label names.
    pub solver_mode: SimSolverMode,
    /// Absolute tolerance: the command line's, else `[sim].atol`.
    pub atol: Option<f64>,
    /// Relative tolerance: the command line's, else `[sim].rtol`.
    pub rtol: Option<f64>,
}

/// The browser viewer's scene, which only a host that serves the viewer needs.
#[derive(Debug, Clone, Default)]
pub struct ViewerScene {
    /// Scene script content (`None` = the placeholder scene).
    pub script: Option<String>,
    /// Directory served at `/assets/...`.
    pub asset_dir: Option<PathBuf>,
}

impl ResolvedScenario {
    /// Load the scenario at `config_path` and resolve it, applying `overrides`.
    pub fn load(config_path: &Path, overrides: &ScenarioOverrides) -> Result<Self> {
        let mut config = SimulationConfig::load(config_path)
            .with_context(|| format!("Load simulation config: {}", config_path.display()))?;
        let config_dir = match config_path.parent() {
            Some(parent) => parent.to_path_buf(),
            None => PathBuf::from("."),
        };
        // The schema files and the trace log, like the model file and the scene,
        // belong to the scenario, so a relative path in it is relative to its
        // folder. (They were read relative to the process's working directory,
        // which is the scenario's folder only when the run starts there.)
        if let Some(schema) = config.schema.as_mut() {
            for bfbs in &mut schema.bfbs {
                *bfbs = resolve_relative(&config_dir, bfbs)
                    .to_string_lossy()
                    .into_owned();
            }
        }
        if let Some(debug_log) = config.debug_log.as_mut() {
            debug_log.path = resolve_relative(&config_dir, &debug_log.path)
                .to_string_lossy()
                .into_owned();
        }

        let model_path_str = overrides
            .model_file
            .clone()
            .or_else(|| config.model.as_ref().map(|model| model.file.clone()))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "no model file specified: provide MODELICA_FILE or a [model].file in the config"
                )
            })?;
        let model_path = resolve_relative(&config_dir, &model_path_str);
        let model_source = std::fs::read_to_string(&model_path)
            .with_context(|| format!("Read model file: {}", model_path.display()))?;
        let model_name = scenario_model_name(
            overrides.model_name.as_deref(),
            config.model.as_ref(),
            &model_path,
        );
        let source_roots = config
            .source_roots
            .iter()
            .map(|source_root| resolve_relative(&config_dir, source_root))
            .collect();
        let solver_label = overrides
            .solver_label
            .clone()
            .or_else(|| config.sim.solver.clone())
            .unwrap_or_else(|| "auto".to_string());
        let solver_mode = SimSolverMode::from_external_name(&solver_label);
        let atol = overrides.atol.or(config.sim.atol);
        let rtol = overrides.rtol.or(config.sim.rtol);

        Ok(Self {
            config,
            config_dir,
            model_path,
            model_source,
            model_name,
            source_roots,
            solver_label,
            solver_mode,
            atol,
            rtol,
        })
    }

    /// The arguments of the scheduled run this scenario describes, as
    /// [`super::run`] and [`super::prepare`] take them.
    #[must_use]
    pub fn into_scheduled_args(self, scene: ViewerScene, debug: bool) -> super::ScheduledSimArgs {
        super::ScheduledSimArgs {
            model_source: self.model_source,
            model_path: Some(self.model_path),
            model_name: self.model_name,
            solver_mode: self.solver_mode,
            solver_label: self.solver_label,
            atol: self.atol,
            rtol: self.rtol,
            http_port: self.config.http_port(),
            ws_port: self.config.websocket_port(),
            config: self.config,
            scene_script: scene.script,
            scene_asset_dir: scene.asset_dir,
            source_roots: self.source_roots,
            debug,
        }
    }
}

/// `rel` resolved against `base`, unless it is already absolute.
#[must_use]
pub fn resolve_relative(base: &Path, rel: &str) -> PathBuf {
    let path = Path::new(rel);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

/// The model a scenario run compiles: the command line's `--model`, else the
/// scenario's `[model].name`, else the model file's stem, else `Model`.
#[must_use]
pub fn scenario_model_name(
    cli_model: Option<&str>,
    config_model: Option<&ModelConfig>,
    model_path: &Path,
) -> String {
    cli_model
        .map(str::to_string)
        .or_else(|| config_model.map(|model| model.name.clone()))
        .or_else(|| {
            model_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(String::from)
        })
        .unwrap_or_else(|| "Model".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scenario folder in the system temp directory, removed when dropped.
    struct ScenarioDir(PathBuf);

    impl ScenarioDir {
        fn new(name: &str, scenario: &str, model: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "rumoca-scenario-resolve-{name}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).expect("create scenario dir");
            std::fs::write(dir.join("rumoca-scenario.toml"), scenario).expect("write scenario");
            std::fs::write(dir.join("Plant.mo"), model).expect("write model");
            Self(dir)
        }

        fn scenario(&self) -> PathBuf {
            self.0.join("rumoca-scenario.toml")
        }
    }

    impl Drop for ScenarioDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const MODEL: &str = "model Plant Real x(start = 1, fixed = true); equation der(x) = -x; end Plant;";

    #[test]
    fn a_scenario_resolves_against_its_own_folder() {
        let dir = ScenarioDir::new(
            "folder",
            r#"
[rumoca]
version = "1"

[model]
file = "Plant.mo"
name = "Plant"

[sim]
dt = 0.1
solver = "bdf"
"#,
            MODEL,
        );

        let resolved =
            ResolvedScenario::load(&dir.scenario(), &ScenarioOverrides::default()).unwrap();

        assert_eq!(resolved.config_dir, dir.0);
        assert_eq!(resolved.model_path, dir.0.join("Plant.mo"));
        assert_eq!(resolved.model_source, MODEL);
        assert_eq!(resolved.model_name, "Plant");
        assert_eq!(resolved.solver_label, "bdf");
        assert_eq!(resolved.solver_mode, SimSolverMode::Bdf);
    }

    #[test]
    fn the_command_line_overrides_the_scenario() {
        let dir = ScenarioDir::new(
            "overrides",
            r#"
[rumoca]
version = "1"

[model]
file = "Missing.mo"
name = "Missing"

[sim]
solver = "bdf"
atol = 1e-4
rtol = 1e-5
"#,
            MODEL,
        );
        let overrides = ScenarioOverrides {
            model_file: Some("Plant.mo".to_string()),
            model_name: Some("Plant".to_string()),
            solver_label: Some("rk-like".to_string()),
            atol: Some(1e-8),
            rtol: None,
        };

        let resolved = ResolvedScenario::load(&dir.scenario(), &overrides).unwrap();

        assert_eq!(resolved.model_path, dir.0.join("Plant.mo"));
        assert_eq!(resolved.model_name, "Plant");
        assert_eq!(resolved.solver_mode, SimSolverMode::RkLike);
        assert_eq!(resolved.atol, Some(1e-8), "the command line's tolerance wins");
        assert_eq!(resolved.rtol, Some(1e-5), "else the scenario's");

        let args = resolved.into_scheduled_args(ViewerScene::default(), false);
        assert_eq!(args.atol, Some(1e-8));
        assert_eq!(args.model_path, Some(dir.0.join("Plant.mo")));
    }

    /// The schema files and the trace log are the scenario's, like its model file, so
    /// a relative path resolves against the scenario's folder rather than the working
    /// directory of whatever process runs it; an absolute one is kept.
    #[test]
    fn schema_and_trace_paths_resolve_against_the_scenario() {
        let dir = ScenarioDir::new(
            "paths",
            r#"
[rumoca]
version = "1"

[model]
file = "Plant.mo"
name = "Plant"

[sim]

[schema]
bfbs = ["build/plant.bfbs", "/opt/shared/common.bfbs"]

[send]
root_type = "plant.Sensor"
route = {}

[receive]
root_type = "plant.Command"
route = {}

[debug_log]
ring_size = 1
trigger_signal = "unused"
capture = []
"#,
            MODEL,
        );

        let resolved =
            ResolvedScenario::load(&dir.scenario(), &ScenarioOverrides::default()).unwrap();

        let schema = resolved.config.schema.as_ref().expect("[schema]");
        assert_eq!(
            schema.bfbs,
            [
                dir.0.join("build/plant.bfbs").to_string_lossy().into_owned(),
                "/opt/shared/common.bfbs".to_owned(),
            ]
        );
        let trace = resolved.config.debug_log.as_ref().expect("[debug_log]");
        assert_eq!(
            trace.path,
            dir.0.join("rumoca_trace.csv").to_string_lossy(),
            "the default trace file lands beside the scenario"
        );
    }

    #[test]
    fn without_a_solver_the_scenario_runs_auto() {
        let dir = ScenarioDir::new(
            "auto",
            "[rumoca]\nversion = \"1\"\n\n[model]\nfile = \"Plant.mo\"\nname = \"Plant\"\n\n[sim]\n",
            MODEL,
        );

        let resolved =
            ResolvedScenario::load(&dir.scenario(), &ScenarioOverrides::default()).unwrap();

        assert_eq!(resolved.solver_label, "auto");
        assert_eq!(resolved.solver_mode, SimSolverMode::Auto);
    }
}
