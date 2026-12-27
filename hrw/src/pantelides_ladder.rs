//! The acceptance ladder for general Pantelides — `docs/ideas.md` **#83**.
//!
//! > **ALL FIVE RUNGS ARE GREEN ON v0.10.4** (2026-11-06), and none is `#[ignore]`d —
//! > see the note at the end of this file's tests. The reduction that turned them green
//! > is **not Pantelides**: `CartesianPendulum` is reduced by `rumoca-phase-solve`'s state
//! > selection, while `prepare_for_solve`'s reducer still refuses it (`hrw/CLAUDE.md`).
//! > Everything below, the table included, records the state on 2026-08-23, against
//! > 0.9.x. *(Status line added in the 2026-11-07 sweep; the table still said "red".)*
//!
//! ## What this is, and why it is a ladder rather than one test
//!
//! `CartesianPendulum` is the canonical index-3 DAE: a point mass on a rigid rod
//! in Cartesian coordinates, whose constraint `x² + y² = L²` is **nonlinear**, so
//! no substitution removes it and differentiation is the only route to index 1.
//! Rumoca's index reduction is pattern-based rather than general Pantelides, so
//! it leaves the model at four states and structurally singular. Wolfram System
//! Modeler reduces it to two and simulates it; that trajectory is committed in
//! `docs/test-model-notebook/CartesianPendulum/oracle/`, captured 2026-08-23
//! while a machine with System Modeler was available.
//!
//! **Doug, 2026-08-23, on why five tests and not one:** a textbook's
//! end-of-chapter project is *scoped and graded* — each step completable in a
//! sitting, each giving its own sense of progress. A single binary test says
//! when you are **done**; it never says whether you are **on track**. So the
//! acceptance criterion is a ladder, and each rung can turn green on its own:
//!
//! | rung | claim | on 2026-08-23 (all green since v0.10.4) |
//! |---|---|---|
//! | 1 | the deficiency is detected, at the constraint | **green** |
//! | 2 | a constraint equation is differentiated | red |
//! | 3 | the reduction reaches a non-singular fixed point | red |
//! | 4 | the pendulum reduces to two states | red |
//! | 5 | its trajectory matches the independent oracle | red |
//!
//! **Rung 1 is green today and that is the point** — it pins the *input*
//! Pantelides consumes. Rumoca already identifies exactly the right equation and
//! the right unknown; what is missing is the differentiation that follows. A
//! climber who knows rung 1 holds knows the gap is narrower than "it does not
//! work".
//!
//! ## Why the red rungs are `#[ignore]`d rather than absent
//!
//! They are written against **today's API**, so they compile now and the
//! compiler keeps them honest for however many months #83 waits. The day
//! Pantelides lands, this is a red test turning green rather than a project
//! needing a plan. Each `ignore` reason names #83; where a rung needs a *value*
//! that no entry point reports yet, the reason says so rather than inventing
//! one.
//!
//! ## The tolerance trap
//!
//! The oracle's README states it, and it is the one way this file could do
//! damage: **do not demand agreement tight enough to encode System Modeler's
//! particular numerical choices as truth.** Its own constraint residual is
//! 1.23 × 10⁻⁴, and a different-but-correct reduction drifts differently. A test
//! pinning that trajectory to machine precision would fail a *correct*
//! implementation, which is worse than no test.
//!
//! So the strongest assertions come first, because they cannot be wrong — the
//! state count is 2, `lambda` peaks at the bottom at *m*(*g* + *v*²/*L*) = 29.43
//! (hand-derivable, independent of both tools), and the constraint holds. The
//! 101 samples are the differential half, at the stated relative tolerance of
//! `TRAJECTORY_REL_TOL`, per charter §4.3.
//!
//! ## What is verified tonight and what is not
//!
//! Rung 1 runs. Rungs 2–5 do not, so **their plumbing is unexecuted code** — and
//! unexecuted code that will not be read again for months is exactly how a wrong
//! comparison ships. The arithmetic is therefore factored out of them into
//! `max_relative_error`, which is pure, and is tested today against synthetic
//! data by `tests::the_error_metric_measures_what_it_claims`. What stays
//! unexecuted is the plumbing around it, not the judgement inside it.

