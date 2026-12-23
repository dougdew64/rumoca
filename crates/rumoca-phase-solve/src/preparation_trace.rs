//! Observation of the solve path's preparation **as it runs**: which source
//! transforms fired, which state-selection route the run took, and what it
//! chose to integrate.
//!
//! Additive and observation-only, and closed by default: with no scope open
//! each emit is one thread-local read, and a [`DaeShape`] is measured only
//! while a scope is open.
//!
//! # Why
//!
//! Solve lowering does not prepare the DAE it is handed. It folds evaluable
//! parameters, inlines annotated calls, quotients aliases and folds constants
//! first, and only then runs structural preparation — and when that succeeds
//! it still chooses between retaining the reduced system and reducing to a
//! formal-derivative basis. None of that is visible in the lowered result, and
//! a tool that wants to show it otherwise has to call the transforms itself,
//! which shows a second execution rather than this one.
//!
//! This module records the decisions; `rumoca-phase-structural`'s
//! `preparation_trace` records the structural analyses and reduction rounds
//! the same run performed. A caller wanting the whole preparation opens both.
//!
//! [`take_capture`] drains and closes; a scope should wrap one model.
//! [`capture`] runs a closure inside a scope and closes it however the closure
//! ends, panics included; prefer it to the bare pair.

use std::cell::RefCell;

use rumoca_ir_dae as dae;

/// One of the source transforms run before structural preparation, in the
/// order `prepare_with_input_policy` runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SourceTransform {
    /// Reads of evaluable parameters replaced by their settled values.
    FoldEvaluableParameters,
    /// `Inline` / `LateInline` pure calls inlined before index reduction.
    InlineAnnotatedCalls,
    /// Copy and negation alias classes quotiented onto a representative.
    QuotientAliases,
    /// Constant pure calls evaluated and literal algebraics propagated.
    FoldConstantValues,
}

/// The size of one DAE, by variable role and equation partition.
///
/// The variable counts are **declarations**, not scalar elements: an array
/// variable counts once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DaeShape {
    /// Declarations with the `State` role.
    pub states: usize,
    /// Declarations with the `Algebraic` role.
    pub algebraics: usize,
    /// Declarations with the `Output` role.
    pub outputs: usize,
    /// Declarations with the `Parameter` role.
    pub parameters: usize,
    /// Declarations with the `Constant` role.
    pub constants: usize,
    /// Declarations with the `Input` role.
    pub inputs: usize,
    /// Declarations with a discrete role, `DiscreteReal` or `DiscreteValue`.
    pub discrete: usize,
    /// Entries in the continuous residual arena
    /// (`continuous_equation_count`). A structured equation family is not
    /// counted here, so this is not the number of scalar rows.
    pub continuous_equations: usize,
    /// Structured equation families (`continuous_family_count`). With
    /// `continuous_equations` this is the number of continuous owners, the space
    /// [`RewrittenEquation::owner`] and an owner map index.
    pub continuous_families: usize,
    /// Entries in the initialization equation partition.
    pub initialization_equations: usize,
}

impl DaeShape {
    /// Measure `model`: declarations by role, equations by partition.
    #[must_use]
    pub fn of(model: &dae::Dae) -> Self {
        model.inspect(|view| {
            let mut shape = Self {
                continuous_equations: view.continuous_equation_count(),
                continuous_families: view.continuous_family_count(),
                initialization_equations: view.initialization_equation_count(),
                ..Self::default()
            };
            for (_, variable) in view.variables() {
                *shape.slot(variable.role()) += 1;
            }
            shape
        })
    }

    fn slot(&mut self, role: dae::VariableRole) -> &mut usize {
        match role {
            dae::VariableRole::State => &mut self.states,
            dae::VariableRole::Algebraic => &mut self.algebraics,
            dae::VariableRole::Output => &mut self.outputs,
            dae::VariableRole::Parameter => &mut self.parameters,
            dae::VariableRole::Constant => &mut self.constants,
            dae::VariableRole::Input => &mut self.inputs,
            dae::VariableRole::DiscreteReal | dae::VariableRole::DiscreteValue => {
                &mut self.discrete
            }
        }
    }
}

