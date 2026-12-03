//! **The Question Bar** — what is pointed at and what is always context: the state
//! it owns, and the pane that draws it. (*What is being followed* was a third row
//! until 2026-12-03, when finding a variable became navigation: `crate::find_bar`.)
//!
//! **It was the Context Bar until 2026-11-07** (module `context_bar`,
//! `ContextBarState`, `ContextBarPress`). Doug renamed it, and charter Decision 19
//! records why (*"What this decision names"*, v1.18): *"the entire reason for
//! assembling context is to ask a question."* The bar holds both halves of one
//! question. Its **context** is built by pointing and following, and **the question
//! itself** is typed into its field. "Context" stays the name for what it holds;
//! only the container was renamed. Quotations of Doug that say "context bar" are
//! kept as he wrote them, and the identifiers in the dated history below now carry
//! the new names.
//!
//! Lifted out of `App::question_bar_ui` on 2026-08-19, in two steps: the rendering
//! first, then [`QuestionBarState`] and the capture types behind it. See
//! [`docs/app-split-plan.md`](../docs/app-split-plan.md).
//!
//! # Why the state followed the pane rather than leading it
//!
//! The rendering moved while [`QuestionBarState`], [`PointedAt`] and [`PointKind`]
//! stayed in `app.rs`, which left this module importing its own state back from the
//! module it had just left — `app` → `question_bar` for the pane, `question_bar` →
//! `app` for the types it draws. Bringing the three types here makes the dependency
//! **one-directional**, which is the whole of what this step buys; the same
//! `Viewport` → `stage_view.rs` and `SourceViewState` → `specimen_source.rs`
//! precedent, arriving one iteration late because the pane was the expensive half.
//!
//! **It bought no new test, and that is recorded rather than dressed up.** Both
//! properties worth holding here were already asserted through `App::test_default()`
//! — the shared counter's recency ordering and the jump cursor's wrap-around — and
//! neither needed a worker or a compile to begin with. The justification is
//! `app-split-plan.md`'s *other* admissible one: what a session no longer has to
//! hold.
//!
//! # Why the middle of the function, again
//!
//! `question_bar_ui` was 255 lines calling **seven** `App` methods — the most of
//! anything left in `app.rs`, and the reason the coupling table put it last. Six of
//! the seven turn out to be free, and the census that shows it is about *position*
//! rather than count (`app-split-plan.md`):
//!
//! - `refresh_jump_matches` is the one genuine **barrier**: it rebuilds the match
//!   list that the Following row reports two lines later. It stays in `App`, called
//!   before this function.
//! - `jump_to_next_match`, `next_seq`, `emit_context` and `navigate_to` all sit in a
//!   trailing block *after* `ui.separator()`, where nothing downstream draws. Moving
//!   them to the caller costs **no frame at all** — the same statements run in the
//!   same order, one function boundary later. (`next_seq` has since come here as a
//!   method on [`QuestionBarState`]; `App` still calls it from that same block.)
//! - `empty_context_hint` stays behind, and that decision is the parameter list:
//!   it reads `ui_mode`, `specimen_detail` and `viewing_log`, three pieces of state
//!   this pane otherwise never touches, purely to phrase one sentence. Moving it
//!   would have added three arguments that teach a reader nothing about what the
//!   bar *reports*.
//! - [`background_ui`] moves, because it is called from inside this body and draws
//!   rather than decides.
//!
//! So the empty-state branch stays in `App` — it is four lines of rendering around
//! that hint — and the ~200 lines that draw an *assembled* context left.
//!
//! # One press per frame
//!
//! The function used to accumulate five independent locals (`clear_point`,
//! `clear_thread`, `jump_forward`, `jump_back`, `go_to_class`) and act on all of
//! them below the rows. [`QuestionBarPress`] collapses that to one report, which is
//! sound because every one of them is set by a distinct `small_button` or `link`:
//! egui delivers a pointer press to a **single** widget, so two could never be true
//! in the same frame. The old shape could express it; nothing could produce it.
//!
//! # Why the background is drawn by both branches
//!
//! [`background_ui`] is `pub(crate)` rather than private because `App`'s empty-state
//! branch calls it too. That sharing is deliberate and predates the split: the two
//! branches drifted apart the moment there were two of them, and the empty one
//! returned before ever reaching the background — so the bar showed *no* context in
//! the state a reader is in most of the time. Found 2026-08-01 by Doug, who counted
//! three kinds of context and saw two.

use std::collections::BTreeMap;

use eframe::egui;

use crate::bridge::{self, Seg};
use crate::worker::{DefInfo, StageBundle, StageKind};

