# Tech Debt — HRW Observatory

**Purpose:** when a tech-debt sweep fires, what it prioritises, and the debt still open.
**Status:** authority for the sweep triggers and the priority order; record for the open items.
**Read when:** at a phase boundary, after a rebase or a run of heavy change, or after noticing that
a defect was caught by Doug rather than by the toolchain.

*(Cut from 5,172 lines to this on 2026-12-23. Everything removed was closed, obsolete — about the
egui window, the labs or the HRW Answer, all gone — or the history of past sweeps and ledgers. It
is in git history; `git log -p -- hrw/docs/tech-debt.md` finds any of it. A comment elsewhere that
cites a dated section of this file, such as "the 11-07 open item 3", names that history.)*

**A closed item leaves this file.** A debt file is for what has not been paid; a list of ticked
boxes reads like outstanding work and hides the items that are. Record the fix in the commit, and
in `DECISIONS.md` if the choice was nontrivial.

---

## The triggers

### First: each phase boundary, scoped to what the next phase touches

Adopted 2026-07-29, replacing a weekly calendar scan. Doug, on the change: *"my original tech debt
schedule is a prime example of old fashioned software development mentality where teams have to
agree upon weekly schedules and other such stuff which absolutely do not matter for this project.
We are entirely agile."*

### Scheduled and comprehensive, to cover our blind spots (2026-08-19)

**Doug:** *"it's possible and perhaps likely that both of us has blind spots and is not
recognizing that we are building new code atop defective code… we are going to protect the code
from our blindness by also performing scheduled comprehensive tech debt sweeps."*

**This is not the weekly scan rejected in July.** That was refused on ceremony grounds; this is
different in kind. **A forward-looking sweep is structurally incapable of finding what neither of
us anticipates**, because its scope is drawn from what we expect to touch.

**During a comprehensive sweep, general software-engineering principle is admissible grounds** —
including refactoring for size, which the targeted triggers refuse. **With one guard, because the
failure mode of a scheduled sweep is churn that looks like progress: no extraction lands without a
test that could not have been written before it.** A refactor that enables no test needs a
justification other than the principle.

**Why it matters more than tidiness — FIXABILITY DECAY.** The cost of a deferred fix scales with
**how much has come to depend on the broken behaviour**, and a blind spot is precisely where
dependants accumulate unobserved. **So the expensive defect is not the severe one, it is the early
one**: severity is fixed at discovery, while dependants keep accruing.

**Doug extended it on 2026-09-24** from scheduled sweeps to **opportunistic hunting during ordinary
work**: *"it is good for this project when you invest extra time and effort in identifying and
fixing defects."*

### Code that costs mistakes: ask "who caught it?" (2026-08-01)

Doug: *"We did not add to our tech debt log an item for asking ourselves whether our current code
is causing too many mistakes or is reducing our feature velocity."* The first trigger looks
**forward**; this one looks **backward**, at what has actually been costing us.

**"Too many mistakes" is not measurable and would become a vibe.** The observable version is:

> **Did the toolchain catch this defect, or did a human?**

If `cargo`, `clippy` or a test caught it, the environment is doing its job and there is nothing to
sweep. If **Doug** caught it — a missing line, a frozen number, a claim that did not match the data
— then the code lives somewhere nothing checks, and *that* is the debt. Every silent defect of
2026-08-01 was at or inside a **language boundary** (a PowerShell argument, a Python escape, HRW's
own output capture), none in tested Rust.

**The property is verifiability, not Rust.** A Rust program with no tests is no better than a shell
script. So the sweep question is *"can the toolchain check this?"*, and converting to Rust is only
one answer; often cheaper: add a test, add a non-vacuity guard, or make the thing fail loudly.
**Unless being editable mid-run is why it exists** — `scripts/measure-fidelity.ps1` stays in
PowerShell because it must be fixable while a sweep holds the binary — and say which.

**It fires when all three hold, not any one:** the code is re-run repeatedly; it can fail silently;
and it has already produced a defect only a human caught.

### After a rebase, or any run of heavy change (2026-11-07)

Doug: *"Now is a good time for a comprehensive tech debt sweep because you have just completed two
rebases and several feature changes. Some tech debt sweeps are not forward-looking."* This one asks
**what the last stretch of change left behind**: port residue, removed features still described in
prose, renames that missed a spelling, workarounds whose reason is gone. **Scope it to the diff of
the stretch, not the tree.** [`updating-rumoca.md`](updating-rumoca.md) step 11 proposes one at the
end of every rebase.

### The rules, whichever trigger fired

