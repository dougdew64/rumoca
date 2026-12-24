//! **Which sub-view of a stage is showing** — the four selector enums and their
//! display names.
//!
//! Lifted out of `app.rs` on 2026-08-19, the first item-by-item move of
//! `docs/app-split-plan.md` (deleted 2026-12-23, in git history).
//!
//! # Why these twelve items, and not the whole of field group 9
//!
//! **They depend on nothing.** Four plain enums, their small impls, and four pure
//! `fn(enum) -> &'static str` helpers — no `App`, no `Viewport`, no worker. That makes
//! this the one part of the group that can leave without dragging anything behind it,
//! and the right size for the first move under a plan whose previous attempt cut a
//! 530-line span and produced 179 errors.
//!
//! `Viewport` stayed in `app.rs` then, and went with it on 2026-12-11. Since then this
//! file also holds the Structural tab rule and the sub-view labels both windows' tabs
//! use (moved from the egui window's `App` before it was deleted).
//!
//! # The vocabulary is deliberate, not derived
//!
//! The name functions are written out rather than produced from `Debug`, because these
//! strings are read by Claude and appear in `docs/context-assembly.md` — a `#[derive]`
//! rename would silently change the emitted vocabulary. The enums stay display-only.

use crate::worker::StageKind;

/// How to render the Structural / Index-reduction stages: the custom BLT
/// spy-plot, the incidence matrix, the reduction process
/// summary (Index reduction only), or the generic serde tree.
///
/// On the Index Reduction tab, comparative views (SpyPlot, Incidence) render
/// in a Before/After split; Summary, Animate, and Tree are full-width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructuralView {
    Summary,
    SpyPlot,
    Incidence,
    MatchingAnim,
    TarjanAnim,
    /// Replay of tearing an algebraic loop open. Shares this enum (rather than
    /// getting a stage of its own) because tearing is part of what the
    /// Structural stage reports — its output is already in `blocks`.
    TearingAnim,
    Animate,
    Tree,
}

impl StructuralView {
    /// Every variant, so the noun/verb parity test can iterate without naming them.
    ///
    /// **Add new variants here — and forgetting to is loud**, which was not true until
    /// 2026-08-23. This sentence claimed it while nothing checked the roster against the
    /// enum, so a forgotten variant compiled cleanly and was simply never tested:
    /// `every_sub_view_slug_round_trips` iterates this list, so it would have reported
    /// success over eight of nine. `doc_citations::an_all_roster_lists_every_variant_of_its_enum`
    /// is what makes the claim true, and it covers every `ALL` roster in the crate.
    #[cfg(test)]
    pub(crate) const ALL: &'static [StructuralView] = &[
        StructuralView::Summary,
        StructuralView::SpyPlot,
        StructuralView::Incidence,
        StructuralView::MatchingAnim,
        StructuralView::TarjanAnim,
        StructuralView::TearingAnim,
        StructuralView::Animate,
        StructuralView::Tree,
    ];
}

// **`InitView` was deleted 2026-11-04 and Initialization is a tree-only stage.**
//
// It had two variants, `Tree` and `IcPlan`, and `IcPlan` drove the only non-tree
// view the stage had. That view parsed the `ic_plan::IcBlock` solve *sequence*,
// which v0.10.0 does not publish — the initialization re-model replaced it with
// initial-value pins and roles — so `has_ic_plan` read a field nothing writes and
// the sub-tab had stopped being offered.
//
// **The enum went rather than keeping a one-variant version**, which would have
// drawn a selector with one item and, worse, kept Initialization in
// `node_link_check::STAGES_WITH_SUB_VIEWS` (deleted with the labs, 2026-12-23) — making a
// lab's node link into it obliged to name a sub-view that is the stage's only one. `sub_view_name_for`
// returns `None` for it now, which is what it already does for every other
// tree-only stage, and that list's own both-directions test is what forced the
// entry out.