/// Everything the **Question Bar** owns: what has been captured, and how the
/// reader moves through it.
///
/// Two cohorts: the capture, and the one-frame tree targets (`jump_target`,
/// `jump_highlight`) that a link, a point or a *Find variable* step sets. The
/// found variable and its matches are `App::find` (`crate::find_bar`) since
/// 2026-12-03, when finding stopped being part of the question's context.
#[derive(Default)]
pub(crate) struct QuestionBarState {
    // ---- The capture ----
    /// What is pointed at, if anything.
    pub(crate) pointed_at: Option<PointedAt>,
    /// Why the last capture could not be written, if it could not. **Reported,
    /// never swallowed** — a capture that silently failed would have Claude
    /// answer about a screen nobody is looking at.
    pub(crate) point_error: Option<String>,
    /// Bumped on every capture, so `focus.json` carries a monotonic sequence and
    /// Claude can tell a stale read from a fresh one.
    pub(crate) context_seq: u64,

    // ---- Moving through the tree ----
    // (The followed identifier's match list lived here until 2026-12-03; finding a
    // variable is now `crate::find_bar`, and crosses stages.)
    /// A node to scroll to next frame: a *Find variable* match, or a link's target. **Lasts exactly one frame**: holding it
    /// longer would re-scroll every frame and pin the view.
    pub(crate) jump_target: Option<Vec<Seg>>,
    /// A row to flash so the reader can see which one the jump meant. Cleared as
    /// soon as they point at something themselves — they have just answered a
    /// different question.
    pub(crate) jump_highlight: Option<Vec<Seg>>,

    // ---- The question ----
    /// The question field's contents. **The bar's own state, so it lives here**: it was
    /// put on `App` first, only to avoid a borrow, and `app_does_not_regrow_its_field_count`
    /// asked the right question — *does it belong on App, or on the pane that owns it?*
    /// The answer was the pane, at the cost of the bar taking its state mutably.
    pub(crate) question_draft: String,
}

impl QuestionBarState {
    /// The next stamp from the **shared** context counter.
    ///
    /// Shared with the question, so a question's `seq` and its context's are
    /// comparable. (It was also shared with the follow's `tracking.seq` until
    /// following stopped being context on 2026-12-03.)
    ///
    /// It came here with the struct because it is the *only* one of the four
    /// `App` methods over this state that mentions nothing else: two lines, one
    /// field, and the invariant it protects is a property of the counter rather
    /// than of the application.
    pub(crate) fn next_seq(&mut self) -> u64 {
        self.context_seq += 1;
        self.context_seq
    }
}

/// The last deliberate capture, retained so the Question Bar can state it and so
/// re-emission preserves it.
///
/// `stage` is the stage the capture was **made** in, not the one currently on
/// screen. They diverge as soon as the user switches tabs, and the bar must
/// report the former — anything else describes context Claude does not have.
#[derive(Clone)]
pub(crate) struct PointedAt {
    /// Stamp from the shared context counter — comparable against
    /// `track_seq`, which is stamped from the same source.
    pub(crate) seq: u64,
    /// Human-readable description, exactly as emitted.
    pub(crate) target: String,
    /// Which of the three capture shapes this was.
    ///
    /// **All three must be recorded, not just `Node`.** Only node captures were
    /// retained at first, so clicking a stage tab — which emits a *stage*
    /// capture — rewrote `focus.json` while the bar went on displaying the
    /// previous node. The bar and the file disagreed, which is precisely the
    /// drift its governing rule forbids.
    pub(crate) kind: PointKind,
    /// The stage the capture was made in — **`None` for a capture that is not in a
    /// stage at all.**
    ///
    /// It was a bare `StageKind` until 2026-08-30, when lab passages became
    /// capturable and there was no honest value to put here. **The shortcut was to
    /// store whichever stage happened to be selected**, and it would have put a false
    /// claim into `focus.json` and `session.json` — *"pointed at in Parse"* about a
    /// sentence of prose. Doug, on being shown the choice: *"Accuracy is a requirement.
    /// No shortcuts. Add types as necessary to ensure accuracy."*
    pub(crate) stage: Option<StageKind>,
    /// The verb a gesture **declared**, if any — `None` for an ordinary point.
    ///
    /// **An `Option` for exactly the reason `stage` above is one**, and the same ruling
    /// governs it: storing a default would put a claim into `focus.json` that nobody
    /// made. Until 2026-11-07 this was a bare `AskRequest` that every capture path except
    /// the debugger's filled with `Explain`, so the bar showed `(explain)` beside every
    /// noun and Claude received every question pre-labelled as a request for an
    /// explanation. Doug: *"The context bar is not supposed to presume verbs… Unless I
    /// select something like a context menu item which explicitly declares a verb, no
    /// verbs should be associated with my context nouns."* See [`bridge::AskRequest`].
    pub(crate) request: Option<bridge::AskRequest>,
}

