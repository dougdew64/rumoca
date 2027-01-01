# Document index

**Purpose:** the map of every HRW document — what it is for, whether it is live, and the
moment that should send you to it.
**Status:** index. Update it whenever a document is added, retired, or changes status.
**Read when:** you are looking for something and do not know where it lives; or you are about
to add a document and should check whether one already covers it.

Every document states its own purpose, status and reading moment in a three-line header, and
this index is the sorted view of those.

## Two audiences — check this before writing

**Most documents here are written for Claude.** The exception is READMEs and their *further
reading*, which are written for **Doug and for Rumoca maintainers**, and whose test is
whether a reader can finish the job **without asking Claude** (`../DECISIONS.md`,
2026-08-01).

| Marked | Audience | Standard |
|---|---|---|
| 👤 | Doug and Rumoca maintainers | self-sufficient — a reader must never need Claude |
| — | Claude | raw, detailed, nothing summarised away |

**Being listed in this index does not make a document human-facing.** This page links to
nearly everything so Doug can audit what exists; the 👤 mark is what carries the promise. A
README must let its reader finish **without following any link into an unmarked document**.

**And a 👤 document states facts it does not own by *reference*, never by transcription** —
counts and outcomes point at the generated artifact rather than repeating its numbers, because
human-facing prose is exactly what rots here. `end_to_end_tour.md` died asserting a 7×7 matrix
on a tab showing 48 equations.

## Status vocabulary

| Status | Means |
|---|---|
| **authority** | a decision or constraint that binds future work. Consult before designing; do not re-litigate. |
| **procedure** | how to perform a specific operation. Follow it; do not re-derive it. |
| **reference** | how something works. Look up; do not read end to end. |
| **live plan** | current work in flight. **Delete when its work lands.** |
| **record** | append-only history. Rarely rewritten, occasionally consulted. |
| **historical** | superseded. Kept for reasoning only — **do not follow its plan.** |

---

## Read first

| Document | Purpose |
|---|---|
| [`../CLAUDE.md`](../CLAUDE.md) | The rules, the current sequence, and pointers. **The one file to read at session start.** |
| 👤 [`../README.md`](../README.md) | The project README — **the only document written for a human arriving cold**, including Doug on a new machine. |

## Authorities — consult before designing

| Document | Binds |
|---|---|
| 👤 [`CHARTER.md`](CHARTER.md) | Purpose, scope, method, and the binding decisions. The most binding document here. |
| [`fidelity-plan.md`](fidelity-plan.md) | What the checks F2–F7, F9 and F10 check, when they run, and the standing boundary against optimising HRW for test scope. |
| 👤 [`reports.md`](reports.md) | How the survey, fidelity and oracle reports compose. **Authority for the oracle's admissibility rule** (fidelity green before a mismatch counts). |
| [`visualizing-rumoca.md`](visualizing-rumoca.md) | **Lessons from building views and animations of Rumoca**, proved first on Flatten: the two kinds (a result, a process), why an animation needs captured steps, and what each build taught; and how a view differs from a code page. Read before building a view of any phase, or a code page. |
| [`metaphors.md`](metaphors.md) | **What a metaphor must do** in a film, walk, code page or view: the mapping, where it fails, what it rests on, and when to use one. |
| [`upstream-strategy.md`](upstream-strategy.md) | How engaging Rumoca's maintainers serves Doug's education, and the planning rules that follow. |
| [`vvuq-programme.md`](vvuq-programme.md) | **The destination.** Three study areas a senior VVUQ role needs and this project does not yet serve — uncertainty quantification, coverage assessment, safety-case argumentation — the five-stage plan that covers them, and the standards roster (ASME VVUQ/V&V 10/20/40, NASA-STD-7009, IEEE 1012; ISO 26262/21448/34502, IEEE 2846, ISO/TR 4804, UL 4600). Serves CHARTER §1 and Decision 17. |
| 👤 [`stack-map.md`](stack-map.md) | **The map of the stack:** the ideas HRW helps teach, from evidence down to hardware, and how they depend on one another, each with a permanent ID, what HRW does for each, and a grid of it all. Generated from [`stack-map.json`](stack-map.json). |
| [`learned.md`](learned.md) | **What Doug has demonstrated**, by the map's IDs, each entry with its evidence and added only when he agrees. Starts empty. |
| [`cosimulation-plan.md`](cosimulation-plan.md) | **Co-simulation in HRW, steps 1–5 and after:** opening a scenario, embedding Rumoca's scheduled loop, a live plot, the C++ controller's pacing and operator input, the solver's steps in each pass, and co-simulation walks and reports; the findings that shaped it (batch and scheduled runs share the compile, not the preparation; pacing does not affect preparation) and the Rumoca and HRW changes in order. Serves `ideas.md` #106. |
| 👤 [`controller-testing.md`](controller-testing.md) | **Doug's controller-testing goals:** C++ controllers tested against Rumoca simulations, through Rumoca's lockstep coupling in use today or through FMI — response, disturbance rejection, limits, timing, robustness to the model, regression, sensor faults — learned by hand with HRW; and where each plant and controller lives, which depends on what it is for. |
| [`diagnosing-models.md`](diagnosing-models.md) | **Phase two.** The four classes of model failure and the instrument each needs, across **two axes** — one model with somebody looking, and a V&V campaign with nobody looking. Why an oracle *agreeing* is the trap for a model that is simply wrong, and why at scale the binding constraint becomes the false-positive rate. **A draft taxonomy that does not yet prescribe a method**, being iterated with Doug until it does. |
| [`working-with-doug.md`](working-with-doug.md) | Who Doug is, how he learns, and the standing working agreements. **All of it lived only in Claude's memory until 2026-08-01**, and memory does not survive a clone. |
| [`identity-and-provenance.md`](identity-and-provenance.md) | No heuristic name-matching; identity vs membership; what provenance Rumoca preserves. **Cited by six source files.** |
| [`tech-debt.md`](tech-debt.md) | The sweep triggers, the priority order, the who-caught-it ledger, the queued `worker.rs` refactor, and the open items. |
| [`reading-budgets.txt`](reading-budgets.txt) | **THE one home for reading-path limits** — the character ceilings, the unit, the derivation, and what crossing one means. `tools/doc_report` reports against them (the failing test was retired 2026-11-08); nothing else states them. |
| [`unattended-run-log.md`](unattended-run-log.md) | **Record, not authority.** What each unattended night did, kept so a lens is not pointed twice at a region already established as clean. Split out of `unattended-runs.md` on 2026-08-31, when 57 % of that file was this log and Doug reported he could no longer understand the rules. |
| [`provenance.md`](provenance.md) | How Claude marks what it verified from what it inferred. |

