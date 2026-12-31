//! **`hrw://` links**: the verbs, how each is written, and what a link names. No drawing,
//! and nothing here carries a link out: each window does that in its own way.
//!
//! These were in `App` until 2026-12-10, when the GPUI window (`hrw/gpui`) needed them
//! too. Their tests are in `src/links/tests.rs`.

use std::path::Path;

use crate::bridge::{self, Seg};
use crate::stage_view::*;
use crate::worker::StageKind;

/// A sub-view within a stage, addressable by an `hrw://` link.
///
/// **The slugs are exactly the names the capture emits** (`structural_view_name`,
/// `flatten_view_name`, `events_view_name`), which is #42's design
/// principle applied: `hrw://` should express any noun `focus.json` can describe, so
/// the two directions share one vocabulary rather than inventing a second.
///
/// Added 2026-07-29 to close a lab hole. Links reached a stage tab and no further,
/// so every animation and custom view — all of them one level below a stage — had to
/// be handed off in prose ("same tab → now click **Incidence**"). The first lab had
/// two working links and four such hand-offs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubView {
    Structural(StructuralView),
    Flatten(FlattenView),
    Dae(DaeView),
    Events(EventsView),
    Instantiate(InstantiateView),
    Simplify(SimplifyView),
    /// A stage's Summary tab, on every stage but Structural and Index Reduction (whose
    /// Summary is `StructuralView::Summary`).
    Summary,
    /// Parse's compile-unit view: every file's tree (`stage_view::UNIT_VIEW`).
    ParseUnit,
}

impl SubView {
    /// The slug this sub-view is written as in an `hrw://` link.
    ///
    /// **The canonical inverse of [`Self::from_slug`]**, and it dispatches to the very
    /// functions the *capture* uses (`structural_view_name` and friends) rather than
    /// repeating the strings. That is what makes "the link vocabulary equals the capture
    /// vocabulary" true by construction instead of by assertion.
    ///
    /// Added 2026-07-30. `from_slug` had existed without an inverse — the same gap that
    /// let the stage vocabulary drift into four hand-written copies, one of which
    /// disagreed with the other three.
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Structural(v) => structural_view_name(*v),
            Self::Flatten(v) => flatten_view_name(*v),
            Self::Dae(v) => dae_view_name(*v),
            Self::Events(v) => events_view_name(*v),
            Self::Instantiate(v) => instantiate_view_name(*v),
            Self::Simplify(v) => simplify_view_name(*v),
            Self::Summary => crate::stage_view::SUMMARY_LABEL,
            Self::ParseUnit => crate::stage_view::UNIT_VIEW,
        }
    }

    /// Resolve a slug against the stage it appears under.
    ///
    /// Stage-scoped rather than global because the same slug means different things
    /// in different stages — `Tree` exists under four of them — and because a link
    /// naming a sub-view the stage does not have should fail to parse rather than
    /// navigate somewhere surprising.
    pub fn from_slug(stage: StageKind, slug: &str) -> Option<Self> {
        // Every stage's Summary tab (Doug, 2026-12-04); Structural's is its own variant.
        // Not Simulation: its Summary is drawn by the Simulation pane, which applies no
        // pending sub-view, so a link there would wait and fire on a later stage.
        if slug == crate::stage_view::SUMMARY_LABEL
            && !matches!(
                stage,
                StageKind::Structural | StageKind::IndexReduction | StageKind::Simulation
            )
        {
            return Some(Self::Summary);
        }
        Some(match stage {
            StageKind::Parse if slug == crate::stage_view::UNIT_VIEW => Self::ParseUnit,
            StageKind::Structural | StageKind::IndexReduction => Self::Structural(match slug {
                "Summary" => StructuralView::Summary,
                "SpyPlot" => StructuralView::SpyPlot,
                "Incidence" => StructuralView::Incidence,
                "MatchingAnim" => StructuralView::MatchingAnim,
                "TarjanAnim" => StructuralView::TarjanAnim,
                "TearingAnim" => StructuralView::TearingAnim,
                "Animate" => StructuralView::Animate,
                "Tree" => StructuralView::Tree,
                _ => return None,
            }),
            StageKind::Flatten => Self::Flatten(match slug {
                "FlatEquations" => FlattenView::FlatEquations,
                "Connections" => FlattenView::Connections,
                "Tree" => FlattenView::Tree,
                _ => return None,
            }),
            // The equation sheet moved here from Flatten on 2026-12-04 (it is built from
            // the DAE), keeping its slug. Its Source Map sibling went the same day.
            StageKind::Dae => Self::Dae(match slug {
                "EquationSheet" => DaeView::Equations,
                "Tree" => DaeView::Tree,
                _ => return None,
            }),
            StageKind::Events => Self::Events(match slug {
                "PreLowering" => EventsView::PreLowering,
                "Tree" => EventsView::Tree,
                _ => return None,
            }),
            StageKind::Instantiate => Self::Instantiate(match slug {
                "Anatomy" => InstantiateView::Anatomy,
                "Tree" => InstantiateView::Tree,
                _ => return None,
            }),
            StageKind::Simplify => Self::Simplify(match slug {
                "Transforms" => SimplifyView::Transforms,
                "Tree" => SimplifyView::Tree,
                _ => return None,
            }),
            // Stages with no sub-views: a link naming one is malformed.
            // **Initialization joined them 2026-11-04**, when `InitView` went: its
            // only non-tree sub-view read the `ic_plan` solve sequence, which
            // v0.10.0 does not publish. A link saying `Initialization/Tree/node/...`
            // now fails to parse rather than naming the stage's only view, which is
            // how every other tree-only stage already behaves.
            _ => return None,
        })
    }
}