/// What a capture pointed at, kept so the focus can be rebuilt when the
/// followed identifier changes.
#[derive(Clone)]
pub(crate) enum PointKind {
    /// A specific IR node, addressed from the stage root.
    Node(Vec<Seg>),
    /// A whole stage's IR.
    Stage,
    /// The specimen as a whole.
    Specimen,
    /// **A passage of lab prose**, selected in the lab panel and captured with 🎯.
    ///
    /// The first capture shape that is not part of a compile, which is why
    /// [`PointedAt::stage`] became an `Option` when this landed. Doug asked for it
    /// after four frictions in asking about lab text: switching to VS Code, finding
    /// the `.md`, locating the passage in source, and — the one that decided it — a
    /// bare *"What is this?"* having no referent unless he prefaced it.
    ///
    /// **The text is the rendered prose, not the markdown source**, on his ruling:
    /// egui hands back what the pane displays. Locating it in the source is Claude's
    /// job; nothing there marks who wrote a passage (retired 2026-08-31, `DECISIONS.md`).
    Selection {
        /// **Where the text came from, declared by the region that rendered it.**
        ///
        /// It was a bare lab label until 2026-09-22. The 🎯 press copies whatever is selected
        /// anywhere in the window and then named whichever lab was open, so a selection made in
        /// a *stage pane* arrived looking exactly like lab prose — and a selection made in
        /// Claude's answer document emitted `file: hrw/docs/fixture-labs/✨ Answer.md`, a path
        /// that has never existed. **An origin cannot be wrong about which region drew it**,
        /// because the region declares it.
        origin: crate::pointing::PointOrigin,
        /// Whether the text was actually found in the file the origin names.
        ///
        /// Only lab prose names one, so this is only ever meaningful there — and there it is
        /// checked rather than asserted, because a declaration can be right about the region
        /// and still wrong about the file if the prose has since changed.
        in_source: bool,
    },
}

/// What the Question Bar was asked to do, for `App` to perform.
///
/// The **fourth instance** of the render-and-report pattern, after
/// [`crate::specimen_source`]'s `Option<String>`, [`crate::lab_panel`]'s
/// `TransportRequest` and [`crate::stage_tabs`]'s `TabClick` — and the first where
/// deferring costs provably nothing, because every one of these was already
/// performed below the last `ui` call in the function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QuestionBarPress {
    /// The × on the *Pointing at* row: drop the point.
    ClearPoint,
    // (`Jump`, `ClearThread` and `GoToClass` came from the *Following* row, which
    // left the bar on 2026-12-03 for `crate::find_bar`.)
    /// A question was submitted from the bar's question field, already trimmed and
    /// non-empty. `App` writes it, with the context live at this moment, to
    /// `question.json` — see [`bridge::write_question`].
    Ask(String),
}

// **There was a `Referent` here, and a `this_referent` rule**, until 2026-11-07: the bar
// resolved *"this"* to the point, else the follow, else the stage on screen, showed the
// result as `this = …` beside the field, and wrote it into `question.json`. Built the same
// day as an experiment, and removed by Doug that afternoon:
//
// > *"I doubt that it would always correctly identify the same "this" which I have in mind
// > when answering a question. In fact, for me, "this" often means the entire assembled
// > context. … If ever I use "this" in a question and you need clarification, then you
// > should ask."*
//
// A rule that picks one referent is confidently wrong whenever Doug means another, and
// neither side notices. So "this" is not resolved anywhere in HRW: the question carries the
// whole context, and Claude asks when the referent is unclear. Do not reintroduce a resolver.

/// Take a submitted question out of the draft: trimmed, and `None` if nothing is left.
///
/// The draft is cleared **only** on a real submission, so pressing Enter in an empty
/// field does nothing rather than sending a blank question, and a question that is
/// sent leaves the field ready for the next. Split out of [`question_row`] so the rule
/// is testable without a `Ui`.
pub(crate) fn take_question(draft: &mut String) -> Option<String> {
    let question = draft.trim();
    if question.is_empty() {
        return None;
    }
    let question = question.to_owned();
    draft.clear();
    Some(question)
}

