//! HRW Observatory library crate — module registration and shared exports.
//!
//! ## Why a library crate?
//!
//! Rust binaries (`main.rs`) cannot be depended on by other targets. By putting
//! all modules in a library crate (`lib.rs`), both the GUI binary (`main.rs`)
//! *and* headless tools (`examples/gen_trace`, which writes a specimen's durable
//! compilation trace log) can share one implementation of the compilation
//! pipeline. The binary is a thin shell that launches eframe; all logic lives here.
//!
//! ## Module map
//!
//! The observatory is organized around a few key roles:
//!
//! - **`app`** — the top-level `eframe::App` implementation: UI layout, tab bar,
//!   specimen list, and the glue that wires everything together each frame.
//! - **`worker`** — background-thread compilation and simulation; sends results
//!   back to the UI over a channel so the GUI never blocks.
//! - **`bridge`** — the "Claude bridge": writes a JSON focus file describing
//!   what the user captured, so Claude Code can reason about it.
//! - **`tree`** — the generic serde-value tree inspector, used for every pipeline
//!   stage's IR (one widget, many stages).
//! - **`expr_format`** — Modelica-like expression pretty-printer (precedence-aware).
//! - **`canvas`** — reusable pan/zoom scaffold for custom-painted views.
//! - **`spyplot`** — BLT (block lower triangular) spy-plot, a custom-painter view.
//! - **`incidence_view`** — incidence matrix (equation x unknown adjacency) view.
//! - **`matching_anim`** — animated matching stepper (augmenting-path replay).
//! - **`tarjan_anim`** — animated Tarjan SCC stepper (BLT discovery replay).
//! - **`reduction_view`** — index reduction process summary (the reduction search's rounds).
//! - **`equation_sheet`** — readable equation sheet from the flat DAE (grouped by origin).
//! - **`identifier_index`** — cross-stage identifier index (source → flat names).
//! - **`log_view`** — timestamped compilation/simulation log panel.
//! - **`reduction_anim`** — index-reduction algorithm animation (step-by-step replay).
//! - **`playback`** — frame cursor/timing/live-session state shared by every
//!   animated algorithm view (`Playback<T>`), plus the `Animated` trait.
//! - **`pre_lowering_anim`** — replay of `pre()` lowering: where a `__pre__.x`
//!   parameter slot is manufactured (idea #40).
//! - **`colors`** — shared color constants used across canvas and view modules.
//! - **`field_help`** — build-time-embedded doc comments for IR fields (fast help).
//! - **`arch_doc`** — the derived numbers in `docs/architecture.md` (stage roster,
//!   module sizes, `App` field groups), generated into marker-delimited regions so
//!   the document cannot transcribe a count that then rots.

/// The platform's path separator **as a string literal**, so `concat!` can use it.
///
/// `concat!(env!("CARGO_MANIFEST_DIR"), "/specimens")` is a mixed path on Windows —
/// Cargo spells the manifest dir natively and the literal does not — and Doug found one
/// in the Settings dialog (`docs/tech-debt.md`, 11-05). `std::path::MAIN_SEPARATOR_STR`
/// is a `const`, not a literal, and `concat!` accepts only literals, hence a
/// `cfg`-selected macro. Defined here, before every `mod`, so all of them see it;
/// exported so the examples can too. Prefer [`manifest_path!`] for a whole path.
#[cfg(windows)]
#[macro_export]
macro_rules! native_sep {
    () => {
        "\\"
    };
}
/// See the Windows definition above.
#[cfg(not(windows))]
#[macro_export]
macro_rules! native_sep {
    () => {
        "/"
    };
}

/// A path under this crate's manifest directory, **one segment per argument**, joined
/// with the platform's separator at compile time.
///
/// `manifest_path!(".hrw-bridge", "stages")` is `…\hrw\.hrw-bridge\stages` on Windows
/// and `…/hrw/.hrw-bridge/stages` elsewhere. **Taking segments rather than a
/// slash-separated string is the point**: a segment containing `/` would rebuild the
/// mixed path this exists to make unconstructible.
/// `doc_citations::no_manifest_path_mixes_separators` fails on the old `concat!` shape.
#[macro_export]
macro_rules! manifest_path {
    ($($seg:literal),+ $(,)?) => {
        concat!(env!("CARGO_MANIFEST_DIR") $(, $crate::native_sep!(), $seg)+)
    };
}

pub mod app;
pub mod arch_doc;
pub mod artifact_pane;
pub mod asking;
pub mod autoplay;
pub mod bridge;
pub mod canvas;
pub mod capture_suite;
pub mod colors;
pub mod compile_caches;
pub mod compile_report;
pub mod compiled;
pub mod connection_anim;
pub mod context_hook;
pub mod dae_construction;
pub mod dae_counts;
pub mod dae_expr_format;
pub mod diagnostics;
pub mod doc_citations;
pub mod doc_sizes;
pub mod equation_sheet;
pub mod equation_sheet_view;
pub mod equation_text;
pub mod error_blocks;
pub mod error_summary;
pub mod expr_format;
pub mod fidelity;
pub mod field_help;
pub mod find_bar;
pub mod finding;
pub mod flatten_readable;
pub mod flatten_view;
/// Which pre-commit gate a change needs. Used by `examples/gate.rs`, and here
/// rather than there so the decision is reachable by a test.
pub mod gate_policy;
pub mod guide;
pub mod identifier_index;
pub mod incidence_view;
pub mod index_reduction_view;
pub mod instance_anatomy;
pub mod instance_tree;
pub mod instance_view;
pub mod json_read;
pub mod lab;
pub mod links;
pub mod live_debug;
pub mod live_trace;
pub mod log_view;
pub mod machine_policy;
pub mod matching_anim;
pub mod matching_ledger;
pub mod matrix_marks;
pub mod matrix_panes;
pub mod model_list;
pub mod modelica_lex;
pub mod models;
pub mod nav_view;
pub mod node_link_check;
/// The acceptance ladder for `docs/ideas.md` #83 (general Pantelides). All five
/// rungs pass on v0.10.4, none `#[ignore]`d (they were, until it landed). Test-only,
/// but a normal module so the compiler keeps it building against today's API.
pub mod pantelides_ladder;
pub mod playback;
pub mod plot_labels;
pub mod pointing;
pub mod pre_lowering_anim;
pub mod promote;
pub mod question_bar;
pub mod reduction_anim;
pub mod reduction_view;
pub mod report;
pub mod report_matrix;
pub mod report_plot;
pub mod report_replay;
pub mod report_source;
pub mod report_sub_view;
pub mod screenshot;
pub mod simplify_readable;
pub mod simplify_view;
pub mod simulation_view;
pub mod source_mentions;
pub mod source_tokens;
pub mod source_view;
pub mod specimen_purpose;
pub mod specimen_source;
pub mod spyplot;
pub mod stage_caches;
pub mod stage_hovers;
pub mod stage_summaries;
pub mod stage_tabs;
pub mod stage_view;
pub mod structural_readable;
pub mod structural_view;
pub mod sub_view_rows;
pub mod survey;
pub mod sweep_watchdog;
pub mod tarjan_anim;
pub mod tearing_anim;
#[cfg(test)]
pub mod test_support;
pub mod timing;
pub mod tree;
pub mod tree_facts;
pub mod ui_state;
pub mod worker;

