//! Which model a Modelica file means when no model name is given.
//!
//! A file may declare several classes, so a tool that compiles "this file" must
//! pick one. The rules, in order:
//!
//! 1. If the file has exactly one top-level `model`, `block` or `class`, the
//!    candidate it names (or that its name ends with) is the model.
//! 2. If there is exactly one candidate at all, it is the model.
//! 3. If exactly one candidate's last segment matches the file name's stem
//!    (`Preferred.mo` and `model Preferred`), it is the model; among several,
//!    the shallowest wins if it is the only one at its depth.
//!
//! Otherwise the file is ambiguous and the caller must ask for a name. The
//! candidates are those [`collect_model_names`] returns: models, blocks and
//! classes, nested ones included, qualified by the file's `within` clause.

use std::path::Path;

use rumoca_ir_ast as ast;

use crate::merge::collect_model_names;

/// The models a file offers, and the one the rules above pick, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCandidates {
    /// Every compilable class in the file, sorted and without duplicates.
    pub candidates: Vec<String>,
    /// The candidate the inference rules pick; `None` when the file is
    /// ambiguous or has no candidates.
    pub inferred: Option<String>,
}

/// Apply the inference rules to a parsed file. `file_name` supplies the stem
/// rule 3 compares against; it is not read.
pub fn infer_model_candidates(def: &ast::StoredDefinition, file_name: &str) -> ModelCandidates {
    let top_level_names = def
        .classes
        .iter()
        .filter_map(|(name, class)| {
            let class_kind = class.class_type.as_str();
            (class_kind == "model" || class_kind == "block" || class_kind == "class")
                .then(|| name.clone())
        })
        .collect::<Vec<_>>();

    let mut candidates = collect_model_names(def);
    candidates.sort();
    candidates.dedup();

    let inferred = infer_from(&candidates, &top_level_names, file_name);
    ModelCandidates {
        candidates,
        inferred,
    }
}

fn infer_from(
    candidates: &[String],
    top_level_names: &[String],
    file_name: &str,
) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }
    if top_level_names.len() == 1
        && let Some(model) = choose_single_candidate_by_suffix(candidates, &top_level_names[0])
    {
        return Some(model);
    }
    if candidates.len() == 1 {
        return Some(candidates[0].clone());
    }
    let stem = file_stem(file_name)?;
    choose_single_candidate_by_suffix(candidates, stem)
}

fn file_stem(file_name: &str) -> Option<&str> {
    let stem = Path::new(file_name).file_stem()?.to_str()?;
    (!stem.is_empty()).then_some(stem)
}

fn choose_single_candidate_by_suffix(candidates: &[String], suffix: &str) -> Option<String> {
    let mut matches = candidates
        .iter()
        .filter(|candidate| {
            rumoca_core::top_level_last_segment(candidate) == suffix || candidate.as_str() == suffix
        })
        .collect::<Vec<_>>();
    if matches.len() == 1 {
        return Some(matches[0].clone());
    }
    if matches.is_empty() {
        return None;
    }

    matches.sort_by_key(|candidate| candidate.matches('.').count());
    let min_depth = matches[0].matches('.').count();
    let min_matches = matches
        .into_iter()
        .filter(|candidate| candidate.matches('.').count() == min_depth)
        .collect::<Vec<_>>();
    if min_matches.len() == 1 {
        Some(min_matches[0].clone())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn infer(source: &str, file_name: &str) -> ModelCandidates {
        let def = crate::parse::parse_source_to_ast(source, file_name).expect("parse");
        infer_model_candidates(&def, file_name)
    }

    #[test]
    fn a_single_top_level_model_is_inferred() {
        let found = infer(
            "model OnlyOne\n  Real x;\nequation\n  der(x)=1;\nend OnlyOne;",
            "a.mo",
        );
        assert_eq!(found.inferred.as_deref(), Some("OnlyOne"));
        assert_eq!(found.candidates, vec!["OnlyOne"]);
    }

    #[test]
    fn the_file_stem_chooses_among_several() {
        let found = infer(
            "model Alternate\n  Real x;\nend Alternate;\nmodel Preferred\n  Real y;\nend Preferred;",
            "dir/Preferred.mo",
        );
        assert_eq!(found.inferred.as_deref(), Some("Preferred"));
        assert_eq!(found.candidates, vec!["Alternate", "Preferred"]);
    }

    #[test]
    fn an_ambiguous_file_infers_nothing_and_lists_its_candidates() {
        let found = infer(
            "model Alpha\n  Real x;\nend Alpha;\nmodel Beta\n  Real y;\nend Beta;",
            "c.mo",
        );
        assert_eq!(found.inferred, None);
        assert_eq!(found.candidates, vec!["Alpha", "Beta"]);
    }

    #[test]
    fn functions_and_connectors_are_not_candidates() {
        let found = infer(
            "connector Pin\n  Real v;\n  flow Real i;\nend Pin;\n\
             function f\n  input Real u;\n  output Real y;\nalgorithm\n  y := u;\nend f;\n\
             model M\n  Real x;\nend M;",
            "d.mo",
        );
        assert_eq!(found.candidates, vec!["M"]);
        assert_eq!(found.inferred.as_deref(), Some("M"));
    }

    #[test]
    fn a_file_with_no_models_has_no_candidates() {
        let found = infer(
            "function f\n  input Real u;\n  output Real y;\nalgorithm\n  y := u;\nend f;",
            "e.mo",
        );
        assert!(found.candidates.is_empty());
        assert_eq!(found.inferred, None);
    }
}