/// The bar's question row: the **Text** field and an **Ask** button.
///
/// **"Text" is the second half of the question, named at the level of "Context"**
/// (Doug, 2026-11-07). The bar is the *Question*: the context assembled above, and the
/// text typed here. The label was "Ask", which put the word three times on one line —
/// label, hint and button. The button keeps it, since asking is what pressing it does.
/// **[`QUESTION_GAP`] above the row** separates the two halves, and it is drawn here
/// rather than by the callers, for the same reason as [`BAR_MARGIN`].
///
/// Returns the question when Doug submits it — Enter in the field, or the button.
/// Rendered by **both** of the bar's branches, the assembled one here and the empty one
/// in `App`: a question must be askable with nothing pointed at, since the Always row's
/// context is still behind it.
///
/// The hint names the next step (*type `?` in the chat*), since the question waits in
/// `question.json` until Doug prompts Claude — HRW cannot wake him.
pub(crate) fn question_row(ui: &mut egui::Ui, draft: &mut String) -> Option<String> {
    let mut submitted = None;
    ui.add_space(QUESTION_GAP);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("   Text").strong())
            .on_hover_text(
                "Your question about the context above. Ask writes it to \
                 .hrw-bridge/question.json together with that context; then type ? in \
                 the Claude chat to have it answered.",
            );
        let field = ui.add(
            egui::TextEdit::singleline(draft)
                // Not "about this": the word implied a referent HRW had chosen, and
                // the `this =` resolver that chose it was removed (see above).
                .hint_text("your question \u{2014} then type ? in the chat")
                .desired_width(420.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clicked = ui.button("Ask").clicked();
        if entered || clicked {
            submitted = take_question(draft);
        }
    });
    submitted
}

/// The bar, once something is assembled: what Claude can see right now.
///
/// The caller guarantees that `context.pointed_at` is `Some` — the empty state is
/// `App`'s branch, not this one.
///
/// ## The rule this obeys
///
/// **It renders what will be emitted — nothing more, nothing less.** If it
/// showed context Claude does not receive, or omitted context Claude does,
/// questions would be calibrated against a fiction. Built as a view of the
/// payload, it cannot drift, because there is nothing to drift from.
///
/// Hence two rows: *pointing at* is the assembled context (*following* was the
/// second shape until 2026-12-03), and *always* is the standing context —
/// stage IRs, the DefId table, the libraries — that the old UI never
/// mentioned at all, leaving the user to underestimate what a question had
/// behind it.
///
/// Controls here are only those that **change** what is emitted. Navigation
/// is not context, so the declaring class is a link rather than a button.
/// See `docs/context-assembly.md`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn question_bar_ui(
    ui: &mut egui::Ui,
    // `&mut` for one field only — the question draft. Everything else here is read.
    context: &mut QuestionBarState,
    stage: StageKind,
    stages: &StageBundle,
    def_index: &BTreeMap<u64, DefInfo>,
    model: Option<&str>,
    lab: Option<&str>,
) -> Option<QuestionBarPress> {
    let mut press: Option<QuestionBarPress> = None;

    // The bar's name on screen (charter v1.18): it is headed by what it is for.
    ui.label(egui::RichText::new("Question").strong());
    // **"Context" heads the assembled rows, one level down** (Doug, 2026-11-07), with
    // the Text row of `question_row` at the same level. The notes on this line are about
    // the context, so they sit with its heading rather than with the bar's name.
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("   Context").strong());
        if let Some(point) = &context.pointed_at {
            // Worth saying only when it **differs** from the background
            // stage; otherwise it repeats the line above as if it were a
            // second, independent fact.
            // **`Some(other)` only.** A lab passage has no stage, so there is no
            // divergence to report and saying "pointed at in Parse" would invent one.
            if let Some(point_stage) = point.stage
                && point_stage != stage
            {
                ui.colored_label(
                    crate::colors::CONTEXT_POINT,
                    format!("\u{00b7} pointed at in {}", point_stage.name()),
                );
            }
        }
        // An emission failure must be stated here, not swallowed. Otherwise
        // the bar claims context Claude does not have — it would still be
        // holding the *previous* focus — which is the confident lie this
        // whole design exists to prevent.
        if let Some(err) = &context.point_error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("\u{26a0} not emitted \u{2014} {err}"),
            );
        }
    });

    // A point or a thread implies a loaded specimen, so the stage is real here.
    always_ui(
        ui,
        model,
        Some(stage),
        lab,
        stage_ir_count(stages),
        def_index.len(),
    );

    if let Some(point) = &context.pointed_at {
        let request = point.request;
        let target = point.target.clone();
        ui.horizontal(|ui| {
            // **The category label carries the category's colour, not just its value.**
            // Doug is learning to read this bar at a glance, and a coloured value under
            // a grey label makes the eye find the value before it knows what kind of
            // thing it is.
            ui.colored_label(crate::colors::CONTEXT_POINT, "      Pointing at  ");
            ui.label(
                egui::RichText::new(&target)
                    .monospace()
                    .color(crate::colors::CONTEXT_POINT),
            );
            // **A verb only if a gesture declared one.** This printed `({request})` on
            // every row — `(explain)` beside every noun, a dimmed label in parentheses
            // that looked like a control and was not one, reporting a verb nobody chose.
            // Now the bar shows nouns, as Doug ruled, and the one declared verb is named
            // in the words of the menu item that declared it rather than as an internal
            // slug, so the reader can tell which gesture they used.
            if let Some(bridge::AskRequest::DebugWhereSet) = request {
                ui.weak("\u{2014} for the debugger");
            }
            // Without it the point could only be *replaced*, never removed,
            // and the sole escape was reloading the specimen, which
            // recompiles and discards everything.
            if ui
                .small_button("\u{00d7}")
                .on_hover_text(
                    "Stop pointing at this \u{2014} leaves only the standing \
                         context Claude has",
                )
                .clicked()
            {
                press = Some(QuestionBarPress::ClearPoint);
            }
        });
    }

    // The question row, last, so it reads as the verb applied to the nouns above it.
    if let Some(question) = question_row(ui, &mut context.question_draft) {
        press = Some(QuestionBarPress::Ask(question));
    }

    // No separator: the bar is a bottom panel, and its border is the rule (2026-11-07).
    ui.add_space(BAR_MARGIN);
    press
}