/// Navigation action parsed from an `hrw://` URI in lab or narrative markdown.
///
/// **`PartialEq` but not `Eq`**, since `Simulate` carries a stop time in seconds and `f64`
/// is not `Eq`. Nothing here is a map key or needs total equality; the tests compare parsed
/// links with `==`, which `PartialEq` gives.
#[derive(Debug, PartialEq)]
pub enum HrwLink {
    /// `hrw://breakpoint/<anchor>` — **arm a source breakpoint the reader would
    /// otherwise set by hand.**
    ///
    /// Doug, 2026-08-08, running `matching-live.md`: *"Having to manually set
    /// breakpoints is friction. I'd like to instead click on links to set
    /// breakpoints."* A live lab cannot avoid breakpoints — they are the
    /// instrument — but it can stop making the reader transcribe a line number
    /// into a gutter while holding the lab in their other hand.
    ///
    /// **The anchor is named, and the line is resolved at click time** from
    /// [`crate::matching_ledger::anchor_by_name`], which locates it by what the
    /// line *says*. This is `OpenLab`'s slug decision applied again: a number
    /// in prose rots silently, a name does not. Here the link cannot even go
    /// stale, because nothing about the line is stored in it.
    ///
    /// **A name that resolves to no anchor does not parse**, so
    /// `fixture_lab_links_all_resolve` fails on a typo or on an anchor whose
    /// locating fragment was edited away — the lab is checked at test time
    /// rather than discovered broken mid-run.
    ///
    /// **Add-only** (`bridge::arm_source_breakpoint`): `docs/ideas.md` #74 makes
    /// removal a one-way door, so a toggle would break the next click.
    ArmBreakpoint(String),
    /// `hrw://breakpoint/src/<path>#<symbol>` — **arm a breakpoint at a function in
    /// Rumoca's or HRW's code** (`docs/ideas.md` #103, 2026-12-24): a walk stop's way to
    /// let Doug step through the code it describes. Resolved like `hrw://src`
    /// ([`crate::bridge::resolve_breakpoint`]): a Rust or C++ file under the workspace and a
    /// symbol defined in it, whose line the breakpoint goes on. Add-only, as
    /// [`Self::ArmBreakpoint`] is.
    ArmBreakpointInCode(String),
    /// `hrw://load/<Model>` — load and compile a model by name.
    LoadModel(String),
    /// `hrw://stage/<Stage>[/<SubView>]` — switch to a stage tab, optionally to a
    /// sub-view within it (model already loaded).
    SwitchStage(StageKind, Option<SubView>),
    /// `hrw://load/<Model>/<Stage>[/<SubView>]` — load a model, then switch.
    LoadAndSwitch(String, StageKind, Option<SubView>),
    /// `hrw://source[/<line>]` — show the Modelica source, optionally scrolled to a
    /// 1-based line.
    ///
    /// Added 2026-07-29 to close a lab hole: two labs had to *quote* a source line
    /// ("reported at line 9, `connect(src.n, gnd.p);`") because nothing could point at
    /// one. Quoting is a prose workaround, which is the quiet-hole species that
    /// accumulates unnoticed — see the lab-holes table in `docs/tech-debt.md`.
    ShowSource(Option<u32>),
    /// `hrw://stage/<Stage>/<SubView>/equation/<n>` — go to a canvas view and **aim
    /// the camera** at equation `n`, so a stop can say "watch this equation" and put it
    /// in front of the reader.
    ///
    /// **0-based, unlike `frame`** — deliberately. Each verb matches how *its* thing is
    /// displayed: equations appear as `f_x[46]` counting from zero, frames appear as
    /// "Frame 3/11" counting from one. Making the two verbs uniform would force one of
    /// them to disagree with the screen. Agreeing with the display is the rule; agreeing
    /// with each other is not.
    ///
    /// **The noun is `equation`, not `node`.** Tarjan's view draws equations as graph
    /// nodes, so "node" was the tempting word — but the matrix views index the same
    /// thing as a row, and the IR calls it `f_x[n]`. A verb shared by four views needs
    /// the vocabulary they share, or the capture and the link drift apart exactly as
    /// the stage slug did.
    ///
    /// Added 2026-07-29. Until then a lab could name a *view* but not a place inside
    /// it, which is where a canvas view's content actually lives: `ideas.md` #42 listed
    /// camera aiming as the biggest missing capability for canvas-backed stops.
    ///
    /// Only meaningful for the canvas-backed views. A text or grid view has no camera,
    /// so the link still navigates and the aim is simply ignored rather than failing
    /// the stop — a lab degrading to "the right view, not aimed" beats one that
    /// silently does nothing.
    AimAtEquation(StageKind, SubView, usize),
    /// `hrw://stage/<Stage>/<SubView>/frame/<n>` — go to an animated view and **stop on
    /// frame `n`**, so a lab can point at the moment a decision is made rather than at
    /// the view containing it.
    ///
    /// The moment is where a replay's content lives: "the algorithm gives up here",
    /// "this is the tear that cascades". Naming only the view leaves the reader to find
    /// it by scrubbing.
    SeekFrame(StageKind, SubView, usize),
    /// `hrw://stage/<Stage>/<SubView>/node/<path>` — open a stage tree and **point at a
    /// node**, expanding its ancestors and scrolling it into view.
    ///
    /// `<path>` is exactly what a capture writes: `error.unmatched_unknowns[0]`. See
    /// `bridge::parse_path`, the documented inverse of `bridge::describe_path`.
    ///
    /// This was the last and largest parity gap. A node path is the capture's **richest
    /// noun** — it is what a left-click produces, and what most of Doug's questions have
    /// been about — and until 2026-07-29 a lab could open a tree but not point into it.
    ///
    /// **The sub-view is optional, and omitting it is the only form that works for five
    /// stages.** Parse, Resolve, Instantiate, Typecheck and DAE render one generic tree
    /// and have no `SubView` variants at all, so a four-segment
    /// `stage/<Stage>/<SubView>/node/<path>` cannot name a node in any of them.
    /// `SwitchStage` had carried an `Option<SubView>` since it was written; this one did
    /// not, and the asymmetry meant **the richest noun was unavailable on the stages with
    /// the least else to point at.**
    ///
    /// Found 2026-08-03 while rewriting `docs/fixture-labs/dae-construction.md` against
    /// the new DAE tab: every `hrw://stage/Dae/Tree/node/…` in it failed to parse, and
    /// `fixture_lab_links_all_resolve` said so before the lab was ever run — the
    /// case the link checker exists for.
    PointAtNode(StageKind, Option<SubView>, Vec<Seg>),
    /// `hrw://follow/<name>` — follow an identifier, as a right-click Follow would.
    ///
    /// The other half of the composition primitives: the capture has always carried a
    /// `tracking` section, and no link could set one. A stop can now say "follow
    /// `emf.phi` and watch where it goes", which is the gesture the cross-stage view was
    /// built for.
    Follow(String),
    /// `hrw://simulate` — run the model. `hrw://simulate/<seconds>` sets the stop time first.
    ///
    /// Doug, 2026-09-04, after a walk through `v` that ended at the Simulation tab:
    /// *"we need to enable the Answer (link) to start the simulation."* The pane starts
    /// nothing by design — *Start simulation* is the only control — so an Answer could take a
    /// reader to the plot and then had to say *"now press the button"*, which is the one
    /// instruction in a click-through walk that is not a click.
    ///
    /// # Why the stop time is part of the link
    ///
    /// An Answer that quotes trajectory numbers is quoting them **at a stop time**, and the
    /// slider is state the reader may have moved. Without `<seconds>` the honest version of
    /// such an Answer has to hedge — *"if you have moved it, your numbers will differ"* —
    /// which it did. With it, the link states the condition its own figures were taken
    /// under.
    ///
    /// # And why it refuses rather than clamps
    ///
    /// The slider's range is 0.1..=20.0. A link asking for 100 s is **refused with a notice
    /// naming the range**, because clamping would run 20 s and report success, leaving the
    /// reader comparing an Answer's numbers against a different simulation. That is the
    /// confidently-wrong shape this repository spends most of its rules on, and a refusal
    /// is the same choice `PointAtNode` makes for a path that does not resolve.
    Simulate(Option<f64>),
    /// `hrw://plot/<name>,<name>…[?from=<t>&to=<t>]` — put exactly these curves on the
    /// run's plot, over this time window, with the height fitted to them, as a walk's plot
    /// stop does (Doug, 2026-12-23: an answer that speaks of curves should set them up,
    /// rather than describe where to click). Without `from` and `to`, the whole run.
    ///
    /// **Refused whole, never half-applied**: no run on screen, a name the run does not
    /// have, or an empty window each leave the plots as they were and say why by name.
    /// Showing the curves that do exist and dropping one silently would set up a plot the
    /// answer did not describe.
    Plot {
        names: Vec<String>,
        from: Option<f64>,
        to: Option<f64>,
    },
    /// `hrw://walk/<name.json>` — open a walk Claude wrote in the chat, a file in the bridge
    /// folder's `walks/`, in the walk panel (Doug, 2026-12-23: walks are HRW's data, so the
    /// window has no file chooser for them; the walks HRW writes are in the panel's
    /// chooser). One plain file name, never a path, so a link reaches nothing else.
    OpenWalk(String),
    /// `hrw://notebook/<name.nb>` — open a Wolfram notebook in Wolfram Desktop.
    ///
    /// The cross-platform labs route through a notebook, and a plain markdown link to
    /// one is handed to the *browser* — which does nothing useful with a `.nb`. Doug hit
    /// exactly that on the first cross-platform lab (2026-07-30). A lab should drive
    /// the reader to the stop, not tell him to go and find the file.
    ///
    /// The name is resolved by `bridge::resolve_notebook`, which restricts it to a file
    /// name in one of two known directories.
    OpenNotebook(String),
    /// `hrw://doc/<name.md>` — open a repository document **in VS Code**.
    ///
    /// Doug, 2026-08-31: *"the link for upstream-issues.md causes an attempt to open the
    /// file in Chrome instead of attempting to open the file in VS Code."* Five labs
    /// carried `[upstream-issues.md](../upstream-issues.md)`, and a relative markdown
    /// link is handed to the OS as a URL.
    ///
    /// **`open_with_os` would not have fixed it**, which is why this verb does not reuse
    /// it: the OS association for `.md` is whatever the machine says, and on this one it
    /// is Chrome. A prose document opened in a browser is not wrong so much as useless —
    /// it renders raw markdown and cannot be edited, and editing is what he is there for.
    /// So this spawns `code` explicitly.
    OpenDoc(String),
    /// `hrw://src/<path>[#<symbol>]` — open a workspace source file **in VS Code**, at
    /// the symbol's line when one is named. The symbol may be Rust's or C++'s, and
    /// `#line:<text>` names the one line that reads so ([`crate::bridge::resolve_source`]).
    ///
    /// # The verb the code-grounding agreement needs
    ///
    /// Doug, 2026-08-31, pointing at *"`connections/mod.rs` uses union-find"*: *"This
    /// reference and others like it would be much more helpful as links to the code files
    /// in VS Code."* The day's earlier agreement was that lab claims are **grounded in
    /// Rumoca's code** rather than abstractly mathematical — and the moment prose started
    /// naming `connect_primitive_vars` and `generate_equality_equations`, every one of
    /// those names became somewhere he wants to go. A name he cannot reach is a
    /// citation; a name he can click is the source.
    ///
    /// **The link carries a symbol, never a line.** `bridge::resolve_source` computes the
    /// line from the file at click time, so the link cannot rot the way
    /// `docs/tech-debt.md`'s `worker.rs:3434` citation did *inside a day*. Same decision
    /// as `ArmBreakpoint` and `OpenLab`'s slugs, for the same reason.
    ///
    /// **And it is checked**, which is the half that makes grounding pay: a symbol
    /// renamed out of the source fails `doc_citations::lab_source_links_resolve` in the
    /// FAST suite, so the lab breaks in a test rather than under Doug's cursor. That is
    /// the mechanical return promised when the agreement was recorded — a claim naming
    /// `generate_equality_equations` can be wired into the gate, while a claim about
    /// "graphs" never could.
    OpenSource(String),
    /// `hrw://page/<path>[#<scenario>[/<moment>]]` — open one of HRW's own web pages **in the
    /// browser**, at a moment of a recorded run when one is named (2026-12-31, for walks that
    /// send the reader to `examples/cosim/timelines.html`). The path is from `hrw/`, and a
    /// place the page does not have is refused ([`crate::bridge::resolve_page`]).
    OpenPage(String),
    /// `hrw://systemmodeler/<Model>` — open a model in Wolfram System Modeler.
    ///
    /// **The adjudicator verb.** System Modeler is an independent Modelica
    /// implementation, so "SM rejects this model that Rumoca accepts" is the strongest
    /// claim a lab can make — see `docs/upstream-issues.md` #2, which exists because of
    /// exactly that comparison.
    ///
    /// No new mechanism: the System Modeler installer already associates `.mo` with
    /// `ModelCenter.exe` (verified 2026-07-30), so this is the same OS hand-off that
    /// opens a notebook. HRW never learns where System Modeler lives.
    OpenInSystemModeler(String),
    /// `hrw://window/<slug>` — open one of HRW's floating windows.
    ///
    /// # The verb exists to close a hole in what Claude can SEE
    ///
    /// `CLAUDE.md`'s *Claude can now look at the window* records the screenshot
    /// instrument as **the only one that sees the painter-drawn half of HRW** — tab
    /// rows, matrices, animations — which `egui_kittest` could not see at all (in the
    /// egui window, deleted 2026-12-11). It drives
    /// HRW by writing `hrw://` links to `.hrw-bridge/screenshot-request.json`, which go
    /// through the same `dispatch_hrw_link` a click does.
    ///
    /// **So every verb was a route to a pane, and HRW's three floating windows had
    /// none.** `show_settings`, `show_help` and `show_about` start `false` and are set
    /// only by a menu item, and the harness cannot open a menu. The consequence showed up
    /// on 2026-11-05: Doug reported the Settings banner stopping short of the window,
    /// Claude fixed it with three rect-level assertions and **could not look at the
    /// result** — the one claim that settles a layout question was the one unavailable.
    ///
    /// Doug's ruling the same day: *"we will always make time to stop and fix defects …
    /// fix the testing blind spot."*
    ///
    /// # Why a window verb rather than a settings verb
    ///
    /// A `hrw://settings` would have been shorter and would have left the other two
    /// windows exactly as unreachable — the shape this repository keeps paying for, an
    /// exhaustive-list-written-when-there-was-one-thing. [`FloatingWindow::ALL`] is the
    /// roster, `requires_model` matches on the link exhaustively, and the
    /// window's `every_dialog_opens_fits_and_closes` (`gpui/tests/window.rs`) opens each
    /// by its link, so a window that forgets to join fails by name.
    ///
    /// **Opening only, never closing.** Same decision as [`Self::ArmBreakpoint`]: a
    /// toggle makes the second click of a two-link sequence undo the first, and a
    /// screenshot request carrying a list of links is exactly that sequence.
    OpenWindow(FloatingWindow),
}