/// Headless UI tests (`docs/verification-plan.md` item 2). Test-only: the
/// harness is a dev-dependency and nothing here ships in the binary.
#[cfg(test)]
pub(crate) mod ui_tests;
/// The Instantiate walk's line breakpoints (`.vscode/launch.json`) still stop on the
/// statements they name. Test-only.
#[cfg(test)]
mod walk_breakpoints;

/// Minimum zoom level at which matrix axis labels (equation/unknown names)
/// are drawn. Below this threshold the labels would overlap and become
/// unreadable. Used by spyplot, incidence, and matching views.
pub const LABEL_ZOOM_THRESHOLD: f32 = 16.0;

/// Minimum zoom level at which node labels are drawn in graph views
/// (e.g. Tarjan SCC). Graph nodes are larger than matrix cells, so
/// labels remain readable at a lower zoom.
pub const NODE_LABEL_ZOOM_THRESHOLD: f32 = 10.0;

/// Truncate a label to at most `max` bytes, returning a sub-slice.
/// Falls back to the full string if the boundary isn't char-aligned.
/// The source roots needed to compile a specimen that uses the MSL.
///
/// **One root — the parent directory — and that is the v0.10.0 fix.** HRW
/// handed over three (`Modelica 4.1.0`, `ModelicaServices 4.1.0`,
/// `Complex.mo`), which 0.10.0 rejects: resolve fails with an unresolved
/// component reference on `Integer_inf`. Measured 2026-09-19 against `853791b`
/// and recorded in `docs/updating-rumoca.md` step 2, which also warns that it
/// **does not surface as a compile error** — `cargo build` stays green and
/// every MSL-dependent test fails instead.
///
/// **One home, because there were seven.** This fact was copied into
/// `worker::test_msl` and six examples, and the procedure doc had to tell a
/// rebaser to "grep for it rather than fixing the first one". A fact with seven
/// copies is a fact that will be half-fixed next time.
///
/// **It was eight, and the eighth proved the point** *(2026-11-03)*. Three more
/// copies survived the first sweep — two in `equation_sheet.rs`'s tests and one in
/// `examples/repro_stale_resolve.rs` — and, worst of all, `app.rs`'s
/// `DEFAULT_LIBRARIES`, which is **what the running app starts with**. The tests
/// failed loudly (`expected all 44 equations linked, got 1`); the app's default
/// would simply have failed to resolve the MSL on Doug's next launch, with nothing
/// to say why. **The sweep that consolidated seven copies was itself half-finished**,
/// which is the failure mode this doc comment had already named.
/// [`tests_one_home::no_second_copy_of_the_msl_root_list`] now makes it countable.
#[must_use]
pub fn msl_roots() -> Vec<std::path::PathBuf> {
    vec![std::path::PathBuf::from(crate::manifest_path!(
        "vendor", "msl"
    ))]
}

/// What this build is, for *About HRW*.
pub fn versions() -> [String; 2] {
    [
        format!("HRW v{}", env!("CARGO_PKG_VERSION")),
        format!(
            "Built against Rumoca {} \u{b7} git {}",
            env!("HRW_RUMOCA_VERSION"),
            env!("HRW_RUMOCA_REV"),
        ),
    ]
}

/// The library names present under [`msl_roots`], discovered rather than spelled.
///
/// # Why this exists: an artifact stopped being able to say what it measured
///
/// The root list used to be three explicit paths, and the survey's `.meta.json`
/// recorded their file names — which is how a committed capability map stated **which
/// MSL it was a map of**, versions included. Consolidating to the single root
/// `vendor/msl` reduced that record to `["msl"]`, losing the one question the metadata
/// most needs to answer. Noticed on 2026-11-06 by reading the `.meta.json` diff of a
/// regenerated survey rather than only the CSV.
///
/// Reading the directory restores it **without re-introducing a second copy of the root
/// list**: the names are discovered at runtime and never written down here, so
/// [`tests_one_home`] stays satisfied.
///
/// # This reports PRESENCE, and presence is not the corpus
///
/// The single root also exposes two libraries the old three-entry list did not, while
/// the surveyed model count did not change across the consolidation. Whether those are
/// correctly outside the corpus or silently missing from it is **unresolved** and
/// recorded in `docs/tech-debt.md`. The field is named for presence so that it cannot
/// be read as the answer: it says what is on disk under the roots, nothing more.
///
/// Directories and `.mo` files only — a `LICENSE` or `README.md` beside them is not a
/// library.
pub fn msl_libraries() -> Vec<String> {
    let mut names: Vec<String> = msl_roots()
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().ok()?.is_dir();
            (is_dir || name.ends_with(".mo")).then_some(name)
        })
        .collect();
    names.sort();
    names
}

/// The readable half of a panic payload.
///
/// `panic!("literal")` boxes a `&str` and `panic!("{x}")` boxes a `String`; anything else
/// is a payload nothing can read.
///
/// # One copy, because there were about to be three
///
/// `worker::guard` has done this since it was written, for the GUI. The corpus runners
/// then each needed it on 2026-11-06 — `fidelity_msl` so a panicking model yields a report
/// row instead of killing the sweep, and `survey_msl` so one model cannot end a shard of
/// 465. Three identical downcasts in a repository that keeps a test named
/// `no_second_copy_of_the_msl_root_list` would be the same mistake with a different
/// subject.
///
/// **Why a payload and not a hook.** The default panic hook prints to stderr, and both
/// runners hold an `OutputCapture` that redirects stderr at the file-descriptor level
/// during a compile — so the hook's message goes into a pipe and dies with the process.
/// The payload is untouched by that redirect, which is the whole reason this is reachable
/// at all.
#[must_use]
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "panicked with a payload that cannot be read".to_owned()
    }
}

#[cfg(test)]
mod tests_one_home {
    /// **Nothing outside [`super::msl_roots`] spells the MSL root list.**
    ///
    /// A ninth copy cannot be added without this failing by name. Scans `src/` and
    /// `examples/` for the versioned directory names a split root list has to
    /// mention; `msl_roots`' own doc comment is allowed to name them, because
    /// explaining the wrong shape is how a reader learns not to write it.
    ///
    /// **Why a text scan rather than a types-level fix.** The right fix would make
    /// the split shape unrepresentable, but the roots are `PathBuf`s handed to a
    /// Rumoca API that takes paths, so there is no type to narrow. A scan is the
    /// available mechanism, and the alternative — remembering — has now failed
    /// twice.
    #[test]
    fn no_second_copy_of_the_msl_root_list() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut offenders: Vec<String> = Vec::new();
        let mut scanned = 0usize;

