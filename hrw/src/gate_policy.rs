//! Which pre-commit gate a change needs, decided from the paths it touches.
//!
//! `CLAUDE.md` states the rule as a shell grep: a change touching `src/`,
//! `crates/`, `tools/` or a `Cargo.toml` needs the **full** gate (~230 s);
//! anything else is docs or labs and needs the **fast** one. *"A docs-only change
//! cannot regress compile-heavy behaviour, so paying 225 s for it is ritual rather
//! than evidence."*
//!
//! # Why this is a library function and not three lines in the runner
//!
//! `tools/gate.rs` is the only caller, and an example's code is **reachable by no
//! test** — `cargo test -p hrw --lib` does not run one. That matters here more than
//! it usually would, because of which way this decision fails: choosing FULL when
//! FAST would do costs four minutes and is obvious, while **choosing FAST when FULL
//! was needed is silent** and lets a `src/` change reach a commit gated only by the
//! cheap suite.
//!
//! A wrong negative that nothing checks is the error this repository treats as the
//! one nobody catches, so the rule lives where a test can reach it and the runner
//! keeps only the part that talks to git.

/// Does a change touching these paths need the full gate?
///
/// Paths are repository-relative and in git's spelling (forward slashes), which is
/// what `git status --porcelain` emits on every platform including Windows.
///
/// **Unknown means expensive.** An empty iterator returns `false` — there is nothing
/// to gate — but any path the caller could not classify should be passed through
/// rather than dropped, because the safe verdict is the costly one.
pub fn needs_full_gate<'a>(changed: impl IntoIterator<Item = &'a str>) -> bool {
    changed.into_iter().any(|p| {
        !is_checked_content(p)
            && (p.starts_with("hrw/src/")
                || p.starts_with("hrw/tools/")
                // Only the full gate runs these tests, and the baseline over these models.
                || p.starts_with("hrw/tests/")
                || p.starts_with("hrw/test-models/")
                || p.starts_with("crates/")
                || p.ends_with("Cargo.toml"))
    })
}

/// The list of verified readings (`prerequisites.rs`), content that sits beside the code
/// that reads it.
const READINGS: &str = "hrw/src/prerequisites.json";

/// The tests that check HRW's content, by name: what a [`is_content_only`] change runs.
/// `every_content_check_exists` fails if one is renamed, since a filter that matches
/// nothing passes.
pub const CONTENT_CHECKS: [&str; 3] = [
    "the_list_of_readings_is_whole",
    "every_committed_walk_is_whole_and_reads",
    "a_committed_co_simulation_walk_is_found_from_its_kept_run",
];

/// Is this a file HRW **reads while it runs and never compiles in**, with a check of its
/// own: the committed walks and the list of verified readings?
fn is_checked_content(path: &str) -> bool {
    path == READINGS || path.starts_with("hrw/walks/")
}

/// Is this change **content**: walks or readings, with or without documents beside them?
///
/// Doug, 2026-12-28, on learning that a corrected web link ran the full gate: *"Friction,
/// such as waiting for builds, greatly reduces the educational effectiveness of this
/// project … We must do what we can to eliminate unnecessary full gate runs."* Such a
/// change cannot alter the build, so it runs [`CONTENT_CHECKS`] and nothing else. One path
/// of any other kind takes the verdict that path needs, as in [`is_docs_only`].
pub fn is_content_only<'a>(changed: impl IntoIterator<Item = &'a str>) -> bool {
    let mut any = false;
    for p in changed {
        if is_checked_content(p) {
            any = true;
        } else if !is_docs_only([p]) {
            return false;
        }
    }
    any
}