## Procedures — how to do a specific thing

| Document | For |
|---|---|
| [`running-things.md`](running-things.md) | **Procedure, not rules.** Gate commands and what each suite protects, the notebook content check, long-run safety, and the diagnostic tells for a hung or slept run. Split out of `CLAUDE.md` on 2026-09-01 under charter Decision 11. |
| 👤 [`setup-windows.md`](setup-windows.md) | A fresh machine → running HRW → debugging Rumoca; Windows first, Linux (Fedora) at the end. Last verified on Windows with the egui window, deleted on 2026-12-11; the GPUI window is so far built and run on Linux only. |
| 👤 [`remote-wolfram.md`](remote-wolfram.md) | **Plan, untested:** using this machine's Wolfram / System Modeler from a session on another machine, via the MCP server over SSH. |
| 👤 [`long-runs.md`](long-runs.md) | The MSL survey and the fidelity sweep, including the retry pass. **Never run the sweep unbounded.** |
| 👤 [`updating-rumoca.md`](updating-rumoca.md) | Rebasing the `hrw` branch on upstream. |
| [`stage-narratives/parse.md`](stage-narratives/parse.md) | **Live plan, being iterated with Doug:** Parse's Summary sub-view as a statistics table and then a narrative filled from a template, each fact naming where it comes from. |
| [`walk-writing.md`](walk-writing.md) | How Claude writes a walk-through of a run unasked, and how a second pass reviews it; followed by the Claude the window starts (*Write a walk for the run*, *Write a walk for the co-simulation*, and the model and stage walk buttons); and what makes a walk a lesson. Its worked example is [`walk-examples/bouncing-ball.json`](walk-examples/bouncing-ball.json), checked by a test against a real run. |

## Reference — look things up

| Document | Describes |
|---|---|
| 👤 [`architecture.md`](architecture.md) | A map of HRW's source: the layers, one view end to end, where a new view goes, the GPUI ideas. |
| [`architecture-reference.md`](architecture-reference.md) | How each subsystem works in detail, for lookup. (The testing architecture is in `long-runs.md`; the Windows debugging record in `setup-windows.md`.) |
| [`../gpui/src/lib.rs`](../gpui/src/lib.rs), [`../gpui/src/window.rs`](../gpui/src/window.rs) | **Doug's way into the window's code** — the GPUI window is where his visualizations will go. The top of `lib.rs` maps the modules (start with `tree_view`); the top of `window.rs` explains how GPUI draws, for a reader who knows Qt. Views are in `gpui/src/views/`; a view's data is built in `src/` first. Run, test and picture it from `hrw/gpui` ([`running-things.md`](running-things.md)). |
| [`debug-set-sites.md`](debug-set-sites.md) | IR field → the Rumoca line that assigns it, for arming a breakpoint. |
| 👤 [`lectures/`](lectures/) | **The lectures**, in the shape the deleted `dae-pendulum.md` arrived at: the problem as the field met it, the solution **worked by hand** so the reader can redo the arithmetic, then what Rumoca does with it *including where it stops*. Charter Decision 18. **Read in VS Code, not HRW** — the reason is rendered math, so a lecture uses `$…$` freely and `hrw://` links never (VS Code cannot follow them). **Checked only at a rebase**, [`updating-rumoca.md`](updating-rumoca.md) step 6b. Start at 👤 [`lecture-01-euler.md`](lectures/lecture-01-euler.md). Doug means to invest in this directory (2026-12-23). |
| 👤 [`rust-for-cpp-readers.md`](rust-for-cpp-readers.md) | Rust → contemporary C++ (17/20/23/26), every row version-tagged with its one point of divergence, anchored to real declarations in this workspace. For **reading** the code, not writing it. The four idioms that do not transliterate — enum-with-data + `match`, destructive moves, `Result` + `?`, lifetimes — and where the effort goes. |

