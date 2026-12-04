//! **The unit tests for [`super`]** — every `#[cfg(test)]` block that used to be the
//! tail of `app.rs`, moved out on 2026-08-20. See
//! [`docs/app-split-plan.md`](../../docs/app-split-plan.md).
//!
//! # This is a size move, not a seam
//!
//! Nothing was refactored and no behaviour was touched: `app.rs` was 12,250 lines of
//! which **5,613 were test code**, every line from 6,638 to the end. Halving what a
//! session must hold to edit the file is the whole return. A later reader must not
//! mistake the step in the progress table for 5,613 lines of extraction work.
//!
//! # The mechanism, which needs no `#[path]` and no `mod.rs`
//!
//! Rust 2018 lets a *file* module own a subdirectory: `src/app.rs` declares
//! `#[cfg(test)] mod tests;` and the body lives in `src/app/tests.rs`. Three facts make
//! the move semantics-free, and each was checked rather than assumed:
//!
//! - **`super` still means `app`**, so every `use super::*;` is unchanged.
//! - **A child module sees its parent's private items** — the reason these tests can
//!   touch `App`'s private fields. That relationship is unchanged; it is the same one
//!   the block below already relies on.
//! - **An inherent `impl App` is legal in any module of the same crate**, so the
//!   test-only accessor block moves with the rest and its `pub(crate)` methods stay
//!   visible to `ui_tests` — a *sibling* of `app`, which is why they are `pub(crate)`
//!   rather than private in the first place.
//!
//! # Why the bulk block was FLATTENED into this file rather than nested
//!
//! The plan said "keep five blocks, moved verbatim". That was written before the
//! consequence was visible: this file *is* the module `app::tests`, so nesting the old
//! `mod tests { … }` inside it would rename ~140 test paths to `app::tests::tests::…`
//! and **falsify fifteen references** in `DECISIONS.md`, `docs/`, `arch_doc.rs`,
//! `doc_citations.rs` and `ui_tests.rs` that cite tests as `app::tests::<name>`. Those
//! are exactly the expired-comment class this refactor keeps finding.
//!
//! So the old `mod tests` body became this file's body — **every one of those paths is
//! byte-identical to what it was before the move**, which was verified by diffing
//! `cargo test --lib -- --list` across the change. The three smaller `tests_*` modules
//! stay nested (they gain a `tests::` prefix; nothing cites them) and the accessor
//! `impl` stays a sibling of them.
//!
//! Their `#[cfg(test)]` attributes are kept even though this file only exists under
//! `cfg(test)`. They are redundant, not false, and keeping them is what makes the diff
//! checkable as a pure move.

use super::*;

/// One history-operator site, for the two tests that stage a replay with plain data.
///
/// `PreLoweringAnimation::from_sites` is the only `CompileViewCaches` replay that can
/// be built without captured compiler frames, which is what makes Events ▸ pre()
/// lowering the cheap subject for those two. `IcPlanAnimation::from_report` used to
/// hold that place; it went with its view on 2026-11-04.
#[cfg(test)]
/// **Each site carries one step, because the frame count comes from the steps and not
/// from the sites.** `from_sites` emits `Start` plus one frame per *step*, so sites
/// with empty step lists produce a one-frame animation — which is how the first
/// version of this helper made a "three-site" fixture that could not seek to frame 2.
fn site(call: &str, line: usize) -> crate::pre_lowering_anim::PreLoweringSite {
    crate::pre_lowering_anim::PreLoweringSite {
        call: call.to_owned(),
        line: Some(line),
        lane: Some("Previous".to_owned()),
        generated: true,
        steps: vec![format!("{call} lowered")],
    }
}

#[cfg(test)]
impl App {
    /// pub(crate) so the headless UI tests in a sibling module can build an App.
    pub(crate) fn test_default() -> Self {
        Self::test_with_sender().0
    }

    // ---- Test-only accessors for the headless UI suite -------------------
    //
    // `app::tests` reaches `App`'s private fields because it is a child module.
    // `ui_tests` is a **sibling**, so it cannot — and the fix is not to widen the
    // fields. Production encapsulation is unchanged; these exist only under
    // `cfg(test)` and say so by name.

    /// Whether the right-hand side is showing the log rather than a stage.
    pub(crate) fn test_viewing_log(&self) -> bool {
        self.viewing_log
    }

    /// Select a fixture lab by file stem, as clicking it in the picker would.
    ///
    /// Reads the file immediately rather than waiting for the poll interval, so a
    /// headless test does not have to sleep to see the lab it just chose.
    pub(crate) fn test_select_fixture_lab(&mut self, stem: &str) -> bool {
        let Some(path) = bridge::fixture_labs()
            .into_iter()
            .find(|p| p.file_stem().and_then(|s| s.to_str()) == Some(stem))
        else {
            return false;
        };
        self.select_lab(LabSource::Fixture(path));
        self.lab.polled_at = None;
        self.poll_lab_file();
        self.lab.text().is_some()
    }

    /// Put the right-hand side on the log, as it is while a compile runs.
    pub(crate) fn test_view_log(&mut self) {
        self.viewing_log = true;
    }

    /// The left panel's share of the window, as last drawn.
    pub(crate) fn test_split_fraction(&self) -> Option<f32> {
        // **What was drawn**, not what is remembered — the two differ while the panel
        // is pinned, and a layout test is asking about the screen.
        self.split.last_rendered
    }

    /// The width the LHS content was laid out against, for comparison with the
    /// panel's own width — a gap between them is the content detaching from the
    /// divider.
    pub(crate) fn test_split_inner_width(&self) -> Option<f32> {
        self.split.inner_width
    }

    /// Whether a reset back to the 40/60 default is queued for the next paint.
    pub(crate) fn test_split_reset_pending(&self) -> bool {
        self.split.resetting()
    }

    /// Put a **flagged** stage on screen: a real artifact carrying an error beside it.
    ///
    /// The state that showed only the error until 2026-08-05 — `Stage::recovered`'s
    /// value is the last good artifact *plus* an `error` key, and the pane rendered
    /// the summary in place of the tree. Doug found it running `failure-typecheck.md`.
    pub(crate) fn test_set_flagged_stage_with_artifact(&mut self, kind: StageKind) {
        self.stage = kind;
        self.model = Some("Fixture".to_owned());
        self.selected = Some(PathBuf::from("Fixture.mo"));
        *self.stages.get_mut(kind) = crate::worker::Stage::recovered(
            serde_json::json!({
                "components": { "small": { "kind": "Real" } },
                "error": { "kind": "typecheck", "message": "dimension mismatch 2 vs 3" },
            }),
            "typecheck: 1 diagnostic(s)",
        );
    }

    /// Put a **failed** stage on screen whose value is nothing but an error.
    ///
    /// The contrast case for [`test_set_flagged_stage_with_artifact`]: there is no
    /// artifact, so the summary is the whole content and no tree should appear.
    pub(crate) fn test_set_failed_stage_error_only(&mut self, kind: StageKind) {
        self.stage = kind;
        self.model = Some("Fixture".to_owned());
        self.selected = Some(PathBuf::from("Fixture.mo"));
        *self.stages.get_mut(kind) = crate::worker::Stage::err_with_details(
            serde_json::json!({
                "kind": "todae",
                "message": "unbalanced model: 2 equations, 3 unknowns",
            }),
            "unbalanced model",
        );
    }

    /// Put lab text on screen **without touching the disk**.
    ///
    /// **Added 2026-08-05, because two tests were reading the live Answer.**
    /// `.hrw-bridge/answer.md` was gitignored and ephemeral by construction, and
    /// `a_station_needing_a_specimen_is_refused_with_a_visible_notice` and
    /// `a_lab_link_acts_when_clicked_in_isolation` both clicked a link that happened
    /// to be in whatever answer was last written. **They passed for months on content
    /// no one had chosen**, and broke the moment an answer was written that did not
    /// contain that link.
    ///
    /// A test whose fixture is a scratch file is not testing what it says it tests.
    ///
    /// **The selection is a fixture path that does not exist** since the Answer was
    /// removed (2026-11-07). Nothing reads it: the text comes from `cached`, and the
    /// `polled_at` below keeps a poll from noticing the path is not in the list.
    pub(crate) fn test_set_lab_text(&mut self, markdown: &str) {
        self.lab.selected = Some(LabSource::Fixture(PathBuf::from(
            "test-injected-lab-text.md",
        )));
        self.lab.cached = Some((markdown.to_owned(), std::time::SystemTime::now()));
        // Far in the future so `poll` does not immediately re-read the real file and
        // replace what this just set.
        self.lab.polled_at = Some(std::time::Instant::now());
        self.ui_mode = UiMode::Lab;
    }

    /// Drive the "Show in the Modelica source" verb, as the context menu does.
    pub(crate) fn test_dispatch_show_source(&mut self, line: u32) {
        self.dispatch_hrw_link(HrwLink::ShowSource(Some(line)));
    }

    /// The line a jump landed on, washed in the source view.
    pub(crate) fn test_source_jump_line(&self) -> Option<u32> {
        self.source.jump_line
    }

    /// Whether the source view is the visible specimen detail.
    pub(crate) fn test_specimen_detail_is_source(&self) -> bool {
        self.specimen_detail == SpecimenDetail::Source
    }

    /// Reset per-specimen state, as loading a different model does.
    pub(crate) fn test_clear_specimen_state(&mut self) {
        self.clear_specimen_state(false);
    }

    pub(crate) fn test_stage(&self) -> StageKind {
        self.stage
    }

    pub(crate) fn test_model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub(crate) fn test_selected_name(&self) -> Option<String> {
        self.selected.as_ref().map(|p| p.display().to_string())
    }

    pub(crate) fn test_selection_is_library(&self) -> bool {
        self.selected_is_library
    }

    pub(crate) fn test_set_filter(&mut self, s: &str) {
        self.model_list.filter = s.to_owned();
    }

    /// Populate the HRW specimen list without touching the filesystem.
    ///
    /// **Also parks the scratch poll**, which would otherwise fire on the first
    /// frame, see a bridge directory that disagrees with this injected list, and
    /// `rescan()` it straight back to empty from a `specimen_dir` no test sets.
    ///
    /// Not hypothetical: the first version of the divider tests passed
    /// **vacuously** because of it — "no specimen row is rendered" is true of a
    /// collapsed section and equally true of a list with nothing in it. The
    /// identical trap took the corpus test earlier the same day.
    /// Put a specimen's source on screen and aim a programmatic scroll at a line,
    /// without a compile.
    pub(crate) fn test_set_source(&mut self, text: &str, scroll_to_line: u32) {
        self.selected = Some(PathBuf::from("Fixture.mo"));
        self.source.text = Some(text.to_owned());
        self.source.highlight = None;
        self.source.scroll_target = Some(scroll_to_line);
        self.specimen_detail = SpecimenDetail::Source;
    }

    pub(crate) fn test_source_scroll_offset(&self) -> egui::Vec2 {
        self.source.scroll_offset
    }

    /// Show the Purpose tab, with the given model and selection.
    ///
    /// Both are inputs to `purpose_placeholder`, which picks a *different* message
    /// for each combination — so a test that sets only one is testing a state the
    /// pane does not distinguish.
    pub(crate) fn test_show_purpose(&mut self, model: Option<&str>, selected: Option<&str>) {
        self.specimen_detail = SpecimenDetail::Purpose;
        self.model = model.map(str::to_owned);
        self.selected = selected.map(PathBuf::from);
    }

    /// Put a library model on screen whose declaring file could not be read.
    pub(crate) fn test_set_library_source_error(&mut self, qualified: &str, why: &str) {
        self.selected = Some(PathBuf::from(qualified));
        self.selected_is_library = true;
        self.specimen_detail = SpecimenDetail::Source;
        self.source.text = None;
        self.source.library_error = Some(why.to_owned());
    }

    /// Put a library model on screen with its declaring file's text.
    pub(crate) fn test_set_library_source(&mut self, qualified: &str, uri: &str, text: &str) {
        self.selected = Some(PathBuf::from(qualified));
        self.selected_is_library = true;
        self.specimen_detail = SpecimenDetail::Source;
        self.model = Some(qualified.rsplit('.').next().unwrap_or(qualified).to_owned());
        self.source.library_uri = Some(uri.to_owned());
        self.source.library_error = None;
        self.source.text = Some(text.to_owned());
        self.source.highlight = None;
    }

    /// Select a **library** model whose text has not arrived from the worker yet.
    ///
    /// The state that used to make the source pane read a qualified name off disk,
    /// get an empty string, and print "Select a specimen to view its source" while a
    /// model was selected.
    pub(crate) fn test_select_library_awaiting_source(&mut self, qualified: &str) {
        self.selected = Some(PathBuf::from(qualified));
        self.selected_is_library = true;
        self.specimen_detail = SpecimenDetail::Source;
        self.source.text = None;
        self.source.library_error = None;
        self.source.load_error = None;
    }

    /// What the source pane would say, given the current state.
    pub(crate) fn test_source_load_error(&self) -> Option<&str> {
        self.source.load_error.as_deref()
    }

    /// Put a message in the status bar, as any refusal or result would.
    pub(crate) fn test_set_notice(&mut self, s: &str) {
        self.notice = Some(s.to_owned());
    }

    /// Fill the compilation log and open the log view.
    pub(crate) fn test_set_log(&mut self, lines: &[(crate::worker::LogLevel, &str)]) {
        self.log_entries = lines
            .iter()
            .enumerate()
            .map(|(i, (level, message))| LogEntry {
                elapsed_secs: i as f64 * 0.1,
                level: *level,
                message: (*message).to_owned(),
                depth: 0,
            })
            .collect();
        self.viewing_log = true;
    }

    /// Show the log view with nothing in it.
    pub(crate) fn test_view_empty_log(&mut self) {
        self.log_entries.clear();
        self.viewing_log = true;
    }

    pub(crate) fn test_set_specimen_files(&mut self, names: &[&str]) {
        self.model_list.files = names.iter().map(PathBuf::from).collect();
        self.model_list.polled_at = Some(std::time::Instant::now());
    }

    pub(crate) fn test_set_ui_mode_specimen(&mut self) {
        self.ui_mode = UiMode::Specimen;
    }

    /// Push a navigation entry, as **↪ Go to *Class*** would.
    ///
    /// **The navigation view is the branch of `central_panel_ui` that draws no tab
    /// row**, so anything added to the stage side above can miss it silently — which
    /// is exactly what the Question Bar did until it was made unconditional.
    pub(crate) fn test_push_nav(&mut self, name: &str) {
        self.nav.push(NavEntry {
            name: name.to_owned(),
            value: serde_json::json!({}),
            def_index: BTreeMap::new(),
        });
    }

    /// Drive a link the way a lab click would, without a rendered hyperlink.
    pub(crate) fn follow_link_for_test(&mut self, url: &str) {
        if let Some(link) = parse_hrw_link(url) {
            self.dispatch_hrw_link(link);
        }
    }

    /// Seed a captured lab passage, as pressing 🎯 would leave it.
    ///
    /// **Sets the point directly rather than driving the button**, deliberately: the
    /// capture needs a real label selection, which a headless harness cannot make, and
    /// the copy round trip is already pinned by
    /// [`the_copy_catcher_runs_after_plugins_registered_before_it`]. What is untested
    /// without this is the last hop — whether the bar *renders* what was captured.
    pub(crate) fn test_point_at_lab_passage(&mut self, lab: &str, text: &str) {
        let seq = self.context.next_seq();
        self.context.pointed_at = Some(PointedAt {
            seq,
            target: text.to_owned(),
            kind: PointKind::Selection {
                origin: crate::pointing::PointOrigin::LabProse {
                    lab: lab.to_owned(),
                },
                in_source: true,
            },
            stage: None,
            request: None,
        });
    }

    /// Put the right-hand side into the state a run-into lab would leave.
    pub(crate) fn test_set_session_state(&mut self, specimen: &str, model: &str, stage: StageKind) {
        self.selected = Some(PathBuf::from(specimen));
        self.model = Some(model.to_owned());
        self.stage = stage;
        // **Seeded, because a run state implies the source was read.** These
        // fixtures name files that do not exist (`RcCircuit.mo`), which was harmless
        // only while a failed read silently produced an empty string. Once the sweep
        // made that failure visible (2026-08-04) the pane began reporting it, which
        // is correct — and a fixture in a state the real app cannot reach is testing
        // something that does not happen.
        //
        // The text deliberately does **not** contain the model name: several tests
        // assert on the *Question Bar* by looking for the specimen name, and any
        // source on screen would give them a second match. That coupling is itself
        // fragile and is logged in the UI-testing debt.
        self.source.text = Some("// (fixture source)\n".to_owned());
        self.source.load_error = None;
    }

    /// Seed one equation-sheet row, so a harness frame has something to publish.
    ///
    /// Index 0 deliberately, so the assertion can look for the literal `f_x[0]` — the
    /// id form the other views use.
    pub(crate) fn test_set_equation_sheet_for_publish(&mut self) {
        self.viewport.dae = DaeView::Equations;
        self.cached_equation_sheet = Some(equation_sheet::EquationSheet {
            groups: vec![(
                equation_sheet::EquationCategory::Connection,
                vec![equation_sheet::FormattedEquation {
                    index: 0,
                    text: "0 = src.p.v - R.p.v".to_owned(),
                    origin: "connection equation".to_owned(),
                    category: equation_sheet::EquationCategory::Connection,
                    source_lines: vec![],
                }],
            )],
            n_equations: 1,
            ..equation_sheet::EquationSheet::default()
        });
    }

    /// Drop the model name, leaving the selection: the mid-compile state.
    pub(crate) fn test_clear_model(&mut self) {
        self.model = None;
    }

    fn test_with_sender() -> (Self, std::sync::mpsc::Sender<FromWorker>) {
        let (tx, _) = std::sync::mpsc::channel();
        let (from_tx, rx) = std::sync::mpsc::channel();
        let app = App {
            // No end-of-pass callback in a bare test App, so nothing ever fills it.
            copy_sink: Default::default(),
            // `None` is the shipped default: HRW overrides no model's tolerance.
            sim_tolerance: None,
            last_selection: None,
            worker: Worker {
                tx,
                rx,
                send_failed: false,
            },
            libraries_text: String::new(),
            library_status: String::new(),
            libraries_busy: false,
            // **An empty `dir`, unlike the real default.** A test must not scan
            // the developer's `specimens/`, or its results depend on what is
            // checked out.
            model_list: ModelListState {
                dir: String::new(),
                ..ModelListState::default()
            },
            selected_is_library: false,
            selected: None,
            compiling: false,
            model: None,
            stages: StageBundle::default(),
            stage: StageKind::Parse,
            def_index: BTreeMap::new(),
            nav: Vec::new(),
            nav_loading: None,
            nav_error: None,
            notice: None,
            ui_mode: UiMode::Lab,
            specimen_detail: SpecimenDetail::default(),
            show_settings: false,
            show_help: false,
            show_about: false,
            report_open: None,
            // The real table, not an empty one: a test app whose tooltips are all absent
            // cannot notice a tooltip regression, and loading it is a `serde_json` parse
            // of an embedded string.
            field_help: crate::field_help::FieldHelp::load(),
            viewport: Viewport::default(),
            log_entries: Vec::new(),
            viewing_log: false,

            tracing_enabled: false,
            simulation: Stage::default(),
            sim_data: None,
            sim_running: false,
            sim_error: None,
            sim_t_end: 2.0,
            stage_views: StageViewCaches::default(),
            cached_equation_sheet: None,
            identifier_index: None,
            find: Default::default(),
            frames: CompileFrames::default(),
            cached_flat: None,
            compile_views: CompileViewCaches::default(),
            cached_dae: None,
            commonmark_cache: egui_commonmark::CommonMarkCache::default(),
            problem_lines: Vec::new(),
            split: SplitState::default(),
            context: QuestionBarState::default(),
            source: SourceViewState::default(),
            lab: LabState::default(),
            aim_at_equation: None,
            seek_frame: None,
            cached_purpose_notes: HashMap::new(),
            known_variables: None,
            declaring_classes: HashMap::new(),
            pending_live_debug: None,
            live_breakpoint_armed: false,
            pending_stage: None,
            pending_sub_view: None,
            // **Done, so a test App can never arm the live-trace anchor.**
            //
            // This said "Tests drive `tick_prewarm` explicitly; nothing is armed
            // for them" and was **false**: `frame_ui` calls `tick_prewarm` on
            // every frame, so each `egui_kittest` harness armed a real breakpoint
            // in Doug's editor on its first paint — `.hrw-bridge/` is his running
            // VS Code's directory, not a fixture. He reported the breakpoint
            // twice; the first two fixes moved *tests* off the watched path and
            // missed this one, because no test body mentions the pre-warm at all.
            //
            // Isolation by construction beats isolation by convention: a source
            // check can only see what a test names, and this arrived through the
            // frame loop. `prewarm_arms_awaits_ack_then_removes` opts back in
            // deliberately, against a temp path.
            prewarm: Prewarm::Done,
            // **Never watching, for the reason directly above.** `.hrw-bridge/` is
            // Doug's running HRW's directory; a test App that polled his screenshot
            // request file would dispatch its links inside the harness and fire
            // viewport commands at a window that is not there. See
            // `screenshot::ScreenshotState::watching`.
            shots: crate::screenshot::ScreenshotState::for_tests(),
            notice_seq: 0,
            pane_rect: None,
        };
        (app, from_tx)
    }
}

/// **The find bar's arrows cross stages in pipeline order**, switching the stage
/// tab, leaving the log, showing the stage's tree, and asking the tree to open to
/// the match. (Until 2026-12-03 the arrows cycled within the current stage; the
/// report's cross stages, and the two now work alike.)
#[test]
fn find_steps_cross_stages_and_land_in_the_tree() {
    let mut app = App::test_default();
    app.stages.flatten.value = Some(serde_json::json!({
        "variables": { "emf.w": 1 },
        "equations": [{ "text": "emf.w - der(emf.phi)" }, { "text": "emf.k * emf.w" }],
    }));
    app.stages.structural.value = Some(serde_json::json!({ "matching": [{ "unknown": "emf.w" }] }));
    app.stages.parse.value = Some(serde_json::json!({ "classes": { "M": { "name": "M" } } }));
    app.stage = StageKind::Parse;
    app.viewing_log = true;
    app.find.name = Some("emf.w".to_owned());

    app.step_find(true);
    assert_eq!(
        app.stage,
        StageKind::Flatten,
        "the first match is in Flatten"
    );
    assert!(!app.viewing_log, "a jump shows the IR, not the log");
    assert_eq!(
        app.pending_sub_view,
        Some(SubView::Flatten(FlattenView::Tree)),
        "a stage with sub-views must show its tree for the jump to land"
    );
    assert!(app.context.jump_target.is_some());
    assert_eq!(app.find.status(), "match 1 of 4");

    app.step_find(true);
    app.step_find(true);
    app.step_find(true);
    assert_eq!(
        app.stage,
        StageKind::Structural,
        "the fourth match is in Structural"
    );
    app.step_find(true);
    assert_eq!(
        app.stage,
        StageKind::Flatten,
        "and forward from the last wraps"
    );

    // Nothing found: the arrows do nothing.
    app.find.name = None;
    app.context.jump_target = None;
    app.step_find(true);
    assert!(app.context.jump_target.is_none());
}

/// **Typing a name finds it only if it is one of the model's variables.** A name
/// the model does not have is refused, said beside the box, and changes nothing.
#[test]
fn a_typed_name_is_found_only_if_the_model_has_it() {
    let mut app = App::test_default();
    app.find.names = vec!["emf.w".to_owned()];
    app.find_typed("emf.x".to_owned());
    assert_eq!(app.find.name, None);
    assert_eq!(
        app.find.message.as_deref(),
        Some("\"emf.x\" is not a variable of this model")
    );
    app.find_typed("emf.w".to_owned());
    assert_eq!(app.find.name.as_deref(), Some("emf.w"));
    assert_eq!(
        app.find.message, None,
        "the refusal is cleared by a real find"
    );
}

/// The empty-context hint must name a gesture that is actually available.
///
/// Regression for the exact state Doug hit: start HRW, switch to Specimen
/// mode, load a specimen. The first version of the hint said "left-click a
/// node to point at it, or right-click a variable name to follow it" and was
/// wrong twice over — the log view was showing so there was no tree and no
/// node, and the only clickable things on screen were source identifiers,
/// which are LEFT-click-to-follow.
///
/// A hint naming an unavailable gesture is worse than no hint, and it is the
/// same defect the Question Bar exists to prevent: a confident statement that
/// does not match the state.
#[test]
fn the_empty_hint_names_only_gestures_that_are_available() {
    let mut app = App::test_default();

    // The state Doug hit: specimen loaded, log showing, source on the left,
    // a compile finished so identifiers are underlined.
    app.ui_mode = UiMode::Specimen;
    app.specimen_detail = SpecimenDetail::Source;
    app.viewing_log = true;
    app.identifier_index = Some(identifier_index::IdentifierIndex::default());

    let hint = app.empty_context_hint();
    assert!(
        hint.contains("left-click an underlined identifier"),
        "must name the gesture that works here: {hint}",
    );
    assert!(
        !hint.contains("right-click"),
        "the source view has no context menu; naming one is the original bug: {hint}",
    );
    assert!(
        !hint.contains("a node to point at"),
        "no tree is showing, so there is no node to left-click: {hint}",
    );
    assert!(
        hint.contains("stage tab"),
        "the way to an IR view is a tab: {hint}"
    );

    // Before the compile lands there is no index, so nothing is underlined
    // and that gesture must not be offered.
    app.identifier_index = None;
    let hint = app.empty_context_hint();
    assert!(
        !hint.contains("underlined"),
        "nothing is clickable yet: {hint}"
    );

    // With a stage view open instead of the log, pointing is available.
    app.viewing_log = false;
    let hint = app.empty_context_hint();
    assert!(hint.contains("a node to point at"), "{hint}");
    assert!(!hint.contains("stage tab"), "a tab is already open: {hint}");
}

/// Recompiling the same specimen must not destroy the assembled context.
///
/// The workflow this broke: point at a node, ask for breakpoints, then
/// recompile to hit them — and the recompile wiped the very context that
/// motivated the breakpoints. Doug hit it the first time the breakpoints
/// actually fired.
///
/// Switching to a *different* specimen must still clear, because a key-path
/// addresses one model's IR and means nothing in another's.
#[test]
fn reselecting_the_same_specimen_keeps_the_context_but_switching_clears_it() {
    let (mut app, _tx) = App::test_with_sender();
    let motor = PathBuf::from("specimens/MotorWithBrake.mo");

    app.selected = Some(motor.clone());
    app.context.pointed_at = Some(PointedAt {
        seq: 1,
        target: "components.src.V".to_owned(),
        kind: PointKind::Stage,
        stage: Some(StageKind::Flatten),
        request: None,
    });
    app.find.name = Some("emf.w".to_owned());

    app.open(motor.clone());
    assert!(
        app.context.pointed_at.is_some(),
        "a reselect must keep the point"
    );
    assert_eq!(app.find.name.as_deref(), Some("emf.w"), "and the follow");

    // The matches belonged to the old IR and must not be reused, even though
    // the name being found is unchanged.
    assert!(
        app.find.counts.is_empty(),
        "stale matches must be invalidated"
    );

    app.open(PathBuf::from("specimens/BouncingBall.mo"));
    assert!(
        app.context.pointed_at.is_none(),
        "a different specimen clears the point"
    );
    assert!(app.find.name.is_none(), "and the follow");
}

/// A retained point that no longer resolves is dropped, and says so.
///
/// Keeping it would leave the Question Bar naming a node that does not exist
/// and the emitted `node.subtree` as `null` — a confident claim about
/// nothing. A stage point cannot dangle, so it survives.
#[test]
fn a_retained_point_that_no_longer_resolves_is_dropped_out_loud() {
    let (mut app, _tx) = App::test_with_sender();
    app.stages.flatten.value = Some(serde_json::json!({ "variables": { "emf.w": 1 } }));

    // Addresses something the new IR does not have.
    app.context.pointed_at = Some(PointedAt {
        seq: 1,
        target: "variables.gone".to_owned(),
        kind: PointKind::Node(vec![Seg::Key("variables".into()), Seg::Key("gone".into())]),
        stage: Some(StageKind::Flatten),
        request: None,
    });
    app.revalidate_point_against_new_ir();
    assert!(
        app.context.pointed_at.is_none(),
        "a dangling point must not be kept"
    );
    let notice = app.notice.as_deref().unwrap_or_default();
    assert!(
        notice.contains("point dropped"),
        "the drop must be stated: {notice}"
    );
    assert!(
        notice.contains("variables.gone"),
        "and must name what was lost: {notice}"
    );

    // One that still resolves survives untouched.
    app.notice = None;
    app.context.pointed_at = Some(PointedAt {
        seq: 2,
        target: "variables.emf.w".to_owned(),
        kind: PointKind::Node(vec![Seg::Key("variables".into()), Seg::Key("emf.w".into())]),
        stage: Some(StageKind::Flatten),
        request: None,
    });
    app.revalidate_point_against_new_ir();
    assert!(
        app.context.pointed_at.is_some(),
        "a resolvable point survives a recompile"
    );
    assert!(app.notice.is_none(), "and says nothing");

    // A stage point cannot dangle — there is always a stage.
    app.context.pointed_at = Some(PointedAt {
        seq: 3,
        target: "stage".to_owned(),
        kind: PointKind::Stage,
        stage: Some(StageKind::Parse),
        request: None,
    });
    app.revalidate_point_against_new_ir();
    assert!(
        app.context.pointed_at.is_some(),
        "a stage point always resolves"
    );
}

/// Every live-debug variant must be recognised by the arming machinery.
///
/// Regression for the Debug button doing **nothing** on the `pre()`-lowering
/// view. `live_debug_poll` and `is_arming` compared variants by a
/// hand-written list of matching pairs — `(Matching, Matching) | (Tarjan,
/// Tarjan) | (Reduction, Reduction)` — so a fourth variant compiled cleanly
/// and silently never matched. No error, no arming badge, no session.
///
/// Iterating `ALL` rather than naming variants keeps this honest: a fifth
/// view added without touching the arming code still gets checked here,
/// which is the point. Derived `PartialEq` is what makes it pass, but the
/// test is what makes the next omission loud.
#[test]
fn every_live_debug_variant_is_recognised_while_arming() {
    for &variant in PendingLiveDebug::ALL {
        let mut app = App::test_default();
        assert!(
            !app.is_arming(variant),
            "{variant:?} must not arm on its own"
        );

        app.pending_live_debug = Some((std::time::Instant::now(), variant));
        assert!(
            app.is_arming(variant),
            "{variant:?} armed but not recognised"
        );

        // ...and must not be mistaken for any other view's session.
        for &other in PendingLiveDebug::ALL {
            if other != variant {
                assert!(
                    !app.is_arming(other),
                    "{variant:?} armed, but {other:?} also reported arming",
                );
            }
        }
    }
}

/// No view may offer a live Debug session before its data exists.
///
/// The gate answers three questions at once, and this is the one with a
/// wrong answer that is *silent*: an enabled Debug button on a bare app arms
/// a breakpoint for an algorithm that has nothing to run on, and the reader
/// sees an "Arming…" badge that never becomes a session.
///
/// **Iterating `ALL` is the point, as it is in
/// `every_live_debug_variant_is_recognised_while_arming`.** Until the gate
/// existed, this composition — "has the data" AND "not already busy" — was
/// written out once per view, so it could only have been checked six times
/// by name, and a seventh view would have been checked zero times.
///
/// It touches no bridge file: with `pending_live_debug` unset,
/// `live_debug_poll` returns before it looks for an ack.
#[test]
fn no_variant_enables_debug_without_its_data() {
    let ctx = egui::Context::default();
    for &variant in PendingLiveDebug::ALL {
        let mut app = App::test_default();
        let gate = app.live_debug_gate(&ctx, variant, |a| &a.stage_views.matching_anim);
        assert!(
            !gate.debug_enabled,
            "{variant:?} offered Debug with no data loaded"
        );
        assert!(!gate.arming, "{variant:?} reported arming unprompted");
        assert!(
            !gate.spawn_live,
            "{variant:?} asked for a live session nobody requested"
        );
    }
}

