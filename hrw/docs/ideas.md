# Ideas — backlog for future implementation

**Purpose:** the numbered backlog. Every idea keeps its number forever, so `#43` means one
thing across every document and commit message.
**Status:** record. **Delivered items are cut down to a one-line entry** in *Delivered and
closed* at the foot of this file — a backlog is for what has not been built. **Their numbers
are never reused**, because 55 references outside this file depend on them resolving.
*Declined* items stay in full: their whole job is to stop a proposal coming back.
**Read when:** planning new work, or before proposing something that may already be here with
a decision attached. **Candidates, not commitments.**

> **FIVE ENTRIES NAME A FILE v0.10.0 REMOVED, AND THAT IS A FACT ABOUT THE ENTRY, NOT A TYPO.**
> Each of these proposals says *where* to instrument, and the site is gone:
>
> <!-- historical: crates/rumoca-eval-solve/src/jacobian.rs -->
> <!-- historical: rumoca-eval-solve/src/jacobian.rs -->
> <!-- historical: rumoca-eval-solve/src/sim_driver.rs -->
> <!-- historical: crates/rumoca-phase-dae/src/pre_lowering.rs -->
> <!-- historical: rumoca-phase-dae/src/pre_lowering.rs -->
> <!-- historical: rumoca-phase-solve/src/dummy_derivative.rs -->
> <!-- historical: rumoca-phase-structural/src/dae_prepare/symbolic.rs -->
>
> | names | the entry is about | what it needs first |
> |---|---|---|
> | `rumoca-eval-solve/src/jacobian.rs` | a `jacobian` CLI output with named rows/columns | re-locate exact-AD Jacobian assembly; `rumoca-exec-cranelift/src/emit/projection_jacobian.rs` is the candidate |
> | `rumoca-eval-solve/src/sim_driver.rs` | per-solver-step frames for a live simulation animation | re-site the step loop; this is the solver-diagnostics `unbuilt:` item |
> | `rumoca-phase-dae/src/pre_lowering.rs` | animating `pre()` lowering's four beats | `rumoca-phase-dae` collapsed into `construction/`; find where `pre()` is lowered now |
> | `rumoca-phase-solve/src/dummy_derivative.rs` | a capability-map row claiming it is **built** | the name appears nowhere in the tree; re-measure before trusting the row |
> | `rumoca-phase-structural/src/dae_prepare/symbolic.rs` | a capability-map row, symbolic rewriting **partly built** | `dae_transform/differentiation/` is the successor family; re-read before restating |
>
> **The capability map's last two rows are the ones to distrust most**, because a row saying
> "built" is load-bearing for deciding what to work on, and both were measured against a module
> that no longer exists. **Do not promote an entry from this list without re-siting it first.**

Captured ideas not yet scheduled. **These are candidates, not commitments** — no
arc depends on them, and settled decisions live in [`DECISIONS.md`](../DECISIONS.md),
current work in [`CLAUDE.md`](../CLAUDE.md). Promote an item here into an arc /
decision when it's picked up.

## 5. Four-bar linkage test model + un-park the planar mechanics library (Arc 4 deferred)

> ### ⟶ THIS IS THE SAME ITEM AS `#83`, AND IT IS NOW ROBOTICS-CRITICAL — 2026-08-22
>
> **Un-park condition (a) below — *"Rumoca gains nonlinear-constraint reduction"* — is exactly what
> `#83` (implement general Pantelides) would deliver.** The two were captured a month apart and
> nobody had connected them.
>
> **And it stopped being a pedagogical nicety.** Doug begins a robotics master's at Purdue the Monday
> after 2026-08-22, and is learning Rumoca in support of it
> ([`working-with-doug.md`](working-with-doug.md)). **A closed kinematic loop is a holonomic
> constraint, which is a high-index DAE** — so the four-bar is not one test model among many, it is
> the representative of the class his degree is about, with `CartesianPendulum` as its minimal case.
>
> **✅ THE SYSTEM MODELER ADJUDICATION IS DONE — 2026-08-22, and it answers BOTH items.** This entry
> already recorded that the failure was *"verified on the barest Cartesian pendulum, not a library
> bug"*; the oracle run says which side that belongs to. **System Modeler 15.0 simulates the
> pendulum cleanly and reduces it to two states**, so the difficulty is **Rumoca's gap, not the
> problem's**. Record in `docs/upstream-issues.md`.
>
> **Un-park condition (a) is unchanged and still unmet** — it asks for *Rumoca* to gain
> nonlinear-constraint reduction, which no oracle run can supply. **What closed is the doubt about
> whether that was a reasonable thing to ask for**, and the four-bar is therefore parked on a known
> gap rather than on an open question.

Captured 2026-07-20 (Doug + finding). The charter's Arc-4 test model is a four-bar / parallelogram
linkage (nonlinear loop-closure → index-3). It is **deferred**: Rumoca's Rust-path index reduction at
pin 8cdc7419 does not reduce nonlinear holonomic constraints (`x²+y²=L²`) — verified on the barest
Cartesian pendulum, not a library bug (see DECISIONS.md). The hand-built planar mechanics library
(`lib/PlanarMechanics.mo`) is drafted, complete, and parked. **Un-park when** either (a) Rumoca gains
nonlinear-constraint reduction (worth confirming against its own test suite / a possible upstream
contribution), or (b) we confirm the full private sim path / CasADi target handles it and expose a way
to drive it from HRW. Then: author `FourBarLinkage.mo` from the library, wire its trace + narrative,
and show index-3 → reduced. Arc 4's core (index reduction observed) is already met via Drivetrain.

## 7. Full initialization-system structural analysis (the rigorous form of #6)

Captured 2026-07-20 (Doug). Idea #6 (implemented) is a **count** heuristic — explicit
initial conditions vs states — which reliably catches gross *over*-determination
(`OverInitRc`) but is blind to a system that is count-balanced yet **structurally
singular** at initialization: e.g. two initial conditions pinning the *same*
variable while another state is left unpinned (net count zero, but ill-posed).

Enhancement: do for the **initialization system** what Arc 3 does for the continuous
system. Assemble the full init system — the continuous equations at t = 0 (with
`der(x)` as unknowns) + the user `initial equation`s + the fixed-`start` conditions —
build its incidence matrix, run maximum matching, and report **which initial
equations are redundant and which init unknowns are unpinned** (the same
unmatched-equations / unmatched-unknowns verdict the Structural tab gives, but for
t = 0). That turns "surplus +1" into a precise, per-equation diagnosis, and would
catch under-determination correctly too (a truly unpinned state — no condition and
no usable `start`), which the count heuristic deliberately does not.

Observatory shape: extend the **Initialization** stage's `determinacy` block (or a
sibling view) with the init-system matching result; a spy-plot of the init incidence
would reuse the Arc-3 canvas.

**Scout first:** whether Rumoca already assembles the init system anywhere reusable.
Pieces exist — `build_ic_relaxation_hint` already detects *singular initial algebraic
subsystems* (it drives the relaxation hint), and `build_ic_plan` runs the algebraic
init — but neither incorporates the user's `initial equation`s / fixed starts into one
matched system. If Rumoca does not expose it, reproducing the assembly risks a
subtly-wrong analysis (cf. the Arc-4 nonlinear-constraint reimplementation caution) —
weigh an upstream contribution instead.

## 9. Incremental / animated views of algorithms

**Largely implemented; one candidate left.** Seven animated views now exist:

| View | Kind | Live trace? |
| --- | --- | --- |
| Matching — augmenting paths (`matching_anim.rs`) | replay of a search | yes |
| BLT discovery — Tarjan SCC (`tarjan_anim.rs`) | replay of a search | yes |
| Index reduction — Pantelides / dummy derivatives (`reduction_anim.rs`) | replay of a search | yes |
| `pre()` lowering (`pre_lowering_anim.rs`, idea #40) | replay of a pass | yes |
| Tearing (`tearing_anim.rs`, 2026-07-29) | replay of a search | yes |
| Alias elimination (`alias_anim.rs`, 2026-07-29) | reveal of a list | no — nothing to trace |
| Initial-condition planning (`ic_plan_anim.rs`, 2026-07-29) | reveal of a list | no — nothing to trace |
| Connection expansion (`connection_anim.rs`, 2026-07-29) | replay of a pass | not yet — see below |

Trace infrastructure in `rumoca-phase-structural` (`maximum_matching_with_trace`,
`tarjan_scc_with_trace`, `tear_algebraic_loop_with_trace`, `block_local_incidence`)
`rumoca-phase-dae` (`to_dae_with_options_traced`) and `rumoca-phase-flatten`
(`flatten_ref_with_options_traced`, `connections::trace`).

The **replay / reveal** distinction is deliberate and worth preserving: only some
phases hide a search. Alias elimination runs a list and substitutes; the IC plan is
already computed when HRW sees it. Those two get a stepper for the *accumulation*
(the unknown count falling, the plan's shape emerging) but no Debug button, and their
module docs say why. See `DECISIONS.md` (2026-07-29).

**Open follow-up — a live path for connection expansion.** The phase is
instrumented and its recorded replay is complete, but there is no Debug button:
re-running flatten needs the resolved `ClassTree` (the whole MSL) and the
instance overlay, and shipping those to the UI thread to arm a breakpoint is a
bigger change than the view warranted on its own. The right fix is a
**worker-side live-debug path** — spawn the traced re-run on the worker, where
the tree already lives, and stream frames back over the existing channel. That
would also simplify the three views that currently clone a DAE into the app.

**Open follow-up — per-merge connection frames.** Frames are emitted per
connection *set*, not per union-find merge; the merges sit several call levels
below `process_connections`. Worth doing only if watching sets form turns out to
leave "why is this one set and not two?" unanswered.

**Remaining candidates:** **forward-mode AD lowering**
(`rumoca-phase-solve::ad`) — see below. Newton iteration / per-step convergence
is **deferred pending simulator maturity** (Doug, 2026-07-29 — see #22); it is
the last obvious replay-shaped algorithm, but instrumenting a phase we do not
trust would teach the wrong thing.

**Solve lowering: the phase does not qualify, but AD inside it might.** Asked
2026-07-29 (Doug) whether Solve Lowering was meant to get an animation. It was
not, and the reason is the replay/reveal test above. Two of the phase's three
jobs are translations with nothing hidden: `layout.rs` packs DAE variables into
the solver's `y`/`p` slots (a run that assigns indices, and the result is
already readable as `problem.layout` / `problem.solve_layout` in the stage
tree), and `lower.rs` compiles each equation into a register-machine program,
one node at a time.

`ad.rs` is the exception. Forward-mode AD rewrites the primal program into a
J·v program by applying the chain rule per operation — `x*y` becomes
`x*dy + y*dx` — which *is* a rule-driven transformation with a reason at every
step. It is also where the **Jacobian comes from**, so it pairs with #17 (which
covers the Jacobian's values and conditioning but not the program that computes
them) and with the linear-algebra thread.

Deliberately **not** proposed as work: whether watching a JVP tape assemble
teaches more than reading `ad.rs` with a breakpoint in it is exactly the kind of
question that should come from Doug's reading, not from Claude's guess. Revisit
when the Jacobian becomes a live topic.

Captured 2026-07-21 (Doug). **Top-of-mind, long-running theme.** Educational
animations of challenging compiler algorithms — index reduction (Pantelides
iterating, SCC discovery, demotion), matching's augmenting paths, tearing — showing
each step incrementally so the algorithm's *process* is visible, not just its result.

- **Why it matters:** the current observatory shows the *output* of each phase (the
  IR before/after), but the hardest concepts to learn are the *algorithms themselves*
  — why Pantelides differentiates this constraint, why matching chose this augmenting
  path, why tearing picked this tear variable. A steppable animation of the algorithm
  in progress, synced with the data structures it's mutating, is the highest-value
  learning instrument HRW can offer.
- **Debugger integration:** the animations should be driveable from the VS Code
  debugger — single-step through the Rumoca phase code while watching the animation
  update in the HRW window. This ties directly to the instrumentation mission:
  the algorithm must emit step events that the observatory can render, and the
  debugger breakpoint flow ("debug") should be able to land inside an algorithm
  iteration, not just at the phase boundary.
- **Candidate algorithms:** Pantelides (index reduction), maximum matching
  (augmenting paths), BLT decomposition (SCC / Tarjan), tearing (selecting tear
  variables), Newton iteration (convergence per step). Each has a natural visual
  representation (bipartite graph, incidence matrix, BLT spy plot) that can
  animate incrementally.
- **When:** this is pass-two territory — it requires the internal instrumentation
  that the monorepo move enabled. Likely starts with matching (the bipartite graph
  view already exists) or Pantelides (the most pedagogically valuable).

## 11. In-view search for Modelica identifiers

**Half delivered 2026-07-28** — the *find-and-jump* half exists for the followed
identifier. The Context Bar's Following row shows `3 of 4 in Flatten` with prev
/ next arrows; each jump opens the collapsed ancestors and scrolls the match to
the centre of the tree. Matches come from `bridge::mention_paths`, the same run
that produces `tracking.paths` in the emitted context, so the tree and Claude
cannot disagree about where an identifier appears.

What remains is the *query* half: a text field for finding something you are
**not** following. Note the ordering argument that produced this split — a search
box would have asked Doug to type an identifier the app was already displaying.
The plumbing that remains to be reused (ancestor expansion, scroll-to,
match cycling, count display) is the bulk of the work; adding a query swaps
"matches of the followed name" for "matches of typed text".

**The tree-rework design, moved here 2026-12-23 from `source-tooling-plan.md` Phase 6** (deleted;
written for the egui tree, so re-check each against the GPUI window before building). Design
first, because egui's "Reveal identifiers" checkbox was built quickly and corrected twice. Doug,
2026-07-28: *"why is that widget a checkbox instead of a button?"* — a checkbox is a mode, a button
an action. Candidates: a find-as-you-type filter that narrows to matches (with ancestors shown
for context) rather than expanding to them; noise suppression that hides provenance (`location`,
`token_number`…), roughly ten lines per identifier; a "what changed" filter collapsing the tree to
the nodes this stage changed, which answers the curriculum's core question; collapse-all and
expand-one-level. Questions to settle first: filter or expand; what the unit of a match is; and
whether narrowing what Doug sees should change what a question's context carries.

The original capture follows.


Captured 2026-07-21 (Doug). A search interaction within each stage view: type a
Modelica identifier (variable, parameter, component, equation label) and the view
scrolls to / expands / highlights where that identifier's information appears.

- **Why it matters:** the IR trees are deep and wide (especially after MSL expansion).
  Finding where `v` or `der(h)` lives in a 200-node Flatten tree, or which row of the
  incidence matrix corresponds to a particular equation, currently requires manual
  scrolling and visual scanning. A search box that jumps directly to the match removes
  that friction.
- **Relationship to #10:** this is the *within-view* complement to #10's *cross-stage*
  tracking. #10 highlights an identifier across all stages simultaneously; this idea
  is about finding it efficiently within a single view. Both share the need for an
  identifier-aware index of each view's content, but the UX is different: #10 is a
  persistent multi-view filter, this is a transient find-and-jump.
- **Sketch:** a Ctrl+F-style search bar (or a text field in the tab bar) that
  fuzzy-matches against qualified names in the current view — tree node
  keys, variable names in the flat model, equation labels, spy-plot row/column
  headers. Matching nodes auto-expand and scroll into view; matching matrix
  rows/columns highlight.
- **When:** can start independently of #10 — a single-view search is simpler and
  immediately useful.

## 13. Guided learning explorations through the Rumoca code

Captured 2026-07-21 (Doug). HRW is not merely an application — it is a **learning
instrument**. The goal is for Claude to provide guided explorations of the
mathematical and algorithmic foundations of continuous-system modeling and
simulation, using the actual Rumoca codebase as the teaching material.

- **Why it matters:** Doug is taking a **linear algebra applications** class at
  Purdue (Fall 2026, masters in robotics). The Rumoca codebase is rich with applied
  linear algebra — incidence matrices, maximum matching (transversals), BLT
  decomposition (Dulmage-Mendelsohn), index reduction (structural rank), Jacobian
  sparsity, Newton-based BDF integration (sparse LU). These are not abstract
  textbook exercises — they are algorithms running on real Modelica models, with
  observable inputs and outputs in HRW's views. A guided exploration ties
  coursework to working code: "here is the concept, here is the Rumoca function
  that implements it, here is the test model that exercises it, here is what HRW
  shows you."
- **Initial focus (Fall 2026): linear algebra.** Candidate explorations:
  - The incidence matrix as a bipartite adjacency matrix — structural rank,
    matching, and transversals (`build_incidence`, `maximum_matching`)
  - BLT decomposition as Dulmage-Mendelsohn — permuting to block triangular form,
    SCCs in the dependency graph (`build_structural_report`)
  - Index reduction as structural rank repair — Pantelides' algorithm, augmenting
    paths, the dummy-derivative funnel (`dae_prepare::*`)
  - The Jacobian — sparsity structure, conditioning, what the solver sees
    (`build_solver_sparsity_triplets`, diffsol internals)
  - Newton iteration on coupled BLT blocks — solving J·Δx = −F each step
  - Initialization as a (possibly overdetermined) linear/nonlinear system at t=0
- **Later topics:** differential equations (ODE/DAE theory, BDF methods, stability,
  stiffness), numerical methods (step-size control, error estimation, event
  detection), and control theory (transfer functions, state-space, the test models
  as control-system models).
- **Shape (to figure out):** the right delivery format — could be structured
  `docs/explorations/` walkthroughs, could be interactive sessions using HRW's
  capture→explain flow, could be annotated code labs, or a combination.
  The format should leverage Claude's ability to read the Rumoca source, point at
  specific functions and data structures, and connect them to textbook definitions.
  It should also leverage HRW's views — "open BouncingBall, click the Structural
  tab, look at the incidence matrix: this IS the bipartite adjacency matrix from
  your textbook."
- **The meta-point:** we are using Rumoca and HRW to enable Claude to help Doug
  **master the math and algorithms** of continuous-system modeling and simulation.
  Every feature decision should be evaluated against this learning mission.

## 15. Matching-as-permutation view — before and after the transversal

**Partially implemented 2026-07-22.** Matched-pair green circles now mark the
transversal diagonal on the incidence matrix. BLT block boundaries draw amber
outlines. Colors: `MATCHED_MARKER`, `BLT_BOUNDARY`. The full permuted-matrix
toggle (rows/columns reordered to put matched pairs on the diagonal) remains
deferred.

Captured 2026-07-21 (Claude, learning-driven). Show the incidence matrix **before
and after** the row/column permutation implied by maximum matching.

- **Why it matters (linear algebra):** maximum matching finds a **transversal** — a
  set of nonzeros, one per row and one per column, that defines a permutation
  matrix P. Applying P puts a nonzero on every diagonal entry. This is the
  same operation as the row/column permutation in textbook LU factorization:
  PAQ = LU. Seeing the matrix transform from scattered nonzeros to a diagonal
  makes the permutation concept concrete.
- **Sketch:** a toggle or side-by-side showing (a) the incidence matrix in its
  original equation/unknown ordering, and (b) the same matrix with rows and
  columns permuted so matched pairs sit on the diagonal. The diagonal entries
  (the transversal) are highlighted. Off-diagonal nonzeros become the "fill" that
  creates coupling — the visual seed for understanding why LU factorization cares
  about pivoting strategy.
- **Bonus:** once the matched matrix is permuted, the BLT block structure becomes
  visually obvious — the diagonal blocks in the spy-plot are the same blocks you'd
  see as dense sub-matrices along the diagonal of the permuted incidence matrix.
  This bridges the incidence view and the spy-plot view, showing they're two
  perspectives on the same decomposition.

## 17. Jacobian sparsity and conditioning view

### ⟶ RUMOCA ALREADY BUILDS AND NAMES THIS — found 2026-08-22, and it moves the item

**The note below says the numerical Jacobian "comes from diffsol during simulation — may require
instrumentation." That is out of date.** `rumoca sim --inspect` has **four** inspectors, all at the
solver IR (`crates/rumoca/src/cli.rs`, `InspectKind`):

| mode | what it answers |
|---|---|
| `structure` | matching, BLT blocks, coupled SCCs, tearing |
| **`eval`** | evaluate solver values and state derivatives at a point, **naming the non-finite ones** |
| **`jacobian`** | dense state Jacobian at `(state, t)`, **flagging singular columns and zero pivots** |
| `objective-gradient` | `d(objective)/dp`, forward sensitivity or reverse adjoint |

**`crates/rumoca-eval-solve/src/jacobian.rs` assembles `J = ∂(der(state))/∂(state)` by exact
forward-mode AD** — one unit-seed JVP per column — **not symbolically and not by finite
differences.** `JacobianReport` **names every row and column by its qualified model variable**:
rows `der(name)`, columns `name`. It flags **structurally-singular columns** (no derivative depends
on that state) and **zero pivots** (`∂der(x)/∂x = 0`), and `--format json` is supported here and
for `objective-gradient` only.

**So this item is mostly a SURFACING job, not a construction job**, which is the cheap half. What
HRW would add is the view and the provenance link, not the mathematics.

**AND THE NAMING IS THE PART THAT MATTERS FOR TEACHING.** A Jacobian entry already names two of the
user's own variables, so the chain *entry → flat equation → `connect` or component equation →
source line* is materialisable rather than hypothetical. That is the same identity discipline
`an_equation_id_names_the_same_equation_in_every_pane` already enforces across panes, extended one
stage further.

### The question that prompted the audit — Doug, 2026-08-22

Looking ahead past the ramp-up, he sketched the questions he expects to ask:

> *"Why is this partial derivative blowing up my simulation? Where did this partial derivative even
> come from? What can we do to solve this problem?"*

**Those map onto the three inspectors above almost exactly** — `jacobian` for where it came from and
whether the linearization is singular, `eval` for which value went non-finite, and the third
question is `#45`'s diagnostic mode, which is deferred.

**And it locates a real gap in the curriculum.** The nine labs run Parse → solve lowering and stop;
this question lives *after* solve lowering, in the solver. `#66` already says *"compilation is a
MEANS, and the end is simulation"* — **this is the concrete case for that claim**, and the reason
the near-term curriculum should not treat solve lowering as the finish line. Recorded there too.

### ⚠ EVERYTHING ABOVE IS READ FROM SOURCE, NOT RUN — verify before building on it

**Claude has not executed any of the four inspectors**, has not checked whether they work on this
repository's test models, and has not seen the JSON shape `--format json` emits. The claims above come
from reading `cli.rs`, `jacobian.rs` and their doc comments.

**That is a lead, not a fact** (`docs/provenance.md`), and it is exactly the footing this project
has twice had to lift things off. **Before any of it becomes a lab or a pane: run it, compare
against a real compile, and find out where it disagrees with what is written here.** The specific
claims most worth distrusting are that the inspectors accept our test models at all, and that the
names in `JacobianReport` match the names HRW's other panes use — the second is an *identity* claim,
and this repository does not settle those by reading.

### The conceptual bridge this needs, and it sits exactly at Doug's basic-calculus bar

**Note only — not a plan.** The hinge Doug's three questions turn on is the distinction the body of
this item already names, and it is the one a reader must have before any of it can land:

- **Incidence is STRUCTURAL** — does equation *i* mention unknown *j*? Doug has run this.
- **The Jacobian is NUMERICAL** — ∂fᵢ/∂xⱼ, an actual value at a point.
- **A system can have full structural rank and still be numerically singular**, because the nonzeros
  happen to cancel.

**The test model pair for it already exists and is named below**: `ProportionalLoop` against
`NonlinearLoop` — same incidence, different conditioning. **Same picture, different content** is a
teachable step from what he already knows, which is what makes it fit the bar rather than requiring
new machinery.

Captured 2026-07-21 (Claude, learning-driven). Show the **Jacobian matrix** — the
actual partial-derivative matrix the solver uses — alongside the incidence matrix,
and report its conditioning.

- **Why it matters (linear algebra):** the incidence matrix is *structural* (does
  equation i reference unknown j? yes/no). The Jacobian is *numerical* (∂fᵢ/∂xⱼ —
  the actual partial derivative value). The incidence matrix can have full
  structural rank while the Jacobian is numerically singular (the nonzeros happen
  to cancel). Understanding the difference between structural and numerical rank
  is fundamental. The condition number κ(J) tells you how sensitive the solution
  is to perturbations — directly from the linear algebra course.
- **Sketch:** a spy-plot of the Jacobian's sparsity (same canvas as incidence, but
  showing ∂fᵢ/∂xⱼ patterns — it may differ from the incidence because the solver
  works in a different variable ordering). Optionally, for small systems, show the
  actual numerical values (as a heatmap or labeled matrix). Report the condition
  number for each coupled BLT block (where Newton iterates). On hover over a
  coupled block in the spy-plot: "this 3×3 block has condition number κ = 42 —
  well-conditioned" or "κ = 1e12 — nearly singular, Newton may struggle."
