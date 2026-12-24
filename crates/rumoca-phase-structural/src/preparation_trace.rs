//! Observation of structural preparation **as it runs inside a real solve**.
//!
//! Additive and observation-only: nothing here changes what preparation
//! computes. When no scope is open the cost is one thread-local read per
//! structural analysis and per reduction event.
//!
//! # Why this exists beside `inspect_prepare_for_solve`
//!
//! [`crate::inspect_prepare_for_solve`] and [`crate::inspect_structural_report`]
//! observe a call **the caller makes itself**. That answers "what would
//! preparation do to this DAE", but the solve path does not prepare the DAE it
//! is handed: `rumoca-phase-solve` first folds evaluable parameters, inlines
//! annotated calls, quotients aliases and folds constants, and then prepares
//! the result — and it analyses the system again for every reduction round,
//! alternate chart, loop-guard rebuild and formal quotient. A tool that calls
//! the inspect functions on the untransformed DAE therefore shows a different
//! execution from the one that produced the simulation, and for a model the
//! transforms change it can show different numbers.
//!
//! An opt-in thread-local buffer, in the shape `rumoca-phase-flatten`'s
//! connection trace already uses, lets a tool wrapping the real solve entry
//! observe **the preparation that actually happened**: every structural
//! analysis it ran, labelled by why, and every reduction record, in execution
//! order. No signature on the solve path moves and no second run exists — the
//! analyses below are the ones whose results preparation went on to use.
//!
//! # Fidelity
//!
//! A captured analysis runs the same `sort_from_incidence_with_observer` body
//! the uncaptured one does, with a recorder in place of the no-op observer;
//! the crate's structural seam already guarantees those are one execution.
//! Reduction records come from the same `record_of` conversion
//! [`crate::inspect_prepare_for_solve`] uses.
//!
//! Debug-build self-checks (`candidate_choice::check_deferred` and its holonomic
//! twin) re-attempt candidates to verify a bound. They are not decisions the
//! run makes and do not exist in release builds, so they are not recorded.
//!
//! # Cost
//!
//! A scope should wrap **one model's** preparation; [`take_capture`] both
//! drains and closes it.
//!
//! **Step traces dominate the cost, and the caller chooses which to keep**
//! ([`StepCapture`]). Every recorded step snapshots the algorithm's state
//! (a matching step the whole `match_eq` array), and one preparation can run
//! many analyses: index reduction analyses each candidate system it tries. One
//! MSL transformer model (`Modelica.Electrical.Machines.BasicMachines.Transformers.Dy.Dy01`)
//! ran 145 analyses, about 3,300 matching steps each over 365 rows, so keeping
//! every step took its preparation from 0.8 GB to 3.2 GB; another model passed
//! 10 GB. [`start_capture`] keeps every step, as it always has;
//! [`start_capture_with`] keeps steps only where a caller will read them. The
//! outcomes, incidences and reduction records are kept either way.
//!
//! # Scopes close
//!
//! [`capture`] and [`capture_with`] run a closure inside a scope and close it
//! however the closure ends, panics included, so a failed run cannot leave this
//! thread recording into every later one. Prefer them to the bare
//! [`start_capture`] / [`take_capture`] pair.

use std::cell::RefCell;

use rumoca_ir_dae as dae;

use crate::{
    AliasQuotientReport, AliasQuotientScope, EquationRef, Incidence, ReductionRecord, SortedDae,
    StructuralError, StructuralReport, StructuralTrace,
};