/// **The badge and the spawn must be true on the SAME frame.**
///
/// [`App::live_debug_gate`]'s doc calls its order load-bearing; this is the
/// assertion that claim was missing. `live_debug_poll` clears
/// `pending_live_debug` on the frame the ack lands, so a gate that polled
/// *before* asking `is_arming` would report `arming: false` on exactly that
/// frame — and the live animation does not exist yet, because the caller
/// constructs it from `spawn_live`, after the gate returns. The result is one
/// frame in which a view mid-handshake claims nothing is happening.
///
/// **Nothing observable fails when that regresses**: the session still
/// starts and the animation still runs. That is the must-fire rule's own
/// shape — the only way to catch it is to look at the frame directly.
///
/// **This test is why [`App::live_debug_gate_at`] exists.** Reaching this
/// frame means making an ack land, and `.hrw-bridge/breakpoint-ack.json` is
/// shared by the whole suite — which is why the two tests that do use it each
/// have to be one function covering several paths, to avoid racing
/// themselves. Its own file costs nothing and races nobody.
#[test]
fn the_arming_badge_survives_the_frame_its_ack_lands() {
    let ctx = egui::Context::default();
    let ack = std::env::temp_dir().join("hrw-gate-order-ack.json");
    let _ = std::fs::remove_file(&ack);

    let (mut app, _tx) = App::test_with_sender();
    app.pending_live_debug = Some((std::time::Instant::now(), PendingLiveDebug::Matching));

    // A positive verdict, so the poll ends the wait on this very call
    // rather than requesting another repaint.
    std::fs::write(&ack, r#"{"version":2,"breakpointPresent":true}"#).unwrap();

    let gate = app.live_debug_gate_at(
        &ctx,
        PendingLiveDebug::Matching,
        |a| &a.stage_views.matching_anim,
        &ack,
    );

    assert!(
        gate.spawn_live,
        "the ack landed, so this is the frame the algorithm thread starts"
    );
    assert!(
        gate.arming,
        "\u{2026}and the badge must still be lit on that frame \u{2014} \
             `is_arming` is read BEFORE `live_debug_poll` consumes the handshake, \
             and swapping those two lines blanks the badge for one frame with no \
             other symptom"
    );
    assert!(
        app.pending_live_debug.is_none(),
        "the poll did consume the handshake \u{2014} without that, the \
             assertion above would pass for the wrong reason"
    );

    let _ = std::fs::remove_file(&ack);
}

/// Every combination of the two primitives must be reachable, and the
/// emitted file must describe each one honestly.
///
/// Doug asked directly ("So there is now support for all combinations of
/// context?") after the point became clearable. Reading the code says yes;
/// this says yes and keeps saying it. Four states, and the two that used to
/// be wrong are the ones with no point: **follow-only** emitted
/// `kind: "stage"`, attributing a subject the user never chose, and
/// **neither** was unreachable at all because the point could not be cleared.
///
/// Reads `.hrw-bridge/focus.json` because the file is the artifact that
/// matters — asserting on app fields would pass even if emission were broken,
/// which is precisely the bar/file disagreement this design keeps hitting.
#[test]
fn every_point_and_follow_combination_emits_honestly() {
    fn emitted() -> Value {
        let path = std::path::Path::new(bridge::BRIDGE_DIR).join("focus.json");
        let text = std::fs::read_to_string(path).expect("focus.json should exist");
        serde_json::from_str(&text).expect("focus.json should be valid JSON")
    }
    fn a_point() -> PointedAt {
        PointedAt {
            seq: 1,
            target: "components.src.V".to_owned(),
            kind: PointKind::Stage,
            stage: Some(StageKind::Flatten),
            request: None,
        }
    }

    let (mut app, _tx) = App::test_with_sender();

    // 1. Neither. Nothing is claimed at all.
    app.emit_context();
    let doc = emitted();
    assert_eq!(
        doc["kind"],
        serde_json::json!("none"),
        "no point must not become a stage"
    );
    assert!(
        doc.get("tracking").is_none(),
        "no tracking section exists any more"
    );
    // `request` belongs to the point. With no point, defaulting it to
    // "explain" would claim an intent the user never expressed — the same
    // species of phantom as the `kind: "stage"` this test was written for.
    assert!(
        doc["request"].is_null(),
        "no point means no request: {}",
        doc["request"]
    );

    // 2. Finding a variable with nothing pointed at: still nothing assembled,
    //    because finding is navigation, not context (2026-12-03).
    app.set_tracked_identifier("h".to_owned());
    app.emit_context();
    let doc = emitted();
    assert_eq!(doc["kind"], serde_json::json!("none"));
    assert!(
        doc.get("tracking").is_none(),
        "a found variable is not context"
    );
    assert!(doc["request"].is_null());

    // 3. A point, while finding: the point is the whole context.
    app.context.pointed_at = Some(a_point());
    app.emit_context();
    let doc = emitted();
    assert_eq!(doc["kind"], serde_json::json!("stage"));
    assert!(doc.get("tracking").is_none());
    // **This assertion PINNED the defect until 2026-11-07.** It read
    // `assert_eq!(doc["request"], json!("explain"), "a point does carry one")` — so
    // the suite actively enforced that pointing presumes a verb, and the presumption
    // could not have been removed without this line failing. Doug's ruling inverts
    // it: a point is a noun, and carries a verb only when a gesture declared one.
    assert!(
        doc["request"].is_null(),
        "a point is a NOUN: it carries no verb unless a gesture declared one",
    );

    // 4. Point only — reached by dropping the follow, which must not
    //    disturb the point.
    app.set_tracked_identifier("h".to_owned()); // toggles it off
    assert!(
        app.find.name.is_none(),
        "clicking the followed name again clears it"
    );
    let doc = emitted();
    assert_eq!(doc["kind"], serde_json::json!("stage"));
    assert!(doc.get("tracking").is_none());
    assert!(
        app.context.pointed_at.is_some(),
        "dropping the follow must not drop the point"
    );

    // ...and back to neither, by clearing the point.
    app.context.pointed_at = None;
    app.context.point_error = None;
    app.context.context_seq = app.context.next_seq();
    app.emit_context();
    let doc = emitted();
    assert_eq!(doc["kind"], serde_json::json!("none"));
    assert!(doc.get("tracking").is_none());
}

/// Finding a variable must not destroy the point. (It also advanced a `track_seq`
/// and re-emitted until 2026-12-03, when finding stopped being context.)
#[test]
fn finding_does_not_lose_the_point() {
    let (mut app, _tx) = App::test_with_sender();
    app.context.pointed_at = Some(PointedAt {
        seq: 3,
        target: "components.src.V".to_owned(),
        kind: PointKind::Node(vec![Seg::Key("components".into())]),
        stage: Some(StageKind::Flatten),
        request: None,
    });

    app.set_tracked_identifier("h".to_owned());
    assert_eq!(app.find.name.as_deref(), Some("h"));
    assert!(
        app.context.pointed_at.is_some(),
        "finding must not clear a deliberate capture"
    );
    assert_eq!(app.find.draft, "h", "the find bar shows the name");

    // Clicking it again stops finding, and still leaves the point alone.
    app.set_tracked_identifier("h".to_owned());
    assert!(app.find.name.is_none());
    assert!(app.find.draft.is_empty());
    assert!(app.context.pointed_at.is_some());
}

/// Every capture shape is recorded, not just node captures.
///
/// Clicking a stage tab emits a *stage* capture. That path used to write
/// the file without updating `pointed_at`, so the emitted context changed
/// while the Question Bar kept displaying the previous node — the exact
/// drift the bar's rule forbids.
#[test]
fn stage_and_specimen_captures_are_recorded_too() {
    let (mut app, _tx) = App::test_with_sender();

    app.emit_focus(Focus::Stage);
    let point = app
        .context
        .pointed_at
        .as_ref()
        .expect("a stage capture is still a point");
    assert!(matches!(point.kind, PointKind::Stage));
    assert!(point.target.contains("stage"));

    app.emit_focus(Focus::Specimen);
    assert!(matches!(
        app.context.pointed_at.as_ref().unwrap().kind,
        PointKind::Specimen
    ));
}

/// The bar reports the stage the capture was *made* in. Switching tabs
/// afterwards must not change what it claims Claude has.
#[test]
fn the_point_remembers_its_own_stage() {
    let (mut app, _tx) = App::test_with_sender();
    app.stage = StageKind::Flatten;
    app.context.pointed_at = Some(PointedAt {
        seq: 1,
        target: "x".to_owned(),
        kind: PointKind::Stage,
        stage: Some(StageKind::Flatten),
        request: None,
    });

    app.stage = StageKind::Structural;
    assert_eq!(
        app.context.pointed_at.as_ref().unwrap().stage,
        Some(StageKind::Flatten),
        "the captured stage is a property of the capture, not of the view"
    );
}

/// The pre-warm state machine: arm → await ack → remove, and — critically —
/// abandon *without consuming the ack* if a Debug click takes over.
///
/// Both paths live in one test because they share a single
/// request/ack pair; as separate tests they would race each other (the same
/// reason `bridge`'s arm/remove/ack test is combined).
///
/// **Driven through a temp path, because the pre-warm arms for real.** Against
/// `.hrw-bridge/` this test put a breakpoint in Doug's editor on every run —
/// found 2026-08-15 by an ack timestamped inside a full gate run reading
/// `"action":"add"`, after a first fix that had moved only `bridge.rs`'s tests
/// off the watched path. See `App::tick_prewarm_at`.
#[test]
fn prewarm_arms_awaits_ack_then_removes() {
    let ctx = egui::Context::default();
    let (mut app, _tx) = App::test_with_sender();
    let request = std::env::temp_dir().join("hrw-prewarm-request.json");
    let ack_buf = request.with_file_name("breakpoint-ack.json");
    let ack = ack_buf.as_path();
    let _ = std::fs::remove_file(&request);
    let _ = std::fs::remove_file(ack);

    // **A test App starts Done, so nothing arms behind a test's back.** Pinned
    // here rather than assumed: `frame_ui` ticks the pre-warm every frame, so
    // any other default would have every UI harness arming a real breakpoint.
    assert_eq!(
        app.prewarm,
        Prewarm::Done,
        "a test App must not arm the anchor on its own",
    );
    // Opt in deliberately — this is the one test that drives the state
    // machine, and it does so against a temp path.
    app.prewarm = Prewarm::NotStarted;

    // First tick writes the arm request and begins waiting for the ack.
    app.tick_prewarm_at(&ctx, &request);
    assert!(
        matches!(app.prewarm, Prewarm::Awaiting(_)),
        "first tick should arm and wait, got {:?}",
        app.prewarm
    );

    // Without an ack it keeps waiting (the 3s timeout has not elapsed).
    app.tick_prewarm_at(&ctx, &request);
    assert!(
        matches!(app.prewarm, Prewarm::Awaiting(_)),
        "should still be waiting"
    );

    // The extension acks; the next tick removes the breakpoint and finishes.
    std::fs::write(ack, r#"{"acked":true}"#).unwrap();
    app.tick_prewarm_at(&ctx, &request);
    assert_eq!(
        app.prewarm,
        Prewarm::Done,
        "ack should complete the pre-warm"
    );
    assert!(!ack.exists(), "pre-warm consumes its own ack");

    // --- Abandon path: a Debug click owns the handshake mid-pre-warm. ---
    app.prewarm = Prewarm::NotStarted;
    app.tick_prewarm_at(&ctx, &request);
    assert!(matches!(app.prewarm, Prewarm::Awaiting(_)));

    std::fs::write(ack, r#"{"acked":true}"#).unwrap();
    app.pending_live_debug = Some((std::time::Instant::now(), PendingLiveDebug::Reduction));
    app.tick_prewarm_at(&ctx, &request);

    assert_eq!(
        app.prewarm,
        Prewarm::Done,
        "should abandon, not keep polling"
    );
    assert!(
        ack.exists(),
        "abandoning must NOT consume the ack — the Debug click is waiting for it"
    );

    let _ = std::fs::remove_file(ack);
    let _ = std::fs::remove_file(&request);
}

/// **Quitting HRW releases an armed live-trace breakpoint** (`docs/tech-debt.md`).
///
/// Every other removal site is reactive to an in-app event, so closing the
/// window used to leave the breakpoint registered in VS Code — a breakpoint
/// the user never set, which then stops any later debug session reaching
/// `live_trace.rs`.
///
/// Drives `release_live_breakpoint_at_exit` rather than `on_exit`, because
/// `eframe` owns the call to the latter and no test can reach it. Both
/// branches are checked: **doing nothing when nothing is armed matters as
/// much as acting when something is**, since an unconditional removal would
/// write a request on every quit and undo `#71`'s rule that HRW must not
/// assert state it cannot see.
#[test]
fn quitting_releases_an_armed_live_breakpoint() {
    let (mut app, _tx) = App::test_with_sender();
    let request = std::path::Path::new(bridge::BREAKPOINT_REQUEST_FILE);

    // --- Nothing armed: no request, no claim. ---
    let _ = std::fs::remove_file(request);
    app.live_breakpoint_armed = false;
    assert!(
        !app.release_live_breakpoint_at_exit(),
        "with nothing armed there is nothing to release"
    );
    assert!(
        !request.exists(),
        "a quit with no breakpoint must not write a removal request"
    );

    // --- Armed: the removal is issued and the flag drops. ---
    app.live_breakpoint_armed = true;
    assert!(
        app.release_live_breakpoint_at_exit(),
        "an armed breakpoint must be released on the way out"
    );
    assert!(
        !app.live_breakpoint_armed,
        "releasing it must also drop the claim that it is armed"
    );

    let text = std::fs::read_to_string(request)
        .expect("the removal request must reach the bridge as a file");
    let json: serde_json::Value =
        serde_json::from_str(&text).expect("the request must be valid JSON");
    assert_eq!(
        json["action"], "remove",
        "an exit must ask for removal, not arm another one: {text}"
    );
    assert!(
        json["breakpoints"][0]["path"]
            .as_str()
            .unwrap_or_default()
            .contains("live_trace"),
        "the request must name the live-trace anchor: {text}"
    );

    // **The removal request is left in place, deliberately.** `.hrw-bridge/`
    // is the live directory of Doug's VS Code, and `extension.ts` consumes a
    // request by reading it and unlinking it — so a request deleted before
    // its watcher fires is a request that never happened. Deleting a
    // *removal* here would discard the very instruction that releases the
    // anchor. `bridge::tests::DisarmAnchor` documents the full account.
    // Every test that inspects this file clears it on entry, so leaving it
    // is safe for the suite.
}

/// **A finished live session must not release the anchor** (`docs/ideas.md`
/// #74).
///
/// A safety net in [`App::live_debug_poll`] used to fire the moment a
/// session stopped being busy, on the reasoning that an armed breakpoint
/// with nothing in flight has nothing left to stop for. It was an LLDB
/// SIGSTOP workaround, and it silently destroyed the feature:
/// **`cppvsdbg` will not re-bind a breakpoint at a location whose
/// breakpoint left its active set earlier in the same debug session.** The
/// second Debug press armed `live_trace.rs:173`, VS Code drew it hollow,
/// and the algorithm ran to completion without stopping — no error
/// anywhere.
///
/// **The absence of a request is the whole assertion**, which is exactly
/// the shape the must-fire rule exists for: nothing observable fails when
/// this regresses, so the test has to look for the silence directly.
///
/// **It asserts unconditionally now, and that is a simplification worth
/// noting.** While the release was merely *gated* on a `cfg!(not(windows))`
/// constant, this test had to branch too — and its first draft branched on
/// **the constant itself**, which made it assert whatever the constant
/// already said: forcing the gate to `true` took the other branch and
/// **passed**. It was rewritten to branch on `cfg!(windows)` and verified
/// must-fire. Deleting the gate rather than keeping it removes the branch
/// from both, and with it the whole class of mistake.
#[test]
fn a_finished_live_session_keeps_the_anchor_armed() {
    let (mut app, _tx) = App::test_with_sender();
    let request = std::path::Path::new(bridge::BREAKPOINT_REQUEST_FILE);
    let ctx = egui::Context::default();

    let _ = std::fs::remove_file(request);
    app.live_breakpoint_armed = true;
    // No handshake in flight, so nothing here should touch the bridge.
    app.pending_live_debug = None;

    let action = app.live_debug_poll(
        &ctx,
        PendingLiveDebug::Matching,
        std::path::Path::new(bridge::BREAKPOINT_ACK_FILE),
    );
    assert!(
        matches!(action, LiveDebugAction::None),
        "a finished session with no pending handshake spawns nothing"
    );

    assert!(
        !request.exists(),
        "the session ending must not release the anchor \u{2014} cppvsdbg will \
             not re-bind a location it has released, so the next Debug press would \
             arm a breakpoint that never binds"
    );
    assert!(
        app.live_breakpoint_armed,
        "the breakpoint is still armed, and HRW must keep saying so \u{2014} \
             dropping the flag here would make the next exit skip its release"
    );

    let _ = std::fs::remove_file(request);
}

/// **An ack and a timeout are different outcomes, and only one of them arms
/// a breakpoint** (`docs/ideas.md` #71).
///
/// Both used to be one branch: `if acked || timed_out` set
/// `live_breakpoint_armed = true` and spawned the thread. With no extension
/// installed — the state of any fresh clone, since `out/` is gitignored —
/// HRW recorded a breakpoint that did not exist, ran the algorithm to
/// completion, and **said nothing**. The claim also left the screen: the
/// context capture emits `breakpoint_armed`.
///
/// # The four verdicts, and why they are four tests
///
/// [`bridge::check_breakpoint_ack_at`] reports one of four things, and
/// [`App::live_debug_poll`] owes each a different pair of answers — *does a
/// breakpoint exist*, and *what is the user told*. This test holds `Armed`;
/// its siblings hold the other three:
/// [`a_disabled_breakpoint_spawns_and_names_the_cause`] (`NotArmed`),
/// [`a_stale_bridge_reply_claims_nothing_and_names_its_fix`]
/// (`Unreportable`) and [`a_timed_out_arm_claims_nothing_and_says_so`]
/// (`Pending`, which is #71's own path).
///
/// **They were one `#[test]` until 2026-08-20**, and that function's doc
/// said why: *"Both paths share the single
/// `.hrw-bridge/breakpoint-ack.json` … as separate tests they would race for
/// that file."* **That sentence was a coupling measurement, and the
/// `ack_path` parameter added to [`App::live_debug_poll`] expired it** —
/// each verdict now drives a file nobody else reads, so a failure names the
/// verdict rather than a line number, and no path inherits the state the
/// previous one left behind.
#[test]
fn an_armed_verdict_starts_the_run_and_stays_quiet() {
    let ctx = egui::Context::default();
    let (mut app, _tx) = App::test_with_sender();
    let ack = std::env::temp_dir().join("hrw-verdict-armed-ack.json");
    let _ = std::fs::remove_file(&ack);

    // `#75`: the evidence is the *verdict*, not the reply. This payload used
    // to read `{"acked":true}`, which now means "cannot say" — see
    // `a_stale_bridge_reply_claims_nothing_and_names_its_fix`.
    std::fs::write(&ack, r#"{"version":2,"breakpointPresent":true}"#).unwrap();
    app.pending_live_debug = Some((std::time::Instant::now(), PendingLiveDebug::Reduction));

    let action = app.live_debug_poll(&ctx, PendingLiveDebug::Reduction, &ack);

    assert!(
        matches!(action, LiveDebugAction::SpawnLive),
        "an ack should start the algorithm thread"
    );
    assert!(
        app.live_breakpoint_armed,
        "a positive verdict is the evidence that a breakpoint exists"
    );
    assert_eq!(
        app.notice, None,
        "the happy path must stay quiet \u{2014} a notice on every Debug click \
             would train the eye to ignore the one that matters"
    );

    let _ = std::fs::remove_file(&ack);
}

/// **The bridge replied that nothing is armed, so HRW may not say otherwise**
/// — the `NotArmed` verdict of the four in
/// [`an_armed_verdict_starts_the_run_and_stays_quiet`].
///
/// The reachable case is a disabled breakpoint: one click of VS Code's
/// "Disable All Breakpoints" and the pre-`#75` code armed nothing, acked
/// true, and ran to completion in silence.
///
/// **The run still starts.** Refusing to run would be a worse answer than
/// running unstepped — the recorded animation is still worth watching, and
/// it is what the user asked for.
#[test]
fn a_disabled_breakpoint_spawns_and_names_the_cause() {
    let ctx = egui::Context::default();
    let (mut app, _tx) = App::test_with_sender();
    let ack = std::env::temp_dir().join("hrw-verdict-disabled-ack.json");
    let _ = std::fs::remove_file(&ack);

    std::fs::write(
            &ack,
            r#"{"version":2,"breakpointPresent":false,"reason":"a breakpoint exists at live_trace.rs:173 but is DISABLED"}"#,
        )
        .unwrap();
    app.pending_live_debug = Some((std::time::Instant::now(), PendingLiveDebug::Reduction));

    let action = app.live_debug_poll(&ctx, PendingLiveDebug::Reduction, &ack);

    assert!(
        matches!(action, LiveDebugAction::SpawnLive),
        "it must still spawn \u{2014} refusing to run would be a worse answer \
             than running unstepped"
    );
    assert!(
        !app.live_breakpoint_armed,
        "the bridge said nothing is armed, so HRW must not claim otherwise"
    );
    let notice = app
        .notice
        .as_deref()
        .expect("a run that will not stop must say so before it starts");
    assert!(
        notice.contains("DISABLED"),
        "the bridge's reason must reach the user, not be replaced by a generic \
             failure \u{2014} the cause is the whole value here, got: {notice}"
    );

    let _ = std::fs::remove_file(&ack);
}

/// **A reply in the pre-`#75` format cannot say what it armed, and that is
/// its own answer** — the `Unreportable` verdict of the four in
/// [`an_armed_verdict_starts_the_run_and_stays_quiet`].
///
/// Not hypothetical: on 2026-08-08 this machine ran a build twelve days
/// behind its source, because `git pull` runs no `tsc`. Reading it as armed
/// would reinstate #71's fiction; reading it as a plain failure would blame
/// the wrong thing. It gets its own message, and that message names the fix.
#[test]
fn a_stale_bridge_reply_claims_nothing_and_names_its_fix() {
    let ctx = egui::Context::default();
    let (mut app, _tx) = App::test_with_sender();
    let ack = std::env::temp_dir().join("hrw-verdict-stale-ack.json");
    let _ = std::fs::remove_file(&ack);

    std::fs::write(&ack, r#"{"acked":true}"#).unwrap();
    app.pending_live_debug = Some((std::time::Instant::now(), PendingLiveDebug::Reduction));

    let action = app.live_debug_poll(&ctx, PendingLiveDebug::Reduction, &ack);

    assert!(
        matches!(action, LiveDebugAction::SpawnLive),
        "a reply is a reply \u{2014} the wait ends here, however uninformative it was"
    );
    assert!(
        !app.live_breakpoint_armed,
        "an ack that cannot say what it armed is not evidence of anything"
    );
    let notice = app
        .notice
        .as_deref()
        .expect("a stale bridge must announce itself rather than fail silently");
    assert!(
        notice.contains("npm run build"),
        "the notice must name the fix \u{2014} the whole point is that a stale \
             extension is otherwise invisible, got: {notice}"
    );

    let _ = std::fs::remove_file(&ack);
}

/// **Nothing acked and the wait expired: the run starts, and HRW claims
/// nothing** — the `Pending` verdict of the four in
/// [`an_armed_verdict_starts_the_run_and_stays_quiet`], and the path
/// `docs/ideas.md` #71 is named after.
///
/// The timeout still spawns, which is deliberate: a wedged extension must
/// not deadlock the UI. What it may not do is *pass for success* — with no
/// extension installed, the old `if acked || timed_out` branch recorded a
/// breakpoint that did not exist and said nothing about it.
#[test]
fn a_timed_out_arm_claims_nothing_and_says_so() {
    let ctx = egui::Context::default();
    let (mut app, _tx) = App::test_with_sender();
    // Nothing ever writes this file: the absence of a reply IS the input.
    let ack = std::env::temp_dir().join("hrw-verdict-timeout-ack.json");
    let _ = std::fs::remove_file(&ack);

    // Backdate the arm past the timeout. `expect` rather than a fallback:
    // silently landing on "not yet timed out" would make this test vacuous,
    // which is the failure mode the must-fire rule exists to refuse.
    let long_ago = std::time::Instant::now()
        .checked_sub(LIVE_DEBUG_ACK_TIMEOUT * 2)
        .expect("the process must have been running longer than the ack timeout");
    app.pending_live_debug = Some((long_ago, PendingLiveDebug::Reduction));

    let action = app.live_debug_poll(&ctx, PendingLiveDebug::Reduction, &ack);

    assert!(
        matches!(action, LiveDebugAction::SpawnLive),
        "the timeout must still spawn \u{2014} a missing extension may not deadlock the UI"
    );
    assert!(
        !app.live_breakpoint_armed,
        "nothing acked, so nothing is armed \u{2014} this is the claim #71 was about"
    );
    let notice = app
        .notice
        .as_deref()
        .expect("a timed-out handshake must say so; silence is the defect");
    assert!(
        notice.contains("Bridge"),
        "the notice must name the bridge as the suspect, got: {notice}"
    );
    assert!(
        notice.contains("vscode-extension"),
        "the notice must point at the fix, got: {notice}"
    );
}

/// `src.V` is not declared in the specimen — it is a parameter of `src`'s
/// type. Resolving the component gives the class that declares it, which
/// turns "not declared in this specimen" into a navigable answer.
#[test]
fn declaring_classes_resolves_a_component_type() {
    use crate::equation_sheet::{ClassifiedVariable, EquationSheet};

    let stages = StageBundle {
        resolve: Stage::ok(serde_json::json!({
            "components": {
                "src": { "type_def_id": 6005 },
                "plain": { "type_def_id": 4047 },
            }
        })),
        ..Default::default()
    };
    let mut def_index = BTreeMap::new();
    def_index.insert(
        6005u64,
        DefInfo {
            name: "Modelica.Electrical.Analog.Sources.ConstantVoltage".to_owned(),
            kind: DefKind::Class,
            class_type: Some("model".to_owned()),
            file_name: None,
            line: None,
        },
    );
    // A non-class definition must not be offered as a declaring class.
    def_index.insert(
        4047u64,
        DefInfo {
            name: "Modelica.Units.SI.Voltage".to_owned(),
            kind: DefKind::Definition,
            class_type: None,
            file_name: None,
            line: None,
        },
    );

    let var = |name: &str| ClassifiedVariable {
        name: name.to_owned(),
        kind: "parameter",
        unit: None,
        description: None,
        start: None,
        derivative_evidence: None,
    };
    let sheet = EquationSheet {
        variables: vec![var("src.V"), var("plain.x"), var("h"), var("nosuch.y")],
        ..Default::default()
    };

    let map = App::build_declaring_classes(&stages, &def_index, Some(&sheet));
    assert_eq!(
        map.get("src.V").map(String::as_str),
        Some("Modelica.Electrical.Analog.Sources.ConstantVoltage")
    );
    assert!(
        !map.contains_key("plain.x"),
        "a non-class DefId is not a declaring class"
    );
    assert!(
        !map.contains_key("h"),
        "an unqualified name has no component to resolve"
    );
    assert!(
        !map.contains_key("nosuch.y"),
        "unknown components resolve to nothing"
    );
}

/// Tracking is a toggle from every view, and derivative mentions resolve to
/// the base variable before being stored.
/// The point must be clearable, so "explain only what I am following" is
/// askable.
///
/// Found by Doug in testing: the Following row had a clear button and the
/// Pointing at row did not, so a point could only ever be *replaced*. The
/// sole escape was reloading the specimen, which recompiles and discards
/// everything.
///
/// The emitted `kind` is the load-bearing half. Clearing must NOT fall back
/// to `Focus::Stage`: "pointing at the Typecheck stage as a whole" is a
/// claim the user makes by clicking a tab, and attributing it to someone who
/// pointed at nothing is the confident lie this design exists to prevent.
#[test]
fn clearing_the_point_emits_nothing_not_the_current_stage() {
    let empty = BTreeMap::new();
    let ask = Ask {
        seq: 3,
        request: None,
        specimen: None,
        model: Some("MotorWithBrake"),
        // A stage is still reported — it is where the user is looking —
        // but it must not become the subject.
        stage: Some(StageKind::Typecheck),
        libraries: vec![],
        def_index: &empty,
        parse_value: None,
        resolve_value: None,
        focus: Focus::Nothing,
        view: bridge::View {
            ui_mode: "Specimen",
            stage_view: None,
            specimen_detail: None,
            viewing_log: false,
            animation: None,
        },
        failure: None,
        flags: vec![],
    };
    let doc = bridge::build_for_test(&ask);

    assert_eq!(
        doc["kind"],
        serde_json::json!("none"),
        "absence must be stated, not implied"
    );
    assert!(doc.get("node").is_none(), "there is no node to describe");
    assert!(doc.get("cross_stage").is_none());
    assert!(
        doc["instructions"]
            .as_str()
            .is_some_and(|i| i.contains("kind: \"none\"")),
        "the file must explain what `none` means to whoever reads it",
    );
}

#[test]
fn set_tracked_identifier_toggles_and_strips_der() {
    let (mut app, _tx) = App::test_with_sender();

    app.set_tracked_identifier("h".to_owned());
    assert_eq!(app.find.name.as_deref(), Some("h"));

    // Clicking the same name again clears it.
    app.set_tracked_identifier("h".to_owned());
    assert_eq!(app.find.name, None);

    // A derivative mention tracks the variable it differentiates...
    app.set_tracked_identifier("der(h)".to_owned());
    assert_eq!(app.find.name.as_deref(), Some("h"));
    // ...and so clicking `h` elsewhere is recognised as the same thing.
    app.set_tracked_identifier("h".to_owned());
    assert_eq!(app.find.name, None, "der(h) and h are one target");
}

/// The source view scrolls on *change* only. Without this the view would be
/// re-centred every frame while an identifier stayed tracked, pinning it and
/// making the scrollbar unusable.
#[test]
fn source_scroll_is_armed_only_when_the_tracked_identifier_changes() {
    let (mut app, _tx) = App::test_with_sender();
    assert_eq!(app.source.scrolled_for, None);

    app.set_tracked_identifier("h".to_owned());
    assert_ne!(
        app.find.name, app.source.scrolled_for,
        "a newly tracked identifier must still be pending a scroll"
    );

    // Simulate the source view having scrolled to it.
    app.source.scrolled_for = app.find.name.clone();
    assert_eq!(
        app.find.name, app.source.scrolled_for,
        "once scrolled, no further scroll is armed for the same identifier"
    );
}

#[test]
fn read_purpose_extracts_hint() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = dir.join("specimens/BouncingBall.mo");
    let purpose = read_purpose(&path);
    assert!(
        purpose.is_some(),
        "BouncingBall should have a // purpose: comment"
    );
    let text = purpose.unwrap();
    assert!(!text.is_empty());
    assert!(
        text.to_lowercase().contains("event"),
        "purpose should mention events: {text}"
    );
}

#[test]
fn read_purpose_returns_none_for_missing_file() {
    let purpose = read_purpose(Path::new("/nonexistent/specimen.mo"));
    assert!(purpose.is_none());
}

#[test]
fn every_specimen_has_a_purpose_comment() {
    let dir = std::path::PathBuf::from(format!("{}/specimens", env!("CARGO_MANIFEST_DIR")));
    let entries: Vec<_> = std::fs::read_dir(&dir)
        .expect("read specimens dir")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "mo"))
        .collect();
    assert!(!entries.is_empty(), "no .mo files found in specimens/");
    for entry in entries {
        let path = entry.path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        assert!(
            read_purpose(&path).is_some(),
            "specimen {name} is missing a // purpose: comment"
        );
    }
}

fn make_app_with_stages(ok_through: StageKind) -> App {
    let ok_stage = Stage::ok(serde_json::json!({}));
    let empty = Stage::default();
    let stages_in_order = [
        StageKind::Parse,
        StageKind::Resolve,
        StageKind::Instantiate,
        StageKind::Typecheck,
        StageKind::Flatten,
        StageKind::Structural,
        StageKind::IndexReduction,
        StageKind::Initialization,
        StageKind::Events,
        StageKind::SolveLowering,
    ];
    let cutoff = stages_in_order
        .iter()
        .position(|&s| s == ok_through)
        .unwrap_or(0);
    let mut bundle = StageBundle::default();
    for (i, &kind) in stages_in_order.iter().enumerate() {
        let stage = if i <= cutoff {
            ok_stage.clone()
        } else {
            empty.clone()
        };
        match kind {
            StageKind::Parse => bundle.parse = stage,
            StageKind::Resolve => bundle.resolve = stage,
            StageKind::Instantiate => bundle.instantiate = stage,
            StageKind::Typecheck => bundle.typecheck = stage,
            StageKind::Flatten => bundle.flatten = stage,
            StageKind::Dae => bundle.dae = stage,
            StageKind::Simplify => bundle.simplify = stage,
            StageKind::Structural => bundle.structural = stage,
            StageKind::IndexReduction => bundle.index_reduction = stage,
            StageKind::Initialization => bundle.initialization = stage,
            StageKind::Events => bundle.events = stage,
            StageKind::SolveLowering => bundle.solve_lowering = stage,
            StageKind::Simulation => {}
        }
    }
    App {
        stages: bundle,
        ..App::test_default()
    }
}

#[test]
fn last_successful_stage_selects_furthest_ok() {
    let app = make_app_with_stages(StageKind::Flatten);
    assert_eq!(app.last_successful_stage(), StageKind::Flatten);
}

#[test]
fn last_successful_stage_falls_back_to_parse() {
    let app = App {
        stages: StageBundle::default(),
        ..App::test_default()
    };
    assert_eq!(app.last_successful_stage(), StageKind::Parse);
}

/// **A flagged stage carries usable IR, so the tabs may land on it; a failed one does
/// not.** This test asserted the opposite of its first half until 2026-11-07, under the
/// name `last_successful_stage_skips_errored` — the `Flagged`-means-failed conflation
/// pinned as intended behaviour. See `App::last_successful_stage`.
#[test]
fn last_successful_stage_lands_on_a_flag_and_skips_a_failure() {
    let mut app = make_app_with_stages(StageKind::Structural);
    app.stages.structural = Stage::recovered(serde_json::json!({}), "singular");
    assert_eq!(app.last_successful_stage(), StageKind::Structural);

    app.stages.structural = Stage::err_with_details(serde_json::json!({}), "boom");
    assert_eq!(
        app.last_successful_stage(),
        StageKind::Flatten,
        "a Failed stage's value is only its error payload, not IR",
    );
}

#[test]
fn previous_stage_value_parse_is_none() {
    let mut app = make_app_with_stages(StageKind::SolveLowering);
    app.stage = StageKind::Parse;
    assert!(app.previous_stage_value().is_none());
}

#[test]
fn previous_stage_value_instantiate_returns_resolve() {
    let mut app = make_app_with_stages(StageKind::SolveLowering);
    app.stage = StageKind::Instantiate;
    assert!(app.previous_stage_value().is_some());
}

#[test]
fn stage_name_exhaustive() {
    let all = [
        StageKind::Parse,
        StageKind::Resolve,
        StageKind::Instantiate,
        StageKind::Typecheck,
        StageKind::Flatten,
        StageKind::Structural,
        StageKind::IndexReduction,
        StageKind::Initialization,
        StageKind::Events,
        StageKind::SolveLowering,
        StageKind::Simulation,
    ];
    for kind in all {
        let name = kind.name();
        assert!(!name.is_empty(), "{kind:?} has an empty name");
    }
}

#[test]
fn parse_library_paths_splits_lines() {
    let mut app = App::test_default();
    app.libraries_text = "/path/one\n/path/two\n".to_owned();
    let paths = app.parse_library_paths();
    assert_eq!(
        paths,
        vec![PathBuf::from("/path/one"), PathBuf::from("/path/two")]
    );
}

#[test]
fn parse_library_paths_trims_whitespace() {
    let mut app = App::test_default();
    app.libraries_text = "  /trimmed  \n".to_owned();
    let paths = app.parse_library_paths();
    assert_eq!(paths, vec![PathBuf::from("/trimmed")]);
}

#[test]
fn parse_library_paths_skips_blank_lines() {
    let mut app = App::test_default();
    app.libraries_text = "/first\n\n  \n/last\n".to_owned();
    let paths = app.parse_library_paths();
    assert_eq!(paths, vec![PathBuf::from("/first"), PathBuf::from("/last")]);
}

#[test]
fn parse_library_paths_empty_text() {
    let app = App::test_default();
    assert!(app.parse_library_paths().is_empty());
}

/// A successful point says nothing in the status bar.
///
/// The Question Bar names the point persistently; a second, transient
/// description of the same thing could only go stale and disagree with it.
/// Two places claiming to describe what Claude has is the failure mode this
/// design keeps running into, and the weaker one is the one to drop.
#[test]
fn a_successful_point_is_silent() {
    let msg = status_line(
        1,
        "equations.3.lhs",
        None,
        Ok(PathBuf::from("/tmp/focus.json")),
    );
    assert_eq!(
        msg, None,
        "the Question Bar states this; the status bar must not repeat it"
    );
}

/// The debugger request still speaks, because it asks for something next.
/// An instruction is not a confirmation.
#[test]
fn a_debug_point_still_tells_the_user_what_to_do() {
    let msg = status_line(
        2,
        "def_id",
        Some(bridge::AskRequest::DebugWhereSet),
        Ok(PathBuf::from("/tmp/f.json")),
    )
    .expect("debug requests carry an instruction");
    assert!(
        msg.contains("debugger"),
        "debug request should mention debugger: {msg}"
    );
    assert!(
        msg.contains("context #2"),
        "should carry the shared counter: {msg}"
    );
}

/// A failure must still be stated. This is the one case the Question Bar
/// cannot cover alone — it renders the point either way, so silence would
/// leave it describing context that was never written.
#[test]
fn a_failed_emission_is_never_silent() {
    let err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
    let msg = status_line(1, "x", None, Err(err)).expect("failures are always reported");
    assert!(
        msg.contains("not emitted"),
        "should say it was not emitted: {msg}"
    );
    assert!(msg.contains("denied"), "should carry the cause: {msg}");
}

/// **Every change to the context must reach the file the hook reads, in the same frame.**
///
/// # The defect this is built from — Doug, 2026-11-07
///
/// *"That is a bad problem, in the part of this project which matters most: enabling me
/// to ask questions and enabling you to answer those questions."* There are **two**
/// context files. `focus.json` is the context; `session.json` is what the
/// `[hrw-context]` hook summarises above every message. They are written by different
/// mechanisms — `focus.json` by `bridge::write`, `session.json` only at the end of a frame
/// **in which an action was recorded** — and nothing tied the two together.
///
/// So the × on the Question Bar rewrote `focus.json` to *no point* and recorded nothing,
/// `session.json` kept the old point, and **the hook went on telling Claude about a
/// point Doug had cleared.** A recompile that kept the point re-emitted `focus.json`
/// the same way, silently.
///
/// # What is asserted, and why at this level
///
/// Recording is the observable form of *"will Claude see this?"*, because
/// `flush_session` is a no-op without it — so this asserts **`session_dirty`** after
/// each change, from a clean flush. It drives `apply_question_bar_press`, the handler
/// the real × calls, rather than a copy of its body. And it checks the snapshot the
/// hook will read, not just the flag: a dirty flag over a stale snapshot would pass
/// the first assertion and still mislead.
#[test]
fn clearing_the_point_reaches_the_file_the_hook_reads() {
    let _diag = diagnostics::seed_for_test();
    let (mut app, _tx) = App::test_with_sender();
    app.context.pointed_at = Some(PointedAt {
        seq: 1,
        target: "components.src.V".to_owned(),
        kind: PointKind::Stage,
        stage: Some(StageKind::Flatten),
        request: None,
    });
    app.find.name = Some("h".to_owned());
    app.emit_context();

    // A frame boundary: everything so far is on disk, nothing is pending.
    diagnostics::flush_session();
    assert!(
        !diagnostics::session_dirty_for_test(),
        "precondition: a fresh frame starts clean",
    );

    // 1. Clear the point with its ×.
    app.apply_question_bar_press(Some(QuestionBarPress::ClearPoint));
    assert!(
        diagnostics::session_dirty_for_test(),
        "clearing the point rewrote focus.json, so session.json must follow it this \
         frame — otherwise the hook reports a point Doug has already cleared",
    );
    let snap = app.diagnostic_snapshot();
    assert!(
        snap["context"]["pointing_at"].is_null(),
        "and the snapshot it will write must show no point: {}",
        snap["context"]["pointing_at"],
    );
    assert_eq!(
        diagnostics::action_kinds_for_test()
            .last()
            .map(String::as_str),
        Some("context-emitted"),
        "the emission itself is what is recorded, so no writer can skip it",
    );
    assert!(
        diagnostics::action_kinds_for_test()
            .iter()
            .any(|k| k == "point-dropped"),
        "and the gesture is recorded as a drop, so the hook says the point was CLEARED \
         rather than reporting the age of the point that is gone",
    );

    // (A second half cleared the follow with the bar's other ×, until the
    // *Following* row left the bar on 2026-12-03.)
    assert!(
        app.diagnostic_snapshot()["context"]
            .get("following")
            .is_none(),
        "a found variable is not in the snapshot's context",
    );
}

/// **A question asked from the bar is not overwritten by a later click.**
///
/// The reason `question.json` exists as its own file: `focus.json` is the *live* context
/// and every point or follow rewrites it, so a question stored there would be gone before
/// Doug had typed `?`. This asks, then clicks twice — a new point, then a follow, both of
/// which re-emit the context — and requires the question file to be **byte-for-byte**
/// what it was, timestamp included.
#[test]
fn a_question_is_not_overwritten_by_a_later_click() {
    let _diag = diagnostics::seed_for_test();
    let (mut app, _tx) = App::test_with_sender();
    let point = |target: &str| PointedAt {
        seq: 1,
        target: target.to_owned(),
        kind: PointKind::Stage,
        stage: Some(StageKind::Flatten),
        request: None,
    };
    let read = || -> Value {
        let text = std::fs::read_to_string(bridge::QUESTION_FILE).expect("question.json written");
        serde_json::from_str(&text).expect("question.json is valid JSON")
    };

    app.context.pointed_at = Some(point("components.src.V"));
    app.context.question_draft = "why is this singular?".to_owned();
    app.ask_question("why is this singular?".to_owned());
    let asked = read();
    assert_eq!(
        asked["question"],
        serde_json::json!("why is this singular?")
    );
    // The point reaches Claude inside `context`, not as a resolved `this` (removed
    // 2026-11-07: Claude asks when "this" is unclear).
    assert!(
        asked.get("this").is_none(),
        "question.json resolves \"this\"; Doug ruled that Claude asks instead",
    );
    assert!(
        diagnostics::action_kinds_for_test()
            .iter()
            .any(|k| k == "question-asked"),
        "asking is recorded, so session.json moves in the same frame",
    );

    // Two later clicks, each of which rewrites focus.json.
    app.context.pointed_at = Some(point("equations[3]"));
    app.emit_context();
    app.set_tracked_identifier("h".to_owned());

    assert_eq!(
        read(),
        asked,
        "question.json is written only when Doug asks; later clicks must not touch it",
    );
}

/// **A question that could not be written goes back into the field.**
///
/// A node point whose stage has no IR cannot be emitted at all, so the question cannot be
/// written with its context. Clearing the field anyway would lose the question on the
/// strength of a write that never happened.
#[test]
fn a_question_that_was_not_written_stays_in_the_field() {
    let _diag = diagnostics::seed_for_test();
    let (mut app, _tx) = App::test_with_sender();
    // A node in a stage that has not run: there is no IR to describe it from.
    app.context.pointed_at = Some(PointedAt {
        seq: 1,
        target: "equations[0]".to_owned(),
        kind: PointKind::Node(vec![Seg::Key("equations".to_owned())]),
        stage: Some(StageKind::Flatten),
        request: None,
    });
    app.ask_question("what is this?".to_owned());
    assert_eq!(
        app.context.question_draft, "what is this?",
        "an unsent question is returned to the field rather than lost",
    );
}

/// Switching stages drops **every stage-keyed** view, including ones added later.
///
/// **This test used to re-implement the invalidation inline**, clearing five
/// fields by hand and then asserting they were clear — so it verified its own
/// copy of the logic, not the app's. The real block could have been deleted
/// and this would still have passed. Calling `reset_for` is the point of
/// extracting it.
///
/// The assertion is `built_for` plus a *whole-struct* check, so a view added
/// tomorrow is covered without touching this test.
///
/// **The word "every" was load-bearing and wrong until 2026-08-20.** Three replays
/// on this list were not stage-keyed at all, and dropping them here was the defect
/// [`the_compile_replays_survive_a_stage_switch`] now guards against. The two tests
/// are a pair: this one says what a stage switch *must* clear, that one says what it
/// **must not**, and a field moved between the two families fails one of them.
#[test]
fn report_cache_invalidated_on_stage_switch() {
    let mut app = App::test_default();
    app.stage_views.built_for = Some(StageKind::Structural);
    app.stage_views.spy_plot = Some(None);
    app.stage_views.incidence = Some(None);
    app.stage_views.reduction = Some(None);
    app.stage_views.matching_anim = Some(None);
    app.stage_views.tarjan_anim = Some(None);

    let reset = app.stage_views.reset_for(StageKind::IndexReduction);

    assert!(reset, "a different stage must report that it reset");
    assert_eq!(app.stage_views.built_for, Some(StageKind::IndexReduction));
    // Every view is back to `None`. Listed rather than compared as a whole
    // struct, because the view types do not implement `PartialEq` and
    // deriving it on production types to satisfy a test would be backwards.
    //
    // **This list going stale is survivable, unlike the two it replaced**:
    // `reset_for` assigns a whole `Self`, so a view added tomorrow is cleared
    // whether or not anyone remembers to add a line here. Missing it costs
    // coverage, not correctness.
    assert!(
        app.stage_views.spy_plot.is_none()
            && app.stage_views.incidence.is_none()
            && app.stage_views.reduction.is_none()
            && app.stage_views.matching_anim.is_none()
            && app.stage_views.tarjan_anim.is_none()
            && app.stage_views.tearing_anim.is_none()
            && app.stage_views.before_incidence.is_none(),
        "a stage switch must leave no view built for the previous stage",
    );
}

/// A stage switch must **not** touch the replays the compile produced.
///
/// The mirror of [`report_cache_invalidated_on_stage_switch`], and the guard for the
/// defect that split `CompileViewCaches` out of `StageViewCaches` on 2026-08-20.
///
/// **What it was like before.** `reduction_anim`, `connection_anim` and
/// `ic_plan_anim` sat in `StageViewCaches`, so the whole-struct assignment above
/// dropped them — and since `reset_for` is called only from the report sub-view row,
/// the rule in force was *"a replay restarts if you happened to pass through
/// Structural or Index Reduction in between."* Paused on frame 12 of the
/// index-reduction replay, clicking Structural to compare and clicking back put you
/// on frame 0, because [`crate::playback::Playback::recorded`] starts there.
///
/// **It goes through the paint path, and that is the whole design of it.** The first
/// draft set the four cache fields directly, called `reset_for`, and asserted they
/// survived — which cannot fail, because they are in a different struct now. It
/// asserted the refactor rather than the behaviour. This one drives the real
/// `frame_ui`, so the stage switch reaches `report_sub_view_row_ui` the way a click
/// does, and it fails at **runtime** rather than at compile time if a replay moves
/// back into `StageViewCaches` — the loud failure, since it names the cursor.
///
/// **Events ▸ pre() lowering is the cheapest of the three to stage**, because
/// `PreLoweringAnimation::from_sites` takes plain data while the others want captured
/// compiler frames. Three sites, so a cursor at 2 is distinguishable from a reset to
/// 0; the structural report exists only so the sub-view row draws at all (it needs
/// `current_stage().value`), which is what calls `reset_for`.
///
/// *Staged on Initialization ▸ IC Plan until 2026-11-04, which was the cheapest of
/// four. That view and its stage's whole sub-view row are gone — the `ic_plan` solve
/// sequence is not published on v0.10.0 — so the subject moved rather than the
/// property.*
#[test]
fn a_replay_keeps_its_place_across_a_stage_switch() {
    use crate::ui_tests::harness;
    use crate::worker::Stage;

    let mut app = App::test_default();
    app.stages.events = Stage {
        value: Some(serde_json::json!({ "conditions": [] })),
        ..Stage::default()
    };
    // Three sites, so a cursor at 2 is distinguishable from a reset to 0.
    app.frames.pre_lowering = vec![site("edge(a)", 1), site("edge(b)", 2), site("edge(c)", 3)];
    // Any non-empty report: the row only asks whether the stage has a value.
    app.stages.structural = Stage {
        value: Some(serde_json::json!({ "blocks": [] })),
        ..Stage::default()
    };
    app.stage = StageKind::Events;
    app.viewport.events = crate::stage_view::EventsView::PreLowering;
    // **A specimen must be selected or `central_panel_ui` returns before the stage
    // view** — and `nav` must stay *empty*, which reads backwards until you know
    // what it is: `nav` is the go-to-definition stack, so a non-empty one means the
    // reader has drilled into a class and the pane shows that class instead of the
    // stage. Both were found by probe rather than by reading, and the failure in
    // each case was the same one — "the replay is missing", when the truth was "the
    // pane never ran".
    app.selected = Some(std::path::PathBuf::from("specimens/RcCircuit.mo"));

    let mut h = harness(app);
    h.run_steps(2);

    // Part-way through the run, which is the state worth preserving.
    assert!(
        h.state_mut()
            .on_screen_animation_mut()
            .expect("precondition: the pre()-lowering replay is on screen")
            .seek(2),
        "precondition: three one-step sites have a frame 2",
    );

    // Off to a report stage and back — the exact round trip that used to reset it.
    h.state_mut().stage = StageKind::Structural;
    h.run_steps(2);
    h.state_mut().stage = StageKind::Events;
    h.run_steps(2);

    assert_eq!(
        h.state()
            .on_screen_animation()
            .expect("the replay must still be on screen")
            .position(),
        // 4, not 3: three one-step sites are four frames, because frame 0 is the
        // opening state where nothing has been lowered (2026-08-23). The cursor
        // is unchanged — this test is about the cursor surviving the round trip.
        (2, 4),
        "a replay built from the compile outlives a visit to another stage — \
             nothing it was built from changed. Before 2026-08-20 this returned cursor 0: \
             the report sub-view row cleared it on the way through, and a reader who had \
             run to block 2 was silently put back at the start",
    );
}

/// A sub-view left behind on a report stage must not take over another stage's pane.
///
/// **The third instance of the stranded-sub-view class**, after the alias view
/// (2026-08-19) and the redirect list it exposed — and the worst-looking of the
/// three. `viewport.structural` deliberately survives a stage change, because it is
/// a camera; `clamp_structural_sub_view` returns early on every non-report stage, by
/// design. So the only thing standing between a stranded `Animate` and another
/// stage's pane is the `report_ready` guard on its dispatch branch, and that branch
/// was **the one arm of eight without it**.
///
/// **What it looked like**: on Index Reduction choose **Animate ▶**, then click
/// **Events** or **Flatten**. The Events tab is highlighted, the sub-view row offers
/// Tree / pre() lowering — and the pane below draws the *index-reduction* replay,
/// because that arm sits above theirs in the chain. Not "absence filled" this time
/// but **presence substituted**: a correct animation of the wrong phase, under
/// another phase's tab.
///
/// Found while splitting `CompileViewCaches` out, by a probe that was asking a
/// different question — the IC plan cache was `None` when it should have been built.
///
/// *Staged on Initialization ▸ IC Plan until 2026-11-04, and on Events ▸ pre()
/// lowering since: that stage's sub-view row went with the IC-plan view, so it can no
/// longer be the stage being taken over.*
#[test]
fn a_stranded_structural_sub_view_does_not_take_over_another_stage() {
    use crate::ui_tests::harness;
    use crate::worker::Stage;

    let mut app = App::test_default();
    app.stages.events = Stage {
        value: Some(serde_json::json!({ "conditions": [] })),
        ..Stage::default()
    };
    app.frames.pre_lowering = vec![site("edge(a)", 1)];
    app.selected = Some(std::path::PathBuf::from("specimens/RcCircuit.mo"));
    app.stage = StageKind::Events;
    app.viewport.events = crate::stage_view::EventsView::PreLowering;
    // The reader's last report-stage sub-view, still set — which is correct, and is
    // exactly the state the dispatch has to ignore.
    app.viewport.structural = StructuralView::Animate;

    let mut h = harness(app);
    h.run_steps(2);

    assert!(
        h.state().compile_views.pre_lowering_anim.is_some(),
        "the stage the reader is ON decides the pane: Events ▸ pre() lowering must \
             render even when a report stage's sub-view is still selected behind it",
    );
    assert!(
        h.state().compile_views.reduction_anim.is_none(),
        "and the index-reduction replay must not have been built at all — building \
             it is the symptom that it was drawn under the Initialization tab",
    );
}

#[test]
fn report_cache_preserved_for_same_stage() {
    let mut app = App::test_default();
    app.stage_views.built_for = Some(StageKind::Structural);
    app.stage_views.spy_plot = Some(None);
    app.stage = StageKind::Structural;

    // Same stage — nothing should be dropped, and `reset_for` says so.
    let reset = app.stage_views.reset_for(StageKind::Structural);

    assert!(!reset, "the same stage must not report a reset");
    assert!(
        app.stage_views.spy_plot.is_some(),
        "rebuilding a view that was already correct wastes the work the cache exists \
             to avoid — and on a large model that work is seconds, not milliseconds",
    );
}

/// The model list renders **without an `App`**, and reports a click instead
/// of acting on it.
///
/// This is the payoff of the whole extraction, and the reason the signature
/// was narrowed rather than left as `&mut self`. A pane that takes `&mut App`
/// can be *called* in a test but not *isolated* in one: every assertion is
/// entangled with 85 other fields, and a failure never tells you which.
///
/// **`ModelListState` is the entire input here.** No worker, no channels, no
/// compile — the harness drives one struct.
#[test]
fn the_model_list_renders_and_reports_without_an_app() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    let state = ModelListState {
        dir: String::new(),
        files: vec![
            PathBuf::from("RcCircuit.mo"),
            PathBuf::from("MotorWithBrake.mo"),
        ],
        // Park the scratch poll, or frame one rescans an empty `dir` and
        // wipes the list — finding R2, the trap that made two UI tests pass
        // while checking nothing.
        polled_at: Some(std::time::Instant::now()),
        filter: "rc".to_owned(),
        ..ModelListState::default()
    };

    // The closure outlives this scope, so the observed navigation goes into a
    // shared cell rather than a captured local.
    let nav_seen = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let sink = std::rc::Rc::clone(&nav_seen);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1600.0, 1200.0))
        .build_ui_state(
            |ui, s: &mut ModelListState| {
                let out = s.ui(ui, None, false, false, false);
                if let Some(ModelListNav::Select(p)) = out.nav {
                    *sink.borrow_mut() = Some(p.display().to_string());
                }
            },
            state,
        );
    h.run_steps(2);

    assert!(
        h.query_by_label_contains("RcCircuit").is_some(),
        "the filtered specimen must render with no `App` in sight",
    );
    assert!(
        h.query_by_label_contains("MotorWithBrake").is_none(),
        "and the filter must still exclude the other one — a pane that renders \
             everything regardless would pass the assertion above too",
    );

    h.get_all_by_label_contains("RcCircuit")
        .next()
        .expect("the row")
        .click();
    h.run_steps(2);

    assert_eq!(
        nav_seen.borrow().as_deref(),
        Some("RcCircuit.mo"),
        "a click must be REPORTED as a navigation, not applied — the list does not \
             own the stages, the log or the question bar that opening a specimen resets",
    );
}

