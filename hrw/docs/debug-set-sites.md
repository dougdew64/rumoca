# Debug set-sites — IR field → where Rumoca assigns it

**Purpose:** the lookup table from an IR field to the Rumoca source line that assigns it.
**Status:** reference — a table to consult, not prose to read.
**Read when:** a capture arrives with `request: "debug-where-set"`, and you need the source
line to arm a breakpoint on.

Reference for the 🐞 **"Show this being set (debugger)"** feature. When a focus with
`request: "debug-where-set"` is captured, Claude maps the field (the last segment of the node's
`key_path`) to the Rumoca source line that assigns it, and writes a breakpoint request to
`.hrw-bridge/breakpoint-request.json`. The **HRW Debugger Bridge** VS Code extension
(`hrw/vscode-extension/`) watches this file and calls `vscode.debug.addBreakpoints()` to arm the
breakpoint on the **active debug session** — no restart required.

**Keyed by function + the assignment statement**, not just line numbers — line numbers drift, so
Claude re-locates the statement in the current source at arm-time (the numbers below are hints).

Paths are relative to the Rumoca crate root. With HRW in-workspace, the source lives at
`crates/<crate-name>/src/<file>` relative to the repo root. Claude writes absolute paths in the
breakpoint request so the VS Code extension can set breakpoints without path resolution.

### Breakpoint request protocol

Claude writes `.hrw-bridge/breakpoint-request.json`:

```json
{
  "version": 1,
  "model": "ProportionalLoop",
  "breakpoints": [
    {
      "path": "/home/dougdew/dev/rumoca/crates/rumoca-phase-resolve/src/registration.rs",
      "line": 22,
      "condition": "def_id.0 == 85"
    }
  ]
}
```

The extension reads it, calls `vscode.debug.addBreakpoints()`, shows a status bar indicator,
and deletes the file. Breakpoints **accumulate** across requests for the same model. When the
`model` field changes, all previously armed breakpoints are cleared before adding the new ones.
The status bar shows the total count; clicking it clears all armed breakpoints manually.

To **remove** a breakpoint, set `"action": "remove"` — the extension matches by file path and line,
removes the breakpoint from VS Code, and updates the status bar. HRW used this automatically when a
live debug session finished (all algorithm frames pushed), to prevent a SIGSTOP signal from the
debugger hitting a breakpoint on an exiting thread.