/// Why preparation ran one structural analysis.
///
/// Each variant names one call site; together they are every place structural
/// preparation analyses a system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnalysisContext {
    /// The first analysis of the system preparation was given.
    Source,
    /// The first analysis after requested states (`StateSelect`) rebuilt it.
    RequestedStates,
    /// A direct-demotion candidate, tried on the rebuilt system.
    DirectCandidate,
    /// The opening analysis of a holonomic reduction round.
    HolonomicRound,
    /// The same round after tensor derivative aliases were normalized.
    NormalizedTensors,
    /// The base incidence a holonomic pass reuses for its candidates.
    HolonomicPass,
    /// A holonomic candidate, tried on the rebuilt system.
    HolonomicCandidate,
    /// A state candidate built from formal derivatives.
    StateCandidate,
    /// The candidate after `InlineAfterIndexReduction` calls were inlined.
    FormalInlinedCalls,
    /// The candidate after the formal-derivative alias quotient.
    FormalAliasQuotient,
    /// A system after derivative aliases were rewritten.
    DerivativeAliases,
    /// A system after loop-guarded relations gained event owners.
    LoopGuards,
}

/// The incidence one analysis matched over, detached from the system it was
/// built on.
///
/// Labels are this crate's own [`crate::equation_label`] and
/// [`crate::unknown_label`], the strings [`StructuralReport`] uses, so a
/// matching and its incidence correlate by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedIncidence {
    /// Every unknown, in column order.
    pub unknowns: Vec<String>,
    /// Every scalar row, in row order.
    pub rows: Vec<CapturedIncidenceRow>,
}

/// One scalar row of a [`CapturedIncidence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedIncidenceRow {
    /// The bare equation reference, `f_x[i]`.
    pub id: String,
    /// [`crate::equation_label`] of the row.
    pub label: String,
    /// The installed renderer's text for the equation that owns this row, if one is
    /// installed: [`set_equation_renderer`]'s for a residual equation,
    /// [`set_family_renderer`]'s for a structured family.
    pub text: Option<String>,
    /// Column indices of the unknowns this row mentions, ascending.
    pub unknowns: Vec<usize>,
    /// The ordinal, in `continuous_owners()` order, of the residual equation or
    /// structured family that owns this row in the analysed system. A row is not an
    /// owner: a structured family owns several rows (a residual equation is one
    /// scalar row), so `id`'s number is an owner ordinal only while every earlier
    /// owner owns one row. The
    /// analysed system is rebuilt during preparation and gone afterwards, so this is
    /// the only place the mapping can be read. `None` if the row resolves to no owner.
    pub owner: Option<usize>,
}

/// Which chart of a state selection a formal-derivative alias quotient prepared.
///
/// State selection prepares its primary chart and, beside it, any alternate
/// charts a chart exchange may switch to, and the formal quotient runs on each,
/// so one preparation can record several `FormalDerivatives` quotients. This
/// names the one each run belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormalChart {
    /// The primary chart of the preparation it belongs to: the system that
    /// preparation hands on to be integrated. A preparation can be superseded:
    /// state selection under input derivatives runs a second one on a trimmed
    /// system, and only the last preparation's primary chart is integrated.
    Primary,
    /// The alternate chart at this position of the selection's alternates,
    /// prepared beside the primary.
    Alternate(usize),
}

/// One observed step of structural preparation.
#[derive(Debug)]
#[non_exhaustive]
pub enum PreparationEvent {
    /// One structural analysis — matching, BLT and tearing — and its result.
    StructuralAnalysis {
        /// Which analysis of the preparation this was.
        context: AnalysisContext,
        /// The incidence the analysis matched over; `None` when building it
        /// failed, which is then the analysis's error.
        incidence: Option<CapturedIncidence>,
        /// The report on success; the analysis's own error otherwise.
        outcome: Result<StructuralReport, StructuralError>,
        /// Every matching, Tarjan and tearing step this analysis took, or
        /// `None` when the scope's [`StepCapture`] did not keep this context's
        /// steps. `None` is never "took no steps": that is an empty trace.
        trace: Option<StructuralTrace>,
    },
    /// One reduction record, exactly as [`crate::inspect_prepare_for_solve`]
    /// reports it.
    Reduction(ReductionRecord),
    /// An alias quotient ran: the classes it found, quotiented and unchanged.
    AliasQuotient {
        /// `Source` before state selection, `FormalDerivatives` after it.
        scope: AliasQuotientScope,
        /// Every class the quotient considered: those it collapsed, and those it
        /// left unchanged with the reason. Read from the plan the quotient applied.
        report: AliasQuotientReport,
        /// The state-selection chart this quotient prepared, when its caller named
        /// one ([`preparing_chart`]); `None` for the `Source` quotient and for a
        /// formal quotient run outside a named chart.
        chart: Option<FormalChart>,
    },
}