/// **HRW's floating windows, as a roster** — every window opened from the menu bar
/// rather than laid out in a panel.
///
/// Exists so [`HrwLink::OpenWindow`] can name one. They are chrome rather than
/// views of a model, which is why they were the last thing in HRW unreachable by a link
/// and therefore invisible to the screenshot instrument.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FloatingWindow {
    /// File ▸ Settings… — zoom, test-model directory, library source roots.
    Settings,
    /// Help ▸ Using HRW… — the short orientation text.
    UsingHrw,
    /// Help ▸ About HRW… — version and provenance.
    About,
    /// File ▸ Open library model… — the MSL corpus, filtered, to open one from
    /// (2026-12-04, with the model list's removal).
    OpenLibrary,
}

impl FloatingWindow {
    /// Every variant. **A roster, not a list written in prose** — see
    /// `CLAUDE.md`'s rule about `StageKind::ALL`, which this follows for the same
    /// reason: a new window must fail a test rather than be silently unreachable.
    pub const ALL: [Self; 4] = [
        Self::Settings,
        Self::UsingHrw,
        Self::About,
        Self::OpenLibrary,
    ];

    /// The slug a link spells it with. Lower-case and hyphenated, like a stage slug.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::UsingHrw => "using-hrw",
            Self::About => "about",
            Self::OpenLibrary => "open-library",
        }
    }

    /// Parsed from a link's segment. Derived from [`Self::ALL`] rather than written as a
    /// second match, so a variant cannot be parseable-but-unlisted or the reverse.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.slug() == slug)
    }

    /// **The title the window paints on the dialog** (`hrw/gpui/src/window/dialogs.rs`).
    /// In the egui window (deleted 2026-12-11) it was also the handle a test identified it
    /// by, since `egui::Window::new(title)` keyed its area on the title; the GPUI window's
    /// tests find a dialog by `dialog:<slug>` instead.
    pub fn title(self) -> &'static str {
        match self {
            Self::Settings => "Settings",
            Self::UsingHrw => "Using HRW",
            Self::About => "About HRW Observatory",
            Self::OpenLibrary => "Open library model",
        }
    }
}

