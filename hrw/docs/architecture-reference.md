# HRW Architecture — the reference

**Purpose:** how each HRW subsystem works, in detail: the worker, the window's shell, the
tree inspector, the painted views and steppers, the Claude bridge, the supporting modules,
the instrumentation surface, and why the big design choices were made.
**Status:** reference, Claude's. Look things up; do not read end to end.
**Read when:** you need the detail behind [`architecture.md`](architecture.md), which is
the map and the place to start.

This is lookup insurance (Doug, 2026-08-23: *"That is how insurance works."*): kept
accurate where checkers reach it, not polished. `qualified_citations_resolve` checks every
code symbol it names. Where it and the code disagree, the code is right. The stage roster
and module sizes are in `architecture.md`; the Windows debugging record is in
[`setup-windows.md`](setup-windows.md); the testing architecture and the scale and safety
rules are in [`long-runs.md`](long-runs.md).

---

## The worker thread

**File:** `worker.rs`

### Why a separate thread?

The window draws a frame at up to ~60 fps, and drawing must never wait more than
~16 ms. Compiling a Modelica model takes hundreds of milliseconds; simulation
can take seconds. So all compiler and solver work runs on a dedicated **worker
thread**, communicating with the UI via `std::sync::mpsc` channels — message
passing with no shared mutable state.

### Channel protocol

Two channels, one in each direction:

| Direction | Type | Purpose |
|-----------|------|---------|
| UI → Worker | `Sender<ToWorker>` | Commands: Compile, Simulate, SetLibraries, OpenDef, SetTracing |
| Worker → UI | `Sender<Answer>` | Results (`FromWorker`: Log, CompileProgress, Compiled, Simulated, DefTree, Libraries), each numbered by the request it answers |

The worker is started with `Worker::spawn_waking(wake)`, and calls `wake` after
sending each result, so the window wakes even if the user isn't interacting. The
window then takes the messages with `Worker::try_recv` (non-blocking) and hands
each to the `Session` (`gpui/src/session.rs`). *(The egui window polled each frame
and was woken by `ctx.request_repaint()`.)*

**Answers are numbered (2026-12-17).** The worker handles requests one at a time, in
the order sent, and numbers each answer by its request (1 for the first message it
received). The `Session` counts what it sends the same way, so it takes only the
answers to the compile and the run it is waiting for. The path could not tell them
apart: a model opened again while it compiles keeps its path.

### The `Worker` struct

```rust
pub struct Worker {
    tx: Sender<ToWorker>,       // Send commands to the worker
    rx: Receiver<Answer>,       // Receive results from the worker, numbered
}
```

Owned by the window's `Session` (`gpui/src/session.rs`). The actual compilation state (`Session`, loaded libraries, etc.)
lives in `WorkerState` on the worker thread — the UI never touches it.

### Progressive streaming

Compilation doesn't wait until every stage finishes before reporting. All stages
are grouped in a `StageBundle` struct. After each stage completes, the worker sends
a clone of the bundle via `FromWorker::CompileProgress`; the window stores it
so tabs update in real time:

```
parse completes    → send CompileProgress { parse: Some(...), resolve: None, ... }
resolve completes  → send CompileProgress { parse: Some(...), resolve: Some(...), ... }
...
solve_lowering     → send Compiled { all stages + def_index }
```

This lets the UI update the tab bar and tree inspector progressively — the user
sees each stage appear while later stages are still computing.

### The Rumoca Session

The worker owns a persistent `rumoca_compile::Session` — Rumoca's incremental
compilation workspace (the same type the LSP server uses). Library dependencies
(the MSL — ~15,000 files) are loaded once as `DurableExternal` source roots.
Thereafter, each model compile re-resolves incrementally (~0.3s) rather than
re-parsing the entire library. On **recompile** (same model, same source),
the worker calls `session.remove_document()` before `update_document()` to
bypass the session's content-comparison cache — without this, unchanged source
text short-circuits and phase code never re-executes (armed breakpoints would
not fire).

### The compilation pipeline

`WorkerState::compile()` drives the compilation stages in order. **HRW runs no phase
itself**: every tab reads one of two Rumoca calls, and the simulation integrates what
the second returns (`worker::tests::no_tab_is_built_from_a_phase_hrw_runs_itself`).
Stages 1–6 read the session and its compile,
`session.compile_model_strict_reachable_uncached_with_recovery()`:

1. **Parse** — the session's own parse of the document (`update_document`, then
   `get_document(uri).parsed()`) → AST. Not a second parse by HRW (2026-11-27): the
   session expands extension constructs before parsing, so a second parse can differ.
2. **Resolve** — `session.strict_compile_resolved()` → the resolved tree the compile
   then uses (`the_resolve_tab_reads_the_tree_the_compile_uses`)
3. **Instantiate** — the compile's own instance overlay, captured through
   `rumoca_compile::observe`
4. **Typecheck** — the compile's own typed overlay, through the same capture
5. **Flatten** — the flat model in the compile's result (an opaque entry point that
   runs several phases internally, DAE construction among them)
6. **DAE construction** — the `Dae` already carried on the `CompilationResult`, serialized
   directly. **There is no separate call**: `rumoca-ir-dae` is a boundary IR like
   `rumoca-ir-flat` and `Dae` implements `Serialize`, so this stage was never work to
   build — only a tab nobody had added, until 2026-08-03. Its note reports the balance
   (states, algebraics, continuous equations), because that is the claim DAE construction
   makes and the one everything downstream relies on.
Stages 7–12 are **one Rumoca call, observed** (2026-11-26):
`rumoca_sim::prepare_runtime_observed`, the lowering half of the simulate entry, run under
both preparation capture scopes (`rumoca_phase_structural::preparation_trace` and
`rumoca_phase_solve::preparation_trace`). `worker/preparation.rs` builds every tab below
from that one run, and Run integrates the runtime it returned.

7. **Simplify** — the four source transforms solve lowering runs first (evaluable
   parameters, annotated calls, the alias quotient, constants), with the system's shape
   before and after each
8. **Structural** — the first structural analysis the solve path ran, on the simplified
   system, plus the list of every analysis preparation ran and why
9. **Index reduction** — the reducer's records from that run, state selection's route,
   the integrated selection, and the prepared system lowering consumed
10. **Initialization** — the initialization plan lowering lowered, row by row, in
    Rumoca's own roles (`Solved`, `SurplusCheck`, …)
11. **Events** — the DAE's condition algebra as DAE construction recorded it, plus the
    lowered event partition
12. **Solve lowering** — the lowered model's `SolveProblem`

*(Until 2026-11-26 stages 8–12 were HRW's own calls — `inspect_structural_report` and
`inspect_prepare_for_solve` on the unsimplified DAE, and a separate `lower_solve_problem` —
none of which is the preparation Rumoca simulates. Stages 8–11 described 0.9.20 before the
2026-11-07 post-rebase sweep.)*

**Stage 6 is logged in its true position, and that took a correction.** Until
2026-08-04 the DAE stage was built *after* solve lowering and never logged, so the log
showed the chain jumping Flatten → Structural with the phase they both depend on
missing — Doug found it while running the lab that teaches the step. It was moved
rather than logged where it stood, because logging it in place would have reported DAE
construction finishing *after* the five phases that consume its output: a second
fiction in place of the first.

Stages 5–12 depend on Rumoca's `PhaseResult`, which is either `Success(CompileResult)`
(carrying the DAE + flat IR) or `Failed { phase, error }`. When a phase fails, later
stages are skipped and show informational notes ("not reached — Flatten failed").

They also use the `run_stage!` macro to avoid repeating the 7-line log/time/extract/
emit pattern for each stage. The macro captures `log`, `drain_traces`, `bundle`, `emit`,
and `path` from the enclosing scope.

Stage-extraction functions (`structural_stage`, `index_reduction_stage`, etc.) share
fallback handling via `not_reached_stage()` — a helper that returns placeholder stages
for `Failed`/`NeedsInner`/`None` result variants, eliminating duplicated match arms.
`unwrap_success()` extracts the `&CompilationResult` from a `PhaseResult::Success`,
replacing inline `match` arms that were duplicated across five stage functions.

Both `compile()` and `simulate()` use `make_log(&t0, emit)` to build their timing-aware
log closures from a shared helper, avoiding the identical closure pattern.

### Simulation

`WorkerState::simulate()` is a separate pipeline: compile → solve-lower →
`simulate_solve_model()`. It re-compiles rather than reusing the compilation state
because `SolveModel` borrows from `CompileResult`, and the borrow semantics don't
allow storing the intermediate. The result is `SimData` — a plain struct with
`times`, `names`, `data[var][t]`, and `solver_steps` (per-step diagnostics from
the BDF integrator: time `t`, step size `h`, and BDF order `k` at each internal
solver step). `SimData` carries no Rumoca types into the UI.

The simulation pane (`gpui/src/plots.rs`) draws three plots on one shared time
axis, so panning/zooming one moves all three: the **trajectories** (variables vs
time), and below them the solver's **step size** `h(t)` and **BDF order** `k(t)`.
The data comes from `simulation_view::to_json`, which the report draws too. When a
run has no solver diagnostics (an RK45-solved model, say), the pane says so instead.

### Output capture (`OutputCapture`)

Some Rumoca phases emit diagnostics via `println!`/`eprintln!` rather than structured
errors. `OutputCapture` intercepts these at the file-descriptor level and forwards
them as log entries so they appear in HRW's log pane.