        let mut dirs = vec![root.join("src"), root.join("examples")];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&p) else {
                    continue;
                };
                scanned += 1;
                let is_msl_roots_home = p.file_name().and_then(|n| n.to_str()) == Some("lib.rs");
                for (i, line) in text.lines().enumerate() {
                    // The doc comment on `msl_roots` names the old shape on purpose.
                    if line.trim_start().starts_with("//") {
                        continue;
                    }
                    if line.contains("ModelicaServices 4.1.0") && !is_msl_roots_home {
                        offenders.push(format!(
                            "{}:{}",
                            p.strip_prefix(&root).unwrap_or(&p).display(),
                            i + 1
                        ));
                    }
                }
            }
        }

        assert!(
            scanned > 20,
            "only {scanned} files scanned \u{2014} the walk stopped finding sources, \
             which would make this check pass by not looking",
        );
        assert!(
            offenders.is_empty(),
            "the MSL root list is spelled outside `msl_roots()`. On v0.10.0 the \
             split three-root shape does not resolve, and a copy of it fails \
             silently in the app and loudly in tests. Call `crate::msl_roots()`:\
             \n  {}",
            offenders.join("\n  "),
        );
    }

    /// **`msl_libraries` finds the vendored libraries, and reports only libraries.**
    ///
    /// The survey's `.meta.json` provenance field is built from this, so an empty or
    /// polluted list would write a wrong answer into a **committed artifact** — which is
    /// the exact failure the field exists to repair, reintroduced one layer down.
    ///
    /// The non-emptiness assertion is the load-bearing one: a `read_dir` that silently
    /// fails returns an empty vector, and an empty `msl_libraries` would render as
    /// `"msl_libraries": []` — indistinguishable from a vendored tree with no libraries
    /// in it, and just as uninformative as the `["msl"]` it replaced.
    #[test]
    fn msl_libraries_lists_the_vendored_libraries_and_nothing_else() {
        let libs = super::msl_libraries();
        assert!(
            !libs.is_empty(),
            "the vendored MSL must contribute at least one library; an empty list is \
             what a failed read_dir produces and would be written into the artifact",
        );

        let roots = super::msl_roots();
        for name in &libs {
            assert!(
                roots.iter().any(|r| r.join(name).exists()),
                "{name} is reported but exists under no root",
            );
            assert!(
                name.ends_with(".mo") || roots.iter().any(|r| r.join(name).is_dir()),
                "{name} is neither a .mo file nor a directory, so it is not a library",
            );
        }

        assert!(
            !libs.iter().any(|n| n == "LICENSE" || n == "README.md"),
            "a licence or readme sitting beside the libraries is not one: {libs:?}",
        );
        assert!(
            libs.iter().any(|n| n.starts_with("Modelica")),
            "the Modelica Standard Library itself must be among them: {libs:?}",
        );
    }
}

/// Shorten a label to `max` **characters**, marking it when anything was removed.
///
/// # Why the ellipsis is not decoration
///
/// *Found 2026-11-04 by the capture suite's first photograph of the BLT graph.*
/// `SingleInertia`'s two equations are `der(phi) = w` and `J*der(w) = tau`, whose
/// residuals are `0 = der(phi) - w` and `0 = J*der(w) - tau`. At the old 12-character
/// budget, with no marker, the graph drew:
///
/// ```text
/// 0 = der(phi)        0 = J*der(w)
/// ```
///
/// Both are **well-formed equations, and both are false** — the first says the angle
/// never changes, the second that the inertia never accelerates. A reader has no cue
/// that anything was dropped, and the Tarjan graph has **no hover**, so that label is
/// the only thing the pane ever says about the node.
///
/// This is the defect class this repository treats as worst: not something that looks
/// broken, but something that reads as a true statement and is not one. A truncation
/// that announces itself is recoverable; a silent one is a fabrication.
///
/// # And it is now counted in characters
///
/// The old form compared `s.len()` (bytes) and sliced with `s.get(..max)`, which
/// returns `None` on a char boundary — so a multi-byte label was silently **not
/// truncated at all** and could overrun whatever the budget was protecting. The
/// surviving test asserted that fallback as if it were the intent.
///
/// The marker costs one of the `max` characters, so the width a caller budgeted for is
/// the width it gets.
#[must_use]
pub fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    if max == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('\u{2026}');
    out
}

/// Convert a byte offset into a 1-based line number by counting newlines.
pub fn byte_offset_to_line(source: &str, byte_offset: usize) -> u32 {
    let clamped = byte_offset.min(source.len());
    source[..clamped].bytes().filter(|&b| b == b'\n').count() as u32 + 1
}

/// How long [`LiveTrace::push`] sleeps between sending a frame and hitting the
/// breakpoint anchor, when a human is stepping the session in a debugger.
///
/// **This is a race against the compositor, and 20 ms was losing it.** The sleep
/// is the *only* window in which egui can draw the frame that was just sent:
/// once `live_trace_breakpoint` is reached, `cppvsdbg` freezes every thread
/// including the UI's, so whatever is on screen at that instant stays there for
/// as long as the user is stopped. A 60 Hz vsync interval is **16.7 ms**, so a
/// 20 ms budget gave egui barely one frame period to wake, drain the channel and
/// complete a paint — starting from wherever it happened to be in its own cycle.
///
/// **Measured 2026-08-08** (`docs/ideas.md` #73): stepping `ProportionalLoop`,
/// the screen was in step at frames 3 and 12 and **one frame behind at frame
/// 11**. An intermittent lag is worse than a constant one, because a lab cannot
/// describe it and a learner reads it as their own mistake.
///
/// 150 ms is ~9 vsync intervals. It is invisible to a user who is clicking
/// Continue, which is the only situation it applies to.
pub const STEPPED_FRAME_DELAY: std::time::Duration = std::time::Duration::from_millis(150);

/// The delay when the session will run without stopping — no breakpoint armed.
///
/// **Deliberately still 20 ms, and this is the reason the delay is two-tier
/// rather than simply larger.** Nothing pauses here, so the sleep is pure
/// wall-clock: it paces the producer so the animation is watchable rather than
/// instantaneous. Raising it to [`STEPPED_FRAME_DELAY`] would make a
/// thousand-frame `Drivetrain` trace sleep for **two and a half minutes** with
/// nobody watching any individual frame.
pub const FREE_RUN_FRAME_DELAY: std::time::Duration = std::time::Duration::from_millis(20);

/// Pick the frame delay for a live session about to start.
///
/// `breakpoint_armed` must be HRW's *evidence* that a breakpoint exists — an
/// acked handshake — not its hope. `docs/ideas.md` #71: a timeout is not an ack,
/// and a session that believes it is being stepped when it is not would pay
/// [`STEPPED_FRAME_DELAY`] per frame for nothing.
#[must_use]
pub fn live_frame_delay(breakpoint_armed: bool) -> std::time::Duration {
    if breakpoint_armed {
        STEPPED_FRAME_DELAY
    } else {
        FREE_RUN_FRAME_DELAY
    }
}

/// Where an animation view is in the live-debug lifecycle.
///
/// Replaces the `is_live` / `live_finished` boolean pair. Four states, not
/// three: `Arming` is distinct from `Running` because the Debug button's
/// breakpoint handshake takes several frames, during which the view is still
/// showing the *recorded* animation — so neither boolean could express "a live
/// session is starting" and the controls stayed live-looking until the
/// algorithm thread actually spawned.
///
/// ## UI rule
///
/// **Controls are enabled and disabled, never shown and hidden.** A button that
/// vanishes gives no clue that the action exists or why it is unavailable, and
/// the row reflows under the pointer. Everything stays in place; only
/// interactivity changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LiveState {
    /// No live session. Ordinary recorded playback.
    Idle,
    /// Debug clicked; waiting for the breakpoint handshake and thread spawn.
    Arming,
    /// Live session running — the debugger owns the cursor, one frame per Continue.
    Running,
    /// Live session finished. The captured frames are now ordinary recorded
    /// frames, so playback and a fresh Debug run both become available again.
    Finished,
}

