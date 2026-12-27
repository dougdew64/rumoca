# Setting up HRW on a fresh Windows machine

**Purpose:** every step from a bare Windows box to a running HRW, including the live-trace
debugger setup.
**Status:** procedure. Verified on Windows 11 with the MSVC toolchain **for the egui window**,
which was deleted on 2026-12-11. **HRW's window is now GPUI (`hrw/gpui`), and it has not yet
been built or run on Windows.** Steps 1-4, 7 and 8 do not depend on the window. Steps 5, 6, 9
and *Using it* now name the GPUI window and its launch entry, which are tested on Linux only;
on Windows, treat them as untried. Notes that describe the egui window are marked as such.
**Read when:** setting up a new machine, or when something that used to work stops. Steps 1-5
get a running app; **steps 6-8 are needed only for live trace debugging**, which is the
feature with real environmental requirements.

*Split out of `../README.md` on 2026-08-01. It was 208 of that file's 223 lines, which left no
room for the README to say what HRW is.*

**Why each precaution exists** is at the end of this page,
[*Live trace debugging*](#live-trace-debugging--why-each-precaution-exists), which also
holds the failure-signature table; read it before changing anything in this area. The
numbered steps are the *what to type*.

---

## 1. Rust

```powershell
winget install Rustlang.Rustup
```

The workspace pins its toolchain in `rust-toolchain.toml` (nightly, plus a
`wasm32-unknown-unknown` target inherited from upstream Rumoca — HRW itself is native-only).
Rustup installs the pinned toolchain automatically on first build; no manual `rustup default`
needed.

You need the **MSVC** toolchain (the rustup default on Windows), which implies the Visual
Studio Build Tools with the C++ workload. **If linking fails with a missing `link.exe`, that
is what to install.**

## 2. Clone

```powershell
git clone https://github.com/dougdew64/rumoca.git
cd rumoca
git checkout hrw-rebase-0.11.1
```

**The working branch is `hrw-rebase-0.11.1`, not `hrw`** *(corrected 2026-11-16, and again
2026-11-28 and 2026-12-23 for the 0.11.0 and 0.11.1 rebases)*. The older branches (`hrw`, `hrw-rebase-0.10.0`, `-0.10.4`, `-0.11.0`, `dougs-docs`) were deleted
on 2026-12-23 and survive as tags named `archive/<branch>`. See [Switching machines](#switching-machines) for what a pull does not bring.

**Line endings are handled for you, but check if tests fail oddly.**
[`../.gitattributes`](../.gitattributes) pins `eol=lf` for everything under `hrw/`, because
Git for Windows ships `core.autocrlf=true` in its **system** config
(`C:/Program Files/Git/etc/gitconfig`) and a CRLF checkout breaks the tests that read
repository files as exact text. If a clone predates that file, the symptom is tests that read
files failing, such as `the_working_tree_is_checked_out_with_lf_endings`, sometimes **for a false reason** (in 2026-08
an egui-era test said a struct was not closed by `}`, when the line was `}\r`). The repair:

```powershell
git config core.autocrlf false
git rm --cached -r -q .
git reset --hard
```

*Encountered 2026-08-07 on a second Windows machine; the clone was otherwise perfect.*

## 3. Stage the Modelica Standard Library (required — not in the clone)

`hrw/vendor/` is gitignored, so **a fresh clone has no MSL and test models will fail to
compile.** HRW expects reference **MSL 4.1.0** at `hrw/vendor/msl/`, laid out exactly as the
upstream release:

```
hrw/vendor/msl/
├── Modelica 4.1.0/
├── ModelicaServices 4.1.0/
├── ModelicaReference 4.1.0/
├── Complex.mo
├── ObsoleteModelica4.mo
├── LICENSE
└── README.md
```

Get it either by copying `hrw/vendor/` from a machine that already has it, or by downloading
the v4.1.0 release from
[modelica/ModelicaStandardLibrary](https://github.com/modelica/ModelicaStandardLibrary/releases)
and arranging it as above. **The directory names include the version and are matched
literally** — see `msl_roots` in `../src/lib.rs`.

## 4. Build and test

```powershell
cargo build -p hrw

# Between edits — 431 tests, about 8 seconds.
cargo test -p hrw --lib -- --test-threads=1

# Before committing — all 491, about 2 minutes.
cargo test -p hrw --lib --features slow-tests -- --test-threads=1

# Covers the binary, which `cargo test` does NOT build.
cargo clippy -p hrw --all-targets
```

*(Counts and timings measured 2026-08-01, after `ideas.md` #48 memoised compiled test models: the full run was 375s before it.)*

**Two commands, because 59 tests hold nearly all the runtime.** Measured 2026-07-29: 49 of
402 tests took 180 of the suite's 183 seconds, nearly all of them compiling a test model against
the MSL. They are gated behind the `slow-tests` feature so the loop between edits stays fast;
`cargo test` lists them as ignored *with a reason*, so **a skipped test never looks like a
passing one**. Run the full command before every commit — the fast suite deliberately does not
cover compilation.

Parallelism would not help: those tests all acquire a global `Mutex<WorkerState>` (Rumoca's
`Session` is not thread-safe) and serialize whatever `--test-threads` says. The fix that would
shorten the full run is memoizing compiled test models (`ideas.md` #48).

**`cargo test` does not build the binary**, and that gap is not theoretical — on 2026-07-31 a
misplaced `#[cfg(test)]` let two helpers compile into `--bin hrw` referencing test-only
imports. Every test passed; the debugger launch failed. `cargo clippy --all-targets` covers
the bin — **check its exit code, not its output**; the same breakage survived a clippy run
piped to `grep -c "^warning: "`, which counts warnings and ignores a compile error.

**`--test-threads=1` is required.** Two independent causes, both of which reproduce on a clean
checkout:

1. Tests that exercise the Claude bridge and the breakpoint pre-warm share single files under
   `.hrw-bridge/`, so in parallel they race each other.
2. `worker::tests::output_capture_handles_large_write_without_deadlock` redirects
   **process-global** stdout, so any concurrently-running test that writes to stdout steals
   bytes from it.

Without the flag the suite does not merely fail — **it can also hang**, which looks like a
broken build rather than a test-isolation problem.

## 5. Run

HRW's window is its own cargo workspace, `hrw/gpui`, on **stable** Rust: its
`rust-toolchain.toml` overrides the workspace's nightly pin, and rustup picks the toolchain by
folder, so **run cargo from inside `hrw/gpui`**:

```powershell
cd hrw\gpui
cargo run -- ..\test-models\CartesianPendulum.mo   # or `cargo run` and open a model from the window
```

**Not yet tried on Windows** (written from Linux, 2026-12-11). If GPUI needs anything more on
Windows than the MSVC Build Tools of step 1, it is not recorded here yet.

`cargo run -p hrw` from the repository root no longer opens a window: `hrw` only writes pages
(`--report --file <Model.mo>`).

---

# Live trace debugging (steps 6-8)

The third and most demanding animation tier: the real algorithm runs on a worker thread,
pauses in the debugger at each step, and the animation advances in lockstep. Because it runs
the real binary under a real debugger, **it depends on the toolchain in ways that are
invisible from the source.**

## 6. VS Code extensions

| Extension | Id | Why |
|-----------|-----|-----|
| CodeLLDB | `vadimcn.vscode-lldb` | **Required.** Every launch entry is a CodeLLDB (`lldb`) config, with Rust-aware formatters. |
| rust-analyzer | `rust-lang.rust-analyzer` | Language support — **and it needs one per-machine step, below** |
| C/C++ | `ms-vscode.cpptools` | *No longer used by a launch entry.* It provided `cppvsdbg`, the egui window's working debug config on windows-msvc; that entry went with egui. |

**rust-analyzer runs under the *stable* toolchain here, not the pinned nightly.** The
workspace `.vscode/settings.json` sets `RUSTUP_TOOLCHAIN=stable` in the analyzer's environment
(the file carries the full account: on a nightly toolchain the analyzer passes `cargo metadata`
a `--lockfile-path` flag no current cargo accepts, the fallback query has no dependency graph,
and Go to Definition across crates silently does nothing). That setting travels with the clone;
stable's standard-library source does not, so on each machine run

```powershell
rustup component add rust-src --toolchain stable
```

Without it the analyzer works but cannot open `std`. `check_machine` warns when it is missing.
Builds and the debugger are unaffected — they still see the nightly pin.

**Use the `Debug HRW (GPUI window)` launch config** (CodeLLDB; tested on Linux only). It builds
`hrw-gpui` in `hrw/gpui`, so cargo picks that folder's stable toolchain.

*History, from the egui window (deleted 2026-12-11):* its working Windows config was
`cppvsdbg`. Verified 2026-07-28, breakpoints in the path-dep `crates/rumoca-*` bound and fired
under it, and live-trace stepping advanced the animation with plain **F10**, because the Visual
Studio debugger runs all threads on a step while **LLDB defaults to stepping one thread**. Its
CodeLLDB entry defined `ns` / `si` / `so` Debug Console aliases for all-threads stepping; the
GPUI entry does not define them. A note in its `launch.json` said CodeLLDB mis-bound
breakpoints in path-dep crates; **that note was never verified** — it predates the discovery
of Rumoca's compile cache, which produces a near-identical symptom (see precautions 4 and 5 in
[*Live trace debugging*](#live-trace-debugging--why-each-precaution-exists)).

## 7. The HRW Debugger Bridge extension

HRW arms its own breakpoints by writing request files that a small VS Code extension picks up.
Its `out/` directory is gitignored, so **it must be built after cloning** or the Debug button
does nothing:

**It needs Node.js, which nothing else in this project does** — so a machine that runs HRW
perfectly can still stop dead here with `npm: command not found`. Install it first, then use a
**new shell** so `npm` is on `PATH`:

```powershell
winget install OpenJS.NodeJS.LTS
```

```powershell
cd hrw\vscode-extension
npm install
npm run build
npm test
```

```powershell
New-Item -ItemType Junction -Path "$env:USERPROFILE\.vscode\extensions\dougdew64.hrw-debugger-bridge-0.1.0" -Target "$PWD"
```

Reload VS Code afterwards, and confirm with `code --list-extensions` — it should list
`dougdew64.hrw-debugger-bridge`. The extension logs to the "HRW Bridge" output channel; a
working arm shows `Armed: live_trace.rs:<line>`.

> **This step said `code --install-extension hrw\vscode-extension` until 2026-08-07**, and that
> command does not work: `--install-extension` takes a **marketplace ID or a `.vsix`**, and
> VS Code 1.126.0 answers *"Extension 'hrw\vscode-extension' not found"*. The junction installs
> the folder directly, and has the further advantage that `npm run build` then updates the
> installed extension in place — no reinstall after an edit, only a window reload. Junctions
> need no administrator rights; symlinks do, unless Developer Mode is on.
>
> *Both the Node.js prerequisite and the broken install command were found the first time this
> page was followed on a genuinely bare machine.*

## 7a. Python — optional, and **`-X utf8` is not optional when it is used**

Installed 2026-08-21 (3.14.7 as `python`/`python3`; the `py` launcher resolves to an older 3.9.13,
so prefer `python`). `pip` 26.2.1. Nothing in HRW's build, test or run path needs it.

**It defaults to cp1252 on this machine, and that breaks on this repository's own documents.** A
bare `open()` on `docs/ideas.md` dies with `UnicodeDecodeError` at byte 223,322, and `print('⟶')`
raises `UnicodeEncodeError` — every doc here carries em-dashes and arrows. **`python -X utf8`** (or
`PYTHONUTF8=1`) fixes *both* stdout and file I/O and round-trips `— ⟶ × Σ` correctly. Verified
2026-08-21.

**What it is for, and what it is NOT for.** Use it for data work — summarising a 2,600-row fidelity
or survey CSV, measurement arithmetic, ad-hoc analysis. **Do not use it, or any shell tool, to edit
source files.** `CLAUDE.md` already forbids that ("do not generate source text through a shell"),
and 2026-08-21 supplied three fresh demonstrations in one session: `perl` substitutions without a
unique anchor silently hit the *first* match instead of the intended one, once corrupting an
unrelated loop into non-compiling code and once perturbing a different test than the one being
revert-checked — which made a must-fire check look like it had passed when it had never run.

**The point is not that Python is worse than `perl`; it is that the Edit tool fails loudly.** It
requires a unique match and errors when it does not find one, which is the property a silent
wrong-occurrence edit lacks. Python was installed on the inference that Claude prefers it; the
honest correction is that reaching for a scripting language to edit code was the mistake.

## 8. Claude Code's project settings — these TRAVEL now, and nothing needs creating

**Nothing to do on a new machine. `git pull` brings the file.** `.claude/settings.json` holds two
things a session needs — the **permission allowlist** and the **`UserPromptSubmit` context hook** —
and since 2026-08-30 `.gitignore` re-includes it, so both arrive with a checkout.

**But the hook is a BUILT binary since 2026-11-26**, `target/debug/hrw-context` (source
`src/bin/hrw-context.rs`, logic in `src/context_hook.rs`), so it exists only after step 4's
`cargo build -p hrw`, which builds it alongside `hrw`'s page writer. It replaced a PowerShell script that
could not run on Linux. Before the first build every prompt carries a tagged *"THE HOOK DID NOT
RUN"* line instead of HRW's context — loud, not silent.

**It did not always, and the reason it changed is worth keeping.** Upstream Rumoca ignores
`.claude/` wholesale, so this file was per machine and this section used to be a recipe for
recreating it by hand. Doug reported the allowlist's absence as real friction while running labs:
*"the high latency of your answers… seems to be caused by you asking for my approval to perform
tasks."* Then the context hook landed, and a per-machine hook fails **silently** — he captures a
lab passage on the other machine, asks *"what is this?"*, and Claude answers confidently about the
wrong subject with nothing on screen to say the channel is dead. That decided it.

**The one gotcha, if this ever needs re-doing:** the ignore rule must be `.claude/*`, not
`.claude/`. git does not descend into an excluded *directory*, so `!.claude/settings.json`
underneath the trailing-slash form never fires. `git check-ignore -v .claude/settings.json` is how
to tell the two apart.

**`settings.local.json` stays ignored**, which is the split it exists for: anything genuinely
machine-specific goes there.

`cargo run -p hrw --example check_machine` verifies both the allowlist and the hook, and fails if
the file is present but the hook has been removed.

The committed file, for reference — at the **repository root**:

```json
{
  "permissions": {
    "allow": [
      "Bash(cargo test -p hrw --lib *)",
      "Bash(cargo clippy -p hrw --all-targets)",
      "Bash(rustfmt --edition 2024 --check *)",
      "Bash(cargo fmt -p hrw -- --check)",
      "Bash(cargo fmt --all -- --check)"
    ]
  }
}
```

**Why only these five.** Everything else Claude runs often is either already auto-allowed by
Claude Code (`grep`, `sed -n`, `cat`, `echo`, `git status`, `git diff`) or genuinely mutating and
*should* keep asking — `git push`, `git commit`, and `cargo run --example gen_*`, which rewrites
`architecture.md`, field help and traces.

**The two `--check` forms are read-only** and pair with the rule that every `crates/rumoca-*` edit
runs `fmt` as well as `clippy` (`CLAUDE.md`). The bare `cargo fmt -p hrw` that *rewrites* files is
deliberately not here.

**THIS BLOCK DRIFTED FROM THE LIVE FILE WITHIN TWO DAYS, AND NOTHING COULD NOTICE.** The two `fmt`
entries were added on 2026-08-16 and this section still listed three on 2026-08-17 — found only
because Doug asked, before travelling, whether everything needed to resume on another machine had
been pushed. **A durable record of an uncommittable file is itself uncheckable**: no test can
compare a block of JSON in a document against a gitignored file, and the whole reason this section
exists is that the file cannot be tracked. So the discipline has to be manual and it belongs here:
**after editing `.claude/settings.json`, paste it into this block in the same act.** The failure is
silent and its cost is paid on a different machine, weeks later, by the person who cannot see the
prompts.

**The one judgement call, recorded so it can be revisited rather than rediscovered:** `cargo test`
executes code, and the general rule is not to allowlist patterns permitting arbitrary execution. It
is scoped to `-p hrw --lib` — this crate's own library tests, which are built and run constantly
anyway — because it was **40 of 418 observed calls**, the single largest source of prompts. Narrow
it or drop it if that trade stops being worth it.

## 9. Launch

Open **the repository root** as the VS Code folder (not `hrw/`), and launch **"Debug HRW (GPUI
window)"** from the launch-configuration dropdown.

> **Launch from the dropdown, not from rust-analyzer's "Debug" CodeLens.** The CodeLens builds
> its own configuration and ignores `launch.json`, so it would build in the wrong folder, with
> Rumoca's nightly rather than `hrw/gpui`'s stable toolchain.

The entry sets `RUST_BACKTRACE=1`; panic output goes to the debuggee's stderr — the
**integrated terminal**, not the Debug Console.

*The egui window's entries also set `WGPU_BACKEND=gl` (a D3D12 device did not survive live
trace's long pauses: exit code 101 and an `egui-wgpu` staging-buffer panic), `_NO_DEBUG_HEAP=1`
(the CRT's debug heap made sessions ~100x slower under a debugger) and the stepping aliases.
The GPUI entry sets none of them; whether Windows needs any again is unknown until the GPUI
window is run there.*

Note these files are force-added: the repo root's `.gitignore` excludes `.vscode/`, so new
files there need `git add -f` to be tracked.

## Switching machines

**The routine: `git pull` (on `hrw-rebase-0.11.1`), then `cargo run -p hrw --example check_machine`.**
**After a rebase the branch name changes, and a pull does not follow it:** a clone still on
an old branch (such as `hrw-rebase-0.11.0`, deleted on GitHub 2026-12-23) needs `git fetch --prune`,
`git checkout hrw-rebase-0.11.1` and `git branch -D <old branch>` once, before the routine applies. *(Added 2026-11-28.)*
The checker verifies what a pull does not bring — the context hook's settings, a locked binary,
the parsed-MSL cache, sleep settings — and session state travels in `CLAUDE.md`'s handoff box.

Two things it cannot carry, both deliberately outside the repository:

- **The MSL** (`hrw/vendor/`, gitignored) — step 3.
- **Claude's memory** (`%USERPROFILE%\.claude\projects\<path-key>\memory\`) is per machine and
  personal, so it never goes in this public repository. A session on the other machine works
  from the repository alone unless the folder is copied across by hand.

## On Linux — Fedora Workstation, first done 2026-11-26

**HRW builds and runs on the Dell XPS** (Fedora 45 Workstation, Wayland). The window is
responsive, which WSL2 never was — the reason HRW moved to Windows-only builds in the first
place. *(A Linux section drafted on 2026-11-16 from reading the code was withdrawn the same day;
this one is what actually happened.)*

1. **Rust:** rustup into the home directory, no sudo:
   `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`, then a new shell.
   The pinned nightly installs on first build. For rust-analyzer, as on Windows:
   `rustup component add rust-src --toolchain stable`.
2. **No extra system packages were needed.** The stock Workstation install already had `gcc`,
   `pkg-config`, `openssl-devel` and `libX11-devel`; the first `cargo build -p hrw` succeeded
   (about 10 minutes from cold).
3. **The MSL**, from the release rather than another machine:
   `gh release download v4.1.0 -R modelica/ModelicaStandardLibrary -p 'ModelicaStandardLibrary_v4.1.0.zip'`
   — its top level is already step 3's layout, so unzip it as `hrw/vendor/msl/`.
4. **The bridge extension:** step 7's `npm` commands unchanged, then a symlink instead of the
   junction:
   `ln -sfn "$PWD" ~/.vscode/extensions/dougdew64.hrw-debugger-bridge-0.1.0`.

5. **The window and debugging:** `cargo run -- <Model.mo>` from `hrw/gpui` (step 5), and the
   **CodeLLDB** config *"Debug HRW (GPUI window)"* (step 9). Stepping a replay under it works
   on Linux: [`running-things.md`](running-things.md), *Stepping a replay in the GPUI window, on
   Linux*. `hrw/gpui` builds for Wayland only; its `Cargo.toml` says what X11 would need. Two
   traps found on the first launch (2026-11-26, the egui window's entry):
   - **Start VS Code from a shell that has `~/.cargo/bin` on `PATH`.** A VS Code opened before
     rustup was installed keeps its old environment through *Reload Window*; quit it entirely.
   - **A workspace-wide build enables `input-gamepad`**, whose `libudev-sys` fails without
     libudev headers (`systemd-devel`), which is why the egui entry built with `-p hrw`. The GPUI
     entry builds `hrw-gpui` in its own workspace.

**Not yet done on Linux:** `scripts/oracle.wls`, which needs a Wolfram kernel — the plan is to
reach the Windows machine's, [`remote-wolfram.md`](remote-wolfram.md).

**The full gate is green on Linux** (1073 tests, 2026-11-26). The first run found one test
defect, not a Linux one: `worker::tests::no_committed_trace_mentions_the_workspace_root` looked
only for *this* machine's root, while the committed traces quote the machine that generated them.
It now also recognises any machine's root by shape (`names_a_workspace_root`).


## Using it

1. Launch *Debug HRW (GPUI window)*, load a model, and open a stage tab with a replay
   (a ▶ view).
2. Click the replay's **Debug**.
3. Execution stops at the anchor with `frame_index = 18446744073709551615` (`usize::MAX`) —
   the startup gate, before any algorithm work.
4. **Continue (F5)** advances one algorithm step per press, and the view follows.

On Linux, two things look like failures and are not:
[`running-things.md`](running-things.md), *Stepping a replay in the GPUI window, on Linux*.
*(The egui window's CodeLLDB entry had `ns` / `si` / `so` aliases for stepping all threads
through Rumoca's code; the GPUI entry has none, so F10/F11 step one thread.)*

## If something goes wrong

| Symptom | Cause |
|---------|-------|
| Debug button does nothing; "HRW Bridge" channel silent | Extension not built or not installed (step 7) |
| Breakpoint lands in an unrelated crate during startup | The anchor has been folded onto another empty function — see precaution 1, below. Do not simplify `live_trace_breakpoint`. |
| Locals show `<optimized out>` | The crate under study needs `opt-level = 0` in the workspace `Cargo.toml` |
| Visuals freeze, HRW exits with code 101 | In the egui window this was GPU device loss, cured by `WGPU_BACKEND=gl`. Not yet seen with the GPUI window. |
| Test models fail to compile | MSL not staged (step 3) |
| Tests fail intermittently, or hang | Missing `--test-threads=1` |
| A feature behaves as it did *before* a change you know landed | **The running HRW is holding its executable, so the last build never relinked.** See below. |

### `Access is denied. (os error 5)` — a stale binary that looks current

**Windows locks a running executable.** With HRW open, a build compiles everything, fails at
the *link* step with `Access is denied. (os error 5)`, and leaves the **previous executable in
place**. The library and the whole test suite still build, so `cargo test` passes against code
the running app does not contain. *(Met with the egui window's `hrw.exe`; the GPUI window's is
`hrw/gpui/target/debug/hrw-gpui.exe`, which should behave the same.)*

**This is the trap:** the failure is one line at the end of a long build, and everything else
about the run looks healthy.

It cost a troubleshooting cycle on 2026-08-03 — a lab-link click that "did nothing" and could
not be reproduced by three headless tests. Restarting HRW resolved it, and the bug was never
found in the code, which is the signature of this rather than of a defect.

**So when a symptom does not match the source, check the binary before reading the code:**

```powershell
Get-Item hrw/gpui/target/debug/hrw-gpui.exe | Select-Object LastWriteTime   # older than your edit?
Get-Process hrw-gpui | Select-Object Id, StartTime                          # started before that build?
```

Close HRW, rebuild, confirm the timestamp moved, and only then start diagnosing.

## Before a long run: stop rust-analyzer

Command Palette → **"rust-analyzer: Stop server"**. It holds ~5.7 GB here, and this workspace
is near its worst case: 173k lines of our own code against **989 dependency packages and
642 MB of third-party source**. **Do not kill the process** — VS Code treats that as a crash
and restarts it within seconds. See [`long-runs.md`](long-runs.md).

## Live trace debugging — why each precaution exists

*(Moved here from `architecture.md` on 2026-12-23, when that file became a map.)*

Live trace is the only one of the three animation tiers (recorded snapshot →
recorded replay → live trace) that runs the *real* algorithm under the *real*
debugger. That makes it uniquely sensitive to the toolchain: it depends on the
compiled binary, the linker, the debug adapter, the GPU backend, and the build
profile all cooperating. Most of that is invisible from the source, so it is
written down here.

Everything below was diagnosed on 2026-07-27 while porting from WSL2 to native
Windows, **with the egui window** (deleted 2026-12-11). The GPUI window has not yet
been run on Windows, so precautions 3 and 4 (the GPU backend, the debug adapter) are that window's
record, not a known fact about GPUI; precautions 1, 2 and 5 are about the build and Rumoca
and still hold. The setup lives in `.vscode/launch.json` and the workspace
`Cargo.toml`; the numbered steps above are the step-by-step version for a fresh clone.

### Precaution 1. The anchor must never compile to an empty body

This is the subtle one, and it silently breaks everything downstream.

`live_trace_breakpoint` originally stored to a static and did nothing else:

```rust
static LAST_FRAME_INDEX: AtomicUsize = AtomicUsize::new(0);

#[inline(never)]
pub fn live_trace_breakpoint(frame_index: usize) {
    LAST_FRAME_INDEX.store(frame_index, Ordering::Relaxed);
}
```

Nothing ever *read* `LAST_FRAME_INDEX`. A write-only static is dead state, so at
`opt-level = 1` LLVM is free to dead-store-eliminate the store. With its only
statement gone, the function becomes a bare `ret` — and the MSVC linker's
identical COMDAT folding (`/OPT:ICF`, on by default) merges byte-identical
functions, collapsing the anchor onto *every other empty function in the
binary*, including eframe's `raw_input_hook`.

`#[inline(never)]` does not prevent this. It keeps the *function* from being
inlined; it says nothing about whether the *body* survives.

The consequences were baffling until the mechanism was understood. A breakpoint
on the anchor resolved to a shared address reached from eframe's per-frame
render loop, so the debugger paused during startup, in an unrelated crate,
reporting "Paused on breakpoint" — which was literally true. `image lookup` gave
the diagnosis outright:

```
(before) 0x1400027a0  <hashbrown::raw::RawTableInner>::drop_elements::<…>  at epi.rs:273
(after)  0x141441380  rumoca_phase_structural::live_trace::live_trace_breakpoint  at live_trace.rs:152
```

Three unrelated symbols sharing one address is exactly what folding produces.
Note also that breakpoints in the `hrw` package itself always worked — those are
substantial functions with nothing to fold into — which is why the fault looked
like a path-resolution bug in path-dependency crates for some time.

The fix is two independent defenses, both in `live_trace.rs`:

```rust
pub fn last_frame_index() -> usize { LAST_FRAME_INDEX.load(Ordering::Acquire) }

#[inline(never)]
pub fn live_trace_breakpoint(frame_index: usize) {
    LAST_FRAME_INDEX.store(frame_index, Ordering::Release);
    std::hint::black_box(LAST_FRAME_INDEX.load(Ordering::Acquire));
}
```

`last_frame_index` gives the store a genuine consumer, so it is no longer dead;
`black_box` makes the round-trip opaque, so it cannot be reasoned away even in
principle. `breakpoint_anchor_store_is_observable` guards the property. **Do not
"simplify" this function** — an empty body reintroduces the bug, and the failure
presents as a breakpoint in someone else's crate rather than as anything
recognizable.

### Precaution 2. Optimization level

The workspace sets `[profile.dev] opt-level = 1` (upstream Rumoca's choice,
for parser throughput), which applies to every crate. At that level LLVM drops
line-table entries and reports locals as `<optimized out>` — so even once a
breakpoint binds, `frame_index` is unreadable and stepping teaches nothing.

`[profile.dev.package.<crate>] opt-level = 0` overrides it per crate. Note this
*lowers* opt-level for debuggability, opposite in purpose to the four overrides
above it, which *raise* it for speed. Two crates carry it today:
`rumoca-phase-structural` (the live-trace anchor) and `rumoca-phase-dae` (DAE
construction — `pre()` lowering, when-equation lowering, event structure).

**Extend this to any crate the moment you first try to set a breakpoint in it**,
not after losing time to the failure — because the failure is quiet. A
breakpoint on a line with no line-table entry still **binds**, so VS Code shows
an ordinary verified breakpoint that simply never fires. Nothing on screen
distinguishes it from a line that was never executed, which sends you looking
for the wrong bug: whether the code runs, whether the session is attached,
whether the call path is what you thought. `rumoca-phase-dae` was added
2026-07-28 after exactly that detour, tracing where `__pre__.overSpeed` is
created.

### Precaution 3. The GPU backend and long pauses

A debugger freezes **every** thread, including the UI thread, and live
trace pauses are long by design — the whole point is to sit and study. A D3D12
device does not reliably survive that. On resume the next paint fails and
egui-wgpu panics on the main thread, killing HRW with exit code 101:

```
egui-wgpu-0.35.0/src/renderer.rs:981
Failed to create staging buffer for index data.
Index count: 8508. Required index buffer size: 34032.
Actual size 480024 and capacity: 480024 (bytes)
```

The reported buffer is ~14x larger than required, so this is device loss, not a
sizing bug. Because the panic is on the main thread, the process exits rather
than losing a worker — which is why the symptom was "visuals froze, then HRW
died", not a stack trace in HRW code.

The egui window's launch configs set `WGPU_BACKEND=gl`, which resolved it, and only
under the debugger, so a normal run kept the faster default backend. The GPUI entry,
*Debug HRW (GPUI window)*, does not set it. Launch from the launch-configuration
dropdown either way: rust-analyzer's "Debug" CodeLens builds its own configuration
and ignores `launch.json`.

Panic output goes to the debuggee's stderr, which under CodeLLDB is the
integrated terminal, **not** the Debug Console. Looking in the wrong pane makes
these crashes appear silent.

### Precaution 4. All-threads stepping — and which adapter to use

VS Code's F10/F11 step the *selected thread*. That is wrong for live trace: the
visuals are painted by the UI thread, so stepping only the algorithm thread
leaves the animation stale and live trace degrades into replay with extra steps.
The render window is the `sleep(frame_delay)` in `LiveTrace::push` — Continue
(F5) crosses it with every thread running, which is why Continue updates the
animation.

**All-threads stepping is an adapter default, not a capability difference.**
This was assumed for a long time to be LLDB-specific, because the LLDB config
needs explicit aliases to get it. It is the reverse: **LLDB defaults to stepping
one thread and needs to be told otherwise; the Visual Studio debugger runs all
threads on a step already.**

| Adapter | Config | All-threads stepping |
|---------|--------|----------------------|
| cppvsdbg | *Debug HRW Observatory (cppvsdbg)* — the egui window's, deleted | Default — plain **F10 / F11** |
| lldb (CodeLLDB) | *Debug HRW Observatory* — the egui window's, deleted | Needs `ns` / `si` / `so` in the Debug Console |
| lldb (CodeLLDB) | ***Debug HRW (GPUI window)*** — the only HRW window entry today | Defines no aliases; Continue (F5) steps a replay |

The LLDB aliases the egui entry defined:

| Alias | Command |
|-------|---------|
| `ns`  | `thread step-over -m all-threads` |
| `si`  | `thread step-in -m all-threads` |
| `so`  | `thread step-out -m all-threads` |

(LLDB also offers `while-stepping`, which runs other threads only during
single-stepping portions; `all-threads` is the mode that gives the UI thread
real wall-clock time.)

**Verified 2026-07-28 under cppvsdbg**, end to end: breakpoints in
`crates/rumoca-phase-dae` bound and fired, and live-trace stepping of index
reduction advanced the animation with plain F10 — no aliases involved. Doug used
cppvsdbg from then until the egui window was deleted.

**A standing caution about the CodeLLDB finding.** `launch.json` records that
CodeLLDB mis-binds breakpoints in path-dep `crates/rumoca-*`, pointing them at
unrelated addresses. That note predates the discovery of Rumoca's compile cache
(precaution 5), which produces a *very* similar symptom — a phase breakpoint that never
fires — and which accounted for every case investigated on 2026-07-28. The
CodeLLDB finding has **not been re-tested since**, so treat it as unverified
rather than settled. If you go back to CodeLLDB, retest it on a model the
process has not yet compiled before concluding anything about the adapter.

### Precaution 5. Rumoca's compile cache — why a phase breakpoint fires only once

`CompiledSourceRoot` holds `compile_cache: Mutex<IndexMap<String, PhaseResult>>`,
keyed by model name. `Session::compile_model_strict_reachable_with_recovery`
consults it, so **the second and later compiles of the same model return a
cached result and the phases never run**.

HRW does remove and re-add the document before each compile (`worker.rs`, "so
the session treats it as new"), which defeats *document* caching — but not this
one.

The failure is deeply confusing because it is **selective**. Breakpoints in
`rumoca-phase-structural` keep firing on every reselect, because HRW calls
`build_structural_report` **itself**, on the returned DAE, outside the cached
call. So one phase crate stops and another does not, with identical build flags
— which reads exactly like a debug-info or adapter defect and sends you to precaution 1
and precaution 2. It cost four rounds of misdiagnosis on 2026-07-28, including a wrongly
blamed `opt-level` and a wrongly blamed PDB reader.

**How to tell in one step:** load a model this process has **not** compiled yet.
A first-ever compile cannot be a cache hit, so the phase breakpoints fire. If
they do, nothing is wrong with the debugger.

**HRW now uses `compile_model_strict_reachable_uncached_with_recovery`** at both
production call sites (`WorkerState::compile` and `simulate`), so the phases run
on every model load and a breakpoint in any of them fires every time.

Measured before switching, one session with the MSL already loaded — the case a
reselect actually hits:

| | first compile | cached | uncached |
|---|---|---|---|
| MotorWithBrake | 1.12 s | 302 ms | 297 ms |
| BouncingBall | 958 ms | 271 ms | 261 ms |

**The cache was saving nothing measurable.** It skipped DAE construction — the
part worth watching — while resolve and MSL reachability, which dominate the
time, ran regardless. So the old behaviour paid for a compile and withheld the
observable part of it. The table came from `examples/compile_timing.rs`, deleted 2026-12-23 and in
git history.

### Precaution 7. Failure signatures

| Symptom | Cause |
|---------|-------|
| Pause in an unrelated crate during startup, "Paused on breakpoint" | Anchor folded onto another empty function (precaution 1) |
| Breakpoint never verifies; no gutter dot while the session is live | Same — the adapter cannot bind it meaningfully |
| Locals show `<optimized out>` | `opt-level` above 0 for the crate (precaution 2) |
| Breakpoint looks verified but never fires, and the code definitely runs | Line-table entry dropped at `opt-level` above 0 — add the crate to precaution 2 |
| Breakpoint in a *compiler phase* never fires, but one in `rumoca-phase-structural` does | Rumoca's **compile cache** (precaution 5) — the phase only runs on the first compile of that model per process |
| Breakpoint in HRW's own code will not bind at all | Fixed 2026-07-28 — `hrw` now has an `opt-level = 0` override (precaution 2) |
| Visuals freeze, then exit code 101, nothing in the Debug Console | In the egui window: GPU device loss after a long pause (precaution 3); look in the terminal |
| First Debug click misses, second works | Cold line-table resolution — fixed by the pre-warm |
| Stepping works but the animation does not advance | Single-thread stepping (precaution 4): F10/F11 under CodeLLDB step one thread; use Continue (F5) |