impl HrwLink {
    /// Whether this link needs a model already loaded.
    ///
    /// Doug clicked a lab's *fourth* stop first, without the first three, and nothing
    /// happened. With no model the whole stage area returns early, so a stage link
    /// set state that nothing consumed — silently, which is the failure mode every other
    /// verb has been taught to avoid.
    ///
    /// The ones that do **not** need a model are the ones that make sense on their
    /// own, and they are the list below rather than a count in this sentence. It said
    /// *"the three"* until 2026-08-23, by which time the list held **six** — the two
    /// load verbs and a notebook, plus System Modeler, opening a lab and arming a
    /// breakpoint, each added with its own reason and none of them updating the number
    /// here. A count in prose beside the list it counts is the cheapest thing in this
    /// repository to leave stale.
    ///
    /// # An exhaustive match, because both list shapes failed the same way twice
    ///
    /// This was a **deny-list** — `!matches!(self, …exemptions…)` — and its hazard is
    /// that a *new* verb needs a model unless someone remembers to add it, so a form
    /// needing none is refused by default with a notice about loading a model that has
    /// nothing to do with what was clicked. It has now produced that bug twice, and
    /// **Doug reported it both times, in nearly the same words:**
    ///
    /// - **2026-08-05, `OpenLab`** — *"The links in the 'Claude's answer' lab do not
    ///   work."*
    /// - **2026-08-31, `OpenDoc`** — the new `hrw://doc/` verb shipped with a green gate,
    ///   907 tests, and clicking the link Doug had just asked for showed *"no specimen
    ///   loaded — this stop needs one."*
    ///
    /// **An allow-list is not the fix and was correctly refused** the first time: it fails
    /// the other way, letting a verb that *does* need a model through to half-apply
    /// itself, which is the worse direction. The error was treating those two as the only
    /// options. **An exhaustive match with no wildcard defaults neither way** — it refuses
    /// to compile until the new variant is ruled on, which is the only shape where
    /// forgetting is not a possible outcome.
    ///
    /// **What was there instead was a test that named a guarantee it did not deliver.**
    /// `link_verbs_declare_whether_they_need_a_model` hand-lists four verbs, so it can
    /// only ever check the ones someone already thought about; the sentence claiming it
    /// *"enforces rather than leaving to memory"* was false the day it was written, and it
    /// is why the second occurrence was not caught. **A test over a hand-written list of
    /// siblings cannot see a new sibling** — that is the column-read audit's whole subject,
    /// and here the compiler does it for free.
    ///
    /// **Do not add a `_ =>` arm.** It would restore the exact defect, silently, and
    /// nothing downstream would fail.
    pub fn requires_model(&self) -> bool {
        match self {
            // Loading IS the act; requiring a load first would be circular.
            Self::LoadModel(_) | Self::LoadAndSwitch(..) => false,
            // Opening a document — a doc, a notebook, a System Modeler model —
            // is navigation between FILES. No model need be loaded to read one, and
            // `OpenDoc` sitting in this group is the fix for 2026-08-31.
            Self::OpenNotebook(_)
            | Self::OpenDoc(_)
            | Self::OpenSource(_)
            | Self::OpenPage(_)
            | Self::OpenInSystemModeler(_) => false,
            // Arming a breakpoint targets Rumoca's source, not the model — and a reader
            // may well want the breakpoints in place *before* loading a model, which
            // is exactly what `matching-live.md` warns them not to do the other way
            // round.
            Self::ArmBreakpoint(_) | Self::ArmBreakpointInCode(_) => false,
            // A floating window is **chrome**: Settings, Using HRW and About say nothing
            // about a model and are reachable from the menu with nothing loaded. Making
            // one need a model would reproduce 2026-08-31 exactly — a notice about
            // loading a model in answer to a click that had nothing to do with one.
            Self::OpenWindow(_) => false,
            // Everything below acts ON a loaded model: it selects a stage's view, aims at
            // one of its equations, seeks a frame of its captured run, points at a node of
            // its IR, or follows one of its identifiers. With nothing loaded there is no
            // referent, and half-applying would leave a pending state that fires later —
            // sending the reader somewhere no link pointed.
            Self::SwitchStage(..)
            | Self::ShowSource(_)
            | Self::AimAtEquation(..)
            | Self::SeekFrame(..)
            | Self::PointAtNode(..)
            | Self::Follow(_)
            // Simulating needs a model to simulate, and `simulate_from_link` says so by
            // name rather than starting a run of nothing.
            | Self::Simulate(_)
            // A plot is of a model's run.
            | Self::Plot { .. }
            // A walk is through a model's compile.
            | Self::OpenWalk(_) => true,
        }
    }