/// Every animation pane **says when it has nothing to show**.
///
/// Finding C6: six animation panes, testable all along and never tested. The
/// earlier reading assumed they were out of reach because they sit near
/// `Painter` calls — checked, and wrong: their controls, step labels and
/// state text are ordinary widgets (H7).
///
/// These are the **most** empty-prone panes in HRW. Most models have no
/// algebraic loop to tear, no alias eliminations, no `pre()` lowering. A
/// reader meets the empty state far more often than the animation, so a pane
/// that rendered blank would train them to read "nothing here" as normal —
/// and the one time it meant "this failed" would look identical.
///
/// Asserts the empty state only. The populated case needs a real report and
/// belongs with the `slow-tests`.
#[test]
fn every_animation_pane_reports_having_nothing_to_show() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    // `App::test_default` has no compiled stages, so every animation's source
    // report is absent — which is the state under test.
    type Pane = fn(&mut App, &mut egui::Ui);
    // **Five until 2026-11-04**, when the alias and IC-plan panes went with the
    // views they drew. Both said "(no ... in this report)" for every real compile,
    // because the fields they read are not published on v0.10.0.
    let panes: [(&str, Pane, &str); 3] = [
        // **Was "no DAE available for tearing", which was usually untrue.** The
        // DAE is normally present; what is absent is the *tearing*, because the
        // compiler stopped at matching. `structural_unavailable` says which
        // (2026-08-04) — a pane that names the wrong cause is worse than one that
        // names none, because it sends the reader looking in the wrong place.
        ("tearing", |a, ui| a.tearing_anim_ui(ui), "No tearing"),
        (
            "connection",
            |a, ui| a.connection_anim_ui(ui),
            "no connections in this model",
        ),
        // **Back to a claim about the model**, since the re-model landed
        // 2026-11-03. Through the rebase this expected "pre() lowering stepping
        // is being rebuilt" — the placeholder's sentence, which said HRW could
        // not show the pass. That was the right message while it was true, and
        // it is the shape `awaiting_remodel_note` exists for: a reader must not
        // read an HRW gap as a fact about their model.
        //
        // Now the data is real, so the empty pane makes the other claim — this
        // *model* uses no history operator — which is what `App::test_default`
        // with no compile produces. `pre_lowering_anim::EMPTY_MESSAGE` is the
        // one home for the sentence, and
        // `pre_lowering_anim::tests::the_empty_pane_says_what_is_absent` pins
        // that it talks about the model rather than about HRW.
        (
            "pre_lowering",
            |a, ui| a.pre_lowering_anim_ui(ui),
            "No history operators in this model.",
        ),
    ];

    for (name, render, expected) in panes {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(900.0, 700.0))
            .build_ui_state(
                move |ui, app: &mut App| render(app, ui),
                App::test_default(),
            );
        h.run_steps(2);

        assert!(
            h.query_by_label_contains(expected).is_some(),
            "the {name} animation renders blank with no report. A blank pane and a \
             broken one are the same picture, and this is a pane readers meet empty \
             most of the time",
        );
    }
}

/// **A pane whose animation EXISTS and holds nothing says so too.**
///
/// The sibling of [`every_animation_pane_reports_having_nothing_to_show`], which covers
/// the other state — no report at all, so no animation is built and `app.rs` speaks.
/// This one covers the state where the report is there, the animation was built, and it
/// is empty, so the view speaks for itself.
///
/// # Why the two states need different messages, and therefore different tests
///
/// They mean different things, and the wording is the only thing carrying the
/// difference. *"(no alias eliminations in this **report**)"* means HRW found nothing
/// to read. *"No alias eliminations in this **model**."* means the compiler reported
/// an empty list — a fact about the model. The first is about HRW's reach; the second
/// is a claim about Rumoca's output.
///
/// **That distinction is the charter's absence rule in miniature**, and until
/// 2026-08-24 only the first of each pair was tested. `BouncingBall` and
/// `SingleInertia` both reach the second one for real: their initialization stage
/// carries `blocks: []`.
///
/// # What this does not check
///
/// Whether the wording *should* distinguish them more clearly than *report* versus
/// *model* does. That is a pane claim and Doug's to rule on; it is recorded in
/// `docs/ui-findings.md` rather than changed here.
///
/// # The ic_plan fixture gained a verdict on 2026-08-25 (finding C19)
///
/// It used to be a bare `blocks: []`, which reaches the pane's **no-verdict** arm —
/// a state neither real specimen produces. `BouncingBall` and `SingleInertia` both
/// carry `determinacy.verdict`, so the fixture now does too, and the bare form is a
/// second case rather than the only one. Both arms that *speak* are covered here;
/// the arm that deliberately stays silent — a verdict HRW cannot paraphrase — is
/// pinned by `ic_plan_anim::tests::the_empty_plan_gloss_is_shown_only_for_the_verdict_it_paraphrases`,
/// because it asserts an absence and this harness queries for presence.
#[test]
fn an_animation_built_from_an_empty_report_says_the_model_has_none() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    type Pane = fn(&mut App, &mut egui::Ui);
    // (name, the stage to sit on, its report, the pane, what it must say)
    // **All three cases were the alias and IC-plan panes, both deleted 2026-11-04**,
    // so this list is the `pre()`-lowering pane alone. The property is unchanged and
    // worth keeping with one subject: an empty report must say **the model has none**,
    // not that the pane found nothing — the absence-versus-silence distinction. A
    // second subject returns with the next view fed by a report list.
    let cases: [(&str, StageKind, serde_json::Value, Pane, &str); 1] = [(
        "pre_lowering",
        StageKind::Events,
        serde_json::json!({ "pre_lowering_sites": [] }),
        |a, ui| a.pre_lowering_anim_ui(ui),
        // `pre_lowering_anim::EMPTY_MESSAGE`, which is the view's own words about the
        // MODEL rather than about the pane's luck reading a report.
        "No history operators in this model",
    )];

    for (name, stage, report, render, expected) in cases {
        let mut app = App::test_default();
        app.selected = Some(PathBuf::from("/test/specimen.mo"));
        app.stage = stage;
        *app.stages.get_mut(stage) = Stage::ok(report);

        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(900.0, 700.0))
            .build_ui_state(move |ui, app: &mut App| render(app, ui), app);
        h.run_steps(2);

        assert!(
            h.query_by_label_contains(expected).is_some(),
            "the {name} pane built an animation from an empty list and then said \
             nothing about it. An empty report and an unreadable one are different \
             facts, and the message is the only thing that carries the difference",
        );
    }
}

/// The source map **says when the model has no source mapping**.
///
/// Finding C12, and it is reachable by a route worth knowing: the SourceMap
/// sub-view is only *offered* when the sheet has source lines, but
/// `Viewport::dae` survives a specimen change (it was `Viewport::flatten` until the
/// sheet moved to DAE, 2026-12-04). Sit on SourceMap for a
/// model that has one, load a model that does not, and this is what you see.
///
/// **Deferred as needing a compile, and that was wrong.** `EquationSheet`
/// derives `Default` and its fields are public, so the state is one struct
/// literal away — the deferral was an assumption about the type, not a fact
/// about it. Checking cost less than the deferral did.
///
/// Its sibling `"(no equation sheet)"` stays unreachable (C1): the only call
/// site is gated on `dae_ready`, which *is* `cached_equation_sheet
/// .is_some()`.
#[test]
fn the_source_map_reports_a_model_with_no_mapping() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    let mut app = App::test_default();
    // A sheet that exists but carries no source lines: the exact state a
    // persisting sub-view lands the reader in.
    app.cached_equation_sheet = Some(equation_sheet::EquationSheet::default());
    app.viewport.dae = DaeView::SourceMap;

    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(900.0, 700.0))
        .build_ui_state(|ui, a: &mut App| a.source_map_ui(ui), app);
    h.run_steps(2);

    assert!(
        h.query_by_label_contains("no source mapping available")
            .is_some(),
        "a sheet with no source lines must say so. Rendering blank here is worse than \
         elsewhere: the reader arrived on this sub-view by inertia, not by choosing \
         it, so a blank pane looks like the tab they picked is broken",
    );
}

#[test]
fn drain_worker_libraries_ok_updates_status() {
    let (mut app, tx) = App::test_with_sender();
    app.libraries_busy = true;
    tx.send(FromWorker::Libraries(Ok(3))).unwrap();
    app.drain_worker();
    assert!(!app.libraries_busy);
    assert!(app.library_status.contains("3"));
}

#[test]
fn drain_worker_libraries_err_updates_status() {
    let (mut app, tx) = App::test_with_sender();
    app.libraries_busy = true;
    tx.send(FromWorker::Libraries(Err("boom".into()))).unwrap();
    app.drain_worker();
    assert!(!app.libraries_busy);
    assert!(app.library_status.contains("boom"));
}

#[test]
fn drain_worker_compile_progress_updates_stages_for_current_specimen() {
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({"parsed": true})),
        ..Default::default()
    };
    tx.send(FromWorker::CompileProgress { path, stages })
        .unwrap();
    app.drain_worker();
    assert!(app.stages.parse.value.is_some());
}

#[test]
fn drain_worker_compile_progress_ignored_for_stale_specimen() {
    let (mut app, tx) = App::test_with_sender();
    app.selected = Some(PathBuf::from("/test/current.mo"));
    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({"parsed": true})),
        ..Default::default()
    };
    tx.send(FromWorker::CompileProgress {
        path: PathBuf::from("/test/stale.mo"),
        stages,
    })
    .unwrap();
    app.drain_worker();
    assert!(app.stages.parse.value.is_none());
}

/// **A partial result drops the views built from the previous compile's reports.**
///
/// Found by the 2026-08-23 column read of `drain_worker`, ruled on 2026-08-24. The
/// arm replaced `self.stages` with new partial reports and invalidated nothing, and
/// `StageViewCaches::reset_for` keys on the *stage* — which does not change
/// mid-compile — so a cached view survived until `Compiled` landed.
///
/// **The pane then drew the previous compile's matrix over the current compile's
/// report.** Real data, correctly computed, attributed to the wrong run: the fiction
/// class `CLAUDE.md` names when it requires everything on screen to be traceable to
/// what Rumoca did on *this* run. And the tab colours advanced with the pipeline while
/// the pane held still, so two things on screen described the same instant differently
/// — during Recompile, whose entire purpose is to show what an edit changed.
///
/// # Why `compile_views` is deliberately NOT dropped here
///
/// The asymmetry is the point, and it is by source rather than by convenience.
/// `stage_views` is built from stage reports, which a progress message delivers.
/// `compile_views` holds replays built from frames, which arrive **only** with
/// `Compiled` — dropping them here would blank every animation for the whole compile
/// with nothing to rebuild from. The second assertion pins that, because a fix that
/// invalidated both would pass a test checking only the first.
#[test]
fn drain_worker_compile_progress_drops_views_built_from_the_previous_report() {
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());

    // A view cached from the previous compile, keyed to the stage on screen.
    app.stage = StageKind::Structural;
    app.stage_views.built_for = Some(StageKind::Structural);
    app.stage_views.incidence = Some(None);
    // And a replay from that compile's frames, which this message carries none of.
    app.compile_views.pre_lowering_anim = Some(None);

    tx.send(FromWorker::CompileProgress {
        path,
        stages: StageBundle {
            structural: Stage::ok(serde_json::json!({"incidence": {"n_eq": 1, "n_var": 1}})),
            ..Default::default()
        },
    })
    .unwrap();
    app.drain_worker();

    assert!(
        app.stage_views.incidence.is_none(),
        "the view built from the previous compile's report survived a new report, so \
         the pane draws one run's matrix over another run's data",
    );
    assert!(
        app.stage_views.built_for.is_none(),
        "the key must go too, or the next paint reuses the cache for this same stage",
    );
    assert!(
        app.compile_views.pre_lowering_anim.is_some(),
        "the frame-built replays must survive: frames arrive only with `Compiled`, so \
         dropping them here blanks every animation for the whole compile with nothing \
         to rebuild from",
    );
}

/// **A partial result must not claim the compile finished.**
///
/// `CompileProgress` carries a documented contract in its own arm: *"Compilation is
/// still running, so DON'T touch `compiling`, `stage`, `def_index`, or the bridge —
/// the final `Compiled` owns those."* Nothing checked it, and every field it names is
/// one the UI reads to decide whether work is still happening. Setting `compiling`
/// here would stop the spinner and re-enable the buttons **mid-pipeline**, which looks
/// exactly like a finished compile that produced half a model.
///
/// Written during the 2026-08-23 column read of this router, as the companion to the
/// finding recorded in `docs/unattended-runs.md`: the same arm replaces `self.stages`
/// without invalidating the view caches built from the previous report, which is a
/// question about what a pane shows and therefore Doug's to rule on rather than
/// Claude's to change.
#[test]
fn drain_worker_compile_progress_does_not_claim_the_compile_finished() {
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.compiling = true;
    app.stage = StageKind::Flatten;

    tx.send(FromWorker::CompileProgress {
        path,
        stages: StageBundle {
            parse: Stage::ok(serde_json::json!({"parsed": true})),
            ..Default::default()
        },
    })
    .unwrap();
    app.drain_worker();

    assert!(
        app.compiling,
        "a partial result cleared `compiling`; the spinner stops and the buttons \
         re-enable while the pipeline is still running",
    );
    assert_eq!(
        app.stage,
        StageKind::Flatten,
        "a partial result moved the displayed stage out from under the reader",
    );
    assert!(
        app.def_index.is_empty(),
        "`def_index` is the final compile's to publish",
    );
    assert!(
        app.stages.parse.value.is_some(),
        "the stages it IS responsible for must still land, or this test would pass \
         against an arm that ignored the message entirely",
    );
}

/// **A superseded navigation result must not clear the indicator for the one still
/// in flight.**
///
/// From the 2026-08-23 column read of `drain_worker`'s six arms. Three of them refuse
/// to act on a result that is no longer awaited — `CompileProgress`, `Compiled` and
/// `Simulated` each compare the message's `path` against `selected`, and `DefTree` was
/// the arm that did not.
///
/// Nothing gates navigation while a fetch runs, so clicking a second class before
/// the first returns is ordinary use, and the worker is FIFO: the first result
/// arrives and used to clear `nav_loading` outright, so the pane stopped saying
/// "opening B…" while B was still being fetched.
///
/// The pair of assertions is the point. Checking only that the stale arrival leaves
/// the indicator alone would pass on an arm that never cleared it at all.
#[test]
fn drain_worker_def_tree_keeps_the_indicator_for_a_request_still_in_flight() {
    let (mut app, tx) = App::test_with_sender();
    app.nav_loading = Some("Modelica.Electrical.Analog.Basic.Resistor".to_owned());

    // The earlier request lands after the reader has moved on to another class.
    tx.send(FromWorker::DefTree {
        name: "Modelica.Blocks.Sources.Constant".to_owned(),
        result: Ok((serde_json::json!({"class": "Constant"}), BTreeMap::new())),
    })
    .unwrap();
    app.drain_worker();

    assert_eq!(
        app.nav_loading.as_deref(),
        Some("Modelica.Electrical.Analog.Basic.Resistor"),
        "a superseded result cleared the indicator for the request still in flight, so \
         the pane reported nothing loading during a load",
    );
    assert_eq!(app.nav.len(), 1, "the earlier class was still asked for");

    // And the awaited one does clear it.
    tx.send(FromWorker::DefTree {
        name: "Modelica.Electrical.Analog.Basic.Resistor".to_owned(),
        result: Ok((serde_json::json!({"class": "Resistor"}), BTreeMap::new())),
    })
    .unwrap();
    app.drain_worker();
    assert!(app.nav_loading.is_none(), "the awaited result clears it");
    assert_eq!(app.nav.len(), 2);
}

#[test]
fn drain_worker_compiled_clears_caches_and_updates_state() {
    // Draining a Compiled makes the app publish every stage's IR, deleting the file
    // for any stage this synthetic bundle lacks. Without the guard that overwrites
    // Doug's real stage files with one -- reported 2026-09-04 as "only 2 stage files".
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.compiling = true;
    app.stage_views.spy_plot = Some(None);
    app.stage_views.incidence = Some(None);
    app.stage_views.built_for = Some(StageKind::Parse);
    app.live_breakpoint_armed = false;

    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({})),
        ..Default::default()
    };
    tx.send(FromWorker::Compiled {
        path,
        model: Some("TestModel".into()),
        stages,
        def_index: BTreeMap::new(),
        equation_sheet: None,
        identifier_index: None,
        matching_frames: Vec::new(),
        tarjan_frames: Vec::new(),
        tearing_frames: Vec::new(),
        pre_lowering_sites: Vec::new(),
        connection_frames: Vec::new(),
        resolved_references: Vec::new(),
        flat: None,
        dae: None,
        library_source: None,
    })
    .unwrap();
    app.drain_worker();

    assert!(!app.compiling);
    assert_eq!(app.model.as_deref(), Some("TestModel"));
    assert!(app.stage_views.spy_plot.is_none());
    assert!(app.stage_views.incidence.is_none());
    assert!(app.stage_views.built_for.is_none());
    assert!(app.pending_live_debug.is_none());
}

#[test]
fn drain_worker_compiled_stale_path_ignored() {
    // Draining a Compiled makes the app publish every stage's IR, deleting the file
    // for any stage this synthetic bundle lacks. Without the guard that overwrites
    // Doug's real stage files with one -- reported 2026-09-04 as "only 2 stage files".
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    app.selected = Some(PathBuf::from("/test/current.mo"));
    app.compiling = true;

    tx.send(FromWorker::Compiled {
        path: PathBuf::from("/test/stale.mo"),
        model: Some("StaleModel".into()),
        stages: StageBundle::default(),
        def_index: BTreeMap::new(),
        equation_sheet: None,
        identifier_index: None,
        matching_frames: Vec::new(),
        tarjan_frames: Vec::new(),
        tearing_frames: Vec::new(),
        pre_lowering_sites: Vec::new(),
        connection_frames: Vec::new(),
        resolved_references: Vec::new(),
        flat: None,
        dae: None,
        library_source: None,
    })
    .unwrap();
    app.drain_worker();

    assert!(app.compiling);
    assert!(app.model.is_none());
}

#[test]
fn drain_worker_compiled_applies_pending_stage() {
    // Draining a Compiled makes the app publish every stage's IR, deleting the file
    // for any stage this synthetic bundle lacks. Without the guard that overwrites
    // Doug's real stage files with one -- reported 2026-09-04 as "only 2 stage files".
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.compiling = true;
    app.pending_stage = Some(StageKind::Flatten);

    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({})),
        resolve: Stage::ok(serde_json::json!({})),
        ..Default::default()
    };
    tx.send(FromWorker::Compiled {
        path,
        model: Some("TestModel".into()),
        stages,
        def_index: BTreeMap::new(),
        equation_sheet: None,
        identifier_index: None,
        matching_frames: Vec::new(),
        tarjan_frames: Vec::new(),
        tearing_frames: Vec::new(),
        pre_lowering_sites: Vec::new(),
        connection_frames: Vec::new(),
        resolved_references: Vec::new(),
        flat: None,
        dae: None,
        library_source: None,
    })
    .unwrap();
    app.drain_worker();

    assert_eq!(
        app.stage,
        StageKind::Flatten,
        "pending_stage should override last_successful_stage"
    );
    assert!(
        app.pending_stage.is_none(),
        "pending_stage should be consumed"
    );
    assert!(
        !app.viewing_log,
        "viewing_log should be cleared after compilation"
    );
}

#[test]
fn drain_worker_compiled_falls_back_without_pending_stage() {
    // Draining a Compiled makes the app publish every stage's IR, deleting the file
    // for any stage this synthetic bundle lacks. Without the guard that overwrites
    // Doug's real stage files with one -- reported 2026-09-04 as "only 2 stage files".
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.compiling = true;
    app.pending_stage = None;

    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({})),
        resolve: Stage::ok(serde_json::json!({})),
        ..Default::default()
    };
    tx.send(FromWorker::Compiled {
        path,
        model: Some("TestModel".into()),
        stages,
        def_index: BTreeMap::new(),
        equation_sheet: None,
        identifier_index: None,
        matching_frames: Vec::new(),
        tarjan_frames: Vec::new(),
        tearing_frames: Vec::new(),
        pre_lowering_sites: Vec::new(),
        connection_frames: Vec::new(),
        resolved_references: Vec::new(),
        flat: None,
        dae: None,
        library_source: None,
    })
    .unwrap();
    app.drain_worker();

    assert_eq!(
        app.stage,
        StageKind::Resolve,
        "should fall back to last_successful_stage"
    );
}

#[test]
fn drain_worker_compiled_preserves_log_view() {
    // Draining a Compiled makes the app publish every stage's IR, deleting the file
    // for any stage this synthetic bundle lacks. Without the guard that overwrites
    // Doug's real stage files with one -- reported 2026-09-04 as "only 2 stage files".
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.compiling = true;
    app.viewing_log = true;

    let stages = StageBundle {
        parse: Stage::ok(serde_json::json!({})),
        resolve: Stage::ok(serde_json::json!({})),
        ..Default::default()
    };
    tx.send(FromWorker::Compiled {
        path,
        model: Some("TestModel".into()),
        stages,
        def_index: BTreeMap::new(),
        equation_sheet: None,
        identifier_index: None,
        matching_frames: Vec::new(),
        tarjan_frames: Vec::new(),
        tearing_frames: Vec::new(),
        pre_lowering_sites: Vec::new(),
        connection_frames: Vec::new(),
        resolved_references: Vec::new(),
        flat: None,
        dae: None,
        library_source: None,
    })
    .unwrap();
    app.drain_worker();

    assert!(app.viewing_log, "should not yank user off the Log tab");
    assert_eq!(
        app.stage,
        StageKind::Resolve,
        "stage should still be updated for when user clicks away"
    );
}

/// `.hrw-bridge/stages/simulation.json` exists exactly when the app holds a run.
///
/// # Why all four transitions, and not just the happy one
///
/// The file is written on a **simulate** while the other eleven stage files are written
/// on a **compile**, so it is the one stage file that can outlive the model it describes.
/// A `simulation.json` left over from the previous specimen is not a stale-looking file
/// — it is indistinguishable from a current one, and Claude reads these as fact.
///
/// So the invariant is `file exists ⟺ sim_data.is_some()`, and it is maintained at a
/// single site (`App::set_sim_data`) rather than at the four places `sim_data` is
/// written. This test drives all four: a result arriving, a failure arriving, a new run
/// starting, and the specimen being cleared. Three of the four clear the data, and it is
/// exactly the sort of roster where a column read keeps finding one member that forgot.
#[test]
fn the_simulation_bridge_file_follows_the_data() {
    let _stages = crate::ui_tests::StageFiles::preserved();
    let sim_file = std::path::Path::new(crate::bridge::STAGES_DIR).join("simulation.json");

    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    // **`model` as well as `selected`**, because `start_simulation` needs both: it is
    // guarded on `(selected, model)` and does nothing at all without a model. Setting
    // only `selected` made transition 3 below pass vacuously — the file survived
    // because the method returned early, which is exactly the "green for the wrong
    // reason" shape this suite keeps finding.
    app.model = Some("TestSpecimen".to_owned());

    // Nothing simulated yet: absence is the honest state, and `preserved()` has
    // already moved any real file out of the way.
    let _ = std::fs::remove_file(&sim_file);
    assert!(!sim_file.exists(), "precondition: no run, no file");

    // 1. A result arrives.
    tx.send(FromWorker::Simulated {
        path: path.clone(),
        result: Ok(SimData {
            times: vec![0.0, 1.0],
            names: vec!["x".into()],
            data: vec![vec![2.0, 7.0]],
            n_states: 1,
            is_state: Vec::new(),
            state_coordinate: Vec::new(),
            has_discontinuities: false,
            solver_steps: vec![],
        }),
    })
    .unwrap();
    app.drain_worker();
    assert!(sim_file.exists(), "a completed run must publish its data");
    let published: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sim_file).expect("read")).expect("json");
    assert_eq!(
        published["variables"][0]["final"], 7.0,
        "and the file must carry THIS run's numbers, not a placeholder",
    );

    // 2. A failure arrives. There is no data, so there must be no file — a reader
    //    finding one would attribute the previous run's trajectory to a failed one.
    tx.send(FromWorker::Simulated {
        path: path.clone(),
        result: Err("solver error: step size is too small at time = 0".to_owned()),
    })
    .unwrap();
    app.drain_worker();
    assert!(
        !sim_file.exists(),
        "a failed run must remove the previous run's file",
    );

    // 3. A new run starting clears it too, so the pane and the file agree while the
    //    worker is busy.
    app.set_sim_data(Some(SimData {
        times: vec![0.0],
        names: vec!["x".into()],
        data: vec![vec![1.0]],
        n_states: 1,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: vec![],
    }));
    assert!(sim_file.exists(), "fixture for the next transition");
    app.start_simulation();
    assert!(!sim_file.exists(), "starting a run clears the old file");

    // 4. Clearing the specimen clears it — the transition that would otherwise carry
    //    one model's trajectory into the next model's session.
    app.set_sim_data(Some(SimData {
        times: vec![0.0],
        names: vec!["x".into()],
        data: vec![vec![1.0]],
        n_states: 1,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: vec![],
    }));
    assert!(sim_file.exists(), "fixture for the last transition");
    app.clear_specimen_state(false);
    assert!(
        !sim_file.exists(),
        "a new specimen must not inherit the previous one's simulation",
    );
}

#[test]
fn drain_worker_simulated_ok_stores_data() {
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.sim_running = true;

    tx.send(FromWorker::Simulated {
        path,
        result: Ok(SimData {
            times: vec![0.0, 1.0],
            names: vec!["x".into()],
            data: vec![vec![0.0, 1.0]],
            n_states: 1,
            is_state: Vec::new(),
            state_coordinate: Vec::new(),
            has_discontinuities: false,
            solver_steps: vec![],
        }),
    })
    .unwrap();
    app.drain_worker();

    assert!(!app.sim_running);
    assert!(app.sim_data.is_some());
    assert!(app.sim_error.is_none());
}

/// **`CopyCatcher` sees a copy issued by a plugin registered BEFORE it.**
///
/// # The property, and why it is the one to pin
///
/// egui's `LabelSelectionState` pushes `CopyText` from its own `on_end_pass`, and it is
/// registered at `context.rs:737`. Anything that hopes to observe that copy must run
/// **later in the plugin order** — and I got that wrong twice in one evening, in two
/// different ways, both silent:
///
/// 1. reading `ctx.output()` on the next frame — `end_pass` has already taken it;
/// 2. `Context::on_end_pass`, which registers into egui's `CallbackPlugin` — added at
///    `context.rs:733`, **four lines before** the selection plugin, so it runs first
///    and finds nothing.
///
/// Neither failure had a symptom of its own: the button simply did nothing, and Doug
/// could only report the cosmetics around it. **So the ordering gets a test rather than
/// a third careful reading.**
///
/// The emitter stands in for `LabelSelectionState`: registered first, copying from its
/// own `on_end_pass`. If `CopyCatcher` ever runs before it again, the sink is empty and
/// this fails by name.
#[test]
fn the_copy_catcher_runs_after_plugins_registered_before_it() {
    struct Emitter;
    impl egui::Plugin for Emitter {
        fn debug_name(&self) -> &'static str {
            "test_emitter"
        }
        fn on_end_pass(&mut self, ui: &mut egui::Ui) {
            ui.copy_text("selected prose".to_owned());
        }
    }

    let sink: CopySink = CopySink::default();
    let mut h = egui_kittest::Harness::new_ui(|_ui| {});
    // Registered in the same relative order egui uses: the copier first.
    h.ctx.add_plugin(Emitter);
    h.ctx.add_plugin(CopyCatcher(std::sync::Arc::clone(&sink)));
    h.run_steps(2);

    assert_eq!(
        sink.lock().expect("sink").take().as_deref(),
        Some("selected prose"),
        "a copy pushed by an earlier plugin's on_end_pass must be visible to ours \u{2014} \
         if it is not, the catcher is running too early and the capture silently does \
         nothing, which is exactly how this shipped twice",
    );
}

/// **A run in progress is announced once, in words, by the Simulation pane.**
///
/// Doug removed the pane's spinner on 2026-08-30 — the same ruling as the two Run
/// buttons an hour earlier, and the same division of labour: **the tab row carries
/// the spinner, the pane says what is happening.** He kept the wording, so the two
/// no longer duplicate each other.
///
/// # What this can and cannot see, which is why it asserts a sentence
///
/// `ui.spinner()` paints and carries no accessibility label, so **neither the spinner
/// that went nor the one that stayed is queryable** — the same blind spot as the
/// extra divider removed the same day. This pins the half that is visible: that a
/// running simulation still says so here. It is not a check that the spinner is gone,
/// and no headless test can be.
#[test]
fn a_running_simulation_is_announced_in_the_pane() {
    use egui_kittest::kittest::Queryable;

    let mut app = App::test_default();
    app.test_set_ui_mode_specimen();
    app.test_set_session_state("RcCircuit.mo", "RcCircuit", StageKind::Simulation);
    app.sim_running = true;

    let h = crate::ui_tests::harness(app);
    assert!(
        h.query_by_label_contains("simulating").is_some(),
        "a run in progress must still be announced in the pane \u{2014} the tab row's \
         spinner is a bare painted widget with no words, so dropping this sentence \
         would leave the Simulation view silent about what it is doing",
    );
}

