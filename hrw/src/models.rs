//! **Which models there are to open**: the test models in a folder, the scratch ones Claude
//! writes, and the models of the Modelica library. No drawing; both windows use it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::bridge;
use crate::survey::{self, SurveyRow};

/// Where the test models are unless the reader says otherwise.
pub const TEST_MODEL_DIR: &str = crate::manifest_path!("test-models");

/// The models found by one look.
#[derive(Debug, Default)]
pub struct ModelFiles {
    /// Scratch models first, then the folder's, each in order of name.
    pub files: Vec<PathBuf>,
    pub scratch: HashSet<PathBuf>,
    /// Scratch models left out, because the folder has one of the same name. Loading
    /// either silently would have Claude and the reader looking at different models.
    pub shadowed: Vec<String>,
    /// Why the folder could not be read.
    pub error: Option<String>,
}

impl ModelFiles {
    /// Look in `folder`, and in the scratch folder.
    pub fn scan(folder: &str) -> Self {
        Self::of(folder, bridge::scratch_models())
    }

    fn of(folder: &str, scratch: Vec<PathBuf>) -> Self {
        let mut found = Self::default();
        let mut curated = Vec::new();
        match std::fs::read_dir(folder) {
            Ok(entries) => {
                let paths = entries.flatten().map(|e| e.path());
                curated.extend(paths.filter(|p| p.extension().is_some_and(|e| e == "mo")));
                curated.sort();
            }
            Err(e) => found.error = Some(format!("{folder}: {e}")),
        }
        let names: HashSet<_> = curated.iter().filter_map(|p| p.file_name()).collect();
        for path in scratch {
            match path.file_name() {
                Some(name) if names.contains(name) => {
                    found.shadowed.push(name.to_string_lossy().into_owned());
                }
                Some(_) => {
                    found.scratch.insert(path.clone());
                    found.files.push(path);
                }
                None => {}
            }
        }
        found.files.append(&mut curated);
        found
    }

    /// The file of a model name: `BouncingBall` is `BouncingBall.mo`, and nothing else.
    pub fn find(&self, model: &str) -> Option<&Path> {
        let file = format!("{model}.mo");
        let is_it = |p: &&PathBuf| p.file_name().is_some_and(|name| name == file.as_str());
        self.files.iter().find(is_it).map(PathBuf::as_path)
    }

    /// What to say on opening `model`, if a scratch model of the same name was left out.
    pub fn shadow_warning(&self, model: &str) -> Option<String> {
        let file = format!("{model}.mo");
        self.shadowed.contains(&file).then(|| {
            format!(
                "\u{26a0} this is the {file} of HRW's test models folder \u{2014} a scratch \
                 model of the same name was ignored"
            )
        })
    }

    /// What was wrong with the look, if anything.
    pub fn problem(&self) -> Option<String> {
        if let Some(error) = &self.error {
            return Some(format!("test model scan failed: {error}"));
        }
        (!self.shadowed.is_empty()).then(|| {
            format!(
                "\u{26a0} ignored scratch model(s) shadowing curated names: {}",
                self.shadowed.join(", "),
            )
        })
    }
}

/// The models of the Modelica library, as the last survey listed them. Empty when there
/// is no survey.
pub fn library() -> &'static [SurveyRow] {
    static ROWS: OnceLock<Vec<SurveyRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let file = crate::manifest_path!("docs", "reports", "msl-survey.csv");
        std::fs::read_to_string(file)
            .map(|text| survey::parse_csv(&text))
            .unwrap_or_default()
    })
}

/// What to say instead of a list when there is no survey.
pub const NO_LIBRARY: &str = "No MSL survey found (docs/reports/msl-survey.csv), so there is \
     no corpus to list. Run tools/survey_msl to make one.";