    /// One line naming what this link does, for the action trail.
    ///
    /// Reconstructs the canonical URL rather than `Debug`-printing the enum: the trail
    /// is read by Claude alongside the lab markdown, and matching the lab's own text
    /// is what makes "Doug clicked Station 3" legible at a glance.
    pub fn describe(&self) -> String {
        match self {
            Self::LoadModel(name) => format!("load/{name}"),
            Self::SwitchStage(kind, None) => format!("stage/{}", kind.slug()),
            Self::SwitchStage(kind, Some(sub)) => {
                format!("stage/{}/{}", kind.slug(), sub.slug())
            }
            Self::LoadAndSwitch(name, kind, None) => format!("load/{name}/{}", kind.slug()),
            Self::LoadAndSwitch(name, kind, Some(sub)) => {
                format!("load/{name}/{}/{}", kind.slug(), sub.slug())
            }
            Self::ShowSource(None) => "source".to_owned(),
            Self::ShowSource(Some(line)) => format!("source/{line}"),
            Self::AimAtEquation(kind, sub, n) => {
                format!("stage/{}/{}/equation/{n}", kind.slug(), sub.slug())
            }
            Self::SeekFrame(kind, sub, n) => {
                // +1 back to the 1-based form the link was written in.
                format!("stage/{}/{}/frame/{}", kind.slug(), sub.slug(), n + 1)
            }
            Self::PointAtNode(kind, None, path) => {
                format!("stage/{}/node/{}", kind.slug(), bridge::describe_path(path))
            }
            Self::PointAtNode(kind, Some(sub), path) => format!(
                "stage/{}/{}/node/{}",
                kind.slug(),
                sub.slug(),
                bridge::describe_path(path),
            ),
            Self::Follow(name) => format!("follow/{name}"),
            Self::Simulate(None) => "simulate".to_owned(),
            Self::Simulate(Some(t)) => format!("simulate/{t}"),
            Self::Plot { names, from, to } => {
                let window = match (from, to) {
                    (Some(from), Some(to)) => format!("?from={from}&to={to}"),
                    (Some(from), None) => format!("?from={from}"),
                    (None, Some(to)) => format!("?to={to}"),
                    (None, None) => String::new(),
                };
                format!("plot/{}{window}", names.join(","))
            }
            Self::OpenWalk(name) => format!("walk/{name}"),
            Self::OpenNotebook(name) => format!("notebook/{name}"),
            Self::OpenDoc(name) => format!("doc/{name}"),
            Self::OpenSource(target) => format!("src/{target}"),
            Self::OpenPage(target) => format!("page/{target}"),
            Self::OpenInSystemModeler(name) => format!("systemmodeler/{name}"),
            Self::ArmBreakpoint(name) => format!("breakpoint/{name}"),
            Self::ArmBreakpointInCode(target) => format!("breakpoint/src/{target}"),
            Self::OpenWindow(w) => format!("window/{}", w.slug()),
        }
    }
}