/// Breathing room above and below the Question Bar (Doug, 2026-08-30: *"add some margin
/// above and below the context bar"*).
///
/// **Applied inside the bar rather than at its call sites**, so a place that draws it
/// cannot forget — the bar reached the navigation branch by being added there
/// separately, and that is exactly the kind of omission a per-call-site convention
/// produces. Since 2026-11-07 there is one call site, a full-width bottom panel.
///
/// The panel's border rules the bar off above and the status panel's below; this is
/// the gap between the bar's rows and those borders.
pub(crate) const BAR_MARGIN: f32 = 6.0;

/// The gap between the last context row and the Text row (Doug, 2026-11-07: *"a bit
/// of vertical spacing between the final context item and the line which contains the
/// question text field"*). It sets the question's two halves apart, the context above
/// and the text below.
pub(crate) const QUESTION_GAP: f32 = 8.0;

/// How many stages have produced an IR — the count the Always row reports.
pub(crate) fn stage_ir_count(stages: &StageBundle) -> usize {
    stages
        .as_stage_pairs()
        .iter()
        .filter(|(_, v)| v.is_some())
        .count()
}

/// The **background**: specimen and stage, always context, always shown.
///
/// `docs/context-assembly.md`: *"Specimen and stage are always context, so they are
/// always shown."* One renderer for both branches of the bar — see the module doc
/// for what happened when there were two.
///
/// **`stage` is an `Option` because the bar is now always on screen** (Doug,
/// 2026-08-30), so "no specimen is loaded" became a state this has to render rather
/// than one its caller had already excluded.
///
/// It carried a `has_specimen: bool` for exactly this until earlier the same day, when
/// it was removed as unreachable — correctly, on the evidence then: the bar was hidden
/// without a specimen, so the arm could not be reached. **Making the bar unconditional
/// is what brought the state back**, and `Option<StageKind>` says it in the type rather
/// than in a parallel flag, matching `bridge::Ask::stage`, which is already `None` for
/// a navigated definition.
///
/// **The lab is background too.** `session.json` has carried the open lab's name
/// since 2026-08-19 for deixis, so Claude already had it while the bar did not say so —
/// the under-reporting that prompted this. What is *not* here is the current stop,
/// declined 2026-08-19 with four reasons; do not add it.
/// What the **Always** row says, as a string, so the wording is testable without a
/// frame.
///
/// Split out of the painter on 2026-08-30 for the reason `working-with-doug.md` gives
/// for the animation views: **move a computation out before adding one in.** Every
/// claim this row makes — that a stage ran, that a lab is open — is now checkable
/// directly, and the painter is a label.
pub(crate) fn always_summary(
    model: Option<&str>,
    stage: Option<StageKind>,
    lab: Option<&str>,
    stage_ir_count: usize,
    def_count: usize,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    // **"<stage> tab"** (2026-11-07): the stage is the one selected in the tab row, and
    // since the bar spans the window its position no longer says so. The words must.
    match (model, stage) {
        (Some(model), Some(stage)) => {
            parts.push(format!("{model} \u{00b7} {} tab", stage.name()));
        }
        // Mid-compile, or a compile that yielded no model name: still name the stage.
        (None, Some(stage)) => parts.push(format!("{} tab", stage.name())),
        // No specimen. A stage name here would be a claim that a phase ran.
        (Some(model), None) => parts.push(model.to_owned()),
        (None, None) => {}
    }
    if let Some(lab) = lab {
        parts.push(format!("lab: {lab}"));
    }
    // **Always present, including as zeroes.** They are the standing context Claude
    // reads without being pointed at anything, and a row that omitted them when empty
    // would be reporting nothing rather than reporting none.
    parts.push(format!("{stage_ir_count} stage IRs"));
    parts.push(format!("{def_count} DefIds"));
    parts.join(" \u{00b7} ")
}