/// The library's models that match a filter, and how to say how many.
pub fn library_matching(filter: &str) -> (Vec<&'static SurveyRow>, String) {
    let all = library();
    let hits: Vec<_> = all
        .iter()
        .filter(|row| survey::matches_filter(row, filter))
        .collect();
    let count = if filter.trim().is_empty() {
        format!("{} models in the MSL corpus", all.len())
    } else {
        format!("{} of {} models", hits.len(), all.len())
    };
    (hits, count)
}

/// Where each test model's notes are, in a folder of its model's name.
pub const NOTEBOOK: &str = crate::manifest_path!("docs", "test-model-notebook");

/// The note saying why a test model exists, whether or not there is one.
pub fn purpose_file(model: &str) -> PathBuf {
    Path::new(NOTEBOOK).join(model).join("purpose.md")
}

/// What to say where a purpose note would be, when there is none: that there is none, that
/// its model is still being compiled, or that nothing is open.
pub fn no_purpose(model: Option<&str>, opened: Option<&Path>) -> Vec<String> {
    match (model, opened) {
        (Some(name), _) => vec![
            format!("No purpose note for {name}."),
            format!(
                "One would live at docs/test-model-notebook/{name}/purpose.md \u{2014} why the \
                 test model exists, and which questions it has answered."
            ),
        ],
        (None, Some(path)) => {
            let stem = path.file_stem().unwrap_or(path.as_os_str());
            vec![
                format!("Compiling {}\u{2026}", stem.to_string_lossy()),
                "Its purpose note appears once the model name is known.".to_owned(),
            ]
        }
        (None, None) => vec!["Select a model to see its purpose.".to_owned()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test model's first `// purpose:` comment: the phenomenon it was written to show.
    fn read_purpose(path: &Path) -> Option<String> {
        let text = std::fs::read_to_string(path).ok()?;
        text.lines().find_map(|line| {
            line.trim_start()
                .strip_prefix("// purpose:")
                .map(str::trim)
                .filter(|hint| !hint.is_empty())
                .map(str::to_owned)
        })
    }

    /// A scratch model is listed first and found by name; one that has a curated
    /// test model's name is left out, and said.
    #[test]
    fn scratch_test_models_are_listed_but_never_replace_one() {
        let of = |names: &[&str]| -> Vec<PathBuf> {
            names
                .iter()
                .map(|n| Path::new("/scratch").join(n))
                .collect()
        };
        let found = ModelFiles::of(TEST_MODEL_DIR, of(&["Probe.mo", "RcCircuit.mo"]));
        assert_eq!(found.files[0], Path::new("/scratch/Probe.mo"));
        assert_eq!(found.find("Probe"), Some(Path::new("/scratch/Probe.mo")));
        let curated = found.find("RcCircuit").expect("the curated one");
        assert!(curated.starts_with(TEST_MODEL_DIR));
        assert!(found.problem().is_some_and(|p| p.contains("RcCircuit.mo")));
        assert!(found.shadow_warning("RcCircuit").is_some());
        assert_eq!(found.shadow_warning("Probe"), None, "there is only one");
        assert_eq!(found.find("Circuit"), None, "a part of a name is no name");
        assert_eq!(found.find("NoSuchModel"), None);
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_said() {
        let found = ModelFiles::of("/no/such/folder", Vec::new());
        assert!(found.files.is_empty());
        assert!(
            found
                .problem()
                .is_some_and(|p| p.contains("/no/such/folder"))
        );
    }

    /// Each reason for having no purpose note is told from the others.
    #[test]
    fn no_purpose_note_says_why() {
        let missing = no_purpose(Some("Probe"), None).join(" ");
        assert!(missing.contains("docs/test-model-notebook/Probe/purpose.md"));
        let waiting = no_purpose(None, Some(Path::new("/a/Probe.mo"))).join(" ");
        assert!(waiting.contains("Compiling Probe") && !waiting.contains("No purpose"));
        let nothing = no_purpose(None, None).join(" ");
        assert!(nothing.contains("Select a model"));
        assert!(purpose_file("RcCircuit").is_file());
    }

    #[test]
    fn the_library_is_filtered_and_counted() {
        let (all, count) = library_matching(" ");
        assert!(all.len() > 2000 && count.starts_with(&all.len().to_string()));
        let (some, count) = library_matching("electrical resistor");
        assert!(!some.is_empty() && some.len() < all.len());
        assert!(count.starts_with(&format!("{} of ", some.len())));
        assert!(library_matching("no such model anywhere").0.is_empty());
    }

    #[test]
    fn read_purpose_extracts_hint() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let path = dir.join("test-models/BouncingBall.mo");
        let purpose = read_purpose(&path);
        assert!(
            purpose.is_some(),
            "BouncingBall should have a // purpose: comment"
        );
        let text = purpose.unwrap();
        assert!(!text.is_empty());
        assert!(
            text.to_lowercase().contains("event"),
            "purpose should mention events: {text}"
        );
    }

    #[test]
    fn read_purpose_returns_none_for_missing_file() {
        let purpose = read_purpose(Path::new("/nonexistent/model.mo"));
        assert!(purpose.is_none());
    }

    #[test]
    fn every_test_model_has_a_purpose_comment() {
        let dir = std::path::PathBuf::from(format!("{}/test-models", env!("CARGO_MANIFEST_DIR")));
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("read test models dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "mo"))
            .collect();
        assert!(!entries.is_empty(), "no .mo files found in test-models/");
        for entry in entries {
            let path = entry.path();
            let name = path.file_stem().unwrap().to_str().unwrap();
            assert!(
                read_purpose(&path).is_some(),
                "test model {name} is missing a // purpose: comment"
            );
        }
    }

    /// **A path offered back to the user is spelled their platform's way.** Doug, 2026-11-05:
    /// *"there is this specimens directory path which uses both back slashes and forward
    /// slashes: `C:\Users\dougd\source\repos\rumoca\hrw/specimens`."*
    ///
    /// Both defaults are built by appending a literal to `CARGO_MANIFEST_DIR`, which Cargo
    /// spells natively — so a `"/..."` literal produced a mixed path on Windows and a
    /// correct one everywhere else. **Nothing malfunctioned**, because Windows accepts both;
    /// the defect is that the Settings dialog puts these strings in editable fields, so they
    /// are not merely shown but proposed.
    ///
    /// **This cannot fail on Linux or macOS**, where the literal and the separator already
    /// agree, and that is precisely why it is worth pinning: the whole defect is invisible
    /// on the platforms most likely to run CI, and visible only on the one Doug uses.
    #[test]
    fn the_default_paths_use_one_kind_of_separator() {
        let foreign = if std::path::MAIN_SEPARATOR == '/' {
            '\\'
        } else {
            '/'
        };
        for (name, value) in [
            ("TEST_MODEL_DIR", TEST_MODEL_DIR),
            ("msl_roots", crate::manifest_path!("vendor", "msl")),
            // Since 2026-11-07: the bridge paths, which reach `focus.json` (`stages.dir`)
            // and the log. `doc_citations::no_manifest_path_mixes_separators` covers the
            // rest by source scan; these are checked by value.
            ("bridge::BRIDGE_DIR", bridge::BRIDGE_DIR),
            ("bridge::STAGES_DIR", bridge::STAGES_DIR),
            ("bridge::QUESTION_FILE", bridge::QUESTION_FILE),
            ("bridge::VIEW_FILE", bridge::VIEW_FILE),
            (
                "diagnostics::DIAGNOSTICS_DIR",
                crate::diagnostics::DIAGNOSTICS_DIR,
            ),
        ] {
            assert!(
                !value.contains(foreign),
                "{name} mixes separators -- it contains {foreign:?} on a platform whose \
                 separator is {:?}: {value}",
                std::path::MAIN_SEPARATOR,
            );
            // Non-vacuity: a constant with no separator at all would satisfy the check above
            // while being nothing like a path.
            assert!(
                value.contains(std::path::MAIN_SEPARATOR),
                "{name} has no {:?} in it, so the check above proved nothing: {value}",
                std::path::MAIN_SEPARATOR,
            );
        }
    }
}
