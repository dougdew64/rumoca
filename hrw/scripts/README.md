# Run drivers

**Purpose:** the PowerShell drivers for HRW's long runs — what each does and how it is
invoked.
**Status:** reference. The scripts themselves carry the *why* in their header comments.
**Read when:** about to run a sweep, or about to change one of these. The step-by-step
procedure is [`../docs/long-runs.md`](../docs/long-runs.md); this page is only the inventory.

*Grouped here 2026-08-01. Both lived loose in `hrw/` beside `Cargo.toml`.*

| Script | Does |
|---|---|
| [`hear-question.sh`](hear-question.sh) | **Not a run driver**: waits for a question asked in HRW's chat, prints it and ends, which wakes Claude (2026-12-27; `../src/chat.rs` says what the files are). |
| [`build-controller.sh`](build-controller.sh) | **Not a run driver**: builds the controller of the co-simulation the focused file belongs to, for VS Code's *Debug co-simulation controller* (2026-12-29). |
| ~~`check-machine.ps1`~~ | **Moved to Rust 2026-08-23** — `cargo run -p hrw --example check_machine`. It was refused by an execution policy on the second machine it ran on, which is the exact failure it existed to prevent. |
| [`measure-fidelity.ps1`](measure-fidelity.ps1) | Runs F1-F9 **one model per process**, with a watchdog sampling free RAM and process size every 500 ms. Writes the fidelity report and a memory profile. **The Windows driver**; on Linux, `tools/measure_fidelity.rs` is the same driver (2026-11-28, `docs/long-runs.md`). |
| ~~`promote-run.ps1`~~ | **Moved to Rust 2026-08-01** — `cargo run -p hrw --example promote_run`. See *The split* below. |
| [`lldb_snap.py`](lldb_snap.py) | **Not a run driver**: the `snap` and `show` Debug Console commands for the "Step through Instantiate" launch configs (2026-12-05). `snap` writes the stop to `.hrw-bridge/debug-stop.txt` for Claude; `show <variable>` prints a name or the modification map readably. Loaded by the configs' `initCommands`. |

**Invoke from `hrw/`, not from here:**

```powershell
cd C:\Users\dougd\source\repos\rumoca\hrw
.\scripts\measure-fidelity.ps1 -ModelsFile C:\tmp\all-models.txt -Out ... -Profile ...
cargo run -p hrw --example check_machine
cargo run -p hrw --example promote_run -- --run-dir C:\Users\dougd\rumoca-runs\<run>
```

**And why only one PowerShell script remains.** Execution policy is a **per-machine** setting, so a
`.ps1` can run on one machine and be refused on another — which is what happened to
`check-machine.ps1` on the very first switch it was written for, with *"the script is not digitally
signed"*. `cargo run --example` has no execution policy. **Prefer Rust for anything that must work
on both machines**; keep PowerShell only where being editable mid-run is the point, which is the
recorded reason `measure-fidelity.ps1` stays as it is.

Both resolve their own paths from `$PSScriptRoot`, so they work from any working directory —
but the documented form is the one above.

## Things that bite

**`measure-fidelity.ps1` runs the RELEASE binary**, `../../target/release/examples/fidelity_msl.exe`,
which `cargo test` and a debug build never touch. It holds **compiled-in paths** — notably
`docs/reports/msl-survey.csv`. A release binary can therefore sit stale for days while the
whole suite passes. Rebuild before a sweep.

**Never run a sweep unbounded.** An unbounded 53-model run made this machine unusable and
forced a hard power-cycle (2026-07-31). One model per process is the bound, because **only
process exit releases memory** — a session rebuild releases what the session holds, not what
the allocator fragmented.

**The guard is on FREE RAM, not process size.** "The machine stays usable" is a free-RAM
property: a 10 GB process is fine with 20 GB free and fatal with 1 GB free. A ceiling that
cannot fire is indistinguishable from no guard.

**`powershell -File` collapses array arguments.** `-RetryVerdicts 'a','b'` arrives as the
single string `"a,b"`; only `-Command` binds arrays. `measure-fidelity.ps1` splits on commas
before reading the value, so it behaves identically either way — **this is load-bearing, not
tidying.** Without it the retry pass silently matches nothing, which is worse than omitting
the flag, since the one-element default would at least have matched.

## The split — why one moved to Rust and one did not

`verification-plan.md` (deleted 2026-12-23) item 3 asked whether both drivers should become Rust binaries, and its
checkpoint said to re-ask on newer evidence. Answered 2026-08-01: **they are not the same
case.**

| | `promote-run` → **Rust** | `measure-fidelity.ps1` → **stays** |
|---|---|---|
| Needs a memory-sampling crate | no | **yes** — a dependency needing Doug's approval |
| Mid-run editability matters | no — runs for seconds, after the sweep | **yes** — the watchdog was fixed mid-run on 2026-08-01 while the binary was locked |
| Writes a **published claim** | **yes** — the sidecar's `not_checked` sentence | no |

**The published claim is what decided it.** That sentence travels to a maintainer *with* the
table and is read as fact, and this project's rule is *speed on actions, **care on records***.
Its logic — the two guards and the bound — now lives in `src/promote.rs` with tests; the
driver is `tools/promote_run.rs`.

**The watchdog keeps its recorded reason.** It is verified only by being run, which is a known
gap rather than an exemption — the must-fire audit of 2026-08-01 (`DECISIONS.md`).

**One condition of the trigger genuinely weakened.** "Re-run repeatedly" was true while sweeps
were daily; the corpus is now green and the suite runs after a rebase, before a PR, or when
stage-JSON emission changes — a few times a year. That is the argument against converting the
larger script, and it is honest to say so rather than convert on principle.