#[test]
fn drain_worker_simulated_err_stores_error() {
    // Draining a `Simulated` now syncs `stages/simulation.json`, so this test writes
    // into live state whether it means to or not.
    let _stages = crate::ui_tests::StageFiles::preserved();
    let (mut app, tx) = App::test_with_sender();
    let path = PathBuf::from("/test/specimen.mo");
    app.selected = Some(path.clone());
    app.sim_running = true;

    tx.send(FromWorker::Simulated {
        path,
        result: Err("solver diverged".into()),
    })
    .unwrap();
    app.drain_worker();

    assert!(!app.sim_running);
    assert!(app.sim_data.is_none());
    assert!(app.sim_error.as_deref() == Some("solver diverged"));
}

#[test]
fn drain_worker_log_appends_entry() {
    let (mut app, tx) = App::test_with_sender();
    tx.send(FromWorker::Log(LogEntry {
        elapsed_secs: 0.0,
        level: crate::worker::LogLevel::Info,
        message: "test log".into(),
        depth: 0,
    }))
    .unwrap();
    app.drain_worker();
    assert_eq!(app.log_entries.len(), 1);
    assert!(app.log_entries[0].message.contains("test log"));
}

/// **Every link verb states whether it needs a specimen, and opening a document does not.**
///
/// # This test is NOT what stops a new verb being forgotten — read `requires_specimen`
///
/// It used to claim it was, and the claim was false in the way that matters: a test over a
/// **hand-written list of siblings cannot see a new sibling.** It listed three exempt verbs
/// and one requiring one, passed for 26 days, and was green the day `OpenDoc` shipped
/// defaulting to the wrong answer — the second time Doug reported *"the link does nothing"*
/// from this one function. **The enforcement is now the exhaustive `match` in
/// `requires_specimen`, which does not compile until a new variant is ruled on.**
///
/// **So what this test is still for** is the part a compiler cannot check: that the
/// rulings are the *right* ones. An exhaustive match forces an answer; it cannot tell a
/// correct answer from a confident wrong one, and `OpenDoc` returning `true` would have
/// compiled perfectly. The cases below are the ones whose answer was got wrong in
/// practice, plus a contrast so the whole thing cannot pass vacuously.
#[test]
fn link_verbs_declare_whether_they_need_a_specimen() {
    // Navigation between FILES: no model is involved, so a reader with nothing loaded
    // must still be able to follow a citation. Both historical failures are in this
    // list — `OpenLab` (2026-08-05) and `OpenDoc` (2026-08-31).
    for link in [
        HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: None,
        },
        HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: Some("station-1-the-failure-itself".to_owned()),
        },
        HrwLink::OpenDoc("upstream-issues.md".to_owned()),
        HrwLink::OpenSource("crates/rumoca-core/src/lib.rs#VarName".to_owned()),
        HrwLink::OpenNotebook("structural-vs-numerical-rank.nb".to_owned()),
        HrwLink::ArmBreakpoint("augment-entry".to_owned()),
        HrwLink::LoadSpecimen("RcCircuit".to_owned()),
    ] {
        assert!(
            !link.requires_specimen(),
            "{} must be followable with nothing loaded",
            link.describe(),
        );
    }
    // And the contrast, so this is not vacuously true: a verb that acts *on* a
    // loaded model genuinely does need one.
    assert!(
        HrwLink::SwitchStage(StageKind::Structural, None).requires_specimen(),
        "switching stages without a specimen would half-apply",
    );
    assert!(
        HrwLink::Follow("resistor.R".to_owned()).requires_specimen(),
        "following an identifier with no model has no referent",
    );
}

/// **The lab-citation forms parse.** Missing when the form shipped, which is
/// exactly the gap a must-fire test exists to close: `fixture_lab_links_all_resolve`
/// only checks links found in *fixture* labs, and `lab_citations_…` only checks
/// that cited names exist — **neither exercises the parser itself**, so a form that
/// failed to parse would show up as "the link does nothing" with nothing failing.
/// *(Placed with its own `#[test]`, and the one below restored: inserting this
/// between `#[test]` and `fn parse_hrw_link_load_specimen` stole the attribute and
/// silently un-tested that function — the fourth recorded instance of the trap
/// `CLAUDE.md` warns about. **`dead_code = "deny"`, adopted this morning, is what
/// caught it**; without that lint the suite would have gone green one test short.)*
#[test]
fn parse_hrw_link_lab_and_station() {
    assert_eq!(
        parse_hrw_link("hrw://lab/failure-parse"),
        Some(HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: None
        }),
    );
    assert_eq!(
        parse_hrw_link(
            "hrw://lab/failure-parse/station/station-4-the-distinction-this-specimen-anchors"
        ),
        Some(HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: Some("station-4-the-distinction-this-specimen-anchors".to_owned()),
        }),
    );
    // An empty name names nothing, as with `notebook/`.
    assert_eq!(parse_hrw_link("hrw://lab/"), None);
}

#[test]
fn parse_hrw_link_load_specimen() {
    let link = parse_hrw_link("hrw://load/BouncingBall");
    assert!(matches!(link, Some(HrwLink::LoadSpecimen(ref s)) if s == "BouncingBall"));
}

/// **An unknown breakpoint anchor must NOT parse** (`docs/ideas.md` #73).
///
/// This is the whole reason the name is validated in the parser rather than
/// at dispatch: `fixture_lab_links_all_resolve` walks every link in every
/// lab, so a typo — or an anchor whose locating fragment was edited away —
/// fails the suite. Accepting the link and reporting the problem at click
/// time would move the discovery into the middle of a run, which is exactly
/// where a lab must not surprise its reader.
#[test]
fn parse_hrw_link_breakpoint_validates_the_anchor_name() {
    assert!(
        matches!(
            parse_hrw_link("hrw://breakpoint/decision"),
            Some(HrwLink::ArmBreakpoint(ref n)) if n == "decision"
        ),
        "`decision` is a real anchor and must parse",
    );
    assert_eq!(
        parse_hrw_link("hrw://breakpoint/desicion"),
        None,
        "a misspelled anchor must fail the link checker, not the walker",
    );
    assert_eq!(parse_hrw_link("hrw://breakpoint/"), None);
}

/// **Arming a breakpoint needs no specimen.**
///
/// It targets Rumoca's source, and `matching-live.md` deliberately has the
/// reader place breakpoints in a session before the model finishes
/// compiling. Requiring one would refuse the link at exactly the moment the
/// lab tells them to click it.
#[test]
fn arming_a_breakpoint_does_not_require_a_specimen() {
    assert!(
        !HrwLink::ArmBreakpoint("decision".to_owned()).requires_specimen(),
        "the anchor is in matching.rs, not in the model",
    );
}

#[test]
fn parse_hrw_link_switch_stage() {
    let link = parse_hrw_link("hrw://stage/Structural");
    assert!(matches!(
        link,
        Some(HrwLink::SwitchStage(StageKind::Structural, None))
    ));
}

#[test]
fn parse_hrw_link_load_and_switch() {
    let link = parse_hrw_link("hrw://load/GearWithBrake/Parse");
    assert!(
        matches!(link, Some(HrwLink::LoadAndSwitch(ref s, StageKind::Parse, None)) if s == "GearWithBrake")
    );
}

#[test]
fn parse_hrw_link_invalid_stage() {
    assert!(parse_hrw_link("hrw://stage/Bogus").is_none());
}

#[test]
fn parse_hrw_link_not_hrw_scheme() {
    assert!(parse_hrw_link("https://example.com").is_none());
}

/// `hrw://doc/` keeps the whole tail, because documents nest.
///
/// The one thing this form does that no other link form does: it **rejoins** the
/// remaining segments instead of matching a fixed count. `splitn(5, '/')` was already
/// raised from 4 once, when `stage/…/node/<n>` silently glommed into one segment and the
/// link did nothing on click — the worst outcome in a lab, since the screen says
/// nothing. A subdirectory path is the same hazard in a new place, so it is pinned here.
#[test]
fn parse_hrw_link_doc_keeps_a_nested_path() {
    assert!(
        matches!(parse_hrw_link("hrw://doc/upstream-issues.md"), Some(HrwLink::OpenDoc(ref n)) if n == "upstream-issues.md")
    );
    assert!(
        matches!(parse_hrw_link("hrw://doc/compiler-phases/the-chain-of-problems.md"), Some(HrwLink::OpenDoc(ref n)) if n == "compiler-phases/the-chain-of-problems.md")
    );
    // A verb with no object is not a link. Resolution is `bridge::resolve_doc`'s job
    // at click time, matching `hrw://notebook/`; only emptiness is refused here.
    assert!(parse_hrw_link("hrw://doc/").is_none());
    assert!(parse_hrw_link("hrw://doc").is_none());
}

/// `hrw://src/` keeps a deep path AND the `#symbol` riding on its tail.
///
/// The tail is where this could quietly break: `splitn(5, '/')` has already been raised
/// from 4 once, when `stage/…/node/<n>` glommed into one segment and the link did nothing
/// on click. A source path is the deepest form in the grammar — six segments before the
/// `#` — so it is the one most likely to hit that cap next.
#[test]
fn parse_hrw_link_src_keeps_a_deep_path_and_its_symbol() {
    let deep = "crates/rumoca-phase-flatten/src/connections/mod.rs";
    assert!(
        matches!(parse_hrw_link(&format!("hrw://src/{deep}")), Some(HrwLink::OpenSource(ref t)) if t == deep)
    );
    assert!(
        matches!(parse_hrw_link(&format!("hrw://src/{deep}#union")), Some(HrwLink::OpenSource(ref t)) if *t == format!("{deep}#union"))
    );
    // Resolution is `bridge::resolve_source`'s job at click time, matching every other
    // Open* verb; only emptiness is refused by the grammar.
    assert!(parse_hrw_link("hrw://src/").is_none());
    assert!(parse_hrw_link("hrw://src").is_none());
}

/// **A width the panel had no choice about must not become a remembered fraction.**
///
/// Doug, 2026-08-16: the divider jumps to ~75 % when the window is maximized after
/// being normalized. The numbers `observe` recorded named the cause exactly, and
/// this test is built from them rather than from invented ones:
///
/// ```text
/// split: 0.400 of window (panel 461px, available 1152px)   <- startup, correct
/// split: 0.750 of window (panel 200px, available  267px)   <- the jump
/// ```
///
/// At `avail = 267` the legal range collapses to a single point — the maximum is
/// 267 × 0.75 = 200.25 and the 210pt floor is above it. So 0.750 was arithmetic
/// forced by the window being narrow, and remembering it as a **proportion**
/// applied it to the maximized window.
///
/// The property: after a narrow window pins the panel, the reader's own split
/// survives, so restoring the window restores what they chose.
#[test]
fn a_pinned_panel_width_does_not_overwrite_the_chosen_split() {
    let mut split = SplitState::default();

    // A real choice on a roomy window is learned.
    //
    // **480/1200 rather than 461/1152 since 2026-08-19**: `MIN_LEFT_POINTS` rose to
    // 465 when the lab bar stopped wrapping, so 461 is now *below the floor* and is
    // correctly read as pinned rather than chosen. The ratio is still 0.40 — the
    // property under test is unchanged, only the window it needs to fit in.
    split.observe(480.0, 1200.0);
    let chosen = split.fraction.expect("a chosen split is remembered");
    assert!(
        (chosen - 0.4).abs() < 0.01,
        "expected ~0.40 from 461/1152, got {chosen}",
    );

    // The narrow window pins the panel: at 267 points the range is a single value.
    let (min_w, max_w) = SplitState::width_range(267.0);
    assert!(
        max_w - min_w < 1.0,
        "precondition: at 267pt the legal range must be degenerate ({min_w}..{max_w}) \
             — if the constants change, this test is no longer about the reported bug",
    );

    split.observe(200.0, 267.0);
    assert_eq!(
        split.fraction,
        Some(chosen),
        "a width the panel had no choice about became the remembered split, so \
             maximizing the window would put the divider at 75%",
    );
}

#[test]
fn extract_hrw_links_from_markdown() {
    let md = "Click [here](hrw://load/Foo) or [there](hrw://stage/Parse) end.";
    let links = extract_hrw_links(md);
    assert_eq!(links, vec!["hrw://load/Foo", "hrw://stage/Parse"]);
}

#[test]
fn extract_hrw_links_deduplicates() {
    let md = "[a](hrw://load/X) and [b](hrw://load/X) again.";
    let links = extract_hrw_links(md);
    assert_eq!(links.len(), 1);
}

/// **A metavariable is not a link, and neither is a bare verb.**
///
/// `hrw://lab/<name>` and `hrw://src/<workspace path>` are prose *describing* a verb;
/// `hrw://tour/` written mid-sentence names nothing. Both extracted as real URLs and
/// failed the reference checkers — loudly, which is better than silently, but for a
/// document that was correct.
///
/// **Bitten three times**: twice on 2026-08-31, and again on 2026-09-01 when a sentence
/// explaining the rename contained `hrw://tour/` and the citation checker reported a lab
/// named `""`. Each time the fix was to reword the prose; this fixes the extractor.
///
/// The positive cases are asserted alongside, so a skip rule that swallowed everything
/// would fail here rather than looking like success.
#[test]
fn extract_hrw_links_skips_placeholders_and_bare_verbs() {
    let md = "Write [it](hrw://lab/<name>) or `hrw://src/<workspace path>`, never a bare \
              hrw://tour/ in prose — but [this](hrw://load/RcCircuit) is real.";
    let links = extract_hrw_links(md);
    assert_eq!(
        links,
        vec!["hrw://load/RcCircuit"],
        "a placeholder or a bare verb must not register a hook that can never fire"
    );
}

/// **Every `hrw://` link in every committed lab survives extraction AND parsing.**
///
/// Doug, 2026-08-16: *"There are two Act 2 links which don't cause any action when
/// clicked."* `fixture_lab_links_all_resolve` was green, because it parses URLs it
/// is handed. Nothing checked the step *before* that — that `extract_hrw_links`,
/// which decides where a URL **ends**, hands over the same string the author wrote.
///
/// A hook is registered under the extracted string and fired by the exact URL in
/// the document, so an extractor that stops one character early registers a hook
/// that can never fire: the link renders, the cursor changes over it, the click
/// lands, and nothing happens. **A link checker that starts from the parser cannot
/// see this**, which is why it went unnoticed while a test claimed the links
/// resolved.
#[test]
fn every_lab_link_survives_extraction_and_parsing() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let mut checked = 0usize;
    let mut broken: Vec<String> = Vec::new();

    for entry in std::fs::read_dir(&dir)
        .expect("fixture-labs exists")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable lab");
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        let extracted = extract_hrw_links(&text);

        // Every URL as it appears in a markdown target, taken independently of
        // the extractor so the two cannot agree on a shared mistake.
        for (i, line) in text.lines().enumerate() {
            // **Outside code spans only, which is not a loosening.** `extract_hrw_links`
            // already ends a URL at a backtick, on the stated ground that
            // `` `hrw://notebook/` `` in a code span is prose *about* the verb. This
            // scanner did not know that, so `fixture-labs/README.md`'s three authoring
            // TEMPLATES — `` `[<load link>](hrw://load/…)` ``, shown so an author can
            // copy the shape — read as three real links.
            //
            // The independence this test buys is against the extractor and the checker
            // agreeing on a *mistake*. Agreeing that a code span is not a link is a fact
            // about markdown, not a shared heuristic, so sharing it costs nothing.
            let outside_spans: String = line.split('`').step_by(2).collect::<Vec<_>>().join(" ");
            let mut rest = outside_spans.as_str();
            while let Some(at) = rest.find("](hrw://") {
                let after = &rest[at + 2..];
                let Some(close) = after.find(')') else { break };
                let url = &after[..close];
                rest = &after[close..];

                checked += 1;
                if !extracted.iter().any(|e| e == url) {
                    broken.push(format!(
                        "{name}:{}: `{url}` is written in the document but \
                             `extract_hrw_links` produced something else, so the hook \
                             registered for it can never fire",
                        i + 1
                    ));
                } else if parse_hrw_link(url).is_none() {
                    broken.push(format!("{name}:{}: `{url}` does not parse", i + 1));
                }
            }
        }
    }

    assert!(
        checked >= 40,
        "only {checked} markdown links were inspected across the labs; the \
             extraction is broken, not the labs",
    );
    assert!(
        broken.is_empty(),
        "{} lab link(s) are clickable but inert:\n  {}",
        broken.len(),
        broken.join("\n  "),
    );
}

/// **A fired hook is consumed, so a link below it is still reachable.**
///
/// The regression behind Doug's report that two Station 2 links "don't cause any
/// action when clicked". `egui_commonmark` never clears a hook it sets, and
/// `drain_hrw_hooks` only *read* it — so the first link clicked anywhere in a lab
/// was re-dispatched every frame forever, and being first in document order it
/// masked every link below it.
///
/// Two assertions, and the second is the one that was broken:
///
/// 1. the fired link is returned;
/// 2. it does not fire again, and a *later* link fires normally afterwards.
#[test]
fn a_fired_link_hook_is_consumed_and_does_not_mask_later_links() {
    let mut cache = egui_commonmark::CommonMarkCache::default();
    let links = vec![
        "hrw://load/RcCircuit".to_owned(),
        "hrw://stage/Flatten/Connections/frame/7".to_owned(),
    ];
    register_hrw_hooks(&mut cache, &links);

    // Simulate a click on the FIRST link, the way the renderer does.
    cache.link_hooks_mut().insert(links[0].clone(), true);
    assert!(
        matches!(
            drain_hrw_hooks(&mut cache, &links),
            Some(HrwLink::LoadSpecimen(_))
        ),
        "the clicked link must dispatch",
    );
    assert!(
        drain_hrw_hooks(&mut cache, &links).is_none(),
        "a hook that stays fired re-dispatches on every frame and masks every \
             link below it \u{2014} this is the bug",
    );

    // Now the SECOND link, which was unreachable before the fix.
    cache.link_hooks_mut().insert(links[1].clone(), true);
    assert!(
        matches!(
            drain_hrw_hooks(&mut cache, &links),
            Some(HrwLink::SeekFrame(StageKind::Flatten, _, 6)),
        ),
        "a link later in the document must dispatch once the one above it is \
             consumed",
    );
    assert!(
        drain_hrw_hooks(&mut cache, &links).is_none(),
        "and it must be consumed too",
    );

    // Re-registering must not resurrect a consumed hook.
    register_hrw_hooks(&mut cache, &links);
    assert!(
        drain_hrw_hooks(&mut cache, &links).is_none(),
        "registration runs every frame; it must not re-fire what was consumed",
    );
}

#[test]
fn stage_kind_from_slug_round_trips() {
    for kind in StageKind::ALL {
        let slug = kind.slug();
        assert_eq!(StageKind::from_slug(slug), Some(*kind));
    }
}

/// A scratch specimen is listed, marked, and findable by name (ideas #42).
///
/// The point of the split is that Claude can write "here is the smallest model
/// that shows the thing you asked about" and have it appear in HRW without
/// touching the curated corpus — whose portable-subset, `// purpose:` and
/// System-Modeler-round-trip properties a disposable probe would degrade.
#[test]
fn a_scratch_specimen_is_listed_and_marked() {
    // **The test establishes its own precondition** rather than depending on a probe
    // happening to be on disk. It used to return early when one was absent, so in a
    // clean checkout it asserted nothing — and nothing said so. The guard restores
    // whatever was there on drop, including on a panic; see `ScratchSpecimen`.
    let probe_file = crate::test_support::ScratchSpecimen::probe();
    let probe = probe_file.path().to_path_buf();

    let mut app = App::test_default();
    app.model_list.dir = DEFAULT_SPECIMEN_DIR.to_owned();
    app.model_list.rescan();

    assert!(
        app.model_list.files.contains(&probe),
        "scratch specimens join the list"
    );
    // Scratch sorts BEFORE the curated corpus, matching the lab list: the
    // just-written thing is the one most likely wanted next, and burying it under
    // 18 curated specimens made the common case the awkward one.
    //
    // **Stated as the property, not as "the probe is files[0]"** — that form was
    // true only while `ScratchProbe.mo` was the ONLY scratch file, and it failed
    // the moment a second one existed (2026-08-22: two probes written to answer a
    // question about connector type checking, both sorting ahead of it).
    // `.hrw-bridge/specimens/` is live state the suite does not control, the same
    // class as `.hrw-bridge/answer.md` was, and the fix is to assert what the feature
    // promises rather than what one directory happened to contain.
    let last_scratch = app
        .model_list
        .files
        .iter()
        .rposition(|p| app.model_list.scratch.contains(p))
        .expect("the probe is itself scratch, so at least one exists");
    if let Some(first_curated) = app
        .model_list
        .files
        .iter()
        .position(|p| !app.model_list.scratch.contains(p))
    {
        assert!(
            last_scratch < first_curated,
            "scratch specimens lead the list: {:?}",
            app.model_list.files.iter().take(5).collect::<Vec<_>>(),
        );
    }
    assert!(
        app.model_list.scratch.contains(&probe),
        "and are marked as scratch"
    );
    assert_eq!(
        app.find_specimen("ScratchProbe"),
        Some(probe),
        "and are reachable by name, so `hrw://load/ScratchProbe` works",
    );

    // The curated corpus is untouched and still unmarked.
    let curated = app
        .model_list
        .files
        .iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("BouncingBall.mo"))
        .expect("BouncingBall is curated");
    assert!(!app.model_list.scratch.contains(curated));
}

/// A scratch specimen may not shadow a curated one.
///
/// Loading a different model than the name says is the "makes Claude guess"
/// failure: Claude would reason confidently about source Doug is not looking at.
/// So the collision is reported and the scratch file skipped, rather than either
/// one silently winning.
#[test]
fn a_scratch_specimen_cannot_shadow_a_curated_one() {
    // **The sharp case for the guard**: a `BouncingBall.mo` left in the scratch
    // directory shadows a curated specimen, which is the "makes Claude guess" failure
    // this very test exists to prevent. The old form removed it on the last line, so a
    // failing assertion left it behind; `Drop` runs while unwinding and does not.
    let clash_file = crate::test_support::ScratchSpecimen::with(
        "BouncingBall.mo",
        "model BouncingBall end BouncingBall;\n",
    );
    let clash = clash_file.path().to_path_buf();

    let mut app = App::test_default();
    app.model_list.dir = DEFAULT_SPECIMEN_DIR.to_owned();
    app.model_list.rescan();

    assert!(
        app.model_list
            .shadowed
            .iter()
            .any(|n| n == "BouncingBall.mo"),
        "the collision is reported: {:?}",
        app.model_list.shadowed,
    );
    assert!(
        !app.model_list.scratch.contains(&clash),
        "and the scratch file is skipped"
    );
    // The curated one still wins, and is what the name resolves to.
    let found = app.find_specimen("BouncingBall").expect("still findable");
    assert!(
        found.starts_with(DEFAULT_SPECIMEN_DIR),
        "curated wins: {found:?}"
    );
}

#[test]
fn find_specimen_matches_by_filename() {
    let mut app = App::test_default();
    app.model_list.files = vec![
        PathBuf::from("/specimens/BouncingBall.mo"),
        PathBuf::from("/specimens/Drivetrain.mo"),
    ];
    assert_eq!(
        app.find_specimen("BouncingBall"),
        Some(PathBuf::from("/specimens/BouncingBall.mo"))
    );
}

#[test]
fn find_specimen_returns_none_for_missing() {
    let mut app = App::test_default();
    app.model_list.files = vec![PathBuf::from("/specimens/BouncingBall.mo")];
    assert!(app.find_specimen("NonExistent").is_none());
}

#[test]
fn find_specimen_does_not_match_substring() {
    let mut app = App::test_default();
    app.model_list.files = vec![PathBuf::from("/specimens/BouncingBall.mo")];
    assert!(app.find_specimen("Bouncing").is_none());
}

/// A link can point at the source, with or without a line.
///
/// Closes the second quiet lab hole: two labs *quoted* a source line because
/// nothing could point at one.
#[test]
fn a_link_can_point_at_a_source_line() {
    assert_eq!(
        parse_hrw_link("hrw://source/9"),
        Some(HrwLink::ShowSource(Some(9)))
    );
    assert_eq!(
        parse_hrw_link("hrw://source"),
        Some(HrwLink::ShowSource(None))
    );
    // A non-numeric line is malformed, not line 0 and not "the whole file".
    assert!(parse_hrw_link("hrw://source/nine").is_none());
}

/// **A high-index model must never have its source blamed.**
///
/// This is the design condition, not a nicety. `MotorWithBrake` is structurally
/// singular, has an unmatched unknown, and has a source line for it — and it is a
/// perfectly good model that index reduction solves by demoting a state. Painting
/// its `connect()` as a problem would teach the opposite of the lesson the
/// Structural/IndexReduction contrast exists to teach.
///
/// `CapacitorLoop` is the case where blame is real: states 1 → 1, nothing demoted,
/// still singular, so nothing downstream can save it.
#[test]
fn only_an_unrescuable_model_gets_its_source_blamed() {
    // Structural failed, index reduction rescued it → no blame.
    let mut app = App::test_default();
    // Struct literals rather than `Stage::ok`/`recovered`: those constructors are
    // the worker's own, and the UI consumes stages read-only.
    let stage = Stage::ok;
    app.stages.structural = stage(serde_json::json!({ "error": { "kind": "singular" } }));
    app.stages.index_reduction = stage(serde_json::json!({ "blocks": [] }));
    app.compute_problem_lines();
    assert!(
        app.problem_lines.is_empty(),
        "a high-index model that index reduction fixed must not be blamed",
    );

    // Structural failed AND index reduction failed → blame, with the line.
    app.stages.index_reduction = stage(serde_json::json!({
        "error": {
            "kind": "singular",
            "unmatched_unknown_locations": [
                { "unknown": "gnd.p.i", "location": { "line": 9 } }
            ]
        }
    }));
    app.compute_problem_lines();
    assert_eq!(app.problem_lines.len(), 1);
    assert_eq!(app.problem_lines[0].0, 9);
    assert!(
        app.problem_lines[0].1.contains("ill-posed"),
        "the hover must say why: {}",
        app.problem_lines[0].1,
    );

    // An unknown with no source provenance contributes no blamed line rather than
    // a bogus one — manufactured and solver-vector variables have no source.
    app.stages.index_reduction = stage(serde_json::json!({
        "error": {
            "kind": "singular",
            "unmatched_unknown_locations": [
                { "unknown": "__solver_y_3", "location": null }
            ]
        }
    }));
    app.compute_problem_lines();
    assert!(
        app.problem_lines.is_empty(),
        "no span means no line to blame"
    );
}

/// A link can address a sub-view, on both the load and the switch forms.
///
/// Closes the quiet lab hole logged 2026-07-29: links reached a stage tab and
/// no further, so every animation had to be handed off in prose ("same tab →
/// now click **Incidence**"). The first lab had two working links and four
/// such hand-offs.
#[test]
fn a_link_can_address_a_sub_view() {
    assert_eq!(
        parse_hrw_link("hrw://stage/Structural/MatchingAnim"),
        Some(HrwLink::SwitchStage(
            StageKind::Structural,
            Some(SubView::Structural(StructuralView::MatchingAnim)),
        )),
    );
    assert_eq!(
        parse_hrw_link("hrw://load/MotorWithBrake/IndexReduction/Animate"),
        Some(HrwLink::LoadAndSwitch(
            "MotorWithBrake".to_owned(),
            StageKind::IndexReduction,
            Some(SubView::Structural(StructuralView::Animate)),
        )),
    );
    // The bare forms still work — a sub-view is optional, not required.
    assert_eq!(
        parse_hrw_link("hrw://stage/Flatten"),
        Some(HrwLink::SwitchStage(StageKind::Flatten, None)),
    );
}

/// **The noun/verb parity audit, as a test.**
///
/// #42's design principle is that `hrw://` must express any noun `focus.json` can
/// describe — same vocabulary, opposite directions. `SubView::from_slug`'s doc
/// comment asserted "the slugs are exactly the names the capture emits", and until
/// 2026-07-29 **nothing checked it**: an unverified claim about verification, which
/// is the failure this project keeps finding in its own records.
///
/// Doug asked for the audit to be run "as often as necessary". A manual audit rots;
/// this one runs in the 7-second loop. It fails when a view variant is added to one
/// side only — which is exactly what happens when a new feature introduces a noun.
#[test]
fn every_capture_view_name_round_trips_as_a_link_slug() {
    // (stage the sub-view belongs to, its capture name, the expected parse)
    let mut checked = 0usize;

    for v in StructuralView::ALL {
        // Structural sub-views are reachable under both stages that share the enum.
        for stage in [StageKind::Structural, StageKind::IndexReduction] {
            let name = structural_view_name(*v);
            assert_eq!(
                SubView::from_slug(stage, name),
                Some(SubView::Structural(*v)),
                "capture emits {name:?} for {v:?} under {stage:?}, but hrw:// cannot parse it \
                     back — the two vocabularies have drifted",
            );
            checked += 1;
        }
    }
    for v in FlattenView::ALL {
        let name = flatten_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Flatten, name),
            Some(SubView::Flatten(*v)),
            "Flatten: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in DaeView::ALL {
        let name = dae_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Dae, name),
            Some(SubView::Dae(*v)),
            "DAE: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in EventsView::ALL {
        let name = events_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Events, name),
            Some(SubView::Events(*v)),
            "Events: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in InstantiateView::ALL {
        let name = instantiate_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Instantiate, name),
            Some(SubView::Instantiate(*v)),
            "Instantiate: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    // Initialization was a fourth roster until 2026-11-04. It is tree-only now, and
    // `sub_view_name_for` returns `None` for it, so the capture emits no sub-view name
    // for that stage and there is nothing here to round-trip.

    assert!(
        checked >= 22,
        "expected every view variant covered, checked {checked}"
    );
}

/// **Every noun the capture can describe is reachable by a link.**
///
/// The whole of #42's design principle, in one assertion per noun. Written as an
/// exhaustive match on `Focus` and a field-by-field run of `Tracking`, so *adding a
/// noun to the capture fails this test until a verb exists for it* — which is the
/// only way the principle stays true rather than becoming a paragraph nobody checks.
///
/// Two gaps stood open until 2026-07-29: `Focus::Node` (the capture's richest noun,
/// produced by every left-click) and the follow. Both are closed here.
#[test]
fn every_capture_noun_is_reachable_by_a_link() {
    // `Focus`, exhaustively. The match is the point: a new variant will not compile
    // until it is considered here.
    let unreachable: Vec<&str> = [
        (
            "Focus::Node",
            parse_hrw_link("hrw://stage/Structural/Tree/node/error.unmatched_unknowns[0]")
                .is_some(),
        ),
        (
            "Focus::Stage",
            parse_hrw_link("hrw://stage/Structural").is_some(),
        ),
        (
            "Focus::Specimen",
            parse_hrw_link("hrw://load/CapacitorLoop").is_some(),
        ),
        // `Focus::Nothing` is the absence of a point; there is nothing to navigate
        // to, and a verb for it would mean "un-point", which no lab has wanted.
        (
            "Tracking::name",
            parse_hrw_link("hrw://follow/emf.phi").is_some(),
        ),
        // The rest of `Tracking` is derived from the name (declaring class, source
        // line, per-stage mentions), so setting the name sets all of it.
        (
            "view.stage_view",
            parse_hrw_link("hrw://stage/Structural/MatchingAnim").is_some(),
        ),
        (
            "view.animation.frame",
            parse_hrw_link("hrw://stage/Structural/MatchingAnim/frame/1").is_some(),
        ),
        (
            "specimen source line",
            parse_hrw_link("hrw://source/9").is_some(),
        ),
    ]
    .into_iter()
    .filter_map(|(noun, reachable)| (!reachable).then_some(noun))
    .collect();

    assert!(
        unreachable.is_empty(),
        "the capture can describe these, and no link can reach them: {unreachable:?}",
    );
}

/// Every stage a capture can name is reachable by a link, and back.
///
/// The other half of parity: `focus.json` carries a `stage`, so `hrw://stage/<X>`
/// must accept every one of them. A stage added to `StageKind` without a slug would
/// be describable but not navigable.
#[test]
fn every_stage_round_trips_between_capture_and_link() {
    for kind in StageKind::ALL {
        let slug = kind.slug();
        assert_eq!(
            StageKind::from_slug(slug),
            Some(*kind),
            "{kind:?} emits slug {slug:?} which does not parse back",
        );
        assert_eq!(
            parse_hrw_link(&format!("hrw://stage/{slug}")),
            Some(HrwLink::SwitchStage(*kind, None)),
            "hrw://stage/{slug} must navigate to {kind:?}",
        );
    }
}

/// Every link in every **fixture lab** resolves against the current parser.
///
/// A fixture lab is kept and versioned — unlike the HRW Answer was, gitignored
/// and regenerated per question. The ephemerality rule was never about labs; it was
/// about *explanation*, which rots because nothing checks it. A fixture lab has a
/// pass/fail criterion, and **this test is what makes that true**: without something
/// executing it, a saved lab is stored prose with extra steps, and would drift from
/// the app exactly as `end_to_end_lab.md`'s 7x7 matrix did.
///
/// Checks the links only. Whether the camera *looks* right is Doug's half — that is
/// the whole reason the fixture exists.
/// The picker names each lab by what it *is*, not by where it lives.
#[test]
fn lab_labels_name_what_the_lab_is() {
    let fixture = LabSource::Fixture(PathBuf::from("/x/docs/fixture-labs/camera-aiming.md"));
    assert_eq!(fixture.label(), "camera-aiming");
    assert_eq!(
        fixture.path(),
        PathBuf::from("/x/docs/fixture-labs/camera-aiming.md")
    );
}

/// Switching labs re-initialises the right-hand side; re-selecting does not.
///
/// Doug: clicking a link in one lab and then choosing a second lab left the first
/// lab's specimen on screen. A lab is a self-contained sequence whose first stop
/// loads a specimen, so the leftover state invites reading the new lab's stops
/// against the old lab's model — and makes Station 1 look already done.
///
/// The reset reuses `open`'s own field list via `clear_specimen_state`, rather than
/// a second copy that would drift from it.
#[test]
fn switching_labs_resets_the_stage_side() {
    let a = LabSource::Fixture(PathBuf::from("/x/a.md"));
    let b = LabSource::Fixture(PathBuf::from("/x/b.md"));

    let mut app = App::test_default();
    app.select_lab(a.clone());
    // Simulate having run a stop: a specimen loaded, a stage reached.
    app.selected = Some(PathBuf::from("/x/RcCircuit.mo"));
    app.model = Some("RcCircuit".to_owned());
    app.stage = StageKind::Structural;

    // Re-selecting the SAME lab must not throw away work in progress.
    app.select_lab(a.clone());
    assert_eq!(
        app.selected,
        Some(PathBuf::from("/x/RcCircuit.mo")),
        "reselect keeps state"
    );
    assert_eq!(app.model.as_deref(), Some("RcCircuit"));

    // A different lab starts clean.
    app.select_lab(b.clone());
    assert_eq!(app.selected, None, "the specimen is cleared");
    assert_eq!(app.model, None, "and so is the model");
    assert_eq!(
        app.stage,
        StageKind::Parse,
        "and the stage returns to the start"
    );
    assert_eq!(app.lab.selected, Some(b));
}

/// The list offers the fixtures, and only the fixtures.
///
/// Doug asked for in-app selection so a fixture lab no longer had to be copied over
/// `.hrw-bridge/answer.md` before starting HRW. The Answer used to sort first; it was
/// removed 2026-11-07 (charter Decision 19), so the list is fixtures alone.
#[test]
fn the_lab_list_offers_the_fixture_labs() {
    let mut app = App::test_default();
    app.poll_lab_file();

    assert!(
        app.lab
            .available
            .iter()
            .any(|t| matches!(t, LabSource::Fixture(_))),
        "the checked-in fixture labs should be listed: {:?}",
        app.lab
            .available
            .iter()
            .map(LabSource::label)
            .collect::<Vec<_>>(),
    );

    // **A README is not a lab.** `docs/fixture-labs/` gained one on
    // 2026-08-01 under the two-audience convention (`DECISIONS.md`), and the
    // enumeration takes every `.md` in the directory — so without the
    // exclusion in `bridge::fixture_labs` the picker offers a lab called
    // "README" whose stops do not exist. Pinned here because the next
    // directory README would reintroduce it silently.
    let labels: Vec<String> = app.lab.available.iter().map(LabSource::label).collect();
    assert!(
        !labels.iter().any(|l| l.eq_ignore_ascii_case("README")),
        "README.md must not be offered as a lab: {labels:?}",
    );
    // **Nothing is selected by a poll.** The Answer used to select itself when
    // `answer.md` appeared; now choosing a lab is only ever the reader's act.
    assert_eq!(app.lab.selected, None, "a poll selects nothing");

    // Selecting a fixture drops the previous text immediately rather than leaving
    // it on screen until the next poll.
    let fixture = app
        .lab
        .available
        .iter()
        .find(|t| matches!(t, LabSource::Fixture(_)))
        .cloned()
        .expect("a fixture exists");
    app.select_lab(fixture.clone());
    assert!(app.lab.cached.is_none(), "old text cleared on switch");
    app.lab.polled_at = None;
    app.poll_lab_file();
    assert_eq!(app.lab.selected, Some(fixture));
    assert!(app.lab.cached.is_some(), "the chosen fixture is loaded");
}

/// **The chain overview sorts first in the picker, and the separator follows it.**
///
/// Doug, 2026-08-17: *"I really want to be able to navigate backward from a
/// subordinate lab to the top-level lab so that I can then navigate downward to
/// another subordinate lab."* Two things answer that — a back-link inside each phase
/// lab (checked by `doc_citations::every_lab_the_overview_links_to_links_back`) and
/// the hub sitting at the top of the picker, which is this.
///
/// **Asserted against `available`, not against a literal list**, so a new lab cannot
/// slip in above the overview: the check is *position relative to everything else*.
///
/// **And the non-vacuity guard matters here more than usual.** Alphabetically
/// `the-pipeline` already sorts after most labs, so a test that merely looked for
/// it in the list would pass with the hoist deleted. This asserts index 0 *and* that
/// there is something below it to be above.
#[test]
fn the_chain_overview_sorts_first_in_the_picker() {
    let mut app = App::test_default();
    app.poll_lab_file();

    let (ordered, hoisted) = app.lab.picker_order();
    let labels: Vec<String> = ordered.iter().map(|s| s.label()).collect();

    assert_eq!(
        hoisted, 1,
        "exactly one lab is the chain overview; the picker draws its separator at \
             this index, so 0 would silently mean 'no hub on disk' and 2 would mean the \
             predicate matched something else. Order was: {labels:?}",
    );
    assert!(
        ordered[0].is_overview(),
        "the-pipeline.md is the hub the nine phase labs hang off and must be the \
             first row in the picker; it was {:?}",
        labels.first(),
    );
    assert!(
        ordered.len() > 1,
        "the hoist is vacuous with nothing beneath it — the corpus should hold every \
             phase lab as well: {labels:?}",
    );
    // The tail keeps the enumeration's own order. Not sorted here, deliberately: the
    // hoist is the only reordering, and asserting more would pin `bridge::fixture_labs`
    // twice.
    assert!(
        ordered[1..].iter().all(|s| !s.is_overview()),
        "the overview appears once, at the top, and not again below the separator: \
             {labels:?}",
    );
}

