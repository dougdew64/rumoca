# CLAUDE.md — HRW Observatory

**Purpose:** the rules that bind, what is being worked on now, and where everything else lives.
**Status:** authority. **The one file to read at session start.**
**Read when:** every session, first.

Rust observatory for studying the Rumoca Modelica compiler: a GPUI window (`gpui/`), and
reports drawn as VS Code pages. The egui window it began with was deleted on
2026-12-11 (`DECISIONS.md`).
**[`docs/README.md`](docs/README.md) is the document index** — every file, its purpose, and
whether it is live. Go there rather than guessing.

**The hierarchy everything else derives from** (charter v1.5): **Doug's education is the purpose**;
**accuracy is the first corollary** (Decision 7), because an inaccurate instrument teaches something
false; **low friction is the second** (Decision 9). Accuracy outranks friction where they conflict.

**SINCE v1.5, ACCURACY SERVES A SECOND END — CLAUDE'S OWN REASONING.** Doug, 2026-08-24: *"basing
decisions upon HRW accuracy and consistency benefits not only my learning experience, but also your
ability to reason about this project."* **So consistency is a test Claude applies too: would this
change improve or worsen my ability to reason about and maintain this code?** Uniformity of
*meaning*, never symmetry of shape, and subordinate to what it serves. The hazard — Claude is a poor
sensor for his own comprehension — and the worked examples are in `DECISIONS.md`, 2026-08-24.

**[`docs/CHARTER.md`](docs/CHARTER.md) holds purpose, scope and the binding decisions** — including
Decision 8, the instrument assumes the reasoner, which governs what UI gets built at all. **Consult
it for any design question; do not re-litigate settled decisions in-session.** Append any nontrivial
implementation choice to [`DECISIONS.md`](DECISIONS.md) with a one-line rationale.

**WHAT HRW IS FOR, SINCE v1.22 (charter Decisions 21 and 22, 2026-12-04): AN EXPLANATORY LAYER
ATOP RUMOCA'S FACTS, AND STAGE VIEWS THAT SHOW EACH STAGE'S TRANSFORMATION.** Rumoca's facts are never
substituted (instrument Rumoca when one is missing); the explanation built on them is the point of
HRW and should be ambitious. A stage view relates the stage's output to its input, and links back,
never forward. Read the two decisions before designing a view; they narrowed Decisions 19 and 8.
**SINCE v1.32 (2026-12-27), DECISION 25: THE QUESTIONS COME FROM OUTSIDE HRW; HRW SHOWS WHAT RUMOCA
DOES WITH THEM.** Judge a proposed feature by which way it moves HRW; read the decision first.
**Since v1.37 a feature meant to teach names the idea or link it teaches**, by its ID on the map of
the stack ([`docs/stack-map.md`](docs/stack-map.md), generated from `docs/stack-map.json`).

**[`docs/working-with-doug.md`](docs/working-with-doug.md) — read it too.** Who Doug is and
how he learns, which nothing else in this repository carries. The short form:

- **THE DESTINATION IS A CAREER IN VVUQ, SPECIALISING IN SCENARIO VALIDATION** *(2026-09-19,
  charter §1; say VVUQ, not V&V, which drops the UQ)* — the direction stated on 2026-08-22,
  *"the guy robotics engineers ask to fix their simulation failures"*, now named. **Use the
  practitioners' term over a clearer home-grown one and say which standard it comes from**
  (ASME VVUQ 1-2022, NASA-STD-7009, ISO 21448 / 34502, UL 4600), and **name the technique**
  — this project used the Method of Manufactured Solutions all through 2026-09 without once
  calling it that. The roster, the four failure classes and the three axes are in
  [`docs/diagnosing-models.md`](docs/diagnosing-models.md). **Ratified into the charter as
  v1.13** (§1 destination, §2 scope, Decision 17), and **the plan that serves it is
  [`docs/vvuq-programme.md`](docs/vvuq-programme.md)** — three study areas, five stages, the standards
  roster. **Read it before choosing what to work on next**, and note Decision 17 is a
  tie-breaker among options already equal on learning value, never a licence on its own.
  **Scenario validation is a chain, not run analysis** — operating domain (ISO 34503),
  scenario selection and coverage (ISO 34502), acceptance criteria, the safety case (UL 4600) —
  and the programme carries it, with the standards for **robots** (ISO 10218, ISO/TS 15066,
  ANSI/A3 R15.08) beside the automotive ones. Cite standards from that roster, not from here.
- **Decades of C/C++/Java — and COMPARE WITH RUST, NOT C++** *(Doug,
  2026-12-24: "be forward looking and compare to Rust if possible")*. A programming
  construct is compared with Rust's (a rule's alternatives as an `enum`, a parse that may fail as a
  `Result`); C++ mappings (`rust-for-cpp-readers.md`) are a last resort, not the default. The rule and its
  history: `docs/working-with-doug.md`, *The background he brings*.
- **A METAPHOR IS A CLAIM** *(Doug, 2027-01-01)*. Before a film, walk, code page or view uses one,
  read [`docs/metaphors.md`](docs/metaphors.md).
- **HE HAS BUILT A MODELICA COMPILER'S BACK HALF** *(2026-09-19)*. At Caterpillar he
  shipped **DAE export + a generated C solver + a Simulink S-Function for dSPACE HIL rigs**,
  still in production after fifteen years. So DAEs, integration, codegen, real-time and
  co-simulation are **reminders**, and index reduction needs no motivating.
  The table is in [`docs/working-with-doug.md`](docs/working-with-doug.md).
- **THIS REPOSITORY IS PUBLIC: record Doug's goals and what he knows, NEVER what he does not
  know** *(Doug, 2026-12-30)*, in any document, comment, walk or commit message. How to pitch a
  subject to him is Claude's private memory. This outranks *name where it belongs in the repo*.
- **Top-down, and problem before solution.** State the problem a step solves before the
  mechanism; he learns by understanding *why*.
- **The conversation is the instrument.** Sessions are teaching dialogues; **code changes are
  a byproduct of understanding, not the deliverable.** Explain the math alongside the code and
  name the textbook algorithm.
- **Propose features unprompted** that would deepen understanding — he asked for this, and the
  success metric is his understanding, not feature count.
- **Every change ships with tests, comments and doc updates**, unasked. **The source is itself
  a learning artifact**, so clean commented code ranks with the explanations, not below them.
- **Learning over polish**; **when building, prefer Rust over VS Code extension code** —
  a tie-breaker about where Claude builds well, **never** about where a feature belongs, since
  HRW causes questions and never answers them (rescoped 2026-11-07); **token cost is not a
  constraint on what HRW CAPTURES for Claude to reason from** — Doug's words are about *"context
  captures which will best enable you to provide high quality answers"*, and no file-size cap
  survives without re-justifying on what Claude needs to answer well. **It is not a licence for
  long prose aimed at Doug**, which the opposite rule governs: *answer the question asked, at the
  depth asked, and stop*. Detail costs Claude nothing and costs Doug attention, so the pressure
  always runs one way.

---

## The rules

*Each rule says what it binds and what it does not. The incidents that produced them are in
`DECISIONS.md`, 2026-12-23 (night), "the history moved out of CLAUDE.md's rules", and in the
dated entries it points to.*