**That session-end removal is deleted.** It was an LLDB workaround written before the move to
`cppvsdbg`, and **`cppvsdbg` will not re-bind a breakpoint at a location whose breakpoint left its
active set earlier in the same debug session** — by removal *or* by being disabled. So the removal
made every Debug press after the first arm a breakpoint VS Code drew hollow and that never fired
(`ideas.md` #74). HRW still sends `action: "remove"` when a session fails to spawn, when the
model changes, and at app exit.

**Ack handshake**: after processing any request (add or remove), the extension writes
`.hrw-bridge/breakpoint-ack.json`. **It reports a verdict, not merely that the request was read**
(`ideas.md` #75) — `{"version": 2, "breakpointPresent": bool, "reason": …}` plus per-entry
outcomes. `breakpointPresent` answers one question: *does an **enabled** breakpoint now exist at
every requested line?* An already-present enabled breakpoint counts; a **disabled** one does not,
and neither does a removal. A payload lacking `breakpointPresent` is the pre-#75 format — HRW
treats it as "cannot say", tells the user to rebuild the extension, and runs unstepped. For live debug sessions, HRW polls for this file before spawning
the algorithm thread — this guarantees the breakpoint is registered with LLDB before the first
frame is pushed. The ack file is a simple `{"acked": true}` JSON; HRW deletes it after reading.
`arm_live_trace_breakpoint` clears any stale ack before writing the request so only a fresh ack
from the current request triggers the spawn.

| IR field | Phase / sub-phase | File · function | Assignment (find this) | Line hint |
|---|---|---|---|---|
| `def_id` (class) | resolve · registration | `rumoca-phase-resolve/src/registration.rs` · `register_stored_definition` | `class.def_id = Some(def_id);` | ~22 |
| `def_id` (component) | resolve · registration | `…/registration.rs` · `register_class` | `comp.def_id = Some(def_id);` | ~69 |
| `def_id` (nested class) | resolve · registration | `…/registration.rs` · `register_class` | `nested.def_id = Some(def_id);` | ~80 |
| `scope_id` | resolve · registration | `…/registration.rs` · `register_class` | `class.scope_id = Some(class_scope);` | ~56 |
| `type_def_id` | resolve · contents (reference resolution) | `rumoca-phase-resolve/src/contents.rs` | `comp.type_def_id = Some(type_def_id);` | ~130, ~137 |

## Notes on triggering / conditions

- **First-hit convenience:** `RotationalInertia` is the first source class registered (DefId 85, right
  after ~84 builtins), so the registration breakpoints stop on it almost immediately — no condition
  needed; check the `name` variable and Continue if it isn't the one you want.
- **`type_def_id` in a loop:** `contents.rs` resolves every component's type, including MSL ones, so
  that breakpoint hits many times. Continue until the surrounding component/class is the one captured
  (inspect the local names), or Claude adds a name/id condition when arming.
- **Live arming:** breakpoints are set on the running debug session via the HRW Debugger Bridge
  extension. No restart needed — arm a breakpoint, then select a new model to trigger it.

## Conditional arming (integer-identity) — break only for the captured item

Big systems process the same phase code hundreds of times (every component's `type_def_id`, every
coupled block's tearing). An *unconditional* breakpoint there makes you Continue past dozens of
irrelevant hits to reach the one you captured. So when arming, Claude generates a **conditional**
breakpoint keyed on the captured item's identity — the debugger doesn't pause until *your* item is
being processed.

**The one rule: a condition can only reference what's in lexical scope at the armed line.** So the
site is chosen for its discriminator, and the discriminator must be something the LLDB expression
evaluator handles cleanly — i.e. an **integer / enum-as-int**, not a Rust `String` (name matching
needs CodeLLDB's `/py` evaluator; deliberately out of scope here). Pick the discriminator from the
focus and generate `--condition '<int expr>'`:

| Captured item | Best in-scope discriminator | Site · condition |
|---|---|---|
| A **coupled block** (tearing) | block **size** `n` (a plain `usize` local) | `tearing.rs` · `tear_algebraic_loop_with_observer` · `--condition 'n == <size>'` |
| A coupled block, when several share that size | its **global equation index** (`EquationRef(pub usize)`) | one frame up in `blt.rs` · `tear_scc`, on the `tear_algebraic_loop_with_observer(…)` call, condition on an index in `scc`, then *step into* the tearing |
| A component's `type_def_id` | the enclosing component/class name or its `def_id` | `contents.rs` — condition on the id integer when available |

**Worked example — the `ProportionalLoop` coupled block (size 3).** Its focus subtree gives
`size: 3` and equations `f_x[2] / f_x[1] / f_x[0]` (the `f_x[N]` label *is* the global equation
index, via `EquationRef`'s `Display`). Armed condition: `--condition 'n == 3'` at
`tearing.rs` (`tear_algebraic_loop_with_observer`). For this test model that's already unique (its only loop);
in a system with other size-3 loops, escalate the site to `blt.rs` · `tear_scc` and condition on an
equation index (e.g. the residual `f_x[0]` → index `0`). *(Corrected 2026-11-28: this named a
`tear_loop` in `lib.rs`, which does not exist, and put the site on `tear_algebraic_loop`, a
public wrapper nothing in the structural analysis calls. The analysis calls
`tear_algebraic_loop_with_observer`, from `blt.rs` · `tear_scc` and from `observation.rs`.
**Solve lowering's re-tear reaches the same function**, through
`proven_tearing::retear_block` → `tear_algebraic_loop_with_causal_candidates`, so for
`ProportionalLoop` the `n == 3` condition should stop in both the structural tearing and the
re-tear the run iterates on (read from the code, not yet run under the debugger) (the deleted `fixture-labs/tearing.md`, Station 2; git history). In the re-tear the
observer is `()`, so no HRW frame accompanies that stop.)*

**Reliability note.** Conditions on a *plain scalar local* (`n`, an `usize`) are the dependable
form and what Claude arms by default. Conditions that must reach into a Rust slice/newtype
(`equations[0].0`) depend on the CodeLLDB expression evaluator's field/index access — arm them when
size alone isn't unique, but **confirm the breakpoint actually stops on the intended item** in the
IDE (LLDB-command breakpoints don't paint a gutter dot; verify by inspecting the locals on first
stop), and Claude will lock in whatever expression form your CodeLLDB accepts.

## The teaching split this reveals

`def_id`/`scope_id` are assigned in **registration** (identities and scopes are minted). `type_def_id`
is assigned later in **contents** (a name reference is *resolved* to an existing identity). Watching
the two breakpoints in one session shows the two halves of Phase 2: *assign* then *resolve*.

---

## Live debug stepping — algorithm animation synced to the VS Code debugger

The third animation mode: the user steps through algorithm code in the VS Code debugger and the HRW
animation view updates in lockstep, showing each algorithmic decision as it happens.

### Architecture

No algorithm takes a `LiveTrace` *(corrected 2026-11-28: this named four `*_with_trace`
functions that no longer exist)*. Rumoca calls an observation seam, and HRW's callback pushes
each frame into a `LiveTrace<Frame>`, the producer half of an `mpsc` channel. Matching, tearing
and reduction use `rumoca_phase_structural::preparation_trace::set_live_listener` during the
real `prepare_runtime_observed` run; connections use the flatten trace. The animation struct holds the `Receiver<Frame>` and
drains it via `try_iter()` each UI frame, auto-advancing the cursor to the latest frame.

The producer and consumer share no application-level lock — the `Sender` and `Receiver`
use the channel's internal synchronization only.

When the debugger pauses the algorithm thread at `live_trace_breakpoint`, the UI shows the
current state. When the user continues (F5), the next frame is pushed and the UI updates.

### How to use it

1. **Launch HRW under the debugger** (F5).
2. **Load a model** in HRW (File → Open…).
3. **Navigate to the Structural or Index Reduction tab**, then select the **Matching**,
   **BLT**, or **Reduction** animation sub-tab.
4. **Click the "Debug" button** — this automatically arms a breakpoint on
   `live_trace_breakpoint` via the HRW Debugger Bridge extension, then spawns a dedicated
   algorithm thread. The thread first calls `wait_for_debugger()` which hits the breakpoint
   *before* any algorithm work begins — your first Continue (F5) starts the algorithm from
   step zero, so no steps are missed. After each frame is pushed, a 20ms delay lets the HRW
   UI render, then the breakpoint fires again. Each subsequent Continue (F5) advances one step.
5. **Inspect locals**: at the breakpoint, `frame_index` tells you which step you're on
   (`usize::MAX` on the startup gate, then 0, 1, 2, …). Step up one frame to reach the
   algorithm code (`run_augment_search`, `strongconnect`, or `tear_with_priority`) where the
   full local state is in scope.
6. **Re-run**: after the session finishes, the Debug button reappears — click it to start a new
   live session.

### Breakpoint sites for live stepping

| Algorithm | File | Function | Line to break on |
|---|---|---|---|
| **All** (recommended) | `hrw/src/live_trace.rs` | `live_trace_breakpoint` | the `LAST_FRAME_INDEX.store` line |
| **Matching** (per-step) | `crates/rumoca-phase-structural/src/matching.rs` | `emit` | the `observer.observe(…)` line |
| **Tarjan** (traversal) | `crates/rumoca-phase-structural/src/tarjan.rs` | `TarjanState::emit` | the `observer.observe(…)` line |
| **Tearing** (per-pass) | `crates/rumoca-phase-structural/src/tearing.rs` | `emit` | the `observer.observe(…)` line |
| **Index reduction** (per round) | `crates/rumoca-phase-structural/src/dae_transform.rs` | `reduce_from_first_round` | the `observer.observe(ReductionEvent::Round {…})` line, condition `round_number == 2` (the Direct lane's round counter, a plain `u32`) |

The recommended site is `live_trace_breakpoint` — it is `#[inline(never)]` and non-generic, so the
debugger resolves it to a single unambiguous address. The `frame_index` parameter tells you which
step you're on — `usize::MAX` on the startup gate (before the algorithm starts), then 0, 1, 2, …
for real frames.

**Prefer it over the three per-algorithm rows, and the reason changed on v0.10.0.** Those `emit`
functions are **generic over the observer** (`observer: &mut impl StructuralObserver`), so each is
monomorphized twice: once for the recorder HRW passes, and once for `()`, whose `observe` body is
empty and costs an untraced compile nothing. A breakpoint placed by line number can bind to either
instantiation, and the one that matters is whichever the live session happens to use. **The
non-generic anchor has no such ambiguity**, which is why it exists.

**But those `emit` sites are worth knowing anyway, because of what replaced what.** Before
v0.10.0, HRW stepped `maximum_matching_with_trace` and `tarjan_scc_with_trace` — *second
implementations* kept beside the real ones for the sake of being watchable. Breaking in one of
them showed you a faithful copy of the algorithm, not the algorithm. **Now there is one
implementation and the observer is a seam through it**, so a breakpoint at `emit` is on the path a
production compile takes, with tracing contributing an empty function body. Stepping **up** one
frame from `emit` lands in the real algorithm: `next_augment_step` or `run_augment_search` for
matching, `strongconnect` and its `enter`/`descend`/`pop_scc` helpers for Tarjan, `tear_with_priority`
for tearing.

**The Index reduction row (added 2026-12-17) is on the path that simulates.** Solve lowering's
state selection calls `prepare_for_solve_from_source` (`dae_transform/source_analysis.rs`), which
reduces through `reduce_from_first_round` with `AmbientReduction` as its observer, so a break
there is in the real run, not a re-run. `round_number` counts the Direct lane's rounds; the
Holonomic lane counts in `state.round_number` further down the same file. The live session is
`live_trace::spawn_reduction_live`, fed by `preparation_trace::set_live_listener`. Like the rows
above, the function is generic over its observer (`AmbientReduction` on the solve path,
`ReductionRecorder` under `inspect_prepare_for_solve`), so the line can bind to more than one
instantiation; the live session uses `AmbientReduction`. The two paragraphs below are history.

*Corrected 2026-11-03:* this paragraph said the upstream seam was unreachable because
`ReductionObserver` and `ReductionEvent` are `pub(super)`. They are — and that is the design, as
it is for `inspect_sort`. The **public** entry is
`rumoca_phase_structural::inspect_prepare_for_solve`, which erases the observer type and returns
an owned `ReductionReport`. A reduction can be observed today; the re-model is HRW-side work.

Breakpoints for it, once the pane exists, go on `ReductionRecorder`'s classification in
`dae_transform/observation.rs` — the same relationship the rows above have to each algorithm's
`emit`.

### A co-simulation's solver, step by step

*Debug*, beside *Start co-simulation* on a scenario's Simulation tab, uses the same breakpoint
*(2026-12-29)*. It is Rumoca's one run, not a second one, and there is no startup gate: the first
stop is the first solver step that ends after the time typed in *from t =*.

1. Start HRW with *Debug HRW (GPUI window)*, and the controller with no timeout (*Debug
   co-simulation controller* does this); otherwise it gives up while the plant is held.
2. Each Continue (F5, with HRW's session chosen) draws one more accepted step.
3. The stop is on the solver's own thread. Up the call stack, in Rumoca:
   `report_accepted_step`, `take_one_numerical_step` (`rumoca-solver`, `fmi_me/session.rs`),
   `advance_one_accepted_step`, `advance_to`. Those crates are lightly optimised, so some
   variables show as unavailable.
4. Switch the breakpoint off to run on at full speed. Switched on again, it stops the run at the
   next step, which may not be drawn until the one after.

A state's curve can reach past the end of its pass and come back when the pass ends: the last
step usually goes beyond it, and Rumoca answers the pass from inside that step.

**The same run without HRW** *(2026-12-29)*: *Debug Rumoca co-simulation* runs the `rumoca` program
itself on the co-simulation whose file is focused. Nothing is drawn, and every Rumoca crate that
runs the simulation is unoptimised, so all variables can be read. Close HRW first (both use the
same ports), set a breakpoint in `take_one_numerical_step`, start it, and when its terminal says
`Ready.` start *Debug co-simulation controller*. At the end, press `q` in Rumoca's terminal.

### Thread model

```
UI thread                     Algorithm thread (matching-debug / tarjan-debug / tearing-debug)
──────────                    ─────────────────────────────────────────────────────────────────
clicks "Debug"  ──►           spawns thread with LiveTrace producer (owns Sender)
                               calls wait_for_debugger() → breakpoint fires
drains Receiver  ◄── channel ── pushes frames via Sender
  each UI frame               ◄── debugger pauses at live_trace_breakpoint ──►
shows current frame
```

The UI thread never blocks — it drains the `mpsc::Receiver` via `try_iter()` (non-blocking,
no shared lock with the producer). The algorithm thread sends frames through the channel;
the two sides share no explicit mutex, so debugger step-over cannot deadlock on HRW code.

**Historical — step-over deadlocks on WSL2 (no longer applicable).** Under WSL2, LLDB's
step-over deadlocked on multi-threaded Rust programs (symptom: a spinning "Local variables"
indicator), in both single-thread and all-threads mode. The root cause was WSL2's ptrace
implementation. Development moved to native Windows, where the debugger uses Windows debug
APIs and the deadlock does not occur.

**Stepping.** Under CodeLLDB, VS Code's F10/F11 step only the *selected* thread, which freezes
the UI thread and leaves the animation stale — live trace then gives you nothing that replay
does not. Continue (F5) runs all threads, which is why it advances the animation; use it under
*Debug HRW (GPUI window)*. *(The egui window's launch entries defined all-threads aliases —
`ns`, `si`, `so` — typed in the Debug Console; the GPUI entry has none.)*

Live trace on Windows has several other environmental requirements — a linker-folding hazard
in the anchor itself, the build profile, and the GPU backend. See
[`setup-windows.md`, *Live trace debugging*](setup-windows.md#live-trace-debugging--why-each-precaution-exists)
and [`../README.md`](../README.md).