- **Measure, never re-estimate.** Logged sizes and counts drift within days; estimates would have
  missed every growth and every item resolved by unrelated work.
- **Three outcomes are all legitimate:** *fixed*; *closed as obsolete*; or *deferred into the phase
  that will rewrite it*, when sweeping would mean designing an abstraction before its requirements
  exist.
- **Skip what the next phase will rewrite.**
- **Owed sweeps ride along** *(Doug, 2026-08-31)*: a small `src/` fix that would cost a full gate
  of its own is done the next time other work goes into `src/`. Do them when you are already
  there; do not schedule one.

---

## Priority order — read this before choosing what to fix

Set 2026-07-29, when Doug named the real operating constraint: **his education has deadlines.**

> Try to imagine me as a Purdue robotics student who is under time pressure to complete an
> assignment, is having a difficulty understanding a concept, needs to get an answer from you, but
> cannot get that answer because we procrastinated implementing a bug fix that would require hours
> to implement.

**So fixes here are PRE-EMPTIVE.** "High priority" means "first in the next sweep", which still
leaves the gap open when the deadline lands. **Fix while there is slack.** Feature experimentation
stays cheap; unavailability does not.

0. **Anything that shows Doug something FALSE** *(2026-08-04, outranks everything)*. A fabricated
   pane, a log line describing work that did not happen, a view derived by HRW and presented as the
   compiler's. **A gap is recoverable and a fiction is not**: a gap sends Doug to ask, a fiction
   sends him away satisfied and wrong. *"In order for me to learn about Rumoca, HRW must accurately
   represent Rumoca"*; *"we will pause and fix code as often as necessary in order to deliver
   accuracy."* **This rank does not wait for a sweep or for slack.** See
   [`../CLAUDE.md`](../CLAUDE.md).
1. **Anything that forces Claude to guess instead of verify** — a phase not emitting its data, a
   broken bridge, a claim that cannot be checked. Recall is confidently wrong in exactly these
   places, and under deadline pressure Doug has no reason to doubt it.
2. **Anything that makes HRW unavailable** — crashes, hangs, failure to build.
3. **Ordinary debt** — the open items below.

---

## The "who caught it?" ledger

**Append one row per defect, as it is found**, and **read the ratio, not the rows**: if it moves
toward the toolchain, the checks are working; if Doug keeps finding several a day, they are
decorating a process that has not changed. A defect Claude introduced and caught in the same hour is
not the same as one that survived a week, which is why there are three columns. *(Rows from
2026-08-16 to 2026-11-08 are in git history.)*

