//! **The stage-owned sub-view rows** — Flatten, DAE, Events, Instantiate.
//!
//! *(The DAE row is the old Flatten row's sheet half, moved 2026-12-04: the equation
//! sheet and source map are built from the typed DAE, so they belong to that stage. The
//! history below names Flatten where the defects happened; the conditional tabs it
//! describes are DAE's Source Map now, and Flatten's Connections.)*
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
//! tabs** — Source Map exists only when the sheet carries source spans, Connections only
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
//! [`events_view_available`], [`init_view_available`] — and it is consulted by **all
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
//! Flatten reads `Source & equations | Connections ▶ | Tree`, DAE `Equations | Source Map |
//! Tree`, and Events `Tree | …`, which looks like two different conventions until you
//! check [`Viewport::default`](crate::stage_view::Viewport): Flatten opens on its readable
//! view, DAE on `Equations`, Events on `Tree`. **The rule is "the default is leftmost",
//! and Tree's position is a consequence of it** — generic where it is the fallback, first
//! where it is the landing place. Asserted by
//! `the_default_sub_view_is_the_leftmost_tab_of_its_row`, because the rule is invisible in
//! any one row and only a reader who compares them can see it at all.

use eframe::egui;

use crate::stage_view::{DaeView, EventsView, FlattenView, InstantiateView};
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
    /// sheet there is nothing to put beside the tree, so no row is drawn at all.
    pub(crate) equation_sheet: bool,
    /// The sheet carries source spans, so equations can be shown beside the text they
    /// came from.
    pub(crate) source_map: bool,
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
        FlattenView::Source => have.view,
        FlattenView::Connections => have.connections,
    }
}

