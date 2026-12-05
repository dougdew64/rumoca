//! **The stage-owned sub-view rows** — Flatten, DAE, Events, Instantiate.
//!
//! *(The DAE row is the old Flatten row's sheet half, moved 2026-12-04: the equation
//! sheet is built from the typed DAE, so it belongs to that stage. The history below
//! names Flatten where the defects happened; of the two conditional tabs it describes,
//! Source Map was deleted on 2026-12-04 and Flatten's Connections remains.)*
//!
//! Lifted out of `central_panel_ui` on 2026-08-21, the third cut into that router. See
//! [`docs/app-split-plan.md`](../docs/app-split-plan.md).
//!
//! # What this is a list of, and which member is shaped differently
//!
//! Four stages offer a sub-view row. Three of them are here; the fourth — the report
//! stages — is [`crate::report_sub_view`], which left on 2026-08-19 because it carries a
//! banner, a stage-change default and a nine-way selector. What is left is the plain
//! shape: a gate, a `ui.horizontal` of `selectable_value`, a separator.
//!
//! **The odd member of the three is Flatten, and the asymmetry was a defect.** Events and
//! Initialization each show *both* their tabs whenever the row shows at all, so their
//! selection can never name a tab that is not on screen. Flatten has **two conditional
//! tabs** — Source Map existed only when the sheet carried source spans, Connections only
//! when the model has `connect()` statements — and until 2026-08-21 nothing clamped
//! `FlattenView` when they vanished. See [`flatten_row_ui`] for the stranding that
//! followed and why the clamp is silent.
//!
//! # One predicate per stage, three consumers — the report stages' shape
//!
//! Doug, 2026-08-21, ruling on the asymmetry: *"Accuracy is a requirement. And,
//! consistency reduces my learning friction. So … we should make changes to ensure
//! accuracy and we should make changes to improve consistency."*
//!
//! So each stage here has an availability predicate — [`flatten_view_available`],
//! [`events_view_available`] (and `init_view_available`, until the Initialization row went on
//! 2026-11-04) — and it is consulted by **all
//! three** doors, exactly as `App::structural_view_available` is:
//!
//! | consumer | what it decides |
//! |---|---|
//! | the row below | whether a tab is drawn |
//! | `App::apply_pending_view_and_seek` | whether an `hrw://` link is honoured |
//! | [`flatten_row_ui`]'s clamp | whether the surviving selection is drawable |
//!
//! **The link guard was a `_ => true` wildcard until this ruling**, so a lab link naming
//! `Flatten/SourceMap` for a model without one was accepted, selected a tab that is not
//! drawn, and landed the reader on the tree — the *exact* defect Doug reported on
//! `Structural/Summary` on 2026-08-12, in the one arm the fix for it did not reach.
//! `app::tests::every_lab_sub_view_link_is_available_for_its_specimen` carried the same
//! belief in a comment: *"Flatten/Events/Initialization sub-views are always present."*
//!
//! **`Tree` is available unconditionally in all three**, matching
//! `structural_view_available`'s rule: it is what the stage falls back to when no row is
//! drawn, so a link naming it is never refused.
//!
//! # Each row returns its own gate, and the four gates are mutually exclusive
//!
//! The `bool` each function returns is the same value the caller used to name
//! `flatten_ready` / `events_ready` / `init_ready`, and the pane dispatch below the rows
//! re-tests it on every arm. **At most one can be true in a frame**, because each starts
//! with `stage == <its own stage>` and the app shows one stage — which is why the caller
//! draws all three unconditionally and they cannot fight over the pane.
//!
//! Returning the gate rather than recomputing it in the caller is what keeps the tab and
//! the pane from disagreeing: the row that decided *"there is nothing to offer here"* is
//! the same answer the dispatch uses to decide *"draw the tree instead"*. That is
//! [`crate::report_sub_view`]'s single-predicate rule, arrived at from the other side.
//!
//! # The default sub-view is the leftmost tab
//!
//! Under the Summary tab every stage now opens on, Flatten's row reads `Flat equations |
//! Connections ▶ | Tree`, DAE's `Equations | Tree`, and Events' `Tree | pre() lowering ▶`,
//! which looks like two different conventions until you check
//! [`Viewport::default`](crate::stage_view::Viewport): off Summary, Flatten opens on its
//! readable view, DAE on `Equations`, Events on `Tree`. **The rule is "the default is leftmost",
//! and Tree's position is a consequence of it** — generic where it is the fallback, first
//! where it is the landing place. Asserted by
//! `the_default_sub_view_is_the_leftmost_tab_of_its_row`, because the rule is invisible in
//! any one row and only a reader who compares them can see it at all.

use eframe::egui;

use crate::stage_view::{DaeView, EventsView, FlattenView, InstantiateView, SimplifyView};
use crate::worker::StageKind;