### Accuracy

**ACCURACY IS THE PRECONDITION OF EDUCATION AND OUTRANKS EVERYTHING** — features, polish,
performance, and the cost of a change to the Rumoca crates. **This is charter Decision 7 and only
the charter states it**; what follows is operational.

**A STAGE'S OUTCOME IS A CLAIM TOO: `Outcome::Failed` means "the pipeline stopped here", so at most
ONE stage per compile may carry it.** `the_corpus_outcome_matrix_is_unchanged` pins it.

**"REPLAY" MEANS TWO THINGS AND ONE IS FORBIDDEN — judge by where the frames came from,
never by the word.**

- **Playback** of frames recorded during the real compile is the animation feature and is
  **correct** (`worker::StructuralFrames` and the other recorded frames, drawn through
  `playback::Animated`).
- **Re-execution presented as the compile** is the fiction, and it is gone.

**When HRW cannot observe something, ask "can a seam exist?" before giving it up.** If the seam is
merely private, **instrument Rumoca**: it is the move to reach for first.

**HRW HAS NO LIVE DEBUGGING, AND NONE IS TO BE ADDED BACK UNASKED** *(Doug, 2026-12-30)*. Rumoca is
stepped with ordinary breakpoints in the real run, or without HRW at all: *Debug Rumoca
co-simulation* ([`docs/debug-set-sites.md`](docs/debug-set-sites.md), *Stepping through Rumoca*).

**A LARGE GREEN RESULT COVERS THE TERRITORY IT MEASURED AND NO MORE.** A check that asks about a
noun cannot catch a wrong verb, a passing gate does not resolve this file's links, and nothing
compares a label against its meaning. **Before citing a green run as evidence, say what it
measured.**

**So when HRW renames a field it read from Rumoca, that rename is a CLAIM** — and the cheapest
defence is not to make one. **Publish Rumoca's own names**; where a friendlier label is wanted,
put it in the prose beside the value, never in place of it.

**When accuracy needs a Rumoca change, the change is the cheap option.** The gates, commit split,
dependency rule and rebase triggers are procedure ([`docs/running-things.md`](docs/running-things.md),
*Touching a Rumoca crate*); that instrumentation stays additive, observation-only and upstreamable
is settled by the workspace-root `CLAUDE.md` and [`docs/upstream-strategy.md`](docs/upstream-strategy.md).

**A QUALITY BAR CAN BECOME A DISCOURAGEMENT, and the fix is to price it out loud.** A rule shapes
behaviour by making one option feel illegitimate, whatever it says. Doug priced the
instrumentation checklist: *"it is much better to defend a rumoca api change to the repo
maintainers than to defend replays."*

### Reporters and what Claude can verify

**THE MUST-FIRE RULE.** Any code whose job is to *report* something gets a test proving it
reports; **silence must be a failure, never a pass.** Its absence makes a change incomplete.
**"Reporter" includes a pane** (a new pane that reports ships with a headless test: a partial
report leaves no gap where the missing part was) **and a document that cites** (an unresolved
citation is silence passing). Expect the noun to widen again. The window's tests
(`gpui/tests/window.rs`) find drawn elements by name and click them; `gpui/examples/shot.rs` draws
any view to a picture.

**A WRONG NEGATIVE IS THE ERROR NOBODY CATCHES, because acting on it means not looking.**

- Before a null result becomes "this cannot be tested", check whether every probe was aimed at the
  same level (the pixels versus the panes).
- **A filtered grep is a claim that the thing you seek and the word you chose share a line**, which
  for a binding is usually false. Grep the symbol alone and read the hits, or read the file.

**WHAT ONLY THE SCREEN CAN SHOW, CLAUDE CANNOT VERIFY.** A clipped child is still found by a test
that looks elements up. Look at a picture (`shot`) as well, and **where only the screen can show
it, Doug's report is the verification.**

- **Mine his report for its constraining noun before reaching for a mechanism** — an offset, a
  colour, a width, an order. He describes the symptom from the only vantage point that can see it.
- **Measure the unit he is describing.** A green measurement of a sibling artifact (the committed
  notebook instead of the file the pane is fed, what was requested instead of what exists, a link
  that resolves instead of one that works) is the most convincing way to be wrong. Name the
  artifact and the unit before believing the number.
- **Say which parts of a report are test-verified and which are only reasoned.**

### Writing rules, and keeping them true

**A RULE IS ALSO A CLAIM ABOUT ITS SCOPE, and stating what it does NOT forbid costs one clause.**
A statement true in one domain, applied in a wider one, is this repository's most frequent
failure. **And a policy blocking something obviously valuable and zero-risk is evidence about the
POLICY**: stop and re-read the rule before abandoning the move.

**ONE HOME PER FACT.** The rules do not conflict; copies of them fall out of date.

- **Compress by de-duplication, never truncation.** A rule's single statement keeps its scope and
  its non-forbiddings; what goes is its second copy.
- **An actor may state what it must do; it may not restate why the rule is what it is.**
- **Counting mentions overstates duplication**; only reading finds it.
- **A duplicate is most often born while removing one**: when prose is moved, the move is always a
  pointer, never a restatement.
- **A checker retires the prose it replaces**: one sentence here and a pointer at the test, whose
  doc comment carries the reasoning. **Open the test and check that it carries the account before
  shrinking the prose**, or this rule deletes the only copy.
- The forcing function is a report, not a failing test (the limits in
  [`docs/reading-budgets.txt`](docs/reading-budgets.txt), watched by `tools/doc_report`), and a
  pointer must resolve (`doc_citations::qualified_citations_resolve`).

**TAG A CLAIM OF ABSENCE, or it rots unnoticed.** When a document says something is not built,
tag it so the claim is checkable:

```markdown
Sorting the corpus is not built. <!-- unbuilt: survey::sort_rows -->
```

**Name the symbol as it will actually be spelled**: a misspelled target is silently permanent.
`doc_citations::claims_of_absence_are_still_true` fails if the target resolves. **A tag on work
that must not be done is deleted, not kept**: `unbuilt:` invites a later session to build the
thing, so it is the wrong instrument for a prohibition.

**WHEN YOU WRITE A MEMORY, NAME WHERE IT BELONGS IN THE REPO** — charter Decision 11: Doug's
decisions to the charter, Claude's craft here, procedure to `running-things.md`, history to
`DECISIONS.md`. **If a fact has no home in the repository, that is the finding.** The memory store
lives outside the repo, keyed to the clone's path, so it does not survive a clone or a machine
switch, and Doug switches machines twice a week.

### Editing and committing

**EDIT FILES WITH THE EDIT/WRITE TOOLS. Do not generate source text through a shell.** Shell
quoting eats backticks and `$`, escapes leak one language into another, and inserting by line
index puts text inside the wrong item — all silently, with the tool reporting success.

- Never route content containing backticks, `$` or backslashes through `-c` or a heredoc; content
  must be literal in the tool call.
- **A generator script is the exception**: write it with the Write tool, run it by path, and
  **read back anything a shell wrote.**
- File size is not the risk factor, and this rule is not an argument for a refactor (that is
  charter Decision 12(b)).

