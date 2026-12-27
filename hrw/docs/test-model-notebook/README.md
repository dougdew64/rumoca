# HRW Test-Model Notebook

One directory per test model — `docs/test-model-notebook/<Model>/` — recording how Rumoca
compiles it, anchored to the test model's actual IR. This is **HRW's own
test-model-driven record**, written by Claude.

Each entry has two parts:

- **`trace/`** — the durable **compilation + simulation trace**: the IR of every
  pipeline stage (`parse … solve_lowering`) as JSON, a `simulation.json` with
  trajectory summaries (variable names, initial/final/min/max values, state vs
  algebraic, discontinuity flag), and a `manifest.json` stamping the Rumoca rev,
  an FNV-1a hash of the test model, and the simulation outcome. This is *ground
  truth*, produced by the app's own worker path so it is byte-identical to what
  the running observatory produces. Test models that don't compile through solve
  lowering skip simulation; the manifest records the skip reason.
- **`purpose.md`** — **why this test model exists**, plus the questions it has
  answered. Short by design.

  It replaced `narrative.md` on **2026-07-29**. That file told the story of the
  test model's trip through the pipeline, and it was retired for the reason recorded
  in `docs/ideas.md` #42: **Claude regenerates that explanation on demand, so
  storing it buys nothing and costs staleness.** The failure was not theoretical —
  `end_to_end_tour.md` described a 7x7 incidence matrix on a tab that shows 48
  equations, and nothing caught it because nothing checks prose.

  **Narrowed again 2026-07-29**, after Doug asked what the Purpose tab was actually
  for. The first conversion kept ~25 lines per test model explaining the *mechanism* —
  which is the same regenerable prose the narratives were retired for, surviving in
  the file that replaced them. Evidence it was doing no work: when Doug asked why
  `CapacitorLoop`'s structural phase failed, Claude never opened its `purpose.md`
  and read the stage files instead. 630 lines became 317.

  So each entry now answers one question:

  - **Authored to trigger** — the phenomenon someone made this file *for*. Genuinely
    unregenerable: the code never says what it is for.

  *(A second, "Where it has been used", linked into the question ledger. The ledger was
  deleted on 2026-12-23; the empty sections went with it, and four pages keep theirs as a
  record of which labs used them.)*

## Adding / regenerating an entry

```text
cargo run --example gen_trace -- <Model>     # (re)writes docs/test-model-notebook/<Model>/trace/
```

Then write `purpose.md` (start from [`_TEMPLATE.md`](_TEMPLATE.md)) — **intent only**:
a few lines on the phenomenon it was authored to trigger, and no run-through, no
mechanism, no numbers. Numbers live in `trace/`; mechanism is regenerated on demand.
A question about a walk of the test model goes in that walk's `questions.md`.

On a Rumoca pin bump, regenerate every entry's trace. **There is no longer prose
to re-read against the diff**, which is the point: the trace is generated and the
purpose note makes no claims a pin bump can invalidate. See
[`docs/updating-rumoca.md`](../updating-rumoca.md) step 5.

HRW renders `purpose.md` itself — the **Purpose** tab of the test model view — so it
does not need to be opened separately in VS Code.

## Entries

Roughly in order of increasing structural interest:

- [`SingleInertia`](SingleInertia/purpose.md) — the minimal index-1 ODE
  (self-contained); what a *state* looks like in the DAE. All scalar blocks.
- [`RotationalInertia`](RotationalInertia/purpose.md) — same physics via **MSL
  connectors**; the connector-expansion story (still index-1, all scalar blocks).
- [`ProportionalLoop`](ProportionalLoop/purpose.md) — idealized algebraic
  feedback loop → one **coupled** block (tearing). The pilot entry.
- [`NonlinearLoop`](NonlinearLoop/purpose.md) — the same loop with a **nonlinear**
  plant: *structurally identical*, numerically Newton. Structure ≠ numerics.
- [`MixedLoop`](MixedLoop/purpose.md) — a loop **bracketed by scalar solves** →
  scalar + coupled + scalar; makes **BLT ordering** visible.
- [`TwoLoops`](TwoLoops/purpose.md) — two algebraic loops in series → **two
  coupled blocks**, sequenced by their data dependency.
- [`Drivetrain`](Drivetrain/purpose.md) — cross-domain train with **ideal gears**
  → **high index** (structurally singular), then **index-reduced** to a solvable
  system: the Structural vs Index-reduction tabs show before → after.
- [`RcCircuit`](RcCircuit/purpose.md) — an RC circuit; the **Initialization / IC
  planning** test model: the t=0 solve plan + the ground-redundancy relaxation hint.
- [`CapacitorLoop`](CapacitorLoop/purpose.md) — the **initialization blow-up**: a
  capacitor across an ideal source can't be consistently initialized; Structural +
  Index reduction both stay singular (contrast Drivetrain: reducible).
- [`OverInitRc`](OverInitRc/purpose.md) — the **initialization-determinacy
  blow-up**: a clean RC with conflicting `initial equation`s → the Initialization
  tab flags an **over-determined** init (idea #6). Structurally fine; wrong at t=0.
- [`BouncingBall`](BouncingBall/purpose.md) — the **hybrid** test model: a
  `when h <= 0 then reinit(v, …)` bounce → the Events tab shows the condition
  (`h <= 0`) + the discrete reinit. The first test model with a non-empty Events tab.
- [`BenchActuator`](BenchActuator/purpose.md) — the **stiff** test model: a DC
  motor spinning up an inertial load (fast winding L/R vs slow rotor J). The first
  test model you **run** — the Simulation tab plots the trajectories (BDF).