thread_local! {
    /// Ambient capture buffer: `Some` while a capture scope is open.
    static CAPTURE: RefCell<Option<Vec<PreparationEvent>>> = const { RefCell::new(None) };
}

/// Renders one continuous equation of the system being analysed.
pub type EquationRenderer = Box<dyn Fn(dae::DaeView<'_>, usize) -> Option<String>>;

thread_local! {
    /// Optional renderer for captured incidence rows.
    static RENDERER: RefCell<Option<EquationRenderer>> = const { RefCell::new(None) };
}

/// Which analyses of a scope keep their matching, Tarjan and tearing steps.
///
/// Everything else an analysis reports (context, incidence, outcome) and every
/// reduction record and alias quotient is kept whatever this says. See the
/// module's *Cost* section for why the steps are the part worth choosing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepCapture {
    /// Every analysis keeps its steps.
    #[default]
    All,
    /// Only analyses run under one of these contexts keep their steps.
    Only(Vec<AnalysisContext>),
    /// No analysis keeps its steps.
    None,
}

impl StepCapture {
    /// Does an analysis under `context` keep its steps?
    pub fn keeps(&self, context: AnalysisContext) -> bool {
        match self {
            StepCapture::All => true,
            StepCapture::Only(contexts) => contexts.contains(&context),
            StepCapture::None => false,
        }
    }
}

thread_local! {
    /// The open scope's step policy; [`StepCapture::All`] when none is open.
    static STEPS: RefCell<StepCapture> = const { RefCell::new(StepCapture::All) };
}

/// **Begin capturing structural preparation on this thread**, keeping every
/// analysis's steps. Nothing is recorded until this is called; a scope already
/// open is restarted empty.
pub fn start_capture() {
    start_capture_with(StepCapture::All);
}

/// [`start_capture`], keeping steps only as `steps` says.
///
/// An analysis whose steps are not kept runs the same analysis with a recorder
/// that stores nothing, so the outcome is unchanged; its event carries
/// `trace: None`, and a live listener hears its [`LiveStep::AnalysisBegin`]
/// but none of its steps.
pub fn start_capture_with(steps: StepCapture) {
    STEPS.with(|slot| *slot.borrow_mut() = steps);
    CAPTURE.with(|capture| *capture.borrow_mut() = Some(Vec::new()));
}

/// **Run `run` inside a capture scope keeping every analysis's steps**, and
/// return its result with what the scope recorded. See [`capture_with`].
pub fn capture<R>(run: impl FnOnce() -> R) -> (R, Vec<PreparationEvent>) {
    capture_with(StepCapture::All, run)
}

/// **Run `run` inside a capture scope keeping steps as `steps` says**, and
/// return its result with what the scope recorded.
///
/// The scope closes however `run` ends: if it panics, the scope is closed while
/// the panic unwinds, so no later run on this thread is recorded into an
/// abandoned buffer. Scopes do not nest: a scope already open is restarted
/// empty, as [`start_capture_with`] does, and is closed on return.
pub fn capture_with<R>(steps: StepCapture, run: impl FnOnce() -> R) -> (R, Vec<PreparationEvent>) {
    /// Closes the scope when dropped by an unwinding panic.
    struct CloseOnUnwind;
    impl Drop for CloseOnUnwind {
        fn drop(&mut self) {
            let _ = take_capture();
        }
    }
    start_capture_with(steps);
    let close = CloseOnUnwind;
    let result = run();
    std::mem::forget(close);
    (result, take_capture())
}

