//! Observation hook for name resolution: which instance a written name denotes.
//!
//! Additive and observation-only: nothing here changes what any phase
//! computes. When no scope is open the cost is one thread-local read per
//! resolved reference.
//!
//! # What it is for
//!
//! A flat model names everything by its full instance path (`R.p.v`), while
//! the source a modeller wrote names it relative to a class (`v` inside
//! `OnePort`, `R.p` in a `connect`). Mapping one onto the other is name
//! resolution, and it is spread over two phases: instantiation resolves
//! component declarations and `connect()` endpoints, and flattening qualifies
//! every reference inside an equation or binding with the prefix of the
//! instance it is flattened under. Neither result records **which written
//! occurrence became which instance path** — the flat model keeps the paths,
//! the source keeps the occurrences, and nothing keeps the pairing.
//!
//! A tool that wants to answer *"where in the source is `R.p.v` mentioned?"*
//! therefore has two options without this module: re-implement resolution
//! (and be wrong wherever it differs from the compiler's), or match text. This
//! module offers a third: the phases report each pairing as they make it.
//!
//! # What is recorded
//!
//! One [`ResolvedReference`] per resolution, carrying the source span of the
//! written occurrence, its [`ReferenceRole`], and the instance path the phase
//! produced. A class declared once and instantiated three times yields three
//! records for the same span — one per instance — because that is what
//! happened: the one written `v` in `OnePort` *is* `R.v`, `L.v` and `C.v`.
//! Records may repeat when a phase resolves the same occurrence twice under
//! the same prefix; a consumer should de-duplicate rather than count them.
//!
//! # Cost
//!
//! Nothing when no scope is open beyond the thread-local read: [`emit`] takes
//! a closure, so the record (and its rendered path) is built only when
//! somebody is listening. While open, records accumulate in memory, so a scope
//! should wrap **one model**, not a library. [`take_capture`] both drains and
//! closes.

use crate::{Location, Span};

/// The span of a dotted name written from `first` to `last` (the locations of
/// its first and last identifiers), or [`Span::DUMMY`] when the two do not lie
/// in one source — which [`emit`] then drops.
pub fn written_span(first: &Location, last: &Location) -> Span {
    if !first.has_source() || first.source != last.source || last.end < first.start {
        return Span::DUMMY;
    }
    Span::from_offsets(first.source, first.start as usize, last.end as usize)
}

/// How a written name took part in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReferenceRole {
    /// The name in a component declaration (`Resistor R(...)` → `R`).
    Declaration,
    /// One endpoint of a `connect(a, b)` statement.
    ConnectEndpoint,
    /// The name a modifier modifies: `R` in `Resistor R(R = 0.5)` is the member
    /// `R.R`.
    ModifierTarget,
    /// A leading part of a written dotted name, naming a component the name
    /// passes through: `R` in `connect(R.p, …)` is component `R`. Its span
    /// runs from the start of the dotted name to the end of that part.
    EnclosingComponent,
    /// A component reference inside an equation, binding, modification or
    /// algorithm, qualified during flattening.
    Expression,
}

/// One written occurrence and the instance path it resolved to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedReference {
    pub role: ReferenceRole,
    /// The written occurrence. For a dotted reference this covers the whole
    /// dotted name as written (`R.p`), not only its first identifier.
    pub span: Span,
    /// The instance path the phase produced, in flat-name spelling
    /// (`R.p`, `R.p.v`, `Modelica.Constants.pi` for an import).
    pub resolved: String,
}

thread_local! {
    /// Ambient capture buffer: `Some` while a capture scope is open.
    static CAPTURE: std::cell::RefCell<Option<Vec<ResolvedReference>>> =
        const { std::cell::RefCell::new(None) };
}

/// **Begin capturing resolved references on this thread.** Nothing is
/// recorded until this is called.
pub fn start_capture() {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
}

/// Take the captured references and close the scope.
///
/// Returns empty if no scope was open: nothing was requested, so nothing was
/// recorded.
pub fn take_capture() -> Vec<ResolvedReference> {
    CAPTURE.with(|c| c.borrow_mut().take()).unwrap_or_default()
}

/// Whether a scope is open, so a caller can skip assembling a record's inputs
/// (a span computed from several tokens, say) when nobody will read it.
pub fn observing() -> bool {
    CAPTURE.with(|c| c.borrow().is_some())
}

/// Record one resolution if a scope is open.
///
/// The record is built by `make` only when a scope is open. Dummy spans are
/// dropped: a reference with no source location has no occurrence to report.
pub fn emit(make: impl FnOnce() -> ResolvedReference) {
    CAPTURE.with(|c| {
        if let Some(buf) = c.borrow_mut().as_mut() {
            let record = make();
            if !record.span.is_dummy() {
                buf.push(record);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BytePos, SourceId};

    fn record(start: usize) -> ResolvedReference {
        ResolvedReference {
            role: ReferenceRole::Expression,
            span: Span {
                source: SourceId(7),
                start: BytePos(start),
                end: BytePos(start + 1),
            },
            resolved: "R.v".to_string(),
        }
    }

    /// **Nothing is recorded, or even built, until a scope is opened** — the
    /// property that keeps an unobserved compile free.
    #[test]
    fn a_closed_scope_records_and_builds_nothing() {
        let mut built = false;
        emit(|| {
            built = true;
            record(1)
        });
        assert!(!built, "the record must not be built when nobody listens");
        assert!(take_capture().is_empty());
        assert!(!observing());
    }

    #[test]
    fn an_open_scope_keeps_records_in_order_and_take_closes_it() {
        start_capture();
        assert!(observing());
        emit(|| record(1));
        emit(|| record(5));
        let got = take_capture();
        assert_eq!(got, vec![record(1), record(5)]);
        assert!(!observing(), "take_capture closes the scope");
        emit(|| record(9));
        assert!(take_capture().is_empty());
    }

    #[test]
    fn a_dummy_span_is_not_an_occurrence() {
        start_capture();
        emit(|| ResolvedReference {
            span: Span::DUMMY,
            ..record(1)
        });
        assert!(take_capture().is_empty());
    }
}