/// Sub-tab selector for the Flatten stage: the readable view (Flatten's own equations
/// beside the tree it is given, `crate::flatten_readable`, the view the compilation report
/// draws), the replay of connection expansion, or the generic serde tree.
///
/// **The equation sheet and source map were Flatten's until 2026-12-04**, and moved to
/// [`DaeView`]: both are built from the typed DAE (`equation_sheet::build`), so under
/// Flatten they showed DAE construction's 97 equations for Drivetrain where Flatten made
/// 94, and sorted variables into states and algebraics, which Flatten never does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FlattenView {
    /// The equations Flatten made beside the tree it is given, the report's Flatten view
    /// (added 2026-12-04 for parity; the default, as it is the report's first sight). It
    /// was `Source`, with the model's source as a column, until the left-hand source took
    /// that job the same day.
    #[default]
    FlatEquations,
    /// Replay of connection expansion (MLS §9) — where most of a flat model's
    /// equations come from.
    Connections,
    Tree,
}

impl FlattenView {
    /// Every variant — see `StructuralView::ALL`.
    #[cfg(test)]
    pub(crate) const ALL: &'static [FlattenView] = &[
        FlattenView::FlatEquations,
        FlattenView::Connections,
        FlattenView::Tree,
    ];
}

/// Sub-tab selector for the DAE stage: the readable equation sheet, or the generic serde
/// tree. The sheet is `equation_sheet::EquationSheet`, built from the typed DAE, so this is
/// the stage it describes (it sat under Flatten until 2026-12-04; see [`FlattenView`]).
///
/// **There was a `SourceMap` beside it** — a second copy of the source next to the
/// sheet. It went the same day (Doug's "one source view"): the left-hand source links its
/// lines to the sheet instead (in the egui window then, `App::source_line_links`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaeView {
    Equations,
    Tree,
}

impl DaeView {
    /// Every variant — see `StructuralView::ALL`.
    #[cfg(test)]
    pub(crate) const ALL: &'static [DaeView] = &[DaeView::Equations, DaeView::Tree];
}

pub(crate) fn dae_view_name(v: DaeView) -> &'static str {
    match v {
        DaeView::Equations => "EquationSheet",
        DaeView::Tree => "Tree",
    }
}

/// Sub-tab selector for the Events stage: the IR tree, or a replay of `pre()`
/// lowering — where the `__pre__.x` slots the Events IR references get made.
///
/// Events hosts that replay even though the pass belongs to DAE construction:
/// the slots exist *because* of `when` equations, and this is the stage that
/// shows them. A separate `StageKind` would have to be wired into every
/// per-stage system (tabs, diffs, stage files, capture, notebook) to say
/// something that belongs beside what is already here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EventsView {
    #[default]
    Tree,
    PreLowering,
}

impl EventsView {
    /// Every variant — see `StructuralView::ALL`.
    #[cfg(test)]
    pub(crate) const ALL: &'static [EventsView] = &[EventsView::Tree, EventsView::PreLowering];
}

pub(crate) fn events_view_name(v: EventsView) -> &'static str {
    match v {
        EventsView::Tree => "Tree",
        EventsView::PreLowering => "PreLowering",
    }
}

/// Sub-tab selector for the Instantiate stage: the readable view (the instance tree
/// beside the anatomy of the chosen part, `crate::instance_anatomy`, the same view the
/// compilation report draws), or the raw IR tree. Added 2026-12-04 for parity with the
/// report; the readable view is the default, as it is the report's first sight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstantiateView {
    #[default]
    Anatomy,
    Tree,
}

impl InstantiateView {
    /// Every variant — see `StructuralView::ALL`.
    #[cfg(test)]
    pub(crate) const ALL: &'static [InstantiateView] =
        &[InstantiateView::Anatomy, InstantiateView::Tree];
}

/// Sub-tab selector for the Simplify stage: what Simplify did (`crate::simplify_readable`,
/// the view the compilation report draws), or the raw tree. Added 2026-12-04 under charter
/// Decision 22; the readable view is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimplifyView {
    #[default]
    Transforms,
    Tree,
}