thread_local! {
    /// The chart a formal quotient run now prepares, named by [`preparing_chart`].
    static CHART: std::cell::Cell<Option<FormalChart>> = const { std::cell::Cell::new(None) };
}

/// **Run `run` as the preparation of state-selection chart `chart`**: a
/// formal-derivative alias quotient recorded inside it carries
/// `chart: Some(chart)`.
///
/// Only the label of recorded events changes; `run` computes exactly what it
/// would otherwise. The previous label is restored however `run` ends.
pub fn preparing_chart<R>(chart: FormalChart, run: impl FnOnce() -> R) -> R {
    /// Restores the label in force before this call.
    struct Restore(Option<FormalChart>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CHART.with(|slot| slot.set(self.0));
        }
    }
    let _restore = Restore(CHART.with(|slot| slot.replace(Some(chart))));
    run()
}

/// Record one applied alias quotient, labelled with the chart it prepared when
/// it is a formal quotient run under [`preparing_chart`].
pub(crate) fn emit_alias_quotient(scope: AliasQuotientScope, report: AliasQuotientReport) {
    let chart = match scope {
        AliasQuotientScope::FormalDerivatives => CHART.with(std::cell::Cell::get),
        AliasQuotientScope::Source => None,
    };
    emit(PreparationEvent::AliasQuotient {
        scope,
        report,
        chart,
    });
}

/// Does the open scope keep the steps of an analysis under `context`?
pub(crate) fn keeps_steps(context: AnalysisContext) -> bool {
    capturing() && STEPS.with(|slot| slot.borrow().keeps(context))
}

/// Install (or with `None`, remove) a renderer for captured incidence rows.
///
/// This crate renders no equations: the systems preparation analyses are
/// rebuilt DAEs that exist only during the run, so a tool wanting their text
/// must render them while they exist. The renderer is called with the analysed
/// system's view and a continuous-equation index, only while a scope is open,
/// and its result is stored as [`CapturedIncidenceRow::text`]. It observes and
/// cannot change the analysis.
pub fn set_equation_renderer(renderer: Option<EquationRenderer>) {
    RENDERER.with(|slot| *slot.borrow_mut() = renderer);
}

/// Renders one structured equation family of the system being analysed.
pub type FamilyRenderer =
    Box<dyn for<'dae> Fn(dae::DaeView<'dae>, dae::StructuredFamilyView<'dae>) -> Option<String>>;

thread_local! {
    /// Optional renderer for captured incidence rows a structured family owns.
    static FAMILY_RENDERER: RefCell<Option<FamilyRenderer>> = const { RefCell::new(None) };
}

/// Install (or with `None`, remove) a renderer for the incidence rows a structured
/// family owns.
///
/// The companion of [`set_equation_renderer`], for the owners it cannot reach: a
/// family has no continuous-equation index. Called with the analysed system's view
/// and the family, under the same terms; its result is stored as
/// [`CapturedIncidenceRow::text`] for each of the family's rows.
pub fn set_family_renderer(renderer: Option<FamilyRenderer>) {
    FAMILY_RENDERER.with(|slot| *slot.borrow_mut() = renderer);
}

/// Render one continuous equation of `view` with the installed renderer, if one is
/// installed (see [`set_equation_renderer`]). For a trace elsewhere in the pipeline that
/// records equations as text the same way the incidence rows do.
pub fn render_equation(view: dae::DaeView<'_>, index: usize) -> Option<String> {
    RENDERER.with(|renderer| {
        renderer
            .borrow()
            .as_ref()
            .and_then(|render| render(view, index))
    })
}

thread_local! {
    /// Owner maps of the DAE rebuilds since [`start_owner_maps`]: `Some` while open.
    static OWNER_MAPS: RefCell<Option<Vec<Vec<usize>>>> = const { RefCell::new(None) };
}

