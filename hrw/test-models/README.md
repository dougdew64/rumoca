# Test models — the curated Modelica corpus

**Purpose:** what a test model is, why each one exists, and the rules a new one must meet.
**Status:** 👤 reference, written for a human — Doug, or a Rumoca maintainer reading the fork.
**Read when:** adding a test model, or wondering why HRW ships its own small models when the
Modelica Standard Library is right there.

This file says what each test model is for. *(A study order, `docs/specimen-ladder.md`, was
deleted on 2026-12-23; git history has it.)*

## What these are

**Small Modelica models, each authored to trigger one phenomenon in the compiler.** They are
the models HRW is developed and tested against, and they exist because the MSL does not
contain what a *study* instrument needs: a minimal case per behaviour, with the reason it was
written recorded next to it.

The MSL is here too — vendored and surveyed (`docs/reports/msl-survey.csv`) — and it is the better corpus for
*scale* questions ("does an unseen IR shape break us?"). These are the better corpus
for *shape* questions ("what does index reduction actually do?"), because each isolates one
thing and nothing else.

## The corpus

**Every test model carries a `// purpose:` line**, and HRW shows it under the filename in the
model list. This table is generated from those lines — if it disagrees with a file, the
file wins.

| Test model | Purpose |
|---|---|
| `SingleInertia` | Minimal index-1 ODE — two states, all scalar BLT blocks (the baseline) |
| `HarmonicOscillator` | Integrator **order** made visible — the exact solution is `cos(omega*t)`, so error can be measured rather than assumed |
| `StiffDecay` | Stiffness at its smallest — two uncoupled exponentials a thousand-fold apart |
| `LoopWithInertia` | A coupled BLT block **and** a state in one model — tearing and integration together |
| `CartesianPendulum` | The canonical **index-3** DAE — a nonlinear constraint substitution cannot remove |
| `StabilizedPendulum` | The same physics with the constraint differentiated **by the modeller** (Baumgarte, 1972) — reaches the solver already at index 1 |
| `RotationalInertia` | Same physics via MSL connectors — connector expansion; still index-1 |
| `Drivetrain` | Ideal gears → **high-index, structurally singular** DAE; needs index reduction |
| `MotorWithBrake` | The end-to-end test model — every phase: MSL connectors, index reduction (EMF coupling), events, stiff dynamics |
| `GearWithBrake` | The other end-to-end test model, same intent |
| `ProportionalLoop` | Idealized algebraic feedback → one coupled BLT block (tearing) |
| `NonlinearLoop` | Same *structure*, but Newton to solve — **structure ≠ numerics** |
| `TwoLoops` | Two algebraic loops in series → two coupled blocks, sequenced |
| `MixedLoop` | Loop bracketed by scalar solves — BLT ordering made visible |
| `RcCircuit` | Initialization / IC planning — a well-posed RC |
| `ScopedConnect` | `connect` at two hierarchy levels — potential sets span scopes, flow sets do not |
| `CapacitorLoop` | RC initialization blow-up — a capacitor across an ideal source |
| `OverInitRc` | Conflicting initial equations over-determine the capacitor state |
| `BouncingBall` | Events / hybrid structure — a state event with `reinit` |
| `BenchActuator` | Stiffness — fast L/R coupled to a slow rotor. **BDF's reason to exist** |
| `ArrayFamily` | A regular array equation family — the BLT report's `StructuredScalar` compaction |
| `MeasuredOscillator` | Initialization determinacy — three states settled three ways: their own `fixed = true`, a value **transferred** from a measured alias, and not at all |
| `ThresholdCounter` | Events — `edge` and `change` expand into `pre`. **System Modeler disagrees with Rumoca's run**: `upstream-issues.md` D3 |

### The failure test models — marked DO NOT FIX

Eight models are **deliberately broken**, one per compiler failure path, so the diagnosis HRW
produces can be examined. Fixing one destroys what it is for; each says so in its own header.

| Test model | Fails at |
|---|---|
| `UnclosedModel` | parse — the only hard stop in the pipeline |
| `UndefinedRef` | resolve |
| `MissingComponentClass` | instantiate |
| `DimensionMismatch` | typecheck |
| `IncompatibleConnect` | flatten — and **System Modeler rejects it while Rumoca accepts it**, which is upstream issue 2 |
| `UnbalancedShaft` | DAE construction — the under-determined half of the balance check |
| `OverDeterminedShaft` | DAE construction — the over-determined half, 3 equations and 2 unknowns |
| `TwiceDefined` | structural analysis |

## Rules for a new test model

1. **Portable Modelica only.** Authored in Wolfram System Modeler, but no Wolfram-flavoured
   extensions — *definition of done is that it compiles and runs equivalently in System
   Modeler and in Rumoca*, because a test model that only one tool accepts cannot adjudicate
   anything.
2. **A `// purpose:` line**, one sentence, phenomenon-focused — the compiler feature it
   exercises. Keep it distinct from the Modelica `description` string, which stays a faithful
   description of the *model*.
3. **A notebook entry** — `../docs/test-model-notebook/<Model>/` with a generated `trace/` and a
   hand-written `purpose.md`. See that directory's README.
4. **No MSL MultiBody.** Mechanical components come from our own small planar library; the
   reasoning is in `../docs/CHARTER.md`.
5. **Prefer standards.** MSL components and portable Modelica over anything custom — what is
   learned here should transfer to any Modelica tool.

## Scratch models are a different thing

Claude writes throwaway models mid-conversation — *"here is the smallest model that shows the
thing you asked about"* — into **`../.hrw-bridge/scratch-models/`**, which is gitignored. HRW lists
them within a second, marked, with no restart.

**Those are not held to the rules above**, and being in a gitignored directory makes them
ephemeral by construction rather than by discipline. A probe worth keeping gets *moved* here
deliberately, with a `// purpose:` line and a notebook entry — which is the moment it stops
being a probe.

**A scratch name may not shadow a curated one.** The collision is reported and the scratch
file skipped, because silently loading a different model than the name says is the kind of
error nobody catches.

## Further reading

- 👤 [`../docs/CHARTER.md`](../docs/CHARTER.md) §4.3 — the test-model rules as adopted (the charter calls them *specimens*)
- 👤 [`../docs/test-model-notebook/`](../docs/test-model-notebook/) — per-test-model traces and purposes