impl LiveState {
    /// True while a live session owns the cursor — from the Debug click until
    /// the algorithm thread finishes.
    ///
    /// Gates both the playback controls (the debugger is driving, so Play would
    /// fight it) and the Debug button itself (no second session on top of a
    /// running one).
    pub fn is_busy(self) -> bool {
        matches!(self, LiveState::Arming | LiveState::Running)
    }

    /// A stable name, for the capture and the crash log.
    ///
    /// Separate from [`LiveState::badge`] on purpose: the badge is display text
    /// that may gain an ellipsis or change wording, while this is an identifier
    /// something else reasons over. One string for looking at, one for matching.
    pub fn name(self) -> &'static str {
        match self {
            LiveState::Idle => "Idle",
            LiveState::Arming => "Arming",
            LiveState::Running => "Running",
            LiveState::Finished => "Finished",
        }
    }

    /// Status badge text and colour, or `None` when there is nothing to say.
    pub fn badge(self) -> Option<(&'static str, eframe::egui::Color32)> {
        match self {
            LiveState::Idle => None,
            LiveState::Arming => Some(("Arming\u{2026}", colors::ANIM_EXPLORE)),
            LiveState::Running => Some(("Live", colors::ANIM_FAIL)),
            LiveState::Finished => Some(("Live (done)", colors::ANIM_PATH_FOUND)),
        }
    }
}

/// Hover text for a gesture that starts or stops **following** an identifier.
///
/// ## Why the hover names the verb, and admits the side effect
///
/// Left-click means different things on different surfaces: **follow** where the
/// clickable thing is a name (the specimen source, the variable grid), **point
/// at** where it is a node (trees, stage tabs, incidence rows, spy blocks). The
/// split is not arbitrary — a source token has no IR address, so "point at" is
/// not even expressible there — but until you have clicked, nothing tells you
/// which you are about to get. The Question Bar answers that afterwards; this
/// answers it beforehand.
///
/// The wording also admits that the click **sends** something. Doug's
/// observation (2026-07-28): "point at" reads like a gesture with no
/// consequence, yet every left-click here writes `focus.json` and changes what
/// Claude has. Renaming to "select" would misdescribe it in the other
/// direction — selection is expected to be free, local and private, and this is
/// none of those. So the verbs stay and the gesture says what it will do. See
/// `docs/context-assembly.md`.
pub fn follow_hover(name: &str, following_now: bool) -> String {
    if following_now {
        format!("Stop following {name} \u{2014} removes it from the context Claude has")
    } else {
        format!("Follow {name} \u{2014} sends it to Claude now, and highlights it in every stage")
    }
}

/// Hover text for a gesture that **points at** a node.
///
/// Companion to [`follow_hover`] — see its docs for why these say "sends".
/// A `const` rather than a function because, unlike following, pointing at
/// names no target: the row under the cursor is the target.
pub const POINT_AT_HOVER: &str =
    "Point at this \u{2014} sends it to Claude now as the subject of your next question";

/// Label for the frame counter.
///
/// **No denominator while a live session is running.** Frames arrive one at a
/// time from the algorithm thread, so `cursor + 1` always equals the count so
/// far — the label read "Frame 1/1, 2/2, … 11/11". That is not merely odd: a
/// denominator is a claim about the total, and `3/3` says *you are at the end*
/// when the algorithm may have fifty steps left. The total is genuinely unknown
/// until the session finishes, and the honest rendering is to omit it rather
/// than print the one number that happens to be available.
///
/// Once the session is `Finished` the frames are an ordinary recorded trace, the
/// total is known, and `n/total` returns.
///
/// `n_frames` is zero while a live session is armed but the debugger is still
/// paused at the startup gate — the controls render in that state so Reset stays
/// reachable, and "Frame 1/0" would be nonsense.
pub fn frame_label(cursor: usize, n_frames: usize, live: LiveState) -> String {
    if n_frames == 0 {
        "No frames yet".to_owned()
    } else if live.is_busy() {
        // The debugger is still producing frames; the total does not exist yet.
        format!("Frame {} \u{00b7} live", cursor + 1)
    } else {
        format!("Frame {}/{}", cursor + 1, n_frames)
    }
}

/// The shared animation control row.
///
/// Layout, left to right:
///
/// ```text
/// [Play/Pause] [Reset] [Back] [Step] | Frame n/m | Speed: [====] | [Debug]  Live (done)
/// ```
///
/// Playback first, then the frame/speed group, then a divider, then the live
/// debug controls. The Debug button lives here rather than in the caller so
/// that every animation control sits on one row; it reports its click through
/// the return value, since arming a session needs app state this function has
/// no access to.
///
/// Every control is always rendered. While a live session is in flight
/// (`LiveState::is_busy`) the playback controls are *disabled*, not removed —
/// the debugger owns the cursor, but the user can still see what exists and,
/// via the disabled-hover text, why it is unavailable.
///
/// Returns `true` on the frame the Debug button is clicked.
#[must_use]
pub fn animation_controls(
    ui: &mut eframe::egui::Ui,
    playback: crate::playback::PlaybackControls<'_>,
    live: LiveState,
    debug_enabled: bool,
) -> bool {
    use eframe::egui;
    // Destructured once, so the body reads exactly as before. The bundle exists
    // to fix the *call site*: this used to take `cursor`, `playing`, `elapsed`
    // and `interval` as four separate `&mut` arguments — two of them adjacent
    // bools — so transposing a pair compiled silently and misbehaved at runtime.
    // Same reasoning as `TreeActions` and `TreeOptions`.
    let crate::playback::PlaybackControls {
        cursor,
        playing,
        elapsed,
        interval,
        n_frames,
    } = playback;
    let busy = live.is_busy();
    let mut debug_clicked = false;
    // Explains every disabled control in the row.
    const BUSY_HINT: &str = "Unavailable during a live debug session \u{2014} the debugger drives the \
         animation. Continue (F5) in VS Code to advance a step.";

    ui.horizontal(|ui| {
        // Play/Pause. Kept in place while busy so the row does not reflow.
        if *playing {
            if ui
                .add_enabled(!busy, egui::Button::new("\u{23f8} Pause"))
                .on_disabled_hover_text(BUSY_HINT)
                .clicked()
            {
                *playing = false;
            }
        } else if ui
            .add_enabled(!busy, egui::Button::new("\u{25b6} Play"))
            .on_disabled_hover_text(BUSY_HINT)
            .clicked()
        {
            if *cursor + 1 >= n_frames {
                *cursor = 0;
            }
            *playing = true;
            *elapsed = 0.0;
        }

        if ui
            .add_enabled(!busy, egui::Button::new("\u{23ee} Reset"))
            .on_disabled_hover_text(BUSY_HINT)
            .clicked()
        {
            *cursor = 0;
            *playing = false;
        }

        // Back/Step are additionally bounded by the cursor position, and are
        // disabled during timed playback so the two cannot fight over the cursor.
        let stepping_enabled = !busy && !*playing;
        if ui
            .add_enabled(
                stepping_enabled && *cursor > 0,
                egui::Button::new("\u{25c0} Back"),
            )
            .on_disabled_hover_text(if busy {
                BUSY_HINT
            } else {
                "Already at the first frame"
            })
            .clicked()
        {
            *cursor = cursor.saturating_sub(1);
        }
        if ui
            .add_enabled(
                stepping_enabled && *cursor + 1 < n_frames,
                egui::Button::new("Step \u{25b6}"),
            )
            .on_disabled_hover_text(if busy {
                BUSY_HINT
            } else {
                "Already at the last frame"
            })
            .clicked()
        {
            *cursor += 1;
        }

        ui.separator();
        ui.label(frame_label(*cursor, n_frames, live));

        ui.separator();
        ui.add_enabled_ui(!busy, |ui| {
            ui.label("Speed:");
            let mut speed_ms = (*interval * 1000.0) as i32;
            if ui
                .add(egui::Slider::new(&mut speed_ms, 50..=2000).suffix("ms"))
                .changed()
            {
                *interval = speed_ms as f64 / 1000.0;
            }
        });

        // --- Live debug: the Debug button, then the status badge ---
        ui.separator();
        debug_clicked = ui
            .add_enabled(debug_enabled, egui::Button::new("Debug"))
            .on_hover_text(
                "Start live debug session \u{2014} arms a breakpoint on \
                 live_trace_breakpoint, then step with Continue (F5)",
            )
            // When it is disabled and not busy, the only remaining reason is
            // that this algorithm has no data to run against yet.
            .on_disabled_hover_text(if busy {
                "A live debug session is already in progress"
            } else {
                "No data for this algorithm yet \u{2014} compile a specimen first"
            })
            .clicked();

        if let Some((text, color)) = live.badge() {
            ui.label(egui::RichText::new(text).color(color).strong());
        }
    });

    debug_clicked
}