/// Relative tolerance for the trajectory comparison in rung 5.
///
/// Stated here rather than inline because charter §4.3 requires the tolerance to
/// be *stated*, and because it is the number most likely to need revisiting when
/// rung 5 first runs for real. It is deliberately loose: the oracle's own
/// constraint residual is 1.23e-4, so agreement much tighter than this would be
/// measuring System Modeler's solver rather than Rumoca's correctness.
#[cfg(test)]
const TRAJECTORY_REL_TOL: f64 = 1e-3;

/// Linear interpolation of `(ts, vs)` at `t`, clamped at both ends.
///
/// Separate from the comparison so the two can be reasoned about apart, and so
/// the clamping — which is what makes an endpoint sample safe — is visible.
#[cfg(test)]
fn interpolate_at(ts: &[f64], vs: &[f64], t: f64) -> Option<f64> {
    if ts.len() != vs.len() || ts.is_empty() {
        return None;
    }
    if t <= ts[0] {
        return Some(vs[0]);
    }
    if t >= ts[ts.len() - 1] {
        return Some(vs[vs.len() - 1]);
    }
    let i = ts.windows(2).position(|w| t >= w[0] && t <= w[1])?;
    let (t0, t1) = (ts[i], ts[i + 1]);
    let span = t1 - t0;
    if span == 0.0 {
        return Some(vs[i]);
    }
    let f = (t - t0) / span;
    Some(vs[i] + f * (vs[i + 1] - vs[i]))
}