/// What the Flatten compile produced, and therefore which of its tabs exist.
///
/// The caller answers these rather than the row reading `App`, the same trade
/// [`crate::report_sub_view::TabAvailability`] makes: the predicate reads
/// `frames.connection`, a field this row never otherwise touches.
///
/// Every field is `pub(crate)` so a test can build one field-by-field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FlattenContent {
    /// Flatten produced a value, so its readable view (`crate::flatten_view::build`)
    /// has equations to show.
    pub(crate) view: bool,
    /// The model has `connect()` statements to expand. A hand-written model has none, and
    /// shows no empty tab.
    pub(crate) connections: bool,
}

/// What DAE construction produced for the DAE stage's tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DaeContent {
    /// An equation sheet was built from the DAE. **This is the row's gate** — with no
    /// sheet there is nothing to put beside the tree, so no row is drawn at all. (A
    /// second field, `source_map`, gated the Source Map tab until it went on 2026-12-04.)
    pub(crate) equation_sheet: bool,
}

/// **Whether a Flatten sub-view will show what it names** — one predicate, consulted by
/// the tab row below, by the `hrw://` link guard in `App::apply_pending_view_and_seek`,
/// and by the row's own clamp.
///
/// The same contract as [`App::structural_view_available`](crate::app), down to the
/// treatment of `Tree`: **the tree is what the stage falls back to, row or no row**, so it
/// is available unconditionally and a link naming it is never refused. The other three
/// name panes that only exist for some models, and selecting one the compile did not
/// produce shows the tree while claiming otherwise.
///
/// Pure, and takes [`FlattenContent`] rather than `&App`, so a checker can reach it
/// without a compile — the property that lets
/// `App::structural_view_available_from_stage` be called from the lab-link test.
pub(crate) fn flatten_view_available(v: FlattenView, have: FlattenContent) -> bool {
    match v {
        // Falls back to the generic tree, which every stage has.
        FlattenView::Tree => true,
        FlattenView::FlatEquations => have.view,
        FlattenView::Connections => have.connections,
    }
}

/// Whether a DAE sub-view will show what it names. See [`flatten_view_available`].
pub(crate) fn dae_view_available(v: DaeView, have: DaeContent) -> bool {
    match v {
        DaeView::Tree => true,
        DaeView::Equations => have.equation_sheet,
    }
}

/// Whether an Events sub-view will show what it names. See [`flatten_view_available`].
pub(crate) fn events_view_available(v: EventsView, have_pre_lowering: bool) -> bool {
    match v {
        EventsView::Tree => true,
        EventsView::PreLowering => have_pre_lowering,
    }
}

/// Whether an Instantiate sub-view will show what it names. See
/// [`flatten_view_available`]. `have_view` is whether the compile reached Instantiate
/// with a single root, so [`crate::instance_view::build`] has something to draw.
pub(crate) fn instantiate_view_available(v: InstantiateView, have_view: bool) -> bool {
    match v {
        InstantiateView::Tree => true,
        InstantiateView::Anatomy => have_view,
    }
}

// **`init_view_available` and `init_row_ui` were deleted 2026-11-04 with `InitView`.**
// The Initialization stage is tree-only now: its one non-tree sub-view read the
// `ic_plan` solve sequence, which v0.10.0 does not publish. See `stage_view.rs` for
// why the enum went rather than keeping a one-variant version.

/// The Flatten stage's sub-view row: the readable view, the connection replay, the tree.
///
/// Returns `flatten_ready`: whether the row is drawn, which the caller's pane dispatch
/// gates on. With neither a Flatten value nor connections there is nothing beside the
/// tree, and no row.
///
/// # Why this row clamps
///
/// **Connections comes and goes with the model**, and `FlattenView` lives in the
/// [`Viewport`](crate::stage_view::Viewport) — a camera, which `clear_specimen_state`
/// deliberately does not reset.
///
/// So before 2026-08-21: choose **Source Map** (then a Flatten tab) on a specimen that had
/// one, open a specimen that did not, and the row drew `Equations | Tree` with **nothing
/// highlighted**, over a pane reading `(no source mapping available)`. **The same shape as
/// `report_sub_view`'s `AliasAnim` defect**, which is why the report stages have both a
/// stage-change default and `App::clamp_structural_sub_view`.
///
/// **The clamp here is the analogue of `default_sub_view_for`, not of the backstop, and
/// that is why it is silent.** The report stages' clamp notifies because after its
/// 2026-08-19 fix nothing should reach it; this one runs on the ordinary path — a reader
/// switching specimens — where a notice would report the app working.
///
/// The clamp runs **before** the caller's `apply_pending_view_and_seek`, so an `hrw://`
/// link still wins over it — the ordering `report_sub_view` documents for the same reason.
pub(crate) fn flatten_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have: FlattenContent,
    view: &mut FlattenView,
    summary: SummaryTab<'_>,
) -> bool {
    if stage != StageKind::Flatten {
        return false;
    }
    if !flatten_view_available(*view, have) {
        *view = if have.view {
            FlattenView::FlatEquations
        } else {
            FlattenView::Tree
        };
    }
    let SummaryTab { has, on } = summary;
    if !has {
        *on = false;
    }
    if !have.view && !have.connections && !has {
        return false;
    }
    ui.horizontal(|ui| {
        if has {
            summary_tab(ui, on);
        }
        // **Every tab is drawn iff the predicate approves it**, so a tab that exists and a
        // link that is honoured cannot disagree.
        for (v, hover) in [
            (
                FlattenView::FlatEquations,
                Some(crate::stage_view::FLAT_EQUATIONS_HOVER),
            ),
            (
                FlattenView::Connections,
                Some(crate::stage_view::CONNECTIONS_HOVER),
            ),
            (FlattenView::Tree, None),
        ] {
            if !flatten_view_available(v, have) {
                continue;
            }
            let r = view_tab(ui, view, v, crate::stage_view::flatten_view_label(v), on);
            if let Some(hover) = hover {
                r.on_hover_text(hover);
            }
        }
    });
    ui.separator();
    true
}