/// Draw column (unknown) labels rotated -45° above the matrix,
/// and row (equation) labels to the left. Shared between the
/// incidence and matching views.
pub fn draw_matrix_axis_labels(
    ui: &eframe::egui::Ui,
    painter: &eframe::egui::Painter,
    view: canvas::View,
    col_labels: &[String],
    row_labels: &[String],
    col_max_chars: usize,
    row_max_chars: usize,
) {
    use eframe::egui;
    let visuals = ui.visuals();
    let font_size = (view.zoom() * 0.35).min(14.0);
    let font = egui::FontId::proportional(font_size);
    let label_color = visuals.text_color().gamma_multiply(0.7);
    let angle = -std::f32::consts::FRAC_PI_4;
    let col_gap_px = font_size * 1.6;
    for (col, name) in col_labels.iter().enumerate() {
        let cell_top = view.to_screen(egui::pos2(col as f32 + 0.5, 0.0));
        let anchor = egui::pos2(cell_top.x, cell_top.y - col_gap_px);
        let galley = painter.layout_no_wrap(
            truncate_label(name, col_max_chars),
            font.clone(),
            label_color,
        );
        let mut shape = egui::epaint::TextShape::new(anchor, galley, label_color);
        shape.angle = angle;
        shape.override_text_color = Some(label_color);
        painter.add(shape);
    }
    let row_gap_px = font_size * 0.5;
    let unclipped = ui.painter();
    for (row, name) in row_labels.iter().enumerate() {
        let cell_left = view.to_screen(egui::pos2(0.0, row as f32 + 0.5));
        let pos = egui::pos2(cell_left.x - row_gap_px, cell_left.y);
        unclipped.text(
            pos,
            egui::Align2::RIGHT_CENTER,
            truncate_label(name, row_max_chars),
            font.clone(),
            label_color,
        );
    }
}

/// [`str_vec`], but says what it could not read.
///
/// **The shared helper was the `filter_map` audit's blind spot** (2026-08-04). That
/// audit grepped each file for the literal token, so the nine call sites that reach
/// the same silent loss *through this function* were invisible to it — a
/// `filter_map` and an `unwrap_or_default` in one place, wearing a name that gives no
/// hint of either.
///
/// Returns `(names, problem)`. `problem` is `Some` when the key was present but not a
/// list, or when an entry was not a string — never when the key is simply absent,
/// which is the ordinary case of a block that lists only one side.
pub fn str_vec_checked(v: Option<&serde_json::Value>, what: &str) -> (Vec<String>, Option<String>) {
    let Some(raw) = v else {
        return (Vec::new(), None);
    };
    let Some(arr) = raw.as_array() else {
        return (
            Vec::new(),
            Some(format!("`{what}` is present but is not a list")),
        );
    };
    let mut out = Vec::with_capacity(arr.len());
    let mut bad = 0usize;
    for x in arr {
        match x.as_str() {
            Some(s) => out.push(s.to_owned()),
            None => bad += 1,
        }
    }
    let problem = (bad > 0).then(|| {
        format!(
            "{bad} of {} `{what}` entries were not names and are missing",
            arr.len()
        )
    });
    (out, problem)
}