/// Does a change touch the path that decides **what HRW reports Rumoca did**?
///
/// # Why this needs its own question
///
/// The gate answers *"did anything break"*. It cannot answer *"did this change what
/// Rumoca produces"*, **because the gate was green before the change too** — and on
/// 2026-08-04 a corpus-scale fidelity programme reported 2,614 models green with zero
/// violations while the observatory's log and UI carried fictions.
///
/// `CLAUDE.md` already prescribes the notebook content check for any change to the
/// compile or library-loading path: it compares every test model's committed per-stage IR
/// against a fresh compile, so drift is visible rather than merely possible. It costs
/// about 109 s and, until 2026-08-24, **it was a rule to remember rather than a step
/// that runs.**
///
/// # Why the answer is a whole file rather than a line range
///
/// `compile_target` is 1,085 lines and moves. A range would rot on the next edit and
/// fail *open* — silently answering "not the compile path" for a change that is. The
/// whole of `worker.rs` is the honest over-approximation: everything in it either is
/// the compile path, feeds it, or reads what it produced, and the cost of a false
/// positive is 109 s while the cost of a false negative is undetected drift.
pub fn touches_the_compile_path<'a>(changed: impl IntoIterator<Item = &'a str>) -> bool {
    changed
        .into_iter()
        .any(|p| p.starts_with("hrw/src/worker") || p.starts_with("crates/"))
}

/// The `crates/<name>/…` packages a change touches, deduplicated.
///
/// Each needs **both** `cargo fmt` and `cargo clippy` before it is committed. `fmt`
/// was missing from that rule until 2026-08-05 and cost 82 unformatted hunks across
/// four crates, accumulated over a week in which clippy was run every time — so the
/// list is derived rather than remembered.
pub fn touched_rumoca_crates<'a>(changed: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = changed
        .into_iter()
        .filter_map(|p| p.strip_prefix("crates/"))
        .filter_map(|rest| rest.split('/').next())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Is this change **inert to the Rust build** — documents and nothing else?