/// **Begin recording which source equation owner each rebuilt owner came from.**
///
/// A transform that rewrites a DAE (the alias quotient, constant folding, …) rebuilds
/// it, copying each continuous equation owner of the source onto the new system with
/// its expressions rewritten. While this scope is open, each rebuild records, for every
/// owner it emits in order, the ordinal of the source owner it was copied from — so an
/// observer can pair a rewritten equation with the one it rewrote without assuming the
/// order is kept. Today's rebuilds emit one owner per source owner, in order, so each map
/// is the identity; it is recorded so the pairing stays correct if a rebuild ever drops or
/// reorders owners. One map per rebuild, in order; [`take_owner_maps`] drains and closes.
pub fn start_owner_maps() {
    OWNER_MAPS.with(|maps| *maps.borrow_mut() = Some(Vec::new()));
}

/// Take the owner maps recorded since [`start_owner_maps`] and close the scope. `None`
/// when no scope was open.
pub fn take_owner_maps() -> Option<Vec<Vec<usize>>> {
    OWNER_MAPS.with(|maps| maps.borrow_mut().take())
}

/// A rebuild is starting: open its map.
pub(crate) fn owner_map_begin() {
    OWNER_MAPS.with(|maps| {
        if let Some(maps) = maps.borrow_mut().as_mut() {
            maps.push(Vec::new());
        }
    });
}

/// The rebuild just emitted an owner copied from source owner `ordinal`.
pub(crate) fn owner_rebuilt(ordinal: usize) {
    OWNER_MAPS.with(|maps| {
        if let Some(map) = maps.borrow_mut().as_mut().and_then(|maps| maps.last_mut()) {
            map.push(ordinal);
        }
    });
}

/// Take the captured events and close the scope.
///
/// Returns empty if no scope was open, which is the honest answer: nothing was
/// requested, so nothing was recorded.
pub fn take_capture() -> Vec<PreparationEvent> {
    STEPS.with(|slot| *slot.borrow_mut() = StepCapture::All);
    CAPTURE
        .with(|capture| capture.borrow_mut().take())
        .unwrap_or_default()
}

/// Whether a scope is open, so a caller can skip building a record nobody
/// will read.
pub(crate) fn capturing() -> bool {
    CAPTURE.with(|capture| capture.borrow().is_some())
}

/// One step of preparation, handed to a live listener the moment it happens.
///
/// The captured [`PreparationEvent`]s arrive only when each analysis has
/// finished. A tool *watching* the run — paused at a breakpoint inside
/// matching, say — needs each step as it is taken, so this carries the same
/// records one at a time, with the boundaries that tell analyses apart.
#[derive(Debug)]
#[non_exhaustive]
pub enum LiveStep<'a> {
    /// An analysis is starting; every [`LiveStep::Analysis`] until the next
    /// `AnalysisBegin` belongs to it.
    AnalysisBegin(AnalysisContext),
    /// One matching, Tarjan or tearing step of the current analysis.
    Analysis {
        context: AnalysisContext,
        record: &'a crate::StructuralRecord,
    },
    /// One reduction record, the same one the capture keeps.
    Reduction(&'a ReductionRecord),
}

/// Receives [`LiveStep`]s; see [`set_live_listener`].
pub type LiveListener = Box<dyn FnMut(LiveStep<'_>)>;

thread_local! {
    /// Optional live listener. Its callers in the analyses notify only while a
    /// capture scope is open; `notify` itself does not check.
    static LIVE: RefCell<Option<LiveListener>> = const { RefCell::new(None) };
}

/// Install (or with `None`, remove) a listener that receives every step of
/// preparation **as it happens**, on this thread.
///
/// It is called only while a capture scope is open ([`start_capture`]), because
/// the steps it receives are the ones the capture records: the listener sees
/// the run the capture describes, one step at a time, and cannot change it. It
/// hears every analysis begin, and the steps only of analyses whose steps the
/// scope keeps ([`StepCapture`]).
pub fn set_live_listener(listener: Option<LiveListener>) {
    LIVE.with(|slot| *slot.borrow_mut() = listener);
}

/// Hand one step to the live listener, if one is installed.
///
/// The listener is taken out of its slot for the call and put back afterwards,
/// so a listener that itself reaches this module cannot alias the slot. One
/// that installs a different listener from inside the call keeps the new one;
/// removing a listener is done from outside, between steps.
fn notify(step: LiveStep<'_>) {
    let Some(mut listener) = LIVE.with(|slot| slot.borrow_mut().take()) else {
        return;
    };
    listener(step);
    LIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(listener);
        }
    });
}

