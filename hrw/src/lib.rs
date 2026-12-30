//! HRW Observatory library crate — module registration and shared exports.
//!
//! ## Why a library crate?
//!
//! Rust binaries (`main.rs`) cannot be depended on by other targets. By putting
//! all modules in a library crate (`lib.rs`), both the GUI binary (`main.rs`)
//! *and* headless tools (`tools/gen_trace`, which writes a test model's durable
//! compilation trace log) can share one implementation of the compilation
//! pipeline. The binary is a thin shell that launches eframe; all logic lives here.
//!
//! ## Module map
//!
//! The observatory is organized around a few key roles:
//!
//! - **`app`** — the top-level `eframe::App` implementation: UI layout, tab bar,
//!   model list, and the glue that wires everything together each frame.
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
//! - **`playback`** — frames and cursor shared by every
//!   animated algorithm view (`Playback<T>`), plus the `Animated` trait.
//! - **`pre_lowering_anim`** — replay of `pre()` lowering: where a `__pre__.x`
//!   parameter slot is manufactured (idea #40).
//! - **`project`** — a model's project (HCF's chapters and films), read from the
//!   project's own `hrw-project.toml`, never guessed from a name.
//! - **`colors`** — shared color constants used across canvas and view modules.
//! - **`field_help`** — build-time-embedded doc comments for IR fields (fast help);
//!   **`field_help_harvest`** makes the table from the crates and checks it is current.
//! - **`arch_doc`** — the derived numbers in `docs/architecture.md` (stage roster,
//!   module sizes, `App` field groups), generated into marker-delimited regions so
//!   the document cannot transcribe a count that then rots.

/// The platform's path separator **as a string literal**, so `concat!` can use it.
///
/// `concat!(env!("CARGO_MANIFEST_DIR"), "/test-models")` is a mixed path on Windows —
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

pub mod arch_doc;
pub mod asking;
pub mod bridge;
pub mod chat;
pub mod colors;
pub mod compile_report;
pub mod compiled;
pub mod connection_anim;
pub mod context_hook;
pub mod cosim;
pub mod curve_point;
pub mod dae_construction;
pub mod dae_counts;
pub mod dae_expr_format;
pub mod diagnostics;
pub mod diagram;
pub mod doc_citations;
pub mod doc_sizes;
pub mod equation_sheet;
pub mod equation_sheet_view;
pub mod equation_text;
pub mod error_blocks;
pub mod expr_format;
pub mod fidelity;
pub mod field_help;
pub mod field_help_harvest;
pub mod figure;
pub mod finding;
pub mod flatten_view;
/// Which pre-commit gate a change needs. Used by `tools/gate.rs`, and here
/// rather than there so the decision is reachable by a test.
pub mod gate_policy;
pub mod identifier_index;
pub mod incidence_view;
pub mod index_reduction_view;
pub mod instance_tree;
pub mod instance_view;
pub mod json_read;
pub mod links;
pub mod log_view;
pub mod machine_policy;
pub mod matching_anim;
pub mod matching_ledger;
pub mod matrix_marks;
pub mod modelica_lex;
pub mod models;
/// The acceptance ladder for `docs/ideas.md` #83 (general Pantelides). All five
/// rungs pass on v0.10.4, none `#[ignore]`d (they were, until it landed). Test-only,
/// but a normal module so the compiler keeps it building against today's API.
pub mod pantelides_ladder;
pub mod parse_view;
pub mod playback;
pub mod plot_labels;
pub mod pointing;
pub mod pre_lowering_anim;
pub mod prerequisites;
pub mod project;
pub mod promote;
pub mod reduction_anim;
pub mod reduction_view;
pub mod report;
pub mod report_matrix;
pub mod report_plot;
pub mod report_replay;
pub mod report_source;
pub mod simplify_view;
pub mod simulation_view;
pub mod source_mentions;
pub mod source_summary;
pub mod source_tokens;
pub mod source_view;
pub mod spyplot;
pub mod stage_hovers;
pub mod stage_summaries;
pub mod stage_view;
pub mod structural_view;
pub mod survey;
pub mod sweep_watchdog;
pub mod tarjan_anim;
pub mod tearing_anim;
#[cfg(test)]
pub mod test_support;
pub mod timing;
pub mod tree_facts;
pub mod variable_browser;
pub mod walk_marks;
pub mod walk_writer;
pub mod worker;

/// Minimum zoom level at which node labels are drawn in graph views
/// (e.g. Tarjan SCC). Graph nodes are larger than matrix cells, so
/// labels remain readable at a lower zoom.
pub const NODE_LABEL_ZOOM_THRESHOLD: f32 = 10.0;

