//! **Does HRW faithfully represent Rumoca?** — the F2–F5 invariant harness.
//!
//! `docs/fidelity-plan.md` in one sentence: *HRW must invent nothing and omit
//! nothing.* F1 compared HRW's re-derivations against a report and was retired at
//! the v0.10.0 port, when the animations stopped re-deriving: their frames are
//! captured from the compile, so there is no second answer to compare. The checks
//! here are different in kind and cheaper to trust.
//!
//! # Invariants, not expected answers
//!
//! The obstacle to testing at scale is **triage cost**: with unfamiliar models
//! every failure is an investigation, and a wrong finding costs more than a
//! missing one. An invariant dodges that. It does not ask what the right answer
//! is for a given model — it asserts a property that must hold for *every*
//! model, so a violation is definitionally a bug with nothing to adjudicate.
//!
//! That is what makes this affordable over 40–60 MSL models where a
//! compile-census is not (`docs/ideas.md` #51).
//!
//! # Why a harness rather than one test per check
//!
//! Each model is a full uncached compile against the MSL — seconds. Running
//! F2–F5 as four tests over the same corpus would compile every model four
//! times, which is what made F1 take 148s over ten test models.
//!
//! So: **compile once, apply every invariant, drop the model.** Memoizing
//! instead would hold every compiled model in memory at once, and the payload is
//! the entire compiled state — see `docs/ideas.md` #48 for why that trade runs
//! backwards on this machine.
//!
//! Violations are **collected and reported together**, not asserted one at a
//! time: a checker that stops at the first failure turns fixing a batch into a
//! sequence of rebuilds.
//!
//! # What a "subject" is
//!
//! Not "the structural report" — *every* report HRW publishes that carries an
//! incidence matrix. Today that is the Structural stage, the Index Reduction
//! stage, and the `before` report nested inside the latter. Walking them
//! generically matters: the `before` report carried the same equation-labelling
//! bug F1 found in the singular matching, and a check written against
//! "structural" alone would have missed it.

//! # The checks mirror the algorithm chain
//!
//! The fastest way to hold all of them. Structural analysis is a pipeline where
//! each step consumes the last:
//!
//! ```text
//! DAE -> incidence -> matching -> SCCs (Tarjan) -> BLT blocks -> tearing
//! ```
//!
//! **Each check guards one link.** F2 guards the incidence (everything indexes
//! into it); F5 guards the matching (a pair whose equation does not *contain*
//! its unknown is not a matching at all); F4 guards the BLT partition; F3
//! guards the counts across all of it. **F1 guarded the re-derivation** while the
//! animations re-ran these algorithms; they now play frames captured from the run
//! (`rumoca_phase_structural::preparation_trace`), and that capture is what stops
//! an animation teaching a decision Rumoca never made. *(Corrected 2026-11-28:
//! this described F1 as live.)*
//!
//! F6, F7, F8 and F9 sit outside the chain, guarding the derived views, the
//! capture vocabulary, scale, and failure reporting.
//!
//! **A break in an early link shows up as violations in every later one.** If
//! F2 fails, F5 and F4 almost certainly fail too — not because they are
//! separately wrong but because they consumed a matrix that was already wrong.
//! **Triage the earliest failing link first.** Full version in
//! `docs/fidelity-plan.md`.
//!
//! # Why the checks are not test-only code
//!
//! They were, until 2026-07-31. Running them over hundreds of MSL models needs a
//! second caller — `tools/fidelity_msl.rs` — and a check that exists twice is
//! a check that drifts, which is the exact defect F1 and F7 both found. So the
//! checks are ordinary module functions with **two** callers: the fast test over
//! the curated test models, and the scale runner.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::worker::StageBundle;

/// A report HRW publishes that carries an incidence matrix, together with the
/// incidence Rumoca built for the system it claims to describe.
///
/// `oracle` is `None` when the caller did not run the real preparation (the MSL
/// sweep's size cap): F2 then skips rather than guesses, because comparing
/// against the wrong system would manufacture failures — or, worse, pass.
pub struct Subject<'a> {
    /// Where this report lives, for a violation message: `Structural`,
    /// `IndexReduction`, `IndexReduction.before`.
    pub label: String,
    pub report: &'a Value,
    pub oracle: Option<&'a IncidenceOracle>,
}

/// An incidence as Rumoca built it in the run that simulates: F2's oracle.
///
/// **Why this replaced a `&Dae` on 2026-11-27.** F2 used to call `build_incidence`
/// on the compile's raw DAE, and its reduced oracle called `prepare_for_solve` on
/// that DAE too. Neither is a run Rumoca makes: solve lowering simplifies the DAE
/// first (the Simplify tab) and analyses *that*. Once the tabs read the real run,
/// the old oracle reported 273 "violations" — every one of them the oracle being
/// wrong, not the tab. The standing rule in the workspace `CLAUDE.md` (*every tab
/// observes the run that simulates*) is the reason for the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncidenceOracle {
    /// Unknown names, in column order.
    pub unknowns: Vec<String>,
    /// `equation_label` of each row, in row order.
    pub labels: Vec<String>,
    /// Column set of each row, in row order.
    pub rows: Vec<BTreeSet<usize>>,
}

/// F2's oracles for one model, from one real preparation.
#[derive(Debug, Default)]
pub struct RealRunOracles {
    /// The analysis the Structural tab shows: the first `Source` analysis.
    pub structural: Option<IncidenceOracle>,
    /// The prepared system lowering consumed, which Index reduction's `after` shows.
    pub reduced: Option<IncidenceOracle>,
}

impl RealRunOracles {
    /// Run Rumoca's real simulation preparation of `dae` and keep the two
    /// incidences F2 compares against.
    ///
    /// **This is a second run of the compile's own call**, `prepare_runtime_observed`
    /// on the same DAE, so it is the same run rather than a different one: the
    /// options that reach lowering (execution policy, initial inputs, overrides)
    /// are the defaults in both, since HRW sets only `t_end` and tolerances, which
    /// lowering does not read. What F2 then checks is HRW's *translation* —
    /// that the tab published the right analysis, in the right order, unpermuted —
    /// and, as a side effect, that the preparation is deterministic.
    pub fn of(dae: &rumoca_ir_dae::Dae) -> Self {
        use rumoca_phase_structural::preparation_trace::{
            self as trace, AnalysisContext, PreparationEvent,
        };
        // No steps: F2 reads outcomes and incidences only. See
        // `worker::preparation::observe` for what keeping every step costs.
        trace::start_capture_with(trace::StepCapture::None);
        let mut reduced = None;
        let _ = rumoca_sim::prepare_runtime_observed(
            dae,
            &rumoca_sim::SimOptions::default(),
            |model| reduced = Self::prepared_incidence(model.prepared()),
        );
        let structural = trace::take_capture()
            .into_iter()
            .find_map(|event| match event {
                PreparationEvent::StructuralAnalysis {
                    context: AnalysisContext::Source,
                    incidence: Some(incidence),
                    ..
                } => Some(IncidenceOracle {
                    labels: incidence.rows.iter().map(|row| row.label.clone()).collect(),
                    rows: incidence
                        .rows
                        .iter()
                        .map(|row| row.unknowns.iter().copied().collect())
                        .collect(),
                    unknowns: incidence.unknowns,
                }),
                _ => None,
            });
        Self {
            structural,
            reduced,
        }
    }

    /// `build_incidence` on the prepared system, labelled by Rumoca's own functions.
    fn prepared_incidence(
        prepared: &rumoca_phase_structural::PreparedDae<'_>,
    ) -> Option<IncidenceOracle> {
        prepared.inspect(|system| {
            let view = system.view;
            let inc = rumoca_phase_structural::build_incidence(view).ok()?;
            Some(IncidenceOracle {
                unknowns: inc
                    .unknowns
                    .iter()
                    .map(|unknown| rumoca_phase_structural::unknown_label(view, *unknown))
                    .collect(),
                labels: (0..inc.n_eq)
                    .map(|i| rumoca_phase_structural::equation_label(view, &inc.equation_refs[i]))
                    .collect(),
                rows: inc
                    .eq_unknowns
                    .iter()
                    .map(|row| row.iter().copied().collect())
                    .collect(),
            })
        })
    }
}

/// One violation, tagged with the check that raised it.
///
/// **Tagging is what makes a large run triageable.** F7's first run produced
/// 6,169 violations and was diagnosable only because the first few lines
/// happened to be representative — luck that does not survive a corpus of
/// hundreds. Grouped by check, a flood becomes "F7: 6,169, all of one shape".
///
/// Grouping is by *check* rather than by message template, deliberately: a
/// template needs every push site to name its kind, and per-check proved
/// sufficient for every real finding so far. Revisit if a stage-B run produces
/// two genuinely different failures inside one check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// `"F2"` … `"F7"`.
    pub check: &'static str,
    pub detail: String,
}

/// Milliseconds spent in each check, accumulated across models.
///
/// **Built because the cause of a 16x slowdown was a guess.** `IMC_Transformer`
/// (5,061 equations) compiles in 18.4s in the survey and exceeds 300s under the
/// fidelity checks, with index reduction skipped in both — so the cost is in the
/// checks, but *which* check was inference, not measurement
/// (the testing architecture, at the end of `docs/long-runs.md`).
///
/// It matters beyond curiosity: 44 models in the corpus are >=1,200 equations,
/// and at 300s each that is 3.7 hours of a full run producing **no data** on
/// exactly the models that stress the representation hardest. Knowing whether
/// one check is superlinear decides whether that is fixable or inherent.
#[derive(Debug, Default, Clone)]
pub struct CheckTiming {
    /// `(check, milliseconds)` — F2..F7, in the order they run.
    pub ms: BTreeMap<&'static str, f64>,
}

impl CheckTiming {
    fn add(&mut self, check: &'static str, t: std::time::Instant) {
        *self.ms.entry(check).or_default() += t.elapsed().as_secs_f64() * 1000.0;
    }

    /// Checks by cost, most expensive first.
    pub fn ranked(&self) -> Vec<(&'static str, f64)> {
        let mut v: Vec<(&'static str, f64)> = self.ms.iter().map(|(k, t)| (*k, *t)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    pub fn total_ms(&self) -> f64 {
        self.ms.values().sum()
    }
}

/// **Every check name `--only-checks` accepts** — the roster, in one place.
///
/// # Why this exists, and it cost a whole sweep
///
/// On 2026-11-05 a 2.5-hour corpus run was launched with
/// `--only-checks 'F1,F2,F3,F5,F6,F7,F8,F9'`, written to exclude the blind F4. That
/// string also **excluded F10**; named **F1** and **F8**, which are not checks at
/// all; and named **F9**, which [`check_model`] cannot gate. Five checks ran, the
/// report was read as though eight had, and nothing said otherwise — the flag
/// accepted every name and silently selected nothing for the ones it did not know.
///
/// A check name is data about the code, so it belongs in one list that
/// `unknown_checks` validates against, the same discipline as `StageKind::ALL` and
/// `FloatingWindow::ALL` and for the same reason: **the roster is the thing that
/// turns a stale name into an error instead of a quieter sweep.**
///
/// # What is deliberately NOT here
///
/// **F1 is retired, not missing**, and the distinction matters. It had three checks in
/// `worker.rs`. The two that re-derived the matching and the BLT were removed when the
/// animations began reading the compile's own steps, because a test comparing a thing
/// against itself passes for no reason — which is worse than no test, since it reports a
/// guarantee it is not providing. Its surviving half, the report → names → indices round
/// trip, is [`check_f2`], which compares against a fresh `build_incidence` rather than
/// against whatever a second implementation happened to produce. The full account is
/// written out in `worker/tests.rs`.
///
/// **F8 is a measurement, not a check** — the size accounting in
/// `tools/fidelity_msl.rs` raises no violation at all, and
/// `every_stage_serializes_without_panicking` is what covers the property it records.
///
/// Both names are rejected deliberately. A retired check and a measurement are each
/// fine things to be; what is not fine is a flag that accepts their names and then
/// reports nothing about either.
pub const CHECKS: &[&str] = &["F2", "F3", "F4", "F5", "F6", "F7", "F9", "F10"];

/// The roster entries enforced by the runner instead of by [`check_model`].
///
/// **Empty, and worth keeping empty.** F9 was the only entry: it lived in
/// `tools/fidelity_msl.rs` because it needs the whole [`StageBundle`] rather than a
/// subject — which also put it outside `--only-checks` entirely, and out of reach of
/// `cargo test`. [`check_f10`] has the same signature and never left this file, so the
/// separation bought nothing; F9 moved here on 2026-11-06 and `check_model` gates it.
///
/// The constant stays because the mechanism is the point: if a future check must be
/// enforced by the runner, listing it here is what keeps
/// `the_check_roster_matches_the_code` honest instead of forcing an exemption into the
/// test itself. A gate that lives outside this file must still be *declared* in it.
pub const CHECKS_OWNED_BY_RUNNER: &[&str] = &[];

/// The requested names that are **not** on the [`CHECKS`] roster.
///
/// Returned rather than reported, so the caller can name all of them in one message
/// and a must-fire test can drive the predicate directly. Sorted and de-duplicated.
///
/// An empty result means every name was recognised. **It does not mean the selection
/// is useful**: a caller can still ask for a valid subset and omit a check that
/// matters, which is why the runner prints the checks it is *skipping* as well as the
/// ones it will run.
pub fn unknown_checks<'a>(requested: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut bad: Vec<String> = requested
        .into_iter()
        .filter(|c| !CHECKS.contains(c))
        .map(str::to_owned)
        .collect();
    bad.sort_unstable();
    bad.dedup();
    bad
}

/// The curated test models that **System Modeler has never adjudicated**.
///
/// Returned rather than reported, following [`unknown_checks`]: the caller names all
/// of them in one message, and a must-fire test can drive the predicate without
/// needing System Modeler or a file on disk. Sorted and de-duplicated.
///
/// # The problem this exists to make loud
///
/// *Oracle-first* is a standing rule — validate an authored test model against System
/// Modeler **before** concluding anything from Rumoca, because otherwise a test model
/// bug and a compiler bug are indistinguishable and the cheaper explanation (my
/// test model is wrong) is the one a session skips. Nothing enforced it.
///
/// **And the absence is invisible in exactly the way this repository keeps being
/// bitten by.** `test-model-oracle-report.csv` is a list of verdicts; a test model with
/// no verdict contributes no row, so **a missing adjudication and a test model that was
/// never authored look identical in the artifact.** There is no gap where the missing
/// one should be.
///
/// It happened on 2026-11-06: `ArrayFamily` was authored, wired into all four
/// per-test-model systems, gated green and committed — and the oracle report still held
/// 28 rows for 29 test models. It was found by reading the directory listing against the
/// file, which is the *"who caught it? a human"* trigger in `docs/tech-debt.md`.
///
/// Topping the report up costs a few seconds, because `scripts/oracle.wls` resumes
/// from its own output and skips every `name` already present — see
/// `docs/updating-rumoca.md` step 10.
pub fn test_models_without_oracle_verdict<'a>(
    test_models: impl IntoIterator<Item = &'a str>,
    adjudicated: &[String],
) -> Vec<String> {
    let mut missing: Vec<String> = test_models
        .into_iter()
        .filter(|s| !adjudicated.iter().any(|a| a == s))
        .map(str::to_owned)
        .collect();
    missing.sort_unstable();
    missing.dedup();
    missing
}