impl SimplifyView {
    /// Every variant — see `StructuralView::ALL`.
    #[cfg(test)]
    pub(crate) const ALL: &'static [SimplifyView] = &[SimplifyView::Transforms, SimplifyView::Tree];
}

pub(crate) fn simplify_view_name(v: SimplifyView) -> &'static str {
    match v {
        SimplifyView::Transforms => "Transforms",
        SimplifyView::Tree => "Tree",
    }
}

pub(crate) fn instantiate_view_name(v: InstantiateView) -> &'static str {
    match v {
        InstantiateView::Anatomy => "Anatomy",
        InstantiateView::Tree => "Tree",
    }
}

/// Sub-view names for the capture's `view` section.
///
/// Written out rather than derived from `Debug` because these strings are read
/// by Claude and appear in `docs/context-assembly.md`; a `#[derive(Debug)]`
/// rename would silently change the emitted vocabulary. The enums themselves
/// stay display-only.
pub(crate) fn structural_view_name(v: StructuralView) -> &'static str {
    match v {
        StructuralView::Summary => "Summary",
        StructuralView::SpyPlot => "SpyPlot",
        StructuralView::Incidence => "Incidence",
        StructuralView::MatchingAnim => "MatchingAnim",
        StructuralView::TarjanAnim => "TarjanAnim",
        StructuralView::TearingAnim => "TearingAnim",
        StructuralView::Animate => "Animate",
        StructuralView::Tree => "Tree",
    }
}

pub(crate) fn flatten_view_name(v: FlattenView) -> &'static str {
    match v {
        FlattenView::FlatEquations => "FlatEquations",
        FlattenView::Connections => "Connections",
        FlattenView::Tree => "Tree",
    }
}

/// **The label each sub-view's tab carries, in live HRW and in the compilation report**
/// (Doug, 2026-12-04: the report takes the window's tabs, then egui's, with the same
/// names in the same order). One function per stage beside its `*_view_name` slug, so a
/// label cannot be spelled one way in the window's row and another on the page. A
/// trailing ▶ means the view animates.
pub(crate) fn structural_view_label(v: StructuralView) -> &'static str {
    match v {
        StructuralView::Summary => "Summary",
        StructuralView::Animate => "Reduction \u{25b6}",
        StructuralView::SpyPlot => "Spy-plot",
        StructuralView::Incidence => "Incidence",
        StructuralView::MatchingAnim => "Matching \u{25b6}",
        StructuralView::TarjanAnim => "BLT \u{25b6}",
        StructuralView::TearingAnim => "Tearing \u{25b6}",
        StructuralView::Tree => "Tree",
    }
}

/// The Summary tab's label, on every stage that has one, in both surfaces.
pub(crate) const SUMMARY_LABEL: &str = "Summary";

/// See [`structural_view_label`].
pub(crate) fn flatten_view_label(v: FlattenView) -> &'static str {
    match v {
        FlattenView::FlatEquations => "Flat equations",
        FlattenView::Connections => "Connections \u{25b6}",
        FlattenView::Tree => "Tree",
    }
}

/// See [`structural_view_label`].
pub(crate) fn dae_view_label(v: DaeView) -> &'static str {
    match v {
        DaeView::Equations => "Equations",
        DaeView::Tree => "Tree",
    }
}

/// See [`structural_view_label`].
pub(crate) fn events_view_label(v: EventsView) -> &'static str {
    match v {
        EventsView::Tree => "Tree",
        EventsView::PreLowering => "pre() lowering \u{25b6}",
    }
}

/// See [`structural_view_label`].
pub(crate) fn instantiate_view_label(v: InstantiateView) -> &'static str {
    match v {
        InstantiateView::Anatomy => "Instances",
        InstantiateView::Tree => "Tree",
    }
}

/// See [`structural_view_label`].
pub(crate) fn simplify_view_label(v: SimplifyView) -> &'static str {
    match v {
        SimplifyView::Transforms => "Transforms",
        SimplifyView::Tree => "Tree",
    }
}

