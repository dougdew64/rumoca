//! The structural analyses preparation runs, each recorded under the
//! [`AnalysisContext`] that says why it ran when a [`crate::preparation_trace`]
//! scope is open.

use rumoca_ir_dae as dae;

use super::{PreparedStructuralAnalysis, sort};
use crate::StructuralError;
use crate::preparation_trace::AnalysisContext;

/// One structural analysis of `model`, recorded under `context` when a
/// [`crate::preparation_trace`] scope is open.
///
/// The captured branch builds the incidence and finishes through
/// `sort_from_incidence_with_observer` with a recorder — exactly the two steps
/// [`sort`] takes with `()` — so the two branches are one execution and the
/// recorded steps describe the analysis whose result is returned.
pub(super) fn analyse_structure(
    model: &dae::Dae,
    context: AnalysisContext,
) -> Result<PreparedStructuralAnalysis, StructuralError> {
    if !crate::preparation_trace::capturing() {
        return model.inspect(|view| sort(view).map(PreparedStructuralAnalysis::issue));
    }
    model.inspect(|view| {
        let incidence = match crate::incidence::build_incidence(view) {
            Ok(incidence) => incidence,
            Err(error) => {
                crate::preparation_trace::emit_failed_incidence(context, &error);
                return Err(error);
            }
        };
        let mut recorder = crate::observation::PreparationRecorder::begin(context);
        let sorted = crate::sort_from_incidence_with_observer(view, &incidence, &mut recorder);
        crate::preparation_trace::emit_analysis(
            context,
            view,
            &incidence,
            &sorted,
            recorder.finish(),
        );
        sorted.map(PreparedStructuralAnalysis::issue)
    })
}

/// [`analyse_structure`] for tests, which observe no preparation scope.
#[cfg(test)]
pub(super) fn structural_analysis(
    model: &dae::Dae,
) -> Result<PreparedStructuralAnalysis, StructuralError> {
    analyse_structure(model, AnalysisContext::Source)
}

/// [`analyse_structure_capturing`] for tests, which observe no preparation scope.
#[cfg(test)]
pub(super) fn structural_analysis_capturing(
    model: &dae::Dae,
    reuse: Option<&crate::incidence::ReusableIncidence>,
    touched: Option<&[bool]>,
) -> (
    Result<PreparedStructuralAnalysis, StructuralError>,
    Option<crate::incidence::ReusableIncidence>,
) {
    analyse_structure_capturing(model, reuse, touched, AnalysisContext::Source)
}

/// One direct-demotion round's structural analysis, retaining the incidence so
/// the next round can reuse the rows this demotion did not touch.
///
/// `reuse` supplies the prior round's incidence and the owners the demotion
/// rewrites; when it is `None` the incidence is built from scratch. The
/// [`ReusableIncidence`] is returned whenever the incidence built, even if the
/// system is singular, because a singular-with-residue round is exactly the one
/// whose incidence the next round reuses.
///
/// Recorded under `context` when a [`crate::preparation_trace`] scope is open,
/// exactly as [`analyse_structure`] is.
pub(super) fn analyse_structure_capturing(
    model: &dae::Dae,
    reuse: Option<&crate::incidence::ReusableIncidence>,
    touched: Option<&[bool]>,
    context: AnalysisContext,
) -> (
    Result<PreparedStructuralAnalysis, StructuralError>,
    Option<crate::incidence::ReusableIncidence>,
) {
    let reuse = reuse
        .zip(touched)
        .map(|(prev, mask)| crate::incidence::IncidenceReuse::new(prev, mask));
    model.inspect(|view| {
        let incidence = match reuse {
            Some(reuse) => crate::incidence::build_incidence_reusing(view, reuse),
            None => crate::incidence::build_incidence(view),
        };
        match incidence {
            Ok(incidence) => {
                let reusable = crate::incidence::ReusableIncidence::from_incidence(&incidence);
                let sorted = if crate::preparation_trace::capturing() {
                    let mut recorder = crate::observation::PreparationRecorder::begin(context);
                    let sorted =
                        crate::sort_from_incidence_with_observer(view, &incidence, &mut recorder);
                    crate::preparation_trace::emit_analysis(
                        context,
                        view,
                        &incidence,
                        &sorted,
                        recorder.finish(),
                    );
                    sorted
                } else {
                    crate::sort_from_incidence(view, &incidence)
                };
                (
                    sorted.map(PreparedStructuralAnalysis::issue),
                    Some(reusable),
                )
            }
            Err(error) => {
                // Recorded too, as `analyse_structure` records it: a failure to
                // build the incidence is an analysis that ran and failed.
                crate::preparation_trace::emit_failed_incidence(context, &error);
                (Err(error), None)
            }
        }
    })
}