/// Whether a DAE sub-view will show what it names. See [`flatten_view_available`].
pub(crate) fn dae_view_available(v: DaeView, have: DaeContent) -> bool {
    match v {
        DaeView::Tree => true,
        DaeView::Equations => have.equation_sheet,
        DaeView::SourceMap => have.equation_sheet && have.source_map,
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
/// The clamp runs first, so a selection carried from a model that offered it to one that
/// does not falls back to the landing view rather than surviving in the capture while
/// another pane is on screen (see [`dae_row_ui`] for the stranding defect the clamp
/// exists for).
pub(crate) fn flatten_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have: FlattenContent,
    view: &mut FlattenView,
) -> bool {
    if stage != StageKind::Flatten {
        return false;
    }
    if !flatten_view_available(*view, have) {
        *view = if have.view {
            FlattenView::Source
        } else {
            FlattenView::Tree
        };
    }
    if !have.view && !have.connections {
        return false;
    }
    ui.horizontal(|ui| {
        // **Every tab is drawn iff the predicate approves it**, so a tab that exists and a
        // link that is honoured cannot disagree.
        for (v, label, hover) in [
            (
                FlattenView::Source,
                "Source & equations",
                Some(
                    "The model as written beside the equations Flatten made of it, grouped \
                     by origin; a connect line lights its connection set. The tree Flatten \
                     is given is the left column's other tab. The compilation report draws \
                     the same view.",
                ),
            ),
            (
                FlattenView::Connections,
                "Connections \u{25b6}",
                Some(
                    "Watch connect() statements become equations. A potential set \
                     of n variables yields n-1 equalities; a flow set of the same \
                     n yields one sum-to-zero equation (Kirchhoff).",
                ),
            ),
            (FlattenView::Tree, "Tree", None),
        ] {
            if !flatten_view_available(v, have) {
                continue;
            }
            let r = ui.selectable_value(view, v, label);
            if let Some(hover) = hover {
                r.on_hover_text(hover);
            }
        }
    });
    ui.separator();
    true
}

/// The DAE stage's sub-view row: the equation sheet, the source map, the tree.
///
/// Returns `dae_ready` — whether this stage has a sheet to offer, which is also what
/// the caller's pane dispatch gates on.
///
/// # Why this row clamps
///
/// **Source Map comes and goes with the model**, and `DaeView` lives in the
/// [`Viewport`](crate::stage_view::Viewport) — a camera, which `clear_specimen_state`
/// deliberately does not reset.
///
/// So before 2026-08-21 (when this row was Flatten's): choose **Source Map** on a specimen
/// that has one, open a specimen that does not, and the row drew `Equations | Tree` with
/// **nothing highlighted**, over a pane reading `(no source mapping available)`. **The same
/// shape as `report_sub_view`'s `AliasAnim` defect**, which is why the report stages have
/// both a stage-change default and `App::clamp_structural_sub_view`.
///
/// **The clamp here is the analogue of `default_sub_view_for`, not of the backstop, and
/// that is why it is silent.** The report stages' clamp notifies because after its 2026-08-19
/// fix nothing should reach it; this one runs on the ordinary path — a reader switching
/// specimens — where a notice would report the app working. `Equations` is the landing
/// view for the same reason `Viewport::default()` picks it.
///
/// The clamp runs **before** the caller's `apply_pending_view_and_seek`, so an `hrw://`
/// link still wins over it — the ordering `report_sub_view` documents for the same reason.
pub(crate) fn dae_row_ui(
    ui: &mut egui::Ui,
    stage: StageKind,
    have: DaeContent,
    view: &mut DaeView,
) -> bool {
    // The DAE stage offers the equation sheet alongside the tree.
    if stage != StageKind::Dae || !have.equation_sheet {
        return false;
    }
    // **The result check, not another guard.** Both doors that write this field consult
    // `dae_view_available`; this asks whether what they left is drawable, which is
    // what the report stages learned to do the hard way.
    if !dae_view_available(*view, have) {
        *view = DaeView::Equations;
    }
    ui.horizontal(|ui| {
        // **Every tab is drawn iff the predicate approves it**, so a tab that exists and a
        // link that is honoured cannot disagree.
        for (v, label) in [
            (DaeView::Equations, "Equations"),
            (DaeView::SourceMap, "Source Map"),
            (DaeView::Tree, "Tree"),
        ] {
            if dae_view_available(v, have) {
                ui.selectable_value(view, v, label);
            }
        }
    });
    ui.separator();
    true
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
) -> bool {
    // The Events stage offers a replay of `pre()` lowering beside the
    // tree — only when there is a trace to replay, so smooth models
    // never show an empty tab.
    if stage != StageKind::Events || !have_pre_lowering {
        return false;
    }
    ui.horizontal(|ui| {
        ui.selectable_value(view, EventsView::Tree, "Tree");
        ui.selectable_value(view, EventsView::PreLowering, "pre() lowering \u{25b6}")
            .on_hover_text(
                "Replay where the __pre__ parameter slots are manufactured. They \
                 appear in no source file: a `when` equation needs a value to hold \
                 when no branch fires, and a DAE cannot say \u{201c}unchanged\u{201d}.",
            );
    });
    ui.separator();
    true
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
) -> bool {
    if stage != StageKind::Instantiate || !have_view {
        return false;
    }
    ui.horizontal(|ui| {
        ui.selectable_value(view, InstantiateView::Anatomy, "Instances")
            .on_hover_text(
                "The instance tree beside the anatomy of the chosen part: its component \
                 instance, the class instance it owns, that body's equations quoted from \
                 source, and why each value is what it is. The compilation report draws \
                 the same view.",
            );
        ui.selectable_value(view, InstantiateView::Tree, "Tree");
    });
    ui.separator();
    true
}

// `init_row_ui` was deleted here 2026-11-04 — see the note where
// `init_view_available` stood, above.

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
    const FLATTEN_TABS: &[&str] = &["Source & equations", "Connections \u{25b6}", "Tree"];
    const DAE_TABS: &[&str] = &["Equations", "Source Map", "Tree"];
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
                    source_map: true,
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
                        flatten: flatten_row_ui(ui, r.stage, r.have, &mut r.flatten),
                        dae: dae_row_ui(ui, r.stage, r.dae_have, &mut r.dae),
                        events: events_row_ui(ui, r.stage, r.pre_lowering, &mut r.events),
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
        for tab in ["Equations", "Source Map"] {
            assert!(
                h.query_by_label(tab).is_none(),
                "Flatten must not offer {tab:?}: it draws the DAE's equation sheet",
            );
        }
    }

    /// The Source Map tab exists only when the sheet carries source spans.
    #[test]
    fn the_source_map_tab_needs_source_spans() {
        let mut rows = Rows::on(StageKind::Dae);
        rows.dae_have.source_map = false;
        let h = draw(rows);

        assert!(h.state().gates.dae, "the sheet is still there");
        assert!(
            h.query_by_label("Source Map").is_none(),
            "a sheet with no spans has no source map to show",
        );
        assert!(
            h.query_by_label("Equations").is_some(),
            "the rest of the row is unaffected",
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
            h.query_by_label("Source & equations").is_some(),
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
        h.get_by_label("Source Map").click();
        h.run_steps(2);
        assert_eq!(
            h.state().dae,
            DaeView::SourceMap,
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
    /// deliberately does not reset — so choosing **Source Map** on a specimen that has one
    /// and then opening a specimen that does not carries the selection across. Until
    /// 2026-08-21 the row drew `Equations | Tree` with nothing highlighted, over a pane
    /// reading `(no source mapping available)`. Doug ruled on it the day it was found:
    /// *"Accuracy is a requirement. And, consistency reduces my learning friction."*
    #[test]
    fn a_view_the_model_no_longer_offers_is_clamped_to_the_landing_tab() {
        let mut rows = Rows::on(StageKind::Dae);
        rows.dae_have.source_map = false;
        rows.dae = DaeView::SourceMap;
        let h = draw(rows);
        assert!(
            h.query_by_label("Source Map").is_none(),
            "precondition: Source Map has no tab for this model",
        );
        assert_eq!(h.state().dae, DaeView::Equations);
        assert_eq!(
            h.get_by_label("Equations").accesskit_node().toggled(),
            Some(Toggled::True),
            "and the fallback must be highlighted \u{2014} the row is never drawn blank",
        );

        let mut rows = Rows::on(StageKind::Flatten);
        rows.have.connections = false;
        rows.flatten = FlattenView::Connections;
        let h = draw(rows);
        assert_eq!(
            h.state().flatten,
            FlattenView::Source,
            "a Connections selection with no connections lands on the readable view",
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

    /// **A tab is drawn exactly when its predicate approves it**, across every combination
    /// of what a DAE compile can produce.
    ///
    /// This is the property the three doors share: the row draws what
    /// [`dae_view_available`] approves, `App::apply_pending_view_and_seek` honours a
    /// link the same predicate approves, and the clamp above rejects what it does not. **A
    /// row that answered the question its own way is how the link guard came to disagree
    /// with the tabs for nine days.**
    #[test]
    fn a_dae_tab_is_drawn_exactly_when_the_predicate_approves_it() {
        for source_map in [false, true] {
            let have = DaeContent {
                equation_sheet: true,
                source_map,
            };
            let mut rows = Rows::on(StageKind::Dae);
            rows.dae_have = have;
            let h = draw(rows);
            for (v, label) in [
                (DaeView::Equations, "Equations"),
                (DaeView::SourceMap, "Source Map"),
                (DaeView::Tree, "Tree"),
            ] {
                assert_eq!(
                    h.query_by_label(label).is_some(),
                    dae_view_available(v, have),
                    "{have:?}: {label:?} on screen disagrees with the predicate",
                );
            }
        }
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
                    *ready = instantiate_row_ui(ui, *stage, *have, view);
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
                            *ready = instantiate_row_ui(ui, *stage, *have, view);
                        },
                        (stage, have, view, true),
                    );
            h.run_steps(2);
            assert!(!h.state().3, "no row on {stage:?} with have_view={have}");
            assert!(h.query_by_label("Instances").is_none());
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
            FlattenView::Source,
            FlattenContent::default()
        ));
        assert!(!dae_view_available(
            DaeView::Equations,
            DaeContent::default()
        ));
        assert!(!events_view_available(EventsView::PreLowering, false));
    }
}