/// **The lab catalogue is current.**
///
/// `docs/fixture-labs/CATALOGUE.md` is generated by
/// `cargo run -p hrw --example gen_lab_catalogue` and is **written for Claude** —
/// it is how a question gets answered by citing a lab that already demonstrates
/// the thing, instead of by writing a new one that retells it without its checked
/// expectations (`docs/ideas.md` #63).
///
/// **A stale catalogue is worse than none.** It would send Claude to cite a lab
/// about the wrong specimen with full confidence, and #63 already records that
/// citing a lab makes its claims your own. Every field in it is derived, so
/// "stale" only ever means "not regenerated" — which is exactly what this catches.
///
/// Adding, renaming or re-stopping a lab fails here with the command to run.
#[test]
fn lab_catalogue_is_current() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let path = dir.join("CATALOGUE.md");
    let Ok(on_disk) = std::fs::read_to_string(&path) else {
        panic!("no CATALOGUE.md — run: cargo run -p hrw --example gen_lab_catalogue");
    };
    // The same function the example calls, not a reimplementation of it: a
    // checker that duplicates what it checks is the drift `fidelity-plan.md`
    // warns about, and is why `catalogue` lives in the library.
    let fresh = crate::lab::catalogue();
    assert_eq!(
        on_disk, fresh,
        "CATALOGUE.md is out of date \u{2014} run: \
             cargo run -p hrw --example gen_lab_catalogue",
    );
}

/// **Every `hrw://lab/…` citation names a lab that exists, at a stop that exists.**
///
/// `fixture_lab_links_all_resolve` checks the *grammar* — `lab/x/station/y` parses
/// whether or not `x` or `y` are real. That is the gap this closes, and it is the
/// gap that makes the slug design worth anything: a **renamed heading fails here
/// loudly**, which is the whole reason stops are addressed by slug rather than by
/// ordinal. An ordinal would still resolve after an insertion and point at the
/// wrong stop, exactly as `worker.rs:3434` did in `tech-debt.md` inside a day.
///
/// Added 2026-08-05 with the link form (`docs/ideas.md` #63).
#[test]
fn lab_citations_name_a_real_lab_and_a_real_station() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let labs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
        .collect();

    let mut checked = 0usize;
    for path in &labs {
        let text = std::fs::read_to_string(path).unwrap();
        for raw in text.split("hrw://lab/").skip(1) {
            let cite: String = raw
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != ')' && *c != '`')
                .collect();
            // **A documented form is not a citation.** `CATALOGUE.md` and any lab
            // explaining the link form write `hrw://lab/<name>/station/<slug>`
            // literally, and the angle brackets are what say "placeholder". Without
            // this the checker demanded a lab called `<name>`.
            if cite.contains('<') {
                continue;
            }
            let mut parts = cite.split('/');
            let name = parts.next().unwrap_or_default();
            let target = dir.join(format!("{name}.md"));
            assert!(
                target.exists(),
                "{} cites lab `{name}`, which does not exist",
                path.display(),
            );
            checked += 1;

            // `stop/<slug>` — the slug must match a heading in the cited lab.
            if parts.next() == Some("station")
                && let Some(slug) = parts.next()
            {
                let cited = std::fs::read_to_string(&target).unwrap();
                let slugs: Vec<String> = crate::autoplay::parse_stations(&cited)
                    .iter()
                    .map(|s| crate::autoplay::station_slug(&s.heading))
                    .collect();
                assert!(
                    slugs.iter().any(|s| s == slug),
                    "{} cites `{name}` stop `{slug}`, which is not a heading there. \
                         Available: {slugs:?}",
                    path.display(),
                );
            }
        }
    }
    // Non-vacuity is NOT asserted: no lab cites another yet. This test exists so
    // that the first one to do so is checked, and it would pass silently on a
    // corpus with no citations at all — which is correct here and would not be if
    // citations were expected. Stated rather than left as an accident.
    let _ = checked;
}

/// Node paths in the **node-pointing** fixture resolve against the real IR.
///
/// `fixture_lab_links_all_resolve` checks only the grammar — a path can parse
/// perfectly and point at nothing. A fixture lab with a made-up path is a broken
/// test that *looks* fine, which is the worst kind, so the paths are checked against
/// the specimen's own trace.
///
/// Station 5 is deliberately unresolvable (it belongs to `CapacitorLoop`, which fails
/// structurally); the lab expects a notice there, so it is excluded by name.
#[test]
fn node_pointing_fixture_paths_exist_in_the_real_ir() {
    let trace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs/specimen-notebook/RcCircuit/trace/structural.json");
    let Ok(text) = std::fs::read_to_string(&trace) else {
        return; // trace not generated in this checkout
    };
    let ir: Value = serde_json::from_str(&text).unwrap();

    let lab = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs/node-pointing.md");
    let Ok(md) = std::fs::read_to_string(&lab) else {
        return;
    };

    // The one path the lab expects to fail, by design.
    const DELIBERATELY_ABSENT: &str = "error.unmatched_unknowns[0]";
    let mut checked = 0usize;
    for link in extract_hrw_links(&md) {
        let Some(raw) = link.split("/node/").nth(1) else {
            continue;
        };
        let path = bridge::parse_path(raw).expect("fixture paths must be well-formed");
        if raw == DELIBERATELY_ABSENT {
            assert!(
                bridge::navigate(&ir, &path).is_none(),
                "Station 5 relies on {raw} being absent from RcCircuit; if it now exists \
                     the lab tests nothing",
            );
            continue;
        }
        assert!(
            bridge::navigate(&ir, &path).is_some(),
            "{raw} is in the fixture lab but not in RcCircuit's structural IR",
        );
        checked += 1;
    }
    assert!(
        checked >= 4,
        "expected the fixture's real paths to be checked, saw {checked}"
    );
}

/// A fixture lab's referenced files exist.
///
/// The cross-platform lab points at a Wolfram notebook, and a stop referencing a
/// file that is not there tests nothing while looking fine — the same failure as a
/// made-up node path. Fixture notebooks are therefore **versioned beside their
/// lab**, not written to the gitignored bridge directory: an *ad hoc* notebook is
/// ephemeral, but a fixture has expected outcomes, and a test
/// that vanishes on a fresh checkout is not a test.
#[test]
fn fixture_labs_reference_files_that_exist() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();

        // Relative markdown links, excluding schemes and anchors.
        for target in text.split("](").skip(1).filter_map(|t| t.split(')').next()) {
            if target.starts_with('#') || target.contains("://") {
                continue;
            }
            assert!(
                dir.join(target).exists(),
                "{} references {target}, which does not exist",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://notebook/<name>` targets, which are references too — the link
        // parses whatever the name, so grammar alone proves nothing about the file.
        for link in extract_hrw_links(&text) {
            let Some(name) = link.strip_prefix("hrw://notebook/") else {
                continue;
            };
            assert!(
                bridge::resolve_notebook(name).is_some(),
                "{} opens notebook {name}, which does not resolve",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://src/<path>#<symbol>` targets — **the check that makes the
        // code-grounding agreement pay.** A lab claim naming `generate_equality_equations`
        // is worth more than one about "graphs" precisely because this can refute it, so a
        // symbol renamed out of the source breaks the suite instead of Doug's click.
        for link in extract_hrw_links(&text) {
            let Some(target) = link.strip_prefix("hrw://src/") else {
                continue;
            };
            assert!(
                bridge::resolve_source(target).is_some(),
                "{} cites {target}, which does not resolve — either the path is not a \
                 file under the workspace, or the `#symbol` is no longer defined in it",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://doc/<name>` targets, for the same reason one file type later.
        // The relative-link clause above cannot cover these: a doc link no longer IS a
        // relative link, so converting one moves it out of that clause's reach — the
        // exact way the notebook conversion did in 2026-07-30, which is what the
        // non-vacuity guard below was added for.
        for link in extract_hrw_links(&text) {
            let Some(name) = link.strip_prefix("hrw://doc/") else {
                continue;
            };
            assert!(
                bridge::resolve_doc(name).is_some(),
                "{} opens document {name}, which does not resolve under hrw/docs/",
                path.display(),
            );
            checked += 1;
        }
    }
    // Non-vacuity. The first version of this test asserted only on relative links,
    // and converting the notebook link to `hrw://notebook/` left it with nothing to
    // check — it failed rather than passing empty, which is the behaviour to keep.
    assert!(
        checked > 0,
        "expected at least one file reference across the fixtures"
    );
}

/// Every `hrw://` link in every fixture lab parses.
///
/// **Enumerates through `bridge::fixture_labs`, not its own `read_dir`.** It had
/// a private copy until 2026-08-01, which is a second definition of "what is a
/// fixture lab" — and the two drifted the moment the directory gained a
/// `README.md`: the app correctly stopped offering it as a lab while this test
/// still scanned it and failed on the bare `hrw://` in its prose. *A check that
/// exists twice is a check that drifts*, which is the same lesson F1 and F7 both
/// produced.
#[test]
fn fixture_lab_links_all_resolve() {
    let mut labs = 0usize;
    let mut links = 0usize;
    for path in bridge::fixture_labs() {
        labs += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        let found = extract_hrw_links(&text);
        assert!(
            !found.is_empty(),
            "a fixture lab with no links tests nothing: {}",
            path.display(),
        );
        for link in found {
            assert!(
                parse_hrw_link(&link).is_some(),
                "unresolvable link in {}: {link}",
                path.display(),
            );
            links += 1;
        }
    }
    assert!(
        labs > 0 && links > 0,
        "expected at least one fixture lab with links"
    );
}

/// **Every link form round-trips: `parse` → `describe` → `parse` yields the same link.**
///
/// # Why this is worth a test, and why it could not be written before
///
/// `HrwLink` is four hand-maintained lists over twelve variants — `parse_hrw_link`
/// (17 arms), `describe` (17), `dispatch_hrw_link` (12) and `requires_specimen`. Nothing
/// held them in correspondence. On 2026-08-22 a column read of that cluster found
/// `LoadAndSwitch` and `LoadSpecimen` missing a guard their sibling in the left panel had
/// carried all along, which is the shape this cluster fails in.
///
/// **The round-trip states the correspondence as a property rather than case by case.**
/// It is what makes the two encodings each other's inverse instead of two functions that
/// happen to agree today — and it catches an asymmetry in *either* direction, which no
/// per-URL test can.
///
/// # What it adds over the test that already existed
///
/// [`a_recorded_link_round_trips_to_the_same_link`] makes the same parity claim over
/// **ten hand-picked literals**, and it would catch the `SeekFrame` break below. **The
/// difference is that its coverage is a fixed sample and this one's is the corpus.** A
/// census on 2026-08-22 counted 70 `LoadAndSwitch`, 14 `PointAtNode`, 9 `SeekFrame` and
/// 5 `AimAtEquation` across the labs — real payloads, including quoted node keys, that
/// no literal list contains. **A lab introducing a new form is covered here the day it
/// lands, and never by a literal list.**
///
/// A synthetic companion for the two forms labs do not use — `SwitchStage` with no
/// sub-view, and `ShowSource` with a line — was written and then **deleted**: both are
/// already in that test's literals, and a duplicate makes one defect fail two tests
/// while saying the same thing twice.
///
/// Unparseable links are skipped deliberately — [`fixture_lab_links_all_resolve`] owns
/// that claim, for the same reason.
///
/// **`SeekFrame` is the case it earns its keep on.** `describe` emits `n + 1` and the
/// parser does `checked_sub(1)`, because links are 1-based to match "Frame 3/11" on
/// screen while the value is 0-based. That off-by-one is invisible to every other check
/// and would round-trip wrongly the moment either side changed alone.
#[test]
fn every_lab_link_round_trips_through_describe() {
    let mut checked = 0usize;
    for path in bridge::fixture_labs() {
        let text = std::fs::read_to_string(&path).expect("readable lab");
        for url in extract_hrw_links(&text) {
            // Resolution is `fixture_lab_links_all_resolve`'s claim, not this one.
            let Some(link) = parse_hrw_link(&url) else {
                continue;
            };
            let described = format!("hrw://{}", link.describe());
            let again = parse_hrw_link(&described);
            assert_eq!(
                again.as_ref(),
                Some(&link),
                "a link did not survive parse -> describe -> parse\n  lab:     {}\n  \
                 original: {url}\n  describe: {described}\n  reparsed: {again:?}",
                path.display(),
            );
            checked += 1;
        }
    }
    // Non-vacuity: passing must mean the forms were exercised, never that the extractor
    // returned nothing.
    assert!(
        checked > 20,
        "only {checked} links round-tripped \u{2014} the corpus or the extractor is broken",
    );
}

/// **Every sub-view a lab link names is AVAILABLE for the specimen it names.**
///
/// Doug, 2026-08-12, running `connect-expansion.md`: *"Act 2 … contains a link for
/// RcCircuit → Structural → Summary, and that link actually navigates to RcCircuit
/// → Structural → Incidence."*
///
/// **`fixture_lab_links_all_resolve` passed every one of these, and was right to.**
/// It checks the *grammar* — `Structural/Summary` is a real stage and a real
/// sub-view, so it parses. What it cannot know is that **`Summary` exists on the
/// Structural stage only for a singular system**: on `RcCircuit` the app refuses
/// it, says so in the status bar, and leaves the sub-view wherever it was. The
/// reader sees the stage change and the wrong view, with the explanation in a pane
/// they were not told to look at (`fixture-labs/README.md`'s second rule, which
/// this is the second instance of).
///
/// **Six such links existed across three labs; one run found one of them.**
///
/// # How it checks without compiling
///
/// Singularity comes from the **committed manifest** —
/// `docs/specimen-notebook/<Model>/trace/manifest.json`, whose per-stage `note` is
/// the same string the app reads — and the verdict from
/// `App::structural_view_available_from_stage`, the same function the app calls.
/// Neither is a reimplementation, so neither can drift.
///
/// **`Animate` is settled from the trace; nothing is skipped loudly any more.**
///
/// It used to be, along with `AliasAnim`, because both depended on frames captured at
/// compile time that a committed trace does not carry. **The "loudly" was false**: the
/// skip count appears only inside another assertion's failure message, so a lab link to
/// a skipped view went silently unverified — which is exactly what happened on
/// 2026-11-04, when `index-reduction.md` Station 4 gained an `Animate` link while
/// `App::structural_view_available` still hard-coded `false` for that view.
///
/// `AliasAnim` is gone with its pane, and `Animate`'s availability now reads the stage's
/// published `search`, which `index_reduction.json` carries — so the trace settles it
/// and the arm below checks it.
#[test]
fn every_lab_sub_view_link_is_available_for_its_specimen() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0usize;
    let mut skipped_frame_dependent = 0usize;
    let mut skipped_conditional_non_report = 0usize;
    let mut no_manifest: Vec<String> = Vec::new();
    let mut broken: Vec<String> = Vec::new();

    for path in bridge::fixture_labs() {
        let lab = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("?")
            .to_owned();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for link in extract_hrw_links(&text) {
            // Only the form that names a specimen AND a sub-view can be checked
            // here: a bare `hrw://stage/...` carries no specimen, so which model
            // is loaded when it is clicked depends on the run.
            let Some(HrwLink::LoadAndSwitch(model, stage, Some(sub))) = parse_hrw_link(&link)
            else {
                continue;
            };
            let SubView::Structural(view) = sub else {
                // **NOT "always present" — that is what this comment used to say, and it
                // was false.** Source Map exists only when the equation sheet carries
                // source spans, Connections only when the model has `connect()`
                // statements, `pre() lowering` only when a trace was captured, IC plan
                // only when initialization produced one. `sub_view_rows`' three
                // predicates answer all four — but from *live compile state*, and the
                // committed manifest carries none of it: no source-span flag, no
                // connection-frame count. So these are **skipped loudly**, exactly as
                // `Animate` and `AliasAnim` are, rather than assumed to pass.
                //
                // `Tree` and DAE's `EquationSheet` are the ones that could be settled from the
                // manifest today, and both are available on any model that compiles at
                // all, so settling them would assert nothing. What would make this real is
                // a manifest field for each conditional tab — filed as a follow-up in
                // `docs/app-split-plan.md`, not built here.
                if !matches!(
                    sub,
                    SubView::Flatten(FlattenView::Tree)
                        | SubView::Dae(DaeView::Equations | DaeView::Tree)
                        | SubView::Events(EventsView::Tree)
                ) {
                    skipped_conditional_non_report += 1;
                }
                continue;
            };

            let manifest = root
                .join("docs/specimen-notebook")
                .join(&model)
                .join("trace/manifest.json");
            let Ok(raw) = std::fs::read_to_string(&manifest) else {
                no_manifest.push(format!("{lab}: {link} (no trace for {model})"));
                continue;
            };
            let json: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => {
                    no_manifest.push(format!("{lab}: {link} (unreadable manifest: {e})"));
                    continue;
                }
            };
            // The manifest keys stages by the trace's own snake_case names.
            let key = match stage {
                StageKind::Structural => "structural",
                StageKind::IndexReduction => "index_reduction",
                _ => continue,
            };
            let note = json["stages"][key]["note"].as_str();
            let is_singular = App::note_says_singular(note);
            let is_index_reduction = stage == StageKind::IndexReduction;

            // **`Animate` is settled from the trace since 2026-11-04, not skipped.**
            // Its availability used to depend on frames captured at compile time, which
            // a committed trace cannot carry — so the predicate returned `None` and this
            // test counted it unchecked. It now reads the stage's published `search`,
            // which `index_reduction.json` *does* carry, so the trace can settle it.
            //
            // **That skip was a hole, and this is what fell through it.** The doc above
            // claimed *"if a lab links to either, the count below says so"* — and the
            // count appears only inside another assertion's failure message, so it never
            // fires. `index-reduction.md` Station 4 gained an `Animate` link while
            // `App::structural_view_available` still hard-coded `false` for it, and
            // nothing said a word.
            // **Asked of the app, not re-derived.** The first attempt at this arm read
            // the trace and decided availability itself — which is two expressions of one
            // fact, and they are free to disagree. It passed while the app said the
            // opposite, so it proved nothing. This builds an `App` carrying the committed
            // stage and calls the method the tab row actually calls.
            let settled = match view {
                StructuralView::Animate if is_index_reduction => {
                    let stage_json = root
                        .join("docs/specimen-notebook")
                        .join(&model)
                        .join("trace/index_reduction.json");
                    let Some(value) = std::fs::read_to_string(&stage_json)
                        .ok()
                        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    else {
                        no_manifest.push(format!("{lab}: {model} has no index_reduction.json"));
                        continue;
                    };
                    let mut probe = App::test_default();
                    probe.stage = StageKind::IndexReduction;
                    probe.stages.index_reduction = crate::worker::Stage {
                        value: Some(value),
                        note: note.map(str::to_owned),
                        ..crate::worker::Stage::default()
                    };
                    Some(probe.structural_view_available(view))
                }
                _ => {
                    App::structural_view_available_from_stage(view, is_index_reduction, is_singular)
                }
            };
            match settled {
                None => skipped_frame_dependent += 1,
                Some(true) => checked += 1,
                Some(false) => {
                    checked += 1;
                    broken.push(format!(
                        "{lab}: {link}\n      {model}'s {} note is {} \u{2014} so \
                             {} is not offered there, and the click will land on whichever \
                             sub-view was already showing",
                        key,
                        note.map_or_else(
                            || "absent (not singular)".to_owned(),
                            |n| format!("{:?}", n.chars().take(60).collect::<String>())
                        ),
                        structural_view_name(view),
                    ));
                }
            }
        }
    }

    assert!(
        no_manifest.is_empty(),
        "a lab names a specimen with no committed trace, so its links cannot be \
             checked at all:\n  {}",
        no_manifest.join("\n  "),
    );
    // **Non-vacuity.** Six of these links were broken when the test was written,
    // so a run that checks none of them has stopped working rather than found
    // nothing to complain about.
    assert!(
        checked >= 10,
        "only {checked} sub-view links were checked ({skipped_frame_dependent} skipped as \
             frame-dependent) \u{2014} the extraction is broken, not the labs",
    );
    assert!(
        broken.is_empty(),
        "{} lab link(s) name a sub-view the specimen does not offer:\n  {}",
        broken.len(),
        broken.join("\n  "),
    );
    // **The gap, counted rather than assumed away.** These are the Flatten/Events/Init
    // links whose availability depends on live compile state a committed trace does not
    // carry — the same treatment `Animate` and `AliasAnim` get above. It was an unchecked
    // `continue` under a comment claiming they are "always present" until 2026-08-21.
    //
    // A bound rather than an equality: a new lab link of this shape should not fail a
    // test about the checker, but a *sweep* of them means the blind spot has grown enough
    // to be worth the manifest field. `RcCircuit/Flatten/Connections` is the one today.
    assert!(
        skipped_conditional_non_report <= 4,
        "{skipped_conditional_non_report} lab links name a conditional non-report \
         sub-view, and nothing checks any of them \u{2014} the manifest needs a field per \
         conditional tab before this grows further (docs/app-split-plan.md)",
    );
}

/// **Every link that names a sub-view defers it, rather than applying it.**
///
/// This is the bug Doug found by clicking the fixture lab in order: Station 5's
/// `hrw://stage/IndexReduction/Animate/frame/2` showed the Index Reduction
/// *Summary* the first time, and the replay only on a second click.
///
/// Cause: the centre panel resets the sub-view whenever a report stage is entered
/// — forcing `Summary` for Index Reduction — and that reset runs *after* link
/// dispatch. A sub-view applied during dispatch is therefore overwritten. The
/// second click works because the stage no longer changes, so the reset is skipped.
///
/// `pending_sub_view` exists precisely to survive that reset, and `LoadAndSwitch`
/// already used it. The three sibling verbs did not. **The symptom to remember is
/// "works on the second click" — it almost always means set-then-overwritten.**
#[test]
fn every_sub_view_link_defers_through_pending_sub_view() {
    let animate = SubView::Structural(StructuralView::Animate);

    for (label, link) in [
        (
            "switch",
            HrwLink::SwitchStage(StageKind::IndexReduction, Some(animate)),
        ),
        (
            "seek",
            HrwLink::SeekFrame(StageKind::IndexReduction, animate, 2),
        ),
        (
            "aim",
            HrwLink::AimAtEquation(StageKind::IndexReduction, animate, 0),
        ),
    ] {
        let mut app = App::test_default();
        app.selected = Some(PathBuf::from("/x/RcCircuit.mo"));
        // A sub-view the reset would clobber, so the test cannot pass by accident.
        app.viewport.structural = StructuralView::SpyPlot;
        app.dispatch_hrw_link(link);

        assert_eq!(
            app.stage,
            StageKind::IndexReduction,
            "{label}: stage switched"
        );
        assert_eq!(
            app.pending_sub_view,
            Some(animate),
            "{label}: the sub-view must be DEFERRED so the stage-entry reset cannot \
                 overwrite it",
        );
        assert_eq!(
            app.viewport.structural,
            StructuralView::SpyPlot,
            "{label}: and must NOT be applied during dispatch",
        );
    }
}

/// A seek aimed at a view with no animation gives up instead of lingering armed.
///
/// Without a budget it would sit pending until the reader wandered into an animated
/// view and then fire there — a link taking effect somewhere it was never pointed.
/// Station 6 of the frame-seeking fixture is exactly this case.
#[test]
fn a_seek_that_never_lands_expires() {
    let mut app = App::test_default();
    app.selected = Some(PathBuf::from("/x/RcCircuit.mo"));
    // Incidence has no animation, ever.
    app.dispatch_hrw_link(HrwLink::SeekFrame(
        StageKind::Structural,
        SubView::Structural(StructuralView::Incidence),
        3,
    ));
    assert!(app.seek_frame.is_some(), "armed on dispatch");

    for _ in 0..SEEK_ATTEMPTS {
        app.apply_pending_seek();
    }
    assert!(
        app.seek_frame.is_none(),
        "the seek must expire rather than stay armed for a later view",
    );
}

/// The compile outcome names the first failing stage, or how far it got.
///
/// Doug found the gap by reloading a lab and asking what the trail said an hour
/// later: it still read `compiling: true, model: null`, because the trail ended at
/// "specimen sent to the worker" and nothing recorded the finish. The app block was
/// accurate for the last *action* and increasingly wrong about *now*.
///
/// The **first** failing stage is what gets reported, because everything after it
/// says "not reached" and carries no information.
///
/// **And a flag is reported as a flag** (2026-11-07). This wrote *"FAILED at
/// Structural"* for every model flagged there, six of which simulate; the wording is
/// now *"stopped at"*, because the stop is decided by `pipeline_context` and a stop's
/// outcome need not be `Failed`.
#[test]
fn the_compile_outcome_names_the_first_failure() {
    let ok = Stage::ok(serde_json::json!({}));
    // `err_with_details` = Outcome::Failed: the value holds the error payload,
    // not IR, so nothing downstream can consume it.
    let failed = Stage::err_with_details(serde_json::json!({}), "boom");

    // A clean run reports how far it reached.
    let mut app = App::test_default();
    app.model = Some("RcCircuit".to_owned());
    app.stages = StageBundle {
        parse: ok.clone(),
        resolve: ok.clone(),
        instantiate: ok.clone(),
        typecheck: ok.clone(),
        flatten: ok.clone(),
        dae: ok.clone(),
        simplify: ok.clone(),
        structural: ok.clone(),
        index_reduction: ok.clone(),
        initialization: ok.clone(),
        events: ok.clone(),
        solve_lowering: ok.clone(),
    };
    let outcome = app.compile_outcome();
    assert!(outcome.starts_with("RcCircuit: reached "), "{outcome}");

    // A failure names the stage, and names the FIRST one.
    let mut app = App::test_default();
    app.model = Some("UnbalancedShaft".to_owned());
    app.stages = StageBundle {
        parse: ok.clone(),
        resolve: ok.clone(),
        instantiate: ok.clone(),
        typecheck: ok.clone(),
        flatten: failed.clone(),
        // A later stage also "fails" (not reached); it must not be the one named.
        structural: failed.clone(),
        ..StageBundle::default()
    };
    let outcome = app.compile_outcome();
    assert_eq!(
        outcome, "UnbalancedShaft: stopped at Flatten",
        "the first failure is the diagnostic; later stages are just not reached",
    );

    // A flag the compile ran past is named as one, and is not a stop.
    let mut app = App::test_default();
    app.model = Some("Drivetrain".to_owned());
    app.stages = StageBundle {
        parse: ok.clone(),
        resolve: ok.clone(),
        instantiate: ok.clone(),
        typecheck: ok.clone(),
        flatten: ok.clone(),
        dae: ok.clone(),
        simplify: ok.clone(),
        structural: Stage::recovered(serde_json::json!({}), "structurally singular"),
        index_reduction: ok.clone(),
        initialization: ok.clone(),
        events: ok.clone(),
        solve_lowering: ok.clone(),
    };
    let outcome = app.compile_outcome();
    assert_eq!(
        outcome,
        format!(
            "Drivetrain: reached {} (flagged and carried past: {})",
            StageKind::SolveLowering.name(),
            StageKind::Structural.name(),
        ),
    );
}

/// A link's trail entry is the link, so the trail can be read against the lab.
///
/// Doug asked whether Claude can see him click a lab link. It could not — the
/// action trail showed the specimen load and nothing after, so a report of "several
/// bugs in the node-pointing lab" had to be reconstructed by asking. Now every
/// followed link is recorded, and recorded as its **canonical URL** rather than a
/// `Debug` dump, so it lines up with the lab's own text at a glance.
///
/// Round-tripped rather than pinned to literals: `describe` and `parse_hrw_link`
/// must agree, which is the same parity rule as everywhere else.
#[test]
fn a_recorded_link_round_trips_to_the_same_link() {
    for url in [
        "hrw://load/CapacitorLoop",
        "hrw://stage/Structural",
        "hrw://stage/Structural/Incidence",
        "hrw://load/RcCircuit/Structural/Tree",
        "hrw://source",
        "hrw://source/9",
        "hrw://stage/Structural/TarjanAnim/equation/13",
        "hrw://stage/Structural/MatchingAnim/frame/41",
        "hrw://stage/Structural/Tree/node/incidence.rows[0].equation_text",
        "hrw://follow/C.v",
    ] {
        let link = parse_hrw_link(url).unwrap_or_else(|| panic!("{url} should parse"));
        assert_eq!(
            format!("hrw://{}", link.describe()),
            url,
            "a recorded link must read back as the link that was clicked",
        );
    }
}

/// `SubView::slug` is `from_slug`'s inverse, for every variant.
///
/// The missing-inverse gap again: `from_slug` existed alone, which is exactly how
/// the stage vocabulary drifted into four copies. `slug` dispatches to the same
/// functions the capture uses, so the two vocabularies are equal by construction.
#[test]
fn every_sub_view_slug_round_trips() {
    let cases: Vec<(StageKind, SubView)> = StructuralView::ALL
        .iter()
        .map(|v| (StageKind::Structural, SubView::Structural(*v)))
        .chain(
            FlattenView::ALL
                .iter()
                .map(|v| (StageKind::Flatten, SubView::Flatten(*v))),
        )
        .chain(
            DaeView::ALL
                .iter()
                .map(|v| (StageKind::Dae, SubView::Dae(*v))),
        )
        .chain(
            EventsView::ALL
                .iter()
                .map(|v| (StageKind::Events, SubView::Events(*v))),
        )
        .chain(
            InstantiateView::ALL
                .iter()
                .map(|v| (StageKind::Instantiate, SubView::Instantiate(*v))),
        )
        .collect();

    for (stage, sub) in cases {
        assert_eq!(
            SubView::from_slug(stage, sub.slug()),
            Some(sub),
            "{sub:?} writes slug {:?} which does not parse back under {stage:?}",
            sub.slug(),
        );
    }
}

/// A node link marks the row it pointed at, and the mark outlives the scroll.
///
/// Doug run the node-pointing fixture and reported the node was not highlighted.
/// He was right twice over: the lab asserted a highlight, and **there was none** —
/// `scroll_if_jump_target` only ever scrolled. The lab was right about what should
/// happen, though: a row scrolled to the centre of a screen of near-identical rows,
/// unmarked, leaves the reader guessing which one was meant.
///
/// `jump_target` lasts exactly one frame, so highlighting on that alone would flash
/// for 16ms. `jump_highlight` persists until Doug does something of his own.
#[test]
fn a_node_link_marks_the_row_until_doug_moves_on() {
    let path = bridge::parse_path("incidence.rows[0].equation_text").expect("well-formed");

    let mut app = App::test_default();
    // These verbs now require a loaded specimen — clicking a stop out of order is
    // refused rather than half-applied. Give it one so dispatch proceeds.
    app.selected = Some(PathBuf::from("/x/RcCircuit.mo"));
    app.dispatch_hrw_link(HrwLink::PointAtNode(
        StageKind::Structural,
        Some(SubView::Structural(StructuralView::Tree)),
        path.clone(),
    ));
    assert_eq!(
        app.context.jump_target.as_ref(),
        Some(&path),
        "scrolls to it"
    );
    assert_eq!(
        app.context.jump_highlight.as_ref(),
        Some(&path),
        "and marks it"
    );

    // The scroll is consumed after one frame; the mark is not.
    app.context.jump_target = None;
    assert_eq!(
        app.context.jump_highlight.as_ref(),
        Some(&path),
        "the mark must outlive the one-frame scroll, or it flashes and tells nobody",
    );

    // A point of Doug's own answers a different question, so the mark goes.
    app.emit_node_focus(vec![Seg::Key("blocks".into())], None);
    assert!(
        app.context.jump_highlight.is_none(),
        "Doug pointing at something supersedes the link's mark",
    );
}

/// A link can point at a node, using the capture's own spelling of the path.
///
/// This closes the last parity gap: `Focus::Node` is the capture's richest noun and
/// no link could express it. The path grammar is not re-stated here — that is
/// round-tripped in `bridge::tests` — this checks the link layer consumes it.
#[test]
fn a_link_can_point_at_a_node() {
    let Some(HrwLink::PointAtNode(stage, sub, path)) =
        parse_hrw_link("hrw://stage/Structural/Tree/node/error.unmatched_unknowns[0]")
    else {
        panic!("should parse");
    };
    assert_eq!(stage, StageKind::Structural);
    assert_eq!(sub, Some(SubView::Structural(StructuralView::Tree)));
    assert_eq!(bridge::describe_path(&path), "error.unmatched_unknowns[0]");

    // The tree root is a legitimate target.
    assert!(matches!(
        parse_hrw_link("hrw://stage/Flatten/Tree/node/"),
        Some(HrwLink::PointAtNode(StageKind::Flatten, _, _)),
    ));
    // A malformed path fails the whole link rather than pointing somewhere near.
    assert!(parse_hrw_link("hrw://stage/Structural/Tree/node/a..b").is_none());
}

/// **A frame link built by `frame_link` seeks the frame it names.**
///
/// Binds the formatter to the parser so the 0-based/1-based seam has exactly one
/// crossing. `examples/frame_index` printed 0-based indices and told the author
/// they worked verbatim in `hrw://…/frame/<n>`; the parser subtracts one, so
/// every link written from that output pointed one step early. **Nothing could
/// have caught it** — the link parses, resolves, and lands on a real frame that
/// is simply the wrong one, which is the whole failure mode `frame_index` was
/// built to remove.
#[test]
fn a_frame_link_round_trips_through_the_parser() {
    for index in [0usize, 1, 6, 15, 40] {
        let uri = frame_link("Structural", "MatchingAnim", index);
        assert_eq!(
            parse_hrw_link(&uri),
            Some(HrwLink::SeekFrame(
                StageKind::Structural,
                SubView::Structural(StructuralView::MatchingAnim),
                index,
            )),
            "{uri} must seek frame {index}, not its neighbour",
        );
    }
    // Frame 0 is reachable — as `frame/1`. The `checked_sub` rejects `frame/0`,
    // which under 1-based numbering names no frame at all.
    assert_eq!(
        frame_link("Structural", "MatchingAnim", 0),
        "hrw://stage/Structural/MatchingAnim/frame/1"
    );
}

/// **A link into a NON-report stage actually changes the sub-view.**
///
/// Doug, 2026-08-16, after a first fix that addressed a different bug: *"Clicking
/// on the frame 7 and frame 13 links is still not causing navigation."*
///
/// `pending_sub_view` was applied inside `report_sub_view_row_ui`, which runs only
/// when the stage is **Structural or Index Reduction** and its report exists. For
/// Flatten, Events and Initialization the pending sub-view was set by the link and
/// **never taken**, and `apply_pending_seek` never ran — so the link was discarded
/// in silence, the seek budget expired over five paints, and nothing said why.
///
/// The whole class hid behind the default: `Flatten/EquationSheet` is where Flatten
/// already opens, so links to it appeared to work. `Flatten/Connections` never did.
///
/// **This test alone is NOT sufficient, and saying so is the point.** It drives
/// `apply_pending_view_and_seek` directly, so it proves the method works — not
/// that anything calls it for a non-report stage, which is precisely what was
/// broken. Verified: re-gating the call site behind `report_ready` leaves this
/// test **green**.
///
/// `ui_tests::a_frame_link_into_flatten_connections_navigates` covers the call
/// site by painting. Both are kept because they fail for different reasons: this
/// one localises a regression in the method, that one catches the method being
/// bypassed.
#[test]
fn a_link_into_a_non_report_stage_applies_its_sub_view() {
    for (stage, sub) in [
        (
            StageKind::Flatten,
            SubView::Flatten(FlattenView::Connections),
        ),
        (StageKind::Dae, SubView::Dae(DaeView::SourceMap)),
    ] {
        let (mut app, _tx) = App::test_with_sender();
        app.stage = stage;
        app.viewport.flatten = FlattenView::Tree;
        app.viewport.dae = DaeView::Equations;
        // **The compile must have produced these tabs, and until 2026-08-21 it did not
        // have to.** The link guard was `_ => true` for every non-report sub-view, so this
        // test passed against an `App` with no sheet and no connection frames — asserting
        // that a link is *applied* while the app was, separately, unable to refuse one that
        // should not be. Both halves are now real: `give_flatten_every_tab` is what makes
        // the link legitimate, and `a_link_to_a_sub_view_this_model_lacks_is_refused`
        // is the other side of the same predicate.
        give_flatten_every_tab(&mut app);
        app.pending_sub_view = Some(sub);

        app.apply_pending_view_and_seek();

        assert_eq!(
            sub_view_name_for(stage, &app.viewport),
            Some(sub.slug()),
            "a link naming {sub:?} was not applied \u{2014} {stage:?} is not a report \
             stage, so this used to be dropped in silence",
        );
        assert!(
            app.pending_sub_view.is_none(),
            "the request must be consumed, or it re-applies every frame",
        );
    }
}

/// **A frame link into Flatten actually navigates, through a real paint.**
///
/// Doug, 2026-08-16, on a fix that addressed a different bug: *"Clicking on the frame
/// 7 and frame 13 links is still not causing navigation."*
///
/// `pending_sub_view` was consumed inside `report_sub_view_row_ui`, which runs only
/// for **Structural** and **Index Reduction**. For Flatten, Events and Initialization
/// the request was set and never taken, and the frame seek never ran — silently, since
/// an expired seek budget is the normal end of a seek whose animation is still
/// building.
///
/// # Why this has to paint
///
/// The unit test beside `apply_pending_view_and_seek` drives that method directly and
/// **stays green when the call site is re-gated behind `report_ready`** — measured, not
/// assumed. The defect was never in the method; it was in which code path reaches it.
/// A test that cannot see the call site cannot see this bug, which is the same
/// wrong-level mistake `CLAUDE.md` records for the first scroll-area defect.
///
/// So this drives `frame_ui` and asserts the viewport moved.
#[test]
fn a_frame_link_into_flatten_connections_navigates() {
    use crate::ui_tests::harness;

    let mut app = App::test_default();
    // A specimen must be selected or the link is refused by design — the "no specimen
    // loaded" guard Doug saw when he clicked the link first.
    app.selected = Some(std::path::PathBuf::from("specimens/RcCircuit.mo"));
    app.stage = StageKind::Flatten;
    app.viewport.flatten = FlattenView::Tree;
    // Since 2026-08-21 the link guard asks whether this model has a Connections tab, so
    // the fixture must give it one. `RcCircuit` really does — four `connect()` statements
    // — which is why this test names it.
    give_flatten_every_tab(&mut app);

    app.dispatch_hrw_link(HrwLink::SeekFrame(
        StageKind::Flatten,
        SubView::Flatten(FlattenView::Connections),
        6,
    ));
    assert_eq!(
        app.pending_sub_view,
        Some(SubView::Flatten(FlattenView::Connections)),
        "precondition: the link records the request",
    );

    let mut h = harness(app);
    h.run_steps(2);

    assert_eq!(
        h.state().viewport.flatten,
        FlattenView::Connections,
        "painting must apply the sub-view a link asked for; Flatten is not a report \
             stage, and this used to be dropped without a notice",
    );
    assert!(
        h.state().pending_sub_view.is_none(),
        "the request must be consumed, or it re-applies on every frame",
    );
}

/// The same defect for **Events** and **Initialization**, the other two stages
/// whose sub-views were unreachable by link.
///
/// Each is given the thing its tab needs — a captured `pre()`-lowering trace, an
/// initial-condition plan — because since 2026-08-21 the link guard asks. Without them the
/// link is refused, which is the subject of
/// `a_link_to_a_sub_view_this_model_lacks_is_refused`'s siblings below.
#[test]
fn links_into_events_and_initialization_apply_their_sub_views() {
    // **The Events half now asserts the refusal, because the refusal is
    // correct.** `pre()` lowering has no trace on v0.10.0 — the pass became one
    // arm of DAE construction — so `has_pre_lowering_trace` is `false` and the
    // link guard declines. Leaving this asserting that the sub-view *applies*
    // would have required faking a trace, which is the one thing the guard
    // exists to prevent: a pane reached by link and then empty, with nothing
    // saying why.
    //
    // The property under test survives intact: a link into a sub-view this
    // model lacks must be refused rather than half-applied. See
    // `docs/tech-debt.md`'s `pre_lowering_from_construction`.
    let (mut app, _tx) = App::test_with_sender();
    app.stage = StageKind::Events;
    app.viewport.events = EventsView::Tree;
    app.pending_sub_view = Some(SubView::Events(EventsView::PreLowering));
    app.apply_pending_view_and_seek();
    assert_eq!(
        app.viewport.events,
        EventsView::Tree,
        "with no pre()-lowering trace the link must be refused, leaving the view \
         where it was rather than landing on an empty pane",
    );

    assert!(parse_hrw_link("hrw://stage/Structural/MatchingAnim/frame/0").is_none());
}

/// Give `app` a Flatten compile that offers **every** tab: a sheet, source spans, and a
/// connection frame.
///
/// One helper because three tests need the same precondition, and the interesting failure
/// is a test that forgets one of the three and reads as though the guard is broken.
fn give_flatten_every_tab(app: &mut App) {
    app.cached_equation_sheet = Some(crate::equation_sheet::EquationSheet {
        source_lines: vec![crate::equation_sheet::SourceLine {
            line_number: 1,
            text: "Real x;".to_owned(),
            equation_indices: Vec::new(),
            category: None,
        }],
        ..Default::default()
    });
    app.frames.connection = vec![rumoca_phase_flatten::connections::trace::ConnectionFrame {
        step: rumoca_phase_flatten::connections::trace::ConnectionStep::Start {
            connect_statements: 1,
        },
        sets_so_far: 0,
        equations_so_far: 0,
    }];
}

// `give_pre_lowering_trace` is deleted: there is no trace to give. The pass it
// faked frames for is one arm of DAE construction on v0.10.0, and
// `CompileFrames` no longer has the field. A helper that manufactured frames
// for a disabled pane would let a test assert a link lands somewhere the app
// cannot actually show anything.

// `give_ic_plan` is deleted for the same reason as `give_pre_lowering_trace` above:
// there is no plan to give. v0.10.0 states initialization as initial-value pins with
// roles, not as an `IcBlock` solve sequence, so the `blocks` array this manufactured
// is a shape nothing publishes — and the row it fed, along with `InitView` itself,
// went on 2026-11-04.

/// **A link naming a Flatten sub-view this model does not have is refused, not applied.**
///
/// Doug, 2026-08-12, on the report stages: *"Act 2 … contains a link for RcCircuit →
/// Structural → Summary, and that link actually navigates to RcCircuit → Structural →
/// Incidence."* `App::structural_view_available` was built to close that, and the guard
/// that consults it read `SubView::Structural(v) => …, _ => true` — so **the same defect
/// stayed open for Flatten, Events and Initialization for nine days.** Source Map exists
/// only when the sheet carries source spans; Connections only when the model has
/// `connect()` statements.
///
/// The symptom is the one Doug described: the stage changes, the sub-view does not, and
/// the explanation is in a pane he was not told to look at.
///
/// **`Tree` is not refused** and must not be — it is what the stage falls back to, so a
/// link naming it always shows what it names. Same rule as `StructuralView::Tree`.
#[test]
fn a_link_to_a_sub_view_this_model_lacks_is_refused() {
    for (missing, stage, sub) in [
        (
            "source map",
            StageKind::Dae,
            SubView::Dae(DaeView::SourceMap),
        ),
        (
            "connections",
            StageKind::Flatten,
            SubView::Flatten(FlattenView::Connections),
        ),
    ] {
        let (mut app, _tx) = App::test_with_sender();
        app.stage = stage;
        // A sheet, so the DAE row draws — but neither of the two conditional tabs.
        app.cached_equation_sheet = Some(crate::equation_sheet::EquationSheet::default());
        app.pending_sub_view = Some(sub);

        app.apply_pending_view_and_seek();

        assert_eq!(
            (app.viewport.flatten, app.viewport.dae),
            (FlattenView::default(), DaeView::Equations),
            "a link naming a {missing} view this model has no tab for must be refused, \
             not applied to a pane that will report its own absence",
        );
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|n| n.contains("not here")),
            "and the refusal must be said out loud: {:?}",
            app.notice,
        );
    }

    // The tree is always reachable, so a link naming it is honoured on a model with
    // nothing else — the clause that keeps the guard from being "refuse when empty".
    let (mut app, _tx) = App::test_with_sender();
    app.stage = StageKind::Flatten;
    app.cached_equation_sheet = Some(crate::equation_sheet::EquationSheet::default());
    app.viewport.flatten = FlattenView::Connections;
    app.pending_sub_view = Some(SubView::Flatten(FlattenView::Tree));
    app.apply_pending_view_and_seek();
    assert_eq!(
        app.viewport.flatten,
        FlattenView::Tree,
        "Tree is what the stage falls back to, so it is available on every model",
    );
}