/// `<name>,<name>…[?from=<t>&to=<t>]`, the tail of a plot link. `None` for no names, an
/// empty name, a key other than `from` and `to`, or a time that is not a finite number
/// (`NaN` and `inf` parse as numbers, and passed the window's check): a link
/// that does not parse reports as unknown rather than doing half of what it says.
fn parse_plot(rest: &str) -> Option<HrwLink> {
    let (names, query) = match rest.split_once('?') {
        Some((names, query)) => (names, Some(query)),
        None => (rest, None),
    };
    let names: Vec<String> = names.split(',').map(|n| n.trim().to_owned()).collect();
    if names.iter().any(String::is_empty) {
        return None;
    }
    let (mut from, mut to) = (None, None);
    for pair in query.into_iter().flat_map(|q| q.split('&')) {
        let (key, value) = pair.split_once('=')?;
        let value = value.parse::<f64>().ok().filter(|v| v.is_finite())?;
        match key {
            "from" => from = Some(value),
            "to" => to = Some(value),
            _ => return None,
        }
    }
    Some(HrwLink::Plot { names, from, to })
}

/// A walk link's file name: one `.json` file in `walks/`, with no folder in it.
fn is_walk_file_name(name: &str) -> bool {
    name.len() > ".json".len()
        && name.ends_with(".json")
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with('.')
}

/// Parse an `hrw://` URL into a navigation action, or `None` if malformed.
pub fn parse_hrw_link(url: &str) -> Option<HrwLink> {
    let path = url.strip_prefix("hrw://")?;
    // 5, not 4: the node form (`stage/<Stage>/<View>/node/<n>`) is five segments.
    // With a cap of 4 the trailing `node/<n>` glommed into one segment and the link
    // silently failed to parse — a link that does nothing is the worst outcome in a
    // lab, since nothing on screen says why.
    let parts: Vec<&str> = path.splitn(5, '/').collect();
    match parts.as_slice() {
        ["load", model_name, stage, view] => {
            let kind = StageKind::from_slug(stage)?;
            let sub = SubView::from_slug(kind, view)?;
            Some(HrwLink::LoadAndSwitch(
                (*model_name).to_owned(),
                kind,
                Some(sub),
            ))
        }
        ["load", model_name, stage] => {
            let kind = StageKind::from_slug(stage)?;
            Some(HrwLink::LoadAndSwitch((*model_name).to_owned(), kind, None))
        }
        ["load", model_name] => Some(HrwLink::LoadModel((*model_name).to_owned())),
        // **Validated here, not at dispatch.** An unknown anchor failing to
        // parse is what puts `fixture_lab_links_all_resolve` in front of it, so
        // a renamed anchor breaks the suite instead of a run.
        // A breakpoint in the code, by path and symbol (resolved at use, and by the walk
        // check before a walk can carry one).
        ["breakpoint", "src", rest @ ..] if !rest.is_empty() => {
            Some(HrwLink::ArmBreakpointInCode(rest.join("/")))
        }
        ["breakpoint", name] if crate::matching_ledger::anchor_by_name(name).is_some() => {
            Some(HrwLink::ArmBreakpoint((*name).to_owned()))
        }
        ["stage", stage, view] => {
            let kind = StageKind::from_slug(stage)?;
            let sub = SubView::from_slug(kind, view)?;
            Some(HrwLink::SwitchStage(kind, Some(sub)))
        }
        ["stage", stage] => {
            let kind = StageKind::from_slug(stage)?;
            Some(HrwLink::SwitchStage(kind, None))
        }
        // Longest patterns first: `splitn` caps the segment count, so the node form
        // must be matched before the shorter stage forms can swallow it.
        ["follow", name] => Some(HrwLink::Follow((*name).to_owned())),
        ["walk", name] if is_walk_file_name(name) => Some(HrwLink::OpenWalk((*name).to_owned())),
        ["plot", rest] => parse_plot(rest),
        ["simulate"] => Some(HrwLink::Simulate(None)),
        // Parsed here, range-checked at dispatch. A non-numeric tail fails to parse and the
        // link reports as unknown; an out-of-range number parses and is refused by name, so
        // the two failures read differently to whoever wrote the link.
        ["simulate", seconds] => seconds
            .parse::<f64>()
            .ok()
            .map(|t| HrwLink::Simulate(Some(t))),
        // A non-empty name: `hrw://notebook/` alone names nothing, and accepting it
        // meant a prose mention of the verb parsed as a link to an unnamed file.
        ["systemmodeler", name] if !name.is_empty() => {
            Some(HrwLink::OpenInSystemModeler((*name).to_owned()))
        }
        ["notebook", name] if !name.is_empty() => Some(HrwLink::OpenNotebook((*name).to_owned())),
        // **An unknown slug does not parse**, so a link naming a window HRW does not
        // have reads as an unknown link rather than silently opening nothing — the same
        // choice `breakpoint` makes for an unknown anchor, and it is what lets
        // `fixture_lab_links_all_resolve` see the typo.
        ["window", name] => FloatingWindow::from_slug(name).map(HrwLink::OpenWindow),
        // **Rest-joined, because docs nest.** A notebook is a bare file name; a document
        // may be `lectures/lecture-01-euler.md`, so the tail is rejoined
        // rather than matched as one segment. `bridge::resolve_doc` refuses `..`.
        ["doc", rest @ ..] if !rest.is_empty() => {
            let name = rest.join("/");
            (!name.is_empty()).then_some(HrwLink::OpenDoc(name))
        }
        // Rest-joined for the same reason as `doc`, and more so — a source path is
        // always several segments deep. The `#<symbol>` tail rides along inside the
        // final segment untouched; `bridge::resolve_source` splits it.
        ["src", rest @ ..] if !rest.is_empty() => {
            let target = rest.join("/");
            (!target.is_empty()).then_some(HrwLink::OpenSource(target))
        }
        ["page", rest @ ..] if !rest.is_empty() => {
            let target = rest.join("/");
            (!target.is_empty()).then_some(HrwLink::OpenPage(target))
        }
        ["stage", stage, view, "node", path] => {
            let kind = StageKind::from_slug(stage)?;
            Some(HrwLink::PointAtNode(
                kind,
                Some(SubView::from_slug(kind, view)?),
                bridge::parse_path(path)?,
            ))
        }
        // **Without a sub-view — the only form the five tree-only stages can use.**
        // Deliberately not a fallback for a *misspelled* sub-view: that string would
        // have to parse as a path segment, and `parse_path` rejects what is not one.
        // A typo'd view slug still fails the arm above and then fails here, which is
        // the behaviour a lab author needs — a link that silently degraded to
        // "somewhere in the stage" is the quiet-wrong-place failure the checker
        // cannot see.
        ["stage", stage, "node", path] => Some(HrwLink::PointAtNode(
            StageKind::from_slug(stage)?,
            None,
            bridge::parse_path(path)?,
        )),
        ["stage", stage, view, "frame", n] => {
            let kind = StageKind::from_slug(stage)?;
            // **1-based, matching the frame counter on screen** ("Frame 3/11"). Links
            // were 0-based until 2026-07-29, so a lab saying `frame/40` landed on a
            // view reading "41" — the link vocabulary and the display disagreeing about
            // the same noun, which is the drift the parity audit exists to catch. The
            // fixture lab had the discrepancy *written into it* as a parenthetical,
            // which is documenting a bug rather than fixing it.
            //
            // `checked_sub(1)` rejects `frame/0` for free: under 1-based numbering there
            // is no frame zero, and a link saying so is a mistake worth surfacing.
            Some(HrwLink::SeekFrame(
                kind,
                SubView::from_slug(kind, view)?,
                n.parse::<usize>().ok()?.checked_sub(1)?,
            ))
        }
        ["stage", stage, view, "equation", n] => {
            let kind = StageKind::from_slug(stage)?;
            Some(HrwLink::AimAtEquation(
                kind,
                SubView::from_slug(kind, view)?,
                n.parse().ok()?,
            ))
        }
        ["source", line] => Some(HrwLink::ShowSource(Some(line.parse().ok()?))),
        ["source"] => Some(HrwLink::ShowSource(None)),
        _ => None,
    }
}