## Records — append-only

| Document | Holds |
|---|---|
| [`ideas.md`](ideas.md) | The numbered backlog. Candidates, not commitments; numbers are permanent. *(This cell said "#1-#57" until 2026-11-07, by which time the backlog reached #92 — a count in an index, which nothing checks and every new entry falsifies. The file holds its own range.)* |
| [`../DECISIONS.md`](../DECISIONS.md) | Every nontrivial implementation choice, plus the closed-arc record. |
| [`upstream-issues.md`](upstream-issues.md) | Bugs in code we do not own — Rumoca and egui — written ready to file. **Claude never files them.** |
| 👤 [`test-model-notebook/`](test-model-notebook/) | Per test model: a generated `trace/` and a hand-written `purpose.md`. |
| 👤 [`reports/`](reports/) | **Generated data, not prose** — the survey, the corpus fidelity artifact and its profile, the test model report. Explained by [`reports.md`](reports.md); inventoried by [`reports/README.md`](reports/README.md). |

## Data HRW reads at runtime — do not move

Load-bearing paths, not documents. Moving any of them breaks the app or its tests.

| Path | Used by |
|---|---|
| `test-model-notebook/<Model>/purpose.md` | the Source tab's Summary |
| `test-model-notebook/<Model>/trace/` | the durable per-stage IR |
| **`reports/msl-survey.csv`** | `fidelity_msl::corpus()` and `survey_msl` — **the corpus definition** |
| **`reports/test-model-fidelity-report.csv`** | written by the pre-commit test in `src/fidelity.rs` |
| `reports/msl-fidelity-*` | written by `tools/promote_run.rs`; the committed artifact |

**Three of those are compiled-in paths**, so moving a report means editing code. See
[`reports/README.md`](reports/README.md).

`src/doc_citations.rs` scans `../CLAUDE.md`, `../README.md`, `../DECISIONS.md` and **all of
`docs/` recursively**, so a document moved into a subdirectory is still checked.

## Historical — reasoning only, do not follow

**Deleted 2026-12-23, by Doug's rulings after the 0.11.1 rebase (`../DECISIONS.md`):** the fixture labs (`fixture-labs/`), `compiler-phases/`, the guide (`guide/`), `ui-findings.md`, `context-assembly.md`, `question-ledger.md`, `vision.md`, `dae-pendulum.md` and `specimen-ladder.md`; and, in the same cleanup: `app-split-plan.md`, `sweep-2026-08-19.md`, `lab-kinds-plan.md`, `writing-a-lab.md`, `pointing-plan.md`, `history/answer-platform-plan.md`, `ui-pause-plan.md`, `format-and-app-plan.md`, `verification-plan.md` and `source-tooling-plan.md`. Each was finished, moot or written for the deleted egui window; git history has them. Their live parts moved first: the `worker.rs` refactor order to [`tech-debt.md`](tech-debt.md), and the tree and canvas design to [`ideas.md`](ideas.md) #11 and #38.

**Deleted 2026-08-01: `current-work.md`** — a live plan whose work finished. Its own header
said to delete it once the sweep's findings had landed; they have. Its two unique sections were
ported first: the three triage categories to [`fidelity-plan.md`](fidelity-plan.md), and the
reading-path / `app.rs` reasoning to [`ideas.md`](ideas.md) **#58**. The sequence it carried now
lives in [`../CLAUDE.md`](../CLAUDE.md).

**Deleted 2026-08-01: `compiler-phases/end_to_end_tour.md`** (1,071 lines). HRW stopped showing
it on 2026-07-29, but it stayed inside the teaching database where a later session would read
it as authoritative — and its twelve stop-by-stop walkthroughs had rotted (Station 8 described a
7×7 incidence matrix on a tab that shows 48 equations). Its conceptual sections, which make no
claim about what is on screen, are now
`compiler-phases/the-chain-of-problems.md` (itself deleted on 2026-12-23).
Recoverable from git history.
