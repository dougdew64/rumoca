use super::test_msl::*;
use super::*;
// `Mutex` — a mutual exclusion lock. Wrapping `WorkerState` in `Mutex`
// lets multiple test functions share it safely, but only one can access
// it at a time (the others block). This is how the tests run serially
// against a single MSL-loaded session.
//
// `OnceLock` — a thread-safe cell that can be written to exactly once.
// Used here for lazy one-time initialization of the shared worker.
// `OnceLock` is the thread-safe equivalent of `OnceCell` (or Python's
// `functools.lru_cache` with `maxsize=1` conceptually).

/// End-to-end: after resolving `RotationalInertia` against the MSL, the
/// component *types* (`type_def_id`) must resolve to their MSL classes.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn resolves_def_ids_against_msl() {
    let FromWorker::Compiled {
        def_index, stages, ..
    } = compile_test_model_shared("RotationalInertia")
    else {
        panic!("expected Compiled");
    };
    assert!(
        stages.resolve.value.is_some(),
        "resolve failed: {:?}",
        stages.resolve.note
    );
    assert!(!def_index.is_empty(), "no DefIds resolved");

    let names: Vec<&str> = def_index.values().map(|d| d.name.as_str()).collect();
    // The three declared component types resolved to their MSL classes.
    for expected in [
        "Mechanics.Rotational.Components.Inertia",
        "Mechanics.Rotational.Sources.Torque",
        "Blocks.Sources.Constant",
    ] {
        assert!(
            def_index
                .values()
                .any(|d| d.kind == DefKind::Class && d.name.ends_with(expected)),
            "{expected} not resolved as a class; got {names:?}"
        );
    }
}

/// Navigation: after compiling the test model, opening a class the model
/// points at (the MSL `Inertia`) returns its IR and its own DefId index.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn open_def_extracts_a_navigated_class() {
    let name = "Modelica.Mechanics.Rotational.Components.Inertia";
    let result = {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = Path::new(crate::manifest_path!("test-models", "RotationalInertia.mo"));
        w.compile(path, &|_: FromWorker| {}); // register the test model document
        let FromWorker::DefTree { result, .. } = w.open_def(name) else {
            panic!("expected DefTree");
        };
        result
    };
    let (value, def_index) = result.expect("Inertia class extracted");
    // It's a class body with a name matching Inertia.
    assert_eq!(value["name"]["text"], serde_json::json!("Inertia"));
    // Its own references resolved, so navigation can continue from here.
    assert!(
        !def_index.is_empty(),
        "navigated class has no resolved DefIds"
    );
}

/// The drivetrain test model compiles through the whole pipeline (it
/// crosses electrical → rotational → translational, so this exercises
/// connector expansion / flow-sum generation across domains).
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn drivetrain_compiles_through_flatten() {
    let FromWorker::Compiled { model, stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    assert_eq!(model.as_deref(), Some("Drivetrain"));
    assert!(
        stages.flatten.value.is_some(),
        "Drivetrain did not flatten: {:?}",
        stages.flatten.note
    );
}

/// The structural stage builds a matching + BLT report for an index-1 model.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn structural_report_for_rotational_inertia() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("RotationalInertia") else {
        panic!("expected Compiled");
    };
    let v = stages.structural.value.expect("structural report");
    assert!(
        v["matching"].as_array().is_some_and(|a| !a.is_empty()),
        "no matching"
    );
    assert!(
        v["blocks"].as_array().is_some_and(|a| !a.is_empty()),
        "no BLT blocks"
    );
    // A plain index-1 ODE sorts into scalar blocks only — no algebraic loop.
    assert_eq!(
        v["coupled_block_count"],
        serde_json::json!(0),
        "unexpected coupled block"
    );
}

/// The proportional-loop test model closes an algebraic feedback loop, so
/// structural analysis MUST report a coupled block (a simultaneous algebraic
/// SCC) — the case the BLT spy-plot draws as a box. This is the test model's
/// whole reason for existing, so guard it.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn proportional_loop_has_a_coupled_block() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("ProportionalLoop") else {
        panic!("expected Compiled");
    };
    let v = stages
        .structural
        .value
        .unwrap_or_else(|| panic!("no structural report: {:?}", stages.structural.note));
    let count = v["coupled_block_count"].as_u64().unwrap_or(0);
    assert!(
        count >= 1,
        "expected a coupled algebraic block, got {count}; blocks = {}",
        v["blocks"]
    );
    // The coupled block should carry a tearing report (iteration variable(s)).
    let coupled = v["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["kind"] == serde_json::json!("coupled"))
        .expect("a coupled block");
    assert!(
        coupled["size"].as_u64().unwrap_or(0) >= 2,
        "coupled block must be size >= 2"
    );
}

/// Compile a `test-models/<name>.mo` against the MSL and return its structural
/// report JSON — shared by the block-structure guards below.
fn structural_report_for(name: &str) -> serde_json::Value {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
        panic!("expected Compiled");
    };
    stages.structural.value.unwrap_or_else(|| {
        panic!(
            "no structural report for {name}: {:?}",
            stages.structural.note
        )
    })
}

fn block_kinds(v: &serde_json::Value) -> Vec<String> {
    v["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b["kind"].as_str().map(str::to_owned))
        .collect()
}

/// MixedLoop brackets an algebraic loop with scalar solves, so its BLT must
/// contain BOTH scalar and coupled blocks — the mixed spy-plot case.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn mixed_loop_has_scalar_and_coupled_blocks() {
    let v = structural_report_for("MixedLoop");
    assert_eq!(v["coupled_block_count"], serde_json::json!(1));
    let kinds = block_kinds(&v);
    assert!(
        kinds.iter().any(|k| k == "scalar") && kinds.iter().any(|k| k == "coupled"),
        "expected mixed scalar + coupled blocks, got {kinds:?}"
    );
}

/// TwoLoops chains two algebraic loops, so structural analysis must report
/// TWO coupled blocks (two orange boxes).
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn two_loops_has_two_coupled_blocks() {
    let v = structural_report_for("TwoLoops");
    assert_eq!(v["coupled_block_count"], serde_json::json!(2));
}

/// NonlinearLoop is structurally identical to ProportionalLoop (structure is
/// blind to the nonlinearity) — still one coupled block.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn nonlinear_loop_has_a_coupled_block() {
    let v = structural_report_for("NonlinearLoop");
    assert_eq!(v["coupled_block_count"], serde_json::json!(1));
}

/// **A capacitor across an ideal source is singular, and one Direct-lane demotion
/// of the capacitor's voltage sorts it — leaving no state at all.**
///
/// # Re-keyed to the real run, 2026-11-26
///
/// Until this date the test asserted a **Holonomic** rescue with the counts
/// unchanged (1 state, 13 algebraics, 14 equations before and after, plus one
/// manifold constraint). That was HRW running the reducer itself on the DAE before
/// solve lowering's simplifications. On the solve path, Simplify first merges 8
/// alias classes; on that system the **Direct** lane discovers 2 candidates, demotes
/// the capacitor's state on `v = p.v - n.v` (`TwoPin.mo:10`) in one round, and the
/// system sorts: **0 states, 14 algebraics** — which is what the simulation
/// integrates. *(It had been re-keyed once before, on 2026-11-04, from "nothing can
/// rescue it" to the holonomic rescue; both earlier claims described a run Rumoca's
/// simulation does not make.)*
///
/// Structural still reports singular with its error payload: the system the reducer
/// is handed *is* singular, which is the half of every version of this test that
/// survives.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn capacitor_loop_is_singular_and_one_direct_demotion_sorts_it() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("CapacitorLoop") else {
        panic!("expected Compiled");
    };
    assert!(
        stages.structural.note_is_error(),
        "expected singular Structural"
    );
    assert!(
        stages
            .structural
            .value
            .as_ref()
            .unwrap()
            .get("error")
            .is_some(),
        "singular Structural should carry error details"
    );
    let simplify = stages.simplify.value.as_ref().expect("Simplify ran");
    assert_eq!(
        simplify["alias_quotients"][0]["eliminated"], 8,
        "Simplify merges CapacitorLoop's alias classes first: {simplify}",
    );

    assert!(
        !stages.index_reduction.note_is_error(),
        "the reduction admits the system: {:?}",
        stages.index_reduction.note,
    );
    let v = stages
        .index_reduction
        .value
        .as_ref()
        .expect("an admitted reduction publishes its search");
    assert_eq!(v["outcome"]["kind"], "sorted", "{}", v["outcome"]);
    assert_eq!(v["rounds"], 1);
    assert_eq!(v["lanes"], serde_json::json!(["direct"]));

    let search = v["search"].as_array().expect("a search log");
    let selected: Vec<&serde_json::Value> =
        search.iter().filter(|r| r["kind"] == "selected").collect();
    assert_eq!(selected.len(), 1, "one selection sorted it: {selected:?}");
    assert_eq!(selected[0]["lane"], "direct");
    assert_eq!(
        selected[0]["identity"]["declared_at"]["excerpt"], "v = p.v - n.v",
        "the demotion is on the capacitor's voltage definition: {}",
        selected[0],
    );
    assert!(
        selected[0]["residue_after"].is_null(),
        "a selection that sorts the system has no residue after \u{2014} null, not 0",
    );

    // One state in, none out: the capacitor's voltage is fixed by the source.
    assert_eq!(v["before"]["n_states"], 1);
    assert_eq!(v["after"]["n_states"], 0);
    assert_eq!(v["integrated"], serde_json::json!([]));
}

/// **RcCircuit's initialization plan is empty: its only initial value is a guess.**
///
/// RcCircuit declares `C.v(start = 0)` without `fixed = true` and has no `initial
/// equation`, so Rumoca's lowered plan has no row to solve and no given state.
/// `rumoca-phase-solve`'s `initial_projection` says what happens then: *"a free
/// state without a determining equation retains its start guess"*.
///
/// # Re-keyed 2026-11-26
///
/// It asserted HRW's own `determinacy` count (`only_guessed: ["C.v"]`, `checks: 0`),
/// computed over the reducer's pins — a count that never read `initial equation`
/// sections and so called `OverInitRc`'s `C.v` "only guessed" too. The tab now shows
/// the plan Rumoca lowered. The test's oldest point survives: a well-posed
/// initialization must not be reported as over-determined (`ideas.md` #6) — here,
/// no surplus-check row.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn rc_circuits_only_initial_value_is_a_guess() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("RcCircuit") else {
        panic!("expected Compiled");
    };
    let v = stages
        .initialization
        .value
        .unwrap_or_else(|| panic!("no initialization IR: {:?}", stages.initialization.note));
    assert_eq!(
        v["rows"],
        serde_json::json!([]),
        "no row: nothing to solve, and no surplus check: {v}"
    );
    assert_eq!(v["unknowns"], serde_json::json!([]), "{v}");
    assert_eq!(
        v["given_states"],
        serde_json::json!([]),
        "no `fixed = true`: {v}"
    );
}

/// **`ideas.md` #6 on v0.10.0: the over-determination is answered with numbers
/// at the initialization instant, not pre-judged by the pane.**
///
/// Restored 2026-11-03, and the claim **moved** rather than being re-keyed.
/// `OverInitRc` states the capacitor voltage twice (`C.v = 0` and
/// `der(C.v) = 0`). The old Initialization stage computed a surplus count and
/// reported `verdict: "over-determined"` with a red note; 0.10.0's preparation
/// does no such arithmetic. A surplus stated value becomes a `Check` — a
/// residual kept so that *"the initialization instant answers it with numbers
/// instead of this phase guessing"*, in `initial_pins`' own words.
///
/// **That is the better design and it is why this test looks inverted.** The
/// old verdict was a structural guess that a model might still satisfy
/// numerically; the new answer is a measurement. So the stage must *not* flag
/// it, and the simulation must refuse it — naming the row and the rule.
///
/// Asserting only the simulation failure would be weaker: a model that failed
/// to compile at all would also fail to simulate. The first half pins that
/// preparation admitted the system, so the refusal below is about the numbers.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn over_init_rc_is_answered_at_the_initialization_instant() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("OverInitRc") else {
        panic!("expected Compiled");
    };
    let init = &stages.initialization;
    assert_eq!(
        init.outcome,
        Outcome::Ok,
        "preparation admits this system \u{2014} the over-determination is not a \
         structural refusal, and a stage reporting one here would be claiming the \
         pipeline stopped at a stage it ran past: {:?}",
        init.note,
    );
    assert!(
        init.value.is_some(),
        "and it publishes its pins like any admitted system",
    );

    // `SimData` has no `Debug`, so the error is unwrapped by hand.
    let Err(refusal) = simulate_file(
        Path::new(crate::manifest_path!("test-models", "OverInitRc.mo")),
        "OverInitRc",
        1.0,
        msl_roots(),
    ) else {
        panic!("an over-determined initialization cannot be satisfied");
    };

    assert!(
        refusal.contains("surplus-check"),
        "the refusal must name the surplus check, which is the mechanism that \
         makes this a measurement rather than a guess: {refusal}",
    );
    assert!(
        refusal.contains("8.6"),
        "and cite the rule it violates, so a reader can look it up: {refusal}",
    );
}

/// HRW can RUN a model, not just inspect it. Lower
/// `SingleInertia`'s DAE to a `SolveModel` and simulate it, checking the
/// trajectory is produced AND numerically right: constant torque tau=1 with
/// J=1 gives der(w)=1, so w(t)=t and w(2) is ~2.
#[test]
fn single_inertia_simulates_to_a_correct_trajectory() {
    let report = {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = Path::new(crate::manifest_path!("test-models", "SingleInertia.mo"));
        let src = std::fs::read_to_string(path).unwrap();
        let uri = path.to_string_lossy().to_string();
        w.session.update_document(&uri, &src);
        let q = w.session.qualify_model_name(&uri, "SingleInertia");
        w.session.compile_model_strict_reachable_with_recovery(&q)
    };
    let cr = match report.requested_result.as_ref() {
        Some(PhaseResult::Success(cr)) => cr,
        _ => panic!("expected Success for SingleInertia"),
    };
    // **Lowering is still exercised, separately from simulating.** 0.10.0's
    // `simulate_with_diagnostics` takes the `Dae` and lowers internally, so
    // the two-step is gone — but dropping the explicit `lower_solve_problem`
    // call would quietly stop testing that lowering succeeds at all, since a
    // simulate failure cannot say which half failed.
    rumoca_phase_solve::lower_solve_problem(&cr.dae).expect("lower DAE -> solve problem");
    let opts = rumoca_sim::SimOptions {
        t_end: 2.0,
        ..Default::default()
    };
    let result = rumoca_sim::simulate_with_diagnostics(&cr.dae, &opts).expect("simulate");

    assert!(
        result.times.last().copied().unwrap_or(0.0) >= 1.99,
        "should integrate to t_end"
    );
    let w_idx = result
        .names
        .iter()
        .position(|n| n == "w")
        .expect("w in outputs");
    assert_eq!(
        result.data[w_idx].len(),
        result.times.len(),
        "trajectory length = time points"
    );
    let w_final = *result.data[w_idx].last().unwrap();
    assert!(
        (w_final - 2.0).abs() < 0.05,
        "w(2) should be ~2.0 (constant torque), got {w_final}"
    );
}

/// **RESTORED 2026-11-04 — v0.10.0 fixed the defect and this had been switched off since.**
///
/// It passes: `C.v(0)` is 0 and `C.v(2)` reaches 5 with `tau = RC = 0.1 s`, against the
/// closed form rather than against "the series moved".
///
/// **The ignore outlived the defect by a day.** It was `#[ignore]`d on 2026-09-04 for an
/// open initialization defect, the rebase fixed that defect, and nothing re-checked it —
/// it was not on `worker::AWAITING_REMODEL`, so neither roster test could see it. **Doug
/// found it by asking what the rebase had cost.**
///
/// The account below predicted *"when this passes, 13 of 18 frozen test models are expected
/// to come back to life with it, and that is the signal to re-measure the corpus rather
/// than trust this single assertion."* The corpus was re-measured the same day: **18 of
/// 28 test models simulate and 13 of the 14 with states have moving states**, the one
/// frozen survivor being `CapacitorLoop`, where a capacitor pinned across an ideal source
/// correctly carries no current. The prediction held.
///
/// *Everything from here down is the 2026-09-04 account, kept as written.*
///
/// **ACCEPTANCE TEST FOR AN OPEN DEFECT — `#[ignore]`d because it FAILED on 0.9.20.**
///
/// `RcCircuit` must charge its capacitor. It does not: Rumoca reports `C.v = 5`
/// constant from `t = 0`, the DC steady state, where the analytic answer is
/// `5(1 - e^{-t/RC})` with `RC = 0.1 s`. **System Modeler 15.0 produces the analytic
/// curve to seven figures** — the adjudication is in
/// [`docs/upstream-issues.md`](../../docs/upstream-issues.md).
///
/// # The defect, located
///
/// `BuiltinFunction::Der` lowers to the literal `0.0`
/// (`rumoca-phase-solve/src/lower/scalar_ops.rs`), so the initialization residual for
/// `C.i = C * der(C.v)` disassembles to `C.i - (C.C * 0.0)` — that is, `C.i = 0`. Zero
/// current forces `R.v = 0`, hence `C.p.v = 5`, hence `C.v = 5`. The state is one of the
/// initialization system's unknowns and nothing pins it to `start`, so its start value is
/// only a Newton guess.
///
/// **It is not one line to fix**, which is why this test is `#[ignore]`d rather than
/// accompanied by a repair. A correct initialization needs the derivative to be an
/// unknown, and `ScalarSlot` has no derivative variant — unknowns must live in `Y`. The
/// tractable alternative is the formulation `rumoca-phase-structural/src/ic_plan.rs`
/// already documents at its line 116, *"states are known"*: hold each state at its start
/// value and drop the one equation per state that determines a derivative. Measured
/// across the notebook, `algebraics == continuous_equations - states` holds for **19 of
/// 19** test models, so that formulation is square everywhere — but it changes what every
/// simulation pane claims, so it is Doug's call and not a session's.
///
/// # Why `RcCircuit` and not the test model that started this
///
/// Doug asked for a test model that plots well. The answer turned out to be that this one
/// already should. Four components, no attribute set anywhere, and the first model in
/// every Modelica introduction — so when this passes, 13 of 18 frozen test models are
/// expected to come back to life with it, and *that* is the signal to re-measure the
/// corpus rather than trust this single assertion.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn rc_circuit_charges_its_capacitor() {
    // **`simulate_file`, not the shared worker.** The first draft of this test
    // compiled through `shared_worker()` with the *cached* compile entry point and got a
    // different failure — a BDF stall at `t = 0.014` rather than the frozen trajectory —
    // which would have gone into the bug report as a second symptom it is not.
    // `simulate_file` builds a fresh `WorkerState`, which is the condition
    // `gen_trace` and the running app both use, and its result matches the committed
    // notebook byte for byte.
    let result = crate::worker::simulate_file(
        Path::new(crate::manifest_path!("test-models", "RcCircuit.mo")),
        "RcCircuit",
        // **2.0, the corpus baseline, and the horizon is load-bearing.** At `t_end = 1.0`
        // — the value the test model's own `experiment` annotation asks for — this model
        // does not merely freeze, it *fails*: `"BDF step: Step size is too small at time
        // = 0.014"`. Measured, not explained, and recorded in `docs/upstream-issues.md`
        // as a separate observation rather than folded into the frozen-trajectory report,
        // because one symptom per claim is what keeps a bug report checkable.
        2.0,
        super::test_msl::msl_roots(),
    )
    .expect("simulate RcCircuit");

    let idx = result
        .names
        .iter()
        .position(|n| n == "C.v")
        .expect("C.v in outputs");
    let series = &result.data[idx];
    let first = *series.first().expect("at least one sample");
    let last = *series.last().expect("at least one sample");

    // The declared start is MSL's default of 0, so the capacitor begins discharged.
    assert!(
        first.abs() < 1e-6,
        "C.v(0) must be the declared start of 0, got {first}"
    );
    // tau = RC = 100 * 1e-3 = 0.1 s, so well before t = 2 s it has reached 5.
    assert!(
        (last - 5.0).abs() < 1e-3,
        "C.v(2) must approach the 5 V source, got {last}"
    );
    // The non-vacuity guard: a flat trajectory at 5 would satisfy the second assertion
    // on its own, and that is exactly the defect's signature.
    let swing = series.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - series.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(
        swing > 4.9,
        "the capacitor must actually charge across the run, swing was {swing}"
    );
}

/// The stiff bench actuator (a DC motor spinning up an inertial
/// load) simulates — the Auto solver (BDF) copes with the ~1000x separation
/// between the fast winding (L/R ~ 1e-4 s) and the slow rotor (J = 0.05). The
/// current is driven high and the load spins up.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn bench_actuator_simulates_stiff_spinup() {
    let d = {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = Path::new(crate::manifest_path!("test-models", "BenchActuator.mo"));
        w.simulate(
            CompileTarget::File(path, None),
            "BenchActuator",
            0.5,
            // No override: this test is about the trajectory, not the tolerance source.
            None,
            &|_: FromWorker| {},
        )
    }
    .expect("simulate BenchActuator");
    let get = |name: &str| -> f64 {
        let i = d
            .names
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("{name} in outputs"));
        *d.data[i].last().unwrap()
    };
    assert!(get("L.i") > 5.0, "winding current should be driven high");
    assert!(get("load.w") > 1.0, "the load should spin up");
    // Smooth trajectories: BenchActuator has a bare zero-crossing but no
    // discrete update, so the plot must never break its (coarsely sampled,
    // steep) current spike into false discontinuities.
    assert!(
        !d.has_discontinuities,
        "BenchActuator has no discrete updates — all trajectories continuous"
    );
}

/// **A plot breaks only where Rumoca published an event's two sides**: between an
/// `EventLeft` row and the `Settled` row after it, and nowhere else. A `Settled` row with
/// no left row before it (row 0's initialization, or an event whose left row was
/// replaced) starts no new line, and missing or mismatched roles draw one line.
#[test]
fn event_segments_break_between_an_events_two_sides() {
    use MeTraceRole::{EventLeft, Initialization, Nominal, Settled};
    let roles = [
        Initialization,
        Nominal,
        EventLeft,
        Settled,
        Nominal,
        Settled,
        Nominal,
        EventLeft,
        Settled,
    ];
    assert_eq!(
        event_segments(Some(&roles), roles.len()),
        vec![0..3, 3..8, 8..9],
        "a new line starts at each Settled row whose row before is EventLeft"
    );
    assert_eq!(
        event_segments(None, 5),
        std::iter::once(0..5).collect::<Vec<_>>(),
        "no roles: one line"
    );
    assert_eq!(
        event_segments(Some(&roles), roles.len() + 1),
        std::iter::once(0..10).collect::<Vec<_>>(),
        "roles that do not describe these rows break nothing"
    );
    assert_eq!(
        event_segments(Some(&[]), 0),
        std::iter::once(0..0).collect::<Vec<_>>()
    );
}

/// End-to-end: BouncingBall's run carries Rumoca's row roles, and the lines they break
/// are where `v` flips sign at a bounce, while `h` meets itself across every break.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn bouncing_ball_velocity_plots_as_discontinuous() {
    let data = {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = Path::new(crate::manifest_path!("test-models", "BouncingBall.mo"));
        w.simulate(
            CompileTarget::File(path, None),
            "BouncingBall",
            3.0,
            None,
            &|_: FromWorker| {},
        )
    }
    .expect("simulate BouncingBall");
    assert!(
        data.has_discontinuities,
        "BouncingBall reinits v at each bounce"
    );
    let v = &data.data[data.names.iter().position(|n| n == "v").expect("v")];
    let h = &data.data[data.names.iter().position(|n| n == "h").expect("h")];
    let roles = data
        .trace_roles
        .as_deref()
        .expect("Rumoca reported row roles");
    assert_eq!(roles.len(), data.times.len(), "one role per row");
    let segments = event_segments(Some(roles), data.times.len());
    let breaks: Vec<usize> = segments.iter().skip(1).map(|s| s.start).collect();
    let flips = breaks
        .iter()
        .filter(|&&i| v[i - 1] < 0.0 && v[i] > 0.0)
        .count();
    assert!(flips >= 1, "a bounce within 3 s flips v across a break");
    for &i in &breaks {
        assert!(
            (h[i] - h[i - 1]).abs() < 1e-9,
            "h is continuous across the break at row {i}: {} -> {}",
            h[i - 1],
            h[i]
        );
    }
}

/// The worker's `simulate` path (compile → lower → integrate) runs a
/// hybrid model — BouncingBall — and returns trajectories. Exercises event
/// handling in the solver (the ball must stay ~above the floor).
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn worker_simulate_runs_bouncing_ball() {
    let data = {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = Path::new(crate::manifest_path!("test-models", "BouncingBall.mo"));
        w.simulate(
            CompileTarget::File(path, None),
            "BouncingBall",
            3.0,
            None,
            &|_: FromWorker| {},
        )
    }
    .expect("simulate BouncingBall");
    assert!(!data.times.is_empty(), "should produce a trajectory");
    let h_idx = data
        .names
        .iter()
        .position(|n| n == "h")
        .expect("h in outputs");
    assert!(
        data.data[h_idx].iter().all(|&h| h > -0.5),
        "the ball should stay ~above the floor (events reflect it)"
    );
}

/// The Solve-lowering stage (phase 8) lowers the DAE to a `SolveModel`
/// (the solvable form the simulator consumes) and renders it.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn single_inertia_lowers_to_a_solve_model() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("SingleInertia") else {
        panic!("expected Compiled");
    };
    let v = stages.solve_lowering.value.expect("SolveModel IR");

    // **Rewritten 2026-11-03 to stop being a duplicate.** It asserted the same two
    // field names as `solve_lowering_ir_has_expected_fields`, on the same test model —
    // so the v0.10.0 rename broke both in the same way and neither said anything the
    // other did not. That test now covers the shape; this one covers the *content*
    // its name claims: SingleInertia, lowered.
    //
    // `phi` and `w` are its two states and must land in `Y` at distinct indices;
    // `J` and `tau` are parameters and must land in `P`. **That is the whole point
    // of a layout** — a state and a parameter are read from different arrays at
    // runtime, and a lowering that put them in the same one would still produce a
    // well-formed `bindings` map.
    let bindings = v["layout"]["bindings"]
        .as_object()
        .expect("layout.bindings is a map of variable name to slot");

    let slot = |name: &str| -> (&'static str, u64) {
        let b = bindings
            .get(name)
            .unwrap_or_else(|| panic!("SingleInertia binds `{name}`; got {bindings:?}"));
        for array in ["Y", "P"] {
            if let Some(index) = b.get(array).and_then(|s| s["index"].as_u64()) {
                return (if array == "Y" { "Y" } else { "P" }, index);
            }
        }
        panic!("`{name}` is in neither Y nor P: {b:?}");
    };

    let (phi_arr, phi_i) = slot("phi");
    let (w_arr, w_i) = slot("w");
    assert_eq!(
        phi_arr, "Y",
        "phi is a state, so it lives in the state vector"
    );
    assert_eq!(w_arr, "Y", "w is a state too");
    assert_ne!(
        phi_i, w_i,
        "two states cannot share a slot \u{2014} they would alias at runtime",
    );
    assert_eq!(slot("J").0, "P", "J is a parameter, not a state");
    assert_eq!(slot("tau").0, "P", "tau is a parameter, not a state");
    assert_eq!(
        v["layout"]["y_scalars"].as_u64(),
        Some(2),
        "SingleInertia has exactly two states, so the state vector is length 2",
    );
}

/// BouncingBall is a hybrid model — the Events stage reports its condition
/// (`h <= 0`), the root Rumoca monitors, and the `reinit` as an event action. A
/// smooth model (SingleInertia) reports none of it.
///
/// **Re-keyed 2026-11-03**, when Events left `worker::AWAITING_REMODEL`. The old
/// body asserted `discrete_updates.real_updates_f_z` was non-empty; on 0.10.0 a
/// reinitialization is an `EventActionOperation::Reinitialize`, so the claim
/// moved to `event_actions`. **The contrast it tests did not change** — only
/// where Rumoca keeps the answer.
#[test]
fn bouncing_ball_has_events_smooth_model_has_none() {
    let total_events = |v: &serde_json::Value| -> u64 {
        v["summary"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(_, x)| x.as_u64())
            .sum()
    };
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("BouncingBall") else {
        panic!("expected Compiled");
    };
    let v = stages.events.value.expect("events IR");
    assert!(
        total_events(&v) >= 1,
        "BouncingBall should have hybrid structure: {v:#?}",
    );

    // **The reinitialization, by its operation rather than by a count.**
    // `dae_counts::has_discontinuities` once counted any event action and
    // `bench_actuator_simulates_stiff_spinup` rejected it: BenchActuator has one
    // event action too, and it is an `assert`. So a bare `event_actions >= 1`
    // here would pass on a model that never moves a trajectory.
    let actions = v["event_actions"].as_array().expect("event_actions array");
    let reinit = actions
        .iter()
        .find(|a| a["kind"] == "reinitialize")
        .unwrap_or_else(|| panic!("the `reinit(v, -e*pre(v))` must appear: {actions:#?}"));
    assert_eq!(
        reinit["trigger"], "h <= 0",
        "and it is triggered by the contact relation, not by something that \
         merely renders: {reinit:#?}",
    );

    let FromWorker::Compiled {
        stages: smooth_stages,
        ..
    } = compile_test_model_shared("SingleInertia")
    else {
        panic!("expected Compiled");
    };
    assert_eq!(
        total_events(&smooth_stages.events.value.expect("events IR")),
        0,
        "SingleInertia is smooth"
    );
}

/// The parked hand-built PlanarMechanics library (the four-bar-linkage
/// prerequisite, deferred until Rumoca's Rust-path reduction handles nonlinear
/// holonomic constraints — see DECISIONS.md) still parses as a source root, so
/// it doesn't bit-rot while deferred.
#[test]
fn planar_mechanics_library_parses() {
    let roots = vec![PathBuf::from(crate::manifest_path!(
        "lib",
        "PlanarMechanics.mo"
    ))];
    let mut state = WorkerState::new();
    let loaded = state
        .load_libraries(roots)
        .expect("planar mechanics library should parse");
    assert!(loaded >= 1, "expected the planar mechanics library to load");
}

/// Asking [`parsed_source_root`] twice returns **the same documents** both times.
///
/// This covers the real wiring — the fingerprint, the parser and the memo
/// composed as `load_libraries` calls them — on a small library rather than the
/// MSL, so it runs in the fast suite.
///
/// **What it deliberately does NOT check, measured rather than assumed:** it
/// cannot tell a memo hit from a re-parse. Both perturbations used to verify
/// this file's memo (ignore the fingerprint; never store) leave this test
/// **green**, because either way the documents come back equal. The claim that
/// the memo actually memoises, and honours a changed fingerprint, belongs to
/// [`a_changed_fingerprint_defeats_the_memo`], which counts parses.
#[test]
fn a_memoised_source_root_parse_returns_the_same_documents() {
    let root = PathBuf::from(crate::manifest_path!("lib", "PlanarMechanics.mo"));
    let (first, _) = parsed_source_root(&root).expect("first parse");
    let (second, how) = parsed_source_root(&root).expect("memoised parse");
    // Parse's Summary says so: the second call ran nothing (`LibraryLoad::Memo`).
    assert_eq!(how, crate::parse_view::LibraryLoad::Memo);

    assert!(
        !first.is_empty(),
        "the library parsed to no documents at all"
    );
    assert_eq!(
        first.len(),
        second.len(),
        "the memo returned a different number of documents",
    );
    let uris = |docs: &[(String, StoredDefinition)]| {
        docs.iter().map(|(uri, _)| uri.clone()).collect::<Vec<_>>()
    };
    assert_eq!(uris(&first), uris(&second), "the memo returned other files");
    // The documents themselves, not just their names: a memo that handed back
    // an empty or truncated AST would pass every assertion above.
    assert_eq!(
        serde_json::to_string(&first).expect("serialize first parse"),
        serde_json::to_string(&second).expect("serialize memoised parse"),
        "the memo returned documents that differ from the parse",
    );
}

/// **The session holds the current model's compile unit and nothing left over.**
///
/// `register_file` drops the previous opened file and its siblings before
/// registering the next, so the shared test session does not fill up with every
/// folder the suite has touched. Two doc comments claimed the opposite until
/// 2026-08-21, and nothing could notice, because the claim was prose. Since
/// 2026-12-22 an opened file brings its folder (Rumoca's compile unit), so the claim is
/// "this folder's files, and no other folder's", checked against the session itself.
///
/// **Uses a bare `WorkerState` with no libraries loaded**, so it is cheap: the
/// property is about document bookkeeping and needs no MSL.
#[test]
fn the_session_holds_only_the_current_compile_unit() {
    let mut w = WorkerState::new();
    let test_models = PathBuf::from(crate::manifest_path!("test-models"));
    let other = std::env::temp_dir().join(format!("hrw-unit-switch-{}", std::process::id()));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(
        other.join("Lone.mo"),
        "model Lone Real x(start = 1); equation der(x) = -x; end Lone;",
    )
    .unwrap();
    let folder_mo_count = std::fs::read_dir(&test_models)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .is_ok_and(|e| e.path().extension().is_some_and(|x| x == "mo"))
        })
        .count();
    // The session's own list, owned so the next compile may borrow the worker.
    let held_uris = |w: &WorkerState| -> Vec<String> {
        w.session
            .document_uris()
            .into_iter()
            .map(ToOwned::to_owned)
            .collect()
    };
    let in_folder = |uris: &[String], folder: &Path| {
        let folder = folder.canonicalize().unwrap();
        uris.iter()
            .filter(|u| {
                Path::new(u.as_str())
                    .canonicalize()
                    .is_ok_and(|p| p.starts_with(&folder))
            })
            .count()
    };

    // Two MSL-free test models, then another folder, then back.
    for name in ["SingleInertia", "BouncingBall"] {
        let _ = w.compile(&test_models.join(format!("{name}.mo")), &|_: FromWorker| {});
        let held = held_uris(&w);
        assert_eq!(
            in_folder(&held, &test_models),
            folder_mo_count,
            "after {name} the session should hold the test models folder's {folder_mo_count} files: {held:?}"
        );
        assert!(
            held.iter().any(|u| u.ends_with(&format!("{name}.mo"))),
            "compiling {name} did not register it: {held:?}"
        );
    }
    let _ = w.compile(&other.join("Lone.mo"), &|_: FromWorker| {});
    let held = held_uris(&w);
    assert_eq!(
        in_folder(&held, &test_models),
        0,
        "the test models folder outlived the switch to another folder: {held:?}"
    );
    assert_eq!(in_folder(&held, &other), 1, "{held:?}");
    let _ = w.compile(&test_models.join("BouncingBall.mo"), &|_: FromWorker| {});
    assert_eq!(
        in_folder(&held_uris(&w), &other),
        0,
        "the other folder outlived the switch back"
    );
    let _ = std::fs::remove_dir_all(&other);
}

/// **A model whose library sits beside it compiles, as it does under `rumoca`.**
///
/// HCF's `Day.mo` is built from `Rbmk.mo` in the same folder. `rumoca compile
/// Day.mo` loads the folder (`collect_compile_unit_source_files`) and succeeds;
/// HRW registered the one file and stopped at Resolve, until 2026-12-22. This is
/// that shape at its smallest: a package in one file, a model using it in another.
#[test]
fn a_library_beside_the_model_resolves() {
    let dir = std::env::temp_dir().join(format!("hrw-unit-sibling-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Parts.mo"),
        "package Parts\n  model Decay\n    parameter Real k = 2;\n    Real x(start = 1);\n  \
         equation\n    der(x) = -k * x;\n  end Decay;\nend Parts;\n",
    )
    .unwrap();
    let top = dir.join("Top.mo");
    std::fs::write(&top, "model Top\n  Parts.Decay d;\nend Top;\n").unwrap();

    let mut w = WorkerState::new();
    let FromWorker::Compiled { stages, .. } = w.compile(&top, &|_: FromWorker| {}) else {
        panic!("expected Compiled");
    };
    assert!(
        stages.resolve.value.is_some(),
        "Resolve failed with the library beside the model: {:?}",
        stages.resolve.note
    );
    assert!(
        stages.dae.value.is_some(),
        "no DAE with the library beside the model: {:?}",
        stages.dae.note
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **Parse's Summary reads what the real registration did** (`crate::parse_view`).
///
/// The first compile parses both files of the unit; the second hands the session the
/// same text for the neighbour, which `update_document` keeps without parsing, while
/// the opened file is removed first and always parsed. Both facts come from the
/// session's revision, so this proves the reading on the compile that simulates.
#[test]
fn parse_facts_say_which_files_were_parsed_on_this_compile() {
    let dir = std::env::temp_dir().join(format!("hrw-parse-facts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Parts.mo"),
        "package Parts\n  model Decay\n    parameter Real k = 2;\n    Real x(start = 1);\n  \
         equation\n    der(x) = -k * x;\n  end Decay;\nend Parts;\n",
    )
    .unwrap();
    let top = dir.join("Top.mo");
    std::fs::write(&top, "model Top\n  Parts.Decay d;\nend Top;\n").unwrap();

    let mut w = WorkerState::new();
    let facts = |w: &mut WorkerState| {
        let FromWorker::Compiled { parse_facts, .. } = w.compile(&top, &|_: FromWorker| {}) else {
            panic!("expected Compiled");
        };
        parse_facts.expect("a compile carries Parse's facts")
    };
    let first = facts(&mut w);
    assert_eq!(first.files.len(), 2, "{first:?}");
    assert!(first.files[0].opened && first.files[0].path.ends_with("Top.mo"));
    assert!(first.files.iter().all(|f| f.parsed_now), "{first:?}");
    let parts = &first.files[1];
    assert_eq!(parts.counts.equations, 1);
    assert_eq!(parts.counts.classes, 2);
    assert_eq!(first.files[0].type_names, vec!["Parts.Decay"]);
    assert_eq!(parts.lines, 8);
    assert!(!parts.expanded && parts.errors == 0);

    // **Each file carries what the parser did with it on this compile** (the capture
    // scope around registration's own `update_document`): its tokens are its text,
    // exactly, and its rules begin at the grammar's start.
    let trace = first.files[0]
        .trace
        .as_ref()
        .expect("a trace of the real parse");
    let joined: String = trace.tokens.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(joined, "model Top\n  Parts.Decay d;\nend Top;\n");
    assert!(trace.succeeded);
    assert_eq!(trace.rules[1].rule, "stored_definition");
    assert!(first.files[1].trace.is_some(), "the neighbour's too");

    let second = facts(&mut w);
    assert!(
        second.files[0].parsed_now,
        "the opened file is always parsed"
    );
    assert!(
        !second.files[1].parsed_now,
        "the neighbour's unchanged text was kept: {second:?}"
    );
    // A kept file shows the parse that made the tree the session kept.
    assert_eq!(second.files[1].trace, first.files[1].trace);
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A root condition written in a neighbour file is named, with that file's name.**
///
/// Solve lowering's span for a root names its file by source id, and a condition inside a
/// class from the folder's other file carries that file's id. Until 2026-12-23 only the
/// model's own file was searched, so `Night`'s `h >= h_fail`, written in `Rbmk.mo`, showed
/// as a bare `root 0`. The run now carries the unit's files as it compiled them
/// (`SimData::unit_sources`), and this runs the real compile and simulation to prove a
/// condition from each file is named from its own.
#[test]
fn a_root_written_in_a_neighbour_is_named_from_that_file() {
    let dir = std::env::temp_dir().join(format!("hrw-unit-roots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Parts.mo"),
        "package Parts\n  model Ball\n    Real h(start = 1);\n    Real v(start = 0);\n  \
         equation\n    der(h) = v;\n    der(v) = -9.81;\n    when h <= 0 then\n      \
         reinit(v, -0.5 * pre(v));\n    end when;\n  end Ball;\nend Parts;\n",
    )
    .unwrap();
    let top = dir.join("Top.mo");
    std::fs::write(
        &top,
        "model Top\n  Parts.Ball b;\n  Boolean high = b.h > 0.5;\nend Top;\n",
    )
    .unwrap();

    let mut w = WorkerState::new();
    let FromWorker::Compiled { stages, .. } = w.compile(&top, &|_: FromWorker| {}) else {
        panic!("expected Compiled");
    };
    let run = w
        .simulate(
            CompileTarget::File(&top, None),
            "Top",
            1.0,
            None,
            &|_: FromWorker| {},
        )
        .expect("the ball falls and bounces");
    let files: Vec<&str> = run
        .unit_sources
        .iter()
        .map(|(uri, _)| uri.rsplit('/').next().unwrap_or(uri))
        .collect();
    assert_eq!(files, ["Top.mo", "Parts.mo"], "the model's own file first");
    let roots = crate::simulation_view::root_sources(
        stages.solve_lowering.value.as_ref(),
        &run.unit_sources,
    );
    let named: Vec<(Option<&str>, &str)> = roots
        .iter()
        .flatten()
        .map(|root| (root.file.as_deref(), root.text.as_str()))
        .collect();
    assert!(
        named.contains(&(Some("Parts.mo"), "h <= 0")),
        "the neighbour's condition: {named:?}"
    );
    assert!(
        named.contains(&(None, "b.h > 0.5")),
        "the model's own: {named:?}"
    );
    // A second run of the same text prepares afresh (the first took the compile's
    // runtime) and lowers the same roots, so they are still named.
    let again = w
        .simulate(
            CompileTarget::File(&top, None),
            "Top",
            1.5,
            None,
            &|_: FromWorker| {},
        )
        .expect("the ball falls again");
    assert_eq!(again.unit_sources.len(), 2);
    // Must-fire: a run of an edited text is not what the stage tabs' record describes,
    // so none of its roots are named from it (sweep, 2026-12-23).
    std::fs::write(
        &top,
        "model Top\n  Parts.Ball b;\n  Boolean high = b.h > 0.25;\nend Top;\n",
    )
    .unwrap();
    let edited = w
        .simulate(
            CompileTarget::File(&top, None),
            "Top",
            1.0,
            None,
            &|_: FromWorker| {},
        )
        .expect("the edited ball falls");
    assert!(edited.unit_sources.is_empty(), "{:?}", edited.unit_sources);
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A broken neighbour's error is filed as the neighbour's, never as a library's.**
///
/// Rumoca resolves the whole compile unit, so a model that fails Resolve also gets
/// the errors of a broken file beside it. `test-models/` holds two such files on
/// purpose (`UndefinedRef`, `MissingComponentClass`), and on 2026-12-22 each began
/// reporting the other's error under `library_errors`, whose note says LIBRARY.
#[test]
fn a_neighbours_error_is_not_reported_as_a_librarys() {
    let dir = std::env::temp_dir().join(format!("hrw-unit-errors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mine = dir.join("Mine.mo");
    std::fs::write(
        &mine,
        "model Mine\n  Real y;\nequation\n  y = missingGain * time;\nend Mine;\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Theirs.mo"),
        "model Theirs\n  NoSuchBlock b;\nend Theirs;\n",
    )
    .unwrap();

    let mut w = WorkerState::new();
    let FromWorker::Compiled { stages, .. } = w.compile(&mine, &|_: FromWorker| {}) else {
        panic!("expected Compiled");
    };
    let diagnostics =
        &stages.resolve.value.as_ref().expect("a structured payload")["error"]["diagnostics"];
    let text = |bucket: &str| diagnostics[bucket].to_string();
    assert!(
        text("errors").contains("missingGain"),
        "the model's own error is missing: {diagnostics}"
    );
    assert!(
        text("unit_errors").contains("NoSuchBlock"),
        "the neighbour's error is not under unit_errors: {diagnostics}"
    );
    assert!(
        !text("library_errors").contains("NoSuchBlock"),
        "the neighbour's error is reported as a library's: {diagnostics}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A file inside a loaded library takes no siblings**, because the session
/// already holds the library: loading its folder again as loose documents would
/// hold every file twice. The compiler makes the same exception for a file a
/// source root serves (`loaded_source_root_document_uri`). Asked of the session,
/// not of HRW's tracker.
#[test]
fn a_file_inside_a_loaded_library_brings_no_siblings() {
    let root = std::env::temp_dir().join(format!("hrw-unit-library-{}", std::process::id()));
    let lib = root.join("Lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("package.mo"), "package Lib\nend Lib;\n").unwrap();
    std::fs::write(
        lib.join("A.mo"),
        "within Lib;\nmodel A\n  Real x(start = 1);\nequation\n  der(x) = -x;\nend A;\n",
    )
    .unwrap();
    std::fs::write(
        lib.join("B.mo"),
        "within Lib;\nmodel B\n  Real y(start = 1);\nequation\n  der(y) = -y;\nend B;\n",
    )
    .unwrap();

    let mut w = WorkerState::new();
    w.load_libraries(vec![root.clone()]).unwrap();
    let before = w.session.document_uris().len();
    let _ = w.compile(&lib.join("A.mo"), &|_: FromWorker| {});
    let after = w.session.document_uris().len();
    assert!(
        after <= before + 1,
        "compiling a library file added {} documents, not at most itself",
        after - before
    );
    // Non-vacuity: outside a library the same folder would bring its siblings.
    assert_eq!(
        WorkerState::new()
            .compile_unit_siblings(&lib.join("A.mo"))
            .len(),
        2,
        "the folder should be a compile unit of three files outside a library"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// **A changed fingerprint must defeat the memo — the must-fire half.**
///
/// The memo's entire safety argument is that it serves a stored value *only*
/// when the fingerprint matches. A test that always asks for the same bytes
/// would pass with the comparison deleted, so this asks for a different
/// fingerprint and demands the parser run again.
///
/// **Tests the bookkeeping against a counting fake parser, not the real one**,
/// because a real edit is an artifact-cache miss and a miss costs ~21 s of
/// cache pruning — see [`memoised_by_fingerprint`] for the measurement.
#[test]
fn a_changed_fingerprint_defeats_the_memo() {
    let memo = Mutex::new(HashMap::new());
    let root = Path::new("some/library/root");
    // Counts parses, so "the memo served a stored value" is checked directly
    // rather than inferred from the answer being equal.
    let parses = std::cell::Cell::new(0);

    let first = memoised_by_fingerprint(&memo, root, "fingerprint-A", |_| {
        parses.set(parses.get() + 1);
        Ok("documents-A".to_owned())
    })
    .expect("first parse");
    assert_eq!(first, "documents-A");
    assert_eq!(parses.get(), 1, "the first call must parse");

    // Same fingerprint: the stored value, and the parser must NOT run. The fake
    // returns something else, so a memo that re-parsed would be visible twice —
    // in the count and in the answer.
    let hit = memoised_by_fingerprint(&memo, root, "fingerprint-A", |_| {
        parses.set(parses.get() + 1);
        Ok("documents-B".to_owned())
    })
    .expect("memo hit");
    assert_eq!(
        hit, "documents-A",
        "an unchanged root was re-parsed instead of served from the memo",
    );
    assert_eq!(parses.get(), 1, "a memo hit must not parse");

    // Changed fingerprint: the parser must run and its answer must win.
    let after = memoised_by_fingerprint(&memo, root, "fingerprint-B", |_| {
        parses.set(parses.get() + 1);
        Ok("documents-B".to_owned())
    })
    .expect("re-parse");
    assert_eq!(
        after, "documents-B",
        "a changed root was served the stale value: an edited library would be invisible",
    );
    assert_eq!(parses.get(), 2, "a changed fingerprint must parse again");

    // And the change must be STORED, not merely passed through — otherwise every
    // later call re-parses and the memo silently stops working after one edit.
    let restored = memoised_by_fingerprint(&memo, root, "fingerprint-B", |_| {
        parses.set(parses.get() + 1);
        Ok("documents-C".to_owned())
    })
    .expect("memo hit after re-parse");
    assert_eq!(
        restored, "documents-B",
        "the re-parse was not stored, so every later call re-parses",
    );
    assert_eq!(parses.get(), 2, "the re-parsed value must be memoised too");
}

/// **Clearing the memo cannot bound memory — only disabling it can.**
///
/// This encodes the reasoning error that
/// [`disable_parsed_source_root_memo`] exists to prevent, because the wrong
/// version looked obviously right: the fidelity sweep's rebuild point already
/// discards state to reclaim memory, so "clear the memo there too" reads as the
/// natural fix. It reclaims **nothing** — the reload immediately re-fills the
/// memo — and doing it the other way round is worse, since a memoised load
/// briefly holds two copies.
///
/// So: with the memo live, a load re-populates it. That is the fact that makes
/// clear-then-reload useless, and it is checked here rather than left as prose.
#[test]
fn a_load_repopulates_the_memo_so_clearing_it_first_reclaims_nothing() {
    let memo = Mutex::new(HashMap::new());
    let root = Path::new("some/library/root");

    memoised_by_fingerprint(&memo, root, "fingerprint-A", |_| {
        Ok("documents-A".to_owned())
    })
    .expect("first parse");
    assert_eq!(
        memo.lock().expect("memo").len(),
        1,
        "a parse must populate the memo, or there is nothing to bound",
    );

    // The sweep's tempting move: clear, then load again.
    memo.lock().expect("memo").clear();
    memoised_by_fingerprint(&memo, root, "fingerprint-A", |_| {
        Ok("documents-A".to_owned())
    })
    .expect("reload after clearing");
    assert_eq!(
        memo.lock().expect("memo").len(),
        1,
        "clearing before a load reclaims nothing: the load re-fills the memo, \
         which is why the sweep disables the memo instead of clearing it",
    );
}

/// The fingerprint the memo is keyed on **actually tracks file contents**.
///
/// [`a_changed_fingerprint_defeats_the_memo`] proves the memo honours a changed
/// fingerprint; this proves an edit *produces* one. Neither is sufficient alone
/// — together they are the claim "an edited library is not served stale".
///
/// Costs ~15 ms: computing the key never touches the artifact cache.
#[test]
fn editing_a_file_changes_its_source_root_fingerprint() {
    let dir = std::env::temp_dir().join(format!("hrw-fingerprint-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp source root");
    let file = dir.join("FingerprintProbe.mo");
    let key_of = |body: &str| {
        std::fs::write(&file, body).expect("write temp library");
        source_root_input_cache_key(&file).expect("fingerprint the temp root")
    };

    let before = key_of("model P\n  Real x;\nequation\n  x = 1;\nend P;\n");
    let unchanged = key_of("model P\n  Real x;\nequation\n  x = 1;\nend P;\n");
    let after = key_of("model P\n  Real y;\nequation\n  y = 2;\nend P;\n");
    std::fs::remove_dir_all(&dir).ok();

    assert_eq!(
        before, unchanged,
        "identical bytes produced different fingerprints, so the memo could never hit",
    );
    assert_ne!(
        before, after,
        "an edited file kept its fingerprint, so the memo would serve the old parse",
    );
}

/// For the high-index Drivetrain, the raw `structural` stage is singular
/// **and still produces IR**, and `index_reduction` then makes it solvable —
/// the before/after the two tabs show side by side.
///
/// The comment here used to say "singular (no IR)" while the line below
/// asserted the IR was there. That contradiction is the one
/// [`Outcome::Flagged`] exists to end.
///
/// **Restored and re-keyed 2026-11-04.** The first half held unchanged; the second
/// asserted `reduction.funnel_completed`, `reduction.steps` and
/// `reduction.n_states_before`, which were the ten-step funnel's keys and have no
/// successor — 0.10.0 reduction is a search, not a pipeline. Re-keyed onto what
/// "recovers" now means concretely, with at least one selection recorded.
///
/// **9 states to 3 since 2026-11-26, not 9 to 5.** The 5 was HRW's own run of the
/// reducer on the DAE before solve lowering's simplifications. On the real path
/// Simplify merges 53 aliases, the reducer runs 6 rounds in both lanes, and state
/// selection reduces to the 3 the simulation integrates.
///
/// Rounds are asserted as `>= 1` rather than `== 6`. The subject is recovery; the
/// exact round count is a property of the candidate ordering, and pinning it here
/// would make an upstream search improvement look like a regression. The measured
/// numbers live in this comment, where that cannot happen.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn drivetrain_index_reduction_stage_recovers_singular() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    assert_eq!(
        stages.structural.outcome,
        Outcome::Flagged,
        "raw Structural is singular for Drivetrain — flagged, not failed",
    );
    assert!(
        stages
            .structural
            .value
            .as_ref()
            .unwrap()
            .get("error")
            .is_some(),
        "singular Structural should carry error details"
    );
    let v = stages.index_reduction.value.unwrap_or_else(|| {
        panic!(
            "index reduction should recover Drivetrain: {:?}",
            stages.index_reduction.note
        )
    });
    assert_eq!(
        v["outcome"]["kind"], "sorted",
        "it sorted: {}",
        v["outcome"]
    );
    assert_eq!(v["outcome"]["admitted"], true);
    assert!(
        v["after"]["coupled_block_count"].as_u64().is_some(),
        "the reduced system's own report carries its block count",
    );

    // **What "recovers" means, as numbers.** Measured 2026-11-26 on the real run.
    let before = v["before"]["n_states"].as_u64().expect("states before");
    let after = v["after"]["n_states"].as_u64().expect("states after");
    assert!(
        after < before,
        "reduction must demote states for Drivetrain: {before} -> {after}",
    );
    assert_eq!((before, after), (9, 3), "the measured reduction");
    assert_eq!(
        v["integrated"],
        serde_json::json!(["mount.s_rel", "L.i", "mount.v_rel"]),
        "what state selection integrates, by name",
    );

    let rounds = v["rounds"].as_u64().expect("a round count");
    assert!(
        rounds >= 1,
        "a recovered singular system ran at least one round"
    );
    let search = v["search"].as_array().expect("a search log");
    assert!(
        search.iter().any(|r| r["kind"] == "selected"),
        "recovery means at least one candidate was selected",
    );
    // Both lanes are exercised here, which is why this is the richest test model.
    assert_eq!(
        v["lanes"],
        serde_json::json!(["direct", "holonomic"]),
        "Drivetrain enters both lanes",
    );
}

/// **Each Structural row carries the owner Rumoca mapped it to.** ArrayFamily's DAE
/// is one family of 8 scalar rows, so every row's owner is 0 while its number runs
/// 0–7: exactly the case where reading `f_x[k]`'s `k` as an owner, as Structural's
/// back-link did until 2026-12-09, names an owner that does not exist.
#[test]
fn a_structural_row_carries_its_owner_not_its_number() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("ArrayFamily") else {
        panic!("expected Compiled");
    };
    let structural = stages.structural.value.as_ref().expect("structural");
    let rows = structural["incidence"]["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 8);
    for row in rows {
        assert_eq!(
            row["owner"], 0,
            "every row belongs to the one family: {row}"
        );
    }
    let simplify = stages.simplify.value.as_ref().expect("simplify");
    assert_eq!(
        simplify["transforms"][0]["before"]["continuous_families"], 1,
        "the shape counts the family, so the owner map is seeded with it",
    );
}

/// **Each Structural row a family owns carries the family's text.** ArrayFamily's
/// analysed system is one family of 8 rows; until 2026-12-16 the capture rendered
/// residual equations only, so its Structural rows had no text while the same rows in
/// the prepared system did.
#[test]
fn a_structural_row_a_family_owns_carries_the_familys_text() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("ArrayFamily") else {
        panic!("expected Compiled");
    };
    let structural = stages.structural.value.as_ref().expect("structural");
    let rows = structural["incidence"]["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 8);
    for row in rows {
        let text = row["equation_text"]
            .as_str()
            .unwrap_or_else(|| panic!("no text: {row}"));
        assert!(
            text.starts_with("0 = ") && text.contains(" for <domain "),
            "a family's rendering, as the DAE tab shows it: {row}"
        );
    }
}

/// **The prepared system's matrix reads whole, family rows included.**
///
/// CartesianPendulum's solve lowering adds `$state_coordinates` families (rows
/// 9–12 of the system it hands on). Until 2026-12-09 three readers took a row for
/// an equation and lost them: the incidence rows had no text (looked up by row as
/// an equation index), the incidence matrix dropped the family's BLT block and
/// called itself INCOMPLETE, and the spy plot drew the two-row family as one cell
/// (12x12 for a 13x13 matching), silently. Read from the real compile.
#[test]
fn the_prepared_systems_family_rows_read_whole() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("CartesianPendulum") else {
        panic!("expected Compiled");
    };
    let after = stages
        .index_reduction
        .value
        .as_ref()
        .expect("index reduction")["after"]
        .clone();
    let rows = after["incidence"]["rows"]
        .as_array()
        .expect("incidence rows");
    assert_eq!(rows.len(), 13);
    for row in rows {
        assert!(
            row["equation_text"].is_string(),
            "every row carries its owner's text: {row}",
        );
    }
    // The family rows render as the family they belong to, not as nothing.
    assert!(
        rows[9]["equation_text"]
            .as_str()
            .is_some_and(|t| t.contains("for <domain")),
        "row 9 is a family row: {}",
        rows[9],
    );
    assert!(
        after["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["kind"] == "structured_scalar"),
        "the test model still exercises a structured block",
    );

    let matrix = crate::incidence_view::IncidenceMatrix::from_report(&after).expect("matrix");
    assert!(
        matrix.problems().is_empty(),
        "the matrix reads cleanly: {:?}",
        matrix.problems(),
    );
    let plot = crate::spyplot::Plot::from_report(&after).expect("spy plot");
    assert!(plot.problems().is_empty(), "{:?}", plot.problems());
    assert!(
        plot.caption_text().contains("13\u{00d7}13 matched"),
        "the spy plot's diagonal covers all 13 rows: {}",
        plot.caption_text(),
    );
}

/// **Every constructor maps to exactly one outcome, and `note_is_error()`
/// still says what the old boolean field said.**
///
/// The second half is what makes this split safe to land: it changed no
/// colour and no control flow, because every former reader of the field now
/// calls the method and sees the identical answer. Only code that asks for
/// [`Stage::outcome`] can tell `Flagged` from `Failed`.
#[test]
fn each_constructor_reaches_one_outcome_and_colour_is_unchanged() {
    let v = || serde_json::json!({ "ir": true });
    let cases = [
        (Stage::ok(v()), Outcome::Ok, false),
        // `Stage::ok_with_note` is deleted with the stages that used it; see
        // the note on `Stage` for why a re-model must re-add it rather than
        // reach for `recovered`, which claims `Flagged`.
        (Stage::info("not reached"), Outcome::Ok, false),
        (Stage::recovered(v(), "singular"), Outcome::Flagged, true),
        (Stage::err("boom"), Outcome::Failed, true),
        (
            Stage::err_with_details(serde_json::json!({"kind": "singular"}), "boom"),
            Outcome::Failed,
            true,
        ),
    ];
    for (stage, want, red) in cases {
        assert_eq!(stage.outcome, want, "note: {:?}", stage.note);
        assert_eq!(
            stage.note_is_error(),
            red,
            "colour must match the pre-split boolean for {want:?}",
        );
    }

    // `recovered` keeps the caller's IR; `err_with_details` replaces it with
    // the error payload. Same JSON *shape*, opposite meaning — the conflation
    // that motivated the enum.
    assert_eq!(
        Stage::recovered(v(), "n").value.unwrap()["ir"],
        serde_json::json!(true)
    );
    assert!(Stage::err_with_details(v(), "n").error_json().is_some());
    assert!(
        Stage::ok(v()).error_json().is_none(),
        "a clean stage carries no error payload"
    );
}

/// **The miscount, pinned.** `Drivetrain` compiles all the way through, yet
/// two of its stages set the old `note_is_error` flag — so a census counting
/// that boolean would report a healthy high-index model as broken.
///
/// This is not hypothetical: it produced a false finding on 2026-07-29
/// (`docs/ideas.md` #51), which is why `docs/fidelity-plan.md` sequences the
/// three-way split ahead of any harness that counts outcomes at scale.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_healthy_high_index_compile_has_no_failed_stage() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };

    let failed: Vec<_> = StageKind::COMPILATION
        .iter()
        .filter(|&&k| stages.get(k).outcome == Outcome::Failed)
        .map(|&k| (k, stages.get(k).note.clone()))
        .collect();
    assert!(
        failed.is_empty(),
        "Drivetrain should reach the end of the pipeline; failed: {failed:?}"
    );

    let flagged: Vec<_> = StageKind::COMPILATION
        .iter()
        .filter(|&&k| stages.get(k).outcome == Outcome::Flagged)
        .collect();
    assert!(
        !flagged.is_empty(),
        "Drivetrain is high-index — at least Structural must be flagged, or this test \
         has stopped guarding anything",
    );

    // And the pipeline really did finish, rather than merely not failing.
    assert!(
        stages.solve_lowering.value.is_some(),
        "solve lowering should have produced a model"
    );
}

/// A singular Structural stage carries structured error data (equation
/// and unknown counts, rank deficiency, unmatched names) plus the
/// incidence matrix and partial matching for UI rendering.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn singular_structural_carries_summary_data() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    let v = stages
        .structural
        .value
        .as_ref()
        .expect("singular Structural should have a value");
    let err = &v["error"];
    assert_eq!(err["kind"].as_str(), Some("singular"));
    assert!(err["n_equations"].as_u64().unwrap() > 0);
    assert!(err["n_unknowns"].as_u64().unwrap() > 0);
    assert!(err["rank_deficiency"].as_u64().unwrap() > 0);
    assert!(!err["unmatched_equations"].as_array().unwrap().is_empty());
    assert!(!err["unmatched_unknowns"].as_array().unwrap().is_empty());
    let inc = &v["incidence"];
    assert!(inc["n_eq"].as_u64().unwrap() > 0);
    let matching = v["matching"]
        .as_array()
        .expect("should have partial matching");
    assert!(!matching.is_empty(), "partial matching should be non-empty");
    let mat = crate::incidence_view::IncidenceMatrix::from_report(v)
        .expect("singular structural report should parse as IncidenceMatrix");
    assert!(mat.n_eq() > 0);
}

/// The index reduction stage embeds a "before" report with the raw
/// (pre-reduction) DAE's incidence matrix and partial matching.
///
/// **Restored unchanged 2026-11-04** apart from the counts it now also checks. This
/// is the one blocked body that needed no re-keying, because `before` means the same
/// thing it always did — and it is why the re-model takes the Structural stage's own
/// published report as `before` rather than rebuilding one: a second
/// `build_incidence` here would be a second copy of a matrix that already has a
/// publisher, and the two could disagree.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn drivetrain_index_reduction_has_before_report() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    let v = stages
        .index_reduction
        .value
        .expect("index reduction should succeed");
    let before = &v["before"];
    assert!(
        before.is_object(),
        "missing 'before' sub-object in index reduction JSON"
    );
    let inc = &before["incidence"];
    assert!(
        inc["n_eq"].as_u64().unwrap() > 0,
        "before incidence should have equations"
    );
    assert!(
        inc["n_var"].as_u64().unwrap() > 0,
        "before incidence should have unknowns"
    );
    let matching = before["matching"]
        .as_array()
        .expect("before should have matching");
    assert!(!matching.is_empty(), "partial matching should be non-empty");
    let n_eq = inc["n_eq"].as_u64().unwrap() as usize;
    assert!(
        matching.len() < n_eq,
        "partial matching should be incomplete (singular)"
    );
    // The counts the re-model adds beside the borrowed report, so a reader of
    // `before` alone can size the system without parsing the matrix.
    for key in ["n_states", "n_algebraics", "n_equations"] {
        assert!(
            before[key].as_u64().is_some_and(|n| n > 0),
            "before.{key} must be published and non-zero: {}",
            before[key],
        );
    }
}

/// The "before" report is parseable by `IncidenceMatrix::from_report`,
/// enabling the Before/After split view on the Index Reduction tab.
///
/// **Restored and re-keyed 2026-11-04.** `before` parses as it always did. The
/// *after* half moved: it read `IncidenceMatrix::from_report(&v)` — the stage value
/// itself — because on 0.9.20 the reduced report *was* the stage value, with
/// `before` nested inside it. The re-model publishes the reduced system under
/// `after` instead, so the two sides are symmetric and neither is the document root.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn drivetrain_before_report_parseable_as_incidence() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    let v = stages
        .index_reduction
        .value
        .expect("index reduction should succeed");
    let before = &v["before"];
    let mat = crate::incidence_view::IncidenceMatrix::from_report(before)
        .expect("before report should parse into an IncidenceMatrix");
    assert!(mat.n_eq() > 0);
    assert!(mat.n_var() > 0);
    let caption = mat.caption();
    assert!(
        caption.contains("rank deficiency"),
        "singular system should show rank deficiency: {caption}"
    );

    // The after incidence must resolve matching (equation names must
    // agree between the structural report's matching array and the
    // incidence rows — both use the labeled form like "f_x[0] (origin)").
    //
    // Read from `v["after"]`, not `v`: the reduced system is a sibling of `before`
    // now rather than the document root.
    let after_mat = crate::incidence_view::IncidenceMatrix::from_report(&v["after"])
        .expect("after report should parse into an IncidenceMatrix");
    let after_caption = after_mat.caption();
    assert!(
        after_caption.contains("full rank"),
        "reduced system should be full rank: {after_caption}"
    );
}

/// For an already index-1 system, the "before" report still exists (so
/// the split view code doesn't crash), but the note says "index-1".
///
/// **Restored 2026-11-04**, and the wording it asserts is now load-bearing in a way
/// it was not: `index-1` is published for `Stopped::Borrowed` and **deliberately not**
/// for `Stopped::Sorted` with zero rounds. Those are different facts —
/// `SingleInertia` is left alone, while `StabilizedPendulum` sorts with no round
/// because derivative-alias normalization *rebuilt* it. Calling both "index-1" would
/// hide a rebuild behind a word meaning nothing happened.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn single_inertia_index_reduction_note_says_index_1() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("SingleInertia") else {
        panic!("expected Compiled");
    };
    let note = stages.index_reduction.note.as_deref().unwrap_or("");
    assert!(
        !note.contains("singular"),
        "SingleInertia should not be singular: {note}"
    );
    assert!(
        note.contains("index-1"),
        "note should mention index-1: {note}"
    );
    let v = stages
        .index_reduction
        .value
        .expect("index reduction should succeed");
    assert!(
        v.get("before").is_some(),
        "before report should exist even for index-1 systems"
    );
    assert_eq!(
        v["outcome"]["kind"], "borrowed",
        "index-1 is the `borrowed` stop, not any success: {}",
        v["outcome"],
    );
}

/// **A system that sorted because normalization rebuilt it does NOT say index-1.**
///
/// The must-fire half of `single_inertia_index_reduction_note_says_index_1`. Without
/// it, `reduction_success_note` could label every admitted system "index-1" and both
/// halves of the distinction would still pass one test each.
///
/// `StabilizedPendulum` is the test model: **zero reduction rounds**, so a round-count
/// test cannot tell it from `SingleInertia`, and yet its system is rebuilt —
/// measured 1 algebraic and 5 equations before, **3 and 7 after**, with its 4 states
/// unchanged. That is `derivative_aliases::normalize`, a `pub(super)` pass whose work
/// is visible here only because `Stopped::Borrowed` and `Stopped::Sorted` distinguish
/// *unchanged* from *rebuilt* — see `worker::reduction_outcome_summary`.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_normalized_system_is_not_called_index_1() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("StabilizedPendulum")
    else {
        panic!("expected Compiled");
    };
    let note = stages.index_reduction.note.as_deref().unwrap_or("");
    let v = stages
        .index_reduction
        .value
        .as_ref()
        .expect("StabilizedPendulum is admitted");

    assert_eq!(
        v["rounds"], 0,
        "no reduction round runs for this test model"
    );
    assert_eq!(
        v["outcome"]["kind"], "sorted",
        "normalization rebuilt it, so the stop is Sorted and not Borrowed: {}",
        v["outcome"],
    );
    assert!(
        !note.contains("index-1"),
        "a rebuilt system must not be labelled index-1: {note:?}",
    );

    // The rebuild itself, which is the only evidence that normalization ran.
    assert_eq!(
        v["before"]["n_states"], v["after"]["n_states"],
        "states held"
    );
    let (alg_before, alg_after) = (
        v["before"]["n_algebraics"]
            .as_u64()
            .expect("algebraics before"),
        v["after"]["n_algebraics"]
            .as_u64()
            .expect("algebraics after"),
    );
    let (eq_before, eq_after) = (
        v["before"]["n_equations"]
            .as_u64()
            .expect("equations before"),
        v["after"]["n_equations"].as_u64().expect("equations after"),
    );
    assert!(
        alg_after > alg_before && eq_after > eq_before,
        "normalization EXTENDS the system \u{2014} it does not shrink it: \
         {alg_before} algebraics and {eq_before} equations became {alg_after} and {eq_after}",
    );
}

/// **The reduction search log is the compile's own run, and every record kind of it
/// reaches the payload.**
///
/// The must-fire test for `worker::preparation::index_reduction_stage`. Its job is to
/// *report* a search, so silence has to be a failure — and silence here is cheap to
/// produce: an empty `search` array, a `Round` arm that drops its unmatched lists, or
/// an `Attempt` whose outcome serializes to `{}` would all leave a pane that renders
/// without complaint and shows a shorter search than happened.
///
/// # Why it sweeps the corpus instead of asserting on one test model
///
/// **No single test model produces every record kind.** Measured 2026-11-04:
/// `Drivetrain` is the only one that reaches both lanes *and* records a `held`
/// attempt; `CapacitorLoop` is the only `selected` with a null `residue_after`;
/// `CartesianPendulum` is the only run with `candidates` and no `attempt`;
/// `SingleInertia` produces exactly one record, a `stopped`. A one-test-model test
/// would have silently covered a third of the arms.
///
/// # The property that is really being defended
///
/// **An identity must carry no resolved name.** `state_ordinal` and friends index the
/// *rebuilt system of their own round*, so a name attached to one would be a
/// confident wrong answer from round 2 onward — the same defect class the span
/// resolver was fixed for on this same day. So this asserts the ordinals are present
/// as bare numbers, that `declared_at` is there instead, and that **no identity
/// carries a `name` or `variable` key at all**: the check has to fail if a later
/// session adds the convenience, not merely if it adds it wrongly.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_reduction_search_log_is_the_compiles_own_run() {
    // One test model per record kind that only it produces; see the doc comment.
    let test_models = [
        "Drivetrain",
        "CapacitorLoop",
        "CartesianPendulum",
        "SingleInertia",
        "GearWithBrake",
        "StabilizedPendulum",
    ];
    let mut kinds_seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut outcomes_seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut stops_seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut forms_seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut located = 0usize;
    let mut checked = 0usize;

    for name in test_models {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
            panic!("expected Compiled for {name}");
        };
        let v = stages
            .index_reduction
            .value
            .as_ref()
            .unwrap_or_else(|| panic!("{name} reaches index reduction"));
        checked += 1;

        // The two statements the payload makes about how to read itself. Asserted
        // because a reader who loses them reads `residue` as a rank deficiency and
        // an ordinal as a variable index — both wrong, and neither detectable.
        assert!(
            v["residue_definition"]
                .as_str()
                .is_some_and(|s| s.contains("both deficits")),
            "{name}: the payload must define its own residue",
        );
        assert!(
            v["ordinals_note"]
                .as_str()
                .is_some_and(|s| s.contains("rebuilt system")),
            "{name}: the payload must say the ordinals are arena-local",
        );

        let search = v["search"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: a search log"));
        assert!(
            !search.is_empty(),
            "{name}: the search log must not be empty"
        );
        assert_eq!(
            search.last().expect("non-empty")["kind"],
            "stopped",
            "{name}: every run ends with how it stopped",
        );
        // `rounds` is derived from the log, so a disagreement means one of the two
        // was computed from something else.
        let counted = search.iter().filter(|r| r["kind"] == "round").count();
        assert_eq!(
            v["rounds"].as_u64(),
            Some(counted as u64),
            "{name}: the round count and the log must agree",
        );

        for record in search {
            let kind = record["kind"]
                .as_str()
                .unwrap_or_else(|| panic!("{name}: every record names its kind"));
            kinds_seen.insert(kind.to_owned());
            match kind {
                "round" => {
                    assert!(
                        record["residue"].as_u64().is_some(),
                        "{name}: a round states its residue",
                    );
                    // Arrays, not absent: an unmatched side with nothing in it is a
                    // real and different statement from one that was not reported.
                    for key in ["unmatched_equations", "unmatched_unknowns"] {
                        assert!(
                            record[key].is_array(),
                            "{name}: a round reports {key}: {record}",
                        );
                    }
                    for unknown in record["unmatched_unknowns"].as_array().unwrap() {
                        assert!(unknown["name"].as_str().is_some(), "{name}: {unknown}");
                        // Rumoca's classification, published as its own word.
                        assert!(
                            matches!(
                                unknown["kind"].as_str(),
                                Some("derivative" | "algebraic" | "other")
                            ),
                            "{name}: an unmatched unknown carries Rumoca's kind: {unknown}",
                        );
                    }
                }
                "candidates" => {
                    assert!(
                        record["discovered"].as_u64().is_some(),
                        "{name}: a candidate group states how many it found",
                    );
                    assert!(
                        matches!(
                            record["group"].as_str(),
                            Some("direct_admissible" | "direct_conditional" | "holonomic")
                        ),
                        "{name}: a candidate group names its proof boundary: {record}",
                    );
                }
                "attempt" => {
                    let outcome = record["outcome"]["kind"]
                        .as_str()
                        .unwrap_or_else(|| panic!("{name}: an attempt has an outcome: {record}"));
                    outcomes_seen.insert(outcome.to_owned());
                    forms_seen.insert(identity_form(name, &record["identity"]));
                    if record["identity"]["declared_at"]["file"].as_str().is_some() {
                        located += 1;
                    }
                }
                "selected" => {
                    assert!(
                        record["residue_before"].as_u64().is_some(),
                        "{name}: a selection states the residue it started from",
                    );
                    forms_seen.insert(identity_form(name, &record["identity"]));
                }
                "retried_pristine" => {}
                "stopped" => {
                    stops_seen.insert(
                        record["outcome"]["kind"]
                            .as_str()
                            .unwrap_or_else(|| panic!("{name}: a stop names itself"))
                            .to_owned(),
                    );
                }
                other => panic!("{name}: unknown record kind {other:?} in {record}"),
            }
        }
    }

    assert_eq!(
        checked,
        test_models.len(),
        "every test model must have been read"
    );
    // **Coverage, stated as the thing that must be true.** Each of these was
    // measured; a missing one means an arm of the publisher is never exercised and
    // could be wrong without any test noticing.
    for kind in ["round", "candidates", "attempt", "selected", "stopped"] {
        assert!(
            kinds_seen.contains(kind),
            "no test model produced a {kind:?} record, so that arm is untested: {kinds_seen:?}",
        );
    }
    for outcome in ["sorted", "reduced", "held"] {
        assert!(
            outcomes_seen.contains(outcome),
            "no attempt reported {outcome:?}, so that arm is untested: {outcomes_seen:?}",
        );
    }
    for stop in ["borrowed", "sorted", "singular"] {
        assert!(
            stops_seen.contains(stop),
            "no run stopped as {stop:?}, so that arm is untested: {stops_seen:?}",
        );
    }
    for form in ["direct", "holonomic"] {
        assert!(
            forms_seen.contains(form),
            "no candidate had the {form:?} identity form: {forms_seen:?}",
        );
    }
    assert!(
        located > 0,
        "no attempted candidate resolved to a source location, so `declared_at` \
         \u{2014} the only stable identity a candidate has \u{2014} is never populated",
    );
}

/// An identity's `form`, with the arena-local ordinal contract checked on the way.
///
/// Lives here rather than inline because both the `attempt` and `selected` arms need
/// it, and the contract is the point: **an ordinal must stay an unnamed number.**
fn identity_form(test_model: &str, identity: &serde_json::Value) -> String {
    let form = identity["form"]
        .as_str()
        .unwrap_or_else(|| panic!("{test_model}: an identity names its form: {identity}"));
    // `declared_at` may legitimately be `null` — a span in no registered source
    // refuses rather than resolving against the wrong file — but the KEY must be
    // present, or the pane cannot tell "no location" from "not published".
    assert!(
        identity.get("declared_at").is_some(),
        "{test_model}: an identity must carry declared_at, even as null: {identity}",
    );
    let ordinals: &[&str] = match form {
        "direct" | "derivative_definition" => &["state_ordinal", "rhs_ordinal"],
        "auxiliary_state" => &["state_ordinal", "variable_ordinal"],
        "holonomic" => &["owner_ordinal", "residual_ordinal"],
        other => panic!("{test_model}: unknown identity form {other:?}"),
    };
    for key in ordinals {
        assert!(
            identity[*key].as_u64().is_some(),
            "{test_model}: {form} identity must publish {key} as a number: {identity}",
        );
    }
    // **The negative half, and it is the one worth having.** Resolving an ordinal to
    // a name against the raw DAE produces a confident wrong answer from round 2
    // onward, because the ordinal belongs to that round's rebuilt system. This fails
    // if a later session adds the convenience at all.
    for forbidden in ["name", "variable", "state", "unknown"] {
        assert!(
            identity.get(forbidden).is_none(),
            "{test_model}: an identity must not resolve its arena-local ordinals to a \
             name \u{2014} found {forbidden:?} in {identity}",
        );
    }
    form.to_owned()
}

/// **Initialization has a plan exactly when solve lowering lowered a model** — and the
/// reducer refusing a system does not decide that.
///
/// # Re-keyed 2026-11-26
///
/// It asserted that Initialization had a value exactly when the *reducer* admitted
/// the system, because both tabs then read HRW's own `inspect_prepare_for_solve`.
/// On the real path that is false, and `CartesianPendulum` is why: the reducer stays
/// singular, state selection recovers the system through formal derivatives, and
/// solve lowering lowers it — with an initialization plan. The two tabs now read one
/// observed run of solve lowering, so the invariant is between Initialization and
/// Solve lowering.
///
/// Must-fire on every side: `TwiceDefined` does not lower at all, and
/// `CartesianPendulum` lowers despite the reducer's refusal.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn initialization_has_a_plan_exactly_when_solve_lowering_lowered() {
    let mut lowered_seen = 0usize;
    let mut not_lowered_seen = 0usize;
    let mut refused_but_lowered = 0usize;
    for name in [
        "Drivetrain",
        "CartesianPendulum",
        "SingleInertia",
        "RcCircuit",
        "TwiceDefined",
    ] {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
            panic!("expected Compiled for {name}");
        };
        let lowered = stages.solve_lowering.outcome != Outcome::Failed;
        assert_eq!(
            stages.initialization.value.is_some(),
            lowered,
            "{name}: Initialization must have a plan exactly when solve lowering \
             lowered the model: {:?} / {:?}",
            stages.initialization.note,
            stages.solve_lowering.note,
        );
        // Index reduction always has a payload: a refusal is a result.
        let reduction = stages
            .index_reduction
            .value
            .as_ref()
            .unwrap_or_else(|| panic!("{name}: index reduction always publishes its search"));
        let admitted = reduction["outcome"]["admitted"].as_bool();
        if lowered {
            lowered_seen += 1;
            if admitted == Some(false) {
                refused_but_lowered += 1;
            }
        } else {
            not_lowered_seen += 1;
        }
    }
    assert!(lowered_seen > 0, "no lowered test model was examined");
    assert!(
        not_lowered_seen > 0,
        "no test model that fails to lower was examined"
    );
    assert!(
        refused_but_lowered > 0,
        "no test model showed the reducer refusing a system that still lowered \
         \u{2014} CartesianPendulum is that case"
    );
}

/// A scratch model compiles like any other (ideas #42).
///
/// The listing and marking are tested in `app`; this is the half that matters for
/// answering a question — Claude writes a probe mid-conversation and it goes
/// through the same pipeline as the curated corpus, with the same IR available.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_scratch_test_model_compiles_end_to_end() {
    // Establishes its own precondition — it used to skip when no probe happened to
    // be on disk, so in a clean checkout it compiled nothing and reported success.
    // The source is shared with the other two scratch tests because the `n_states`
    // assertion below is a property of *that* model.
    let probe_file = crate::test_support::ScratchModel::probe();
    let path = probe_file.path().to_path_buf();
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let FromWorker::Compiled {
        stages, model, dae, ..
    } = w.compile(&path, &|_: FromWorker| {})
    else {
        panic!("expected Compiled");
    };
    assert_eq!(model.as_deref(), Some("ScratchProbe"));
    assert!(
        stages.solve_lowering.value.is_some() && !stages.solve_lowering.note_is_error(),
        "a scratch probe reaches the end of the pipeline like any test model",
    );

    // And its IR is real: one state, from `tau * der(x) = -x`.
    //
    // **Counted from the typed DAE, not from the Initialization stage's JSON**
    // (changed 2026-11-03). It read `initialization.value["n_states"]`, and that
    // stage is on `worker::AWAITING_REMODEL` — it publishes no IR, so the lookup
    // returned `None` for a reason that has nothing to do with this probe.
    //
    // `DaeCounts` is the better source anyway: it asks the DAE directly, by
    // variable role, rather than reading a number a stage chose to publish.
    let counts = crate::dae_counts::DaeCounts::of(&dae.expect("a compiled probe has a DAE"));
    assert_eq!(counts.states, 1, "the probe has exactly one state");
}

/// **A library model compiles by name, all the way through.**
///
/// The entry point Test mode needs to open a report row, and the one
/// fidelity testing at MSL scale needs — checking HRW's representation of an
/// MSL model means compiling it *through HRW's own path*.
///
/// Deliberately picks a model nested deep inside a **multi-class** file:
/// `CriticalDamping` sits at lines 1498-1620 of `Blocks/Continuous.mo`. The
/// test model path infers the model from the file (until 2026-12-25 it took the
/// first class), which would not compile the model asked for here — so this is the case
/// that proves the by-name path is not the file path in disguise.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_library_model_compiles_by_qualified_name() {
    const NAME: &str = "Modelica.Blocks.Continuous.CriticalDamping";
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let FromWorker::Compiled {
        model,
        stages,
        dae,
        identifier_index,
        ..
    } = w.compile_model_by_name(NAME, &|_: FromWorker| {})
    else {
        panic!("expected Compiled");
    };

    assert_eq!(
        model.as_deref(),
        Some("CriticalDamping"),
        "the requested model, not the first class in a file of many",
    );
    let dae = dae.expect("a library model should reach a DAE");
    dae.inspect(|view| {
        assert!(
            view.continuous_equation_count() > 0,
            "CriticalDamping is a real block; an empty DAE means the wrong class was compiled",
        );
    });

    // Every compilation stage produced something — the by-name path is the
    // whole pipeline, not a shortcut to one phase.
    for kind in StageKind::COMPILATION {
        let stage = stages.get(*kind);
        assert!(
            stage.value.is_some() || stage.note.is_some(),
            "{kind:?} produced neither IR nor a note",
        );
    }
    assert_eq!(
        stages.parse.outcome,
        Outcome::Ok,
        "parse: {:?}",
        stages.parse.note
    );
    assert_eq!(
        stages.flatten.outcome,
        Outcome::Ok,
        "flatten: {:?}",
        stages.flatten.note
    );

    // Source-linked features work too, which is the half that needs the
    // declaring document rather than merely the name.
    let index = identifier_index.expect("identifier index");
    assert!(
        !index.variables.is_empty(),
        "no identifiers indexed — the library document's source text did not reach the index",
    );
}

/// A name that is not a class is refused with a message that says so, rather
/// than compiling something adjacent or panicking.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_unknown_qualified_name_is_refused() {
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let FromWorker::Compiled { stages, dae, .. } =
        w.compile_model_by_name("Modelica.Nope.NotAClass", &|_: FromWorker| {})
    else {
        panic!("expected Compiled");
    };
    assert!(dae.is_none(), "nothing should have been compiled");
    let note = stages.parse.note.unwrap_or_default();
    assert!(
        note.contains("not a class in the loaded libraries"),
        "the refusal should name the problem; got {note:?}",
    );
}

/// **Compiling a library model does not disturb the session.**
///
/// The by-name path deliberately does not register the document — it is
/// already in a durable source root. If it did, the session would hold the
/// file twice and a later removal would evict part of the library. This
/// checks the observable consequence: a test model compiled afterwards is
/// unaffected.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_library_compile_leaves_the_session_usable_for_test_models() {
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let before = w.session.document_uris().len();
    let _ = w.compile_model_by_name("Modelica.Blocks.Continuous.CriticalDamping", &|_| {});
    let after = w.session.document_uris().len();
    assert_eq!(
        after, before,
        "a library compile must not add or remove documents"
    );

    // And a test model still compiles against the same session.
    let path = PathBuf::from(format!(
        "{}/test-models/ProportionalLoop.mo",
        env!("CARGO_MANIFEST_DIR"),
    ));
    let FromWorker::Compiled { dae, .. } = w.compile(&path, &|_: FromWorker| {}) else {
        panic!("expected Compiled");
    };
    assert!(
        dae.is_some(),
        "a test model must still compile after a library model did"
    );
}

// `F1_MODELS` is deleted with the three F1 re-derivation checks it served.
//
// **`fidelity::MODELS` is the sole corpus list now**, and its own doc said it
// was "deliberately the same list F1 uses, so a model added for one check is
// covered by all of them" — which was true of two lists and is now true of
// one. A test model added for any check belongs there.

// **Eight tests are retired here, and each lost its subject rather than its
// value.** Recorded together because the pattern matters more than any one of
// them: a test whose subject no longer exists does not fail, it *passes* — and
// a passing test reports a guarantee it is not providing.
//
// Five were about index reduction as a ten-step dummy-derivative funnel over a
// mutable `Dae`: `drivetrain_index_reduces_from_singular_to_solvable`,
// `drivetrain_index_reduction_produces_trace_frames`,
// `index_reduction_trace_opens_on_the_starting_system`,
// `motor_with_brake_index_reduction_produces_trace_frames` and
// `a_reduction_summary_never_claims_more_than_its_frames_recorded`. 0.10.0
// deleted `dae_prepare`, made `Dae` immutable and non-`Clone`, and reduces in
// two fixed-point lanes through a candidate/attempt/selection protocol. Not one
// name they referenced survives. `docs/tech-debt.md`'s
// `index_reduction_from_observation` recruited their replacements (since
// 2026-11-27 `preparation::index_reduction_stage`, reading the preparation capture
// of the run that simulates, not `inspect_prepare_for_solve`).
//
// `the_reduced_system_has_its_own_captured_frames` pinned the raw/reduced split
// that `StructuralFrames` kept apart (97 equations against 20 on `Drivetrain`),
// which is exactly the hazard worth a test — and it cannot be written until
// there is a reduced system again.
//
// `pre_lowering_frames_reach_hrw_from_the_real_compile` watched a pass that is
// now one arm of DAE construction; see `pre_lowering_from_construction`.
//
// `hrw_rederived_tearing_matches_rumocas_report` is F1's first check, joining
// the matching and BLT ones above it. All three compared HRW's own
// re-derivation against Rumoca's report, and there is no re-derivation left to
// compare: the animations read the compile's own steps.
//
// **What is NOT retired, and must not be:** the raw-vs-reduced distinction
// itself, and the rule that a summary may not claim more than its frames
// recorded. Both are live properties of the re-models, and the notes in
// `docs/tech-debt.md` name them so the replacements inherit the obligation
// rather than starting from nothing.

// **`docs/fidelity-plan.md` F1's second and third checks are retired, and the
// redesign is why.**
//
// `hrw_rederived_matching_matches_rumocas_report` and
// `hrw_rederived_blt_blocks_match_rumocas_report` compared HRW's *own*
// re-derivation against Rumoca's report. Their own docs named the risk:
// `MatchingAnimation` "re-runs Kuhn's algorithm … so the green circles could
// end somewhere the compiler never went", and `TarjanAnimation` was "the
// furthest-removed re-derivation in HRW — two algorithms deep from anything
// the compiler said".
//
// **Neither re-derivation exists any more.** The animations read the compile's
// own steps through `inspect_structural_report`, so there is one matching and
// one BLT rather than two that might disagree. A test comparing a thing
// against itself passes for no reason, which is worse than no test: it reports
// a guarantee it is not providing.
//
// What F1 called "the JSON round trip — report → names → indices" is the half
// worth keeping, and `fidelity::check_f2` covers it against a fresh
// `build_incidence`, comparing unknown names, row labels and per-row column
// sets **as ordered sequences**. That is the stronger check: it compares
// against the renderer the publisher itself calls, where these compared
// against whatever a second implementation happened to produce.

/// A resolve failure names the offending reference **and its line**, with the
/// library noise separated out.
///
/// Two problems fixed together 2026-07-29:
///
/// 1. `Diagnostic::labels` — the `Span` marking exactly where the error is — was
///    dropped by every diagnostic emitter in HRW.
/// 2. The resolve payload was `format!("{e:#}")`: ~39 semicolon-separated items of
///    which ~38 were MSL deprecation warnings, the model's real error last. The
///    signal was the final 2% of a 2000-character string.
///
/// The fix used `compile_model_diagnostics` for structured, model-scoped diagnostics
/// (since 2026-11-28, the strict resolve's own; see
/// `a_resolve_failure_reports_the_strict_runs_diagnostics`) and partitions them by **severity** — so nothing is pattern-matched out of message
/// text and no real error can be filtered away by a wording change.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_resolve_failure_names_the_reference_and_its_line() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("UndefinedRef") else {
        panic!("expected Compiled");
    };
    let err = stages
        .resolve
        .value
        .as_ref()
        .and_then(|v| v.get("error"))
        .expect("a resolve failure must carry a structured payload");

    let errors = err["diagnostics"]["errors"]
        .as_array()
        .expect("errors array");
    assert_eq!(
        errors.len(),
        1,
        "one error, not 34 items of library noise: {errors:?}"
    );
    assert_eq!(errors[0]["code"], "ER002");
    assert!(
        errors[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("missingGain")),
        "{}",
        errors[0]["message"],
    );

    // The label is the point: a line Doug can look at.
    let loc = &errors[0]["labels"][0]["location"];
    assert_eq!(loc["line"], 9, "the reference is on line 9: {loc}");
    assert!(
        loc["line_text"]
            .as_str()
            .is_some_and(|t| t.contains("missingGain")),
        "line_text must be quotable: {loc}",
    );

    // Warnings are kept, deduplicated, and clearly not the cause.
    let warnings = &err["diagnostics"]["warnings"];
    let total = warnings["total"].as_u64().expect("total");
    let distinct = warnings["distinct"].as_array().expect("distinct").len();
    assert!(
        total > distinct as u64,
        "{total} warnings collapse to {distinct} distinct"
    );

    // Never lossy: the original concatenated message survives verbatim.
    assert!(
        err["message"]
            .as_str()
            .is_some_and(|m| m.contains("missingGain"))
    );
}

/// A typecheck failure names its line too, through the same shared helper.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_typecheck_failure_names_its_line() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("DimensionMismatch") else {
        panic!("expected Compiled");
    };
    let err = stages
        .typecheck
        .value
        .as_ref()
        .and_then(|v| v.get("error"))
        .expect("a typecheck failure must carry a structured payload");

    let diags = err["diagnostics"].as_array().expect("diagnostics array");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0]["code"], "ET002");
    assert!(
        diags[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("dimension mismatch")),
        "{}",
        diags[0]["message"],
    );
    let loc = &diags[0]["labels"][0]["location"];
    assert_eq!(
        loc["line"], 11,
        "the offending equation is on line 11: {loc}"
    );
    assert!(
        loc["line_text"]
            .as_str()
            .is_some_and(|t| t.contains("small = big")),
        "{loc}"
    );
}

/// A library compile reports the **qualified name** as its identity.
///
/// **This is the bug that made every MSL model appear to hang.** The UI's
/// three staleness checks compare a result's `path` against `App::selected`,
/// which for a library model holds the qualified name. The worker's
/// early-error return already reported that; the success path reported the
/// MSL *file* URI instead. So a successful compile never matched, every
/// result was discarded as stale, and the UI showed a log full of work with
/// no stages and a spinner that never stopped.
///
/// **The two returns disagreeing is the defect**, so this asserts they agree.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_library_compile_identifies_itself_by_qualified_name() {
    const NAME: &str = "Modelica.Electrical.Analog.Basic.Resistor";
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let FromWorker::Compiled { path, .. } = w.compile_model_by_name(NAME, &|_| {}) else {
        panic!("expected Compiled");
    };
    assert_eq!(
        path,
        std::path::PathBuf::from(NAME),
        "a library compile must report the qualified name it was asked for. Reporting \
         the document URI instead makes every result look stale to the UI, which is \
         indistinguishable from a compile that never finishes",
    );
}

/// **`der()` of a non-state is reported, not a process abort** — `upstream-issues.md` D1.
///
/// `Modelica.Blocks.Continuous.Der` computes `y = der(u)` where `u` is an *input*, so the
/// `der()` target is not classified as a continuous state. DAE construction diagnoses
/// that correctly — and until 2026-11-06 `lower_derivative` called `.expect()` on the
/// diagnosis, turning a reportable limitation into a process abort.
///
/// **The abort was silent, which is what made it expensive.** `WorkerState::compile`
/// holds an `OutputCapture` with stdout and stderr redirected at the file-descriptor
/// level, and the default panic hook prints before unwinding reaches that guard's `Drop`
/// — so the message went into a pipe and died with the process: exit 101, empty stderr
/// even under `RUST_BACKTRACE=full`. It took out both corpus runners. `fidelity_msl`
/// dropped the model from its report while the watchdog beside it recorded `ok`, and
/// `survey_msl` lost whole 465-model shards, which is how the survey came to produce
/// nothing for three months.
///
/// The GUI was never affected: `Worker::spawn` wraps compiles in `guard`.
///
/// # What this asserts, and what it leaves to Rumoca
///
/// That the compile **returns**, that no DAE is produced, and that the stage **says why**.
/// Whether the condition is a permanent limitation or something DAE construction will one
/// day support is Rumoca's business; this guards only that a diagnosable condition cannot
/// take the embedder down, and cannot do it quietly.
///
/// Both models are checked because they are the two the MSL corpus is known to reach, and
/// they fail in different packages — one on a `der` of an input, one deeper in a machine
/// controller.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_derivative_of_a_non_state_is_reported_rather_than_aborting() {
    for name in [
        "Modelica.Blocks.Continuous.Der",
        "Modelica.Electrical.Machines.Utilities.DQCurrentController",
    ] {
        let out = {
            let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
            w.compile_model_by_name(name, &|_| {})
        };
        let FromWorker::Compiled { dae, stages, .. } = out else {
            panic!("{name}: expected Compiled");
        };

        assert!(
            dae.is_none(),
            "{name}: `der()` of a non-state is outside what DAE construction supports, so \
             there must be no DAE. A DAE appearing here would mean the repair changed \
             semantics rather than the failure path, which is the one thing it must not do.",
        );

        // **Absence stated, never silent.** Surviving is not enough: the pane has to say
        // why, and D1's whole shape was a true condition reported as nothing.
        let stage = stages.get(crate::worker::StageKind::Dae);
        assert_ne!(
            stage.outcome,
            crate::worker::Outcome::Ok,
            "{name}: DAE construction did not produce a DAE, so its stage must not read \
             as Ok",
        );
        let note = stage.note.as_deref().unwrap_or("");
        assert!(
            note.contains("certificate"),
            "{name}: the note must name the condition, not merely exist -- got {note:?}",
        );
        // **Deliberately specific.** This was first written as
        // `contains("der") || contains("certificate") || contains("state")`, which would
        // have passed on the word "state" appearing in some unrelated note. Narrowing it
        // to "certificate" and re-running proved the note really is the
        // `MissingHistoryOperatorCertificate` text the repair raises. If the variant ever
        // changes, this should fail and be re-read rather than quietly keep passing.
    }
}

/// A library compile **carries the source of the file that declares the model**.
///
/// The source view refused MSL models outright until 2026-08-01, on the stated
/// grounds that a library model had "no single source file to show". That was
/// never true — `locate_library_model` reads exactly that file out of the
/// session *in order to compile it*, then dropped it. Doug: *"The modelica
/// source view for an MSL model should be just as functional as for an HRW
/// specimen."*
///
/// Checks the two things the pane cannot work without, and would otherwise fail
/// at silently: **non-empty text**, and a **declaration line inside it**.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_library_compile_carries_the_declaring_file_source() {
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let out = w.compile_model_by_name("Modelica.Electrical.Analog.Basic.Resistor", &|_| {});
    let FromWorker::Compiled { library_source, .. } = out else {
        panic!("expected Compiled");
    };
    let lib = library_source.expect(
        "a library compile must carry its declaring file: the source view has no other \
         way to get it, and without it the pane renders empty",
    );
    let text = lib
        .text
        .clone()
        .expect("the declaring file must be readable");
    assert!(
        !text.trim().is_empty(),
        "empty source would render as a blank pane \u{2014} indistinguishable from the \
         refusal this replaced",
    );
    assert!(
        lib.uri.ends_with(".mo"),
        "the URI names the declaring document, and it is shown to the reader: {}",
        lib.uri,
    );

    // **The declaration line must land inside the file.** `Resistor` opens
    // roughly 1,500 lines into `Basic.mo`, so a reader dropped at line 1 sees a
    // package header and none of what they asked for. An out-of-range line
    // scrolls nowhere and looks like the scroll is broken.
    let lines = text.lines().count() as u32;
    let decl = lib.decl_line.expect("a located class has a start line");
    assert!(
        decl >= 1 && decl <= lines,
        "declaration line {decl} is outside the {lines}-line file it indexes",
    );
    let decl_text = text.lines().nth(decl as usize - 1).unwrap_or("");
    assert!(
        decl_text.contains("Resistor"),
        "line {decl} should be Resistor\u{2019}s declaration, found: {decl_text:?}",
    );
}

/// An MSL model's identifiers are indexed **on the lines they occupy**.
///
/// Doug, 2026-08-01: *"Identifiers in the modelica source view of an MSL
/// model do not seem to be clickable to cause following."*
///
/// The index and the source pane must agree about where a variable is.
/// `IdentifierIndex::build` counts newlines in the text it is handed to turn
/// a `source_span` byte offset into a line, and it was handed `""` for every
/// library model — so **every variable landed on line 1**. The index was
/// populated, which is why nothing looked broken; it was simply pointing at
/// the wrong lines, and `clickable_spans` found nothing to underline on the
/// lines a reader was actually looking at.
///
/// **Line 1 is the tell**, so that is what this asserts against: a real
/// index over a multi-thousand-line library file cannot have everything on
/// its first line.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_msl_model_indexes_identifiers_on_their_own_lines() {
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    let out = w.compile_model_by_name("Modelica.Electrical.Analog.Basic.Resistor", &|_| {});
    let FromWorker::Compiled {
        identifier_index,
        library_source,
        ..
    } = out
    else {
        panic!("expected Compiled");
    };
    let idx = identifier_index.expect("a successful library compile builds an index");
    assert!(
        !idx.variables.is_empty(),
        "an index with no variables makes nothing clickable at all",
    );

    let text = library_source
        .expect("carries its source")
        .text
        .expect("readable");
    let total_lines = text.lines().count() as u32;

    // **Every line must be inside the file the pane renders.** A span
    // resolved against different text can land past the end, where it
    // silently matches nothing.
    for (name, v) in &idx.variables {
        assert!(
            v.source_line >= 1 && v.source_line <= total_lines,
            "{name} is indexed at line {} of a {total_lines}-line file",
            v.source_line,
        );
    }

    // The defect's signature: everything collapsed onto line 1.
    let on_line_1 = idx
        .variables
        .values()
        .filter(|v| v.source_line == 1)
        .count();
    assert!(
        on_line_1 < idx.variables.len(),
        "all {} variables are indexed on line 1, which means the index was built \
         against text that is not what the pane shows — the exact defect that \
         made MSL identifiers unclickable",
        idx.variables.len(),
    );
}

/// **The compiler's byte offsets and the bytes on screen are the same bytes.**
///
/// Doug asked whether displaying MSL source is a hack, and whether spans
/// agree between the source view and the stage trees. This is that question
/// made checkable.
///
/// The pane's text does **not** come from the compiler: Rumoca discards
/// source-root text (`Document::new(uri, String::new(), ..)`), so HRW re-reads
/// the declaring file from disk. That leaves two paths to what ought to be one
/// string, and **agreement becomes a property to maintain rather than a
/// structural guarantee.** Rumoca's parsed-artifact cache is keyed on a
/// `blake3` hash of every file's bytes, recomputed on each load, so a file
/// edited behind the cache invalidates it -- but that is a chain of reasoning,
/// and this is a measurement.
///
/// **Slicing is the sharp end.** `CriticalDamping` lives ~62,000 bytes into
/// `Continuous.mo`; if the two texts differed by a single byte anywhere before
/// it, the slice would land on unrelated characters. Nothing would crash, and
/// the pane would underline confident nonsense.
///
/// Three files, deliberately: two where the model is the whole file, and one
/// multi-class file deep enough that a drifting offset could not stay hidden.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn compiler_spans_address_the_text_the_pane_shows() {
    let mut checked = 0usize;
    for name in [
        "Modelica.Electrical.Analog.Basic.Resistor",
        "Modelica.Mechanics.Rotational.Components.Inertia",
        "Modelica.Blocks.Continuous.CriticalDamping",
    ] {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let out = w.compile_model_by_name(name, &|_| {});
        let FromWorker::Compiled {
            identifier_index,
            library_source,
            ..
        } = out
        else {
            panic!("{name}: expected Compiled");
        };
        let idx = identifier_index.expect("index");
        let text = library_source.expect("source").text.expect("readable");

        for (var, v) in &idx.variables {
            let leaf = var.rsplit('.').next().unwrap_or(var);
            let (s, e) = v.source_byte_range;

            // **In range, and on a character boundary.** A slice that is
            // merely in range can still be nonsense; `get` returning None on
            // a non-boundary is itself a disagreement signal.
            let slice = text.get(s..e).unwrap_or_else(|| {
                panic!(
                    "{name}: {var} spans {s}..{e}, which is not a valid slice of the \
                     {}-byte file the pane renders",
                    text.len(),
                )
            });
            assert!(
                slice.contains(leaf),
                "{name}: {var} spans {s}..{e}, which reads {slice:?} -- the compiler's \
                 offsets do not address the text on screen, so every underline and \
                 blamed line in this file points somewhere arbitrary",
            );

            // And the line the index reports must hold it too, since that,
            // not the byte range, is what places the underline.
            let line = text.lines().nth(v.source_line as usize - 1).unwrap_or("");
            assert!(
                line.contains(leaf),
                "{name}: {var} is indexed at line {}, which reads {line:?}",
                v.source_line,
            );
            checked += 1;
        }
    }

    // **Non-vacuity.** Every assertion above lives inside a loop that an empty
    // index would skip entirely, leaving the test green while checking nothing.
    assert!(
        checked >= 10,
        "only {checked} variables checked -- too few to have exercised anything",
    );
}

/// The Parse stage of an MSL model **holds the classes its file declares**.
///
/// It used to hold `{"classes":{},"within":null}` for every library model,
/// coloured as a success, because it parsed the empty string Rumoca keeps in
/// place of source-root text. **An empty green tab asserts "this model parsed
/// to nothing"** -- false, and indistinguishable from a model that genuinely
/// declares nothing. The source view made the contradiction visible: a pane
/// full of declarations beside a tab claiming the file held none.
///
/// Asserts the requested class is **among** the classes parsed, not that it is
/// the only one: a library file declares many, and the reader is looking at
/// all of them in the source view.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_msl_models_parse_stage_holds_its_declaring_file() {
    for (qualified, leaf) in [
        ("Modelica.Electrical.Analog.Basic.Resistor", "Resistor"),
        // A multi-class file: `Continuous.mo` declares CriticalDamping among
        // dozens, ~62 KB in. If only the first class survived, this fails.
        (
            "Modelica.Blocks.Continuous.CriticalDamping",
            "CriticalDamping",
        ),
    ] {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let FromWorker::Compiled { stages, model, .. } =
            w.compile_model_by_name(qualified, &|_| {})
        else {
            panic!("{qualified}: expected Compiled");
        };
        let value = stages
            .parse
            .value
            .as_ref()
            .unwrap_or_else(|| panic!("{qualified}: the Parse stage produced no value"));
        let classes = value
            .get("classes")
            .and_then(|c| c.as_object())
            .unwrap_or_else(|| panic!("{qualified}: parse value has no classes map"));

        assert!(
            !classes.is_empty(),
            "{qualified}: the Parse stage is empty and reports success, which claims \
             the file declares nothing while the source view shows it declaring plenty",
        );
        // **The AST is a tree, not a flat list.** `Continuous.mo` declares a
        // *package* `Continuous` holding CriticalDamping among dozens, so a
        // top-level lookup finds only the package. Descending is the point:
        // it proves the whole file was parsed, not just its outer shell.
        fn declares(value: &serde_json::Value, leaf: &str) -> bool {
            match value.get("classes").and_then(|c| c.as_object()) {
                Some(map) => map.contains_key(leaf) || map.values().any(|v| declares(v, leaf)),
                None => false,
            }
        }
        assert!(
            declares(value, leaf),
            "{qualified}: parsed {} top-level classes, none of which declares {leaf} \
             anywhere beneath it: {:?}",
            classes.len(),
            classes.keys().take(8).collect::<Vec<_>>(),
        );
        assert_eq!(
            model.as_deref(),
            Some(leaf),
            "{qualified}: the model name must survive, since the caller supplied it",
        );
    }
}

/// **HRW's parse of a library file is the compiler's own AST, byte for byte.**
///
/// This is the guard on the whole "second source" question Doug asked: HRW
/// re-reads the declaring file from disk because Rumoca discards source-root
/// text, so there are two paths to what ought to be one artifact. If they can
/// diverge, the Parse tab shows something the compiler never saw.
///
/// **They already agreed on bytes and spans and differed on one field.**
/// `parse_to_ast`'s `file_name` argument is stamped into every `Location`, and
/// passing a basename where the session used the full URI made **400 of 400**
/// MSL documents differ. Passing `&uri` makes it **0 of 400**. Nothing about
/// that is self-evident, which is why it is measured rather than assumed.
///
/// Serialised comparison rather than structural: it is the serialised form
/// that reaches the stage tree, so it is the form whose agreement matters.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn hrw_reparse_of_a_library_file_matches_the_sessions_own_ast() {
    let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
    // Any compile populates the session with the MSL documents.
    let _ = w.compile_model_by_name("Modelica.Electrical.Analog.Basic.Resistor", &|_| {});

    let uris: Vec<String> = w
        .session
        .document_uris()
        .into_iter()
        .map(str::to_owned)
        .collect();

    let mut compared = 0usize;
    // A sample, not the whole 2,553: this runs in the pre-commit suite, and
    // the property is uniform -- a divergence in how HRW calls `parse_to_ast`
    // would show in the first handful, not only in the tail.
    for uri in uris.iter().take(120) {
        let Some(doc) = w.session.get_document(uri) else {
            continue;
        };
        let Some(session_ast) = doc.parsed() else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(uri) else {
            continue;
        };
        let Ok(mine) = rumoca_phase_parse::parse_to_ast(&text, uri) else {
            panic!("{uri}: HRW cannot parse a file the session parsed");
        };
        assert_eq!(
            serde_json::to_string(&mine).unwrap_or_default(),
            serde_json::to_string(session_ast).unwrap_or_default(),
            "{uri}: HRW's re-parse differs from the AST the session holds, so the \
             Parse tab would show something the compiler never saw",
        );
        compared += 1;
    }

    // **Non-vacuity.** Every `continue` above is a silent skip, and a session
    // that produced no readable documents would leave this green.
    assert!(
        compared >= 50,
        "only {compared} documents compared -- too few to have exercised the property",
    );
}

/// A **test model** compile carries no library source, and must not.
///
/// The pane reads a test model from its own path so live edits show; seeding the
/// cache from the compile would silently freeze the text at whatever was last
/// compiled, and an edited file that keeps rendering its old contents is a far
/// worse failure than the one being fixed.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_test_model_compile_carries_no_library_source() {
    let FromWorker::Compiled { library_source, .. } = compile_test_model_shared("RcCircuit") else {
        panic!("expected Compiled");
    };
    assert!(
        library_source.is_none(),
        "a test model\u{2019}s pane must keep reading from disk, or edits stop showing",
    );
}

/// **A broken test model must not poison the next compile.**
///
/// Found 2026-07-29 by auditing the front-end failure payloads. Name resolution runs
/// over the *whole session*, not just the requested model, and a test model that failed
/// to resolve leaves errors in the session's resolved-state cache. So loading a broken
/// model and then a good one made the good one report **the other file's error** --
/// which would have Claude diagnosing the wrong model entirely, the priority-1
/// failure in `docs/tech-debt.md`.
///
/// **The cause was HRW's, not Rumoca's.** It was diagnosed as a stale failure surviving
/// `remove_document` (`upstream-issues.md` #1) and mitigated by rebuilding the session.
/// Both were wrong: HRW was not removing the previous document at all. The removal
/// landed 2026-08-21, and the rebuild was withdrawn 2026-08-26 — see
/// `WorkerState::last_file_uri`. This test passed under the mitigation *and* the
/// fix, which is how the wrong one ran for five days. *(The paragraph here still
/// described the rebuild as the mitigation until the 2026-11-07 sweep.)*
///
/// Uses a **fresh** `WorkerState` rather than the shared one, so this cannot pass or
/// fail because of what other tests happened to compile first.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_broken_test_model_does_not_poison_the_next_compile() {
    let mut w = WorkerState::new();
    w.load_libraries(msl_roots()).expect("load MSL");
    let dir = format!("{}/test-models", env!("CARGO_MANIFEST_DIR"));
    let resolve_note = |w: &mut WorkerState, name: &str| -> (bool, String) {
        let path = PathBuf::from(format!("{dir}/{name}.mo"));
        match w.compile(&path, &|_: FromWorker| {}) {
            FromWorker::Compiled { stages, .. } => {
                let st = stages.get(StageKind::Resolve);
                (st.note_is_error(), st.note.clone().unwrap_or_default())
            }
            _ => panic!("expected Compiled for {name}"),
        }
    };

    let (failed, _) = resolve_note(&mut w, "CapacitorLoop");
    assert!(!failed, "CapacitorLoop resolves cleanly on its own");

    let (failed, note) = resolve_note(&mut w, "UndefinedRef");
    assert!(failed, "UndefinedRef references an undeclared name");
    assert!(note.contains("missingGain"), "and says which one: {note}");

    // The moment of truth: the same good test model, compiled after the broken one.
    let (failed, note) = resolve_note(&mut w, "CapacitorLoop");
    assert!(
        !failed,
        "a good model must not inherit the previous test model's failure: {note}",
    );
    assert!(
        !note.contains("missingGain"),
        "`missingGain` appears only in UndefinedRef.mo; leaking it here would have \
         Claude diagnosing the wrong file: {note}",
    );
}

/// A memoised compile equals a fresh one, stage for stage.
///
/// **This is the price of `docs/ideas.md` #48, paid deliberately.** Memoising
/// test models took the full suite from 375s to about 100s, but it *weakens* the
/// suite: before, the second test to ask for `Drivetrain` re-verified that
/// compiling it produced the same thing. Now it gets a copy of the first answer,
/// so nothing checks reproducibility, and a compiler that had become
/// non-deterministic would sail through a green run.
///
/// So one test keeps doing what the others stopped doing. It compares every
/// compilation stage's **emitted JSON** rather than a summary, because that tree
/// is what HRW renders, what the bridge publishes and what the fidelity checks
/// read -- a difference invisible there is invisible everywhere that matters.
///
/// **Two back-to-back uncached compiles, not memo-versus-fresh.** The first
/// version compared the memo against a fresh compile and failed on Resolve in
/// the full suite while passing alone — because those two compiles happen at
/// *different points in the session's life*, and what a compile sees depends on
/// what the session has already done. That difference is a property of the
/// session, not non-determinism, so the comparison could never have been stable.
///
/// **This used to say the shared session "accumulates every test model the suite
/// has touched", and that is not the mechanism** *(corrected 2026-08-21)*. The
/// session holds at most one test model document — `compile_target` removes the
/// previous one — so the carried-over state is the session's *resolved* state,
/// not a pile of documents. **Which part of it produces the difference is not
/// established here**; the observation that it differs is what this test is
/// built on, and that is unchanged.
/// Compiling twice in a row holds the session constant and isolates the property
/// actually at issue. *(The session-dependence itself was closed on 2026-12-17, when
/// the session came to hold one test model at a time; it was adjacent to upstream issue 1.)*
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn compiling_a_test_model_twice_is_reproducible() {
    let memoised = compile_test_model_uncached("Drivetrain");
    let fresh = compile_test_model_uncached("Drivetrain");

    let (
        FromWorker::Compiled {
            stages: a,
            def_index: da,
            ..
        },
        FromWorker::Compiled {
            stages: b,
            def_index: db,
            ..
        },
    ) = (&memoised, &fresh)
    else {
        panic!("expected Compiled from both");
    };

    for kind in StageKind::COMPILATION {
        let (sa, sb) = (a.get(*kind), b.get(*kind));
        assert_eq!(
            sa.outcome,
            sb.outcome,
            "{} outcome differs between a memoised and a fresh compile",
            kind.name(),
        );
        assert_eq!(
            sa.value.is_some(),
            sb.value.is_some(),
            "{} presence differs between a memoised and a fresh compile",
            kind.name(),
        );
        if sa.value != sb.value {
            panic!(
                "{} emits different JSON on a fresh compile — memoisation is hiding \
                 non-determinism, which is exactly what this test exists to catch",
                kind.name(),
            );
        }
    }
    assert_eq!(da.len(), db.len(), "def_index size differs");

    // Non-vacuity: comparing two empty pipelines proves nothing.
    assert!(
        StageKind::COMPILATION
            .iter()
            .filter(|k| a.get(**k).value.is_some())
            .count()
            >= 8,
        "expected a substantially compiled Drivetrain; got mostly empty stages",
    );
}

/// An unbalanced model reports its balance, not just "DAE construction failed".
///
/// #45 step 2. Until 2026-07-29 this failure path returned a bare informational
/// note while `error`, `error_code` and `diagnostics` sat in scope unused — making
/// the **most common Modelica authoring error** (declare a variable, forget its
/// equation) the least informative failure in the pipeline.
///
/// **This test is also the tripwire for the message-format parse.** The structured
/// counts are recovered from Rumoca's display string, because `rumoca-compile`
/// stringifies the typed `ToDaeError::Unbalanced` at its boundary. If that wording
/// changes, this fails loudly instead of the fields silently disappearing.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_unbalanced_model_reports_its_balance() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("UnbalancedShaft") else {
        panic!("expected Compiled");
    };

    // **`dae`, not `flatten` — corrected 2026-08-25.** This test was written on
    // 2026-07-29, when `flatten_stage` adopted the `FailedPhase::ToDae` error
    // because DAE construction had no tab of its own. It has had one since
    // 2026-08-03, and *both* stages rendered the payload until the C20 fix removed
    // the adoption. Everything this test is for is unchanged — the balance counts
    // survive, and the message-format parse keeps its tripwire — it was simply
    // reading them off the stage next door.
    let dae = &stages.dae;
    assert!(
        dae.note_is_error(),
        "a failed DAE construction is an error, not an info note"
    );
    let err = dae
        .value
        .as_ref()
        .and_then(|v| v.get("error"))
        .expect("the failure must carry a structured payload");

    assert_eq!(err["kind"], "dae_construction");
    // **The code lost its namespace on v0.10.0**: `rumoca::todae::ED001` is now the
    // bare `ED001`. Consistent across the release — resolve reports `ER002` and
    // `ER130` the same way — so this is Rumoca settling on a flat code vocabulary
    // rather than one stage changing its mind.
    //
    // Pinned as a whole string on purpose. A `contains("ED001")` would pass on the
    // namespaced form too, and the code is what a reader looks up, so HRW must
    // publish it exactly as Rumoca spells it — *publish Rumoca's own names*.
    assert_eq!(err["error_code"], "ED001");
    // 2 equations for 3 unknowns: `tau` is declared and never determined.
    assert_eq!(
        err["n_equations"], 2,
        "parsed from the message: {}",
        err["message"]
    );
    assert_eq!(
        err["n_unknowns"], 3,
        "parsed from the message: {}",
        err["message"]
    );
    assert_eq!(err["balance"], -1);
    assert!(
        err["reading"]
            .as_str()
            .is_some_and(|r| r.contains("nothing to determine it")),
        "the direction of the imbalance is the actionable half: {}",
        err["reading"],
    );

    // **And the stage before it must no longer claim the failure.** One pipeline
    // stop, one stage reporting it — the invariant
    // `the_corpus_outcome_matrix_is_unchanged` now holds for every test model.
    assert!(
        !stages.flatten.note_is_error(),
        "flatten did not fail \u{2014} reaching ToDae requires it to have succeeded",
    );
    assert!(
        stages.flatten.value.is_none(),
        "flatten must not carry a second copy of DAE construction's payload",
    );
}

/// **The stage that failed must not be the quietest one.**
///
/// On `UnbalancedShaft` every stage downstream of DAE construction said "not
/// reached (ToDae failed earlier)", and the DAE tab — the phase that actually
/// refused — rendered blank. The attribution was a leftover: `flatten_stage`
/// adopted the `FailedPhase::ToDae` error in 2026-07-29 because Flatten was then
/// the last tab before Structural, so **the succeeding stage reported the
/// failure and the failing stage reported nothing.**
///
/// Found by running `docs/fixture-labs/dae-construction.md`, whose
/// counterexample stop opens this tab expecting an explanation — the pane-is-a-
/// reporter rule reaching a pane that was already shipping.
///
/// **Checks the property, not the message**: any stage that produced no IR must
/// say something, and the one that failed must say at least as much as the ones
/// that merely never ran.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_dae_stage_explains_its_own_absence() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("UnbalancedShaft") else {
        panic!("expected Compiled");
    };

    let dae = &stages.dae;
    assert!(
        dae.note_is_error(),
        "DAE construction refused; its own tab must record that as an error, not silence",
    );
    let err = dae
        .value
        .as_ref()
        .and_then(|v| v.get("error"))
        .expect("the DAE tab must carry the structured payload of its own failure");
    assert_eq!(err["kind"], "dae_construction");
    // **The code lost its namespace on v0.10.0**: `rumoca::todae::ED001` is now the
    // bare `ED001`. Consistent across the release — resolve reports `ER002` and
    // `ER130` the same way — so this is Rumoca settling on a flat code vocabulary
    // rather than one stage changing its mind.
    //
    // Pinned as a whole string on purpose. A `contains("ED001")` would pass on the
    // namespaced form too, and the code is what a reader looks up, so HRW must
    // publish it exactly as Rumoca spells it — *publish Rumoca's own names*.
    assert_eq!(err["error_code"], "ED001");
    assert_eq!(err["n_equations"], 2);
    assert_eq!(err["n_unknowns"], 3);
    assert_eq!(err["balance"], -1);

    // The property. Every stage with no IR explains itself, and the DAE — the
    // one that failed — is not the silent member of that set.
    for &kind in StageKind::COMPILATION {
        let s = stages.get(kind);
        if s.value.is_some() {
            continue;
        }
        assert!(
            s.note.is_some(),
            "{} produced no IR and gave no reason — an empty pane with no note is \
             indistinguishable from a pane that is still loading",
            kind.name(),
        );
    }

    // Non-vacuity: this test model must actually fail where the test assumes.
    assert!(
        stages
            .structural
            .note
            .as_deref()
            .is_some_and(|n| n.contains("ToDae")),
        "UnbalancedShaft must still fail in ToDae, or this test is checking nothing",
    );
}

/// The balance parse yields nothing rather than something wrong.
#[test]
fn the_balance_parse_is_absent_rather_than_wrong() {
    assert_eq!(
        parse_unbalanced("unbalanced model: 2 equations, 3 unknowns (balance = -1)"),
        Some((2, 3, -1)),
    );
    // Any deviation returns None, so a reworded message loses the structured
    // fields and never invents them. A wrong number reads as authoritative — the
    // lesson of the `rank_deficiency` bug.
    assert!(parse_unbalanced("internal todae error: something else").is_none());
    assert!(
        parse_unbalanced("unbalanced model: two equations, 3 unknowns (balance = -1)").is_none()
    );
    assert!(parse_unbalanced("unbalanced model: 2 equations, 3 unknowns balance = -1").is_none());

    // **The v0.10.0 message, verbatim from `UnbalancedShaft`'s regenerated trace.**
    // It continues past the closing parenthesis with a role breakdown, which the
    // old `strip_suffix(')')` could not tolerate — so the parse declined on every
    // unbalanced model and the pane silently lost all four structured fields.
    assert_eq!(
        parse_unbalanced(
            "unbalanced model: 2 equations, 3 unknowns (balance = -1); \
             unknowns[state=2 algebraic=1 output=0 discrete_real=0 \
             discrete_value=0] equations[continuous=2 discrete_real=0 \
             b1c_definition=0]"
        ),
        Some((2, 3, -1)),
        "a trailing clause must not cost the counts",
    );

    // Tolerating a suffix must not become tolerating a missing parenthesis: the
    // balance still has to be delimited, or a reworded message could yield a
    // number parsed out of the breakdown that follows.
    assert!(
        parse_unbalanced("unbalanced model: 2 equations, 3 unknowns (balance = -1; junk").is_none(),
        "an unclosed parenthesis is still a deviation",
    );
}

/// A structural failure is reported **in terms of the source that declares the
/// unknown** (ideas #45) — which is usually not the opened file.
///
/// # This test used to assert the wrong answer, and passed
///
/// It read: *"'unknown `gnd.p.i`' tells Doug nothing about the model he wrote, while
/// 'line 9, `connect(src.n, gnd.p);`' is a diagnosis"*, and asserted exactly that
/// pair. **Both halves were false.** `gnd.p.i` is not declared on line 9 of
/// `CapacitorLoop.mo`; it is `flow SI.Current i` in the MSL's
/// `Electrical/Analog/Interfaces/Pin.mo`, and HRW was slicing the opened file for a span
/// that belongs to a library file. `worker::span_location` records the measurement
/// across the corpus.
///
/// **The line number agreed by coincidence.** The `Pin.mo` declaration is also on
/// line 9, so `line == 9` passed while naming a different file — which is why the
/// wrongness could only ever have been caught through `line_text`, and `line_text`
/// was being read out of the wrong file too. Two consistent wrong readings look
/// exactly like one right one.
///
/// So the assertions now name the file, and the former wrong answer is asserted
/// *against*: a location claiming the `connect` line fails this test rather than
/// passing it.
///
/// # Why `CapacitorLoop`
///
/// Because it is singular at Structural with exactly one unmatched unknown, which
/// makes the diagnostic claim small enough to pin exactly. *(The old reason given
/// here — that it "stays failed after index reduction" — is no longer true either:
/// 0.10.0's holonomic lane differentiates `v = p.v - n.v` and admits the system,
/// where 0.9.20 could not. That claim moved to the index-reduction tests, which
/// measure it.)*
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_structural_failure_names_the_source_line() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("CapacitorLoop") else {
        panic!("expected Compiled");
    };

    // **Structural only, since 2026-11-03.** Index Reduction is on
    // `worker::AWAITING_REMODEL` and publishes no IR, so this loop had nothing to
    // read for it. The property under test belongs to a singular-system *error
    // payload*, and the structural report still carries one — so the test keeps its
    // subject rather than being switched off. It is the index-reduction COPY of the
    // check that is blocked, not the check.
    {
        // Was a loop over `[("structural", …), ("index_reduction", …)]`; the second
        // is on `worker::AWAITING_REMODEL` and publishes no IR. Kept as a block with
        // `label` bound so the assertion messages below are unchanged — and so the
        // shape is still obviously one of a pair, for when the second returns.
        let (label, stage) = ("structural", &stages.structural);
        let err = stage
            .value
            .as_ref()
            .and_then(|v| v.get("error"))
            .unwrap_or_else(|| panic!("{label} should be singular for CapacitorLoop"));

        let locs = err
            .get("unmatched_unknown_locations")
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("{label} must carry unmatched_unknown_locations"));
        assert_eq!(locs.len(), 1, "{label}: one unmatched unknown");

        let entry = &locs[0];
        assert_eq!(entry["unknown"], "gnd.p.i", "{label}");
        let loc = &entry["location"];
        assert!(
            !loc.is_null(),
            "{label}: the unknown must have a source location"
        );

        // **The file, first.** A line number means nothing until the reader knows
        // which file it counts lines in, and that was the unstated assumption.
        // Compared on the tail only: the vendored MSL sits under an absolute path
        // that differs per machine, and separators are mixed.
        let file = loc["file"]
            .as_str()
            .unwrap_or_else(|| panic!("{label}: the location must name its file: {loc:?}"));
        assert_eq!(
            file, "hrw/vendor/msl/Modelica 4.1.0/Electrical/Analog/Interfaces/Pin.mo",
            "{label}: gnd.p.i is declared in the MSL Pin connector, not in the \
             opened file \u{2014} and the name must be workspace-relative, because this \
             value is committed to a public repository",
        );

        // `flow SI.Current i` is the whole diagnosis: the unknown no equation
        // determines is the current flowing into the ground pin, declared by the
        // library. Naming the opened file for it destroyed exactly this.
        assert_eq!(
            loc["excerpt"], "SI.Current i",
            "{label}: the excerpt must be the declaration: {loc:?}",
        );
        assert!(
            loc["line_text"]
                .as_str()
                .is_some_and(|t| t.contains("flow SI.Current i")),
            "{label}: line_text must be quotable, from the declaring file: {loc:?}",
        );

        // **Must-fire half.** The answer this test used to assert is now a
        // failure, so a regression to opened-file-slicing cannot pass again.
        assert!(
            !loc["line_text"]
                .as_str()
                .is_some_and(|t| t.contains("connect(")),
            "{label}: this is the opened file's connect line \u{2014} the span was \
             resolved against the wrong file: {loc:?}",
        );
    }
}

/// **The resolver refuses a span belonging to another file**, which is the property
/// four call sites were documented as having and none of them had.
///
/// A unit test rather than a corpus walk, because the thing under test is one
/// comparison and the failure it prevents is silent: byte offsets into file A sliced
/// out of file B produce a location that looks exactly like a correct one. The two
/// texts here are the same length on purpose, so the old length-only guard would
/// have let the foreign span through — that is precisely how the `Drivetrain` and
/// `CapacitorLoop` wrong answers survived, and it is why asserting `None` for an
/// *out-of-range* span alone would have proved nothing.
#[test]
fn the_span_resolver_refuses_a_foreign_span() {
    let mine = crate::worker::SpanFile::opened_file("Mine.mo", "model M\n  Real x;\nend M;\n");
    let theirs = rumoca_core::source_id_for_name("Theirs.mo");
    let ours = rumoca_core::source_id_for_name("Mine.mo");

    // In range for both texts, so only the identity check can refuse it.
    let foreign = rumoca_core::Span::from_offsets(theirs, 10, 16);
    assert!(
        crate::worker::span_to_location(mine, &foreign).is_none(),
        "a span from another file must not be resolved against this one",
    );

    let own = rumoca_core::Span::from_offsets(ours, 10, 16);
    let located = crate::worker::span_to_location(mine, &own)
        .expect("a span naming this file resolves in it");
    assert_eq!(located["file"], "Mine.mo", "the location names its file");
    assert_eq!(located["excerpt"], "Real x", "and slices the right bytes");
    assert_eq!(located["line"], 2);
}

/// **A published source name is workspace-relative**, so no committed artifact
/// carries the absolute path of the machine that produced it.
///
/// Two independent reasons, and each is enough on its own: this repository is public
/// and an absolute path under a home directory names an account, and a committed
/// trace that quotes a file has to be checkable on a different machine.
///
/// The out-of-workspace case is the one worth pinning rather than assuming: a scratch
/// test model lives under the system temp directory, whose parent chain is exactly where
/// an account name sits.
#[test]
fn a_published_source_name_is_relative_to_the_workspace() {
    use crate::worker::portable_source_name;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate dir has a parent")
        .to_string_lossy()
        .to_string();

    // The shape the source map actually hands back: an absolute root joined to
    // relative parts by different code, so the separators are mixed.
    let msl = format!("{root}\\hrw/vendor/msl\\Modelica 4.1.0\\Electrical\\Analog\\Basic\\X.mo");
    assert_eq!(
        portable_source_name(&msl),
        "hrw/vendor/msl/Modelica 4.1.0/Electrical/Analog/Basic/X.mo",
        "an in-workspace path keeps everything below the root, with one separator",
    );
    assert_eq!(
        portable_source_name(&format!("{root}/hrw/test-models/Drivetrain.mo")),
        "hrw/test-models/Drivetrain.mo",
    );

    // Case-insensitive, because Windows paths are and the two halves of a joined
    // name can disagree.
    assert_eq!(
        portable_source_name(&format!("{}/hrw/test-models/A.mo", root.to_uppercase())),
        "hrw/test-models/A.mo",
        "a drive letter or directory in different case still matches the root",
    );

    // Outside the workspace: the last two components, and nothing above them.
    let scratch = portable_source_name("C:\\Users\\someone\\AppData\\Local\\Temp\\xy\\Probe.mo");
    assert_eq!(scratch, "xy/Probe.mo");
    assert!(
        !scratch.contains("Users") && !scratch.contains("someone"),
        "the parent chain of an out-of-workspace path must not be published: {scratch}",
    );
}

/// **No committed trace names a path outside the workspace.**
///
/// The guard rather than the policy: `portable_source_name` is the one place that
/// decides, and this is what fails if a new publisher bypasses it.
///
/// # What this covers, and the one thing it deliberately does not
///
/// It covers the path fields **HRW itself authors** — every `file` value anywhere in
/// a committed trace, `dae.json` included since 2026-11-04. One kind of absolute path
/// remains in the notebook, and it is named here rather than left to look like
/// coverage:
///
/// **Rumoca's own rendered messages.** `UnclosedModel/trace/parse.json` carries a
/// miette-rendered parse error that embeds the source path it was given. Rewriting it
/// would be editing what the compiler said, and `tools/gen_trace.rs` records a
/// decision of 2026-08-16 declining exactly that — *"that changes which file the
/// string names"*. So `message` and `note` are exempt, and the tension between that
/// decision and keeping a public repository free of a home directory is Doug's to
/// settle, not this test's.
///
/// # `dae.json` was the second exclusion and no longer is
///
/// It was exempt because `Stage::from_ser` serializes the whole `Dae`, a `Dae` owns
/// its `SourceMap`, and that map serializes every registered file's name *and*
/// contents — so each trace embedded the entire vendored MSL. Measured 2026-11-04:
/// **2556 files and 15.25 MiB of embedded text per trace, 342.6 MiB across 24 files,
/// 320.0 MiB (93.4 %) of it that text**, with the account name appearing 2556 times
/// in each. Doug ruled the same day; `worker::replace_source_map_with_a_portable_index`
/// publishes an id-to-file index instead, so the exemption and the `dae.json` skip
/// both went.
///
/// *(The figure first reported for this was "2863 absolute paths" in one file. The
/// measured count is 2556, one per registered source; the first number was a raw text
/// count and is not reproducible. It changed nothing about the decision.)*
#[test]
fn no_committed_trace_names_a_path_outside_the_workspace() {
    let notebook =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
    let mut offenders: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut files_seen = 0usize;

    /// Is this an absolute path rather than a workspace-relative one?
    fn is_absolute(value: &str) -> bool {
        value.starts_with('/')
            || value
                .as_bytes()
                .get(1)
                .is_some_and(|&b| b == b':' && value.as_bytes()[0].is_ascii_alphabetic())
    }

    let mut dirs = vec![notebook.clone()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            checked += 1;
            let shown = path.strip_prefix(&notebook).unwrap_or(&path).display();

            let mut stack = vec![&value];
            while let Some(node) = stack.pop() {
                match node {
                    serde_json::Value::Array(items) => stack.extend(items),
                    serde_json::Value::Object(map) => {
                        if let Some(serde_json::Value::String(named)) = map.get("file") {
                            files_seen += 1;
                            if is_absolute(named) {
                                offenders.push(format!("{shown}: file = {named:?}"));
                            }
                        }
                        stack.extend(map.values());
                    }
                    _ => {}
                }
            }
        }
    }

    assert!(
        checked > 0,
        "no committed trace files were parsed, so this check proves nothing",
    );
    assert!(
        files_seen > 0,
        "no `file` value was found in any committed trace, so this check examined \
         nothing \u{2014} either the key was renamed or the locations stopped being \
         published",
    );
    assert!(
        offenders.is_empty(),
        "{} committed `file` value(s) name an absolute path \u{2014} this repository \
         is public, and a committed trace must be checkable on another machine:\n  {}",
        offenders.len(),
        offenders.join("\n  "),
    );
}

/// **The DAE stage indexes its sources and publishes no source text.**
///
/// `worker::replace_source_map_with_a_portable_index` carries why this exists; what
/// follows is why the test has the shape it has, since three of its assertions exist
/// to fail rather than to pass.
///
/// # The silence this makes impossible
///
/// `source_map` is a key `Dae`'s `Serialize` owns. If upstream renames it, the
/// replacement finds nothing, replaces nothing, and **15.25 MiB of vendored MSL
/// returns to every trace** — nothing on screen changes, no stage reports an error,
/// and the next `gen_trace -- --all` quietly re-commits 342.6 MiB. So the shape
/// assertions below are not redundant with the size one: the size could also be met
/// by publishing nothing at all, and `registered_files` and the completeness walk are
/// what distinguish *indexed* from *discarded*.
///
/// # Why completeness is checked, not assumed
///
/// The index is the **referenced subset**, so a span whose `source` has no entry is
/// unreadable — the exact wrong-negative this project keeps meeting, since a missing
/// entry looks like a file that was never registered. The walk asserts every `source`
/// id in the published document resolves, and `seen > 0` keeps that from passing
/// vacuously on a DAE with no spans.
///
/// `Drivetrain` is the subject because it references 28 files where most test models
/// reference one, so the completeness check has real work to do.
#[test]
fn the_dae_stage_indexes_its_sources_and_publishes_no_source_text() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("Drivetrain") else {
        panic!("expected Compiled");
    };
    let value = stages
        .dae
        .value
        .as_ref()
        .expect("Drivetrain must produce a DAE");

    let node = value
        .get("source_map")
        .unwrap_or_else(|| panic!("the DAE must publish a source_map node: {:?}", keys(value)));
    // Keys, never the node. Printing the node here dumped 15.5 MiB of vendored MSL
    // into the failure output when this assertion was first proved to fire, which is
    // a true report nobody can read.
    assert!(
        node.get("hrw_note").and_then(|v| v.as_str()).is_some(),
        "the node must say in its own text that HRW published it, not Rumoca; its \
         keys are {:?}",
        keys(node),
    );

    // The MSL is registered as one source root, so this is in the thousands. It is
    // the evidence that the real map was consulted rather than an empty one.
    let registered = node
        .get("registered_files")
        .and_then(|v| v.as_u64())
        .expect("registered_files must be published");
    assert!(
        registered > 1000,
        "registered_files = {registered}, so the vendored MSL was not registered \u{2014} \
         this compile is not the one this test is about",
    );

    let files = node
        .get("files")
        .and_then(|v| v.as_array())
        .expect("files must be an array");
    assert!(!files.is_empty(), "Drivetrain's spans name files");
    assert!(
        files.len() < registered as usize,
        "the index is the referenced subset, not the whole registry: {} of {registered}",
        files.len(),
    );

    let mut by_id: std::collections::BTreeMap<u64, &str> = std::collections::BTreeMap::new();
    for entry in files {
        // An **object**, not Rumoca's `(id, name, text)` triple. That is what proves
        // the text-bearing wire shape is gone rather than merely emptied.
        let id = entry
            .get("source_id")
            .and_then(crate::bridge::wide_id)
            .unwrap_or_else(|| panic!("each entry needs a source_id: {entry:?}"));
        let named = entry
            .get("file")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("each entry needs a file: {entry:?}"));
        assert!(
            entry
                .get("content_bytes")
                .and_then(|v| v.as_u64())
                .is_some(),
            "each entry needs content_bytes: {entry:?}",
        );
        assert!(
            !named.starts_with('/')
                && !named
                    .as_bytes()
                    .get(1)
                    .is_some_and(|&b| b == b':' && named.as_bytes()[0].is_ascii_alphabetic()),
            "a published file name must be workspace-relative: {named:?}",
        );
        by_id.insert(id, named);
    }

    // Every span in the published document must resolve against the index.
    let mut seen = 0usize;
    let mut unresolved: Vec<u64> = Vec::new();
    let mut stack = vec![value];
    while let Some(current) = stack.pop() {
        match current {
            serde_json::Value::Array(items) => stack.extend(items),
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    if key == "source"
                        && let Some(id) = crate::bridge::wide_id(child)
                    {
                        seen += 1;
                        if !by_id.contains_key(&id) {
                            unresolved.push(id);
                        }
                    }
                    stack.push(child);
                }
            }
            _ => {}
        }
    }
    assert!(
        seen > 0,
        "no span was found in the published DAE, so completeness was not tested \
         \u{2014} either spans stopped being published or `source` was renamed",
    );
    unresolved.sort_unstable();
    unresolved.dedup();
    assert!(
        unresolved.is_empty(),
        "{} source id(s) in the published DAE resolve to no indexed file, so those \
         spans cannot be read: {unresolved:?}",
        unresolved.len(),
    );

    // The size, last: 15.25 MiB of embedded MSL text per trace was the defect.
    let bytes = serde_json::to_vec(value)
        .expect("the DAE value serializes")
        .len();
    assert!(
        bytes < 4 * 1024 * 1024,
        "the published DAE is {:.1} MiB; it carried 15.25 MiB of vendored MSL text \
         before 2026-11-04 and must not again",
        bytes as f64 / 1_048_576.0,
    );
}

/// The top-level keys of a JSON object, for a failure message.
fn keys(value: &serde_json::Value) -> Vec<&str> {
    value
        .as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

/// Does `text` name a workspace root — this machine's, or ANY machine's?
///
/// `root` is this machine's root and `top_dirs` the workspace's own top-level
/// directory names (`hrw`, `crates`, …), both already lowercase with `/` separators,
/// as `text` must be.
///
/// **This machine's root alone is not enough, and that was a defect** (found
/// 2026-11-26, the first run on a second machine). The committed traces are generated
/// on whichever machine ran `gen_trace`, so on the Fedora XPS the needle was
/// `/home/…/rumoca` while the traces quote `c:/users/…/rumoca`: the privacy half
/// checked nothing and the must-fire half failed. So a root is also recognised by its
/// SHAPE — an absolute path (`/…` or a drive `x:/…`) that continues into one of the
/// workspace's own top-level directories. Relative paths (`hrw/test-models/…`) and URLs
/// (`https://…/hrw/…`) are not absolute and do not match.
fn names_a_workspace_root(text: &str, root: &str, top_dirs: &[String]) -> bool {
    if text.contains(root) {
        return true;
    }
    // Characters that end a path token in rendered text, JSON-escaped or not.
    let ends_token = |c: char| c.is_whitespace() || "\"'`[(<,=".contains(c);
    top_dirs.iter().any(|dir| {
        let needle = format!("/{dir}/");
        text.match_indices(&needle).any(|(at, _)| {
            let start = text[..at].rfind(ends_token).map_or(0, |i| i + 1);
            let prefix = &text[start..at];
            let b = prefix.as_bytes();
            let unix = b.len() > 1 && b[0] == b'/';
            let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/';
            unix || drive
        })
    })
}

/// The detector finds a root by shape on either OS, and never in a relative path or
/// a URL — so the test below neither misses another machine's traces nor flags the
/// repository-relative paths every trace legitimately carries.
#[test]
fn names_a_workspace_root_recognises_any_machines_root_and_nothing_else() {
    let dirs = ["hrw".to_owned(), "crates".to_owned()];
    let here = "/home/someone/dev/rumoca";
    for named in [
        "/home/someone/dev/rumoca", // this machine's, exactly
        "╭─[c:/users/someone/repos/rumoca/hrw/test-models/x.mo:11:1]", // a Windows root
        "at /opt/build/rumoca/crates/rumoca-core/src/lib.rs", // another Unix root
    ] {
        assert!(
            names_a_workspace_root(named, here, &dirs),
            "must name a root: {named}"
        );
    }
    for clean in [
        "hrw/test-models/x.mo",
        "https://github.com/someone/rumoca/blob/main/hrw/src/app.rs",
        "see crates/rumoca-core/src/lib.rs",
        "/hrw/ alone is not a root",
    ] {
        assert!(
            !names_a_workspace_root(clean, here, &dirs),
            "must not: {clean}"
        );
    }
}

/// The two committed strings that name a workspace root, each one Rumoca's own
/// rendered message rather than a path HRW chose to publish.
///
/// A baseline rather than a blanket exemption for `message` and `note`: a *new*
/// rendered message carrying a path should fail and be justified, not be waved
/// through by a rule written for these two.
const RENDERED_MESSAGES_NAMING_THE_ROOT: [(&str, &str); 2] = [
    ("UnclosedModel/trace/parse.json", "message"),
    ("UnclosedModel/trace/manifest.json", "note"),
];

/// **No committed trace names this machine's workspace root**, except the two
/// rendered compiler messages above.
///
/// # Why this exists beside the `file`-value walk
///
/// `no_committed_trace_names_a_path_outside_the_workspace` checks the fields HRW
/// authors, and on 2026-11-04 it passed over `dae.json` **while `dae.json` held
/// 56,232 absolute paths** — because Rumoca's source map serializes its entries as
/// `(id, name, text)` *arrays*, so there was no `file` key to find. A green check and
/// a false claim, which is this project's recurring shape: the walk measured the
/// right thing and the wrong unit.
///
/// So this one asks the privacy question directly — does the published text contain
/// the root at all — and is therefore indifferent to which key, shape or nesting a
/// path arrives under. **The needles are derived — this machine's root from
/// `CARGO_MANIFEST_DIR`, and any other machine's by shape from the workspace's own
/// top-level directories** (`names_a_workspace_root`) — never written down: this
/// repository is public, and a test that hardcoded the account name would be the
/// thing it is checking for.
///
/// # What a failure means
///
/// Not that the trace is wrong — that it is not portable. A committed trace quotes
/// files so a later reader can check the quote, and a path under a home directory
/// cannot be checked on another machine and names its owner in a public repository.
#[test]
fn no_committed_trace_mentions_the_workspace_root() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let notebook = manifest.join("docs/test-model-notebook");
    let root = manifest
        .parent()
        .expect("the crate directory has a parent")
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    assert!(
        root.len() > 3,
        "the workspace root came out as {root:?}, so this check has no needle",
    );
    let workspace = manifest.parent().expect("the crate directory has a parent");
    let top_dirs: Vec<String> = std::fs::read_dir(workspace)
        .expect("the workspace root is readable")
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert!(
        ["hrw", "crates"]
            .iter()
            .all(|d| top_dirs.iter().any(|t| t == d)),
        "the shape needle needs the workspace's own directories, found {top_dirs:?}",
    );

    let mut offenders: Vec<String> = Vec::new();
    let mut exempt_seen: Vec<String> = Vec::new();
    let mut strings_seen = 0usize;

    let mut dirs = vec![notebook.clone()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let shown = path
                .strip_prefix(&notebook)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");

            // (node, the key it sits under) — the key is what decides exemption.
            let mut stack: Vec<(&serde_json::Value, &str)> = vec![(&value, "")];
            while let Some((node, key)) = stack.pop() {
                match node {
                    serde_json::Value::Array(items) => {
                        stack.extend(items.iter().map(|item| (item, key)));
                    }
                    serde_json::Value::Object(map) => {
                        stack.extend(map.iter().map(|(k, v)| (v, k.as_str())));
                    }
                    serde_json::Value::String(s) => {
                        strings_seen += 1;
                        // Separators are mixed in these names and case can differ
                        // between halves joined by different code, so compare the
                        // same normalized form the needle is in.
                        let normalized = s.replace('\\', "/").to_lowercase();
                        if names_a_workspace_root(&normalized, &root, &top_dirs) {
                            let here = format!("{shown}: {key}");
                            if RENDERED_MESSAGES_NAMING_THE_ROOT
                                .iter()
                                .any(|&(file, k)| file == shown && k == key)
                            {
                                exempt_seen.push(here);
                            } else {
                                offenders.push(here);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    assert!(
        strings_seen > 0,
        "no string was examined in any committed trace, so this check proves nothing",
    );
    offenders.sort_unstable();
    offenders.dedup();
    assert!(
        offenders.is_empty(),
        "{} committed trace string(s) name a workspace root \u{2014} this \
         repository is public, and a committed trace must be checkable on another \
         machine:\n  {}",
        offenders.len(),
        offenders.join("\n  "),
    );
    // Must-fire: the exemptions are a measured baseline, so losing them silently
    // would mean this test was passing over a notebook that no longer contains the
    // case it was written around.
    exempt_seen.sort_unstable();
    exempt_seen.dedup();
    assert_eq!(
        exempt_seen.len(),
        RENDERED_MESSAGES_NAMING_THE_ROOT.len(),
        "expected exactly the known rendered messages to name the root, found {exempt_seen:?}",
    );
}

/// A diagnostic label pointing into a **library** file carries no location.
///
/// The weaker half of the same property: the diagnostics path is reached from
/// `PhaseResult::Failed`, where no `Dae` exists and so no source map does either, so
/// it is told the opened file and can only refuse everything else. `null` is the right
/// answer there — the alternative, as `worker::span_location` measures, is a line
/// number for the wrong file.
///
/// # Why this builds its diagnostics rather than compiling an opened file
///
/// It was written as a corpus walk over `TwoLoops`, whose compile is almost entirely
/// MSL complaints — and **its must-fire check fired immediately**: the compile
/// published no diagnostic *labels* at all, because `model_diagnostics_to_json`
/// partitions library errors into a deduplicated `library_errors` summary that
/// carries no labels. So there was nothing for the walk to examine and the test
/// would have reported success over an empty set as soon as the must-fire guard was
/// relaxed.
///
/// Constructing the pair directly tests the claim instead of hoping the corpus
/// happens to exhibit it. Both labels sit on **one** diagnostic, which is the case
/// the partition cannot filter: a diagnostic whose primary label is the opened file's
/// own, carrying a secondary label into a library file.
#[test]
fn a_library_label_has_no_location() {
    let text = "model M\n  Real x;\nend M;\n";
    let mine = rumoca_core::source_id_for_name("Mine.mo");
    let theirs = rumoca_core::source_id_for_name("Library.mo");

    let diagnostic = rumoca_core::Diagnostic {
        severity: rumoca_core::DiagnosticSeverity::Error,
        code: None,
        message: "two labels, two files".to_owned(),
        labels: vec![
            rumoca_core::Label {
                span: rumoca_core::Span::from_offsets(mine, 10, 16),
                message: Some("here".to_owned()),
                primary: true,
            },
            rumoca_core::Label {
                // In range for the opened file text too, so only the identity check
                // can refuse it — the shape that produced the wrong answers.
                span: rumoca_core::Span::from_offsets(theirs, 10, 16),
                message: Some("and in the library".to_owned()),
                primary: false,
            },
        ],
        notes: Vec::new(),
    };

    let json = crate::worker::diagnostics_to_json(
        std::slice::from_ref(&diagnostic),
        crate::worker::SpanFile::opened_file("Mine.mo", text),
        None,
    );
    let labels = json[0]["labels"].as_array().expect("labels array");
    assert_eq!(labels.len(), 2, "both labels survive: {json}");

    assert_eq!(
        labels[0]["location"]["file"], "Mine.mo",
        "the opened file's own label resolves: {json}",
    );
    assert_eq!(labels[0]["location"]["excerpt"], "Real x");
    assert!(
        labels[1]["location"].is_null(),
        "a label in another file must carry no location, because this path is given \
         only the opened file and cannot read the file the span names: {json}",
    );
}

/// **Given the compile's source map, a library label resolves in its own file** — and
/// still never in the opened file's (2026-11-07, open item 3). The Resolve path passes
/// `ModelDiagnostics.source_map`, which HRW used to drop.
///
/// The library span is in range for the opened file text as well, so a resolver that fell
/// back to the opened file would produce a confident wrong excerpt; the assertion on the
/// excerpt is what tells "its own file" from "the opened file".
#[test]
fn a_library_label_resolves_in_its_own_file_when_the_map_is_given() {
    let text = "model M\n  Real x;\nend M;\n";
    let library = "package L\n  Real lib_y;\nend L;\n";
    let mut map = rumoca_core::SourceMap::new();
    let theirs = map.add("Library.mo", library);
    let mine = rumoca_core::source_id_for_name("Mine.mo");
    // A third file the map does not hold: still refused.
    let unknown = rumoca_core::source_id_for_name("Elsewhere.mo");

    let label = |span, primary| rumoca_core::Label {
        span,
        message: None,
        primary,
    };
    let diagnostic = rumoca_core::Diagnostic {
        severity: rumoca_core::DiagnosticSeverity::Error,
        code: None,
        message: "three labels, three files".to_owned(),
        labels: vec![
            label(rumoca_core::Span::from_offsets(mine, 10, 16), true),
            label(rumoca_core::Span::from_offsets(theirs, 12, 22), false),
            label(rumoca_core::Span::from_offsets(unknown, 10, 16), false),
        ],
        notes: Vec::new(),
    };

    let json = crate::worker::diagnostics_to_json(
        std::slice::from_ref(&diagnostic),
        crate::worker::SpanFile::opened_file("Mine.mo", text),
        Some(&map),
    );
    let labels = json[0]["labels"].as_array().expect("labels array");
    assert_eq!(labels[0]["location"]["excerpt"], "Real x", "{json}");
    assert_eq!(labels[1]["location"]["file"], "Library.mo", "{json}");
    assert_eq!(
        labels[1]["location"]["excerpt"], "Real lib_y",
        "the library label must be read from the library's text: {json}",
    );
    assert!(
        labels[2]["location"].is_null(),
        "a file in neither the opened file nor the map is still refused: {json}",
    );
}

/// **`DaeCounts::continuous_scalar_rows` is the incidence's `n_eq`, on every test model**,
/// and the Index Reduction stage publishes it as `n_equations` on both sides.
///
/// Found 2026-11-07 when the reduced system was wired into the fidelity checks: F3 read
/// `ArrayFamily / IndexReduction: n_equations = 0, incidence says 8`. The worker had
/// filled `before`/`after.n_equations` from `continuous_equations` — Rumoca's residual
/// arena, which holds no structured family — overwriting the Structural report's own
/// correct 8. The same count fed the survey's `n_equations` column and both size caps.
///
/// Checked against the **published** incidence, so the count and the matrix a reader
/// sees cannot disagree; `ArrayFamily` is asserted by name so the family case cannot
/// silently drop out of the corpus.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles the whole test-model corpus; run with --features slow-tests"
)]
fn the_scalar_row_count_is_the_published_incidence_on_every_test_model() {
    let dir = PathBuf::from(crate::manifest_path!("test-models"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("test-models")
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    let mut compared = 0;
    let mut saw_a_family = false;
    for name in &names {
        let FromWorker::Compiled { stages, dae, .. } = compile_test_model_shared(name) else {
            panic!("{name}: expected Compiled");
        };
        let (Some(dae), Some(structural)) = (dae.as_ref(), stages.structural.value.as_ref()) else {
            continue;
        };
        let Some(n_eq) = structural["incidence"]["n_eq"].as_u64() else {
            continue;
        };
        let counts = crate::dae_counts::DaeCounts::of(dae);
        assert_eq!(
            counts.continuous_scalar_rows as u64, n_eq,
            "{name}: scalar rows {} vs the published incidence's {n_eq}",
            counts.continuous_scalar_rows,
        );
        if let Some(ir) = stages.index_reduction.value.as_ref() {
            assert_eq!(
                ir["before"]["n_equations"].as_u64(),
                Some(n_eq),
                "{name}: before"
            );
            if !ir["after"].is_null() {
                assert_eq!(
                    ir["after"]["n_equations"], ir["after"]["incidence"]["n_eq"],
                    "{name}: after's count and its own incidence",
                );
            }
        }
        if counts.continuous_families > 0 {
            saw_a_family = true;
        }
        if name == "ArrayFamily" {
            assert_eq!(
                counts.continuous_equations, 0,
                "the arena count misses the family"
            );
            assert_eq!(counts.continuous_scalar_rows, 8);
        }
        compared += 1;
    }
    assert!(compared >= 15, "only {compared} test models compared");
    assert!(
        saw_a_family,
        "no test model has a structured family; ArrayFamily went missing"
    );
}

/// Rank deficiency comes from the **error's own** counts, not from whatever
/// incidence the caller happened to pass.
///
/// Regression test for a wrong number found 2026-07-29. The field used to read
/// `inc.n_eq.max(inc.n_var) - n_matched`, and `index_reduction_stage` passes the
/// *raw* incidence while its error describes the *reduced* system — so
/// `CapacitorLoop` reported a deficiency of **7** (14 raw equations minus 7
/// reduced matches) where the truth is 1.
///
/// A wrong number is worse than a missing one: it reads as authoritative, and
/// Claude would have quoted it straight into an answer.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn rank_deficiency_is_consistent_with_its_own_counts() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("CapacitorLoop") else {
        panic!("expected Compiled");
    };
    // **Structural only, since 2026-11-03.** Index Reduction is on
    // `worker::AWAITING_REMODEL` and publishes no IR, so this loop had nothing to
    // read for it. The property under test belongs to a singular-system *error
    // payload*, and the structural report still carries one — so the test keeps its
    // subject rather than being switched off. It is the index-reduction COPY of the
    // check that is blocked, not the check.
    {
        // Was a loop over `[("structural", …), ("index_reduction", …)]`; the second
        // is on `worker::AWAITING_REMODEL` and publishes no IR. Kept as a block with
        // `label` bound so the assertion messages below are unchanged — and so the
        // shape is still obviously one of a pair, for when the second returns.
        let (label, stage) = ("structural", &stages.structural);
        let err = stage
            .value
            .as_ref()
            .and_then(|v| v.get("error"))
            .expect(label);
        let n_eq = err["n_equations"].as_u64().expect("n_equations");
        let n_var = err["n_unknowns"].as_u64().expect("n_unknowns");
        let n_matched = err["n_matched"].as_u64().expect("n_matched");
        let deficiency = err["rank_deficiency"].as_u64().expect("rank_deficiency");
        assert_eq!(
            deficiency,
            n_eq.max(n_var) - n_matched,
            "{label}: deficiency must follow from the counts beside it",
        );
        assert_eq!(
            deficiency, 1,
            "{label}: CapacitorLoop is one short, before and after"
        );
    }
}

/// A **singular** structural report still produces a matching animation, and
/// that animation ends on the failure (ideas #44).
///
/// This is the claim the #44 fix rests on. Until 2026-07-29 the `Matching ▶`
/// sub-tab was hidden whenever the Structural stage was singular, so the one
/// view that shows *why* a rank deficiency exists was unreachable exactly when
/// it mattered. Nothing had to be built to fix it — the trace already emits
/// `MatchingStep::EquationFailed` and the view already paints the failed row —
/// but nothing tested it either, which is how it stayed hidden.
///
/// Guards two regressions: `from_report` learning to bail on a report that
/// carries an `error`, and the trace stopping short instead of recording the
/// give-up.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_singular_report_still_animates_and_ends_on_the_failure() {
    use rumoca_phase_structural::MatchingStep;

    let FromWorker::Compiled {
        stages,
        matching_frames,
        ..
    } = compile_test_model_shared("MotorWithBrake")
    else {
        panic!("expected Compiled");
    };
    let report = stages
        .structural
        .value
        .as_ref()
        .expect("a structural report");
    assert!(
        report.get("error").is_some(),
        "MotorWithBrake's raw structural stage is expected to be singular",
    );

    let mat = crate::incidence_view::IncidenceMatrix::from_report(report)
        .expect("a singular report still carries an incidence matrix");
    // **The compile's own steps, which is the point of the test.** This
    // re-derived the matching from the published matrix; the pane shows the
    // matching that *failed*, and whether that reaches the animation on the
    // singular path is exactly what is being checked. A re-derivation could
    // have agreed while the real path delivered nothing.
    let anim =
        crate::matching_anim::MatchingAnimation::from_captured_frames(&mat, &matching_frames)
            .expect("the singular run's steps address its own incidence matrix");

    let failures = anim.failed_equations();
    assert_eq!(
        failures.len(),
        1,
        "a deficiency of 1 means exactly one equation gives up: {failures:?}",
    );

    let progress = anim
        .match_progress()
        .expect("a recorded animation has frames, so progress is known");
    assert_eq!(progress, (47, 48), "47 of 48 matched");

    // The give-up must be *recorded*, not merely implied by the count.
    assert!(
        anim.steps()
            .iter()
            .any(|s| matches!(s, MatchingStep::EquationFailed(_))),
        "the trace must record the equation it gave up on",
    );
}

/// The connection-expansion replay reaches HRW with real frames (MLS §9).
///
/// End to end through the worker for the same reason the `pre()` test is:
/// the interesting part is **where the frames come from**.
///
/// Until 2026-08-04 they came from a replay — HRW re-ran instantiate +
/// typecheck + flatten with an observer, because the session's compile
/// flattened without one. Get that sequence wrong (skip the typecheck, use
/// different `FlattenOptions`) and the result was silently zero frames, or
/// frames describing a flatten that never happened.
///
/// They now come from **the compile itself**, through
/// `rumoca-phase-flatten`'s capture scope. This test still earns its keep:
/// it is what proves the scope is opened and taken around the right call, and
/// a non-zero count here is the only evidence the animation is fed at all.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn connection_frames_reach_hrw_from_the_real_compile() {
    use rumoca_phase_flatten::connections::trace::ConnectionStep;

    let FromWorker::Compiled {
        connection_frames, ..
    } = compile_test_model_shared("RcCircuit")
    else {
        panic!("expected Compiled");
    };
    assert!(
        !connection_frames.is_empty(),
        "RcCircuit wires four components together with connect()",
    );

    // Bookends, so a truncated trace is not mistaken for a short model.
    assert!(
        matches!(
            connection_frames.first().map(|f| &f.step),
            Some(ConnectionStep::Start { .. }),
        ),
        "{:?}",
        connection_frames.first(),
    );
    let Some(ConnectionStep::Complete {
        sets,
        equations_added,
    }) = connection_frames.last().map(|f| f.step.clone())
    else {
        panic!(
            "last frame must be Complete: {:?}",
            connection_frames.last()
        );
    };
    assert!(sets > 0, "an RC circuit has connection sets");
    assert!(equations_added > 0, "and they produce equations");

    // The asymmetry must be present in a real model, not just in the unit
    // test's hand-built frames: some potential set yields more than one
    // equation, and every flow set yields exactly one.
    let generated: Vec<(&str, usize, usize)> = connection_frames
        .iter()
        .filter_map(|f| match &f.step {
            ConnectionStep::EquationsGenerated {
                kind,
                set_size,
                equations_added,
                ..
            } => Some((*kind, *set_size, *equations_added)),
            _ => None,
        })
        .collect();
    assert!(
        generated
            .iter()
            .any(|(k, n, e)| *k == "potential" && *n > 2 && *e == n - 1),
        "a potential set of n must yield n-1 equalities: {generated:?}",
    );
    assert!(
        generated
            .iter()
            .filter(|(k, ..)| *k == "flow")
            .all(|(_, _, e)| *e == 1),
        "every flow set yields exactly one sum-to-zero equation: {generated:?}",
    );

    // The running total must land on what Complete reported.
    assert_eq!(
        connection_frames.last().unwrap().equations_so_far,
        equations_added,
        "the running count and the Complete frame must agree",
    );

    // **The lane view's grouping agrees with Rumoca's own set count.**
    //
    // `Lanes` groups frames by kind for display, which is presentation — but a
    // grouping that dropped or duplicated a set would be presenting a different
    // decomposition than the compiler built, and would look entirely plausible.
    // Comparing against the `Complete` frame's `sets` is the check that cannot be
    // satisfied by a well-formed mistake: the number comes from Rumoca, not from
    // counting the same frames a second way.
    let lanes = crate::connection_anim::Lanes::upto(
        &connection_frames,
        connection_frames.len().saturating_sub(1),
    );
    let declared_sets = connection_frames
        .iter()
        .find_map(|f| match f.step {
            ConnectionStep::Complete { sets, .. } => Some(sets),
            _ => None,
        })
        .expect("the pass must report Complete");
    assert_eq!(
        lanes.set_count(),
        declared_sets,
        "the lane view shows {} sets; Rumoca reported {declared_sets}",
        lanes.set_count(),
    );
    assert!(
        lanes.lanes.len() >= 2,
        "RcCircuit has both potential and flow sets, so a single lane means the \
         kinds were merged: {:?}",
        lanes.lanes.iter().map(|l| &l.kind).collect::<Vec<_>>(),
    );
}

/// Following an identifier must survive **real** IR, whatever is in it.
///
/// Regression for a crash on the simplest possible action: open
/// MotorWithBrake, click `overSpeed` in the source. Following walks every
/// stage's IR and lexes each code-bearing string, and MotorWithBrake's
/// structural note contains an em dash. The lexer stepped one *byte* over
/// non-ASCII, so a token boundary landed inside that character and slicing
/// it panicked — see `modelica_lex::bare_non_ascii_lexes_on_character_boundaries`.
///
/// The synthetic tests could not have caught it: they lex Modelica, which
/// is ASCII. Only prose written by the compiler reaches the lexer with an
/// em dash in it, and only because following searches IR strings.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn following_an_identifier_walks_every_stage_without_panicking() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("MotorWithBrake") else {
        panic!("expected Compiled");
    };
    // The walk finding a variable runs (`compile_report::mentions_by_stage`, which
    // the find bar and the report share), over a real compile.
    let names: Vec<String> = ["overSpeed", "__pre__.overSpeed", "emf.phi", "der(emf.phi)"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let by_stage = crate::compile_report::mentions_by_stage(&stages, &names);
    let found: Vec<usize> = by_stage
        .iter()
        .filter_map(|(_, found)| found.as_ref())
        .map(|f| f.get("overSpeed").map_or(0, Vec::len))
        .collect();
    assert!(
        found.iter().sum::<usize>() > 0,
        "overSpeed is declared in MotorWithBrake"
    );
    assert!(
        found.iter().filter(|&&n| n > 0).count() > 1,
        "it should survive past a single stage"
    );
}

// -----------------------------------------------------------------------
// Full-pipeline regression guards: every test model compiles through ALL
// expected stages. These are the most rebase-sensitive tests — if an
// upstream Rumoca change breaks a phase or renames an API, at least one
// of these will catch it.
// -----------------------------------------------------------------------

/// Every test model that should compile through solve lowering does so
/// (all stages produce IR). The three known exceptions are tested separately:
/// CapacitorLoop (structurally singular, irreducible) and OverInitRc
/// (over-determined init) still produce partial pipelines.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn all_healthy_test_models_compile_through_solve_lowering() {
    let healthy = [
        "SingleInertia",
        "RotationalInertia",
        "ProportionalLoop",
        "NonlinearLoop",
        "MixedLoop",
        "TwoLoops",
        "Drivetrain",
        "RcCircuit",
        "BouncingBall",
        "BenchActuator",
    ];
    for name in healthy {
        let FromWorker::Compiled { model, stages, .. } = compile_test_model_shared(name) else {
            panic!("{name}: expected Compiled");
        };
        assert!(model.is_some(), "{name}: model name not extracted");
        assert!(
            stages.parse.value.is_some(),
            "{name}: parse failed: {:?}",
            stages.parse.note
        );
        assert!(
            stages.resolve.value.is_some(),
            "{name}: resolve failed: {:?}",
            stages.resolve.note
        );
        assert!(
            stages.instantiate.value.is_some(),
            "{name}: instantiate failed: {:?}",
            stages.instantiate.note
        );
        assert!(
            stages.typecheck.value.is_some(),
            "{name}: typecheck failed: {:?}",
            stages.typecheck.note
        );
        assert!(
            stages.flatten.value.is_some(),
            "{name}: flatten failed: {:?}",
            stages.flatten.note
        );
        // **Events is back, since 2026-11-03** — it left `worker::AWAITING_REMODEL`
        // when the condition-algebra re-model landed, so it publishes IR for every
        // test model, including the smooth ones (empty arenas, all counts zero).
        assert!(
            stages.events.value.is_some(),
            "{name}: events failed: {:?}",
            stages.events.note
        );
        // **Index reduction is still not checked here, and that is not a hole in
        // this test.** It remains on `worker::AWAITING_REMODEL`: Rumoca runs it and
        // HRW cannot yet display its IR, so `value.is_some()` is false for every
        // test model and asserting it would fail on all ten for a reason that has
        // nothing to do with whether they compile.
        //
        // That stage is covered by
        // `the_remodel_roster_matches_what_the_pipeline_shows`, which requires it
        // to report `Ok` with no IR and say why. **What this test is for survives
        // intact**: the claim is that a healthy test model reaches solve lowering,
        // and solve lowering is still asserted below.
        assert!(
            stages.solve_lowering.value.is_some(),
            "{name}: solve lowering failed: {:?}",
            stages.solve_lowering.note
        );
    }
}

/// Every test model that compiles through solve lowering also simulates
/// successfully — the end-to-end path from source to trajectories.
/// RcCircuit is excluded: it compiles but the BDF solver hits a step-size
/// floor (stiff RC with the default tolerances).
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn all_healthy_test_models_simulate() {
    let healthy = [
        "SingleInertia",
        "RotationalInertia",
        "ProportionalLoop",
        "NonlinearLoop",
        "MixedLoop",
        "TwoLoops",
        "Drivetrain",
        "BouncingBall",
        "BenchActuator",
    ];
    for name in healthy {
        let data = {
            let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
            let path = PathBuf::from(format!(
                "{}/test-models/{name}.mo",
                env!("CARGO_MANIFEST_DIR")
            ));
            w.simulate(
                CompileTarget::File(&path, None),
                name,
                1.0,
                None,
                &|_: FromWorker| {},
            )
        };
        let data = data.unwrap_or_else(|e| panic!("{name}: simulate failed: {e}"));
        assert!(!data.times.is_empty(), "{name}: no time points");
        assert!(!data.names.is_empty(), "{name}: no output variables");
        assert_eq!(
            data.data.len(),
            data.names.len(),
            "{name}: data/names length mismatch"
        );
    }
}

/// The headless `compile_file` path (used by `gen_trace`) produces the same
/// stages as compiling through the shared worker.
///
/// **IT NEVER TOUCHED THE WORKER UNTIL 2026-08-21.** The name and the doc both
/// claimed a comparison; the body asserted four `is_some()`s on the headless
/// path alone, and paid a full MSL load to do it. It would have passed with the
/// two paths producing entirely different IR, and with `compile_file`
/// silently compiling the wrong model.
///
/// **It does NOT catch `docs/ideas.md` #48 lever B, and an earlier draft of this
/// comment claimed it did.** B compiles MSL-free test models in a bare session,
/// which renumbers DefIds while leaving every stage's roster identical — so the
/// roster comparison below is blind to it *by construction*. **The check that
/// catches B is `--features notebook-check`**, which compares emitted JSON.
///
/// **Compares the stage rosters, not the JSON.** The two compiles happen in
/// *different sessions* — one virgin, one shared — and this comment used to say a
/// stage's JSON depends on what the session already holds (`GearWithBrake`,
/// `MissingComponentClass`). **A probe on 2026-12-17 found no such dependence**: each
/// of the two, compiled alone in a fresh worker and again after ten other test models
/// in one worker (Drivetrain, RcCircuit, SingleInertia, BouncingBall, MotorWithBrake,
/// TwoLoops, CartesianPendulum, ArrayFamily, UndefinedRef, MeasuredOscillator), gave
/// byte-identical JSON, notes and outcomes in all twelve stages, DefIds included.
/// When the original difference was observed, and what removed it, is not recorded.
/// Byte-equality is still not demanded
/// here, because one probe of one order is not a proof of independence, and failing
/// in company while passing alone is the trap
/// `compiling_a_test_model_twice_is_reproducible` was restructured to escape.
///
/// So what is checked is what is session-independent by construction: the same
/// model name, and every stage that produced IR on one path producing IR on the
/// other.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn compile_file_headless_matches_worker() {
    let headless = compile_file(
        Path::new(crate::manifest_path!("test-models", "SingleInertia.mo")),
        msl_roots(),
    )
    .expect("compile_file");
    let FromWorker::Compiled {
        model: headless_model,
        stages: headless_stages,
        ..
    } = headless
    else {
        panic!("expected Compiled from the headless path");
    };

    let FromWorker::Compiled {
        model: worker_model,
        stages: worker_stages,
        ..
    } = compile_test_model_shared("SingleInertia")
    else {
        panic!("expected Compiled from the shared worker");
    };

    assert_eq!(headless_model.as_deref(), Some("SingleInertia"));
    assert_eq!(
        headless_model, worker_model,
        "the two paths named different models",
    );

    // Non-vacuity first: if neither path produced IR, every comparison below is
    // satisfied by two empty compiles.
    assert!(
        headless_stages.parse.value.is_some()
            && headless_stages.resolve.value.is_some()
            && headless_stages.flatten.value.is_some()
            && headless_stages.solve_lowering.value.is_some(),
        "the headless path did not reach solve lowering: resolve note {:?}",
        headless_stages.resolve.note,
    );

    for &kind in StageKind::COMPILATION {
        assert_eq!(
            headless_stages.get(kind).value.is_some(),
            worker_stages.get(kind).value.is_some(),
            "{kind:?} produced IR on one path and not the other -- headless note \
             {:?}, worker note {:?}",
            headless_stages.get(kind).note,
            worker_stages.get(kind).note,
        );
    }
}

/// The headless `simulate_file` path (used by gen_trace) runs and
/// produces trajectories.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn simulate_file_headless_produces_trajectories() {
    let data = simulate_file(
        Path::new(crate::manifest_path!("test-models", "SingleInertia.mo")),
        "SingleInertia",
        2.0,
        msl_roots(),
    )
    .expect("simulate_file");
    assert!(!data.times.is_empty());
    assert!(
        data.names.iter().any(|n| n == "w"),
        "expected 'w' in output names"
    );
}

/// **The solver diagnostics plots have data, and it describes the run.**
///
/// Re-modelled 2026-11-03. `SimData::solver_steps` was empty for the whole
/// v0.10.0 rebase: `rumoca_solver::SolverStepRecord` had been HRW's own
/// instrumentation rather than an upstream type, so the port had nothing to
/// follow to and the step-size and BDF-order plots were kept with no series.
///
/// They were kept rather than deleted because they were built for a reported
/// failure — Doug, 2026-09-25, could not verify one of lecture 1's solver
/// claims, because egui_plot's three-place default (in the egui window, deleted
/// 2026-12-11) rendered a 1e-4 step as `0.000`. The step size is on a log axis for the same reason.
///
/// # What this asserts, and what would otherwise pass
///
/// Not merely non-empty. A plot fed one row, or rows whose `h` is zero, or
/// orders of zero, would all be non-empty and all be useless — so this checks
/// that the rows **partition the run**: positive sizes, orders at least 1, and
/// times that advance and stay inside the interval simulated.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_solver_diagnostics_plots_receive_the_steps_the_integrator_took() {
    let data = simulate_file(
        Path::new(crate::manifest_path!("test-models", "StiffDecay.mo")),
        "StiffDecay",
        2.0,
        msl_roots(),
    )
    .expect("simulate_file");

    assert!(
        !data.solver_steps.is_empty(),
        "the diagnostics plots have no rows, so the re-modelled seam is not \
         reaching HRW \u{2014} which is the state this test was written to end",
    );

    let t_end = *data.times.last().expect("the run produced samples");
    let mut previous = f64::NEG_INFINITY;
    for step in &data.solver_steps {
        assert!(
            step.h > 0.0,
            "a step covering no interval cannot be plotted on a log axis: {step:?}",
        );
        assert!(
            step.order >= 1,
            "a continuous extension has order at least 1: {step:?}",
        );
        assert!(
            step.t > previous,
            "step times must advance, or the plot draws backwards: {} then {}",
            previous,
            step.t,
        );
        assert!(
            step.t <= t_end + 1e-9,
            "a step cannot land past the end of the run ({t_end}): {}",
            step.t,
        );
        previous = step.t;
    }

    // **A stiff model must vary its step**, or this test model proves nothing
    // about a plot whose whole point is showing the solver choosing.
    let sizes: Vec<f64> = data.solver_steps.iter().map(|s| s.h).collect();
    let smallest = sizes.iter().copied().fold(f64::INFINITY, f64::min);
    let largest = sizes.iter().copied().fold(0.0_f64, f64::max);
    assert!(
        largest > smallest,
        "StiffDecay is stiff, so the integrator must not have taken one size \
         throughout \u{2014} a constant series would make the step-size plot a \
         flat line and hide what it exists to show: {sizes:?}",
    );
}

/// **An MSL model simulates.** The path that did not exist until 2026-08-04.
///
/// Doug pressed Run on `Modelica.Blocks.Continuous.SecondOrder` and got *"read
/// error: The system cannot find the file specified. (os error 2)"*. For a
/// library model the UI's `selected` holds the **qualified name**, not a file, and
/// `simulate` opened with `read_to_string(path)` — so simulation had never worked
/// for anything in the corpus. The compile path had gained
/// `CompileLibraryModel`; the simulate path never got its counterpart.
///
/// **Why it survived: nothing headless could reach it.** Every simulate test went
/// through `simulate_file`, which takes a `&Path` and therefore cannot express
/// a library model. The gap was not un-tested, it was **un-testable** — so
/// `simulate_library_model` exists as much for this test as for the UI, and the
/// two halves landed together.
///
/// `SecondOrder` deliberately: it is the model Doug reported, it is a genuine
/// second-order system with states to plot, and `Blocks/Continuous.mo` declares
/// several classes — which is exactly the case where re-deriving the qualified
/// name from the declaring file would pick the wrong one.
///
/// **Two models since 2026-11-03.** `SecondOrder` stopped simulating on v0.10.0 —
/// correctly, since its input `u` is unconnected — so the *positive* case moved to
/// `Modelica.Mechanics.Rotational.Examples.First`, which is self-contained.
/// `SecondOrder` stays as the refusal, because the reasons it was chosen are
/// reasons to keep asking about it. The body says which assertion is which and why.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_msl_library_model_simulates() {
    let data = simulate_library_model(
        "Modelica.Mechanics.Rotational.Examples.First",
        1.0,
        msl_roots(),
    )
    .expect("First must simulate through the library path");
    assert!(
        !data.times.is_empty(),
        "the solver returned no time points for SecondOrder",
    );
    // Non-vacuity on the *content*: an empty name list would satisfy the above
    // while telling a reader nothing was actually integrated.
    assert!(
        !data.names.is_empty(),
        "First simulated but produced no named trajectories",
    );

    // **`SecondOrder` kept, as the refusal it now correctly is** (2026-11-03). It
    // was this test's subject, chosen because it is the model Doug reported and
    // because `Blocks/Continuous.mo` declares several classes — the case where
    // re-deriving the qualified name from the declaring file picks the wrong one.
    //
    // On v0.10.0 it no longer simulates, and **that is the better behaviour**: it
    // is a block whose input `u` is unconnected, so there is no driving signal, and
    // Rumoca says so instead of assuming a value the model never gave it. 0.9.20
    // integrated it anyway.
    //
    // **The refusal still exercises everything this test exists for.** A broken
    // library path would fail differently — an unresolved name, or the wrong class
    // from a multi-class file. Getting *this* message means the qualified name
    // resolved, the right class was selected, and the run reached simulation.
    // `SimData` has no `Debug`, so unwrap the error by hand rather than with
    // `expect_err`.
    let Err(refused) =
        simulate_library_model("Modelica.Blocks.Continuous.SecondOrder", 1.0, msl_roots())
    else {
        panic!("SecondOrder's input `u` is unbound, so it cannot be integrated");
    };
    assert!(
        refused.contains("input `u`"),
        "the refusal must name the unbound input \u{2014} anything else means the \
         library path failed for an unrelated reason and this assertion is \
         measuring the wrong thing: {refused}",
    );
}

// -----------------------------------------------------------------------
// Stage-specific content guards: verify that key JSON fields are present
// in each stage's IR. These catch Rumoca IR renames or restructurings.
// -----------------------------------------------------------------------

/// The Flatten stage IR for a simple model has the expected top-level
/// structure: variables, equations, and the flat model fields.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn flatten_ir_has_expected_structure() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("SingleInertia") else {
        panic!("expected Compiled");
    };
    let v = stages.flatten.value.expect("flatten IR");
    assert!(
        v.get("variables").is_some(),
        "flat IR should have 'variables'"
    );
    assert!(
        v.get("equations").is_some(),
        "flat IR should have 'equations'"
    );
}

/// **No term the Events pane publishes is a placeholder.**
///
/// # Lineage: this replaces `every_events_rendering_lands_on_a_real_node`
///
/// That test resolved each key of `Stage::rendered` against the IR, because on
/// 0.9.20 the Events pane attached renderings as a side map and **a key that did
/// not match a node simply never matched: no tooltip, indistinguishable from a
/// node with nothing renderable.** On 0.10.0 the pane has no side map — a
/// condition is a [`rumoca_ir_dae::ConditionOperation`] term, and
/// `events_from_condition_algebra` writes its formatted text into the node
/// itself. **So the old property cannot be re-keyed**: there are no keys left to
/// resolve, which is the category error that function's doc comment names.
///
/// # The silent failure that survived the change, in its new shape
///
/// Every formatter in that path has a fallback — `<relation 3>`,
/// `<condition 5 not in the arena>`, `<unresolved relation>`, `<state>`,
/// `<condition nested deeper than this pane renders>`. Each means HRW could not
/// follow a reference Rumoca holds, **and each is a plausible-looking string in a
/// pane full of plausible-looking strings.** A reader has no way to know that
/// `not (<relation 3>)` is HRW failing rather than Rumoca's own notation. That is
/// the same silence the predecessor forbade, relocated from a missing tooltip to
/// a present-but-fabricated term.
///
/// Two test models, because the `event_actions` arms differ and each formats
/// different operands: BouncingBall reinitializes, BenchActuator asserts.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn no_events_term_is_a_placeholder() {
    /// Every fallback is `<` plus a word; every Modelica use of `<` is `<=` or
    /// `<` followed by a space. **So `<` + a letter is the marker**, and it
    /// cannot be fooled by a real relation like `h <= 0`.
    fn is_placeholder(text: &str) -> bool {
        text.as_bytes()
            .windows(2)
            .any(|w| w[0] == b'<' && w[1].is_ascii_alphabetic())
    }

    // The detector's own must-fire check: it must accept the real term and
    // reject each fallback, or this test passes by not looking.
    assert!(!is_placeholder("h <= 0"), "a relation is not a placeholder");
    assert!(!is_placeholder("(a and b)"), "nor is an algebra term");
    for fallback in [
        "<relation 3>",
        "<condition 5 not in the arena>",
        "<unresolved relation>",
        "<state>",
        "<condition nested deeper than this pane renders>",
        "not (<relation 3>)",
    ] {
        assert!(is_placeholder(fallback), "{fallback} must be detected");
    }

    /// Collects every string anywhere in the published IR, so a field added to
    /// the Events JSON later is covered without this test being edited.
    fn strings(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
            serde_json::Value::Object(o) => o.values().for_each(|v| strings(v, out)),
            _ => {}
        }
    }

    for model in ["BouncingBall", "BenchActuator"] {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(model) else {
            panic!("expected Compiled for {model}");
        };
        let ir = stages.events.value.expect("events IR");

        let mut texts = Vec::new();
        strings(&ir, &mut texts);
        // Non-vacuity: a model with no events publishes empty arrays, and the
        // loop below would then prove nothing. Both of these have one event
        // action, so there is text to inspect.
        assert!(
            texts.len() > 3,
            "{model} published {} strings \u{2014} too few for this check to mean \
             anything: {ir:#?}",
            texts.len(),
        );
        for text in &texts {
            assert!(
                !is_placeholder(text),
                "{model}'s Events IR contains {text:?}, which is HRW failing to \
                 follow a reference rather than anything Rumoca wrote \u{2014} and it \
                 reads as notation: {ir:#?}",
            );
            assert!(
                !text.is_empty(),
                "{model} published an empty string: {ir:#?}"
            );
        }
    }

    // And the one term that is the whole reason the pane exists, pinned
    // literally. A formatter that silently dropped an operand would still
    // produce *a* string, and only comparing against the relation settles it.
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("BouncingBall") else {
        panic!("expected Compiled");
    };
    let ir = stages.events.value.expect("events IR");
    assert_eq!(
        ir["conditions"][0]["term"], "h <= 0",
        "BouncingBall's contact condition: {ir:#?}",
    );
}

/// **MLS §3.7.5: `edge` and `change` are not primitives, and the IR shows the
/// expansion.**
///
/// The point of the pre-lowering re-model, pinned on the smallest model carrying
/// all four cases. `edge(b)` is *defined* as `b and not pre(b)` and `change(b)`
/// as `b <> pre(b)`, so construction synthesises the `pre` read neither one
/// writes — which the old view could not show, because it animated a pass over
/// `pre` alone.
///
/// # What makes the claim checkable rather than plausible
///
/// Each synthesised node carries `DaeGeneration::PreValueLowering` and the owner
/// span of the call that produced it, while a `pre()` the model wrote is
/// `Source`. **So "this became that" is read off provenance, not inferred from
/// two terms happening to appear**, and the `generated` assertions below are the
/// ones that would catch a version of this pane that merely listed every `pre`
/// it could find.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn edge_and_change_expand_into_pre_and_the_ir_shows_it() {
    const SOURCE: &str = "\
model HistoryOps \"pre, edge and change in one model\"
  Boolean b;
  discrete Real counted(start = 0.0, fixed = true);
  Real x(start = 1.0, fixed = true);
equation
  b = time > 0.5;
  der(x) = -x;
  when edge(b) then
    counted = pre(counted) + 1;
  end when;
  when change(b) then
    reinit(x, pre(x) + 1);
  end when;
end HistoryOps;
";
    let scratch_model = crate::test_support::ScratchModel::with("HistoryOps.mo", SOURCE);
    let FromWorker::Compiled {
        pre_lowering_sites, ..
    } = compile_file(scratch_model.path(), test_msl::msl_roots()).expect("compile_file")
    else {
        panic!("expected Compiled");
    };

    let by_call = |call: &str| -> &crate::pre_lowering_anim::PreLoweringSite {
        pre_lowering_sites
            .iter()
            .find(|s| s.call == call)
            .unwrap_or_else(|| {
                panic!(
                    "no site labelled `{call}`; got {:?}",
                    pre_lowering_sites
                        .iter()
                        .map(|s| &s.call)
                        .collect::<Vec<_>>()
                )
            })
    };

    assert_eq!(
        pre_lowering_sites.len(),
        4,
        "two expansions and two hand-written reads: {pre_lowering_sites:#?}",
    );

    // **`edge(b)` -> three nodes, innermost first.** The order is the order
    // construction built them, which is provable rather than chosen: a parent
    // cannot reference a child that does not exist yet.
    let edge = by_call("edge(b)");
    assert_eq!(
        edge.steps,
        ["pre(b)", "not pre(b)", "b and not pre(b)"],
        "MLS \u{a7}3.7.5 defines edge(b) as b and not pre(b): {edge:#?}",
    );
    assert_eq!(
        edge.value(),
        Some("b and not pre(b)"),
        "and the last node is what the call evaluates to",
    );
    assert!(
        edge.generated,
        "every node here was synthesised \u{2014} the model wrote `edge(b)`, not a \
         `pre(b)`: {edge:#?}",
    );
    assert_eq!(
        edge.lane.as_deref(),
        Some("PreDiscreteValue"),
        "`b` is a Boolean, so its history lives in the discrete-value lane",
    );

    // `change(b)` -> two nodes. One fewer, because no negation is needed.
    let change = by_call("change(b)");
    assert_eq!(
        change.steps,
        ["pre(b)", "b <> pre(b)"],
        "MLS \u{a7}3.7.5 defines change(b) as b <> pre(b): {change:#?}",
    );
    assert!(change.generated, "also synthesised: {change:#?}");

    // **The two hand-written reads are NOT generated**, which is the half that
    // makes the assertions above mean anything.
    let counted = by_call("pre(counted)");
    assert_eq!(counted.steps, ["pre(counted)"], "one node, no expansion");
    assert!(
        !counted.generated,
        "the model wrote this `pre`, so calling it generated would credit the \
         compiler with the modeller's decision: {counted:#?}",
    );
    assert_eq!(
        counted.lane.as_deref(),
        Some("PreDiscreteReal"),
        "`counted` is a discrete Real",
    );

    let x = by_call("pre(x)");
    assert!(!x.generated, "also the model's own: {x:#?}");
    assert_eq!(
        x.lane.as_deref(),
        Some("PreState"),
        "**`x` is a continuous state, and this is the lane that matters for \
         semantics.** A state gets its own event-entry snapshot, which is what \
         makes `reinit(x, pre(x) + 1)` in this model read the value `x` had on \
         entering the event rather than the one the reinit just assigned: {x:#?}",
    );

    // Construction order, so a reader stepping the animation walks the sites the
    // way the compiler reached them.
    let lines: Vec<Option<usize>> = pre_lowering_sites.iter().map(|s| s.line).collect();
    assert_eq!(
        lines,
        [Some(8), Some(9), Some(11), Some(12)],
        "sites in the order construction reached them: {pre_lowering_sites:#?}",
    );
}

/// **The pre-lowering sites are only the model's own, and silence means absence.**
///
/// The must-fire guard for [`edge_and_change_expand_into_pre_and_the_ir_shows_it`]:
/// that test proves the walk finds things, and this proves it is not simply
/// collecting every `pre`-ish node in the arena. Two directions:
///
/// - A smooth model yields **no** sites. A walk that over-collected would find
///   something in `SingleInertia`, which has no `when` clause at all.
/// - `BouncingBall` yields **exactly one**, its `pre(v)`. *(It was the only curated
///   test model using a history operator until `ThresholdCounter` joined the corpus.)*
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_pre_lowering_sites_are_only_the_models_own() {
    let FromWorker::Compiled {
        pre_lowering_sites, ..
    } = compile_test_model_shared("SingleInertia")
    else {
        panic!("expected Compiled");
    };
    assert!(
        pre_lowering_sites.is_empty(),
        "SingleInertia has no when-clause and no history operator, so an \
         over-collecting walk shows up here: {pre_lowering_sites:#?}",
    );

    let FromWorker::Compiled {
        pre_lowering_sites, ..
    } = compile_test_model_shared("BouncingBall")
    else {
        panic!("expected Compiled");
    };
    assert_eq!(
        pre_lowering_sites.len(),
        1,
        "BouncingBall's `reinit(v, -e*pre(v))` is one site: {pre_lowering_sites:#?}",
    );
    let site = &pre_lowering_sites[0];
    assert_eq!(site.call, "pre(v)", "labelled from its own owner span");
    assert_eq!(site.steps, ["pre(v)"], "nothing was synthesised for it");
    assert!(!site.generated, "the model wrote it");
    assert_eq!(
        site.lane.as_deref(),
        Some("PreState"),
        "`v` is the velocity state, so the read comes from the event-entry \
         snapshot lane \u{2014} which is exactly why the bounce can set `v` from \
         the `v` it had on contact",
    );
}

/// **Every** stage's renderings resolve, and the stages that should have some do.
///
/// # Why this generalises rather than being copied per stage
///
/// The per-stage version was `every_events_rendering_lands_on_a_real_node`, and copying
/// it for DAE would have copied the one thing worth having — the key-resolution walk —
/// into a place it could fall behind. This iterates `StageKind::ALL`, so **a stage that
/// gains renderings is checked without anyone remembering to add a test**, and a stage
/// that loses them is caught by the roster below.
///
/// The roster is the non-vacuity half. Without it, a change that stopped attaching
/// renderings everywhere would leave every loop body unexecuted and this test green.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn every_stage_rendering_lands_on_a_real_node() {
    // BouncingBall has two continuous equations and one `when h <= 0`, so DAE and Events
    // must render. **It cannot exercise Initialization at all** — `n_eq <= n_x`, so
    // `build_ic_plan` returns empty and the tree has `blocks: []`. RcCircuit has 21
    // blocks. Checking one test model would have left `for_ic_plan` unexercised and green.
    // **Events and Initialization are not in these lists, and two assertions went
    // with them** (2026-11-03). The first reason was that both were on
    // `worker::AWAITING_REMODEL` and published no IR at all.
    //
    // **Both have since been re-modelled, and they still do not belong here** —
    // for a different reason, which is the one a later session needs. Neither
    // re-model attaches a `Stage::rendered` side map: `events_from_condition_algebra`
    // writes each condition's term, and `initialization_from_initial_pins` each
    // pin's value, **into the node itself**. `worker.rs` assigns `s.rendered` at
    // exactly two sites, DAE and Flatten, and adding these stages to the roster
    // below would assert a map they deliberately do not build.
    //
    // That is a real design shift and not an omission: a side map keyed by node
    // path is the arrangement whose failure mode is a key that never matches —
    // silence, with no tooltip and nothing to distinguish it from a node that has
    // nothing to render. `no_events_term_is_a_placeholder` carries the account.
    //
    // **The coverage lost to the 0.9.20 shape is still worth naming rather than
    // quietly dropping.** `for_ic_plan` — the renderer that turned an IC-plan block
    // into the assignment it performed — has no caller here, and the pinned string
    // `blocks[0] == "src.v = src.V"` was the only check that it rendered an
    // assignment rather than describing one. The `scalar_newton` case below, which
    // pinned that a block with no expression gets **no** tooltip rather than an
    // empty one, goes the same way. **Neither is owed by the initialization
    // re-model** — `IcBlock` does not exist on 0.10.0, so there is no assignment to
    // render; what replaced it is a plan row's role, and
    // `the_initialization_pane_shows_rumocas_plan_for_three_kinds_of_state` pins
    // that instead.
    let ball = check_renderings("BouncingBall", &[StageKind::Dae, StageKind::Flatten]);
    let rc = check_renderings("RcCircuit", &[StageKind::Flatten]);

    // **Pinned, because "it resolves" is not "it is right".** A formatter that dropped an
    // operand would still produce a string at a valid path, and the walk above would
    // pass. One equation per shape: the DAE's flat keys, and the IC plan's assignment.
    // **Named by content, not by path** — changed 2026-11-03. This pinned
    // `rendered["f_c[0]"]`, a flat key the 0.9.20 DAE tree published. v0.10.0's DAE
    // serializes as an arena (`storage/conditions[…]`), so that key does not exist
    // and the pin broke without the *rendering* being wrong at all.
    //
    // A path is the fragile half of this assertion and the expression is the part
    // worth pinning, so the test now asks whether the condition is rendered
    // anywhere in the tree. **It still cannot pass vacuously**: an empty `rendered`
    // map fails, and a formatter that dropped an operand produces a different
    // string and fails too.
    let conditions: Vec<(&str, &str)> = ball
        .dae
        .rendered
        .iter()
        .filter(|(_, text)| text.contains("h <= 0"))
        .collect();
    assert!(
        !conditions.is_empty(),
        "the DAE tree must render BouncingBall's `h <= 0` condition somewhere. \
         Rendered: {:?}",
        ball.dae.rendered.iter().take(20).collect::<Vec<_>>(),
    );
    // **A connect-derived equation, which is the case that justifies Flatten.**
    // `equations[19]` has origin `Connection`: it is nowhere in the model source, where
    // Doug wrote `connect(...)`. This is the rendering the AST stages could never offer,
    // because their equations ARE the source.
    assert_eq!(
        rc.flatten.rendered.get("equations[19]"),
        Some("0 = src.p.v - R.p.v"),
        "a flat equation renders as the equality it is \u{2014} here the connector \
         potential equality that `connect(src.p, R.p)` became",
    );
}

/// The walk shared by every test model in the test above.
fn check_renderings(test_model: &str, expected: &[StageKind]) -> StageBundle {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared(test_model) else {
        panic!("expected Compiled for {test_model}");
    };

    let mut with_renderings = Vec::new();
    for stage_kind in StageKind::ALL {
        // `StageBundle::get` panics on Simulation by contract — it is a plot, not a
        // compilation stage, and has no `Stage` in the bundle at all.
        if *stage_kind == StageKind::Simulation {
            continue;
        }
        let stage = stages.get(*stage_kind);
        let Some(ir) = stage.value.as_ref() else {
            continue;
        };
        if !stage.rendered.is_empty() {
            with_renderings.push(*stage_kind);
        }
        for (path, text) in stage.rendered.iter() {
            let segs = crate::bridge::parse_path(path).unwrap_or_else(|| {
                panic!(
                    "{test_model}/{}: rendering key {path:?} is not a node path",
                    stage_kind.slug()
                )
            });
            let mut node = ir;
            for seg in &segs {
                node = seg.get_in(node).unwrap_or_else(|| {
                    panic!(
                        "{test_model}/{}: rendering keyed at {path:?} resolves to nothing in that \
                         stage's IR \u{2014} the tooltip would silently never appear. \
                         Stage IR paths are serde's, and they are NOT the same shape \
                         across stages: the DAE is flat (`f_x`), Events builds its own \
                         object (`conditions.equations_f_c`).",
                        stage_kind.slug()
                    )
                });
            }
            assert!(
                !text.is_empty(),
                "{test_model}/{}: {path} rendered to an empty string",
                stage_kind.slug()
            );
        }
    }

    for want in expected {
        assert!(
            with_renderings.contains(want),
            "{test_model}/{} must render something, and renders nothing \u{2014} \
             which is what a wholly mis-keyed map looks like. Got: {:?}",
            want.slug(),
            with_renderings.iter().map(|s| s.slug()).collect::<Vec<_>>(),
        );
    }
    stages
}

// `events_ir_has_expected_summary_keys` was here, and it is **retired rather than
// restored** (2026-11-03, when Events left `worker::AWAITING_REMODEL`).
//
// It asserted six 0.9.20 keys — `condition_equations`, `discrete_real_updates`,
// `discrete_valued_updates`, `synthetic_root_conditions`, `scheduled_time_events` —
// and **not one of them survives the re-model**, because the summary now publishes
// `DaeView`'s own arena accessors. Re-keying it would have produced a second,
// weaker copy of `the_events_summary_uses_rumocas_own_names`, which asserts the
// exact key set, that each count equals the arena it names, and that
// `zero_crossing_conditions` stays gone. **The account of that defect moved there
// with the check** — one home per fact, and the surviving half is the negative one.

/// The Solve-lowering IR has the expected top-level fields.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn solve_lowering_ir_has_expected_fields() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("SingleInertia") else {
        panic!("expected Compiled");
    };
    let v = stages.solve_lowering.value.expect("solve lowering IR");

    // **The field names changed on v0.10.0 and the old two are gone.** This asked
    // for `problem` and `variable_meta`; the stage now publishes `layout`,
    // `solve_layout`, `continuous`, `initialization`, `discrete`, `events` and
    // `clocks`. Checked against `SingleInertia`'s regenerated trace rather than
    // guessed, because a renamed field read as a missing one is how this test would
    // otherwise be "fixed" by deleting it.
    //
    // The two things worth asserting are the ones the pane and `solve-lowering.md`
    // are about: **where a variable lives**, and **the straight-line program over
    // those slots**. `layout.bindings` is the first — it is what
    // `problem.layout.bindings.v.Y.index` referred to before the rename — and
    // `continuous.residual` is the second.
    for key in ["layout", "solve_layout", "continuous"] {
        assert!(
            v.get(key).is_some(),
            "the solve model must publish `{key}`; it has {:?}",
            v.as_object().map(|o| o.keys().collect::<Vec<_>>()),
        );
    }
    assert!(
        v["layout"].get("bindings").is_some(),
        "`layout.bindings` is how a variable name resolves to its slot \u{2014} \
         without it the pane cannot say where `v` lives",
    );
    assert!(
        v["continuous"].get("residual").is_some(),
        "`continuous.residual` is the lowered program for the continuous system; \
         lowering that produces no residual has not lowered anything",
    );
}

/// The Structural stage IR has matching, blocks, and incidence matrix.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn structural_ir_has_incidence_matrix() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("ProportionalLoop") else {
        panic!("expected Compiled");
    };
    let v = stages.structural.value.expect("structural IR");
    assert!(
        v["matching"].as_array().is_some_and(|a| !a.is_empty()),
        "missing matching"
    );
    assert!(
        v["blocks"].as_array().is_some_and(|a| !a.is_empty()),
        "missing blocks"
    );
    let inc = &v["incidence"];
    assert!(
        inc["unknown_names"].as_array().is_some(),
        "incidence missing unknown_names"
    );
    assert!(inc["rows"].as_array().is_some(), "incidence missing rows");
    assert!(inc["n_eq"].as_u64().is_some(), "incidence missing n_eq");
}

#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn structural_incidence_has_equation_text_labels() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("SingleInertia") else {
        panic!("expected Compiled");
    };
    let v = stages.structural.value.expect("structural IR");
    let rows = v["incidence"]["rows"].as_array().expect("incidence rows");
    for row in rows {
        let text = row.get("equation_text").and_then(|v| v.as_str());
        assert!(text.is_some(), "row missing equation_text: {row}");
        let text = text.unwrap();
        assert!(!text.is_empty(), "equation_text should not be empty");
        assert!(
            !text.starts_with("f_x["),
            "equation_text should be readable, not an index label: {text}"
        );
    }
}

// **`index_reduction_ir_has_reduction_report` was retired 2026-11-04, not restored.**
//
// It asserted five keys of the 0.9.20 funnel — `reduction.steps`,
// `reduction.n_states_before`, `reduction.n_states_after`,
// `reduction.funnel_completed` — and **none has a successor**, because the funnel is
// not what 0.10.0 does. A body that pins the shape of a pipeline against an
// implementation that performs a search is not a specification; restoring it would
// have meant inventing a `reduction` object to satisfy it, which is the tail wagging
// the IR.
//
// That is the same judgement `events_ir_has_expected_summary_keys` got on 2026-11-03,
// and the rule behind both is on `worker::AWAITING_REMODEL`: **a blocked test's body
// is the specification only while the data model it describes is the one being
// re-modelled onto.**
//
// What covers the ground now, and does it against the real search:
// `drivetrain_index_reduction_stage_recovers_singular` (outcome, demotion, lanes,
// a selection), `the_reduction_search_log_is_the_compiles_own_run` (every record
// kind, and the ordinals' identity) and `a_normalized_system_is_not_called_index_1`.

/// The Initialization stage IR is Rumoca's lowered plan, with every list present.
///
/// Re-keyed twice: on 2026-11-03 from the `ic_plan` era's keys to HRW's
/// `determinacy` count over the reducer's pins, and on 2026-11-26 to the plan
/// solve lowering lowers (`worker/preparation.rs`, `initialization_plan_json`).
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn initialization_ir_is_rumocas_lowered_plan() {
    // **Re-keyed 2026-11-26**: the stage publishes the plan solve lowering lowered,
    // not HRW's determinacy count. Every list is present even when empty, so a pane
    // never has to guess whether a field exists.
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("RcCircuit") else {
        panic!("expected Compiled");
    };
    let v = stages.initialization.value.expect("initialization IR");
    for key in ["summary", "rows", "unknowns", "given_states"] {
        assert!(v[key].is_array(), "`{key}` must be a list: {v}");
    }
    assert!(v["manifold_rows"].is_u64(), "{v}");
    assert!(
        v["roles_note"]
            .as_str()
            .is_some_and(|n| n.contains("SurplusCheck")),
        "the payload explains Rumoca's roles: {v}",
    );
}

// -----------------------------------------------------------------------
// Utility function guards
// -----------------------------------------------------------------------

/// `is_def_id_key` recognizes the three DefId field names.
#[test]
fn is_def_id_key_recognizes_all_three() {
    assert!(is_def_id_key("def_id"));
    assert!(is_def_id_key("type_def_id"));
    assert!(is_def_id_key("base_def_id"));
    assert!(!is_def_id_key("id"));
    assert!(!is_def_id_key("def_id_extra"));
    assert!(!is_def_id_key(""));
}

/// Compilation produces log entries with the expected stage structure.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn compilation_emits_log_entries() {
    let logs = compile_test_model_logs_shared("SingleInertia");
    let stage_starts: Vec<&str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart))
        .map(|e| e.message.as_str())
        .collect();
    let stage_ends: Vec<&str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageEnd))
        .map(|e| e.message.split(" (").next().unwrap_or(""))
        .collect();
    assert!(stage_starts.contains(&"Parse"), "missing Parse stage start");
    assert!(
        stage_starts.contains(&"Resolve"),
        "missing Resolve stage start"
    );
    assert!(
        stage_starts.contains(&"Flatten"),
        "missing Flatten stage start"
    );
    assert!(
        stage_starts.contains(&"Solve lowering"),
        "missing Solve lowering stage start"
    );
    assert_eq!(
        stage_starts.len(),
        stage_ends.len(),
        "every stage start should have a matching end"
    );
    assert!(
        logs.iter().any(|e| matches!(e.level, LogLevel::Info)),
        "should have at least one info entry"
    );

    // **DAE construction is logged, and in its true position.**
    //
    // Doug, 2026-08-04: *"our logs do not report the begin or end of that DAE
    // phase. Worse, our logs contain a fiction about a DAE pipeline which
    // includes the phases which follow the DAE phase."* The stage had a tab, a
    // trace file and a lab, and the log skipped straight from Flatten to
    // Structural — while a bracket labelled "DAE pipeline" claimed to span five
    // phases that come *after* DAE construction.
    //
    // **Order is asserted, not just presence.** Logging it where it used to be
    // built would have reported DAE construction finishing after the phases that
    // consume its output — a second fiction in place of the first.
    let pos = |name: &str| {
        stage_starts
            .iter()
            .position(|s| *s == name)
            .unwrap_or_else(|| panic!("no `{name}` stage start in {stage_starts:?}"))
    };
    assert!(
        pos("Flatten") < pos("DAE construction"),
        "DAE construction must be logged after Flatten: {stage_starts:?}",
    );
    assert!(
        pos("DAE construction") < pos("Structural analysis"),
        "and before the phases that consume the DAE: {stage_starts:?}",
    );
    assert!(
        stage_ends.contains(&"DAE construction"),
        "a phase that starts must also be reported as ending: {stage_ends:?}",
    );

    // **The four phases that ran inside the compile are nested inside it.**
    //
    // Doug, 2026-08-04: *"let's figure out how to show the log lines for
    // Instantiate, Typecheck, Flatten and DAE construction nested within the log
    // lines for Rumoca compile."* They ran inside that call, and the entries are
    // HRW reading out what they produced — so containment is the accurate
    // rendering, and a flat list could only say *adjacent to*.
    //
    // Structural onward is HRW's own work on the DAE, so it must stay OUTSIDE:
    // nesting everything would be as wrong as nesting nothing, in the other
    // direction.
    let depth_of = |name: &str| {
        logs.iter()
            .find(|e| matches!(e.level, LogLevel::StageStart) && e.message == name)
            .unwrap_or_else(|| panic!("no {name} bracket"))
            .depth
    };
    for inside in ["Instantiate", "Typecheck", "Flatten", "DAE construction"] {
        assert!(
            depth_of(inside) > 0,
            "{inside} ran inside the Rumoca compile call and must render nested \
             within it; at depth 0 the log says it happened beside the compile",
        );
    }
    assert_eq!(
        depth_of("Structural analysis"),
        0,
        "Structural analysis is HRW's own work on the DAE, not a reading of the \
         compile's output \u{2014} nesting it would claim the compile performed it",
    );

    // **The fiction stays gone.** Named as a substring so a revival under any
    // wording ("DAE pipeline (flatten -> ...)") is caught.
    for e in &logs {
        assert!(
            !e.message.contains("DAE pipeline"),
            "the DAE is a phase, not a pipeline, and the old bracket claimed a \
             span reaching five phases past it: {:?}",
            e.message,
        );
    }
}

/// **A compile never reports another run's traces.**
///
/// Doug, 2026-08-04: with the tracing checkbox *off*, *"detailed rumoca logs are
/// still included in the log view, but for a smaller subset of compiler phases"* —
/// and with it on, logs appeared *"for only a subset of compiler phases."* One
/// cause: `TRACE_BUFFER` is drained after each Rumoca call, but
/// `to_dae_with_options_traced` ran last with **no drain after it**, so every
/// event it emitted was stranded and reported against the *following* compile.
/// The run that produced them was missing them; the run that showed them had not
/// asked for them.
///
/// **Checks the property, not the one call.** A stranded event is planted
/// directly, so any future undrained Rumoca call is caught by the same test
/// rather than needing its own.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_compile_never_reports_another_runs_traces() {
    const STALE: &str = "STRANDED BY A PREVIOUS RUN";

    // Exactly what an undrained Rumoca call leaves behind. Same thread as the
    // compile below, so this is the buffer that compile will see.
    TRACE_BUFFER.with(|b| {
        b.borrow_mut()
            .push((tracing::Level::DEBUG, STALE.to_owned()))
    });

    let logs = std::sync::Mutex::new(Vec::new());
    {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = PathBuf::from(format!(
            "{}/test-models/SingleInertia.mo",
            env!("CARGO_MANIFEST_DIR")
        ));
        w.compile(&path, &|msg: FromWorker| {
            if let FromWorker::Log(entry) = msg {
                logs.lock().unwrap().push(entry);
            }
        });
    }
    let logs = logs.into_inner().unwrap();

    // Non-vacuity: the compile must actually have logged, or "no stale entry"
    // is true for the uninteresting reason.
    assert!(
        logs.iter().any(|e| matches!(e.level, LogLevel::StageEnd)),
        "the compile produced no stage entries, so this proves nothing",
    );
    assert!(
        !logs.iter().any(|e| e.message.contains(STALE)),
        "a compile reported a trace event stranded before it began \u{2014} which is \
         how tracing appeared to stay on after being switched off",
    );
    // And it must not still be waiting to ambush the next one.
    assert!(
        TRACE_BUFFER.with(|b| b.borrow().is_empty()),
        "the buffer must be empty when a compile ends, or the next run inherits it",
    );
}

// **The connection-replay parity test was deleted on 2026-08-04**, and its
// deletion is the point. It compared HRW's replay flatten options against
// `flatten_options_for_tree` upstream, because the Connections view was
// populated by a *second* flatten that had to be configured like the first.
//
// There is no second flatten now. The frames come from the compile that
// produced the flat model, so the two cannot disagree — the question the test
// asked can no longer be posed. **A guard removed because the hazard is gone
// beats a guard that passes**, and it is why the Rumoca API change was worth
// making rather than testing around.

/// **HRW's own replays are never logged as phases, and nesting is real.**
///
/// Doug, 2026-08-04: *"that suggests that the connection replay is a fiction,
/// invented for logging … I want the log to be accurate."* He was right. HRW
/// re-runs connection expansion and DAE construction to capture frames for two
/// views; both were reported with `StageStart`/`StageEnd`, which told the reader
/// the compile had steps it does not have.
///
/// **Two properties, because either alone permits the bug.** A bracket named for
/// a replay is a fiction even if the depths are right; and correct names with a
/// flat log cannot express *contained in*, which is what left replays looking
/// like siblings of real phases.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn no_hrw_replay_is_logged_as_a_phase() {
    let logs = compile_test_model_logs_shared("SingleInertia");

    // 1. No bracket names a replay. Checked on the *word*, so a future replay
    //    called "re-run" or "replay" anything is caught without being listed.
    for e in logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart | LogLevel::StageEnd))
    {
        let m = e.message.to_lowercase();
        assert!(
            !m.contains("replay") && !m.contains("re-ran") && !m.contains("re-run"),
            "a phase bracket names a replay: {:?}. HRW's re-executions are \
             observation, not steps in the chain \u{2014} report them as Info.",
            e.message,
        );
    }

    // 2. **There is no replay to report.** This assertion was the opposite for
    //    a few hours on 2026-08-04: while HRW still re-ran connection expansion
    //    and DAE construction, hiding that cost would have been its own
    //    inaccuracy, so the test required it to be stated.
    //
    //    Then the Rumoca capture scopes landed and both replays were deleted, so
    //    the honest assertion inverted. **A log that mentions a replay now would
    //    mean one came back** — which would silently double the compile and put
    //    the animations back on data from a second execution.
    assert!(
        !logs.iter().any(|e| e.message.contains("HRW re-ran")),
        "a replay is being performed again. Frames come from the compile itself \
         via the capture scopes; re-running a phase to observe it makes the view \
         describe an execution the user never asked for.",
    );

    // 3. Brackets balance, so the depth a reader sees means something.
    //
    // *That* something is nested is checked in the tracing-on test instead:
    // with tracing off a phase may legitimately emit nothing between its own
    // two lines, so "nothing at depth > 0" is not evidence of a broken counter
    // here. Asserting it in both places would fail on correct behaviour.
    let mut depth: i32 = 0;
    for e in &logs {
        match e.level {
            LogLevel::StageStart => depth += 1,
            LogLevel::StageEnd => depth -= 1,
            _ => {}
        }
        assert!(
            depth >= 0,
            "a StageEnd without a StageStart at {:?}",
            e.message
        );
    }
    assert_eq!(depth, 0, "{depth} phase bracket(s) left unclosed");
}

/// **Every line a compile logs names the model it is about**, by the path its
/// `Compiled` reply carries, so the window can drop a line from a compile it no longer
/// shows (`gpui/src/session.rs`, `the_log_is_only_for_the_model_on_screen`).
#[test]
fn every_line_a_compile_logs_names_its_model() {
    let logs = compile_test_model_logs_shared("SingleInertia");
    assert!(!logs.is_empty(), "the compile logged nothing");
    let path = PathBuf::from(format!(
        "{}/test-models/SingleInertia.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    for e in &logs {
        assert_eq!(e.model.as_ref(), Some(&path), "{:?}", e.message);
    }
}

/// **A compile leaves nothing in the buffer — with tracing actually on.**
///
/// The companion to `a_compile_never_reports_another_runs_traces`, and the half
/// that needs tracing *enabled* to mean anything: with it off, Rumoca emits no
/// events and an empty buffer proves nothing.
///
/// This is what catches a Rumoca call added without a `drain_traces` after it.
/// `to_dae_with_options_traced` was exactly that — a full re-run of DAE
/// construction, the last call in the compile, with nothing to drain it — so its
/// output arrived one compile late for as long as the feature existed.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_compile_with_tracing_on_leaves_nothing_behind() {
    let logs = std::sync::Mutex::new(Vec::new());
    let left_behind;
    let sink = |msg: FromWorker| {
        if let FromWorker::Log(entry) = msg {
            logs.lock().unwrap().push(entry);
        }
    };
    {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        w.handle(ToWorker::SetTracing(true), &sink);
        let path = PathBuf::from(format!(
            "{}/test-models/SingleInertia.mo",
            env!("CARGO_MANIFEST_DIR")
        ));
        w.compile(&path, &sink);
        // **Sampled here, before the toggle.** `SetTracing(false)` clears the
        // buffer, so asserting after it would assert the cleanup rather than the
        // compile — the first version of this test did exactly that and passed
        // with the drain removed.
        left_behind = TRACE_BUFFER.with(|b| b.borrow().len());
        // Restore, or every later test on this shared worker runs traced.
        w.handle(ToWorker::SetTracing(false), &sink);
    }
    let logs = logs.into_inner().unwrap();
    // **Non-vacuity, and it is the whole point here**: tracing must have
    // produced something, or "nothing left behind" is trivially true.
    assert!(
        logs.iter().any(|e| matches!(e.level, LogLevel::Trace)),
        "tracing was on and no trace entries were reported \u{2014} this test cannot \
         detect a missing drain unless Rumoca is actually emitting",
    );
    assert_eq!(
        left_behind, 0,
        "a Rumoca call emitted {left_behind} trace event(s) that no drain \
         collected; they would surface under the NEXT compile instead of this one",
    );

    // **A phase's trace appears inside that phase's bracket.**
    //
    // Doug, 2026-08-04: *"rumoca trace log lines tend not to appear between our
    // major phase start/end log lines."* Events are buffered until drained, so a
    // drain placed after a bracket reports that phase's output under whatever
    // comes next — the log read as a wall of trace with the phase structure
    // beside it rather than around it.
    //
    // **Asserted as "at least one, inside"** rather than "all": a phase's crate
    // can legitimately emit during *another* bracket, because HRW replays some
    // work — the connection replay re-runs flatten and typecheck. Requiring all
    // would fail on correct behaviour; requiring none-outside would too. What was
    // actually broken is that *none* landed inside, and that is what this checks.
    let bracket = |name: &str| -> Option<(usize, usize)> {
        // `starts_with`, because a bracket may carry a qualifier after its
        // name ("Rumoca compile — full pipeline; …").
        let start = logs
            .iter()
            .position(|e| matches!(e.level, LogLevel::StageStart) && e.message.starts_with(name))?;
        let end = logs[start..]
            .iter()
            .position(|e| matches!(e.level, LogLevel::StageEnd) && e.message.starts_with(name))
            .map(|o| start + o)?;
        Some((start, end))
    };

    // **Each phase's trace inside the bracket where that phase actually ran.**
    //
    // Which is not always the bracket named after it, and that is the point.
    // Resolve runs in HRW, so its traces belong under `Resolve`. Typecheck runs
    // *inside the session's compile* — HRW's `Typecheck` entry times turning the
    // captured overlay into a view — so its traces belong under `Rumoca compile`.
    //
    // Asserting typecheck traces under the Typecheck bracket was right until
    // 2026-08-04 and became wrong the moment HRW stopped running typecheck
    // itself. The test failing on that change is the test working: it was
    // pinned to where the work happens, and the work moved.
    //
    // **And it moved back the same day**, by a different mechanism: the compile's
    // traces are now split by target and replayed under the phase each names, so
    // `rumoca_phase_typecheck` is under `Typecheck` again — not because HRW runs
    // the phase, but because the line says which phase emitted it.
    // **A phase listed as silent is skipped, and the roster decides which.**
    //
    // *2026-11-03:* `rumoca-phase-typecheck` emits no tracing on v0.10.0 — 0 call
    // sites, against 8 on 0.9.20 — so it joined `UNINSTRUMENTED_PHASES` and no
    // trace can land in its bracket. Asserting one would be asserting the old
    // release.
    //
    // **Derived rather than hard-coded**: the roster is the one place that says
    // which phases are silent, and `the_uninstrumented_phase_list_matches_the_crates`
    // forces an entry out again the moment its crate speaks. So Typecheck returns
    // to this loop automatically, which a second list here would not do.
    let mut checked = 0usize;
    for (phase, target) in [
        ("Typecheck", "rumoca_phase_typecheck"),
        ("Instantiate", "rumoca_phase_instantiate"),
        ("Resolve", "rumoca_phase_resolve"),
    ] {
        if UNINSTRUMENTED_PHASES.iter().any(|(p, _, _)| *p == phase) {
            continue;
        }
        checked += 1;
        let (start, end) =
            bracket(phase).unwrap_or_else(|| panic!("no {phase} bracket in the log"));
        let inside = logs[start..=end]
            .iter()
            .filter(|e| matches!(e.level, LogLevel::Trace) && e.message.contains(target))
            .count();
        assert!(
            inside > 0,
            "no {target} trace fell inside the {phase} bracket (lines {start}..={end}). \
             The phase's own output is being reported somewhere else in the log, \
             which is what a drain placed outside the bracket does.",
        );
        // And it is *rendered* as contained, not merely ordered between the two
        // lines — the indentation is what makes containment visible.
        assert!(
            logs[start..=end]
                .iter()
                .any(|e| matches!(e.level, LogLevel::Trace) && e.depth > 0),
            "{phase}'s trace output is not nested; the log can order entries but \
             not show that they belong to the phase",
        );
    }
    assert!(
        checked >= 2,
        "only {checked} phase(s) were checked for in-bracket traces. Skipping the \
         silent ones must not become skipping all of them \u{2014} if the roster has \
         grown to cover Instantiate and Resolve too, this test no longer measures \
         anything and the drain it protects is unguarded.",
    );

    // **Each of the four carries its own traces now** — the thing Doug asked for.
    //
    // Not all four are asserted: `rumoca_phase_dae` may legitimately emit nothing
    // on a two-equation model, and demanding a line it has no reason to write
    // would make this test fail on correct behaviour. The three that *were*
    // measured emitting are pinned; DAE construction is covered by the
    // no-duplicate check above and by the totals below.
    // **Typecheck is skipped on v0.10.0, by the same roster as the loop above** —
    // its crate emits nothing, so an empty bracket is correct rather than dropped
    // routing. Filtered rather than removed, so it returns when the crate speaks.
    let mut carried = 0usize;
    for phase in ["Instantiate", "Typecheck", "Flatten"] {
        if UNINSTRUMENTED_PHASES.iter().any(|(p, _, _)| *p == phase) {
            continue;
        }
        carried += 1;
        let (s, e) = bracket(phase).unwrap_or_else(|| panic!("no {phase} bracket"));
        assert!(
            logs[s..=e]
                .iter()
                .any(|x| matches!(x.level, LogLevel::Trace)),
            "{phase} carries no trace output. Its events are emitted during the \
             Rumoca compile call and routed here by target \u{2014} an empty \
             bracket means the routing dropped them, which is the bug this \
             replaced ('I still do not see rumoca trace log lines for phases such \
             as Instantiate')",
        );
    }
    assert!(
        carried >= 2,
        "only {carried} phase(s) were checked for carrying their own traces; \
         skipping the silent ones must not become skipping all of them",
    );

    // **And the notice's number is the truth**, not a constant that drifted.
    //
    // This is also what catches the two ways routing can fail: a dropped vector
    // makes `filed` fall short of the quoted count, a vector replayed under two
    // phases makes it exceed. **Identifying duplicates by message text was tried
    // first and is unsound** — `rumoca_eval_flat` emits *"expression evaluated
    // successfully result=Some(1)"* six times for six real evaluations, and no
    // substring distinguishes them (`docs/identity-and-provenance.md`). Counting
    // against a number the code computed is the sound form.
    let filed: usize = ["Instantiate", "Typecheck", "Flatten", "DAE construction"]
        .iter()
        .map(|p| {
            let (s, e) = bracket(p).unwrap_or_else(|| panic!("no {p} bracket"));
            // **Warn and Error count too.** `take_traces` maps Rumoca's event
            // levels onto three HRW levels, and Flatten's constant-injection
            // warnings arrive as `Warn` — counting only `Trace` here read 36
            // against the notice's 38 and looked like two lines had been lost.
            logs[s..=e]
                .iter()
                .filter(|x| matches!(x.level, LogLevel::Trace | LogLevel::Warn | LogLevel::Error))
                .count()
        })
        .sum();
    let notice = logs
        .iter()
        .find(|e| {
            matches!(e.level, LogLevel::Info)
                && e.message
                    .contains("are filed under the phase each one names")
        })
        .expect(
            "nothing explains why those brackets hold what they hold, or why some \
             lines stayed in the compile bracket. That is exactly the question a \
             reader is left holding \u{2014} it was asked twice",
        );
    assert!(
        notice.message.contains(&format!("{filed} trace line(s)")),
        "the notice quotes a different count than the log actually contains \
         ({filed} filed under the four phases): {}",
        notice.message,
    );
}

/// A `tracing::debug!` with a target nothing else uses, so the test below owns its
/// callsite. Its first call anywhere is what registers it.
fn emit_tracing_probe_event() {
    tracing::debug!(target: "hrw_tracing_probe", "probe");
}

/// **A callsite first reached on ANOTHER thread while tracing is on is still
/// captured on the worker's.**
///
/// tracing-core caches each callsite's interest when the callsite is first
/// reached. With exactly one dispatcher registered — HRW's — it takes a shortcut
/// (`has_just_one`) and asks only *the registering thread's* default, so a
/// callsite first reached on a thread with no subscriber is cached `never` for
/// every thread, the worker's included. Every later event from it is dropped.
///
/// Found 2026-11-27: `a_compile_with_tracing_on_leaves_nothing_behind` saw no
/// Rumoca trace at all — not even a `Warn` — in the parallel suite, because it
/// sorts early and other tests' compiles first reached Rumoca's callsites on their
/// own threads during its window. Alone it passed. In the app the same happens to
/// any callsite first reached off the worker thread, a rayon pool thread for one.
/// The fix keeps a second, inert dispatcher registered (`TRACING_KEEPS_TWO`).
#[test]
fn a_callsite_first_reached_on_another_thread_is_still_traced() {
    use std::sync::{Arc, Barrier};
    let tracing_on = Arc::new(Barrier::new(2));
    let reached_elsewhere = Arc::new(Barrier::new(2));
    let other = {
        let (tracing_on, reached_elsewhere) = (tracing_on.clone(), reached_elsewhere.clone());
        std::thread::spawn(move || {
            tracing_on.wait();
            emit_tracing_probe_event(); // first reached here, with no subscriber
            reached_elsewhere.wait();
        })
    };
    let captured = std::thread::spawn(move || {
        let mut w = WorkerState::new();
        w.handle(ToWorker::SetTracing(true), &|_: FromWorker| {});
        tracing_on.wait();
        reached_elsewhere.wait();
        emit_tracing_probe_event();
        let captured = TRACE_BUFFER.with(|buf| {
            buf.borrow()
                .iter()
                .filter(|(_, msg)| msg.contains("hrw_tracing_probe"))
                .count()
        });
        w.handle(ToWorker::SetTracing(false), &|_: FromWorker| {});
        captured
    })
    .join()
    .expect("traced thread");
    other.join().expect("other thread");
    assert_eq!(
        captured, 1,
        "the callsite was first reached on a thread with no subscriber, and its \
         cached interest silenced it on the traced thread too",
    );
}

/// **No pane shows content HRW invented — checked across every stage of several
/// test models, including the ones that fail.**
///
/// This is the class-level version of the fix applied one tab at a time on
/// 2026-08-04. The BLT tabs of a structurally singular model rendered blocks HRW
/// had computed itself, and **nothing about the pane distinguished them from the
/// compiler's**: well-formed JSON, every path resolving, the fidelity suite
/// green. What was missing was any record of *where the content came from*.
///
/// Two invariants, and the second is the one with teeth:
///
/// 1. **No production stage is [`Provenance::Hrw`]**. `Stage::computed` is the
///    only way to become one and nothing calls it, so this is a claim of absence
///    pinned to something that can fail — the moment a pane starts deriving its
///    own content, this test says so and the same commit must deal with how the
///    UI declares it.
/// 2. **A stage with no content and a stage with content are told apart by the
///    type, not by inspection.** `Empty` exactly when `value` is `None`.
///
/// **Test models deliberately include failures.** A healthy model reaches every
/// phase, so its stages are all populated and the interesting branch — a phase
/// that produced nothing — is never taken. `UnbalancedShaft` (balance −1) and
/// `CapacitorLoop` (structurally singular) are the ones that exercise it.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn no_stage_shows_content_hrw_invented() {
    let mut checked = 0usize;
    let mut empties = 0usize;
    for model in [
        "SingleInertia",
        "UnbalancedShaft",
        "CapacitorLoop",
        "Drivetrain",
    ] {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(model) else {
            panic!("{model}: expected a compiled result");
        };
        // `get` rather than `as_stage_pairs`, which yields only the values —
        // provenance is a property of the *stage*, and reading it off the value
        // is the very inspection this replaces.
        for kind in StageKind::COMPILATION {
            let (name, stage) = (kind.name(), stages.get(*kind));
            checked += 1;
            assert_ne!(
                stage.provenance,
                Provenance::Hrw,
                "{model}/{name} shows content HRW produced rather than the \
                 compiler's. That may be legitimate \u{2014} but it must be \
                 declared where the user can see it, and this test is the prompt \
                 to do that rather than let the pane pass as the compiler's",
            );
            let empty = stage.provenance == Provenance::Empty;
            assert_eq!(
                empty,
                stage.value.is_none(),
                "{model}/{name}: provenance says {:?} while value.is_none() is {}. \
                 These must agree, or 'this pane is showing nothing' becomes a \
                 judgement call made by reading the pane",
                stage.provenance,
                stage.value.is_none(),
            );
            if empty {
                empties += 1;
            }
        }
    }
    // **Non-vacuity, both halves.** Without content-bearing stages the Hrw check
    // is trivial; without empty ones the consistency check never sees the branch
    // that the fabrication took.
    assert!(checked >= 30, "only {checked} stage(s) examined");
    assert!(
        empties > 0,
        "no stage across four test models \u{2014} two of which fail \u{2014} came \
         back empty. Either the test models all now succeed, or absence stopped \
         being represented as absence, which is the defect this guards",
    );
}

/// **An invented bracket name is rejected.** The must-fire half, and it runs fast
/// because it needs no compile — the predicate is pure.
///
/// `"DAE pipeline"` is the real string that was in HRW's log until 2026-08-04: a
/// bracket wrapping five genuine phases under a parent that does not exist,
/// written because it read tidily. Doug found it running the DAE lab. **A test
/// that only checked real names against real logs would have passed the entire
/// time that string was shipping**, so the negative case is the test.
#[test]
fn the_bracket_check_rejects_an_invented_phase() {
    for invented in [
        "DAE pipeline",
        "DAE pipeline (12.0ms)",
        "Lowering pipeline",
        "Frontend",
        "Analysis",
    ] {
        assert!(
            !bracket_names_a_real_phase(invented),
            "{invented:?} is accepted as a log bracket. It names no StageKind and \
             is on no allow-list, so it is a phase that does not exist \u{2014} \
             which is exactly what \"DAE pipeline\" was",
        );
    }

    // Every real phase is accepted, with and without its closing timing.
    for k in StageKind::COMPILATION {
        assert_eq!(bracket_phase_name(k.log_name()), Some(k.log_name()));
        assert_eq!(
            bracket_phase_name(&format!("{} (0.1ms)", k.log_name())),
            Some(k.log_name()),
            "a closing bracket's timing suffix must not hide its name",
        );
    }
    // And the argued non-phase brackets, including the compile's long qualifier.
    assert_eq!(
        bracket_phase_name("Rumoca compile \u{2014} full pipeline; HRW takes the flat model"),
        Some("Rumoca compile"),
    );
    for b in NON_PHASE_BRACKETS {
        assert_eq!(bracket_phase_name(b), Some(*b));
    }
}

/// **Every bracket in a real compile names something that exists, and they pair.**
///
/// Two claims a log makes that nothing checked before 2026-08-04:
///
/// 1. **The name is real.** Covered as a class now: a bracket name must come from
///    a `StageKind::log_name()` or the argued `NON_PHASE_BRACKETS` list.
/// 2. **The nesting is real.** The pre-existing balance check counted starts
///    against ends, which a *mismatched* pair satisfies perfectly — open
///    `Flatten`, close `Typecheck`, and the count is still zero while the
///    indentation on screen tells the reader that one phase contains another.
///    This runs a stack of names instead.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn every_log_bracket_names_a_real_phase_and_pairs_with_its_own_end() {
    let logs = compile_test_model_logs_shared("SingleInertia");

    let brackets: Vec<_> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart | LogLevel::StageEnd))
        .collect();
    // Non-vacuity: a compile that logged nothing would pass every loop below.
    assert!(
        brackets.len() >= 20,
        "only {} bracket(s) in the log \u{2014} this cannot detect a bad one",
        brackets.len(),
    );

    let mut stack: Vec<&'static str> = Vec::new();
    for e in &brackets {
        let Some(name) = bracket_phase_name(&e.message) else {
            panic!(
                "log bracket {:?} names no phase. Every bracket is a claim that the \
                 named thing ran and that what is nested inside belongs to it \
                 \u{2014} a name that exists nowhere makes both claims unverifiable",
                e.message,
            );
        };
        match e.level {
            LogLevel::StageStart => stack.push(name),
            LogLevel::StageEnd => match stack.pop() {
                Some(open) => assert_eq!(
                    open, name,
                    "bracket {:?} closes while {open:?} is the innermost open one. \
                     The counts still balance, so the old check passed \u{2014} but \
                     the indentation now shows one phase containing another that it \
                     does not",
                    e.message,
                ),
                None => panic!("{:?} closes a bracket that was never opened", e.message),
            },
            _ => unreachable!("filtered above"),
        }
    }
    assert!(
        stack.is_empty(),
        "left open at the end of the compile: {stack:?}",
    );
}

/// **A healthy compile logs every phase, once each, in pipeline order.**
///
/// # The gap this closes, and why it is the one that matters for `worker.rs`
///
/// The fidelity programme (F1–F9) verifies **nouns**: is this structure what Rumoca
/// produced? `CLAUDE.md` states plainly that the **verbs** are outside it — *which
/// phase ran, in what order, nested inside what, what it declined to do* — and the
/// verbs are exactly what the compile path decides.
///
/// [`every_log_bracket_names_a_real_phase_and_pairs_with_its_own_end`] covers two of
/// them: every bracket **names** something real, and the nesting **pairs**. Neither
/// says anything about **order** or **completeness**. A change that ran Flatten
/// before Typecheck, or silently skipped Events, produces a log whose every bracket
/// is real and whose every pair matches — and passes.
///
/// That is the shape this repository keeps finding: a check whose claim is narrower
/// than the reader assumes. Here the assumption is dangerous, because a reader
/// learning the pipeline **reads the log as the pipeline**.
///
/// # Why the expectation is derived and not written down
///
/// It is `StageKind::COMPILATION` itself, so a phase added to the compiler is
/// required in the log the day it is added, with nobody remembering to update a
/// list. The same reasoning as the stage roster in `architecture.md`.
///
/// # Why a healthy test model
///
/// A *failing* compile is supposed to stop early — later phases log nothing because
/// they did not run, which is the log telling the truth. `SingleInertia` reaches the
/// end, so for it "every phase" is the honest expectation. A test model that stops is
/// covered by [`crate::fidelity::tests::a_rumoca_failure_is_represented_faithfully`].
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_healthy_compile_logs_every_phase_once_in_pipeline_order() {
    let logs = compile_test_model_logs_shared("SingleInertia");

    // Opening brackets only, and only those naming a phase — the outer
    // "Rumoca compile" wrapper and its siblings are real brackets that are not
    // phases, which is what `NON_PHASE_BRACKETS` exists to say.
    let observed: Vec<&'static str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart))
        .filter_map(|e| bracket_phase_name(&e.message))
        .filter(|name| !NON_PHASE_BRACKETS.contains(name))
        .collect();

    let expected: Vec<&'static str> = StageKind::COMPILATION
        .iter()
        .map(|k| k.log_name())
        .collect();

    assert_eq!(
        observed, expected,
        "\nthe log's phase sequence is not the pipeline.\n  logged:   {observed:?}\n  \
         pipeline: {expected:?}\n\nEvery bracket may still name a real phase and \
         every pair may still match — those are checked next door and would not \
         notice this. A reader learns the pipeline by reading this log, so an order \
         it does not have, or a phase it skipped in silence, teaches the pipeline \
         wrong.",
    );
}

/// **Every bracket reports a time, and no bracket costs less than what it contains.**
///
/// The third verb, after *which phase ran* and *in what order*: **how long, and
/// charged to whom.** The log's timings are what the reader uses to say where a
/// compile spends itself, so they are claims like any other.
///
/// # The two invariants, and why only these two
///
/// 1. **Every close carries a parseable time.** A bracket that closes without one
///    drops silently out of the timeline — present in the log, absent from the
///    picture it is read for.
/// 2. **A bracket's direct children sum to no more than the bracket itself.** This
///    is the *attribution* invariant: a child charged time it spent outside its
///    parent, or counted twice, breaks it. `run_stage!` already takes care over
///    this — captured output is replayed **before** the clock starts, because
///    charging it to the extraction *"would be a second small fiction of the kind
///    this bracket exists to end"* — and until now that care rested on a comment.
///
/// **What is deliberately NOT asserted: that a phase takes nonzero time.** Measured
/// 2026-08-24 before writing this — `Initialization` and `Events` both report
/// **0.0ms** on `SingleInertia`, honestly, because they read fields the DAE already
/// carries. An invariant fitted to a guess would have failed on the truth.
///
/// **Nor is any absolute duration.** How long a phase *should* take is performance,
/// which this project does not optimise for; whether the log describes what
/// happened is accuracy, which it ranks first.
///
/// # The shape the measurement corrected
///
/// `"Rumoca compile"` is **not** a parent of every phase — it wraps Instantiate,
/// Typecheck, Flatten and DAE construction, while Parse, Resolve and everything
/// from Structural analysis on are its siblings. A "sum of phases ≤ the whole
/// compile" check would have been simply wrong, and only reading a real log said so.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn every_bracket_is_timed_and_none_costs_less_than_its_contents() {
    /// `"Flatten (0.4ms)"` and `"Rumoca compile (1253.0ms; +8.0ms reading …)"` —
    /// the first number before `ms`, which is the bracket's own span.
    fn millis(msg: &str) -> Option<f64> {
        let open = msg.rfind('(')?;
        let rest = &msg[open + 1..];
        let ms = rest.find("ms")?;
        rest[..ms].trim().parse::<f64>().ok()
    }

    let logs = compile_test_model_logs_shared("SingleInertia");

    // Each open frame accumulates the time of its direct children.
    let mut stack: Vec<(String, f64)> = Vec::new();
    let mut timed = 0usize;
    for e in &logs {
        match e.level {
            LogLevel::StageStart => stack.push((e.message.clone(), 0.0)),
            LogLevel::StageEnd => {
                let Some((name, children)) = stack.pop() else {
                    panic!("{:?} closes a bracket that was never opened", e.message);
                };
                let Some(own) = millis(&e.message) else {
                    panic!(
                        "bracket {:?} closes without a time. It is in the log and \
                         missing from the timeline the log is read for",
                        e.message,
                    );
                };
                timed += 1;
                assert!(
                    children <= own + 0.05,
                    "{name:?} reports {own}ms but the brackets inside it sum to \
                     {children}ms. A phase charged time it did not spend inside its \
                     parent, or counted twice \u{2014} either way the timeline \
                     attributes work to the wrong phase.",
                );
                if let Some((_, parent_children)) = stack.last_mut() {
                    *parent_children += own;
                }
            }
            _ => {}
        }
    }

    assert!(stack.is_empty(), "left open at the end: {stack:?}");
    assert!(
        timed >= 11,
        "only {timed} timed bracket(s) \u{2014} this cannot detect an untimed one",
    );
}

/// **The "no instrumentation" claim is still true.**
///
/// `UNINSTRUMENTED_PHASES` tells the reader that silence from these phases means
/// *unwired*, not *quiet*. That is a claim of **absence**, and this project's
/// standing rule is that a claim of absence rots unnoticed unless something
/// fails when it stops being true — acting on a wrong positive means going to
/// look and finding nothing, while acting on a wrong negative means **not
/// looking**.
///
/// So this counts tracing call sites in each named crate. Instrument one of them
/// upstream and this fails until the entry is removed, which is the only way the
/// notice can stay honest across a rebase.
///
/// **Both directions.** A listed crate must have none, *and* a crate known to be
/// instrumented must not be listed — otherwise an over-broad list would silence
/// real output in the reader's mind, which is the same defect pointed the other
/// way.
#[test]
fn the_uninstrumented_phase_list_matches_the_crates() {
    // `tracing::debug!` and friends, plus the bare form after a `use tracing::…`.
    fn tracing_sites(crate_dir: &Path) -> usize {
        fn walk(dir: &Path, out: &mut usize) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let Ok(src) = std::fs::read_to_string(&p) else {
                        continue;
                    };
                    // Only `tracing`'s macros count: the parser's generated code
                    // uses `parol_runtime::log::trace`, which HRW never sees, and
                    // treating that as instrumentation would make the notice lie
                    // in the more damaging direction.
                    let uses_tracing = src.contains("use tracing") || src.contains("tracing::");
                    for m in [
                        "tracing::debug!",
                        "tracing::info!",
                        "tracing::warn!",
                        "tracing::trace!",
                        "tracing::error!",
                    ] {
                        *out += src.matches(m).count();
                    }
                    // **Crate-local trace macros count too.** Counting only
                    // `tracing::` undercounted `rumoca-phase-structural` by
                    // 27 — it wraps every call in `structural_trace!`, so the
                    // naive count read the *best* instrumented phase as the
                    // worst. A test that undercounts here would let a genuinely
                    // instrumented crate stay on the silent list.
                    *out += src.matches("_trace!(").count();
                    if uses_tracing && !src.contains("parol_runtime::log") {
                        for m in [
                            "\n    debug!(",
                            "\n    info!(",
                            "\n    warn!(",
                            "\n    trace!(",
                        ] {
                            *out += src.matches(m).count();
                        }
                    }
                }
            }
        }
        let mut n = 0;
        walk(&crate_dir.join("src"), &mut n);
        n
    }

    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("hrw/ has a parent")
        .join("crates");
    assert!(
        crates.is_dir(),
        "the Rumoca crates must be beside hrw/: {crates:?}"
    );

    for (phase, krate, why) in UNINSTRUMENTED_PHASES {
        match krate {
            // Backed by a real crate: it must genuinely emit nothing.
            Some(krate) => {
                let dir = crates.join(krate);
                assert!(
                    dir.is_dir(),
                    "{phase} names {krate}, which is not a crate. An absent \
                     directory greps as zero call sites, so a wrong crate name \
                     makes this whole notice a self-confirming fiction \u{2014} \
                     which is exactly how the first draft claimed two phases were \
                     uninstrumented when they were not phases at all.",
                );
                let n = tracing_sites(&dir);
                assert_eq!(
                    n, 0,
                    "{phase} is listed as silent ({why}), but {krate} now has {n} \
                     tracing call site(s). The log is telling readers to expect \
                     silence from a phase that speaks \u{2014} remove the entry.",
                );
            }
            // **Claimed to render DAE data without calling Rumoca.** Checked by
            // reading the stage function: if it names any `rumoca_phase_*`, a
            // real algorithm runs and the tab can emit traces after all.
            //
            // This check exists because the first version only asked whether a
            // crate named `rumoca-phase-<tab>` existed — which is *no evidence at
            // all*, and duly passed for Initialization, whose
            // `initialization_stage` calls
            // `rumoca_phase_structural::build_ic_plan` on its eleventh line.
            //
            // **Bounded, and honestly so**: it reads the stage function's own
            // body, so a Rumoca call hidden inside a helper would escape it. That
            // is a weaker guarantee than the crate-count branch above and is
            // stated rather than implied.
            None => {
                let worker = std::fs::read_to_string(
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/worker.rs"),
                )
                .expect("worker.rs must be readable");
                let needle = format!("fn {}_stage(", phase.to_lowercase());
                let start = worker.find(&needle).unwrap_or_else(|| {
                    panic!("{phase} claims to be HRW-derived but has no {needle}")
                });
                let body_end = worker[start..]
                    .find("\nfn ")
                    .map(|e| start + e)
                    .unwrap_or(worker.len());
                let body = &worker[start..body_end];
                assert!(
                    !body.contains("rumoca_phase_"),
                    "{phase} is described as rendering DAE data ({why}), but \
                     {needle} calls into a rumoca_phase_* crate \u{2014} a real \
                     algorithm runs, so the tab can emit tracing and must not be \
                     listed as permanently silent",
                );
            }
        }
    }

    // The other direction: a crate that *is* instrumented must not be listed.
    //
    // **`rumoca-phase-dae` left this control on 2026-11-03** — v0.10.0 emits no
    // tracing from it, so it moved to `UNINSTRUMENTED_PHASES` and asserting it
    // speaks would now be asserting the stale premise this control exists to catch.
    // `rumoca-phase-instantiate` replaces it (4 sites against flatten's 10), chosen
    // because two crates are what make this a control rather than a single point.
    for krate in ["rumoca-phase-flatten", "rumoca-phase-instantiate"] {
        assert!(
            tracing_sites(&crates.join(krate)) > 0,
            "{krate} was expected to be instrumented; if that changed, this test's \
             own premise is stale and the notice needs rechecking",
        );
        assert!(
            !UNINSTRUMENTED_PHASES
                .iter()
                .any(|(_, k, _)| *k == Some(krate)),
            "{krate} emits tracing but is listed as silent",
        );
    }

    // And the notice actually names them, rather than being an empty sentence.
    let notice = uninstrumented_notice();
    for (phase, _, _) in UNINSTRUMENTED_PHASES {
        assert!(
            notice.contains(phase),
            "the notice must name {phase}: {notice}"
        );
    }
}

/// **Every Rumoca phase crate is either shown or deliberately excluded.**
///
/// Doug, 2026-08-04: *"have we correctly accounted for all rumoca phases in the
/// logs and our stage tabs now?"* — a question I had answered wrongly three times
/// by reasoning from silence. This makes it a matter of record instead.
///
/// **The failure mode it guards is a phase HRW never mentions.** A tab that
/// should not exist is visible and gets questioned; a phase with no tab is
/// invisible, and a student mapping the chain has no way to learn it was there.
/// That is the wrong-negative shape again, and the reason `rumoca-phase-codegen`
/// is named below rather than merely absent.
///
/// Add a phase crate upstream and this fails until it is either given a stage or
/// listed here with a reason — which is the only way the answer stays true across
/// a rebase.
#[test]
fn every_rumoca_phase_crate_is_shown_or_explained() {
    /// Which HRW stage tab shows each Rumoca phase.
    ///
    /// Checked against `StageKind::ALL`, **not** against `worker.rs` text: HRW
    /// does not name every phase crate directly — resolution runs through the
    /// session inside `rumoca-compile` — so "does the source mention it" answers
    /// the wrong question and fails on `rumoca-phase-resolve`, which is plainly
    /// shown. **What matters is whether a reader can see the phase**, and a tab
    /// is what they see.
    const PHASE_TO_STAGE: &[(&str, &str)] = &[
        ("rumoca-phase-parse", "Parse"),
        ("rumoca-phase-resolve", "Resolve"),
        ("rumoca-phase-instantiate", "Instantiate"),
        ("rumoca-phase-typecheck", "Typecheck"),
        ("rumoca-phase-flatten", "Flatten"),
        ("rumoca-phase-dae", "DAE"),
        // One crate, three tabs: structural analysis, index reduction and the
        // IC plan (`build_ic_plan`) all live here. Naming one is enough to
        // establish the phase is reachable.
        ("rumoca-phase-structural", "Structural"),
        ("rumoca-phase-solve", "Solve lowering"),
    ];

    /// Phase crates HRW deliberately does not run, and why.
    const NOT_IN_HRWS_PATH: &[(&str, &str)] = &[
        (
            "rumoca-phase-codegen",
            "HRW simulates through `rumoca-sim` and the solver crates rather than \
             generating code; codegen serves the MLIR/native execution path \
             (`rumoca-exec-mlir`), which HRW does not take. It is not a gap in the \
             chain HRW shows \u{2014} it is a different branch of it.",
        ),
        (
            "rumoca-phase-galec",
            "an EXPORT target, not a step toward simulation: it projects a checked \
             DAE/Solve model into GALEC Algorithm Code for eFMI (eFMI Standard \
             1.0.0 Beta 1 \u{a7}3.2, Rumoca's SPEC_0034). HRW simulates in-process \
             through `rumoca-sim`, so it never asks for an eFMI package. Worth \
             knowing rather than hiding: eFMI is how a Modelica model becomes code \
             an ECU supplier will accept, which is the industrial end of the chain \
             HRW shows the front of.",
        ),
        (
            "rumoca-phase-parse-galec",
            "the parser for GALEC source, the other direction of the eFMI branch \
             above. HRW only ever hands Rumoca Modelica.",
        ),
    ];

    /// Phase crates that **do** run in HRW's compile but have no stage of their own,
    /// and why a tab would be the wrong answer.
    ///
    /// **A third category, added 2026-11-03, because neither of the first two was
    /// true.** `rumoca-phase-autodiff` arrived in v0.10.0 and this test offered a
    /// stage tab or `NOT_IN_HRWS_PATH`. The second would have been a false claim —
    /// `rumoca-compile` depends on the crate, so HRW runs it on every compile — and
    /// the first would invent a pipeline stage that does not exist.
    const RUNS_WITHOUT_A_STAGE: &[(&str, &str)] = &[(
        "rumoca-phase-autodiff",
        "a source-to-source rewrite that runs BEFORE parsing: `expand_source` turns \
         a `jacobian(f(a, b), a)` call into a generated plain-Modelica function and \
         replaces the call with one to it, so every later phase, every target and \
         OpenModelica all see ordinary Modelica. It has no IR of its own, and its \
         effect is visible in the Parse stage's AST \u{2014} which is the point of \
         doing it there. A tab would have to show the rewritten source, which the \
         Source pane already does.",
    )];

    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("hrw/ has a parent")
        .join("crates");

    let mut phase_crates: Vec<String> = std::fs::read_dir(&crates)
        .expect("crates/ must be readable")
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            (n.starts_with("rumoca-phase-") && e.path().is_dir()).then_some(n)
        })
        .collect();
    phase_crates.sort();
    assert!(
        phase_crates.len() >= 9,
        "expected the workspace's phase crates, found {phase_crates:?}",
    );

    let stage_names: Vec<&str> = StageKind::ALL.iter().map(|s| s.name()).collect();

    for krate in &phase_crates {
        let shown = PHASE_TO_STAGE.iter().find(|(k, _)| k == krate);
        let excused = NOT_IN_HRWS_PATH.iter().any(|(k, _)| k == krate)
            || RUNS_WITHOUT_A_STAGE.iter().any(|(k, _)| k == krate);
        assert!(
            shown.is_some() || excused,
            "{krate} is a Rumoca phase that HRW neither shows nor explains. Give it \
             a stage tab, or name it in NOT_IN_HRWS_PATH (HRW does not run it) or \
             RUNS_WITHOUT_A_STAGE (it runs but has no IR of its own), with the \
             reason \u{2014} an unmentioned phase is invisible to someone learning \
             the chain from HRW, which is the one kind of gap nobody notices.",
        );
        if let Some((_, stage)) = shown {
            assert!(
                stage_names.contains(stage),
                "{krate} maps to a stage named {stage:?}, which is not in \
                 StageKind::ALL ({stage_names:?})",
            );
        }
        assert!(
            !(shown.is_some() && excused),
            "{krate} is both mapped to a stage and excused; the exclusion is stale",
        );
    }

    // Neither table may name a crate that no longer exists. **A missing
    // directory is exactly what made three earlier claims here self-confirming**
    // — it greps as zero, reads as "nothing there", and proves nothing.
    for (krate, _) in PHASE_TO_STAGE
        .iter()
        .chain(NOT_IN_HRWS_PATH.iter())
        .chain(RUNS_WITHOUT_A_STAGE.iter())
    {
        assert!(
            crates.join(krate).is_dir(),
            "{krate} is named in this test but is not a crate",
        );
    }
}

/// **The resolve-failure predicate, tested away from the compile path.**
///
/// Unit-tested on synthesized diagnostics deliberately: the end-to-end tests take
/// minutes and confound five things, and this is the one decision the A3 change
/// turns on. The numbers below are the measured ones —
/// `resolve_diagnostics_indicate_failure`'s doc comment carries the table.
///
/// # REWRITTEN 2026-11-03, because this test's premise WAS the bug
///
/// It used to assert *"a single error must surface even buried in library noise"*,
/// on label-less diagnostics, with a comment saying a span *"would be scaffolding
/// that implies this test cares where the diagnostic points."*
///
/// **Where the diagnostic points is the whole question.** On 0.9.20 it did not
/// matter, because the library emitted no errors — so "any error is this model's
/// error" and "this model's errors" agreed on every input that occurred. v0.10.0's
/// MSL emits about 75 resolve errors, the two answers diverged, and every test model's
/// Resolve stage read `Failed`.
///
/// So the diagnostics here now carry spans, and the test is about attribution rather
/// than severity. **The severity row is kept** — a library *warning* must still not
/// fail a model, which was the original point and is still true.
#[test]
fn a_library_warning_is_not_a_resolve_failure() {
    use rumoca_core::{Diagnostic, Diagnostics, Label, Span, source_id_for_name};

    const MODEL: &str = "C:/test-models/TwoLoops.mo";
    const LIBRARY: &str = "C:/vendor/msl/Modelica/Mechanics/Translational.mo";

    let at = |file: &str, severity, msg: &str| Diagnostic {
        severity,
        code: None,
        message: msg.to_owned(),
        labels: vec![Label::primary(Span::from_offsets(
            source_id_for_name(file),
            0,
            1,
        ))],
        notes: Vec::new(),
    };

    // The good test model's real shape on 0.9.20: many diagnostics, none errors.
    let mut clean = Diagnostics::new();
    for i in 0..33 {
        clean.emit(at(
            LIBRARY,
            rumoca_core::DiagnosticSeverity::Warning,
            &format!("library note {i}"),
        ));
    }
    assert!(
        !resolve_diagnostics_indicate_failure(&clean, MODEL),
        "33 non-error diagnostics is what a HEALTHY model looks like in this \
         workspace; treating any diagnostic as failure would fail every model",
    );

    // **The 0.10.0 shape: the same noise plus the library's own ERRORS.**
    let mut library_errors = clean.clone();
    for name in ["startForward", "v_relfric", "locked"] {
        library_errors.emit(at(
            LIBRARY,
            rumoca_core::DiagnosticSeverity::Error,
            &format!(
                "reference to non-constant variable '{name}' from a lexically \
                 nested class is not allowed (MLS \u{a7}5.3.1)"
            ),
        ));
    }
    assert!(
        !resolve_diagnostics_indicate_failure(&library_errors, MODEL),
        "an error in a LIBRARY file is not this model's resolve failure \u{2014} \
         this is the 2026-11-03 defect, which marked all 25 test models `Failed`",
    );

    // An error in the model's own file is.
    let mut broken = library_errors.clone();
    broken.emit(at(
        MODEL,
        rumoca_core::DiagnosticSeverity::Error,
        "unresolved component reference: 'missingGain'",
    ));
    assert!(
        resolve_diagnostics_indicate_failure(&broken, MODEL),
        "a single error in the model's OWN source must surface even buried in \
         library noise \u{2014} a Resolve tab silent on a real failure is the \
         dangerous direction of this change",
    );

    // And only that one is reported, which is what the pane shows the reader.
    let reported = model_resolve_errors(&broken, MODEL);
    assert_eq!(
        reported.len(),
        1,
        "exactly the model's own error is reported, not the library's three: {:?}",
        reported.iter().map(|d| &d.message).collect::<Vec<_>>(),
    );

    // Empty is not failure.
    assert!(!resolve_diagnostics_indicate_failure(
        &Diagnostics::new(),
        MODEL
    ));

    // **A label-less error is not attributed to this model**, deliberately. It
    // cannot be placed, and treating an unplaceable error as local is precisely
    // how the library's became every test model's.
    let mut unplaceable = Diagnostics::new();
    unplaceable.emit(Diagnostic {
        severity: rumoca_core::DiagnosticSeverity::Error,
        code: None,
        message: "an error with nowhere to point".into(),
        labels: Vec::new(),
        notes: Vec::new(),
    });
    assert!(
        !resolve_diagnostics_indicate_failure(&unplaceable, MODEL),
        "an unplaceable error must not be charged to this model",
    );
}

/// **The matching animation's frames come from the compile.**
///
/// Doug, 2026-08-04: *"our ability to play animations is tremendously valuable
/// and I want to preserve that. But I want to capture the data for those
/// animations during the actual compilation rather than use replays."*
///
/// Until then the animation re-ran `maximum_matching` on the incidence matrix
/// when its tab was opened. Deterministic, so it agreed — but it agreed **by luck
/// of the algorithm**, and the search a reader watched described an execution
/// that produced nothing, while the blocks on screen came from one nobody saw.
///
/// **Checked against the report, not against a number.** The captured frames must
/// end at the matching the report published; a re-derivation that happened to
/// differ would show a search converging on the wrong answer, which is the one
/// failure this change exists to make impossible.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_matching_animation_is_fed_by_the_compile() {
    use rumoca_phase_structural::MatchingStep;

    let FromWorker::Compiled {
        matching_frames,
        stages,
        ..
    } = compile_test_model_shared("ProportionalLoop")
    else {
        panic!("expected Compiled");
    };

    assert!(
        !matching_frames.is_empty(),
        "no frames captured \u{2014} the animation would fall back to re-deriving, \
         silently, and this change would have done nothing",
    );

    // ProportionalLoop is the corpus's smallest model whose matching has to back
    // up, so a capture of the real run must contain a displacement. A capture of
    // the wrong thing very likely would not.
    assert!(
        matching_frames
            .iter()
            .any(|f| matches!(f.step, MatchingStep::TryDisplace { .. })),
        "ProportionalLoop's search displaces an earlier assignment; frames \
         without one are not this model's search",
    );

    // **The frames must land on the matching the report published.** The last
    // frame's state is the algorithm's answer; the report's `matching` is what
    // every downstream stage used.
    let published = stages
        .structural
        .value
        .as_ref()
        .and_then(|v| v.get("matching"))
        .and_then(|m| m.as_array())
        .expect("the structural report carries its matching");
    let final_frame = matching_frames.last().expect("checked non-empty");
    let matched_in_frames = final_frame.match_eq.iter().filter(|m| m.is_some()).count();
    assert_eq!(
        matched_in_frames,
        published.len(),
        "the captured search ends on a different matching than the report \
         published \u{2014} the animation would replay a run that did not produce \
         what the rest of the pipeline used",
    );
}

/// **The Tarjan animation's frames come from the compile too.**
///
/// Same provenance argument as matching: `build_structural_report` runs the SCC
/// search inside `blt::build_blt_blocks` and returns only the blocks, so the
/// animation re-ran it on tab open — agreeing by determinism, replaying a search
/// that produced nothing.
///
/// **Checked against the report's block structure**, not a frame count.
/// `ProportionalLoop`'s three equations form one coupled block, so the captured
/// search must find a component of size 3 — a capture of a different run, or of a
/// different model, would not.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_tarjan_animation_is_fed_by_the_compile() {
    let FromWorker::Compiled {
        tarjan_frames,
        stages,
        ..
    } = compile_test_model_shared("ProportionalLoop")
    else {
        panic!("expected Compiled");
    };

    assert!(
        !tarjan_frames.is_empty(),
        "no SCC frames captured \u{2014} the animation would silently fall back to \
         re-deriving and this change would have done nothing",
    );

    // The report says how many equations are in coupled blocks; the search that
    // produced it must have visited at least that many nodes.
    let coupled = stages
        .structural
        .value
        .as_ref()
        .and_then(|v| v.get("coupled_block_count"))
        .and_then(serde_json::Value::as_u64)
        .expect("the structural report counts its coupled blocks");
    assert_eq!(
        coupled, 1,
        "precondition: ProportionalLoop is the corpus's one-coupled-block model",
    );

    // **One Tarjan RUN, and the component it found.**
    //
    // This asserted `tarjan_frames.len() >= 3` until 2026-11-03, when it began
    // failing with *"a three-equation SCC cannot be found in 1 frames"*. Nothing
    // was broken: `tarjan_frames` became `Vec<Vec<TarjanRecord>>` on the v0.10.0
    // observer seam, grouped per run, so its `len()` is the number of **searches**
    // and 1 is the correct answer. The test was reading a count of runs as a count
    // of steps — *measure the unit* in a test rather than in a report.
    //
    // So it now checks what this test's own doc comment always said it did: the
    // block structure. An `SccFound` carrying three members can only come from a
    // search over this system, which a count of anything cannot establish.
    assert_eq!(
        tarjan_frames.len(),
        1,
        "one coupled block means one traced SCC search over the condensed graph",
    );
    let found: Vec<usize> = tarjan_frames[0]
        .iter()
        .filter_map(|r| match &r.step {
            rumoca_phase_structural::TarjanStepRecord::SccFound { members, .. } => {
                Some(members.len())
            }
            _ => None,
        })
        .collect();
    assert!(
        found.contains(&3),
        "the captured search must report a component of size 3 \u{2014} \
         ProportionalLoop's one coupled block. Component sizes found: {found:?}",
    );
}

/// **Tearing frames come from the compile, segmented per coupled block.**
///
/// The last recorded animation to stop re-deriving. `walk_blocks` rebuilt four
/// things to get here — incidence, matching, Tarjan, then the tearing itself —
/// so the loops a reader watched being torn were torn by a run that produced
/// nothing.
///
/// **`TwoLoops` is the test model that makes the segmenting testable rather than
/// merely asserted**: two coupled blocks of size 2. A flat capture, or one that
/// mis-assigned segments to blocks, would show one loop's reasoning under the
/// other with nothing on screen to say so.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn tearing_frames_are_captured_per_coupled_block() {
    let FromWorker::Compiled {
        tearing_frames,
        stages,
        ..
    } = compile_test_model_shared("TwoLoops")
    else {
        panic!("expected Compiled");
    };

    let blocks = stages
        .structural
        .value
        .as_ref()
        .and_then(|v| v.get("blocks"))
        .and_then(serde_json::Value::as_array)
        .expect("the structural report lists its blocks");
    let coupled = blocks
        .iter()
        .filter(|b| b.get("kind").and_then(serde_json::Value::as_str) == Some("coupled"))
        .count();

    assert_eq!(coupled, 2, "precondition: TwoLoops has two coupled blocks");
    assert_eq!(
        tearing_frames.len(),
        coupled,
        "one segment per coupled block. A different count means the segments \
         cannot be matched to blocks, and pairing them anyway would animate one \
         loop's reasoning under another",
    );
    assert!(
        tearing_frames.iter().all(|seg| !seg.is_empty()),
        "every coupled block was torn, so no segment should be empty: {:?}",
        tearing_frames.iter().map(Vec::len).collect::<Vec<_>>(),
    );

    // Each segment must open with its own Start — that is what delimits them,
    // so a flat capture spliced into one list would fail here.
    // **`BlockStart`, and the segmentation is per block rather than per pass.**
    // One coupled block yields up to two passes under different tear
    // priorities, so splitting on `PassStart` would cut a block in half; the
    // ordinal `BlockStart` carries is what keeps a block's tears off another
    // block's rows, so the assertion checks it rather than just the variant.
    use rumoca_phase_structural::TearingStep;
    for (i, seg) in tearing_frames.iter().enumerate() {
        assert!(
            matches!(seg[0].step, TearingStep::BlockStart { ordinal, .. } if ordinal == i),
            "segment {i} does not begin at the BlockStart declaring ordinal {i}; \
             the segmenting is not tracking block boundaries",
        );
    }
}

/// **A singular system produces no BLT frames, and none are invented.**
///
/// Doug, 2026-08-04: *"it would be helpful if the parts of the UI which depend
/// upon the BLT blocks made clear that no BLT blocks are available because no
/// attempt was made by the compiler to create those BLT blocks."*
///
/// Measured before the fix: on `CapacitorLoop` the compiler matches 13 of 14,
/// declares the system singular and returns before `build_blt_blocks` — yet the
/// Tarjan tab built its own matching and BLT and drew a **non-empty** SCC
/// decomposition of blocks that were never created.
///
/// This pins the compiler's half of the contract: **matching runs, Tarjan and
/// tearing do not.** If a future change made `build_structural_report` continue
/// past a singular matching, the tabs' explanation would become wrong and this
/// says so.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_singular_system_captures_matching_but_no_blocks() {
    let FromWorker::Compiled {
        matching_frames,
        tarjan_frames,
        tearing_frames,
        stages,
        ..
    } = compile_test_model_shared("CapacitorLoop")
    else {
        panic!("expected Compiled");
    };

    // Precondition: this test model really is the singular one.
    let err = stages
        .structural
        .value
        .as_ref()
        .and_then(|v| v.get("error"))
        .and_then(|e| e.get("message"))
        .and_then(serde_json::Value::as_str)
        .expect("CapacitorLoop's structural stage reports why it stopped");
    assert!(
        err.contains("singular"),
        "expected a singularity, got {err:?}"
    );

    assert!(
        !matching_frames.is_empty(),
        "matching runs before the singularity is discovered, so its search IS \
         capturable \u{2014} this is what the matching lab's third act shows",
    );
    assert!(
        tarjan_frames.is_empty(),
        "the compiler returned before build_blt_blocks, so there is no SCC search \
         to capture. {} frames means it now continues past a singular matching, \
         and the tabs' explanation is stale",
        tarjan_frames.len(),
    );
    assert!(
        tearing_frames.is_empty(),
        "nor any tearing: there are no blocks to tear",
    );

    // And the report carries no `blocks`, which is what `from_captured` keys on.
    assert!(
        stages
            .structural
            .value
            .as_ref()
            .and_then(|v| v.get("blocks"))
            .is_none(),
        "a singular report must not carry blocks",
    );
}

/// Simulation also emits log entries with timing.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn simulation_emits_log_entries() {
    let logs = std::sync::Mutex::new(Vec::new());
    {
        let mut w = shared_worker().lock().unwrap_or_else(|e| e.into_inner());
        let path = PathBuf::from(format!(
            "{}/test-models/SingleInertia.mo",
            env!("CARGO_MANIFEST_DIR")
        ));
        w.simulate(
            CompileTarget::File(&path, None),
            "SingleInertia",
            1.0,
            None,
            &|msg: FromWorker| {
                if let FromWorker::Log(entry) = msg {
                    logs.lock().unwrap().push(entry);
                }
            },
        )
        .expect("simulate");
    }
    let logs = logs.into_inner().unwrap();
    let stage_starts: Vec<&str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart))
        .map(|e| e.message.as_str())
        .collect();
    assert!(
        stage_starts.contains(&"Compile (for simulation)"),
        "missing compile stage"
    );
    // **Where the runtime came from is stated, one way or the other** (2026-11-26).
    // A Run integrates the runtime the compile prepared when it is for the same
    // source, and says so; otherwise it prepares afresh under its own bracket. Which
    // one happens here depends on what this thread compiled before, so the claim is
    // that exactly one of the two is logged — never neither, which would leave the
    // reader unable to tell which preparation was integrated.
    let reused = logs
        .iter()
        .any(|e| e.message == "integrating the prepared runtime the stage tabs show");
    let prepared = stage_starts.contains(&"Rumoca solve lowering");
    assert!(
        reused != prepared,
        "the log must say which preparation was integrated: reused={reused}, \
         prepared afresh={prepared}",
    );
    assert!(
        stage_starts.contains(&"Integration"),
        "missing integration stage"
    );
}

// -----------------------------------------------------------------------
// Error-path tests (TD-14): verify that the worker reports errors
// correctly when given bad inputs, rather than panicking.
// -----------------------------------------------------------------------

/// Compiling a nonexistent file reports a parse-stage error (file read
/// failure) instead of panicking.
#[test]
fn compile_nonexistent_file_reports_error() {
    let mut w = WorkerState::new();
    let path = PathBuf::from("/tmp/hrw_test_nonexistent_file_that_does_not_exist.mo");
    let result = w.compile(&path, &|_: FromWorker| {});
    let FromWorker::Compiled { stages, .. } = result else {
        panic!("expected Compiled");
    };
    assert!(
        stages.parse.note_is_error(),
        "parse stage should flag an error for a missing file"
    );
    assert!(
        stages
            .parse
            .note
            .as_deref()
            .unwrap_or("")
            .contains("read error"),
        "parse note should mention a read error, got: {:?}",
        stages.parse.note
    );
}

/// Compiling a file with invalid Modelica syntax reports a parse-stage
/// error (the parser rejects the input).
#[test]
fn compile_invalid_syntax_reports_parse_error() {
    let tmp_dir = PathBuf::from(concat!(
        "/tmp/claude-1000/-home-dougdew-dev-rumoca/",
        "0033dab5-98a0-4f7a-8241-a545c97992aa/scratchpad"
    ));
    std::fs::create_dir_all(&tmp_dir).expect("create scratchpad dir");
    let bad_file = tmp_dir.join("bad_syntax.mo");
    std::fs::write(&bad_file, "not valid modelica {").expect("write temp file");

    let mut w = WorkerState::new();
    let result = w.compile(&bad_file, &|_: FromWorker| {});
    let FromWorker::Compiled { stages, .. } = result else {
        panic!("expected Compiled");
    };
    assert!(
        stages.parse.note_is_error(),
        "parse stage should flag an error for invalid syntax"
    );
    assert!(
        stages.parse.note.is_some(),
        "parse stage should carry an error message"
    );
}

/// Calling `open_def` on a fresh worker (no compilation, no resolved tree)
/// returns a `DefTree` with `result: Err(...)` instead of panicking.
#[test]
fn open_def_without_resolved_tree_reports_error() {
    let mut w = WorkerState::new();
    let result = w.open_def("SomeName");
    let FromWorker::DefTree { result, .. } = result else {
        panic!("expected DefTree");
    };
    assert!(
        result.is_err(),
        "open_def on a fresh worker should return Err"
    );
}

/// `extract_class` with a name that doesn't exist in the tree returns a
/// `Stage` with `note_is_error == true`.
#[test]
fn extract_class_missing_name_reports_error() {
    let empty_tree = rumoca_ir_ast::ClassTree::default();
    let stage = extract_class(&empty_tree, "NonExistent.Model.Name");
    assert!(
        stage.note_is_error(),
        "extract_class should flag an error for a missing name"
    );
    assert!(
        stage.value.is_none(),
        "extract_class should produce no value for a missing name"
    );
    assert!(
        stage.note.as_deref().unwrap_or("").contains("not found"),
        "error note should mention 'not found', got: {:?}",
        stage.note
    );
}

#[test]
fn stage_kind_all_is_exhaustive() {
    assert_eq!(
        StageKind::ALL.len(),
        13,
        "StageKind::ALL should list every variant (currently 13: 12 pipeline stages \
         plus Simulation — Simplify joined 2026-11-26). Adding one means wiring it into \
         every per-stage system — \
         stage-diff highlight, stage-file publishing and the notebook trace — which is \
         why this count is asserted rather than derived from the enum."
    );
    // Every name is non-empty and unique.
    let names: Vec<&str> = StageKind::ALL.iter().map(|s| s.name()).collect();
    for name in &names {
        assert!(!name.is_empty());
    }
    let unique: std::collections::HashSet<&&str> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "duplicate stage names in ALL");
}

/// **A batch run is seen while it goes, and one told to stop keeps what it had** (Doug,
/// 2026-12-29). Two oscillators run toward t = 1e5, far longer than this test: one plain,
/// one with an event every second. The second time the run shows itself, the flag is set,
/// as the window's *Stop* sets it. What was shown, and what the stopped run returns, are
/// the same rows. The model then runs again to its end, so a stop leaves nothing behind.
#[test]
fn a_run_is_seen_as_it_goes_and_a_stopped_one_is_kept() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = std::env::temp_dir().join(format!("hrw-stop-{}", std::process::id()));
    let plain = "model Swing\n  Real x(start = 1, fixed = true);\n  Real v(start = 0, fixed = true);\n\
                 equation\n  der(x) = v;\n  der(v) = -x;\nend Swing;\n";
    let events = "model Swing\n  Real x(start = 1, fixed = true);\n  Real v(start = 0, fixed = true);\n  \
                  discrete Real n(start = 0, fixed = true);\nequation\n  der(x) = v;\n  der(v) = -x;\n  \
                  when sample(1, 1) then\n    n = pre(n) + 1;\n  end when;\nend Swing;\n";
    for (name, text) in [("plain", plain), ("events", events)] {
        // A folder each: Rumoca reads a model's neighbours, and both declare `Swing`.
        let folder = dir.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("Swing.mo");
        std::fs::write(&path, text).unwrap();
        let mut w = WorkerState::new();
        let mut run = |t_end: f64, stop: &Arc<AtomicBool>, emit: &dyn Fn(FromWorker)| {
            let asked = ToWorker::Simulate {
                path: path.clone(),
                model: "Swing".to_owned(),
                t_end,
                tolerance: None,
                is_library: false,
                stop: Arc::clone(stop),
            };
            match w.handle(asked, &|m: FromWorker| emit(m)) {
                Some(FromWorker::Simulated { result, .. }) => result,
                _ => panic!("a run answers with its result"),
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let shown = std::sync::Mutex::new(Vec::new());
        let result = run(1e5, &stop, &|m| {
            if let FromWorker::SimulatedSoFar { data, .. } = m {
                let mut shown = shown.lock().unwrap();
                shown.push(data);
                if shown.len() == 2 {
                    stop.store(true, Ordering::Relaxed);
                }
            }
        });
        let stopped = result.unwrap_or_else(|why| panic!("{name}: {why}"));
        let RunEnd::Stopped { at } = stopped.end else {
            panic!("{name}: it says {:?}", stopped.end);
        };
        let rows = stopped.times.len();
        assert!(at < 1e5 && stopped.times[rows - 1] <= at, "{name}: {at}");
        assert_eq!(stopped.to_bridge_json(1e5)["stopped_at"], at, "{name}");
        assert_eq!(stopped.trace_roles.as_ref().map(Vec::len), Some(rows));
        assert!(!stopped.solver_steps.is_empty(), "{name}: with its steps");
        assert_eq!(
            stopped.events.as_ref().is_some_and(|e| !e.is_empty()),
            name == "events",
            "{name}: with its events"
        );
        let shown = shown.into_inner().unwrap();
        assert_eq!(shown.len(), 2, "{name}: stopped soon after it was told");
        for so_far in &shown {
            let RunEnd::Going { steps: taken } = so_far.end else {
                panic!("{name}: it says {:?}", so_far.end);
            };
            // The last row shown may since have been replaced by an event's settled one.
            let kept = so_far.times.len() - 1;
            assert!(kept > 0 && kept < rows, "{name}: {kept} of {rows}");
            assert_eq!(so_far.names, stopped.names);
            assert_eq!(so_far.times[..kept], stopped.times[..kept], "{name}");
            for (so_far, stopped) in so_far.data.iter().zip(&stopped.data) {
                assert_eq!(so_far[..kept], stopped[..kept], "{name}");
            }
            let steps = so_far.solver_steps.len();
            assert!(steps == taken || taken > STEPS_WHILE_GOING && steps == 0);
            assert!(taken > 0 && taken <= stopped.solver_steps.len(), "{name}");
        }

        let whole = run(2.0, &Arc::new(AtomicBool::new(false)), &|_| {});
        let end = whole.expect("it runs again").times.last().copied();
        assert_eq!(end, Some(2.0), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simulate_nonexistent_file_reports_error() {
    let mut w = WorkerState::new();
    let path = PathBuf::from("/tmp/hrw_test_sim_nonexistent.mo");
    let result = w.simulate(
        CompileTarget::File(&path, None),
        "Model",
        1.0,
        None,
        &|_: FromWorker| {},
    );
    assert!(
        result.is_err(),
        "simulate of a missing file should return Err"
    );
}

#[test]
fn simulate_invalid_syntax_reports_error() {
    let tmp_dir = PathBuf::from(concat!(
        "/tmp/claude-1000/-home-dougdew-dev-rumoca/",
        "0033dab5-98a0-4f7a-8241-a545c97992aa/scratchpad"
    ));
    std::fs::create_dir_all(&tmp_dir).expect("create scratchpad dir");
    let bad_file = tmp_dir.join("sim_bad_syntax.mo");
    std::fs::write(&bad_file, "not valid modelica {").expect("write temp file");
    let mut w = WorkerState::new();
    let result = w.simulate(
        CompileTarget::File(&bad_file, None),
        "Model",
        1.0,
        None,
        &|_: FromWorker| {},
    );
    assert!(
        result.is_err(),
        "simulate of invalid syntax should return Err"
    );
}

#[test]
fn compile_emits_progress_messages() {
    let test_model = PathBuf::from(crate::manifest_path!("test-models", "SingleInertia.mo"));
    let mut w = WorkerState::new();
    let progress = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let p = std::sync::Arc::clone(&progress);
    let _final = w.compile(&test_model, &move |msg: FromWorker| {
        if let FromWorker::CompileProgress { .. } = &msg {
            p.lock().unwrap().push(msg);
        }
    });
    let msgs = progress.lock().unwrap();
    assert!(
        !msgs.is_empty(),
        "compile should emit at least one CompileProgress"
    );
}

#[test]
fn compile_produces_equation_sheet_for_healthy_test_model() {
    let test_model = PathBuf::from(crate::manifest_path!("test-models", "SingleInertia.mo"));
    let mut w = WorkerState::new();
    let result = w.compile(&test_model, &|_: FromWorker| {});
    let FromWorker::Compiled { equation_sheet, .. } = result else {
        panic!("expected Compiled");
    };
    let sheet = equation_sheet.expect("equation_sheet should be Some");
    assert!(sheet.n_equations > 0, "should have at least one equation");
}

#[test]
fn compile_produces_identifier_index_for_healthy_test_model() {
    let test_model = PathBuf::from(crate::manifest_path!("test-models", "SingleInertia.mo"));
    let mut w = WorkerState::new();
    let result = w.compile(&test_model, &|_: FromWorker| {});
    let FromWorker::Compiled {
        identifier_index, ..
    } = result
    else {
        panic!("expected Compiled");
    };
    let idx = identifier_index.expect("identifier_index should be Some");
    assert!(
        !idx.variables.is_empty(),
        "should have indexed at least one variable"
    );
    let has_state = idx.variables.values().any(|v| v.kind == "state");
    assert!(
        has_state,
        "SingleInertia should have at least one state variable"
    );
}

// -- OutputCapture tests --------------------------------------------------
//
// These tests use raw `libc::write` instead of `print!`/`eprint!` because
// cargo test intercepts Rust's print macros at the stdlib level — above
// the fd layer — via an internal `set_output_capture` mechanism. Data
// written through `print!` goes into cargo's per-test capture buffer and
// never reaches fd 1 (the pipe). Since `OutputCapture` operates at the fd
// level (`dup2`), its tests must also write at the fd level to exercise
// the actual capture path.
//
// In production this isn't an issue: Rumoca's C-level `printf` and Rust
// `tracing` output write directly to fd 1/2, bypassing Rust's BufWriter.

#[allow(
    unsafe_code,
    reason = "OutputCapture works at the fd level, so its tests must write to fds 1/2 \
              directly; the slice bounds every write, and n <= 0 stops the loop"
)]
unsafe fn write_to_fd(fd: i32, data: &[u8]) {
    let mut offset = 0;
    while offset < data.len() {
        let remaining = data.len() - offset;
        // libc::write count is size_t on unix, c_uint on Windows.
        #[cfg(unix)]
        let count = remaining;
        #[cfg(windows)]
        let count = remaining as libc::c_uint;
        let n = unsafe { libc::write(fd, data[offset..].as_ptr().cast(), count) };
        if n <= 0 {
            break;
        }
        offset += n as usize;
    }
}

#[test]
#[allow(
    unsafe_code,
    reason = "calls write_to_fd, which must bypass cargo test's print capture"
)]
fn output_capture_round_trip() {
    let mut cap = OutputCapture::start().expect("start capture");
    unsafe {
        write_to_fd(1, b"hello stdout");
        write_to_fd(2, b"hello stderr");
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    let (out, err) = cap.drain();
    drop(cap);
    assert!(out.contains("hello stdout"), "stdout missing: {out:?}");
    assert!(err.contains("hello stderr"), "stderr missing: {err:?}");
}

// Regression test for the pipe-buffer deadlock. Three implementations
// existed; this test distinguishes all three:
//
// 1. Post-hoc drain (original): drain() runs after the API call returns.
//    A 128 KB write exceeds the 64 KB pipe buffer, write() blocks waiting
//    for a reader, but drain() can't run until write() returns — deadlock.
//    This test would hang forever.
//
// 2. O_NONBLOCK on the write side (partial fix): write() returns EAGAIN
//    instead of blocking, preventing the deadlock — but the excess bytes
//    are silently dropped, and Rust's println! panics on EAGAIN. This test
//    would pass but assert_eq would fail (out.len() < 128 KB).
//
// 3. Concurrent reader threads (current fix): reader threads continuously
//    drain the pipe into a mutex buffer, so the pipe never fills. write()
//    stays blocking, all bytes are captured, no data loss.
//    This test passes with all 128 KB captured.
#[test]
#[allow(
    unsafe_code,
    reason = "calls write_to_fd, which must bypass cargo test's print capture"
)]
fn output_capture_handles_large_write_without_deadlock() {
    let mut cap = OutputCapture::start().expect("start capture");
    let big = vec![b'x'; 128 * 1024];
    unsafe {
        write_to_fd(1, &big);
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (out, _) = cap.drain();
    drop(cap);
    // Counting this test's own bytes, not the total: fd 1 is the process's, so
    // anything another thread writes during the window lands here too. libtest's
    // own progress dot did, once (131,073 bytes, 2026-11-27).
    assert_eq!(
        out.bytes().filter(|b| *b == b'x').count(),
        128 * 1024,
        "should capture all 128 KB"
    );
}

/// **Captures on two threads at once both finish, and each holds only its own
/// output.** Fds 1 and 2 are process-wide, so without `OutputCapture`'s
/// exclusive lock the second capture saves the first one's pipe as its
/// "original" and later restores it, and the first capture's `Drop` waits for
/// EOF forever. That hung `--test-threads=4` for hours on 2026-11-27. The
/// deadline turns a hang into a failure that names the cause.
#[test]
#[allow(
    unsafe_code,
    reason = "calls write_to_fd, which must bypass cargo test's print capture"
)]
fn overlapping_captures_on_two_threads_both_finish_with_their_own_output() {
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    for marker in ["capture-one-marker", "capture-two-marker"] {
        let done_tx = done_tx.clone();
        std::thread::spawn(move || {
            let mut cap = OutputCapture::start().expect("start capture");
            unsafe { write_to_fd(1, marker.as_bytes()) };
            // Long enough that, unserialised, the other thread starts its
            // capture while this one still owns fd 1.
            std::thread::sleep(std::time::Duration::from_millis(100));
            let (out, _) = cap.drain();
            drop(cap);
            let _ = done_tx.send((marker, out));
        });
    }
    drop(done_tx);
    for _ in 0..2 {
        let (marker, out) = done_rx
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect(
                "a capture never finished: two captures overlapped and one \
                 restored the other's pipe onto fd 1",
            );
        assert!(
            out.contains(marker),
            "{marker} lost its own output: {out:?}"
        );
        assert_eq!(
            out.matches("-marker").count(),
            1,
            "{marker} also caught the other thread's output: {out:?}",
        );
    }
}

/// `StageBundle::as_stage_pairs` names must stay in sync with
/// `bridge::STAGE_FILE_NAMES` — a rename or reorder in one but not the
/// other silently breaks stage-file publishing.
///
/// **The two are no longer equal, and the difference is the point** *(2026-09-04)*.
/// `as_stage_pairs` is what a **compile** publishes; `simulation.json` is published by a
/// **simulate**, from `App::set_sim_data`. So the relationship this pins is
/// *compile pairs + simulation = the canonical list*, with the simulation entry required
/// to be last.
///
/// Asserting plain equality would have been the easy repair when this test first failed,
/// and it would have deleted the assertion's whole value: `simulation.json` would then
/// have had to join `as_stage_pairs`, which is a `StageBundle` accessor — and
/// `StageBundle::get()` *panics* on `Simulation`, because the simulation result is not in
/// the bundle at all.
#[test]
fn stage_pairs_names_match_stage_file_names() {
    use crate::bridge::STAGE_FILE_NAMES;

    let bundle = StageBundle::default();
    let pair_names: Vec<String> = bundle
        .as_stage_pairs()
        .iter()
        .map(|(name, _)| format!("{name}.json"))
        .collect();

    let (compiled, simulated) = STAGE_FILE_NAMES
        .split_last()
        .map(|(last, rest)| (rest, *last))
        .expect("the canonical list is not empty");

    assert_eq!(
        pair_names, compiled,
        "StageBundle::as_stage_pairs() diverged from the compile-published prefix of \
         STAGE_FILE_NAMES",
    );
    assert_eq!(
        simulated, "simulation.json",
        "the one entry published by a simulate rather than a compile must stay last, \
         since the prefix above is what identifies the compile set",
    );
    assert_eq!(
        StageKind::Simulation.stage_file_name(),
        Some(simulated),
        "and the stage that publishes it must agree on the name",
    );
}

/// **Every committed manifest lists exactly the stages the pipeline has.**
///
/// # The rot this exists to catch
///
/// `gen_trace` carried its own `const STAGES: [&str; 11]`, so when `Dae` joined the
/// pipeline the notebook simply stopped mentioning it. **7 of 21 manifests had a
/// `dae` entry and 14 did not**, for seventeen days, and nothing in the toolchain
/// could say so — while `hrw/CLAUDE.md` instructs that *"any number about a test model
/// is read from here"*. A reader of the committed notebook saw a compiler HRW no
/// longer had.
///
/// `architecture.md` had the same disease and was cured by generating it **and**
/// adding a currency test. The notebook got the first half seventeen days earlier
/// and never got the second; this is the second half.
///
/// # Why this one is fast and the content check is not
///
/// Reading 21 small JSON files costs milliseconds, so this runs between edits and
/// fails the moment a stage is added to the compiler and not to the notebook.
/// `the_committed_notebook_matches_what_the_pipeline_produces_now` checks the far
/// harder property — that the *contents* are current — and needs 21 compiles to do
/// it, so it is slow-gated. **This one catches the structural half of the rot for
/// free**, which is the half that actually happened.
#[test]
fn manifest_stage_rosters_match_the_pipeline() {
    let notebook =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
    let expected: Vec<String> = StageKind::COMPILATION
        .iter()
        .map(|k| k.notebook_key())
        .collect();

    let mut checked = 0usize;
    // Every test model the notebook covers, as its manifest names it. Collected
    // while running, and checked against `test-models/` below.
    let mut covered: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for entry in std::fs::read_dir(&notebook)
        .expect("the notebook directory exists")
        .flatten()
    {
        let manifest = entry.path().join("trace/manifest.json");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let value: serde_json::Value =
            serde_json::from_str(&text).expect("a manifest is valid JSON");
        covered.insert(
            value["file"]
                .as_str()
                .unwrap_or_else(|| panic!("{} does not name its test model", manifest.display()))
                .to_owned(),
        );
        let listed: Vec<String> = value["stages"]
            .as_object()
            .unwrap_or_else(|| panic!("{} has no `stages` map", manifest.display()))
            .keys()
            .cloned()
            .collect();
        // Compared as sets: `serde_json`'s map preserves insertion order, but the
        // claim being made is about *coverage*, and ordering is `gen_trace`'s.
        let mut listed_sorted = listed.clone();
        let mut expected_sorted = expected.clone();
        listed_sorted.sort();
        expected_sorted.sort();
        assert_eq!(
            listed_sorted,
            expected_sorted,
            "{} lists a different set of stages than the pipeline has \u{2014} \
             regenerate with `cargo run -p hrw --example gen_trace -- --all`",
            manifest.display(),
        );
        checked += 1;
    }

    // **Every test model must HAVE a notebook entry**, which the loop above cannot
    // say — it runs the notebook, so a test model with no trace is not a failure
    // there but an absence, and the loop skips it in silence.
    //
    // That is not hypothetical. `IncompatibleConnect` and `UndefinedRef` carried
    // **only `purpose.md`** and no trace at all until 2026-08-15, and nothing
    // noticed for as long as they had existed. Doug found it by reading the git
    // view and asking why two test models were untouched by a regeneration.
    //
    // Driven from `test-models/`, and compared on the manifest's own `file`
    // field rather than the directory name: the notebook directory is named by
    // **model**, which need not equal the file stem.
    let test_models_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test-models");
    let mut missing: Vec<String> = Vec::new();
    let mut total = 0usize;
    for entry in std::fs::read_dir(&test_models_dir)
        .expect("the test models directory exists")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("mo") {
            continue;
        }
        total += 1;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("a test-model file name");
        let key = format!("test-models/{name}");
        if !covered.contains(&key) {
            missing.push(key);
        }
    }
    assert!(
        missing.is_empty(),
        "{} of {total} test models have no notebook trace, so nothing about them can \
         be read from the notebook \u{2014} generate with \
         `cargo run -p hrw --example gen_trace -- --all`: {missing:?}",
        missing.len(),
    );

    assert!(
        checked >= 20 && total >= 20,
        "only {checked} manifests and {total} test models were seen; there are 21 of \
         each, so this is not exercising what it claims",
    );
}

/// **A committed trace holds exactly the files its manifest says the run produced.**
///
/// A stage file is present only when the manifest says that stage has IR, and
/// `simulation.json` only when it says the run simulated. `gen_trace` used to write and
/// never delete, so a file from an older run stayed beside a manifest saying it did not
/// exist: until 2026-12-23 `OverInitRc`, `IncompatibleConnect` and `TwiceDefined` each
/// kept a trajectory from 2026-11-02 for a run that no longer simulates. Nothing in the
/// file says which run wrote it, so a reader of the notebook would take it as current.
#[test]
fn committed_trace_files_match_their_manifests() {
    let notebook =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
    let mut problems: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&notebook)
        .expect("the notebook directory exists")
        .flatten()
    {
        let trace = entry.path().join("trace");
        let Ok(text) = std::fs::read_to_string(trace.join("manifest.json")) else {
            continue;
        };
        let manifest: serde_json::Value =
            serde_json::from_str(&text).expect("a manifest is valid JSON");
        let model = manifest["model"].as_str().unwrap_or("?");
        for kind in StageKind::COMPILATION {
            let key = kind.notebook_key();
            let has_ir = manifest["stages"][key.as_str()]["has_ir"] == true;
            let present = trace.join(format!("{key}.json")).exists();
            if has_ir != present {
                problems.push(format!(
                    "{model}: {key}.json present={present}, has_ir={has_ir}"
                ));
            }
        }
        let simulated = manifest["simulation"]["simulated"] == true;
        let present = trace.join("simulation.json").exists();
        if simulated != present {
            problems.push(format!(
                "{model}: simulation.json present={present}, simulated={simulated}"
            ));
        }
        checked += 1;
    }
    assert!(
        problems.is_empty(),
        "trace files disagree with their manifests; regenerate with \
         `cargo run -p hrw --example gen_trace -- --all`: {problems:#?}"
    );
    assert!(checked >= 20, "only {checked} manifests were read");
}

/// **The committed notebook is what the pipeline produces today**, stage for stage,
/// test model for test model.
///
/// # The rot this exists to catch, and why the fast test is not enough
///
/// `parse.json` had not been regenerated since **2026-07-21** and the other
/// pre-Flatten stages since **2026-07-29** — found 2026-08-15, twenty-five days
/// later, by accident. `manifest_stage_rosters_match_the_pipeline` catches a stage
/// appearing or disappearing; it cannot see a stage whose *contents* have drifted,
/// which is what actually happened and what every count in the nine labs rests on.
///
/// # Why it has its own feature gate, which is the interesting part
///
/// The first version used `compile_test_model_shared`, so the MSL loaded once and the
/// whole check cost 49 s. **It passed alone and failed in the full suite** — nine
/// files across `GearWithBrake` and `MissingComponentClass`. That is not a flake: it
/// was `tech-debt.md`'s item *"a stage's emitted JSON depends on what else the
/// session holds"*, arriving as a consequence nobody had drawn from it. *(Probed and
/// closed 2026-12-17: the session now holds one test model at a time, and a test model compiled
/// alone or after ten others is byte-identical in all twelve stages.)*
///
/// **The consequence is about the notebook, not the test.** A committed trace is one
/// sample of a function that takes the session as a hidden argument. `gen_trace` runs
/// **one process per test model**, so the committed value is the virgin-session value —
/// and any check compiling in company is comparing against a different input.
///
/// So this calls [`compile_file`], which builds a fresh `WorkerState` per
/// test model exactly as `gen_trace` does. That is faithful and order-independent, and
/// it reloads the MSL 21 times, which is why it is not on the `slow-tests` gate: it
/// would add minutes to a run Doug already reports as friction.
///
/// # What it deliberately does not check
///
/// **Simulation.** `simulation.json` and the manifest's `simulation` block need an
/// actual solver run per test model, which is the genuinely expensive part and is
/// already exercised by `all_healthy_test_models_simulate`. So a drift confined to
/// simulation output would pass here. Stated rather than left implicit, per the
/// standing rule that a bounded check says what it dropped.
#[cfg_attr(
    not(feature = "notebook-check"),
    ignore = "reloads the MSL per test model; run with --features notebook-check"
)]
#[test]
fn the_committed_notebook_matches_what_the_pipeline_produces_now() {
    let notebook =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
    let mut stale: Vec<String> = Vec::new();
    let mut compared = 0usize;
    let mut notes_compared = 0usize;
    let mut test_models = 0usize;

    for entry in std::fs::read_dir(&notebook)
        .expect("the notebook directory exists")
        .flatten()
    {
        let trace_dir = entry.path().join("trace");
        let Ok(manifest_text) = std::fs::read_to_string(trace_dir.join("manifest.json")) else {
            continue;
        };
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest_text).expect("a manifest is valid JSON");
        // The test model name comes from the manifest, not the directory: the
        // directory is named by *model*, and only the manifest records which
        // source file produced it.
        let test_model = manifest["file"]
            .as_str()
            .expect("a manifest records its test model")
            .trim_start_matches("test-models/")
            .trim_end_matches(".mo")
            .to_owned();

        // **A fresh `WorkerState`, exactly as `gen_trace` gets.** Not
        // `compile_test_model_shared`: see the doc comment — the shared session
        // carries whatever earlier tests compiled, and two test models emit
        // different JSON because of it.
        //
        // **Built by `format!`, not `join`, and that is load-bearing.** The path
        // string is handed to `parse_to_ast` and stamped into every `Location`
        // (`worker.rs`, the Parse stage), so its *spelling* is part of the output.
        // `join` produces `hrw\test-models\X.mo` while `gen_trace` produces
        // `hrw/test-models/X.mo`, and that one separator made **109 of 109** files
        // compare unequal on the first run of this test — a difference with no
        // meaning that looked exactly like total drift.
        let path = std::path::PathBuf::from(format!(
            "{}/test-models/{test_model}.mo",
            env!("CARGO_MANIFEST_DIR")
        ));
        let Ok(FromWorker::Compiled { stages, .. }) = compile_file(&path, test_msl::msl_roots())
        else {
            stale.push(format!("{test_model}: no longer compiles at all"));
            continue;
        };
        test_models += 1;

        for kind in StageKind::COMPILATION {
            let key = kind.notebook_key();
            let path = trace_dir.join(format!("{key}.json"));
            let committed = std::fs::read_to_string(&path)
                .ok()
                .map(|t| serde_json::from_str::<serde_json::Value>(&t).expect("valid JSON"));
            let produced = stages.get(*kind).value.clone();

            match (&committed, &produced) {
                (None, None) => {}
                (Some(_), None) => stale.push(format!(
                    "{test_model}/{key}.json is committed but the pipeline no longer \
                     produces that stage"
                )),
                (None, Some(_)) => stale.push(format!(
                    "{test_model}/{key}.json is missing but the pipeline produces it now"
                )),
                (Some(c), Some(p)) => {
                    compared += 1;
                    if c != p {
                        stale.push(format!(
                            "{test_model}/{key}.json differs from what the pipeline \
                             produces now"
                        ));
                    }
                }
            }

            // **The manifest's own record is compared too — added 2026-08-25.**
            //
            // Until then this loop read `<key>.json` and nothing else, so a stage's
            // **note** could drift in the committed manifest indefinitely. Proven, not
            // supposed: `UnclosedModel`'s resolve note stayed at its pre-C20 wording
            // through a green 109.9 s run of this very test, and surfaced only when an
            // unrelated fix forced a regeneration.
            //
            // **A note is a claim about the model** — *"not reached (ToDae failed
            // earlier)"* says which phase stopped the compile — so an unchecked note is
            // an unchecked claim, which is exactly what the file comparison above
            // exists to prevent for IR.
            let recorded = &manifest["stages"][key.as_str()];
            if recorded.is_null() {
                stale.push(format!(
                    "{test_model}: the manifest has no entry for stage `{key}`"
                ));
                continue;
            }
            notes_compared += 1;
            let recorded_note = recorded["note"].as_str();
            let produced_note = stages.get(*kind).note.as_deref();
            if recorded_note != produced_note {
                stale.push(format!(
                    "{test_model}/{key}: the manifest's note is {recorded_note:?} but the \
                     pipeline now says {produced_note:?}"
                ));
            }
            // `has_ir` is the manifest's own summary of what the file check above
            // measured. They can only disagree if the two halves were written at
            // different times, which is a staleness this test is for.
            if recorded["has_ir"].as_bool() != Some(produced.is_some()) {
                stale.push(format!(
                    "{test_model}/{key}: the manifest says has_ir={} but the pipeline \
                     {} IR",
                    recorded["has_ir"],
                    if produced.is_some() {
                        "produces"
                    } else {
                        "does not produce"
                    },
                ));
            }
        }
    }

    assert!(
        test_models >= 20 && compared >= 100,
        "only {test_models} test models and {compared} stage files were compared; the \
         notebook has 21 test models, so this is not exercising what it claims",
    );
    // Non-vacuity for the note comparison, and separate from the one above: a loop
    // that silently stopped reading manifests would leave `compared` healthy and
    // still check no notes at all.
    assert!(
        notes_compared >= 150,
        "only {notes_compared} stage notes were compared; 21 test models at 11 stages \
         is 231, so this is not reading the manifests",
    );
    assert!(
        stale.is_empty(),
        "{} committed trace files no longer match the pipeline \u{2014} regenerate \
         with `cargo run -p hrw --example gen_trace -- --all`:\n  {}",
        stale.len(),
        stale.join("\n  "),
    );
}

/// `notebook_key` must be the snake_case of the canonical slug, for every stage.
///
/// Pinned separately from the roster test because the transform is where a new
/// stage would break: `SolveLowering` -> `solve_lowering` is the shape that matters,
/// and a single-word stage must not gain a leading underscore.
#[test]
fn notebook_keys_are_the_snake_case_of_the_slug() {
    assert_eq!(StageKind::Parse.notebook_key(), "parse");
    assert_eq!(StageKind::Dae.notebook_key(), "dae");
    assert_eq!(StageKind::IndexReduction.notebook_key(), "index_reduction");
    assert_eq!(StageKind::SolveLowering.notebook_key(), "solve_lowering");
    for kind in StageKind::ALL {
        let key = kind.notebook_key();
        assert!(
            !key.starts_with('_') && !key.is_empty(),
            "{kind:?} produced a malformed notebook key {key:?}",
        );
    }
}

/// Does this request oblige the worker to answer?
///
/// **Exhaustive on purpose.** A new `ToWorker` variant must be classified here
/// before the crate compiles, which is stronger than a roster: a roster can only
/// fail at run time, and only if something exercises the new variant.
fn expects_a_response(msg: &ToWorker) -> bool {
    match msg {
        ToWorker::SetLibraries(_)
        | ToWorker::Compile(_)
        | ToWorker::CompileFileAs { .. }
        | ToWorker::CompileScenario(_)
        | ToWorker::CompileLibraryModel(_)
        | ToWorker::OpenDef(_)
        | ToWorker::Simulate { .. }
        | ToWorker::CoSimulate { .. } => true,
        ToWorker::SetTracing(_) | ToWorker::Panic => false,
    }
}

/// Is this the *answer* to a request, rather than something streamed during one?
///
/// Exhaustive for the same reason. `Log` and `CompileProgress` arrive on the same
/// channel while a request is still running, so a test that simply took the first
/// message would pass on a compile that never finished.
fn is_terminal(msg: &FromWorker) -> bool {
    match msg {
        FromWorker::Libraries(_)
        | FromWorker::Compiled { .. }
        | FromWorker::DefTree { .. }
        | FromWorker::Simulated { .. }
        | FromWorker::CoSimEnded { .. } => true,
        FromWorker::Log(_)
        | FromWorker::CompileProgress { .. }
        | FromWorker::CoSimPasses { .. }
        | FromWorker::SimulatedSoFar { .. } => false,
    }
}

/// **Every request the worker answers produces exactly one response, of the right
/// kind** — the transport contract, which had no test at all until 2026-08-25.
///
/// # Why this layer needed its own test
///
/// Every other test in this file constructs a [`WorkerState`] and calls it
/// directly. [`Worker::spawn`] — the thread, its event loop, the `emit` closure
/// and the `Option<FromWorker>` contract [`WorkerState::handle`] returns — is
/// reached from exactly **one** place in the codebase, `App::new`, and from no
/// test. It is the layer every message crosses and it was the only one with zero
/// coverage.
///
/// **The failure it prevents is silent.** A request-shaped variant that returns
/// `None` leaves the UI waiting forever, and a UI waiting forever is
/// indistinguishable from a slow compile — the same shape `CLAUDE.md` records for
/// the permission allowlist and for a sleeping machine. Nothing else in the suite
/// would notice, because nothing else sends a message.
///
/// # Why the requests are all failures
///
/// Each one names something that does not exist, so it fails fast and the whole
/// test costs no compile. **What is under test is that an answer ARRIVES**, not
/// what it says; the hundred tests above cover what it says.
///
/// # What this does NOT cover
///
/// Ordering under load: the loop is serial by construction, so there is no interleaving to
/// catch today.
#[test]
fn every_request_the_worker_answers_produces_exactly_one_response() {
    use std::time::Duration;

    let missing = PathBuf::from(crate::manifest_path!("test-models", "NoSuchModel.mo"));
    let requests: Vec<(&str, ToWorker)> = vec![
        ("SetLibraries", ToWorker::SetLibraries(Vec::new())),
        ("Compile", ToWorker::Compile(missing.clone())),
        (
            "CompileFileAs",
            ToWorker::CompileFileAs {
                path: missing.clone(),
                model: "NoSuchModel".to_owned(),
            },
        ),
        (
            "CompileScenario",
            ToWorker::CompileScenario(missing.with_file_name("no-such-scenario.toml")),
        ),
        (
            "CompileLibraryModel",
            ToWorker::CompileLibraryModel("No.Such.Model".to_owned()),
        ),
        ("OpenDef", ToWorker::OpenDef("No.Such.Def".to_owned())),
        (
            "Simulate",
            ToWorker::Simulate {
                path: missing.clone(),
                model: "NoSuchModel".to_owned(),
                t_end: 0.1,
                tolerance: None,
                is_library: false,
                stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        ),
        ("SetTracing", ToWorker::SetTracing(false)),
        // Answered from a thread of its own; a missing scenario ends it at once.
        (
            "CoSimulate",
            ToWorker::CoSimulate {
                scenario: missing.with_file_name("no-such-scenario.toml"),
                pacing: None,
                stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        ),
    ];

    // Non-vacuity: every answering variant is actually driven below. If a new one
    // is added, `expects_a_response` forces the classification and this forces
    // the exercise.
    assert_eq!(
        requests
            .iter()
            .filter(|(_, m)| expects_a_response(m))
            .count(),
        8,
        "a ToWorker variant that owes a response is not being sent by this test",
    );

    let worker = Worker::spawn_waking(|| {});
    let next_terminal = || -> Option<FromWorker> {
        loop {
            // 30s is ~100x what any request here needs (all of them name
            // something that does not exist and fail immediately). It is a
            // ceiling on how long a FAILING run costs, not a real deadline:
            // detecting a hang means waiting one out, and the must-fire check
            // for this test paid the full timeout to prove it fires.
            match worker.rx.recv_timeout(Duration::from_secs(30)) {
                Ok(Answer { message, .. }) if is_terminal(&message) => return Some(message),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
    };

    for (name, msg) in requests {
        let owes_an_answer = expects_a_response(&msg);
        worker
            .tx
            .send(msg)
            .unwrap_or_else(|_| panic!("{name}: the worker thread died before it was asked"));

        if owes_an_answer {
            let got = next_terminal().unwrap_or_else(|| {
                panic!(
                    "{name} produced no response. The UI waits on this channel, so a \
                     request that is never answered presents as a hang, not as an error"
                )
            });
            let right_kind = matches!(
                (name, &got),
                ("SetLibraries", FromWorker::Libraries(_))
                    | (
                        "Compile" | "CompileFileAs" | "CompileScenario" | "CompileLibraryModel",
                        FromWorker::Compiled { .. }
                    )
                    | ("OpenDef", FromWorker::DefTree { .. })
                    | ("Simulate", FromWorker::Simulated { .. })
                    | ("CoSimulate", FromWorker::CoSimEnded { .. })
            );
            assert!(
                right_kind,
                "{name} was answered with the wrong kind of response, so the UI would \
                 file the result under the wrong request",
            );
        } else {
            // Nothing should answer this one. A fence turns that absence into a
            // positive observation: send a request that MUST be answered, and the
            // next terminal has to be the fence's own. A stray answer then shows
            // up as the wrong kind rather than as silence nobody can measure.
            worker
                .tx
                .send(ToWorker::OpenDef("No.Such.Fence".to_owned()))
                .expect("the worker thread is alive");
            let fenced =
                next_terminal().unwrap_or_else(|| panic!("{name}: even the fence went unanswered"));
            assert!(
                matches!(fenced, FromWorker::DefTree { .. }),
                "{name} is classified as fire-and-forget, but the worker answered it",
            );
        }
    }
}

/// **A dead worker thread is detected only on the NEXT send.**
///
/// # What this measured, and what the measurement bought
///
/// Written when there was no `catch_unwind` anywhere in this file: a panic in any
/// Rumoca phase unwound the worker thread, the request that caused it was never
/// answered, and the UI learned only when it next sent something. Doug ruled on
/// that measurement the same day, and the loop in [`Worker::spawn`] now catches
/// the panic, answers the request and rebuilds the session — so the interval this
/// test was written to expose is closed.
///
/// # The prediction attached to it was WRONG, and that is the part worth keeping
///
/// This comment used to end *"if `catch_unwind` is ever added, **this test should
/// fail**"*. It did not fail. The test drives a **synthetic** panicking thread
/// rather than the real loop, so it never touched the code that changed — and a
/// test that cannot observe the thing it claims to guard says nothing when that
/// thing moves. **The tripwire was written into prose instead of into the test**,
/// which is the same shape as a claim of absence whose target never resolves.
///
/// # What it still holds, which is why it is kept rather than deleted
///
/// `send_failed` remains the only way the UI ever learns the thread is gone, and
/// the thread can still die: a panic in the `emit` closure, a panic while
/// rebuilding the state, an abort, a dropped channel. `guard` narrowed the causes;
/// it did not remove them.
#[test]
fn a_dead_worker_thread_is_detected_on_the_next_send() {
    // Non-vacuity first: while the far end is alive, `send` must NOT report a
    // failure. Without this, a `send` that always set the flag would pass.
    let (tx_live, rx_live) = mpsc::channel::<ToWorker>();
    let (_tx_res_live, rx_res_live) = mpsc::channel::<Answer>();
    let mut alive = Worker {
        tx: tx_live,
        rx: rx_res_live,
        send_failed: false,
    };
    alive.send(ToWorker::SetTracing(false));
    assert!(
        !alive.send_failed,
        "a live worker must not be reported as dead",
    );
    assert!(rx_live.try_recv().is_ok(), "the message must have arrived");

    // Now the real chain: a thread holding the worker's receiver panics.
    let (tx, rx_req) = mpsc::channel::<ToWorker>();
    let (tx_res, rx) = mpsc::channel::<Answer>();

    // Silence the panic report: this panic is the fixture, not a failure, and an
    // unexplained backtrace in the test log is how a green run gets read as a bad
    // one. Safe under `--test-threads=1`, which this suite requires anyway.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let panicked = thread::spawn(move || {
        // Owned by the thread exactly as the real loop owns them, so unwinding
        // drops both ends the same way.
        let _rx_req = rx_req;
        let _tx_res = tx_res;
        panic!("a Rumoca phase panicked");
    })
    .join();
    std::panic::set_hook(previous);
    assert!(panicked.is_err(), "the fixture thread must actually panic");

    let mut worker = Worker {
        tx,
        rx,
        send_failed: false,
    };
    assert!(
        !worker.send_failed,
        "nothing has been sent yet, so nothing can have failed \u{2014} the flag \
         reports a failed SEND, not a dead thread",
    );

    worker.send(ToWorker::Compile(PathBuf::from("/no/such/model.mo")));
    assert!(
        worker.send_failed,
        "a send to a dead worker must set send_failed; it is the only way the UI \
         ever learns the thread is gone",
    );
}

/// **A panic loses neither the libraries nor the tracing the reader set**: the fresh state
/// loads the same roots, and says so. The status line went on naming libraries that the new
/// session did not have (2026-12-30).
#[test]
fn a_panic_does_not_lose_the_libraries() {
    let root = std::env::temp_dir().join(format!("hrw-panic-library-{}", std::process::id()));
    let package = root.join("Parts");
    std::fs::create_dir_all(&package).expect("a library folder");
    std::fs::write(
        package.join("package.mo"),
        "package Parts\n  model Tank\n    Real h(start = 1, fixed = true);\n  equation\n    \
         der(h) = -h;\n  end Tank;\nend Parts;\n",
    )
    .expect("a library");
    let mut worker = Worker::spawn_waking(|| {});
    worker.send(ToWorker::SetLibraries(vec![package.clone()]));
    worker.send(ToWorker::Panic);
    worker.send(ToWorker::CompileLibraryModel("Parts.Tank".to_owned()));
    let mut loads = Vec::new();
    let compiled = loop {
        let answer = worker
            .rx
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the worker answers");
        match answer.message {
            FromWorker::Libraries(result) => loads.push((answer.request, result.is_ok())),
            FromWorker::Compiled { stages, .. } => break stages,
            _ => {}
        }
    };
    assert_eq!(
        loads,
        [(1, true), (2, true)],
        "loaded again after the panic"
    );
    let resolve = compiled.get(StageKind::Resolve);
    assert!(resolve.value.is_some(), "{:?}", resolve.note);
    let _ = std::fs::remove_dir_all(&root);
}

/// **The worker numbers its answers by request, 1 for the first message it receives**,
/// which is how the window counts what it sends (`hrw-gpui`'s `Session::sent`). Two
/// compiles of files that do not exist each fail at once, so each answer must carry its
/// own request's number, and every line streamed for it too.
#[test]
fn every_answer_carries_the_number_of_its_request() {
    let mut worker = Worker::spawn_waking(|| {});
    worker.send(ToWorker::Compile(PathBuf::from("/no/such/first.mo")));
    worker.send(ToWorker::Compile(PathBuf::from("/no/such/second.mo")));
    let mut compiled = Vec::new();
    let mut lines = Vec::new();
    while compiled.len() < 2 {
        let answer = worker
            .rx
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the worker answers both compiles");
        match answer.message {
            FromWorker::Compiled { path, .. } => compiled.push((answer.request, path)),
            FromWorker::Log(entry) => lines.push((answer.request, entry.model)),
            _ => {}
        }
    }
    assert_eq!(
        compiled,
        [
            (1, PathBuf::from("/no/such/first.mo")),
            (2, PathBuf::from("/no/such/second.mo")),
        ],
    );
    assert!(!lines.is_empty(), "each compile logs");
    for (request, model) in lines {
        let expected = if request == 1 { "first" } else { "second" };
        let model = model.expect("a compile's line names its model");
        assert!(
            model.to_string_lossy().contains(expected),
            "request {request} logged about {}",
            model.display(),
        );
    }
}

/// One character describing what a stage did, for the corpus matrix.
///
/// **Five states, and the two splits are the point.** [`Outcome`] has three
/// variants, and each of two of them covers facts a reader must not conflate.
///
/// `Ok` covers both *"produced its IR"* and *"never ran, here is a note saying
/// so"* — [`Stage::info`] reaches `Ok` deliberately, since a skipped stage is not
/// a failure. `Failed` covers both *"this stage failed"* (an error payload) and
/// *"the reachable-closure pipeline produced no result at all"* (no payload) —
/// the same distinction `not_reached_note` and `no_result_note` were
/// single-sourced for on 2026-08-25.
///
/// **Collapsing either split would hide the drift this matrix exists to catch.**
/// A change that stops running a phase would look identical to one that runs it
/// successfully; a change that swallowed an error payload would look identical to
/// one that reported it. Both were collapsed in this function's first draft, and
/// generating the matrix is what exposed it: `MissingComponentClass` read
/// `OF..X.XXXXX`, with a stage *failing* after one that was never reached, which
/// is not a thing the pipeline can do.
fn outcome_code(stage: &Stage) -> char {
    match (stage.outcome, stage.value.is_some()) {
        (Outcome::Failed, _) if stage.error_json().is_some() => 'X',
        (Outcome::Failed, _) => '!',
        (Outcome::Flagged, _) => 'F',
        (Outcome::Ok, true) => 'O',
        (Outcome::Ok, false) => '.',
    }
}

/// **What every test model does at every stage, pinned as one line each.**
///
/// # The question this answers that no other test does
///
/// The tests above assert particular facts about particular test models —
/// `Drivetrain` reduces, `OverInitRc` is flagged, `CapacitorLoop` is singular.
/// Each is a point sample. **Nothing asserted the shape of the whole corpus**, so
/// a change in `worker.rs` that quietly turned a `Flagged` into an `Ok`, or
/// stopped a phase being reached, would be caught only where a test happened to
/// look. Twenty-four test models across eleven stages is 264 cells; the point
/// samples cover a few dozen.
///
/// This is the third of three checks added on 2026-08-25 after Doug asked which
/// categories of `worker.rs` failure went untested. The first two cover the
/// transport layer; this one covers **outcome drift across the corpus**.
///
/// # How to read a row, and what a diff means
///
/// `O` produced IR · `F` produced IR **and** Rumoca reported something ·
/// `X` failed **with** an error payload · `!` failed with none ·
/// `.` no IR and not a failure — usually *not reached*, but also Flatten's
/// "completed, no flat model retained" when DAE construction failed.
/// Stage order is [`StageKind::COMPILATION`]: parse, resolve, instantiate,
/// typecheck, flatten, dae, simplify, structural, index-reduction, initialization,
/// events, solve-lowering.
///
/// **Every row now carries at most one `X` or `!`, at the stage that actually
/// stopped the pipeline.** That is the invariant the C20 fix established, and a
/// row with two is the defect it removed — see `no_result_note`.
///
/// **A failure here is "go and look", not "the table is stale".** Every cell is a
/// claim about what the compiler did with a real model. If a row changes, either
/// Rumoca's behaviour changed — which is worth knowing and is what the notebook
/// check would also catch — or HRW's reporting of it did, which nothing else
/// would catch. Update the row **in the same commit as the reasoning**, exactly
/// as the doc-block ratchet requires.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles the whole test-model corpus; run with --features slow-tests"
)]
fn the_corpus_outcome_matrix_is_unchanged() {
    // Filled from this test's own failure output on 2026-08-25; see the doc
    // comment for what a character means. Stage order:
    //   par res ins typ fla dae sim str idx ini evt sol
    //
    // **UPDATED WHOLESALE 2026-11-03 for the v0.10.0 rebase.** Twenty-four of
    // twenty-six rows moved, in exactly four classes — and the point of writing
    // them out is that a uniform change is the kind this table exists to make
    // legible, not the kind to wave through:
    //
    // 1. **`...` at index-reduction, initialization and events, on every row that
    //    reaches them.** Those three panes are disabled pending a re-model
    //    (`playback::DISABLED_VIEWS`), so each reports `Ok` with no IR, which is
    //    `.`. Rumoca runs all three successfully; HRW cannot yet show what they
    //    produced, and each stage says so in its note. **The information this
    //    hides is real** — `OverInitRc`, `RotationalInertia` and
    //    `StabilizedPendulum` lost an `F` at initialization that was Rumoca
    //    reporting a relaxation, and `CapacitorLoop` and friends lost one at
    //    index reduction. Restoring those rows is part of the re-model, not a
    //    separate debt.
    //
    // 2. **`MissingComponentClass` and `UndefinedRef`: `OF` → `OX` at resolve, and
    //    this is a CORRECTION.** `F` is `Flagged`; both models genuinely stop the
    //    pipeline at resolve (`.........` after it), so the stage that stopped it
    //    must carry `Failed`. The old row said a stage merely reported something
    //    while nine stages after it were never reached, which is the shape
    //    `no_result_note` exists to prevent. Both still carry IR — a best-effort
    //    tree is still shown — so nothing was lost by being honest about the
    //    outcome class.
    //
    // 3. **`CartesianPendulum`, `IncompatibleConnect`, `TwiceDefined`: `O` → `X` at
    //    solve lowering.** A real Rumoca behaviour change, and the better one:
    //    v0.10.0 **refuses to lower a structurally singular system** rather than
    //    lowering it anyway. `TwiceDefined` reports *"DAE structural proof failed:
    //    structurally singular system: 1 matched out of 2 equations and 2
    //    unknowns"*. All three are the singular test models, and all three now fail
    //    at exactly one stage. 0.9.20 produced a solve model for a system it had
    //    already flagged as unsolvable.
    //
    // 6. **Events `.` -> `O`, on every row that reaches a DAE** (2026-11-03). The
    //    pane is re-modelled onto the condition algebra, so the stage publishes
    //    IR. **It flips even for `CartesianPendulum`, `IncompatibleConnect` and
    //    `TwiceDefined`, whose Initialization column stays `.`** — and that
    //    asymmetry is correct rather than odd. Initialization reads
    //    `prepare_for_solve`'s output, and preparation does not admit a singular
    //    system; Events reads the DAE's own arenas, and the DAE exists. So this
    //    column answers *"did a DAE get built?"* while the one before it answers
    //    *"was that DAE admitted for solving?"*, and a singular model is the case
    //    that separates them.
    //
    // 5. **Initialization `.` -> `O`, on every admitted system** (2026-11-03).
    //    The pane is re-modelled onto `initial_pins`, so the stage publishes IR
    //    again. `CartesianPendulum`, `IncompatibleConnect` and `TwiceDefined`
    //    keep their `.`: `prepare_for_solve` does not admit a singular system,
    //    and the stage says so with a neutral outcome rather than claiming the
    //    pipeline stopped there — Structural already reports why. That split
    //    is the useful part of this column now: `O` means a system was admitted
    //    and its pins are shown, `.` means it was not.
    //
    // 4. **Resolve: every row returned to what it should be.** The rebase briefly
    //    had all 25 reading `X` here, because HRW charged the MSL's ~75 resolve
    //    errors to whichever model was being compiled. This table is what caught
    //    it; `a_broken_model_reports_its_own_resolve_error_and_no_others` now pins
    //    both directions.
    //
    // 5. **Index reduction, column 8: every `.` became `O` or `F` on 2026-11-04**,
    //    when the stage was re-modelled onto `inspect_prepare_for_solve`. It had
    //    been `.` for every test model that reached it, because the stage published a
    //    note and no IR. Nothing about the compiler changed; HRW started reading it.
    //
    //    **`O` where the system was admitted, `F` where it was not** — and `F` here
    //    appeared on exactly the three rows where Structural also reads `F`:
    //    `CartesianPendulum`, `IncompatibleConnect`, `TwiceDefined`. Two `F`s in one
    //    row is permitted and the rule says so: `F` is `Flagged`, *the pipeline
    //    continued*. It is `X`/`Failed` that at most one stage per compile may claim,
    //    and none of these does.
    //
    //    **One of those three lost its second `F` on 2026-11-05**, and permitted turned
    //    out not to mean correct. `CartesianPendulum` is reduced by a *later* phase, so
    //    `reconcile_reduction_with_lowering` reads the lowered coordinate count and the
    //    column is `O`. The two that remain publish no lowered layout, which is the
    //    discriminator — not the word `singular`, which all three share.
    //
    //    **The four high-index rows now disagree with their own comment, usefully.**
    //    It says *"reduction fixes it"*, and column 8 now reads `O` for all four,
    //    which is that claim made checkable instead of asserted. `CapacitorLoop` sits
    //    under *"Singular and NOT repaired by reduction"* and reads `O`, because on
    //    0.10.0 the holonomic lane **does** repair it — see
    //    `capacitor_loop_is_singular_and_the_holonomic_lane_rescues_it`, which was
    //    re-keyed to the opposite of what it used to assert.
    //
    // 7. **Every row gained column 7, Simplify, and one cell moved** (2026-11-27).
    //    The tabs from Simplify to Solve lowering now read one observed run of solve
    //    lowering instead of HRW's own calls on the raw DAE (`DECISIONS.md`,
    //    2026-11-26), and Simplify is that run's first step, so it reads `O`
    //    wherever a DAE was built. **The moved cell is `CartesianPendulum`'s
    //    Initialization, `.` -> `O`**: lowering really runs on that model and
    //    produces an initialization plan, which the old column could not show
    //    because it read whether `prepare_for_solve` admitted the raw system. Notes
    //    3 and 5 above describe that older column; `reconcile_reduction_with_lowering`,
    //    which note 5 and the `CartesianPendulum` row once cited, is deleted.
    const MATRIX: &[(&str, &str)] = &[
        // Healthy: every phase produces IR.
        ("ArrayFamily", "OOOOOOOOOOOO"),
        ("BouncingBall", "OOOOOOOOOOOO"),
        ("HarmonicOscillator", "OOOOOOOOOOOO"),
        ("LoopWithInertia", "OOOOOOOOOOOO"),
        ("MeasuredOscillator", "OOOOOOOOOOOO"),
        ("MixedLoop", "OOOOOOOOOOOO"),
        ("NonlinearLoop", "OOOOOOOOOOOO"),
        ("ProportionalLoop", "OOOOOOOOOOOO"),
        ("RcCircuit", "OOOOOOOOOOOO"),
        // `connect`s at two hierarchy levels, and clean all the way through —
        // deliberately, since the point it makes is about how sets are BUILT and a
        // failure anywhere would give the reader something else to look at.
        ("ScopedConnect", "OOOOOOOOOOOO"),
        ("SingleInertia", "OOOOOOOOOOOO"),
        ("StiffDecay", "OOOOOOOOOOOO"),
        // Clean all the way through, and System Modeler still disagrees with its RUN
        // (`upstream-issues.md` D3) — the outcome matrix is about phases, not values.
        ("ThresholdCounter", "OOOOOOOOOOOO"),
        ("TwoLoops", "OOOOOOOOOOOO"),
        // Initialization relaxed something and said so.
        ("OverInitRc", "OOOOOOOOOOOO"),
        ("RotationalInertia", "OOOOOOOOOOOO"),
        // Structurally sound and already index 1 — yet IC planning calls the same
        // system singular and cannot match `lambda`. The disagreement between two
        // phases about one system is `upstream-issues.md`'s 2026-09-24 entry, and
        // this row is what would change if it were fixed.
        ("StabilizedPendulum", "OOOOOOOOOOOO"),
        // High-index: structural flags a singular system, reduction fixes it,
        // initialization then reports its relaxation. Four models, one shape.
        ("BenchActuator", "OOOOOOOFOOOO"),
        ("Drivetrain", "OOOOOOOFOOOO"),
        ("GearWithBrake", "OOOOOOOFOOOO"),
        ("MotorWithBrake", "OOOOOOOFOOOO"),
        // **Singular, and repaired by reduction** — in the real run by one
        // Direct-lane demotion on `v = p.v - n.v`, after which it integrates no
        // state (`capacitor_loop_is_singular_and_one_direct_demotion_sorts_it`).
        // This said the holonomic lane did it until 2026-11-27, which was HRW's own
        // reducer call on the raw DAE, not the run that simulates.
        ("CapacitorLoop", "OOOOOOOFOOOO"),
        // Singular and NOT repaired — index reduction flags too, and neither
        // reaches solve lowering.
        ("IncompatibleConnect", "OOOOOOOFF.OX"),
        ("TwiceDefined", "OOOOOOOFF.OX"),
        // The canonical index-3 DAE (`ideas.md` #83, closed by v0.10.4).
        //
        // **Its row matched the two above until v0.10.4** — they are the three
        // singular test models — and differs now in exactly the cells that say the
        // compiler carried it: Index reduction, Initialization and Solve lowering.
        //
        // **The final cell moved `X` -> `O` on v0.10.4, and it is the only cell in the
        // whole matrix that did.** Solve lowering used to fail here with "DAE structural
        // proof failed: structurally singular system: 4 matched out of 5 equations and 5
        // unknowns"; it now lowers the canonical index-3 pendulum on two independent
        // coordinates, and the model simulates with the rod constraint holding to 4.6e-12.
        //
        // **Structural is `F`, Index Reduction `O`, and since 2026-11-27 both come
        // from one real run.** The reducer refuses this model — singular — and state
        // selection recovers it via formal derivatives, integrating `[y, der(y)]`; the
        // Index reduction tab shows both, in its `route`. Index reduction (column 9
        // since Simplify joined) is `O` because lowering consumed a prepared system,
        // and Initialization (column 10) is `O` because lowering then produced an
        // initialization plan (note 7).
        //
        // **This row previously read `FF` and the comment called that "a phase failing
        // and the next one succeeding anyway, which is exactly what happens".** The
        // reading was right about the compiler and wrong about what a stage *outcome*
        // claims: `F` is what paints the tab, and Doug reported a red Index Reduction tab
        // on a model that simulates. The two `F`s were a true description of two phases
        // wearing the shape of a verdict about one.
        //
        // The other two `singular` reductions keep their `F` — see `IncompatibleConnect`
        // and `TwiceDefined` above, where solve lowering fails because nothing carried
        // those models.
        ("CartesianPendulum", "OOOOOOOFOOOO"),
        // A flagged typecheck stops the pipeline; everything after is `.`.
        ("DimensionMismatch", "OOOF........"),
        // Flatten and DAE fail with a payload, then nothing is reached.
        ("OverDeterminedShaft", "OOOO.X......"),
        ("UnbalancedShaft", "OOOO.X......"),
        // No pipeline result at all. **These three rows interleave `.` and `!`
        // for one underlying condition** — recorded as `ui-findings.md` C20 and
        // deliberately not changed here, because which of the two a tab shows is
        // a pane claim and Doug's to rule on.
        ("MissingComponentClass", "OX.........."),
        ("UndefinedRef", "OX.........."),
        ("UnclosedModel", "X..........."),
    ];

    let dir = PathBuf::from(crate::manifest_path!("test-models"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("the test-model directory must be readable")
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    names.sort();

    // Non-vacuity: a run that found nothing must not pass as "no drift".
    assert!(
        names.len() >= 20,
        "only {} test models found \u{2014} the run is broken, not the corpus",
        names.len(),
    );

    let mut actual: Vec<(String, String)> = Vec::new();
    for name in &names {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
            panic!("{name}: expected Compiled");
        };
        let row: String = StageKind::COMPILATION
            .iter()
            .map(|k| outcome_code(stages.get(*k)))
            .collect();
        actual.push((name.clone(), row));
    }

    let expected: std::collections::BTreeMap<&str, &str> = MATRIX.iter().copied().collect();
    let mut drift: Vec<String> = Vec::new();
    for (name, row) in &actual {
        match expected.get(name.as_str()) {
            Some(want) if want == row => {}
            Some(want) => drift.push(format!("{name:<22} was {want}  now {row}")),
            None => drift.push(format!("{name:<22} (no baseline)  now {row}")),
        }
    }
    for name in expected.keys() {
        if !actual.iter().any(|(n, _)| n == name) {
            drift.push(format!("{name:<22} has a baseline but no test model"));
        }
    }

    assert!(
        drift.is_empty(),
        "the corpus outcome matrix moved. Stage order is COMPILATION; \
         O=IR, F=IR+report, X=failed, .=not reached.\n  {}",
        drift.join("\n  "),
    );
}

/// **The initialization pane shows the plan Rumoca lowered, and tells three ways
/// a state's initial value is set apart.**
///
/// Re-modelled 2026-11-27 onto rumoca-ir-solve's `InitializationSolveSystem`,
/// the plan the simulation actually runs. It replaced HRW's own reading of
/// `initial_pins` and a determinacy count HRW computed itself, neither of which
/// came from the run that simulates (workspace `CLAUDE.md`, *every tab observes
/// the run that simulates*).
///
/// # Why this still uses a scratch model
///
/// `test-models/MeasuredOscillator.mo` now covers a given state and a transferred
/// value in the corpus (`docs/tech-debt.md`, closed 2026-11-08). The scratch model
/// is kept because it puts all three cases, including the bare-`start` state, in
/// one model small enough to read in the assertion messages.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_initialization_pane_shows_rumocas_plan_for_three_kinds_of_state() {
    // **Three states, set three different ways** — which is what makes this able
    // to tell the mechanisms apart rather than merely count them.
    //
    //   `a`  its own `fixed = true`              -> given: no row
    //   `b`  a fixed value transferred from `c`  -> the plan SOLVES for it
    //   `d`  a bare `start`                      -> neither given nor solved
    //
    // The `a` case is the one a wrong design passes anyway: a pane that only
    // listed rows would show `b` and silently omit `a`.
    const SOURCE: &str = "\
model InitProbe \"Three ways a state's initial value is or is not determined\"
  parameter Real tau = 0.5;
  Real a(start = 1.0, fixed = true);
  Real b;
  Real c(start = 2.0, fixed = true);
  Real d(start = 9.0);
equation
  c = b;
  tau * der(a) = -a;
  tau * der(b) = -b;
  tau * der(d) = -d;
end InitProbe;
";
    let scratch_model = crate::test_support::ScratchModel::with("InitProbe.mo", SOURCE);
    let FromWorker::Compiled { stages, .. } =
        compile_file(scratch_model.path(), test_msl::msl_roots()).expect("compile_file")
    else {
        panic!("expected Compiled");
    };

    let value = stages
        .initialization
        .value
        .as_ref()
        .expect("the Initialization stage publishes Rumoca's plan");

    assert_eq!(
        value["given_states"],
        serde_json::json!(["a"]),
        "`a` is fixed by its own declaration, so the plan takes it as given and \
         spends no row on it: {value}",
    );
    assert_eq!(
        value["unknowns"],
        serde_json::json!(["b"]),
        "`b` is the one value the plan must work out: {value}",
    );

    let rows = value["rows"].as_array().expect("rows is an array");
    assert_eq!(rows.len(), 1, "one row, for `b`: {rows:#?}");
    let row = &rows[0];
    assert_eq!(
        row["role"], "Solved",
        "the row determines an unknown: {row}"
    );
    assert_eq!(row["solves"], "b", "and that unknown is b: {row}");
    assert_eq!(
        row["at"]["line"].as_u64(),
        Some(5),
        "pointing at `Real c(start = 2.0, fixed = true)` — the value came from c's \
         declaration, not b's, which is the whole reason the location is worth \
         showing: {row}",
    );

    // `d` is in neither list: its `start` is not a condition the plan has to meet.
    for list in ["given_states", "unknowns"] {
        assert!(
            !value[list]
                .as_array()
                .is_some_and(|names| names.iter().any(|n| n == "d")),
            "`d` states only a bare `start`, so the plan neither takes it as given \
             nor solves for it; it appeared in `{list}`: {value}",
        );
    }
    assert_eq!(
        stages.initialization.note.as_deref(),
        Some("1 initialization row(s), 0 surplus check(s)"),
        "the tab note counts the same plan",
    );
}

/// **MLS 8.3.5.1: a vector `when` is not a disjunction, and no count can tell
/// the two apart.**
///
/// The reason the Events pane renders the condition algebra instead of counting
/// it, on the smallest pair of models that differ:
///
/// | model | `c[3]` renders as | fires |
/// |---|---|---|
/// | `when {u, not u}` | `anyRise(u, not (u))` | at every switch of `u` |
/// | `when u or not u` | `(u or not (u))` | never |
///
/// MLS 3.6 §8.3.5.1 gives one `Boolean bi` per element and activates on
/// `edge(b1) or … or edge(bn)` — which is **not** the edge of the disjunction.
/// So the first model's second element rises whenever `u` falls, while the
/// second model's condition is a tautology that has no rising edge at all.
///
/// **Their summaries are identical** — four conditions, one time event, one
/// discrete real equation, one discrete value definition. A pane that counted
/// events, or that rendered `AnyRise` as `or` because MLS defines it that way,
/// would show these two models as the same thing, and one of them never runs
/// its body.
///
/// This is the distinction `DECISIONS.md` (2026-11-02) recorded the Events
/// re-model as gaining, and it is observable only because 0.10.0 put the
/// activation semantics in the IR as its own operation.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn a_vector_when_is_not_a_disjunction() {
    const VECTOR: &str = "\
model VectorWhen \"MLS 8.3.5.1: a vector when fires on any element's edge\"
  Boolean u;
  discrete Real counted(start = 0.0, fixed = true);
equation
  u = time > 0.5;
  when {u, not u} then
    counted = pre(counted) + 1;
  end when;
end VectorWhen;
";
    const DISJUNCTION: &str = "\
model OrWhen \"The disjunction: a tautology that never rises\"
  Boolean u;
  discrete Real counted(start = 0.0, fixed = true);
equation
  u = time > 0.5;
  when u or not u then
    counted = pre(counted) + 1;
  end when;
end OrWhen;
";

    fn events_of(name: &str, source: &str) -> serde_json::Value {
        let scratch_model = crate::test_support::ScratchModel::with(name, source);
        let FromWorker::Compiled { stages, .. } =
            compile_file(scratch_model.path(), test_msl::msl_roots()).expect("compile_file")
        else {
            panic!("expected Compiled for {name}");
        };
        stages
            .events
            .value
            .unwrap_or_else(|| panic!("{name} publishes events IR: {:?}", stages.events.note))
    }

    let vector = events_of("VectorWhen.mo", VECTOR);
    let disjunction = events_of("OrWhen.mo", DISJUNCTION);

    // **The summaries agreeing is the half that makes the other half matter.**
    // If this ever fails, the two models have stopped being indistinguishable
    // by counting, and the assertions below prove less than they claim.
    assert_eq!(
        vector["summary"], disjunction["summary"],
        "these models differ only in their activation, so every count must \
         match \u{2014} which is why a count cannot be this pane's answer",
    );

    // The activation term, found by shape rather than by index, so a change in
    // how many conditions the lowering interns does not quietly pick a
    // different row and keep passing.
    fn activation_term(events: &serde_json::Value) -> String {
        events["conditions"]
            .as_array()
            .expect("conditions is an array")
            .iter()
            .filter_map(|c| c["term"].as_str())
            .find(|term| term.contains("anyRise") || term.contains(" or "))
            .unwrap_or_default()
            .to_owned()
    }

    assert_eq!(
        activation_term(&vector),
        "anyRise(u, not (u))",
        "the vector activation renders as Rumoca's own `anyRise`, not as a \
         disjunction and not as HRW's paraphrase of MLS's `edge(\u{2026}) or \
         edge(\u{2026})`: {vector:#?}",
    );
    assert_eq!(
        activation_term(&disjunction),
        "(u or not (u))",
        "and a genuine disjunction renders as one: {disjunction:#?}",
    );
    assert_ne!(
        activation_term(&vector),
        activation_term(&disjunction),
        "if these two ever render alike, the pane has lost the only thing \
         separating a `when` that fires at every switch from one that never \
         fires at all",
    );
}

/// **The events summary uses Rumoca's own names, carrying Rumoca's own counts.**
///
/// Promised by name in `events_stage`'s doc comment before the re-model existed,
/// and it guards the defect that cost three weeks: the old summary published
/// Rumoca's `synthetic_root_conditions` as **`zero_crossing_conditions`**, which
/// reads as a claim about all zero crossings — so `BouncingBall` showed `0`, a
/// bouncing ball apparently detecting no contact. **Every value was correct.**
/// The defect lived entirely in a renamed field, and no fidelity check could
/// have caught it, because nothing compares a label against its meaning.
///
/// So this asserts the two halves a rename has to pass: the keys *are* the
/// accessor names, and each count *is* the arena it names. Checking the keys
/// alone would pass a summary whose `roots` carried the relation count.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_events_summary_uses_rumocas_own_names() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("BouncingBall") else {
        panic!("expected Compiled");
    };
    let events = stages.events.value.expect("events IR");
    let summary = events["summary"]
        .as_object()
        .expect("the summary is an object");

    // Every key names a `DaeView` arena accessor. A key that is not one is a
    // rename, which is the defect this test exists for.
    let mut keys: Vec<&str> = summary.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut expected = [
        "clocks",
        "conditions",
        "discrete_real_equations",
        "discrete_value_definitions",
        "event_actions",
        "previous_values",
        "relations",
        "roots",
        "structured_roots",
        "terminals",
        "time_events",
    ];
    expected.sort_unstable();
    assert_eq!(
        keys, expected,
        "the summary's keys are Rumoca's arena names"
    );

    assert!(
        !summary.contains_key("zero_crossing_conditions"),
        "`zero_crossing_conditions` is the retired name that claimed more than \
         it counted; it must not come back under any value",
    );

    // **And each count is the arena it names.** The published lists come from
    // the `view.conditions()` family of iterators while the counts come from
    // the `*_count()` family, so a count carrying a sibling's number shows up
    // here even though both were read from the same `DaeView`.
    for key in ["conditions", "relations", "roots", "event_actions"] {
        let listed = events[key].as_array().map(Vec::len);
        assert_eq!(
            summary[key].as_u64().map(|n| n as usize),
            listed,
            "summary[{key}] must equal the {key} it published: {summary:#?}",
        );
    }

    // BouncingBall's own shape, so none of the above is a statement about
    // empty arenas agreeing with each other.
    assert_eq!(
        summary["roots"].as_u64(),
        Some(1),
        "the ball monitors one relation, `h <= 0` \u{2014} the count that read as \
         zero under the retired name: {summary:#?}",
    );
    assert_eq!(
        summary["event_actions"].as_u64(),
        Some(1),
        "and reinitializes one state when it crosses: {summary:#?}",
    );
}

/// **A resolve error belongs to the model that caused it, and only to that model.**
///
/// Both directions, because the two failure modes are opposites and each is silent
/// on its own.
///
/// # What went wrong, and why it needed 25 rows to show up
///
/// *2026-11-03, the v0.10.0 rebase.* HRW decided a model's Resolve outcome from
/// `any(severity == Error)` over the diagnostics `strict_compile_resolved` returns —
/// which are **session-wide**, covering the whole resolved MSL. That was measured and
/// correct on 0.9.20, where a good model saw 33 library diagnostics and **zero**
/// errors. v0.10.0's MSL produces about 75 resolve *errors* over the
/// `Modelica.Mechanics` friction state machines, so every test model's Resolve stage
/// read `Failed` — `TwoLoops` included, which contains no `Modelica.` reference at
/// all — while the nine stages after it still read `Ok` with IR.
///
/// **The corpus matrix caught it and a point sample would not have**, which is the
/// case that test was written for: the defect was uniform, so any single-test-model
/// check would have looked like "this model fails" rather than "the attribution is
/// wrong".
///
/// # Why the clean direction is the dangerous one
///
/// The fix compares each diagnostic's source against the model's own, so a mismatch
/// between the path HRW holds and the name the session registered would match
/// **nothing** — every model would read clean and HRW would stop reporting resolve
/// failures entirely. That is the hazard `Session::strict_compile_resolved`'s own doc
/// comment names: *"a caller using an `Err` as its only failure signal would silently
/// stop detecting failures."* So this test's first half is the one that matters most,
/// and it asserts the message's **content**, not merely that something failed.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles test models; run with --features slow-tests"
)]
fn a_broken_model_reports_its_own_resolve_error_and_no_others() {
    let test_model = |name: &str| {
        std::path::PathBuf::from(format!(
            "{}/test-models/{name}.mo",
            env!("CARGO_MANIFEST_DIR")
        ))
    };
    let resolve_of = |name: &str| {
        let Ok(FromWorker::Compiled { stages, .. }) =
            compile_file(&test_model(name), test_msl::msl_roots())
        else {
            panic!("{name} must still compile far enough to report a Resolve stage");
        };
        let stage = stages.get(StageKind::Resolve).clone();
        (
            stage.outcome,
            stage.error_json().cloned(),
            stage.note.clone(),
        )
    };

    // --- The model with the error reports it, and reports nothing else AS ITS OWN. ---
    let (outcome, err, note) = resolve_of("UndefinedRef");
    assert_eq!(
        outcome,
        Outcome::Failed,
        "UndefinedRef names a component that does not exist; Resolve must fail. \
         If this reads Ok, the source comparison matched nothing and HRW has \
         stopped detecting resolve failures altogether \u{2014} note was: {note:?}",
    );
    let err = err.expect("a failed Resolve carries an error payload");

    let message = err["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("missingGain"),
        "the headline message must name THIS model's error: {message}",
    );
    assert!(
        !message.contains("lexically nested"),
        "the headline must not carry the library's MLS \u{a7}5.3.1 diagnostics \u{2014} \
         a one-line mistake arrived buried in ~75 messages about friction state \
         machines the reader never mentioned: {message}",
    );

    // **Structural, not substring.** The library's errors are deliberately KEPT,
    // under `library_errors`, because an error the compiler reported is evidence
    // even when it is not this model's. What must be true is that they are not
    // mixed into `errors`, which the `guidance` text tells the reader to trust.
    let own = err["diagnostics"]["errors"]
        .as_array()
        .expect("errors is an array");
    assert_eq!(
        own.len(),
        1,
        "`diagnostics.errors` must hold exactly this model's one error: {own:#?}",
    );
    assert!(
        own[0]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("missingGain"),
        "and it must be the right one: {own:#?}",
    );
    assert!(
        err["diagnostics"]["library_errors"]["total"]
            .as_u64()
            .is_some(),
        "the library's errors are reported separately rather than discarded",
    );

    // --- A model that touches no library resolves clean. ---
    let (outcome, _, note) = resolve_of("TwoLoops");
    assert_eq!(
        outcome,
        Outcome::Ok,
        "TwoLoops contains no `Modelica.` reference, so no library diagnostic can \
         be its resolve failure: {note:?}",
    );
}

/// **The re-model roster matches what a compile actually shows, both ways.**
///
/// `worker::AWAITING_REMODEL` names the stages Rumoca runs and HRW cannot yet
/// display. This finds them by what they *say* — every such stage's note contains
/// `AWAITING_REMODEL_MARKER` — and requires the two sets to be equal.
///
/// # Both directions, and the second one is the point
///
/// A stage **in** the roster must really show nothing: `Outcome::Ok`, no IR, and the
/// note. A stage **not** in it must really show something. The second half catches the
/// failure this roster exists for — a stage that quietly stopped producing IR for an
/// unrelated reason would otherwise join the disabled three with nobody listing it,
/// and its tests would go on passing by asserting nothing.
///
/// `BouncingBall` is the subject because its matrix row is `OOOOOOO...O`: every stage
/// outside the roster produces IR, so "not in the roster" and "has IR" are the same
/// claim about this model and either can falsify the other.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_remodel_roster_matches_what_the_pipeline_shows() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("BouncingBall") else {
        panic!("expected Compiled");
    };

    let listed: std::collections::BTreeSet<&str> = crate::worker::AWAITING_REMODEL
        .iter()
        .map(|k| k.name())
        .collect();
    let mut saying: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut silent: Vec<&str> = Vec::new();

    for kind in StageKind::COMPILATION {
        let stage = stages.get(*kind);
        let says = stage
            .note
            .as_deref()
            .is_some_and(|n| n.contains(crate::worker::AWAITING_REMODEL_MARKER));
        if says {
            saying.insert(kind.name());
            assert_eq!(
                stage.outcome,
                Outcome::Ok,
                "{}: a stage HRW cannot display did not stop the pipeline and was not flagged by Rumoca, so its outcome is neutral",
                kind.name(),
            );
            assert!(
                stage.value.is_none(),
                "{}: it says it cannot show its IR, so it must not be carrying any",
                kind.name(),
            );
        } else if stage.value.is_none() {
            silent.push(kind.name());
        }
    }

    assert_eq!(
        saying, listed,
        "the stages SAYING they await a re-model and the stages LISTED as awaiting one must be the same set. If a stage left the list, un-ignore its tests (`the_tests_blocked_on_a_remodel_are_still_blocked` enumerates them); if one joined, add it with the reason.",
    );
    assert!(
        silent.is_empty(),
        "these stages produced no IR and gave no reason, on a model whose every other stage produces IR \u{2014} an unexplained empty pane is the one outcome `awaiting_remodel_note` exists to prevent: {silent:?}",
    );
}

/// **A test switched off for a re-model stays off only while its stage is.**
///
/// Sixteen tests assert the shape of IR the three rostered stages used to publish.
/// **Their bodies are kept rather than deleted, because they are the specification the
/// re-model has to satisfy** — `rc_circuit_has_an_ic_plan` records what an IC plan had
/// to contain, and that is worth more than the sentence "initialization is disabled".
/// So each is `#[ignore]`d with a reason naming its stage.
///
/// # The failure this prevents
///
/// `#[ignore]` does not expire. Re-enable the Events pane and sixteen tests are still
/// off; the pane looks covered because the gate is green, and the tests that would
/// have proved it right never run again. **That is the wrong-negative shape
/// `CLAUDE.md` calls the error nobody catches, because acting on it means not
/// looking.**
///
/// So this reads the test sources, counts the ignore reasons naming each stage, and
/// fails if a stage has blocked tests while **not** being on the roster. The failure
/// message is the list of tests to restore.
#[test]
fn the_tests_blocked_on_a_remodel_are_still_blocked() {
    // The stages that have EVER been blocked. Deliberately not read from
    // AWAITING_REMODEL: the whole check is about one of them leaving that roster.
    //
    // `StageKind` rather than strings, so the stage name in an ignore reason and the
    // stage name in the roster cannot drift apart — both come from `name()`.
    const EVER_BLOCKED: &[StageKind] = &[
        StageKind::IndexReduction,
        StageKind::Initialization,
        StageKind::Events,
    ];

    let dir = PathBuf::from(crate::manifest_path!("src"));
    let mut sources: Vec<String> = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)
            .expect("src must be readable")
            .flatten()
        {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs")
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                sources.push(text);
            }
        }
    }
    assert!(
        sources.len() > 20,
        "only {} sources scanned \u{2014} the walk stopped looking",
        sources.len(),
    );

    let on_roster: Vec<&str> = crate::worker::AWAITING_REMODEL
        .iter()
        .map(|k| k.name())
        .collect();
    let mut total = 0usize;
    let mut stale: Vec<String> = Vec::new();

    for stage in EVER_BLOCKED.iter().map(|k| k.name()) {
        let needle = format!("awaiting the {stage} re-model");
        let blocked: usize = sources.iter().map(|s| s.matches(&needle).count()).sum();
        total += blocked;
        if blocked > 0 && !on_roster.contains(&stage) {
            stale.push(format!(
                "{stage} is no longer awaiting a re-model, but {blocked} test(s) are still ignored for it \u{2014} grep `awaiting the {stage} re-model` and restore them"
            ));
        }
    }

    assert!(
        stale.is_empty(),
        "a stage came back and its tests did not:\n  {}",
        stale.join("\n  "),
    );

    // **The non-vacuity guard is conditional on the roster, since 2026-11-04.**
    //
    // It used to be unconditional, and its message said that an empty roster meant
    // *"this test should go with it"*. Emptying the roster is what made that advice
    // readable — and taking it would have retired the one check that guards the
    // regime we are now in. With nothing blocked, the live claim is the complement:
    // **no test is ignored for a re-model at all.** That is exactly what fails if a
    // future session disables a stage, ignores its tests, and forgets to roster it,
    // which is the failure the loop above cannot see because it only looks at stages
    // the roster already names.
    //
    // The wording guard genuinely cannot survive an empty roster: with no blocked
    // test to find, a drifted `awaiting the <Stage> re-model` phrase is undetectable.
    // It is also harmless there, because there is nothing for it to miss. So the
    // guard comes back by itself the moment anything is rostered again.
    if on_roster.is_empty() {
        assert_eq!(
            total, 0,
            "AWAITING_REMODEL is empty, so no test may still be ignored for a \
             re-model \u{2014} grep `re-model` in the ignore reasons",
        );
    } else {
        assert!(
            total > 0,
            "AWAITING_REMODEL names {on_roster:?}, but no ignore reason of the form \
             `awaiting the <Stage> re-model` was found, so the wording drifted and \
             this check proves nothing",
        );
    }
}

/// **A panic becomes an answer, and the answer blames no phase.**
///
/// The three properties the catch-report-rebuild design rests on, each of which
/// would be silent if it broke:
///
/// 1. [`guard`] recovers the message from both payload shapes `panic!` produces.
/// 2. [`panicked_compile`] states absence on **every** stage — a blank tab would
///    leave the reader with no account at all.
/// 3. **No stage is `Failed`.** HRW does not know which phase panicked, so
///    claiming one stopped the pipeline is the invented control-flow claim C20
///    removed from four sites. Putting it on Parse would be the worst choice
///    available: Parse is the one stage that demonstrably did run.
#[test]
fn a_panic_is_answered_without_blaming_a_phase() {
    assert_eq!(
        guard(|| 7).ok(),
        Some(7),
        "the non-panicking path must pass through"
    );
    assert_eq!(
        guard(|| panic!("literal payload")).unwrap_err(),
        "literal payload",
        "`panic!(\"...\")` boxes a &str",
    );
    let n = 3;
    assert_eq!(
        guard(|| panic!("formatted {n}")).unwrap_err(),
        "formatted 3",
        "`panic!(\"{{}}\")` boxes a String \u{2014} a different downcast",
    );

    let note = "the compiler panicked: index out of bounds";
    let FromWorker::Compiled { stages, model, .. } =
        panicked_compile(PathBuf::from("/x/Model.mo"), note)
    else {
        panic!("a panicked compile still answers with Compiled");
    };
    assert!(model.is_none(), "no model was identified");
    for kind in StageKind::COMPILATION {
        let stage = stages.get(*kind);
        assert_eq!(
            stage.note.as_deref(),
            Some(note),
            "{kind:?} must state its own absence; a blank tab explains nothing",
        );
        assert_ne!(
            stage.outcome,
            Outcome::Failed,
            "{kind:?} claims the pipeline stopped there, and HRW does not know that",
        );
        assert!(stage.value.is_none(), "{kind:?} must show no IR");
    }
}

/// Does this note say the stage did not run?
///
/// **Two wordings, both meaning "did not run", and they are not synonyms.**
/// `not reached (…)` names a stage that was skipped because something earlier
/// stopped; the no-result note names a pipeline that produced nothing to skip *from*.
/// A check about *running* has to accept both, and one about *cause* must not conflate
/// them — which is why the two properties below are separate.
fn did_not_run(note: Option<&str>) -> bool {
    note.is_some_and(|n| n.starts_with("not reached (") || n == no_result_note())
}

/// The phase blamed by a `not reached (X failed earlier)` note, if it is that shape.
fn blamed_phase(note: Option<&str>) -> Option<String> {
    let inner = note?.strip_prefix("not reached (")?.strip_suffix(')')?;
    inner.strip_suffix(" failed earlier").map(str::to_owned)
}

/// **The not-reached tail is contiguous, and its notes agree on one cause.**
///
/// # Why these two, and why they are not the matrix
///
/// `the_corpus_outcome_matrix_is_unchanged` pins the outcome *classes*, so it catches
/// a row that CHANGES. It cannot catch a row that was wrong all along, and it says
/// nothing about the notes — which is where the reason a stage gives for its own
/// emptiness actually lives. These check the notes, over the same compiles, at no
/// extra cost.
///
/// **Contiguity:** once a stage says it did not run, every later stage must say so
/// too. A stage that ran *after* one claiming it was never reached is impossible in a
/// linear pipeline, so observing it means one of the two notes is false.
///
/// **Agreement:** every `not reached (X failed earlier)` note in one compile must name
/// the same `X`. Two stages blaming different predecessors cannot both be right, and
/// detecting it needs no map from `FailedPhase` to `StageKind`.
///
/// # The formulation that was tried first and is WRONG
///
/// *"Once a cell is `.` in the matrix, every later cell is `.`"* — false, and
/// legitimately so. `OverDeterminedShaft` reads `OOOO.X.....`: Flatten is `.` *before*
/// DAE's `X`, because Flatten's `.` means **ran, no flat model retained**, not *not
/// reached*. The class is ambiguous where the note is not, which is the whole reason
/// these assert on notes.
///
/// # What building it found
///
/// The DAE stage rendered a **wholly blank tab** for a compile with no pipeline result
/// — `MissingComponentClass` and `UndefinedRef` — while its six siblings all carried
/// the no-result note. It was deliberate, on the reasoning that Flatten already
/// reported it; see `dae_absent_stage`, where that arm is now fixed.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compiles the whole test-model corpus; run with --features slow-tests"
)]
fn the_not_reached_tail_is_contiguous_and_agrees_on_its_cause() {
    let dir = PathBuf::from(crate::manifest_path!("test-models"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("the test-model directory must be readable")
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    assert!(names.len() >= 20, "only {} test models found", names.len());

    let mut violations: Vec<String> = Vec::new();
    let mut tails_seen = 0usize;

    for name in &names {
        let FromWorker::Compiled { stages, .. } = compile_test_model_shared(name) else {
            panic!("{name}: expected Compiled");
        };

        let mut tail_began: Option<StageKind> = None;
        let mut blamed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

        for kind in StageKind::COMPILATION {
            let note = stages.get(*kind).note.as_deref();
            if let Some(phase) = blamed_phase(note) {
                blamed.insert(phase);
            }
            match (did_not_run(note), tail_began) {
                (true, None) => tail_began = Some(*kind),
                (false, Some(first)) => violations.push(format!(
                    "{name}: {kind:?} reports work after {first:?} said it did not run \u{2014} \
                     note {note:?}"
                )),
                _ => {}
            }
        }

        if tail_began.is_some() {
            tails_seen += 1;
        }
        if blamed.len() > 1 {
            let list: Vec<&str> = blamed.iter().map(String::as_str).collect();
            violations.push(format!(
                "{name}: stages blame different predecessors {list:?}; at most one can be right"
            ));
        }
    }

    // Non-vacuity: a corpus where nothing ever fails proves neither property.
    assert!(
        tails_seen >= 5,
        "only {tails_seen} test models have a not-reached tail; these checks barely ran",
    );
    assert!(
        violations.is_empty(),
        "{} not-reached violation(s):\n  {}",
        violations.len(),
        violations.join("\n  "),
    );
}

/// **A successful simulation can contain an infinity, and it must be reported.**
///
/// # The measurement behind this test
///
/// Two probes failed to reproduce it before the third succeeded, and the failures
/// say where the solver's guards actually live. A model infinite at `t = 0` is
/// caught by `rumoca-solver`'s projection guard at initialization; a state crossing
/// zero mid-run also died at init, on an unrelated tolerance stall. What got through
/// was a singularity **independent of any state** — `y = 1 / (time - 0.5)` — because
/// the integrator's error control follows states, and an algebraic output is not
/// one. That returned `Ok` with exactly one non-finite sample.
///
/// So the guard cannot be *"the solver rejects non-finite values"*. It does, in the
/// paths it watches, and this is the path it does not.
#[test]
fn a_simulation_that_succeeded_still_reports_its_non_finite_values() {
    let finite = SimData {
        times: vec![0.0, 0.5, 1.0],
        names: vec!["x".into(), "y".into()],
        data: vec![vec![1.0, 0.5, 0.0], vec![-2.0, -4.0, 2.0]],
        n_states: 1,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: Vec::new(),
        t_end: 1.0,
        tolerance: None,
        termination: None,
        end: crate::worker::RunEnd::Whole,
        trace_roles: None,
        unit_sources: Vec::new(),
        events: None,
    };
    assert!(
        finite.non_finite_series().is_empty(),
        "a healthy run must not be accused of anything",
    );

    // The shape the probe actually produced: one output, one bad sample.
    let mut probed = finite.clone();
    probed.data[1][1] = f64::INFINITY;
    assert_eq!(
        probed.non_finite_series(),
        vec![("y".to_owned(), 1)],
        "the offending series must be named, with how many samples are affected",
    );

    // NaN counts too, and a state is no more exempt than an output.
    let mut both = finite.clone();
    both.data[0][2] = f64::NAN;
    both.data[1][0] = f64::NEG_INFINITY;
    both.data[1][2] = f64::NAN;
    assert_eq!(
        both.non_finite_series(),
        vec![("x".to_owned(), 1), ("y".to_owned(), 2)],
        "every affected series is listed, in the order the model declares them",
    );
}

/// **A state is what Rumoca says it is, not what position a name holds.**
///
/// `to_bridge_json` read `is_state` as `i < n_states`, which held while the integrated
/// scalars led the name list. v0.10.4 broke it: `CartesianPendulum` lowers to **one**
/// `State` declaration — `$state_coordinates`, a 2-vector chart on the constraint
/// manifold — while `x`, `y`, `vx`, `vy` and `lambda` are all `Algebraic`, reconstructed
/// from it. The name list still begins `x, y`, so the positional rule labelled two
/// reconstructed algebraics as the model's states, in the pane plots are read from.
///
/// The fixture below is that shape: two leading non-states and the real state last.
/// Under the old rule it fails on the first assertion.
///
/// **The fallback is asserted too.** An empty metadata vector must mean *unknown* and
/// fall back to the count, not mean *false* — a solver that returned no metadata would
/// otherwise silently report a model with no states at all.
#[test]
fn a_reconstructed_algebraic_is_not_reported_as_a_state() {
    let chart = SimData {
        times: vec![0.0, 1.0],
        names: vec!["x".into(), "y".into(), "$state_coordinates[1]".into()],
        data: vec![vec![1.0, 0.8], vec![0.0, -0.6], vec![0.0, 0.9]],
        n_states: 1,
        is_state: vec![false, false, true],
        state_coordinate: vec![None, None, Some("y".into())],
        has_discontinuities: false,
        solver_steps: Vec::new(),
        t_end: 1.0,
        tolerance: None,
        termination: None,
        end: crate::worker::RunEnd::Whole,
        trace_roles: None,
        unit_sources: Vec::new(),
        events: None,
    };
    let json = chart.to_bridge_json(1.0);
    let vars = json["variables"].as_array().expect("variables");

    let states: Vec<&str> = vars
        .iter()
        .filter(|v| v["is_state"] == serde_json::json!(true))
        .filter_map(|v| v["name"].as_str())
        .collect();
    assert_eq!(
        states,
        ["$state_coordinates[1]"],
        "the integrated chart coordinate is the state; `x` and `y` are reconstructed \
         from it and must not be reported as states because they come first"
    );
    assert_eq!(
        vars[2]["state_coordinate"],
        serde_json::json!("y"),
        "a generated chart scalar must name the source scalar it equals, which is the \
         whole content of the selection"
    );
    assert!(
        vars[0]["state_coordinate"].is_null(),
        "an ordinary variable has no state coordinate"
    );

    // Non-vacuity: with no metadata the count still decides, so a solver that reports
    // none does not silently claim the model has no states.
    let unknown = SimData {
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        ..chart
    };
    let json = unknown.to_bridge_json(1.0);
    let vars = json["variables"].as_array().expect("variables");
    assert_eq!(
        vars[0]["is_state"],
        serde_json::json!(true),
        "with no metadata the positional count is the only answer available, and it \
         must still be given rather than defaulting to `false`"
    );
}

/// **A flat trajectory must be reportable as flat, in numbers.**
///
/// # The failure this exists to prevent
///
/// On 2026-09-04 Doug reported that no fixture test model produces a simulation plot
/// worth looking at. Diagnosing it needed one fact per variable — did this move, and
/// between what values — and HRW published that fact nowhere. The plot pane was the
/// only stage whose data the bridge did not carry, so the first diagnosis was built on
/// a *guess vector* (`SolveModel::initial_y`) and was wrong, and the second had to rest
/// on Doug reading the screen and reporting *"C.v is flat at 5, I think"*.
///
/// So this is the must-fire test for the reporter: a series that does not move must say
/// so, and a series that moves must not be reported as flat. Both directions, because a
/// summary that called everything flat would have looked exactly as convincing.
///
/// `min`/`max` rather than `initial`/`final` alone is the load-bearing part — a
/// trajectory that rings and returns has `initial == final` while being anything but
/// flat, and `Drivetrain`'s nine states are the case where telling those apart matters.
#[test]
fn the_simulation_summary_distinguishes_a_flat_trajectory_from_a_moving_one() {
    let data = SimData {
        times: vec![0.0, 0.5, 1.0],
        names: vec!["flat".into(), "rising".into(), "ringing".into()],
        data: vec![
            vec![5.0, 5.0, 5.0],
            vec![0.0, 1.0, 2.0],
            // Returns to where it started, so `initial == final` and only the
            // extremes reveal that it moved at all.
            vec![1.0, 3.0, 1.0],
        ],
        n_states: 2,
        is_state: Vec::new(),
        state_coordinate: Vec::new(),
        has_discontinuities: false,
        solver_steps: Vec::new(),
        t_end: 1.0,
        tolerance: None,
        termination: None,
        end: crate::worker::RunEnd::Whole,
        trace_roles: None,
        unit_sources: Vec::new(),
        events: None,
    };

    let json = data.to_bridge_json(1.0);
    let vars = json["variables"].as_array().expect("variables array");
    assert_eq!(vars.len(), 3, "one entry per variable, none dropped");

    let swing =
        |v: &serde_json::Value| v["max"].as_f64().expect("max") - v["min"].as_f64().expect("min");

    assert_eq!(vars[0]["name"], "flat");
    assert_eq!(swing(&vars[0]), 0.0, "a constant series has zero swing");
    assert_eq!(
        vars[0]["initial"], 5.0,
        "and the value it is stuck at is what the diagnosis needs",
    );

    assert_eq!(
        swing(&vars[1]),
        2.0,
        "a rising series must not read as flat"
    );
    assert_eq!(vars[1]["initial"], 0.0);
    assert_eq!(vars[1]["final"], 2.0);

    // The non-vacuity guard: this series is the reason `min`/`max` are published at
    // all, and a summary carrying only endpoints would call it flat.
    assert_eq!(
        vars[2]["initial"], vars[2]["final"],
        "the ringing fixture must start and end at the same value, or it tests nothing",
    );
    assert_eq!(swing(&vars[2]), 2.0, "yet its swing must be visible");

    assert_eq!(json["n_states"], 2, "the state/algebraic split is carried");
    assert_eq!(vars[0]["is_state"], true);
    assert_eq!(
        vars[2]["is_state"], false,
        "past `n_states` the entries are algebraics and outputs",
    );
    assert_eq!(json["t_start"], 0.0);
    assert_eq!(json["t_final"], 1.0);
}

/// **No `OutputCapture` is ever started while another is live.**
///
/// # Why this is a source scan and not a runtime probe
///
/// The obvious test — start one, start a second inside it, observe what happens — would
/// manipulate **fd 1 and fd 2 under the test harness**. `CLAUDE.md` records that this
/// exact ownership is why a hung run stops printing which test it is on, and a test
/// that corrupts the harness's own output is a poor trade for a fact that can be
/// established by reading. So this checks the structure that makes nesting impossible,
/// and leaves the file descriptors alone.
///
/// # The invariant, and why it holds today
///
/// `OutputCapture::start()` has exactly **two** call sites: `compile_target`, which
/// holds one for a whole compile, and `simulate`, which starts one only for the
/// `nan_trace` retry. They cannot overlap because **`simulate` does not call
/// `compile_target`** — it locates the test model through the same helper and then runs
/// its own pipeline — and because the worker loop handles one message at a time.
///
/// **That covers one thread only.** Captures on *different* threads did overlap — the
/// parallel test suite runs many `WorkerState`s — and that hung the slow suite on
/// 2026-11-27. The cross-thread case is now excluded at runtime by `OutputCapture`'s
/// exclusive lock and pinned by
/// `overlapping_captures_on_two_threads_both_finish_with_their_own_output`; this scan
/// still guards the same-thread case, where that lock would deadlock instead.
///
/// # What breaks it, which is what this fails on
///
/// A third call site, or `simulate` gaining a call to `compile_target`. Either would
/// make nesting reachable. **Nesting is not obviously catastrophic** — `start` saves
/// the *current* fd 1/2 with `dup`, so a strict LIFO drop restores correctly — but an
/// outer capture that drains while an inner one owns the descriptors reads **nothing**,
/// and a non-LIFO drop crosses them. Neither failure announces itself.
///
/// Added 2026-08-25 for a question Claude created the same day and did not answer: the
/// `nan_trace` retry was written on the assumption that the two never overlap, and an
/// assumption made while writing code is not a measured fact.
#[test]
fn no_output_capture_is_started_while_another_is_live() {
    let src = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/worker.rs"),
    )
    .expect("worker.rs is readable");

    // Which function encloses each call site: the nearest preceding `fn` at column 4
    // (an inherent method) or column 0 (a free function).
    let sites = capture_sites(&src);

    let owners: Vec<&str> = sites.iter().map(|(_, o)| o.as_str()).collect();
    assert_eq!(
        owners,
        vec!["simulate", "compile_target"],
        "the OutputCapture call sites moved. Two captures live at once cannot be \
         reasoned about: an outer one draining while an inner owns fd 1/2 reads \
         nothing, and a non-LIFO drop crosses the descriptors. Found at {sites:?}",
    );

    // The reachability half: `simulate` must not call `compile_target`, or the two
    // captures could nest even though the call sites are unchanged.
    let start = src.find("    fn simulate(").expect("simulate exists");
    let end = src[start..]
        .find("\n    fn ")
        .map(|o| start + o)
        .unwrap_or(src.len());
    let body = &src[start..end];
    assert!(
        !body.contains("compile_target("),
        "`simulate` now calls `compile_target`, which holds an OutputCapture for the \
         whole compile \u{2014} so simulate's nan_trace retry would start a second one \
         inside it",
    );
}

/// Every `OutputCapture::start()` call site in `text`, as `(line, enclosing fn)`.
///
/// **Comment lines are skipped**, because prose mentioning the call is not a call —
/// and this file's own doc comments name it repeatedly, which is exactly how a source
/// scan acquires a false positive it cannot explain.
fn capture_sites(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut sites = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || !line.contains("OutputCapture::start()") {
            continue;
        }
        let owner = lines[..i]
            .iter()
            .rev()
            .find_map(|l| {
                let is_item = l.starts_with("    fn ")
                    || l.starts_with("fn ")
                    || l.starts_with("    pub fn ")
                    || l.starts_with("pub fn ")
                    || l.starts_with("    pub(crate) fn ");
                is_item.then(|| {
                    l.trim_start()
                        .split("fn ")
                        .nth(1)
                        .unwrap_or("")
                        .split(['(', '<'])
                        .next()
                        .unwrap_or("")
                        .to_owned()
                })
            })
            .unwrap_or_default();
        sites.push((i + 1, owner));
    }
    sites
}

/// **The must-fire half for [`no_output_capture_is_started_while_another_is_live`]**,
/// over literals rather than the real file.
///
/// The alternative — perturbing an actual call site — would mean editing code that
/// owns fd 1 and 2 to prove a scanner works. Testing the scanner directly costs
/// nothing and risks nothing, which is the trade an unattended run should always take.
#[test]
fn the_capture_site_scanner_finds_what_it_claims() {
    let two = "    fn simulate(&mut self) {\n\
               \x20       let c = OutputCapture::start();\n\
               \x20   }\n\
               \x20   fn compile_target(&mut self) {\n\
               \x20       let c = OutputCapture::start();\n\
               \x20   }\n";
    assert_eq!(
        capture_sites(two)
            .iter()
            .map(|(_, o)| o.as_str())
            .collect::<Vec<_>>(),
        vec!["simulate", "compile_target"],
        "the two real sites must be attributed to their own functions",
    );

    // A third site is the defect this guards against, and it must be seen.
    let three = format!(
        "{two}    fn somewhere_new(&mut self) {{\n        let c = OutputCapture::start();\n    }}\n"
    );
    assert_eq!(
        capture_sites(&three).len(),
        3,
        "a new call site must be found, or nesting becomes reachable in silence",
    );

    // Prose naming the call is not a call.
    let commented = "    fn simulate(&mut self) {\n\
                     \x20       // OutputCapture::start() is deliberately not used here\n\
                     \x20   }\n";
    assert!(
        capture_sites(commented).is_empty(),
        "a comment mentioning the call must not be counted as one",
    );
}

/// **Every entry's `depth` equals the number of brackets open above it.**
///
/// # Why this, when three bracket tests already exist
///
/// They check that brackets **name a real phase**, **pair with their own end**, run in
/// **pipeline order**, and are **timed**. Depth is checked only as `> 0`, for four
/// phases — so a bug that pinned every entry to depth 1, or let depth drift upward
/// across a compile, would pass all of them while the log rendered nesting that never
/// happened.
///
/// **Nesting is a claim.** `CLAUDE.md`: *"A log line describes what happened, not what
/// reads well… Ordering, nesting and attribution are claims, and a claim that reads
/// nicely is still a claim."* The "DAE pipeline" bracket that named a phase which does
/// not exist was exactly this failure, invented to give five phases a tidy parent.
///
/// # What it would catch that nothing else does
///
/// A `LogEntry` built by hand rather than through `make_log` — which is not
/// hypothetical, since the worker's panic path constructs one directly. Any such site
/// picks its own `depth`, and picking it wrong is invisible to every other check.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn every_log_entry_is_nested_as_deeply_as_the_brackets_above_it() {
    let logs = compile_test_model_logs_shared("SingleInertia");
    assert!(logs.len() > 20, "only {} log entries", logs.len());

    // Depth derived from the message stream alone, independently of the counter the
    // worker threads through the compile.
    let mut open = 0usize;
    for (i, entry) in logs.iter().enumerate() {
        if matches!(entry.level, LogLevel::StageEnd) {
            open = open.checked_sub(1).unwrap_or_else(|| {
                panic!(
                    "entry {i} closes a bracket that was never opened: {:?}",
                    entry.message
                )
            });
        }
        assert_eq!(
            entry.depth as usize, open,
            "entry {i} ({:?}, {:?}) reports depth {} but {} bracket(s) are open above \
             it. The log renders nesting that did not happen.",
            entry.level, entry.message, entry.depth, open,
        );
        if matches!(entry.level, LogLevel::StageStart) {
            open += 1;
        }
    }
    assert_eq!(
        open, 0,
        "the compile ended with {open} bracket(s) still open, so every later entry in \
         this session renders inside a phase that had finished",
    );
}

/// **No hand-built `LogEntry` invents its own elapsed time.**
///
/// # The defect this was written for
///
/// Almost every log line goes through `make_log`, which stamps the real elapsed time
/// from the compile's own clock. The worker's panic path cannot: it runs *outside*
/// `compile_target`, where that clock does not exist. So it built a `LogEntry` by hand
/// and wrote `elapsed_secs: 0.0` — reporting a panic forty seconds into a compile as
/// having happened at t=0.
///
/// **A timestamp is a claim.** `CLAUDE.md`: *"A log line describes what happened, not
/// what reads well."* A fabricated one is small, which is exactly why it survived
/// review on the day it was written and was found only by a later sweep.
///
/// # Why a source scan rather than a behavioural test
///
/// Reaching the panic path means panicking a real worker thread mid-compile, and the
/// value here is preventing the *next* hand-built entry from guessing — which is a
/// property of the source, not of a run.
#[test]
fn no_hand_built_log_entry_hardcodes_its_elapsed_time() {
    let src = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/worker.rs"),
    )
    .expect("worker.rs is readable");

    let offenders: Vec<(usize, String)> = src
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim();
            !t.starts_with("//")
                && t.starts_with("elapsed_secs:")
                // A literal is a guess; anything computed is a measurement.
                && t.trim_end_matches(',')
                    .trim_start_matches("elapsed_secs:")
                    .trim()
                    .parse::<f64>()
                    .is_ok()
        })
        .map(|(i, l)| (i + 1, l.trim().to_owned()))
        .collect();

    assert!(
        offenders.is_empty(),
        "a LogEntry states its elapsed time as a literal, which fabricates when the \
         event happened. Measure it \u{2014} take an `Instant` at the nearest enclosing \
         scope and use `elapsed()`:\n  {}",
        offenders
            .iter()
            .map(|(n, l)| format!("worker.rs:{n}: {l}"))
            .collect::<Vec<_>>()
            .join("\n  "),
    );

    // Non-vacuity: the scan reaches real `elapsed_secs` sites, so an empty result
    // means "none are literals", not "none were looked at".
    let seen = src
        .lines()
        .filter(|l| l.trim().starts_with("elapsed_secs:"))
        .count();
    assert!(
        seen >= 2,
        "only {seen} elapsed_secs site(s) found; the scan is not reading the file",
    );
}

/// **Two compiles of one test model log the same structure.**
///
/// # Why this exists: it replaces a guarantee that was only ever a coincidence
///
/// Until 2026-08-26, six tests each ran their own compile of `SingleInertia` purely to
/// inspect the log. That gave six independent samples — so a log that varied run to run
/// had six chances to be noticed. **Nothing claimed to check that.** It happened by
/// repetition, and the repetition cost 75.5 s of a 245 s suite.
///
/// Sharing one capture ([`compile_test_model_logs_shared`]) brings those six to ~13 s and
/// removes the coincidence. **This states the property instead**, which is strictly
/// better: an invariant that fails by name beats a guarantee nobody wrote down. It is
/// the same move `compile_test_model_uncached` records for the result cache — memoising
/// removed an accidental determinism check, so one test was written to keep it.
///
/// # What "the same structure" means, and what it deliberately excludes
///
/// The **bracket sequence and its nesting**: for every `StageStart`/`StageEnd`, the
/// canonical phase name and the depth. **Timings are excluded on purpose** — they
/// differ every run, and `every_bracket_is_timed_and_none_costs_less_than_its_contents`
/// is the test that checks them. Trace and stdout lines are excluded too: their
/// presence depends on what the compiler chose to say, which is not a structural claim.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn two_compiles_of_one_test_model_log_the_same_structure() {
    // Uncached on both sides: a memoised second capture would compare a value with
    // itself and pass while checking nothing.
    let shape = |logs: &[LogEntry]| -> Vec<(String, &'static str, u8)> {
        logs.iter()
            .filter(|e| matches!(e.level, LogLevel::StageStart | LogLevel::StageEnd))
            .map(|e| {
                let level = format!("{:?}", e.level);
                let name = bracket_phase_name(&e.message).unwrap_or("<unnamed>");
                (level, name, e.depth)
            })
            .collect()
    };

    let first = capture_compile_logs("SingleInertia");
    let second = capture_compile_logs("SingleInertia");

    // Non-vacuity: two empty logs are trivially equal.
    let shape_first = shape(&first);
    assert!(
        shape_first.len() >= 20,
        "only {} bracket entries; the capture is not exercising a real compile",
        shape_first.len(),
    );

    assert_eq!(
        shape_first,
        shape(&second),
        "two compiles of the same test model produced different log structures. The six \
         tests that read a SHARED capture are only sound while this holds \u{2014} each \
         of them now inspects one run rather than its own.",
    );
}

/// **The model's `experiment(Tolerance = …)` reaches the solver.**
///
/// # Why this exists: HRW was the one consumer that dropped it
///
/// Found 2026-09-24 while opening the specimen ladder's rung 1. `SingleInertia`'s
/// `phi` carries a constant 9.8e-9 offset, and the natural way to check where it
/// comes from is to tighten the tolerance and watch it shrink. HRW returned
/// **byte-identical** results at 1e-6, 1e-9 and 1e-12 — same first step, same 34
/// steps, same error — because `WorkerState::simulate` built its `SimOptions` as
/// `{ t_end, ..Default::default() }` and never read the annotation, although
/// `rumoca-compile` extracts it and three other in-tree consumers use it.
///
/// **This test would have passed trivially before the fix and now would not**, which
/// is the property worth having: it fails if the wiring is ever dropped again.
///
/// It asserts a *ratio*, not absolute numbers. The offset's magnitude tracks the
/// first step size — empirically `err ≈ h0²` across four tolerances spanning eight
/// orders of magnitude — but the startup step is the solver's business, so pinning a
/// value here would break on a solver bump for no reason. A hundredfold improvement
/// over three decades of tolerance is a wide margin around a strong effect.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn an_authored_tolerance_reaches_the_solver() {
    let base = std::fs::read_to_string(Path::new(crate::manifest_path!(
        "test-models",
        "SingleInertia.mo"
    )))
    .expect("read SingleInertia");
    // `SingleInertia` deliberately carries no experiment annotation, so each variant
    // below differs from the others in exactly one number.
    assert!(
        !base.contains("Tolerance"),
        "this test builds the annotation itself; SingleInertia must not already declare one"
    );

    let dir = std::env::temp_dir().join(format!("hrw-tolerance-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");

    let error_at_t_end = |tolerance: &str| -> f64 {
        let src = base.replace(
            "end SingleInertia;",
            &format!(
                "  annotation(experiment(StartTime = 0, StopTime = 1, Tolerance = {tolerance}));\n\
                 end SingleInertia;"
            ),
        );
        // A folder per variant: a folder is one compile unit (`register_file`),
        // and two `SingleInertia` classes in one unit are a duplicate.
        let variant = dir.join(tolerance);
        std::fs::create_dir_all(&variant).expect("create variant dir");
        let path = variant.join("SingleInertia.mo");
        std::fs::write(&path, src).expect("write variant");
        let sim = crate::worker::simulate_file(&path, "SingleInertia", 1.0, vec![])
            .expect("simulate variant");
        let phi = sim
            .names
            .iter()
            .position(|n| n == "phi")
            .expect("phi is a state of SingleInertia");
        let last = sim.times.len() - 1;
        let t = sim.times[last];
        // Exact solution: tau = J = 1, so w = t and phi = t^2/2.
        (sim.data[phi][last] - t * t / 2.0).abs()
    };

    let loose = error_at_t_end("1e-6");
    let tight = error_at_t_end("1e-9");
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        loose > 0.0 && tight > 0.0,
        "both runs should carry a measurable truncation error (loose {loose:e}, tight {tight:e})"
    );
    assert!(
        tight * 100.0 < loose,
        "tightening Tolerance from 1e-6 to 1e-9 must improve accuracy by at least 100x, \
         but the error went {loose:e} -> {tight:e}. Equal values mean the annotation is \
         being ignored again \u{2014} see WorkerState::simulate's SimOptions."
    );
}

/// **The tolerance precedence: chosen beats annotated beats default.**
///
/// # Why each arm is asserted separately
///
/// Three sources that agree most of the time is the hazard here — a run taking the wrong one
/// looks exactly like a run taking the right one, which is what left Doug unable to tell on
/// 2026-09-25 which tolerance produced the trajectory in front of him. A single mixed case would
/// pass on any one arm working.
#[test]
fn a_chosen_tolerance_beats_the_annotation_which_beats_the_default() {
    use crate::worker::{ToleranceSource, resolve_tolerance};

    // Nothing supplied: the solver's own number, and it says so.
    assert_eq!(
        resolve_tolerance(None, None, 1e-6),
        (1e-6, ToleranceSource::SolverDefault)
    );
    // The model declares one and HRW overrides nothing.
    assert_eq!(
        resolve_tolerance(None, Some(1e-9), 1e-6),
        (1e-9, ToleranceSource::Annotation)
    );
    // HRW's control wins, which is how Rumoca's own --rtol/--atol behave.
    assert_eq!(
        resolve_tolerance(Some(1e-12), Some(1e-9), 1e-6),
        (1e-12, ToleranceSource::Chosen)
    );
    // And it wins over the default too, on a model declaring nothing.
    assert_eq!(
        resolve_tolerance(Some(1e-12), None, 1e-6),
        (1e-12, ToleranceSource::Chosen)
    );
}

/// **A tolerance that would poison the solver is ignored, and the next source applies.**
///
/// Zero, negative and non-finite values all reach the error controller as a division or a
/// comparison that never succeeds. *"The number I chose did nothing"* is a recoverable failure;
/// a silent non-convergence blamed on the model is not.
#[test]
fn an_unusable_tolerance_falls_through_instead_of_reaching_the_solver() {
    use crate::worker::{ToleranceSource, resolve_tolerance};

    for bad in [0.0, -1e-6, f64::NAN, f64::INFINITY] {
        assert_eq!(
            resolve_tolerance(Some(bad), Some(1e-9), 1e-6),
            (1e-9, ToleranceSource::Annotation),
            "a chosen {bad} must fall through to the annotation",
        );
        assert_eq!(
            resolve_tolerance(None, Some(bad), 1e-6),
            (1e-6, ToleranceSource::SolverDefault),
            "an annotated {bad} must fall through to the default",
        );
    }
}

/// **Every source describes itself differently**, or the log cannot disambiguate them.
///
/// The whole point of returning a source is that the log names it; three sources sharing a phrase
/// would be the provenance gap this was built to close, wearing a label.
#[test]
fn each_tolerance_source_has_its_own_words() {
    use crate::worker::ToleranceSource;

    let all = [
        ToleranceSource::Chosen,
        ToleranceSource::Annotation,
        ToleranceSource::SolverDefault,
    ];
    let mut seen: Vec<&str> = all.iter().map(|s| s.describe()).collect();
    seen.sort_unstable();
    let before = seen.len();
    seen.dedup();
    assert_eq!(
        before,
        seen.len(),
        "two tolerance sources describe themselves alike"
    );
    assert!(
        all.iter().all(|s| !s.describe().is_empty()),
        "a source with no words leaves the log saying only a number",
    );
}

// -- Every tab observes the run that simulates ---------------------------------
//
// The workspace `CLAUDE.md` rule (2026-11-26): every tab names the Rumoca call it
// observes (`bridge::phase_source`), and a test proves that call is on the path that
// produces the simulation. The tests below are those proofs for the tabs whose proof
// is not elsewhere. Simplify through Solve lowering are proven in
// `preparation`-facing tests.

/// **A parse failure logs a Parse bracket and no other, and leaves none open.**
///
/// Until 2026-11-27 the Resolve bracket opened unconditionally and only the
/// arm that resolves closed it, so `UnclosedModel`'s log carried a `Resolve`
/// start with no end — a phase announced that never ran. `failure-parse.md`
/// says "no bracket for any later phase", which is now what happens.
#[test]
fn a_parse_failure_logs_only_the_parse_bracket() {
    let logs = std::sync::Mutex::new(Vec::new());
    let mut w = WorkerState::new();
    let path = PathBuf::from(format!(
        "{}/test-models/UnclosedModel.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    let _ = w.compile(&path, &|msg: FromWorker| {
        if let FromWorker::Log(entry) = msg {
            logs.lock().unwrap().push(entry);
        }
    });
    let logs = logs.into_inner().unwrap();
    let starts: Vec<&str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart))
        .map(|e| e.message.as_str())
        .collect();
    let ends = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageEnd))
        .count();
    assert_eq!(starts, vec!["Parse"], "only Parse ran: {starts:?}");
    assert_eq!(ends, starts.len(), "a bracket was left open: {starts:?}");
}

/// **A resolve failure closes its bracket as failed, and opens no solve lowering.**
///
/// `failure-resolve.md` Station 4 states this sequence; this is what holds it.
#[test]
fn a_resolve_failure_logs_its_bracket_as_failed() {
    let logs = std::sync::Mutex::new(Vec::new());
    let mut w = WorkerState::new();
    let path = PathBuf::from(format!(
        "{}/test-models/UndefinedRef.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    let _ = w.compile(&path, &|msg: FromWorker| {
        if let FromWorker::Log(entry) = msg {
            logs.lock().unwrap().push(entry);
        }
    });
    let logs = logs.into_inner().unwrap();
    let starts: Vec<&str> = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageStart))
        .map(|e| e.message.as_str())
        .collect();
    assert!(
        logs.iter().any(|e| matches!(e.level, LogLevel::StageEnd)
            && e.message.starts_with("Resolve")
            && e.message.ends_with("\u{2014} failed")),
        "Resolve's bracket must close marked failed",
    );
    assert!(
        !starts.contains(&"Rumoca solve lowering"),
        "no DAE, so no preparation: {starts:?}"
    );
    for reading in ["Rumoca compile", "Instantiate", "Flatten", "Simplify"] {
        assert!(
            starts.iter().any(|s| s.starts_with(reading)),
            "the lab says HRW still reads `{reading}` out of the compile's result: {starts:?}",
        );
    }
    assert_eq!(
        starts.first(),
        Some(&"Parse"),
        "the log begins with Parse: {starts:?}"
    );
    let ends = logs
        .iter()
        .filter(|e| matches!(e.level, LogLevel::StageEnd))
        .count();
    assert_eq!(ends, starts.len(), "a bracket was left open: {starts:?}");
}

/// A worker with no libraries, and `HarmonicOscillator`, which needs none.
fn library_free_compile() -> (WorkerState, FromWorker) {
    let mut w = WorkerState::new();
    let path = PathBuf::from(format!(
        "{}/test-models/HarmonicOscillator.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    let result = w.compile(&path, &|_: FromWorker| {});
    (w, result)
}

/// **A warning Rumoca prints while preparing the simulation reaches HRW's log.**
///
/// Solve lowering prints ES017 to stderr when it does not honour a
/// `StateSelect.prefer` (new in 0.11.0). The compile captures stderr, but until
/// 2026-11-28 nothing drained the capture after the preparation, so the warning
/// was dropped with it — the Log showed a run that had said nothing.
///
/// The model is upstream's own (`suite_core/state_select_priorities.rs`,
/// `a_preference_whose_prolongation_is_not_differentiable_is_withheld`): `y`
/// depends on an `Integer`, so its derivative does not exist and `prefer`
/// cannot be honoured.
///
/// **Why the check runs in a child process.** The test harness intercepts
/// `eprintln!` in-process, so under an ordinary `cargo test` the warning never
/// reaches file descriptor 2, which is what `OutputCapture` reads — the check
/// would fail for a reason that is not true of the app. `--nocapture` turns the
/// interception off, and it can only be set for a whole run, so this test re-runs
/// its own binary with it on and the real check, which is ignored on its own
/// so that nothing runs it under the harness's interception.
#[test]
fn a_preparation_warning_reaches_the_log() {
    let inner = "worker::tests::a_preparation_warning_reaches_the_log_inner";
    let output = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([
            inner,
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(PREPARATION_WARNING_CHILD, "1")
        .output()
        .expect("run the test binary");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // A child that skipped its check would pass; that must not count.
    assert!(
        !stdout.contains("not checking"),
        "the child did not run its check:\n{stdout}"
    );
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "the inner check did not pass:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Set by [`a_preparation_warning_reaches_the_log`] in the child it starts.
const PREPARATION_WARNING_CHILD: &str = "HRW_PREPARATION_WARNING_CHILD";

/// The real check, meaningful only in the `--nocapture` child.
///
/// **A plain `--ignored` run must not fail it** (2026-11-28): the rebase
/// procedure's step 10 runs every ignored test, and under the harness's
/// interception this check fails for a reason that is not true of the app. So
/// outside the child it says why it is not checking, and returns. Its outer test
/// is what enforces it, and that one runs in every gate.
#[test]
#[ignore = "run only by a_preparation_warning_reaches_the_log, in a --nocapture child"]
fn a_preparation_warning_reaches_the_log_inner() {
    if std::env::var_os(PREPARATION_WARNING_CHILD).is_none() {
        println!(
            "not checking: this runs in a_preparation_warning_reaches_the_log's \
             --nocapture child, which that test starts and checks"
        );
        return;
    }
    let dir = std::env::temp_dir().join(format!("hrw-es017-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp dir");
    let path = dir.join("Withheld.mo");
    std::fs::write(
        &path,
        "model Withheld
  Real x(start = 1, fixed = true);
  Real y(stateSelect = StateSelect.prefer);
  Integer k;
equation
  der(x) = -x;
  k = integer(3*x);
  y = x + k;
end Withheld;
",
    )
    .expect("write the model");
    let logs = std::sync::Mutex::new(Vec::new());
    let mut w = WorkerState::new();
    let _ = w.compile(&path, &|msg: FromWorker| {
        if let FromWorker::Log(entry) = msg {
            logs.lock().unwrap().push(entry);
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    let logs = logs.into_inner().unwrap();
    let code = rumoca_phase_structural::diagnostic_codes::ES017_WITHHELD_STATE_PREFERENCE;
    assert!(
        logs.iter().any(|e| e.message.contains(code)),
        "no log entry carries {code}: {:?}",
        logs.iter().map(|e| e.message.as_str()).collect::<Vec<_>>()
    );
}

/// Compile a library-free test model and return its stages.
fn library_free_stages(model: &str) -> StageBundle {
    let mut w = WorkerState::new();
    let path = PathBuf::from(format!(
        "{}/test-models/{model}.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    match w.compile(&path, &|_: FromWorker| {}) {
        FromWorker::Compiled { stages, .. } => stages,
        _ => panic!("{model} did not compile"),
    }
}

/// **The Structural tab shows the tearing the run iterates on, beside the one the
/// structural phase proposed** (2026-11-28).
///
/// `ProportionalLoop`'s structural plan tears `command` and solves `error` from
/// `command = controllerGain*error` — dividing by a parameter with no proof it is
/// nonzero — so solve lowering re-tears it and iterates on `error`. Until this
/// date the tab showed only the first plan.
///
/// The run's side is checked against the Solve lowering stage's own plan, so
/// the test reaches the real run rather than agreeing with itself: the tear
/// variable must be the name of the `Y` slot the plan tears.
#[test]
fn the_structural_tab_shows_the_runs_tearing_beside_the_structural_one() {
    let stages = library_free_stages("ProportionalLoop");
    let structural = stages.structural.value.expect("a Structural value");
    let block = &structural["blocks"][0];
    assert_eq!(
        block["tearing"]["tear_vars"],
        serde_json::json!(["command"])
    );
    let run = &block["run_tearing"];
    assert_eq!(run["tear_vars"], serde_json::json!(["error"]), "{run}");
    assert_eq!(run["same_as_structural"], false, "{run}");
    let note = run["note"].as_str().unwrap_or_default();
    assert!(note.contains("changed this block's tearing"), "{note}");
    assert!(
        note.contains("does not contain f_x[1] solving error"),
        "{note}"
    );

    // The real run's plan, from the Solve lowering stage.
    let lowering = stages.solve_lowering.value.expect("a Solve lowering value");
    let plan_tear = lowering["continuous"]["algebraic_projection_plan"]["blocks"][0]["Explicit"]
        ["tearing"]["tear_y_indices"][0]
        .as_u64()
        .expect("the run's plan tears one slot");
    let bindings = lowering["layout"]["bindings"]
        .as_object()
        .expect("bindings");
    let slot_name = bindings
        .iter()
        .find(|(_, slot)| slot["Y"]["index"].as_u64() == Some(plan_tear))
        .map(|(name, _)| name.as_str());
    assert_eq!(
        slot_name,
        Some("error"),
        "the run's plan tears Y[{plan_tear}]"
    );
}

/// And where the run keeps the structural plan, the tab says the two agree.
#[test]
fn a_block_the_run_keeps_reads_as_the_same_tearing() {
    let stages = library_free_stages("TwoLoops");
    let structural = stages.structural.value.expect("a Structural value");
    let coupled: Vec<&serde_json::Value> = structural["blocks"]
        .as_array()
        .expect("blocks")
        .iter()
        .filter(|block| block["kind"] == "coupled")
        .collect();
    assert!(!coupled.is_empty(), "TwoLoops has coupled blocks");
    for block in coupled {
        assert_eq!(
            block["run_tearing"]["same_as_structural"], true,
            "{}",
            block["run_tearing"]
        );
    }
}

/// **The Parse tab is the session's own parse — the AST the compile reads.**
///
/// Until 2026-11-27 HRW parsed the file a second time itself, which differs from
/// the session's whenever the session expands an extension construct first.
#[test]
fn the_parse_tab_is_the_sessions_own_parse() {
    let (w, result) = library_free_compile();
    let FromWorker::Compiled { stages, .. } = result else {
        panic!("expected Compiled");
    };
    let uri = w
        .last_file_uri
        .clone()
        .expect("a test model was registered");
    let session_ast = w
        .session
        .get_document(&uri)
        .and_then(|doc| doc.parsed())
        .map(|ast| serde_json::to_value(ast).expect("an AST serializes"));
    assert!(session_ast.is_some(), "the session holds no parse of {uri}");
    assert_eq!(
        stages.parse.value, session_ast,
        "the Parse tab is not the session's parse of the document"
    );
}

/// **The Resolve tab's tree is the one the compile resolves against.**
///
/// The tab reads `strict_compile_resolved()`; this proves the compile does not
/// build a different tree, by observing that the session's cached tree is the
/// same object before and after a compile of the same model.
#[test]
fn the_resolve_tab_reads_the_tree_the_compile_uses() {
    let (mut w, _) = library_free_compile();
    let tree_address = |w: &mut WorkerState| {
        let (strict, _) = w.session.strict_compile_resolved().expect("resolves");
        std::ptr::from_ref(strict.tree()) as usize
    };
    let before = tree_address(&mut w);
    let _ = w
        .session
        .compile_model_strict_reachable_uncached_with_recovery("HarmonicOscillator");
    let after = tree_address(&mut w);
    assert_eq!(
        before, after,
        "the compile built a resolved tree of its own, so the Resolve tab's tree is \
         not the one it compiled from",
    );
}

/// **A Resolve failure reports the strict run's diagnostics, the ones the compile
/// itself resolved with** (2026-11-28).
///
/// The success path reads `strict_compile_resolved()`. Until this date the failure
/// path reported `compile_model_diagnostics()` instead, a separate query in
/// `SemanticDiagnosticsMode::Standard` that no compile or simulation makes. The
/// check reaches the real call: the payload must equal what
/// `strict_compile_resolved()` returns on the same session, rendered the same way.
#[test]
fn a_resolve_failure_reports_the_strict_runs_diagnostics() {
    let mut w = WorkerState::new();
    let path = PathBuf::from(format!(
        "{}/test-models/UndefinedRef.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    let source = std::fs::read_to_string(&path).expect("test model");
    let FromWorker::Compiled { stages, .. } = w.compile(&path, &|_: FromWorker| {}) else {
        panic!("expected Compiled");
    };
    let value = stages.resolve.value.as_ref().expect("a structured payload");
    let uri: String = w
        .session
        .document_uris()
        .into_iter()
        .find(|u| u.ends_with("UndefinedRef.mo"))
        .expect("the test model is loaded")
        .to_owned();
    let (strict, diags) = w.session.strict_compile_resolved().expect("recovers");
    let expected = super::model_diagnostics_to_json(
        &diags.iter().cloned().collect::<Vec<_>>(),
        Some(&strict.tree().source_map),
        &source,
        &uri,
        &w.last_sibling_uris,
    );
    assert_eq!(
        value["error"]["diagnostics"], expected,
        "the Resolve tab's diagnostics are not the strict run's",
    );
    // **And the tree the strict run recovered, beside them** (Doug, 2026-11-28),
    // still a failure: the compile stops at Resolve, so the tab must not read as a flag.
    let mut recovered = super::extract_class(strict.tree(), "UndefinedRef")
        .value
        .expect("the strict run recovered the class");
    recovered
        .as_object_mut()
        .expect("a class")
        .insert("error".to_owned(), value["error"].clone());
    assert_eq!(
        *value, recovered,
        "the Resolve tab must show the strict run's recovered class beside the error",
    );
    assert!(
        crate::error_blocks::has_content_beside_the_error(&stages.resolve),
        "the pane must draw the tree, not the error alone",
    );
    assert_eq!(
        stages.resolve.outcome,
        super::Outcome::Failed,
        "a Resolve the compile stops at is a failure, not a flag",
    );
    let errors = value["error"]["diagnostics"]["errors"]
        .as_array()
        .expect("errors array");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("missingGain")),
        "{}",
        errors[0]["message"],
    );
    assert_eq!(errors[0]["labels"][0]["location"]["line"], 9);
    assert_eq!(
        value["error"]["diagnostics_from"], "Session::strict_compile_resolved",
        "the payload names the call its diagnostics came from",
    );
}

/// **Run integrates the preparation the tabs show, and that preparation started
/// from the DAE tab's system.**
///
/// Two links in one chain: the DAE tab's counts are the shape Simplify's first
/// transform received (so the DAE tab is the preparation's input), and a Run right
/// after the compile integrates the runtime that preparation produced, says so, and
/// integrates exactly the states Index reduction names.
#[test]
fn the_run_integrates_the_preparation_the_tabs_show() {
    let (mut w, result) = library_free_compile();
    let FromWorker::Compiled { stages, dae, .. } = result else {
        panic!("expected Compiled");
    };
    let dae = dae.expect("a DAE");
    let counts = crate::dae_counts::DaeCounts::of(&dae);
    let simplify = stages.simplify.value.as_ref().expect("Simplify publishes");
    let first = &simplify["transforms"][0]["before"];
    assert_eq!(
        (
            first["states"].as_u64(),
            first["algebraics"].as_u64(),
            first["continuous_equations"].as_u64()
        ),
        (
            Some(counts.states as u64),
            Some(counts.algebraics as u64),
            Some(counts.continuous_equations as u64)
        ),
        "Simplify's first transform did not receive the DAE tab's system: {first}",
    );

    let logs = std::sync::Mutex::new(Vec::new());
    let path = PathBuf::from(format!(
        "{}/test-models/HarmonicOscillator.mo",
        env!("CARGO_MANIFEST_DIR")
    ));
    let sim = w
        .simulate(
            CompileTarget::File(&path, None),
            "HarmonicOscillator",
            1.0,
            None,
            &|msg: FromWorker| {
                if let FromWorker::Log(entry) = msg {
                    logs.lock().unwrap().push(entry.message);
                }
            },
        )
        .expect("simulates");
    assert!(
        logs.lock()
            .unwrap()
            .iter()
            .any(|m| m == "integrating the prepared runtime the stage tabs show"),
        "a Run right after the compile must integrate the compile's preparation",
    );
    let integrated = stages.index_reduction.value.as_ref().unwrap()["integrated"]
        .as_array()
        .map_or(0, Vec::len);
    assert_eq!(
        sim.n_states, integrated,
        "the run integrated a different number of states from the ones Index \
         reduction names",
    );
}

/// **The compile's capture keeps steps for the Source analysis and no other.**
///
/// Every step trace snapshots the algorithm's state, and index reduction analyses
/// each candidate it tries: keeping all of them took one MSL transformer from 0.8 GB
/// to 3.2 GB and another past 10 GB, the memory that took VS Code down on
/// 2026-11-28. The Structural tab's animations read only the Source analysis's
/// steps, so `preparation::observe` keeps only those. This runs `observe` itself on
/// a high-index test model, so it checks the capture the compile really opens.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn the_compile_keeps_steps_only_for_the_source_analysis() {
    use rumoca_phase_structural::preparation_trace::{AnalysisContext, PreparationEvent};
    let FromWorker::Compiled { dae, .. } =
        crate::worker::test_msl::compile_test_model_shared("CartesianPendulum")
    else {
        panic!("expected Compiled");
    };
    let prep =
        super::preparation::observe(&dae.expect("a DAE"), &rumoca_sim::SimOptions::default());
    let mut others = 0;
    for event in &prep.structural {
        if let PreparationEvent::StructuralAnalysis { context, trace, .. } = event {
            if *context == AnalysisContext::Source {
                assert!(
                    trace.as_ref().is_some_and(|t| !t.records.is_empty()),
                    "the Source analysis lost the steps the Structural tab animates",
                );
            } else {
                others += 1;
                assert!(trace.is_none(), "{context:?} kept steps no tab reads");
            }
        }
    }
    assert!(
        others > 0,
        "a high-index model runs analyses beyond Source, or this checks nothing"
    );
}

/// **No tab is built from a phase HRW runs itself.**
///
/// Every call from HRW's production code into a Rumoca phase or `rumoca-sim`, and
/// every session compile, is on this roster with the reason it is allowed. The
/// defect this guards is the one the workspace `CLAUDE.md` rule was written after:
/// HRW calling a phase on an input the simulation never sees and showing the
/// result as the compilation — which had no checklist, so it crept in for weeks.
/// A new call fails here by name; add it only with a reason that is about the run
/// that simulates.
#[test]
fn no_tab_is_built_from_a_phase_hrw_runs_itself() {
    const ROSTER: &[(&str, &str, &str)] = &[
        (
            "src/worker.rs",
            ".compile_model_strict_reachable_uncached_with_recovery(",
            "the compile every Parse..DAE tab reads; Run's compile",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_flatten::connections::trace::start_capture(",
            "captures the compile's own connection frames",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_flatten::connections::trace::take_capture(",
            "captures the compile's own connection frames",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_dae::trace::start_capture(",
            "captures the compile's own DAE construction steps",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_dae::trace::take_capture(",
            "captures the compile's own DAE construction steps",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::simulate_prepared_runtime_watched(",
            "the run itself",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::simulate_with_diagnostics(",
            "the NaN-trace retry after a failed run, logged as a re-run",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_parse::format_parse_error(",
            "renders the session's own parse errors as parse_to_ast does; parses nothing",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::nan_trace::nan_trace_enabled(",
            "the NaN-trace retry",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::nan_trace::set_nan_trace(",
            "the NaN-trace retry",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::nan_trace::error_suggests_nonfinite(",
            "the NaN-trace retry",
        ),
        (
            "src/worker/preparation.rs",
            "rumoca_sim::prepare_runtime_observed(",
            "the one preparation Simplify..Solve lowering read and Run integrates",
        ),
        (
            "src/worker/preparation.rs",
            "rumoca_phase_structural::build_incidence(",
            "a projection of the prepared system, inside that preparation's observer",
        ),
        (
            "src/worker/preparation.rs",
            "rumoca_phase_structural::preparation_trace::capture_incidence(",
            "records that projection in the form Structural's captured analyses carry, so \
             one writer serves both; it formats, it runs no phase",
        ),
        (
            "src/worker/preparation.rs",
            "rumoca_phase_structural::collect_same_instant_reads(",
            "not a phase: a query that walks one finished expression and lists the variables \
             it reads, on the prepared system inside that preparation's observer",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_structural::collect_same_instant_reads(",
            "not a phase: the same query, on the DAE the Events tab already reads",
        ),
        (
            "src/cosim.rs",
            "rumoca_sim::scheduled_sim::run_hosted(",
            "a scenario's co-simulation: the very loop rumoca sim -c runs, with HRW as host; \
             the Simulation tab draws its passes. It prepares through `prepare`, the call the \
             scenario's stages 7-12 observe",
        ),
        (
            "src/worker.rs",
            "rumoca_sim::scheduled_sim::prepare(",
            "a scenario's compile: the scheduled run's own model and options, from the \
             function `scheduled_sim::run` calls before its loop; stages 7-12 then observe \
             them through prepare_runtime_observed (`compile_scenario`)",
        ),
        (
            "src/fidelity.rs",
            "rumoca_sim::prepare_runtime_observed(",
            "F2's oracle: the same call, on the same DAE",
        ),
        (
            "src/fidelity.rs",
            "rumoca_phase_structural::build_incidence(",
            "F2's oracle, on the prepared system",
        ),
        (
            "src/survey.rs",
            "rumoca_sim::prepare_runtime_observed(",
            "the MSL survey's structural columns: the same call, on the compiled DAE; \
             no tab reads it",
        ),
        (
            "src/worker.rs",
            "session.strict_compile_resolved(",
            "the Resolve tab: the strict-recovery resolve the compile itself uses, and on \
             a failure its diagnostics",
        ),
        (
            "src/diagnostics.rs",
            "session.flatten(",
            "not a Session: `Option::flatten` on a local named `session`",
        ),
        (
            "src/worker.rs",
            "session.revision(",
            "not a phase: the session's revision counter, read around registration's own \
             `update_document` calls to see whether Rumoca parsed (Parse's Summary)",
        ),
        (
            "src/worker.rs",
            "rumoca_phase_parse::parse_trace::capture(",
            "not a phase: a capture scope around registration's own `update_document`, \
             recording the session's parse as it runs (the token and derivation diagrams)",
        ),
    ];
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<(String, String)> = Vec::new();
    let mut stack = vec![root.join("src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("src is readable").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !name.ends_with(".rs")
                || name.starts_with("tests")
                || name.starts_with("test_")
                || name.ends_with("_tests.rs")
            {
                continue;
            }
            let rel = path
                .strip_prefix(&root)
                .expect("under the crate")
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path).expect("readable");
            for line in production_lines(&text) {
                for call in phase_calls(line) {
                    if !found.iter().any(|(f, c)| *f == rel && *c == call) {
                        found.push((rel.clone(), call));
                    }
                }
            }
        }
    }
    let unlisted: Vec<_> = found
        .iter()
        .filter(|(f, c)| !ROSTER.iter().any(|(rf, rc, _)| rf == f && rc == c))
        .collect();
    assert!(
        unlisted.is_empty(),
        "HRW calls a Rumoca phase that is not on the roster. If a tab reads its result, \
         it is reading a run the simulation does not make: {unlisted:#?}",
    );
    let stale: Vec<_> = ROSTER
        .iter()
        .filter(|(rf, rc, _)| !found.iter().any(|(f, c)| f == rf && c == rc))
        .collect();
    assert!(
        stale.is_empty(),
        "roster entries no call matches: {stale:#?}"
    );
}

/// Every call in `line` into a Rumoca phase crate or `rumoca-sim`
/// (`rumoca_phase_x::path::f(`, `rumoca_sim::f(`), every uncached session
/// compile (`.compile_model_…_uncached…(`), and every other **session query**
/// (`session.f(`), spelled as written up to the `(`. A path not followed by `(`
/// is a type or an import, not a call, and is skipped.
///
/// **Session queries were invisible until 2026-11-28.** The Resolve failure path
/// asked `session.compile_model_diagnostics`, a `Standard`-mode query no compile
/// makes, and `session.resolved_cached`, and this scan saw neither. A session
/// method that only manages documents is exempt, by name, in
/// [`SESSION_BOOKKEEPING`]: it runs no phase whose result a tab could show.
fn phase_calls(line: &str) -> Vec<String> {
    let mut calls = Vec::new();
    for prefix in [
        "rumoca_phase_",
        "rumoca_sim::",
        ".compile_model_",
        "session.",
    ] {
        let mut from = 0;
        while let Some(offset) = line[from..].find(prefix) {
            let start = from + offset;
            let rest = &line[start..];
            // The `.` in `session.` is the prefix's own, so the name starts after it.
            let skip = if prefix == "session." {
                prefix.len()
            } else {
                1
            };
            let len = rest
                .char_indices()
                .find(|(i, c)| *i >= skip && !(c.is_ascii_alphanumeric() || *c == '_' || *c == ':'))
                .map_or(rest.len(), |(i, _)| i);
            let path = &rest[..len];
            let is_call = rest[len..].starts_with('(');
            let is_uncached_compile = prefix != ".compile_model_" || path.contains("_uncached");
            // A type's constructor (`SimOptions::default`) runs no phase, and the
            // two label functions only render a name Rumoca's own way.
            let is_type_path = path
                .split("::")
                .any(|segment| segment.starts_with(|c: char| c.is_ascii_uppercase()));
            let is_label = path.ends_with("::equation_label") || path.ends_with("::unknown_label");
            // `session.` scans what the other prefixes do not: an uncached compile
            // is the `.compile_model_` prefix's, and bookkeeping runs no phase. A
            // *cached* compile or a diagnostics query (`compile_model_diagnostics`)
            // is a query, and is caught here. The match must start a word, so
            // `self.session.f(` counts and `my_session.f(` does not.
            let is_session_query = prefix != "session." || {
                let method = &path["session.".len()..];
                let starts_word = start == 0
                    || !line[..start]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                starts_word
                    && !(method.starts_with("compile_model_") && method.contains("_uncached"))
                    && !SESSION_BOOKKEEPING.contains(&method)
            };
            if is_call
                && is_uncached_compile
                && is_session_query
                && !is_type_path
                && !is_label
                && !path.ends_with("::")
            {
                calls.push(format!("{path}("));
            }
            from = start + len.max(1);
        }
    }
    calls
}

/// Session methods that manage the loaded documents and run no phase, so a tab
/// cannot be showing their result. Anything else HRW asks a `Session` is a
/// query, and goes on [`no_tab_is_built_from_a_phase_hrw_runs_itself`]'s roster.
const SESSION_BOOKKEEPING: &[&str] = &[
    "qualify_model_name",
    "document_uris",
    "update_document",
    "remove_document",
    "get_document",
    "document_source_text",
    "replace_parsed_source_set",
];

/// The lines of `text` that are production code: comment lines and every
/// `#[cfg(test)] mod … { … }` block are dropped.
fn production_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    let mut skip_depth: Option<i32> = None;
    while let Some(line) = lines.next() {
        if let Some(depth) = skip_depth.as_mut() {
            *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if *depth <= 0 {
                skip_depth = None;
            }
            continue;
        }
        let trimmed = line.trim_start();
        // A test module, whatever its visibility: `compile_report.rs` declares
        // `pub(crate) mod tests`, which read as production code until 2026-12-24.
        let is_module = |line: &str| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub(crate) ").unwrap_or(line);
            let line = line.strip_prefix("pub ").unwrap_or(line);
            line.starts_with("mod ")
        };
        if trimmed.starts_with("#[cfg(test)]")
            && let Some(next) = lines.peek()
            && is_module(next)
            && next.trim_end().ends_with('{')
        {
            let next = lines.next().unwrap_or_default();
            skip_depth = Some(next.matches('{').count() as i32 - next.matches('}').count() as i32);
            continue;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        out.push(line);
    }
    out
}

/// **Find variable's source matches come from the real compile's name resolution.**
///
/// The records are captured around the same call every Parse..DAE tab reads
/// (`rumoca_core::reference_trace`), filtered to the test model's file by the id the
/// session gave it. Checked against `Drivetrain.mo` as written: `R.v` is never
/// spelled there, so every match is via its component `R` (the declaration on line
/// 12, and the `R` of `connect(src.p, R.p)` and `connect(R.n, L.p)`); `R.p.v` adds
/// the connector `R.p` itself. And `HarmonicOscillator`'s `x` is found exactly, at
/// its declaration and in both equations.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "compile-heavy; run with --features slow-tests"
)]
fn source_mentions_come_from_the_real_compile() {
    fn lines_of(name: &str, find: &str) -> Vec<(u32, String, Option<String>)> {
        let FromWorker::Compiled {
            resolved_references,
            ..
        } = compile_test_model_shared(name)
        else {
            panic!("expected Compiled");
        };
        let path = format!("{}/test-models/{name}.mo", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).unwrap();
        let refs = crate::source_mentions::SourceReferences::new(
            &resolved_references,
            rumoca_core::source_id_for_name(&path),
        );
        let mentions = refs.mentions_of(find);
        crate::source_mentions::place(&text, &mentions)
            .into_iter()
            .zip(&mentions)
            .map(|(p, m)| (p.line, text[m.start..m.end].to_owned(), p.via))
            .collect()
    }
    let via = |c: &str| Some(c.to_owned());
    assert_eq!(
        lines_of("Drivetrain", "R.v"),
        vec![
            (12, "R".to_owned(), via("R")),
            (30, "R".to_owned(), via("R")),
            (31, "R".to_owned(), via("R")),
        ]
    );
    assert_eq!(
        lines_of("Drivetrain", "R.p.v"),
        vec![
            (12, "R".to_owned(), via("R")),
            (30, "R.p".to_owned(), via("R.p")),
            (31, "R".to_owned(), via("R")),
        ]
    );
    // A modifier's name is the member it sets: `R` in `Resistor R(R = 0.5)` is
    // `R.R`, found exactly, beside the declared `R` it belongs to.
    assert_eq!(
        lines_of("Drivetrain", "R.R"),
        vec![
            (12, "R".to_owned(), via("R")),
            (12, "R".to_owned(), None),
            (30, "R".to_owned(), via("R")),
            (31, "R".to_owned(), via("R")),
        ]
    );
    // The leading part of a reference in an equation names its component:
    // `load` in `when load.w > maxSpeed` holds `load.phi` too.
    let phi = lines_of("GearWithBrake", "load.phi");
    let lines: Vec<u32> = phi.iter().map(|(l, _, _)| *l).collect();
    assert_eq!(lines, vec![33, 47, 50, 54, 57, 59, 65], "{phi:?}");
    assert!(
        phi.iter()
            .all(|(_, text, via)| text == "load" && via.as_deref() == Some("load")),
        "{phi:?}"
    );
    let x: Vec<(u32, String, Option<String>)> = lines_of("HarmonicOscillator", "x");
    assert!(
        x.iter().all(|(_, text, via)| text == "x" && via.is_none()),
        "x is named exactly wherever it is found: {x:?}"
    );
    assert_eq!(x.len(), 3, "declared once, used in both equations: {x:?}");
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
fn stage_kind_from_slug_round_trips() {
    for kind in StageKind::ALL {
        let slug = kind.slug();
        assert_eq!(StageKind::from_slug(slug), Some(*kind));
    }
}

/// **A rewritten equation's label names the row the Structural pane shows it at.** The
/// Simplify view labels a rewrite `f_x[k]` from the row Rumoca recorded
/// (`RewrittenEquation::row`), and the Structural pane's row `k` must hold the same
/// equation, as rewritten.
///
/// **And why no test model shows a row that differs from its owner (2026-12-17).** Rumoca
/// 0.11.0 builds the residual equations before the families (an array equation such as
/// `der(z) = -z` is a family too), so every residual's row equals its owner ordinal, and
/// only residuals are rendered as rewritten. This model has a `for` family and an array
/// equation written *before* the aliases, and the families still come last. If the
/// second assertion fails, Rumoca has started to interleave them: the row/owner
/// difference is then live, and the first assertion is what checks it is handled.
#[test]
fn a_rewrite_is_named_by_the_row_the_structural_pane_shows_it_at() {
    let folder = std::env::temp_dir().join(format!("hrw-rewrite-rows-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("FamiliesThenAliases.mo");
    std::fs::write(
        &file,
        "model FamiliesThenAliases
  Real x[3](each start = 1.0);
  Real z[2](each start = 1.0);
  Real a;
  Real b;
  Real y(start = 1.0);
equation
  for i in 1:3 loop
    der(x[i]) = -x[i];
  end for;
  der(z) = -z;
  a = b;
  b = 2 * y;
  der(y) = -a;
end FamiliesThenAliases;
",
    )
    .expect("the model");
    let compiled = compile_file(&file, Vec::new()).expect("no libraries to load");
    let _ = std::fs::remove_dir_all(&folder);
    let FromWorker::Compiled { stages, .. } = compiled else {
        panic!("a compile");
    };
    let simplify = stages.simplify.value.expect("Simplify ran");
    let structural = stages.structural.value.expect("Structural ran");
    let rows = structural["incidence"]["rows"]
        .as_array()
        .expect("incidence rows");
    let rewritten: Vec<&serde_json::Value> = simplify["transforms"]
        .as_array()
        .expect("transforms")
        .iter()
        .flat_map(|t| t["rewritten"].as_array().into_iter().flatten())
        .collect();
    assert!(!rewritten.is_empty(), "the aliases are rewritten");
    for r in rewritten {
        let row = r["row"].as_u64().expect("Rumoca counted the row") as usize;
        let shown = &rows[row];
        assert_eq!(shown["equation_text"], r["after_equation"], "f_x[{row}]");
        assert_eq!(shown["owner"], r["owner"], "f_x[{row}]");
        assert_eq!(
            r["row"], r["owner"],
            "Rumoca no longer builds every residual before the families"
        );
    }
    let families_start = rows
        .iter()
        .position(|row| {
            row["equation_text"]
                .as_str()
                .is_some_and(|t| t.contains(" for "))
        })
        .expect("the families have rows");
    assert_eq!(
        families_start, 3,
        "three residuals, then the families' five rows"
    );
}

/// **Index reduction says which formal quotient run the integrated system carries.**
///
/// State selection runs the formal-derivative alias quotient once per chart it
/// prepares: each alternate chart, then the primary it hands on to be integrated.
/// CartesianPendulum records two runs with the same classes, and until 2026-12-17
/// nothing said which was which (`docs/tech-debt.md`, 2026-12-05 #1). Rumoca now
/// labels each run (`preparation_trace::FormalChart`), and the stage publishes it.
#[test]
fn each_formal_quotient_run_names_the_chart_it_prepared() {
    let FromWorker::Compiled { stages, .. } = compile_test_model_shared("CartesianPendulum") else {
        panic!("expected Compiled");
    };
    let stage = stages
        .index_reduction
        .value
        .as_ref()
        .expect("index reduction");
    let charts: Vec<&str> = stage["alias_quotients"]
        .as_array()
        .expect("alias quotients")
        .iter()
        .map(|run| {
            run["chart"]
                .as_str()
                .expect("every formal run names its chart")
        })
        .collect();
    assert_eq!(charts, ["Alternate(0)", "Primary"]);
}

/// **A model's `terminate()` reaches HRW from the real run**, with Rumoca's own time and
/// message. Rumoca treats a terminate as a normal end, so a run that stops early looks
/// exactly like one that went to its stop time unless this is carried: Doug scrolled a
/// 300 s VoidFeedback run to an empty plot (2026-12-17) with nothing saying why. A run
/// that goes the whole way carries no termination.
#[test]
fn a_terminate_in_the_model_is_carried_from_the_run() {
    let folder = std::env::temp_dir().join(format!("hrw-terminate-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Grows.mo");
    std::fs::write(
        &file,
        "model Grows\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = x;\n  \
         when x > 2 then\n    terminate(\"x doubled\");\n  end when;\nend Grows;\n",
    )
    .unwrap();
    let Ok(data) = simulate_file(&file, "Grows", 5.0, msl_roots()) else {
        panic!("Grows simulates");
    };
    let stop = data.termination.as_ref().expect("the terminate is carried");
    assert_eq!(stop.message, "x doubled");
    // x = e^t reaches 2 at t = ln 2.
    assert!(
        (stop.time - 2f64.ln()).abs() < 1e-3,
        "Rumoca's time, near ln 2: {}",
        stop.time
    );
    let last = data.times.last().copied().unwrap_or_default();
    assert!(last < 1.0, "and the samples stop there, not at 5: {last}");

    let Ok(whole) = simulate_file(&file, "Grows", 0.5, msl_roots()) else {
        panic!("Grows simulates to 0.5");
    };
    assert!(
        whole.termination.is_none(),
        "a run that never terminates says nothing"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// **A file's model is the one Rumoca would compile, not its first class** (2026-12-25).
///
/// Until then HRW took a file's first class, on the belief that a file declares one.
/// HCF's files declare several, so only the first could ever be run. Now the worker
/// applies Rumoca's own inference (`rumoca_compile::parsing::infer_model_candidates`,
/// the rules `rumoca` uses without `--model`), the reader may choose another of the
/// file's models, and when neither names one the stages that never ran say why, in
/// the words that let the window offer the choice. Each case below would have been
/// wrong before: `Main.mo` compiled `Helper`, and `Practice.mo` compiled `First`.
#[test]
fn a_files_model_is_rumocas_inference_or_the_readers_choice() {
    let folder = std::env::temp_dir().join(format!("hrw-model-choice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("main")).unwrap();
    std::fs::create_dir_all(folder.join("practice")).unwrap();
    let helper_first = folder.join("main").join("Main.mo");
    std::fs::write(
        &helper_first,
        "model Helper\n  Real y(start = 1, fixed = true);\nequation\n  der(y) = -y;\nend Helper;\n\
         model Main\n  Real x(start = 2, fixed = true);\nequation\n  der(x) = -x;\nend Main;\n",
    )
    .unwrap();
    let ambiguous = folder.join("practice").join("Practice.mo");
    std::fs::write(
        &ambiguous,
        "model First\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -x;\nend First;\n\
         model Second\n  Real z(start = 3, fixed = true);\nequation\n  der(z) = -z;\nend Second;\n",
    )
    .unwrap();

    let mut w = WorkerState::new();
    let compile = |w: &mut WorkerState, path: &Path, chosen: Option<&str>| {
        let FromWorker::Compiled {
            model,
            model_choice,
            stages,
            ..
        } = w.compile_target(CompileTarget::File(path, chosen), None, &|_: FromWorker| {})
        else {
            panic!("expected Compiled");
        };
        (
            model,
            model_choice.expect("a file's compile lists its models"),
            stages,
        )
    };

    // The file stem names the model, as `rumoca` infers it.
    let (model, choice, stages) = compile(&mut w, &helper_first, None);
    assert_eq!(model.as_deref(), Some("Main"));
    assert_eq!(choice.candidates, ["Helper", "Main"]);
    assert_eq!(choice.inferred.as_deref(), Some("Main"));
    assert!(!stages.instantiate.says_not_reached(), "Main compiles");

    // The reader may choose the other model.
    let (model, _, stages) = compile(&mut w, &helper_first, Some("Helper"));
    assert_eq!(model.as_deref(), Some("Helper"));
    assert!(!stages.instantiate.says_not_reached(), "Helper compiles");

    // Ambiguous: nothing compiles, and the stages say the reader must choose.
    let (model, choice, stages) = compile(&mut w, &ambiguous, None);
    assert_eq!(model, None);
    assert_eq!(choice.inferred, None);
    assert_eq!(choice.candidates, ["First", "Second"]);
    let note = stages.instantiate.note.as_deref().unwrap_or("");
    assert!(stages.instantiate.says_not_reached(), "{note}");
    assert!(
        note.contains("cannot infer") && note.contains("First, Second"),
        "the note names the choice: {note}"
    );

    // A choice settles it.
    let (model, _, stages) = compile(&mut w, &ambiguous, Some("Second"));
    assert_eq!(model.as_deref(), Some("Second"));
    assert!(!stages.instantiate.says_not_reached(), "Second compiles");

    // A name the file does not declare (a stale choice) compiles nothing, and says so.
    let (model, _, stages) = compile(&mut w, &ambiguous, Some("Third"));
    assert_eq!(model, None);
    let note = stages.resolve.note.as_deref().unwrap_or("");
    assert!(note.contains("no model named Third"), "{note}");

    let _ = std::fs::remove_dir_all(&folder);
}

/// The tank-level plant of `examples/cosim/tank-level`, copied so these tests do not
/// change when Doug edits the example's files.
const TANK_MODEL: &str = "model TankLevel
  parameter Real A = 2.0;
  parameter Real k = 0.4;
  input Real q_in;
  Real h(start = 0.5, fixed = true);
  Real q_out;
equation
  q_out = k * sqrt(max(h, 0));
  A * der(h) = q_in - q_out;
end TankLevel;
";

/// The tank-level scenario's coupling: lockstep over UDP and FlatBuffers, the command
/// routed through a local whose default supplies `q_in` before any packet arrives.
/// (Preparation does not read the schema, so `build/tank.bfbs` need not exist.)
const TANK_SCENARIO: &str = r#"
[rumoca]
version = "1"

[model]
file = "TankLevel.mo"
name = "TankLevel"

[sim]
dt = 0.1
mode = "lockstep"

[transport.udp]
listen = "127.0.0.1:4244"
send = "127.0.0.1:4242"

[schema]
bfbs = ["build/tank.bfbs"]

[receive]
root_type = "tank.Command"

[receive.route]
"inflow" = { to = "local:inflow" }

[locals.inflow]
type = "float"
default = 0.0

[signals.model_inputs]
q_in = "local:inflow"

[send]
root_type = "tank.Sensor"

[send.route]
"level" = { key = "level" }

[signals.send]
level = "model:h"

[input]
mode = "keyboard"
"#;

/// A folder holding the tank's model and a scenario, removed when dropped.
struct ScenarioFolder(PathBuf);

impl ScenarioFolder {
    fn new(name: &str, scenario: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("hrw-scenario-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scenario folder");
        std::fs::write(dir.join("TankLevel.mo"), TANK_MODEL).expect("model");
        std::fs::write(dir.join("rumoca-scenario.toml"), scenario).expect("scenario");
        Self(dir)
    }

    fn model(&self) -> PathBuf {
        self.0.join("TankLevel.mo")
    }

    fn scenario(&self) -> PathBuf {
        self.0.join("rumoca-scenario.toml")
    }
}

impl Drop for ScenarioFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// **A scenario's stages 7–12 are the scheduled run's preparation, not the batch
/// run's** (`docs/cosimulation-plan.md`, step 1, H2 (a)).
///
/// The tank's input has no value until the controller's first packet, so its batch
/// preparation fails at Solve lowering, as `rumoca sim TankLevel.mo` does. Opened from
/// its scenario, the preparation uses the options `scheduled_sim::prepare` builds for
/// `rumoca sim -c`, which route `q_in = 0` in first, and succeeds. The batch half is
/// what keeps the scenario half from passing vacuously.
#[test]
fn a_scenario_opens_with_the_scheduled_runs_preparation() {
    let folder = ScenarioFolder::new("preparation", TANK_SCENARIO);

    let FromWorker::Compiled { stages, .. } =
        compile_file(&folder.model(), Vec::new()).expect("no libraries")
    else {
        panic!("a compile");
    };
    assert_eq!(
        stages.solve_lowering.outcome,
        Outcome::Failed,
        "the batch preparation has no value for q_in: {:?}",
        stages.solve_lowering.note
    );

    let FromWorker::Compiled { path, stages, .. } =
        compile_scenario(&folder.scenario(), Vec::new()).expect("no libraries")
    else {
        panic!("a compile");
    };
    assert_eq!(
        path,
        folder.model(),
        "the reply names the scenario's model file"
    );
    for kind in StageKind::COMPILATION {
        assert_ne!(
            stages.get(*kind).outcome,
            Outcome::Failed,
            "{kind:?}: {:?}",
            stages.get(*kind).note
        );
    }
    assert_eq!(stages.solve_lowering.outcome, Outcome::Ok);
}

/// **A scenario's model compiles to the same DAE in HRW as in the scheduled run**
/// (`docs/cosimulation-plan.md`, step 1, H2 (b)), so stages 1–6, which HRW compiles
/// in its own session, are the run's too.
///
/// The scheduled run compiles in a fresh session (`scheduled_sim::prepare`); HRW
/// compiles in the session that holds its libraries and the file's compile unit. The
/// DAEs are compared whole, as serialized, except the source map, which records every
/// file a session has loaded rather than anything about the model.
#[test]
fn a_scenarios_model_compiles_to_the_same_dae_as_its_file() {
    use rumoca_sim::scheduled_sim::scenario::{ResolvedScenario, ScenarioOverrides, ViewerScene};

    let folder = ScenarioFolder::new("dae", TANK_SCENARIO);
    let FromWorker::Compiled {
        dae: Some(hrw_dae), ..
    } = compile_file_as(&folder.model(), Some("TankLevel"), Vec::new()).expect("no libraries")
    else {
        panic!("HRW compiles the tank to a DAE");
    };
    let args = ResolvedScenario::load(&folder.scenario(), &ScenarioOverrides::default())
        .expect("the scenario resolves")
        .into_scheduled_args(ViewerScene::default(), false);
    let run = rumoca_sim::scheduled_sim::prepare(&args).expect("the run prepares");

    let without_source_map = |dae: &rumoca_ir_dae::Dae| {
        let mut value = serde_json::to_value(dae).expect("a DAE serializes");
        value
            .as_object_mut()
            .expect("a DAE serializes to an object")
            .remove("source_map");
        value
    };
    let hrw = without_source_map(&hrw_dae);
    assert!(
        hrw.to_string().contains("q_out"),
        "non-vacuity: the serialized DAE holds the model"
    );
    assert_eq!(hrw, without_source_map(&run.compiled.dae));
}

/// **Every answer to a scenario is about its model file, once the scenario names one**: the
/// window matches answers by it, and one about the scenario was dropped, which left the
/// window on "Compiling…" for good when the model did not prepare (2026-12-30).
#[test]
fn a_refused_scenario_answers_about_its_model_file() {
    let folder = ScenarioFolder::new("typo", TANK_SCENARIO);
    let answered = |scenario: &std::path::Path| match compile_scenario(scenario, Vec::new())
        .expect("no libraries")
    {
        FromWorker::Compiled { path, .. } => path,
        _ => panic!("a compile's answer"),
    };
    let expected = crate::cosim::model_file(&folder.scenario()).expect("the scenario names it");
    assert_eq!(
        answered(&folder.scenario()),
        expected,
        "a model that prepares"
    );
    for broken in [
        TANK_MODEL.replace("sqrt(", "sqroot("),
        "model Tank".to_owned(),
    ] {
        std::fs::write(folder.model(), broken).expect("a typo");
        assert_eq!(answered(&folder.scenario()), expected);
    }
    match panic_reply(&ToWorker::CompileScenario(folder.scenario())) {
        PanicReply::Compiled(path) => assert_eq!(path, expected),
        _ => panic!("a compile's answer"),
    }
}

/// A scenario HRW cannot observe is refused before anything compiles, with the
/// reason on every stage and no stage `Failed`: one Rumoca runs as a batch
/// simulation, and one whose solver is not `auto`.
#[test]
fn a_scenario_hrw_cannot_observe_is_refused_with_the_reason() {
    let batch = ScenarioFolder::new(
        "batch",
        "[rumoca]\nversion = \"1\"\n\n[model]\nfile = \"TankLevel.mo\"\nname = \"TankLevel\"\n\n[sim]\ndt = 0.1\n",
    );
    let bdf = ScenarioFolder::new(
        "bdf",
        &TANK_SCENARIO.replace(
            "mode = \"lockstep\"",
            "mode = \"lockstep\"\nsolver = \"bdf\"",
        ),
    );
    for (folder, expected) in [(&batch, "batch simulation"), (&bdf, "`auto`")] {
        let FromWorker::Compiled { stages, .. } =
            compile_scenario(&folder.scenario(), Vec::new()).expect("no libraries")
        else {
            panic!("a reply");
        };
        for kind in StageKind::COMPILATION {
            let stage = stages.get(*kind);
            assert_ne!(stage.outcome, Outcome::Failed, "{kind:?}");
            let note = stage.note.as_deref().unwrap_or("");
            assert!(note.contains(expected), "{kind:?}: {note}");
        }
    }
}