/// **A sub-view link that arrives while the app is on another stage is passed through, not
/// refused** — because availability is a question about the stage on screen.
///
/// `HrwLink::LoadAndSwitch` sets `pending_sub_view` and leaves the stage change to the
/// compile landing, so for the duration of the compile the request names Flatten while
/// `self.stage` is still whatever the reader was looking at. Asking "does *this model's*
/// Flatten offer Connections?" then is asking about an empty compile, and the honest answer
/// is that there is nothing to report: `apply_sub_view` drops a stage-mismatched request
/// anyway.
///
/// **Without this the guard would notice-and-drop a live lab link** —
/// `hrw://load/RcCircuit/Flatten/Connections` in `connect-expansion.md` — on every run,
/// with a message naming a stage the reader was not on. Found by reasoning about the
/// ordering before writing the guard, not by a run.
#[test]
fn a_sub_view_link_for_another_stage_is_not_refused() {
    let (mut app, _tx) = App::test_with_sender();
    // The reader is still on Structural; the link names Flatten, as during a load.
    app.stage = StageKind::Structural;
    app.pending_sub_view = Some(SubView::Flatten(FlattenView::Connections));

    app.apply_pending_view_and_seek();

    assert!(
        app.notice.is_none(),
        "a link for a stage the app is not on must produce no complaint: {:?}",
        app.notice,
    );
    assert_eq!(
        app.viewport.flatten,
        FlattenView::default(),
        "and it must not be applied either \u{2014} `apply_sub_view` matches the stage",
    );
}

/// **A `stop/<slug>` link records where that stop actually begins.**
///
/// The first half of the citation feature: `hrw://lab/<name>/station/<slug>` exists so
/// an answer can send Doug to *a stop* rather than to a lab he then has to scan.
///
/// **It was written and never read for as long as it existed.** The handler set
/// `scroll_to_offset` and no frame ever consumed it, so a stop link opened the lab
/// and landed wherever the pane happened to be. Two things hid it: the corpus holds
/// exactly **one** such link, and the symptom is indistinguishable from the
/// stale-scroll bug fixed the same day — both look like *"it opened in the wrong
/// place"*.
///
/// This asserts the offset **points at the heading it names**, not merely that it is
/// `Some`. An offset that resolves to the wrong place would scroll confidently to the
/// wrong stop, which is worse than not scrolling at all.
#[test]
fn a_station_link_records_where_that_station_begins() {
    let mut app = App::test_default();

    // The corpus's only stop link, from `failure-resolve.md`.
    app.dispatch_hrw_link(HrwLink::OpenLab {
        lab: "failure-parse".to_owned(),
        stop: Some("station-4-the-distinction-this-specimen-anchors".to_owned()),
    });

    let offset = app
        .lab
        .scroll_to_offset
        .expect("a stop link must record where to land");
    let text = app.lab.text().expect("the lab must be loaded");
    assert!(
        text[offset..].starts_with("## Station 4"),
        "the offset must name the heading the slug asked for, or the pane scrolls \
             confidently to the wrong stop. It landed on: {:?}",
        &text[offset..(offset + 40).min(text.len())],
    );
    assert!(
        app.notice.is_none(),
        "a stop that resolves must not also report a problem: {:?}",
        app.notice,
    );
}

/// **A stop that is gone says so, and does not silently land at the top.**
///
/// The handler's own message — *"opened at the top"* — was a promise the code did not
/// keep until 2026-08-17, since nothing scrolled anywhere. Now that a stop link does
/// move the pane, the failure branch matters more, not less: *"it opened at the top"*
/// and *"it opened at the stop I asked for"* have to be distinguishable, or a renamed
/// heading reads as a lab whose first stop is the one you wanted.
#[test]
fn a_station_link_naming_nothing_reports_it_rather_than_landing_anywhere() {
    let mut app = App::test_default();

    app.dispatch_hrw_link(HrwLink::OpenLab {
        lab: "failure-parse".to_owned(),
        stop: Some("no-such-stop-anywhere".to_owned()),
    });

    assert!(
        app.lab.scroll_to_offset.is_none(),
        "an unresolved stop must record no destination",
    );
    let notice = app.notice.as_deref().unwrap_or_default();
    assert!(
        notice.contains("no-such-stop-anywhere") && notice.contains("opened at the top"),
        "the reader must be told which stop is missing and where they ended up \
             instead; got {notice:?}",
    );
    // Non-vacuity: the lab itself did open, so this is the *stop* failing rather
    // than the whole link.
    assert!(
        app.lab.text().is_some(),
        "the lab still opens — only the stop within it was not found",
    );
}

/// **Switching labs requests a return to the top.**
///
/// The state half of Doug's 2026-08-17 report; the paint half — that a rendering
/// frame actually spends the request — is
/// `ui_tests::switching_labs_asks_the_pane_to_return_to_the_top`. **Both are
/// needed, and this one alone would have been the wrong test**: the bug lived
/// precisely in the gap, where `reset_scroll` diligently cleared three fields and
/// none of them positions the view.
#[test]
fn switching_labs_requests_a_return_to_the_top() {
    let mut app = App::test_default();

    // A switch that really happens. `test_select_fixture_lab` routes through
    // `select_lab`, so this exercises the same path the picker and an
    // `hrw://lab/…` link both take.
    assert!(
        app.test_select_fixture_lab("node-pointing"),
        "the fixture must be readable, or the switch below does nothing",
    );
    assert!(
        app.lab.scroll_to_top,
        "arriving at a lab must ask the pane to start at the beginning",
    );

    // Spent by a paint, which this test does not do — so clear it by hand and
    // confirm a *second* switch asks again. A one-shot that only ever fires once
    // would fix the first navigation of a session and no other.
    app.lab.scroll_to_top = false;
    assert!(
        app.test_select_fixture_lab("camera-aiming"),
        "the second fixture must be readable too",
    );
    assert!(
        app.lab.scroll_to_top,
        "every switch asks, not just the first",
    );

    // **Re-selecting the lab already showing must NOT ask.** `select_lab` returns
    // false there deliberately, to keep a reader's place in a lab they are partway
    // through — and yanking them to the top would be the same defect wearing the
    // opposite sign.
    app.lab.scroll_to_top = false;
    app.test_select_fixture_lab("camera-aiming");
    assert!(
        !app.lab.scroll_to_top,
        "re-picking the lab already open is not a switch, and must leave the \
             reader where they were",
    );
}

/// **Non-vacuity for the test above**: the scenario is real, not hypothetical.
///
/// A lab with no mode-switching stop would make the round trip untestable and
/// the fix unnecessary. `matching.md` has one, near its end, which is why the bug
/// showed up as "at the completion of the lab".
#[test]
fn a_fixture_lab_really_does_contain_a_mode_switching_station() {
    let found = bridge::fixture_labs().into_iter().any(|p| {
        std::fs::read_to_string(&p)
            .map(|t| t.contains("hrw://source/"))
            .unwrap_or(false)
    });
    assert!(
        found,
        "no fixture lab contains a `hrw://source/` stop, so nothing exercises \
             the mode round trip — either a lab lost one or this guard is stale",
    );
}

/// **Every stage can be pointed into, including the five with no sub-views.**
///
/// Parse, Resolve, Instantiate, Typecheck and DAE render one generic tree and have
/// no `SubView` variants, so the four-segment `node` form cannot name a node in any
/// of them — the richest noun in the link vocabulary was unavailable on the stages
/// with the least else to point at. Found 2026-08-03 when the DAE lab's
/// `hrw://stage/Dae/Tree/node/x` links all failed to parse.
///
/// **Checks the property, not the five known names**: a tree-only stage added later
/// fails here rather than quietly inheriting the hole.
#[test]
fn a_node_link_reaches_every_stage_including_the_tree_only_ones() {
    let mut tree_only = 0usize;
    for &kind in StageKind::ALL {
        let uri = format!("hrw://stage/{}/node/x", kind.slug());
        let parsed = parse_hrw_link(&uri);
        assert!(
            matches!(&parsed, Some(HrwLink::PointAtNode(k, None, _)) if *k == kind),
            "{uri} must point into {}, got {parsed:?}",
            kind.name(),
        );

        // Round-trip, so the form a capture *writes* is one a lab can read back.
        let Some(link) = parsed else { unreachable!() };
        assert_eq!(link.describe(), format!("stage/{}/node/x", kind.slug()));

        if SubView::from_slug(kind, "Tree").is_none() {
            tree_only += 1;
            // And the four-segment form is still refused for these — a link
            // naming a sub-view the stage does not have is malformed, not
            // silently downgraded to "somewhere in the stage".
            assert!(
                parse_hrw_link(&format!("hrw://stage/{}/Tree/node/x", kind.slug())).is_none(),
                "{} has no Tree sub-view; naming one must fail",
                kind.name(),
            );
        }
    }
    assert!(
        tree_only >= 5,
        "expected at least the five tree-only stages, found {tree_only} — if a stage \
             gained sub-views that is fine, but check this test still covers the case",
    );
}

/// A stop clicked out of order says so, instead of doing nothing.
///
/// Doug clicked a lab's fourth stop first. Nothing happened: with no specimen the
/// stage area returns early, so the link set state nothing consumed. Silence is the
/// one outcome a lab cannot survive, because there is no way to tell it from a
/// broken link.
///
/// The state is **not** left pending. Setting it and returning would be worse than
/// doing nothing — it would fire when a specimen arrived later, sending the reader
/// somewhere no link had pointed.
#[test]
fn a_station_needing_a_specimen_refuses_without_one() {
    let needs = [
        HrwLink::SwitchStage(StageKind::Structural, None),
        HrwLink::ShowSource(Some(9)),
        HrwLink::Follow("C.v".to_owned()),
        HrwLink::PointAtNode(
            StageKind::Structural,
            Some(SubView::Structural(StructuralView::Tree)),
            vec![Seg::Key("blocks".into())],
        ),
        HrwLink::SeekFrame(
            StageKind::Structural,
            SubView::Structural(StructuralView::MatchingAnim),
            0,
        ),
        HrwLink::AimAtEquation(
            StageKind::Structural,
            SubView::Structural(StructuralView::TarjanAnim),
            0,
        ),
    ];
    for link in needs {
        assert!(link.requires_specimen(), "{link:?} needs a specimen");
        let mut app = App::test_default();
        app.dispatch_hrw_link(link);
        assert!(app.notice.is_some(), "it must say so");
        assert!(
            app.pending_stage.is_none(),
            "and leave nothing armed to fire later"
        );
        assert!(app.pending_sub_view.is_none());
        assert!(app.seek_frame.is_none());
        assert!(app.aim_at_equation.is_none());
        assert!(app.context.jump_target.is_none());
    }

    // The three that stand alone are unaffected.
    for link in [
        HrwLink::LoadSpecimen("RcCircuit".to_owned()),
        HrwLink::LoadAndSwitch("RcCircuit".to_owned(), StageKind::Structural, None),
        HrwLink::OpenNotebook("x.nb".to_owned()),
    ] {
        assert!(!link.requires_specimen(), "{link:?} makes sense on its own");
    }
}

/// Sub-view availability depends on the model, not only the stage.
///
/// Doug found the cross-platform lab linking to `Structural/Summary` on
/// `ProportionalLoop`. The slug is valid for the stage, so `SubView::from_slug`
/// accepts it — but Summary only has a tab when a model is **singular**, and
/// ProportionalLoop is not. The link selected a view with no tab and the panel
/// rendered the singular summary for a non-singular model.
///
/// One predicate now answers this for both the tab bar and the link guard, so a
/// tab that exists and a link that is honoured cannot disagree.
///
/// **The probe carries frames from 2026-11-04**, because availability for the three
/// replays is now two gates and this test is about the *stage* one. The frame gate
/// gets its own assertions at the foot, so neither half can be dropped without a
/// failure here.
#[test]
fn a_sub_view_is_available_only_when_its_tab_is() {
    // Enough for "the compile captured something". The *contents* are the
    // constructors' business, not this predicate's — the app gates on non-emptiness
    // precisely so it can decide a tab without building an animation.
    let some_frames = crate::worker::StructuralFrames {
        matching: vec![rumoca_phase_structural::MatchingRecord {
            step: rumoca_phase_structural::MatchingStep::TryEquation(0),
            match_eq: vec![None],
        }],
        tarjan: vec![vec![]],
        tearing: vec![vec![]],
    };
    let clean = Stage::ok(serde_json::json!({}));
    // `recovered` = Outcome::Flagged, which is what the worker really builds for
    // a singular structural analysis: real IR *plus* an error, and the pipeline
    // carries on into index reduction.
    let singular = Stage::recovered(serde_json::json!({ "error": {} }), "singular");

    // A non-singular Structural stage: no Summary, but the pattern views are there.
    let mut app = App::test_default();
    app.stage = StageKind::Structural;
    app.stages.structural = clean.clone();
    app.frames.structural = some_frames.clone();
    assert!(
        !app.structural_view_available(StructuralView::Summary),
        "no Summary here"
    );
    assert!(app.structural_view_available(StructuralView::SpyPlot));
    assert!(app.structural_view_available(StructuralView::TearingAnim));
    assert!(app.structural_view_available(StructuralView::Incidence));

    // Singular: Summary appears, and the views needing a full matching vanish.
    app.stages.structural = singular;
    assert!(app.structural_view_available(StructuralView::Summary));
    assert!(!app.structural_view_available(StructuralView::SpyPlot));
    assert!(!app.structural_view_available(StructuralView::TearingAnim));
    // ...except Matching, whose *failure* is the point on a singular system (#44).
    assert!(app.structural_view_available(StructuralView::MatchingAnim));
    assert!(app.structural_view_available(StructuralView::Tree));

    // Index Reduction always has a Summary, and the reduction replay only with frames.
    app.stage = StageKind::IndexReduction;
    app.stages.index_reduction = clean.clone();
    assert!(app.structural_view_available(StructuralView::Summary));
    assert!(
        !app.structural_view_available(StructuralView::Animate),
        "no frames yet"
    );

    // --- The frame gate, which the stage rule above cannot see ---
    //
    // *Added 2026-11-04 after the capture suite photographed `SingleInertia /
    // Structural / TearingAnim`: a tab offered with a **>** on it, over a pane
    // saying the compiler produced no tearing to replay.* The stage rule says a
    // non-singular system **could** have tearing; only the capture says whether this
    // one **does**.
    let mut bare = App::test_default();
    bare.stage = StageKind::Structural;
    bare.stages.structural = clean;
    for view in [
        StructuralView::MatchingAnim,
        StructuralView::TarjanAnim,
        StructuralView::TearingAnim,
    ] {
        assert!(
            !bare.structural_view_available(view),
            "{} must not be offered with no frames behind it: the tab carries a play \
             marker, and a marker that promises an animation must not appear without \
             one",
            structural_view_name(view)
        );
    }
    // And the same stage with frames offers all three, so the assertions above are
    // about the frames and not about some other thing this probe lacks.
    bare.frames.structural = some_frames;
    for view in [
        StructuralView::MatchingAnim,
        StructuralView::TarjanAnim,
        StructuralView::TearingAnim,
    ] {
        assert!(
            bare.structural_view_available(view),
            "{} is offered once the compile has captured something",
            structural_view_name(view)
        );
    }
}

/// **A selected sub-view with no tab is corrected AND reported**, never quietly
/// tolerated.
///
/// The backstop for the 2026-08-19 alias defect, and it guards the *class*: three
/// separate doors write `viewport.structural`, each with its own guard, and nothing
/// checked the result. Adding a door without its guard is what happened when the
/// Aliases tab arrived and the stage-change default was not updated with it.
///
/// **The notice is half the test.** After the fix in `report_sub_view` there is no
/// known path here, so a silent clamp would hide the very regression this exists to
/// catch — the "silence must be a failure" rule applied to a guard whose success is
/// invisible.
#[test]
fn a_sub_view_with_no_tab_is_clamped_and_reported() {
    let mut app = App::test_default();
    app.stage = StageKind::Structural;
    app.stages.structural = Stage::ok(serde_json::json!({}));
    // Structural never offers the reduction replay: `structural_view_available`
    // requires the Index Reduction stage for it, whatever the report holds.
    // (Was `AliasAnim` until 2026-11-04, same property, same stage restriction.)
    app.viewport.structural = StructuralView::Animate;

    app.clamp_structural_sub_view();

    assert_eq!(
        app.viewport.structural,
        StructuralView::Tree,
        "Tree is the one view every report stage offers, singular or not",
    );
    let notice = app.notice.as_deref().expect(
        "reaching this means an upstream guard is missing \u{2014} it must be said, \
             not silently corrected",
    );
    assert!(
        notice.contains("Animate"),
        "the notice must name the view that was stranded, not the fallback: {notice}",
    );
    assert!(
        !notice.contains("Tree"),
        "naming the fallback would read as though the tree were the problem: {notice}",
    );
}

/// And the guard is **a no-op on a healthy selection** — otherwise the test above is
/// satisfied by a method that clamps everything to Tree and notifies every frame.
#[test]
fn a_sub_view_that_has_a_tab_is_left_alone() {
    let mut app = App::test_default();
    app.stage = StageKind::Structural;
    app.stages.structural = Stage::ok(serde_json::json!({}));
    app.viewport.structural = StructuralView::Incidence;

    app.clamp_structural_sub_view();

    assert_eq!(app.viewport.structural, StructuralView::Incidence);
    assert!(
        app.notice.is_none(),
        "nothing went wrong, so nothing may be reported",
    );
}

/// A **non-report stage** is left alone entirely.
///
/// `viewport.structural` keeps its value while the reader is on Flatten or Events —
/// that is the point of a viewport surviving the stage change — so clamping there
/// would destroy the camera the reader set and notify about a view nobody is looking
/// at.
#[test]
fn the_clamp_does_not_touch_a_non_report_stage() {
    let mut app = App::test_default();
    app.stage = StageKind::Flatten;
    app.viewport.structural = StructuralView::Animate;

    app.clamp_structural_sub_view();

    assert_eq!(app.viewport.structural, StructuralView::Animate);
    assert!(app.notice.is_none());
}

/// The System Modeler verb parses, needs a name, and stands alone.
///
/// It needs no specimen *loaded* — like the load verbs, it makes sense on its own,
/// which matters because the adjudicator case is often "open this in SM and see that
/// it refuses", reached without running a lab first.
#[test]
fn the_system_modeler_verb_stands_alone() {
    assert_eq!(
        parse_hrw_link("hrw://systemmodeler/IncompatibleConnect"),
        Some(HrwLink::OpenInSystemModeler(
            "IncompatibleConnect".to_owned()
        )),
    );
    assert!(
        parse_hrw_link("hrw://systemmodeler/").is_none(),
        "a bare verb names nothing"
    );
    assert!(
        !HrwLink::OpenInSystemModeler("X".to_owned()).requires_specimen(),
        "opening a specimen in another tool does not need one loaded here",
    );
    // Round-trips into the action trail like every other verb.
    let link = parse_hrw_link("hrw://systemmodeler/CapacitorLoop").unwrap();
    assert_eq!(
        format!("hrw://{}", link.describe()),
        "hrw://systemmodeler/CapacitorLoop"
    );
}

/// The notebook verb parses a real name and refuses an empty one.
///
/// `hrw://notebook/` alone names nothing. Accepting it meant a **prose mention** of
/// the verb inside a code span parsed as a link to an unnamed file — which the
/// fixture reference test duly reported as a missing notebook called "". Two small
/// faults met there: the extractor did not stop at a backtick, and the grammar
/// accepted an empty name.
#[test]
fn the_notebook_verb_needs_a_name() {
    assert_eq!(
        parse_hrw_link("hrw://notebook/structural-vs-numerical-rank.nb"),
        Some(HrwLink::OpenNotebook(
            "structural-vs-numerical-rank.nb".to_owned()
        )),
    );
    assert!(
        parse_hrw_link("hrw://notebook/").is_none(),
        "a bare verb names nothing"
    );
    assert!(parse_hrw_link("hrw://notebook").is_none());
}

/// A backtick ends a URL, and a bare verb written in prose is not a link.
///
/// Documentation about `hrw://` belongs in labs and doc comments, and writing it in
/// backticks is how one writes it. The extractor must not turn that into a hook.
///
/// **This test was previously misnamed against its own assertion** *(corrected
/// 2026-09-01)*. It was called *"a code span mention is not extracted"* and then asserted
/// that `hrw://notebook/` **was** extracted — proving only the backtick terminator, while
/// its name claimed the stronger property. The extractor now skips bare verbs, so the
/// name is finally true, and both facts are asserted separately.
///
/// **The extractor still cannot see code spans**, and the name must not be read as
/// claiming otherwise: `` `hrw://notebook/x.nb` `` in backticks *is* extracted, because
/// it names a real target and stopping at the backtick is all the extractor does.
#[test]
fn a_code_span_mention_is_not_extracted_as_a_link() {
    let md = "Use the [notebook verb](hrw://notebook/x.nb). \
                  Writing `hrw://notebook/` in prose must not register a hook.";
    let links = extract_hrw_links(md);
    assert_eq!(
        links,
        vec!["hrw://notebook/x.nb"],
        "the bare verb is skipped, and the real link is unaffected by the backtick",
    );
    // ...and the truncated mention does not parse, so nothing acts on it.
    assert!(parse_hrw_link("hrw://notebook/").is_none());
}

/// A link can set the follow, independently of what is pointed at.
///
/// The two composition primitives are independent by design — point-only,
/// follow-only and both are all normal states — so `follow` deliberately does not
/// touch the stage.
#[test]
fn a_link_can_set_the_follow() {
    assert_eq!(
        parse_hrw_link("hrw://follow/emf.phi"),
        Some(HrwLink::Follow("emf.phi".to_owned())),
    );

    let mut app = App::test_default();
    app.stage = StageKind::Events;
    app.dispatch_hrw_link(HrwLink::Follow("load.w".to_owned()));
    assert_eq!(app.stage, StageKind::Events, "following does not navigate");
}

/// A follow link SETS; only a click on the name toggles.
///
/// # The autoplay run that undid its own follow
///
/// Doug, 2026-09-04: *"During autoplay, the 'and follow v' link is not clicked."* It was.
/// `v` was already followed — from a previous session, or an earlier play of the same Answer
/// — and the link went through the toggle, so the beat turned the follow **off**. From
/// outside, indistinguishable from a click that did nothing.
///
/// A toggle makes a run's outcome depend on state from before the run: play the same Answer
/// twice and the second play does the opposite of the first. **Idempotence is the property a
/// scripted walk needs**, and it is what this pins.
///
/// The last assertion is the other half: a click still toggles, because clicking a name twice
/// to untrack it is the whole affordance in the tree and the source view.
#[test]
fn a_follow_link_sets_while_a_click_toggles() {
    let mut app = App::test_default();
    // `Follow` requires a loaded specimen, or the dispatch is refused with a notice — which
    // is the behaviour a bare `test_default` would otherwise be testing instead of this.
    app.selected = Some(PathBuf::from("/test/specimen.mo"));

    app.dispatch_hrw_link(HrwLink::Follow("v".to_owned()));
    assert_eq!(app.find.name.as_deref(), Some("v"));

    // The same link again, which is what a lab played twice does.
    app.dispatch_hrw_link(HrwLink::Follow("v".to_owned()));
    assert_eq!(
        app.find.name.as_deref(),
        Some("v"),
        "a link states `be following v`, so following it twice still follows v",
    );

    // A different name replaces rather than accumulating — one follow at a time.
    app.dispatch_hrw_link(HrwLink::Follow("h".to_owned()));
    assert_eq!(app.find.name.as_deref(), Some("h"));

    // And the click path is untouched: the same name clears it.
    app.set_tracked_identifier("h".to_owned());
    assert_eq!(
        app.find.name, None,
        "clicking the tracked name still untracks \u{2014} that is the view affordance",
    );
}

/// `hrw://simulate` parses both forms and round-trips through `describe`.
///
/// The trail is read alongside the lab that produced the click, so a link's description
/// has to be the link — `describe` reconstructing `simulate/2` is what makes "Doug ran it for
/// two seconds" legible without cross-referencing anything.
#[test]
fn a_simulate_link_parses_with_and_without_a_stop_time() {
    assert_eq!(
        parse_hrw_link("hrw://simulate"),
        Some(HrwLink::Simulate(None)),
    );
    assert_eq!(
        parse_hrw_link("hrw://simulate/2.5"),
        Some(HrwLink::Simulate(Some(2.5))),
    );
    assert_eq!(
        parse_hrw_link("hrw://simulate/soon"),
        None,
        "a non-numeric tail is not a link, so it reports as unknown rather than as a \
         refused stop time",
    );

    assert_eq!(HrwLink::Simulate(None).describe(), "simulate");
    assert_eq!(HrwLink::Simulate(Some(2.0)).describe(), "simulate/2");
}

/// The link's accepted stop times are exactly the slider's.
///
/// A link accepting what the slider cannot show, or refusing what it can, is a
/// contradiction the reader meets rather than a test. `SIM_T_END_RANGE` is the one home;
/// this pins that the refusal path uses it in both directions.
#[test]
fn the_simulate_link_and_the_slider_share_one_range() {
    let lo = *SIM_T_END_RANGE.start();
    let hi = *SIM_T_END_RANGE.end();

    let mut app = App::test_default();
    // Both endpoints are inside the range, so neither is refused for range — they fail on
    // the specimen instead, which is the next check and a different message.
    for t in [lo, hi] {
        let notice = app.simulate_from_link(Some(t)).unwrap_or_default();
        assert!(
            !notice.contains("stop time must be"),
            "{t} is in range and must not be refused for range: {notice}",
        );
    }
    for t in [lo / 2.0, hi * 2.0] {
        let notice = app
            .simulate_from_link(Some(t))
            .expect("out of range must be refused");
        assert!(notice.contains("stop time must be"), "got: {notice}");
    }
}

/// Each refusal says what is missing, and a refused link changes nothing.
///
/// **The slider is the part worth pinning.** Setting it before validating would leave the
/// reader looking at a stop time no simulation used — a value that is on screen, plausible,
/// and false, which is the shape this repository spends most of its rules on.
#[test]
fn a_refused_simulate_link_leaves_the_slider_alone() {
    let mut app = App::test_default();
    let before = app.sim_t_end;

    let notice = app
        .simulate_from_link(Some(999.0))
        .expect("out of range is refused");
    assert!(notice.contains("nothing was run"), "got: {notice}");
    assert_eq!(app.sim_t_end, before, "a refused stop time is not applied");

    // In range, but nothing is loaded — a different refusal, and still no change.
    let notice = app
        .simulate_from_link(Some(3.0))
        .expect("no specimen is refused");
    assert!(notice.contains("no specimen loaded"), "got: {notice}");
    assert_eq!(
        app.sim_t_end, before,
        "the slider waits for a run that can actually happen",
    );
    assert_ne!(
        app.stage,
        StageKind::Simulation,
        "and a refused link does not navigate to a plot it cannot fill",
    );
}

/// A link's frame number is the one on screen — the two must not be off by one.
///
/// Doug run the fixture lab and found the link and the counter disagreeing.
/// The fixture had even *documented* the discrepancy ("frames are 0-based in links,
/// 1-based in the display"), which is writing a bug down instead of fixing it.
///
/// The rule this pins: **each verb matches how its own thing is displayed.** Frames
/// read "Frame 3/11" from one, so frame links count from one; equations read
/// `f_x[46]` from zero, so equation links count from zero. Uniformity between the
/// two verbs would force one to disagree with the screen, which is the drift that
/// actually costs something.
#[test]
fn a_frame_link_and_the_frame_counter_agree() {
    for shown in [1usize, 2, 7, 41] {
        let link = format!("hrw://stage/Structural/MatchingAnim/frame/{shown}");
        let Some(HrwLink::SeekFrame(_, _, cursor)) = parse_hrw_link(&link) else {
            panic!("{link} should parse");
        };
        // What the label would render for that cursor.
        let label = crate::frame_label(cursor, 100, crate::LiveState::Idle);
        assert!(
            label.starts_with(&format!("Frame {shown}/")),
            "{link} should land on a view reading \"Frame {shown}/…\", got {label:?}",
        );
    }
}

/// The frame-seek verb parses everywhere an animation lives.
#[test]
fn a_link_can_seek_to_a_frame() {
    assert_eq!(
        parse_hrw_link("hrw://stage/Structural/MatchingAnim/frame/7"),
        Some(HrwLink::SeekFrame(
            StageKind::Structural,
            SubView::Structural(StructuralView::MatchingAnim),
            6, // 1-based link, 0-based cursor
        )),
    );
    // The non-structural animated views too — one per stage that has one.
    // (`Initialization`/`IcPlan` was a third until 2026-11-04; that stage is tree-only
    // now and has no animated view to seek in.)
    for (stage, view) in [("Events", "PreLowering"), ("Flatten", "Connections")] {
        let link = format!("hrw://stage/{stage}/{view}/frame/3");
        assert!(
            matches!(parse_hrw_link(&link), Some(HrwLink::SeekFrame(_, _, 2))),
            "{link} should seek",
        );
    }
    // Links are **1-based**, matching the on-screen counter, so `frame/1` is the
    // first frame and `frame/0` does not exist.
    assert!(matches!(
        parse_hrw_link("hrw://stage/Structural/TarjanAnim/frame/1"),
        Some(HrwLink::SeekFrame(_, _, 0)),
    ));
    assert!(
        parse_hrw_link("hrw://stage/Structural/TarjanAnim/frame/0").is_none(),
        "there is no frame zero when the counter starts at one",
    );
    // Garbage still fails rather than defaulting.
    assert!(parse_hrw_link("hrw://stage/Structural/TarjanAnim/frame/last").is_none());
    assert!(parse_hrw_link("hrw://stage/Structural/Tree/frame/1").is_some());
    assert!(parse_hrw_link("hrw://stage/Events/TarjanAnim/frame/1").is_none());
}

/// The camera-aiming verb parses, and only where it makes sense.
#[test]
fn a_link_can_aim_at_an_equation() {
    assert_eq!(
        parse_hrw_link("hrw://stage/Structural/TarjanAnim/equation/13"),
        Some(HrwLink::AimAtEquation(
            StageKind::Structural,
            SubView::Structural(StructuralView::TarjanAnim),
            13,
        )),
    );
    // Works on the other stage that shares the sub-view enum.
    assert!(matches!(
        parse_hrw_link("hrw://stage/IndexReduction/MatchingAnim/equation/0"),
        Some(HrwLink::AimAtEquation(StageKind::IndexReduction, _, 0)),
    ));

    // A sub-view the stage does not have still fails, rather than aiming blindly.
    assert!(parse_hrw_link("hrw://stage/Events/TarjanAnim/equation/1").is_none());
    // A non-numeric index fails rather than silently becoming 0.
    assert!(parse_hrw_link("hrw://stage/Structural/TarjanAnim/equation/x").is_none());
    // The shorter forms still parse — raising `splitn` to 5 must not break them.
    assert!(matches!(
        parse_hrw_link("hrw://stage/Structural/Incidence"),
        Some(HrwLink::SwitchStage(StageKind::Structural, Some(_))),
    ));
    assert!(matches!(
        parse_hrw_link("hrw://load/CapacitorLoop/Structural/Summary"),
        Some(HrwLink::LoadAndSwitch(_, StageKind::Structural, Some(_))),
    ));
}

/// A sub-view slug is resolved **against its stage**, so the same word means
/// different things in different stages and a wrong pairing does not navigate.
#[test]
fn sub_view_slugs_are_stage_scoped() {
    // `Tree` exists under four stages and means a different enum in each.
    assert_eq!(
        SubView::from_slug(StageKind::Flatten, "Tree"),
        Some(SubView::Flatten(FlattenView::Tree)),
    );
    assert_eq!(
        SubView::from_slug(StageKind::Events, "Tree"),
        Some(SubView::Events(EventsView::Tree)),
    );

    // A slug from the wrong stage must not resolve — better a dead link than
    // one that navigates somewhere the author did not mean.
    assert!(SubView::from_slug(StageKind::Flatten, "MatchingAnim").is_none());
    assert!(SubView::from_slug(StageKind::Events, "IcPlan").is_none());
    // Stages with no sub-views reject every slug.
    assert!(SubView::from_slug(StageKind::Parse, "Tree").is_none());
    // And a malformed link is None rather than a partial navigation.
    assert!(parse_hrw_link("hrw://stage/Structural/NoSuchView").is_none());
}

