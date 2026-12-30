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
      "condition": "def_id.0 == 817946241971236748"
    }
  ]
}
```

The extension reads it, calls `vscode.debug.addBreakpoints()`, shows a status bar indicator,
and deletes the file. Breakpoints **accumulate** across requests for the same model. When the
`model` field changes, all previously armed breakpoints are cleared before adding the new ones.
The status bar shows the total count; clicking it clears all armed breakpoints manually.

To **remove** a breakpoint, set `"action": "remove"` — the extension matches by file path and line,
removes the breakpoint from VS Code, and updates the status bar.

**Ack handshake**: after processing any request (add or remove), the extension writes
`.hrw-bridge/breakpoint-ack.json`. **It reports a verdict, not merely that the request was read**
(`ideas.md` #75) — `{"version": 2, "breakpointPresent": bool, "reason": …}` plus per-entry
outcomes. `breakpointPresent` answers one question: *does an **enabled** breakpoint now exist at
every requested line?* An already-present enabled breakpoint counts; a **disabled** one does not,
and neither does a removal. A payload lacking `breakpointPresent` is the pre-#75 format — from an extension
not rebuilt since. HRW itself no longer reads the file *(since 2026-12-30)*; Claude can.

| IR field | Phase / sub-phase | File · function | Assignment (find this) | Line hint |
|---|---|---|---|---|
| `def_id` (class) | resolve · registration | `rumoca-phase-resolve/src/registration.rs` · `register_stored_definition` | `class.def_id = Some(def_id);` | ~22 |
| `def_id` (component) | resolve · registration | `…/registration.rs` · `register_class` | `comp.def_id = Some(def_id);` | ~69 |
| `def_id` (nested class) | resolve · registration | `…/registration.rs` · `register_class` | `nested.def_id = Some(def_id);` | ~80 |
| `scope_id` | resolve · registration | `…/registration.rs` · `register_class` | `class.scope_id = Some(class_scope);` | ~56 |
| `type_def_id` | resolve · contents (reference resolution) | `rumoca-phase-resolve/src/contents.rs` | `comp.type_def_id = Some(type_def_id);` | ~130, ~137 |

## Notes on triggering / conditions

- **First-hit convenience:** `RotationalInertia` is the first source class registered, right after the
  builtins, so the registration breakpoints stop on it almost immediately — no condition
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

## Stepping through Rumoca

*(Until 2026-12-30 HRW also had "live debugging": a Debug button ran an algorithm again and
stopped at each of its steps. It was removed that day; `../DECISIONS.md` says why.)*

Set an ordinary breakpoint, or press a ⏺ link in a walk, and let the real run stop there:

- **A compile**: start HRW with *Debug HRW (GPUI window)* and open or reload the model.
- **A co-simulation, plant and controller together**: use *Debug Rumoca co-simulation*, which runs
  the `rumoca` program itself on the co-simulation whose file is focused. Nothing is drawn, and
  every Rumoca crate that runs the simulation is unoptimised, so all variables can be read. Close
  HRW first (both use the same ports), start it, and when its terminal says `Ready.` start *Debug
  co-simulation controller*. At the end, press `q` in Rumoca's terminal.

| What | File | Function | Where to stop |
|---|---|---|---|
| **Matching**, each step | `crates/rumoca-phase-structural/src/matching.rs` | `emit` | the `observer.observe(…)` line |
| **Tarjan**, each step | `crates/rumoca-phase-structural/src/tarjan.rs` | `TarjanState::emit` | the `observer.observe(…)` line |
| **Tearing**, each step | `crates/rumoca-phase-structural/src/tearing.rs` | `emit` | the `observer.observe(…)` line |
| **Index reduction**, each round | `crates/rumoca-phase-structural/src/dae_transform.rs` | `reduce_from_first_round` | the `observer.observe(ReductionEvent::Round {…})` line; `round_number` counts the Direct lane's rounds, and `state.round_number` further down counts the Holonomic lane's |
| **The solver**, each step | `crates/rumoca-solver/src/fmi_me/session.rs` | `take_one_numerical_step` | its first line; the condition `/nat request.current.time > 5.0` starts the stops at 5 s |

These functions are generic over their observer, so the debugger may stop in more than one copy
of a line. Up one frame from `emit` is the algorithm: `next_augment_step` or `run_augment_search`
for matching, `strongconnect` for Tarjan, `tear_with_priority` for tearing. A model is prepared
more than once in a compile, so check the call stack for which preparation it is.

F10 and F11 step only the selected thread; Continue (F5) runs them all.