/// The hover a sub-view's tab carries, where it has one — shared by both surfaces like
/// the labels. (Structural's Matching hover depends on singularity and stays in its row.)
pub(crate) const FLAT_EQUATIONS_HOVER: &str = "The equations Flatten made, grouped by \
     origin, beside the tree Flatten is given. A connect line's number in the source on the \
     left lights its connection set.";
/// See [`FLAT_EQUATIONS_HOVER`].
pub(crate) const CONNECTIONS_HOVER: &str = "Watch connect() statements become equations. A \
     potential set of n variables yields n-1 equalities; a flow set of the same n yields one \
     sum-to-zero equation (Kirchhoff).";
/// See [`FLAT_EQUATIONS_HOVER`].
pub(crate) const INSTANCES_HOVER: &str = "The instance tree beside the anatomy of the chosen \
     part: its component instance, the class instance it owns, that body's equations quoted \
     from source, and why each value is what it is.";
/// See [`FLAT_EQUATIONS_HOVER`].
pub(crate) const TRANSFORMS_HOVER: &str = "What Simplify did to DAE construction's system: \
     each of Rumoca's four source transforms, the equations it rewrote (before and after), \
     and the alias classes it merged.";
/// See [`FLAT_EQUATIONS_HOVER`].
pub(crate) const PRE_LOWERING_HOVER: &str = "Replay where the __pre__ parameter slots are \
     manufactured. They appear in no source file: a `when` equation needs a value to hold \
     when no branch fires, and a DAE cannot say \u{201c}unchanged\u{201d}.";

/// **Availability from the compile's record alone** — everything
/// the tab row decides without captured frames: the stage,
/// its note's singularity, and (for Index Reduction's matrices) whether the reduction
/// published an `after` system. `None` for the four views that also need frames.
///
/// The compilation report offers Spy-plot, Incidence and Summary by asking this, and the
/// window takes its tabs from the report.
pub(crate) fn structural_view_offered_by_record(
    stages: &crate::worker::StageBundle,
    stage: StageKind,
    v: StructuralView,
) -> Option<bool> {
    let is_index_reduction = stage == StageKind::IndexReduction;
    let is_singular = note_says_singular(stages.get(stage).note.as_deref());
    match v {
        StructuralView::Incidence | StructuralView::SpyPlot if is_index_reduction => {
            Some(matrix_reports(stages, stage).0.is_some())
        }
        StructuralView::MatchingAnim
        | StructuralView::TarjanAnim
        | StructuralView::TearingAnim
        | StructuralView::Animate => None,
        other => structural_view_available_from_stage(other, is_index_reduction, is_singular),
    }
}

/// The stage-and-singularity half as a plain function, for the compilation report's
/// replays.
pub(crate) fn structural_view_offered_by_stage(
    v: StructuralView,
    is_index_reduction: bool,
    is_singular: bool,
) -> bool {
    structural_view_available_from_stage(v, is_index_reduction, is_singular) == Some(true)
}

/// Whether a stage note reports a structurally singular system.
///
/// One function, because the note's wording varies: `RcCircuit` carries `null`,
/// `Drivetrain` carries `"singular"`, and `BenchActuator` carries a sentence
/// beginning *"structural analysis failed: structurally singular system: 47
/// matched out of 48…"*. A substring test is right here for the same reason it
/// is wrong for identity (`docs/identity-and-provenance.md`): this asks a
/// *question about prose Rumoca wrote*, not which thing a name refers to.
pub(crate) fn note_says_singular(note: Option<&str>) -> bool {
    note.is_some_and(|n| n.contains("singular"))
}