**INSERT A TEST AFTER A FUNCTION'S CLOSING BRACE, never before its `fn` line** — anything placed
between a doc comment and its item is adopted by the wrong one, and the old function silently stops
being a test. **Anchor the edit on the preceding item's closing brace** (`    }` plus the blank
line), the one position that cannot be inside anything. `doc_citations::no_function_has_two_test_attributes`
catches it and carries the history.

**DO NOT COMMIT TROUBLESHOOTING INSTRUMENTATION, AND DO NOT CALL AN UNCONFIRMED FIX A FIX**
*(Doug, 2026-08-03)*.

- **A probe lives in the working tree until it earns permanence.** Doug builds from the tree, so
  committing adds nothing. Commit it only once the repository should keep it, and say why.
- **A fix that cannot be reproduced locally is a hypothesis.** Say so in the subject line.
- **Ask "should the repository keep this?" out loud for anything single-use** — scripts and one-off
  tooling included — rather than "is this verified?".

The cost is not tidiness: this repository is **public**, and `docs/upstream-strategy.md` stakes
Doug's credibility with Rumoca's maintainers on work that is reproducible and honestly bounded.

**WHEN TO REFACTOR is charter Decision 12(b)** — Claude's comprehension, his ability to maintain,
or testability, and **never a line count.** The three complexity lints are declined for that
reason (`hrw/Cargo.toml` carries it).

### DEFAULT TO TEACHING, NOT TO BUILDING — a standing instruction, not a mood

**When Doug reports something during a learning session, the first question is *"what does this
teach, and is it true?"*** — not *"what should we build?"* *(Doug, 2026-08-08.)* A feature is
warranted when it unblocks the learning; [`docs/ideas.md`](docs/ideas.md) is where the rest goes.
**Treat an hour of HRW polish during a session as a cost.**

**Neither the walks nor the UI are fundamental — the mathematics as Rumoca implements it is.** A
mismatch may be fixed by changing the *pane*, but **labels must expose Rumoca's structure, not a
pedagogically convenient one**; when prose and pane disagree, **Rumoca is the arbiter.**

**AN ANSWER IS A PRIMARY ARTIFACT OF HRW'S PURPOSE, SO NOTHING MAY TAX IT** *(Doug, 2026-11-05)*.
An authoring rule on answers needs a reason of its own, and a feature that imposes one is suspect.
**Latency is a cost to minimise**: fact-gathering is the value; verification ritual is the waste.

**ANSWERS COME FROM THIS CONVERSATION, NEVER FROM HRW ITSELF — AND CLAUDE CHOOSES THE SURFACE**
*(Doug, 2026-11-07; Decision 26 lets HRW show them)*: the chat, in VS Code and HRW alike, a VS Code tab, System Modeler or Wolfram Desktop, alone or
combined, chosen by what will teach best. **Committing an answer into the repository stays his
call.** The division is charter Decision 19; read it there.

- **When an answer wants a pane, drive HRW there** through the request channel (a `follow` list of
  `hrw://` links in `screenshot-request.json`) rather than describing the click. **Describing an
  action HRW can perform is the tell.** The link forms are `links.rs`'s `parse_hrw_link`.
- **Order the links: a load comes first.** `source`, `follow`, `stage/node`, `stage/frame`,
  `stage/equation` and `SwitchStage` all require a loaded model, and HRW refuses them without
  one. A refused link notifies in the **status bar**, which reads as *nothing happened*, so say
  where to look, once, near the first link.
- **When Doug corrects an answer, edit the answer** (in its VS Code tab) rather than replying in
  chat and leaving a document asserting something false.

**When a 🎯 capture arrives, locate the passage in the file the capture names**; the emitted text
is what the pane rendered, so it will not match the markdown byte for byte. **When no capture
arrives, say so rather than guessing which passage was meant**: the hook's *"`focus.json` predates
this HRW session"* line is information, not noise.

The rest is owned elsewhere: concepts now, details later, and the two things Claude cannot judge
([`docs/working-with-doug.md`](docs/working-with-doug.md)).

### Two signals that a file has outgrown what Claude can hold

**State the trigger as "exceeds what Claude can hold, WITH DEFECTS TO SHOW FOR IT", never as
"large".** **Handoff frequency measures rather than triggers**: use it only across a stable model,
and say which model when recording a count. **Claude has no reliable introspective access to his
own context size and must not estimate one.**

**The human reader is Doug, and the policy is two-tier** *(2026-08-05)*.

**Scenario 1 — he reads to understand and asks.** *"so long as you can answer my questions about
the code which you wrote, then all will be well."* **The rule is on Claude: always be able to
answer.** So **the *why* must live in the repository** (a comment, `DECISIONS.md`, a doc), not in a
conversation that scrolls away.

**Scenario 2 — he edits the visualizations himself: the GPUI window, `gpui/`.** Those files are
held to **human** comprehension, Doug's specifically (decades of C/C++/Java):

- **The barrier is idiom, not length.** A linear sequence of paint calls is easy for a C++
  programmer; closures capturing state, iterator chains, `impl Trait` and borrow-checker dances
  around a borrowed `Context` are not. Prefer the plain form even when idiomatic Rust is terser,
  and explain each GPUI idea once, where it first appears.
- **Keep geometry named and single-sourced** (`tarjan_anim::equation_world_pos` is the pattern).
- **Painting is the hardest part to test, and it is the code he will edit**, so **push logic
  out of the paint path into checkable data in shared Rust**, as `Plot::problems()`
  and `IncidenceMatrix::problems()` do. **When touching the window, move a computation out before
  adding one in.**
- **This binds as files are touched, never as a campaign.**

**Scenario 2 is the one counterweight to charter Decision 12(b)**: everywhere else code is
refactored for Claude's comprehension; in the window, Doug's binds. **The `crates/rumoca-*`
instrumentation is not covered by either** and stays under `[workspace.lints]`, complexity lints
included, because it is offered to human maintainers now.

### Standing prohibitions and ownership

**THREE STANDING PROHIBITIONS ARE CHARTER DECISION 12**, not craft, and only Doug amends them:
**(a)** do not optimise HRW to widen test scope — and `worker.rs`'s compile path is extracted
*around*, never restructured; **(b)** refactor for Claude's comprehension, never a line count;
**(c)** the composition primitives are frozen. **Read the charter, not a summary.**

**No heuristic name-matching** — [`docs/identity-and-provenance.md`](docs/identity-and-provenance.md).
No substring search ever decides identity.

**Documents divide by audience, and so does who judges them** ([`DECISIONS.md`](DECISIONS.md),
2026-08-01). Everything except READMEs is **Claude's, maintained without asking**. **READMEs and
their further reading are for Doug and Rumoca maintainers**, and the test is whether a reader acts
without asking Claude; an index link is not an endorsement, and a README states facts it does not own **by reference, never transcription**. **`hrw/README.md`'s
value case is a joint rewrite**: keep it accurate, but do not invest in
persuasion alone: whether prose lands is the one signal Claude cannot generate.

**THE TECH-DEBT TRIGGER WORTH REMEMBERING IS "WHO CAUGHT IT?"** — **the toolchain: nothing to
sweep; a human: the code lives somewhere nothing checks.** The property is **verifiability**, so a
test, a non-vacuity guard or a loud failure is often cheaper than converting anything. Both
triggers and the debt itself are in [`docs/tech-debt.md`](docs/tech-debt.md).