| date | defect | caught by | note |
|---|---|---|---|
| 12-23 | `gen_trace` only ever wrote, so three non-simulating specimens kept a `simulation.json` from 2026-11-02 that their manifests said did not exist | a review agent, reading traces during the 0.11.1 claim check | now removes what its run did not produce; `committed_trace_files_match_their_manifests` holds it |
| 12-23 | the guide's Drivetrain walk said `R.v` is DAE variable 8 and instance 18 after 0.11.1 renumbered both; the guide's check passed, because it resolves a stop's path and not its prose | a review agent, during the 0.11.1 claim check | fixed |
| 12-23 | `StabilizedPendulum`'s constraint residual written as 1.3e-06 on 0.11.0 for trace values that give 1.98e-06 | a review agent | fixed in `purpose.md` and `index-reduction.md` |
| 12-23 | `survey_msl --help` is not an option: the tool ignored it, began an unguarded full survey in-process and overwrote the committed `msl-survey.csv` | Claude, at once (the file's time) | stopped, and re-merged from the run's parts; item 11 |

---

## Queued: refactoring `worker.rs`, with bug discovery as the goal — Doug, 2026-08-21

*(Moved here on 2026-12-23 from `app-split-plan.md` §3b, when that plan was deleted. The `app.rs`
split it planned went with the egui window on 2026-12-11; this section is the part still standing.)*

**Doug's standing order: resume with bug discovery as the stated goal, `app.rs` then
`worker.rs`.** `app.rs` is gone, so `worker.rs` is next. The `app.rs` arc's real return was
defects found, not lines moved: **eight** found by extracting, while 71 % of the lines it shed came
from one move that refactored nothing. This is trigger 3 (testability), not a line-count target.

- **Choose seams by where defects are likely, not by cheapness**: code never closely read, code
  that cannot currently be tested, and clusters of siblings where one member may differ.
- **Run column-read audits as a cheap parallel activity.** Four of the eight defects came from
  reading a list of siblings as a column and finding the odd member. It needs no extraction.
- **No extraction whose only justification is line count.** Each step names a test it buys
  (trigger 3) or a thing it stops a session from having to hold (trigger 2). The rule bars line
  count as a *justification*, not as a *mechanism*: moving 5,000 lines of tests out of a file a
  session cannot hold is trigger 2.
- **No extraction that just moves a `&mut self` method behind a new name**, and do not extract a
  paint path from its state leaving a signature with nine arguments.
- **Start from `architecture.md`'s generated map** rather than re-reading the file.
- **Charter Decision 12(a) binds**: `worker.rs`'s compile path is extracted *around*, never
  restructured.

---

## Open items

### Found by the 2026-12-23 sweep, before the 0.11.1 rebase

| # | item | evidence | size |
|---|---|---|---|
| 1 | **`condition_variables` joins on names, not on the visible projection's slots.** The plotted names come from `visible_projection().name(point)` and Rumoca exposes `slot(point)` too; a visible output reading a condition's slot under another name (an alias) would be left out of *Start here*'s "what the event conditions read". Plausible, not reproduced. | `variable_browser::condition_variables` | small |
| 2 | **The wheel means different things on the two surfaces.** The page's wheel zooms time only, with no lower limit; the window's plain wheel zooms both axes and Ctrl zooms time. Neither says so. | `report_plot.rs`, `plots.rs` `scroll_meaning` | small |
| 3 | **The retained runtime's key covers the model's own text, not its neighbours'.** A Run after editing `Rbmk.mo` without recompiling integrates the compile's preparation; the stage tabs agree with that run, the file on disk does not. | `worker::retained_key` | small |
| 4 | **The walk writer's `Edit(/{dir}/**)` permission rule does not fit a Windows path.** The window is not built on Windows yet. | `walk_writer::Pass::command` | small |
| 5 | **Test gaps left:** Open Recent's greyed "no longer there" entry; the selection menu's *Follow all N instances* clicked; the page script drawing `walks_left_out`. | `gpui/tests/window.rs`, `compile_report.rs` | small |
| 6 | **README, Doug's to edit:** `docs/README.md`'s `walk-writing.md` row names *File → Write a walk for this run*, which the walk chooser replaced. | `docs/README.md` | Doug |

### Found by the 0.11.1 rebase, 2026-12-23

| # | item | evidence | size |
|---|---|---|---|
| 7 | **`def_index_for`'s guard may now withhold correct labels.** It refuses to name a DefId from Resolve's index unless the numbering is known to agree; since 0.11.1 DefIds are derived from the declaration, so Resolve and the later stages agree. Lift it once a check across the specimens confirms the ids match. | `tree_facts::def_index_for` | small |
| 8 | **Two 0.11.1 event behaviours HRW does not show separately:** the ME session's second right-limit pass inside one event when a sample tick coincides (upstream `20d68e715`), and a step that skips its indicator scan (`d9a39b8d0`). Nothing shown is false; the events views just do not distinguish them. | `crates/rumoca-solver/src/fmi_me/session*` | medium |
| 9 | **Comments that call closed items open**, to fix on the next `src/` errand: `worker/tests.rs` (two places) calls "a stage's emitted JSON depends on what else the session holds" open, closed 2026-12-17; `lib.rs` and `examples/survey_msl.rs` call the MSL-libraries question open, answered 2026-11-08; `pointing.rs` calls `view.stage_view` an open defect, closed as moot; `worker/tests.rs` says `BouncingBall` is the only curated specimen with a history operator, untrue since `ThresholdCounter`; `pre_lowering_anim.rs` says its seam is recruited by an `unbuilt:` tag in this file, which went in the 2026-12-23 cut (the idea is `ideas.md` #96); `tree_facts.rs` cites "open items of 2026-12-23" for the DefId check, which is item 7 here. | grep the phrases | small |
| 10 | **`.vscode/settings.json`'s `lldb.verboseLogging` is kept on purpose** and was carried here as a "keep" note; move the reason into the settings file's own comment. | `.vscode/settings.json` | trivial |
| 11 | **`survey_msl` runs a full survey on any arguments it does not understand, and writes to the committed `docs/reports/msl-survey.csv` by default.** On Linux that is the unguarded in-process run `long-runs.md` forbids (a large model can take VS Code down), and a mistyped flag replaces the corpus file. It should refuse unknown arguments and require `--out` (or write nowhere committed unless told). `examples/measure_fidelity` and `fidelity_msl` may share the shape; check them. | `examples/survey_msl.rs` argument handling | small |