/// **Which report a matrix pane should read, and the one beside it if there are two.**
///
/// Returns `(after, before)`. Every stage except Index Reduction *is* its own report
/// and has nothing to compare; Index Reduction publishes the raw system under
/// `before` and the reduced one under `after`, so both are named here and neither
/// pane has to guess.
///
/// The two reports are never merged: the recorded matching, BLT and tearing steps belong to
/// Structural's system, and beside the reduced matrix they would animate the wrong search.
///
/// A `null` `after` — a reduction that refused the system — reads as absent rather
/// than as an empty report, so a pane says *why* instead of drawing nothing.
pub(crate) fn matrix_reports(
    stages: &crate::worker::StageBundle,
    stage: StageKind,
) -> (Option<&serde_json::Value>, Option<&serde_json::Value>) {
    let value = stages.get(stage).value.as_ref();
    match stage {
        StageKind::IndexReduction => (
            value.and_then(|v| v.get("after")).filter(|a| !a.is_null()),
            value.and_then(|v| v.get("before")).filter(|b| !b.is_null()),
        ),
        _ => (value, None),
    }
}

/// Sub-view availability decided by **stage and singularity alone** — `None` for
/// the two views that additionally depend on captured frames.
///
/// **Extracted 2026-08-12 so a lab link can be checked without a compile.**
/// Doug, running `connect-expansion.md`: *"Act 2 … contains a link for RcCircuit
/// → Structural → Summary, and that link actually navigates to RcCircuit →
/// Structural → Incidence."* The link parsed, so
/// `fixture_lab_links_all_resolve` passed it; `Summary` is simply **not
/// available on the Structural stage of a non-singular model**, so the app
/// refused it, said so in the status bar, and left the sub-view where it was.
/// Six such links existed across three labs and one run found one of them.
///
/// `every_lab_sub_view_link_is_available_for_its_specimen` called **this** function
/// against each specimen's manifest note until the labs went (2026-12-23).
fn structural_view_available_from_stage(
    v: StructuralView,
    is_index_reduction: bool,
    is_singular: bool,
) -> Option<bool> {
    match v {
        // Summary is what Structural found, for every model since 2026-12-04 (charter
        // Decision 22; it was the singular-system explanation only), plus Index
        // Reduction's report.
        StructuralView::Summary => Some(true),
        // **The three frame-driven animations are NOT offered on Index Reduction**,
        // stated rather than left to starve. Their frames come from
        // `structural_frames_for_stage`, which hands them only the Structural
        // tab's — the first analysis of the simplified system — while Index
        // Reduction shows the reduced one. Pairing them would animate the wrong
        // system's search.
        //
        // They drew nothing on that tab until 2026-11-04 only because they looked for
        // a top-level `incidence` the re-modelled payload nests under `after`. That is
        // protection by accident of payload shape, and it would have evaporated the
        // moment anyone "fixed" the matrix panes by hoisting that report up — raw
        // frames against reduced rows, which `TearingAnimation::from_captured` cannot
        // detect because it compares `blocks.len()` to `segments.len()` and ordinals
        // that run `0..n` in both systems.
        StructuralView::MatchingAnim | StructuralView::TarjanAnim | StructuralView::TearingAnim
            if is_index_reduction =>
        {
            Some(false)
        }
        // These need a complete matching to mean anything.
        StructuralView::SpyPlot | StructuralView::TarjanAnim | StructuralView::TearingAnim => {
            Some(!is_singular)
        }
        // Always available: the incidence pattern, the matching *search* (whose
        // failure is the point on a singular system), and the raw tree.
        StructuralView::Incidence | StructuralView::MatchingAnim | StructuralView::Tree => {
            Some(true)
        }
        StructuralView::Animate => None,
    }
}

/// **Parse's compile-unit view** (2026-12-24): every file Parse covered, each with the tree
/// the session made of it. The Tree view holds only the opened file's; the rest of the
/// unit was parsed too, and this is where it can be seen. The slug is what a link and a
/// walk name.
pub const UNIT_VIEW: &str = "Unit";
/// Its tab's label.
pub const UNIT_LABEL: &str = "Compile unit";
/// Its tab's hover.
pub const UNIT_HOVER: &str = "Every file Parse covered, the opened file and the others compiled \
     with it, each with the tree Rumoca made of it";