- **Rumoca entry point:** `build_solver_sparsity_triplets` (public) gives the
  Jacobian sparsity in solver-column order. The actual numerical Jacobian comes
  from diffsol during simulation — may require instrumentation.
- **Test models:** ProportionalLoop (well-conditioned linear loop) vs NonlinearLoop
  (same structure, different conditioning) — same incidence, different Jacobian.

## 18. BDF step-size and order control visualization

Captured 2026-07-21 (Claude, learning-driven). During simulation, plot the BDF
integrator's **step size h(t)** and **method order k(t)** alongside the solution
trajectories.

- **Why it matters (differential equations / numerical methods):** BDF methods
  adapt both step size and order to maintain accuracy while taking the largest
  possible steps. Plotting h(t) reveals *where* the solver works hard (small steps
  = fast dynamics or events) and where it cruises (large steps = smooth solution).
  Plotting order k(t) shows the stability/accuracy trade-off the solver makes.
  For stiff problems (BenchActuator), you'd see BDF taking large steps through the
  stiff transient where RK45 would collapse to tiny steps — the visual proof of
  why implicit methods exist.
- **Sketch:** a secondary plot panel (below or beside the trajectory plot) showing
  h(t) and k(t) as time series. For comparison: a toggle to run the same model
  with RK45 and overlay its h(t) — the step-size collapse on a stiff problem is
  dramatic and immediately explains stiffness.
- **Rumoca entry point:** diffsol's `OdeSolverMethod` trait exposes step info, but
  `simulate_solve_model` returns only the resampled output grid. Instrumentation
  needed: either a callback during integration that logs (t, h, order) per step,
  or access to diffsol's `OdeSolverState`. This is a pass-two instrumentation
  target — the simulation loop is inside `rumoca-sim`.
- **Textbook link:** Hairer & Wanner, *Solving Ordinary Differential Equations II*
  (stiff problems), chapters on BDF order/step-size selection. Brenan, Campbell &
  Petzold, *Numerical Solution of Initial-Value Problems in DAEs*.

## 19. Resolver process view — scope/symbol tables and resolution steps

Captured 2026-07-22 (from pass-two-plan Arc 1). The Resolve tab today shows the
*result* — the resolved class with `def_id`s populated. Enhancement: surface the
**resolver's process** — the scope stack, symbol tables, and resolution steps that
produced those bindings.

- **Why it matters:** name resolution is one of the most complex compiler phases.
  Seeing *how* `flange_a` resolved to `def_id 27579` — which scopes were searched,
  what shadowing occurred, which imports were followed — teaches the Modelica
  scoping model and the Rumoca implementation simultaneously.
- **Rumoca entry point:** `rumoca-phase-resolve` / `rumoca-compile::Session::resolve()`.
  Scout the crate for scope/symbol-table data structures and resolution logic.
- **Also in Arc 1:** the typecheck's **dimension-evaluation steps** (how array
  dimensions are computed and checked) — scout `rumoca-phase-typecheck` for
  dimension-related internal state.

## 20. Flattening process view — connector expansion and flow-sum generation

Captured 2026-07-22 (from pass-two-plan Arc 2). The Flatten tab today shows the
flat model IR. Enhancement: surface the **flattening process** — connector expansion,
flow-sum equation generation, and modifier application as they happen.

- **Why it matters:** flattening transforms a hierarchical Modelica model into a
  flat system of equations. The key steps — expanding connectors into
  potential/flow variables, generating flow-sum equations at each connection node,
  applying modifications — are where Modelica's connect semantics become concrete
  equations. Showing this process (not just the result) explains *why* the flat
  model has the equations it does.
- **Rumoca entry point:** `rumoca-phase-flatten` (currently opaque — phases 5–9 run
  inside `compile_model_strict_reachable_with_recovery`). Scout the crate for
  connector-expansion and flow-sum-generation internals.

## 21. Event lowering process — `when` → zero-crossing construction

Captured 2026-07-22 (from pass-two-plan Arc 6). The Events tab today shows the
hybrid partitions (conditions + reinit actions). Enhancement: surface the
**lowering process** — how `when` clauses become zero-crossing functions (`f_z`)
and mode functions (`f_m`).

- **Why it matters:** the translation from Modelica's `when h <= 0` to the solver's
  zero-crossing function `f_z(x) = h(x)` with root-finding is where the hybrid
  semantics become numerical. Understanding this lowering explains event chattering,
  missed events, and the solver's event-detection machinery.
- **Rumoca entry point:** scout the DAE construction for `when`/`reinit` lowering
  and zero-crossing function assembly. The Events stage already reads the DAE's
  public fields; the process of *constructing* those fields is the target.

## 22. Exact event times and per-step Newton convergence from the solver

### ⟶ HALF BUILT, 2026-12-23: exact event times are reported; Newton convergence is not

Rumoca now reports each event the session entered Event Mode for, with its time, cause and the
roots that crossed (`MeEventRecord`, the step observer's `observe_event`, crate commit
`b478d6f16`), and HRW draws them as markers and breaks curves only at them. **The per-step Newton
convergence half is still unbuilt**, and what follows is the history of the whole idea.

### ⟶ THE DEFERRAL STANDS, BUT ITS PREMISE IS NOW PARTLY OUT OF DATE — 2026-08-22

**The deferral below rests on the simulator being immature, and that judgement is Doug's to revise,
not Claude's.** What has changed is only the *evidence*: `rumoca sim --inspect` ships **four**
solver-IR inspectors, including one that names non-finite values at a point and one that assembles
the state Jacobian by exact forward-mode AD and flags singular columns and zero pivots — see
**`#17`**, which carries the audit. **That is a more mature diagnostic surface than "immature and
not yet functional" implies**, and it is the surface this item would build on.

**It does NOT establish that the integrator is trustworthy**, which is what Doug's deferral was
actually about, and nothing here re-opens the item. Recorded so that when he does revisit it, the
starting point is measured rather than remembered.

**DEFERRED 2026-07-29 (Doug) — pending simulator maturity.** *"So far as I can
tell, the simulator used by Rumoca is immature and not yet functional. So, I
don't want to waste time or effort on stuff like simulation animations now.
Ultimately, my greatest interest might be the simulation view as I have many
ideas there. But for now, I want to focus on stuff where we are confident that
the underlying Rumoca machinery works correctly and reliably."*

So: **not a candidate for instrumentation work, despite being the last obvious
replay-shaped algorithm.** Revisit when the simulator is trustworthy, and note
Doug expects this to become his *highest*-interest area eventually — the deferral
is about readiness, not value.

**How we will know when to revisit — measure it, do not estimate it.** What is
known today is narrow: `worker_simulate_runs_bouncing_ball` and
`single_inertia_simulates_to_a_correct_trajectory` pass, so simple test models
work. That is entirely compatible with failing on stiff, high-index or
event-heavy models, which is where Doug's judgement comes from. #43 makes the
question answerable rather than arguable: **System Modeler simulates the same
test model and the trajectories get diffed.** A standing differential test over the
test-model corpus would turn "so far as I can tell" into a number, and tell us the
month this becomes worth building. Cheap, and it is the same machinery #4 needs.

Captured 2026-07-22 (from pass-two-plan Arc 7). Two solver-internal data streams
not yet surfaced:

- **Exact event times:** `StepUntilOutcome::RootFound { t_root }` exists internally
  in diffsol/rumoca-sim. Surfacing it would replace the heuristic step-mode
  break-detection with exact event locations, and enable plotting event markers on
  the time axis.
- **Newton convergence per step:** for each implicit BDF step, the Newton solver
  iterates to convergence. Logging iteration count and residual norm per step
  reveals where the solver struggles — the same coupled BLT blocks that the
  structural view highlights.

These complement idea #18 (BDF step-size/order) — together they give a complete
picture of what the solver is doing at each time step.

- **Rumoca entry point:** `rumoca-sim::simulate_solve_model` and the diffsol
  integration loop. Instrumentation needed: a per-step callback or post-hoc
  log that records (t, h, order, newton_iters, event_detected).

## 23. Dedicated performance review cycle (when needed)

Captured 2026-07-22 (Doug + Claude). The tech-debt sweep already catches
performance items incidentally (it found per-frame `from_report` re-parsing,
per-frame `Path::exists()`, and per-frame `layout_no_wrap` — all fixed). A
**dedicated** performance review with profiling is not yet warranted: the app is
small, egui's 16ms frame budget has headroom, and compilation/simulation run on
the worker thread.

- **When to revisit:** (a) test models grow large enough that the tree inspector or
  custom views lag visibly (likely trigger: MSL-heavy models with deep IR trees),
  (b) instrumentation hooks add measurable overhead to compilation (noticeable
  when comparing instrumented vs upstream Rumoca), or (c) simulation plotting
  with many variables or long time series causes frame drops.
- **What it would look like:** an occasional pass with
  `cargo flamegraph` or `perf` on a representative test model, looking for hot
  spots in the UI thread. Focus areas: tree rendering (deep/wide JSON), canvas
  painting (large matrices), and channel throughput (many `CompileProgress`
  messages per compile).
- **For now:** let the phase-boundary tech-debt sweep catch performance issues as they
  surface — it has a good track record.

## 26. VS Code extension integration: Trace / Debug / Debug-shortcut

Captured 2026-07-23 (Doug). **High-priority learning infrastructure.** Extend the
existing Rumoca VS Code extension (`packages/vscode`, publisher JamesGoppert) with
three capabilities that complete HRW's point → observe → understand → ask loop by
bridging from the Modelica source (where Doug thinks) to HRW (where Doug observes)
to the debugger (where Doug verifies understanding).

**This is one of the highest-value features on the backlog.** It directly serves the
learning mission (charter §1) by maximizing both axes of the multiplicative
pair — context identification (right-click on a Modelica identifier is the most
natural starting point) × context-sensitive explanation (the traced/debugged state
is the richest possible context for Claude to explain).

### Capability 1: "Trace this identifier"

Right-click on a Modelica identifier in VS Code → select "Trace this identifier" →
HRW highlights that identifier's contribution to **every stage view** across the
entire pipeline:

- **Parse:** the AST node for the identifier
- **Resolve:** the `DefId` assigned to it
- **Instantiate:** the instance with modifications applied
- **Typecheck:** the `TypeId` assigned
- **Flatten:** the qualified name(s) it becomes, the equations it appears in
- **DAE:** the variable classification (state / algebraic / parameter / …)
- **Structural:** the row/column in the incidence matrix, the matching assignment
- **Index reduction:** whether it was differentiated or demoted
- **Initialization:** its IC plan entry
- **Events:** any event conditions it participates in
- **Solve lowering:** its solver variable slot
- **Simulation:** its time-series plot highlighted