/// Which way state selection prepared the system.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SelectionRoute {
    /// The source holds a redundant loop closure, so the formal selection was
    /// built directly and the per-state reducer did not run.
    LoopClosureReduced,
    /// The per-state reducer prepared the system.
    ReducerAccepted,
    /// The reducer reported the system singular; states no equation reads were
    /// declared algebraic and the system was prepared again.
    InertStatesDemoted,
    /// The reducer reported the system singular; an input derivative `der(u)`
    /// was declared for each continuous Real input the equations read, and the
    /// extended system was prepared. The routes of that preparation follow.
    InputDerivativesAdded,
    /// The extended system's reduction left some of those input derivatives
    /// unread, so it was prepared again with only the ones it reads. The routes
    /// of that second preparation follow.
    InputDerivativesTrimmed,
    /// The reducer reported the system singular and the formal-derivative path
    /// recovered it.
    RecoveredViaFormal,
    /// The reduced system has no manifold, so `StateSelect` preferences decided.
    PreferencesDecided,
    /// A manifold remains but no formal basis is smaller than the retained
    /// states, so the reduced system was retained.
    RetainedNoSmallerBasis,
    /// Every manifold constraint is a conserved first integral and no
    /// preferred value forces a reduction, so the reduced system was retained.
    RetainedDefinitional,
    /// The system was reduced to a formal-derivative basis.
    ReducedToFormalBasis,
}

/// One continuous equation a source transform rewrote, before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewrittenEquation {
    /// Its owner ordinal in the system the transform returned.
    pub owner: usize,
    /// The first scalar row it occupies in that system: the `k` a structural
    /// `EquationRef` (`f_x[k]`) names. Equal to `owner` only while every earlier
    /// owner is one scalar row: a residual equation is one, a structured family
    /// owns as many as its domain has points times its bodies (none for an empty
    /// one). The system exists only during preparation, so the row is recorded here
    /// rather than recomputed by a reader. `None` only if `owner` is not an owner of
    /// that system.
    pub row: Option<usize>,
    /// The owner of the transform's input it was rebuilt from.
    pub source_owner: usize,
    /// The input owner's equation, rendered.
    pub before: String,
    /// The output owner's equation, rendered.
    pub after: String,
}

/// One observed step of solve preparation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SolvePreparationEvent {
    /// One source transform ran on a system of shape `before`; `after` is the
    /// shape it produced, or `None` when it changed nothing.
    Transform {
        /// Which transform ran.
        transform: SourceTransform,
        /// The shape of the system it was given.
        before: DaeShape,
        /// The shape of the system it returned; `None` when it returned none,
        /// leaving its input as the next transform's input.
        after: Option<DaeShape>,
        /// For each continuous equation owner of the system it returned, the owner of
        /// its input it was rebuilt from, as the rebuilds recorded it
        /// (`rumoca_phase_structural::preparation_trace::start_owner_maps`). `None` when
        /// it returned nothing, or its rebuild recorded no complete map.
        sources: Option<Vec<usize>>,
        /// The equations it rewrote: each output residual whose text differs from the
        /// one it was rebuilt from, both rendered by the installed equation renderer
        /// (`rumoca_phase_structural::preparation_trace::set_equation_renderer`). Empty
        /// when nothing was rewritten, no renderer is installed, or `sources` is `None`.
        rewritten: Vec<RewrittenEquation>,
    },
    /// A routing decision, in the order it was made. A route that names a
    /// decision (`PreferencesDecided`, `InertStatesDemoted`) is recorded when
    /// the branch is taken, so a later failure inside that branch is reported by
    /// the preparation's error, not here; a route that names an outcome
    /// (`RecoveredViaFormal`, `ReducedToFormalBasis`) is recorded only once that
    /// outcome succeeded.
    Route(SelectionRoute),
    /// What the finished selection integrates: the primary chart's integrated
    /// scalar names, and how many alternate charts were prepared beside it.
    Selected {
        /// The primary chart's integrated scalar names.
        integrated: Vec<String>,
        /// How many alternate charts were prepared beside the primary one.
        alternate_charts: usize,
    },
}

thread_local! {
    /// Ambient capture buffer: `Some` while a capture scope is open.
    static CAPTURE: RefCell<Option<Vec<SolvePreparationEvent>>> = const { RefCell::new(None) };
}

/// **Begin capturing solve preparation on this thread.** A scope already open
/// is restarted empty.
pub fn start_capture() {
    CAPTURE.with(|capture| *capture.borrow_mut() = Some(Vec::new()));
}

/// Take the captured events and close the scope. Empty if none was open.
///
/// Also closes the owner-map scope a transform opens (`begin_transform`): a transform
/// that returns an error skips its `transform` record, which is where that scope is
/// normally taken, and an open scope would keep recording owner maps on this thread
/// into every later, uncaptured run.
pub fn take_capture() -> Vec<SolvePreparationEvent> {
    let _ = rumoca_phase_structural::preparation_trace::take_owner_maps();
    CAPTURE
        .with(|capture| capture.borrow_mut().take())
        .unwrap_or_default()
}