pub(crate) fn notify_begin(context: AnalysisContext) {
    notify(LiveStep::AnalysisBegin(context));
}

pub(crate) fn notify_step(context: AnalysisContext, record: &crate::StructuralRecord) {
    notify(LiveStep::Analysis { context, record });
}

/// Append one event if a scope is open.
pub(crate) fn emit(event: PreparationEvent) {
    if let PreparationEvent::Reduction(record) = &event
        && capturing()
    {
        notify(LiveStep::Reduction(record));
    }
    CAPTURE.with(|capture| {
        if let Some(events) = capture.borrow_mut().as_mut() {
            events.push(event);
        }
    });
}

/// Record one finished analysis, rendering its report and incidence against
/// `view` while the sorted result is still branded to it.
pub(crate) fn emit_analysis<'dae>(
    context: AnalysisContext,
    view: dae::DaeView<'dae>,
    incidence: &Incidence<'dae>,
    sorted: &Result<SortedDae<'dae>, StructuralError>,
    trace: Option<StructuralTrace>,
) {
    let outcome = match sorted {
        Ok(sorted) => Ok(crate::structural_report_from_sorted(view, sorted)),
        Err(error) => Err(error.clone()),
    };
    emit(PreparationEvent::StructuralAnalysis {
        context,
        incidence: Some(capture_incidence(view, incidence)),
        outcome,
        trace,
    });
}

/// Record an analysis whose incidence could not be built.
pub(crate) fn emit_failed_incidence(context: AnalysisContext, error: &StructuralError) {
    emit(PreparationEvent::StructuralAnalysis {
        context,
        incidence: None,
        outcome: Err(error.clone()),
        // No analysis ran, so a kept trace is empty; an unkept one is `None`.
        trace: keeps_steps(context).then(StructuralTrace::default),
    });
}

/// Render the equation owning incidence row `equation` with the installed renderers.
///
/// An [`EquationRef`] is a scalar row and the equation renderer takes a
/// continuous-equation index (see [`set_equation_renderer`]): the two differ once a
/// structured family owns several rows. So the row is
/// resolved to its owner first, as [`crate::equation_label`] does. A family has no
/// continuous-equation index; it goes to the family renderer
/// ([`set_family_renderer`]), and is not rendered when none is installed.
fn render_row(view: dae::DaeView<'_>, equation: &EquationRef) -> Option<String> {
    match view.continuous_owner_for_scalar_row(equation.0)? {
        dae::ContinuousOwnerView::Residual { id, .. } => render_equation(view, id.index() as usize),
        dae::ContinuousOwnerView::Structured { family, .. } => FAMILY_RENDERER.with(|renderer| {
            renderer
                .borrow()
                .as_ref()
                .and_then(|render| render(view, family))
        }),
    }
}

