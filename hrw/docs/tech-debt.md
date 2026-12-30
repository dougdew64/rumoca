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
| 12-23 | `gen_trace` only ever wrote, so three non-simulating test models kept a `simulation.json` from 2026-11-02 that their manifests said did not exist | a review agent, reading traces during the 0.11.1 claim check | now removes what its run did not produce; `committed_trace_files_match_their_manifests` holds it |
| 12-23 | the guide's Drivetrain walk said `R.v` is DAE variable 8 and instance 18 after 0.11.1 renumbered both; the guide's check passed, because it resolves a stop's path and not its prose | a review agent, during the 0.11.1 claim check | fixed |
| 12-23 | `StabilizedPendulum`'s constraint residual written as 1.3e-06 on 0.11.0 for trace values that give 1.98e-06 | a review agent | fixed in `purpose.md` and `index-reduction.md` |
| 12-23 | `survey_msl --help` is not an option: the tool ignored it, began an unguarded full survey in-process and overwrote the committed `msl-survey.csv` | Claude, at once (the file's time) | stopped, and re-merged from the run's parts; item 11 |
| 12-25 | the solver diagnostics label each step with "BDF order k", but the value is diffsol's order after the step, which on a step where the order changes is the next step's: each rise is drawn one step early | the headless Claude writing FirstOrder's run walk; Claude confirmed it in diffsol's `bdf.rs` | fixed in Rumoca (`1af2d3f03`, upstream-issues S1) |
| 12-27 | an input event was never reported, so a co-simulation whose input reaches a `when` clause would have been summarised as entering Event Mode "at no time"; the open item that said so rested on "HRW writes no inputs", which co-simulation made false | Claude, re-reading the open items in the sweep | fixed in Rumoca: `correlate_input_write` reports it; `an_input_event_is_reported_to_the_step_observer` |
| 12-27 | a co-simulation walk stayed checked against its kept run after a new co-simulation replaced it on screen | a review agent | fixed: the walk closes and says why |
| 12-27 | a scenario's report with no co-simulation drew its Simulation tab as failed | a review agent | fixed: `mark_not_run` |
| 12-27 | a co-simulation started after the scenario or its model was edited prepared the files as they were then, not as the stage tabs showed them | a review agent | fixed: refused until reloaded |
| 12-27 | a kept run was attributed to whichever scenario was open, its report reading the scenario's text from disk at export; the Pacing control and settings line did not say which pacing the run on screen used; the Model chooser turned a scenario into a plain model | a review agent | fixed: the run keeps its scenario's name and text, a mismatched name is refused, the settings line names the pacing, no chooser for a scenario |
| 12-27 | an embedded lockstep run without a transport spun a CPU core while it waited (the viewer channel's sender was dropped, so the wait returned at once); and the loop said "quit requested" for the host's stop | a review agent | fixed in Rumoca; measured 1.49 s CPU in a 1.50 s wait before, none after |
| 12-30 | a node pointed at from another file of the compile unit, or from a library, was sent to Claude with the opened file's text at the other file's offsets, marked found | a review agent; Claude confirmed it | since Rumoca 0.10.0, when a location stopped naming its file. Now looked up by its source id, and refused when the text has changed |
| 12-30 | the solver diagnostics said a model with no continuous states was solved "at BDF order 1 to 1" | a review agent | fixed in Rumoca: nothing is reported when nothing is integrated |
| 12-30 | a scenario whose model did not prepare left the window on "Compiling…" for good | a review agent | the refusal named the scenario, the window waited for the model's file |
| 12-30 | after a panic in the worker the status line named libraries the new session did not have | a review agent | loaded again; `a_panic_does_not_lose_the_libraries` |
| 12-30 | a co-simulation walk of one model could put its run on another model's Simulation tab | a review agent | every scenario has the same file name; now refused by the walk's model first |
| 12-30 | the prompt hook dated a pointed-at curve by an older gesture | a review agent | the test checked one direction only; now both |
| 12-30 | a draft edited while its review ran was deleted at publishing | a review agent | kept as a draft |
| 12-30 | a co-simulation's logarithmic plot lost its "logarithmic" heading as passes arrived | a review agent | `a_scenario_is_co_simulated_with_a_growing_plot` |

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

### Found by the 0.11.1 rebase, 2026-12-23

| # | item | evidence | size |
|---|---|---|---|
| 8 | **Two 0.11.1 event behaviours HRW does not show separately:** the ME session's second right-limit pass inside one event when a sample tick coincides (upstream `20d68e715`), and a step that skips its indicator scan (`d9a39b8d0`). Nothing shown is false; the events views just do not distinguish them. | `crates/rumoca-solver/src/fmi_me/session*` | medium |
| 13 | **Under input derivatives a preparation can be discarded, and HRW may show it.** State selection's `prepare_with_input_derivatives` (new in 0.11.1) can prepare once, then trim the system and prepare again; the structural trace then holds two `FormalChart::Primary` charts and only the second is integrated. The crate docs now say so (step 11, 2026-12-23), and the solve trace marks the switch with `InputDerivativesTrimmed`, but the structural trace carries no marker of its own, and HRW's Structural and Index reduction tabs have not been checked to pick the integrated one. No test model takes this route today. | `rumoca-phase-solve::state_selection`, `preparation_trace.rs`, HRW's preparation reader | medium |
| 14 | **Solve lowering's three re-tears are not observed.** `retear_unproven_blocks`, `tear_merged_blocks` and `clipped_feedback::reduce` all tear with the unit observer, so a block solve lowering re-tore, merged or solved explicitly has no trace; HRW's run-tearing note says it cannot tell them apart. The crate docs for `TearingStep::Complete`/`PlanSelected` now say the plan is the structural phase's. A phase-solve trace event per changed block is the fix, and an upstream PR candidate. | `rumoca-phase-solve::proven_tearing`, `lower/clipped_feedback.rs` | medium |
| 16 | **`purpose_note_hrw_links_are_valid` has nothing to check**: no purpose page holds an `hrw://` link. (A walk's prose links are checked, by `walk_marks`.) | `links/tests.rs` | small |

### Found by the 2026-12-27 sweep, after co-simulation

| # | item | evidence | size |
|---|---|---|---|
| 18 | **A co-simulation of tens of thousands of passes still pauses the window at each drawing**, which rebuilds everything: 0.6 s at 6,000 passes and 3.5 s at 36,000 in an unoptimised build, before the plots. Since 2026-12-30 drawings are spaced to about a fifth of the window's time and the walk's key is worked out once per run. Adding only the new passes would remove the pause. | `cosim::simulation_json`, `plots.rs` `grow` | medium |
| 19 | **`LoopHost { terminal: false }` still writes to stderr** (*Inputs*, *Pacing*, *Ready*, *Mode: standalone*, the stop message): an embedding host gets output it did not ask for. Upstreamability, not accuracy. | `scheduled_sim/mod.rs`, `executor.rs` | small |
| 20 | **In Rumoca's multirate scheduler a pass's `received` and `steps` are attributed by when the pass is observed**: steps of the frame's remaining advance land in the next pass. The tank's packet-paced lockstep is not affected; the inputs were fixed in the sweep (a pass reports those in effect). | `executor.rs` `run_scheduled_lockstep_frame` | small |
| 21 | **A scenario's extra source roots are not used by HRW's compile** (`ScheduledSimArgs::source_roots`): stages 1–6 come from HRW's compile with the window's libraries. Inferred, not reproduced; no scenario here names roots. | `worker::compile_scenario` | small |
| 22 | **A scenario with `[reset]` could send pass times backwards**, which `cosim::sim_data` and the Summary assume increase. Inferred; no scenario here resets. | `executor.rs` `handle_reset`, `cosim::sim_data` | small |
| 23 | **For upstream: the scheduled-sim commits mix the observation API with CLI behaviour changes** (keys and resets handled while lockstep waits, `cd7c66271`; scenario-relative schema and trace paths, `ed5f3c9ee`). Offer them as separate pull requests. | `upstream-issues.md` | Doug |
| 24 | **The window tests keep about 6 GB** (measured 2026-12-30): one at a time, the program grows from 1 to 6 GB over its 125 tests and does not give it back, with the allocator told to return freed memory too. Uncapped, it twice ran the machine out of memory. Run it in a `systemd-run` scope with a cap (`docs/long-runs.md`). Not known: what holds the memory; the largest growth came during `every_replay_draws_every_step` and the tests that open library models. | `gpui/tests/window.rs` | medium |