/// Extract a JSON array of strings into a `Vec<String>`.
///
/// Defensive — returns an empty vec if the value is missing or not an array.
/// Used by multiple views to extract equation names, unknown names, etc.
pub fn str_vec(v: Option<&serde_json::Value>) -> Vec<String> {
    v.and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests_live_delay {
    /// One 60 Hz vsync interval. Not a tunable — a fact about the hardware the
    /// stepped delay is racing, kept here so the assertion below states *why*
    /// 150 ms rather than merely pinning the number someone happened to pick.
    const VSYNC_60HZ: std::time::Duration = std::time::Duration::from_micros(16_667);

    /// **A stepped session must give egui several frame periods, not one**
    /// (`docs/ideas.md` #73).
    ///
    /// The sleep in `LiveTrace::push` is the only window in which the frame just
    /// sent can be drawn: after it, `live_trace_breakpoint` freezes every thread
    /// including the UI's, and whatever is on screen stays there until the user
    /// continues. At 20 ms — **1.2 vsync intervals** — the paint completed
    /// sometimes and not others, which was measured live: in step at frames 3
    /// and 12, one frame behind at frame 11.
    ///
    /// **An intermittent lag is worse than a constant one**, because a lab
    /// cannot describe it and a learner reads it as their own mistake. So this
    /// asserts a *margin*, not equality: pinning `== 150ms` would pass for a
    /// value that had drifted back under the vsync interval by a different route.
    #[test]
    fn a_stepped_session_clears_a_vsync_interval_with_margin() {
        let stepped = super::live_frame_delay(true);
        assert!(
            stepped >= VSYNC_60HZ * 4,
            "a stepped frame delay of {stepped:?} leaves egui too little room to \
             finish a paint before the anchor freezes the UI thread; it must clear \
             several 60 Hz vsync intervals ({VSYNC_60HZ:?} each)"
        );
    }

    /// **A free-running session must NOT pay the stepped delay**, which is the
    /// whole reason the delay is two-tier instead of simply larger.
    ///
    /// Nothing stops when no breakpoint is armed, so the sleep is pure
    /// wall-clock. At `STEPPED_FRAME_DELAY` a thousand-frame `Drivetrain` trace
    /// would sleep for two and a half minutes with nobody watching any
    /// individual frame.
    #[test]
    fn a_free_running_session_keeps_the_short_delay() {
        let free = super::live_frame_delay(false);
        let stepped = super::live_frame_delay(true);
        assert!(
            free < stepped,
            "an unstepped session must not pay the stepping delay: {free:?} vs {stepped:?}"
        );
        assert_eq!(
            free,
            super::FREE_RUN_FRAME_DELAY,
            "the unarmed branch must return the free-run delay"
        );
    }
}

#[cfg(test)]
mod tests_playback {
    use super::LiveState;

    /// The frame counter must stay sensible with zero frames — the controls
    /// now render while a live session waits at the startup gate, so that
    /// state is reachable rather than hypothetical.
    #[test]
    fn frame_label_handles_the_empty_live_case() {
        use super::LiveState;
        assert_eq!(super::frame_label(0, 0, LiveState::Idle), "No frames yet");
        assert_eq!(super::frame_label(0, 1, LiveState::Idle), "Frame 1/1");
        assert_eq!(super::frame_label(3, 10, LiveState::Idle), "Frame 4/10");
    }

    /// A running live session must not print a denominator.
    ///
    /// Frames arrive one at a time, so the count so far always equals
    /// `cursor + 1` — the label read "1/1, 2/2, … 11/11", which says *you are at
    /// the end* on every single frame. The total is unknown until the session
    /// finishes; omitting it is the honest rendering. Doug caught this stepping
    /// through all four animations.
    #[test]
    fn a_running_live_session_shows_no_total() {
        use super::LiveState;
        assert_eq!(
            super::frame_label(0, 1, LiveState::Running),
            "Frame 1 \u{00b7} live"
        );
        assert_eq!(
            super::frame_label(10, 11, LiveState::Running),
            "Frame 11 \u{00b7} live"
        );
        // Arming has no frames yet, so the empty case still wins.
        assert_eq!(super::frame_label(0, 0, LiveState::Arming), "No frames yet");
        // Once finished, the frames are an ordinary recorded trace and the total
        // is real again.
        assert_eq!(super::frame_label(3, 11, LiveState::Finished), "Frame 4/11");
    }

    /// Controls are disabled only *while* a live session owns the cursor — from
    /// the Debug click through to the algorithm thread finishing.
    ///
    /// Two regressions are pinned here. `live_rx` is never cleared when a
    /// session ends, so `is_live()` stays true forever; gating on that alone
    /// left playback dead for good once the Debug button had been used. And
    /// `Arming` must count as busy: the handshake takes several frames during
    /// which the view still shows the *recorded* animation, so a boolean
    /// `is_live` left the controls live right after the click.
    #[test]
    fn controls_disabled_only_while_a_live_session_is_in_flight() {
        assert!(
            !LiveState::Idle.is_busy(),
            "recorded playback is always available"
        );
        assert!(
            LiveState::Arming.is_busy(),
            "the Debug click must disable immediately"
        );
        assert!(LiveState::Running.is_busy(), "the debugger owns the cursor");
        assert!(
            !LiveState::Finished.is_busy(),
            "after a session the frames are ordinary recorded frames"
        );
    }

    /// Idle is the only state with nothing to report; the rest are labelled.
    #[test]
    fn badge_present_except_when_idle() {
        assert!(LiveState::Idle.badge().is_none());
        for state in [LiveState::Arming, LiveState::Running, LiveState::Finished] {
            assert!(state.badge().is_some(), "{state:?} should carry a badge");
        }
    }
}

#[cfg(test)]
mod tests {
    /// A gesture must say what it will do, and admit that it sends something.
    ///
    /// Doug, 2026-07-28: left-click means "follow" on some surfaces and
    /// "point at" on others, and nothing told him which until after he clicked.
    /// He also noted that "point at" reads like a gesture with no consequence,
    /// while every left-click here writes `focus.json`. Both fixes live in
    /// these strings, so both are pinned here.
    #[test]
    fn gesture_hovers_name_the_verb_and_admit_the_send() {
        let start = follow_hover("emf.phi", false);
        assert!(
            start.starts_with("Follow emf.phi"),
            "must lead with the verb: {start}"
        );
        assert!(
            start.contains("sends it to Claude"),
            "must admit the side effect: {start}"
        );

        let stop = follow_hover("emf.phi", true);
        assert!(
            stop.starts_with("Stop following"),
            "the toggle must be legible: {stop}"
        );
        assert!(
            stop.contains("removes it"),
            "must say what it takes away: {stop}"
        );

        assert!(POINT_AT_HOVER.starts_with("Point at"), "{POINT_AT_HOVER}");
        assert!(
            POINT_AT_HOVER.contains("sends it to Claude"),
            "{POINT_AT_HOVER}"
        );

        // The two verbs must stay distinguishable — the whole point is that a
        // reader can tell which gesture they are about to make.
        assert_ne!(start, POINT_AT_HOVER);
        assert!(!POINT_AT_HOVER.contains("Follow"));
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn str_vec_extracts_strings() {
        let arr = json!(["a", "b", "c"]);
        assert_eq!(str_vec(Some(&arr)), vec!["a", "b", "c"]);
    }

    #[test]
    fn str_vec_skips_non_strings() {
        let arr = json!(["a", 42, "b", null]);
        assert_eq!(str_vec(Some(&arr)), vec!["a", "b"]);
    }

    #[test]
    fn str_vec_returns_empty_on_none() {
        assert!(str_vec(None).is_empty());
    }

    #[test]
    fn str_vec_returns_empty_on_non_array() {
        assert!(str_vec(Some(&json!("not an array"))).is_empty());
    }

    #[test]
    fn truncate_label_ascii() {
        assert_eq!(
            truncate_label("abcde", 3),
            "ab\u{2026}",
            "a shortened label must say it was shortened"
        );
        assert_eq!(
            truncate_label("ab", 3),
            "ab",
            "a label that fits is untouched"
        );
        assert_eq!(
            truncate_label("abc", 3),
            "abc",
            "exactly at the budget is a fit"
        );
    }

    /// **The regression test for the BLT graph's false equations.**
    ///
    /// `SingleInertia`'s residual `0 = der(phi) - w` is 16 characters against a
    /// 12-character node budget, and the old function returned `0 = der(phi)` — a
    /// well-formed equation saying the angle never changes. The Tarjan graph has no
    /// hover, so that was the whole of what the pane said about the node.
    #[test]
    fn a_truncated_equation_cannot_read_as_a_complete_one() {
        let residual = "0 = der(phi) - w";
        let shown = truncate_label(residual, 12);
        assert_ne!(
            shown, "0 = der(phi)",
            "this is the defect: a truncation that is itself a valid, false equation"
        );
        assert!(
            shown.ends_with('\u{2026}'),
            "anything dropped must be announced: {shown}"
        );
        assert_eq!(
            shown.chars().count(),
            12,
            "the marker comes out of the caller's budget, not on top of it: {shown}"
        );
    }

    /// The budget is characters, not bytes — the old form compared `len()` and sliced
    /// with `get(..max)`, so a multi-byte label was silently left at full length.
    #[test]
    fn the_budget_counts_characters_not_bytes() {
        // Six characters, twelve bytes: under a 10-character budget it must pass
        // through whole, where a byte comparison would have shortened it.
        let six = "\u{3b1}\u{3b2}\u{3b3}\u{3b4}\u{3b5}\u{3b6}";
        assert_eq!(six.len(), 12, "the fixture must actually be multi-byte");
        assert_eq!(truncate_label(six, 10), six);
        // And over budget it is shortened rather than waved through by a failed slice.
        assert_eq!(truncate_label(six, 4), "\u{3b1}\u{3b2}\u{3b3}\u{2026}");
    }

    #[test]
    fn truncate_label_multibyte_does_not_panic() {
        let s = "élan";
        // Was `== s`: the old byte-slicing form failed on the char boundary and
        // returned the label **unshortened**, and this test asserted that fallback as
        // if it were the intent. A budget of one leaves room for the marker alone.
        assert_eq!(truncate_label(s, 1), "\u{2026}");
        assert_eq!(truncate_label(s, 2), "é\u{2026}");
        assert_eq!(truncate_label(s, 0), "");
    }
}

/// The bare cross-pane identity inside a structural-report equation **label**.
///
/// `"f_x[0] (equation from src)"` → `"f_x[0]"`. A label with no parenthetical is
/// already the identity and passes through unchanged.
///
/// # Why this exists, and why it is not the preferred answer
///
/// `Incidence` keeps `equation_refs`, so `incidence_to_json` emits the true identity
/// straight from the writer. **`StructuralReport` does not** — its `matching` is
/// `Vec<(String, String)>` and `BlockReport::Scalar.equation` is documented as
/// *"Equation label"*, so the bare reference is discarded at that boundary. The
/// matching and BLT panes have nothing else to publish an `id` from.
///
/// So this recovers an identity Rumoca's own `equation_label` put there, from its own
/// documented shape `<identity> (<origin>)`. It is parsing our own format, not guessing
/// at someone else's — but it is still a *derivation* where the incidence path has a
/// *value*, and that difference is why it is checked rather than trusted:
/// `an_equation_id_names_the_same_equation_in_every_pane` requires every id produced
/// here to appear among the authoritative ids the incidence rows carry.
///
/// **The better fix is upstream**, and is logged rather than done: carrying the
/// reference alongside the label in `StructuralReport` would make this function
/// unnecessary. That is a change to a public Rumoca type with many construction sites,
/// which is not the additive shape the instrumentation rules ask for.
#[must_use]
pub fn equation_id_from_label(label: &str) -> &str {
    match label.find(" (") {
        Some(at) => &label[..at],
        None => label,
    }
}

/// Is this string a bare cross-pane equation identity — `f_x[19]`, and nothing else?
///
/// The shape is `<name>[<digits>]`. Deliberately not hard-coded to `f_x`: the
/// identity prefix is Rumoca's, and a second residual family would otherwise be
/// invisible to every check built on this.
#[must_use]
pub fn is_equation_id(s: &str) -> bool {
    let Some(rest) = s.strip_suffix(']') else {
        return false;
    };
    let Some((name, digits)) = rest.split_once('[') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
}

/// Is this a *decorated* equation label — an identity followed by its origin,
/// `f_x[19] (connection equation: src.p.v = R.p.v)`?
///
/// This is what a human reads in a matching or a block. It is **not** an identity:
/// pointing at it resolves to nothing, which is the bug this whole family exists for.
#[must_use]
pub fn is_decorated_equation_label(s: &str) -> bool {
    s.contains(" (") && is_equation_id(equation_id_from_label(s))
}

/// A place where a published stage tree names an equation but does not publish
/// the identity of the equation it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnidentifiedLabel {
    /// JSON path to the offending string, e.g. `blocks[3].tearing.residual_equations[0]`.
    pub path: String,
    /// The decorated label found there.
    pub label: String,
}

/// **Every decorated equation label in a published tree must have its bare id
/// recoverable from the same object.** This returns the places that fail.
///
/// # Why this is a walker and not a list of sites
///
/// Doug, 2026-08-15: *"Do we have an evidence-based reason to conclude that we have
/// fixed all id bugs?"* We did not. Four writers had been found in four attempts —
/// `incidence.rows`, `matching`, `blocks` (scalar), `blocks` (coupled) — each one
/// discovered by looking harder rather than by any check, and each fix had felt
/// complete at the time. A fifth (`blocks[].tearing`) turned up while writing this
/// paragraph, and it was invisible to a field-name scan because its labels are **bare
/// array elements with no field name at all.**
///
/// Manual enumeration was not converging, so this inverts it: **the data enumerates
/// the sites.** A stage tree that grows a new equation-naming field next month fails
/// on arrival rather than waiting to be pointed at.
///
/// # The property, exactly
///
/// For each JSON object, the identities *available* there are every bare id appearing
/// as one of its own field values or inside one of its own string arrays. Every
/// decorated label at that same level must have its id among them. That admits both
/// shapes actually in use — `{"equation": <label>, "id": <id>}` and
/// `{"equations": [<label>…], "ids": [<id>…]}` — without mandating a spelling, because
/// what a capture needs is that **the identity is in the node it captured**, not that a
/// particular key was used.
///
/// It deliberately does *not* check ordering within the parallel-array shape; that is
/// `an_equation_id_names_the_same_equation_in_every_pane`'s job, which compares against
/// the authoritative ids from a real compile.
#[must_use]
pub fn unidentified_equation_labels(value: &serde_json::Value) -> Vec<UnidentifiedLabel> {
    let mut out = Vec::new();
    walk_for_labels(value, String::new(), &mut out);
    out
}

fn walk_for_labels(value: &serde_json::Value, path: String, out: &mut Vec<UnidentifiedLabel>) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            // Every identity this object makes available, whatever key carries it.
            let mut ids: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for v in map.values() {
                match v {
                    Value::String(s) if is_equation_id(s) => {
                        ids.insert(s.as_str());
                    }
                    Value::Array(a) => {
                        for e in a {
                            if let Value::String(s) = e
                                && is_equation_id(s)
                            {
                                ids.insert(s.as_str());
                            }
                        }
                    }
                    _ => {}
                }
            }

            // **A compacted family is identified by its ROW RANGE, not by an equation id.**
            //
            // `BlockReport::StructuredScalar` stands for a whole regular family, and
            // `worker::block_to_json` deliberately publishes no `id` for it: no single
            // row is the right answer, and emitting one *"would make a capture resolve to
            // whichever row the derivation happened to land on"*. Its `origin` is
            // provenance — where the family starts — and it is spelled like a label, so
            // the scan below would call it unidentified.
            //
            // It is not. Since 2026-11-06 the block carries `first_row` and `row_count`
            // (published for `fidelity::check_f4`, which needs the same thing to check the
            // partition), and **that pair is the identity**: it resolves the family to
            // exactly the rows it stands for, which an equation id could not do. So the
            // presence of both is accepted here rather than exempting the field.
            let identified_by_row_range = map.contains_key("first_row")
                && map.contains_key("row_count")
                && map.get("kind").and_then(Value::as_str) == Some("structured_scalar");

            for (k, v) in map {
                let child = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match v {
                    Value::String(s)
                        if is_decorated_equation_label(s)
                            && !ids.contains(equation_id_from_label(s))
                            && !identified_by_row_range =>
                    {
                        out.push(UnidentifiedLabel {
                            path: child.clone(),
                            label: s.clone(),
                        });
                    }
                    Value::Array(a) => {
                        for (i, e) in a.iter().enumerate() {
                            if let Value::String(s) = e
                                && is_decorated_equation_label(s)
                                && !ids.contains(equation_id_from_label(s))
                            {
                                out.push(UnidentifiedLabel {
                                    path: format!("{child}[{i}]"),
                                    label: s.clone(),
                                });
                            }
                        }
                    }
                    _ => {}
                }
                walk_for_labels(v, child, out);
            }
        }
        Value::Array(a) => {
            for (i, e) in a.iter().enumerate() {
                walk_for_labels(e, format!("{path}[{i}]"), out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests_equation_identity {
    use super::{UnidentifiedLabel, unidentified_equation_labels};
    use serde_json::json;

    /// **The checker must fail on a label with no id beside it** — the must-fire
    /// rule. A walker that reports nothing is indistinguishable from a clean tree,
    /// and this one exists precisely because "looks clean" was wrong four times.
    #[test]
    fn a_label_without_its_id_is_reported() {
        // The object shape: `equation` with no sibling `id`.
        let bad = json!({ "blocks": [{ "equation": "f_x[3] (equation from R)" }] });
        let found = unidentified_equation_labels(&bad);
        assert_eq!(
            found,
            vec![UnidentifiedLabel {
                path: "blocks[0].equation".to_owned(),
                label: "f_x[3] (equation from R)".to_owned(),
            }],
            "a decorated label with no identity beside it must be reported",
        );

        // The bare-array shape, which a field-name scan cannot see at all — this
        // is how `tearing.residual_equations` hid.
        let bad = json!({ "tearing": { "residual_equations": ["f_x[0] (top-level)"] } });
        assert_eq!(
            unidentified_equation_labels(&bad)
                .iter()
                .map(|u| u.path.clone())
                .collect::<Vec<_>>(),
            vec!["tearing.residual_equations[0]"],
        );
    }

    /// Both shapes that carry an id are accepted, and the id may sit under any key —
    /// what a capture needs is the identity *in the node*, not a particular spelling.
    #[test]
    fn a_label_beside_its_id_is_accepted() {
        let ok = json!({
            "rows": [{ "equation": "f_x[3] (equation from R)", "id": "f_x[3]" }],
            "blocks": [{
                "equations": ["f_x[1] (a)", "f_x[2] (b)"],
                "ids": ["f_x[1]", "f_x[2]"],
            }],
        });
        assert!(
            unidentified_equation_labels(&ok).is_empty(),
            "both published shapes carry the identity: {:?}",
            unidentified_equation_labels(&ok),
        );
    }

    /// An id belonging to a *different* equation does not satisfy the label.
    ///
    /// Without this, a block that published one id for three equations would pass,
    /// and pointing at the other two would resolve to the first.
    #[test]
    fn the_wrong_id_does_not_count_as_an_id() {
        let bad = json!({ "equations": ["f_x[1] (a)", "f_x[2] (b)"], "ids": ["f_x[1]"] });
        assert_eq!(
            unidentified_equation_labels(&bad)
                .iter()
                .map(|u| u.label.clone())
                .collect::<Vec<_>>(),
            vec!["f_x[2] (b)"],
        );
    }

    /// **No committed trace names an equation it cannot identify.**
    ///
    /// The traces are what `gen_trace` wrote through the same `*_to_json` writers the
    /// running app uses, so this is a fast (no-compile) check over every stage of every
    /// specimen — including the coupled blocks and tearing reports that `RcCircuit` does
    /// not have. The live-compile counterpart is
    /// `doc_citations::an_equation_id_names_the_same_equation_in_every_pane`.
    #[test]
    fn every_committed_trace_identifies_every_equation_it_names() {
        let notebook =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/specimen-notebook");
        let mut checked = 0usize;
        let mut labels_seen = 0usize;
        let mut findings: Vec<String> = Vec::new();

        for specimen in std::fs::read_dir(&notebook)
            .expect("the notebook exists")
            .flatten()
        {
            let trace = specimen.path().join("trace");
            let Ok(stages) = std::fs::read_dir(&trace) else {
                continue;
            };
            for stage in stages.flatten() {
                let path = stage.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("readable stage file");
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                checked += 1;
                labels_seen += text.matches("] (").count();
                let rel = format!(
                    "{}/{}",
                    specimen.file_name().to_string_lossy(),
                    path.file_name().unwrap_or_default().to_string_lossy(),
                );
                for u in unidentified_equation_labels(&value) {
                    findings.push(format!("{rel}: {} = {:?}", u.path, u.label));
                }
            }
        }

        assert!(
            checked > 50 && labels_seen > 100,
            "only {checked} stage files with {labels_seen} labels were scanned; this is \
             not exercising what it claims",
        );
        assert!(
            findings.is_empty(),
            "{} published equation labels carry no identity, so pointing at them \
             resolves to nothing:\n  {}",
            findings.len(),
            findings.join("\n  "),
        );
    }

    /// **The row-range identity is accepted, and its absence is still caught.**
    ///
    /// The scan above gained an acceptance on 2026-11-06: a `structured_scalar` block's
    /// `origin` is spelled like an equation label but is identified by `first_row` /
    /// `row_count` rather than by an id. **An acceptance is a hole unless something
    /// proves it is the intended shape and only that shape** — which is the lesson this
    /// codebase keeps relearning, so it is proved here rather than assumed.
    #[test]
    fn a_compacted_family_is_identified_by_its_row_range_and_not_by_nothing() {
        let with_range = serde_json::json!({
            "kind": "structured_scalar",
            "origin": "f_x[0] (i)",
            "point_count": 8,
            "equations_per_point": 1,
            "first_row": 0,
            "row_count": 8,
        });
        assert!(
            super::unidentified_equation_labels(&with_range).is_empty(),
            "a family carrying its row range is identified: {:?}",
            super::unidentified_equation_labels(&with_range),
        );

        // The must-fire half: drop the range and the label is unidentified again.
        let without_range = serde_json::json!({
            "kind": "structured_scalar",
            "origin": "f_x[0] (i)",
            "point_count": 8,
            "equations_per_point": 1,
        });
        assert!(
            !super::unidentified_equation_labels(&without_range).is_empty(),
            "a family with neither an id nor a row range resolves to nothing and must \
             still be reported",
        );

        // And the acceptance must not leak to other block kinds.
        let scalar = serde_json::json!({
            "kind": "scalar",
            "equation": "f_x[0] (i)",
            "first_row": 0,
            "row_count": 1,
        });
        assert!(
            !super::unidentified_equation_labels(&scalar).is_empty(),
            "only a compacted family is identified by a row range; a scalar block still \
             needs its id",
        );
    }
}