/// Carry out a link that opens something outside HRW, or sets a breakpoint. `None` when
/// `link` is not one; otherwise what to tell the reader, if anything. `find` gives a
/// model's file.
pub fn carry_outside(
    link: &HrwLink,
    find: impl FnOnce(&str) -> Option<std::path::PathBuf>,
) -> Option<Option<String>> {
    let no_vscode = |name: &str, e: std::io::Error| {
        format!(
            "could not open {name} in VS Code ({e}) \u{2014} run `cargo run -p hrw --example \
             check_machine`, which rules on whether the CLI this spawns is reachable here"
        )
    };
    Some(match link {
        HrwLink::OpenNotebook(name) => match bridge::resolve_notebook(name) {
            Some(path) => open_with_os(&path)
                .err()
                .map(|e| format!("could not open {name}: {e}")),
            None => Some(format!(
                "no notebook {name} \u{2014} the link names one that is not here"
            )),
        },
        HrwLink::OpenDoc(name) => match bridge::resolve_doc(name) {
            Some(path) => open_in_vscode(&path, None)
                .err()
                .map(|e| no_vscode(name, e)),
            None => Some(format!(
                "no document {name} \u{2014} the link names one that is not under hrw/docs/"
            )),
        },
        HrwLink::OpenSource(target) => match bridge::resolve_source(target) {
            Some(found) => open_in_vscode(&found.path, found.line)
                .err()
                .map(|e| no_vscode(target, e)),
            None => Some(format!(
                "cannot resolve {target} \u{2014} either the path is not a file under the \
                 workspace, or the `#symbol` after it is not defined in that file, or \
                 `#line:` names text that is not on exactly one line"
            )),
        },
        // A `file:` URL rather than a path: only a URL can carry the place after the `#`.
        HrwLink::OpenPage(target) => match bridge::resolve_page(target) {
            Ok(url) => open_with_os(Path::new(&url))
                .err()
                .map(|e| format!("could not open {target}: {e}")),
            Err(e) => Some(e),
        },
        // The OS association is what a double click in the file manager uses.
        HrwLink::OpenInSystemModeler(name) => match find(name) {
            Some(path) => open_with_os(&path)
                .err()
                .map(|e| format!("could not open {name} in System Modeler: {e}")),
            None => Some(format!("model not found: {name}")),
        },
        HrwLink::ArmBreakpoint(name) => Some(match crate::matching_ledger::anchor_by_name(name) {
            Some((file, line, what)) => match bridge::arm_source_breakpoint(file, line) {
                Ok(()) => {
                    format!("asked the bridge for a breakpoint at {file}:{line} \u{2014} {what}")
                }
                Err(e) => format!("could not arm {file}:{line}: {e}"),
            },
            None => format!("no breakpoint anchor named {name}"),
        }),
        HrwLink::ArmBreakpointInCode(target) => Some(match bridge::resolve_breakpoint(target) {
            Some((path, line)) => match bridge::arm_breakpoint_at(&path, line) {
                Ok(()) => format!(
                    "asked the bridge for a breakpoint at {}:{line}; it stops there when this \
                     code next runs under the debugger",
                    path.display()
                ),
                Err(e) => format!("could not arm {}:{line}: {e}", path.display()),
            },
            None => format!(
                "cannot arm {target} \u{2014} it must be a Rust or C++ file under the workspace, with \
                 the `#symbol` defined in it"
            ),
        }),
        _ => return None,
    })
}

/// What to say to a link that needs a model when none is open.
pub const NEEDS_A_MODEL: &str = "no model loaded \u{2014} this link needs one. Load one \
     first: File \u{2192} Open\u{2026} or File \u{2192} Open library model\u{2026}.";

/// Why a `simulate` link's stop time is refused; `None` when it is not.
pub fn refuse_stop_time(t: f64) -> Option<String> {
    let range = crate::simulation_view::SIM_T_END_RANGE;
    (!range.contains(&t)).then(|| {
        format!(
            "simulate/{t}: stop time must be between {} and {} seconds \u{2014} nothing was \
             run, and the slider is unchanged",
            range.start(),
            range.end(),
        )
    })
}

/// What to say to a `load` link that names nothing that can be opened.
pub fn no_such_model(name: &str) -> String {
    format!(
        "not found: {name} - no model by that name, and it is not a qualified model name \
         (those contain dots)"
    )
}