/// **Run `run` inside a capture scope** and return its result with what the
/// scope recorded.
///
/// The scope closes however `run` ends — with it the owner-map scope a transform
/// opens, as [`take_capture`] closes it — so a panic inside the run leaves
/// nothing recording on this thread. Scopes do not nest: a scope already open
/// is restarted empty, as [`start_capture`] does, and is closed on return.
pub fn capture<R>(run: impl FnOnce() -> R) -> (R, Vec<SolvePreparationEvent>) {
    /// Closes the scope when dropped by an unwinding panic.
    struct CloseOnUnwind;
    impl Drop for CloseOnUnwind {
        fn drop(&mut self) {
            let _ = take_capture();
        }
    }
    start_capture();
    let close = CloseOnUnwind;
    let result = run();
    std::mem::forget(close);
    (result, take_capture())
}

fn capturing() -> bool {
    CAPTURE.with(|capture| capture.borrow().is_some())
}

fn emit(event: SolvePreparationEvent) {
    CAPTURE.with(|capture| {
        if let Some(events) = capture.borrow_mut().as_mut() {
            events.push(event);
        }
    });
}

/// A source transform is about to run: while a scope is open, have its rebuilds record
/// which input owner each output owner came from.
pub(crate) fn begin_transform() {
    if capturing() {
        rumoca_phase_structural::preparation_trace::start_owner_maps();
    }
}

/// Record one transform's run, measuring only while a scope is open.
pub(crate) fn transform(transform: SourceTransform, input: &dae::Dae, output: Option<&dae::Dae>) {
    if capturing() {
        let maps = rumoca_phase_structural::preparation_trace::take_owner_maps();
        let sources = output.and_then(|output| compose_owner_maps(maps?, output));
        let rewritten = match (output, &sources) {
            (Some(output), Some(sources)) => rewritten_equations(input, output, sources),
            _ => Vec::new(),
        };
        emit(SolvePreparationEvent::Transform {
            transform,
            before: DaeShape::of(input),
            after: output.map(DaeShape::of),
            sources,
            rewritten,
        });
    }
}

/// Compose a transform's rebuild maps (each maps one rebuild's output owners to its
/// input owners, in order) into one map from the final output's owners to the
/// transform's input owners. `None` unless every step resolves and the last map covers
/// every output owner.
fn compose_owner_maps(maps: Vec<Vec<usize>>, output: &dae::Dae) -> Option<Vec<usize>> {
    let last = maps.last()?;
    if last.len() != output.inspect(|view| view.continuous_owner_count()) {
        return None;
    }
    (0..last.len())
        .map(|owner| {
            maps.iter()
                .rev()
                .try_fold(owner, |owner, map| map.get(owner).copied())
        })
        .collect()
}

/// Each continuous owner's first scalar row, in owner order: the start of the rows
/// `continuous_owner_for_scalar_row` maps back to it, so the `k` a structural
/// `EquationRef` names for that owner by construction.
fn first_rows(model: &dae::Dae) -> Vec<Option<usize>> {
    model.inspect(|view| {
        (0..view.continuous_owner_count())
            .map(|owner| {
                view.continuous_owner_scalar_rows(owner)
                    .map(|rows| rows.start)
            })
            .collect()
    })
}

/// The output residuals whose rendered text differs from the input owner each was
/// rebuilt from.
fn rewritten_equations(
    input: &dae::Dae,
    output: &dae::Dae,
    sources: &[usize],
) -> Vec<RewrittenEquation> {
    let render = |model: &dae::Dae| -> Vec<Option<String>> {
        model.inspect(|view| {
            view.continuous_owners()
                .map(|owner| match owner {
                    dae::ContinuousOwnerView::Residual { id, .. } => {
                        rumoca_phase_structural::preparation_trace::render_equation(
                            view,
                            id.index() as usize,
                        )
                    }
                    dae::ContinuousOwnerView::Structured { .. } => None,
                })
                .collect()
        })
    };
    let before = render(input);
    let after = render(output);
    let rows = first_rows(output);
    sources
        .iter()
        .enumerate()
        .filter_map(|(owner, &source_owner)| {
            let after = after.get(owner)?.as_ref()?;
            let before = before.get(source_owner)?.as_ref()?;
            (before != after).then(|| RewrittenEquation {
                owner,
                row: rows.get(owner).copied().flatten(),
                source_owner,
                before: before.clone(),
                after: after.clone(),
            })
        })
        .collect()
}