/// The DAE stage's sub-view row: the equation sheet, or the tree.
///
/// Returns `dae_ready` — whether this stage has a sheet to offer, which is also what
/// the caller's pane dispatch gates on. **No clamp**: both tabs exist whenever the row
/// does. (It clamped while Source Map, a conditional tab, sat between them; that went on
/// 2026-12-04, and the account of the clamp is on [`flatten_row_ui`].)
pub(crate) fn dae_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have: DaeContent,
    view: &mut DaeView,
    summary: SummaryTab<'_>,
) -> bool {
    // The DAE stage offers the equation sheet alongside the tree.
    let SummaryTab { has, on } = summary;
    if stage != StageKind::Dae || (!have.equation_sheet && !has) {
        return false;
    }
    if !has {
        *on = false;
    }
    if !have.equation_sheet {
        *view = DaeView::Tree;
    }
    ui.horizontal(|ui| {
        if has {
            summary_tab(ui, on);
        }
        for v in [DaeView::Equations, DaeView::Tree] {
            if v == DaeView::Equations && !have.equation_sheet {
                continue;
            }
            view_tab(ui, view, v, crate::stage_view::dae_view_label(v), on);
        }
    });
    ui.separator();
    have.equation_sheet
}

/// The Events stage's sub-view row: the tree, or the `pre()`-lowering replay.
///
/// Returns `events_ready`. `have_pre_lowering` is whether the compile captured a trace to
/// replay — a smooth model has none, and shows no row rather than an empty tab.
pub(crate) fn events_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have_pre_lowering: bool,
    view: &mut EventsView,
    summary: SummaryTab<'_>,
) -> bool {
    // The Events stage offers a replay of `pre()` lowering beside the
    // tree — only when there is a trace to replay, so smooth models
    // never show an empty tab.
    let SummaryTab { has, on } = summary;
    if stage != StageKind::Events || (!have_pre_lowering && !has) {
        return false;
    }
    if !has {
        *on = false;
    }
    if !have_pre_lowering {
        *view = EventsView::Tree;
    }
    ui.horizontal(|ui| {
        if has {
            summary_tab(ui, on);
        }
        view_tab(
            ui,
            view,
            EventsView::Tree,
            crate::stage_view::events_view_label(EventsView::Tree),
            on,
        );
        if have_pre_lowering {
            view_tab(
                ui,
                view,
                EventsView::PreLowering,
                crate::stage_view::events_view_label(EventsView::PreLowering),
                on,
            )
            .on_hover_text(crate::stage_view::PRE_LOWERING_HOVER);
        }
    });
    ui.separator();
    have_pre_lowering
}

/// The Instantiate stage's sub-view row: the readable view, or the raw tree.
///
/// Returns `instantiate_ready`. With nothing to draw (`have_view` false: the compile
/// stopped before Instantiate, or left no single root) there is no row, and the stage
/// shows its tree as it always did.
pub(crate) fn instantiate_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have_view: bool,
    view: &mut InstantiateView,
    summary: SummaryTab<'_>,
) -> bool {
    let SummaryTab { has, on } = summary;
    if stage != StageKind::Instantiate || (!have_view && !has) {
        return false;
    }
    if !has {
        *on = false;
    }
    if !have_view {
        *view = InstantiateView::Tree;
    }
    ui.horizontal(|ui| {
        if has {
            summary_tab(ui, on);
        }
        if have_view {
            view_tab(
                ui,
                view,
                InstantiateView::Anatomy,
                crate::stage_view::instantiate_view_label(InstantiateView::Anatomy),
                on,
            )
            .on_hover_text(crate::stage_view::INSTANCES_HOVER);
        }
        view_tab(
            ui,
            view,
            InstantiateView::Tree,
            crate::stage_view::instantiate_view_label(InstantiateView::Tree),
            on,
        );
    });
    ui.separator();
    have_view
}