/// An incidence as the trace records it: owned rows, labelled and rendered by the
/// installed renderers. Public so an observer can record an incidence it built
/// itself (a projection of a prepared system) in exactly the form a captured analysis
/// carries, rather than through a second writer that could drift from this one.
pub fn capture_incidence<'dae>(
    view: dae::DaeView<'dae>,
    incidence: &Incidence<'dae>,
) -> CapturedIncidence {
    let rows = incidence
        .eq_unknowns
        .iter()
        .zip(&incidence.equation_refs)
        .map(|(columns, equation)| {
            let mut unknowns = columns.to_vec();
            unknowns.sort_unstable();
            CapturedIncidenceRow {
                id: equation.to_string(),
                label: crate::equation_label(view, equation),
                text: render_row(view, equation),
                unknowns,
                // Rumoca's own row → owner mapping, as an ordinal among
                // `continuous_owners()`.
                owner: view.continuous_owner_index_for_scalar_row(equation.0),
            }
        })
        .collect();
    CapturedIncidence {
        unknowns: incidence
            .unknowns
            .iter()
            .map(|unknown| crate::unknown_label(view, *unknown))
            .collect(),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_quotient() -> PreparationEvent {
        PreparationEvent::AliasQuotient {
            scope: AliasQuotientScope::Source,
            report: AliasQuotientReport::default(),
            chart: None,
        }
    }

    /// **A panic inside a scope leaves no scope open**: the scope closes while the
    /// panic unwinds, and with it the step policy, so nothing later on this
    /// thread is recorded.
    #[test]
    fn a_panic_inside_a_scope_closes_it() {
        let unwound = std::panic::catch_unwind(|| {
            capture_with(StepCapture::None, || {
                emit(empty_quotient());
                panic!("the run failed inside the scope");
            })
        });
        assert!(unwound.is_err());
        assert!(!capturing(), "the scope outlived the panic");
        assert!(
            step_policy_is_default(),
            "the step policy outlived the panic"
        );
        emit(empty_quotient());
        assert!(take_capture().is_empty());
    }

    fn step_policy_is_default() -> bool {
        STEPS.with(|slot| *slot.borrow() == StepCapture::All)
    }

    #[test]
    fn a_scope_returns_the_result_and_what_it_recorded() {
        let (result, events) = capture(|| {
            emit(empty_quotient());
            7
        });
        assert_eq!((result, events.len()), (7, 1));
        assert!(!capturing());
    }

    /// A formal quotient is labelled with the chart named around it, and the label
    /// ends with the call, panics included; a `Source` quotient is never labelled.
    #[test]
    fn a_formal_quotient_carries_the_chart_named_around_it() {
        let chart_of = |event: &PreparationEvent| match event {
            PreparationEvent::AliasQuotient { chart, .. } => *chart,
            other => panic!("expected an alias quotient, got {other:?}"),
        };
        let formal = AliasQuotientScope::FormalDerivatives;
        let ((), events) = capture(|| {
            preparing_chart(FormalChart::Alternate(0), || {
                emit_alias_quotient(formal, AliasQuotientReport::default());
                emit_alias_quotient(AliasQuotientScope::Source, AliasQuotientReport::default());
            });
            preparing_chart(FormalChart::Primary, || {
                emit_alias_quotient(formal, AliasQuotientReport::default());
            });
            emit_alias_quotient(formal, AliasQuotientReport::default());
            let _ = std::panic::catch_unwind(|| {
                preparing_chart(FormalChart::Primary, || panic!("inside a chart"))
            });
            emit_alias_quotient(formal, AliasQuotientReport::default());
        });
        assert_eq!(
            events.iter().map(chart_of).collect::<Vec<_>>(),
            [
                Some(FormalChart::Alternate(0)),
                None,
                Some(FormalChart::Primary),
                None,
                None
            ]
        );
    }

    #[test]
    fn a_closed_scope_records_nothing_and_take_reports_empty() {
        assert!(take_capture().is_empty());
        emit(empty_quotient());
        assert!(
            take_capture().is_empty(),
            "an event emitted with no scope open was kept"
        );
    }

    #[test]
    fn the_live_listener_hears_each_step_and_stays_installed() {
        use std::rc::Rc;
        let heard = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&heard);
        set_live_listener(Some(Box::new(move |step| {
            if let LiveStep::AnalysisBegin(context) = step {
                sink.borrow_mut().push(context);
            }
        })));
        notify_begin(AnalysisContext::Source);
        notify_begin(AnalysisContext::DirectCandidate);
        set_live_listener(None);
        notify_begin(AnalysisContext::Source);
        assert_eq!(
            *heard.borrow(),
            vec![AnalysisContext::Source, AnalysisContext::DirectCandidate],
            "the listener must hear both steps, stay installed between them, and \
             hear nothing once removed",
        );
    }

    #[test]
    fn take_drains_and_closes_the_scope() {
        start_capture();
        emit(empty_quotient());
        assert_eq!(take_capture().len(), 1);
        assert!(!capturing(), "take_capture must close the scope");
        assert!(take_capture().is_empty());
    }

    #[test]
    fn a_step_policy_keeps_only_the_contexts_it_names_and_ends_with_its_scope() {
        assert!(
            !keeps_steps(AnalysisContext::Source),
            "no scope keeps nothing"
        );
        start_capture_with(StepCapture::Only(vec![AnalysisContext::Source]));
        assert!(keeps_steps(AnalysisContext::Source));
        assert!(!keeps_steps(AnalysisContext::HolonomicCandidate));
        let _ = take_capture();
        start_capture();
        assert!(
            keeps_steps(AnalysisContext::HolonomicCandidate),
            "a policy must not outlive the scope it was given for",
        );
        let _ = take_capture();
        start_capture_with(StepCapture::None);
        assert!(!keeps_steps(AnalysisContext::Source));
        let _ = take_capture();
    }

    /// `0 = 0`, then a family of three rows, then `0 = 0`: five scalar rows, three
    /// owners.
    fn residual_family_residual() -> dae::Dae {
        use rumoca_core::{ComprehensionScalarView, SourceMap, Span};
        let binder = rumoca_core::StructuredIndexBinder {
            provenance: rumoca_core::IndexBinderProvenance::Generated,
            id: 0,
            display_name: "i".to_owned(),
            lower: 1,
            upper: 3,
            step: 1,
        };
        let one_to_three = rumoca_core::StructuredIndexDomain {
            binders: vec![binder],
        };
        let mut sources = SourceMap::new();
        let file = sources.add("rows.mo", "equation 0 = 0;");
        let at = dae::DaeProvenance::source(Span::from_offsets(file, 9, 14)).unwrap();
        dae::Dae::construct(sources, |model| {
            let zero = model.expressions(|expressions| {
                expressions.at(at).literal(dae::DaeLiteral::Real(0.0))
            })?;
            let domain = model.domains(|domains| domains.structured(one_to_three, at))?;
            model.continuous(|equations| {
                let view = ComprehensionScalarView::BinderSubstitution;
                equations.value_equation(at, zero)?;
                equations.structured_family(at, domain, view, |family| family.body(zero))?;
                equations.value_equation(at, zero)?;
                Ok(())
            })
        })
        .unwrap()
    }

    /// **Each row is rendered through its owner**: a row after a family is its
    /// residual's, not the equation with the row's number, and a family's rows are
    /// the family renderer's, or nothing when none is installed.
    #[test]
    fn a_row_is_rendered_by_the_renderer_of_its_owner() {
        let model = residual_family_residual();
        let rows = |model: &dae::Dae| -> Vec<Option<String>> {
            model.inspect(|view| {
                (0..6)
                    .map(|row| render_row(view, &EquationRef(row)))
                    .collect()
            })
        };
        set_equation_renderer(Some(Box::new(|_, index| Some(format!("equation {index}")))));
        let without_families = rows(&model);
        set_family_renderer(Some(Box::new(|_, family| {
            Some(format!("family of {}", family.scalar_rows()))
        })));
        let with_families = rows(&model);
        set_family_renderer(None);
        set_equation_renderer(None);
        let equation = |index: usize| Some(format!("equation {index}"));
        let family = Some("family of 3".to_owned());
        assert_eq!(
            with_families,
            [
                equation(0),
                family.clone(),
                family.clone(),
                family,
                equation(1),
                None
            ],
            "row 5 is past the last row"
        );
        assert_eq!(
            without_families,
            [equation(0), None, None, None, equation(1), None]
        );
    }
}