///
/// # Why a fourth verdict: the gate made Doug close HRW to edit markdown
///
/// Doug, 2026-09-24, on why he was reluctant to keep lectures in the repository at
/// all: *"having those lectures be part of HRW means having to run tests every time
/// that I ask you to make a change to those lectures."* He was describing a real
/// cost, and it was **this function's absence**.
///
/// `tools/gate.rs` checked whether `hrw.exe` was locked **before** it read the
/// diff, and the FAST tier includes `clippy -p hrw --all-targets`, which builds the
/// bin. So editing `tech-debt.md` demanded a relink of the binary for a lint that
/// cannot be affected by editing markdown — and HRW had to be closed twice in one
/// session to commit prose. It is the argument this module's own header makes about
/// FULL (*"paying 225 s for it is ritual rather than evidence"*) one tier further
/// down, unapplied.
///
/// **`clippy hrw` is the only gate step that builds `hrw.exe`.** `cargo fmt`, the
/// three generators (`cargo run --example`) and `cargo test --lib` all build the lib
/// or an example and never the bin — measured 2026-09-24, when `cargo test -p hrw
/// --lib` ran all 885 tests with HRW open.
///
/// # Why `hrw/` AND an extension, rather than either alone
///
/// **A markdown file is not automatically inert.**
/// `crates/rumoca/tests/examples_smoke/solve_tensor_smoke_tests.rs` pulls
/// `docs/user-guide/src/language/arrays-pde.md` in with `include_str!`, eight times —
/// so a `.md` under `crates/` **is** compiled, and a predicate keyed on the extension
/// alone would call a real source change inert. HRW itself has no `include_str!` of a
/// `.md` or `.txt`; its only embedded asset is `src/field_help.json`, which lives
/// under `hrw/src/` and is excluded here twice over.
///
/// # The failure asymmetry, which is why this is allow-list shaped
///
/// Same as [`needs_full_gate`]: calling a change docs-only when it was not is
/// **silent**, while the reverse costs seconds and is obvious. So **every** path must
/// be recognised, an unknown extension disqualifies the whole diff, and an empty
/// change is not docs-only — there is nothing to gate.
pub fn is_docs_only<'a>(changed: impl IntoIterator<Item = &'a str>) -> bool {
    let mut any = false;
    for p in changed {
        any = true;
        let under_hrw_docs = p.starts_with("hrw/docs/")
            // The governing documents at `hrw/`'s root: CLAUDE.md, DECISIONS.md, README.md.
            || (p.starts_with("hrw/") && !p["hrw/".len()..].contains('/'));
        let inert_kind = p.ends_with(".md") || p.ends_with(".txt");
        if !(under_hrw_docs && inert_kind) {
            return false;
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The costly verdict is the safe one, and each trigger is checked
    /// separately.**
    ///
    /// One assertion per path class rather than one mixed list: a single list would
    /// pass on any one trigger working, which is how a rule ends up covering less
    /// than it claims.
    #[test]
    fn every_full_gate_trigger_fires_on_its_own() {
        assert!(needs_full_gate(["hrw/src/app.rs"]));
        assert!(needs_full_gate(["hrw/tools/gate.rs"]));
        assert!(needs_full_gate([
            "crates/rumoca-phase-structural/src/matching.rs"
        ]));
        assert!(needs_full_gate(["hrw/tests/msl_resolve.rs"]));
        assert!(needs_full_gate(["hrw/test-models/Drivetrain.mo"]));
        assert!(needs_full_gate(["hrw/Cargo.toml"]));
        assert!(needs_full_gate(["Cargo.toml"]));
    }

    /// **A walk or a corrected reading runs its own checks, and nothing beside it is let
    /// through with it** (Doug, 2026-12-28).
    #[test]
    fn content_runs_its_own_checks_and_shelters_nothing_else() {
        let walk = "hrw/walks/plain/TankLevel/TankLevel-cosim-1/walk.json";
        for change in [
            vec![READINGS],
            vec![walk],
            vec![READINGS, walk, "hrw/DECISIONS.md"],
        ] {
            assert!(is_content_only(change.iter().copied()), "{change:?}");
            assert!(!needs_full_gate(change.iter().copied()), "{change:?}");
            assert!(!is_docs_only(change.iter().copied()), "{change:?}");
        }
        for code in [
            "hrw/src/prerequisites.rs",
            "hrw/src/field_help.json",
            "crates/rumoca-sim/src/lib.rs",
            "hrw/Cargo.toml",
        ] {
            assert!(!is_content_only([READINGS, code]), "{code}");
            assert!(needs_full_gate([READINGS, code]), "{code}");
        }
        assert!(!is_content_only([walk, "hrw/gpui/src/window.rs"]));
        // Documents alone are the docs verdict, and nothing changed is neither.
        assert!(!is_content_only(["hrw/DECISIONS.md"]));
        assert!(!is_content_only([]));
    }

    /// Each content check is a test that exists: `cargo test` with a filter that matches
    /// nothing is green, so a renamed check would leave content unchecked in silence.
    #[test]
    fn every_content_check_exists() {
        let sources = [
            include_str!("prerequisites.rs"),
            include_str!("walk_writer.rs"),
            include_str!("cosim.rs"),
        ];
        for name in CONTENT_CHECKS {
            let test = format!("#[test]\n    fn {name}()");
            assert!(sources.iter().any(|s| s.contains(&test)), "no test {name}");
        }
    }

    /// Docs, labs and notebooks are the fast case — the one the rule exists to make
    /// cheap, since most commits in a running session are exactly this.
    #[test]
    fn documents_and_labs_do_not_need_the_full_gate() {
        assert!(!needs_full_gate(["hrw/docs/fixture-labs/matching.md"]));
        assert!(!needs_full_gate(["hrw/CLAUDE.md", "hrw/DECISIONS.md"]));
        assert!(!needs_full_gate([
            "hrw/docs/test-model-notebook/RcCircuit/purpose.md"
        ]));
        assert!(!needs_full_gate([]), "nothing changed, nothing to gate");
    }

    /// **Raising a reading-path budget is a prose commit, and gates like one.**
    ///
    /// This is the whole return on moving those numbers out of `doc_citations.rs` on
    /// 2026-08-31, so it is pinned rather than assumed. Doug: *"It seems that we trigger a
    /// lot of full test runs because of that one file."* While the budgets were `const`s in
    /// `src/`, a prose commit that pushed a document over its limit had to raise one — and
    /// that single edited number turned a ~6 s gate into a ~170 s one. Two commits pushed
    /// that day were exactly this shape.
    ///
    /// **It changes no verdict that was ever right.** The budgets are data about documents;
    /// they move when documents move. Editing a *checker* in `doc_citations.rs` still
    /// means FULL, as the case below requires — which is not a nicety, since four tests in
    /// that file are slow-gated and guard `connect-expansion`'s tables against a real
    /// compile.
    #[test]
    fn a_budget_bump_beside_prose_stays_fast_but_a_checker_edit_does_not() {
        assert!(!needs_full_gate([
            "hrw/docs/reading-budgets.txt",
            "hrw/docs/fixture-labs/connect-expansion.md",
            "hrw/CLAUDE.md",
        ]));
        assert!(
            needs_full_gate(["hrw/docs/reading-budgets.txt", "hrw/src/doc_citations.rs"]),
            "editing the checker itself is still a src/ change",
        );
    }

    /// **One `src/` file among twenty documents still means FULL.**
    ///
    /// The mixed commit is the case that matters: a session that edits ten labs and
    /// one module must not be gated by the labs.
    #[test]
    fn one_source_file_among_documents_still_needs_the_full_gate() {
        assert!(needs_full_gate([
            "hrw/docs/fixture-labs/matching.md",
            "hrw/docs/ideas.md",
            "hrw/src/playback.rs",
            "hrw/docs/vision.md",
        ]));
    }

    /// A path that looks close but is not one of the triggers must not fire.
    ///
    /// `hrw/src/` is a prefix match, so a *document* whose path merely contains
    /// `src` must not be mistaken for source — and `Cargo.lock` is not `Cargo.toml`.
    #[test]
    fn a_near_miss_is_not_a_trigger() {
        assert!(!needs_full_gate(["hrw/docs/source-tooling-plan.md"]));
        assert!(!needs_full_gate(["hrw/vscode-extension/src/extension.ts"]));
        assert!(
            !needs_full_gate(["Cargo.lock"]),
            "the lock file moves on any dependency change and builds nothing by itself"
        );
    }

    /// **The compile path is recognised, and the over-approximation is deliberate.**
    ///
    /// A `crates/rumoca-*` change alters what the compiler itself does, and a
    /// `worker.rs` change alters what HRW reports it did — both are exactly the
    /// question the notebook check answers and the gate cannot.
    ///
    /// The last two assertions are the point of the shape: `app.rs` renders what the
    /// compile produced but cannot change it, and a lab is prose. Charging those 109 s
    /// would make the step feel like a tax and get it switched off, which is how a
    /// check that cries wolf dies.
    #[test]
    fn a_change_to_what_the_compiler_reports_asks_for_the_notebook_check() {
        assert!(touches_the_compile_path(["hrw/src/worker.rs"]));
        assert!(touches_the_compile_path(["hrw/src/worker/preparation.rs"]));
        assert!(touches_the_compile_path([
            "crates/rumoca-phase-structural/src/matching.rs"
        ]));
        assert!(
            touches_the_compile_path(["hrw/docs/vision.md", "hrw/src/worker.rs"]),
            "one compile-path file among documents is still the compile path",
        );

        assert!(
            !touches_the_compile_path(["hrw/src/app.rs", "hrw/src/playback.rs"]),
            "rendering what a compile produced cannot change what it produced",
        );
        assert!(!touches_the_compile_path([
            "hrw/docs/fixture-labs/matching.md"
        ]));
    }

    #[test]
    fn touched_crates_are_named_once_each() {
        let changed = [
            "crates/rumoca-phase-structural/src/matching.rs",
            "crates/rumoca-phase-structural/src/tarjan.rs",
            "crates/rumoca-compile/src/lib.rs",
            "hrw/src/playback.rs",
            "hrw/docs/vision.md",
        ];
        assert_eq!(
            touched_rumoca_crates(changed),
            vec![
                "rumoca-compile".to_owned(),
                "rumoca-phase-structural".to_owned()
            ],
            "two files in one crate are one crate, and hrw/ is not under crates/",
        );
        assert!(touched_rumoca_crates(["hrw/src/app.rs"]).is_empty());
    }

    /// **Documents are inert to the Rust build; almost nothing else is.**
    ///
    /// The dangerous direction is a false *positive* — calling a source change inert
    /// skips `clippy` silently — so the negative cases outnumber the positive ones and
    /// each is listed for its own reason.
    #[test]
    fn only_hrw_documents_count_as_docs_only() {
        // The case this was written for.
        assert!(is_docs_only(["hrw/docs/dae-pendulum.md"]));
        assert!(is_docs_only(["hrw/docs/fixture-labs/tearing.md"]));
        assert!(is_docs_only(["hrw/docs/fixture-labs/pinned-claims.txt"]));
        // Governing documents at hrw/'s root.
        assert!(is_docs_only(["hrw/CLAUDE.md", "hrw/DECISIONS.md"]));
        assert!(is_docs_only(["hrw/docs/tech-debt.md", "hrw/CLAUDE.md"]));

        // **A markdown file under `crates/` is COMPILED**, via `include_str!` in
        // `solve_tensor_smoke_tests.rs`. Keying on the extension alone would call this
        // inert, which is the silent failure.
        assert!(!is_docs_only([
            "crates/rumoca/docs/user-guide/src/language/arrays-pde.md"
        ]));
        // Rust, always.
        assert!(!is_docs_only(["hrw/src/worker.rs"]));
        assert!(!is_docs_only(["hrw/tools/gate.rs"]));
        // A test model changes what the compiler produces and needs the corpus baseline.
        assert!(!is_docs_only(["hrw/test-models/SingleInertia.mo"]));
        // A committed trace is a measurement, not prose.
        assert!(!is_docs_only([
            "hrw/docs/test-model-notebook/SingleInertia/trace/dae.json"
        ]));
        // An embedded asset, and it is under `hrw/src/` besides.
        assert!(!is_docs_only(["hrw/src/field_help.json"]));
        // A Cargo.toml is never docs, wherever it sits.
        assert!(!is_docs_only(["hrw/Cargo.toml"]));

        // **Mixed diffs take the expensive verdict.** One source file disqualifies the
        // whole change, however much prose accompanies it.
        assert!(!is_docs_only([
            "hrw/docs/tech-debt.md",
            "hrw/src/worker.rs"
        ]));

        // Empty means nothing to gate, matching `needs_full_gate`'s convention.
        assert!(!is_docs_only(std::iter::empty()));
    }

    /// **Docs-only and full-gate are mutually exclusive**, or the runner's ordering
    /// would decide which one wins.
    ///
    /// Asserted rather than assumed: the two predicates were written six weeks apart
    /// and share no code, so nothing structural keeps them disjoint.
    #[test]
    fn docs_only_and_needs_full_gate_never_both_fire() {
        for change in [
            vec!["hrw/docs/dae-pendulum.md"],
            vec!["hrw/CLAUDE.md"],
            vec!["hrw/src/worker.rs"],
            vec!["crates/rumoca-solver/src/solver.rs"],
            vec!["hrw/docs/tech-debt.md", "hrw/src/worker.rs"],
            vec!["hrw/Cargo.toml"],
        ] {
            assert!(
                !(is_docs_only(change.iter().copied()) && needs_full_gate(change.iter().copied())),
                "{change:?} classified as BOTH docs-only and needing the full gate",
            );
        }
    }
}