**The problem it solves.** On Unix, stdout/stderr are file descriptors (fd 1 and fd 2).
`OutputCapture::start()` creates two `pipe()` pairs and uses `dup2()` to redirect
fd 1 and fd 2 into the write ends of those pipes. Any `println!` or `eprintln!` in
Rumoca library code now writes into the pipes instead of the terminal. After each
Rumoca API call, `drain()` reads the accumulated bytes and the `drain_output` closure
forwards each line as a `LogLevel::Stdout` or `LogLevel::Stderr` log entry.

**The deadlock hazard.** Linux pipes buffer 65,536 bytes. The `drain()` call is
*post-hoc* — it runs after a Rumoca API call returns. If a single API call writes
more than 64 KB to stdout/stderr, the `write()` syscall blocks (pipe full), the
API call never returns, and `drain()` never runs — a classic deadlock. The worker
thread hangs silently with no error signal.

**The fix: concurrent reader threads.** Rather than draining post-hoc, `start()`
spawns two lightweight reader threads (one per pipe) that continuously read into
shared `Arc<Mutex<Vec<u8>>>` buffers:

```
                              ┌─────────────────────────────────┐
                              │  Worker thread                  │
                              │                                 │
                              │  Rumoca API call                │
                              │    └─ println!("...")           │
                              │         └─ write(fd 1, ...)  ───┼──┐
                              │                                 │  │ pipe
                              │  drain() ─── lock(stdout_buf)   │  │
                              │    └─ take accumulated bytes    │  │
                              └─────────────────────────────────┘  │
                                                                   │
                              ┌─────────────────────────────────┐  │
                              │  Reader thread (stdout)         │  │
                              │                                 │  │
                              │  loop {                      ◄──┼──┘
                              │    read(pipe_read_end, 4096)    │
                              │    lock(stdout_buf).extend(...) │
                              │  }                              │
                              └─────────────────────────────────┘
```

The write side of the pipe stays in normal **blocking** mode — the reader thread
keeps the pipe buffer from ever filling, so `write()` never blocks, and
`println!`/`eprintln!` never see `EAGAIN` or panic.

**Lifecycle:**
1. `start()` — flush existing stdout/stderr, create pipes, `dup()`-save originals,
   `dup2()` the write ends onto fd 1/2, close the original write ends (only fd 1/2
   are writers now), spawn two reader threads.
2. `drain()` — flush stdout/stderr (push any buffered `BufWriter` data into the pipe),
   lock each `Mutex<Vec<u8>>`, `std::mem::take` the accumulated bytes, return as strings.
   Called after each Rumoca API call.
3. `Drop` — flush, `dup2()` the saved originals back onto fd 1/2 (restoring normal
   output), close the saved fds. This closes the pipe write ends, so the reader
   threads see EOF and exit. `join()` both threads to ensure clean shutdown.

**Platform scope:** `OutputCapture` is `#[cfg(unix)]` — the `pipe()`/`dup2()` calls
are Unix-specific. On other platforms, `start()` returns `None` and `drain_output` is
a no-op. The `#[allow(unused)]` annotation on the `capture` parameter suppresses the
resulting dead-code warning.

### JSON serialization strategy

Each stage serializes only the **user model's** IR (a few KB), not the whole resolved
aggregate (~430 MB with the full MSL). The interchange format is `serde_json::Value`
(a generic JSON tree) because not all Rumoca IR types implement `Serialize`, and JSON
lets the generic tree inspector render any stage without knowing its Rust type.


## The UI shell

**Files:** `gpui/src/window.rs` and the files beside it in `gpui/src/window/` (one per
panel: `menus`, `source`, `stage`, `run`, `links`, `question`, `debug`, …). The window is a
cargo workspace of its own, on stable Rust, and depends on `hrw` by path. **It draws what
`hrw` computes and computes nothing itself**: a view's data is built in `hrw/src` first,
usually as the page data the report draws too (`hrw::compiled`).

### How GPUI draws

`render` is called when the state changed (`cx.notify()`), and returns a description of the
whole window; GPUI lays it out with flexbox rules and only then draws. Durable state lives in
`HrwWindow`'s fields; the worker and the compile are in its `Session`
(`gpui/src/session.rs`), which draws nothing and is tested without a window. The top of
`gpui/src/window.rs` explains this for a reader who knows Qt.

### Panel layout

HRW has **three columns** since 2026-12-24 (`DECISIONS.md`): the **walk** (its chooser and the
open walk, the whole height), the **chat** (the source, until 2026-12-27), and the tabs: the
model's **Source**, the Log, and the stages. Source has two sub-tabs: **Summary** (the model's
description, the file's classes, its project and its purpose note; `src/source_summary.rs`) and
**Modelica**, the text. **View → Walk** (Ctrl+J) and **View → Chat** (Ctrl+B) hide the first two; the chooser
is part of the walk's column, and opening a walk shows it. What is shown and each column's
width are kept with the settings (`gpui/src/settings.rs`, `Layout`). Models are opened from
**File → Open…**, **File → Open Recent ▸** and **File → Open library model…**; **File →
Reload** recompiles.

```
┌──────────────────┬──────────────────┬──────────────────────────────┐
│ Walk [Parse: …▾]✕│ Chat ● listening │ Find variable [      ] ← → ✕ │
│ ◀ ▶  stop 5 of 9 │ (questions and   ├──────────────────────────────┤
│ (the stop's      │  answers)        │ Source│Log│Parse│...│▶ Sim.  │
│  prose, its      ├──────────────────┤ Summary│Tree│... (sub-views) │
│  diagram)        │ [Ask Claude…]    │ The tab's view               │
└──────────────────┴──────────────────┴──────────────────────────────┘
```

**Walks** (`gpui/src/window/walk.rs`, `src/walk_writer.rs`, `src/walk_marks.rs`,
`compile_report::check_walk`) are stops Claude writes through a compile and run, each checked
before it is shown. They are HRW's data: the walk panel's chooser lists the walks written for
the model, and buttons beside what each walk is about write new ones (*Write a model walk* on
the Source tab's Summary, *Write a walk for the run* beside the run's settings, *Write a walk of Parse* on its
Summary; a headless Claude following `docs/walk-writing.md`, in a job
folder under `.hrw-bridge/walks/written/`), and a model's newest model walk opens by itself.
`docs/walk-writing.md` is the method; `DECISIONS.md` (2026-12-17 to 12-23) the history.

Each divider sets the width of the column before it (`window::column_widths`), and each column
fits its contents into the width it is given; the tabs take the rest.

### Navigation links (`hrw://`)

Notes and Claude's requests can carry `hrw://` links. **The verb list lives on the `HrwLink`
enum in `src/links.rs`, not here**: each variant carries its own URL form, `parse_hrw_link` is
the one parser, and `describe` reconstructs the canonical string for the action trail. (This
section once enumerated three verbs when there were eleven — the stale-exhaustive-list failure
`CLAUDE.md` names.) `gpui/src/window/links.rs` takes the window there: a link that names a tab
of a model still compiling becomes a `Goal` that waits for the compile, and what turns out not
to exist is said in the status line.

### Field help (tooltips)

Field help (doc-comment text from `field_help.json`) is a **hover tooltip** on the tree
inspector's fields (`gpui/src/tree_view.rs`).

### Tab bar

One tab per stage of `StageKind::COMPILATION`, plus Source, Log and Simulation, coloured by the stage's
outcome (`theme::outcome`): red for `Failed`, amber for `Flagged`, green for a stage that
produced a value. A run is started and stopped on
the Simulation tab, *Start simulation* or *Start co-simulation* and *Stop*, or started by F5.
A co-simulation can also be started with *Debug*, which stops at each solver step
(`debug-set-sites.md`).

*History: until 2026-12-11 this section described the egui window — `app.rs`'s `App` struct
and its generated field-group table, egui's immediate mode, `egui_commonmark` link hooks and
panel ordering. That account is in `git show 830b60d04:hrw/docs/architecture.md`.*


## The generic tree inspector

**Files:** `src/tree_facts.rs` (which rows there are, what each says and what can be done
with it) and `gpui/src/tree_view.rs` (which only draws them). *(The egui window's was
`tree.rs`.)*

The charter mandates **one generic serde-value tree inspector** for all pipeline
stages — not per-stage bespoke widgets. It shows any `serde_json::Value`:

- **Objects** → collapsible nodes (keys as labels)
- **Arrays** → indexed child lists
- **Scalars** → colored leaf values (strings green, numbers blue, booleans orange)

### Path accumulation

As the recursive run descends, each level pushes a path segment (`Seg::Key("name")`
or `Seg::Index(3)`) onto a `Vec<Seg>`. When the user clicks a leaf, the full path
is the node's address from the stage root (e.g., `components → inertia → type_def_id`).
This path is captured into the bridge focus file.

### Cross-stage diff highlighting

The tree also holds the previous stage's IR (`Compiled::previous_value`). When a
leaf value differs from it at the same JSON path (e.g., a `def_id` going from `null` to a real integer
between Parse and Resolve), it is painted **green**. This makes it visually obvious
what each compiler phase changed — the "what did Resolve actually do?" question
answered at a glance.

### DefId resolution

