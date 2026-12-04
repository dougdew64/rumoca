//! Observation hooks for DAE construction: which input produced which DAE equations.
//!
//! Additive and observation-only: nothing here changes what the phase computes. When no
//! scope is open the cost is one thread-local read per lowered input.
//!
//! # What the steps are for
//!
//! DAE construction turns the flat model's equations into the DAE's equation systems,
//! and the DAE records where each of its equations came from in the source (its
//! provenance) but not **which flat equation** it was made from. Usually the relation is
//! plain — one flat row, one continuous residual — and the interesting cases are exactly
//! the ones where it is not: a run of rows folded into one structured family, a row sent
//! to the discrete system, an equation made from a variable's binding, rows set aside as
//! clock equations or derived-parameter definitions. A tool that wanted to show the
//! transformation could only infer the relation from order and spans, and an inference is
//! wrong precisely where the transformation is worth seeing.
//!
//! So each lowered input — a flat equation row, a structured family, a binding — records
//! the equation counts before and after it ([`rumoca_ir_dae::EquationCounts`]). The
//! difference is **measured, not predicted**: the DAE operations an input owns are the
//! range it added, whatever path inside the lowering produced them. Rows set aside before
//! lowering are recorded with their reason.
//!
//! # Why ambient state
//!
//! As with `rumoca_phase_flatten::connections::trace`: these inputs are lowered deep
//! inside the compile pipeline, a tool driving the session API cannot pass an observer
//! down to them, and re-running the phase with one attached would describe a second
//! execution. A thread-local buffer observes the construction that actually happened.
//!
//! # Cost
//!
//! Nothing when no scope is open. While open, steps accumulate in memory, so a scope
//! should wrap **one model**. [`take_capture`] both drains and closes.

use rumoca_ir_dae::EquationCounts;

/// What one lowered input was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstructionInput {
    /// A row of the flat model's equations (`equations` for the model system,
    /// `initial_equations` for initialization), by index.
    FlatEquation { row: usize },
    /// A structured equation family, covering these flat rows (`None` when the family
    /// cannot say: its row count overflows or its domain is invalid).
    StructuredFamily {
        rows: Option<std::ops::Range<usize>>,
    },
    /// A variable's binding, which construction turns into an equation.
    Binding { variable: String },
}

/// Why a flat row produced no DAE equation of its own in row-by-row lowering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowExclusion {
    /// It belongs to a structured family, lowered as one owner.
    StructuredFamily,
    /// It defines a clock.
    ClockEquation,
    /// It defines a derived parameter.
    DerivedParameter,
    /// It belongs to initialization's own family, discrete or parameter rows.
    InitializationSetAside,
}

/// The route construction's analysis chose for a flat row, which decides which equation
/// system it joins.
///
/// **Recorded beside the measured counts because the counts cannot see everything.** A
/// discrete-value assignment is staged while its row is lowered and installed in the DAE
/// only when construction finishes, so its row's counts do not change; the route says
/// where it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRoute {
    /// A continuous residual equation.
    Continuous,
    /// A discrete Real equation.
    DiscreteReal,
    /// A discrete-value assignment (staged, installed when construction finishes).
    DiscreteValue,
    /// An array equation over discrete-valued elements, one assignment per element.
    DiscreteElements,
    /// A member of an aggregate discrete connection, lowered with its group.
    ConsumedByDiscreteConnection,
    /// A multi-result equation `(a, b, ...) = f(...)`.
    MultiOutput,
    /// A record equation, lowered field by field.
    Record,
    /// An initialization equation.
    Initialization,
}

/// One step of DAE construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstructionStep {
    /// A flat row was set aside before row-by-row lowering.
    RowExcluded {
        row: usize,
        /// Whether the row is one of the flat model's initial equations.
        initialization: bool,
        reason: RowExclusion,
    },
    /// A flat row's route, as construction's analysis chose it.
    RowRouted {
        row: usize,
        /// Whether the row is one of the flat model's initial equations.
        initialization: bool,
        route: RowRoute,
    },
    /// One input was lowered; the counts before and after it, measured.
    Lowered {
        input: ConstructionInput,
        /// Whether it was lowered for the initialization system.
        initialization: bool,
        before: EquationCounts,
        after: EquationCounts,
    },
}

thread_local! {
    /// Ambient capture buffer: `Some` while a capture scope is open.
    static CAPTURE: std::cell::RefCell<Option<Vec<ConstructionStep>>> =
        const { std::cell::RefCell::new(None) };
}

/// **Begin capturing construction steps on this thread.** Nothing is recorded until
/// this is called.
pub fn start_capture() {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
}

/// Take the captured steps and close the scope. Empty if no scope was open.
pub fn take_capture() -> Vec<ConstructionStep> {
    CAPTURE.with(|c| c.borrow_mut().take()).unwrap_or_default()
}

fn capturing() -> bool {
    CAPTURE.with(|c| c.borrow().is_some())
}

fn emit(step: ConstructionStep) {
    CAPTURE.with(|c| {
        if let Some(steps) = c.borrow_mut().as_mut() {
            steps.push(step);
        }
    });
}

/// Record rows set aside before lowering.
pub(crate) fn rows_excluded<'a>(
    rows: impl IntoIterator<Item = &'a usize>,
    initialization: bool,
    reason: RowExclusion,
) {
    if !capturing() {
        return;
    }
    let mut rows: Vec<usize> = rows.into_iter().copied().collect();
    rows.sort_unstable();
    for row in rows {
        emit(ConstructionStep::RowExcluded {
            row,
            initialization,
            reason,
        });
    }
}

/// Record the route a flat row takes.
pub(crate) fn row_routed(row: usize, initialization: bool, route: RowRoute) {
    if capturing() {
        emit(ConstructionStep::RowRouted {
            row,
            initialization,
            route,
        });
    }
}

/// Lower one input, recording the equation counts before and after it.
///
/// `input` is built only while a scope is open, so a closed scope costs one
/// thread-local read and no allocation.
pub(crate) fn lowered<'dae, R>(
    construction: &mut rumoca_ir_dae::DaeConstruction<'dae>,
    initialization: bool,
    input: impl FnOnce() -> ConstructionInput,
    lower: impl FnOnce(&mut rumoca_ir_dae::DaeConstruction<'dae>) -> R,
) -> R {
    if !capturing() {
        return lower(construction);
    }
    let before = construction.equation_counts();
    let result = lower(construction);
    let after = construction.equation_counts();
    emit(ConstructionStep::Lowered {
        input: input(),
        initialization,
        before,
        after,
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_recorded_without_a_scope() {
        rows_excluded(&[1, 2], false, RowExclusion::ClockEquation);
        assert!(take_capture().is_empty());
    }

    #[test]
    fn a_scope_records_exclusions_in_row_order_and_take_closes_it() {
        start_capture();
        rows_excluded(&[5, 3], false, RowExclusion::StructuredFamily);
        let steps = take_capture();
        assert_eq!(
            steps,
            vec![
                ConstructionStep::RowExcluded {
                    row: 3,
                    initialization: false,
                    reason: RowExclusion::StructuredFamily,
                },
                ConstructionStep::RowExcluded {
                    row: 5,
                    initialization: false,
                    reason: RowExclusion::StructuredFamily,
                },
            ]
        );
        rows_excluded(&[1], false, RowExclusion::ClockEquation);
        assert!(take_capture().is_empty(), "take closed the scope");
    }
}