/// Record one routing decision.
pub(crate) fn route(route: SelectionRoute) {
    if capturing() {
        emit(SolvePreparationEvent::Route(route));
    }
}

/// Record the finished selection, naming its integrated scalars only while a
/// scope is open.
///
/// `None` from `integrated` records nothing: a selection whose names cannot be
/// resolved is not reported as integrating an empty set.
pub(crate) fn selected(integrated: impl FnOnce() -> Option<Vec<String>>, alternate_charts: usize) {
    if capturing()
        && let Some(integrated) = integrated()
    {
        emit(SolvePreparationEvent::Selected {
            integrated,
            alternate_charts,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transform that fails between `begin_transform` and its `transform` record
    /// leaves the owner-map scope open; closing the capture closes it too, so later
    /// uncaptured runs on this thread record nothing.
    #[test]
    fn closing_the_capture_closes_a_transforms_owner_maps() {
        start_capture();
        begin_transform();
        // The transform returned an error here, so `transform` never ran.
        let _ = take_capture();
        assert_eq!(
            rumoca_phase_structural::preparation_trace::take_owner_maps(),
            None,
            "no owner-map scope outlives the capture"
        );
    }

    /// **A panic inside a scope leaves no scope open**, neither the capture nor the
    /// owner-map scope a transform opened before it failed.
    #[test]
    fn a_panic_inside_a_scope_closes_it() {
        let unwound = std::panic::catch_unwind(|| {
            capture(|| {
                begin_transform();
                route(SelectionRoute::ReducerAccepted);
                panic!("the transform failed inside the scope");
            })
        });
        assert!(unwound.is_err());
        assert!(!capturing(), "the scope outlived the panic");
        assert_eq!(
            rumoca_phase_structural::preparation_trace::take_owner_maps(),
            None,
            "the owner-map scope outlived the panic"
        );
        route(SelectionRoute::ReducerAccepted);
        assert!(take_capture().is_empty());
    }

    #[test]
    fn a_closed_scope_records_nothing() {
        assert!(take_capture().is_empty());
        route(SelectionRoute::ReducerAccepted);
        assert!(take_capture().is_empty());
    }

    /// `i in 1:upper`, one binder.
    fn one_to(upper: i64) -> rumoca_core::StructuredIndexDomain {
        let binder = rumoca_core::StructuredIndexBinder {
            provenance: rumoca_core::IndexBinderProvenance::Generated,
            id: 0,
            display_name: "i".to_owned(),
            lower: 1,
            upper,
            step: 1,
        };
        rumoca_core::StructuredIndexDomain {
            binders: vec![binder],
        }
    }

    /// **An owner's row is where its rows start, and a family moves every later one.**
    /// `0 = 0`, an empty family, a family of three rows, `0 = 0`: the last residual is
    /// owner 3 but row 4, and the empty family shares its start with the family after it.
    #[test]
    fn each_owners_first_row_counts_the_rows_before_it() {
        use rumoca_core::{ComprehensionScalarView, SourceMap, Span};
        let mut sources = SourceMap::new();
        let file = sources.add("rows.mo", "equation 0 = 0;");
        let at = dae::DaeProvenance::source(Span::from_offsets(file, 9, 14)).unwrap();
        let model = dae::Dae::construct(sources, |model| {
            let zero = model.expressions(|expressions| {
                expressions.at(at).literal(dae::DaeLiteral::Real(0.0))
            })?;
            let empty = model.domains(|domains| domains.structured(one_to(0), at))?;
            let three = model.domains(|domains| domains.structured(one_to(3), at))?;
            model.continuous(|equations| {
                let view = ComprehensionScalarView::BinderSubstitution;
                equations.value_equation(at, zero)?;
                equations.structured_family(at, empty, view, |family| family.body(zero))?;
                equations.structured_family(at, three, view, |family| family.body(zero))?;
                equations.value_equation(at, zero)?;
                Ok(())
            })
        })
        .unwrap();
        assert_eq!(first_rows(&model), [Some(0), Some(1), Some(1), Some(4)]);
    }

    #[test]
    fn take_drains_and_closes_the_scope() {
        start_capture();
        route(SelectionRoute::ReducerAccepted);
        assert_eq!(
            take_capture(),
            vec![SolvePreparationEvent::Route(
                SelectionRoute::ReducerAccepted
            )]
        );
        assert!(!capturing());
    }
}