/// Run every subject-based and view-based check on one compiled model.
///
/// **`oracles` is F2's, from the run that simulates** — [`RealRunOracles::of`]. A
/// runner computes them **only below its `--max-reduce-eq` cap** and passes
/// `RealRunOracles::default()` above it, which costs only F2: F3–F5 still run on
/// every subject from the stage's own report, so the cap never drops a large model
/// from the sweep. *(Until 2026-11-27 the oracle was a `&Dae` — the raw one, and a
/// `prepare_for_solve` of it — which is not what solve lowering analyses. See
/// [`IncidenceOracle`].)*
///
/// F8 (sizes) is the runner's business, not this function's: it is a measurement and
/// raises nothing. *(This line said F9 was the runner's too, which stopped being true on
/// 2026-11-06 when F9 moved in here — see [`CHECKS_OWNED_BY_RUNNER`].)*
///
/// **Returns what each check examined, beside what it found** — [`Engagement`], which a
/// report row needs because a green row is otherwise indistinguishable from a row whose
/// checks had nothing to look at. Added 2026-11-07, the post-rebase sweep's open item 8.
pub fn check_model(
    stages: &StageBundle,
    dae: &rumoca_ir_dae::Dae,
    oracles: &RealRunOracles,
    sheet: Option<&crate::equation_sheet::EquationSheet>,
    index: Option<&crate::identifier_index::IdentifierIndex>,
    coverage: &mut Coverage,
    timing: &mut CheckTiming,
    // `only`: which checks to run; `None` runs all of them.
    //
    // **Exists to make the checks measurable, not configurable.** Running one
    // model once per check turns the per-process watchdog — which already
    // records peak RSS and elapsed time — into a per-check profiler, with no
    // new instrumentation and no dependency. That matters because stage C
    // produced TWO scaling failures: seven timeouts and three memory blowouts
    // at up to 7.7 GB, and timing alone would have explained only the first.
    only: Option<&std::collections::BTreeSet<String>>,
) -> (Vec<Violation>, Engagement) {
    let mut out = Vec::new();
    let want = |c: &str| only.is_none_or(|set| set.contains(c));
    let tag = |check: &'static str, v: Vec<String>| {
        v.into_iter().map(move |detail| Violation { check, detail })
    };

    // **Every check that runs starts at 0**, so one with nothing to act on still
    // appears in the row as `F4=0` — the case the column exists to show. A check
    // `only` excluded gets no entry at all, which reads differently on purpose.
    let mut engaged = Engagement::default();
    for c in CHECKS.iter().copied().filter(|c| want(c)) {
        engaged.by_check.insert(c, 0);
    }

    // `Structural`, plus `IndexReduction` whenever the stage admitted a system; F2
    // runs on each only when its oracle was supplied. See `subjects`.
    for s in subjects(stages, oracles) {
        // F2-F5's unit is the subject: one per incidence-bearing report each could act on.
        let acted: Vec<&'static str> = SUBJECT_CHECKS
            .into_iter()
            .filter(|c| want(c) && engages(c, &s))
            .collect();
        for c in acted.iter().copied() {
            *engaged.by_check.entry(c).or_default() += 1;
        }
        // Families are counted where F4 checks them, so the tally is F4's coverage.
        if acted.contains(&"F4") {
            let (blocks, rows) = compacted_families(s.report);
            engaged.families.push((s.label.clone(), blocks, rows));
        }
        engaged.subjects.push((s.label.clone(), acted));

        coverage.subjects += 1;
        if s.report["blocks"].as_array().is_some_and(|b| !b.is_empty()) {
            coverage.with_blocks += 1;
        }
        if s.report["matching"]
            .as_array()
            .is_some_and(|m| !m.is_empty())
        {
            coverage.with_matching += 1;
        }
        if want("F2") {
            let t = std::time::Instant::now();
            out.extend(tag("F2", check_f2(&s)));
            timing.add("F2", t);
        }
        if want("F3") {
            let t = std::time::Instant::now();
            out.extend(tag("F3", check_f3(&s)));
            timing.add("F3", t);
        }
        if want("F4") {
            let t = std::time::Instant::now();
            out.extend(tag("F4", check_f4(&s)));
            timing.add("F4", t);
        }
        if want("F5") {
            let t = std::time::Instant::now();
            out.extend(tag("F5", check_f5(&s)));
            timing.add("F5", t);
        }
    }
    if sheet.is_some() {
        coverage.with_sheet += 1;
    }
    if index.is_some() {
        coverage.with_index += 1;
    }
    if want("F6") {
        // F6's unit is the derived view: it checks whichever of the two is present.
        engaged.by_check.insert(
            "F6",
            usize::from(sheet.is_some()) + usize::from(index.is_some()),
        );
        let t = std::time::Instant::now();
        out.extend(tag("F6", check_f6(sheet, index, dae)));
        timing.add("F6", t);
    }
    for kind in crate::worker::StageKind::COMPILATION {
        if let Some(root) = stages.get(*kind).value.as_ref() {
            coverage.stage_irs += 1;
            if want("F7") {
                // F7's unit is the stage IR whose node paths it round-trips.
                *engaged.by_check.entry("F7").or_default() += 1;
                let t = std::time::Instant::now();
                out.extend(tag("F7", check_f7(&format!("{kind:?}"), root)));
                timing.add("F7", t);
            }
        }
    }
    if want("F9") {
        // F9's unit is the abnormal stage — `check_f9` skips every `Ok` one — so a
        // clean compile records `F9=0`, which is the truth about what F9 did there.
        engaged.by_check.insert(
            "F9",
            crate::worker::StageKind::COMPILATION
                .iter()
                .filter(|k| stages.get(**k).outcome != crate::worker::Outcome::Ok)
                .count(),
        );
        let t = std::time::Instant::now();
        out.extend(tag("F9", check_f9(stages)));
        timing.add("F9", t);
    }
    if want("F10") {
        // F10's unit is every compilation stage: its provenance clauses read them all.
        engaged
            .by_check
            .insert("F10", crate::worker::StageKind::COMPILATION.len());
        let t = std::time::Instant::now();
        // Counted whether or not F10 finds anything: the question this answers is
        // "did the clause have anything to act on", which a violation count cannot.
        coverage.empty_stages += crate::worker::StageKind::COMPILATION
            .iter()
            .filter(|k| stages.get(**k).value.is_none())
            .count();
        out.extend(tag("F10", check_f10(stages)));
        timing.add("F10", t);
    }
    (out, engaged)
}

/// **F10 — a pane's claim about the compiler, checked at corpus scale.**
///
/// The first check in this file about a **verb** rather than a noun. F1-F9 all ask
/// *is this structure what Rumoca produced?* — and on 2026-08-04 that programme
/// reported 2,614 models green while HRW's log and UI carried fictions, because a
/// fabricated structure is well-formed and a good replay is indistinguishable by
/// construction ([`fidelity-plan.md`](../docs/fidelity-plan.md)'s scope table).
///
/// Charter Decision 7 makes three claims about every pane. This checks all three on
/// every stage of every model:
///
/// 1. **Nothing HRW invented is on screen.** `Provenance::Hrw` is reachable only
///    through `Stage::computed`, which demands a written reason; no production pane
///    calls it. A violation here is not necessarily a defect — it means a pane began
///    deriving its own content, and the same commit has to say how the UI declares
///    that.
/// 2. **Provenance and content agree.** `Empty` exactly when there is no value, so
///    "this pane is showing nothing" stops being a judgement made by reading it.
/// 3. **Absence is stated, never silent.** A pane with no content must say why. This
///    is the one that generalises the fix applied tab-by-tab that day: a blank pane
///    and a pane whose phase never ran look identical, and the reader has no way to
///    tell which they are looking at.
///
/// **Not a duplicate of F9**, which is the nearest neighbour. F9 inspects only
/// stages whose `outcome` is *abnormal* and requires those to carry a real note.
/// F10's third clause covers the stages F9 skips: an outcome of `Ok` with no value
/// and no note — the `Stage::default()` state, which says nothing while claiming
/// nothing went wrong. **The pane that misleads most is the one that looks fine.**
///
/// **Why the corpus and not a unit test.** `no_stage_shows_content_hrw_invented`
/// already checks 1 and 2 on four test models. Four test models reach four shapes of
/// failure; the corpus reaches 2,626, including every way a compile can stop early —
/// which is precisely when a pane has nothing to show and must say so.
pub fn check_f10(stages: &StageBundle) -> Vec<String> {
    let mut out = Vec::new();
    for kind in crate::worker::StageKind::COMPILATION {
        let stage = stages.get(*kind);
        let name = kind.name();
        if stage.provenance == crate::worker::Provenance::Hrw {
            out.push(format!(
                "{name}: shows content HRW produced rather than the compiler's. That may \
                 be legitimate, but it must be declared where the user can see it"
            ));
        }
        let empty = stage.provenance == crate::worker::Provenance::Empty;
        if empty != stage.value.is_none() {
            out.push(format!(
                "{name}: provenance says {:?} while value.is_none() is {} \u{2014} these \
                 must agree",
                stage.provenance,
                stage.value.is_none(),
            ));
        }
        if stage.value.is_none() && stage.note.is_none() {
            out.push(format!(
                "{name}: shows nothing and says nothing. A pane with no content must \
                 state why \u{2014} silence is indistinguishable from a phase that ran \
                 and produced an empty result"
            ));
        }
    }
    out
}

/// **What the checks actually looked at.**
///
/// "0 violations" means nothing without "over how much". Every check skips
/// subjects it does not apply to, so a corpus that produced no blocks and no
/// matchings would pass in silence — and that is not hypothetical: the survey
/// shipped a column that was zero everywhere because nothing asked whether it
/// ever fired.
#[derive(Debug, Default, Clone)]
pub struct Coverage {
    pub subjects: usize,
    pub with_blocks: usize,
    pub with_matching: usize,
    pub with_sheet: usize,
    pub with_index: usize,
    pub stage_irs: usize,
    /// **Stages with no value — the only thing F10's third clause can act on.**
    ///
    /// Added 2026-08-05, after the first corpus run reported 0 F10 violations and it
    /// turned out **no MSL model produces an empty stage at all**. Two of F10's three
    /// clauses are near-tautological in production; the third is the one carrying the
    /// check, and it has nothing to do unless a stage is empty. Without this counter
    /// the run could not distinguish *"absence is always stated"* from *"absence never
    /// occurred"*.
    ///
    /// **F10 shipped without it, which is the failure this whole type exists to
    /// prevent** — the doc above says a corpus that produced no blocks and no
    /// matchings would pass in silence, and that is exactly what happened one level
    /// over.
    pub empty_stages: usize,
}

/// **What each check examined on ONE model** — the denominator a report row needs.
///
/// [`Coverage`] answers the same question for a whole run, and that was enough while
/// one process checked the whole corpus. The sweep now runs **one process per model**
/// (`scripts/measure-fidelity.ps1`, for memory), and each process prints its `Coverage`
/// into a stderr file the next model overwrites — so **no committed artifact said what
/// any check had looked at.** The 2026-11-07 run made that concrete: it added each
/// model's reduced system as a subject, and its report came out **byte-identical** to the
/// run without one, because a green row carried only `ok` and an empty failure list.
/// *"A green row means the check found nothing, which is not the same as the check having
/// had something to look at"* had been in the sidecar's own note for months.
///
/// So the row carries it:
///
/// - `subjects` — each incidence-bearing report checked, with the subject checks that
///   could act on it, by [`engages`]. This is what answers *"how many reduced systems did
///   F2 compare?"* without inference: an `IndexReduction` subject above
///   `--max-reduce-eq` has no oracle, and its entry says so by omitting F2. **Read
///   `IndexReduction` as "admitted by the stage", not "high-index"**: the first probe run
///   showed `CriticalDamping`, index 1, carrying one — the stage admits an index-1 system
///   unchanged — while an 801-row singular model the compile could not reduce has none.
/// - `by_check` — for each check that **ran**, how many things it could act on. A check
///   that ran with nothing to act on records **`0`**, which is the case this type exists
///   to make visible; a check `--only-checks` skipped is **absent**, so the two stay
///   distinguishable.
///
/// - `families` — for each subject F4 checked, the compacted equation families among its
///   blocks and the rows they cover ([`compacted_families`]). F4's subject count says a
///   subject had blocks, not that any was a family, so without this a run could not say
///   whether F4's family handling met a single family. Added 2026-12-17.
///
/// The units differ by check, because the checks act on different things: F2–F5 count
/// subjects (F2 and F3 not an empty one, since 2026-12-17 — see [`engages`]); F6 the
/// equation sheet and identifier index present (0–2); F7 the stage IRs it
/// round-tripped; F9 the abnormal stages, the only ones it inspects; F10 every
/// compilation stage. A comment at each count in [`check_model`] names its unit.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Engagement {
    /// `(label, the subject checks that engaged it)`, in subject order.
    pub subjects: Vec<(String, Vec<&'static str>)>,
    /// Check → how many things it could act on, for the checks that ran.
    pub by_check: BTreeMap<&'static str, usize>,
    /// `(label, family blocks, rows they cover)` for each subject F4 engaged, in subject
    /// order. Empty when F4 did not run, which the `families` column shows as empty.
    pub families: Vec<(String, usize, usize)>,
}