/// Whether a Simplify sub-view will show what it names. `have_view` is whether the
/// Simplify stage recorded its transforms (`crate::simplify_view::SimplifyView::build`).
pub(crate) fn simplify_view_available(v: SimplifyView, have_view: bool) -> bool {
    match v {
        SimplifyView::Tree => true,
        SimplifyView::Transforms => have_view,
    }
}

/// The Simplify stage's sub-view row: what Simplify did, or the raw tree. No row when
/// the stage recorded no transforms.
pub(crate) fn simplify_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have_view: bool,
    view: &mut SimplifyView,
    summary: SummaryTab<'_>,
) -> bool {
    let SummaryTab { has, on } = summary;
    if stage != StageKind::Simplify || (!have_view && !has) {
        return false;
    }
    if !has {
        *on = false;
    }
    if !have_view {
        *view = SimplifyView::Tree;
    }
    ui.horizontal(|ui| {
        if has {
            summary_tab(ui, on);
        }
        if have_view {
            view_tab(
                ui,
                view,
                SimplifyView::Transforms,
                crate::stage_view::simplify_view_label(SimplifyView::Transforms),
                on,
            )
            .on_hover_text(crate::stage_view::TRANSFORMS_HOVER);
        }
        view_tab(
            ui,
            view,
            SimplifyView::Tree,
            crate::stage_view::simplify_view_label(SimplifyView::Tree),
            on,
        );
    });
    ui.separator();
    have_view
}

// `init_row_ui` was deleted here 2026-11-04 — see the note where
// `init_view_available` stood, above.

/// **A stage's Summary tab**, for the row that draws it (Doug, 2026-12-04): whether the
/// stage has a Summary, and whether it is showing it (`Viewport::on_summary`).
pub(crate) struct SummaryTab<'a> {
    pub(crate) has: bool,
    pub(crate) on: &'a mut bool,
}

/// The Summary tab, first in its row.
fn summary_tab(ui: &mut egui::Ui, on: &mut bool) {
    if ui
        .selectable_label(*on, crate::stage_view::SUMMARY_LABEL)
        .clicked()
    {
        *on = true;
    }
}

/// One of a stage's own tabs beside Summary: selected when Summary is not and `view` is
/// `v`; choosing it leaves Summary.
fn view_tab<V: PartialEq + Copy>(
    ui: &mut egui::Ui,
    view: &mut V,
    v: V,
    label: &str,
    on: &mut bool,
) -> egui::Response {
    let response = ui.selectable_label(!*on && *view == v, label);
    if response.clicked() {
        *view = v;
        *on = false;
    }
    response
}

/// **The row of a stage that has only a tree besides its Summary**: Parse, Resolve,
/// Typecheck, Initialization, Solve lowering. `Summary | Tree`, as the report draws it.
/// Returns whether the stage is on Summary.
pub(crate) fn summary_tree_row_ui(ui: &mut egui::Ui, on: &mut bool) -> bool {
    summary_and_row_ui(ui, on, "Tree")
}