/// The **Always** row: everything Claude has without you clicking anything.
///
/// # It was two things in two places until 2026-08-30, and Doug found both halves
///
/// > *"the 'Always' category only seems to appear when I follow an identifier. So, the
/// > 'Always' category seems to be part of 'Follow' instead of always-available
/// > context."*
///
/// > *"the specimen, stage and lab are listed, but no category is specified for
/// > them."*
///
/// **Those are one defect seen from two sides.** The session facts sat in a row labelled
/// `Always` that only rendered in the *assembled* branch — so a row asserting "always"
/// appeared only once something was pointed at or followed. Meanwhile specimen, stage
/// and lab rendered unlabelled beside the title, in the same category and looking like
/// a different one. A label claiming more than the mechanism delivers is the lens
/// `unattended-runs.md` leads with; this is that, in the UI.
///
/// **Now one row, one label, in every state**, carrying both halves. It is drawn
/// *first*, directly under the "Context" heading, because that is the only position it
/// can hold in both branches — and a category that moves is one more thing to look for.
pub(crate) fn always_ui(
    ui: &mut egui::Ui,
    model: Option<&str>,
    stage: Option<StageKind>,
    lab: Option<&str>,
    stage_ir_count: usize,
    def_count: usize,
) {
    ui.horizontal(|ui| {
        // Six spaces: a row under the "Context" heading, which has three.
        ui.colored_label(crate::colors::CONTEXT_ALWAYS, "      Always       ");
        ui.colored_label(
            crate::colors::CONTEXT_ALWAYS,
            always_summary(model, stage, lab, stage_ir_count, def_count),
        )
        .on_hover_text(
            "True for the whole session, whatever you have clicked. Every pipeline \
             stage's full IR is on disk under .hrw-bridge/stages/, and the DefId table \
             resolves numeric ids to names. Claude reads these \u{2014} and the specimen, \
             stage and open lab \u{2014} without you pointing at anything.",
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A lab passage records no stage, and the bar claims none.**
    ///
    /// [`PointedAt::stage`] became an `Option` for this capture shape, and the whole
    /// point was refusing the shortcut: storing whichever stage happened to be selected
    /// would have put *"pointed at in Parse"* into `focus.json` and `session.json`
    /// about a sentence of prose — which Doug ruled out in advance with *"Accuracy is a
    /// requirement. No shortcuts. Add types as necessary to ensure accuracy."*
    ///
    /// This pins the type-level half — that a passage can be constructed with no stage,
    /// and that `PointKind` carries the lab so the quotation is never orphaned from
    /// its document. What the *file* says is
    /// [`crate::bridge::tests::lab_prose_emits_its_file_and_no_stage`].
    #[test]
    fn a_lab_passage_point_has_no_stage() {
        let point = PointedAt {
            seq: 7,
            target: "Tearing splits each block and takes a Schur complement.".to_owned(),
            kind: PointKind::Selection {
                in_source: true,
                origin: crate::pointing::PointOrigin::LabProse {
                    lab: "the-pipeline".to_owned(),
                },
            },
            stage: None,
            request: None,
        };
        assert!(
            point.stage.is_none(),
            "prose is not in a compile phase, so naming one would invent a fact",
        );
        match &point.kind {
            PointKind::Selection { origin, .. } => assert_eq!(
                origin,
                &crate::pointing::PointOrigin::LabProse {
                    lab: "the-pipeline".to_owned()
                }
            ),
            _ => panic!("expected a lab passage"),
        }
    }

    /// **The Always row states only what is true, and states the standing facts even
    /// when they are zero.**
    ///
    /// `App::stage` always holds *some* `StageKind`, so the obvious rendering prints
    /// `Parse` on a fresh launch — naming a phase that has not run, about a specimen
    /// that does not exist. **Making a pane unconditional is exactly when it starts
    /// inventing**, because it suddenly has frames to fill that it never had before.
    ///
    /// The counts go the other way: they are reported *as zeroes* rather than omitted,
    /// because the row's claim is "this is what Claude has without you clicking", and
    /// a row that fell silent when the answer was none would be reporting nothing
    /// instead of reporting none.
    #[test]
    fn always_summary_states_only_what_is_true() {
        let nothing = always_summary(None, None, None, 0, 0);
        assert!(
            !nothing.contains("Parse"),
            "no specimen is loaded, so naming a stage claims a phase ran: {nothing:?}",
        );
        assert!(
            nothing.contains("0 stage IRs") && nothing.contains("0 DefIds"),
            "the standing counts are the row's whole point and must be stated at zero, \
             not omitted: {nothing:?}",
        );

        let loaded = always_summary(Some("RcCircuit"), Some(StageKind::Parse), None, 4, 38855);
        // **"tab", because the stage is the tab's** (2026-11-07): the bar spans the
        // window now, so its position no longer says the stage came from the tab row.
        assert!(
            loaded.contains("RcCircuit \u{00b7} Parse tab"),
            "a loaded specimen names its model and the tab's stage: {loaded:?}",
        );

        // Mid-compile: a stage is selected but no model name has arrived yet.
        let compiling = always_summary(None, Some(StageKind::Flatten), None, 1, 12);
        assert!(
            compiling.contains("Flatten tab"),
            "the stage is real even before the model name lands: {compiling:?}",
        );

        let with_lab = always_summary(None, None, Some("connect-expansion"), 0, 0);
        assert!(
            with_lab.contains("lab: connect-expansion"),
            "an open lab is standing context and is named: {with_lab:?}",
        );
    }
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Everything the bar reads, plus what it reported, so one harness closure can
    /// drive it and the assertions can read both sides.
    struct Bar {
        context: QuestionBarState,
        stage: StageKind,
        stages: StageBundle,
        defs: BTreeMap<u64, DefInfo>,
        /// The last non-`None` report, kept separately from the per-frame return so a
        /// click observed on one frame is not erased by the next quiet redraw.
        reported: Option<QuestionBarPress>,
    }

    /// Written by hand because [`StageKind`] has no `Default` — it is a position in
    /// the pipeline and there is no neutral one.
    impl Default for Bar {
        fn default() -> Self {
            Self {
                context: QuestionBarState::default(),
                stage: StageKind::Flatten,
                stages: StageBundle::default(),
                defs: BTreeMap::new(),
                reported: None,
            }
        }
    }

    /// **Width is not decoration here.** Each row is a single `ui.horizontal`, which
    /// clips rather than wraps, and a clipped widget stays in the accessibility tree
    /// — so a query finds the × and the click silently does nothing, which reads
    /// exactly like "the bar did not report the press".
    fn harness(bar: Bar) -> Harness<'static, Bar> {
        Harness::builder()
            .with_size(egui::Vec2::new(1600.0, 400.0))
            .build_ui_state(
                |ui, b: &mut Bar| {
                    let press = question_bar_ui(
                        ui,
                        &mut b.context,
                        b.stage,
                        &b.stages,
                        &b.defs,
                        Some("MotorWithBrake"),
                        None,
                    );
                    if press.is_some() {
                        b.reported = press;
                    }
                },
                bar,
            )
    }

    fn a_point() -> PointedAt {
        PointedAt {
            seq: 1,
            target: "equations[0]".to_owned(),
            kind: PointKind::Stage,
            stage: Some(StageKind::Flatten),
            request: None,
        }
    }

    /// **The bar's one × drops the point.** It had a second, on the *Following* row,
    /// until finding a variable left the bar on 2026-12-03 (`crate::find_bar`); one
    /// × now, and it reports `ClearPoint`.
    #[test]
    fn the_points_cross_clears_the_point() {
        let context = QuestionBarState {
            pointed_at: Some(a_point()),
            ..Default::default()
        };

        let mut h = harness(Bar {
            context,
            ..Bar::default()
        });
        h.run_steps(2);

        let crosses: Vec<_> = h.get_all_by_label_contains("\u{00d7}").collect();
        assert_eq!(crosses.len(), 1, "one × per assembled row, and one row");
        crosses[0].click();
        h.run_steps(2);
        assert_eq!(h.state().reported, Some(QuestionBarPress::ClearPoint));
    }

    /// **The bar shows nouns. A verb appears only if a gesture declared one.**
    ///
    /// Doug, 2026-11-07, on seeing `Pointing at  causality(explain)`: *"The context bar
    /// is not supposed to presume verbs. It is only supposed to show a bunch of nouns
    /// which I have identified by pointing and clicking with my mouse."* Every point
    /// carried `(explain)` — a dimmed label in parentheses that looked like a control,
    /// was not one, and reported a verb nobody chose.
    ///
    /// **Both halves in one test, so neither can pass alone.** Asserting only the absence
    /// would pass on a bar that rendered no request at all, which would silently lose
    /// the one verb that *is* declared — the debugger's. And the absence is checked on
    /// the word, not the old parenthesised form, so a later rendering such as
    /// `— explain` cannot slip past it.
    #[test]
    fn the_bar_shows_a_noun_and_no_verb_unless_one_was_declared() {
        let mut h = harness(Bar {
            context: QuestionBarState {
                pointed_at: Some(a_point()),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);
        assert!(
            // Exact, not `_contains`, so only the noun's own row can satisfy it. (The
            // question row's `this = equations[0]` preview once contained the text too.)
            h.query_by_label("equations[0]").is_some(),
            "the noun Doug pointed at is shown",
        );
        assert!(
            h.query_by_label_contains("explain").is_none(),
            "pointing declared no verb, so the bar may not attach one",
        );
        assert!(
            h.query_by_label_contains("for the debugger").is_none(),
            "and in particular not the debugger's, which only its menu item declares",
        );

        let declared = PointedAt {
            request: Some(crate::bridge::AskRequest::DebugWhereSet),
            ..a_point()
        };
        let mut h = harness(Bar {
            context: QuestionBarState {
                pointed_at: Some(declared),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("for the debugger").is_some(),
            "a verb the 🐞 menu item declared must still be shown",
        );
    }

    /// **The assembled bar has the empty bar's structure** (Doug, 2026-11-07): the bar's
    /// name, *Question*; then its two halves one level down, *Context* over the rows and
    /// *Text* on the field; and the rows one level further.
    ///
    /// `ui_tests::the_question_bar_is_present_in_every_state` checks the same headings,
    /// but each of its four states has nothing assembled, so it only ever draws `App`'s
    /// empty branch. This is the other branch, with a point, so every row is drawn.
    /// There is no *Following* row since 2026-12-03: finding a variable is navigation
    /// (`crate::find_bar`), not context.
    #[test]
    fn the_assembled_bar_names_both_halves_of_the_question() {
        let mut h = harness(Bar {
            context: QuestionBarState {
                pointed_at: Some(a_point()),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);
        for label in [
            "Question",
            "   Context",
            "      Always       ",
            "      Pointing at  ",
            "   Text",
        ] {
            assert!(
                h.query_by_label(label).is_some(),
                "the assembled bar has no {label:?} label",
            );
        }
        assert!(
            h.query_by_label("      Following    ").is_none(),
            "following is not context any more",
        );
        assert!(
            h.query_by_label("   Ask").is_none(),
            "\"Ask\" names the button, not the field",
        );
    }

    /// **The bar does not say what "this" means** (Doug, 2026-11-07). It showed
    /// `this = <point, else follow, else stage>` beside the field until he removed it:
    /// for him *"this"* often means the whole assembled context, and a resolver that
    /// picks one item is confidently wrong when he means another. Claude asks instead.
    #[test]
    fn the_bar_does_not_resolve_this() {
        let mut h = harness(Bar {
            context: QuestionBarState {
                pointed_at: Some(a_point()),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("this =").is_none(),
            "the bar names a referent for \"this\"; Doug ruled that Claude asks instead",
        );
    }

    /// **Only a real question is sent, and only a sent question clears the field.**
    #[test]
    fn a_question_is_trimmed_and_an_empty_one_is_not_sent() {
        let mut draft = "   why is this singular?  ".to_owned();
        assert_eq!(
            take_question(&mut draft),
            Some("why is this singular?".to_owned())
        );
        assert!(
            draft.is_empty(),
            "a sent question clears the field for the next one"
        );

        let mut blank = "   ".to_owned();
        assert_eq!(
            take_question(&mut blank),
            None,
            "whitespace is not a question"
        );
        assert_eq!(blank, "   ", "and refusing it leaves the field as it was");
    }

    /// **A question typed into the bar is reported.**
    ///
    /// Driven through the real widgets: the text field is found by its role, focused,
    /// typed into, and submitted with Enter, exactly as Doug would. Asserting on the
    /// report rather than on internal state is the point — it is the report `App` acts
    /// on, so a field that rendered but never reported would pass any state check and
    /// still send nothing. (It also asserted the `this =` preview until that was removed,
    /// 2026-11-07; `the_bar_does_not_resolve_this` now asserts its absence.)
    #[test]
    fn the_bar_reports_a_typed_question() {
        let mut h = harness(Bar {
            context: QuestionBarState {
                pointed_at: Some(a_point()),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);

        let field = h.get_by_role(egui::accesskit::Role::TextInput);
        field.focus();
        h.run_steps(1);
        h.get_by_role(egui::accesskit::Role::TextInput)
            .type_text("why is this singular?");
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);

        assert_eq!(
            h.state().reported,
            Some(QuestionBarPress::Ask("why is this singular?".to_owned())),
            "Enter in the field reports the question for App to write",
        );
        assert!(
            h.state().context.question_draft.is_empty(),
            "and the field is cleared for the next one"
        );
    }

    /// The non-vacuity guard the other three need: without it, a bar that reported a
    /// press on every frame would pass all of them.
    #[test]
    fn drawing_the_bar_without_clicking_reports_nothing() {
        let context = QuestionBarState {
            pointed_at: Some(a_point()),
            ..Default::default()
        };

        let mut h = harness(Bar {
            context,
            ..Bar::default()
        });
        h.run_steps(4);

        assert_eq!(h.state().reported, None);
    }
}