The tree recognizes fields named `def_id`, `type_def_id`, and `base_def_id` and
annotates them inline with the resolved class name (e.g., `type_def_id: 27579 →
model Modelica.Mechanics.Rotational.Components.Inertia`). Right-clicking offers
**Go to *Class*** (the item is labelled with the class's name), which shows the target
class in the same generic tree.


## Custom-painted views

Some views are painted on a GPUI `canvas` instead of built from elements: a model of
5,000 equations has 25 million matrix cells, far too many for an element each. The
painting is in `gpui/src/views/` (`matrix.rs` for Spy-plot and Incidence, `replay.rs`
for the ▶ views); what they show is computed in `hrw/src` (`report_matrix`,
`report_replay`) and drawn by the report too. The descriptions below were checked against
those files on 2026-12-11.

### Camera (`gpui/src/views/camera.rs`)

Panning and zooming for the views that paint a picture larger than their pane. A
picture is laid out in its own units (one matrix cell is 1 by 1), and the camera says
where those land: `screen = pane corner + offset + scale * picture`; the pointer's
position is turned back into a cell by the same arithmetic. *(The egui window's
equivalent was `canvas.rs`.)*

### BLT spy-plot (`spyplot.rs`; painted by `gpui/src/views/matrix.rs`)

Visualizes the Block Lower Triangular (BLT) decomposition of the structural
analysis. Each diagonal block is a group of equations that must be solved together:

- **Scalar blocks** (size 1) — a single matched cell on the diagonal; these can be
  solved one at a time by forward substitution
- **Coupled blocks** (size > 1) — a shaded, outlined square around their cells; these
  are algebraic loops that need an iterative solver (Newton)

Blocks are laid out consecutively along the diagonal; matched cells are green and
coupled blocks take the coupled colour (`colors::COUPLED_STROKE`, `colors::coupled_fill`).
The pointer outlines the block under it and shows its tooltip — the block's equations
and tearing report, written in Rust (`spyplot.rs`) for the window and the report alike.
A click points HRW at the block (`blocks[i]`), which is what a question is then about.
A block the followed variable is in is outlined in the follow colour.

### Incidence matrix (`incidence_view.rs`; painted by `gpui/src/views/matrix.rs`)

Visualizes the equation × unknown adjacency matrix — the bipartite graph that
maximum matching runs on. Equations are rows, unknowns are columns; a filled cell
means the equation references that unknown. `incidence_view.rs` keeps it as sparse
rows; the window finds the cell under the pointer by arithmetic on the camera
(`Camera::units`), so a hit costs nothing however large the matrix.

Level of detail: grid lines appear from 6 pixels per cell (`GRID_FROM`), and row and
column names from 16 (`NAMES_FROM`, scaled with the text size). Column names are drawn
level, not rotated, in as many lines as keep neighbours apart, each with a thin line down
to its column. Hover lights the row and column as crossing bands; unmatched rows and
columns carry a faint band of their own. A click points HRW at the equation's row
(`incidence.rows[r]`).

Row labels use pretty-printed equation text (e.g. `der(w) - tau / J`) instead of
opaque index labels (`f_x[0]`). The text comes from the expression pretty-printer
(`expr_format.rs`) and is carried in the JSON as `equation_text` alongside the
identifier-key `equation`. Tooltips show both — the readable text prominently, the
index label in small print below. The `f_x[N]` identifiers are retained for
matching/BLT overlay lookups, which cross-reference by name.

### Algorithm animation steppers

Six ▶ views replay an algorithm step by step: Matching ▶, BLT ▶ (Tarjan), Tearing ▶,
Reduction ▶, Connections ▶ and pre() lowering ▶ (`report_replay.rs` lists them; the
window draws them in `gpui/src/views/replay.rs`). Their steps are the ones Rumoca took
in the compile on screen, recorded through Rumoca's observation seams — never a re-run.
Two modes:

1. **Recorded** (default): the compile's captured frames, built into each animation
   (`matching_anim::from_captured_frames`, `tarjan_anim::from_captured_frames`,
   `tearing_anim::from_captured`, `reduction_anim::from_report`,
   `connection_anim::from_frames`, `pre_lowering_anim::from_sites`), played with
   Play/Pause, Reset, Back, Step and a speed slider (50 ms to 2 s a step).
2. **Live debug**, for all but pre() lowering (`hrw::live_debug::LiveKind`):
   frames arrive from a shared `LiveTrace<Frame>` buffer as a
   separate algorithm thread runs. Clicking the "Debug" button automatically
   arms a breakpoint on `live_trace_breakpoint` via the HRW Debugger Bridge
   extension, then spawns the algorithm thread — no manual breakpoint setup
   needed. After each frame push, a delay lets the UI render, then the
   breakpoint fires. The user steps through the algorithm with Continue (F5).

   **That delay is two-tier** (`crate::live_frame_delay`, 2026-08-08):
   **150 ms when a breakpoint is armed**, 20 ms when none is. The sleep is the
   only window in which the window can draw the frame just sent — after it, the
   debugger freezes every thread including the UI's — and 20 ms is barely one
   60 Hz vsync interval, so the paint completed only sometimes. Measured
   stepping `ProportionalLoop`: in step at frames 3 and 12, **one frame behind
   at frame 11** (`docs/ideas.md` #73; measured in the egui window). The short delay is kept for unstepped
   runs because nothing pauses there, so it is pure wall-clock: 150 ms would
   make a thousand-frame `Drivetrain` trace sleep for two and a half minutes.

   All animation controls, playback and Debug, sit on **one row**
   (`gpui/src/views/replay.rs`). The view cannot arm a session itself, so Debug
   asks the window, and `gpui/src/window/debug.rs` runs the handshake and passes
   each step back to the view; `hrw::live_debug` does the work without the window.

   **Controls are enabled and disabled, never shown and hidden.** A control that
   vanishes gives no clue that the action exists or why it is unavailable, and
   the row reflows under the pointer as it goes. `LiveState` (in `lib.rs`) drives
   this for both the Debug button and the playback row, and has four states
   rather than the two booleans it replaced:

   | State | Meaning | Debug | Play / Reset / Back / Step / Speed |
   |-------|---------|-------|-----------------------------------|
   | `Idle` | Recorded playback | enabled | enabled |
   | `Arming` | Debug clicked; handshake in flight | disabled | disabled |
   | `Running` | Debugger owns the cursor | disabled | disabled |
   | `Finished` | Session over; frames are now recorded | enabled (re-run) | enabled |

   `Arming` is the state the booleans could not express. The breakpoint
   handshake takes several frames, and throughout them the view still holds the
   *recorded* animation — so `is_live()` is false and the controls stayed live
   right after the click. The view cannot detect it itself; the window tells it
   (`LiveNews::Arming`).

   `Finished` exists because a session's end must give the controls back: the egui
   window once gated on whether a live channel had ever been set, which stayed true,
   and left playback and Debug dead for good after one session. Disabled controls
   carry hover text explaining why.

   **Ack handshake**: HRW does not spawn the algorithm thread immediately
   after writing the breakpoint request — the extension needs time to process
   it and register the breakpoint with LLDB. Instead, HRW polls for an
   acknowledgment file (`breakpoint-ack.json`) that the extension writes after
   processing. The thread is spawned only after the ack arrives (or after a
   3-second timeout if the extension isn't running). This guarantees the
   breakpoint is registered before the thread starts.

   **Startup gate**: the ack handshake guarantees that
   `vscode.debug.addBreakpoints()` has been *called*, but that VS Code API is
   asynchronous — LLDB may not have finished installing the breakpoint by the
   time HRW sees the ack and spawns the thread. To close this gap, every
   `start_live` thread calls `LiveTrace::wait_for_debugger()` as its very
   first action, *before* any algorithm work begins. This sleeps 500ms (giving
   LLDB time to finish breakpoint installation), then calls
   `live_trace_breakpoint(usize::MAX)` with a sentinel index, so the debugger
   pauses the thread at a point where zero frames have been pushed. The user's
   first Continue (F5) releases the gate and the algorithm starts from step
   zero — no steps are missed.

   **Breakpoint pre-warm** (`warm_debugger`, in `gpui/src/window/debug.rs`): the
   *first* breakpoint requested in a given source file costs far more than
   later ones, because the debugger must resolve that file to a compilation
   unit and load its line table. For the egui window's `hrw.exe` — a 21 MB `.text` section with a
   correspondingly large PDB — that cold resolution takes well over a second,
   comfortably longer than the 500 ms startup gate. The observable symptom was
   sharp: the first Debug click of a session missed its breakpoint entirely and
   the algorithm ran to completion, while the second click and every one after
   worked. Rather than lengthen the wait — a guess paid on every live debug
   start forever — HRW arms and immediately removes the anchor once on the first
   UI frame, moving the cold resolution off the critical path. Nothing is left
   armed; the debugger keeps the line table cached regardless. The arm/remove
   pair must be sequenced through the ack (not issued back-to-back) because both
   requests write the *same* file, so an immediate remove would overwrite the
   arm before the extension ever read it. If a Debug click arrives mid-pre-warm,
   the pre-warm abandons rather than consuming the ack that click is waiting for.

   The four layers — pre-warm, ack handshake, startup sleep, sentinel breakpoint
   call — are all necessary: the pre-warm removes the cold-resolution cost; the
   ack prevents spawning before the request is processed; the sleep covers the
   asynchronous breakpoint installation; the sentinel call provides the actual
   pause point.

   See [`setup-windows.md`, *Live trace debugging*](setup-windows.md#live-trace-debugging--why-each-precaution-exists) for
   the environment this depends on — it is not self-contained in the code.

   **The end of a session does NOT release the breakpoint, and the code that
   used to is deleted.** An `on_complete` callback removed the anchor before the
   algorithm thread exited, with a UI-side safety net in `live_debug_poll`
   behind it, so LLDB would not deliver SIGSTOP/SIGCHLD on thread termination.
   Both are gone, along with the `on_complete` parameter on all five
   `start_live` functions — its only purpose (`docs/ideas.md` #74).

   The workaround was written under CodeLLDB before the move to `cppvsdbg`.
   Windows has no SIGSTOP, nothing tested the LLDB path, and the release was
   actively harmful: **`cppvsdbg` will not re-bind a breakpoint at a location
   whose breakpoint left its active set earlier in the same debug session** —
   by removal *or* by being disabled. The second Debug press armed the same
   line, VS Code drew it hollow, and the algorithm ran to completion without
   stopping.

   Leaving it armed between runs is safe: `live_trace_breakpoint` is
   unreachable outside a live session, so an ordinary compile never reaches it.
   Three releases remain, each ending the breakpoint's reason to exist —
   a live session that failed to start, a model change (`end_live`), and app exit
   (`on_app_quit`), all in `gpui/src/window/debug.rs`.

The `LiveTrace<F>` type (in `hrw/src/live_trace.rs`) is the
producer half of an `mpsc` channel. `LiveTrace::new()` returns
`(LiveTrace<F>, mpsc::Receiver<F>)` — the producer moves into the algorithm
thread, the receiver stays in the animation struct. The producer stores a bare
`mpsc::Sender<F>` (no `Mutex` wrapper — `send()` takes `&self`) and the UI
reads from the `Receiver` via `try_iter()`. The animation structs use
`Arc<AtomicBool>` for the `live_done` flag instead of `Arc<Mutex<bool>>`.
This design eliminates all explicit locks from the live debug path — the only
synchronization is atomics and the `mpsc` channel's internal state.

The algorithms do not take a `LiveTrace` (corrected 2026-11-28: this named four
`*_with_trace` functions that no longer exist). Rumoca calls back into HRW through an
observation seam, and HRW's callback pushes each frame to the channel the UI drains. A
live connection session uses the flatten trace; matching, tearing and reduction use
`rumoca_phase_structural::preparation_trace::set_live_listener`, which fires during the
real `rumoca_sim::prepare_runtime_observed` run (`live_trace::watch_real_preparation`).
Live mode uses `LiveTrace::new()` + `.with_frame_delay(crate::live_frame_delay(armed))`,
which adds a sleep after each push (so the UI thread can render before the
debugger pauses all threads) and calls `live_trace_breakpoint` — a dedicated
`#[inline(never)]` function that the debugger resolves unambiguously. This is
the upstreamable observability API. The delay is chosen by `hrw::live_debug` rather
than by the animation, because only the caller knows whether the breakpoint
handshake was *acked* — and `#71`'s rule is that a timeout is not an ack.

### Live tracing and the steppers, continued

**Why re-running the algorithm (clicking Debug again) is safe — a Rust ownership lesson.**
The Debug button spawns a new algorithm thread that re-runs the algorithm.
This is safe because the algorithm runs on private copies of the data and writes
only to its own `LiveTrace` buffer — no shared mutable state is touched. Several
Rust ownership mechanisms work together to guarantee this at compile time:

- **Immutable borrow `&IncidenceMatrix`**: `start_live` takes `&IncidenceMatrix`,
  not `&mut`. The compiler guarantees the algorithm thread cannot modify the
  shared incidence data. In C++, this would be a `const&` convention that the
  programmer promises to honor — Rust enforces it.

- **Move semantics on `thread::spawn`**: the `move` closure forces the thread to
  *own* everything it uses. The `eq_vars`, `n_eq`, `n_var` are moved into the
  closure — they're private copies, not shared references. If you tried to
  capture a reference to stack-local data, the compiler would reject it because
  `thread::spawn` requires a `'static` closure. This makes dangling pointers
  across threads a compile-time error.

- **`Send` and `Sync` traits**: checked automatically by the compiler.
  `LiveTrace<MatchingFrame>` is `Send` because its `Sender<F>` and
  `Arc<AtomicUsize>` are both `Send`. The `Receiver<F>` held by the UI is
  also `Send`. If `MatchingFrame` contained a `Rc` or a raw pointer, the
  compiler would refuse to let it cross the thread boundary. You never have to
  reason about whether `LiveTrace` is thread-safe — the compiler verifies it
  structurally from its fields.

- **RAII and `Drop`**: when clicking Debug replaces the old animation with a live
  one, the old animation is dropped automatically. Its `Arc` clone is released; if
  the old algorithm thread is still running, it holds the other `Arc` clone and
  finishes normally — the `Arc` reference count manages the lifetime without
  manual cleanup.

The key insight: **the fact that this code compiles is itself the proof that
re-running the algorithm is safe.** If any of these invariants were violated —
mutable aliasing, dangling references, non-thread-safe types crossing
boundaries — you'd get a compiler error, not a runtime bug. In C++ or Java, the
equivalent code would work identically, but the safety guarantees would be
conventions enforced by code review, not by the type system.

**Matching animation** (`matching_anim.rs`): replays Kuhn's
augmenting-path algorithm on the incidence matrix. Each frame highlights the
current equation, explored edges, found/failed paths, and confirmed matches
with step-by-step descriptions using readable equation text.

**Tarjan SCC animation** (`tarjan_anim.rs`): replays Tarjan's
strongly connected component algorithm on the dependency graph (derived from
the matching result). Nodes are colored by DFS state (on stack, in discovered
SCC) and edges are classified as tree/back edges.

**Reduction animation** (`reduction_anim.rs`): steps through the reduction search
Rumoca ran in this compile, one observed record at a time — the rounds, each lane's
candidates, and each attempt's outcome, as the summary panel lists them all at once.
The frames are `worker::preparation::index_reduction_stage`'s records; nothing is
recomputed. Live mode (`crate::live_trace::spawn_reduction_live`) runs the real
preparation and receives each record as Rumoca makes it, through
`preparation_trace::set_live_listener`. *(This described 0.9.20's
dummy-derivative passes, and a live mode on a cloned raw `Dae`, until 2026-12-11.)*

**Tearing animation** (`tearing_anim.rs`): replays the greedy
heuristic that breaks an algebraic loop open. Each frame is one decision — tear
the variable appearing in the most unsolved equations, or make an equation
causal because the tears left it with exactly one unknown. The two counts that
justify each decision (`appearances`, `competitors`) exist only while the
algorithm runs, which is the whole reason for the view: the `TearingReport` in
the stage JSON has the answer but not the reasoning.

Tearing works in each coupled block's own `0..n` index space and the report has
already translated back to names, so this view needs its own **frames, captured during
the compile** (`TearingAnimation::from_captured`), or a live session through the real
compile (`start_live`). It never re-runs the algorithm. It is offered on the Structural
tab only: the Index Reduction tab's search is not observable inside each rebuild, so
pairing the raw system's frames with reduced block names would animate a search that
never happened (`worker::index_reduction_stage`). A singular model has no full matching,
hence no blocks, hence nothing to tear, and the pane says so.

*(This section described `walk_blocks` re-running `tear_algebraic_loop_with_trace`, and a
reduced DAE torn on the Index Reduction tab, until the 2026-11-07 sweep. Two reveals that
followed it — `alias_anim.rs` and `ic_plan_anim.rs` — were deleted in the 0.10.0 rebase:
alias elimination is not a Rumoca phase on 0.10.0, and initialization publishes pins, not
a plan. The point they made still holds: **a reveal of a recorded list is not a replay of
a search**, and pretending every phase hides a search would teach something false.)*

What the stepping buys in both cases is *accumulation* — the unknown count
falling one substitution at a time, the IC plan's long causal runs punctuated by
the few blocks that actually iterate — rather than meeting a finished table of
forty rows. The IC view's header additionally carries the two facts that explain
the plan's shape: the determinacy verdict, and which equations the planner
dropped / unknowns it pinned to make the initial system square.

**Connection-expansion replay** (`connection_anim.rs`): watches
`connect()` statements become equations (MLS §9), on the Flatten stage. The rule
it exists to show is short and asymmetric — a **potential** set of *n* connected
variables becomes *n − 1* equality equations, while a **flow** set of the same
*n* becomes exactly **one** sum-to-zero equation (Kirchhoff) — and it is not
recoverable from the finished flat model. The frames also show that connection
sets are *transitive*: `connect(a, b)` plus `connect(b, c)` is one set of three,
because Rumoca builds them with union-find.

**Frames come from the real compile, via a capture scope** —
`rumoca_phase_flatten::connections::trace::start_capture` before the session
compiles and `take_capture` immediately after, so the frames are what *this*
flatten did. `take_capture` closes the scope as it collects, which is why it is
taken before anything else can run.

> **This paragraph used to describe a re-run**, and said so: frames came from a
> function that re-executed instantiate + typecheck + flatten with an observer
> attached, while the session's own compile had already flattened without one.
> **That mechanism was deleted on 2026-08-04** — it is the *"replay presented as
> the compilation"* fiction `CLAUDE.md` forbids — and the capture scopes in
> `rumoca-phase-flatten` and `-dae` are the Rumoca-side addition that replaced it.
> The description outlived the code by weeks, in the one document nobody reads,
> until `qualified_citations_resolve` was extended to cover this file on
> 2026-08-23 and the dead name surfaced. **The old text is quoted here rather than
> silently replaced, because a document that has been wrong once should say where.**
matters, since it is what makes an incompatible-connector model fail rather than
expand.

Recorded only: there is **no Debug button**, and the reason is plumbing rather
than principle. The phase *is* instrumented for a live trace, but re-running it
needs the resolved `ClassTree` (which contains the whole MSL) and the instance
overlay on the UI thread. A worker-side live-debug path would be the right fix;
see `docs/ideas.md` #9.

### Index reduction summary (`reduction_view.rs`; drawn by `gpui/src/views/search.rs`)

Built of elements (not a canvas), reading the reduction **search** Rumoca ran, grouped
into rounds: each round's lane (`Direct` or `Holonomic`), its residue, the candidates
discovered per proof boundary, and each attempt's measured outcome (`Sorted`, `Reduced`,
`Held`, `Raised`, or a refusal). It reads `worker::preparation::index_reduction_stage`'s
payload — the records of the reduction solve lowering actually ran — and invents nothing. *(It described 0.9.20's ten-step funnel — demoted states,
differentiated equations, trivial eliminations — until the 2026-11-07 sweep.)*


### Equation sheet (`equation_sheet.rs`; drawn by `gpui/src/views/sheet.rs`)

A readable view of the flat DAE as math, beside the raw JSON tree in the DAE stage
(it sat under Flatten until 2026-12-04, when it moved to the stage whose data it is). Built from the typed `Dae` in the worker thread (where the typed IR
lives), using the precedence-aware `expr_format` pretty-printer. Equations are
grouped by origin category (component, connection, flow conservation, binding,
event) with counts and descriptions. Below the equations, a striped grid shows the
variable classification: name, kind (state/algebraic/parameter/...), start value,
and unit. The DAE tab has two sub-tabs: "Equations" (the sheet) and "Tree" (the
generic serde-value inspector). **Clicking an equation selects it in the sheet**
and lights the source line it was written on. **Nothing in the sheet links forward**
(charter Decision 22, 2026-12-04): the click used to switch to Structural → Incidence,
then briefly offered an explicit link there, and both went. (Checked while the link
existed, and still true: Structural's rows are the simplified DAE's own equations by
index, and Simplify's alias quotient rewrites equations in place, keyed by position, so
`f_x[i]` names the same equation in both stages.)

**Transformation summaries above the tree-only stages** (charter Decision 22,
2026-12-04; `stage_summaries.rs`): a few sentences of what the stage did, from its own
record, drawn above the tree in live HRW and at the top of the stage in the report.
Initialization is the first: its plan's rows by role, what they solve, the explicit
assignments it evaluates (`update_targets`, published since the same day), and the given
states. Events names its relations and actions. Solve lowering states its y/p layout by
storage role and named runtime slot, its projection plan's blocks (each coupled block's
tear variables named through the layout's bindings), and what each section lowered;
`every_test_model_layout_is_fully_attributed` runs it over every test model's real record.
Parse names the classes it read. Resolve and Typecheck state what they changed on the tree
they were handed, so `for_stage` takes the `StageBundle` and compares with Parse's and
Instantiate's records (`input_of`): Resolve fills DefIds on classes and components, binds
component type names and gives iteration indices binders (references in equations carry
no DefId); Typecheck builds the type tables and re-points every component's type id into
them, and changes nothing else in the tree on any test model. A refused Typecheck shows
Instantiate's tree (`worker.rs`), so its summary states only the refusal.

**The report takes the window's layout** (Doug, 2026-12-04, when the window was egui's; `compile_report.rs`,
`report_source.rs`). The page is the source panel on the left — live HRW's left-hand pane,
the only place the page draws the source — and, on the right, stage tabs, the chosen stage's
sub-view tabs and its pane: one stage and one sub-view at a time. The tabs are
`compile_report::sub_view_tabs`, derived in `render_html` from the views the data carries;
labels and hovers come from `stage_view::*_view_label` and the `*_HOVER` constants, which
the window's rows call too, and a stage with one tab has no row, as in the window. As in the window, the view
on screen gives the panel its line links and lit lines (Flatten's flat equations link the
connect lines' numbers; the DAE sheet links the lines its equations were written on), and
clicking a name in the panel finds that variable. The static views are in (step 2): DAE's
equation sheet (`equation_sheet_view::sheet_json`, with `sheet_origins` the one origins
builder), Index reduction's search (`reduction_view::to_json`), and Spy-plot and Incidence
(`report_matrix.rs`, offered by `stage_view::structural_view_offered_by_record`, the
frame-free half of the availability rule). Every pane's sentences are functions or
constants in `hrw/src` that the page and the window both call. The Simulation tab is in
(step 3; `simulation_view.rs` computes it, `report_plot.rs` draws it on the page and
`gpui/src/plots.rs` in the window): the trajectories and solver diagnostics, with the
same colours, labels and sentences. `hrw --report` simulates on the compile's thread right after the
compile (`compile_report::simulate_for_report`), so the run integrates the retained
preparation the stage tabs show; the window's export carries the run on screen, or starts
one exactly as *Start simulation* does and writes the page when it lands (`export_after_run`,
`gpui/src/window/export.rs`); a run's
stop time and tolerance travel on `SimData`. The replays are in (step 4;
`report_replay.rs`): one player laid out as the window's control row, without the Debug button
(live sessions stay in the window), and a renderer per replay — Reduction ▶, Matching ▶, BLT ▶,
Tearing ▶, Connections ▶ and pre() lowering ▶ — each fed by its animation's `to_json`, whose
frame text (and, for the matrix replays, `matrix_marks::Mark`s) the window's pane draws from
too. The export takes `ReportCaptures`, so every replay plays the run the stages came from,
and each is offered where the window offers its tab (`compile_report::replays_json`).

**The Index reduction stage's summary** (charter Decision 22, 2026-12-04;
`index_reduction_view.rs`, drawn above the detailed search and in the report): what the
stage was given, the reducer's rounds by lane and residue, the reductions it tried and
kept (each with the source equation it acted on), solve lowering's route and the
coordinates it integrates, state selection's `FormalDerivatives` alias quotient, and the
prepared system it hands on.

**The Structural stage's Summary** (charter Decision 22, 2026-12-04; `structural_view.rs`,
drawn by the window's stage page, `gpui/src/window/stage.rs`, and the report): what Structural found in the system
Simplify left — its equations and unknowns (the derivatives of the states among them), how
far a maximum matching got, and either the block sort or what was left over, each
left-over equation linking back to its DAE equation through Simplify's recorded maps. It
is the default on Structural for every model; the singular-system details follow it.

**The Simplify stage's view** (charter Decision 22, 2026-12-04; `simplify_view.rs`,
drawn by `gpui/src/views/transforms.rs` and the report): what each of Rumoca's four source
transforms did — the equations it rewrote, before and after, paired by the owner map its
rebuild recorded (`rumoca_phase_structural::preparation_trace::start_owner_maps`), each
linking back to its DAE equation — and the alias classes the `Source` quotient merged.
The `FormalDerivatives` quotient is state selection's, and is published by the Index
reduction stage.

**What DAE construction made each equation from** (charter Decision 22, 2026-12-04;
`dae_construction.rs`). The sheet opens with the stage's transformation — what Flatten
gave and what DAE construction made of it — and a selected equation shows its input:
the flat equation it was made from (printed, with a link back to it in Flatten → Flat
equations), or the binding DAE construction wrote out. It reads
`rumoca_phase_dae::trace`, captured during the compile: each flat row, structured family
and binding's measured equation counts, each row's route, and why set-aside rows add
nothing. The report's DAE stage draws the same summary from the same struct.

**Source-to-equation traceability** (#28): when the model source is available,
each equation is linked to its originating source line by its **span** alone: the
equation's `DaeProvenance` span names a `SourceId` and a byte offset, and when that
source is the model file (not an MSL library file) the offset is converted to a line.
An equation whose span points elsewhere has no line.

*(Corrected 2026-11-28. This said a three-layer strategy, with two text-matching
fallbacks that linked a connect-generated equation to **every** `connect()` line it
came from. Both fallbacks read names out of the origin string, which v0.10.0 replaced
with a typed provenance, and they were deleted as dead; the reasoning is at the
`equation_sheet::build` loop. So each equation now maps to at most one line, though
`source_lines` is still a `Vec`.)*

**The traceability goes through the one source view** (2026-12-04, Doug's decision).
A "Source Map" sub-tab used to draw a second copy of the source beside the equations;
it was deleted, and the left-hand source links instead (the view on screen supplies
its `source_links`, which `gpui/src/window/source.rs` draws): while the sheet is on screen, each line that
produced equations has its number drawn as a link, clicking it lights those equations,
and a selected equation lights the line it was written on. Flatten's readable view
links its `connect` lines the same way.

Data model: `EquationSheet` struct with `FormattedEquation` entries (each carrying
a `source_lines: Vec<u32>`), `ClassifiedVariable` entries, and `SourceLine`
entries (reverse mapping from source lines to equation indices), built by
`equation_sheet::build(&dae, source_info)`.


## The Claude bridge

**File:** `bridge.rs`

### Architecture: thin emitter, thick reasoner

When the user clicks a node in the tree or a custom view, the app writes a JSON
**focus file** describing what the user is looking at. The app carries **no
reasoning** — it is a pure context emitter. The actual explanation happens in the
Claude Code session, which reads the focus file along with the Modelica source, the
staged IR files, and the compiler-phase documentation.

### The `Ask` struct and `AskRequest` enum

The `Ask` struct aggregates all context needed to write one focus file. It borrows
everything (lifetime `'a`) to avoid cloning large IR trees. The `request` field is
`Option<AskRequest>` — **a verb a gesture declared, or `None`**, which is the ordinary
case. `AskRequest` has one variant, `DebugWhereSet`, declared by the tree's
**🐞 Show this being set (debugger)** menu item. The `stage` field is `Option<StageKind>` —
`None` for navigated library definitions that don't correspond to a pipeline stage.

**There is no `Explain` variant, deliberately** *(2026-11-07)*. There was one, every capture
path except the debugger's supplied it, and nothing in HRW ever branched on it — it was only
broadcast, as `(explain)` in the Context Bar and `"request": "explain"` in `focus.json`, so
every question reached Claude pre-labelled as a request Doug had not made. His ruling: *the
context bar shows nouns; a verb appears only when a gesture explicitly declares one.* The
variant was **removed rather than hidden**, so a new capture path has no default verb to reach
for; charter Decision 8 is the principle and `bridge::AskRequest` carries the account.

### The file protocol

Four channels, all in `.hrw-bridge/` (gitignored). Three carry context **out** to
Claude, and one carries a request **in**. *(A fifth, `answer.md`, carried an Answer in for
lab mode to render; it was removed 2026-11-07 under charter Decision 19 — answers are given
on the platform, never in HRW.)*

1. **`focus.json`** — written on each capture. Contains:
   - `seq` — monotonic counter (each capture increments it)
   - `request` — a verb a gesture **declared**: `"debug-where-set"`, or `null` in the
     ordinary case, meaning *the verb is in the chat message*. Pointing declares a noun
     and never a verb.
   - `kind` — `"node"`, `"stage"`, or `"file"`
   - `file`, `model`, `libraries` — the file, the Modelica model name, the library roots
   - `stage`, `stage_display` — which pipeline stage the capture came from
   - `node` — the pointed-at node: `key_path` (its JSON-path address), `subtree` (its IR),
     `neighbourhood` (the enclosing object and its place among its siblings) and
     `provenance` (the Modelica source line, found by span-ascent)
   - `cross_stage` — the same node in the previous stage, with a diff, where implemented
   - `def_resolutions` — DefId → human-readable name mapping
   - `view` — what HRW was showing when the context was assembled
   - `phase_source` — where the stage's algorithm lives in the Rumoca workspace
   - `stages`, `pipeline_flags` — where the per-stage files are, and which stages Rumoca
     flagged while the compile continued
   - `instructions` — how Claude is to read the file
   *(Read from a live `focus.json`; `bridge::write` is the authority.)*

2. **`stages/<name>.json`** — one file per pipeline stage's full IR, rewritten
   each compile. Claude can diff any two stages by reading two files.

2b. **`chat/`** *(2026-12-27, charter Decision 26; `question.json` until then)* — the
   conversation as HRW shows it. HRW writes each question as `0007.json`, **in the same call
   as the context it is about** (`bridge::write_question`, from the same `Ask` that
   `bridge::write` puts in `focus.json`) and with its `place`, which a click goes back to.
   Claude writes the answer beside it, `0007.md`. `src/chat.rs` says what each file is, who
   writes it, and why a question waits exactly while it has no answer file.
   `gpui/src/window/chat.rs` draws them; `scripts/hear-question.sh` wakes Claude.

3. **`screenshot-request.json` / `screenshot-result.json` / `screenshots/*.png`** —
   capture and inspect, below.

### Show and inspect (`gpui/src/window/requests.rs`, `gpui/examples/shot.rs`)

Claude asks HRW's running window to go somewhere, and HRW writes a result file saying
what was followed and what is on screen. **Two tools now, where the egui window had one:**

- **`screenshot-request.json`** brings Doug's running window to a view: HRW follows the
  request's `hrw://` links as clicks on them would and replies in
  `screenshot-result.json`. **The reply has no picture**: on Linux a program cannot
  photograph its own window through GPUI.
- **`cargo run --example shot -- <Model.mo> <folder> <w>x<h> <tab or link>…`**, from
  `hrw/gpui`, draws any tab, `hrw://` link or `all` to a PNG with no screen. This is how
  Claude looks at a view.

**The problem it closes.** Roughly half of HRW is painted — the incidence matrix, the spy
plot, the replays, and every tab row — and a test that finds elements by name cannot see
a shape on a canvas. Until the capture existed (in the egui window), **Doug looking at the
window was the only instrument** for that half, and the ledger in `tech-debt.md` records
the bill: nine of his ten findings in the 08-16 section were things visibly wrong on
screen, each of them sitting in a green tree until he ran the app.

**Request:**

```json
{
  "seq": 3,
  "why": "does the Index Reduction tab row offer Matching?",
  "follow": ["hrw://load/Drivetrain/IndexReduction/Summary"],
  "settleMs": 600
}
```

`seq` is required and must increase; HRW seeds its "already answered" mark from the
**result** file at startup, so a request left on disk is not re-honoured on the next
launch. `follow` goes through the same code a clicked link goes through
(`gpui/src/window/links.rs`). A capture that navigated by its own private route could
show a state no user gesture produces, and would then testify about it.

**Reply:** what was followed, the `showing` block (what is on screen), the current
model and stage, HRW's on-screen `notice`, and `error`. Every request gets a reply,
**including the ones that fail** — a malformed request, an unparseable link, a compile
that never ends, a failed write. All of them leave a window that looks entirely healthy,
so silence would let Claude read the *previous* request's reply as this one's answer.
`notice` is load-bearing for the same reason: a link HRW refuses leaves a healthy-looking
window and an on-screen message.

**Not image-snapshot testing.** Nothing is committed, no reference image exists, and
no test asserts on a pixel — the 2026-08-01 decision against golden images stands.
The difference is the consumer: a golden-image test compares today's pixels with
yesterday's and fails on a font update; this hands one picture to a reader.

**The window polls for requests on a timer** (`LOOK_EVERY`, 250 ms) as a task on its own
thread, and reads the file only when it has changed. *(The egui window needed a waker
thread for this, because egui does not paint an idle window; its PNG capture,
`screenshot.rs`, and its capture suite went with it on 2026-12-11.)*


### Span-ascent (source provenance)

Rumoca IR nodes carry source provenance (`location` or `span` fields with byte
offsets into the Modelica source). But leaf nodes usually have no provenance of
their own — the nearest `location`/`span` lives on an ancestor. So the bridge
runs **up** the serde tree from the clicked node to the root, looking for the
tightest enclosing provenance. Once found, the byte range is sliced from the
Modelica source file, expanded to whole lines for context.

### Chat shortcuts

The bridge supports two bare-keyword shortcuts in the Claude Code chat:

- **`explain`** — Claude reads `focus.json` and explains the captured node
- **`debug`** — Claude reads `focus.json`, finds the Rumoca source line where the
  captured item is processed, and writes a breakpoint request to
  `.hrw-bridge/breakpoint-request.json` with a **conditional** breakpoint keyed on
  the captured item's identity (e.g. `def_id.0 == 85`). The HRW Debugger Bridge
  extension (see below) picks up the request and arms it on the running debug
  session. The user then chooses **File → Reload** to run the compiler again and
  hit the breakpoint.

### The HRW Debugger Bridge VS Code extension

**Directory:** `vscode-extension/`

A standalone VS Code extension (`hrw-debugger-bridge`) that bridges the
file-based `.hrw-bridge/` protocol to VS Code's debug API. It activates on
startup, finds the `.hrw-bridge/` directory, and watches for
`breakpoint-request.json` files.

**Protocol:** Claude writes a JSON file:

```json
{
  "version": 1,
  "model": "ProportionalLoop",
  "breakpoints": [
    {
      "path": "/absolute/path/to/registration.rs",
      "line": 22,
      "condition": "def_id.0 == 85"
    }
  ]
}
```

The extension reads it, calls `vscode.debug.addBreakpoints()`, shows a status bar
indicator with the count, and deletes the file.

**Accumulation:** breakpoints accumulate across requests for the same model.
When the `model` field changes, all previously armed breakpoints are cleared
before adding the new ones. The status bar item doubles as a manual clear button.

**Why a separate extension?** The upstream Rumoca VS Code extension
(`packages/vscode/`) is maintained by CogniPilot. Modifying it on the `hrw`
branch would create rebase conflicts on every upstream sync. A separate extension
keeps HRW-specific features isolated, preserves the upstream contribution path,
and has its own release cycle.

### Reload

**File → Reload** (Ctrl+R; in the egui window also the model list's right-click **Recompile**
until the list went on 2026-12-04) re-runs the full compilation pipeline on the
loaded model, which is necessary after arming a breakpoint —
the first compilation already completed before the breakpoint was set.

**Session cache bypass:** Rumoca's `Session::update_document()` compares the
source text and short-circuits when it's unchanged, returning cached resolution
results without re-executing phase code. The worker calls
`session.remove_document()` before `update_document()` to force a fresh
compilation that hits armed breakpoints.


## Supporting modules

### Field help (`field_help.rs`)

A two-tier help system:

- **Fast tier (this module):** The `///` doc comments that Rumoca's authors wrote
  on IR fields, extracted at build time into `field_help.json` and embedded via
  `include_str!`. Keyed by field name, shown as hover tooltips on tree nodes.
  No AI, no latency.

- **Specific tier (the bridge):** "Why did THIS particular field get this value?" —
  requires Claude to reason about the model, the IR, and the phase code.

### Crash and diagnostic log (`diagnostics.rs`)

**The problem:** when HRW dies, the evidence dies with it. HRW is a *windowed*
application — a Rust panic prints to stderr, and launched from the VS Code
debugger or from Explorer there is frequently no stderr anyone reads. This has
cost real diagnostic time twice: a panic on clicking an identifier in the
model source view (2026-07-28), and an `exit code 101` from egui-wgpu's
staging buffer during a long debugger pause. Both were eventually solved, but
only because each happened to be *re-creatable*. A crash in the paint path, in a
drag, or one depending on window or GPU state would have left nothing but a
description of what was clicked.

**Who it is for:** Claude, not the user. These files are not error reports and
are not tuned for readability or brevity — they exist so a reasoner can diagnose
a failure it did not witness. Same principle as the bridge's `focus.json`; see
`DECISIONS.md` (2026-07-28).

**Why the backtrace is the less useful half.** A message and backtrace say
*where* the process died; they rarely say *why the app was there*. Reconstructing
that from a sentence describing what the user clicked is the expensive part —
and every field of it already lives in the window's state. The window's `snapshot`
(`gpui/src/window/question.rs`, given to `diagnostics::set_snapshot`) carries the
opened file, model, stage tab, sub-view, navigation, what is pointed at, the sequence
counter and last emission error, the live-trace arming state, the simulation's state,
which stage IRs exist, and a few counts. The field list began as the 2026-07-28
debugging session's findings turned into code (egui's `diagnostic_snapshot`).

**Two files, because there are two kinds of death:**

| File | Written | Contents |
|------|---------|----------|
| `crash-<utc>.json` | from the panic hook | panic message, location, thread, backtrace, snapshot, actions, log tail, build |
| `session.json` | on every recorded user action, and on every write of `focus.json` (recorded as `context-emitted` inside `bridge::write`, so the two files move together) | everything above except the panic |
| `previous-session.json` | at startup, by rotation | the prior run's `session.json` — the file to read after a hard death |

`session.json` exists for the deaths that run **no hook at all** — a stack
overflow, a driver `SIGSEGV`, a hard kill. It survives them because it was
already on disk. Rust's `exit code 101` *is* a panic, so a failure like the egui window's
egui-wgpu crash is covered by the hook.

**Startup rotates it to `previous-session.json`.** Without that, the file
defeats its own purpose: the natural response to a hookless death is to launch
HRW again, and the restart records `"HRW started"` — rewriting the file and
erasing the evidence of the death before anyone reads it. **So after a hard
death, `previous-session.json` describes it and `session.json` describes the
restart.** One generation is kept rather than a timestamped archive, because the
interesting file is always the run that just died and a pile of session files
would bury the crash files that matter.

`Help ▸ Write diagnostic snapshot` produces the same content on demand, for a
session that is misbehaving without dying. A wrong-looking view needs identical
evidence to a crash, and writes none of its own.

**The action ring buffer is the part that makes a file actionable.** A crash's
cause is usually *the action before last*, not the state after. State alone is a
still photograph; the buffer is a reproduction script — *selected
MotorWithBrake, switched to Resolve, followed `overSpeed`* can be replayed, and
a final state cannot. Actions are recorded at four choke points (model open,
stage-tab click, point-at, follow-change) rather than at every UI site, because
those four are the state changes that reach the compiler and the bridge.

**Design constraints, for anyone editing it:**

- **A panic hook cannot borrow `App`** — it is `'static + Send + Sync` and runs
  on whichever thread panicked. So `ui()` pushes a snapshot into a global each
  frame and the hook reads that global. The snapshot is rebuilt every frame,
  not throttled: its entire value is describing state *at the instant of the
  crash*, and a stale one misdirects exactly when it matters.
- **The hook must never panic**, or the process aborts and the file is lost.
  Every step is fallible-and-ignored: `try_lock` rather than `lock` (a panic
  while the app holds the lock would otherwise deadlock against itself —
  `std::sync::Mutex` is not reentrant), poisoned locks are recovered, I/O errors
  discarded.
- **The previous hook still runs**, so stderr keeps its normal message.
- **Log entries are mirrored on arrival**, once per `FromWorker::Log`, never by
  cloning the log view's `Vec` into a per-frame snapshot.
- **`tools/crash_probe.rs` verifies the panic path.** It cannot be a unit
  test: the test harness installs its own panic hook and catches the unwind, so
  a real process-killing panic is unobservable from inside `cargo test`.

**Build identity** comes from `build.rs`, which already stamped the workspace
git rev and now also stamps `HRW_GIT_DIRTY`. Without the dirty flag the rev is
actively misleading mid-session — it names a commit whose code is not what ran.

### Expression pretty-printer (`expr_format.rs`)

Renders `rumoca_core::Expression` trees as readable Modelica-like text — e.g.
`der(w) - tau / J` instead of `f_x[0]`. The printer is **precedence-aware**: it
tracks operator binding strength (Or < And < relational < Add/Sub < Mul/Div < Exp)
and only inserts parentheses when the child's precedence is lower than the parent's,
or when same-precedence operators require disambiguation (e.g. `a - (b - c)` but not
`a - b - c`). Exponentiation is right-associative; all other binary operators are
left-associative.

Entry points:
- `format_expr(expr)` — render a single expression
- `format_equation(eq)` — render a DAE equation as `lhs = rhs` or `0 = rhs`
- `format_equation_short(eq)` — label form: `lhs = rhs` or just the rhs for residuals
- `equation_labels(equations)` — batch-format a slice of DAE equations into label strings

The module handles all 14 `Expression` variants (Binary, Unary, VarRef, BuiltinCall,
FunctionCall, Literal, If, Array, Tuple, Range, ArrayComprehension, Index, FieldAccess,
Empty) and delegates to existing `Display` impls for `Reference`, `OpBinary`, `OpUnary`,
`Literal`, and `BuiltinFunction::name()`.

Used by:
- **`worker.rs`** — `incidence_to_json` formats each equation's text and carries it
  in the JSON alongside the identifier key
- **`incidence_view.rs`** — axis labels and tooltips show equation text
- **`matching_anim.rs`** / **`tarjan_anim.rs`** — step descriptions use equation text

### Colors (`colors.rs`)

Shared color constants used across multiple view modules. Contains:
- `OK_GREEN` — the fixed dark-mode success green, used in canvas painters
- `ok_color(dark_mode: bool)` — theme-aware variant (brighter on dark, darker on light)
- `stage_start_color(dark_mode: bool)` — theme-aware stage-start marker (log view)
- `WARN_AMBER` — fixed warning color (log view)
- `INCIDENCE_CELL` / `INCIDENCE_HOVER` — incidence matrix colors
- `COUPLED_STROKE` / `coupled_fill()` — BLT coupled-block colors (fill is semi-transparent)
- `GRID_ALPHA` — grid line alpha multiplier for canvas views

Centralizes what was previously inline `Color32::from_rgb(...)` and `if dark_mode`
blocks duplicated across `app.rs`, `spyplot.rs`, `incidence_view.rs`, `reduction_view.rs`,
`log_view.rs`, and `tree.rs`.

### Log view (`log_view.rs`)

Renders timestamped compilation and simulation log entries in a scrollable panel
with stick-to-bottom behavior. Each entry is color-coded by level (green for Info,
yellow for Warn, red for Error) and prefixed with a relative timestamp. The log
view is the proof that the in-workspace migration was worthwhile — per-phase
timing and tracing detail were impossible when phases 5–9 came from one opaque
Rumoca API call.


## The instrumentation surface

HRW depends on these Rumoca crates (all via path deps on `../crates/`):

| Crate | What HRW uses |
|-------|---------------|
| `rumoca-core` | `Expression`, `OpBinary`, `Subscript`, etc. — IR primitives for the expression pretty-printer |
| `rumoca-phase-parse` | `parse()` — AST |
| `rumoca-compile` | `Session`, `SessionConfig`, `PhaseResult`, source-root loading |
| `rumoca-ir-ast` | IR types (indirectly, via serde serialization) |
| `rumoca-phase-instantiate` | `instantiate_model()` — InstanceOverlay |
| `rumoca-phase-typecheck` | `typecheck_instanced_with_unit_metadata_policy()`, called by the compile session — type assignment |
| `rumoca-phase-structural` | `preparation_trace` (the real run's analyses and reduction records), `build_incidence()`, the `StructuralTrace` record types |
| `rumoca-ir-dae` | `Dae` and `DaeView`, reached only through `dae.inspect(…)`; `Equation` types for expression formatting |
| `rumoca-phase-solve` | `preparation_trace` (transforms, route, selection); `LoweredSolveModel` |
| `rumoca-ir-solve` | the lowered `SolveProblem`'s typed initialization plan |
| `rumoca-sim` | `prepare_runtime_observed()` and `simulate_prepared_runtime_watched()` |

**Instrumentation discipline:** any modification to the Rumoca crates must be:

- **Additive and observation-only** — semantics-preserving, so HRW stays faithful
  to real Rumoca and rebases on upstream stay clean.
- **Upstreamable** — shaped as a general observability/tracing API, kept separable
  from `hrw/` so an upstream PR is a clean cherry-pick of Rumoca-only changes.

When Rumoca upstream changes an API, the breakage shows up in these imports and
their call sites. The regression test suite guards against silent regressions during a
rebase; [`running-things.md`](running-things.md) carries the commands, and the suite reports its
own size when it runs.


### A trap for anything instrumenting through the compile callback

`WorkerState::compile` starts an `OutputCapture` that redirects **stdout and stderr at the
file-descriptor level**, so Rumoca's own `println!` diagnostics can be forwarded as log
entries. Anything a `FromWorker` callback prints therefore runs *inside* that redirection and
**is swallowed before it reaches the real stderr**.

Found the hard way on 2026-08-01: live phase narration produced nothing at all, while the
after-the-fact summary printed normally — because the summary runs after `compile` returns and
the capture is dropped. **Write to a file instead** (`tools/fidelity_msl.rs` writes
`fid-phase.txt`); a direct file write bypasses the redirected descriptors.

## Key design decisions explained

### Why `serde_json::Value` everywhere?

Not all Rumoca IR types implement `Serialize` (or consistently). By converting
each phase's output to a generic JSON value, the tree inspector, bridge, and
trace generator all work with one uniform type. Adding a new pipeline stage to the
UI requires zero changes to the tree inspector — just serialize the IR and hand it
over.

### Why does simulation re-compile?

`SolveModel` borrows from `CompileResult`. Rust's borrow checker prevents storing
both the `CompileResult` and the `SolveModel` that references it simultaneously in
a way that survives across the channel send. So `simulate()` runs its own fresh
compilation. This is fast (~0.3s) because the MSL is already loaded.

### Why HRW no longer replicates the index-reduction funnel

**It used to, and that was the clearest instance of the one forbidden kind of replay.**
Rumoca's reduction funnel was `pub(super)` while its individual steps were public, so HRW
called them by hand in an order it maintained itself, and showed the result as the
compilation's reduced DAE. It was not: it was a second run of a pass, assembled by HRW, which
could agree with the real one or not with nothing to say which.

**v0.10.0 removed the question rather than answering it.** `dae_prepare/` became
`dae_transform/`, and the steps HRW called no longer exist under any name — six of the seven
functions the reference documents named are gone from the tree. There is nothing left to call
in an order of HRW's choosing.

**The current state** *(rewritten 2026-11-28; this said the pane was disabled)*: the
reduction pane is live and `playback::DISABLED_VIEWS` is empty. It reads the run that
simulates: `rumoca_phase_structural::preparation_trace` and
`rumoca_phase_solve::preparation_trace` are capture scopes inside
`rumoca_sim::prepare_runtime_observed`, and `worker/preparation.rs` builds the Index
reduction stage from what they record. The history below is kept because it is what led
there: `inspect_prepare_for_solve` was real Rumoca on the **wrong input** (the DAE before
solve lowering simplifies it), so the paragraph's conclusion that the re-model "needs
nothing from upstream" turned out false. It needed the capture scopes. See
`DECISIONS.md`, 2026-11-26.

**There is no upstream ask here, and a note in this file said there was** *(corrected
2026-11-03)*. It read that `ReductionObserver` and `ReductionEvent` are `pub(super)` and
concluded a reduction could not be watched from outside — **which confuses the seam with its
consumer surface.** The trait and the borrowed event are private *by design*, exactly as in
`rumoca_phase_structural::inspect_sort`, and the public entry is
**`inspect_prepare_for_solve`**: it returns `(Result<PreparedDae>, ReductionReport)` with the
observer type erased, and `ReductionReport` is fully public — `records: Vec<ReductionRecord>`
of `Round` / `Candidates` / `Attempt` / `Selected` / `RetriedPristine` with lanes, residues and
named unmatched coordinates, plus a `ReductionSnapshot` of the discarded still-singular DAE when
preparation fails.

**So the re-model is HRW-side work and needs nothing from upstream.** Reading `pub(super)` on
the trait and stopping there is the *wrong-negative* failure this repository keeps recording:
acting on it means not looking.

### Why the "thin emitter, thick reasoner" bridge?

The app has no language model and can't answer "why" questions. Rather than
building a static lookup table of pre-computed answers (which guesses what will be
asked), the bridge writes a context-rich focus file that an AI assistant can read
and reason over. This keeps the app simple and makes every question answerable,
not just anticipated ones.

### Why GPUI (and egui before it)?

The charter (Decision 6) asks for a native Rust window: native builds only (no
WASM), Rust-native (no FFI), layout as code, and the CodeLLDB debugger with its
Rust-aware value formatters, which make IR legible while single-stepping a phase.
egui met that until v1.24 (2026-12-10), when Doug chose GPUI after using a trial of
each, for look and feel, and because egui's layout had made him hold back requests
for UI changes (`CHARTER.md`, Decision 6; `DECISIONS.md`, 2026-12-10). GPUI follows
current stable Rust, so the window is a cargo workspace of its own (`hrw/gpui`).

### Why a standalone Rust app — and why it works so well

HRW benefits from a fortunate convergence of design choices that reinforce
each other: Rumoca's compiler architecture, Rust's ownership system, and (as
first built) egui's immediate-mode rendering. Understanding how they fit together explains why the
observatory is implementable at all, and why the alternatives (e.g. a VS Code
extension) would be significantly harder.

**Rumoca's strict phase boundaries.** Rumoca's pipeline is a chain of pure
functions: each phase takes an IR data structure, produces the next one, and has
no side effects on shared state. The IR crates (`rumoca-ir-ast`, `rumoca-ir-flat`,
etc.) are pure data — no behavior, no mutation methods, no hidden invariants.
This means HRW can freely snapshot any phase's output, render it, re-render it,
diff it against a previous version, or hand it to a background thread, all without
worrying about stale references or concurrent mutation. The strict phase
boundaries also make instrumentation safe: adding observation hooks inside a phase
can't corrupt downstream phases, because phases communicate only through their
IR outputs.

**Rust's ownership and concurrency guarantees.** The live algorithm stepping
feature is a good example. A `LiveTrace<F>` shared buffer lets an algorithm
thread push frames while the UI thread polls them — classic producer/consumer
concurrency. In most languages this would require careful manual synchronization
and defensive programming against data races. In Rust, the compiler enforces it:

- The algorithm thread receives its inputs as *copies* (`move` closure) or
  immutable borrows (`&IncidenceMatrix`), so it cannot corrupt the source data.
- The `LiveTrace` uses a channel (`Sender<F>` on the producer,
  `Receiver<F>` on the consumer) — no explicit locks, only atomics and
  the channel's internal synchronization. `Send` trait bounds are checked
  at compile time. A data race is a compile error, not a runtime bug.
- When the algorithm thread finishes, Rust's RAII/`Drop` cleans up automatically.
  No leaked threads, no forgotten locks.
- Re-running an algorithm is safe because `start_live` copies all data into the
  new thread — there is no shared mutable state to reset.

This is why the live stepping feature was implementable in a single session rather
than requiring weeks of careful concurrent programming. The language eliminated
the entire class of bugs that would otherwise dominate the effort.

**egui's immediate-mode rendering** *(the egui window, deleted 2026-12-11; GPUI's
`canvas` plays the same part now, painting from the same page data)*. Custom-painted views (incidence matrices,
spy plots, matching animations, Tarjan graph visualizations) are straightforward
because egui's `Painter` API is just "draw a rectangle here, draw text there" —
there's no retained scene graph to synchronize with changing data. When a new
algorithm frame arrives in the `LiveTrace` buffer, the UI simply reads it and
paints it; there's no "update the widget" step, no virtual DOM diffing, no
callback registration. This directness is what makes the three-tier animation
architecture (static snapshot → recorded replay → live-stepped execution) work:
all three tiers use the same painting code, just pointed at different data
sources.

**Why HRW is a native app, not a VS Code extension.** Rebuilding the observatory
as a VS Code webview would lose type safety (custom views in HTML/JS/Canvas2D),
the direct Rumoca library link (compilation would need IPC), and the live algorithm
stepping architecture (spawning algorithm threads directly). The one real gap — live
breakpoint arming on an already-running session — is now bridged by a lightweight
**companion** VS Code extension (`vscode-extension/`) that watches
`.hrw-bridge/breakpoint-request.json` and calls `vscode.debug.addBreakpoints()`.
The two communicate through a file-based protocol with an ack handshake: HRW
writes a request, the extension processes it and writes an ack, HRW reads the
ack before proceeding. This ensures breakpoints are registered before algorithm
threads start, and removed before algorithm threads exit.

**The side-by-side workflow** (HRW on one half of the screen, VS Code on the
other) gives the best of both worlds: HRW's rich visual rendering and direct
compiler access alongside VS Code's debugger and editor. The two tools
communicate through the file-based bridge (focus files for Claude chat,
breakpoint requests for the debugger extension) and the shared debugger
(breakpoints on instrumented Rumoca code). This loose coupling is a feature —
each tool does what it's best at, and neither constrains the other.