This is the cross-stage identifier tracking (idea #10) initiated from the most
natural starting point — the Modelica source itself, not the HRW UI.

### Capability 2: "Debug this identifier"

Right-click on a Modelica identifier → select "Debug this identifier" → the
extension sets **conditional breakpoints** in Rumoca compiler phase code so the
debugger breaks when that specific identifier is being processed:

- Breakpoint in `rumoca-phase-resolve` conditioned on the identifier name
- Breakpoint in `rumoca-phase-flatten` conditioned on the qualified name
- Breakpoint in `rumoca-phase-structural` conditioned on the variable index
- (etc., one per phase where the identifier is transformed)

This lets Doug single-step through the compiler *while it processes a specific
variable*, not just at phase boundaries. Combined with HRW's live algorithm
animations, he sees the compiler's internal state update as it touches his
chosen identifier.

### Capability 3: "Debug" shortcut (from idea #25) — ✅ DELIVERED

**Delivered 2026-07-24** as the HRW Debugger Bridge extension (`hrw/vscode-extension/`).
After capturing an IR field in HRW, type `debug` in Claude chat → a conditional
breakpoint appears in the **already-running** debug session without restart.
Breakpoints accumulate per model. See idea #25 and `docs/debug-set-sites.md`.

### Technical approach

All three capabilities share the same infrastructure:

1. **IPC channel:** the VS Code extension watches a signal file (e.g.
   `.hrw-bridge/trace-request.json` or `.hrw-bridge/breakpoint-request.json`).
   HRW or Claude writes to the file; the extension reads it and acts.
2. **VS Code extension API:**
   - `vscode.debug.addBreakpoints()` for the debug shortcut and debug-this-identifier
   - Communication with HRW (via the same bridge file protocol) for trace-this
3. **Existing extension:** the Rumoca extension (`packages/vscode`) already
   provides Modelica language support via LSP. It has **no debugger integration
   today** — no `vscode.debug` usage, no `contributes.debuggers` in
   `package.json`. The extension is TypeScript, ~3860 lines in `extension.ts`.
   Adding context-menu items and debug API calls is straightforward VS Code
   extension development.

### The complete learning workflow

With all three capabilities:

1. **Read** the Modelica source in VS Code
2. **Trace** an identifier through the full pipeline (VS Code → HRW highlights)
3. **Debug** the compiler processing that identifier (VS Code sets conditional
   breakpoints, live-stepping with HRW animations)
4. **Ask** Claude what you're seeing (capture → explain flow)
5. **Debug** additional breakpoints without restarting (mid-session discovery)

This is the full realization of the vision's four-layer system: textbook theory
→ Rumoca code → HRW visualization → Claude explanation, all initiated from a
right-click on a Modelica identifier.

### Considerations

- **Upstream relationship:** this is James Goppert's extension. Extending it
  means either forking or proposing a PR — a different contribution relationship
  than the Rumoca compiler itself. The HRW-specific additions should be designed
  as general Rumoca tooling (useful to any Rumoca user, not just HRW), consistent
  with the upstreaming goal.
- **TypeScript:** the extension is TypeScript, a different language from the rest
  of HRW/Rumoca. Doug would need basic TypeScript familiarity to maintain it.
- **Sequencing:** the curriculum design should come first — it will clarify which
  identifiers, which test models, and which phases are most important to trace/debug,
  informing the priority of which capabilities to build first.

### Related ideas

- **#10 Cross-stage identifier tracking** — trace-this-identifier is #10 initiated
  from the Modelica source instead of the HRW UI
- **#25 Live breakpoint arming** — the debug shortcut is capability 3, subsumed here
- **#9 Animated algorithm stepping** — debug-this-identifier syncs with live
  algorithm animations

## 30. Live solver stepping via LiveTrace — real-time solver animation

Captured 2026-07-24 (Claude, from Phase 3 planning). The Phase 3 solver stepping
implementation (#29) uses the simpler path: post-hoc data recorded in `SimResult`
and plotted after simulation completes. This idea captures the **richer alternative**:
streaming per-step data via the `LiveTrace` pattern (the same `Arc<Mutex<Vec<F>>>`
buffer used by matching and Tarjan animations) so the solver's progress is visible
**in real time** as the simulation runs.

- **Why it matters:** the matching and Tarjan animations are HRW's most powerful
  teaching tools — watching an algorithm step-by-step, seeing each decision as it
  happens, is qualitatively different from viewing the result after the fact. The
  same applies to the BDF solver: watching the step size shrink in real time as the
  solver hits a stiff region, seeing Newton iterations climb step by step, makes the
  adaptive control theory visceral in a way a post-hoc plot cannot.
- **What it enables beyond #29:**
  1. **Real-time animation:** the solver diagnostics plot updates live as the
     simulation runs, scrolling the time axis forward. For slow simulations
     (BenchActuator with tight tolerances), the learner watches the solver work.
  2. **Pause / step / resume:** using the LiveTrace frame-delay mechanism, the
     simulation can be paused at any step. The learner examines the current state
     (which BLT block is being solved, what the Jacobian looks like, what the
     residual norm is), then advances one step. This is the solver analogue of
     single-stepping through matching's augmenting paths.
  3. **Debugger synchronization:** with `live_trace_breakpoint()` called after each
     solver step, a VS Code breakpoint in the simulation loop would stop at each
     step while HRW shows the corresponding solver state — the same mechanism
     that makes the matching animation debugger-driveable.
  4. **Dual-solver comparison:** run the same model with BDF and RK45 simultaneously,
     streaming both step-size histories to overlaid live plots. The stiffness
     story (BDF cruising with large steps while RK45 collapses to tiny ones)
     unfolds in real time.
- **Implementation sketch:**
  1. Define `SolverStepFrame { t, h, order, newton_iters, residual_norm,
     event_detected, step_accepted }`.
  2. Add `live: Option<&LiveTrace<SolverStepFrame>>` parameter to
     `simulate_state_targets()` in `rumoca-eval-solve/src/sim_driver.rs`.
  3. After each `backend.step()`, push a frame. The frame-delay mechanism
     throttles the push rate for debugger-friendly stepping.
  4. In HRW, the worker thread creates a `LiveTrace`, passes it to the
     simulation, and the UI polls `snapshot()` to update the diagnostics plot
     each frame — the same pattern as `MatchingAnimation::start_live()`.
- **Why deferred:** the simpler post-hoc approach (#29 implementation) delivers
  the core learning value (seeing where the solver struggled) without the
  threading complexity of LiveTrace integration into the simulation path. The
  post-hoc plots are the right foundation — once they exist and prove
  pedagogically valuable, upgrading to live streaming is a well-scoped increment.
- **Depends on:** #29 (the post-hoc diagnostics data model and plots exist first).
- **Relates to:** #9 (animated algorithm stepping — this is the simulation-domain
  instance), #18 (BDF step-size/order — subsumed by #29 + this), #22 (Newton
  convergence — the per-step detail this provides).

## 31. Revisit all simulator functionality when Rumoca's simulator matures

### ⟶ WHAT THE SIMULATION ERA WILL PROBABLY LOOK LIKE — Doug, 2026-08-22, recorded not scheduled

**Doug, sketching the arc past the ramp-up:** *"When we move on to simulation, we will probably
repeat the same kind of feature work that we did for compilation. We will probably discover that
simulation requires much more UI support than does compilation. And we will probably discover that
we need to implement new kinds of support for specimens. For example, the ability to edit
parameters."*

**Three notes on that, none of them a plan.**

**1. THE UI PREDICTION IS RIGHT, AND THE REASON IS A DIMENSION, NOT A QUANTITY.** Compilation is a
sequence of **discrete artifacts** — one IR per phase, ~ten phases, each inspectable after the fact
and static once produced. Simulation adds **time, and iteration within time**: step size, order,
Newton iterations per step, event detection and location, Jacobian re-evaluation — thousands of
steps each with internal state. **That is not "more views", it is a different kind of view**:
scrubbing, filtering, aggregation, and above all *"take me to the step where it went wrong."* None
of HRW's compilation panes has that shape.

**2. EXPECT THE INVERSE BURDEN FROM COMPILATION, which is why "the same kind of feature work" may
mislead.** For compilation, HRW had to **build the observation** — Rumoca exposed each phase's
*result* and not its *process*, which is the reason the capture scopes exist and the reason HRW
moved in-workspace at all. **For simulation, Rumoca already ships four solver-IR inspectors**
(`#17`). So the likely shape is **less instrumentation work and more UI work** — the opposite
allocation, and it matches Doug's own prediction for a reason.

**3. PARAMETER EDITING HAS A CONSTRAINT ALREADY ON THE BOOKS, worth knowing before it is designed.**
Test models carry `experiment` annotations, and **charter §4.3 makes those part of the System Modeler
differential-test contract** — identical solver tolerances and initial conditions, or the comparison
means nothing. **So interactive parameter editing must not write back into those annotations.** The
right shape already has a precedent: `#48` ruled that `t_end` changes **at the call site**, never in
the annotation, precisely because the annotation is a protocol rather than a setting. Parameter
editing wants the same separation — **a live overlay on top of the committed protocol, not an edit
to it.**

Captured 2026-07-24 (Doug). Rumoca's simulator (diffsol BDF + RK45) is not yet
reliable enough for production use. The compiler pipeline is solid and productive
for learning, but the simulator needs upstream improvement before HRW's
simulation-related features can deliver their full value.

- **What to revisit:** all simulation-dependent functionality — the trajectory
  plot, solver diagnostics (#29), solver stepping (#30), convergence narratives
  (#1), event-time analysis (#22), Jacobian conditioning (#17), and the
  BDF step-size/order study (#18). The infrastructure is in place (instrumentation
  committed, diagnostics plot built) but the underlying solver results may not be
  trustworthy.
- **Interim discipline:** simulate test models in Wolfram System Modeler as the
  ground-truth reference. Use System Modeler results for learning and trajectory
  comparison. Rumoca's simulation tab remains useful for studying Rumoca's solver
  *behavior* (what it does, even when wrong), but System Modeler is the
  authoritative tool until Rumoca catches up.
- **When:** revisit when upstream Rumoca improves its solver (diffsol upgrade,
  better event handling, or alternative backends). Monitor the upstream issue
  tracker and release notes.
- **Relates to:** #29 (solver stepping), #30 (live stepping), #1 (convergence
  narratives), #17 (Jacobian), #18 (BDF), #22 (events).

## 38. Syntax highlighting for canvas-painted axis labels

Captured 2026-07-27 (Doug). HRW now renders Modelica text under one rule —
foreground carries syntax, background carries relationship — in the model
source view, the equation sheet, and both columns of the Flatten source map
(`source_view::ModelicaText`). Two places still render Modelica as flat,
uncoloured text and so break that rule:

- **Incidence / spy-plot row labels** — equation texts drawn as matrix axis
  labels (`draw_matrix_axis_labels` in `lib.rs`).
- **Tarjan node labels** — equation texts drawn on graph nodes
  (`tarjan_anim::draw_graph`).

- **Why it is not a quick change:** these are `painter.text` calls on a canvas,
  not egui widgets. Per-token colour means laying out each run, measuring it,
  and placing the pieces at computed x-offsets by hand — inside code that
  already handles zoom thresholds, label truncation, and (for column labels)
  -45° rotation. A `Painter::galley` built from a `LayoutJob` gets the colours
  for free and would probably be the way in, since a galley can be positioned
  and rotated as a unit.
- **Worth weighing first:** these labels are small and often truncated at low
  zoom. Colour may add less here than in the full-width views, and truncated
  fragments are exactly where syntax colouring is least meaningful. Consider
  applying it only above the existing label zoom threshold.

**Relates to:** the colour rule recorded in `DECISIONS.md` (2026-07-27) and
`source-tooling-plan.md` (deleted 2026-12-23).

**That plan's Phase 7, moved here 2026-12-23:** do this together with *following from a canvas*
(hit-testing row and column labels, spy-plot blocks, Tarjan nodes and reduction rows, each
setting the followed identifier through the one entry point the other views use), because both
need a label to become a laid-out, measured, hit-testable run instead of one text call. Doing
them separately rewrites the same code twice. Written for egui's painter; re-check against the
GPUI window first.

---

## 43. Three platforms, three questions — Wolfram and System Modeler as answer channels

> **A TRACK, not a sequence step** *(2026-08-01, Doug)*. This was step 4 of the work sequence
> and gated the corpus list. It has been taken off the sequence entirely — see `../CLAUDE.md`.
>
> **Why it was never a dependency.** The conflation was mine: *#43* is mostly a **practice** —
> independence, the division of labour between the three platforms, and the standing *oracle
> first, then Rumoca* rule. What the sequence called "the oracle test" is a sub-part: a
> systematic Rumoca-vs-System-Modeler sweep producing a **report**. Once findings live in
> [`upstream-issues.md`](upstream-issues.md) and the corpus list merely shows a column, that
> sub-part's coupling to HRW feature work is **one column** — which the list handles by
> construction, since it already reads two reports.
>
> **The practice half is already in use** and needs no build: it settled `IncompatibleConnect`
> (upstream issue 2), and two fixture labs route through it.
>
> **Where the value actually is:** Doug's education — an independent implementation that can
> adjudicate, which is exactly why *oracle first* exists as a rule; it corrects Claude's bias
> toward blaming its own test model. And **upstream**, where
> [`upstream-strategy.md`](upstream-strategy.md) calls differential testing against a commercial
> Modelica implementation *the rarest thing Doug brings*, and something a volunteer project
> cannot cheaply do for itself.
>
> **One constraint survives, because it is free:** *if* an oracle report is ever produced it must
> emit the same `name` join key as the survey and fidelity reports
> ([`reports.md`](reports.md)). That binds the **oracle's** design, not the list's, and
> retrofitting it later would cost the join.

### THE ORACLE RECIPE, AND CLAUDE CAN RUN IT HIMSELF — 2026-09-04

**This is the part every other document points here for**, and until 2026-09-04 the recipe
implied Doug driving the System Modeler GUI. He does not have to. The Wolfram MCP server on
this machine reaches System Modeler 15.0, so an adjudication is three lines:

```wl
probe = Import["c:/…/RcStartProbe.mo", "MO"];   (* returns a SystemModel *)
sim   = SystemModelSimulate[probe, 1];          (* second arg is t_end *)
sim["C.v"] /@ {0., 0.1, 1.}                     (* a function of time, sample it *)
```

**It resolves the MSL.** `RcCircuit`, `RcStartProbe` and `CompliantDrive` — the last using
`Rotational.Components.{Inertia, SpringDamper, IdealGear}` and `Electrical.Analog.*` — all
imported and simulated with no library setup. Scratch models under
`.hrw-bridge/scratch-models/` work, so a question can be answered on a model written minutes ago.

**Useful queries beyond a trajectory:** `sim[{"VariableNames", "C.*"}]`,
`model["InitialValues"]`, `model["SystemEquations"]`, and
`SystemModelSimulateSensitivity` for parameter sensitivities.

**A MULTI-CLASS FILE NEEDS THE MODEL NAMED, and the failure is silent** *(2026-09-19)*.
`Import[…, "MO"]` returns **the LAST class in the file**, so a 5-class file whose model sits
first simulated `Gnd` — a ground with two variables — and reported it as a
`SystemModelSimulationData` with no complaint until a variable lookup failed. **HRW took the
FIRST class** (`ast.classes.keys().next()`) until 2026-12-25, when it took Rumoca's inference and
a model chooser instead (`rumoca_compile::parsing::infer_model_candidates`). Name it instead, which works after the import registers the classes:

```wl
Import["c:/…/ConnRc.mo", "MO"];          (* registers every class in the file *)
sim = SystemModelSimulate["ConnRc", 1];  (* name the model, do not pass the Import result *)
sim["ModelName"]                          (* confirm you simulated what you meant *)
```

**Check `sim["ModelName"]` whenever the file holds more than one class** — it is the cheap guard
against adjudicating the wrong model, which looks exactly like a successful oracle run.

**What this changes about the standing rule.** *Oracle first, then Rumoca* was worth its
friction and now has almost none — **so there is no longer an excuse for concluding anything
from a Rumoca result alone.** On the day this was found it converted a
reproduced-but-arguable initialization defect into an adjudicated one in about a minute
([`upstream-issues.md`](upstream-issues.md)), and it validated a candidate test model's
dynamics — `omega = 32.35 rad/s` against a hand-calculated 32.4 — which is the expensive
half of authoring one.

**The oracle-first rule exists to correct a specific bias**: Claude blaming his own test model
rather than the compiler. Cheapness does not retire the bias, so run the oracle *before*
theorising, not after a theory needs support.

Requested 2026-07-29 (Doug), extending #42 beyond HRW:

> I want you to view HRW as a platform for answering my questions, when you
> believe that your response would be best delivered as something like an ad hoc
> lab instead of as text here in this conversation. Also […] I want you to view
> Wolfram System Modeler and Wolfram desktop app as platforms for answering
> questions where the responses would be best delivered there.

### The point is independence, not extra channels

Claude flagged a structural weakness earlier the same day: under the #41
arrangement Claude is author, maintainer, primary reader **and** judge of what is
true — four roles with no outside check, and said Cellier's problems were the only
mitigation. That was too pessimistic. Two more exist, and both are already
installed:

- **Wolfram Desktop computes.** When Claude claims a block is well-conditioned,
  or a matrix has rank 6, or a Jacobian is singular where the incidence pattern
  says otherwise — that can be *computed* rather than asserted. "Emitter correct,
  reasoner supplements", finally applicable to Claude's own mathematical claims.
- **System Modeler is an independent implementation.** If Rumoca and System
  Modeler disagree about a test model, one of them is wrong and neither Doug nor
  Claude gets a vote. That is the strongest check in the whole setup.

### The division of labour

| Platform | The question it answers |
| --- | --- |
| **Wolfram Desktop** | What *should* happen — the mathematics, computed exactly |
| **HRW / Rumoca** | How *this* compiler does it — the process, step by step |
| **System Modeler** | What a *mature independent* implementation actually gets |

Three different questions. Not redundancy.

### Verified capability status (2026-07-29 — run, not assumed)

Both are **live today** through the Wolfram MCP tools; this is not aspirational.

- Kernel: **Wolfram 15.0.0 for Microsoft Windows**, responding to
  `mcp__Wolfram__WolframLanguageEvaluator`. `MatrixRank`, `RowReduce`, `Det` all
  work — the linear algebra Cellier-style structural work needs.
- `mcp__Wolfram__WriteNotebook` writes a `.nb` to disk from markdown; `ReadNotebook`
  reads one back. So a notebook is a deliverable answer format.
- **System Modeler is reachable from the same kernel** — `SystemModel` is in the
  `System`` ` context and models load, compile and simulate.

**Working incantations, recorded because they cost four attempts to find.** The
obvious accessor forms fail with `SystemModelSimulationData::urvs`:

```wolfram
sim = SystemModelSimulate[
    SystemModel["Modelica.Electrical.Analog.Examples.CauerLowPassAnalog"], {0, 60}];
sim["StateVariables"]                  (* {"C1.v","C4.v","C5.v","L1.i","L2.i"} *)
v = sim["C1.v", TargetUnits -> None];  (* returns a Function of time *)
v[2.0]                                 (* 0.49473283090381587 *)
```

`sim["ValuesAtTime", t]["var"]` and `sim["ValuesAtTime"[t]]["var"]` both fail —
use `sim["var", TargetUnits -> None]` and apply the resulting function to a time.
Note also that a short horizon can return all zeros legitimately (that model's
step source starts late); check against a horizon where the response is
non-trivial before concluding anything is broken.

**Asking the oracle "does System Modeler accept this model?" (recorded 2026-07-29,
after four wrong attempts).**

```wolfram
Import["C:\...\hrw\test-models\IncompatibleConnect.mo"]  (* -> SystemModel["IncompatibleConnect", True] *)
SystemModelSimulate["IncompatibleConnect", {0, 1}]
(* Head is SystemModelSimulationData -> accepted.
   Head stays SystemModelSimulate + a ::bld message -> rejected, and the
   ::bldl message carries SM's reason. *)
```

Dead ends, so nobody repeats them: `SystemModel[sourceString]` fails (it takes a
model *name*, not source — `Import` is what registers a `.mo` file), and
`SystemModelValidate[name]` returns **unevaluated** rather than a verdict. The
practical oracle is "does it build", read off `SystemModelSimulate`'s head plus its
messages.

### Two consequences

**It unblocks the differential test.** The charter's System Modeler round-trip has
been deferred since Arcs 1-2 as a close-out chore nobody wanted (see #4). Under
this framing it stops being a chore: *"is Rumoca right about this?"* is a
**question**, and System Modeler is where the answer gets delivered. Chores get
deferred; answers do not. The comparison is now mechanical — simulate the same
test model both ways and diff the state trajectories.

**It is where the linear algebra connects.** #17 wants Jacobian sparsity and
conditioning, and the structural-vs-numerical rank distinction — a matrix can have
full *structural* rank while being numerically singular. HRW can show the
incidence pattern; only Mathematica can show the rank actually collapsing on the
same small system. That connection is currently unmakeable, and it is the
explicit link to Doug's Fall 2026 linear algebra course.

### Disciplines Claude owes, extending #42's

1. **Text is the default.** The medium follows the question's nature. If "what is
   a dummy derivative?" starts returning a notebook, this has made Claude worse.
2. **Never hand over unevaluated Wolfram code as if it were a result.** Claude
   writes Wolfram Language less reliably than Rust, and a notebook on Doug's
   machine looks authoritative whether or not it is right. The evaluator exists —
   use it before delivering, every time. The four-attempt accessor hunt above is
   the argument for this rule, not against it.
3. **The #41 ledger records the medium.** "The tearing animation" and "the rank
   computation" are different facts about how Doug learns, and a ledger that
   drops the medium loses half of "what unlocked it".

### Standing practice: oracle first, then Rumoca

Set 2026-07-29 (Doug), after the failure-path audit produced two upstream bugs:

> Please make full use of that SystemModeler oracle in any way which might help you.
> Likewise for using Wolfram desktop.

**The reason that matters most is a bias, not a check.** Without an independent
implementation, Claude's default when an authored test model behaves unexpectedly is to
**blame the test model** — which reads as humility and *systematically destroys findings*,
because every Rumoca bug then looks like a bad test model. `IncompatibleConnect` failed at
the wrong phase and the tempting move was "my test model must be wrong, adjust it", which
would have deleted upstream issue #2. **The oracle corrects Claude's error attribution.**

1. **Before concluding anything from Rumoca's behaviour on an authored test model**, ask
   System Modeler whether it accepts the model (recipe above).
2. **Read SM's message for *which kind* of error it is** — a second opinion on which phase
   *should* catch it. `UnderdeterminedShaft` was authored expecting a structural failure,
   failed at DAE construction, and SM was never asked where it thought the error was.
3. **Interpret the disagreement.** The readings are not interchangeable:

   | System Modeler | Rumoca | Reading |
   |---|---|---|
   | rejects | accepts | **Rumoca bug** — file it (`docs/upstream-issues.md`) |
   | accepts | rejects | **Rumoca bug**, other direction — a valid model refused |
   | accepts | accepts | the test model is valid Modelica and **tests nothing** |
   | rejects | rejects | a **good failure test model** — now compare the two diagnoses |

**Wolfram Desktop, same spirit — and one use not yet tried.** Beyond computing claims
instead of asserting them: **derive the ground truth symbolically and check Rumoca against
it.** For a constrained mechanism, work out the constraint equations and the
differentiation index in Mathematica, then see whether Pantelides arrives at the same
answer. That is an oracle for the *mathematics* rather than for another implementation, and
it aims straight at the robotics and linear-algebra goals. Pairs naturally with #5.

### Caveat

The Wolfram MCP connection is interactive-session-bound and may be absent in
headless or scheduled runs. Fine for working sessions; do not build anything
unattended that depends on it.

**Relates to:** #42 (Answers — same idea, HRW as the channel), #41 (the
ledger), #17 (Jacobian conditioning — the clearest Mathematica use), #4 (the
deferred differential test, now reframed), `user-wolfram-tools` and
`user-linear-algebra-learning` in Claude's memory.

---

## 45. Diagnostic mode — explaining why *Doug's own* model failed

### ⟶ RE-RAISED AS A POSSIBLE LONG-TERM PURPOSE, AND DELIBERATELY DEFERRED — 2026-08-22

**Doug, looking ahead before the connections re-run:** *"after I've ramped up, then you and I might
treat HRW as the starting point for a much more interesting project: using HRW to diagnose and
correct simulation failures."* He noted the project had no long-term scope at all — the name is
literally the ramp-up goal — and that working together had changed his estimate of what was possible.

**His ruling the same day: *"I don't want to make charter changes now. For now, I am still ignorant
and so intend to work with HRW and you to reduce my ignorance during the months ahead."*** So this
is **not** active work and **not** a scope change. It is recorded here only so a later session
neither forgets it nor mistakes it for a live direction.

**AND IT IS LESS SPECULATIVE THAN IT LOOKS, found the same day — see `#17`.** `rumoca sim --inspect`
already **names the non-finite values** at an evaluation point and **flags structurally-singular
columns and zero pivots** in a state Jacobian whose rows and columns carry the user's own variable
names. **Those are facts the compiler REPORTS, not inferences Claude would make** — which is exactly
the line a diagnostic product has to hold, and the same line `absence is stated, never filled`
already draws. The crux below is unchanged: distinguishing *"your model is wrong"* from *"Rumoca
cannot handle it"* still needs the oracle, because no amount of naming settles that one.

**Two things to carry if it is ever taken up.** *(1)* It would be a **charter amendment**, changing
purpose and scope, because standing rules derive from the current one — `DO NOT optimise HRW to
widen test scope` rests on *"HRW is an education project, not a production tool"*, and a diagnostic
product would pull against it. *(2)* **The prerequisites are already named below and are not
built**: the oracle (#43) is a *requirement*, not a nice-to-have, and the corpus contains almost no
failures — the 2026-08-04 sweep produced **0 of 2,614 rows carrying a failure message**, so the
failure paths a diagnostic product lives on are the least-exercised code here. **#46 comes first.**

Raised 2026-07-29 (Doug), after the rank-deficiency lab:

> Your ability to leverage HRW when answering my questions means that HRW could have
> production value. For example, I might attempt to compile a specimen which I had
> authored, see that the structural phase had failed for my specimen and then ask you
> to explain the failure in the structural phase.

### Why this is a different question shape

**Educational:** the test model is known-good and authored to exhibit a phenomenon. The
question is *why does the compiler do this*, and the answer is explanatory. "`f_x[46]`
is unmatched" is a satisfying answer.

**Diagnostic:** Doug wrote the model, it failed, and the question is *what is wrong
with my model*. The answer has to be **actionable and point at his source** — "the
`connect()` on line 23 ties two positions together, so `phi` is over-determined" —
not at an IR node he did not write.

This use case will probably arrive **before** the Cellier problems do. Authoring
Modelica that fails to compile is the normal experience of writing Modelica, and a
robotics student modelling a mechanism will do it constantly.

### Audit of what HRW emits today (2026-07-29, quick pass — verify before relying)

- **Structural singular — ✅ AUDITED AND FIXED 2026-07-29.** *(Bullet corrected
  2026-08-01: it still read "the spans are dropped" while step 1 of the Sketch below
  recorded the fix. Two halves of one idea disagreeing is worse than either being
  wrong, because whichever is read first wins.)*

  `structural_error_to_json` emitted `n_equations`, `n_unknowns`, `n_matched`,
  `rank_deficiency`, `unmatched_equations`, `unmatched_unknowns` and `guidance`, but
  **dropped `unmatched_unknown_spans`** — which `StructuralError::Singular` carries
  precisely so the failure is traceable back to source. Rumoca handed over the
  traceability and HRW dropped it on the floor.

  **Now emitted** as `unmatched_unknown_locations` (line, column, excerpt, and the
  source `line_text`), turning "unknown `emf.p.v`" into "line N of your model". Full
  detail, including the wrong `rank_deficiency` the work uncovered, in **step 1 of the
  Sketch**.
- **DAE construction — ✅ AUDITED AND FIXED 2026-07-29.** It was the worst of the lot:
  the arm returned a bare `Stage::info("flatten succeeded; DAE construction failed
  (later arc)")` **while `error`, `error_code` and `diagnostics` sat in scope, unused.**
  Rumoca says *"unbalanced model: 2 equations, 3 unknowns (balance = -1)"* with code
  `rumoca::todae::ED001`, and HRW said none of it — making the **most common Modelica
  authoring error** the least informative failure in the pipeline.

  Now emits `kind: "dae_construction"` with the message verbatim, the error code, any
  diagnostics, and — parsed defensively — `n_equations`, `n_unknowns`, `balance`, plus a
  `reading` saying which *direction* the imbalance runs (the actionable half). Promoted
  from `info` to a real error, since `last_successful_stage` keys on `note_is_error` and
  flatten was otherwise still counting as the furthest good stage.

  **The counts are parsed from the display string**, because `rumoca-compile`
  stringifies the typed `ToDaeError::Unbalanced { equations, unknowns, balance }` at its
  boundary (`error: format!("{error}")`). The parse yields **absent, never wrong** — a
  reworded message loses the extras and cannot invent a number — and
  `an_unbalanced_model_reports_its_balance` fails loudly if the wording moves.
  **Upstream candidate:** preserve the typed error through that boundary. A compiler
  discarding its own structured error data is worse for every consumer, not just HRW
  (`project-engage-rumoca-community`).

  Test model: **`UnbalancedShaft.mo`**, marked DO NOT FIX per #46's convention.

- **Resolve / typecheck / flatten — ✅ AUDITED 2026-07-29.** Three test models authored to
  break each path (`UndefinedRef`, `DimensionMismatch`, `IncompatibleConnect`, all marked
  DO NOT FIX). The audit found something far more serious than a missing span, plus the
  missing spans.

  **1. A broken test model poisoned the next compile — FIXED.** Name resolution runs over
  the *whole session*, not the requested model, and a test model that failed to resolve
  leaves errors in the session's resolved-state cache. Reproduced with a fresh session
  and MSL loaded: `CapacitorLoop` clean, then `UndefinedRef`, then `CapacitorLoop`
  again — and the third compile reported `unresolved component reference: 'missingGain'`,
  a name appearing **only in `UndefinedRef.mo`**, byte-identical to the second run's
  error. In the app: load a broken model, then a good one, and the good one looks broken
  *with the other file's error*. **That is the priority-1 failure** — it would have
  Claude diagnosing the wrong model.

  `remove_document` does **not** clear it, despite
  `apply_document_removal_at_revision` calling
  `invalidate_resolved_state(CacheInvalidationCause::DocumentRemoval)`. Rebuilding the
  session does. Mitigation: rebuild when the previous compile failed to resolve — the
  only mechanism *measured* to work, and guarded so the MSL reparse is paid only when it
  buys correctness. `a_broken_test_model_does_not_poison_the_next_compile` pins it with a
  fresh `WorkerState` so it cannot pass by accident of test ordering.

  **Upstream issue ([#1](upstream-issues.md)):** the root cause is inside Rumoca's resolved-state cache —
  `remove_document` invalidates and yet a stale resolve failure survives. Reproduction
  above; filable for `project-engage-rumoca-community`. Not guessed at here.

  **2. `Diagnostic::labels` was dropped by every diagnostic emitter — FIXED.**
  `rumoca_core::Diagnostic` carries `labels: Vec<Label>`, each a `Span` plus a message
  marking exactly where the error is ("equation assignment here"). Every emitter
  serialized `severity`, `code`, `message`, `notes` and **not `labels`.** One shared
  `diagnostics_to_json(diags, source)` now resolves them through `span_to_location`, used
  by resolve, typecheck, flatten *and* DAE construction — four emitters, one helper,
  three of which previously had their own copy of the serialization.

  A label pointing into a *library* file resolves to `null` rather than a wrong line,
  which is why MSL warnings carry no location and the model's own error does.

  **3. The resolve payload was ~99% MSL noise — FIXED.** `format!("{e:#}")` concatenated
  ~39 items, ~38 of them library deprecation warnings, the model's real error **last**:
  the signal was the final 2% of a 2000-character string.

  Now uses **`compile_model_diagnostics`** — a public, model-scoped API returning real
  `Diagnostic`s — partitioned by **`severity`**. Nothing is pattern-matched out of message
  text, so no wording change can filter away a real error. Measured on `UndefinedRef`:
  **34 diagnostics in, 1 error out** — `ER002 unresolved component reference:
  'missingGain'` at **line 9, column 7**, `y = missingGain * time;`. Warnings are kept but
  deduplicated: 33 collapse to 13 distinct. `message` is still emitted verbatim, so
  nothing is lost.

  `DimensionMismatch` likewise: **line 11**, `small = big;`, `ET002 array dimension
  mismatch: expected [2], found [3]`.

  **4. A test model landed on the wrong phase — recorded, not tweaked away.**
  `IncompatibleConnect` was authored for the *flatten* path: `connect()` between
  connectors whose member sets differ (`PinA` has `v` and a flow `i`; `PinB` has only
  `v`), which MLS §9.3 makes a type-compatibility error. **Rumoca accepts it** and the
  model instead fails at *structural analysis* as singular.

  Per #46 that is a finding rather than a test model to keep adjusting. But it is also
  exactly the case that cannot be adjudicated from inside HRW: either MLS permits this and
  the test model is wrong, or **Rumoca is missing a validation** and this is an upstream
  bug. **System Modeler is the arbiter** — see #45 step 4.

  *(An earlier version of the test model had the connectors at file scope, making three
  top-level classes, and the reachable-closure pipeline then returned **no result at
  all** — exercising nothing. Nesting them fixed that; the note is in the test model.)*

### Audit policy (set 2026-07-29, after Doug asked which we were doing)

**Audit narrowly and fix immediately. Never stockpile findings.**

An audit is a mechanical scan of current code, so **it regenerates** — which by the
project's own storage rule (`hrw-works-with-claude-not-without`) means recording its
*conclusions* buys almost nothing and costs staleness. The durable artifact is the
**fix**. And the priority order in `docs/tech-debt.md` says these are *pre-emptive*: the
cheapest moment to close a gap is while nothing is blocked by it.

When the scope is genuinely too large to close in one pass, record **the scope**
("this path is unaudited") and **not the conclusions** ("this path lacks X"). A scope
note is honest about being unverified; a recorded conclusion pretends to knowledge and
is indistinguishable from a verified fact three months later.

**Priority note:** a missing span forces Claude to guess *where* in Doug's source the
problem is, which is priority 1 in `docs/tech-debt.md`'s ordering — above lab holes.

### The part that makes the System Modeler oracle load-bearing

When a hand-authored model fails, there are **two possible causes**: the model is
wrong, or **Rumoca cannot handle it.** Rumoca is not a production compiler. Those two
are indistinguishable from inside HRW, and telling Doug "your model is wrong" when the
truth is "Rumoca is incomplete" would be a confident wrong answer of the worst kind —
he would go and rewrite a correct model.

**#43's oracle is the only way to tell them apart.** Compile the same source in System
Modeler: if it succeeds there and fails here, the bug is Rumoca's. That elevates the
oracle from a nice-to-have to a **requirement of diagnostic mode**, and it gives the
long-deferred differential test (#4) its real motivation.

It is also the path by which HRW starts producing **upstream bug reports** for
CogniPilot, which is a stated goal — a Rumoca-only failure on a model System Modeler
accepts is exactly a filable issue.

### Sketch

1. ✅ **Emit `unmatched_unknown_spans`** — **DONE 2026-07-29.**
   `structural_error_to_json` now emits `unmatched_unknown_locations`: per unmatched
   unknown, its `line`, `column`, `excerpt`, and **`line_text`** — the source line,
   quotable straight back at Doug. `span_to_location` counts newlines and uses
   `from_utf8_lossy`, so a test model containing non-ASCII cannot panic (an em-dash in a
   description string crashed the lexer this way on 2026-07-27).

   **Verified on `CapacitorLoop`:** unmatched unknown `gnd.p.i` resolves to **line 9,
   `connect(src.n, gnd.p);`** — the physically meaningful line, not merely a line. A
   capacitor straight across an ideal source leaves the ground branch current
   undetermined, and that is where the connect is written.

   **The test model used is `CapacitorLoop`**, chosen because it fails structurally *and
   stays failed* after index reduction. `MotorWithBrake` and `Drivetrain` are also
   singular but get rescued, so neither is a diagnostic case — the distinction between
   "high-index" and "ill-posed" is exactly what a diagnosis has to make.

   **A wrong number found while doing it, and fixed.** `rank_deficiency` was computed
   from the *incidence passed in* rather than from the error's own counts, and
   `index_reduction_stage` passes the **raw** incidence while its error describes the
   **reduced** system. `CapacitorLoop` therefore reported a deficiency of **7** (14 raw
   equations minus 7 reduced matches) where the truth is 1. Claude would have read that
   and repeated it — the priority-1 failure mode, arriving with data behind it.
   `rank_deficiency_is_consistent_with_its_own_counts` now pins it.

   **Also learned, for step 2's audit:** a model with a genuinely *missing* equation
   never reaches structural analysis. Rumoca catches it at **DAE construction** ("flatten
   succeeded; DAE construction failed"), which is earlier and more specific — good
   compiler behaviour, but it means the most common authoring error of all lands on a
   failure path whose payload has *not* been audited yet. Start step 2 there.
2. **Audit the remaining failure payloads** for source location; add spans where Rumoca
   has them and widen visibility where it does not.

   **This is the only open item in #45, and it is narrower than it was written**
   *(scoped 2026-08-01)*. Five paths are already audited above, so what is left is:

   | Phase | Audited? |
   |---|---|
   | structural singular, DAE construction, resolve, typecheck, flatten | ✅ 2026-07-29 |
   | **parse, instantiate, index reduction, initialization, events, solve lowering, simulation** | **not yet** |

   **Do this through #46, not separately.** #46 authors a failure test model per phase,
   and a payload cannot be audited without a model that reaches that failure — so the
   test model is the prerequisite, and auditing the payload is what you do the moment it
   exists. Two tasks with one body of work.

   **Start at DAE construction's neighbours.** The 2026-07-29 audit found that a model
   with a genuinely *missing* equation never reaches structural analysis — Rumoca
   catches it earlier and more specifically at DAE construction. Good compiler
   behaviour, and a warning that the most common authoring errors land on early paths
   rather than the dramatic late ones.
2b. ✅ **Highlight the blamed source line** — **DONE 2026-07-29.** The test model source
   view tints a blamed line and colours its line number, with a hover saying why. Plus
   `hrw://source[/<line>]`, so a lab can *point* at the line instead of quoting it.

   **The design condition is the interesting part: only a model index reduction cannot
   rescue gets its source blamed.** `MotorWithBrake` is structurally singular too, has
   an unmatched unknown, and has a source line for it — and it is a perfectly good
   model. Painting its `connect()` as a problem would teach the exact opposite of the
   lesson the Structural/IndexReduction contrast exists to teach.
   `only_an_unrescuable_model_gets_its_source_blamed` pins it, including the case where
   an unknown has no span at all (manufactured and solver-vector variables) and so
   contributes no blamed line rather than a bogus one.

   Rendering choices made *because Claude cannot see the result*: the highlight is
   painted **over** the row at low alpha rather than behind it (a `Frame` fill looks
   cleaner but adds margins), and a blamed line is marked by **colouring its line
   number** rather than adding a gutter glyph (which would widen the column and shift
   every line). Both alternatives risk a layout regression, which is precisely the class
   of defect Claude has no way to notice — see `project-labs-multiply-testing`.

3. ✅ **A "why did this fail?" capture** — **DONE 2026-07-29.** `focus.json` gains a
   `pipeline_failure` section carrying the failing stage, its summary, its full `error`
   payload, and the downstream stages that will read as "not reached".

   > **Superseded 2026-11-05, and the paragraph below is why.** *"The first failing
   > stage"* was implemented as the first stage with `outcome != Ok`, which conflates
   > **flagged-and-continued** with **stopped** — so `Drivetrain`, which simulates, was
   > reported as having failed at Structural. `pipeline_flags` now carries that case and
   > `pipeline_failure` is reserved for a genuine stop. The reasoning below is still the
   > right reasoning *for a real failure*; it was the selector that was wrong, not the
   > principle. See `docs/tech-debt.md`.

   **The first failing stage, not the current one.** A failure cascades, so the earliest
   error is the cause and everything after it is a consequence. A capture naming
   whichever stage Doug happens to be looking at would routinely name a consequence —
   the wrong answer to "why doesn't this work?". Both askings of the CapacitorLoop
   question were answered by reading stage files directly, because the capture never
   mentioned that anything had failed; it worked only because Doug named the stage
   himself. Someone under deadline pressure says "it doesn't work".

   Absent rather than present-and-empty on a clean compile, so "nothing failed" cannot
   be confused with "the field was not populated".

   **Bug found and fixed while doing it:** `failure_context` run `StageKind::ALL`,
   which ends with `Simulation` — a tab, not a compilation stage, and
   `StageBundle::get()` *panics* on it. Three existing tests caught it. There is now a
   `StageKind::COMPILATION` list with a comment on the trap, because it is easy to fall
   into and silent until something calls `get`.
4. ✅ **Oracle comparison on demand** — **DONE 2026-07-29**, and it settled a real
   question on its first use. Needed no HRW code, exactly as predicted; what it needed
   was the working incantation, now recorded in #43.

   **First verdict: a Rumoca bug.** `IncompatibleConnect` connects `PinA` (members `v`
   and a flow `i`) to `PinB` (member `v` only). MLS §9.3 requires connected connectors
   to be type-compatible.

   - **System Modeler: REJECTS.** `SystemModelSimulate` fails to build with
     `"Incompatible types. 'a ... 'b' has type 'PinB'."`
   - **Rumoca: ACCEPTS.** The model flattens, and the problem only surfaces later as a
     structural singularity — a misleading diagnosis for what is a type error at the
     `connect()`.

   So the test model was right and Rumoca is wrong. **Note the validation already
   exists** — `validate_type_compatibility` in
   `crates/rumoca-phase-flatten/src/connections/mod.rs:671`, reached when
   `strict_connection_validation` is on, which HRW sets. So this is not a missing check
   but a check that **did not fire for this case**; the likely suspects are
   `get_validation_var_info` returning `None` for one side, or `canonical_type_id`
   collapsing the two connector types together.

   **Upstream issue [#2](upstream-issues.md)** (the first being the
   resolved-state cache not clearing on `remove_document`). Both were found by auditing,
   both adjudicated rather than guessed, and this one has an independent implementation
   as the witness — which is the strongest form of bug report available.

**Relates to:** #43 (the oracle, now load-bearing), #4 (the differential test, now
motivated), #42 (a diagnostic answer will often want a lab), the priority order in
`docs/tech-debt.md`, and `project-engage-rumoca-community` — Rumoca-only failures are
upstream issues.

---

## 46. A failure test model + lab for every compiler phase

> ### ⟶ AND IT IS NOW LOAD-BEARING FOR DOUG'S STATED GOAL — 2026-08-22
>
> **This item already had two justifications — F10's absence clause has nothing to act on, and a
> phase that only ever succeeds cannot be diagnosed. It has a third now, and it is the strongest.**
>
> Doug stated his end goal on 2026-08-22: *"I intend to be the guy that those engineers call for
> help"* with simulation problems they cannot troubleshoot (`#66`, *compilation is a MEANS*).
>
> **What makes someone that person is not only knowing the mechanism — it is having seen enough
> failures to recognise shapes. That is a different skill, and only one of the two is currently
> being trained.** Every test model here is authored to work, the 2026-08-04 sweep produced **0 of
> 2,614 rows carrying a failure message**, and the failure paths remain the least-exercised code in
> HRW. **A curriculum built entirely on working models trains diagnosis of nothing.**
>
> So this stops being one idea among many. **It is the item that supplies the failure experience the
> goal requires**, and it is a prerequisite for `#45` (diagnostic mode) for the same reason.

> ### ⟶ DO THIS BEFORE THE NEXT LARGE FIDELITY RUN
>
> **Doug, 2026-08-05**, on reading the run that finished that morning. It is a gate, not a
> preference, and the reason is measured rather than argued:
>
> **0 of 2,614 rows carried a failure message, and no MSL model produces an empty stage** — five
> partial/abstract classes were tested, one per kind, and every one populated all eleven. So
> **F10's absence clause, the only one of its three that is not near-tautological, had nothing
> to act on.** Its zero covers the provenance clauses and nothing else.
>
> **Absence is a property of failing compiles, and the corpus has none.** Re-running the same
> 2,626 models costs ~8.5 hours and re-confirms the same narrow zero. **This idea is what turns
> that zero into coverage**, and it is small-scale work that lands in the ~90-second pre-commit
> suite rather than needing the watchdog at all.
>
> ### ✅ The first one is done — `OverDeterminedShaft`, 2026-08-17
>
> **Found while converting `dae-construction.md`:** every unbalanced test model in the corpus
> reported `balance = -1`, so the lab read the sign as informative while only the negative half
> was testable.
>
> **Built the same day.** `SingleInertia` plus `w = der(phi)` — nine lines, and it reports
> `unbalanced model: 3 equations, 2 unknowns (balance = 1)` with the reading *"more equations than
> unknowns — something is determined twice"*. It needed no new lab, only Station 6 of
> `dae-construction.md`.
>
> **The surplus equation is deliberately consistent**, which is the design rather than an
> accident: it says exactly what an earlier equation said, so there is nothing to contradict — and
> the model is rejected anyway, because the balance check is arithmetic on counts and never asks
> whether the surplus agrees. A contradictory equation would blur *"one too many"* with *"these
> disagree"*, which are different diagnoses needing different fixes.
>
> **What this establishes for the rest of #46:** a failure test model can be nine lines and can
> retire a whole class of untestable prose. The remaining phases are worth the same treatment.
>
> Recorded in [`fidelity-plan.md`](fidelity-plan.md) ("F10's first corpus run") and in the run
> policy in [`../CLAUDE.md`](../CLAUDE.md).

Requested 2026-07-29 (Doug), after the `CapacitorLoop`/`RcCircuit` contrast lab:

> I could imagine giving you a task of creating a bunch of new specimens and labs to
> demonstrate failure in each compiler phase. I'd bet that you would identify and fix
> gaps and bugs while completing that task.

### Why this works — the mechanism, stated exactly

**A bug is a violated expectation.** A lab supplies Doug's expectation, which is why
he catches *rendered* defects while being led (#42). **Authoring a test model supplies
Claude's expectation**, which is why Claude catches *logical* ones: writing a model
means predicting where and how it should fail, and a prediction is falsifiable in a way
that reading code is not.

Evidence, all from 2026-07-29 and all found this way rather than by inspection:

| Finding | The expectation that exposed it |
| --- | --- |
| `rank_deficiency` reported **7** where the truth was **1** | an 8/8/7 system must be one short; the emitted number contradicted arithmetic |
| A missing-equation model fails at **DAE construction**, not structural analysis | `UnderdeterminedShaft` was authored expecting a structural failure |
| Claude's "single-nonzero column is a single point of failure" claim was **wrong** | the same column in `RcCircuit` has one nonzero and matches fine |

**Two of those three were Claude's errors, not HRW's.** That is the point rather than a
caveat: Claude's confident wrong answers are the failure mode Doug can least easily
catch, and this task attacks them.

### What to build

A test model per failure mode, each with a `purpose.md` and a lab that runs its
diagnosis. Known coverage as of 2026-07-29:

| Phase | Failure to exhibit | Status |
|---|---|---|
| Parse | syntax error | to author (trivial) |
| Resolve | unresolvable name | to author |
| Instantiate | conditional / inner-outer problem | to author, shape unclear |
| Typecheck | dimension or unit mismatch | to author |
| Flatten | incompatible connectors (`strict_connection_validation`) | to author |
| DAE construction | unbalanced — a declared variable with no equation | **shape known** (see #45); no test model yet |
| Structural | singular *and unrescuable* | ✅ `CapacitorLoop` |
| Index reduction | still singular after the funnel | ✅ `CapacitorLoop` (same test model, later stage) |
| Initialization | over-determined initial conditions | ✅ `OverInitRc` |
| Events | ? | **may be impossible to fail deliberately — finding either way** |
| Solve lowering | ? | same |
| Simulation | divergence / convergence failure | **deferred** — simulator maturity (#22) |

"One per phase" is a coverage sketch, **not a quota.** A phase that turns out to have no
authorable failure mode is a *result*: it means either the phase cannot fail
independently, or its failures are always reported by a neighbour.

### Three things this task must get right

1. **A test model landing on the wrong phase is a finding, not a failed attempt.**
   `UnderdeterminedShaft` was written to fail at structural analysis and failed at DAE
   construction instead — good compiler behaviour, and a fact about Rumoca that Claude
   would have guessed wrong. **Record it; do not silently retry until the test model
   lands where predicted.** Silently retrying converts findings into wasted effort.

2. **Failure test models are corpus liabilities and need marking.** A deliberately broken
   model in `test-models/` invites a future session to "fix" it, and breaks any
   "everything compiles" expectation. They belong in the **curated** set (they are
   durable and deliberate, not scratch — see #42's split), but each needs its
   `purpose.md` and its `// purpose:` line to say **DO NOT FIX** and name the phase it
   is meant to break. `UnderdeterminedShaft` was deleted on 2026-07-29 partly for want
   of this convention.

3. **#43's oracle is a prerequisite, not an extra — and it runs FIRST.** Deliberately
   writing invalid models raises the question every time: *is the model invalid for the
   reason intended, or is Rumoca simply rejecting something valid?* Claude cannot settle
   that from inside HRW, and its default when it cannot is to blame its own test model —
   destroying exactly the findings this task exists to produce. See #43's "oracle first,
   then Rumoca" for the practice and the four readings of a disagreement.
   Doug: *"in case you doubt your expectations, you have available to you SystemModeler
   and Wolfram desktop to check your specimen."* Compile each test model in System
   Modeler: a model **SM accepts and Rumoca rejects** is a Rumoca bug and a filable
   upstream issue (`project-engage-rumoca-community`); a model both reject is a good
   failure test model. Do this **before** writing the lab, or the lab may teach a
   Rumoca defect as though it were Modelica semantics.

### Expected yield

Gaps in the failure payloads (#45 step 2), wrong or missing numbers of the
`rank_deficiency` species, absent source spans on the resolve/typecheck/flatten paths,
and lab holes wherever a diagnosis needs a view that does not exist. Log each as it
appears — in the lab-holes table for HRW gaps, and upstream for Rumoca ones.

**Relates to:** #45 (diagnostic mode — this is how it gets exercised), #43 (the oracle),
#42 (labs, and the curated/scratch split), #4 (the differential test), and
`docs/tech-debt.md`'s priority order.

---

## 50. ~~Measure test code coverage~~ — CONSIDERED AND DECLINED

Raised by Doug 2026-07-30, examined, and **not pursued**. Recorded so it is not proposed
afresh, and so the reasoning is available if circumstances change.

### The evidence that settled it

Fourteen defects found on 2026-07-30, classified by whether coverage could have found
them — that is, "code that exists, no test executes it, and it is wrong":

| Category | Count | Found by coverage? |
|---|---|---|
| Missing code — a guard or feature that did not exist | 5 | **No.** Coverage cannot measure absent code |
| Executed code doing the wrong thing | 5 | **No.** All ran every frame |
| Documentation and lab text | 2 | No |
| A `#[test]` attribute silently lost | 1 | No — the clippy count caught it |
| Claude's own new tool being wrong | 1 | No |

**Zero in the only category coverage detects.**

### Two reasons it is structurally misleading *here*

1. **`app.rs` is ~9,000 lines of egui paint closures Claude cannot drive.** Coverage would
   report them uncovered, correctly, and unactionably — their real testing mechanism is
   the fixture labs, which no coverage tool can see. The figure would be permanently
   depressed by design.
2. **Coverage measures execution, not verification.** A line run by a test that asserts
   nothing counts as covered. A coverage *target* would push toward the tests that raise
   it cheapest, which are exactly the vacuous ones this project keeps having to catch.

### The carve-out that defeated itself

Claude wanted one measurement to check whether its frequent *"test-verified"* claims are
honest. Coverage answers that **badly**, for the reason just given. The instrument that
actually answers it is **stating the verification boundary explicitly** — "this is
test-verified, that is not, and here is which" — which is already standard practice on
every commit. A percentage would be a worse answer to the one question it was wanted for.

### The honest limit of this decision

The sample is biased: 2026-07-30 was **new-feature work**, where missing-code bugs
dominate. Coverage's category — *old code, never exercised, silently wrong* — is a slow
failure mode a one-day sample cannot show, and there is some evidence it is live here (a
`#[test]` attribute vanished, the sibling of code quietly ceasing to be tested).

**Revisit if** the project shifts from building to maintaining, or if a bug is ever traced
to logic no test had run. Until then, Doug's own rule decides it: attention is the scarce
resource, and a coverage report competes directly with running a lab — which has a
measured yield of nine bugs in a day.

**Relates to:** #49 (narrow fixture labs), `project-labs-multiply-testing` in Claude's
memory, and `docs/tech-debt.md`'s priority order.

---

## 53. The corpus shift — MSL as the example source, and what it does to test models, lookup and curriculum

Agreed with Doug 2026-07-31, once the survey existed and it became clear what it enables.
**#51 predicted the corpus; this is what having it measured actually changes.**

The survey (`tools/survey_msl.rs`, `docs/reports/msl-survey.csv`) records outcome and IR shape for
all **2,626** MSL models, of which **557 reach a solvable system**. That turns the corpus from
"a pile of models we could compile" into **a catalogue searchable by the thing we care about**.

### Do test models still belong in the repo? Yes — with a narrowed role

They are **no longer the breadth corpus**; MSL is. But four things MSL structurally cannot do:

- **Carry an expectation.** #51's insight, and it survives: an MSL example *predicts nothing*,
  so a pass teaches nothing. An authored test model predicts where it will fail, and **the
  surprise is the finding**. Breadth and insight are different products.
- **Fail on purpose.** MSL is known-good and contains no model authored to fail at flatten
  with a connector mismatch. `IncompatibleConnect`, `UndefinedRef`, `DimensionMismatch` and
  `OverInitRc` are deliberate failures, and **F9 has no data without them**.
- **Be minimal.** `ProportionalLoop` has 3 equations. Learning tearing, a 3-equation loop is
  comprehensible; MSL's largest coupled block has **64 variables** and teaches nothing on
  first encounter. Pedagogical minimality is a property MSL does not offer at all.
- **Stay still.** A test model does not change when MSL is upgraded, which matters for a
  reproducer attached to an upstream issue.

**So the policy is a burden of proof, not a purge.** A *new* test model must answer *"why can
MSL not provide this?"*, and there are exactly three good answers: it must fail, it must be
minimal, or it is a bug reproducer. Existing test models stay.

### Lookup: query the catalogue by IR shape

The columns already support it. Real answers from the first full survey:

| Want to study | The data answers |
|---|---|
| a large algebraic loop (tearing) | `Electrical.Machines.…SwitchingDcDc`, `PowerConverters.…HBridge_R` — 64-variable blocks |
| connection expansion at scale | `Electrical.Analog.Examples.Lines.SmoothStep` — **365** connection equations |
| the Pantelides funnel firing | 78 models; largest `DCMachines.DCPM_Drive` at 666 equations |
| a deep component hierarchy | `StateGraph.Examples.ControlledTanks` — depth 6 |

**This changes the working relationship with the corpus.** "Show me a real model where index
reduction does something" stops being a request Claude fulfils by *authoring* one, and becomes
a **query**. That is a large reduction in Claude's ability to bias the evidence by choosing
convenient examples.

### The model list and the example list are the same widget

#52 already noted Test mode is Specimen mode with a different list source. **Lookup makes that
literal:** a "specimen" stops being *a file in the repo* and becomes *a row you can open*,
which `WorkerState::compile_model_by_name` now makes possible.

One list widget, three sources:

1. `test-models/` — curated, minimal, some deliberately failing
2. `.hrw-bridge/scratch-models/` — Claude's scratch probes, ephemeral by construction
3. **the survey — 2,626 MSL models**, filterable by shape

~~Worth building the filter *before* deciding the two modes should merge: the merge may turn
out to be obvious once the list is shared, or obviously wrong.~~

**Decided 2026-08-01, and it was obvious: they merge.** Doug questioned whether Test mode
should exist at all, and the answer is no — *mode* is the wrong unit, because Test mode's
interaction loop **is** Specimen mode's. See #52, which now records the reasoning and what to
build instead. **The filter-first sequencing survives the decision**: the filter is required
either way, so it stays the thing to build while the rest is still cheap to reverse.

### A difficulty ladder, ordered by measured complexity

The most interesting consequence. For any phenomenon HRW has a view for, the survey can order
examples by how hard they are:

| Rung | Model | Largest coupled block |
|---|---|---|
| 1 | `ProportionalLoop` (authored, minimal) | 3 |
| … | MSL models, measured | 8, 15, 30 |
| top | `SwitchingDcDc` | 64 |

**Ordered by measured IR complexity rather than by Claude's guess about what is hard.** That is
the same shift as everywhere else in this work: from judgement to measurement.

**And the tension it must not cross.** `feedback-curriculum-emerges-from-reading` says do not
front-run the curriculum — it emerges from Doug reading Cellier and from Q&A finding friction.
A generated ladder does **not** violate that, and the distinction is worth keeping sharp:

> The ladder does not choose **what** to teach. It orders **examples** for a topic already
> chosen.

A syllabus generated from IR statistics would be exactly the front-running that rule forbids.
An ordering of candidate models, once Doug has decided he is studying tearing, is a lookup aid.
Keep it on the right side of that line.

### Ad hoc / just-in-time curricula (Doug, 2026-07-31)

The ladder above was one ordering — by measured complexity. Doug generalised it, and the
generalisation is the load-bearing part:

> There are so many potential curriculums, each depending upon my interest at the moment. For
> example, I might want to focus on CS and performance concerns and so request an ad hoc
> curriculum which explains and demonstrates what you highlighted in your "where does the time
> go" table. Ad hoc / just-in-time curriculums is a powerful idea.

**There is not one curriculum. There is one corpus and an unbounded number of paths through
it**, and which path is right depends on what Doug wants to understand *today*.

| Today's interest | The ordering it wants | The column that provides it |
|---|---|---|
| tearing | coupled-block size, ascending | `largest_coupled` |
| **CS and performance** | **cost against system size** | **per-phase timings (#54 Part B)** |
| hybrid systems | event conditions, smallest first | `n_event_conditions` |
| connection semantics | connection equations | `n_connect_eq` |
| how compilers fail | failure phase and cause | `outcome`, `message` |
| high-index DAEs | rescued-by-reduction, by size | `index_reduced`, `n_equations` |

### The design conclusion: do NOT build a curriculum feature

This is the part worth getting right, because the obvious move is wrong.

A curriculum is a **verb**, not a noun. It is an utterance — *"run me from the simplest
algebraic loop to the hardest, explaining what tearing does at each"* — and HRW's whole
premise is that Claude supplies the verb while HRW supplies an exact noun
(`docs/context-assembly.md` (deleted 2026-12-23), `hrw-works-with-claude-not-without`).

So the thing to build is **query surface**, not lesson storage:

- **Build:** filters and orderings over the corpus, so any axis is reachable by mouse.
- **Do not build:** a "curriculum" object, a lesson sequence, a progress tracker, stored
  narration per rung.

A *stored* curriculum is regenerable prose that nothing checks — the exact defect that
retired 1,632 lines of test model narrative and the end-to-end lab's prose
(`feedback-learning-over-polish`, [[store what cannot be regenerated]]). An **ad hoc** one
cannot rot, because it does not persist. That is not a compromise; it is strictly better.

### Why this satisfies "curriculum emerges from reading" rather than violating it

`feedback-curriculum-emerges-from-reading` warns against front-running the curriculum. A
generated ladder could look like exactly that, so the line matters:

> **A curriculum generated on request is emergence, not front-running.** The request *is* the
> emergence — Doug's current interest is the input, not Claude's guess about what he should
> want next.

Front-running would be deciding in advance that lesson 3 is tearing. Answering "I want to
understand where the time goes" with an ordered set of real models is the opposite: it is the
curriculum arriving *because* a question did.

### What this needs that does not exist yet

1. ~~**Query axes over the corpus**~~ — **built 2026-08-01**: `survey::matches_filter`,
   case-insensitive over name and outcome, terms ANDed. **Sorting is still absent**, and no
   axis reaches beyond the survey's own columns. <!-- unbuilt: survey::sort_rows -->

   *(This entry read "does not exist yet" until 2026-08-02, and its tag passed the whole time
   — because the tag named `survey_filter` while the function shipped as `matches_filter`. **A
   tag that resolves nothing is indistinguishable from a claim that is still true**, so the
   checker was green on a stale claim. Name the symbol as it will actually be spelled, or the
   tag checks nothing.)*
2. **Per-phase timings**, for the performance curriculum specifically — #54 Part B, and the
   worker already logs them, so it is aggregation rather than instrumentation.
3. **Nothing else.** The curriculum itself is an utterance, and utterances need no schema.

### What to build (small, in this order)

1. **A filter/sort over the survey rows** in Test mode's list — no new data, just a view.
   **This is the enabler for every ad hoc curriculum**, not merely for lookup.
2. **A saved-query notion**, so "models with a coupled block between 8 and 20" is nameable and
   re-runnable rather than retyped.
3. **Per-phase timings** (#54 Part B) — the one axis the corpus does not yet carry, and the
   one a CS/performance curriculum needs.
4. **No curriculum object.** The ladder is a sort order; the teaching is an utterance.

**Relates to:** #51 (the corpus), #52 (Test mode), #46 (failure test models),
`docs/reports.md`, and the test model rules in `CLAUDE.md` that this narrows.

---

## 54. Where the time goes — a performance profile, for a maintainer AND for Doug

Doug, 2026-07-31, watching the survey and fidelity runs produce timing data as a byproduct:

> We're gathering lots of useful statistics which a rumoca maintainer might appreciate having
> in a performance report of some kind. […] Also, some of the statistics are interesting to me
> as a student of this stuff. I would be grateful to gain an understanding of where the
> performance costs are in the phases and their algorithms.

**Two reports from one measurement, and the difference is not the data — it is the framing.**

### The framing inversion, which is the whole reason this is one idea and not two

HRW deliberately calls `compile_model_strict_reachable_uncached_with_recovery`: an observatory
must actually *run* the phases, so the cache is off by design. That single fact points in
opposite directions for the two audiences:

| | Cold compile is… |
|---|---|
| **For a maintainer** | a **caveat** that must lead the report. Their users hit a warm cache; our numbers are worst case by construction, and a report that omits this deserves to be dismissed. |
| **For Doug** | the **point**. He wants to know what the *algorithm* costs, not what the cache saves. |

Same measurement, opposite emphasis. Neither report can quietly reuse the other's prose.

### How to frame it — settled 2026-08-01

**Not** *"here is what your compiler costs"*, which invites defensiveness. Instead:

> *"Here is what materialising every IR costs, measured across your standard library."*

Rumoca's README states as a design emphasis *"explicit compiler phases and IR boundaries"* and
*"reusable symbolic outputs rather than a single closed execution path"*. **A project that
chose that trade has already accepted that materialising IR costs something.** HRW pays it
maximally — ten stage trees per model — so the 50-170x measured below is *the price of looking
at everything*, a fact about the trade rather than a criticism.

For an interoperability layer, that number is **design data**: it says what a downstream
consumer pays to hold all the IR at once, which is what Julia/SciML, CasADi or a code
generator would be doing. See `docs/upstream-strategy.md` § "The alignment argument".

### Part A — the upstream performance profile (a zero-adoption-cost gift)

Three findings worth a maintainer's afternoon, per `docs/upstream-strategy.md`'s ordering:

- **The cost of full IR materialisation — NOT yet cleanly measured.** The obvious comparison
  (survey 5-15 s versus HRW ~900 s on the same models) is **contaminated**: the survey *caps
  index reduction above 800 equations and skips it*, while HRW runs the funnel
  unconditionally. So the gap mixes HRW's extraction overhead with a Rumoca phase the survey
  never ran. **Separating them needs either an uncapped survey pass on those models, or the
  `Index reduction` line from the per-phase log**, which now records phases individually.
  Until then there is no publishable ratio — see `docs/upstream-strategy.md`.
- **A performance cliff with a named cause.** The whole MSL compiles in ~38 minutes; adding
  index reduction made **four models consume 97 minutes** (the Spice3 four-bit-adder family,
  2,477-10,175 equations). Superlinear in system size, with the models to reproduce it. That
  is actionable in a way "Rumoca is slow" is not.
- **Session memory growth across compiles** — likely the most valuable, because nobody finds
  it without a batch run. One session reached **8.3 GB committed over 2,626 compiles**.
  `Session` is plainly built for language-server use (`update_document`,
  `namespace_index_query`, incremental caches), where growth across compiles matters a great
  deal. **Record it as an observation needing their confirmation, not a measured leak rate**:
  committed memory was watched, allocations were not.
- **Nondeterministic diagnostics** — already `docs/upstream-issues.md` #3.

**What to exclude:** stage IR sizes. `BalancingDelta` at 17.2 MB is *HRW's serialisation* of
their IR, not their cost. Including it would be measuring ourselves and billing them — the
same attribution discipline the capability map needs.

### HRW's costs are paid INSIDE the phase windows — so the phase log cannot attribute them

Established 2026-08-01, from Doug's question *"are the HRW costs paid at phase boundaries and
not during execution of phases?"*

**Inside.** Every stage's timing window encloses HRW's own work, not just Rumoca's:

```rust
log(LogLevel::StageStart, "Index reduction");
let t = Instant::now();
let (stage, frames) = index_reduction_stage(result, &source);   // <-- all of it
log(LogLevel::StageEnd, format!("Index reduction ({:.1}ms)", t.elapsed()...));
```

`index_reduction_stage` clones the DAE, runs Rumoca's
`index_reduce_for_structural_analysis`, builds the structural report, **serialises the whole
thing to JSON**, and records the animation frames — all before the clock stops. `Resolve` is
the same shape, enclosing `extract_class`, `build_def_index`, `instantiate_and_typecheck` and
`record_connection_frames`.

**Consequence, and it corrects a claim made an hour earlier:** `Index reduction: 500 s` means
*Pantelides plus HRW's serialisation of its result*, and nothing in the log tells them apart.
The per-phase log gives **phase attribution**, never **HRW-versus-Rumoca attribution**.

### The control group already exists: `survey_msl --only-skipped`

Built on 2026-07-31 to close the 2.7% coverage gap left by the reduction cap. It turns out to
be the missing experiment as well, because it runs **exactly the capped models, uncapped,
through `Session` directly with no HRW extraction**:

| Run | Measures |
|---|---|
| `survey_msl --only-skipped` | Rumoca's cost **including** index reduction |
| HRW's compile path on the same models | the same, **plus** HRW's extraction |
| **difference** | **HRW's overhead, cleanly attributed** |

**This is the number to have before publishing any ratio.** The retracted "50-170x" figure
compared a capped survey against an uncapped HRW path and called the difference overhead.

**Cost:** those 71 models uncapped include the Spice3 family, so it is the multi-hour run
already logged as optional part 2 of the survey. Its value has changed: it is no longer only a
coverage exercise, it is the control group for the whole performance question — which makes it
considerably more worth doing than when it was filed.

**Sequencing:** behind the fidelity retry. Completing the corpus matters more, and the two
compete for the same machine.

### Part B — the student's version: measured cost against theoretical complexity

The half Doug asked for, and the more interesting one. **HRW already logs per-stage
milliseconds** (`worker.rs`, `LogLevel::StageEnd`), so this is *aggregation*, not new
instrumentation — the numbers are being thrown away, not missing.

Per-phase cost across a corpus answers "where does the time go". But the sharper exercise is
one level down, comparing **what the algorithm is supposed to cost** against **what it does
cost**:

| Algorithm | Theoretical | What measuring it would teach |
|---|---|---|
| Matching (Kuhn) | O(V·E) worst case | how close real incidence matrices get to the worst case — usually nowhere near, and *why* is the lesson |
| Tarjan SCC | O(V+E) | should be flatly linear; a deviation means the graph build dominates, not the SCC |
| Tearing | greedy per coupled block | cost follows block size, and the largest block in the MSL is **64** — so tearing is cheap *because the blocks are small*, which is itself a fact about physical models |
| Pantelides / index reduction | iterative, superlinear here | the measured cliff. Why it is superlinear is a real question with a real answer |

**This is a way to learn the algorithms that reading cannot give**: a complexity bound is a
claim about behaviour, and the corpus is 2,626 chances to check it. It also sits correctly
with `feedback-curriculum-emerges-from-reading` — Doug asked the question, so it is emergent,
not front-run.

### What to build (small, and mostly already there)

1. **Aggregate the per-stage timings the worker already logs** into the survey row or a
   sibling report. No new instrumentation.
2. **Plot cost against a shape column** — `n_equations`, `largest_coupled`, `n_functions` —
   which is how a complexity claim becomes checkable.
3. **Separate the two reports** at the point of writing, never by editing one into the other.

**Relates to:** #51 (the corpus), #53 (lookup and the ladder — the same data, ordered for
teaching), `docs/upstream-strategy.md` (deliverable ordering, attribution),
`docs/upstream-issues.md` #3.

---

## 55. Size-aware batching for the fidelity sweep — measured, and deliberately deferred

Raised and then argued against by Claude on 2026-07-31; Doug agreed to defer. **Recorded with
the numbers so it can be picked up on evidence rather than re-derived from scratch.**

### The observation

The sweep runs **one model per process**, so it pays the MSL load — measured at **1.3 s** —
**2,626 times**. That is **57 minutes** of the ~4.3-hour serial run doing identical work.

Batching several *small* models per process recovers most of it. Failures and models under
200 equations peak around 1 GB, so several fit comfortably; models ≥200 equations stay
one-per-process.

| Batch size for small models | MSL load total | Saved |
|---|---|---|
| 1 (today) | 57 min | — |
| 5 | 17 min | 40 min |
| **10** | **12 min** | **45 min** |
| 20 | 9 min | 48 min |

**The saving is capped at 57 minutes** however large the batch, and flattens hard after 10 —
by then 90% of the redundant loads are already gone. Net effect at batch 10: **4.3 h → 3.5 h,
about 18%.**

Corpus split: **2,326 batchable** (failures + <200 equations), **300 must stay
one-per-process**.

### Why it was deferred

- **The run is overnight.** 3.5 h versus 4.3 h changes nothing about when results are seen.
  This is the same argument that stopped further survey optimisation (#48 and the survey's
  own "no further improvements" decision), and it applies more strongly here.
- **Batching is what broke the machine.** The 2026-07-31 crash was 53 models accumulating in
  one process. Size-aware batching is genuinely different — small models only, with
  `--rebuild-every` inside the batch — but it reintroduces the *shape* of that failure for
  18% on an **unattended** run. The current design's virtue is that its worst case is one
  model, which is easy to reason about at 3am.
- **It adds a scheduling layer that must be right**: partition by size, batch one partition
  and not the other, keep `--resume` working across both. More code to be wrong in than the
  thing it saves.

### When it becomes worth building

**If the sweep is re-run often.** The trigger policy has it running after a Rumoca rebase,
before an upstream PR, and whenever HRW changes how it emits or reads stage JSON — and that
third trigger could fire several times a week during active work on `worker.rs`. At that
cadence 45 minutes compounds into real time.

**Revisit with usage data**, not speculatively: count actual sweep runs over a month.

### Sketch, if picked up

- `scripts/measure-fidelity.ps1` partitions the model list using `docs/reports/msl-survey.csv`'s
  `n_equations` and `outcome` — data it already has.
- Small partition runs with `--max-models 10 --rebuild-every 5`; large partition unchanged at
  `--max-models 1`.
- `--resume` is unaffected: both write to the same report and skip settled rows.
- **The watchdog stays per-process and unchanged.** It is the safety property, and batching
  must not weaken it.

**Relates to:** `docs/long-runs.md` (the runbook), `docs/long-runs.md` (its testing-architecture part) (why the run is
bounded by process lifetime at all), and the standing boundary in `docs/fidelity-plan.md` —
note this is a **scheduling** change, not an optimisation of HRW, so it does not cross it.

---

## 56. A dedicated diagnostic run over the "hard models" stress corpus

Doug, 2026-08-01, while the fidelity retry was pending:

> Perhaps retry runs are opportunities to learn more about how various models stress HRW and
> how we might improve HRW. Should we consider retry runs to be useful stress tests of HRW?

**Yes to the framing, but not by loading the retry itself.** Deferred until after fidelity
testing, the oracle test and Test mode are done — Doug's explicit sequencing.

### The asymmetry that makes it worth doing

A retry operates on a **small set of pre-selected, known-difficult models** — 16, not 2,626.
That inverts the economics of instrumentation: something costing 10x per model is
unaffordable across the corpus and free across sixteen. And they are not arbitrary; they are
precisely the models that already broke something.

### Why it must NOT be the retry run

**A retry's job is to complete the corpus.** Its success criterion is "all 2,626 rows
present". Instrumentation that slows a model enough to push it past 900 s trades a data point
for a measurement — a bad trade, since the corpus result is the artifact and the measurement
is not.

| Run | Purpose | Instrumentation |
|---|---|---|
| Retry | complete the corpus | **only what is free** |
| **Diagnostic** | study the hard models | as heavy as useful |

The free part was done on 2026-08-01: the runner now captures the per-stage timings
`worker.rs` was already emitting into a discarded callback, and the watchdog narrates which
phase a slow model is sitting in. That cost nothing and is in the retry.

### The stress corpus

**Keep the hard models as a named, checked-in list.** They are deliberately extreme, already
identified, and reusable. Current members are the 16 that aborted in the full sweep — the
Spice3 family (up to 10,175 equations, 7.7 GB), the induction machines, and
`LightningSegmentedTransmissionLine`.

### What the diagnostic would measure

- **Where the memory goes.** 7.7 GB on a Spice3 model, and *which structure* is unknown. The
  ten stage `serde_json::Value` trees are the obvious suspect but that is inference. Peak RSS
  correlated against phase markers would localise it without a new dependency, since the
  watchdog already samples every 2 s and the phases are now timestamped.
- **Where the time goes, per phase**, on models where it matters — the free capture gives
  totals; a diagnostic could break down within a phase.
- **Whether cost is size-driven at all.** It is not, and that is unexplained:
  `FourInverters` is 282 equations and took 161 s; `TransformerTestbench` is 4,193 equations
  and took 31 s. Fifteen times the size, a fifth of the time.

### Diagnostics as teaching — and the trap in that idea (Doug, 2026-08-01)

> I could learn a lot from diagnosing problems experienced by those sixteen models. And we're
> building HRW to enable you to help me learn about stuff like those problems. So it seems
> that we should leverage HRW to enable you to teach me during diagnostics. For example,
> something like ad hoc diagnostic labs.

**The strongest version of this is stronger than stated.** A diagnostic is a *real question
with stakes*, and this project's thesis is that curriculum emerges from real friction rather
than from a syllabus (`feedback-curriculum-emerges-from-reading`). *"Why does this model take
900 seconds?"* pulls in model structure, incidence sparsity, index reduction, algebraic loops
and the cost of symbolic manipulation — not because someone decided those were lesson four,
but because the question requires them.

#### But hard-for-HRW is not the same as pedagogically rich

| Family | Why it is hard | What is there to learn |
|---|---|---|
| **Spice3** (up to 10,175 eq) | **scale** — a four-bit adder's worth of transistor models | mostly *"large systems are large"* |
| **Induction machines** (7 of the 10 timeouts) | **structure** — high index, coupled electromagnetics | genuinely rich |
| `LightningSegmentedTransmissionLine` (6,477 eq) | distributed parameters | interesting, physically motivated |

The Spice3 family dominates the *memory* story and teaches the least: its difficulty is a
fact about arithmetic, not about modelling. **Worth knowing before investing a session in it.**

#### And they are hard to open for exactly the reason they are hard to test

HRW's UI uses the same compile path the sweep does. A diagnostic lab of
`Spice3BenchmarkFourBitBinaryAdder` means waiting ~15 minutes and 7.7 GB for the first screen.
That is not a lab, it is an ordeal — and `docs/fidelity-plan.md`'s standing boundary says we
do **not** optimise HRW to fix it.

#### The synthesis: use the difficulty ladder in REVERSE

Rather than diagnosing the hardest model, find the **smallest** model exhibiting the same
phenomenon:

> *"Show me the smallest model where index reduction dominates the DAE pipeline."*

Study **that** interactively, where it opens in seconds and every view is usable — then
confirm the finding scales by checking the CSV across all 2,626 models. **The big model
becomes evidence, not the classroom.**

That is #53's query surface doing the work, and it removes the ordeal without touching HRW.

#### Ad hoc diagnostic labs are #53, pointed at a diagnostic

Same rule, so it does not need restating in code: **do not build a diagnostic-lab feature.**
The lab is an utterance Claude composes; HRW supplies the exact noun. What earns building is
**the query that finds the right model to lab**.

#### Label which kind of learning a diagnostic offers

Some of what is learnable here is about **HRW and Rust** — why materialising ten IR trees
costs 7 GB is an engineering lesson, not a modelling one. Doug is learning Rust and GPUI too (egui when written)
([[user_role]]), so that is not worthless. But **say which kind it is at the outset**, so a
week does not disappear into allocator behaviour when the goal was Pantelides.

### What is actually captured, and the one gap (2026-08-01)

Doug asked whether the narration is for monitoring or for later analysis, and whether its data
would be needed to pick the smaller models for study. Three things had been getting conflated:

| | What it is | Durable? |
|---|---|---|
| **Narration** | time-sampled console output, every 30 s past 60 s | **no** — monitoring only |
| **The `[phases]` log** | per-model phase *totals*, written on completion, beside the profile | **yes** |
| **The survey** | structural shape for all 2,626 models | yes, committed |

**Narration is monitoring only.** Nothing depends on it; if it vanished we would lose
visibility during a run and no data.

**Phase START/END events are not captured** — only per-phase totals, derived from what
`StageEnd` already reports. So there is no timeline, no nesting, no overlap detection. That is
why `TransformerTestbench`'s phase totals summed to 40.6 s against a 31.6 s wall clock and the
most that could be said was "the phases overlap or nest".

#### Selecting smaller models does NOT need it

The reverse-ladder selection runs off `docs/reports/msl-survey.csv`, which already carries
`n_equations`, `largest_coupled`, `index_reduced`, `n_event_conditions`, `n_coupled`,
`has_arrays`, `max_depth` and `n_functions` for **every** model. *"The smallest model with a
coupled block over 20"* is a query against existing columns.

#### The one criterion that does, and the gap under it

> *"Show me the smallest model where index reduction dominates the DAE pipeline."*

That is a phase-cost question, and **the full sweep ran before the phases log existed**. Phase
totals exist for **zero** of the 2,610 completed models, and for only the sixteen in the retry.
Backfilling means re-running the sweep — four-plus hours.

**Decision: do not backfill, and do not add start/end events.**

- Most selection criteria are structural, and the survey answers them today.
- Per-phase **totals** are sufficient to say which phase dominates. Timestamps would add a
  timeline, and no question currently needs one.
- The gap closes **incidentally**: the next full sweep after a Rumoca rebase captures phases
  for everything at no extra cost.

**Revisit only if a phase-cost query actually arises before the next rebase** — that is the
moment to weigh four hours against it, and not before.

### What it must not become

**Not a reason to optimise HRW.** `docs/fidelity-plan.md` carries Doug's standing boundary:
HRW is an education project, and the stage trees, equation sheet, identifier index and
animation frames *are the product*. The diagnostic is for **understanding** — Doug's
education, and the maintainer-facing performance profile in **#54** — not for making HRW
faster at extreme models.

**Relates to:** #54 (the performance profile — this is its measurement arm), `long-runs.md`,
`docs/long-runs.md` (its testing-architecture part).

---

## 57. Where to start reading Cellier — the chapters Rumoca fits best

**Extracted 2026-08-01** from `history/answer-platform-plan.md` (Phase 2), which is being
retired. This is the one part of that plan not already captured elsewhere, and it is a fact
about **Rumoca's coverage**, not a curriculum — which is why recording it does not violate
`curriculum-emerges-from-reading`.

### The recommendation

Start with the **structural-analysis chapters**: Cellier & Kofman, *Continuous System
Modeling*, **Ch. 9.3-9.5**.

**The reason is a control-of-variables argument, and it is the whole point.** Two things are
being tested the first time Doug works a textbook problem inside HRW:

1. **The loop** — read a narrative, work here, solve the problem, does the round trip hold
   together?
2. **The fit** — does HRW have anything to show for *this particular* piece of mathematics?

If the first problem is drawn from a chapter where Rumoca's coverage is thin, a failure is
uninterpretable: the loop and the fit failed together and nothing says which. **Ch. 9.3-9.5 is
where Rumoca's fit is best** — structural singularity, Pantelides, index reduction, tearing —
so a failure there is a failure of the loop, which is the thing actually under test.

Numerical-integration theory is the opposite end: largely pencil work, with little for an
observatory to show. **Expect a lopsided fit across chapters and do not design a uniform
process around it.**

### The risk this carries, stated in advance

**Claude being wrong is a false positive on the very test being relied upon.** The mitigation
is **#43**: prefer computation over assertion. Cellier says index 2 → *watch Pantelides reduce
it*. Claude says a block is well-conditioned → *compute the condition number*. An answer that
can be executed is worth more than one that can only be believed.

**Relates to:** #5 (four-bar — the closed kinematic chain is exactly the index-3 DAE these
chapters explain), #43, #53 (ad hoc curricula), `question-ledger.md` (deleted 2026-12-23).

---

## 60. Seeing how Doug uses HRW — the professor's pause, and what it needs to work

**Raised by Doug, 2026-08-03**, at the end of the day the first two curriculum labs landed.
**Not decided** — he was explicit that we lack the experience with the existing labs to choose
a design, and that we resume with this first.

### The model he described

> *"If you were a professor delivering a lecture, you might pause to ask me a question. My
> answer would be a signal to you about whether or not what you had presented right before my
> question had landed with me or not. And, if what you had presented had not landed, you might
> adjust your presentation. Or, in our HRW case, you might adjust the lab."*

That is a **feedback loop with three parts**, and only one of them exists today:

| Part | State |
|---|---|
| Doug's question is a signal about the material just presented | ✅ happens every session |
| Claude knows **what was just presented** | ❌ not reliably — see below |
| Claude **adjusts the lab** in response | ✅ possible, and cheap: labs are regenerable |

**The broken link is the middle one**, and it is what makes the loop lossy. Doug's governing
statement, and the reason this is not a small feature:

> *"I will probably be best served if you have more information about how I'm using HRW rather
> than less."*

### What Claude can see today, measured 2026-08-03

Nothing is pushed; everything requires going to look. Two files carry it.

- **`.hrw-bridge/diagnostics/session.json`** — a capped ring of recorded actions, including a
  **`lab-link` entry for every link clicked**, plus an `app` snapshot (`ui_mode`, `model`,
  `stage_tab`, `viewing_log`). Live example read that evening: `ui_mode: Lab`,
  `model: SingleInertia`, `stage_tab: DAE`, last action `lab-link load/SingleInertia/Dae`.
- **`.hrw-bridge/focus.json`** — the capture, written when Doug points at something and asks.
  Model, stage, view, node path.

### The specific gap, and why it is not a matter of trying harder

**Neither file records which lab is open, or which stop.** The lab is often inferable from
the model and stage — and inferring it is exactly the mistake
[`identity-and-provenance.md`](identity-and-provenance.md) forbids, because the inference is
**not sound**: `hrw://load/SingleInertia/Dae` occurs **three times** in `dae-construction.md`,
at three different stops. A bare link URI cannot name a position.

**Sequence alignment does better and is still not enough.** The ordered run of `lab-link`
actions can be matched against the lab text to locate a position by *order* rather than by
name, which is sound — but it degrades silently once the ring drops the earlier entries, and a
silent degradation to a guess is the failure mode this project treats as worst.

### The minimum that would close it

**Record the lab's identity with the link, and the stop index when a run is playing.** During
autoplay the stop is known exactly (`Beat::stop`); a manual click knows the lab but not which
occurrence of the link it hit — so the honest emission is *lab + link + stop-if-known*, with
the absence stated rather than filled in. **The emitter must stay exact**
(`feedback-emitter-correct-reasoner-supplements`): a wrong stop is worse than a missing one,
because it would send Claude to adjust prose Doug never read.

### Why this became live now

`question-ledger.md` gained a section on 2026-08-03 recording Doug's grading criterion for the
curriculum labs — *"the real measure … will be the nature of the questions which I ask"* —
and the procedure it describes logs each question **against the stop that prompted it**. That
mapping is the whole mechanism, and today it depends on Doug saying where he was. **The ledger
entry and this idea are two halves of one loop**, written the same evening.

### What is deliberately open

- **How much more.** Doug's *"more rather than less"* is a direction, not a specification.
  Dwell time per stop, revisits, which stops are skipped, whether a lab was run or played —
  each is a candidate and none is chosen.
- **Whether HRW should prompt.** The professor's pause is a *question asked of the student*,
  and nothing in HRW asks Doug anything. Whether a lab stop should be able to pose a question
  — and what would be done with the answer — is a genuinely different feature from observing
  behaviour, and should not be smuggled in with it.
- **The privacy-shaped question, stated once so it is not rediscovered:** this is instrumenting
  a person's study behaviour. Doug asked for it, it stays local to his machine, and the
  artifacts are already gitignored. Worth re-checking only if any of those three change.

**Do not design this before running the existing labs.** Doug's reason is the right one: the
experience of using `dae-construction.md` and `matching.md` is what will say which signals
actually matter, and building to a guess would produce the wrong instrument confidently.

---

## 61. Quizzes — the same visualizations, run backwards

**Raised by Doug, 2026-08-03**, immediately after #60 and as its natural completion:

> *"Perhaps the same HRW visualizations which are being used now to deliver information can
> also be used for convenient quizzes. For example, there might be a quiz which requires that I
> correct on the next cell in a matrix that will be impacted by a matching algorithm. Along with
> the questions which I ask you here, my answers during those quizzes would be a measurement
> for you."*

**It makes sense, and "quiz" undersells it.** Three properties make this different in kind from
putting questions in an app.

### 1. HRW already holds the answer key, and it cannot rot

The matching animation's frames *are* the ground truth: "which cell next?" is literally the
content of frame *n+1*. So a question is **self-authoring** (any test model with a trace
generates them), **self-grading** (an exact index comparison, no heuristic and no answer key to
maintain), and **incapable of going stale**, because the key is the algorithm rather than a
transcription of it. That last point is the one paper cannot match — and it is the same
property that makes the fixture labs' numbers trustworthy.

### 2. It inverts the composition primitive rather than adding one

Today Doug points at a thing to **ask** about it. Here he points at a thing to **answer**. Same
gesture, same noun, opposite direction — and the primitives are frozen
(`CLAUDE.md`), so **this must not become a third primitive.** It is the existing point-at with
a different consumer.

**The machinery is further along than it looks:** `incidence_view.rs` already hit-tests cells
(`hovered_cell`, `response.clicked()` — lines 308 and 443). What is missing is the *question*
and the *grading*, not the pointing.

### 3. It resolves the question #60 left open

#60 recorded *"whether HRW should prompt"* as deliberately undecided and warned against
smuggling it in with passive observation. **Doug has now answered it**: yes, and this is the
form. So #61 is not a separate feature — it is #60's active half, and the two should be read
together.

**The signals differ in kind, and that is the point.** Passive observation says what Doug
*looked at*. A wrong quiz answer says what he *believes*, localized to one algorithm step.
That is the more diagnostic of the two by a wide margin, and it is the only one that can be
wrong.

### Where this beats paper, and where it does not

**The dividing line is selection versus construction.** HRW wins where the answer is a *choice
over a structure already on screen*: which cell, which equation fails, which block is coupled,
which variable to tear, what order to evaluate. Paper still wins where the answer is *built*:
differentiate this constraint, write the residual, derive the Jacobian entry. **A quiz that
tries to accept a constructed answer would be re-implementing a worse text editor**, and the
line should be held.

### The risk worth designing against

**"Predict the next frame" can be passed by pattern-matching the animation.** A learner who has
watched enough matching runs can anticipate the mechanics without holding the concept — and
would score well while learning little, which is the worst outcome available here because it
would also mislead the measurement.

Two mitigations, both cheap: prefer questions whose mechanical answer *requires* the concept
(*"which equation will fail to find an augmenting path?"* cannot be answered by watching, only
by understanding rank deficiency), and ask for the **reason** alongside the click, which is a
question Claude can grade even though HRW cannot.

*(2026-12-30: the same idea is now a working agreement, without a quiz feature:
`working-with-doug.md`, *How to tell whether he has learned*.)*

### Not before the labs are run

Same constraint as #60, and Doug set it: the experience of using `dae-construction.md` and
`matching.md` is what will say which steps are worth asking about. **A quiz on a step nobody
found confusing measures nothing.**

---

## 67. Answering "where does this linear-algebra application appear in Rumoca?"

**Doug's stated workflow for the semester, 2026-08-05:**

> *"My linear algebra class is an applications class. Applications of linear algebra… As I'm going
> through my semester, I will mention to you which application of linear algebra is being
> discussed in my class. And then I will ask you if there's any relevance to that application
> within rumoca."*

**This is a question shape, not a feature request**, and it is the first one that runs *from* the
mathematics *into* the compiler rather than the other way round. Every lab so far starts at a
phase and explains its maths; this starts at a topic and asks where it lives.

### Why the existing machinery is not enough

[#63](#63-answer-from-a-lab-that-already-exists) makes labs findable, and `CATALOGUE.md` is
derived from them — so it answers *"which lab covers the DAE?"* and cannot answer *"which lab
covers **Schur complements**?"*, because no lab says that phrase. The vocabulary of the class and
the vocabulary of the pipeline do not overlap.

**The honest first answer is therefore a search of the source**, not a lookup. That is fine and
should be said out loud rather than papered over with a half-right index.

### The hazard, and the design rule it implies

**A concept map would be authored, not derived** — unlike the lab catalogue, nothing generates
*"tearing is a Schur complement"*. So it can be **wrong**, and a wrong entry does not merely fail
to help: it teaches Doug false mathematics, which Charter Decision 7 ranks as the worst outcome
this project can produce.

> **So an index may record WHERE TO LOOK, never WHAT THE MATHEMATICS IS.**
>
> A pointer (`matching.rs`, `failure-structural` stop 2, `docs/compiler-phases/phase7…`) is
> checkable and rots loudly. A claim (*"this is a Schur complement"*) is neither, and would be
> read as settled because it is written down.

**The mathematical framing gets made fresh each time**, against the code, with the oracle-first
discipline — and stated as reasoning Doug can check rather than as a fact retrieved from a file.

### Candidate correspondences, offered as leads and not as facts

**Untagged prose is a lead, not a fact** (`docs/provenance.md`), and every line here is a lead:

- **Permutation matrices** ← maximum matching assigns one unknown per equation
- **Block triangular form** ← Tarjan SCC over the dependency graph; the spy plot draws it
- **Schur complement** ← tearing, which picks iteration variables to shrink a coupled block
- **Sparsity patterns** ← the incidence matrix, and `structural rank` versus numerical rank
- **Rank deficiency** ← structural singularity, which `TwiceDefined` shows with an empty column
- **Jacobians** ← solve lowering's sparsity structure, and Newton on a torn block
- **Incidence / network laws** ← `connect` expansion generating Kirchhoff sums

**Each needs verifying against the source before being said to Doug.** `structural-vs-numerical-rank.md`
already exists as a fixture lab and is the one place some of this has been checked.

### What would actually help, if anything is built — AGREED by Doug, 2026-08-05

Not a map. **A worked answer, once**, for the first topic Doug raises — text plus a composed lab
citing the fixtures that demonstrate it. If a second and third look the same shape, *then* the
repeated part is worth extracting, and it will be extracted from things that were checked rather
than guessed.

---

## 68. Stage two — simulation, and why it needs a different instrument

**Doug, 2026-08-05**, looking past the compilation curriculum:

> *"After I learn all of the compilation stuff, I will begin looking forward to the second stage
> of this effort: simulation… I know from previous experience working at Caterpillar that figuring
> out how to solve simulation problems and how to improve simulation performance is what most
> people care about."*

**Already in scope, not a new direction.** Charter §1 names it: *"initialization and BDF
integration exercise numerical analysis, stiffness, and automatic differentiation."* Stage one is
the structural half of that sentence; this is the numerical half.

### ⟶ THE SEQUENCING IN THE QUOTE ABOVE IS NOW INVERTED — 2026-09-24

*"After I learn all of the compilation stuff"* was the plan for three months. Doug has since
reversed it, and gave the reason himself: he learned more in two hours from `dae-pendulum.md` than
in months of pipeline-ordered lab work, because that document **began with problems and reached
solutions in the order they were invented** — ODE numerics, then algebraic constraints layered on
top, then modelling languages on top of that. See `question-ledger.md` (deleted 2026-12-23), 2026-09-24.

**Under discovery order this item stops being stage two and becomes stage one.** Simulation is the
bottom layer; the compiler is the answer to problems the bottom layer exposes. His own framing:
*"I can always go learn about the compilation phase which yielded the system which is being
simulated."*

**`SingleInertia` is the vehicle for building it.** 2 states, **0 algebraics**, no events, index
reduction a no-op — a genuinely plain ODE, measured 2026-09-24. Nothing to solve simultaneously and
nothing to enforce, so **a wrong reading is the instrument's fault, not the model's**. That is what
you want under a new instrument. `docs/specimen-ladder.md` (deleted 2026-12-23) had the full ladder and what each later
rung adds.

**What does NOT change:** the deferral's technical premise, which is `#22`'s subject — whether the
integrator is trustworthy enough to teach from. Reordering the curriculum does not answer that, and
it is still Doug's call.

### What exists today, and it is thin

A Simulation tab, `simulate_file`, `simulate_library_model` (2026-08-05), and the solver
crates. **What does not exist is any instrumentation of the solve** — no capture scopes inside
BDF, no view of order selection, step rejection, Newton iterations or Jacobian reuse. The solver
is where HRW is today what it was for matching *before* the capture scopes: a result with no
visible process.

### The instrument is genuinely different, not just "more of the same"

| | Stage one — compilation | Stage two — simulation |
|---|---|---|
| Artifact | discrete, finite, inspectable | a trajectory over time |
| Determinism | same input, same IR | same input, same numbers **only to a tolerance** |
| "Correct" means | matches the compiler's own output | **agrees with another implementation** |
| The interesting event | a structure (a loop, a rank deficiency) | a *moment* (a rejected step, an event iteration, a stiffness onset) |

**Stage trees will not carry this.** The compilation views work because a phase produces a
structure worth freezing. A solve produces a *history*, and the analogue of the matching
animation is a step-by-step replay of the integrator — which is the same capture-scope pattern
pointed at `rumoca-sim` rather than `rumoca-phase-structural`.

### The consequence worth recording now

**The oracle stops being optional.**

Stage one can check itself: `docs/fidelity-plan.md` compares HRW's representation against
Rumoca's own IR, and a Rumoca bug faithfully rendered is a PASS. That works because a compiled
artifact is *checkable against its producer*.

**A trajectory is not.** Nothing inside Rumoca can say whether a state history is right — only
another implementation can. Charter **Decision 4** already built that rig (every test model runs
through System Modeler and Rumoca, and disagreement is the most valuable event the setup can
produce), and `docs/ideas.md` **#43** has kept the oracle as a *track* rather than a step
precisely because stage one never needed it.

> **Stage two needs it. Plan the oracle before the simulation curriculum, not after.**

That also raises #43's priority for a reason it did not have before: it was *"an independent
adjudicator, useful for Doug's education"*; it becomes **the only way to know an answer is
right.**

### And a caution, from this project's own record

**Performance work is where wrong measurement is most seductive.** This week alone produced two
measurement errors that survived because they looked like conclusions: source spans declared
absent because a grep counted `"location"` and not `"span"`, and a `filter_map` audit that missed
nine sites hidden behind `str_vec`. A profiler produces numbers that feel like facts, and *"where
is the time going"* has the same shape as both mistakes.

**`docs/long-runs.md` (its testing-architecture part) and the fidelity sweep's per-check timing already exist** as the
pattern to follow: measure the thing, not a proxy for it, and say what was not measured.

**Not scheduled.** Stage one is not finished; this is recorded so the oracle's timing is a
decision rather than a discovery.

---

## 69. Tracing a simulation symptom back to a compilation cause

**Doug, 2026-08-05**, on what stage two is *for*:

> *"I will be interested in leveraging my knowledge of compilation to solve simulation problems.
> For example, if a simulation fails to converge, we'll want to trace backwards into compilation
> to identify causes. For example, if simulation runs too slowly, we'll want to consider how to
> instrument a model to identify opportunities to simplify the model."*

**This is the argument for the two stages being one project rather than two.** Stage one is not a
prerequisite to be got through; it is the vocabulary in which stage two's answers are written.

### The backward trace is the forward provenance, read in reverse — and its last link exists

The chain a non-convergence question would run:

```
Newton fails on block B                      (solver — no instrumentation yet, #68)
  <- B is a coupled SCC                      (Tarjan, over the matched incidence)
    <- its members are f_x[i], f_x[j], ...   (the matching's permutation, matching.md Station 4)
      <- each has a span                     (BUILT 2026-08-05)
        <- which is a line in the model      (BUILT 2026-08-05)
```

**The bottom two links shipped today** — the tooltip, the `📄 Show … in the Modelica source`
item, and the wash. They were built to answer *"where did this DAE node come from?"*, which turns
out to be the tail of every backward trace. The links above them are what #68 calls for.

**So the work has a direction it did not obviously have**: each provenance step is worth building
on its own for the lab it serves, *and* is a segment of this chain.

### The two questions want different things

- **"Why won't it converge?"** wants the chain above: symptom → block → equations → source. Mostly
  **structural**, and mostly already computable.
- **"Why is it slow, and what can I simplify?"** wants **cost attributed to structure** — which
  blocks dominate, how large the torn systems are, how often the Jacobian is refactorised — and
  then the same run back to source. That needs per-block measurement the solver does not
  currently emit.

**Simplification is the more valuable and the harder one.** Knowing *which* equations to remove
is worth more than knowing why a solve failed, and it is exactly what Doug says practitioners
care about (`#68`, the Caterpillar observation).

### The caution, and it is the important part

**A structural story for a numerical failure is a fiction with a clean explanation.**

Non-convergence often has causes **no structural view can see**: bad scaling between states,
a poor initial guess, a genuinely ill-conditioned Jacobian, a discontinuity landing inside a
step. HRW will always be able to produce a *plausible* chain — this block is coupled, these
equations, this connect — because the chain exists whether or not it is the cause.

> **Presenting a plausible chain as a diagnosis is the same class of error as the fictions
> removed on 2026-08-04**, and worse, because it will be right often enough to be trusted.

The rules already written cover it and should be cited when this is built:
**Charter Decision 7** (accuracy outranks everything), **`#67`'s rule** (record *where to look*,
never *what the mathematics is*), and **`docs/provenance.md`** (untagged prose is a lead, not a
fact). The honest form of this feature says *"these are the structures involved"* and leaves
*"this is why"* to reasoning that can be checked — often against the oracle, which `#68` argues
becomes mandatory in stage two.

**Not scheduled.** Recorded because it tells stage one which provenance work pays twice.

---

## 76. Debug-only features should say they need a debugger, not pretend they work

**Doug, 2026-08-08**, after the platform discussion: *"some of HRW's features only make sense if
HRW is launched as a debugged process. For example, the live trace 'Debug' buttons and related UI
features should not even be visible if HRW is not launched as a debugged process. And, relevant
to our upcoming Station 5 effort, some lab links should be disabled if HRW is not launched as a
debugged process."*

**Deferred by Doug the same day**, alongside the platform question: *"neither the tech debt nor
the feature item are related to me making learning progress."* Recorded now because the design
was settled in conversation and would otherwise have to be re-derived.

### The problem, and it is not hypothetical

HRW currently offers a Debug button that looks identical whether or not it can possibly work.
**This machine ran that way for twelve days** (`#74`'s opening): an extension built 2026-07-27
against sources from 08-08, no junction, nothing listening — and the button was enabled the whole
time. `#71` and `#75` each removed one way of lying about the outcome *after* the press. This
entry is about the state *before* it.

### THE DESIGN DECISION: disable and explain, never hide

**Doug proposed hiding and then changed his mind on the argument below.** Recorded with the
reasoning, because "why is this a disabled button rather than no button" is exactly the question a
later session would re-open.

- **`lib.rs`'s `LiveState` already carries the rule:** *"Controls are enabled and disabled, never
  shown and hidden. A button that vanishes gives no clue that the action exists or why it is
  unavailable, and the row reflows under the pointer."*
- **Charter Decision 8:** fixed answers belong on screen, because a tooltip beats a question for
  latency. **Whether live trace is available is a fixed answer.**
- **And the mission argument, which is the decisive one: a hidden Debug button means a learner
  never discovers that live trace exists.** A disabled one reading *"launch HRW under the VS Code
  debugger (F5) to step this algorithm"* teaches the feature and its precondition in one glance.
  Hiding optimises for tidiness; **HRW optimises for visibility.**

### TWO preconditions, not one — and this is the part that is easy to get wrong

Gating on "am I being debugged?" alone would have shown an enabled button throughout those twelve
days, because a debugger *was* attached the whole time. What was missing was the other half.

| precondition | how HRW can tell |
|---|---|
| **a debugger is attached** | `IsDebuggerPresent()` on Windows — **no new dependency**, one `unsafe extern "system"` declaration. Answers *"attached right now"*, so poll it rather than snapshotting at startup: attaching later is normal. |
| **the bridge is alive and reports verdicts** | `#75`'s `BreakpointAck`. `Unreportable` means a stale extension, `NotArmed` carries a reason, and the startup pre-warm (`tick_prewarm`) already provides a channel to learn this at launch rather than at first click. |

**Name which one is missing.** A boolean "unavailable" throws away the whole diagnosis; *"the HRW
Bridge extension is not responding — see `vscode-extension/README.md`"* is the difference between
a dead end and a fix. This is the context-identification half of the observatory's north star, and
it moves *"why didn't it stop?"* from a question asked in chat to an answer on screen.

### Lab links declare their requirement rather than going quiet

For Station 5 and every algorithm lab's third leg: a stop that needs a live session should **say so**,
and say what is missing when it is. **Absence is stated, never filled** — and the labs are
Markdown read outside HRW too, so a declared requirement is honest in both places. A stop that is
merely inert teaches the learner that the lab is broken.

### What this does NOT need

**Not a `cfg`-gated build.** The precondition is a runtime fact — a debugger can attach and detach
while HRW runs — so this is state, not configuration. See `tech-debt.md`'s platform entry for the
separate question of which platforms HRW supports at all; the two are independent, and conflating
them would put a runtime condition behind a compile-time flag.

---

## 78. Back / Forward for the RHS — an auto-navigation with no return path

**Doug, 2026-08-12, running `connect-expansion.md`:** *"I'm in the Connect sub-lab, looking at the
Flatten stage, Equations sub tab. When I click on an equation, that correctly navigates me to the
Structural stage, Incidence sub-tab. Unfortunately, there is no way to navigate backward to the
Flatten stage, Equations sub tab that I had been at… It seems that I need buttons for navigating
backward and forward in the RHS."*

**The first run finding from the nine labs, and it is about the instrument rather than a count.**

### He is not stuck, and that is a separate problem

**Clicking the `Flatten` tab returns him to the equation sheet.** The auto-switch
(`equation_sheet_ui`, `app.rs`) sets only `self.stage = Structural` and
`viewport.structural = Incidence`; `Viewport.flatten` is independent state and untouched, and its
initializer deliberately opens on `Equations`. *(Read from the source, not observed in the GUI.)*

**So the defect is not "no way back", it is "no way to know there is a way back."** Nothing on
screen says a jump happened, and nothing names where it came from. Those are two distinct misses,
and a Back button only fixes the first.

### Why a lab-authored return link is NOT the fix

The link scheme already reaches sub-views — `hrw://load/TwoLoops/Flatten/EquationSheet` is in this
very lab, so **#34 is largely built** — and the reflex is to add a return link at the stop. It
does not work here: **the stop Doug was on does not tell him to click an equation.** He clicked one
because the sheet invites it, which is the behaviour the sheet exists to produce. The jump is
triggered by *curiosity at an arbitrary moment*, so no authored link can be waiting for it. That is
precisely the case a general history covers and a scripted one cannot.

### What a location is

The state a Back must restore is more than `stage`:

- `stage`, and **that stage's** sub-view (`viewport.flatten` / `structural` / `init` / `events`)
- `viewing_log` — the Log button sits left of the tabs and is a peer of the stages
- `ui_mode` and `left_tab` — because **other jumps change those too**: clicking a variable in
  the equation sheet switches to Specimen mode and the Source detail, and `HrwLink::ShowSource` does
  the same. Any history that ignores them will fail on the second-most-common jump.

Deliberately **not** included: canvas pan/zoom and `highlighted_eq_row`. They are where the reader
was *looking*, not where they *were*, and restoring a camera is the kind of surprise a Back button
should not spring.

### The decision worth making deliberately, not drifting into

**HRW already has a Back.** `nav` — the go-to-definition stack — renders `← Back / ⌂ Specimen` with
a breadcrumb, and it means *"stop inspecting this library class."* A second arrow meaning *"go back
to where I was in the pipeline"* would put two Backs on screen with different scopes, which is worse
than having one. Three options, and this should be chosen rather than discovered:

1. **Two histories, visually distinct** — `nav`'s stays with the breadcrumb, the new one lives in the
   stage tab bar. Cheapest, and the scopes really are different: *what am I inspecting* vs *where in
   the pipeline am I looking*.
2. **One unified history** that records both kinds of move. Matches a browser, which is the model
   Doug named. But `nav` is a stack with breadcrumb semantics rather than a linear history, so this
   is a refactor of working code.
3. **Extend `nav`** to carry view state. Risks making the breadcrumb mean two things.

**Leaning (1)**, on the grounds that it is reversible and does not disturb `nav`; but (2) is what a
reader would predict, and "what a reader predicts" has beaten "what is cheap" every previous time in
this project.

### Requirements it must meet

- **Enabled and disabled, never shown and hidden** (`lib.rs`'s `LiveState` rule), with hover text
  naming the destination — *"Back to Flatten · Equations"* is worth more than an arrow, and it also
  fixes the second miss above by saying where you came from.
- **Do not record your own navigation.** The classic history bug: Back pushes a new entry and
  Forward becomes unreachable. Needs an explicit suppression flag, and a test for it.
- **Ships with a headless test.** This is behaviour, not config, and every part of it is reachable
  from the window's tests (`gpui/tests/window.rs`; `egui_kittest` when written) — assert that a jump then Back restores stage *and* sub-view, that Forward
  returns, and that Back at the start is disabled rather than absent.

### The lab-navigation case is NOT this, and was solved without it (2026-08-17)

**Doug asked for lab-to-lab navigation and explicitly ring-fenced these buttons for the RHS:**
*"I don't want to use up those buttons for labs as I would probably prefer to have those buttons
for use in the RHS later on."* That reservation stands — **this entry is still open and still
unclaimed.**

What was built instead is a **back-link in the document plus picker ordering** (`DECISIONS.md`,
2026-08-17), and the distinction is worth keeping straight because it is the reason one problem
needed history and the other did not:

| | the lab hub | this entry |
|---|---|---|
| the move that needs undoing | **authored** — the overview's table sent him there | **unpredictable** — he clicked an equation out of curiosity |
| what "back" means | a fixed edge in the lab graph, same on every visit | wherever he happened to be last |
| so the fix is | a link in the document | a recorded history |

**The section above already says this**, from the other direction: *"the stop Doug was on does not
tell him to click an equation… so no authored link can be waiting for it."* The lab hub is the
exact complement — the overview *does* tell him which lab to open, so an authored link is waiting
for it, and history would be the wrong instrument.

---

## 82. The reduction passes should be expandable into their frames

**Owed since 2026-08-19, and filed here on 2026-08-21 because it had no home.** It had been
sitting under a *"STILL OWED"* line inside `CLAUDE.md`'s lab-transport-bar investigation — a box
about a completely unrelated layout bug — and would have been deleted with it. **An owed item
inside a closed arc's record is an owed item nobody will find.**

**The ask:** the reduction view lists the funnel's passes; each should expand into the frames that
pass actually produced, so a reader can see *what a step did* rather than only that it ran. That
is the same move `index-reduction.md` needed when it turned out `Drivetrain` differentiates six
times while the survivor list is empty (`#81`, `DECISIONS.md` 2026-08-17) — **a count with no way
to open it is exactly the shape that taught a lab the opposite of the truth.**

**Doug, on the length this implies:** *"my education is more important than strict adherence to
the template."* **Read that as permission, not as an exemption** — and the distinction matters,
because `docs/lab-kinds-plan.md` (deleted 2026-12-23) §4 freezes the concept template. **The
template constrains SHAPE, not LENGTH**, so a long lab needs no exemption in the first place;
what §4 forbids is moving setup → Predict → ▶ Look → Expected → Falsified if → *What just
happened*, and adding depth inside those beats does not touch it.

**Not started.** <!-- unbuilt: reduction_view::pass_frames -->

---

## 84. Make the machine check GUARANTEED rather than remembered — parked 2026-08-23

**Not scheduled.** <!-- unbuilt: SessionStart -->

**The problem, in Doug's words 2026-08-23:** *"I will be switching between my two machines at least
twice every week. It sure seems like we ought to be able to implement a solution which is guaranteed
to work reliably."*

**Why what shipped is not a guarantee.** `cargo run -p hrw --example check_machine` collapses every
non-travelling precondition into one command, which is real progress — but **it still has to be
run.** Everything protecting a machine switch is currently *documented*, and documentation is
discovered probabilistically: on 2026-08-23 two operational facts were in the repository, correct,
and still missed. **Both were found by Doug asking whether something would be found, not by any
checker.** A guarantee has to come from something that *runs*, not something that is *read*.

### The two steps, in dependency order

**(a) Make the allowlist travel.** Root `.gitignore` line 17 is `.claude/`, from upstream commit
`cbaadda8`. A directory-pattern exclusion **cannot be negated from anywhere**, so no nested
`.gitignore` recovers it — the only fix is changing that line to `.claude/*` plus
`!.claude/settings.json`. Then the file is versioned and a fresh clone simply has it: **elimination
rather than detection.**

**The cost is why this is parked.** It is a permanent fork delta on an upstream file, so **every
rebase conflicts on one line** — trivial to resolve, but a recurring tax against
[`upstream-strategy.md`](upstream-strategy.md)'s aim of a clean fork. Arguably upstreamable, since
`settings.json` is the *shared* settings file and is meant to be committed; ignoring it looks like
an oversight rather than an intention. **Doug's call, not Claude's.**

**(b) A `SessionStart` hook that runs the check automatically.** The harness executes hooks, so
nothing depends on a session reading anything. **This is the actual guarantee — and it is blocked on
(a)**, because hooks live in `settings.json`. **Verify the hook event exists in the installed
version before promising it**; it has not been checked.

### What reopens this

**Doug's ruling, 2026-08-23: ship (1) alone and test it in use.** *"If 1 fails tonight or in the
future, then we will revisit 2 and 3 via the ideas log."* So the trigger is a **machine switch that
goes wrong despite the script existing** — most likely because nobody ran it, which is precisely the
failure (b) removes.

## 85. A charter clean-up

Raised by Doug, 2026-09-01: *"perhaps we will perform a charter clean-up in the future."* **A
candidate, not a commitment.**

**Why it may be due.** `CHARTER.md` grew from ~32,000 characters to **54,454 in one day** — six
decisions (11 through 16) adopted on 2026-09-01 — and it is now the **largest file in the mandatory
reading path**, having overtaken `CLAUDE.md`. It has no ceiling of its own, only its share of the
200,000-character total, which sits around 67 %.

**The uncomfortable shape, stated because it is the reason to look:** six charter decisions were
adopted on the day Decision 10 was adopted *against* promoting conclusions into rules. Each is
defensible — they are Doug's, and most absorbed craft that already existed elsewhere — but growth
at that rate, in a document meant to be amended deliberately, is the signal rather than the content.

**THE METHOD IS DOUG'S, AND IT IS BETTER THAN THE ONE THIS ENTRY FIRST GUESSED AT** *(2026-09-01)*:
*"For each item in the charter, I would ask you for your interpretation, and ask you if we could
trim the item while preserving your interpretation."*

**It tests what the text DOES rather than what it says.** A charter decision's job is to bind
Claude's behaviour, so if his interpretation survives a trim the shorter text is doing the same
work — and if it does not, the cut clause was load-bearing. It also inverts the problem that
governed the `CLAUDE.md` passes: **Claude is not the judge here, he is the instrument.** His
interpretation is the reading; Doug checks it against intent. Each side does only what it can.

**Its one weakness, and the fix.** Claude cannot un-read the original, so his confirmation that a
trim preserves his interpretation is partly reconstruction — the same shape as *he knows what he
meant and cannot un-know it*. **The clean test is a fresh session**: hand it the trimmed decision
with no access to the original and ask what it means. Same rule derived → the trim holds. Hedging
or a question → the cut clause was carrying weight.

*(This entry first proposed "does this decision still describe how the project actually works?"
That is a staleness check, not a size check — still worth running, since Decision 2 was falsified
within seven weeks and no checker noticed, but it is a different question from whether a decision
can be shorter.)*

**And Claude is the wrong judge here, more than for `CLAUDE.md`.** The charter is the one document
only Doug may amend. Claude's part is the measurement — sizes, growth, which decisions nothing
cites — and no verdicts.

---

## 86. An orientation page for a Claude with no repo access — RAISED 2026-09-19, UNDECIDED

Doug: *"In conversations separate from this conversation, you and I have referenced this HRW
project effort. However, you are not able to see this HRW project effort in those other
conversations. So, there is a real limit to what we can say in those other conversations."*

**He is considering the options; nothing is approved.** What is recorded here is the
*measurement*, because that is the perishable part and it cost four `curl`s.

**The limit is not visibility — the project is fully readable from outside.**

| measured 2026-09-19 | |
|---|---|
| `dougdew64/rumoca` | **public**, raw URLs fetch with no auth |
| default branch | **`main`** — upstream Rumoca, and `hrw/CLAUDE.md` there is a **404** |
| the work lives at | `github.com/dougdew64/rumoca/tree/hrw` |
| `hrw/CLAUDE.md` | 65 KB — written for a Claude that already has the repo and will edit it |
| `hrw/docs/README.md` | 12 KB — an index of *documents*, not of project *state* |
| the memory store | keyed to the path `c--Users-dougd-source-repos-rumoca`; loads nowhere else |

**So three things block an outside conversation, and none is access:** nothing points at the
`hrw` branch, so a bare repo URL shows a stranger's project; the authoritative file is the
wrong door and too large; and memory does not travel.

**If it is ever built, the trap is already known.** A second statement of current state will
drift from `CLAUDE.md`'s Current work box, and **a stale copy of authority cost a whole
session's rules on 2026-09-04** — the parent-directory `CLAUDE.md` backup. So such a page may
carry only what does *not* change (what Rumoca is, what HRW is, the shorthand vocabulary, the
decision boundary) and must **link** the volatile parts rather than restate them.

**The zero-cost alternatives, for comparison:** use Claude Code in the repo whenever project
state matters; or paste the branch URL plus one file, since for most questions raised elsewhere
— a Modelica concept, a Rust idiom, explaining the project to get advice — the *mission* carries
the value and the mission is stable.

---

## 87. Parameter sweep over ONE test model — the instrument Stage A needs

**Not built.** <!-- unbuilt: worker::sweep_parameters -->

**Why, in one line:** [`vvuq-programme.md`](vvuq-programme.md) Stage A treats `BenchActuator`'s
`R`, `L`, `k` and `J` as distributions rather than numbers, Monte Carlos the simulation, and
computes Sobol indices. **None of that is possible today.**

**What exists sweeps the wrong axis.** `tools/fidelity_msl` and `tools/survey_msl` sweep
**models** — thousands of them, one process each, with a watchdog. Nothing sweeps **parameters of
one model**, which is the axis every UQ activity runs along.

### The design question that decides whether this is cheap or expensive

**Can a parameter change skip the compile?** `rumoca_ir_solve::SolveModel` carries
`pub parameters: Vec<f64>` — *"initial value of every parameter slot, in P slot order"* — beside
`initial_y`. If those can be mutated and `rumoca_sim::simulate_solve_model` re-run **without
re-lowering**, a sweep costs one compile plus N integrations.

**The measured numbers make this the whole ballgame.** `ideas.md` #48 found a test model compile
averages **~3.4 s** while integration is so cheap that cutting `t_end` saved **0.4 s** across the
suite — *"integration is free; `simulate` averages less than `compile_target`"*. So:

| approach | 1,000 runs |
|---|---|
| recompile each sample | **~1 hour** |
| compile once, mutate `parameters`, re-integrate | **minutes** |

**Verify before building.** The question is whether anything downstream of lowering has baked a
parameter value into a constant — constant folding during lowering would silently ignore the
mutation and produce a sweep where every run is identical. **That failure is silent and would look
like a model with no parameter sensitivity**, which is exactly the shape of a wrong answer this
project keeps finding. A revert-and-check is mandatory: change one parameter, confirm the
trajectory moves.

### What it needs beyond the runner

- **A sample plan** — one-at-a-time, full factorial, and Latin hypercube. LHS is the one Stage A
  actually wants.
- **Output reduction.** A thousand trajectories is not an answer. Reduce each run to the
  quantities of interest — rise time, overshoot, final value — because a QoI is what a Sobol
  index is computed over.
- **Provenance per run**, so a suspicious sample can be re-run exactly. `promote_run` already
  writes a provenance sidecar for the corpus sweeps; the same shape applies.

**Not a UI feature first.** The artifact is a table of (parameters → QoIs) that something else
analyses. A pane can come later, and building the pane first would be building the wrong thing.

---

## 88. Compare a trajectory against a REFERENCE — measured data, or a second tool

**Not built.** <!-- unbuilt: app::comparison_view -->

**One feature, two purposes, and both are already recorded as gaps.**
[`diagnosing-models.md`](diagnosing-models.md) names it twice: as the class-4 instrument, where
comparing Rumoca against System Modeler is *"currently done by hand — export, read numbers,
compare in conversation"*; and as what Stage C needs to put measured MicroDuck telemetry beside a
simulated trajectory.

**Checked, and it does not collide with the frozen composition primitives**
(`../CLAUDE.md`): that freeze covers point-at and follow for *context capture*, not a plot
overlay. This is not a re-proposal of the declined *compare* primitive.

### The overlay is not the instrument — the residual is

**Two curves on one axis is the obvious build and the wrong emphasis.** The quantity that matters
is the **comparison error `E = S - D`** (ASME V&V 20), because that is what a validation verdict
is formed from. Two curves that look identical at plot resolution can carry a residual with
structure in it — and structure in the residual is the signature of **model form error**.

**So the pane's primary artifact is `E` against time**, with the overlay as context rather than
the other way round.

**And the honest version eventually needs a band.** `|E| <= u_val` means *not distinguishable at
this resolution*, not *correct*; a comparison plot with no uncertainty band invites exactly the
wrong reading. The band can come after Stage B supplies the numerical contribution — but the pane
should be designed knowing it is coming, not retrofitted.

### The unglamorous problems that will consume the time

- **Time alignment.** Two sources will not share a sample grid — the robot logs at its 50 Hz
  control rate, the solver emits at its own communication interval. Interpolating one onto the
  other is a modelling choice that **injects error into `E`**, so whatever it does must be
  stated in the pane, not hidden.
- **Import.** CSV is the obvious interchange. The System Modeler side can come through the
  Wolfram MCP server, which already returns trajectories as functions of time.
- **Units and sign conventions**, which is where a comparison silently becomes meaningless.

**What exists to build on:** `SimData`, the plot pane with its discontinuity segmentation, and
`SimData::non_finite_series` for refusing to draw what cannot be drawn faithfully.

## 90. Point at GRAPHICS, not only text — RAISED 2026-09-22 by Doug

**PLOTS ARE DONE (2026-12-27).** Doug gave the real question this entry asked for: *"Why did this
variable's value suddenly increase?"* A right click points at a recorded sample, a drag with Shift
at a stretch, and `src/curve_point.rs` gathers what the run says there. Matrix cells' pairs and
diagram nodes are still open, each waiting for its own question.

> *"Eventually, I will want to work with you to enable point-at for graphics."*

**What is missing.** The 2026-09-22 work made every *text* HRW draws a referent: highlight it,
right-click, *"Point at selection"*. Graphics are not covered, because the gesture rests on a text
selection — the window supplies the selected characters (egui did when written; `gpui/src/selection.rs` now), and a spy-plot cell, an
incidence mark, a canvas node or a plotted curve has none. Today a question about one of those is
still described in words, which is the friction the text work removed everywhere else.

**The half that already exists, and it is the larger half.** *Addressing* is done:
`hrw://stage/Structural/Incidence/equation/4` already names one incidence row, and
`SubView::from_slug` resolves views by
their capture names, and `App::aim_at_equation` already centres the canvas on a node. **So the
work is a GESTURE, not a new addressing scheme** — and probably not a new `Focus` variant either,
since a graphic element that has a link has a node behind it.

**The design question to settle first, before any code.** What does pointing at a *cell* mean —
the equation row, the unknown column, or the pair? The pair is the interesting one and the one
with no existing address. **Answer that with a real question Doug wanted to ask**, not in the
abstract; [[feedback-primitives-frozen-pending-evidence]] is the standing rule, and this is
exactly the kind of extension that should wait for the scenario that needs it.

**What is already known about the panes**, from the pointing work: the spy plot, the incidence
matrix and the plots draw shapes; their *axis labels* and surrounding text are already pointable
through the stage-pane wrapper, so the gap is precisely the marks themselves. The wrapper senses
hover only and does not steal clicks, so a per-cell interaction can be added underneath it without
fighting it — see `docs/pointing-plan.md` (deleted 2026-12-23) for why that sense was chosen.

## 95. Find equations, and anything else with an identity through the stages — RAISED 2026-12-03 by Doug

**Doug, 2026-12-03:** *"should it only be possible to follow variables? Why not also following
equations?"* Raised by the first walk-through (`.hrw-bridge/walks/drivetrain-r-v.json`), which
followed `R.v` but spent half its stops on **one equation**, Ohm's law: written once in the MSL
resistor's class, `R.v - R.R_actual*R.i` in Flatten, rewritten to use `L.i` by Simplify's
`quotient_aliases`, and called `f_x[12]` (`v = R_actual*i`) by Structural, which matches it to `R.v`.

**Finding an equation means finding its lineage**, the equation descended from one written
equation, **not its text**, which changes on the way (`R.i` became `L.i`). So, as for variables, it
must be decided by identity Rumoca records, never by matching text (`docs/identity-and-provenance.md`).

**What Rumoca records today (to verify before building, as coordinates were):**

- Flatten: every equation carries a source `span` and its instance, `origin: ComponentEquation R`.
- DAE: each equation operation carries a `provenance` span (seen in Rover's `continuous_equation_operations`).
- Structural: incidence rows and matching name equations `f_x[n]`, with the original text alongside.
  How `n` relates to the DAE's equation order is **unverified**.

**The gap: `upstream-issues.md` E3.** `DaeProvenance` records *that* an equation came from source,
not *which component instance* brought it in. A span alone cannot tell apart the Ohm's laws of
two resistors, since both come from the same line of the same class; Flatten knows the instance,
and the DAE drops it. Drivetrain has one resistor, so it is unambiguous there, and **any model with
two instances of a class is not**. Per `CLAUDE.md`, the answer is to **instrument Rumoca** to carry
the instance through DAE construction, not to have HRW guess it; that is also a natural upstream PR.

**"Anything else with an identity" — candidates, each needing its identity checked first:**
components (`R`, from declaration through Instantiate to the variables they own), connections
(a `connect` through Flatten's connection sets to the equations it generates), and blocks
(Structural's BLT blocks).

**Same model as variables:** one Rust computation shared by HRW and the report
(`compile_report::mentions_by_stage`, generalised), counts per stage, arrows in pipeline order,
and gathered items recording what was being found.

**Relates to:** `src/find_bar.rs`, #93 (the source view), #94 (walk-throughs), `docs/tech-debt.md`
item 16 (references by number), `docs/upstream-issues.md` E3.

<!-- The egui window was deleted on 2026-12-11; these files went with it. -->
<!-- historical: src/find_bar.rs -->

## 96. Live stepping of `pre()` lowering — RAISED 2026-12-17 (moved from `tech-debt.md`)

The Events tab shows `pre()`, `edge` and `change` already expanded, from the compile's record.
Watching the expansion happen, one site at a time under a breakpoint, needs a tracing seam inside
`lower_history_operator` in `rumoca-phase-dae` — a `crates/` change, and a candidate for the
upstream observability PR. The account of why the old live path was deleted is in
`docs/tech-debt.md`, *Live stepping is what did NOT come back*.

## 97. Name Instantiate, Typecheck and Flatten DefIds — RAISED 2026-12-17 (moved from `tech-debt.md`)

Only the Resolve stage's `def_id` leaves are labelled with their class, because the compile
instantiates from a tree with its own DefId numbering (`tree_facts::def_index_for`). Labelling the
other stages needs the compile's own tree, or a DefId → name map from it, captured: a `crates/`
change. Today those stages show no label, never a wrong one.

## 98. Follow the DAE's other numbered references — RAISED 2026-12-17 (moved from `tech-debt.md`)

Following resolves the DAE's `coordinate` numbers to names (`bridge::mention_index_numbered`), and
counts say "found". The DAE's other `variable: u32` fields — discrete targets, clocks, previous
values, event transactions — and later stages' numbered registers are not resolved yet. Each must
be verified from `rumoca-ir-dae` the way coordinates were, not guessed from one model.

## 99. Backward links in the report's Transforms and Structural views — RAISED 2026-12-17 (moved from `tech-debt.md`)

The window's "← in DAE" link (`structural_view::DAE_LINK`) has no counterpart in the report page,
which has no cross-stage select yet. `SimplifyView::to_json` already carries `dae_owner`, so the
data is there; the page ignores it.

## 100. Walks that teach the algorithm at its stage — RAISED 2026-12-23 by Doug

Walks say *what* Rumoca did at a stage, not the mathematics behind it. A stop at Structural,
Index reduction or BLT should name the textbook algorithm Rumoca uses there (Hopcroft–Karp
matching, Tarjan's strongly connected components, Pantelides), give its core idea, and work it
on the model's own equations (Night's, for HCF). Older explanations are in
`docs/compiler-phases/` in git history (deleted 2026-12-23), but the source is the arbiter;
the change is to `docs/walk-writing.md`, making it a rule for those stages, with the review pass
checking the algorithm named is the one Rumoca's source runs (read the source, not a function's
name). Doug chose to do *questions recorded beside a walk* first (same day), since those
questions will show which algorithms he stumbles on.

## 101. Walks as a durable store of knowledge about HCF models — RAISED 2026-12-23 by Doug

*"I will want to accumulate knowledge in the walks of HCF models and simulations."* Today walks
and their `questions.md` live in `.hrw-bridge/walks/`, which is gitignored: not backed up, not
carried between machines, and lost to `git clean -x`. Once HCF's files come into this project,
walks become accumulated knowledge rather than message traffic, so where they live is a real
decision. **To discuss with Doug before building**, after HCF is brought in. Questions to settle:
whether walks are committed (and where: beside the model, or in a walks directory), how a walk
written for one version of a model is kept honest when the model or Rumoca changes (today a
walk is checked against the run it was written for), and whether the questions recorded beside
a walk are private (the personal-information question of 2026-12-23).

**Agreed 2026-12-23, after looking at HCF's repository:** HCF stays its own public repository (its
600 MB of audio and sources, its publishing and its no-private-content rule rule out merging it
here, and copying its models into `test-models/` would fork them), and HRW reads it in place, as a
first-class project. **Doug: HCF is also the template for a future project, HMS ("How the
Manhattan Project Succeeded").** So HRW's link is to a *kind* of project, not to HCF: a project
describes itself in one small manifest at its root (where its models, chapters and sources are,
and which chapter covers which model), and HRW reads any project that has one — grouping its
models when opening, resolving its libraries, and giving the walk writer its narrative and
sources to cite. Walks are then keyed by project and model, so the storage decision above serves
HCF and HMS alike. **Built 2026-12-23** (slices 1–3: HCF's manifest, `src/project.rs`, the Purpose
tab and the walk writer; `DECISIONS.md`). **Walk storage settled 2026-12-24**: walks are committed
in `hrw/walks/<project>/<Model>/`, a rewrite revises the old walk, and questions are not recorded:
when Doug asks, the conversation's questions and answers improve the walk (`DECISIONS.md`).

**HRW is HCF's fourth way in.** HCF's structure (`~/dev/hcf/docs/pages/four-ways-in.md`, agreed
2026-12-21) is four ways in, differing in kind: **the film** (what happened, in order; a
films-only viewer must still get a correct story), **the account** (why, and how we know; the only
way in that carries the evidence), **the model** (the claims made exact), and **the simulation**
("compiling and running the models in HRW"). Two of its rules bind HRW's part (Doug, 2026-12-23):
**"each should point to the next"**, so the link runs both ways and a model opened in HRW shows
where it sits in the narrative (its chapters, the film or plot it drives, the passage that explains
it, the sources that passage cites); and **"each way in must be correct on its own"**, so HRW
presents HCF's own account and sources, not Claude's paraphrase. The manifest must carry that
model-to-narrative map. **The user is Doug for now, "but later, who knows?"** — so walks, which are
prepared ahead and checked against a run, are the part that could serve another reader, and
Doug's questions and the answers to them must stay out of anything another reader sees.

**How HRW tells a project's model from a plain one — agreed with Doug 2026-12-23.** By the
manifest alone, found the way git finds `.git` and Cargo finds `Cargo.toml`: on opening a model,
HRW walks up from the model file's folder toward the root looking for a project manifest.
- **Found, and the manifest lists the model:** a project model. HRW reads its chapters, the film
  or plot it drives, the passage that explains it and the sources cited, shows that context, and
  hands it to the walk writer.
- **Found, but the model is not listed:** in the project with no place in the narrative; HRW says
  so ("in HCF; no chapter uses this model"), which also points at a gap in the manifest.
- **None found:** a plain Modelica model, handled exactly as today, with no narrative and walks
  without a story half.

**Nothing is decided by name or resemblance** (`identity-and-provenance.md`, no heuristic
name-matching): a model is never HCF's for mentioning reactors or sitting in a folder named
`hcf`. **A copy loses the link on purpose**, since a copied `Night.mo` may have drifted from the
one the chapters describe. **HMS needs only its own manifest at its own root.** A list of project
roots in HRW's settings may exist for browsing (grouping a project's models in the open dialog),
but membership still comes from the manifest, never from that list.

**A third kind of project: HCSF, "How Controlled Systems Fail"** (Doug, 2026-12-23): software
factory techniques producing models that make controllers fail and controllers that make models
fail — **simulation-based falsification** and something close to **mutation testing**, and for the
VVUQ destination, scenario selection and coverage (ISO 34502); `controller-testing.md` already
names it. Its models are generated in quantity rather than written for a narrative, so the
manifest must not assume chapters and films: a project declares what it has (narrative, generated
cases, requirements), and HRW reads what is there.

**Which HCF films a model drives — checked 2026-12-23 in `~/dev/hcf`** (Doug had thought none
did). Several do, from Rumoca runs made ahead of time and stored as page data, not live:

| Chapter | Film | Driven by |
|---|---|---|
| 10, 13 | the control-rod film (`pages/src/rodfilm.js`) | to the button: `Day.mo` via Rumoca (`tools/day.py` → `pages/data/day.json`): margin, xenon, power; rod depths set from that margin, interpolated between two published rod states (INSAG-7 Annex I p. 39, Fig. II-6) |
| 3, 9 | the day's film and gauges | `Day.mo` (`day.json`) |
| 12 | the last minute | power curves: `Night.mo`'s six cores via Rumoca (`tools/night.py` → `night.json`) |
| 7 | seconds after the push | `Push.mo` via Rumoca (`tools/push.py` → `push.json`) |

**Not from a model, even inside those films:** the seconds after the button in the chapter 10
and 13 rod film (power and reactivity are the Soviet experts' calculation, read by eye from
INSAG-7 Annex II Fig. II-11, in `scram.js`, not `Night.mo`); the rods' travel after the button in
chapters 12 and 13 (0.4 m/s, a published speed, computed directly); and the other films
(introduction, chapters 2, 4, 5, 6, 11, 14), drawn from the record and the prose. Chapter 7's
steam-versus-fuel film evaluates `Day.mo`'s steam formula in Python (`tools/lowpower.py`, part 1);
its part 2 runs `NightPowers.mo` through Rumoca for chapters 7 and 13.

**HCF already runs Rumoca live in the page:** `pages/src/live.js` runs Rumoca compiled to
WebAssembly in a worker, so a reader's slider re-simulates `Day.mo` on their own computer
(chapters 3 and 10) — a small form of the fourth way in, inside the second.

**So the manifest's model-to-narrative map records, for each film and plot:** whether a model run
drives it, which model and which variables, and which tool wrote its data. A walk in HRW can then
say "this curve is the one chapter 12's film draws" and have that checked, and it can say when a
film's curve is a published figure rather than the model, as the post-button seconds are.

## 102. Each level made more interesting by the other — RAISED 2026-12-23 by Doug

*"I am also hoping to make the most of your incredible ability to integrate facts and knowledge
from many levels in order to make each level's presentation more interesting."* Two things built
already do it: **walks**, whose *In the system* and *In Rumoca* halves mention each other, and
the plots' **two kinds of event markers**, Rumoca's events (a root crossing, a `when` firing) on
the same time axis as the system's (the button at 01:23:40, the power passing 530 MW).

**Where the same move could go next**, with HCF's models as the case:
- **Stage views:** a BLT block in Night's Structural tab labelled with the physics it solves (the
  void-feedback loop: power, steam fraction and reactivity solved together), so an algebraic loop
  has a meaning as well as a shape.
- **The solver's step plot:** the step size collapsing near 01:23:43 is the integrator meeting
  prompt criticality; saying so makes a diagnostic the night's turning point, seen from inside.
- **Index reduction and initialization:** why a constraint exists, in the system's terms, beside
  how Rumoca handled it.

**The rule that keeps it true, from the markers:** each level's facts come from that level's own
authority, and the link between them is checked. Rumoca's facts come from the run; the system's
come from the model's own variables, which cite HCF's sources (HCF's "verify, never recite");
neither comes from Claude's recall. A cross-level explanation is only as good as its weaker half,
and it is the most persuasive kind, so it is the one that most needs the check (charter
Decisions 7 and 21). Shapes the HCF work of #101, after the 0.11.1 rebase.

## 104. A report that works for someone else — RAISED 2026-12-24 by Doug

Doug asked whether a friend with Rumoca v0.11.1, this extension and Claude Code could open an
exported report and have his experience. Not today: the extension opens only pages written on its
own machine (no command opens a received `.html`); its repository must hold `hrw/`; the code links
and breakpoints name lines in the fork's instrumented crates, which differ from upstream's (line
417 of `rumoca-phase-parse/src/lib.rs` is not upstream's 417); a breakpoint stops only under a
debugged HRW running the model, whose folder (HCF) the friend lacks; and the **+** tray reaches
Claude only through this repository's hook.

**What it would take:** an *Open report file* command; the page recording the commit it was
written at, its links resolved against the open checkout, and a warning when that checkout is not
that commit; and the model's files carried with the page or named as missing. A shared page that
quietly links the wrong lines would teach its reader something false, so the commit check is the
part that cannot be left out. Serves #105 if that goes ahead.

## 105. A book installed in VS Code: calculus in context, powered by Rumoca — RAISED 2026-12-24 by Doug

*"I'm trying to figure out how to leverage what we've built to create something better than
'Calculus in Context'. I'm envisioning something like a book which can be installed in VS Code.
The book would provide the context (e.g. the Chernobyl disaster) for learning calculus, powered by
Rumoca."* A vision, not a plan: recorded so it is not lost, and outside HRW's scope (charter §2),
so it would be a project of its own, as HCF is. Doug: *"merely some idle musing."*

**The line worth keeping: Claude Code as the tutor is what *Calculus in Context* never had.** That
book builds calculus from models (an epidemic) that the reader steps through numerically; a reader
stuck on a step had the page and nothing else. A book in VS Code has the conversation beside it,
which is HRW's own discovery (charter Decision 20: the conversation is the center).

**Most of it exists, in HCF rather than HRW.** HCF is already the accident in Modelica models,
narrated simulations and sourced chapter pages. A book is HCF plus a reader that runs the models,
the calculus brought forward as the subject, and the tutor. HRW would lend machinery, not content:
walks (stops whose prose is checked against the run), plots with the system's events on the time
axis, pages inside VS Code, the conversation. Rumoca's stages would not appear: to a calculus
reader Rumoca is the engine, not the subject.

**The calculus the night carries**, each already in Night: the derivative as the power's rate of
change, and why positive feedback makes it exponential; the reactor period as the exponential's
time constant; the energy deposited as the integral of power; power, steam and reactivity as
coupled equations; the solver's step collapsing near 01:23:43 as why Euler's method fails on stiff
growth; the six disputed scram values as how far a conclusion depends on its inputs.

**The hard parts:** installation (HRW is built from a fork's source; a reader needs a packaged
engine, upstream's released builds or a WebAssembly build in the page, not checked); the book must
stand without the tutor, which needs an account; and accuracy at scale, every claim checked against
its source (HCF's "verify, never recite", the walk checker). **Timing:** outside Doug's sequence
and beside the VVUQ destination; recorded, not started. #104 is the step that serves both.

**The two levels, seen in HRW itself** *(Doug, 2026-12-25)*. *Calculus in Context* holds that a
differential equation is both a language for saying what a system does and a mechanism for
calculating what was said. Reading *Modelica by Example* beside the `FirstOrder` run walk made
that concrete: *"The MBE book is mostly about using differential equations as a language. The
'Before you start' list is entirely about the mechanism for calculating solutions. All of this
demonstrates the tremendous potential for creating a much better 'Calculus in Context' book, a
much better MBE book and much better differential equations books in general, all by building
upon Rumoca."*

- **Books usually pick one level.** MBE teaches the language and leaves the solver a black box;
  numerical-methods books teach the mechanism on equations nobody cares about. *Calculus in
  Context* tried to hold both, on paper, where nothing runs.
- **Rumoca holds both on the same equation.** The reader writes `der(x) = 1 - x`, runs it, and
  steps into how BDF chose each step: the language level in the model and its walk, the mechanism
  level in the run walk's readings, Rumoca's stages and the solver's code.
- **And the mechanism is real code, open to read and to fix.** The same day, a run walk's writer
  noticed HRW's order plot was one step early, which traced to a Rumoca defect, reproduced and
  fixed (`upstream-issues.md` S1). No textbook's account of a solver can be stepped through,
  questioned, and corrected.
- **So the idea widens** from one calculus book to a family: a better *Calculus in Context*, a
  better *Modelica by Example*, and differential-equations books generally, each built on Rumoca,
  with the conversation as the tutor.

## 106. Co-simulating a Chernobyl model with a controller in C++ — RAISED 2026-12-25 by Doug

*"I am trying to understand how HRW could be used to co-simulate a Chernobyl model with a
controller which we would implement in C++."* Software-in-the-loop: the plant in Modelica, run by
Rumoca; the controller as real C++ code; a master that steps them together. This is a VVUQ practice
in its own right (testing real controller code against a plant model), close to Doug's dSPACE
S-function work, so C++ is the point here and the "compare with Rust" rule (which governs
analogies) does not apply.

**The precedent is Doug's robot-risk-lab** (`~/dev/robot-risk-lab`, `src/cosim.ts`,
`src/controllers/ExampleTwoLayer/`, `docs/real-controllers.html`): a C controller exporting FMI
3.0's co-simulation functions by name and signature (not a packaged FMU), a JSON model
description in the shape of `modelDescription.xml`, and a TypeScript master that, every 10 ms,
sets the controller's inputs from the plant, reads its command, applies it with `set_input`, steps
the plant and calls `fmi3DoStep`. It compiles to WebAssembly only because it runs in a browser,
against Rumoca 0.10.4.

**Natively there are two routes, and the second is Rumoca's own** *(corrected 2026-12-25: this
first named only route 1, as if Rumoca had no coupling of its own)*.

| | 1. FMI style, as robot-risk-lab | 2. Rumoca's lockstep coupling |
|---|---|---|
| Who runs the loop | a master we write in Rust, around `rumoca_sim::SimulationSession` (`set_input`, `step`, `advance_to`, `get`, `time`) | Rumoca's scheduled simulation, `rumoca sim --config <rumoca-scenario.toml>` (`rumoca-sim/src/scheduled_sim/`) |
| What the C++ controller is | a library exporting `extern "C"` FMI-named functions, linked with the `cc` crate or loaded from an FMU's shared library | its own process (`[external_interface] command`), speaking UDP (`[transport.udp]`) with FlatBuffers messages routed to model variables (`[schema]`, `[send]`, `[receive]`) |
| Pacing | the master's communication step | `mode = "lockstep"` (the default when coupled: wait for each controller packet before stepping), `realtime` or `as_fast_as_possible`; `steps_per_packet` and `[lockstep]` rates for a slow controller over a faster plant |
| The practice it matches | automotive and FMI, closer to Doug's Caterpillar work | robotics and flight-controller SIL (the docs' example routes motors in and a gyro out) |

Route 2 is documented in Rumoca's user guide (`docs/user-guide/src/simulation/scenario-tomls.md`).
It has a third relative, `rumoca sim --serve-stdio`, a line-per-command JSON protocol over the
session (`rumoca-sim/src/session_protocol.rs`). **Route 2 suits HRW's purpose better**: it is a
coupling Rumoca provides, so learning it is learning Rumoca, where route 1 is learning a loop we
built around it.

**Where it lives: a run HRW observes, not a feature of the window.** A co-simulated run is a
different run from the one preparation HRW's tabs show, so under *every tab observes the run that
simulates* HRW learns to observe that run, with a test proving it does; on route 1 the master is
shared Rust (likely on HCF's side, whose subject the controller is). **Checked for route 2** (`cosimulation-plan.md`, step 1): HRW's tabs observe the scheduled
run's own preparation. **Unchecked:** whether route 1 does; and whether 0.11.1 still accepts
inputs only at the top level (0.10.4 did; robot-risk-lab added a top-level input per command;
the tank's `q_in` is top-level, so it did not test this).

**Route 2 run, 2026-12-26: `hrw/examples/cosim/tank-level`.** A tank plant (`TankLevel.mo`) under
`rumoca sim -c`, packet-paced lockstep, coupled over UDP and FlatBuffers to a C++20 PI controller
in its own process; 600 steps, the two sides' logs agree row for row, and the steady states match
the physics. What running it taught that reading had not:

- **A coupled input needs a value before the first packet.** Rumoca builds the session and solves
  the initial equations before any packet arrives, and refuses an input with neither a checked
  default nor a runtime value (`start` does not count). The command is routed into a scenario
  local with a default, and `[signals.model_inputs]` copies it into the input before every step.
- **The codec is a fixed-layout subset of FlatBuffers.** Rumoca lays each message out once and
  drops a received packet of any other size, then still steps the plant on the old input. The
  controller must force default-valued fields into its packets; the schema uses 4-byte fields
  (that doubles would make the two sides' sizes disagree is reasoned, not tested).
- **The controller speaks first**, since Rumoca waits for a command before its first step, and
  takes its time from the sensor packets, since lockstep has no clock.
- **A Rumoca bug: quit keys were ignored while lockstep waited** (`upstream-issues.md` S2, fixed
  in `cd7c66271`).

**What the controller would be, and the cost.** The RBMK's own discrete control: the automatic
power regulators and the AZ-5 scram logic. Sampling makes timing part of the physics
(robot-risk-lab measured about 2% on impact speed at 10 ms), and in Night the scram's timing is the
story. The cost is sourcing: INSAG-7 describes what the regulators did, probably not their
algorithms, and under HCF's rules every part of the controller needs a source or a label saying it
is assumed.

**Scope: settled by charter v1.29 and v1.30** (2026-12-25), which put co-simulation with Rumoca
as a participant in scope, through FMI or Rumoca's own lockstep coupling, SIL now and HIL once
there is hardware, with controller code in C or C++.
**Timing:** learning simulation (the sequence's step 3) or later. Doug is learning Parse. The
coupling has been run (the tank example, above). **HRW's side is built** (2026-12-26,
[`cosimulation-plan.md`](cosimulation-plan.md), steps 1–5): *Open scenario…*, Rumoca's scheduled
loop embedded with HRW as host, Rumoca's pacings and a live plot, and the C++ controller's timer
and operator input. Chernobyl (step 6) after.

## 107. A walk of a defect and its fix, attached to a pull request — RAISED 2026-12-25 by Doug

When Rumoca's BDF order defect was reproduced (`upstream-issues.md` S1) and fixed (`1af2d3f03`),
Claude listed what Doug would need to understand before opening the pull request: what a BDF
method's order is, what a continuous extension is, the order of events inside diffsol's
`step()`, and the finite-difference test. Doug: *"You essentially offered to provide a walk, and
even listed the 'Before you start' items."* And it was what he had in mind when he asked about
standalone exports (#104): *"I had envisioned attaching a standalone export to a PR."*

**The idea: a walk about a code change**, beside the walks about a model, a run and a stage. Its
stops would be:
- the scenario that shows the bug in HRW (for S1, the order plot on a run's Simulation tab);
- the code path, linked by `hrw://src` with breakpoints where it is in this repository, quoted
  where it is not (diffsol's `step()` lives in Cargo's cache);
- the reproduction, and the fix;
- the regression test, and what it measures.

Its *Before you start* cites HRW's verified readings where they exist (for S1, Heath's *BDF
Methods* and Wikipedia's *Backward differentiation formula* are on the list) and explains the
rest in the walk (continuous extensions, the finite-difference degree test).

**Attached to the pull request as a standalone export**, so a maintainer sees the bug and the fix
on a real run instead of reading about them. That is where it meets #104: a report that works
for someone without HRW.

**What it needs, none of it built:**
- a walk kind keyed to a change (a commit or a diff), not to a model's text;
- an export that works without HRW installed (#104's open question);
- the run before and after the fix, side by side, or two runs of the same model on two builds.

**S1 is the worked example.** Timing: Doug's call, at his first pull request.

## 108. Code pages for Rumoca's algorithms, starting with matching — RAISED 2026-12-31 by Doug

**Waiting, by his choice**: the controller and simulation stacks come first. The design is kept here.
What a code page is, and its two kinds, is charter Decision 27; what every code page keeps to is in
[`visualizing-rumoca.md`](visualizing-rumoca.md), *A view or a code page*.

**What differs from the tank's page.** An algorithm has steps, not milliseconds, so a picture of its
state takes the timeline's place. For matching: the incidence matrix with the current pairs, the
edge being explored, and the stack of equations that have been asked to move.

**Chosen scenarios**: a few small models that together reach every important branch. Count the lines
that really ran.

**My run**: made on demand from the recording Matching ▶ plays, and disposable.

- Its moments are the view's steps, so one click goes from a step to the code that took it, and
  another comes back.
- Its sentences come from recorded facts through tested code. Interpretation belongs in walks.
- Without a special build it cannot count lines, so it lights only what the recorded steps prove,
  and says so. Clicking a line this run never reached says that, and offers a chosen scenario that
  does reach it.
- A large model has thousands of steps, so it jumps to the ones that matter: a pairing undone, an
  equation that failed, the end.

**Both** name the Rumoca commit they describe, and prefer no change to Rumoca; one that is needed is
proposed first.

**The order**: the smallest model that backs up, alone; then the other scenarios; then *my run*,
linked with Matching ▶. Stop after each for his reaction.

**Found in the source on 2026-12-31; check again before building:**

- Each kind of `MatchingStep` is emitted at one place in `matching.rs`, so a step identifies its line.
- Skipping a variable already visited emits nothing, and the relocation search inside
  `try_claim_preferred` is not observed.
- `grow_maximum_matching` takes no observer. Only index reduction's screens call it
  (`sortability.rs`, `demotion_screen.rs`), so the page must say what it does not show.
- The notes disagree on which model is the smallest that backs up: count on the matching the real
  compile runs.

## 109. Follow-on films, starting with a loop that has no phase margin left — RAISED 2027-01-01 by Doug

After `examples/cosim/lateness_film.html`, Doug wants more films of the tank and its controller, *"to
depict circumstances such as using up all phase margin"*. Made one at a time, when he asks for it.

**The first**: the delay grows from run to run until the swings no longer die away. It follows one
thing through time, the reserve as it is used up. Draw it from recorded runs, as the first film is.

- **Phase margin belongs to a linear loop.** The pump has a maximum and the outflow is not linear, so the
  film must say which swings it speaks of, and must compute the margin from the recorded settings
  rather than quote one.
- **It comes after the walk** *Late, and it doesn't matter*, whose question is how late is too late.

**Every symbol shows the kind of quantity it stands for**: a flow is a dial and never a glass, which
reads as a level (Doug, 2027-01-01, on the first film). Checking the numbers does not find this.

**Every film says how it relates to the timelines page**, and the page says it too: which scenario it
is like, and what it shows that the page does not. Doug asked for that after the first film, which did not.

---

# Delivered and closed

**These items are done. Their planning prose was deleted 2026-08-01** — it described work that
now exists as code, and a backlog is for what has not been built.

**The numbers are kept, and that is the point.** They are cited **55 times** outside this file,
18 of those to #40 and 12 to #44, many from source-code comments. A deleted number turns every
one of those into a reference to nothing — the exact silent rot this cleanup exists to stop. So
each keeps one line saying what it was and where it landed; the reasoning is in git history,
`../DECISIONS.md`, and the code itself.

| # | What | Delivered | Where it landed |
|---|---|---|---|
| **#1** | Narratives for *simulation*, especially convergence-failure troubleshooting | 2026-07-21 | `gen_trace` runs simulation after compilation |
| **#2** | Test model *purpose hints* — in the file and in the app UI | 2026-07-20 | the `// purpose:` convention; `read_purpose`, shown under the filename |
| **#3** | Directory naming / organization | 2026-07-20 | `docs/understanding/` → `docs/compiler-phases/` |
| **#6** | Initialization stage: detect over/under-determined *user* initialization | 2026-07-20 | over-determination only; the rigorous form is **#7**, still open |
| **#8** | Step-mode plotting for discontinuities | 2026-07-21 | `worker::discontinuity_segments`, gated on `SimData.has_discontinuities` |
| **#12** | HRW architecture document — how the code works | 2026-07-21 | `architecture.md` |
| **#14** | Rank deficiency visualization in the incidence matrix | 2026-07-22 | unmatched rows and columns get faint red bands |
| **#16** | Animated BLT block discovery (Tarjan’s SCC algorithm) | 2026-07-22 | `tarjan_anim.rs` |
| **#25** | Live breakpoint arming on an already-running debug session | 2026-07-24 | the HRW Debugger Bridge extension; protocol in `debug-set-sites.md` |
| **#27** | Equation sheet — the flat DAE in readable math notation | 2026-07-25 | `equation_sheet.rs` |
| **#28** | Source-to-equation traceability — bridging the OO/flat divide | 2026-07-25 | `source_map_ui()` in `app.rs` |
| **#29** | Solver stepping visualization — what the integrator does at each step | 2026-07-25 | solver diagnostics: step size, Newton iterations |
| **#32** | In-app lab view — labs rendered inside HRW with clickable navigation | 2026-07-25 | three UI modes; superseded in shape by **#42** Answers |
| **#39** | Crash and diagnostic log — troubleshootable without a live session | 2026-07-28 | `src/diagnostics.rs`, `tools/crash_probe.rs`; `architecture-reference.md`, *Supporting modules* |
| **#40** | Instrument `pre()` lowering | 2026-07-29 | `pre_lowering_anim` on the Events stage. **The finding** — phases take an *observer callback*, not a `LiveTrace`, since that dependency would run backwards through the pipeline: `DECISIONS.md` 2026-07-29 |
| **#44** | Show `Matching ▶` when the Structural stage is singular | 2026-07-29 | one UI condition — the feature was *written and then gated out of reach*, and nothing tested it: `tech-debt.md` |
| **#4** | Reconsider the arc close-out gates | obsolete 2026-12-23 | the arc close-out ritual is gone; it survives only in `DECISIONS.md` |
| **#10** | Cross-stage identifier tracking | delivered | *Find variable*: `hrw::finding`, `gpui/src/window/find.rs`, `source_mentions.rs` |
| **#24** | Compiler-phases docs as guided labs | obsolete 2026-12-23 | labs and `docs/compiler-phases/` both retired |
| **#33** | Comprehensive tooltips | delivered | `stage_hover`, matrix hover lines, tree field help in the GPUI window |
| **#34** | Sub-view and tree-node navigation links | delivered | `hrw://stage/<s>/<view>`, `…/node/<path>`, `…/frame/<n>` in `links.rs` |
| **#35** | Multiple lab documents and progress tracking | obsolete 2026-12-23 | labs retired; progress tracking forbidden by `CLAUDE.md` |
| **#36** | Modelica syntax highlighting in the source view | delivered | `gpui/src/window/source.rs`, `SourceHighlight::lexed` |
| **#37** | Reverse identifier tracking | delivered | `ViewEvent::Follow` and `LightSource` in the GPUI views |
| **#40a** | Original proposal text for #40 | delivered | `pre_lowering_anim.rs`; live stepping is #96; the observer finding is in `DECISIONS.md` 2026-07-29 |
| **#42** | Answers — HRW as a channel for Claude's answers | obsolete 2026-12-23 | the HRW Answer was removed 2026-11-07 (charter Decision 19); walks now route through panes |
| **#47** | Cross-platform labs | delivered | subsumed by charter Decision 19; `hrw://systemmodeler`, `hrw://notebook` |
| **#48** | The full gate under one minute | 2026-08-21 | lever C shipped; lever B declined on fidelity |
| **#49** | A narrow fixture lab per HRW feature | obsolete 2026-12-23 | labs retired |
| **#51** | The MSL example corpus | delivered | `tools/survey_msl.rs`, `docs/reports/msl-survey.csv` |
| **#52** | One corpus list with a filter | 2026-08-03 | `survey::matches_filter`, the library dialog; the fidelity join was declined on evidence (a constant column) |
| **#58** | A reading path, then a pass on `app.rs` | obsolete 2026-12-23 | `app.rs` went with egui; `architecture.md` and `rust-for-cpp-readers.md` are the reading path |
| **#59** | A draggable LHS/RHS divider | obsolete 2026-12-23 | built for egui (`SplitState`), deleted with it 2026-12-11 |
| **#62** | Organizing the labs list | obsolete 2026-12-23 | there is no lab list |
| **#63** | Answer from a lab that already exists | obsolete 2026-12-23 | labs and the HRW Answer both gone |
| **#64** | Promote "Claude's answer" to a fixture | obsolete 2026-12-23 | the HRW Answer was removed 2026-11-07 |
| **#65** | "Claude's answer" as the centre of the UI | obsolete 2026-12-23 | answered by charter Decisions 19 and 20: the conversation is the centre |
| **#70** | Can Claude see where the debugger is stopped? | delivered | settled (no), and superseded by #72 |
| **#71** | The Debug button says "armed" when nothing listens | delivered | `live_debug::BreakpointAck`, `vscode-extension/src/arm_verdict.ts` |
| **#72** | Claude should see the debug session | delivered | `vscode-extension/src/debug_state.ts`, `.hrw-bridge/debug-state.json` |
| **#73** | Station 5 as a live-trace debugging session | obsolete 2026-12-23 | a lab station; `matching_ledger.rs` and live debugging survive in code |
| **#74** | Only the first Debug press worked (cppvsdbg) | delivered | the cppvsdbg fact is in `setup-windows.md`, `debug-set-sites.md`, `running-things.md` |
| **#75** | The ack answered the wrong question | delivered | `BreakpointAck::NotArmed` / `Unreportable` in `live_debug.rs` |
| **#77** | A live lab needs three panes | obsolete 2026-12-23 | lab mode and egui both gone |
| **#79** | `LoopWithInertia` as the tearing lab's final act | obsolete 2026-12-23 | labs retired |
| **#80** | The divider jumps when the window is maximised | obsolete 2026-12-23 | an egui defect |
| **#81** | A pendulum test model for index reduction | delivered | `test-models/CartesianPendulum.mo`; Rumoca reduces it since v0.10.4 |
| **#83** | Implement general Pantelides for Rumoca | 2026-11-04 | closed by upstream: v0.10.4 reduces the pendulum and the ladder is green (`pantelides_ladder.rs`) |
| **#91** | Widen the capture suite | obsolete 2026-12-23 | `capture_suite.rs` went with egui; `gpui/examples/shot.rs` replaces it |
| **#92** | Resolving "this" | 2026-11-07 | the Question Bar (`gpui/src/window/question.rs`, `question.json`); Doug removed "this" resolution — do not resume as design |
| **#93** | Find variable in the Modelica source | 2026-12-03 | `rumoca_core::reference_trace`, `source_mentions.rs`, `gpui/src/window/find.rs` |
| **#66** | A curriculum lab for every phase and algorithm | superseded 2026-12-23 | by walks: an algorithm is taught at its stage by a walk (#100), written when Doug reaches it |
| **#94** | A living "How Rumoca Works" guide in VS Code | superseded 2026-12-23 | by walks (Doug's ruling): the guide's two chapters were never read and were deleted with `src/guide.rs`; walks do its job and are used |
| **#41** | Claude's teaching database — infrastructure for answering Doug's questions | obsolete 2026-12-23 | stages A–C landed (`docs/provenance.md`, `doc_citations`); its subject, `docs/compiler-phases/`, and the question ledger were deleted |
| **#89** | Three stations `connect-expansion` owes | obsolete 2026-12-23 | the labs were deleted; the test model needs (a redundant or reversed `connect`) remain good walk material |
| **#103** | A stage walk's stop arms a breakpoint at the code it describes | 2026-12-24 | `hrw://breakpoint/src/<file>#<symbol>` (`links::HrwLink::ArmBreakpointInCode`, `bridge::resolve_breakpoint`), checked in walk prose; armed by the window and by the report through the extension |

**Not listed here, and deliberately:**

- **#50** — *declined*, not delivered. Its entire job is to stop test-coverage measurement being
  re-proposed, so deleting it would invite the proposal it exists to refuse.
- **Partly delivered items stay in full** (#9, #11, #45 and others): each still has open work.

*(36 items were cut to rows here on 2026-12-23, in the cleanup after the 0.11.1 rebase: the
delivered ones, and the ones whose premise went with the egui window, the labs or the HRW Answer.
Their full text is in git history.)*

<!-- historical: src/guide.rs -->