/// **Every sub-view name the capture emits is addressable by a link, and vice
/// versa.** This is #42's design principle as an assertion: `hrw://` should
/// express any noun `focus.json` can describe, so the two directions share one
/// vocabulary. Without this test the two lists drift, and a lab would point at
/// a view whose capture name had been renamed.
#[test]
fn link_slugs_and_capture_names_are_the_same_vocabulary() {
    let cases: &[(StageKind, &[&str])] = &[
        (
            StageKind::Structural,
            &[
                structural_view_name(StructuralView::Summary),
                structural_view_name(StructuralView::SpyPlot),
                structural_view_name(StructuralView::Incidence),
                structural_view_name(StructuralView::MatchingAnim),
                structural_view_name(StructuralView::TarjanAnim),
                structural_view_name(StructuralView::TearingAnim),
                structural_view_name(StructuralView::Animate),
                structural_view_name(StructuralView::Tree),
            ],
        ),
        (
            StageKind::Flatten,
            &[
                flatten_view_name(FlattenView::Connections),
                flatten_view_name(FlattenView::Tree),
            ],
        ),
        (
            StageKind::Dae,
            &[
                dae_view_name(DaeView::Equations),
                dae_view_name(DaeView::SourceMap),
                dae_view_name(DaeView::Tree),
            ],
        ),
        (
            StageKind::Events,
            &[
                events_view_name(EventsView::Tree),
                events_view_name(EventsView::PreLowering),
            ],
        ),
        // Initialization was a fourth case until 2026-11-04. It is tree-only now, so
        // it emits no sub-view name at all.
    ];
    for (stage, names) in cases {
        for name in *names {
            assert!(
                SubView::from_slug(*stage, name).is_some(),
                "capture emits {name:?} for {stage:?} but no link can address it",
            );
        }
    }
}

/// Every `hrw://` link in every specimen `purpose.md` parses.
///
/// **Counts the files it checked and asserts the count is right.** Until
/// 2026-07-29 this looked for `narrative.md`, and when those were renamed to
/// `purpose.md` the `continue` swallowed every directory — the test passed by
/// checking nothing. A silent-skip test is worse than no test, so the count
/// is now part of the assertion.
#[test]
fn purpose_note_hrw_links_are_valid() {
    let notebook_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/specimen-notebook");
    let mut checked = 0usize;
    let mut notes = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&notebook_dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        let purpose = path.join("purpose.md");
        assert!(
            purpose.exists(),
            "every specimen dir needs a purpose.md: {}",
            path.display()
        );
        notes.insert(
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned(),
        );
        checked += 1;
        let text = std::fs::read_to_string(&purpose).unwrap();
        for link in extract_hrw_links(&text) {
            assert!(
                parse_hrw_link(&link).is_some(),
                "invalid hrw link in {}: {link}",
                purpose.display()
            );
        }
    }
    // Tied to the corpus rather than to a magic number. The literal `14` here
    // failed the moment four diagnostic specimens were added (2026-07-29) — it was
    // guarding the right property with the wrong constant, so it reported a
    // *correct* corpus as broken. Every `specimens/*.mo` must have a note, and
    // every note must belong to a specimen; both directions matter, because an
    // orphaned note is prose about a model that no longer exists.
    let specimen_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("specimens");
    let specimens: std::collections::BTreeSet<String> = std::fs::read_dir(&specimen_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();

    assert_eq!(
        notes,
        specimens,
        "every specimen needs a purpose note and every note needs a specimen; \
             missing notes: {:?}; orphaned notes: {:?}",
        specimens.difference(&notes).collect::<Vec<_>>(),
        notes.difference(&specimens).collect::<Vec<_>>(),
    );
    assert_eq!(checked, specimens.len());
}

#[test]
fn open_resets_all_specimen_state() {
    // `open` clears the specimen, which now removes `stages/simulation.json`.
    let _stages = crate::ui_tests::StageFiles::preserved();
    let mut app = App::test_default();
    // Populate fields with non-default values to detect missed resets.
    app.model = Some(String::from("OldModel"));
    app.sim_data = Some(crate::worker::SimData {
        times: vec![0.0],
        names: vec![],
        data: vec![],
        n_states: 0,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: vec![],
    });
    app.sim_error = Some("stale error".into());
    app.sim_running = true;
    app.def_index.insert(
        1,
        crate::worker::DefInfo {
            name: "x".into(),
            kind: crate::worker::DefKind::Definition,
            class_type: None,
            file_name: None,
            line: None,
        },
    );
    app.cached_equation_sheet = Some(crate::equation_sheet::EquationSheet {
        node_lines: std::collections::HashMap::new(),
        flat_node_lines: std::collections::HashMap::new(),
        groups: vec![],
        n_equations: 0,
        variables: vec![],
        n_states: 0,
        n_algebraics: 0,
        n_parameters: 0,
        n_constants: 0,
        n_discrete: 0,
        n_inputs: 0,
        n_outputs: 0,
        source_lines: vec![],
    });
    app.identifier_index = Some(crate::identifier_index::IdentifierIndex::default());
    app.find.name = Some("h".into());
    app.source.text = Some("old source".into());
    app.viewport.highlighted_eq_row = Some(0);
    app.viewport.highlighted_source_line = Some(0);
    app.nav.push(NavEntry {
        name: "x".into(),
        value: serde_json::Value::Null,
        def_index: BTreeMap::new(),
    });
    app.nav_loading = Some("y".into());
    app.nav_error = Some("z".into());
    app.pending_stage = Some(StageKind::Resolve);
    app.viewing_log = false;

    app.open(PathBuf::from("specimens/BouncingBall.mo"));

    assert!(app.compiling, "compiling should be true");
    assert!(app.model.is_none(), "model should be cleared");
    assert!(app.sim_data.is_none(), "sim_data should be cleared");
    assert!(app.sim_error.is_none(), "sim_error should be cleared");
    assert!(!app.sim_running, "sim_running should be false");
    assert!(app.def_index.is_empty(), "def_index should be cleared");
    assert!(
        app.cached_equation_sheet.is_none(),
        "cached_equation_sheet should be cleared"
    );
    assert!(
        app.identifier_index.is_none(),
        "identifier_index should be cleared"
    );
    assert!(
        app.find.name.is_none(),
        "tracked_identifier should be cleared"
    );
    assert!(app.source.text.is_none(), "cached_source should be cleared");
    assert!(
        app.viewport.highlighted_eq_row.is_none(),
        "highlighted_eq_row should be cleared"
    );
    assert!(
        app.viewport.highlighted_source_line.is_none(),
        "highlighted_source_line should be cleared"
    );
    assert!(app.nav.is_empty(), "nav should be cleared");
    assert!(app.nav_loading.is_none(), "nav_loading should be cleared");
    assert!(app.nav_error.is_none(), "nav_error should be cleared");
    assert!(
        app.pending_stage.is_none(),
        "pending_stage should be cleared"
    );
    assert!(app.viewing_log, "viewing_log should be true");
}

/// **The snapshot names the sub-tab, not just the stage.**
///
/// `stage_tab` said `Flatten` and stopped there, so Claude could not tell the
/// equation sheet from the source map from the connections replay — the gap that had
/// Doug about to transcribe a pane by hand on 2026-08-13.
#[test]
fn the_diagnostic_snapshot_names_the_sub_view() {
    let mut app = App::test_default();
    app.test_set_session_state("RcCircuit.mo", "RcCircuit", StageKind::Flatten);

    app.viewport.flatten = FlattenView::Tree;
    assert_eq!(app.diagnostic_snapshot()["sub_view"], "Tree");

    app.viewport.flatten = FlattenView::Connections;
    assert_eq!(app.diagnostic_snapshot()["sub_view"], "Connections");

    // A tree-only stage has no sub-tab, and must say so rather than invent one.
    app.stage = StageKind::Parse;
    assert!(
        app.diagnostic_snapshot()["sub_view"].is_null(),
        "a stage with one view reports null, not a fabricated name",
    );
}

/// **Leaving a published view removes the file; it never leaves the old one.**
///
/// A `view.json` describing a pane the reader has left is indistinguishable from a
/// current one by content alone, and Claude would answer confidently about the wrong
/// pane. That is the failure this whole file's rules exist to prevent, so the empty
/// case is the one worth a test.
///
/// **Touches the real bridge path**, as the `focus.json` tests already do — the
/// directory is a compile-time constant. It restores the file's absence afterwards.
#[test]
fn leaving_a_published_view_removes_the_file() {
    let mut app = App::test_default();
    app.test_set_session_state("RcCircuit.mo", "RcCircuit", StageKind::Dae);
    app.viewport.dae = DaeView::Equations;
    app.cached_equation_sheet = Some(equation_sheet::EquationSheet {
        n_equations: 1,
        ..equation_sheet::EquationSheet::default()
    });

    app.publish_current_view();
    let path = std::path::Path::new(bridge::VIEW_FILE);
    assert!(path.exists(), "the equation sheet must be published");
    let text = std::fs::read_to_string(path).expect("read view.json");
    assert!(
        text.contains("Dae/EquationSheet"),
        "the file must name the pane it describes, got: {text}",
    );

    // Move to a stage with no publisher.
    app.stage = StageKind::Parse;
    app.publish_current_view();
    assert!(
        !path.exists(),
        "a view with no publisher must remove the file, not leave the previous \
             pane's content behind",
    );
}

/// The publish is skipped when nothing moved, so the file is not rewritten per frame.
#[test]
fn republishing_the_same_view_is_a_no_op() {
    let mut app = App::test_default();
    app.test_set_session_state("RcCircuit.mo", "RcCircuit", StageKind::Parse);

    app.publish_current_view();
    let first = app.viewport.last_published_view.clone();
    assert_eq!(first.as_deref(), Some("Parse"));

    // A second call with nothing changed must return before touching the disk.
    app.publish_current_view();
    assert_eq!(app.viewport.last_published_view, first);
}

/// **`view_published` names a view only when `view.json` was written for it.**
///
/// Logged 2026-09-04 and fixed in the 2026-11-07 sweep. `last_published_view` is a
/// dedup key, so it must hold the key even when the pane has no publisher, or the
/// file would be removed again every frame. The snapshot reported that key as
/// `view_published`, so `session.json` claimed `view_published: "Parse"` while
/// `view.json` did not exist. The key and the claim are now two fields.
#[test]
fn view_published_is_null_when_no_file_was_written() {
    let mut app = App::test_default();
    app.test_set_session_state("RcCircuit.mo", "RcCircuit", StageKind::Parse);

    app.publish_current_view();
    assert_eq!(
        app.viewport.last_published_view.as_deref(),
        Some("Parse"),
        "the dedup key is still recorded, so the no-op path keeps working",
    );
    assert!(
        !std::path::Path::new(bridge::VIEW_FILE).exists(),
        "Parse has no publisher, so no view.json",
    );
    assert!(
        app.diagnostic_snapshot()["view_published"].is_null(),
        "and session.json must not claim one was published: {}",
        app.diagnostic_snapshot()["view_published"],
    );
}

#[cfg(test)]
mod tests_incidence_row_link {
    use super::*;

    /// **`hrw://stage/<Stage>/Incidence/equation/<n>` marks the row.**
    ///
    /// # Why this verb was extended rather than a new one added
    ///
    /// `equation` reached only the canvas views, where it aims a camera. The Incidence
    /// view's rows *are* equations and nothing could link to one — so a lab could open
    /// the matrix and then had to describe the row in prose. On `Drivetrain`'s 97 rows
    /// that is the difference between pointing and gesturing, and the index-reduction
    /// lab hit it: it hand-copied a five-row table the pane already draws.
    ///
    /// **A separate `row` verb would put two words on one job.** The lab template's own
    /// rule 2 forbids exactly that, and "point at equation N" is what both views are
    /// being asked for — the canvas moves a camera, the matrix marks a row.
    #[test]
    fn an_equation_link_marks_the_incidence_row() {
        let mut app = App::test_default();
        // **A stage link is refused with no model loaded** — the guard behind Doug's
        // "no specimen loaded" report on 2026-08-16. Without this the test asserts
        // against a dispatch that never ran.
        app.test_set_session_state(
            "/x/RcCircuit.mo",
            "RcCircuit",
            crate::worker::StageKind::Structural,
        );
        assert!(
            app.viewport.highlighted_eq_row.is_none(),
            "precondition: nothing is marked before the link is dispatched",
        );

        let link = parse_hrw_link("hrw://stage/Structural/Incidence/equation/4")
            .expect("the link form must parse");
        app.dispatch_hrw_link(link);

        assert_eq!(
            app.viewport.highlighted_eq_row,
            Some(4),
            "the row a lab points at must be marked; without this the link opens the \
             matrix and says nothing about which row it meant",
        );
        assert_eq!(app.stage, crate::worker::StageKind::Structural);
    }

    /// **The canvas aim still happens, so the verb did not change meaning for the views
    /// that already used it.**
    ///
    /// Extending a verb is only safe if the old consumers keep working; a test that
    /// checked the new behaviour alone would pass while `matching.md`'s camera links
    /// silently stopped aiming.
    #[test]
    fn extending_the_verb_did_not_break_the_camera_aim() {
        let mut app = App::test_default();
        app.test_set_session_state(
            "/x/RcCircuit.mo",
            "RcCircuit",
            crate::worker::StageKind::Structural,
        );
        let link = parse_hrw_link("hrw://stage/Structural/TarjanAnim/equation/2")
            .expect("the canvas form must parse");
        app.dispatch_hrw_link(link);

        assert_eq!(
            app.aim_at_equation,
            Some(2),
            "the deferred camera aim must still be set \u{2014} the canvas views have \
             used this verb since before the Incidence view had any link at all",
        );
    }
}

#[cfg(test)]
mod tests_lab_in_diagnostics {
    use super::*;

    /// **The diagnostic capture names the lab that is open.**
    ///
    /// Doug, 2026-08-19: *"I'd like to enjoy the convenience of deixis when asking
    /// questions about statements which you've made in labs. Currently, it seems that
    /// I have to copy / paste those lab statements."*
    ///
    /// The capture reported `ui_mode: "Lab"` and nothing else about the lab, so
    /// **which document he was reading was unrecoverable** — and pasting was the only
    /// way to ask a question about it. With the name published, *"the Newton paragraph"*
    /// resolves, because the labs are on disk and can be read once the document is
    /// known.
    ///
    /// **Absence stays distinguishable from silence**, which is why the null case is
    /// asserted too: no lab open must read as `null`, not as a missing key that could
    /// equally mean the field was never written.
    #[test]
    fn the_capture_names_the_open_lab() {
        let mut app = App::test_default();

        let none_open = app.diagnostic_snapshot();
        assert_eq!(
            none_open.get("lab"),
            Some(&serde_json::Value::Null),
            "with no lab open the key must be present and null \u{2014} a missing key \
             cannot be told apart from a field that was never published",
        );

        assert!(
            app.test_select_fixture_lab("index-reduction"),
            "the fixture must be readable, or nothing below is testing a selection",
        );

        let open = app.diagnostic_snapshot();
        let name = open
            .get("lab")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            name.contains("index-reduction"),
            "the capture must name the open lab so a question about it can be answered \
             without pasting; got {name:?}",
        );
    }
}

#[cfg(test)]
mod tests_lab_back {
    use super::*;

    /// **Back returns to the lab a link came from, at the offset it was left at.**
    ///
    /// Doug, 2026-08-19: *"while in the index reduction lab, I can click a link to
    /// navigate to the blt-ordering lab, but then I cannot navigate back."* Authored
    /// back-links solved the hub case in August and cannot solve this one: the
    /// hub-to-lab edge has a canonical parent, cross-references do not.
    #[test]
    fn back_returns_to_the_previous_lab_where_it_was_left() {
        let mut app = App::test_default();
        assert!(app.test_select_fixture_lab("index-reduction"));

        // Stand in for having read part way down before following a link.
        app.lab.current_scroll_y = 812.0;
        assert!(app.test_select_fixture_lab("blt-ordering"));
        assert_eq!(
            app.lab.history.len(),
            1,
            "following a link must record where it came from, or Back has nothing to pop",
        );

        app.lab_back();

        let back_on = app
            .lab
            .selected
            .as_ref()
            .and_then(|LabSource::Fixture(p)| p.file_stem().and_then(|n| n.to_str()))
            .unwrap_or_default()
            .to_owned();
        assert_eq!(back_on, "index-reduction");
        assert_eq!(
            app.lab.restore_scroll_y,
            Some(812.0),
            "and to the place in it the reader had reached \u{2014} landing at the top of \
             a document you were halfway down is most of the friction, not a detail",
        );
        assert!(
            app.lab.history.is_empty(),
            "the entry is consumed, not reusable"
        );
    }

    /// **Back does not record its own navigation.**
    ///
    /// The classic history bug named in `ideas.md` #78: a Back that pushes the lab it is
    /// leaving ping-pongs between two documents, and nothing further up the stack is ever
    /// reachable.
    #[test]
    fn back_does_not_push_what_it_is_leaving() {
        let mut app = App::test_default();
        assert!(app.test_select_fixture_lab("index-reduction"));
        assert!(app.test_select_fixture_lab("blt-ordering"));
        app.lab_back();

        assert!(
            app.lab.history.is_empty(),
            "a stack that grows when you go back is one you can never reach the bottom of",
        );
        // And Back with nothing to return to is a no-op rather than a panic.
        app.lab_back();
        assert!(app.lab.history.is_empty());
    }

    /// **Re-selecting the lab already open records nothing**, or the stack fills with
    /// entries that go nowhere and Back looks enabled while doing nothing visible.
    #[test]
    fn reselecting_the_open_lab_does_not_grow_the_history() {
        let mut app = App::test_default();
        assert!(app.test_select_fixture_lab("index-reduction"));
        assert!(app.test_select_fixture_lab("index-reduction"));
        assert!(app.lab.history.is_empty());
    }
}

/// **A `▶ Look` link to the specimen already loaded must switch, not recompile.**
///
/// Doug, 2026-08-22: *"the Look links always seem to compile specimens, even if those
/// specimens are already loaded and compiled."* Walking one lab paid a full compile
/// per stop, because every stop's Look link names the same specimen.
///
/// The rule is not new — the left panel's `ModelListNav::Select` arm has always
/// skipped the recompile, and `ModelListNav::Reload` exists for when you *want* one.
/// `LoadAndSwitch` was simply the arm that never got the guard.
#[cfg(test)]
mod tests_look_link_reuses_the_loaded_compile {
    use super::*;

    #[test]
    fn a_look_link_to_the_loaded_specimen_switches_without_recompiling() {
        let mut app = App::test_default();
        app.model_list.dir = DEFAULT_SPECIMEN_DIR.to_owned();
        app.model_list.rescan();
        let path = app
            .find_specimen("RcCircuit")
            .expect("RcCircuit is a curated specimen");
        app.selected = Some(path);
        app.compiling = false;
        app.stage = StageKind::Parse;

        app.dispatch_hrw_link(HrwLink::LoadAndSwitch(
            "RcCircuit".to_owned(),
            StageKind::Flatten,
            None,
        ));

        assert!(
            !app.compiling,
            "a Look link to the specimen already loaded started a compile",
        );
        assert_eq!(
            app.stage,
            StageKind::Flatten,
            "and it must still switch the stage, or the link does nothing",
        );
        assert!(
            app.pending_stage.is_none(),
            "no compile is coming, so a deferred stage would fire on the NEXT one",
        );
    }

    /// The complement, and what keeps the test above from passing vacuously: a link to
    /// a **different** specimen still compiles, and defers the stage until it lands.
    #[test]
    fn a_look_link_to_a_different_specimen_still_compiles() {
        let mut app = App::test_default();
        app.model_list.dir = DEFAULT_SPECIMEN_DIR.to_owned();
        app.model_list.rescan();
        let other = app
            .find_specimen("BouncingBall")
            .expect("BouncingBall is a curated specimen");
        app.selected = Some(other);
        app.compiling = false;

        app.dispatch_hrw_link(HrwLink::LoadAndSwitch(
            "RcCircuit".to_owned(),
            StageKind::Flatten,
            None,
        ));

        assert!(
            app.compiling,
            "a Look link to a different specimen must still compile it",
        );
        assert_eq!(
            app.pending_stage,
            Some(StageKind::Flatten),
            "and the stage must wait for the compile rather than showing an empty one",
        );
    }
}

/// **A pane selection is not a lab passage, and the emitted context must not say it is.**
///
/// # The capture this was written for
///
/// Doug selected `flow sum equation: src.p.i + R.p.i = 0` in the Connections pane on
/// 2026-09-22, with `connect-expansion` open, and pressed 🎯. The string is generated by
/// `connection_anim` and appears in no lab; `focus.json` nevertheless carried
/// `file: hrw/docs/fixture-labs/connect-expansion.md` and told Claude to locate it there.
/// **The copy and the Question Bar were both correct** — Doug confirmed the bar named
/// exactly what he had selected — so the defect was only ever the attribution, which is
/// why the fix is a checked flag rather than a new capture shape.
///
/// # Why the normalisation is the load-bearing half
///
/// egui returns what the pane *displays*, so a genuine passage arrives with its markdown
/// gone. A raw `contains` against the source would call almost every real passage foreign
/// and fire this warning constantly — the failure mode that would have made the fix worse
/// than the defect. Both arms are asserted here for that reason, the positive one using a
/// sentence whose source is thick with markup.
#[test]
fn a_pane_selection_is_not_mistaken_for_lab_prose() {
    let source = "# Flatten — what `connect` actually means

**A connector is a bundle of variables that two components meet at.** `RcCircuit` wires four
components together and never names a variable; it names `src.p`, `R.p`, `C.n` — see
[`expand_connector_connection`](hrw://src/crates/rumoca-phase-flatten/src/connections/mod.rs#expand_connector_connection).
";

    // Rendered prose: bold gone, backticks gone, link shown as its text, lines rewrapped.
    assert!(
        App::passage_is_in_lab(
            "A connector is a bundle of variables that two components meet at. RcCircuit wires \
             four components together",
            Some(source),
        ),
        "a real passage arrives with its markup stripped and its lines rewrapped; if that \
         reads as foreign, every capture would carry the warning and the warning would stop \
         meaning anything",
    );

    // The link's visible text survives; its target does not.
    assert!(
        App::passage_is_in_lab("see expand_connector_connection", Some(source)),
        "a link displays as its text, so that is what a selection across one returns",
    );

    // The capture that prompted all of this.
    assert!(
        !App::passage_is_in_lab("flow sum equation: src.p.i + R.p.i = 0", Some(source)),
        "this is `connection_anim` output selected from a pane, and calling it prose sends \
         Claude to edit a file that does not contain it",
    );

    // No lab loaded is not evidence of foreignness.
    assert!(
        App::passage_is_in_lab("anything at all", None),
        "with nothing to compare against, claiming the text is foreign would itself be a \
         false statement",
    );
}

/// **STEP 0 of `docs/pointing-plan.md`: the assumption the whole design rests on.**
///
/// A right-click *on* selected text must leave the selection alive, and a `Copy` pushed while
/// the context menu is opening must yield that text.
///
/// # Why this is a test and not a comment
///
/// The 🎯 button exists in its awkward form — acting at mouse-DOWN, with a three-frame wait and
/// a *"a cursor position is not a selection"* timeout — **because an assumption about egui's
/// selection lifetime turned out false once already**, and cost an evening that looked like a
/// click-detection problem. The plan replaces that button with a right-click, on the strength of
/// three facts read out of egui 0.35's source. Reading is not running.
///
/// The facts, and what each assertion below pins:
///
/// 1. `label_text_selection.rs` clears a selection when
///    `any_pressed() && !any_hovered` — so a press **while a label is hovered** spares it. The
///    button's press lands on the transport bar, which is why it destroys what it acts on; a
///    right-click lands on the label.
/// 2. `Popup::context_menu` opens on `secondary_clicked()`, which is mouse-UP, so nothing is
///    pressed between the right-click and the menu appearing.
/// 3. egui never exposes the selected text, so the copy round-trip stays — and it must be
///    triggered while the selection is still alive.
///
/// If this fails at an egui bump, `docs/pointing-plan.md` changes rather than being rescheduled.
#[test]
fn a_right_click_on_a_selection_keeps_it_alive_and_copy_yields_the_text() {
    use std::sync::{Arc, Mutex};

    const TEXT: &str = "flow sum equation";

    let ctx = egui::Context::default();
    let sink: super::CopySink = Arc::new(Mutex::new(None));
    ctx.add_plugin(super::CopyCatcher(sink.clone()));

    let rect: Arc<Mutex<Option<egui::Rect>>> = Arc::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));

    let run = |events: Vec<egui::Event>| {
        let rect = rect.clone();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            let r = ui.label(TEXT);
            *rect.lock().expect("rect") = Some(r.rect);
        });
    };

    let modifiers = egui::Modifiers::default();
    let selected = || {
        ctx.plugin::<egui::text_selection::LabelSelectionState>()
            .lock()
            .has_selection()
    };

    // One pass to lay the label out, so the drag below has a rect to aim at.
    run(vec![]);
    let label = rect.lock().expect("rect").expect("the label was laid out");

    // Drag across the text: press at the left edge, move to the right edge, release.
    let left = egui::pos2(label.left() + 1.0, label.center().y);
    let right = egui::pos2(label.right() - 1.0, label.center().y);
    run(vec![
        egui::Event::PointerMoved(left),
        egui::Event::PointerButton {
            pos: left,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        },
    ]);
    run(vec![egui::Event::PointerMoved(right)]);
    run(vec![egui::Event::PointerButton {
        pos: right,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    }]);

    assert!(
        selected(),
        "the drag did not select anything, so nothing below is testing what it claims",
    );

    // **The claim.** A secondary press, on the label, with the selection live.
    run(vec![egui::Event::PointerButton {
        pos: right,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers,
    }]);
    assert!(
        selected(),
        "a right-click ON the selection must not clear it -- this is the whole reason the \
         plan can replace a mouse-DOWN button with a context menu",
    );

    // Mouse-up is when `Popup::context_menu` opens, and the grab happens then.
    run(vec![egui::Event::PointerButton {
        pos: right,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers,
    }]);
    assert!(
        selected(),
        "releasing the right button must not clear it either; the menu is open at this point",
    );

    run(vec![egui::Event::Copy]);
    let copied = sink.lock().expect("sink").take();
    assert_eq!(
        copied.as_deref(),
        Some(TEXT),
        "a Copy pushed while the menu is open must hand back the selected text -- egui \
         exposes no other way to read it",
    );

    // **THIS HARNESS DOES NOT REPRODUCE THE RIGHT-CLICK COLLAPSE, AND THE ASSERTION ABOVE IS
    // THEREFORE NOT EVIDENCE THAT THE GESTURE WORKS.** In the real app a secondary press on a
    // hovered selectable label runs `TextCursorState::pointer_interaction`, whose condition is
    // `response.hovered() && any_pressed()` — **any** button — and which sets the range to
    // `CCursorRange::one(cursor_at_pointer)`. The selection collapses to a caret before
    // `got_copy_event` is reached, 13 lines later in the same function. Doug's third attempt
    // recorded `point-copy-landed | 1 chars`, which is that caret.
    //
    // Here the copy comes back whole, so the synthetic response is not reporting itself
    // hovered the way a real one does. Kept as a pin on the parts that ARE faithful — the
    // selection surviving a press, and the copy round trip — with this note so the test is
    // never again read as clearance for the gesture itself.
    assert_eq!(
        copied.as_deref(),
        Some(TEXT),
        "if this ever starts returning one character, the harness has become faithful to the \
         collapse and this note should be replaced by a real assertion about it",
    );

    // **The negative control, and without it the assertions above prove nothing.** If a
    // synthetic context simply never cleared a selection, every check so far would pass
    // for the wrong reason. This is the button's own failure reproduced: a press with no
    // label under the pointer.
    let away = egui::pos2(screen.right() - 10.0, screen.bottom() - 10.0);
    run(vec![
        egui::Event::PointerMoved(away),
        egui::Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        },
    ]);
    assert!(
        !selected(),
        "a press with no label hovered MUST clear the selection -- if it does not, this \
         harness cannot tell a surviving selection from one that was never at risk, and \
         the right-click assertions above are vacuous",
    );
}

/// **A `Copy` pushed after a label has drawn is seen by nothing.**
///
/// # The bug this pins
///
/// egui collects a label selection *inside* `label_text_selection`, as each label is painted:
/// `got_copy_event` reads `input.events` at that moment. So the event has to be in the queue
/// **before** the text draws, and an event pushed later in the same frame is simply dropped when
/// the frame's events are replaced.
///
/// The 🎯 button never hit this, by accident of layout: it lives in the transport bar, which is
/// drawn *above* the prose, so its push landed in time. The right-click path handles its event
/// after the panel that contains it — and on 2026-09-22 Doug selected text in an answer,
/// right-clicked, got the correct menu, chose *"Point at selection"*, and **nothing happened**.
/// The action trail showed `point-menu-opened` and no point, which is what localised it.
///
/// `App` now defers the push to the top of the next frame (`frame_ui`), where nothing has drawn.
/// This test is the reason that comment can be trusted rather than believed.
#[test]
fn a_copy_pushed_after_the_label_draws_is_lost() {
    use std::sync::{Arc, Mutex};

    const TEXT: &str = "the constraint row is empty";

    let ctx = egui::Context::default();
    let sink: super::CopySink = Arc::new(Mutex::new(None));
    ctx.add_plugin(super::CopyCatcher(sink.clone()));

    let rect: Arc<Mutex<Option<egui::Rect>>> = Arc::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));

    // `push_after` reproduces the defect: the event is queued once the text has painted.
    let run = |events: Vec<egui::Event>, push_after: bool| {
        let rect = rect.clone();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            let r = ui.label(TEXT);
            *rect.lock().expect("rect") = Some(r.rect);
            if push_after {
                ui.ctx().input_mut(|i| i.events.push(egui::Event::Copy));
            }
        });
    };

    let modifiers = egui::Modifiers::default();
    run(vec![], false);
    let label = rect.lock().expect("rect").expect("laid out");
    let left = egui::pos2(label.left() + 1.0, label.center().y);
    let right = egui::pos2(label.right() - 1.0, label.center().y);
    run(
        vec![
            egui::Event::PointerMoved(left),
            egui::Event::PointerButton {
                pos: left,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
        ],
        false,
    );
    run(vec![egui::Event::PointerMoved(right)], false);
    run(
        vec![egui::Event::PointerButton {
            pos: right,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        }],
        false,
    );
    assert!(
        ctx.plugin::<egui::text_selection::LabelSelectionState>()
            .lock()
            .has_selection(),
        "nothing is selected, so neither half of this test means anything",
    );

    // The defect: queued too late to be read.
    run(vec![], true);
    assert!(
        sink.lock().expect("sink").take().is_none(),
        "a Copy pushed after the label painted must yield nothing -- if egui ever starts \
         honouring it, the deferral in frame_ui is no longer load-bearing and its comment is \
         wrong",
    );

    // The fix: queued before anything draws, which is what `frame_ui` now does.
    run(vec![egui::Event::Copy], false);
    assert_eq!(
        sink.lock().expect("sink").take().as_deref(),
        Some(TEXT),
        "a Copy present before the label paints is the only kind egui acts on",
    );
}

/// **A finished drag-selection copies; a plain click does not.**
///
/// # Why this exists
///
/// `frame_ui` captures the selected text at the end of the drag that produced it, because a
/// right-click destroys the selection before anything can read it (egui E2 in
/// `docs/upstream-issues.md`). Everything therefore depends on telling a drag from a click on
/// the release frame — and the first attempt at that never fired once.
///
/// It compared `press_origin()` with `interact_pos()`. egui sets `press_origin` to `None`
/// **while processing the release event**, so by the time `frame_ui` reads it, it is always
/// gone: the capture never happened, the menu item stayed greyed out, and Doug reported it on
/// his fifth run of the same gesture. egui computes `click` from that origin immediately
/// before clearing it, so `button_clicked` is the surviving form of the answer.
///
/// Both halves are asserted. If only the drag were checked, a predicate that fired on *every*
/// release would pass — and would write the clipboard on every click in a pane, which is the
/// cost Doug accepted a bounded version of.
#[test]
fn a_finished_drag_copies_and_a_plain_click_does_not() {
    use std::sync::{Arc, Mutex};

    const TEXT: &str = "a constraint mentions none of the unknowns";

    let ctx = egui::Context::default();
    let sink: super::CopySink = Arc::new(Mutex::new(None));
    ctx.add_plugin(super::CopyCatcher(sink.clone()));

    let rect: Arc<Mutex<Option<egui::Rect>>> = Arc::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));

    // Mirrors `frame_ui`: decide at the top of the frame, push the copy before anything draws.
    let run = |events: Vec<egui::Event>| -> bool {
        let rect = rect.clone();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let mut fired = false;
        let _ = ctx.run_ui(input, |ui| {
            let finished = ui.input(|i| {
                let released = i.pointer.button_released(egui::PointerButton::Primary);
                let was_drag = released && !i.pointer.button_clicked(egui::PointerButton::Primary);
                was_drag
                    || i.pointer
                        .button_double_clicked(egui::PointerButton::Primary)
            });
            if finished {
                fired = true;
                ui.ctx().input_mut(|i| i.events.push(egui::Event::Copy));
            }
            let r = ui.label(TEXT);
            *rect.lock().expect("rect") = Some(r.rect);
        });
        fired
    };

    let modifiers = egui::Modifiers::default();
    let press = |pos| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers,
    };
    let release = |pos| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    };

    run(vec![]);
    let label = rect.lock().expect("rect").expect("laid out");
    let left = egui::pos2(label.left() + 1.0, label.center().y);
    let right = egui::pos2(label.right() - 1.0, label.center().y);

    // A click: press and release at one point, no movement.
    run(vec![egui::Event::PointerMoved(left), press(left)]);
    assert!(
        !run(vec![release(left)]),
        "a plain click must not copy -- placing a caret is not selecting, and copying here \
         would overwrite the clipboard on every click in a pane",
    );
    assert!(
        sink.lock().expect("sink").take().is_none(),
        "and nothing may reach the sink from it",
    );

    // A drag: press, move, release.
    run(vec![egui::Event::PointerMoved(left), press(left)]);
    run(vec![egui::Event::PointerMoved(right)]);

    assert!(
        run(vec![release(right)]),
        "a finished drag must copy -- this is the only moment the selection can still be read, \
         and the predicate that missed it left the menu item greyed out",
    );
    assert_eq!(
        sink.lock().expect("sink").take().as_deref(),
        Some(TEXT),
        "and the text it yields must be the selection, not a caret",
    );
}

/// **On the release frame, the press origin is already gone.**
///
/// This is the whole cause of the capture never firing. `frame_ui`'s first attempt at telling a
/// drag from a click compared `press_origin()` with `interact_pos()`; egui clears `press_origin`
/// *while processing the release event*, so the comparison had nothing to work with and the
/// menu item stayed greyed out through a fifth run of Doug's gesture.
///
/// Pinned separately from `a_finished_drag_copies_and_a_plain_click_does_not` because the probe
/// consumes the release it inspects, and doing that mid-sequence silently broke the drag the
/// other test depends on. **If egui ever keeps the origin, this fails** and the comment
/// explaining the current predicate stops being the reason for it.
#[test]
fn a_release_arrives_without_its_press_origin() {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));
    let modifiers = egui::Modifiers::default();
    let at = egui::pos2(40.0, 20.0);
    let away = egui::pos2(300.0, 20.0);

    let run = |events: Vec<egui::Event>, check: &dyn Fn(&mut egui::Ui)| {
        let _ = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| check(ui),
        );
    };

    let nothing = |_: &mut egui::Ui| {};
    run(
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
        ],
        &nothing,
    );
    run(vec![egui::Event::PointerMoved(away)], &nothing);
    run(
        vec![egui::Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        }],
        &|ui| {
            assert!(
                ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary)),
                "the release itself must be visible, or this test proves nothing",
            );
            assert!(
                ui.input(|i| i.pointer.press_origin().is_none()),
                "and its press origin must be gone -- this is why a predicate built on \
                 press_origin() never fired, and why button_clicked is used instead",
            );
        },
    );
}

/// **A press that lands in an open menu is still seen as a press, and the menu is still open.**
///
/// # The bug
///
/// `frame_ui` drops the held text on a primary press, because a press on text either starts a
/// new selection or places a caret. **Clicking *"Point at selection"* is also a primary press.**
/// So the held text was dropped at the top of the very frame that was about to use it: the menu
/// item re-rendered disabled, its `clicked()` never fired, and the trail showed
/// `point-menu-opened` with nothing after it — Doug's sixth run of the same gesture.
///
/// The fix skips invalidation while `Context::any_popup_open()`, which rests on one fact that
/// could easily have gone the other way: **the popup must still register as open on the frame
/// of the press**, not be closed by it. That is what this pins. If egui ever closes a popup at
/// press rather than at the item's `clicked()`, this fails and the guard silently stops working.
#[test]
fn a_press_inside_an_open_menu_leaves_the_menu_open() {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));
    let modifiers = egui::Modifiers::default();
    let anchor = egui::pos2(40.0, 20.0);

    // Opened on the first pass and left open; `None` afterwards means "no command", so the
    // popup keeps whatever memory says — the same shape `pointing::region` uses.
    let open_now = std::cell::Cell::new(true);
    let seen_open_before_show = std::cell::Cell::new(false);

    let run = |events: Vec<egui::Event>| {
        let _ = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                // **Read FIRST, which is the order `frame_ui` sees.** It runs at the top of
                // the frame, before any popup has drawn. Asserting this after `show` is what
                // made the first version of this test pass while the code it vouched for
                // never fired.
                seen_open_before_show.set(egui::Popup::is_any_open(ui.ctx()));

                let resp = ui.interact(
                    egui::Rect::from_min_size(anchor, egui::vec2(200.0, 40.0)),
                    ui.make_persistent_id("region-under-test"),
                    egui::Sense::hover(),
                );
                egui::Popup::menu(&resp)
                    .open_memory(
                        open_now
                            .replace(false)
                            .then_some(egui::SetOpenCommand::Bool(true)),
                    )
                    .show(|ui| {
                        let _ = ui.button("\u{1f3af} Point at selection");
                    });
            },
        );
    };

    // Frame 1 opens it; the command is applied during that frame, so it is only visible at the
    // top of frame 2 — which is where `frame_ui` looks.
    run(vec![]);
    run(vec![]);
    assert!(
        seen_open_before_show.get(),
        "the popup must read as open before it draws, or frame_ui cannot see it at all",
    );

    // A primary press with the pointer over the menu — what clicking the item is.
    let over_menu = egui::pos2(anchor.x + 20.0, anchor.y + 20.0);
    run(vec![
        egui::Event::PointerMoved(over_menu),
        egui::Event::PointerButton {
            pos: over_menu,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        },
    ]);
    assert!(
        seen_open_before_show.get(),
        "the menu must still read as open on the frame of the press -- frame_ui uses exactly \
         this to tell a click on a menu item from a press on text, and if it goes false here \
         the held text is dropped before the item can use it",
    );
}