/// `Summary | <other>`: the row of a view with one tab besides its Summary — a stage's
/// tree, or the Simulation tab's plots.
pub(crate) fn summary_and_row_ui(ui: &mut egui::Ui, on: &mut bool, other: &str) -> bool {
    ui.horizontal(|ui| {
        summary_tab(ui, on);
        if ui.selectable_label(!*on, other).clicked() {
            *on = false;
        }
    });
    ui.separator();
    *on
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_view::Viewport;
    use eframe::egui::accesskit::Toggled;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    /// The tab labels of each row, **left to right as drawn**.
    ///
    /// Written out rather than derived: they are the strings on screen, and the
    /// leftmost-is-default rule below is a claim about this order.
    const FLATTEN_TABS: &[&str] = &["Flat equations", "Connections \u{25b6}", "Tree"];
    const DAE_TABS: &[&str] = &["Equations", "Tree"];
    const EVENTS_TABS: &[&str] = &["Tree", "pre() lowering \u{25b6}"];
    // `INIT_TABS` went 2026-11-04 with the Initialization row: the stage is tree-only
    // now, and it is exercised below as one of the tree-only cases instead.

    /// What the three gates said this frame.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    struct Gates {
        flatten: bool,
        dae: bool,
        events: bool,
    }

    /// Everything the three rows are handed, plus what they handed back.
    ///
    /// One fixture for all three because **the caller draws all three every frame**,
    /// and a harness that called one in isolation would not be reproducing the caller.
    struct Rows {
        stage: StageKind,
        have: FlattenContent,
        dae_have: DaeContent,
        pre_lowering: bool,
        flatten: FlattenView,
        dae: DaeView,
        events: EventsView,
        gates: Gates,
    }

    impl Rows {
        /// Everything the compile could possibly have produced, on the given stage.
        ///
        /// **The sub-view fields start at [`Viewport`]'s defaults**, not at hand-picked
        /// variants, because the leftmost rule below is a claim about exactly those
        /// values — a fixture that chose its own would assert nothing about the app.
        fn on(stage: StageKind) -> Self {
            let v = Viewport::default();
            Rows {
                stage,
                have: FlattenContent {
                    view: true,
                    connections: true,
                },
                dae_have: DaeContent {
                    equation_sheet: true,
                },
                pre_lowering: true,
                flatten: v.flatten,
                dae: v.dae,
                events: v.events,
                gates: Gates::default(),
            }
        }
    }

    /// Draw all three rows once, the way `central_panel_ui` does, and hand back the
    /// harness.
    ///
    /// **Sized like a pane** (`1200×900`): a clipped widget stays in the accessibility
    /// tree while behaving as though it is not there, so a query finds it and a click
    /// does nothing. `stage_tabs`, `equation_sheet_view` and `nav_view` each lost time to
    /// that before it was written down.
    fn draw(rows: Rows) -> Harness<'static, Rows> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, r: &mut Rows| {
                    r.gates = Gates {
                        flatten: flatten_row_ui(
                            ui,
                            r.stage,
                            r.have,
                            &mut r.flatten,
                            SummaryTab {
                                has: false,
                                on: &mut false,
                            },
                        ),
                        dae: dae_row_ui(
                            ui,
                            r.stage,
                            r.dae_have,
                            &mut r.dae,
                            SummaryTab {
                                has: false,
                                on: &mut false,
                            },
                        ),
                        events: events_row_ui(
                            ui,
                            r.stage,
                            r.pre_lowering,
                            &mut r.events,
                            SummaryTab {
                                has: false,
                                on: &mut false,
                            },
                        ),
                    };
                },
                rows,
            );
        h.run_steps(2);
        h
    }

    /// Each row belongs to one stage, and the other two draw nothing at all.
    ///
    /// **This is what lets the caller draw all three unconditionally.** The gates are
    /// mutually exclusive because each opens with `stage == <its own stage>`, and if that
    /// ever stopped being true two rows would stack up and two panes would compete for
    /// the same `else if` chain below. Nothing else states it.
    #[test]
    fn each_row_appears_only_on_its_own_stage() {
        for (stage, expected, tabs) in [
            (
                StageKind::Flatten,
                Gates {
                    flatten: true,
                    ..Gates::default()
                },
                FLATTEN_TABS,
            ),
            (
                StageKind::Dae,
                Gates {
                    dae: true,
                    ..Gates::default()
                },
                DAE_TABS,
            ),
            (
                StageKind::Events,
                Gates {
                    events: true,
                    ..Gates::default()
                },
                EVENTS_TABS,
            ),
        ] {
            let h = draw(Rows::on(stage));
            assert_eq!(
                h.state().gates,
                expected,
                "{stage:?}: exactly one gate may be true, or two rows draw at once",
            );
            for tab in tabs {
                assert!(
                    h.query_by_label(tab).is_some(),
                    "{stage:?}: its own row must offer {tab:?}",
                );
            }
        }
    }

    /// A stage with no sub-views draws no row, however much the compile produced.
    ///
    /// `Parse` stands for the tree-only stages: they have no sub-tabs at all, and a row
    /// appearing on one would be a claim that they do. (It was `Dae` until the equation
    /// sheet moved there, 2026-12-04.)
    ///
    /// **`Initialization` is asserted explicitly since 2026-11-04**, when it joined that
    /// set — `InitView` went with the IC-plan view, whose solve sequence v0.10.0 does not
    /// publish. Named rather than left to `Dae`'s stand-in, because it is the one stage
    /// that *used* to draw a row: a regression would put the row back, and only a case
    /// naming this stage would notice.
    #[test]
    fn a_tree_only_stage_draws_no_row() {
        for stage in [StageKind::Parse, StageKind::Initialization] {
            let h = draw(Rows::on(stage));
            assert_eq!(
                h.state().gates,
                Gates::default(),
                "{stage:?} is tree-only, so every gate is closed",
            );
            for tab in FLATTEN_TABS.iter().chain(DAE_TABS).chain(EVENTS_TABS) {
                assert!(
                    h.query_by_label(tab).is_none(),
                    "{stage:?} is tree-only and must not draw {tab:?}",
                );
            }
        }
    }

    /// No equation sheet, no DAE row — not an empty one.
    ///
    /// The gate is the sheet rather than the stage, because the tree is on screen either
    /// way and a lone "Tree" tab would say a choice exists where none does.
    #[test]
    fn the_dae_row_needs_an_equation_sheet() {
        let mut rows = Rows::on(StageKind::Dae);
        rows.dae_have.equation_sheet = false;
        let h = draw(rows);

        assert!(!h.state().gates.dae, "no sheet, no row");
        assert!(
            h.query_by_label("Equations").is_none(),
            "the row must not be drawn at all",
        );
    }

    /// **The equation sheet is the DAE stage's, never Flatten's** (moved 2026-12-04):
    /// it is built from the typed DAE, so under Flatten it showed DAE construction's
    /// equations — 97 for Drivetrain, where Flatten made 94. Flatten draws no sheet tab
    /// however much the compile produced.
    #[test]
    fn flatten_offers_no_tab_built_from_the_dae() {
        let h = draw(Rows::on(StageKind::Flatten));
        assert!(h.state().gates.flatten);
        assert!(
            h.query_by_label("Equations").is_none(),
            "Flatten must not offer \"Equations\": it draws the DAE's equation sheet",
        );
    }

    /// The Connections tab exists only for a model with `connect()` statements.
    ///
    /// A hand-written model has none, and an empty replay tab would invite the reader to
    /// conclude the expansion produced nothing.
    #[test]
    fn the_connections_tab_needs_connect_statements() {
        let mut rows = Rows::on(StageKind::Flatten);
        rows.have.connections = false;
        let h = draw(rows);

        assert!(
            h.query_by_label("Connections \u{25b6}").is_none(),
            "no connect() statements, no expansion tab",
        );
        assert!(
            h.query_by_label("Flat equations").is_some(),
            "the rest of the row is unaffected",
        );
    }

    /// No Flatten value and no connections: nothing beside the tree, so no row — a lone
    /// "Tree" tab would say a choice exists where none does.
    #[test]
    fn the_flatten_row_needs_something_beside_the_tree() {
        let mut rows = Rows::on(StageKind::Flatten);
        rows.have = FlattenContent::default();
        let h = draw(rows);
        assert!(!h.state().gates.flatten, "nothing to offer, no row");
        assert!(h.query_by_label("Tree").is_none());
    }

    /// The Events row needs a captured `pre()`-lowering trace.
    ///
    /// A whole-row gate rather than a tab gate, which is what makes this row unable to
    /// strand a selection — see the module docs.
    ///
    /// *Covered the Initialization row too until 2026-11-04. That row is gone, and the
    /// stage's tree-only behaviour is asserted in `a_tree_only_stage_draws_no_row`.*
    #[test]
    fn the_events_row_needs_its_content() {
        let mut rows = Rows::on(StageKind::Events);
        rows.pre_lowering = false;
        let h = draw(rows);
        assert!(!h.state().gates.events, "a smooth model replays nothing");
        assert!(
            h.query_by_label("pre() lowering \u{25b6}").is_none(),
            "the Events row must not be drawn at all",
        );
    }

    /// A click lands in the caller's view field, which is the row's only output besides
    /// its gate.
    #[test]
    fn a_tab_click_lands_in_the_view() {
        let mut h = draw(Rows::on(StageKind::Dae));
        h.get_by_label("Tree").click();
        h.run_steps(2);
        assert_eq!(
            h.state().dae,
            DaeView::Tree,
            "the row owns the selection, so the click must land in `viewport.dae`",
        );

        let mut h = draw(Rows::on(StageKind::Flatten));
        h.get_by_label("Tree").click();
        h.run_steps(2);
        assert_eq!(h.state().flatten, FlattenView::Tree);
        h.get_by_label("Connections \u{25b6}").click();
        h.run_steps(2);
        assert_eq!(h.state().flatten, FlattenView::Connections);

        let mut h = draw(Rows::on(StageKind::Events));
        h.get_by_label("pre() lowering \u{25b6}").click();
        h.run_steps(2);
        assert_eq!(h.state().events, EventsView::PreLowering);
    }

    /// **The default sub-view is the leftmost tab of its row**, in every row.
    ///
    /// Flatten and DAE end with Tree and Events begins with it, which reads as two
    /// conventions until this rule is applied: Flatten opens on its readable view, DAE on
    /// `Equations`, Events on `Tree`, and each of those is drawn first. **The rule is
    /// invisible in any single row** — only a reader who compares all three can see it,
    /// which is exactly the kind of claim that belongs in a test rather than a comment.
    ///
    /// Asserted through the accessibility tree's `toggled` flag and the widget rects, so
    /// it fails if either the order or the default changes.
    #[test]
    fn the_default_sub_view_is_the_leftmost_tab_of_its_row() {
        for (stage, tabs) in [
            (StageKind::Flatten, FLATTEN_TABS),
            (StageKind::Dae, DAE_TABS),
            (StageKind::Events, EVENTS_TABS),
        ] {
            let h = draw(Rows::on(stage));
            let mut selected: Vec<&str> = Vec::new();
            let mut leftmost: Option<(&str, f32)> = None;
            for tab in tabs {
                let node = h
                    .query_by_label(tab)
                    .unwrap_or_else(|| panic!("{stage:?}: {tab:?} is not on screen"));
                if node.accesskit_node().toggled() == Some(Toggled::True) {
                    selected.push(tab);
                }
                let x = node.rect().min.x;
                if leftmost.is_none_or(|(_, best)| x < best) {
                    leftmost = Some((tab, x));
                }
            }
            assert_eq!(
                selected.len(),
                1,
                "{stage:?}: exactly one tab is selected at the default, got {selected:?}",
            );
            assert_eq!(
                selected[0],
                leftmost.expect("the row has tabs").0,
                "{stage:?}: the default sub-view must be the leftmost tab",
            );
        }
    }

    /// **A view the model no longer offers is clamped back to the landing tab**, so the
    /// row is never drawn with nothing selected and the capture never names a pane that is
    /// not on screen.
    ///
    /// # The path is ordinary use, not a broken link
    ///
    /// The sub-view is viewport state — a camera, which `clear_specimen_state`
    /// deliberately does not reset — so choosing a conditional tab on a specimen that has
    /// it and then opening a specimen that does not carries the selection across. Until
    /// 2026-08-21 the row drew the rest with nothing highlighted (the case was Source Map,
    /// which went on 2026-12-04). Doug ruled on it the day it was found: *"Accuracy is a
    /// requirement. And, consistency reduces my learning friction."*
    #[test]
    fn a_view_the_model_no_longer_offers_is_clamped_to_the_landing_tab() {
        let mut rows = Rows::on(StageKind::Flatten);
        rows.have.connections = false;
        rows.flatten = FlattenView::Connections;
        let h = draw(rows);
        assert_eq!(
            h.state().flatten,
            FlattenView::FlatEquations,
            "a Connections selection with no connections lands on the readable view",
        );
        assert_eq!(
            h.get_by_label("Flat equations").accesskit_node().toggled(),
            Some(Toggled::True),
            "and the fallback must be highlighted \u{2014} the row is never drawn blank",
        );

        let mut rows = Rows::on(StageKind::Flatten);
        rows.have = FlattenContent::default();
        rows.flatten = FlattenView::Connections;
        let h = draw(rows);
        assert_eq!(
            h.state().flatten,
            FlattenView::Tree,
            "with nothing beside it Flatten is its tree, so the selection must say so",
        );
    }

    /// **Events and Initialization need no clamp, and this is why** — both tabs are drawn
    /// whenever the row is, so no selection can name a missing one.
    ///
    /// Stated as a test rather than a comment because it is the *reason* those two rows
    /// differ from Flatten. If either ever grows a conditional tab this fails, which is
    /// the moment it would need a clamp of its own.
    #[test]
    fn the_events_row_has_no_conditional_tabs() {
        for v in EventsView::ALL {
            assert!(
                events_view_available(*v, true),
                "{v:?} must be offered whenever the Events row is drawn",
            );
        }
        let h = draw(Rows::on(StageKind::Events));
        for tab in EVENTS_TABS {
            assert!(h.query_by_label(tab).is_some(), "{tab:?} must be drawn");
        }
    }

    /// **The Instantiate row offers both tabs whenever it is drawn, and is drawn only on
    /// Instantiate with something to draw**: with no view (the compile stopped before
    /// Instantiate, or left no single root) there is no row and the stage shows its tree.
    #[test]
    fn the_instantiate_row_draws_only_with_a_view() {
        for v in InstantiateView::ALL {
            assert!(instantiate_view_available(*v, true), "{v:?} with a view");
        }
        assert!(instantiate_view_available(InstantiateView::Tree, false));
        assert!(!instantiate_view_available(InstantiateView::Anatomy, false));
        let mut view = InstantiateView::default();
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, (stage, have, view, ready): &mut (StageKind, bool, InstantiateView, bool)| {
                    *ready = instantiate_row_ui(
                        ui,
                        *stage,
                        *have,
                        view,
                        SummaryTab {
                            has: false,
                            on: &mut false,
                        },
                    );
                },
                (StageKind::Instantiate, true, view, false),
            );
        h.run_steps(2);
        assert!(h.state().3, "drawn on Instantiate with a view");
        assert!(h.query_by_label("Instances").is_some());
        assert!(h.query_by_label("Tree").is_some());
        h.get_by_label("Tree").click();
        h.run_steps(2);
        assert_eq!(h.state().2, InstantiateView::Tree);
        view = InstantiateView::default();
        for (stage, have) in [(StageKind::Instantiate, false), (StageKind::Flatten, true)] {
            let mut h =
                Harness::builder()
                    .with_size(egui::Vec2::new(1200.0, 900.0))
                    .build_ui_state(
                        |ui,
                         (stage, have, view, ready): &mut (
                            StageKind,
                            bool,
                            InstantiateView,
                            bool,
                        )| {
                            *ready = instantiate_row_ui(
                                ui,
                                *stage,
                                *have,
                                view,
                                SummaryTab {
                                    has: false,
                                    on: &mut false,
                                },
                            );
                        },
                        (stage, have, view, true),
                    );
            h.run_steps(2);
            assert!(!h.state().3, "no row on {stage:?} with have_view={have}");
            assert!(h.query_by_label("Instances").is_none());
        }
    }

    /// **The Simplify row is drawn only on Simplify with a recorded view**, and offers
    /// both tabs when it is.
    #[test]
    fn the_simplify_row_draws_only_with_a_view() {
        for v in SimplifyView::ALL {
            assert!(simplify_view_available(*v, true), "{v:?} with a view");
        }
        assert!(simplify_view_available(SimplifyView::Tree, false));
        assert!(!simplify_view_available(SimplifyView::Transforms, false));
        for (stage, have, drawn) in [
            (StageKind::Simplify, true, true),
            (StageKind::Simplify, false, false),
            (StageKind::Dae, true, false),
        ] {
            let mut h = Harness::builder()
                .with_size(egui::Vec2::new(1200.0, 900.0))
                .build_ui_state(
                    |ui, (stage, have, view, ready): &mut (StageKind, bool, SimplifyView, bool)| {
                        *ready = simplify_row_ui(
                            ui,
                            *stage,
                            *have,
                            view,
                            SummaryTab {
                                has: false,
                                on: &mut false,
                            },
                        );
                    },
                    (stage, have, SimplifyView::default(), false),
                );
            h.run_steps(2);
            assert_eq!(h.state().3, drawn, "{stage:?} with have_view={have}");
            assert_eq!(h.query_by_label("Transforms").is_some(), drawn);
        }
    }

    /// **The tree is available on all three stages whatever the compile produced**, so a
    /// link naming it is never refused.
    ///
    /// The same rule `App::structural_view_available_from_stage` states for
    /// `StructuralView::Tree`, and it is what makes "available" mean *"selecting this shows
    /// what it names"* rather than *"a tab is drawn"*: with no row at all, the stage falls
    /// back to the generic tree, which is exactly what `Tree` names.
    #[test]
    fn the_tree_is_available_whatever_the_compile_produced() {
        assert!(flatten_view_available(
            FlattenView::Tree,
            FlattenContent::default()
        ));
        assert!(events_view_available(EventsView::Tree, false));

        assert!(dae_view_available(DaeView::Tree, DaeContent::default()));
        assert!(!flatten_view_available(
            FlattenView::Connections,
            FlattenContent::default()
        ));
        assert!(!flatten_view_available(
            FlattenView::FlatEquations,
            FlattenContent::default()
        ));
        assert!(!dae_view_available(
            DaeView::Equations,
            DaeContent::default()
        ));
        assert!(!events_view_available(EventsView::PreLowering, false));
    }

    /// **A row with a Summary tab draws it first and selected, and the tabs trade the
    /// selection** (Doug, 2026-12-04): choosing a view leaves Summary, choosing Summary
    /// returns to it, and only one tab is ever lit. A stage without a summary is taken
    /// off it, so it can never be "on" a tab it does not draw.
    #[test]
    fn a_row_with_a_summary_tab_trades_the_selection_with_its_views() {
        struct State {
            view: FlattenView,
            on: bool,
            has: bool,
        }
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(
                |ui, st: &mut State| {
                    flatten_row_ui(
                        ui,
                        StageKind::Flatten,
                        FlattenContent {
                            view: true,
                            connections: true,
                        },
                        &mut st.view,
                        SummaryTab {
                            has: st.has,
                            on: &mut st.on,
                        },
                    );
                },
                State {
                    view: FlattenView::FlatEquations,
                    on: true,
                    has: true,
                },
            );
        h.run_steps(2);
        let lit = |h: &Harness<'_, State>| -> Vec<String> {
            ["Summary", "Flat equations", "Connections \u{25b6}", "Tree"]
                .into_iter()
                .filter(|t| {
                    h.query_by_label(t)
                        .is_some_and(|n| n.accesskit_node().toggled() == Some(Toggled::True))
                })
                .map(str::to_owned)
                .collect()
        };
        let summary_x = h.get_by_label("Summary").rect().min.x;
        assert!(
            summary_x < h.get_by_label("Flat equations").rect().min.x,
            "Summary is first"
        );
        assert_eq!(lit(&h), ["Summary"]);

        h.get_by_label("Tree").click();
        h.run_steps(2);
        assert_eq!(lit(&h), ["Tree"]);
        assert!(!h.state().on);
        assert_eq!(h.state().view, FlattenView::Tree);

        h.get_by_label("Summary").click();
        h.run_steps(2);
        assert_eq!(lit(&h), ["Summary"]);
        assert_eq!(
            h.state().view,
            FlattenView::Tree,
            "the view underneath is kept"
        );

        h.state_mut().has = false;
        h.run_steps(2);
        assert!(h.query_by_label("Summary").is_none());
        assert!(!h.state().on, "a stage with no summary is not left on one");
        assert_eq!(lit(&h), ["Tree"]);
    }
}