impl Engagement {
    /// The `subjects` column: `Structural=F2/F3/F4/F5 IndexReduction=F3/F4/F5`.
    ///
    /// Space-separated tokens, a label and the checks that engaged it, so a subject no
    /// check could act on still appears (`Structural=`) rather than vanishing.
    pub fn subjects_column(&self) -> String {
        self.subjects
            .iter()
            .map(|(label, checks)| format!("{label}={}", checks.join("/")))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The `engaged` column: `F2=2 F3=2 F4=1 …`, in roster order.
    pub fn engaged_column(&self) -> String {
        CHECKS
            .iter()
            .filter_map(|c| self.by_check.get(c).map(|n| format!("{c}={n}")))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The `families` column: `Structural=0/0 IndexReduction=2/16` — per subject F4
    /// checked, its compacted family blocks and the rows they cover. A `0/0` is a
    /// subject F4 checked that had none; a subject F4 did not check is not listed.
    pub fn families_column(&self) -> String {
        self.families
            .iter()
            .map(|(label, blocks, rows)| format!("{label}={blocks}/{rows}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Read a `families` column back into `(label, blocks, rows)`. A malformed token is
/// skipped, not guessed at, as in [`parse_engaged`].
pub fn parse_families(column: &str) -> Vec<(String, usize, usize)> {
    column
        .split_whitespace()
        .filter_map(|tok| {
            let (label, counts) = tok.split_once('=')?;
            let (blocks, rows) = counts.split_once('/')?;
            Some((label.to_owned(), blocks.parse().ok()?, rows.parse().ok()?))
        })
        .collect()
}

/// **The fidelity report's header**, in one place: `tools/fidelity_msl.rs` writes it
/// and checks it before a resumed run appends, and `promote_run` reads its columns.
///
/// `families` joined on 2026-12-17. **A resumed run refuses a report with any other
/// header** ([`resume_header_error`]): appending nine-field rows under an eight-field
/// header would leave the name-keyed loader reading every new row's `families` as
/// absent, a report claiming F4 met no family, silently.
pub const REPORT_HEADER: &str =
    "name,kind,outcome,message,checks_failed,n_violations,subjects,engaged,families";

/// Why a report cannot be resumed into, or `None` if its first line is
/// [`REPORT_HEADER`].
pub fn resume_header_error(path: &str, existing: &str) -> Option<String> {
    let header = existing.lines().next().unwrap_or_default();
    (header.trim() != REPORT_HEADER).then(|| {
        format!(
            "{path} has the header {header:?}, not this runner's {REPORT_HEADER:?}; \
             resume into a fresh --out instead"
        )
    })
}

/// Read an `engaged` column back into counts. A malformed token is skipped, not
/// guessed at — the same rule as the profile parser, for the same reason: a sidecar
/// total built on an invented count is a published fiction.
pub fn parse_engaged(column: &str) -> BTreeMap<String, usize> {
    column
        .split_whitespace()
        .filter_map(|tok| {
            let (check, n) = tok.split_once('=')?;
            Some((check.to_owned(), n.parse().ok()?))
        })
        .collect()
}

/// Read a `subjects` column back into `(label, checks)` pairs. A token with no `=` is
/// skipped; `Structural=` reads as a subject no check engaged.
pub fn parse_subjects(column: &str) -> Vec<(String, Vec<String>)> {
    column
        .split_whitespace()
        .filter_map(|tok| {
            let (label, checks) = tok.split_once('=')?;
            let checks = checks
                .split('/')
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
                .collect();
            Some((label.to_owned(), checks))
        })
        .collect()
}

/// **Can subject check `check` act on `s`?** — the conditions each one skips on, in one
/// place, so a report row can say what was examined rather than only what failed.
///
/// - **F2** needs the incidence the real run built for the subject's system — an
///   [`IncidenceOracle`], which a runner computes only under `--max-reduce-eq` — and a
///   system with something in it: when the published incidence and the oracle are both
///   0 × 0 ([`f2_compares_nothing`]) there is nothing to compare.
/// - **F3** acts unless every number it reads is 0 or absent ([`f3_compares_nothing`]):
///   then each of its comparisons is 0 against 0 and cannot fail.
/// - **F4** needs a `blocks` array. A singular system has none, because the analysis
///   stopped before BLT ran — skipped, not failed, and counted as not engaged.
/// - **F5** needs a `matching` array.
///
/// **The empty-system clauses are new on 2026-12-17.** Until then F2 and F3 counted as
/// engaged on every empty system Index reduction admitted — 629 of the 1,282 systems F2
/// "compared" in `fid-20261107-2357` — so the denominator said F2 had checked twice as
/// many reduced systems as it had. A run promoted before that date counts the old way
/// (`docs/reports/README.md`).
///
/// **These are restatements of each check's own guard, and a restatement drifts.**
/// `subject_checks_skip_exactly_what_they_do_not_engage` holds each check to this
/// function in both directions — on a deliberately broken report it fires exactly when
/// this says it engages — so a guard changed in one place fails by name.
pub fn engages(check: &str, s: &Subject) -> bool {
    match check {
        "F2" => s
            .oracle
            .is_some_and(|oracle| !f2_compares_nothing(s.report, oracle)),
        "F3" => !f3_compares_nothing(s.report),
        "F4" => s.report["blocks"].is_array(),
        "F5" => s.report["matching"].is_array(),
        _ => false,
    }
}

/// **F2 has nothing to compare: both sides are the empty system.**
///
/// The published incidence says 0 rows by 0 unknowns, as numbers (an absent `n_eq` is
/// not empty — [`check_f2`] reads it as a mismatch), with no row and no unknown name,
/// and the real run's incidence is empty too. **Either side alone being empty is not
/// enough**: a published 0 × 0 beside a real run that built rows is exactly what F2
/// exists to catch, so that subject is engaged and F2 fires on it.
pub fn f2_compares_nothing(report: &Value, oracle: &IncidenceOracle) -> bool {
    let inc = &report["incidence"];
    inc["n_eq"].as_u64() == Some(0)
        && inc["n_var"].as_u64() == Some(0)
        && inc["rows"].as_array().is_none_or(Vec::is_empty)
        && inc["unknown_names"].as_array().is_none_or(Vec::is_empty)
        && oracle.rows.is_empty()
        && oracle.unknowns.is_empty()
        && oracle.labels.is_empty()
}

/// **F3 has nothing to compare: every number it reads is 0 or absent.**
///
/// Read the way [`check_f3`] reads them — a non-number counts as absent — so every
/// comparison F3 would make is 0 against 0. **A count beside an empty incidence keeps
/// F3 engaged**: `n_equations: 5` next to a 0 × 0 incidence is the 2026-07-29 defect
/// (an error describing one system beside a matrix describing another), and F3 fires
/// on it.
pub fn f3_compares_nothing(report: &Value) -> bool {
    let zero = |v: &Value| v.as_u64().is_none_or(|n| n == 0);
    let err = &report["error"];
    zero(&report["incidence"]["n_eq"])
        && zero(&report["incidence"]["n_var"])
        && zero(&report["n_equations"])
        && zero(&report["n_unknowns"])
        && zero(&report["n_matched"])
        && report["matching"].as_array().is_none_or(Vec::is_empty)
        && (err["kind"] != "singular"
            || ["n_equations", "n_unknowns", "n_matched", "rank_deficiency"]
                .iter()
                .all(|k| zero(&err[*k])))
}

/// **The compacted families in a report's blocks, and the rows they cover** —
/// `BlockReport::StructuredScalar`, which `worker::block_to_json` publishes as
/// `kind: "structured_scalar"` with `row_count`. Returns `(blocks, rows)`.
///
/// This is the form of the truth [`check_f4`] was blind to from v0.10.0 to 2026-11-06,
/// so a run must be able to say whether it met any: F4's subject count cannot, because
/// a subject with only scalar blocks counts the same. A family with no `row_count`
/// still counts as a block and adds no rows (F4 reports it as naming no equations).
pub fn compacted_families(report: &Value) -> (usize, usize) {
    let mut blocks = 0usize;
    let mut rows = 0usize;
    for b in report["blocks"].as_array().into_iter().flatten() {
        if b["kind"] == "structured_scalar" {
            blocks += 1;
            rows += b["row_count"].as_u64().unwrap_or(0) as usize;
        }
    }
    (blocks, rows)
}

/// The subject checks, in the order [`check_model`] runs them.
const SUBJECT_CHECKS: [&str; 4] = ["F2", "F3", "F4", "F5"];

/// Violations grouped by check, most numerous first — the triage view.
///
/// Returns `(check, count, up to `examples` details)`.
pub fn group_by_check(
    violations: &[Violation],
    examples: usize,
) -> Vec<(&'static str, usize, Vec<String>)> {
    let mut by: BTreeMap<&'static str, Vec<&str>> = BTreeMap::new();
    for v in violations {
        by.entry(v.check).or_default().push(&v.detail);
    }
    let mut out: Vec<(&'static str, usize, Vec<String>)> = by
        .into_iter()
        .map(|(check, ds)| {
            let n = ds.len();
            (
                check,
                n,
                ds.into_iter().take(examples).map(str::to_owned).collect(),
            )
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    out
}

/// Every incidence-bearing report in the bundle, with the oracle for the system it
/// describes.
///
/// **Two subjects, two systems.** `Structural` is solve lowering's first analysis,
/// of the DAE after the Simplify tab's transforms; `IndexReduction` is its `after`,
/// the prepared system lowering consumed. Neither is the compile's raw DAE, which is
/// why the oracles come from [`RealRunOracles::of`] and not from a `&Dae`. With no
/// oracle, F2 skips the subject; F3, F4 and F5 check a report against itself and run
/// on every subject whatever the caller passes.
///
/// **`IndexReduction.before` is not pushed**, deliberately. The worker builds it as a
/// copy of the Structural report (`worker::preparation::index_reduction_stage`), so its
/// F2–F5 would repeat the Structural subject's exactly — doubling the costliest checks
/// on the largest models to learn nothing new.
pub fn subjects<'a>(stages: &'a StageBundle, oracles: &'a RealRunOracles) -> Vec<Subject<'a>> {
    let mut out = Vec::new();
    let mut push = |label: &str, report: Option<&'a Value>, oracle: Option<&'a IncidenceOracle>| {
        if let Some(r) = report
            && r.get("incidence").is_some()
        {
            out.push(Subject {
                label: label.to_owned(),
                report: r,
                oracle,
            });
        }
    };
    push(
        "Structural",
        stages.structural.value.as_ref(),
        oracles.structural.as_ref(),
    );
    push(
        "IndexReduction",
        stages
            .index_reduction
            .value
            .as_ref()
            .map(|v| &v["after"])
            .filter(|after| !after.is_null()),
        oracles.reduced.as_ref(),
    );
    out
}

/// `rows[i]["equation"]` — the published row labels, in row order.
fn row_labels(report: &Value) -> Vec<String> {
    report["incidence"]["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| r["equation"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn unknown_names(report: &Value) -> Vec<String> {
    report["incidence"]["unknown_names"]
        .as_array()
        .map(|ns| {
            ns.iter()
                .map(|n| n.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// `rows[i]["unknowns"]` as sets, in row order.
fn row_sets(report: &Value) -> Vec<BTreeSet<usize>> {
    report["incidence"]["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| {
                    r["unknowns"]
                        .as_array()
                        .map(|u| {
                            u.iter()
                                .filter_map(Value::as_u64)
                                .map(|v| v as usize)
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A name → index map, reporting duplicates rather than silently keeping the
/// last. Duplicate row labels would make every name-keyed lookup in the UI
/// ambiguous, which is worth knowing about on its own.
fn index_of(names: &[String]) -> (BTreeMap<&str, usize>, Vec<String>) {
    let mut map = BTreeMap::new();
    let mut dups = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if let Some(prev) = map.insert(n.as_str(), i) {
            dups.push(format!("duplicate name {n:?} at rows {prev} and {i}"));
        }
    }
    (map, dups)
}

// ---------------------------------------------------------------- F2

/// **F2 — the published incidence is what Rumoca built in the run that simulates.**
///
/// Compared against the subject's [`IncidenceOracle`]: same dimensions, same
/// unknown order, same row labels, and the same column set per row.
///
/// Order matters and is checked as order. Every downstream view indexes into
/// these arrays, so a permutation would leave the matrix looking entirely
/// plausible while every label sat against the wrong row.
///
/// **The oracle is the real run's, not a re-derivation from the raw DAE**
/// (2026-11-27). Against the raw DAE this check reported 273 violations once the
/// tabs showed the real run: the oracle was describing a system solve lowering
/// never analyses. See [`IncidenceOracle`].
pub fn check_f2(s: &Subject) -> Vec<String> {
    let Some(oracle) = s.oracle else {
        return Vec::new();
    };
    // Both sides empty: every comparison below is of nothing against nothing.
    if f2_compares_nothing(s.report, oracle) {
        return Vec::new();
    }
    let mut v = Vec::new();
    let (n_eq, n_var) = (
        s.report["incidence"]["n_eq"].as_u64().unwrap_or(u64::MAX) as usize,
        s.report["incidence"]["n_var"].as_u64().unwrap_or(u64::MAX) as usize,
    );
    if n_eq != oracle.rows.len() {
        v.push(format!(
            "{}: n_eq {n_eq} published, {} in the real run",
            s.label,
            oracle.rows.len()
        ));
    }
    if n_var != oracle.unknowns.len() {
        v.push(format!(
            "{}: n_var {n_var} published, {} in the real run",
            s.label,
            oracle.unknowns.len()
        ));
    }

    let published_unknowns = unknown_names(s.report);
    if published_unknowns != oracle.unknowns {
        v.push(format!(
            "{}: unknown_names differ from the real run's (first difference at {:?})",
            s.label,
            published_unknowns
                .iter()
                .zip(&oracle.unknowns)
                .position(|(a, b)| a != b)
                .map_or_else(|| "length".to_owned(), |i| i.to_string()),
        ));
    }

    if row_labels(s.report) != oracle.labels {
        v.push(format!(
            "{}: row equation labels differ from the real run's",
            s.label
        ));
    }

    let published_rows = row_sets(s.report);
    for (i, real) in oracle.rows.iter().enumerate() {
        match published_rows.get(i) {
            Some(pub_row) if pub_row == real => {}
            Some(pub_row) => v.push(format!(
                "{}: row {i} publishes {pub_row:?}, the real run built {real:?}",
                s.label,
            )),
            None => v.push(format!(
                "{}: row {i} missing; only {} published",
                s.label,
                published_rows.len()
            )),
        }
    }
    v
}

// ---------------------------------------------------------------- F3

/// **F3 — the counts agree with each other and with the incidence.**
///
/// The `rank_deficiency: 7` bug of 2026-07-29 (true value 1) is exactly this
/// class and was found by eye: the error described the *reduced* system while
/// the incidence beside it described the raw one. A wrong number reads as
/// authoritative, so it is worse than a missing one.
pub fn check_f3(s: &Subject) -> Vec<String> {
    // Every count 0 or absent: each comparison below would be 0 against 0.
    if f3_compares_nothing(s.report) {
        return Vec::new();
    }
    let mut v = Vec::new();
    let n_eq = s.report["incidence"]["n_eq"].as_u64().unwrap_or_default() as usize;
    let n_var = s.report["incidence"]["n_var"].as_u64().unwrap_or_default() as usize;

    for key in ["n_equations", "n_unknowns"] {
        let expect = if key == "n_equations" { n_eq } else { n_var };
        if let Some(got) = s.report[key].as_u64()
            && got as usize != expect
        {
            v.push(format!(
                "{}: {key} = {got}, incidence says {expect}",
                s.label
            ));
        }
    }

    let n_matched = s.report["matching"].as_array().map(Vec::len);
    if let (Some(m), Some(published)) = (n_matched, s.report["n_matched"].as_u64())
        && m != published as usize
    {
        v.push(format!(
            "{}: n_matched = {published}, but matching has {m} pairs",
            s.label
        ));
    }
    if let Some(m) = n_matched
        && m > n_eq.min(n_var)
    {
        v.push(format!(
            "{}: {m} matched pairs exceeds min(n_eq {n_eq}, n_var {n_var})",
            s.label,
        ));
    }

    // A singular error's own counts must describe the same system as the
    // incidence published beside it — the 2026-07-29 defect exactly.
    let err = &s.report["error"];
    if err["kind"] == "singular" {
        for (key, expect) in [("n_equations", n_eq), ("n_unknowns", n_var)] {
            if let Some(got) = err[key].as_u64()
                && got as usize != expect
            {
                v.push(format!(
                    "{}: error.{key} = {got} but the incidence beside it says {expect} \
                     — the error and the matrix describe different systems",
                    s.label,
                ));
            }
        }
        if let (Some(rd), Some(nm), Some(ne), Some(nu)) = (
            err["rank_deficiency"].as_u64(),
            err["n_matched"].as_u64(),
            err["n_equations"].as_u64(),
            err["n_unknowns"].as_u64(),
        ) && rd != ne.max(nu) - nm
        {
            v.push(format!(
                "{}: rank_deficiency {rd} != max({ne},{nu}) - {nm}",
                s.label
            ));
        }
    }
    v
}

// ---------------------------------------------------------------- F4

/// **F4 — the BLT blocks partition the equations.**
///
/// Every equation in exactly one block, and every block equation resolvable
/// to a real row. A partition is impossible to satisfy by accident, so a
/// violation is a genuine defect with no adjudication needed.
///
/// Reports with no `blocks` are skipped rather than failed: a singular system
/// legitimately has none, because the analysis stopped before BLT ran.
pub fn check_f4(s: &Subject) -> Vec<String> {
    let Some(blocks) = s.report["blocks"].as_array() else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let labels = row_labels(s.report);
    let (index, dups) = index_of(&labels);
    v.extend(dups.into_iter().map(|d| format!("{}: {d}", s.label)));

    let mut seen: BTreeMap<usize, usize> = BTreeMap::new();
    for (bi, b) in blocks.iter().enumerate() {
        // **A compacted family names no equation, and that is not a defect.**
        //
        // `BlockReport::StructuredScalar` arrived in v0.10.0: a regular equation family
        // whose rows are each their own scalar block, reported once with its counts
        // rather than expanded into one line per element. It deliberately carries no
        // `equation`/`equations` key, because it names no single equation — so the match
        // below reported every one as "names no equations" AND, contributing nothing to
        // `seen`, left the family's rows looking like holes in the partition. **F4 was
        // loud and blind at once from v0.10.0 to 2026-11-06**, which is the failure
        // `fidelity_msl.rs`'s header names: *a check that knows one form of the truth
        // reports every other form as a defect.*
        //
        // The repair is the rows themselves. `first_row`/`row_count` are now published
        // (`worker::block_to_json`, from `StructuredScalarBlock::row_range()`), so the
        // family resolves to the rows it accounts for and the partition is checked over
        // all of them rather than over a subset.
        if let (Some(first), Some(count)) = (
            b["first_row"].as_u64().map(|n| n as usize),
            b["row_count"].as_u64().map(|n| n as usize),
        ) {
            for row in first..first.saturating_add(count) {
                if row >= labels.len() {
                    v.push(format!(
                        "{}: block {bi} covers row {row}, beyond the incidence's {}",
                        s.label,
                        labels.len(),
                    ));
                } else {
                    *seen.entry(row).or_default() += 1;
                }
            }
            continue;
        }

        let names: Vec<&str> = match (&b["equation"], &b["equations"]) {
            (Value::String(one), _) => vec![one.as_str()],
            (_, Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
            _ => {
                v.push(format!("{}: block {bi} names no equations", s.label));
                continue;
            }
        };
        for n in names {
            match index.get(n) {
                Some(&row) => *seen.entry(row).or_default() += 1,
                None => v.push(format!(
                    "{}: block {bi} names equation {n:?}, which is not an incidence row",
                    s.label,
                )),
            }
        }
    }

    for (row, count) in &seen {
        if *count > 1 {
            v.push(format!(
                "{}: equation row {row} appears in {count} blocks",
                s.label
            ));
        }
    }
    if seen.len() != labels.len() {
        let missing: Vec<usize> = (0..labels.len())
            .filter(|i| !seen.contains_key(i))
            .collect();
        v.push(format!(
            "{}: blocks cover {} of {} equations; missing rows {missing:?}",
            s.label,
            seen.len(),
            labels.len(),
        ));
    }
    v
}

// ---------------------------------------------------------------- F5

/// **F5 — the matching is a matching.**
///
/// Injective both ways, in range, and — the check with real teeth — every
/// matched pair must be a **non-zero of the incidence**. An equation paired
/// with a variable it does not contain is not a wrong choice among valid
/// ones; it is not a matching at all, and every solve order built on it is
/// meaningless.
pub fn check_f5(s: &Subject) -> Vec<String> {
    let Some(pairs) = s.report["matching"].as_array() else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let labels = row_labels(s.report);
    let unknowns = unknown_names(s.report);
    let (eq_index, _) = index_of(&labels);
    let (var_index, _) = index_of(&unknowns);
    let rows = row_sets(s.report);

    let mut used_eq: BTreeMap<usize, usize> = BTreeMap::new();
    let mut used_var: BTreeMap<usize, usize> = BTreeMap::new();

    for (i, p) in pairs.iter().enumerate() {
        let (Some(e), Some(u)) = (p["equation"].as_str(), p["unknown"].as_str()) else {
            v.push(format!(
                "{}: matching pair {i} is not a (equation, unknown) pair",
                s.label
            ));
            continue;
        };
        let (Some(&er), Some(&uc)) = (eq_index.get(e), var_index.get(u)) else {
            v.push(format!(
                "{}: matching pair {i} names {e:?} / {u:?}, which do not both resolve \
                 against the incidence — the overlay would silently show nothing",
                s.label,
            ));
            continue;
        };
        *used_eq.entry(er).or_default() += 1;
        *used_var.entry(uc).or_default() += 1;

        if !rows.get(er).is_some_and(|r| r.contains(&uc)) {
            v.push(format!(
                "{}: equation {e:?} is matched to {u:?}, which it does not reference \
                 — that is not a matching",
                s.label,
            ));
        }
    }

    for (what, used) in [("equation", &used_eq), ("unknown", &used_var)] {
        for (idx, count) in used.iter().filter(|(_, c)| **c > 1) {
            v.push(format!("{}: {what} {idx} matched {count} times", s.label));
        }
    }
    v
}

// ---------------------------------------------------------------- F6

/// **F6 — the derived views cover their source.**
///
/// The equation sheet and the identifier index are *rebuilt* from the DAE
/// rather than read from a stage, so they can silently cover less than the
/// thing they claim to describe. An equation sheet missing an equation does
/// not look broken — it looks like a shorter model.
pub fn check_f6(
    sheet: Option<&crate::equation_sheet::EquationSheet>,
    index: Option<&crate::identifier_index::IdentifierIndex>,
    dae: &rumoca_ir_dae::Dae,
) -> Vec<String> {
    let mut v = Vec::new();
    // `continuous_equation_count()` counts residual EQUATIONS, not scalar rows (an
    // array residual or a structured family owns several rows). The sheet lists
    // every continuous owner: residuals keyed by their index `0..n_eq`, and since
    // 2026-12-09 structured families keyed after them, `n_eq..n_eq + n_fam`.
    let (n_eq, n_fam) = dae.inspect(|view| {
        (
            view.continuous_equation_count(),
            view.continuous_family_count(),
        )
    });

    if let Some(sheet) = sheet {
        if sheet.n_equations != n_eq {
            v.push(format!(
                "equation sheet reports {} equations, the DAE has {n_eq}",
                sheet.n_equations,
            ));
        }
        if sheet.n_families != n_fam {
            v.push(format!(
                "equation sheet reports {} structured families, the DAE has {n_fam}",
                sheet.n_families,
            ));
        }
        let n_eq = n_eq + n_fam;
        // Every equation exactly once, by index — a sheet that grouped one
        // equation twice and dropped another would keep the count right.
        let mut seen: BTreeMap<usize, usize> = BTreeMap::new();
        for (_, eqs) in &sheet.groups {
            for e in eqs {
                *seen.entry(e.index).or_default() += 1;
            }
        }
        let missing: Vec<usize> = (0..n_eq).filter(|i| !seen.contains_key(i)).collect();
        if !missing.is_empty() {
            v.push(format!("equation sheet omits equation indices {missing:?}"));
        }
        for (i, c) in seen.iter().filter(|(_, c)| **c > 1) {
            v.push(format!("equation sheet lists equation {i} {c} times"));
        }
        for i in seen.keys().filter(|i| **i >= n_eq) {
            v.push(format!(
                "equation sheet lists equation {i}, beyond the DAE's {n_eq}"
            ));
        }
    }

    if let Some(index) = index {
        // Keyed by the `kind` the index itself recorded, so this check does
        // not merely re-list the DAE's roles and drift. The first draft did
        // exactly that — it omitted the two discrete partitions and reported
        // `BouncingBall`'s `c` as a phantom variable.
        //
        // The label comes from `identifier_index::role_label`, the single home
        // for the role → label mapping, so this check and the index cannot
        // disagree about a spelling. That makes the unknown-kind arm below
        // *narrower* than it was: a role added upstream now fails to compile in
        // `role_label` rather than arriving here, so the arm fires only for an
        // index entry carrying a kind string `role_label` never produces.
        //
        // Every DAE variable is counted, not just the opened file's — the index is
        // deliberately a subset (it filters on declaration source), and the
        // checks below ask only whether each indexed name is present under the
        // role it was filed as.
        let mut partitions: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        dae.inspect(|view| {
            for (_id, var) in view.variables() {
                partitions
                    .entry(crate::identifier_index::role_label(var.role()))
                    .or_default()
                    .insert(var.name().to_string());
            }
        });

        for (name, iv) in &index.variables {
            let Some(partition) = partitions.get(iv.kind) else {
                v.push(format!(
                    "identifier index uses partition {:?}, which this check does not \
                     know — extend check_f6 rather than trusting it",
                    iv.kind,
                ));
                continue;
            };
            if !partition.contains(name) {
                v.push(format!(
                    "identifier index names {name:?} as a {} , which the DAE's {} \
                     partition does not contain — a click on it resolves to nothing",
                    iv.kind, iv.kind,
                ));
            }
        }
        // The line map must agree with the variables it indexes.
        for (line, names) in &index.line_to_variables {
            for n in names {
                if !index.variables.contains_key(n) {
                    v.push(format!("line {line} maps to {n:?}, absent from the index"));
                }
            }
        }
    }
    v
}

// ---------------------------------------------------------------- F7

/// Up to `cap` node paths from a JSON tree, breadth-first.
///
/// Breadth-first on purpose: depth-first on real IR spends the whole budget
/// inside the first equation's expression tree and never reaches a sibling
/// stage field, so the sample would not represent what a user can click.
pub fn sample_paths(root: &Value, cap: usize) -> Vec<Vec<crate::bridge::Seg>> {
    use crate::bridge::Seg;
    let mut out: Vec<Vec<Seg>> = Vec::new();
    let mut queue: std::collections::VecDeque<Vec<Seg>> = std::collections::VecDeque::new();
    queue.push_back(Vec::new());
    while let Some(path) = queue.pop_front() {
        if out.len() >= cap {
            break;
        }
        let Some(node) = crate::bridge::navigate(root, &path) else {
            continue;
        };
        match node {
            Value::Object(map) => {
                for k in map.keys() {
                    let mut p = path.clone();
                    p.push(Seg::Key(k.clone()));
                    out.push(p.clone());
                    queue.push_back(p);
                }
            }
            Value::Array(items) => {
                for i in 0..items.len().min(4) {
                    let mut p = path.clone();
                    p.push(Seg::Index(i));
                    out.push(p.clone());
                    queue.push_back(p);
                }
            }
            _ => {}
        }
    }
    out.truncate(cap);
    out
}

/// **F9 — a stage that went abnormal says something usable about why.**
///
/// Rumoca is a recovering compiler: almost nothing hard-fails, problems are *flagged*
/// and the pipeline continues. That makes the note on an abnormal stage the only thing
/// the reader has, so this check holds it to three conditions — it exists, it is a
/// sentence rather than a label, and a value published beside it carries fields.
///
/// # Why it moved here on 2026-11-06
///
/// It lived in `tools/fidelity_msl.rs` as `check_failures`, which had two costs.
/// It sat **outside `check_model`**, so `--only-checks` could not gate it: asking for
/// F9 did not select it and omitting F9 did not skip it. And a check in an example is
/// not reachable from `cargo test`, which is why F9 was one of the checks nothing had
/// ever driven with a deliberate violation.
///
/// It only ever needed `stages`, exactly like [`check_f10`], so there was nothing to
/// justify the separation.
pub fn check_f9(stages: &StageBundle) -> Vec<String> {
    let mut v = Vec::new();
    for kind in crate::worker::StageKind::COMPILATION {
        let stage = stages.get(*kind);
        if stage.outcome == crate::worker::Outcome::Ok {
            continue;
        }
        let Some(note) = stage.note.as_deref() else {
            v.push(format!("{kind:?}: abnormal with no note"));
            continue;
        };
        match stage.value.as_ref() {
            None => {
                if note.trim().len() < 12 || !note.contains(' ') {
                    v.push(format!("{kind:?}: no value and note {note:?} is a label"));
                }
            }
            Some(value) => {
                if value.as_object().is_none_or(serde_json::Map::is_empty) {
                    v.push(format!(
                        "{kind:?}: note {note:?} with a value carrying no fields"
                    ));
                }
            }
        }
    }
    v
}

/// **F7 — every capture noun survives the round trip on real IR.**
///
/// `describe_path` renders a node path into an `hrw://` link; `parse_path`
/// reads it back. The two have only ever been exercised on hand-built values
/// and short test models, and they are what *every* question Doug asks depends
/// on — a noun that does not round-trip points Claude at the wrong subtree
/// while looking perfectly well-formed.
///
/// Compares the **navigated subtree**, not the rendered string: a path may
/// legitimately render differently as long as it still lands on the same
/// node, and comparing strings would flag that as a failure.
pub fn check_f7(label: &str, root: &Value) -> Vec<String> {
    check_f7_with(label, root, crate::bridge::describe_path)
}

/// [`check_f7`] over **any describer** — the seam its must-fire test needs.
///
/// F7 is a round-trip property, so no input the real grammar handles correctly can
/// falsify it; until 2026-11-07 its must-fire test leaned on a real grammar defect (a
/// key spelled `(tree root)`), which made the defect load-bearing. With the describer
/// injectable, the test hands in a deliberately broken one and the grammar could be
/// fixed. Production always passes `bridge::describe_path`.
pub fn check_f7_with(
    label: &str,
    root: &Value,
    describe: impl Fn(&[crate::bridge::Seg]) -> String,
) -> Vec<String> {
    let mut v = Vec::new();
    for path in sample_paths(root, 400) {
        let described = describe(&path);
        let Some(parsed) = crate::bridge::parse_path(&described) else {
            v.push(format!("{label}: {described:?} does not parse back"));
            continue;
        };
        let want = crate::bridge::navigate(root, &path);
        let got = crate::bridge::navigate(root, &parsed);
        if want != got {
            v.push(format!(
                "{label}: {described:?} round-trips to a different node \
                 (path {path:?} vs parsed {parsed:?})",
            ));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::worker::FromWorker;
    use crate::worker::test_msl::compile_test_model_shared;

    /// The test models the invariants run over.
    ///
    /// Deliberately the same list F1 uses, so a model added for one check is
    /// covered by all of them. This is the stand-in for the stratified MSL
    /// sample `docs/fidelity-plan.md` describes — the harness is written to take
    /// any list of names, so growing the corpus is a one-line change.
    const MODELS: &[&str] = &[
        "ProportionalLoop",
        "MixedLoop",
        "TwoLoops",
        "NonlinearLoop",
        "Drivetrain",
        "RcCircuit",
        "SingleInertia",
        "CapacitorLoop",
        "BouncingBall",
        "MotorWithBrake",
        // **Added 2026-11-06 because the oracle disagrees about them**, and a
        // mismatch is only a finding once fidelity is green for that model
        // (`docs/reports.md`). System Modeler refuses all three; Rumoca accepts
        // `OverInitRc` outright and flags the other two as `singular`. Without a
        // row in the test model report there is no way to tell a compiler defect
        // from HRW misreporting one, so the mismatches were unattributable.
        //
        // All three reach `Dae` with IR — 23, 2 and 3 continuous equations — so
        // they yield an incidence-bearing subject and the structural invariants
        // have something to check. `DimensionMismatch`, the fourth mismatch, does
        // NOT: it stops at Typecheck with no IR, so it stays in `FAILING_MODELS`
        // alone and its admissibility needs the report to cover that list too.
        "OverInitRc",
        "TwiceDefined",
        "IncompatibleConnect",
        // **The only test model that reaches a compacted family**, added 2026-11-06 with
        // F4's repair. A `for` equation over an 8-element array becomes one
        // `BlockReport::StructuredScalar` instead of eight scalar blocks, and F4 was
        // blind to that shape for two releases *because no curated test model produced
        // it* — only the hours-long MSL sweep did. With this here, a regression in F4's
        // compacted path fails the pre-commit suite in seconds.
        "ArrayFamily",
        // **Added 2026-11-08 with the test models themselves.** `MeasuredOscillator` is the
        // first curated model with initial-value pins, so it is the first that gives the
        // Initialization stage something for these checks to examine. `ThresholdCounter`
        // is here for the reason the three above are: System Modeler disagrees with
        // Rumoca's run of it (`upstream-issues.md` D3), and that mismatch is only a
        // finding once fidelity is green for the model.
        "MeasuredOscillator",
        "ThresholdCounter",
    ];

    // ---------------------------------------------------------------- report

    /// Where the fidelity report is written.
    ///
    /// Checked in, like the survey: it is a **deliverable**, not scratch output
    /// (`docs/upstream-strategy.md` planning rule 1). Its steady state is green,
    /// and a green report over the corpus is the evidence artifact the
    /// methodology rests on — a certificate rather than a bug list
    /// (`docs/reports.md`).
    fn report_path() -> std::path::PathBuf {
        // **Named for its scope, deliberately.** This is the test-model-scale pre-commit
        // gate, covering the subset named by `MODELS`. The MSL corpus artifact is
        // `docs/reports/msl-fidelity-report.csv`, written by `tools/promote_run.rs` —
        // two reports with the same name but different scopes would be confused exactly
        // once, expensively.
        //
        // *(This said "the 10-test-model pre-commit gate" and named `promote-run.ps1`.
        // `MODELS` has since grown and the script was replaced by the Rust example; a
        // count and a filename in a comment both rot, and neither fails anything.)*
        std::path::PathBuf::from(crate::manifest_path!(
            "docs",
            "reports",
            "test-model-fidelity-report.csv"
        ))
    }

    /// One model's fidelity result.
    ///
    /// **Every model gets a row, green ones included.** The report is a
    /// certificate, so "2,600 models, no violations" has to be *readable from
    /// the file*; Test mode filters to exceptions for display rather than the
    /// writer filtering them out of existence.
    struct FidelityRow {
        name: String,
        violations: Vec<String>,
    }

    impl FidelityRow {
        /// Shares its first four columns with every other report so one loader
        /// serves all three — see `crate::report`.
        const HEADER: &'static str = "name,kind,outcome,message,checks_failed,n_violations";

        fn to_csv(&self) -> String {
            // Which checks fired, deduplicated and ordered — `F2,F5` clusters a
            // failure far better than its first message does.
            let mut checks: Vec<&str> = self
                .violations
                .iter()
                .filter_map(|v| v.split(':').nth(1).map(str::trim))
                .filter(|t| t.len() == 2 && t.starts_with('F'))
                .collect();
            checks.sort_unstable();
            checks.dedup();

            let outcome = if self.violations.is_empty() {
                "ok"
            } else {
                "violations"
            };
            let f = crate::survey::csv_field;
            format!(
                "{},{},{},{},{},{}",
                f(&self.name),
                f(&crate::survey::classify(&self.name)),
                outcome,
                // The first violation, verbatim. The rest are reachable by
                // re-running the check on that one model, which is what Test
                // mode's click is for — so the report stays a list, not a log.
                f(self.violations.first().map_or("", String::as_str)),
                f(&checks.join(" ")),
                self.violations.len(),
            )
        }
    }

    /// Write the report, and return what was written for assertion.
    fn write_report(rows: &[FidelityRow]) -> String {
        let mut out = vec![FidelityRow::HEADER.to_owned()];
        out.extend(rows.iter().map(FidelityRow::to_csv));
        let text = out.join("\n") + "\n";
        // **No timestamp and no timings in the row data**, deliberately: the
        // file is checked in, so it must not churn on a run that found nothing
        // new. Provenance belongs in the sidecar, where it changes on purpose.
        if let Err(e) = std::fs::write(report_path(), &text) {
            eprintln!("could not write the fidelity report: {e}");
        }
        text
    }

    // ---------------------------------------------------------------- harness

    /// **F2–F5 over the corpus, one compile per model.**
    ///
    /// Every violation from every check on every subject is collected and
    /// reported together. The non-vacuity guards at the end are load-bearing:
    /// each check skips subjects it does not apply to, so without them a corpus
    /// that produced no blocks and no matching would pass in silence.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn hrw_reports_satisfy_the_structural_invariants() {
        let mut violations: Vec<String> = Vec::new();
        let mut subjects_checked = 0usize;
        let mut with_blocks = 0usize;
        let mut with_matching = 0usize;
        let mut with_singular_error = 0usize;
        // Models whose Index Reduction admitted a system, and the reduced subjects F2
        // actually compared against an oracle — see the count assertion below.
        let mut admitted = 0usize;
        let mut reduced_with_oracle = 0usize;

        let mut stage_values = 0usize;
        let mut report: Vec<FidelityRow> = Vec::new();

        for name in MODELS {
            let before = violations.len();
            let FromWorker::Compiled {
                stages,
                dae,
                equation_sheet,
                identifier_index,
                ..
            } = compile_test_model_shared(name)
            else {
                panic!("{name}: expected Compiled");
            };
            let dae = dae.unwrap_or_else(|| panic!("{name}: no DAE"));

            // F6 — the views rebuilt from the DAE, against the DAE.
            violations.extend(
                check_f6(equation_sheet.as_ref(), identifier_index.as_ref(), &dae)
                    .into_iter()
                    .map(|msg| format!("{name} / F6: {msg}")),
            );

            // F7 — the capture vocabulary, on every stage's real IR.
            for kind in crate::worker::StageKind::COMPILATION {
                if let Some(root) = stages.get(*kind).value.as_ref() {
                    stage_values += 1;
                    violations.extend(
                        check_f7(&format!("{kind:?}"), root)
                            .into_iter()
                            .map(|msg| format!("{name} / F7: {msg}")),
                    );
                }
            }

            // F2's oracles, from the real preparation (see `RealRunOracles::of`).
            // These test models are small, so no size cap applies.
            let oracles = RealRunOracles::of(&dae);
            if stages.index_reduction.outcome == crate::worker::Outcome::Ok {
                admitted += 1;
            }
            for s in subjects(&stages, &oracles) {
                subjects_checked += 1;
                if s.label == "IndexReduction" && s.oracle.is_some() {
                    reduced_with_oracle += 1;
                }
                if s.report["blocks"].as_array().is_some_and(|b| !b.is_empty()) {
                    with_blocks += 1;
                }
                if s.report["matching"]
                    .as_array()
                    .is_some_and(|m| !m.is_empty())
                {
                    with_matching += 1;
                }
                if s.report["error"]["kind"] == "singular" {
                    with_singular_error += 1;
                }
                for check in [check_f2, check_f3, check_f4, check_f5] {
                    violations.extend(check(&s).into_iter().map(|msg| format!("{name} / {msg}")));
                }
            }

            // One row per model, green ones included: the report is a
            // certificate, so "no violations" must be readable from the file.
            report.push(FidelityRow {
                name: (*name).to_owned(),
                violations: violations[before..].to_vec(),
            });
        }

        let report_text = write_report(&report);

        // Printed rather than merely asserted: "0 violations" means nothing
        // without knowing how much was looked at, and a corpus that quietly
        // stopped producing subjects would otherwise read as a clean bill.
        println!(
            "fidelity F2-F7: {} models, {subjects_checked} incidence-bearing reports \
             ({with_blocks} with blocks, {with_matching} with a matching, \
             {with_singular_error} singular), {stage_values} stage IRs run, \
             {} violations",
            MODELS.len(),
            violations.len(),
        );

        // **The emitted report loads through the shared loader** — asserted
        // *before* the violations, so a genuine finding cannot mask a broken
        // report format. `docs/reports.md`: one loader for all three reports,
        // which is a convention only if something checks it.
        let loaded = crate::report::parse(&report_text);
        assert!(
            loaded.has_shared_columns(),
            "the fidelity report lost a shared column"
        );
        assert_eq!(
            loaded.rows.len(),
            MODELS.len(),
            "one row per model, green ones included — the report is a certificate",
        );
        assert_eq!(
            loaded.exceptions().len(),
            report.iter().filter(|r| !r.violations.is_empty()).count(),
            "the loader's exception filter disagrees with the rows that had violations",
        );

        assert!(
            violations.is_empty(),
            "{} structural-fidelity violations:\n  {}",
            violations.len(),
            violations.join("\n  "),
        );

        // Each check silently skips what it does not apply to, so prove each one
        // had something to look at.
        // **One `Structural` subject per model plus one `IndexReduction` subject per
        // admitted system, exactly — rewritten deliberately on 2026-11-07**, as the
        // previous version of this comment required when the reduced DAE came back.
        //
        // It read `>= 20` for ten models before the v0.10.0 rebase (two reports each),
        // then `== MODELS.len()` while the reduced system was not checked at all.
        // Equality, not a floor: a floor would pass if one model stopped producing a
        // report while another started producing two, and *"a corpus that quietly
        // stopped producing subjects reads as a clean bill"* is the hazard this guard
        // exists for. `admitted` is read from each stage's own outcome, not from the
        // subjects, so the two sides are counted independently.
        assert_eq!(
            subjects_checked,
            MODELS.len() + admitted,
            "F2-F5 must see each model's Structural report and each admitted system's \
             reduced one",
        );
        assert!(
            admitted >= MODELS.len() - 3,
            "only {admitted} of {} test models admitted a reduced system; the reduced \
             subject is barely being exercised",
            MODELS.len(),
        );
        assert_eq!(
            reduced_with_oracle, admitted,
            "every admitted system must have reached F2 with its reduced oracle; one \
             that did not was checked by F3-F5 alone",
        );
        assert!(stage_values >= 50, "only {stage_values} stage IRs run (F7)");
        assert!(
            with_blocks >= 5,
            "only {with_blocks} reports had BLT blocks (F4)"
        );
        assert!(
            with_matching >= 5,
            "only {with_matching} reports had a matching (F5)"
        );
        assert!(
            with_singular_error >= 1,
            "no singular error in the corpus; F3's rank-deficiency arithmetic never ran",
        );
    }

    /// Test models authored to **fail**, and the corpus F8/F9 add to `MODELS`.
    ///
    /// F9 has no data without them, which is why the plan calls out failure
    /// coverage as its own gap (`docs/ideas.md` #46 tracks the phases still
    /// missing a failing test model).
    const FAILING_MODELS: &[&str] = &[
        "UndefinedRef",
        "IncompatibleConnect",
        "DimensionMismatch",
        "CapacitorLoop",
        "OverInitRc",
        "UnbalancedShaft",
        // Authored to fail and absent from this list until 2026-11-06, found while
        // adjudicating the oracle's four mismatches. System Modeler refuses it;
        // Rumoca reports `Structural: singular`, which is the wrong diagnosis for
        // a duplicate definition even though something is flagged.
        "TwiceDefined",
    ];

    /// **F8 — no stage panics, and the sizes are on the record.**
    ///
    /// The stress test as a *byproduct* rather than the goal: every model in both
    /// corpora is compiled and every stage serialized, so a panic anywhere in the
    /// pipeline or in HRW's own JSON construction fails the test by existing.
    ///
    /// Sizes are printed rather than bounded tightly. A tight bound on unfamiliar
    /// models would fail on a legitimately large one, which is the triage cost the
    /// invariant design exists to avoid — but a runaway (a cyclic structure, a
    /// stage serializing the whole MSL) is a different animal, and the loose
    /// ceiling catches it.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn every_stage_serializes_without_panicking() {
        /// Beyond this, something is structurally wrong rather than merely big.
        /// `Media.Examples.WaterIF97`'s flatten stage measured 3.2 MB.
        const CEILING: usize = 64 * 1024 * 1024;

        let mut rows: Vec<(String, usize, usize)> = Vec::new();
        let mut oversize = Vec::new();

        for name in MODELS.iter().chain(FAILING_MODELS) {
            let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
                panic!("{name}: expected Compiled");
            };
            let mut total = 0usize;
            let mut largest = 0usize;
            for kind in crate::worker::StageKind::COMPILATION {
                let stage = stages.get(*kind);
                // Serializing here is the check: a stage whose JSON cannot be
                // rendered would panic or produce nothing.
                let bytes = stage.value.as_ref().map_or(0, |v| v.to_string().len());
                total += bytes;
                largest = largest.max(bytes);
                if bytes > CEILING {
                    oversize.push(format!("{name} / {kind:?}: {bytes} bytes"));
                }
            }
            rows.push(((*name).to_owned(), total, largest));
        }

        rows.sort_by_key(|(_, total, _)| std::cmp::Reverse(*total));
        println!("fidelity F8 — stage IR size per model (total, largest stage):");
        for (name, total, largest) in &rows {
            println!("  {name:<20} {total:>9} {largest:>9}");
        }

        assert!(
            oversize.is_empty(),
            "stage IR beyond the sanity ceiling:\n  {}",
            oversize.join("\n  ")
        );
        assert_eq!(
            rows.len(),
            MODELS.len() + FAILING_MODELS.len(),
            "a model produced no row, so the loop exited early",
        );
    }

    /// **[`engages`] is each subject check's own guard, held in both directions.**
    ///
    /// `engages` restates conditions that live inside `check_f2`…`check_f5`, and a
    /// restatement drifts. So each check is driven on a report broken for every one of
    /// them: wherever `engages` says the check can act, the check must FIRE; wherever it
    /// says the check cannot, the check must stay silent even on that broken report. A
    /// guard changed in one place and not the other fails here by name.
    ///
    /// F2 is driven with no oracle (what the `--max-reduce-eq` cap produces) and with
    /// hand-built ones; `check_model_reports_what_each_check_examined` drives it on real
    /// DAEs.
    #[test]
    fn subject_checks_skip_exactly_what_they_do_not_engage() {
        let broken = serde_json::json!({
            "incidence": {
                "n_eq": 2, "n_var": 2,
                "rows": [
                    {"equation": "e0", "unknowns": [0]},
                    {"equation": "e1", "unknowns": [1]},
                ],
                "unknown_names": ["x", "y"],
            },
            // F3: the published count disagrees with the incidence.
            "n_equations": 5,
            // F4: the blocks cover one of the two equations.
            "blocks": [{"equation": "e0"}],
            // F5: e0 is matched to an unknown it does not reference.
            "matching": [{"equation": "e0", "unknown": "y"}],
        });
        let mut stripped = broken.clone();
        if let Some(m) = stripped.as_object_mut() {
            m.remove("blocks");
            m.remove("matching");
        }

        // A subject check's signature, named so the table below reads as one.
        type SubjectCheck = fn(&Subject) -> Vec<String>;
        let checks: [(&str, SubjectCheck); 4] = [
            ("F2", check_f2),
            ("F3", check_f3),
            ("F4", check_f4),
            ("F5", check_f5),
        ];
        // **The empty system** (2026-12-17): a 0 × 0 incidence with every count 0, the
        // shape 629 admitted systems had in `fid-20261107-2357`. Nothing to compare, so
        // F2 and F3 must neither engage nor fire — with no oracle or an empty one.
        let empty = serde_json::json!({
            "incidence": {"n_eq": 0, "n_var": 0, "rows": [], "unknown_names": []},
            "n_equations": 0,
            "n_unknowns": 0,
        });
        // An empty incidence beside a count that is not: the 2026-07-29 class, which F3
        // must still engage on and catch.
        let mut empty_but_counted = empty.clone();
        empty_but_counted["n_equations"] = serde_json::json!(5);
        let empty_oracle = IncidenceOracle {
            unknowns: Vec::new(),
            labels: Vec::new(),
            rows: Vec::new(),
        };
        // A real run that built one row: an empty publication against it is F2's catch,
        // and so is the broken report's two rows.
        let one_row_oracle = IncidenceOracle {
            unknowns: vec!["x".to_owned()],
            labels: vec!["e0".to_owned()],
            rows: vec![BTreeSet::from([0])],
        };

        let mut engaged_and_fired = 0usize;
        let mut skipped = 0usize;
        for (shape, report, oracle) in [
            ("broken", &broken, None),
            ("stripped", &stripped, None),
            ("empty", &empty, None),
            ("empty, empty oracle", &empty, Some(&empty_oracle)),
            ("empty, one-row oracle", &empty, Some(&one_row_oracle)),
            ("empty but counted", &empty_but_counted, None),
            ("broken, one-row oracle", &broken, Some(&one_row_oracle)),
        ] {
            let s = Subject {
                label: shape.to_owned(),
                report,
                oracle,
            };
            for (name, check) in checks {
                let fired = !check(&s).is_empty();
                assert_eq!(
                    fired,
                    engages(name, &s),
                    "{name} on the {shape} report: fired = {fired}, but engages says {}",
                    engages(name, &s),
                );
                if fired {
                    engaged_and_fired += 1;
                } else {
                    skipped += 1;
                }
            }
        }
        // Fired: broken 3 (F3-F5), stripped 1 (F3), empty 0, empty with an empty oracle
        // 0, empty against one row 1 (F2), empty but counted 1 (F3), broken against one
        // row 4. Skipped: the other 18 of 28. Pinned so the test cannot pass by every
        // check going quiet, nor by F2 and F3 engaging on the empty system again.
        assert_eq!(
            engaged_and_fired, 10,
            "the broken reports must make each engaged check fire"
        );
        assert_eq!(skipped, 18);
    }

    /// **`families` counts the compacted families F4 checks, per subject, and only
    /// those.** A subject with a `structured_scalar` block reports it and its rows; a
    /// subject with scalar blocks only reports `0/0`; a subject F4 did not engage (no
    /// blocks) is not listed. The column survives a write and a read.
    #[test]
    fn the_families_column_counts_what_f4_checked() {
        let family = serde_json::json!({
            "blocks": [
                {"kind": "scalar", "equation": "e0"},
                {"kind": "structured_scalar", "first_row": 1, "row_count": 8},
                {"kind": "structured_scalar", "first_row": 9, "row_count": 4},
            ],
        });
        assert_eq!(compacted_families(&family), (2, 12));
        assert_eq!(
            compacted_families(&serde_json::json!({"blocks": [{"kind": "scalar"}]})),
            (0, 0)
        );
        assert_eq!(compacted_families(&serde_json::json!({})), (0, 0));

        let mut e = Engagement::default();
        e.families.push(("Structural".to_owned(), 2, 12));
        e.families.push(("IndexReduction".to_owned(), 0, 0));
        assert_eq!(e.families_column(), "Structural=2/12 IndexReduction=0/0");
        assert_eq!(parse_families(&e.families_column()), e.families);
        assert_eq!(
            parse_families("A=1/x B=3 C=2/5"),
            vec![("C".to_owned(), 2, 5)],
            "malformed tokens are skipped, not guessed at"
        );
    }

    /// **A resumed run refuses a report whose header is not this runner's** — the
    /// eight-column report from before `families` (2026-12-17) included, since appending
    /// nine-field rows under it would read every new row's families as absent.
    #[test]
    fn a_resumed_run_refuses_a_report_with_another_header() {
        let current = format!("{REPORT_HEADER}\nA,Examples,ok,,,0,,,\n");
        assert_eq!(resume_header_error("r.csv", &current), None);

        let eight = "name,kind,outcome,message,checks_failed,n_violations,subjects,engaged\n";
        let why = resume_header_error("r.csv", eight).expect("the old header is refused");
        assert!(
            why.contains("r.csv") && why.contains("fresh --out"),
            "{why}"
        );
        assert!(
            resume_header_error("r.csv", "").is_some(),
            "an empty file has no header"
        );
        assert!(
            REPORT_HEADER.ends_with(",families"),
            "the column the refusal protects"
        );
    }

    /// The two denominator columns survive a write and a read, and **a zero stays a
    /// zero**: `F4=0` (ran, nothing to act on) must not read back as absent (did not
    /// run), and a subject no check engaged must not vanish from its column.
    #[test]
    fn the_engagement_columns_round_trip_and_keep_a_zero() {
        let mut e = Engagement::default();
        e.subjects
            .push(("Structural".to_owned(), vec!["F2", "F3", "F5"]));
        e.subjects.push(("IndexReduction".to_owned(), vec![]));
        e.by_check.insert("F2", 1);
        e.by_check.insert("F4", 0);
        e.by_check.insert("F10", 11);

        assert_eq!(e.engaged_column(), "F2=1 F4=0 F10=11", "roster order");
        assert_eq!(e.subjects_column(), "Structural=F2/F3/F5 IndexReduction=");

        let back = parse_engaged(&e.engaged_column());
        assert_eq!(back.get("F4"), Some(&0), "the zero survived");
        assert!(
            !back.contains_key("F3"),
            "a check that did not run stays absent"
        );
        let subs = parse_subjects(&e.subjects_column());
        assert_eq!(
            subs.len(),
            2,
            "the subject no check engaged is still listed"
        );
        assert!(subs[1].1.is_empty());
        assert_eq!(
            parse_engaged("F2=x junk F3=4"),
            BTreeMap::from([("F3".to_owned(), 4)])
        );
    }

    /// **`check_model` says what each check examined, in each check's own unit** — the
    /// row's denominator, on every test model.
    ///
    /// The units are checked against independent counts of the bundle (stage IRs for F7,
    /// abnormal stages for F9, all stages for F10, the views present for F6), not
    /// against the code that produced them. Then the two cases the corpus cap and
    /// `--only-checks` produce: **without a reduced oracle the `IndexReduction` subject
    /// loses F2 and keeps F3**, and a check excluded by `only` is absent rather than 0.
    /// The non-vacuity floor at the end requires both an `IndexReduction` subject and a
    /// subject F4 could not act on, so each branch is exercised.
    #[test]
    fn check_model_reports_what_each_check_examined() {
        let mut reduced_subjects = 0usize;
        let mut f4_skipped = 0usize;
        let mut family_blocks = 0usize;
        for name in MODELS {
            let FromWorker::Compiled {
                stages,
                dae,
                equation_sheet,
                identifier_index,
                ..
            } = compile_test_model_shared(name)
            else {
                panic!("{name}: expected Compiled");
            };
            let dae = dae.unwrap_or_else(|| panic!("{name}: no DAE"));
            let oracles = RealRunOracles::of(&dae);

            let run = |oracles: &RealRunOracles,
                       only: Option<&std::collections::BTreeSet<String>>| {
                check_model(
                    &stages,
                    &dae,
                    oracles,
                    equation_sheet.as_ref(),
                    identifier_index.as_ref(),
                    &mut Coverage::default(),
                    &mut CheckTiming::default(),
                    only,
                )
                .1
            };
            let e = run(&oracles, None);
            let subs = subjects(&stages, &oracles);

            let labels: Vec<&str> = e.subjects.iter().map(|(l, _)| l.as_str()).collect();
            let expected: Vec<&str> = subs.iter().map(|s| s.label.as_str()).collect();
            assert_eq!(labels, expected, "{name}: one entry per subject, in order");
            for c in CHECKS {
                assert!(
                    e.by_check.contains_key(c),
                    "{name}: {c} ran and must be counted"
                );
            }
            // F3 acts on every subject with an equation in it; an empty system is the
            // one it skips (2026-12-17), counted here from the incidence directly.
            assert_eq!(
                e.by_check["F3"],
                subs.iter()
                    .filter(|s| s.report["incidence"]["n_eq"].as_u64().unwrap_or(0) > 0)
                    .count(),
                "{name}: F3 acts on every subject with rows"
            );
            assert_eq!(
                e.by_check["F7"],
                crate::worker::StageKind::COMPILATION
                    .iter()
                    .filter(|k| stages.get(**k).value.is_some())
                    .count(),
                "{name}: F7 counts the stage IRs"
            );
            assert_eq!(
                e.by_check["F9"],
                crate::worker::StageKind::COMPILATION
                    .iter()
                    .filter(|k| stages.get(**k).outcome != crate::worker::Outcome::Ok)
                    .count(),
                "{name}: F9 counts the abnormal stages"
            );
            assert_eq!(
                e.by_check["F10"],
                crate::worker::StageKind::COMPILATION.len()
            );
            assert_eq!(
                e.by_check["F6"],
                usize::from(equation_sheet.is_some()) + usize::from(identifier_index.is_some()),
            );
            for (label, acted) in &e.subjects {
                if !acted.contains(&"F4") {
                    f4_skipped += 1;
                }
                if label == "IndexReduction" {
                    reduced_subjects += 1;
                    let rows = oracles.reduced.as_ref().map(|o| o.rows.len());
                    assert_eq!(
                        acted.contains(&"F2"),
                        rows.is_some_and(|n| n > 0),
                        "{name}: the reduced subject has F2 exactly when it has an oracle \
                         with rows in it"
                    );
                }
            }

            // Above the cap: no oracle. The reduced subject keeps F3-F5 and loses F2.
            let capped = run(&RealRunOracles::default(), None);
            if let Some((_, acted)) = capped.subjects.iter().find(|(l, _)| l == "IndexReduction") {
                assert!(!acted.contains(&"F2"), "{name}: F2 with no oracle");
            }
            assert_eq!(
                capped.by_check["F3"], e.by_check["F3"],
                "{name}: F3 needs no oracle"
            );
            // Families are F4's: one entry per subject F4 engaged, counted from the
            // blocks directly.
            let f4_subjects: Vec<&Subject> = subs
                .iter()
                .filter(|s| s.report["blocks"].is_array())
                .collect();
            assert_eq!(
                e.families.len(),
                f4_subjects.len(),
                "{name}: one per F4 subject"
            );
            for ((label, blocks, _), s) in e.families.iter().zip(&f4_subjects) {
                assert_eq!(label, &s.label);
                let structured = s.report["blocks"].as_array().map_or(0, |b| {
                    b.iter()
                        .filter(|b| b["kind"] == "structured_scalar")
                        .count()
                });
                assert_eq!(*blocks, structured, "{name}: {label}'s families");
                family_blocks += blocks;
            }

            // `--only-checks F3`: every other check absent, not zero.
            let only = std::collections::BTreeSet::from(["F3".to_owned()]);
            let one = run(&oracles, Some(&only));
            assert_eq!(
                one.by_check.keys().copied().collect::<Vec<_>>(),
                vec!["F3"],
                "{name}: an excluded check is absent"
            );
        }
        assert!(
            reduced_subjects >= 1,
            "no test model produced an IndexReduction subject"
        );
        assert!(
            f4_skipped >= 1,
            "no subject lacked blocks, so F4's skip was never counted"
        );
        assert!(
            family_blocks >= 1,
            "no test model produced a compacted family, so the families tally was never \
             exercised on a real compile"
        );
    }

    /// **F9 — a Rumoca failure is represented faithfully too.**
    ///
    /// The plan's scope is "HRW tells the truth about Rumoca **even if Rumoca is
    /// wrong**", so a failure is as much in scope as a success — and it is where
    /// every hand-found bug of 2026-07-29–30 clustered: `rank_deficiency`
    /// computed as 7 when the truth was 1, spans Rumoca supplied and HRW dropped,
    /// labels dropped by every emitter, a `ToDae` failure reduced to a bare note.
    ///
    /// It is also the path a bug-PR demo runs through end to end, which is why
    /// `docs/fidelity-plan.md` ranks it first among the checks a Rumoca
    /// maintainer would notice.
    ///
    /// What is asserted, for each stage that did not reach `Outcome::Ok`:
    ///
    /// - **a note exists** — a failure with nothing to say is unusable
    /// - **a stage with no value has a note that is a real diagnosis**, since the
    ///   note is then all there is. This is the `"ToDae"` regression guard.
    /// - **a stage with a value carries real structure**, not an empty husk
    /// - **an `error` payload carries its message**, not a paraphrase
    /// - **every source location resolves** to a real line of the test model, and
    ///   `line_text` is really that line
    ///
    /// # Two things the first draft got wrong, both worth keeping written down
    ///
    /// It demanded a structured payload from *every* abnormal stage. But
    /// `UndefinedRef`'s six downstream stages say "the pipeline produced no
    /// result", and Rumoca supplied **nothing** for them — so carrying nothing is
    /// faithful, not lossy. F9's property is that HRW must not *lose* structure
    /// Rumoca gave, which is only checkable where there was some.
    ///
    /// It also looked for that structure under `"error"` alone. `OverInitRc`'s
    /// over-determined initialization publishes a full IC plan with a
    /// `determinacy` verdict and no `error` key at all. A check that knows only
    /// one shape reports the other as missing.
    ///
    /// Both were the check inventing violations — which is the same failure mode
    /// as HRW inventing a decision, on the instrument rather than the subject.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn a_rumoca_failure_is_represented_faithfully() {
        let mut violations = Vec::new();
        let mut abnormal_stages = 0usize;
        let mut with_payload = 0usize;
        let mut locations_checked = 0usize;
        // Which abnormal stages carried a located entry and which did not. The
        // count alone cannot distinguish "a span was dropped" from "this failure
        // has no line to point at", and the assertion below needs that distinction
        // to be readable rather than guessed.
        let mut located: Vec<String> = Vec::new();
        let mut unlocated: Vec<String> = Vec::new();
        // Source text per file a location names, so the vendored MSL is read once
        // across the whole corpus rather than once per location.
        let mut file_cache: std::collections::HashMap<String, Option<String>> =
            std::collections::HashMap::new();

        for name in FAILING_MODELS {
            let source = std::fs::read_to_string(format!(
                "{}/test-models/{name}.mo",
                env!("CARGO_MANIFEST_DIR"),
            ))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
                panic!("{name}: expected Compiled");
            };

            for kind in crate::worker::StageKind::COMPILATION {
                let stage = stages.get(*kind);
                if stage.outcome == crate::worker::Outcome::Ok {
                    continue;
                }
                abnormal_stages += 1;
                let at = format!("{name} / {kind:?}");

                let Some(note) = stage.note.as_deref() else {
                    violations.push(format!("{at}: abnormal outcome with no note at all"));
                    continue;
                };

                let Some(value) = stage.value.as_ref() else {
                    // Nothing but the note, so the note has to carry the whole
                    // diagnosis. `"ToDae"` — a bare variant name — did not, and
                    // that is the regression this guards.
                    if note.trim().len() < 12 || !note.contains(' ') {
                        violations.push(format!(
                            "{at}: no value, and the note {note:?} is a label rather than \
                             a diagnosis — there is nothing else for the user to read",
                        ));
                    }
                    continue;
                };

                // A value must be real structure, not an empty husk that makes the
                // stage *look* diagnosed.
                match value.as_object() {
                    Some(o) if !o.is_empty() => with_payload += 1,
                    _ => violations.push(format!(
                        "{at}: note {note:?} with a value carrying no fields — the spans, \
                         labels and counts Rumoca reported would have nowhere to live",
                    )),
                }

                // Where there IS an error payload, it must carry its message
                // rather than a summary of it.
                if let Some(err) = stage.error_json()
                    && err["message"].as_str().unwrap_or_default().is_empty()
                {
                    violations.push(format!("{at}: an error payload with no message field"));
                }

                // Every location anywhere in the value must be a real line of **the
                // file it names** — not only inside `error`, since a determinacy
                // verdict or a diagnostic label carries them too.
                //
                // # This check used to assume the test model, and that is why it
                // # certified the bug instead of catching it
                //
                // It read `source.lines()` and compared `line_text` against the
                // *test model's* line, for every location from every stage. Under the
                // old resolver both numbers came out of the test model, so they agreed
                // — and this check reported "{n} source locations verified" over
                // locations naming the wrong file entirely. `CapacitorLoop`'s
                // `gnd.p.i` was certified as line 9 of `CapacitorLoop.mo` when it is
                // `flow SI.Current i` in the MSL's `Interfaces/Pin.mo`; see
                // `worker::span_location`.
                //
                // **A location with no `file` is now a violation in itself**, which
                // is the shape the old resolver produced: there is no way to verify
                // a line number that does not say which file it counts lines in, and
                // "cannot be verified" must not read as "verified".
                let before_locations = locations_checked;
                let mut stack = vec![value];
                while let Some(node) = stack.pop() {
                    match node {
                        Value::Array(items) => stack.extend(items),
                        Value::Object(map) => {
                            let is_location =
                                map.contains_key("line") && map.contains_key("line_text");
                            if is_location {
                                locations_checked += 1;
                                let line = map["line"].as_u64().unwrap_or(0) as usize;
                                let text = map["line_text"].as_str().unwrap_or_default();
                                // The file the location claims. Read from disk and
                                // memoized, because a span may name any file the
                                // compile registered — the vendored MSL included.
                                let named = map.get("file").and_then(Value::as_str);
                                let contents = match named {
                                    None => {
                                        violations.push(format!(
                                            "{at}: a location quoting line {line} with no \
                                             `file` \u{2014} nothing says which file that \
                                             line is in, so it cannot be verified",
                                        ));
                                        None
                                    }
                                    Some(path) if path.ends_with(&format!("{name}.mo")) => {
                                        Some(source.clone())
                                    }
                                    Some(path) => match file_cache.entry(path.to_owned()) {
                                        std::collections::hash_map::Entry::Occupied(e) => {
                                            e.get().clone()
                                        }
                                        std::collections::hash_map::Entry::Vacant(e) => {
                                            // Published names are workspace-relative
                                            // (`worker::portable_source_name`), so they
                                            // are resolved against the workspace root
                                            // rather than the process's cwd.
                                            let root =
                                                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                                    .parent()
                                                    .expect("the crate dir has a parent")
                                                    .to_path_buf();
                                            e.insert(std::fs::read_to_string(root.join(path)).ok())
                                                .clone()
                                        }
                                    },
                                };
                                let Some(contents) = contents else {
                                    if let Some(path) = named {
                                        violations.push(format!(
                                            "{at}: a location names {path}, which cannot be \
                                             read \u{2014} the quote cannot be checked",
                                        ));
                                    }
                                    stack.extend(map.values());
                                    continue;
                                };
                                let lines: Vec<&str> = contents.lines().collect();
                                let where_ = named.unwrap_or("<unnamed>");
                                match lines.get(line.wrapping_sub(1)) {
                                    None => violations.push(format!(
                                        "{at}: blames line {line}, but {where_} has {} lines",
                                        lines.len(),
                                    )),
                                    Some(actual) if actual.trim_end() != text => {
                                        violations.push(format!(
                                            "{at}: line {line} quoted as {text:?}, but \
                                             {where_} has {:?}",
                                            actual.trim_end(),
                                        ));
                                    }
                                    Some(_) => {}
                                }
                            }
                            stack.extend(map.values());
                        }
                        _ => {}
                    }
                }
                if locations_checked > before_locations {
                    located.push(at.clone());
                } else {
                    unlocated.push(at.clone());
                }
            }
        }

        println!(
            "fidelity F9: {} failing test models, {abnormal_stages} abnormal stages, \
             {with_payload} with a structured payload, {locations_checked} source \
             locations verified, {} violations",
            FAILING_MODELS.len(),
            violations.len(),
        );

        assert!(
            violations.is_empty(),
            "{} failure-representation violations:\n  {}",
            violations.len(),
            violations.join("\n  "),
        );
        // Floors set just under the measured values (14 / 8 / 6 at 2026-07-31), so a
        // real drop is loud while ordinary variation is not. Every assertion above
        // skips what it does not apply to, and a corpus that quietly stopped failing
        // would otherwise read as a clean bill of health.
        // 10 → 6 on 2026-08-25, and the drop is the population being corrected rather
        // than coverage being lost. The C20 fix stopped eight stages claiming
        // `Outcome::Failed` — which its own definition reads as *"the pipeline stopped
        // here"* — for a pipeline that had stopped once somewhere else. Those stages
        // were counted here as abnormal, so the measured 14 included samples that were
        // abnormal by mistake, and it is now 8.
        //
        // **What did NOT change is the assertion below**: `with_payload` is still over
        // its floor, because every stage removed carried a bare formatted string and
        // no structured error. They were the samples F9 learns least from — the shape
        // its own doc calls "a stage that failed with nothing but a formatted string".
        assert!(
            abnormal_stages >= 6,
            "only {abnormal_stages} abnormal stages; F9 barely ran"
        );
        assert!(
            with_payload >= 5,
            "only {with_payload} abnormal stages carried structure; the payload checks \
             had almost nothing to inspect",
        );
        // **4 since 2026-11-03, and the drop from 5 was traced before it was
        // accepted.** This assertion's own message names the risk — *"spans have
        // been dropped again, which is the ideas #45 regression"* — so lowering it
        // without an account would be exactly the move it exists to prevent.
        //
        // What the breakdown showed: the four located stages are unchanged
        // (`UndefinedRef / Resolve`, `DimensionMismatch / Typecheck`, and
        // `IncompatibleConnect` and `CapacitorLoop` at `Structural`). The fifth was
        // the **index-reduction copy** of CapacitorLoop's singular payload, and that
        // stage was then on `worker::AWAITING_REMODEL` (empty since 2026-11-04) — the
        // same duplicate removed from
        // `a_structural_failure_names_the_source_line`. No span was dropped; a
        // second report of one stopped being published.
        //
        // The two unlocated stages are unlocated *correctly*. `UnbalancedShaft / Dae`
        // says "2 equations, 3 unknowns" and `IncompatibleConnect / SolveLowering`
        // says "structurally singular system: 1 matched out of 2" — both are
        // properties of a whole system, with no one line to blame. The second is new
        // on v0.10.0, which refuses to lower a singular system rather than lowering
        // it anyway.
        //
        // **The breakdown stays in the message**, because it is what made a count
        // diagnosable: "4, down from 5" says nothing, while naming the stages
        // distinguishes a lost span from a failure that never had one.
        assert!(
            locations_checked >= 4,
            "located: {located:?}; unlocated: {unlocated:?}\n\
             only {locations_checked} source locations in the failure payloads — either \
             the test models stopped failing the way they used to, or spans have been \
             dropped again, which is the ideas #45 regression",
        );
    }

    /// **A stage claiming it never ran must not also show IR.**
    ///
    /// The *declined* verb — the third the fidelity programme does not reach. F1–F9 ask
    /// whether a structure matches what Rumoca produced; this asks whether a stage's
    /// claim about **not** having produced anything is consistent with what it shows.
    /// *"Not reached (Flatten failed earlier)"* beside a populated tree is a
    /// contradiction on screen, and the value is the half a reader believes.
    ///
    /// # The check I set out to write was wrong, and the data said so
    ///
    /// The intended claim was *"every stage after the first failure says it never
    /// ran"*. It fails immediately, and instructively: **the pipeline continues past a
    /// stage-level error.** `IncompatibleConnect` reports structurally singular at
    /// Structural, and Index Reduction, Initialization, Events and Solve Lowering all
    /// genuinely **run** and produce IR afterwards. *"First stage with an error note"*
    /// is what `compile_outcome` reported until 2026-11-07, not where the pipeline
    /// stopped —
    /// `not_reached_stage` fires on a failed `PhaseResult`, which is a different and
    /// rarer condition.
    ///
    /// So the premise was a wrong model of the compiler, corrected by running it. What
    /// survives is the half that does not depend on the premise: **wherever a stage
    /// does say it never ran, it must show nothing** — recorded here rather than
    /// quietly weakened, because a test fitted to its data until it passes has stopped
    /// being evidence.
    ///
    /// Its sibling [`a_rumoca_failure_is_represented_faithfully`] checks that an
    /// abnormal stage carries a *diagnosis* rather than a label; it says nothing about
    /// whether the diagnosis and the payload agree.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn a_stage_that_says_it_never_ran_shows_no_ir() {
        let mut violations = Vec::new();
        let mut not_reached = 0usize;

        for name in FAILING_MODELS {
            let crate::worker::FromWorker::Compiled { stages, .. } =
                crate::worker::test_msl::compile_test_model_shared(name)
            else {
                panic!("expected Compiled for {name}");
            };

            for kind in crate::worker::StageKind::COMPILATION {
                let stage = stages.get(*kind);
                let Some(note) = stage.note.as_deref() else {
                    continue;
                };
                // The two spellings `not_reached_stage` produces.
                if !note.contains("not reached") && !note.contains("produced no result") {
                    continue;
                }
                not_reached += 1;

                if let Some(value) = stage.value.as_ref() {
                    violations.push(format!(
                        "{name} / {kind:?}: the note says it never ran \u{2014} {note:?} \
                         \u{2014} and yet it carries IR: {}. Whatever is in that value \
                         came from somewhere other than this phase on this run, which is \
                         the one thing the pane must never show.",
                        value.to_string().chars().take(80).collect::<String>(),
                    ));
                }
            }
        }

        assert!(
            not_reached >= 3,
            "only {not_reached} stage(s) across {} failing test models said they never ran \
             \u{2014} either every pipeline now completes, or this is reading nothing",
            FAILING_MODELS.len(),
        );
        assert!(violations.is_empty(), "{}", violations.join("\n  "));
    }

    /// The checks can still fail.
    ///
    /// A harness reporting zero violations is exactly when to prove it is not
    /// simply blind — each of F2–F5 is handed a report violating it alone.
    #[test]
    fn each_invariant_catches_its_own_violation() {
        let base = serde_json::json!({
            "n_equations": 2, "n_unknowns": 2,
            "incidence": {
                "n_eq": 2, "n_var": 2,
                "unknown_names": ["x", "y"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [1] },
                ],
            },
            "matching": [
                { "equation": "f_x[0]", "unknown": "x" },
                { "equation": "f_x[1]", "unknown": "y" },
            ],
            "blocks": [
                { "kind": "scalar", "equation": "f_x[0]", "unknown": "x" },
                { "kind": "scalar", "equation": "f_x[1]", "unknown": "y" },
            ],
        });
        let clean = Subject {
            label: "T".into(),
            report: &base,
            oracle: None,
        };
        assert!(check_f3(&clean).is_empty(), "{:?}", check_f3(&clean));
        assert!(check_f4(&clean).is_empty(), "{:?}", check_f4(&clean));
        assert!(check_f5(&clean).is_empty(), "{:?}", check_f5(&clean));

        // F3: a count that disagrees with the incidence beside it.
        let mut bad = base.clone();
        bad["n_equations"] = serde_json::json!(7);
        assert!(
            !check_f3(&Subject {
                label: "T".into(),
                report: &bad,
                oracle: None
            })
            .is_empty(),
            "F3 must notice n_equations disagreeing with the incidence",
        );

        // F4: an equation left out of every block.
        let mut bad = base.clone();
        bad["blocks"] = serde_json::json!([{ "kind": "scalar", "equation": "f_x[0]" }]);
        assert!(
            !check_f4(&Subject {
                label: "T".into(),
                report: &bad,
                oracle: None
            })
            .is_empty(),
            "F4 must notice an equation covered by no block",
        );

        // F5: a pair whose equation does not reference its unknown — `f_x[1]`
        // touches only column 1, so matching it to `x` is not a matching.
        let mut bad = base.clone();
        bad["matching"] = serde_json::json!([{ "equation": "f_x[1]", "unknown": "x" }]);
        assert!(
            !check_f5(&Subject {
                label: "T".into(),
                report: &bad,
                oracle: None
            })
            .is_empty(),
            "F5 must notice a pair that is not an incidence non-zero",
        );

        // F5: the same unknown claimed twice.
        let mut bad = base.clone();
        bad["matching"] = serde_json::json!([
            { "equation": "f_x[0]", "unknown": "y" },
            { "equation": "f_x[1]", "unknown": "y" },
        ]);
        assert!(
            !check_f5(&Subject {
                label: "T".into(),
                report: &bad,
                oracle: None
            })
            .is_empty(),
            "F5 must notice an unknown matched twice",
        );

        // F2 without a DAE is a skip, not a pass by accident.
        assert!(
            check_f2(&clean).is_empty(),
            "F2 skips when there is no DAE to compare against"
        );
    }

    /// **The roster names exactly the checks the code can gate, and nothing else.**
    ///
    /// Scans this file's production half for `want(…)` gates and requires their union
    /// with [`super::CHECKS_OWNED_BY_RUNNER`] to equal [`super::CHECKS`]. Adding a check
    /// without rostering it fails here; rostering a name that no gate reads fails here
    /// too — and that second half is the one that would have caught **F1 and F8 being
    /// advertised as checks**, which `--only-checks` accepted for months while
    /// selecting nothing.
    ///
    /// # Two exclusions, each of which would otherwise let the test agree with itself
    ///
    /// **Comment lines are stripped.** `CHECKS_OWNED_BY_RUNNER`'s own documentation
    /// spells `want("F9")` to say what the runner must contain, and a prose mention is
    /// not a gate. Without the filter, documenting a check would satisfy the roster for
    /// it.
    ///
    /// **Only the text before `#[cfg(test)]` is read**, so this module's assertions —
    /// which necessarily contain the same spellings — are not their own evidence.
    #[test]
    fn the_check_roster_matches_the_code() {
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let this =
            std::fs::read_to_string(manifest.join("src/fidelity.rs")).expect("read fidelity.rs");
        let runner = std::fs::read_to_string(manifest.join("tools/fidelity_msl.rs"))
            .expect("read tools/fidelity_msl.rs");

        let needle = "want(\"";
        let code_only = |text: &str| -> String {
            text.split("#[cfg(test)]")
                .next()
                .unwrap_or(text)
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let production = code_only(&this);
        let mut gated: Vec<String> = Vec::new();
        for (i, _) in production.match_indices(needle) {
            let rest = &production[i + needle.len()..];
            if let Some(end) = rest.find('"') {
                gated.push(rest[..end].to_owned());
            }
        }

        let runner_code = code_only(&runner);
        for name in super::CHECKS_OWNED_BY_RUNNER {
            assert!(
                runner_code.contains(&format!("{needle}{name}\")")),
                "{name} is rostered as the runner's own, so tools/fidelity_msl.rs must gate \
                 it with the same spelling this file uses -- no such gate found. A rostered \
                 check that nothing gates runs unconditionally or not at all, and either way \
                 --only-checks is lying about it.",
            );
            gated.push((*name).to_owned());
        }
        gated.sort_unstable();
        gated.dedup();

        let mut roster: Vec<String> = super::CHECKS.iter().map(|c| (*c).to_owned()).collect();
        roster.sort_unstable();
        assert_eq!(
            gated, roster,
            "the gates and the roster disagree. CHECKS is the vocabulary --only-checks \
             accepts: a gate with no roster entry cannot be asked for, and a roster entry \
             with no gate silently measures nothing -- which is exactly what F1 and F8 did \
             to the 2026-11-05 sweep.",
        );
    }

    /// **An off-roster check name is rejected** — the must-fire half of the roster.
    ///
    /// Driven with the exact string the 2026-11-05 sweep ran with, because a guard that
    /// has not been shown to reject the real input is not protection, and this one
    /// exists for precisely that input.
    ///
    /// Note what it does **not** claim: `F10`'s absence from that string is not an
    /// error and cannot be, since a caller may legitimately want a subset. Catching a
    /// *forgotten* check is the runner's job, and it does it by printing the checks it
    /// is skipping — not this predicate's.
    #[test]
    fn an_off_roster_check_name_is_rejected() {
        assert_eq!(
            super::unknown_checks("F1,F2,F3,F5,F6,F7,F8,F9".split(',')),
            vec!["F1".to_owned(), "F8".to_owned()],
            "the overnight sweep's own string names two things that are not checks",
        );
        assert!(
            super::unknown_checks(super::CHECKS.iter().copied()).is_empty(),
            "every rostered name must be accepted by the guard that reads the roster",
        );
        assert_eq!(
            super::unknown_checks(["F2", "f2", "F11", "F2"]),
            vec!["F11".to_owned(), "f2".to_owned()],
            "matching is exact and de-duplicated: a case difference and an out-of-range \
             number are both unknown names, and a repeated good name is not a complaint",
        );
    }

    /// **Every curated test model has a System Modeler verdict on the record.**
    ///
    /// The enforcement half of *oracle-first*. `test-models/*.mo` is the corpus
    /// definition; `docs/reports/test-model-oracle-report.csv` is what the oracle has
    /// said about it. This fails by name when the first set outgrows the second —
    /// which is the only way anyone finds out, because the artifact cannot show a
    /// row that was never written.
    ///
    /// See [`super::test_models_without_oracle_verdict`] for the 2026-11-06 instance
    /// and why topping the report up is a few seconds of work.
    #[test]
    fn every_test_model_has_an_oracle_verdict() {
        let dir = std::path::Path::new(crate::manifest_path!("test-models"));
        let mut test_models: Vec<String> = std::fs::read_dir(dir)
            .expect("the test-model directory is part of the checkout")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "mo"))
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        test_models.sort_unstable();

        let report = std::path::Path::new(crate::manifest_path!(
            "docs",
            "reports",
            "test-model-oracle-report.csv"
        ));
        let text = std::fs::read_to_string(report)
            .expect("the committed oracle report is part of the checkout");
        let adjudicated: Vec<String> = crate::report::parse(&text)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();

        // Not a vacuous pass: the report has to hold something, or an empty file
        // would satisfy an empty model list and this test would guard nothing.
        assert!(
            !adjudicated.is_empty(),
            "the oracle report parsed to zero rows — the check below would pass on an \
             empty file, which is the vacuity this assertion exists to refuse",
        );
        assert!(
            !test_models.is_empty(),
            "no test models found in {} — the comparison would be trivially satisfied",
            dir.display(),
        );

        let missing = super::test_models_without_oracle_verdict(
            test_models.iter().map(String::as_str),
            &adjudicated,
        );
        assert!(
            missing.is_empty(),
            "{} test model(s) have never been adjudicated by System Modeler: {missing:?}\n\
             Top the report up — the script resumes and runs only these:\n  \
             ls hrw/test-models/*.mo > /tmp/test-models.txt && wolframscript -script \
             hrw/scripts/oracle.wls -models /tmp/test-models.txt -out \
             hrw/docs/reports/test-model-oracle-report.csv -kinds \
             hrw/docs/reports/test-model-fidelity-report.csv -timeout 90",
            missing.len(),
        );
    }

    /// **The must-fire half: a test model with no oracle row is named, not overlooked.**
    ///
    /// Drives the predicate directly, so it needs neither System Modeler nor a file —
    /// the reason [`super::test_models_without_oracle_verdict`] returns the names
    /// instead of asserting on them.
    #[test]
    fn a_test_model_with_no_oracle_row_is_named_rather_than_overlooked() {
        let adjudicated = vec!["RcCircuit".to_owned(), "TwoLoops".to_owned()];
        assert_eq!(
            super::test_models_without_oracle_verdict(
                ["ArrayFamily", "RcCircuit", "TwoLoops"],
                &adjudicated,
            ),
            vec!["ArrayFamily".to_owned()],
            "the real 2026-11-06 shape: one new test model, every older one adjudicated",
        );
        assert!(
            super::test_models_without_oracle_verdict(["RcCircuit", "TwoLoops"], &adjudicated)
                .is_empty(),
            "a fully adjudicated corpus must be silent, or the guard cries wolf",
        );
        assert_eq!(
            super::test_models_without_oracle_verdict(["B", "A", "B"], &[]),
            vec!["A".to_owned(), "B".to_owned()],
            "sorted and de-duplicated, so the failure message is stable and reads once",
        );
    }

    /// **F2 and F6 fire when a view is paired with the wrong model's DAE.**
    ///
    /// The must-fire half for the two checks whose signatures need a real
    /// `rumoca_ir_dae::Dae`, which cannot be hand-built — the reason both went without
    /// coverage while F3, F4 and F5 got theirs from hand-written JSON.
    ///
    /// # Cross-pairing, and why it is the right lever rather than a trick
    ///
    /// Both checks ask the same question: *does this derived view describe the DAE beside
    /// it?* Compiling two test models and handing one's view to the other's DAE is a
    /// violation **constructed entirely out of real IR** — no synthetic block kinds, no
    /// invented field shapes, nothing the compiler would never emit.
    ///
    /// That matters because of F4. F4 has had a must-fire test since it was written, and
    /// went blind on `StructuredScalar` blocks anyway, because its test builds blocks as
    /// `{"kind": "scalar"}` — the shape F4 already handled. **A must-fire test over
    /// author-chosen JSON proves only that the handled shape is handled.** Cross-pairing
    /// cannot drift that way: its inputs are whatever the compiler currently produces.
    ///
    /// # The vacuity guard comes first
    ///
    /// If the two test models happened to have the same equation count, the F6 pairing
    /// would be *valid* and the test would pass having proved nothing. The assertion on
    /// the counts is therefore load-bearing, not a sanity check — it is what stops this
    /// test from joining the checks it exists to falsify.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn f2_and_f6_catch_a_view_paired_with_the_wrong_model() {
        let open = |name: &'static str| {
            let FromWorker::Compiled {
                stages,
                dae,
                equation_sheet,
                identifier_index,
                ..
            } = compile_test_model_shared(name)
            else {
                panic!("{name}: expected Compiled");
            };
            let dae = dae.unwrap_or_else(|| panic!("{name}: no DAE"));
            (stages, dae, equation_sheet, identifier_index)
        };

        let (stages_a, dae_a, sheet_a, index_a) = open("SingleInertia");
        let (_stages_b, dae_b, _sheet_b, _index_b) = open("TwoLoops");

        let n_a = dae_a.inspect(|v| v.continuous_equation_count());
        let n_b = dae_b.inspect(|v| v.continuous_equation_count());
        assert_ne!(
            n_a, n_b,
            "the two test models must differ in equation count or the cross-pairing below \
             is a VALID pairing and proves nothing. Pick two that differ.",
        );

        // The honest baseline: each view against its own DAE is clean.
        assert!(
            check_f6(sheet_a.as_ref(), index_a.as_ref(), &dae_a).is_empty(),
            "SingleInertia's own views must agree with its own DAE: {:?}",
            check_f6(sheet_a.as_ref(), index_a.as_ref(), &dae_a),
        );

        // F6 — the equation sheet now describes a different system.
        let crossed = check_f6(sheet_a.as_ref(), index_a.as_ref(), &dae_b);
        assert!(
            !crossed.is_empty(),
            "F6 compares a sheet's equation count against the DAE's ({n_a} vs {n_b}) and \
             must notice the mismatch",
        );

        // F2 — the published incidence belongs to a different model, so the other
        // model's real run cannot reproduce it.
        let mut fired = 0usize;
        let mut subjects_seen = 0usize;
        let oracles_b = RealRunOracles::of(&dae_b);
        for s in subjects(&stages_a, &oracles_b) {
            subjects_seen += 1;
            if !check_f2(&s).is_empty() {
                fired += 1;
            }
        }
        assert!(
            subjects_seen > 0,
            "cross-pairing produced no subjects at all, so F2 was never asked anything",
        );
        assert!(
            fired > 0,
            "F2 compares the published incidence against the real run's; against another \
             model's run that comparison must fail for at least one of the \
             {subjects_seen} subjects",
        );
    }

    /// **F4 reads a compacted family, and still catches a hole and a double-cover.**
    ///
    /// The must-fire test F4 did not have, and the absence of which let it stay broken
    /// for two releases. `each_invariant_catches_its_own_violation` drives F4 with
    /// `{"kind": "scalar", "equation": …}` — the shape F4 was written against — and so
    /// proved only that the handled shape is handled. `BlockReport::StructuredScalar`
    /// arrived in v0.10.0 carrying no `equation` key, and F4 reported **every** such
    /// block as naming no equations while *also* counting the family's rows as holes in
    /// the partition: loud and blind at once, across 24 violations on 20 MSL models,
    /// every one a false positive.
    ///
    /// So this drives the compacted shape specifically, and asserts both directions —
    /// that a correct family is quiet, and that F4 can still see a real partition defect
    /// through one. The second is the half that matters: skipping compacted blocks would
    /// have silenced the noise and left F4 unable to find anything in any model
    /// containing a family.
    #[test]
    fn f4_reads_a_compacted_family_and_still_sees_a_partition_defect() {
        let subject = |blocks: serde_json::Value| {
            serde_json::json!({
                "n_equations": 4, "n_unknowns": 4,
                "incidence": {
                    "n_eq": 4, "n_var": 4,
                    "unknown_names": ["a", "b", "c", "d"],
                    "rows": [
                        { "equation": "f[0]", "unknowns": [0] },
                        { "equation": "f[1]", "unknowns": [1] },
                        { "equation": "f[2]", "unknowns": [2] },
                        { "equation": "f[3]", "unknowns": [3] },
                    ],
                },
                "blocks": blocks,
            })
        };
        let run = |report: &Value| {
            check_f4(&Subject {
                label: "T".into(),
                report,
                oracle: None,
            })
        };

        // A family covering every row: quiet. Before the repair this produced BOTH
        // "names no equations" and "blocks cover 0 of 4".
        let whole = subject(serde_json::json!([
            { "kind": "structured_scalar", "origin": "f[0] (der(x[i]) = -x[i])",
              "point_count": 4, "equations_per_point": 1, "first_row": 0, "row_count": 4 }
        ]));
        assert!(
            run(&whole).is_empty(),
            "a family covering the whole incidence must be quiet: {:?}",
            run(&whole),
        );

        // A HOLE: the family covers rows 0..2, nothing covers 2 and 3.
        let hole = subject(serde_json::json!([
            { "kind": "structured_scalar", "origin": "f[0] (der(x[i]) = -x[i])",
              "point_count": 2, "equations_per_point": 1, "first_row": 0, "row_count": 2 }
        ]));
        assert!(
            run(&hole).iter().any(|m| m.contains("missing rows [2, 3]")),
            "F4 must still see a partition hole through a compacted family: {:?}",
            run(&hole),
        );

        // A DOUBLE COVER: a scalar block claims a row the family already covers.
        let overlap = subject(serde_json::json!([
            { "kind": "structured_scalar", "origin": "f[0] (der(x[i]) = -x[i])",
              "point_count": 4, "equations_per_point": 1, "first_row": 0, "row_count": 4 },
            { "kind": "scalar", "equation": "f[2]", "unknown": "c" }
        ]));
        assert!(
            run(&overlap)
                .iter()
                .any(|m| m.contains("row 2 appears in 2 blocks")),
            "F4 must still see a double-covered row: {:?}",
            run(&overlap),
        );

        // Out of range: a family claiming rows the incidence does not have.
        let past_end = subject(serde_json::json!([
            { "kind": "structured_scalar", "origin": "f[0] (der(x[i]) = -x[i])",
              "point_count": 6, "equations_per_point": 1, "first_row": 0, "row_count": 6 }
        ]));
        assert!(
            run(&past_end)
                .iter()
                .any(|m| m.contains("beyond the incidence")),
            "a family claiming rows past the incidence must be reported: {:?}",
            run(&past_end),
        );
    }

    /// **F7 fires on a path whose description does not navigate back to it.**
    ///
    /// F7 is a round-trip property over `describe_path` / `parse_path` / `navigate`, so
    /// it cannot be made to fail by an input the real grammar handles correctly. **So
    /// the failure is injected**: [`check_f7_with`] takes the describer, and the one
    /// below drops each path's last segment — a describer that is well-formed, parses
    /// back, and lands on the wrong node, which is the drift F7 exists to catch.
    ///
    /// # Until 2026-11-07 the input was a real, unfixed grammar defect
    ///
    /// A key spelled `(tree root)` was written bare and described exactly as the empty
    /// path does, so it navigated back to the whole tree. That was the only input that
    /// could fail F7, so **the bug was load-bearing**: fixing it would have left F7 with
    /// no must-fire coverage. The describer was made injectable first, then
    /// `bridge::key_needs_quoting` was taught the sentinel — and the same key is now
    /// the second assertion below, **in the opposite direction**: it must round-trip.
    #[test]
    fn f7_catches_a_description_that_does_not_navigate_back() {
        // The baseline: ordinary keys, including ones that DO need quoting, round-trip.
        let fine = serde_json::json!({
            "components": { "inertia.J": { "def_id": 7 } },
            "equations": [ { "Connect": 1 } ],
        });
        assert!(
            check_f7("T", &fine).is_empty(),
            "a key carrying the grammar's separators is bracketed and must round-trip: \
             {:?}",
            check_f7("T", &fine),
        );

        // The former collision: a key spelled like the root sentinel, now bracketed.
        let sentinel_key = serde_json::json!({ "(tree root)": { "x": 1 } });
        assert!(
            check_f7("T", &sentinel_key).is_empty(),
            "a key spelled like the root sentinel is quoted and must round-trip: {:?}",
            check_f7("T", &sentinel_key),
        );

        // Must-fire: a describer that silently loses the last segment.
        let truncating = |path: &[crate::bridge::Seg]| {
            crate::bridge::describe_path(&path[..path.len().saturating_sub(1)])
        };
        assert!(
            !check_f7_with("T", &fine, truncating).is_empty(),
            "a description that parses back to a different node is the drift F7 exists \
             to catch, and it must notice",
        );
    }

    /// **F9 fires on each of the three ways an abnormal stage can say nothing useful.**
    ///
    /// The must-fire half for a check that had none until 2026-11-06, because it lived in
    /// an example where `cargo test` could not reach it. Rumoca flags far more than it
    /// fails — almost nothing hard-stops — so the note on an abnormal stage is usually
    /// the only account of what went wrong, and a check that has never been shown to fail
    /// is no evidence that the account is there.
    ///
    /// The last assertion is the half that keeps the check honest in the other
    /// direction: a flagged stage that explains itself and publishes IR is **correct**,
    /// and a check that flagged it would put 1,209 singular MSL models into the report as
    /// violations.
    #[test]
    fn f9_catches_each_way_an_abnormal_stage_can_say_nothing() {
        use crate::worker::{Outcome, Stage, StageBundle, StageKind};

        // The clean baseline: `Outcome::Ok` is also `Default`, so a fresh bundle gives F9
        // nothing to look at and must stay quiet.
        let clean = StageBundle::default();
        assert!(
            check_f9(&clean).is_empty(),
            "a bundle with no abnormal stage must pass: {:?}",
            check_f9(&clean),
        );

        let with = |stage: Stage| {
            let mut b = StageBundle::default();
            *b.get_mut(StageKind::Flatten) = stage;
            b
        };

        // 1. Abnormal with no note at all — nothing on screen and nothing to read.
        let silent = with(Stage {
            outcome: Outcome::Failed,
            note: None,
            ..Stage::default()
        });
        assert!(
            check_f9(&silent)
                .iter()
                .any(|v| v.contains("abnormal with no note")),
            "{:?}",
            check_f9(&silent),
        );

        // 2. No value, and a note that is a label rather than an account of anything.
        let label = with(Stage {
            outcome: Outcome::Failed,
            note: Some("singular".to_owned()),
            ..Stage::default()
        });
        assert!(
            check_f9(&label).iter().any(|v| v.contains("is a label")),
            "a one-word note is a classification, not an explanation: {:?}",
            check_f9(&label),
        );

        // 3. A real note with a value beside it that carries no fields — the pane offers
        //    a tab with nothing in it.
        let hollow = with(Stage {
            outcome: Outcome::Flagged,
            note: Some("the system is structurally singular".to_owned()),
            value: Some(serde_json::json!({})),
            ..Stage::default()
        });
        assert!(
            check_f9(&hollow)
                .iter()
                .any(|v| v.contains("carrying no fields")),
            "{:?}",
            check_f9(&hollow),
        );

        // The shape F9 must NOT complain about.
        let good = with(Stage {
            outcome: Outcome::Flagged,
            note: Some("the system is structurally singular".to_owned()),
            value: Some(serde_json::json!({ "residue": 2 })),
            ..Stage::default()
        });
        assert!(
            check_f9(&good).is_empty(),
            "a flagged stage that explains itself and publishes IR is correct, not a \
             violation: {:?}",
            check_f9(&good),
        );
    }

    /// **F10 is clean on real test models, including ones that fail.**
    ///
    /// The other half of the must-fire pair: the test above proves F10 *can* fail,
    /// this one proves it does not fail on correct behaviour. Without it, wiring F10
    /// into the corpus run would risk 2,626 rows of noise from a check that is simply
    /// wrong about what a healthy compile looks like.
    ///
    /// **The failing test models carry this test.** `UnbalancedShaft` stops at DAE
    /// construction and `CapacitorLoop` is structurally singular, so between them
    /// most stages take the branch that has nothing to show — which is exactly where
    /// "absence is stated, never silent" is a real constraint rather than a
    /// tautology.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn f10_is_quiet_on_test_models_that_behave() {
        use crate::worker::FromWorker;

        let mut checked_empty = 0usize;
        for name in [
            "SingleInertia",
            "UnbalancedShaft",
            "CapacitorLoop",
            "Drivetrain",
        ] {
            let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
                panic!("{name}: expected a compiled result");
            };
            let violations = check_f10(&stages);
            assert!(
                violations.is_empty(),
                "{name}: F10 fired on a correct compile \u{2014} {violations:?}",
            );
            checked_empty += crate::worker::StageKind::COMPILATION
                .iter()
                .filter(|k| stages.get(**k).value.is_none())
                .count();
        }
        // Non-vacuity: if every stage on every test model were populated, the
        // "absence is stated" clause would never have been exercised.
        assert!(
            checked_empty > 0,
            "no stage across four test models \u{2014} two of which fail \u{2014} was \
             empty, so F10's absence clause was never tested",
        );
    }

    /// **F10's absence clause is exercised by a partial class, and stays quiet.**
    ///
    /// Written 2026-08-05, reading the corpus run that reported **0 violations across
    /// 2,614 models**. A zero is worth nothing without knowing what it covered, and
    /// F10's first two clauses are near-tautological in production — nothing calls
    /// `Stage::computed`, and the constructors set provenance and value together. **The
    /// third clause is the one carrying the check**, and it only bites when a stage has
    /// no value at all.
    ///
    /// The corpus does reach that: **350 of its 2,626 entries are `Interfaces`,
    /// `Icons`, `BaseClasses` or `Types`** — partial and abstract classes that cannot
    /// produce a DAE, so their later stages are necessarily empty. That was an
    /// inference from the report's `kind` column; this test measures it.
    ///
    /// A partial class is also the shape most likely to expose a *silent* blank pane,
    /// since nothing about it is an error — the compile does not fail, it simply has
    /// nothing to say past a point, which is exactly the state clause 3 exists for.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn f10s_absence_clause_is_exercised_by_a_partial_class() {
        use crate::worker::FromWorker;

        // One of each partial kind the corpus contains, plus a normal component for
        // contrast. **`BooleanMIMOs` was tried first and produced a value for every
        // stage** (true until 2026-11-27; see the end of this test) — which is why
        // this scans several rather than asserting on one, and why the failure
        // message below is worth reading rather than fixing by swapping the name.
        const CANDIDATES: &[&str] = &[
            "Modelica.Blocks.Interfaces.BooleanMIMOs",
            "Modelica.Blocks.Icons.Block",
            "Modelica.Blocks.Types.ExternalCombiTable1D",
            "Modelica.Electrical.Batteries.BaseClasses.BaseCellStack",
            "Modelica.Blocks.Tables.Internal.CombiTable2DBase",
        ];

        let mut with_empty = 0usize;
        let mut empty_detail: Vec<String> = Vec::new();
        /// One candidate that has an empty stage.
        struct Stop<'a> {
            model: &'a str,
            empties: Vec<&'static str>,
            lowering_failed: bool,
        }
        let mut stops: Vec<Stop> = Vec::new();
        for name in CANDIDATES {
            let FromWorker::Compiled { stages, .. } =
                crate::worker::test_msl::compile_library_shared(name)
            else {
                panic!("{name}: expected a compiled result");
            };

            // F10 must be quiet on all of them: a partial class is ordinary, not
            // broken, and a check that fires on 350 corpus entries would be noise.
            assert!(
                check_f10(&stages).is_empty(),
                "{name}: F10 fired on a partial class: {:?}",
                check_f10(&stages),
            );

            // **The rostered stages are excluded, or this count means the opposite
            // of what it says** (2026-11-03). A stage on
            // `worker::AWAITING_REMODEL` is one Rumoca runs and HRW publishes no IR
            // for, so it is empty for **every** model. When that roster held index
            // reduction, initialization and events, counting them
            // put `with_empty` at 5 of 5 and the assertion below announced that
            // *"F10's absence clause has corpus coverage for the first time"* —
            // which would have been recorded in `fidelity-plan.md` as a fact about
            // the MSL when it is a fact about HRW's disabled panes.
            //
            // The clause is about a **compile stopping early**. A pane HRW cannot
            // draw is a different thing with the same shape, which is why the
            // exclusion is by roster rather than by the stages happening to be
            // empty.
            let empties: Vec<&str> = crate::worker::StageKind::COMPILATION
                .iter()
                .filter(|k| !crate::worker::AWAITING_REMODEL.contains(k))
                .filter(|k| stages.get(**k).value.is_none())
                .map(|k| k.name())
                .collect();
            if !empties.is_empty() {
                with_empty += 1;
                // The failing stage's own note beside the list, so a finding says why.
                let why = crate::worker::StageKind::COMPILATION
                    .iter()
                    .map(|k| stages.get(*k))
                    .find(|s| s.outcome == crate::worker::Outcome::Failed)
                    .and_then(|s| s.note.clone())
                    .unwrap_or_default();
                empty_detail.push(format!("{name}: {empties:?} — {why}"));
                let lowering_failed = stages.get(crate::worker::StageKind::SolveLowering).outcome
                    == crate::worker::Outcome::Failed;
                stops.push(Stop {
                    model: name,
                    empties: empties.clone(),
                    lowering_failed,
                });
                // The clause restated as the property, so a change that drops a note
                // fails here as well as inside F10.
                for kind in crate::worker::StageKind::COMPILATION {
                    let s = stages.get(*kind);
                    assert!(
                        s.value.is_some() || s.note.is_some(),
                        "{name}/{}: empty and silent",
                        kind.name(),
                    );
                }
            }
        }

        // **Measured 2026-08-05: `with_empty` was 0, and that was the finding.**
        //
        // None of the five produced an empty stage. Every MSL model compiled all the
        // way through and populated all eleven, **including the partial and abstract
        // classes** — so the corpus could not exercise F10's absence clause, and the
        // sweep's zero for F10 covered only the two near-tautological clauses. It was
        // deliberately not asserted as `> 0`: that would demand the corpus have a
        // property it did not have.
        //
        // # IT IS 2 SINCE v0.10.0, AND THE DAY THIS TEST WAS WRITTEN FOR HAS ARRIVED
        //
        // *2026-11-03.* `Modelica.Electrical.Batteries.BaseClasses.BaseCellStack` and
        // `Modelica.Blocks.Tables.Internal.CombiTable2DBase` now stop before Flatten —
        // Flatten, Structural and Solve lowering are all empty. **Both are `partial`
        // base classes**, which is what this test is named after, and declining to
        // flatten an incomplete class is the correct answer: there is no complete
        // model to flatten. 0.9.20 flattened them anyway.
        //
        // **So clause 3 has corpus coverage for the first time**, and from the source
        // the old note guessed it would come from. `docs/fidelity-plan.md` records it.
        //
        // The three rostered stages are excluded above, so this 2 is about compiles
        // stopping early rather than about HRW's disabled panes — the distinction
        // that assertion is for.
        //
        // # 5 SINCE 2026-11-27: THREE MORE, AND THEY STOP AT SOLVE LOWERING
        //
        // When the tabs began reading the real run, three more candidates gained an
        // empty stage: Initialization, because Rumoca's solve lowering refuses them —
        // `BooleanMIMOs` for an unconnected input with no default, `Icons.Block` and
        // `ExternalCombiTable1D` as having "no variables or equations to simulate".
        // The initialization plan is part of lowering, so with no lowering there is
        // no plan, and the stage says so. Before, HRW filled that tab from its own
        // `prepare_for_solve` call on the raw DAE, which these classes pass — a plan
        // for a simulation Rumoca never runs.
        //
        // **Pinned by name, and by WHERE each stops.** A count alone would also be
        // satisfied by a *complete* model silently failing to flatten, which is the
        // finding that would matter far more than any of these.
        let names = |pick: &dyn Fn(&Stop) -> bool| -> Vec<&str> {
            stops.iter().filter(|s| pick(s)).map(|s| s.model).collect()
        };
        assert_eq!(
            names(&|s| s.empties.contains(&"Flatten")),
            vec![
                "Modelica.Electrical.Batteries.BaseClasses.BaseCellStack",
                "Modelica.Blocks.Tables.Internal.CombiTable2DBase",
            ],
            "only the two partial base classes decline to flatten; a COMPLETE model \
             failing to flatten is a different and much larger finding:\n  {}",
            empty_detail.join("\n  "),
        );
        // # SINCE v0.11.1: TWO OF THOSE THREE ARE REFUSED EARLIER, AS PARTIAL ROOTS
        //
        // *2026-12-23.* Upstream now refuses a `partial` root class at state selection
        // (MLS §4.6, `state_selection::prepare`), so `BooleanMIMOs` and `Icons.Block`
        // have no Simplify, Structural or Index reduction either, and say why. The
        // count is unchanged; where they stop moved, which is what this pins.
        assert_eq!(
            names(&|s| s.empties == ["Initialization"] && s.lowering_failed),
            vec!["Modelica.Blocks.Types.ExternalCombiTable1D"],
            "refused by solve lowering, and so with no initialization plan:\n  {}",
            empty_detail.join("\n  "),
        );
        assert_eq!(
            names(&|s| {
                s.empties
                    == [
                        "Simplify",
                        "Structural",
                        "Index reduction",
                        "Initialization",
                    ]
                    && s.lowering_failed
            }),
            vec![
                "Modelica.Blocks.Interfaces.BooleanMIMOs",
                "Modelica.Blocks.Icons.Block",
            ],
            "the partial root classes, refused at state selection:\n  {}",
            empty_detail.join("\n  "),
        );
        assert_eq!(
            with_empty,
            5,
            "the number of MSL models stopping early has moved; a new one is a new \
             finding and belongs in docs/fidelity-plan.md.\n  {}",
            empty_detail.join("\n  "),
        );
    }

    /// **F10 fires on each of the three things it claims to check.**
    ///
    /// The must-fire rule applied to the first *verb* check in this file. F1-F9 all
    /// ask whether a structure matches the compiler's; F10 asks whether the pane's
    /// claim about the compiler is honest — and a check about honesty that cannot
    /// fail is the exact shape of the problem it was written for.
    #[test]
    fn f10_catches_each_way_a_pane_can_mislead() {
        use crate::worker::{Provenance, Stage, StageBundle};

        // A bundle where every stage states its absence: the clean baseline.
        let mut clean = StageBundle::default();
        for kind in crate::worker::StageKind::COMPILATION {
            *clean.get_mut(*kind) = Stage::info("not reached");
        }
        assert!(
            check_f10(&clean).is_empty(),
            "a bundle whose panes all state their absence must pass: {:?}",
            check_f10(&clean),
        );

        // 1. Content HRW produced.
        let mut invented = clean.clone();
        *invented.get_mut(crate::worker::StageKind::Events) =
            Stage::computed(serde_json::json!({}), "probe");
        assert!(
            check_f10(&invented)
                .iter()
                .any(|v| v.contains("HRW produced")),
            "{:?}",
            check_f10(&invented),
        );

        // 2. Provenance disagreeing with content.
        let mut inconsistent = clean.clone();
        let s = inconsistent.get_mut(crate::worker::StageKind::Flatten);
        *s = Stage::ok(serde_json::json!({ "a": 1 }));
        s.provenance = Provenance::Empty;
        assert!(
            check_f10(&inconsistent)
                .iter()
                .any(|v| v.contains("must agree")),
            "{:?}",
            check_f10(&inconsistent),
        );

        // 3. **A silent blank pane** — the one the corpus is for. `Stage::default()`
        // is the mid-compile state: no value, no note, nothing on screen and nothing
        // said. Indistinguishable from a phase that ran and produced nothing.
        let mut silent = clean.clone();
        *silent.get_mut(crate::worker::StageKind::Dae) = Stage::default();
        assert!(
            check_f10(&silent)
                .iter()
                .any(|v| v.contains("says nothing")),
            "{:?}",
            check_f10(&silent),
        );
    }
}