/// **Every sub-view the app OFFERS on a stage is one a pane can fill.**
///
/// The complement of `every_lab_sub_view_link_is_available_for_its_specimen`, which asks
/// whether a *link* names a tab the app offers. Nothing asked the reverse, and **that is
/// how five of the eight tabs on the Index Reduction stage came to draw nothing** — the
/// re-modelled payload put its reports under `before`/`after` while the matrix panes
/// looked for a top-level `incidence`, and the tabs went on being offered.
///
/// Doug found that by asking what the rebase had cost. This is the check that would have
/// found it, and all five at once.
///
/// # What "a pane can fill it" means here, and what it does not
///
/// It means the data the pane parses is present: an incidence matrix for `Incidence`, BLT
/// blocks for `SpyPlot`, a search log for `Animate`, a report for `Summary`. **It is not a
/// claim about pixels** — `egui_kittest` cannot reach a painted cell, and `CLAUDE.md`'s
/// standing limit applies. A tab that is offered and whose data parses can still look
/// wrong, and only Doug can see that.
///
/// `Tree` is exempt: it renders the stage value whatever shape it has, so there is nothing
/// to parse and nothing that could be absent.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn every_offered_sub_view_has_something_to_draw() {
    // Holds the live stage files: this test moves a real `Compiled` bundle into an `App`,
    // and without this the suite overwrites `.hrw-bridge/stages/` with a synthetic one —
    // which is Doug's running session's state, not the test's.
    let _stages = crate::ui_tests::StageFiles::preserved();
    let mut checked = 0usize;
    let mut empty: Vec<String> = Vec::new();

    for name in [
        "Drivetrain",
        "CapacitorLoop",
        "CartesianPendulum",
        "SingleInertia",
    ] {
        // **The frames, not only the stages.** The three animations replay captured
        // records; the incidence matrix is only the backdrop they draw on. Asking
        // whether the backdrop parses, which is what this walk used to do for all
        // three, is a true measurement of the wrong unit — see the `fillable` arm.
        let crate::worker::FromWorker::Compiled {
            stages,
            matching_frames,
            tarjan_frames,
            tearing_frames,
            ..
        } = crate::worker::test_msl::compile_specimen_shared(name)
        else {
            panic!("expected Compiled for {name}");
        };

        for stage in [StageKind::Structural, StageKind::IndexReduction] {
            if stages.get(stage).value.is_none() {
                continue;
            }
            let mut app = App::test_default();
            app.stage = stage;
            app.stages = stages.clone();
            // The app's own frame gate reads these, so a probe without them would
            // report every animation unavailable and the walk would skip the three
            // views it most needs to check.
            app.frames.structural = crate::worker::StructuralFrames {
                matching: matching_frames.clone(),
                tarjan: tarjan_frames.clone(),
                tearing: tearing_frames.clone(),
            };

            let (after, before) = App::matrix_reports(&app.stages, stage);
            for view in StructuralView::ALL {
                if !app.structural_view_available(*view) {
                    continue;
                }
                checked += 1;
                let fillable = match view {
                    // Renders whatever the stage value is.
                    StructuralView::Tree => true,
                    StructuralView::Summary => {
                        crate::reduction_view::ReductionView::from_report(
                            stages.get(stage).value.as_ref().expect("checked above"),
                        )
                        .is_some()
                            || stage == StageKind::Structural
                    }
                    StructuralView::Animate => {
                        crate::reduction_anim::ReductionAnimation::from_report(
                            stages.get(stage).value.as_ref().expect("checked above"),
                        )
                        .is_some_and(|a| !a.is_empty())
                    }
                    StructuralView::Incidence => after
                        .and_then(crate::incidence_view::IncidenceMatrix::from_report)
                        .is_some(),
                    StructuralView::SpyPlot => {
                        after.and_then(crate::spyplot::Plot::from_report).is_some()
                    }
                    // **The frame-driven three, asked about their FRAMES.**
                    //
                    // This arm used to read `after.and_then(IncidenceMatrix::from_report)`
                    // — the matrix the animation draws *on*, not the records it replays.
                    // A true measurement of the wrong unit, and the capture suite
                    // photographed what it was missing on 2026-11-04:
                    // `SingleInertia / Structural / TearingAnim` is offered, carries a
                    // **>** promising a replay, and draws *"No tearing was recorded for
                    // this model. The compiler produced none, so there is nothing to
                    // replay."* The test agreed with the app because both were looking at
                    // the matrix.
                    //
                    // **And asked of the PANE'S OWN CONSTRUCTOR, not of the frame
                    // count.** `App::structural_view_available` gates on "is the
                    // capture non-empty", which is cheap enough to run every frame;
                    // these constructors additionally refuse frames that do not
                    // *address* this matrix — a count mismatch, or indices from the
                    // raw system against reduced rows. Checking the count here too
                    // would make this walk re-assert the app's own line and it could
                    // never fail; checking the constructor leaves exactly the gap the
                    // app cannot afford to check itself.
                    StructuralView::MatchingAnim => after
                        .and_then(crate::incidence_view::IncidenceMatrix::from_report)
                        .and_then(|m| {
                            crate::matching_anim::MatchingAnimation::from_captured_frames(
                                &m,
                                &matching_frames,
                            )
                        })
                        .is_some(),
                    StructuralView::TarjanAnim => after
                        .and_then(crate::incidence_view::IncidenceMatrix::from_report)
                        .and_then(|m| {
                            crate::tarjan_anim::TarjanAnimation::from_captured_frames(
                                &m,
                                &matching_frames,
                                &tarjan_frames,
                            )
                        })
                        .is_some(),
                    StructuralView::TearingAnim => after.is_some_and(|r| {
                        crate::tearing_anim::TearingAnimation::from_captured(r, &tearing_frames)
                            .is_some()
                    }),
                };
                if !fillable {
                    empty.push(format!(
                        "{name} / {stage:?} / {} \u{2014} offered, and the pane finds no \
                         data to draw",
                        structural_view_name(*view),
                    ));
                }
                let _ = before;
            }
        }
    }

    assert!(
        checked > 20,
        "only {checked} offered sub-views were examined across four specimens and two \
         stages, so the walk stopped looking",
    );
    assert!(
        empty.is_empty(),
        "{} sub-view(s) are offered with nothing to fill them \u{2014} a tab a reader can \
         click and that draws an empty pane trains them to read empty as normal:\n  {}",
        empty.len(),
        empty.join("\n  "),
    );
}

/// Build a real `App` around a real compile of `name`, for the pipeline-context tests.
///
/// Uses the shared compile and the app's own default, so what these tests read is what
/// the app reads. Nothing is reconstructed.
#[cfg(feature = "slow-tests")]
fn app_for(name: &str) -> App {
    // **Taken although this helper never drains the message into an `App`**, so
    // `bridge::write_stages` is not reached and Doug's eleven live stage files are not
    // at risk today. `a_test_injecting_a_compiled_message_preserves_the_stage_files` is
    // textual by design and cannot see that distinction — and the convention it enforces
    // is the right one to follow rather than argue with, because the day this helper
    // grows a `drain` is the day the guard would have mattered and nobody would re-read
    // this comment.
    let _stages = crate::ui_tests::StageFiles::preserved();
    let crate::worker::FromWorker::Compiled { stages, .. } =
        crate::worker::test_msl::compile_specimen_shared(name)
    else {
        panic!("expected Compiled for {name}");
    };
    let mut app = App::test_default();
    app.stages = stages;
    app
}

/// **A flagged stage the compiler was carried past is not a pipeline failure** — the
/// defect Doug widened the scope to fix, 2026-11-05.
///
/// # What was measured before this was written
///
/// `Drivetrain` was loaded in a running HRW, the Structural tab clicked, and the real
/// `.hrw-bridge/focus.json` read. It carried `pipeline_failure` naming Structural, whose
/// note began *"the FIRST stage that failed"* — **in the same object as
/// `downstream_not_reached: []`**, about a model whose committed trace records
/// `simulated: true` over 501 samples on 3 states. The section contradicted itself and
/// still asserted the failure.
///
/// That measurement is why this test exists rather than a narrower one: the entry in
/// `docs/tech-debt.md` had been written from a code read, and the plan said to confirm
/// the key was really there before changing anything.
///
/// # The three claims pinned here
///
/// 1. a flag the pipeline survived produces **no** failure,
/// 2. a stage that really stops it still does — `Flagged` does not decide this,
/// 3. a stage that ran and retained nothing is **not** listed as never reached.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles specimens; run with --features slow-tests"
)]
#[cfg(feature = "slow-tests")]
fn a_flagged_stage_the_pipeline_survived_is_not_a_failure() {
    // ---- 1. carried past: Structural is flagged, nothing stopped ----
    let app = app_for("Drivetrain");
    let (flags, failure) = app.pipeline_context();
    assert!(
        failure.is_none(),
        "Drivetrain simulates 501 samples; nothing stopped, so nothing may be reported \
         as the stage that stopped it. Got: {:?}",
        failure.map(|f| f.stage),
    );
    assert!(
        flags
            .iter()
            .any(|f| f.stage == StageKind::Structural.name()),
        "Structural is flagged singular and must still be reported, as a flag",
    );
    assert!(
        flags.iter().all(|f| !f.note.is_empty()),
        "a flag with no summary tells Claude only that something is wrong, which is the \
         shape that invites guessing",
    );

    // ---- 2. a real stop is still a failure, and `Flagged` did not decide it ----
    let app = app_for("DimensionMismatch");
    let (_, failure) = app.pipeline_context();
    let failure = failure.expect("DimensionMismatch stops: 7 stages never run");
    assert_eq!(
        failure.stage,
        StageKind::Typecheck.name(),
        "the stop is Typecheck -- whose outcome is Flagged, not Failed, which is exactly \
         why the outcome label cannot be the discriminator",
    );
    assert!(
        !failure.not_reached.is_empty(),
        "a stop must name what it stopped",
    );

    // ---- 3. ran-and-retained-nothing is not never-ran ----
    let app = app_for("CartesianPendulum");
    let (flags, failure) = app.pipeline_context();
    assert!(
        failure.is_none(),
        "CartesianPendulum simulates on 2 coordinates; it has no stop",
    );
    assert!(
        !flags.is_empty(),
        "its Structural stage is singular and that is worth reporting",
    );
    // Initialization produces no IR here and says why -- a claim about the model, not
    // about the pipeline. Reading `value.is_none()` listed it as never reached.
    assert!(
        !app.stages.get(StageKind::Initialization).says_not_reached(),
        "Initialization ran and reported that it had nothing to plan; if this ever \
         becomes true, the specimen changed and claim 3 below is measuring nothing",
    );
}

/// **A `Failed` final stage is a stop, although nothing comes after it to be "not
/// reached".** Found 2026-11-07, working the post-rebase sweep's open item 2.
///
/// `pipeline_context` decided "stop or flag" from the measured tail alone: a stage is
/// a stop when a later stage says it never ran. That is right for every stage but the
/// last. `IncompatibleConnect` and `TwiceDefined` read `OOOOOOFF.OX` — v0.10.0 **refuses
/// to lower a structurally singular system** — and Solve lowering is the final
/// compilation stage, so its tail is empty by construction and it was filed under
/// `pipeline_flags`. **That section tells Claude *"the compile CONTINUED … These are not
/// failures … Do not present one as a reason the model does not work"*** — about the
/// one stage that is exactly why these two models do not simulate.
///
/// The tail still decides a `Flagged` stage (`DimensionMismatch`'s Typecheck stops,
/// `Drivetrain`'s Structural does not). **A `Failed` stage needs no tail to be a stop**,
/// because `Outcome::Failed` already means *the stage produced no IR of its own and the
/// pipeline stopped here*, and at most one stage per compile may say it.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles specimens; run with --features slow-tests"
)]
#[cfg(feature = "slow-tests")]
fn a_failed_final_stage_is_a_stop_not_a_flag() {
    for name in ["IncompatibleConnect", "TwiceDefined"] {
        let app = app_for(name);
        // Non-vacuity: the claim is about a Failed final stage, so the specimen must
        // still have one. If Rumoca starts lowering these, this says so rather than
        // passing on a model that no longer exercises the case.
        assert_eq!(
            app.stages.get(StageKind::SolveLowering).outcome,
            crate::worker::Outcome::Failed,
            "{name}: Solve lowering is no longer Failed, so this test measures nothing",
        );
        let (flags, failure) = app.pipeline_context();
        let failure = failure.unwrap_or_else(|| {
            panic!("{name}: Solve lowering failed and the model cannot simulate; that is a stop")
        });
        assert_eq!(failure.stage, StageKind::SolveLowering.name(), "{name}");
        assert!(
            flags
                .iter()
                .all(|f| f.stage != StageKind::SolveLowering.name()),
            "{name}: the stop must not also be offered as a stage the compile continued past",
        );
        // Structural and Index reduction are flagged and the compile did run past them
        // -- to the stage that then refused. They stay flags.
        assert!(
            flags
                .iter()
                .any(|f| f.stage == StageKind::Structural.name()),
            "{name}: Structural is flagged singular and later stages ran",
        );

        // And at the artefact Claude is handed.
        let ask = app.base_ask(1, None, Focus::Stage);
        let doc = bridge::build_for_test(&ask);
        assert_eq!(
            doc["pipeline_failure"]["stage"],
            StageKind::SolveLowering.name(),
            "{name}: focus.json must name the stop",
        );
    }
}

/// **`DimensionMismatch` opens on its diagnosis** — the one corpus specimen whose
/// landing moved when `last_successful_stage` stopped reading `Flagged` as failed
/// (2026-11-07). Its Typecheck is `Flagged`, carries the instantiated overlay *and* the
/// error, and stops the pipeline; the tabs used to land on Instantiate, one short.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles specimens; run with --features slow-tests"
)]
#[cfg(feature = "slow-tests")]
fn a_flagged_stop_is_where_the_tabs_land() {
    let app = app_for("DimensionMismatch");
    assert_eq!(
        app.stages.get(StageKind::Typecheck).outcome,
        crate::worker::Outcome::Flagged,
        "the specimen changed; this test measures nothing until it is re-keyed",
    );
    assert_eq!(app.last_successful_stage(), StageKind::Typecheck);
}

/// **The emitted file says `pipeline_flags` and not `pipeline_failure`** for a compile
/// that was flagged and finished.
///
/// Separate from the test above because that one checks the *producer* and this one the
/// *document*, and the defect lived in the join between them: `failure_context` was
/// correct about there being something to report and wrong about what it was, and
/// `build` then wrapped it in a note asserting a stop. **A reporter is checked at the
/// artefact it emits**, which here is the JSON Claude is actually handed.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles specimens; run with --features slow-tests"
)]
#[cfg(feature = "slow-tests")]
fn the_emitted_capture_reports_a_flag_as_a_flag() {
    let app = app_for("Drivetrain");
    let ask = app.base_ask(1, None, Focus::Stage);
    let doc = bridge::build_for_test(&ask);

    assert!(
        doc.get("pipeline_failure").is_none(),
        "nothing stopped, so the file must not claim a stage stopped it: {}",
        doc["pipeline_failure"],
    );
    let flags = doc
        .get("pipeline_flags")
        .expect("a flagged stage must still be reported -- silence would hide the singular system");
    let stages = flags["stages"]
        .as_array()
        .expect("`stages` is a list so more than one flag can be carried");
    assert!(
        stages
            .iter()
            .any(|s| s["stage"] == serde_json::json!(StageKind::Structural.name())),
        "Structural is the flagged stage and must be named: {stages:?}",
    );
    assert!(
        stages
            .iter()
            .any(|s| s["error"]["unmatched_unknowns"].is_array()),
        "the diagnosis must survive the reframing -- the unmatched unknowns and their \
         source locations are the half of this section that was always correct",
    );
    let note = flags["note"].as_str().unwrap_or_default();
    assert!(
        note.contains("CONTINUED"),
        "the note is what carried the false claim, so it is what must say the compile \
         continued: {note:?}",
    );
}

/// **A window must not grow every frame.** Doug, 2026-11-05, smoke-testing the rebase:
/// *"When I open the settings dialog, it slowly expands to the right, beyond the right
/// edge of the screen."*
///
/// # Why this one IS testable, when layout usually is not
///
/// `CLAUDE.md` records that `egui_kittest` cannot judge layout — a clipped child is still
/// in the accessibility tree, so a widget can be correct in the tree and wrong on screen.
/// **That is a claim about pixels, and this is not one.** *"Slowly expands"* is a claim
/// about a **width over successive frames**, and an area's rect is in `egui::Memory`,
/// readable headlessly and exactly.
///
/// So this is the rule's own counter-case: *check whether every probe was aimed at the
/// same level before concluding something cannot be tested.* A wrong **negative** is the
/// error nobody catches, because acting on it means not looking.
///
/// # The mechanism it pins
///
/// An auto-sizing `egui::Window` whose content asks for `desired_width(f32::INFINITY)` is
/// a feedback loop: the field claims all available width, the window grows to fit its
/// content, which makes more width available next frame. It creeps by roughly the frame's
/// margin per repaint — **slowly**, and without bound, which is why it walks off the
/// screen rather than snapping to a wrong size. `About` never did this because it is
/// `.resizable(false)`.
#[test]
fn an_opened_window_settles_instead_of_growing_every_frame() {
    let mut app = App::test_default();
    app.show_settings = true;
    let mut h = crate::ui_tests::harness(app);

    // The window is found as "the one area that is not the viewport", not by an Id;
    // `the_one_floating_window` carries why, and is shared with the title-bar test.
    let width = |h: &egui_kittest::Harness<'static, App>| the_one_floating_window(h).width();

    // Two frames have already run inside `harness`. Let it settle further, then
    // measure across a span long enough that a per-frame creep is unmistakable.
    h.run_steps(5);
    let settled = width(&h);
    h.run_steps(30);
    let later = width(&h);

    assert!(
        later <= settled + 0.5,
        "the Settings window grew from {settled:.1} to {later:.1} over 30 frames -- it is \
         sizing itself from its own previous size. An auto-sizing window whose content \
         asks for `desired_width(f32::INFINITY)` claims all available width, which makes \
         the window wider, which makes more width available. Nothing bounds it, so it \
         walks off the right edge of the screen.",
    );

    // **The property Doug actually reported**: not "it grew" but "it went off the
    // screen". Asserted separately because a window could be bounded and still too wide,
    // and because this is the sentence a failure should print.
    let viewport = h.ctx.viewport_rect().width();
    assert!(
        later <= viewport,
        "the Settings window is {later:.1} wide in a {viewport:.1} viewport, so its right \
         edge is off the screen",
    );

    // Non-vacuity, two ways. A window that never laid out, or one measured at zero, would
    // satisfy both inequalities above while proving nothing; and one that had collapsed
    // to a sliver would "fix" the growth by breaking the dialog.
    assert!(
        (400.0..=viewport).contains(&settled),
        "expected a real, usable window to measure against -- roughly its configured 560 \
         wide -- and got {settled:.1}",
    );
}

/// **The one floating window on screen, found by elimination rather than by `Id`.**
///
/// `egui::Window::new(title)` keys its area on `Id::new(title.text())`, and
/// `Id::new("Settings")` does **not** reproduce it — measured, not assumed. Rather than
/// reverse-engineer `Atoms::text()` and bake the result in, this identifies the window
/// the way the situation already defines it: `harness` opens exactly one, and the only
/// other layer is the full-viewport background. Verified by running the harness with
/// `show_settings` false, which leaves exactly one area.
///
/// The `assert_eq!` makes that sound rather than lucky: if a tooltip or a second window
/// ever appears, the caller fails loudly instead of silently measuring the wrong one.
fn the_one_floating_window(h: &egui_kittest::Harness<'static, App>) -> egui::Rect {
    let viewport = h.ctx.viewport_rect();
    let mut found: Vec<egui::Rect> = h.ctx.memory(|m| {
        m.layer_ids()
            .filter_map(|l| m.area_rect(l.id))
            .filter(|r| r.size() != viewport.size())
            .collect()
    });
    assert_eq!(
        found.len(),
        1,
        "expected exactly one floating window to measure, found {}",
        found.len(),
    );
    found.pop().expect("length checked above")
}

/// **A window's title bar spans the window.** Doug, 2026-11-05, continuing the smoke
/// test: *"the "Settings" banner does not extend to the right edge of the settings
/// dialog. It should. Right now, the "X" to close the settings dialog is placed leftward
/// of the right edge of the settings dialog."*
///
/// # The mechanism, and it is the previous fix's own side effect
///
/// `egui::Window` lays its title bar out to `child_ui.available_width()` — the width the
/// inner `Resize` *claimed*, which `Window::max_width` caps. The window **frame** does
/// not follow that claim: for a window (`resizable(false)`, no stroke) `Resize::end`
/// advances by `last_content_size`, the body's **measured** width. So the two disagree
/// the moment the body is allowed to be wider than the claim — the banner stops at the
/// claim while the body sets the window's right edge.
///
/// `ui.set_max_width(SETTINGS_WIDTH)` did exactly that. egui subtracts the frame margin
/// from the `Resize`'s cap, because `Window`'s width is an *outer* measurement and
/// `Resize` sizes the inside; raising the body's own bound back to the outer width made
/// the body a frame margin wider than the title bar could ever be.
///
/// # What replaced it
///
/// `min_width == max_width` pins the claim, so there is no room for the body's measured
/// width to drift above it, and the body inherits the available width instead of being
/// told a larger one. **That also subsumes the growth fix** rather than weakening it:
/// the creep was `desired_size = desired.max(last_content_size)` ratcheting upward, and
/// a pinned width cannot ratchet.
///
/// # Why this is testable when layout usually is not
///
/// The same reason the growth test is: a rect, not a pixel. The close button carries
/// `WidgetInfo::labeled(Button, "Close window")`, so it is in the accessibility tree
/// with its layout rect, and the window's rect is in `egui::Memory`. Doug's sentence
/// names two edges and this compares them.
#[test]
fn an_opened_windows_title_bar_spans_the_window() {
    let mut app = App::test_default();
    app.show_settings = true;
    // **A realistic status line, because an empty one proves nothing.** This label
    // reports library paths and sits in a horizontal row, where a label does not wrap.
    // Left untruncated it widens the row past the window's pinned width, and the window
    // follows its content — so without this the test would pass on a blank string and
    // leave the truncation unexercised.
    app.library_status =
        "Loaded 1182 models from C:/Users/dougd/source/repos/rumoca/hrw/vendor/msl".to_owned();
    let mut h = crate::ui_tests::harness(app);
    h.run_steps(5);

    // The accessibility-tree queries live on a trait, not on `Harness` itself; `ui_tests`
    // imports it at module scope, and this module does not.
    use egui_kittest::kittest::Queryable as _;

    let window = the_one_floating_window(&h);
    let close = h
        .query_by_label("Close window")
        .expect("an `.open()` window paints a close button, and it is a tree node")
        .rect();

    // The window's frame has a margin and a stroke, so the X is not expected *at* the
    // edge — every egui window insets it. What Doug reported is a gap far larger than
    // that: with `set_max_width` the body was a full frame margin wider than the title
    // bar, stacking two insets instead of one. Allowing one frame margin of slack keeps
    // this a test of the disagreement rather than of egui's chrome.
    let slack = 12.0;
    let gap = window.max.x - close.max.x;
    assert!(
        gap <= slack,
        "the close button's right edge is {gap:.1}pt short of the window's \
         (X at {:.1}, window edge at {:.1}) -- the title bar laid itself out to the \
         width the `Resize` claimed while the window grew to the width the body \
         measured, so the banner stops short of the dialog it titles",
        close.max.x,
        window.max.x,
    );

    // **And the cause, stated directly rather than through its symptom.** The gap above
    // is what Doug can see; this is what produces it. The frame follows the body's
    // measured width while the title bar follows the width the window claimed, so any
    // row that measures wider than the available width reopens the gap — which is how
    // the first fix still failed by 38 pt after `set_max_width` was removed. A
    // right-to-left row and a truncated status label are what hold this line.
    assert!(
        (window.width() - super::SETTINGS_WIDTH).abs() <= 1.0,
        "the Settings window settled at {:.1}pt wide where {:.1} is pinned at both ends \
         -- so something inside it measured wider than the width it was given, and the \
         window grew to its content",
        window.width(),
        super::SETTINGS_WIDTH,
    );

    // **The ⟳ stays on the right, which is the half of the row fix the width cannot
    // see.** What actually bounds that row is the *order*: the button is allocated
    // before the field asks for `f32::INFINITY`, so `available_width` has already had it
    // subtracted. A plain `left_to_right` row with the button written first bounds it
    // just as well and **moves the button to the left of the path** — a silent
    // appearance change, and one the width assertion above passes. Measured: it does.
    let rescan = h
        .query_by_label("⟳")
        .expect("the rescan button is a tree node")
        .rect();
    assert!(
        window.max.x - rescan.max.x <= slack,
        "the rescan button's right edge is {:.1}pt short of the window's -- it has moved \
         off the right-hand margin, so the row is bounded by placing the button first in \
         a left-to-right layout rather than by `right_to_left`",
        window.max.x - rescan.max.x,
    );

    // Non-vacuity. A window that never laid out, or a close button measured at the
    // origin, would satisfy the inequalities above while proving nothing.
    assert!(
        window.width() > 400.0 && close.max.x > window.min.x + 400.0,
        "expected a real, usable window with its X near the right-hand end -- window \
         {:?}, close button {close:?}",
        window,
    );
}

/// **A one-line row takes one line's height.** Doug, 2026-11-05, on the fix above:
/// *"You fixed the horizontal layout problem in the settings dialog. But, you broke the
/// vertical layout. The specimens directory setting is now taking the entire vertical
/// space. The library directory setting is not even visible."*
///
/// # Why the width test could not see this
///
/// Every assertion in `an_opened_windows_title_bar_spans_the_window` is about an **x**
/// coordinate, so a row that swallowed the dialog vertically satisfied all of them. That
/// is this repository's most repeated mistake wearing new clothes — *a true measurement
/// of the wrong unit* — and it was made **by the fix for the previous instance of it.**
///
/// # The mechanism: `with_layout` is not `horizontal`
///
/// `Ui::horizontal` does not merely pick a left-to-right `Layout`. It calls
/// `allocate_ui_with_layout` with an explicit `initial_size` whose height is one
/// `interact_size.y` — egui's own comment: *"Assume there will be something interactive
/// on the horizontal layout"*. `Ui::with_layout` instead takes
/// `available_rect_before_wrap`, i.e. **all the remaining height**, and
/// `Layout::right_to_left(Align::Center)` then centres the row inside that. The row looks
/// right and consumes everything below it.
///
/// So reaching for `with_layout` to change a row's *direction* silently changes its
/// *extent*. `allocate_ui_with_layout` with `horizontal`'s own `initial_size` is the
/// direction change without the extent change.
///
/// # The assertion is a comparison, not a constant
///
/// *"Taking the entire vertical space"* could be pinned with a magic number of points,
/// which would then be wrong at a different zoom factor or font. Instead the two blocks
/// of the dialog are compared against each other: the specimen block is a heading plus
/// **one** line, and the library block is a heading plus a label plus a **four-row**
/// field plus a row of controls. The first must be the smaller of the two at any scale.
#[test]
fn a_settings_row_does_not_swallow_the_dialog() {
    let mut app = App::test_default();
    app.show_settings = true;
    let mut h = crate::ui_tests::harness(app);
    h.run_steps(5);

    use egui_kittest::kittest::Queryable as _;
    let at = |label: &str| {
        h.query_by_label(label)
            .unwrap_or_else(|| panic!("{label:?} should be a node in the Settings dialog"))
            .rect()
    };

    let specimen_heading = at("Specimen directory");
    let library_heading = at("Library source roots");
    let load = at("Load libraries");

    // Heading top to heading top: a heading, one line of field, and a separator.
    let specimen_block = library_heading.min.y - specimen_heading.min.y;
    // Heading top to the last control's bottom: a heading, a label, four rows, a row.
    let library_block = load.max.y - library_heading.min.y;

    assert!(
        specimen_block < library_block,
        "the specimen-directory block is {specimen_block:.1}pt tall and the library \
         block {library_block:.1}pt -- a heading plus ONE line cannot be taller than a \
         heading plus a four-row field, so the row has been allocated the dialog's whole \
         remaining height. `Ui::with_layout` does that; `Ui::horizontal` does not, \
         because it passes an explicit one-row `initial_size`.",
    );

    // **And Doug's own sentence, which is about the screen rather than the ratio.** A
    // row that swallows the dialog pushes the rest past the bottom edge: egui clamps the
    // inner `Resize` to the screen but the window frame follows its content, so the
    // window itself ends up taller than the viewport and the overflow is simply not
    // there to click.
    let viewport = h.ctx.viewport_rect();
    let window = the_one_floating_window(&h);
    assert!(
        window.height() <= viewport.height(),
        "the Settings window is {:.1}pt tall in a {:.1}pt viewport, so its lower \
         controls are off the screen -- \"the library directory setting is not even \
         visible\"",
        window.height(),
        viewport.height(),
    );

    // Non-vacuity: three real, ordered blocks rather than three rects at the origin.
    assert!(
        specimen_block > 10.0 && library_block > 10.0 && load.max.y > library_heading.max.y,
        "expected a laid-out dialog to compare -- specimen block {specimen_block:.1}, \
         library block {library_block:.1}, load button {load:?}",
    );
}

/// **Every floating window opens from a link, which is what makes it visible to Claude
/// at all.** Doug, 2026-11-05: *"fix the testing blind spot by adding the twenty lines of
/// code."*
///
/// # The blind spot this closes
///
/// The screenshot instrument is the **only** thing that sees the painter-drawn half of
/// HRW — `CLAUDE.md` says so, and `egui_kittest` is built here with
/// `default-features = false`, so there is no pixel renderer in the suite either. It
/// drives HRW by writing `hrw://` links, and **every verb was a route to a pane.**
/// `show_settings`, `show_help` and `show_about` start `false` and are set only by a menu
/// item, which the harness cannot click.
///
/// So three Settings defects in two days were diagnosed, fixed and committed without
/// Claude once looking at the dialog. The rects were right and the reasoning held, but
/// *"is the banner across the top"* is a question about the screen, and the one instrument
/// that answers it could not reach the window.
///
/// # Why this is a roster test rather than three assertions
///
/// A fourth window added later must **fail by name** rather than be quietly unreachable,
/// which is the `StageKind::ALL` discipline applied to a much smaller roster. The two
/// per-variant matches in `HrwLink` are exhaustive for the same reason, and the loop
/// below is driven by `FloatingWindow::ALL` rather than by a list written here.
#[test]
fn every_floating_window_is_reachable_by_link() {
    use egui_kittest::kittest::Queryable as _;

    for window in super::FloatingWindow::ALL {
        let url = format!("hrw://window/{}", window.slug());

        let link = parse_hrw_link(&url).unwrap_or_else(|| panic!("{url} should parse"));
        assert_eq!(
            link,
            HrwLink::OpenWindow(window),
            "{url} parsed to the wrong verb"
        );
        // The action trail must round-trip, or a reported session names a link nobody
        // can replay.
        assert_eq!(link.describe(), format!("window/{}", window.slug()));
        // A window is chrome. Requiring a specimen here would answer the click with a
        // notice about loading one, which is 2026-08-31's bug exactly.
        assert!(
            !link.requires_specimen(),
            "{url} must not need a specimen -- it says nothing about a model",
        );

        // **Through the harness, as the screenshot instrument does it** — build the app,
        // follow the link, let it paint. Not by setting the flag, which would test
        // nothing about the link.
        let mut h = crate::ui_tests::harness(App::test_default());
        h.run_steps(2);
        h.state_mut().follow_link_for_test(&url);
        h.run_steps(3);

        assert!(
            h.query_all_by_label(window.title()).next().is_some(),
            "after following {url} the window titled {:?} is not in the tree -- \
             `egui::Window` keys its area on that title, so this is the string a link, \
             a test and the window itself must agree on",
            window.title(),
        );

        // And it is really on screen, not merely a node: exactly one floating area,
        // of a usable size.
        let rect = the_one_floating_window(&h);
        assert!(
            rect.width() > 100.0 && rect.height() > 40.0,
            "{url} opened something {rect:?}, which is not a usable window",
        );
    }

    // **An unknown window does not parse**, so a typo reads as an unknown link and
    // `fixture_lab_links_all_resolve` can see it. Silently opening nothing is the one
    // outcome a lab cannot recover from.
    assert_eq!(
        parse_hrw_link("hrw://window/preferences"),
        None,
        "a window HRW does not have must not parse",
    );
    assert_eq!(
        parse_hrw_link("hrw://window"),
        None,
        "the bare verb names no window",
    );
    assert_eq!(
        parse_hrw_link("hrw://window/"),
        None,
        "an empty slug names no window",
    );
}

/// **A path offered back to the user is spelled their platform's way.** Doug, 2026-11-05:
/// *"there is this specimens directory path which uses both back slashes and forward
/// slashes: `C:\Users\dougd\source\repos\rumoca\hrw/specimens`."*
///
/// Both defaults are built by appending a literal to `CARGO_MANIFEST_DIR`, which Cargo
/// spells natively — so a `"/..."` literal produced a mixed path on Windows and a
/// correct one everywhere else. **Nothing malfunctioned**, because Windows accepts both;
/// the defect is that the Settings dialog puts these strings in editable fields, so they
/// are not merely shown but proposed.
///
/// **This cannot fail on Linux or macOS**, where the literal and the separator already
/// agree, and that is precisely why it is worth pinning: the whole defect is invisible
/// on the platforms most likely to run CI, and visible only on the one Doug uses.
#[test]
fn the_default_paths_use_one_kind_of_separator() {
    let foreign = if std::path::MAIN_SEPARATOR == '/' {
        '\\'
    } else {
        '/'
    };
    for (name, value) in [
        ("DEFAULT_SPECIMEN_DIR", DEFAULT_SPECIMEN_DIR),
        ("DEFAULT_LIBRARIES", super::DEFAULT_LIBRARIES),
        // Since 2026-11-07: the bridge paths, which reach `focus.json` (`stages.dir`)
        // and the log. `doc_citations::no_manifest_path_mixes_separators` covers the
        // rest by source scan; these are checked by value.
        ("bridge::BRIDGE_DIR", bridge::BRIDGE_DIR),
        ("bridge::STAGES_DIR", bridge::STAGES_DIR),
        ("bridge::QUESTION_FILE", bridge::QUESTION_FILE),
        ("bridge::VIEW_FILE", bridge::VIEW_FILE),
        (
            "diagnostics::DIAGNOSTICS_DIR",
            crate::diagnostics::DIAGNOSTICS_DIR,
        ),
    ] {
        assert!(
            !value.contains(foreign),
            "{name} mixes separators -- it contains {foreign:?} on a platform whose \
             separator is {:?}: {value}",
            std::path::MAIN_SEPARATOR,
        );
        // Non-vacuity: a constant with no separator at all would satisfy the check above
        // while being nothing like a path.
        assert!(
            value.contains(std::path::MAIN_SEPARATOR),
            "{name} has no {:?} in it, so the check above proved nothing: {value}",
            std::path::MAIN_SEPARATOR,
        );
    }
}

/// **Export writes the compile on screen, and says whether VS Code opened it.**
///
/// The page's data must be `self.stages` as they are, not a recompile, so a marker
/// planted in the loaded DAE has to come out in the report. And each way the open
/// can end is reported (must-fire): opened, refused, or no answer at all, which is
/// what a stopped or stale extension looks like. A reply to an older request must
/// not settle this one.
#[test]
fn export_writes_the_loaded_compile_and_reports_the_open() {
    use crate::compile_report::{OPEN_ACK_FILE, OPEN_REQUEST_FILE, data_path, value_at};
    let bridge = std::env::temp_dir().join(format!("hrw-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bridge);
    let ctx = egui::Context::default();
    let mut app = App::test_default();
    let notice = |app: &App| app.notice.clone().unwrap_or_default();

    app.export_compilation_report(&bridge);
    assert!(
        notice(&app).starts_with("Nothing to export"),
        "{}",
        notice(&app)
    );
    assert!(
        !bridge.join(OPEN_REQUEST_FILE).exists(),
        "nothing loaded, nothing asked"
    );

    app.selected = Some(PathBuf::from("/m/Rover.mo"));
    app.model = Some("Rover".to_owned());
    app.stages.dae = Stage::ok(serde_json::json!({ "marker": "on screen" }));
    app.export_compilation_report(&bridge);
    let page = bridge.join("reports").join("Rover.html");
    let data: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(data_path(&page)).unwrap()).unwrap();
    assert_eq!(
        value_at(&data, "dae", &[]),
        Some(&serde_json::json!({ "marker": "on screen" })),
        "the report holds the stages on screen"
    );
    let request: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(bridge.join(OPEN_REQUEST_FILE)).unwrap())
            .unwrap();
    assert_eq!(request["page"], page.display().to_string());
    assert_eq!(request["model"], "Rover");
    assert_eq!(request["source"], "/m/Rover.mo");
    let seq = request["seq"].as_u64().unwrap();

    let ack = |body: serde_json::Value| {
        std::fs::write(bridge.join(OPEN_ACK_FILE), body.to_string()).unwrap();
    };
    app.tick_report_open(&ctx, &bridge);
    assert!(app.report_open.is_some(), "no reply yet: still waiting");
    ack(serde_json::json!({ "seq": seq - 1, "opened": true }));
    app.tick_report_open(&ctx, &bridge);
    assert!(
        app.report_open.is_some(),
        "a reply to an older request settles nothing"
    );
    ack(serde_json::json!({ "seq": seq, "opened": true }));
    app.tick_report_open(&ctx, &bridge);
    assert!(app.report_open.is_none());
    assert!(
        notice(&app).contains("is open in VS Code"),
        "{}",
        notice(&app)
    );
    assert!(
        !bridge.join(OPEN_ACK_FILE).exists(),
        "the reply is consumed"
    );

    app.export_compilation_report(&bridge);
    let seq = app.report_open.as_ref().unwrap().seq;
    ack(serde_json::json!({ "seq": seq, "opened": false, "error": "no such page" }));
    app.tick_report_open(&ctx, &bridge);
    assert!(
        notice(&app).contains("could not open Rover's report (no such page)"),
        "{}",
        notice(&app)
    );

    app.export_compilation_report(&bridge);
    let pending = app.report_open.as_mut().unwrap();
    pending.sent = std::time::Instant::now()
        .checked_sub(REPORT_OPEN_ACK_TIMEOUT)
        .unwrap();
    app.tick_report_open(&ctx, &bridge);
    assert!(app.report_open.is_none());
    assert!(
        notice(&app).contains("did not answer"),
        "silence is reported: {}",
        notice(&app)
    );
    let _ = std::fs::remove_dir_all(&bridge);
}

/// **The def index labels only the Resolve stage, whose tree issued its ids.** The
/// compile instantiates from a tree with its own DefId numbering, so in Drivetrain
/// Instantiate's DefId 104 is `emf` while the index's 104 is Resolve's `src`. Every
/// other stage, and a capture with no stage, gets an empty index. Must-fire: handing
/// the index to every stage, as the inspector and bridge did until 2026-12-04, fails.
#[test]
fn the_def_index_labels_only_the_stage_that_issued_it() {
    let mut app = App::test_default();
    app.def_index.insert(
        104,
        DefInfo {
            name: "src".to_owned(),
            kind: crate::worker::DefKind::Definition,
            class_type: None,
            file_name: None,
            line: None,
        },
    );
    assert_eq!(app.def_index_for(Some(StageKind::Resolve)).len(), 1);
    for stage in [
        StageKind::Parse,
        StageKind::Instantiate,
        StageKind::Typecheck,
        StageKind::Flatten,
        StageKind::Dae,
    ] {
        assert!(app.def_index_for(Some(stage)).is_empty(), "{stage:?}");
    }
    assert!(app.def_index_for(None).is_empty());
}