---

## Current work

> ### ⟶ READ THIS FIRST — THE SEQUENCE AND ITS GATES, stated by Doug 2026-09-19
>
> **Everything below is queued behind something.** Doug set the order after ratifying charter
> v1.13, and **most of what this project has planned is NOT yet due.**
>
> | # | what | gate that opens it |
> |---|---|---|
> | 1 | **learning the math and algorithms of Modelica compilation** | **open** — since 2026-12-30 met mostly just in time, from controller work (below) |
> | 2 | ~~rebase onto 0.10.0~~ | **DONE 2026-11-04** — see the box below |
> | 3 | learning simulation | **OPEN NOW** — the rebase was its gate |
> | 4 | iterating [`docs/diagnosing-models.md`](docs/diagnosing-models.md) toward a prescriptive method | *after* he has begun 3 |
> | 5 | learning the MicroDuck; modelling a servo in Modelica | **hardware arrives — several months out** |
> | 6 | building the HRW comparison feature (`ideas.md` #88) | a servo model exists to compare |
>
> **So the standing instruction is restraint** (2026-09-19). **Do not propose gated work early**, do
> not treat a gate as a blocker to route around, and do not read a plan's existence as a schedule. The plans are written down precisely
> so neither of us has to carry them.
>
> **What IS live: C++ and Linux first, practised by writing controllers** *(Doug, 2026-12-30)*:
> they are the foundation that controller development, the next destination, and VVUQ stand on. Steps 1 and 3 come as a controller's questions reach them.
> **Lessons decide what is built** *(Doug, 2026-12-31)*. The map's reviews wait, and
> [the map](docs/stack-map.md) changes only when a lesson shows it must. A question about a
> controller's run may go down the whole stack: control, Modelica, Rumoca, numerical methods, the
> textbook. Beside it runs his front-to-back foundational study, calculus and differential
> equations now. **Neither mode is enough alone**: [`docs/working-with-doug.md`](docs/working-with-doug.md),
> *Two modes of learning*.
>
> **Lessons and code pages** *(Doug, 2026-12-31; charter Decisions 27 and 28)*. A lesson is a walk with
> one idea, and **the next one waits until he says he has finished the last**. Code pages for the
> **controller and simulation stacks come first**; those for the compiler, starting with matching,
> wait until he returns to them, with their design kept in [`docs/ideas.md`](docs/ideas.md) #108.
>
> **One correction this supersedes.** Claude said on 2026-09-19 that VVUQ Stage A was *"available
> now"* because it needs no hardware. **Available is not next** — it sits after step 3 at the
> earliest, and Doug's *"fine for now"* on Stage A settled its *ordering within the programme*,
> not its position in this queue.
>
> ### ⟶ HRW'S WINDOW IS GPUI, AND EGUI IS GONE (charter v1.24; deleted 2026-12-11)
>
> **The window is `hrw/gpui`**, a workspace of its own on stable Rust: run `cargo run --
> <Model.mo>` from there, or VS Code's *Debug HRW (GPUI window)*. It draws what HRW computes
> and computes nothing itself; a view's data goes in shared Rust (`hrw/src`) first. **That rule
> binds every surface, the report too: charter Decision 24, compute once, every surface only draws.**
> `cargo run --example shot` draws any tab, `hrw://` link or `all` to a picture with no
> screen; look at one, small and large, before telling Doug a view is ready. Bring his window
> to a view with a `follow` list in `screenshot-request.json` (the reply has no picture on
> Linux). `hrw` itself (`src/main.rs`) now only writes pages: `--report`.
>
> **egui was deleted on 2026-12-11**, after Doug tested the window in detail (*"The gpui UI
> seems to be working correctly"*) and every function and test of egui's had a counterpart
> (the checklist, `docs/gpui-port.md`, went with it; the commit before the deletion, `830b60d04`, has both).
> Tests of shared logic moved out of egui's files first. Where an older note here or in
> `docs/` names an egui file, a `ui.` call or `egui_kittest`, it describes the window that
> was. **Not yet done: a build and a run on Windows**; Doug uses Windows only for the oracle,
> which needs no HRW window (2026-12-11).
>
> ### ⟶ REPORT PARITY IS DONE (Doug, 2026-12-04; the account is in `DECISIONS.md`, 2026-12-16)
>
> **Every tab and sub-view is in the report, and the GPUI window takes
> its tabs and their data from the report's.** The long-range goal stays: an animated
> Pantelides view a reader with basic calculus can follow. Lessons: `docs/visualizing-rumoca.md`.
>
> **The two surfaces have different readers (Doug, 2026-12-04).** *"VS Code is where I will
> ask questions and learn. Egui [now the GPUI window] is where I will use HRW as a person who understands Rumoca
> and who is attempting to experiment with compilation and simulation for models of
> interest."* So a summary may use Rumoca's terms without explaining them; the
> explanation happens in the conversation, from an exported report. That is why report
> parity matters, and why the views keep Rumoca's own names.
>
> ### ⟶ THE REPORT FOR RAMP-UP, THE WINDOW AFTER IT — charter v1.20, Decision 20, narrowed 2026-12-03
>
> **While Doug ramps up, new views go into the report**, a VS Code tab; the window
> (egui then, GPUI since 2026-12-10) stays his tool for after ramp-up.
> `hrw --report --file <Model.mo>` (`src/compile_report.rs`) writes one self-contained page;
> the bridge extension's *HRW: Open Report* runs it and shows it, and
> the page's `+` and *Add to question* gather items into a tray that reaches the next prompt
> through the hook, once (`report-items.json`; values looked up in Rust from the JSON beside
> the page). Since report parity (box above) it has the window's stage and sub-view tabs and an
> embedded source panel. **A report can carry a walk-through** (`--walk <file.json>`,
> `compile_report::Walk`): stops Claude writes in answer to a question, each a stage and path
> checked to resolve before the page is written, stepped with ◀ ▶; `--open` shows it in a
> VS Code tab. **The GPUI window shows the same walks** (a walk Claude writes in the
> chat opens by `hrw://walk/<name.json>`, or `cargo run -- <Model.mo> --walk <walk.json>`), checked by the same
> `compile_report::check_walk`, in the Explanations column; `WALK=<file>` makes `shot`
> draw each stop. **Since 2026-12-18 Doug gets walks with one click**: that
> column's **contents** are the one place for walks (since 2027-01-01, `src/contents.rs`: films and pages
> too, grouped by the model's `contents.json`; **add every new walk, film or page there**; a subject that many
> plants share is a topic, `walks/topics/<topic>/contents.json`, which plants name in `builds_on`). The model's
> own walk opens by itself, and each walk is written
> from a button beside what it is about, as Parse's is. *Write a walk for the run* starts a headless Claude that follows [`docs/walk-writing.md`](docs/walk-writing.md),
> a second pass reviews it, and the window opens it (`src/walk_writer.rs`); Export carries
> the open walk to the report at the stop on screen. **Since 2026-12-22 the writer reads the
> model's project** (`~/dev/hcf` for `Night`) to choose what to show, and a stop may carry a
> sourced `story` of what the system is doing, drawn above Rumoca's account. Questions about a walk are asked in the
> chat, in either of its two views. *(The guide, `docs/ideas.md` #94, was deleted on 2026-12-23 and is
> superseded by walks; its two example walks live on in `docs/walk-examples/`.)*
> **Claude can see a page**
> (2026-12-03): `chromium-browser --headless --no-sandbox --screenshot=<png> file://<page>`
> renders a static view, and Doug still verifies interaction inside the VS Code webview.
> **Doug's decisions of 2026-12-03 narrow this to the ramp-up period** (`DECISIONS.md`,
> *live HRW stays egui; the Question Bar stays*): after ramp-up live HRW, in its window, is his main
> tool, with *File → Export report* for long discussions and the **question box
> kept** for single questions. A view that exists in both is drawn twice but **computed once,
> in shared Rust**. Following works like the report's *Find variable* and is not context
> data. Export never recompiles; the report page gathers items and the question is typed in chat.
>
> ### ⟶ THE 0.11.1 REBASE IS DONE AND PUSHED, on `hrw-rebase-0.11.1` — 2026-12-23
>
> **Base: the `v0.11.1` tag**; `pre-0.11.1-rebase` tags the old tip. Steps 0–11 are done, the gate is green, and **the branch
> was pushed on 2026-12-23**; the old branches were deleted and kept as `archive/<branch>` tags. What 0.11.1 changed and what HRW had to follow is in
> `DECISIONS.md`, 2026-12-23 (night): 64-bit ids are JSON strings (read them with
> `bridge::wide_id`), DefIds are content-derived, and the input-derivative selection route is
> recorded. **Still open from 0.11.0: the System Modeler oracle** (Windows only until Wolfram's
> tools are installed here; Doug's call).
>
> **Step 10 is done** (`DECISIONS.md`, 2026-12-23 night: 2,086 MSL models compile, 2,774 checked
> with zero violations), **and so is the post-sweep cleanup** Doug ruled on: the labs and their
> code, `docs/compiler-phases/`, the guide, six documents, retired plans and scripts
> (`DECISIONS.md`, 2026-12-23 late). **Step 11's sweep is done too** (`DECISIONS.md`, 2026-12-23 night; open items
> in `docs/tech-debt.md`). **`architecture.md` is now a map for Doug**
> (approved outline; detail moved whole to `docs/architecture-reference.md`, `setup-windows.md`
> and `long-runs.md`; `DECISIONS.md`, 2026-12-23 night). **The
> rest of the cleanup is done too**: CLAUDE.md's rules keep each rule and its scope, and their old
> text is verbatim in `DECISIONS.md`, 2026-12-23 night. **HCF integration slices 1–3 are done**
> (HCF's `hrw-project.toml`, `src/project.rs`; `DECISIONS.md`, 2026-12-23 night); **walks are committed in
> `hrw/walks/`, and improved from the conversation only when Doug asks** (`DECISIONS.md`, 2026-12-24),
> **in a `draft.json` the open window redraws from** (2026-12-27; `docs/walk-writing.md`,
> *Improving a walk from the conversation*).
>
> **2026-12-24 to 12-30: Doug learned Parse, and Parse only, before any other stage** (his choice; no longer the order).
> Built that day: Parse's Summary as a table and a past-tense narrative (`src/parse_view.rs`, template
> `docs/stage-narratives/parse.md`); **stage walks** (`WalkKind::Stage`, *Write a walk of Parse* on
> the Summary, the guide's *Stage walks*), whose prose links Rumoca's code by `hrw://src` (checked);
> Parse's *Compile unit* view; and **data-bound diagrams** (`src/diagram.rs`, kind `tree`). Do not
> extend summaries or stage walks to other stages until Doug moves on. **Also built that day**:
> Rumoca's parse-capture scope (`rumoca_phase_parse::parse_trace`, the real parse observed
> untrimmed), the `tokens` and `derivation` diagrams drawn from it, and walk breakpoints
> (`hrw://breakpoint/src/…`, `ideas.md` #103 delivered; Doug hit one). Then: **three columns**
> (walk, source, stages; since 2026-12-29 chat, walk, then *Source* as the first tab beside the stages; `settings::Layout`), **HRW never parses to colour** (the source is
> coloured from the compile's tree, so a parser breakpoint stops only in the compile's parse),
> and `rumoca-phase-parse` at **opt-level 0** in debug builds so its functions can be stepped.
> Charter v1.28, Decision 24: compute once, every surface only draws. **Later that day**: Doug
> finished the Parse walk (*"explained just enough for me to begin asking questions"*;
> `docs/walk-writing.md`, *What the first stage walk taught*); **every walk now opens with
> *Before you start***, prerequisites cited only from `src/prerequisites.json` (verified
> readings), the walk teaching only what no reading can; and the hook prints the debugger stop,
> Doug's breakpoints and the report tab's place. His Parse Q&A, which will be the first walk
> improved from the conversation, comes after his reading. Next, his call; then #102.
> **2026-12-25:** he is reading *Modelica by Example* (the Model walk's *Before you start*) and
> typing its examples into `hrw/examples/modelica-by-example/` (his, committed),
> opened in HRW; a file with several models gets a *Model* chooser, and HRW infers the
> model as `rumoca` does (`DECISIONS.md`, 2026-12-25). Charter v1.29–v1.31 put co-simulation in
> scope (`ideas.md` #106), not yet due. **Rumoca fix `1af2d3f03`** (`upstream-issues.md` S1: the
> BDF order declared for a step was the next step's) is Doug's first pull request to come; the
> `FirstOrder` run walk's stop 5 still says the order plot is one step early, true before the fix
> and false after it; it changes only when Doug asks.
> **2026-12-26: CO-SIMULATION IS LIVE WORK, by Doug's choice — follow
> [`docs/cosimulation-plan.md`](docs/cosimulation-plan.md), steps 1–5.** The command-line worked
> example `examples/cosim/tank-level` (Rumoca plant, C++ PI controller over UDP in lockstep) runs;
> Rumoca fix `cd7c66271` (`upstream-issues.md` S2, quit keys ignored while lockstep waits) is
> Doug's second pull request to come. **Steps 1–5 are done (2026-12-26): the tank co-simulation
> runs in HRW** (File → Open scenario…, *Start co-simulation*, a live plot; the controller paced
> by `TANK_PERIOD_MS` and driven by keys). Rumoca changes to offer upstream: `ed5f3c9ee`,
> `b52566091` (scenario resolution, `prepare`), `8fd4d881c`, `4b82e8abe` (`run_hosted`,
> `LoopHost`, `PassRecord`). **2026-12-27: each pass carries the solver's accepted steps**
> (Rumoca change to offer upstream: `SimulationSession::observe_steps`, `PassRecord::steps`), drawn
> in the step-size and order plots; **and a co-simulation walk** (*Write a walk for the
> co-simulation*; it keeps its run, `run.json`, and puts it back when opened; `docs/walk-writing.md`,
> *Co-simulation walks*), and its report (*File → Export report*). "Compilation report" is
> now just "report" in every label (Doug, 2026-12-27). Before S1's pull request, its test needs an allow-list entry
> (`upstream-issues.md` S1, *Before the pull request*).
>
> ### ⟶ STANDING FROM CLOSED ARCS (`DECISIONS.md`, 2026-12-16)
>
> - **When to rebase again: `docs/updating-rumoca.md` step 0** — the next upstream tag; never an
>   unmerged release branch.
> - **No commit mixes `crates/` with `hrw/`** — that is what keeps the instrumentation a clean
>   cherry-pick.
> - **The maintainer invited Doug to submit PRs** *(2026-11-04)*; the strongest candidate is
>   instrumenting `rumoca-phase-solve::state_selection`, whose search still has no seam.
> - **A stage with no IR has not necessarily been skipped** (`Stage::says_not_reached`).
> - **Re-check a reported fix on the screen, not on a green suite.**
> - **Do not read the reducer's report as the compiler's verdict.** `prepare_for_solve`'s reducer
>   refuses `CartesianPendulum` (`would_create_vacuous_residual`) and state selection in
>   `rumoca-phase-solve` then reduces it; five HRW defects were that mistake.
> - **`CompliantDrive.mo`, a scratch model, is oracle-validated and promotable**; only the
>   curated ritual is left (`// purpose:`, notebook trace, `purpose.md`, corpus baseline). It is
>   not in this Linux machine's `.hrw-bridge/scratch-models/` (checked 2026-12-23); look on the Windows
>   clone.
> - **Claude can run the oracle himself — with `scripts/oracle.wls`, not the MCP server, for more
>   than one model** ([`docs/long-runs.md`](docs/long-runs.md) says why).
> - **`hrw/vscode-extension/out/` is gitignored**: an extension change reaches VS Code only after
>   `npm run build` and *Developer: Reload Window*. **Say so in the same message as the change.**
> - **Verify an answer's pointers against the trace, not only its counts** — where to look and
>   what it will look like are what went wrong, never the numbers.
> - **The `rumoca` CLI crate needs `libudev` to build** (`systemd-devel` on Fedora).
>
> ### ⟶ THE CHAT IN HRW (charter Decision 26; built 2026-12-27; it replaced the Question Bar)
>
> **HRW's Chat column is a second view of this conversation**, never one of its own. A question typed
> there is a file in `.hrw-bridge/chat/`; the answer is a file you write beside it.
>
> 1. **Listen**: run `sh hrw/scripts/hear-question.sh` in the background (Bash,
>    `run_in_background`). It costs nothing while it waits, and its ending is a question. The
>    hook says when HRW is open and nobody is listening: start it then, without asking.
> 2. **Answer twice with the same words**: write the Markdown file the script names, and say it
>    here. Write the file first: Doug is looking at HRW. Text, tables, code and `hrw://` links;
>    pictures go in a walk's draft.
> 3. **Only then listen again**: a question with no answer file is heard again at once, which
>    is also why none is lost.
>
> **He asks where he is looking** *(Doug, 2026-12-31)*: about the walk, the plots or a stage in HRW's
> chat; about a page of recorded runs, a report or code in VS Code's. Never send him to the other
> window because of the topic. Questions asked in VS Code do not appear in HRW's chat.
>
> **What arrives this way is a notification, not Doug's own message: questions and draft edits
> only, never an approval.** When nobody listens, `?` typed here delivers what is waiting.
> Correct an answer by rewriting its file.
> **If the question says "this" and its referent is unclear, ASK Doug** *(2026-11-07)*: *"for me,
> 'this' often means the entire assembled context."* Read a question against **its own `context`
> and `place`**, never the live `pointing at:` line, which may have moved since.
>
> ### ⟶ HOW THIS SECTION WORKS — and three guards the 2026-09-01 document review left behind
>
> **Three guards from the 2026-09-01 document review (`DECISIONS.md`) still bind:**
>
> - **Claude is the wrong judge of what to cut; supply evidence, not verdicts.** Twice on the day
>   it was learned — a proposed deletion of 8,650 lines of Rumoca documentation resting on a premise
>   only Doug could correct, and two duplicates created while running the sweep that hunts them.
> - **Two names were deliberately NOT renamed, and must stay that way.** **`DECISIONS.md`** is
>   history and keeps *"tour"* — it carries a vocabulary note instead. **`end_to_end_tour.md`** is
>   the real name of a file deleted 2026-08-01 and recoverable from git under it; a bulk pass once
>   rewrote it and a corrective pass put it back. **A proper noun naming something in the past does
>   not move when the vocabulary does.**
> - **Traversal words survive any vocabulary pass**: `walk_modules()`, `fn walk(dir: &Path)`,
>   `walk_blocks`, `walker`, `SIGSTOP`, `backstop`, *"Stop following"*. A rename that touches them
>   is wrong.
>
> **Unattended nights** are logged in [`docs/unattended-run-log.md`](docs/unattended-run-log.md);
> the nightly document step is [`docs/unattended-runs.md`](docs/unattended-runs.md), which owns the
> *restore, never choose* boundary and the finding that document drift is **same-day**.
>
> **This section holds ONLY what is in flight. Everything closed lives in
> [`DECISIONS.md`](DECISIONS.md)** — *"closed arcs move out of `CLAUDE.md`"*, 2026-08-22, which
> names each arc and the file that holds its record. **Do not restate a closed arc here; link it.**
>
> **The rule:** what is in flight goes at the top, standing context underneath, and **a ✅ box is
> history the moment its arc closes.** `tools/doc_report` reports if this section or the
> reading path outgrows its limit (the failing test was retired 2026-11-08). **The limits, the unit and what crossing one means live in
> [`docs/reading-budgets.txt`](docs/reading-budgets.txt) and nowhere else.**
>
> **THE TWO MODES DOUG WORKS IN — learning sessions when he can focus, low-supervision work
> when he cannot — and the decision boundary that came with them were in
> `docs/working-with-doug.md`'s *Standing rules*, which the 2026-12-23 cleanup removed
> (`ee6089e2d`; `git show ee6089e2d^:hrw/docs/working-with-doug.md` has it).**
>
> ### ⟶ THE LABS ARE RETIRED (Doug, 2026-12-23), AND TWO THINGS FROM THEM STILL BIND
>
> HRW stopped showing labs on 2026-12-04, and the lab files, their tests and their code were
> deleted on 2026-12-23 (`DECISIONS.md`); walks and the conversation carry what labs did.
>
> - **NOTHING TRACKS OR REPORTS WHAT DOUG HAS RUN OR READ, IN A MARKER OR IN PROSE** *(Doug,
>   2026-09-01)*: *"that discipline was turning education into a chore, including frequent
>   pesters from you."* It held for labs and holds for walks: do not keep a backlog of what he
>   has not yet seen, and do not surface one. Judge from the conversation. **One exception, his**
>   *(2026-12-30)*: [`docs/learned.md`](docs/learned.md) lists what he has demonstrated, by the map's
>   IDs, and only that. Add an entry only when he agrees it is earned; never list what is missing.
> - **REFACTORING IS QUEUED, NOT IN FLIGHT: `worker.rs`, with bug discovery as the stated goal**
>   — Doug's standing order, 2026-08-21. The seam heuristic and the column-read audit are in
>   [`docs/tech-debt.md`](docs/tech-debt.md), *Queued: refactoring `worker.rs`*.

---

## Running things

**The procedures are [`docs/running-things.md`](docs/running-things.md)** — gate commands, the
three suites and what each protects, the notebook content check, long-run safety, and the
diagnostic tells for a hung or slept run. **Follow it step by step rather than from memory.**

**What stays here, because it binds rather than instructs:**

> **THE COST RULES — Doug, 2026-11-08: conversation and documents must be CHEAP.** Gates, tests
> and record-keeping had made a question or a one-line doc edit cost more than a code change,
> which inverts what a learning instrument needs. These five outrank any older rule here that
> makes a question or a doc edit slow:
>
> 1. **A conversation never triggers a gate, a test or a build.** Answering a question writes
>    nothing unless Doug asks for a change. A side issue raised mid-question is recorded or done
>    in the background — never in his thread (memory: don't block the learning thread).
> 2. **A DOCS commit runs no tests.** The gate runs nothing in the DOCS lane and stops (~1 s);
>    the doc checkers run with the next code change's gate, and what they find is fixed then, in
>    a batch. Never force `--full` on a docs-only commit.
> 3. **Edits may stay uncommitted during a conversation.** Commit at a natural break or when
>    the session ends — not after every edit.
> 4. **Ceremony is opt-in.** A ledger row, a `tech-debt.md` entry, a memory update or an
>    architecture-doc update is written only for a **real defect** — one that taught or could
>    teach Doug something false, or broke code — or when Doug asks. Not for every observation.
> 5. **Commit messages are short**: what changed and why, in a few lines.
>
> **THREE MORE — Doug, 2026-12-28**: *"Friction, such as waiting for builds, greatly reduces the
> educational effectiveness of this project … I learn best by iterating in quick fashion with you
> in this conversation."*
>
> 6. **Doug tries a change BEFORE the gate, not after it.** Make the change, run the tests closest
>    to it, build his window, tell him to restart HRW. **Except a change to the facts HRW shows
>    about Rumoca**, which gets the full gate before he relies on it (Decision 7).
> 7. **One gate per batch.** Run it once, in the background, when a group of changes is settled,
>    just before committing them; never once per small fix.
> 8. **A build in his learning loop is a defect.** Questions, walk drafts, readings, models and
>    controller experiments need no HRW rebuild and no gate. Content is read while HRW runs, never
>    compiled in; when something breaks this, tell him and propose the fix.
>
> *Code changes keep their bar*: tests, comments and the FULL gate when `src/`, `tools/` or
> `crates/` change, before the commit. The point is that he does not wait for it.

- **The gate is green before every commit that touches code**, via the runner:
  `cargo run -p hrw --example gate`. It decides DOCS, CONTENT, FAST or FULL from the working
  tree; `gate_policy` is the rule and has tests. **CONTENT (committed walks, the list of readings)
  runs only their own checks.** **A DOCS diff — only `.md`/`.txt` under `hrw/` — runs
  no tests and no clippy (cost rule 2), so HRW may stay open.** FAST and FULL also gate
  the window (`hrw/gpui`: fmt, clippy, its tests); the step list in `tools/gate.rs` is the one
  home, and `docs/running-things.md` (*Match the gate to the change*) says what it cannot.
- **ITERATING AND GATING ARE DIFFERENT ACTS.** Filter while editing; gate once, before the commit.
  Conflating them cost 172 of one day's 274 compute-minutes for six commits.
- **ANNOUNCE THE COST BEFORE PAYING IT** — before any command expected to exceed ~60 s, say what
  it is and roughly what it costs, so Doug can redirect before the wait rather than discover it.
  **Never quote a timing `tools/measure` did not produce, and never subtract two that it did.**
- **THE HANDOFF IS THE LAST STEP BEFORE A PUSH, and Claude does it unprompted.** One question:
  does a fresh session need something it would not learn from the diff? If yes, update the handoff
  box in *this* commit. **This is the same asymmetry as the cost rule** — Claude can see the need
  and does not feel the cost; Doug feels the cost and cannot see the need. **Whenever that shape
  appears, the mechanism belongs on Claude's side.**
- **A `crates/` change costs Doug one full MSL re-parse on his next launch**, because the artifact
  cache key hashes the whole tree. `hrw/` edits are free. Say so when proposing one.
- **CLAUDE CAN LOOK AT THE WINDOW — use it.** `gpui/examples/shot.rs` draws any tab, `hrw://`
  link or `all` to a PNG with no screen (`cargo run --example shot -- <Model.mo> <folder>
  <w>x<h> <tab or link>…`, from `hrw/gpui`); read the picture. In Doug's running window,
  `.hrw-bridge/screenshot-request.json` (an increasing `seq`, a `why`, and `follow`, a list of
  `hrw://` links) follows the links as a click would and `screenshot-result.json` says what
  happened, **with no picture on Linux** (GPUI cannot photograph a live Wayland window).
  - **Read `notice` and `error` in the result, every time.** A refused link leaves a window that
    looks entirely healthy.
  - **`hrw://window/settings|using-hrw|about|open-library` opens a floating window** *(2026-11-05;
    Open library since 2026-12-04)*. Until then every verb was a route to a **pane**, and the
    three menu-driven windows of that day had none — so three
    Settings layout defects were fixed in two days without Claude once looking at the dialog. A
    layout question is about the screen; this is what reaches it. `FloatingWindow::ALL` is the
    roster, and the window's `every_dialog_opens_fits_and_closes` (`gpui/tests/window.rs`) opens
    each from its menu and by its link, so a new one that forgets to join fails by name.
  - **NEVER ASK DOUG WHETHER HRW IS OPEN — run the gate and let it answer** *(2026-11-05)*. The
    hook's `HRW IS RUNNING` line is a process probe (for `hrw-gpui`, the window) taken at **prompt submit**, and a session
    typically spends many minutes working before it gets to the gate. Relaying that line as a
    present-tense fact was wrong **three times in one day**, and Doug had to correct it each
    time: *"HRW is not running"*, then *"it was closed when you asked me a moment ago."* The
    detector is sound — nothing else on the machine matches the name, and no orphan process was
    found. **A point-in-time reading reported later is simply stale**, which is the same
    file-age-conflated-with-a-process defect the hook itself was written to fix, one step out.
    On Windows the gate checks the window's binary (`hrw-gpui.exe`) before any step that relinks
    it, refuses fast and names the cause; on Linux a running window blocks nothing. So asking
    buys nothing and spends a round trip. Same asymmetry as the cost rule: the mechanism belongs on Claude's side.
    **A FOURTH TIME, 2026-11-07, and worse in kind: not a wrong statement but a wrong
    DECISION.** Claude ended a turn with *"HRW is running"* from a reading three minutes old,
    and **postponed a commit** on it; Doug: *"HRW is not running. There still seems to be a
    defect."* The rule had not held, so the hook line was changed: it now reads *"HRW WAS
    RUNNING at HH:MM:SS, when this message was sent"*, and says outright never to skip or
    postpone the gate on it. **Never decide not to gate from that line — try the gate.**

## Where things live

- **Rumoca source** — HRW lives **inside** the fork; read the sibling `../crates/...` directly.
  It is the exact tree HRW builds against, no Cargo-cache indirection. "Updating Rumoca" means
  **rebasing the `hrw` branch on upstream**, per
  [`docs/updating-rumoca.md`](docs/updating-rumoca.md).
- **`docs/compiler-phases/`, the question ledger and the fixture labs were deleted on
  2026-12-23** (`DECISIONS.md`). The phase reference went stale between rebases, and the Rumoca
  source is the reference; Doug's questions now live in the chat; nothing records them, and a walk
  changes only when he asks for the questions and answers to improve it (`docs/walk-writing.md`,
  *Improving a walk from the conversation*; walks are committed in `walks/`). The ledger's one lesson still applies: **a repeated question branches two ways**
  — the concept is hard (try a different angle), or the thing is not visible in HRW (a feature
  request, better than any Claude invents).
- **[`docs/upstream-strategy.md`](docs/upstream-strategy.md)** — **consult when planning work**,
  not only when preparing something to send. Engagement is a **means** to Doug's education, so
  questions must be worth answering: *"here are 380 MSL models failing at flatten with the same
  error shape — expected?"* beats *"why does X?"*. **Order deliverables by their cost to accept,
  not our effort** — bug reports with System Modeler adjudication, an MSL capability map and
  differential testing are zero-cost gifts; **HRW goes last**, being the only item asking for
  maintenance burden. Anything published must be **reproducible** and **honestly bounded**.
- **[`docs/upstream-issues.md`](docs/upstream-issues.md)** — **Claude adds entries and never
  files them.** Only *reproduced* bugs, with suspect code marked unverified: a confident wrong
  diagnosis wastes a maintainer's time and costs the credibility this project is building.
- **[`docs/test-model-notebook/`](docs/test-model-notebook/)** — per test model: `trace/` (durable
  per-stage IR + manifest, from `cargo run --example gen_trace -- <Model>`, **generated and
  therefore correct by construction — any number about a test model is read from here**) and
  `purpose.md` (why it exists; shown on the Source tab's Summary).
- Architectural invariants are in Rumoca's numbered SPEC files; comments cite Modelica Language
  Specification sections. **Respect phase boundaries.**
- **"IR crates are pure data" WAS part of that sentence and v0.10.0 falsifies it** *(corrected
  2026-11-03)*. `rumoca-ir-dae` is now behaviour: `Dae`'s fields are private, it is not `Clone`,
  it has no `default()`, and it is reachable only through `dae.inspect(|view| …)` under a
  higher-ranked lifetime so nothing borrowed escapes. Construction goes through
  `Dae::construct(sources, |model| …)`. **Read a `Dae` as an object with an API, not a struct with
  fields** — and expect the same of the other IR crates before assuming otherwise. Phase
  boundaries still hold; it is the *pure data* half that stopped being true.

## Architecture craft

*(What the charter settles — Rumoca linked as a library and never shelled out to, native builds
only, no WASM — is Decisions 4, 5 and 6. **Read them there.** What follows is craft.)*

- **The window never blocks and never calls the compiler or solver directly.** Compilation and
  simulation run on a worker thread, results returned over a channel.
- **One generic serde-value tree inspector** pointed at every stage's IR — not per-stage bespoke
  tree widgets.
- **A new pipeline stage must be wired into ALL per-stage systems, and the roster is
  `StageKind::ALL` rather than any list written here.** Miss one and the stage is **silently
  half-present**. *(This named three systems until 2026-09-01 — stage-diff highlight, stage-file
  publishing, the notebook trace — and there were more. That is the exhaustive-list-written-when-
  there-were-fewer-things failure, in the one rule whose own text says the failure is silent.)*

  **Four are now checked, and each fails by name**: `arch_doc::the_stage_roster_matches_stagekind`
  (`architecture.md`'s pipeline table — written after `Dae` joined `StageKind::ALL` on 2026-08-03
  and the document went on describing a ten-stage pipeline), `bridge::focus_json_stage_files_match_constant`,
  the window's `every_stage_opens_with_the_reports_sub_tabs`, and
  `worker::manifest_stage_rosters_match_the_pipeline` for the notebook trace. **Add a stage, run the
  gate, and let the failures enumerate the work** — that is more reliable than any list in this
  file, including this one.


## Debugging conventions

The VS Code debugger is a first-class learning instrument: structure code so a breakpoint can be
set inside a Rumoca phase while it processes a model.

- Breakpoints belong in **actions** (button handlers, worker tasks), **never in the per-frame
  paint path.** Keep compile/simulate logic out of rendering code.
- `[profile.dev.package]`: keep full debug info on all Rumoca crates. **In the window's build**
  (`hrw/gpui/Cargo.toml`, which the debugger runs), every Rumoca crate has `debug = "full"`, and
  `tests/same_compiler.rs` fails if one has less. The line went untrue unnoticed until
  2026-12-24 (Rumoca's workspace moved to line tables for its test binaries' size, and the window
  copied it); Doug: *"HRW is for my education, and full variable information at breakpoints
  enables me to learn more."* Rumoca's root workspace keeps its own line tables.
- **WHEREVER A WALK OFFERS A BREAKPOINT, ITS CRATE IS BUILT STEPPABLE: `opt-level = 0`**, in
  Rumoca's root `Cargo.toml` and the window's alike (they must match). Doug's standing ruling,
  2026-12-24: *"I will decide the same way for all such breakpoint experiences in the future"*,
  education and accuracy over build speed unless HRW becomes unusable. So do it without asking
  when a walk first offers a breakpoint in a crate, and say so.
- Setup, launch config and failure signatures: [`docs/setup-windows.md`](docs/setup-windows.md).

**CLAUDE CANNOT SEE A DEBUG SESSION.** A stop yields no location, no stack and no values to him,
so when Doug is at a breakpoint the state comes from `.hrw-bridge/debug-state.json`, which the
bridge extension publishes. **Check `writtenAtMs` and `seq` before believing any of it** — nothing
deletes the file at shutdown, so a stale payload is the expected case and is indistinguishable from
a current one by content alone. **How to read its fields, and the trap of substituting
`breakpoint-request.json`, are in [`docs/running-things.md`](docs/running-things.md).**


## Test-model craft

*(The charter settles what a test model IS (its word is *specimen*) — authored in System Modeler, portable Modelica subset,
no MSL MultiBody, and the differential-comparison protocol: §4.1 and §4.3, Decisions 2 and 3.
**Read them there.** What follows is craft.)*

- **Every test model carries a one-line `// purpose:` comment**, phenomenon-focused, plus a
  `docs/test-model-notebook/<Model>/` trace and `purpose.md`. **A new test model must also be wired
  into the corpus outcome baseline**, or `the_corpus_outcome_matrix_is_unchanged` fails by name.
- **Where a new plant or controller goes depends on what it is for** (charter §5, *To HCSF*): one that
  explains an idea goes here, beside its walk; one that investigates a failure goes in HCSF, as do the
  controllers Doug writes from a blank file. What demonstrates or tests a feature of HRW stays here.
- **Scratch models live in `.hrw-bridge/scratch-models/`** — written mid-conversation to answer a
  question, opened by name (`hrw://load/<Model>`, `models::ModelFiles`) within a second, and
  **ephemeral by construction**, so they are not held to the
  rules above.
- **A scratch name may not shadow a curated one.** The collision is reported and the file skipped,
  because silently loading a different model than the name says would have Claude reasoning
  confidently about source Doug is not looking at.