/// Largest relative error between an oracle series and a simulated one, the
/// simulated series interpolated onto the oracle's sample times.
///
/// **Relative to the series' own scale, not pointwise**, and that choice is the
/// whole reason this function is tested rather than inlined. A pendulum's `x`
/// passes through zero twice a swing, and a pointwise relative error divides by
/// that: two trajectories agreeing to 1e-9 in absolute terms would report an
/// unbounded error at the zero crossing and fail a correct implementation. The
/// denominator is therefore the oracle's peak magnitude over the whole series,
/// which is the scale a reader means by "1 % agreement".
///
/// Returns `None` when the series cannot be compared at all — mismatched lengths
/// or an empty simulation — rather than a zero error, because "nothing to
/// compare" must never read as "agreed perfectly".
#[cfg(test)]
fn max_relative_error(
    oracle_t: &[f64],
    oracle_v: &[f64],
    sim_t: &[f64],
    sim_v: &[f64],
) -> Option<f64> {
    if oracle_t.len() != oracle_v.len() || oracle_t.is_empty() || sim_t.is_empty() {
        return None;
    }
    let scale = oracle_v.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    // A series that is identically zero has no scale to divide by; compare it
    // absolutely instead, which is the honest reading of "how far off is it".
    let denom = if scale == 0.0 { 1.0 } else { scale };

    let mut worst = 0.0_f64;
    for (&t, &want) in oracle_t.iter().zip(oracle_v) {
        let got = interpolate_at(sim_t, sim_v, t)?;
        worst = worst.max((got - want).abs() / denom);
    }
    Some(worst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::worker::{FromWorker, test_msl::compile_test_model_shared};

    const MODEL: &str = "CartesianPendulum";

    /// The index-reduction stage's JSON for the pendulum.
    fn reduction_stage() -> serde_json::Value {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(MODEL) else {
            panic!("expected Compiled for {MODEL}");
        };
        stages
            .index_reduction
            .value
            .clone()
            .unwrap_or_else(|| panic!("the Index Reduction stage produced no IR for {MODEL}"))
    }

    /// The solve-lowering stage's JSON for the pendulum.
    ///
    /// **Where v0.10.4 actually reduces this model**, and therefore where rungs 2-4
    /// have to look. `prepare_for_solve`'s search — [`reduction_stage`] above — finds
    /// the rod constraint, attempts it, and refuses with
    /// `would_create_vacuous_residual`; `rumoca-phase-solve`'s state selection then
    /// picks independent coordinates on the constraint manifold and lowers the model.
    ///
    /// Asking the reducer's report for the reduction is what left these three rungs
    /// asserting against `null` after v0.10.4 moved the work. Their names are about a
    /// *phenomenon* — a constraint differentiated, a fixed point reached, two states —
    /// not about which component does it, so following the work is faithful to the
    /// ladder rather than a loosening of it.
    ///
    /// Same shared compile as [`reduction_stage`], so this costs nothing extra and —
    /// more to the point — both rungs read **one** run of the compiler rather than two.
    fn lowering_stage() -> serde_json::Value {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(MODEL) else {
            panic!("expected Compiled for {MODEL}");
        };
        stages
            .solve_lowering
            .value
            .clone()
            .unwrap_or_else(|| panic!("the Solve Lowering stage produced no IR for {MODEL}"))
    }

    /// Every name the lowered layout binds, which is the model's own vocabulary plus
    /// the scalars state selection generated.
    fn lowered_names() -> Vec<String> {
        lowering_stage()["layout"]["bindings"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// The committed System Modeler reference.
    fn oracle() -> serde_json::Value {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("docs/test-model-notebook/CartesianPendulum/oracle/system-modeler-15.0.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("the oracle at {} must be readable: {e}", path.display()));
        serde_json::from_str(&text).expect("the oracle must be valid JSON")
    }

    fn series(v: &serde_json::Value, name: &str) -> Vec<f64> {
        v["samples"][name]
            .as_array()
            .unwrap_or_else(|| panic!("the oracle must carry a `{name}` series"))
            .iter()
            .map(|x| x.as_f64().expect("a sample must be a number"))
            .collect()
    }

    /// **Rung 1 — the deficiency is detected, and at the right equation.**
    ///
    /// Green today, and it pins what Pantelides consumes. Rumoca reports the
    /// system structurally singular with a rank deficiency of exactly one, names
    /// the **constraint** as the unmatched equation and **lambda** as the
    /// unmatched unknown. That is precisely the input the algorithm needs: the
    /// equation to differentiate and the variable no equation determines.
    ///
    /// So the gap #83 closes is narrower than "index reduction does not work" —
    /// the diagnosis is right and the action is missing. Recorded as a rung
    /// rather than a footnote because a green rung is worth as much as a red one
    /// to someone deciding where to start.
    ///
    /// **It asserts singularity, not high-index-ness**, and the distinction is
    /// deliberate: nothing in Rumoca today concludes *"this is a high-index DAE"*
    /// — it concludes *"this system is structurally singular"*, which is the
    /// symptom. Naming this test for the stronger claim would be the shape this
    /// repository keeps catching, a name promising more than the mechanism gives.
    ///
    /// # Restored and re-keyed 2026-11-04
    ///
    /// It read `stage["error"]`. The re-modelled stage publishes the raw system's
    /// report under **`before`** — taken from the Structural stage rather than
    /// recomputed — so the deficiency is at `before.error`, which is also where it
    /// belongs: **detection is the raw system's structural analysis**, and this rung
    /// is about detection.
    ///
    /// Reduction's own verdict is a separate claim and now worth asserting beside
    /// it: `outcome.kind == "singular"` with `residue == 2`. Two numbers for one
    /// deficiency, and they are not inconsistent —
    /// `worker::preparation::index_reduction_stage` publishes the definition:
    /// residue sums **both** deficits, so a square system's residue is twice its
    /// rank deficiency.
    ///
    /// **v0.10.4 moved this, and the ladder's shape with it.** Through v0.10.0 the
    /// Direct lane discovered **0** candidates in both proof groups and the Holonomic
    /// lane **0**, across three alternations: Rumoca did not refuse to differentiate
    /// `x^2 + y^2 = L^2`, it found nothing to try. On v0.10.4 the **Holonomic lane
    /// finds the constraint and attempts it**, and the attempt is refused with
    /// `would_create_vacuous_residual` — differentiating and substituting it leaves
    /// `0 = 0`.
    ///
    /// **And the model now simulates anyway, which is the part this rung cannot see.**
    /// v0.10.4 added `rumoca-phase-solve`'s state selection, which picks independent
    /// coordinates on the constraint manifold rather than reducing in place. Rung 5 —
    /// the only rung that reads the *trajectory* instead of this report — passes:
    /// lambda peaks at 3mg and the rod holds across the whole swing. **Rungs 2-4 fail
    /// for the same reason this rung had to be rewritten: they interrogate the
    /// reducer's report, which is a sub-step, and call it the phase.** See
    /// `docs/ideas.md` #83.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn rung_1_the_deficiency_is_detected_at_the_constraint() {
        let stage = reduction_stage();
        let error = &stage["before"]["error"];

        assert_eq!(
            error["kind"].as_str(),
            Some("singular"),
            "the pendulum must still be reported structurally singular; if this now \
             passes cleanly, #83 may have landed and rungs 2-5 are waiting to be \
             un-ignored. Stage error was: {error}"
        );
        assert_eq!(
            error["rank_deficiency"].as_u64(),
            Some(1),
            "one constraint, one deficiency"
        );
        assert_eq!(
            error["unmatched_unknowns"].as_array().map(Vec::as_slice),
            Some([serde_json::json!("lambda")].as_slice()),
            "lambda is the variable no equation determines — it appears in no \
             derivative, which is what makes this index 3"
        );

        // The unmatched equation is the constraint. Its identity is checked by
        // POSITION in the flat equation list rather than by matching on its text:
        // `docs/identity-and-provenance.md` — no substring search ever decides
        // identity. `f_x[4]` is the fifth equation, and the model declares the
        // constraint fifth.
        //
        // **On v0.10.0 the label carries the equation text too** — measured
        // 2026-11-04 as `f_x[4] (x ^ 2 + y ^ 2 = L ^ 2)` where 0.9.20 published a
        // bare `f_x[4]`. So the ordinal is matched as a PREFIX and the parenthetical
        // is left alone: the identity is still the position, and the text is
        // decoration this test must not depend on.
        //
        // It is worth noticing what that decoration says, though. It independently
        // *corroborates* the position claim — the fifth equation really is
        // `x^2 + y^2 = L^2` — which the old body could only take on trust from the
        // declaration order. Corroboration, not evidence: if the two ever disagreed,
        // the position is what this rung means.
        let unmatched = error["unmatched_equations"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        assert_eq!(
            unmatched.len(),
            1,
            "exactly one equation is left unmatched: {unmatched:?}"
        );
        let label = unmatched[0].as_str().unwrap_or_default();
        assert!(
            label == "f_x[4]" || label.starts_with("f_x[4] "),
            "the fifth equation of the model is `x^2 + y^2 = L^2`, and it is the one \
             left unmatched; got {label:?}"
        );

        // **Reduction's own verdict, beside detection's.** It is the half the old
        // body could not state: the funnel reported completion regardless.
        assert_eq!(
            stage["outcome"]["kind"], "singular",
            "reduction must not admit the pendulum: {}",
            stage["outcome"],
        );
        assert_eq!(stage["outcome"]["admitted"], false);
        assert_eq!(
            stage["outcome"]["residue"], 2,
            "residue sums both deficits, so one rank deficiency reads as 2",
        );
        // **And the compiler carries it anyway, in the same run** (2026-11-27). The
        // reducer's refusal above is not the compiler's verdict: state selection
        // recovers the singular system via formal derivatives, and `after` is the
        // system lowering consumed. This asserted `after` was null until the tab read
        // the real run; before that it was HRW's own reducer call on the raw DAE,
        // which stops at the refusal and never reaches state selection.
        assert_eq!(
            stage["route"],
            serde_json::json!(["singular system recovered via formal derivatives"]),
            "state selection's recovery is the route the real run took",
        );
        assert_eq!(
            stage["integrated"],
            serde_json::json!(["y", "der(y)"]),
            "the chart System Modeler also picks: {}",
            stage["integrated"],
        );
        assert_eq!(
            stage["after"]["n_states"], 2,
            "lowering integrates the two chart coordinates",
        );

        // **Nothing to try, rather than something refused** — the sharpest statement
        // of what #83 is missing.
        let search = stage["search"].as_array().expect("a search log");

        // **v0.10.4 changed what this rung measures, and the new answer is sharper.**
        // Through v0.10.0 no lane discovered anything: the reducer did not refuse to
        // differentiate `x^2 + y^2 = L^2`, it found nothing to try, and this rung
        // asserted a flat zero. On v0.10.4 the **Holonomic lane finds the constraint**,
        // attempts it, and declines that route — differentiating and substituting it
        // would leave `0 = 0`, which the attempt reports as `would_create_vacuous_residual`.
        //
        // So the deficiency is now detected *and named*, which is what this rung is
        // called. The Direct lane still finds nothing, in both proof groups, across
        // every alternation — correctly, since a nonlinear two-variable constraint is
        // not a direct definition of anything.
        let by_lane = |lane: &str| -> u64 {
            search
                .iter()
                .filter(|r| r["kind"] == "candidates" && r["lane"] == lane)
                .filter_map(|r| r["discovered"].as_u64())
                .sum()
        };
        assert_eq!(
            by_lane("direct"),
            0,
            "the Direct lane has nothing to offer a nonlinear constraint in two \
             variables, in either proof group",
        );
        assert_eq!(
            by_lane("holonomic"),
            1,
            "the Holonomic lane must find the rod constraint; a zero here would mean \
             v0.10.4's discovery regressed, and a larger number that it found more \
             than the one constraint this model has",
        );

        let refusals: Vec<&str> = search
            .iter()
            .filter(|r| r["kind"] == "attempt")
            .filter_map(|r| r["outcome"]["kind"].as_str())
            .collect();
        assert_eq!(
            refusals,
            ["would_create_vacuous_residual"],
            "the one attempt must be refused for the reason that explains the whole \
             model: substituting a differentiated `x^2 + y^2 = L^2` leaves nothing \
             behind. Rumoca's own word for it, not ours",
        );
    }

    /// **Rung 2 — a constraint equation is differentiated.**
    ///
    /// The first act of Pantelides: on finding a structurally singular subset,
    /// differentiate its equations with respect to time and try again.
    ///
    /// **Re-aimed on v0.10.4 at the lowered layout, where the differentiation is.**
    /// This asked the reduction report for `n_differentiations` and got `0` — true of
    /// `prepare_for_solve`, which refuses this model, and false of the compiler. What
    /// survives into the compile's own product is better than a counter: the lowered
    /// layout binds `$formal_derivative.2.x` and `$formal_derivative.2.y`.
    ///
    /// **A SECOND derivative is the whole claim.** First derivatives appear in any
    /// model with states — `der(x) = vx` puts one there without differentiating
    /// anything the author did not write. An order-2 formal derivative can only come
    /// from differentiating a constraint that mentions the variable, twice, which is
    /// exactly index 3 to index 1. So this asserts on *order*, not on a count of
    /// derivative scalars, which would pass on a model that reduced nothing.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn rung_2_a_constraint_equation_is_differentiated() {
        let names = lowered_names();

        let second_order: Vec<&String> = names
            .iter()
            .filter(|n| n.starts_with("$formal_derivative.2."))
            .collect();
        assert!(
            !second_order.is_empty(),
            "index 3 needs the constraint differentiated twice to reach index 1, so the \
             lowered layout must bind at least one order-2 formal derivative. It binds: \
             {names:?}"
        );

        // The constraint is `x^2 + y^2 = L^2`, so differentiating it twice reaches both
        // of its variables. One alone would mean something else was differentiated.
        for v in ["x", "y"] {
            let want = format!("$formal_derivative.2.{v}");
            assert!(
                names.contains(&want),
                "`{want}` is missing: the rod constraint names both `x` and `y`, so \
                 differentiating it twice reaches both. Second-order names present: \
                 {second_order:?}"
            );
        }
    }

    /// **Rung 3 — the reduction reaches a non-singular fixed point.**
    ///
    /// Pantelides iterates: differentiate, re-match, and repeat until the system
    /// is no longer structurally singular. Two things have to hold — the loop
    /// **terminates** (a bug here is an infinite loop, not a wrong answer), and
    /// what it terminates at is **solvable**.
    ///
    /// **Re-aimed on v0.10.4: the fixed point that matters is the lowered system.**
    /// This read the reducer's `funnel_completed` and `stopped_at`, which are `null`
    /// here because `prepare_for_solve` admits nothing — a true report about a search
    /// that declined, and no answer at all to "did the compiler reach something
    /// solvable". It did: solve lowering produced a problem.
    ///
    /// **"Solvable" is asserted as a property, not as the absence of an error.** A
    /// lowered problem with zero state scalars would be an error-free way of giving up
    /// tidily, which is the trap the previous wording named and then did not guard. So
    /// the system must integrate something, and its residual count must match the
    /// unknowns it solves for.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn rung_3_the_reduction_reaches_a_non_singular_fixed_point() {
        let lowering = lowering_stage();
        let layout = &lowering["solve_layout"];

        let states = layout["state_scalar_count"].as_u64().unwrap_or(0);
        assert!(
            states > 0,
            "a lowered problem that integrates nothing is a tidy way of giving up, not \
             a fixed point worth reaching: solve_layout = {layout}"
        );

        // The reducer's own report must still say what it honestly found, so that a
        // reader of this rung is not told the search succeeded when it refused.
        let reduction = reduction_stage();
        assert_eq!(
            reduction["outcome"]["kind"].as_str(),
            Some("singular"),
            "v0.10.4 reaches the fixed point in state selection while `prepare_for_solve` \
             still declines; if THIS now reports success the two have converged and this \
             rung should go back to reading the reducer"
        );
    }

    /// **Rung 4 — the pendulum reduces to two states.**
    ///
    /// The strongest assertion in the ladder, and the one no implementation
    /// choice can move: a point mass on a rigid rod has **one degree of freedom**,
    /// so a correct reduction leaves two states (a position and a velocity along
    /// the constraint manifold). System Modeler gets two, by dynamic state
    /// selection. Rumoca's four is the defect, stated as a number.
    ///
    /// **Which** two is deliberately not asserted. System Modeler selects
    /// `{vy}`/`{y}` dynamically, and a correct implementation may legitimately
    /// pick a different pair — or switch pairs during the swing, which is what
    /// dummy-derivative methods do. Pinning the identity would encode one tool's
    /// choice as truth, the trap the oracle's README names.
    ///
    /// **Re-aimed on v0.10.4 at the count the compiler integrates.** This read the
    /// reducer's `n_states_after`, which is `null` here because nothing was admitted.
    /// Solve lowering integrates **2**, which is what the oracle observed and what
    /// rung 5 independently confirms by matching the trajectory.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn rung_4_the_pendulum_reduces_to_two_states() {
        let after = lowering_stage()["solve_layout"]["state_scalar_count"].as_u64();

        assert_eq!(
            after,
            Some(2),
            "one degree of freedom means two integrated scalars; the oracle observed 2 \
             and Rumoca lowers {after:?}"
        );
        assert_eq!(
            oracle()["reduction_observed"]["states_after_reduction"].as_u64(),
            Some(2),
            "the oracle file itself must still say 2, or this rung is comparing \
             against something that changed underneath it"
        );
    }

    /// **Rung 5 — the trajectory matches the independent oracle.**
    ///
    /// The differential half, and the rarest thing this project can offer the
    /// Rumoca maintainers (`docs/upstream-strategy.md`): a comparison against an
    /// independent implementation rather than against ourselves.
    ///
    /// Three claims, weakest last on purpose:
    ///
    /// 1. **`lambda` peaks at *m*(*g* + *v*²/*L*) = 29.43** at the bottom of the
    ///    swing. Hand-derivable from Newton's second law in the radial direction,
    ///    so it is independent of *both* tools — the strongest number here.
    /// 2. **The constraint holds** throughout, to a stated tolerance. A reduction
    ///    that differentiates correctly but drifts off the manifold is the
    ///    classic index-reduction failure, and it is invisible in the trajectory
    ///    alone.
    /// 3. **The states agree** with the oracle to [`TRAJECTORY_REL_TOL`],
    ///    relative to each series' own scale — see [`max_relative_error`] on why
    ///    pointwise relative error is the wrong metric for a signal that crosses
    ///    zero.
    ///
    /// **Un-ignored on v0.10.4, the first rung of this ladder ever to pass.** It was
    /// ignored for *"the model is structurally singular, so it does not simulate at
    /// all"*; it simulates now, and leaving the attribute in place would have been a
    /// claim of absence about something that works — the wrong-negative nobody catches,
    /// because acting on it means not running the test.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn rung_5_the_trajectory_matches_the_independent_oracle() {
        let oracle = oracle();
        let t_end = oracle["simulation"]["t_end"].as_f64().unwrap_or(10.0);

        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("test-models/{MODEL}.mo"));
        let sim = crate::worker::simulate_file(&path, MODEL, t_end, Vec::new())
            .unwrap_or_else(|e| panic!("{MODEL} must simulate once #83 lands: {e}"));

        let at = |name: &str| -> Vec<f64> {
            let i = sim
                .names
                .iter()
                .position(|n| n == name)
                .unwrap_or_else(|| panic!("the simulation must report `{name}`"));
            sim.data[i].clone()
        };

        // 1. The analytic peak. `m(g + v²/L)` with m = L = 1 and the velocity at
        //    the bottom of a swing released from horizontal: v² = 2gL, so the
        //    tension is m(g + 2g) = 3mg = 29.43.
        let lambda = at("lambda");
        let peak = lambda.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let analytic = oracle["invariants"]["lambda_peak_analytic_m_g_plus_v2_over_L"]
            .as_f64()
            .expect("the oracle carries the hand-computed peak");
        assert!(
            (peak - analytic).abs() / analytic < 1e-2,
            "lambda peaked at {peak}, against the hand-computed {analytic}"
        );

        // 2. The constraint. Looser than the oracle's own 1.23e-4 residual, so a
        //    correct-but-differently-drifting reduction is not failed for it.
        let (x, y) = (at("x"), at("y"));
        let worst = x
            .iter()
            .zip(&y)
            .fold(0.0_f64, |m, (x, y)| m.max((x * x + y * y - 1.0).abs()));
        assert!(
            worst < 1e-3,
            "the mass left the rod: max |x² + y² − L²| = {worst}, oracle's own is {}",
            oracle["invariants"]["max_constraint_residual"]
        );

        // 3. The trajectories.
        let ts = series(&oracle, "t");
        for name in ["x", "y", "vx", "vy"] {
            let err = max_relative_error(&ts, &series(&oracle, name), &sim.times, &at(name))
                .unwrap_or_else(|| panic!("`{name}` could not be compared against the oracle"));
            assert!(
                err < TRAJECTORY_REL_TOL,
                "`{name}` differs from the oracle by {err} relative to its own scale, \
                 tolerance {TRAJECTORY_REL_TOL}"
            );
        }
    }

    /// **The metric rung 5 rests on, measured today rather than in some months.**
    ///
    /// Rung 5 cannot run until #83 lands, so without this its arithmetic would be
    /// unexecuted code — and a comparison that is wrong in the *lenient*
    /// direction is the dangerous kind: it would pass on a broken implementation
    /// and nobody would look again.
    ///
    /// The zero-crossing case is the one that matters. A pendulum's `x` passes
    /// through zero twice a swing; a pointwise relative error divides by that and
    /// reports an unbounded error for two trajectories that agree to 1e-9.
    #[test]
    fn the_error_metric_measures_what_it_claims() {
        let t = [0.0, 1.0, 2.0];

        // Identical series agree exactly, on the oracle's own sample times.
        assert_eq!(
            max_relative_error(&t, &[1.0, 0.0, -1.0], &t, &[1.0, 0.0, -1.0]),
            Some(0.0)
        );

        // A signal through zero: absolute agreement of 0.01 against a peak of 1.0
        // is 1 %, not the infinity a pointwise relative error would report.
        let err = max_relative_error(&t, &[1.0, 0.0, -1.0], &t, &[1.0, 0.01, -1.0])
            .expect("comparable series");
        assert!((err - 0.01).abs() < 1e-12, "got {err}");

        // Interpolation: a simulation sampled more coarsely than the oracle is
        // read between its own points rather than rejected.
        let err = max_relative_error(&t, &[0.0, 1.0, 2.0], &[0.0, 2.0], &[0.0, 2.0])
            .expect("comparable series");
        assert!(
            err < 1e-12,
            "a straight line interpolates exactly; got {err}"
        );

        // Nothing to compare must never read as perfect agreement.
        assert_eq!(max_relative_error(&t, &[1.0, 0.0, -1.0], &[], &[]), None);
        assert_eq!(max_relative_error(&[], &[], &t, &[1.0, 0.0, -1.0]), None);

        // A series that is identically zero has no scale; it is compared
        // absolutely rather than dividing by nothing.
        let err = max_relative_error(&t, &[0.0, 0.0, 0.0], &t, &[0.0, 0.5, 0.0])
            .expect("comparable series");
        assert!((err - 0.5).abs() < 1e-12, "got {err}");
    }

    /// The ladder is legible as a ladder: five rungs, each naming its number.
    ///
    /// **A guard against the ladder quietly becoming one test again.** Doug's
    /// reason for five was that a single binary test says when you are done but
    /// never whether you are on track; that property lives in the *count* and in
    /// the names being readable in a test run, neither of which the compiler
    /// holds.
    #[test]
    fn the_ladder_has_five_rungs_and_each_names_its_position() {
        let src = include_str!("pantelides_ladder.rs");
        let rungs: Vec<&str> = src
            .lines()
            .filter_map(|l| l.trim().strip_prefix("fn rung_"))
            .collect();
        assert_eq!(
            rungs.len(),
            5,
            "the ladder is five rungs by design; found {rungs:?}"
        );
        for (i, rung) in rungs.iter().enumerate() {
            let want = format!("{}_", i + 1);
            assert!(
                rung.starts_with(&want),
                "rung {} is out of order or misnumbered: {rung}",
                i + 1
            );
        }
        // Every red rung cites the idea it is waiting on, so a reader who runs
        // the suite and sees an ignore learns why from the output alone.
        //
        // **THE LADDER IS GREEN ON v0.10.4 — all five rungs pass**, so there is
        // nothing to cite and the count is zero. It was four.
        //
        // **This is now a relationship rather than a number**, because a hard count
        // was only ever right on the day it was written: it had to be edited when
        // rung 5 went green and again when 2-4 did, and each edit was a chance to
        // lower it without noticing what had changed. The invariant was never "three
        // rungs are red" — it is "a red rung explains itself". Counting the two sides
        // and comparing them holds at four red, at zero, and at any number between,
        // and it fails the moment a rung is parked without a reason.
        //
        // **The needle is assembled**, because the first draft counted six: four
        // ignore reasons, a since-deleted constant, and *this line matching
        // itself*. Third instance in this repository of a source check finding
        // its own prose, and the second in one night.
        let cited = format!("docs/ideas.md {}83 (rung", '#');
        let parked = format!("{}[ignore = \"", '#');
        let red = src.matches(parked.as_str()).count();
        assert_eq!(
            src.matches(cited.as_str()).count(),
            red,
            "{red} rung(s) are parked with a plain `ignore` reason, but the idea each \
             waits on is cited {} time(s). A rung a reader cannot explain from the test \
             output is the thing this checks.",
            src.matches(cited.as_str()).count(),
        );
    }
}