/// Truncate a label to at most `max` bytes, returning a sub-slice.
/// Falls back to the full string if the boundary isn't char-aligned.
/// The source roots needed to compile a model that uses the MSL.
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
/// `tests_one_home::no_second_copy_of_the_msl_root_list` now makes it countable.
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
/// `tests_one_home` stays satisfied.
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
    /// `tools/` for the versioned directory names a split root list has to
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

        let mut dirs = vec![root.join("src"), root.join("tools")];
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

/// Label for the frame counter. A trace with no frames has no "Frame 1/0".
pub fn frame_label(cursor: usize, n_frames: usize) -> String {
    if n_frames == 0 {
        "No frames yet".to_owned()
    } else {
        format!("Frame {}/{}", cursor + 1, n_frames)
    }
}

/// A JSON list of names as a `Vec<String>`, saying what it could not read.
///
/// **It replaced `str_vec`, which dropped what it could not read in silence.** That
/// shared helper was the `filter_map` audit's blind spot (2026-08-04): the audit
/// grepped each file for the literal token, so the nine call sites that reached the
/// same silent loss *through `str_vec`* were invisible to it — a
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

#[cfg(test)]
mod tests_playback {
    /// The frame counter counts from 1, and stays sensible with no frames.
    #[test]
    fn frame_label_counts_from_one_and_handles_no_frames() {
        assert_eq!(super::frame_label(0, 0), "No frames yet");
        assert_eq!(super::frame_label(0, 1), "Frame 1/1");
        assert_eq!(super::frame_label(3, 10), "Frame 4/10");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn str_vec_checked_extracts_strings() {
        let arr = json!(["a", "b", "c"]);
        assert_eq!(
            str_vec_checked(Some(&arr), "x"),
            (vec!["a".into(), "b".into(), "c".into()], None)
        );
    }

    /// A member that is not a name is reported, never dropped in silence.
    #[test]
    fn str_vec_checked_reports_non_strings() {
        let arr = json!(["a", 42, "b", null]);
        let (names, problem) = str_vec_checked(Some(&arr), "equations");
        assert_eq!(names, vec!["a", "b"]);
        let problem = problem.expect("two entries were not names");
        assert!(problem.contains("2 of 4 `equations`"), "{problem}");
    }

    #[test]
    fn str_vec_checked_is_quiet_on_an_absent_key_and_loud_on_a_non_list() {
        assert_eq!(str_vec_checked(None, "x"), (Vec::new(), None));
        let (names, problem) = str_vec_checked(Some(&json!("not an array")), "x");
        assert!(names.is_empty());
        assert!(problem.is_some());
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
/// `Incidence` keeps `equation_refs`, so the incidence writer emits the true identity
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
    /// test model — including the coupled blocks and tearing reports that `RcCircuit` does
    /// not have. The live-compile counterpart is
    /// `doc_citations::an_equation_id_names_the_same_equation_in_every_pane`.
    #[test]
    fn every_committed_trace_identifies_every_equation_it_names() {
        let notebook =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
        let mut checked = 0usize;
        let mut labels_seen = 0usize;
        let mut findings: Vec<String> = Vec::new();

        for test_model in std::fs::read_dir(&notebook)
            .expect("the notebook exists")
            .flatten()
        {
            let trace = test_model.path().join("trace");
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
                    test_model.file_name().to_string_lossy(),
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

#[cfg(test)]
mod tests_tools {
    /// **Every program in `tools/` is built, and nothing listed is missing** (2026-12-27).
    ///
    /// The headless tools live in `tools/` with `autoexamples = false` (`Cargo.toml` says
    /// why), so Cargo builds only those its `[[example]]` entries list. A tool added to the
    /// folder and not to the list would be silently never built, and a listed one deleted
    /// would fail every build; this names either.
    #[test]
    fn every_tool_is_listed_in_cargo_toml() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut on_disk: Vec<String> = std::fs::read_dir(root.join("tools"))
            .expect("tools/")
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .filter(|name| name.ends_with(".rs"))
            .map(|name| format!("tools/{name}"))
            .collect();
        on_disk.sort();
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
        let mut listed: Vec<String> = manifest
            .lines()
            .filter_map(|line| line.trim().strip_prefix("path = \""))
            .filter_map(|rest| rest.strip_suffix('"'))
            .filter(|path| path.starts_with("tools/"))
            .map(str::to_owned)
            .collect();
        listed.sort();
        assert!(!on_disk.is_empty(), "tools/ holds the headless tools");
        assert_eq!(
            on_disk, listed,
            "tools/ and Cargo.toml's [[example]] list differ"
        );
    }
}
