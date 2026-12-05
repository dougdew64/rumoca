//! **Which sub-view of a stage is showing** — the four selector enums and their
//! display names.
//!
//! Lifted out of `app.rs` on 2026-08-19, the first item-by-item move of
//! [`docs/app-split-plan.md`](../docs/app-split-plan.md).
//!
//! # Why these twelve items, and not the whole of field group 9
//!
//! **They depend on nothing.** Four plain enums, their small impls, and four pure
//! `fn(enum) -> &'static str` helpers — no `App`, no `Viewport`, no worker. That makes
//! this the one part of the group that can leave without dragging anything behind it,
//! and the right size for the first move under a plan whose previous attempt cut a
//! 530-line span and produced 179 errors.
//!
//! `Viewport` itself stays in `app.rs` for now: `sub_view_name_for` takes a `&Viewport`,
//! so moving the names without the struct would only invert the coupling.
//!
//! # The vocabulary is deliberate, not derived
//!
//! The name functions are written out rather than produced from `Debug`, because these
//! strings are read by Claude and appear in `docs/context-assembly.md` — a `#[derive]`
//! rename would silently change the emitted vocabulary. The enums stay display-only.

use crate::canvas::Canvas;
use crate::worker::StageKind;

/// How to render the Structural / Index-reduction stages: the custom BLT
/// spy-plot, the incidence matrix, the reduction process
/// summary (Index reduction only), or the generic serde tree.
///
/// On the Index Reduction tab, comparative views (SpyPlot, Incidence) render
/// in a Before/After split; Summary, Animate, and Tree are full-width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StructuralView {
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
// `node_link_check::STAGES_WITH_SUB_VIEWS` — making a lab's node link into it
// obliged to name a sub-view that is the stage's only one. `sub_view_name_for`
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
pub(crate) enum FlattenView {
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
/// lines to the sheet instead (`App::source_line_links`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DaeView {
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
pub(crate) enum EventsView {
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
pub(crate) enum InstantiateView {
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
pub(crate) enum SimplifyView {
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

/// The name of the sub-view the given stage is currently showing.
///
/// `"Summary"` while a stage shows its Summary tab. Otherwise `None` for a stage whose
/// only other view is its tree — it has no sub-tab row, and reporting an invented name
/// for it would be a claim about UI that does not exist.
pub(crate) fn sub_view_name_for(stage: StageKind, viewport: &Viewport) -> Option<&'static str> {
    if viewport.showing_summary
        && !matches!(stage, StageKind::Structural | StageKind::IndexReduction)
    {
        return Some(SUMMARY_LABEL);
    }
    match stage {
        StageKind::Flatten => Some(flatten_view_name(viewport.flatten)),
        StageKind::Dae => Some(dae_view_name(viewport.dae)),
        StageKind::Structural | StageKind::IndexReduction => {
            Some(structural_view_name(viewport.structural))
        }
        StageKind::Events => Some(events_view_name(viewport.events)),
        StageKind::Instantiate => Some(instantiate_view_name(viewport.instantiate)),
        StageKind::Simplify => Some(simplify_view_name(viewport.simplify)),
        _ => None,
    }
}

/// **How the reader is looking at the current stage** — not what it holds.
///
/// Eleven fields with one thing in common: each records a *choice the reader
/// made about the view*, and none of them is derived from a compile. Which
/// sub-view is open, where each camera is panned, which row is highlighted.
///
/// # Why this is the right seam
///
/// It is the complement of [`StageViewCaches`], and the pair together are the
/// whole story of a stage view: **the caches are what was computed, the viewport
/// is what is being looked at.** They also have opposite lifetimes — a cache is
/// dropped whenever the stage changes, while a camera deliberately survives, so
/// returning to a view finds it where you left it.
///
/// Keeping them apart is what makes that difference visible. Together on `App`
/// they were eleven fields among eighty-five, and nothing said which ones a
/// stage switch was allowed to touch.
pub(crate) struct Viewport {
    /// Which sub-view is open on the Flatten stage.
    pub(crate) flatten: FlattenView,
    /// What the reader has chosen in Flatten's readable view: the left tab and the lit
    /// rows. Kept here so returning to the stage finds them as they were.
    pub(crate) flatten_state: crate::flatten_readable::FlattenViewState,
    /// Which sub-view is open on the DAE stage.
    pub(crate) dae: DaeView,
    /// Which sub-view is open on the Events stage.
    pub(crate) events: EventsView,
    /// Which sub-view is open on the Instantiate stage.
    pub(crate) instantiate: InstantiateView,
    /// Which sub-view is open on the Simplify stage.
    pub(crate) simplify: SimplifyView,
    /// The part chosen in the Instantiate view: a component instance id, or `None` for
    /// the root. Kept here so returning to the stage finds the same part chosen.
    pub(crate) instance_chosen: Option<u64>,
    /// Which sub-view is open on the report stages (Structural, Index Reduction).
    pub(crate) structural: StructuralView,
    /// Pan/zoom camera for the spy plot.
    pub(crate) spy: Canvas,
    /// Pan/zoom camera for the incidence matrix.
    pub(crate) incidence: Canvas,
    /// Pan/zoom camera for the matching animation.
    pub(crate) matching_anim: Canvas,
    /// Pan/zoom camera for the Tarjan animation.
    pub(crate) tarjan_anim: Canvas,
    /// Pan/zoom camera for the "before" incidence matrix in the Index Reduction
    /// split.
    pub(crate) before_incidence: Canvas,
    /// **The stages the reader has left Summary on** (Doug, 2026-12-04: every stage opens
    /// on a Summary of its narrative and aggregates). Empty by default, so every stage
    /// starts on Summary; choosing another of a stage's tabs adds it, choosing Summary
    /// removes it. Structural and Index Reduction keep theirs in `structural`.
    pub(crate) left_summary: Vec<StageKind>,
    /// Whether the stage on screen is showing its Summary tab this frame (set by the
    /// central panel), so a capture names the sub-view the reader sees.
    pub(crate) showing_summary: bool,
    /// Equation-sheet row under the reader's attention, if any.
    pub(crate) highlighted_eq_row: Option<usize>,
    /// Source line under the reader's attention, if any.
    pub(crate) highlighted_source_line: Option<u32>,
    /// What `.hrw-bridge/view.json` was last written for, as `"Stage/SubView"`.
    ///
    /// **Here rather than on `App` deliberately**: this is viewport state, and `App`'s
    /// field count is ratcheted by
    /// `doc_citations::app_does_not_regrow_its_field_count`. A field that genuinely
    /// belongs to an existing grouping should go into it rather than spend the budget
    /// — which is the question the ratchet exists to force.
    ///
    /// **Change detection rather than interception.** The sub-view is set from several
    /// places — a sub-tab click, an `hrw://` link through `apply_sub_view`, and the
    /// default-sub-view logic that forces Summary on a singular report stage. Comparing
    /// once per frame catches all of them; hooking each one would miss whichever is
    /// added next.
    pub(crate) last_published_view: Option<String>,
    /// Whether the last publish **wrote** `view.json`. A dedup key and a claim cannot
    /// share one field: [`Self::last_published_view`] holds the key even for a pane
    /// with no publisher, and the snapshot's `view_published` reported it as if a file
    /// had been written (logged 2026-09-04, separated in the 2026-11-07 sweep).
    pub(crate) view_file_written: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            flatten: FlattenView::default(),
            flatten_state: crate::flatten_readable::FlattenViewState::default(),
            // **Not `DaeView::default()`.** Equations is the sub-view worth opening
            // on, and `DaeView` has no meaningful default of its own — which is why
            // it derives no `Default`: the choice stays explicit here. (This was
            // `FlattenView`'s note until the sheet moved to DAE, 2026-12-04.)
            dae: DaeView::Equations,
            events: EventsView::default(),
            instantiate: InstantiateView::default(),
            simplify: SimplifyView::default(),
            instance_chosen: None,
            // **Summary first** (2026-12-04, charter Decision 22): it says what the stage
            // did, for every model. It was the spy plot until then.
            structural: StructuralView::Summary,
            // The bias lifts the fitted content slightly above centre, leaving
            // room for the labels drawn under each matrix.
            spy: Canvas::default().with_fit_vertical_bias(0.15),
            incidence: Canvas::default().with_fit_vertical_bias(0.15),
            matching_anim: Canvas::default().with_fit_vertical_bias(0.15),
            tarjan_anim: Canvas::default().with_fit_vertical_bias(0.15),
            before_incidence: Canvas::default().with_fit_vertical_bias(0.15),
            left_summary: Vec::new(),
            showing_summary: false,
            highlighted_eq_row: None,
            highlighted_source_line: None,
            last_published_view: None,
            view_file_written: false,
        }
    }
}

impl Viewport {
    /// Whether `stage` is showing its Summary tab (see `left_summary`).
    pub(crate) fn on_summary(&self, stage: StageKind) -> bool {
        !self.left_summary.contains(&stage)
    }

    /// Put `stage` on its Summary tab, or take it off.
    pub(crate) fn set_on_summary(&mut self, stage: StageKind, on: bool) {
        self.left_summary.retain(|s| *s != stage);
        if !on {
            self.left_summary.push(stage);
        }
    }
}

/// **The label each sub-view's tab carries, in live HRW and in the compilation report**
/// (Doug, 2026-12-04: the report takes egui's tabs, with the same names in the same
/// order). One function per stage beside its `*_view_name` slug, so a label cannot be
/// spelled one way in egui's row and another on the page. A trailing ▶ means the view
/// animates.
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