/// Every `hrw://` URL in the text, in document order, duplicates included.
///
/// Split out of `extract_hrw_links` on 2026-09-03 so `node_link_check` (then
/// `answer_check`) could track the current model across a document; since
/// `node_link_check` went with the labs (2026-12-23) only the link tests use it. The rejection rules are the interesting part and
/// they are not obvious, so they live here once rather than in both callers.
#[cfg(test)]
pub(crate) fn hrw_links_in_order(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    for cap in text.match_indices("hrw://") {
        let start = cap.0;
        let rest = &text[start..];
        // A backtick ends a URL too: `hrw://notebook/` written in a **code span** is
        // prose *about* the verb, not a link. Without it the extractor captured the
        // backtick as part of the name and registered a hook that could never fire —
        // found 2026-07-30 by the fixture file-reference test, which duly reported a
        // notebook named "`" as missing.
        let end = rest
            .find([')', ' ', '\n', '"', '>', '`'])
            .unwrap_or(rest.len());
        let url = &rest[..end];
        // **A METAVARIABLE IS NOT A LINK.** `hrw://lab/<name>` and `hrw://src/<workspace
        // path>` are prose *describing* the verb, and a bare `hrw://tour/` written in a
        // sentence names nothing at all. Both extract as real URLs and fail the reference
        // checkers — which at least fails loudly, but for a document that is correct.
        //
        // Bitten **three times**: twice on 2026-08-31 and again on 2026-09-01, when a
        // sentence explaining the rename contained `hrw://tour/` and
        // `lab_citations_name_a_real_lab_and_a_real_station` reported a lab named "".
        // The `<` case is the placeholder; the trailing-slash case is the bare verb.
        // An ellipsis is a placeholder for the same reason `<` is: `hrw://stage/
        // Structural/Tree/node/…` in prose names no node. Added 2026-09-03, when
        // the node-link checker reached the one in `matching.md` and correctly called it a
        // path that resolves to nothing.
        if url.contains('<') || url.contains('\u{2026}') || url.ends_with('/') {
            continue;
        }
        links.push(url.to_owned());
    }
    links
}

/// **The link that seeks frame `index`** of an animated view, where `index` is
/// 0-based as the algorithm's step list numbers it.
///
/// Exists so nobody performs this `+ 1` by hand. Links are **1-based**, matching
/// the counter on screen ("Frame 3/11"); every internal frame list is 0-based.
/// `tools/frame_index` printed the 0-based number and told the author it worked
/// directly in a link — so every link written from its output landed **one frame
/// early**, which is precisely the failure that tool exists to prevent: a
/// wrong-but-valid index resolves fine and simply shows the wrong step, and no link
/// checker can see it.
///
/// Found 2026-08-03 while scouting a matching-animation lab.
/// `a_frame_link_round_trips_through_the_parser` binds this to `parse_hrw_link`, so
/// the two cannot drift again.
pub fn frame_link(stage: &str, view: &str, index: usize) -> String {
    format!("hrw://stage/{stage}/{view}/frame/{}", index + 1)
}

/// Hand a file to the operating system's association for its type.
///
/// A `.nb` opens in Wolfram Desktop, because that is what Windows associates it with —
/// HRW does not need to know where Wolfram lives, and would be wrong the moment it moved.
///
/// `cmd /C start` rather than a crate: adding a dependency needs asking first, and this
/// is four lines. The empty string after `start` is **required** — `start` treats a lone
/// quoted argument as a window title, so omitting it opens a console instead of the file.
#[cfg(target_os = "windows")]
pub fn open_with_os(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &path.display().to_string()])
        .spawn()
        .map(|_| ())
}

/// The VS Code CLI, as a name `CreateProcess` can actually find.
///
/// # `Command::new("code")` cannot find VS Code on Windows
///
/// What VS Code puts on `PATH` is **`code.cmd`** — there is no `code.exe` beside it.
/// Rust resolves a bare program name by trying the literal name and appending `.exe`;
/// it **never consults `PATHEXT`**. So `Command::new("code")` fails with *"program not
/// found"* on a machine where typing `code` in any shell works perfectly, which is what
/// Doug hit on 2026-08-31.
///
/// **And the check that "verified" it was asking a different question.** `code --version`
/// was run in git-bash and reported 1.135.0 — which establishes that VS Code is installed
/// and says nothing about what `CreateProcess` can find, because **a shell resolving a
/// name is not the runtime resolving it**: cmd applies `PATHEXT`, bash has its own lookup
/// including extensionless scripts, and the Win32 API does neither. A verification has to
/// run through the same resolver the code does, or it is evidence about the shell.
///
/// `check_machine` now rules on this, since it is exactly what does not travel with a
/// `git pull` — a different machine may have VS Code somewhere else or not at all.
#[cfg(target_os = "windows")]
pub const VSCODE_CLI: &str = "code.cmd";

/// On other platforms `code` is an ordinary executable script and resolves normally.
#[cfg(not(target_os = "windows"))]
pub const VSCODE_CLI: &str = "code";

/// Open a file in VS Code, rather than in whatever the OS associates with its type.
///
/// Deliberately **not** [`open_with_os`]: `.md` is associated with Chrome on Doug's
/// machine, which is the bug this whole verb exists to fix, so falling back to the
/// association on failure would silently reproduce it. A failure is reported instead.
pub fn open_in_vscode(path: &Path, line: Option<usize>) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(VSCODE_CLI);
    // `-g file:line` is VS Code's own "goto" form. Without `-g` the `:line` suffix is
    // read as part of the FILE NAME, and VS Code helpfully offers to create it — so the
    // flag is not decoration, it is the difference between arriving at the symbol and
    // being asked whether to make a new file called `mod.rs:412`.
    match line {
        Some(n) => {
            cmd.arg("-g");
            cmd.arg(format!("{}:{n}", path.display()));
        }
        None => {
            cmd.arg(path);
        }
    }
    // Spawning a `.cmd` runs it through `cmd.exe`, which would otherwise flash a console
    // window over the lab on every doc link. `CREATE_NO_WINDOW`.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map(|_| ())
}

/// Non-Windows fallback. HRW is Windows-only in practice (charter Decision 5 rules out
/// other targets), but a `cfg` that silently compiles to nothing would be worse than one
/// that says so.
#[cfg(not(target_os = "windows"))]
pub fn open_with_os(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests;
