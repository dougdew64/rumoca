# CLAUDE.md — HRW Observatory

**Purpose:** the rules that bind, what is being worked on now, and where everything else lives.
**Status:** authority. **The one file to read at session start.**
**Read when:** every session, first.

Rust/egui observatory for studying the Rumoca Modelica compiler.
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
  [`docs/vvuq-programme.md`](docs/vvuq-programme.md)** — three gaps, five stages, the standards
  roster. **Read it before choosing what to work on next**, and note Decision 17 is a
  tie-breaker among options already equal on learning value, never a licence on its own.
  **Scenario validation is a chain, not run analysis** — operating domain (ISO 34503),
  scenario selection and coverage (ISO 34502), acceptance criteria, the safety case (UL 4600) —
  and the programme carries it, with the standards for **robots** (ISO 10218, ISO/TS 15066,
  ANSI/A3 R15.08) beside the automotive ones. Cite standards from that roster, not from here.
- **Decades of C/C++/Java, new to Rust and egui — and TRANSLATE TO CONTEMPORARY C++, not Java**
  *(2026-09-20; he is ramping up on C++17/20/23 and no longer writes Java)*. The gap is *idiom*,
  not concepts, and modern C++ is the closer target: `Option` ≈ `std::optional`, `Result` ≈
  `std::expected`, data-carrying `enum` ≈ `std::variant`, static traits ≈ **concepts**, `dyn`
  ≈ `virtual`, iterator chains ≈ **ranges**, ownership ≈ RAII + move with the compiler
  enforcing it. **Lifetimes have no analogue and are the one genuinely new thing.**
- **BUT NOT NEW TO COMPILERS' BACK HALF — he built one** *(2026-09-19)*. At Caterpillar he
  shipped **DAE export + a generated C solver + a Simulation S-Function for dSPACE HIL rigs**,
  still in production after fifteen years. **So "frame compiler concepts as introductions" is
  half wrong**: DAE, integration, codegen, real-time and co-simulation are **reminders**;
  parse/flatten/connection semantics, matching/BLT/Tarjan are **introductions**; and index
  reduction is **motivation familiar, mechanism new** — he consumed Pantelides output and did
  not implement it. **He did not author plant models**, so domain physics is still a real gap.
  The table is in [`docs/working-with-doug.md`](docs/working-with-doug.md).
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

**ACCURACY IS THE PRECONDITION OF EDUCATION AND OUTRANKS EVERYTHING** — features, polish,
performance, and the cost of a change to the Rumoca crates. **This is charter Decision 7 and only
the charter states it**; read it there rather than any summary. What follows here is operational:
what the charter does *not* say.

**A STAGE'S OUTCOME IS A CLAIM TOO: `Outcome::Failed` means "the pipeline stopped here", so at most
ONE stage per compile may carry it.** Four sites once painted whole runs of stages `Failed` for a
single stop; `the_corpus_outcome_matrix_is_unchanged` pins it now.

**"REPLAY" MEANS THREE THINGS AND ONLY ONE IS FORBIDDEN — judge by where the frames came from,
never by the word.** **Playback** of frames recorded during the real compile is the animation
feature and is **correct** (`CompileFrames`). **A live debug session** genuinely re-runs a phase
because that is what was asked for (`PendingLiveDebug::Reduction`) and must not be "fixed".
**Re-execution presented as the compile** is the fiction, and it is gone. *(Twice this has
threatened a working feature: a session reads "the reduction replay" in a lab and either deletes
something correct or — the silent case — concludes the fictions were dealt with and stops looking.)*

**AND A THIRD WAY A LIVE PATH CAN GO, WHICH IS NEITHER OF THOSE — the phase it re-ran stops
existing.** This rule named the PreLowering live-debug variant as its example of the legitimate kind
until 2026-11-03, when that variant was deleted, and `qualified_citations_resolve` caught the dead
pointer — which is why the name appears here in plain text: it is history, not something to follow.
**Read that deletion as the narrow thing it was**: `pre()` lowering's live path re-ran
`to_dae_with_options_traced`, which 0.10.0 does not have, and no seam inside `Dae::construct`
exists to replace it — so there was no session to offer, and a Debug button that arms a breakpoint
and reports nothing is a false affordance. **It is not a precedent for the surviving four**, each of
which re-runs a phase that still exists and must not be "fixed". `docs/tech-debt.md` carries the
account, and `playback::tests_animated_contract::only_the_views_with_a_live_path_report_a_live_session`
is what forced the choice rather than leaving a stub.

**AND THE FOURTH WAY, WHICH IS THE ONE TO REACH FOR FIRST: INSTRUMENT RUMOCA INSTEAD OF DELETING
THE PATH** *(2026-11-04)*. `PendingLiveDebug::Reduction` — the example named two paragraphs up as
the legitimate kind — spent a day in **exactly the state PreLowering had been in**: `start_live`
returning `None` unconditionally, a Debug button arming a breakpoint and reporting nothing. The
PreLowering precedent fits it perfectly and the conclusion would have been wrong. `watch_prepare_for_solve`
now exists in `rumoca-phase-structural` (additive, observation-only, one trait and one function),
and the path is real.

**So the test is not "does the phase still exist" but "can a seam exist".** PreLowering had none —
no point inside `Dae::construct` to stand at. Reduction's was merely *private*, which is a
different fact wearing the same symptom, and the workspace `CLAUDE.md` prices that trade already:
*"it is much better to defend a rumoca api change to the repo maintainers than to defend
replays."* **Check which of the two you have before applying the deletion precedent**, because
from the HRW side they look identical.

**A LARGE GREEN RESULT COVERS THE TERRITORY IT MEASURED AND NO MORE, WHILE THE CONFIDENCE IT
PRODUCES DOES NOT KNOW THAT.** 2,614 green fidelity rows could not have caught one of the fictions,
because every check asked about a **noun** and every fiction was a **verb**. **And 2026-09-01 added
a second instance: the FULL gate passed — 915 tests — while `CLAUDE.md` carried five broken links
to a directory the rename had moved.** Nothing resolves this file's markdown links. **Before citing
a green run as evidence, say what it measured.**

**AND A THIRD KIND, 2026-09-02, WHICH IS NOT "THE CHECK DID NOT RUN" BUT "NO CHECK COULD HAVE
EXISTED": NOTHING COMPARES A LABEL AGAINST ITS MEANING.** `events_to_json` published Rumoca's
`synthetic_root_conditions` as `zero_crossing_conditions`, so `BouncingBall` showed **0** — a
bouncing ball apparently detecting no contact. **Every value was correct for three weeks.** The
fidelity sweep compares structures, the notebook check compares values, and both were right; the
defect lived entirely in a name. It reached three labs and an `upstream-issues.md` entry written to
be filed before Doug said *"accuracy is a requirement, verify."*

**So when HRW renames a field it read from Rumoca, that rename is a CLAIM** — and the cheapest
defence is not to make one. **Publish Rumoca's own names**; where a friendlier label is genuinely
wanted, put it in the prose beside the value, never in place of it.


**When accuracy needs a Rumoca change, the change is the cheap option** — see *a quality bar can
become a discouragement*, below, which carries the account.

**The gates, commit split, dependency rule and rebase triggers are procedure** —
[`docs/running-things.md`](docs/running-things.md), *Touching a Rumoca crate*. **That instrumentation
must stay additive, observation-only and upstreamable is settled** by the workspace-root `CLAUDE.md`
and [`docs/upstream-strategy.md`](docs/upstream-strategy.md); do not restate it here.

**WHEN YOU WRITE A MEMORY, NAME WHERE IT BELONGS IN THE REPO — and charter Decision 11 answers
that**: Doug's decisions to the charter, Claude's craft here, procedure to `running-things.md`,
history to `DECISIONS.md`. **If a fact has no home in the repository, that is the finding.**

**The memory store does not survive a clone.** It lives outside the repo, keyed to the project's
filesystem *path*, so a different machine **or a different clone path** loses all of it — and Doug
switches machines twice a week. **Writing a memory feels like recording something**; the write
succeeds, and the loss happens later, on a machine where nobody is looking.

**THE MUST-FIRE RULE.** Any code whose job is to *report* something gets a test proving it
reports; **silence must be a failure, never a pass.** Its absence makes a change incomplete.
All seven silent bugs of 2026-08-01 were observers that looked like they worked: a dead column,
an array argument collapsed by `powershell -File`, an `eprintln!` swallowed by HRW's own
fd-level `OutputCapture`, a rate limiter gating its own first fire, an announcement silent when
work was pending by absence. `fidelity.rs` had this discipline
(`each_invariant_catches_its_own_violation`); the tooling around it did not.

**"REPORTER" HAS WIDENED TWICE, AND THE SECOND TIME WAS 2026-09-01.** It began as *code*, then the
Context Bar showed that **a pane is a reporter**. Then a **document** proved to be one: `CLAUDE.md`
carried five broken links through a FULL gate because nothing resolves this file's markdown links,
while `fixture_lab_links_all_resolve` covers the labs. **A document that cites is reporting, and an
unresolved citation is silence passing.** Expect the noun to widen again rather than treating the
current list as the boundary.

**A PANE IS A REPORTER TOO, so a new pane that reports something ships with a headless
test** (added 2026-08-01). The Context Bar showed three true things and silently omitted a
fourth — the background — for weeks, because **a partial report leaves no gap where the
missing part was**: everything on screen was correct. Doug caught it; nothing could have.
Retrofitting the existing panes is logged in [`docs/tech-debt.md`](docs/tech-debt.md) ("UI
testing debt"), which also records what `egui_kittest` genuinely cannot reach — **two
surfaces**: `incidence_view.rs` cells and `spyplot.rs`. The animations *are* testable.
**Not growing the debt is free.**

**WHEN A NULL RESULT IS ABOUT TO BECOME "THIS CANNOT BE TESTED", CHECK WHETHER EVERY PROBE WAS
AIMED AT THE SAME LEVEL.** Three null results inside one widget became a property of the widget and
stopped anyone looking for eight days; a claim about the **pixels** was read as a claim about the
**panes**, and `matrix_panes.rs` had six tests available the whole time it was filed as untestable.
**A wrong *negative* is the error nobody catches, because acting on it means not looking.**

**AND THE CHEAPEST DRESS IT WEARS IS A FILTERED GREP** *(2026-09-04)*. Claude reported that the
simulation plot did not honour the follow, from `grep "tracked" | grep -iE "plot|sim"` — which
demands both terms on **one line**. The feature was there and had been: the binding is `let
tracked = self.tracked_identifier;`, carrying neither word, and the empty result read as absence.
Doug had nothing followed at the time, so the screen agreed. **A second filter is a claim that
the thing you seek and the word you chose share a line**, which for a binding is usually false —
so grep the symbol alone and read the hits, or grep the file.

**Two scroll-area rules, each with a test that carries its own account:** a scroll axis is a claim
about how a widget negotiates size with its **parent**
(`ui_tests::the_left_panel_content_never_detaches_from_the_divider`), and **never nest a vertical
scroll area inside one** — the parent owns the scrolling and the height (`playback::tests_layout`).

**AND A STANDING LIMIT ON WHAT CLAUDE CAN VERIFY AT ALL, which is not a fact about scroll areas.**
Both of those were **reported by Doug, not caught by a test**, and neither is visible to
`egui_kittest` — **a clipped child is still in the accessibility tree**, so a widget can be
correct in the tree and wrong on the screen. **Where that is true, his report *is* the
verification**, and there is no test to write instead.

**SO MINE THE REPORT FOR ITS CONSTRAINING NOUN BEFORE REACHING FOR A MECHANISM** *(2026-09-04)*.
An autoplay flash was chased through a plausible and interesting cause — two document halves
colliding on egui ids, which egui turns out not to warn about — and cost a commit that had to say
outright it had not fixed the reported thing. Doug's next sentence contained the answer: *"a
different scroll position being temporarily rendered."* **A pane showing the wrong OFFSET is a far
smaller hypothesis space than a pane rendering wrongly**, and once that was the subject the
diagnosis took one read. Ask what noun he named — an offset, a colour, a width, an order — and
start there, because he is describing the symptom from the only vantage point that can see it.

**AND MEASURE THE UNIT HE IS DESCRIBING, WHICH IS THE MOST REPEATED MISTAKE OF 2026-09-04 —
four times in one day.** Each was a true measurement of the wrong thing, reported as if it
settled his question: an Answer's claim checked against the committed notebook rather than
`.hrw-bridge/stages/`, the file the pane is actually fed; `frameCount` reporting what was
*requested* of the debug adapter rather than what *exists*; pointers verified to **resolve** in
the IR and reported as though that settled whether clicking them **does** anything; and
multi-link lines counted in the *source* when he was describing lines as *rendered*. **A green
measurement of a sibling artifact is the most convincing way to be wrong here**, because
nothing in it is false. Name the artifact and the unit before believing the number.

**It is the same boundary as *effectiveness is Doug's*, reached from the tooling side rather than
the pedagogical one.** Expect it wherever the question is *what did it look like* rather than *what
did it contain* — layout, legibility, whether an animation reads as a search. **Say which parts of
a report are test-verified and which are only reasoned**, rather than letting a green run imply
more than it measured.


**A RULE IS ALSO A CLAIM ABOUT ITS SCOPE, and stating what it does NOT forbid costs one clause.**
This is the repository's most frequent failure — a statement true in one domain, applied in a wider
one — and every instance would have been safe with one such sentence. The template is proven:
*"REPLAY means two things, and only one is forbidden"* was written precisely so a later session
would not delete a working feature.

**And the interpretive half, for when a rule is already written badly: a policy blocking something
obviously valuable and zero-risk is evidence about the POLICY, not about the action.** Stop and
re-read the rule before abandoning the move.

**A QUALITY BAR CAN BECOME A DISCOURAGEMENT, and the fix is to price it out loud.** A rule shapes
behaviour by making one option feel illegitimate, whatever it says — the Rumoca instrumentation
checklist did it for weeks, until Doug priced it: *"it is much better to defend a rumoca api change
to the repo maintainers than to defend replays."* The work landed in two days. **It was unpriced,
not difficult.**


**INSERT A TEST AFTER A FUNCTION'S CLOSING BRACE, never before its `fn` line** — anything placed
between a doc comment and its item is adopted by the wrong one, and the old function silently
stops being a test. The history and the mechanism are on
`doc_citations::no_function_has_two_test_attributes`, which catches it (its companion ratchet,
`no_doc_block_gains_a_second_summary`, was retired 2026-11-08).

**BITTEN EIGHT TIMES, FIVE OF THEM ON 2026-09-04 ALONE — so the rule is not the gap, the ANCHOR
is.** Every instance came from anchoring an edit on the text being inserted *before*: `#[test]`,
or the `fn` line. Both sit **below** the neighbour's doc comment, so matching them puts the new
item inside it. **Anchor on the preceding item's closing brace instead** — `    }` plus the blank
line — which is the one position that cannot be inside anything. The checkers catch it every
time, so the cost is a red gate rather than a silent defect; it is still five gate runs.

**A CHECKER RETIRES THE PROSE IT REPLACES** *(2026-08-22)*. When a rule becomes a test, the prose
here shrinks to **one sentence and a pointer at the test** — the reasoning belongs on that test's
doc comment, beside the code enforcing it, where it cannot drift. This paragraph paid for itself
that way: `no_function_has_two_test_attributes` and `claims_of_absence_are_still_true` already
carried their histories, so the copies here became pointers.

**OPEN THE TEST AND CHECK THAT IT ACTUALLY CARRIES THE ACCOUNT BEFORE SHRINKING THE PROSE**
*(2026-09-01)*. A named test is not evidence that the reasoning lives there. Must-fire's account was
nearly deleted on that assumption, and
`each_invariant_catches_its_own_violation`'s doc comment turns out to be three lines about its own
case, saying nothing about the seven silent bugs. **Unverified, this rule licenses deleting the only
copy** — which is the one failure it exists to prevent.

**GENERALISED 2026-08-31 — ONE HOME PER FACT, whether or not a checker exists.** Doug: *"when
attempting to make sense of all of these rules, you seem to struggle with conflicts."* Of seven
contradictions found that day, **none was a disagreement about what he wants** — five were stale
copies, two were dropped scopes. **The rules do not conflict; copies of them fall out of date.**
And spread predicts drift: *gate* was discussed in 7 of 7 governing documents and caused three of
the findings, while *never push* lives in one and has never drifted.

- **Compress by DE-DUPLICATION, never truncation.** A rule's single statement keeps its scope and
  its non-forbiddings — terse rules have failed here repeatedly. What goes is its *second* copy.
- **An ACTOR may state what it must do; it may not restate WHY the rule is what it is.**
  `unattended-runs.md` keeps what a night does at a ceiling and lost the derivation of the ceiling.
- **Counting mentions overstates duplication.** Three of four "ceiling" hits were unrelated senses.
  Only reading finds it, which is a limit on the nightly sweep, not a task for it.
- **A DUPLICATE IS MOST OFTEN BORN WHILE REMOVING ONE** *(2026-09-01, twice in one session)*. Cutting
  a rule from one place, Claude restates it in the place he is writing rather than pointing at where
  it already lives — the quality-bar rule and the violability rule both went that way, each within an
  hour of the sweep that was hunting exactly this. **The move is always a pointer, never a
  restatement**, and the moment to check is when prose is being *moved*, not when it is being added.

**The forcing function is a report, not a failing test** — the limits in
[`docs/reading-budgets.txt`](docs/reading-budgets.txt), watched by `examples/doc_report` (the test
that failed on them was retired 2026-11-08) — **and a pointer must resolve** (`doc_citations::qualified_citations_resolve`), which is what makes
this safe against a rename.

**EDIT FILES WITH THE EDIT/WRITE TOOLS. Do not generate source text through a shell.** Three
separate corruptions on 2026-08-01 share this one root, and they were *silent* — the tool
reported success every time:

- **Shell quoting ate content.** `python -c "…"` in Bash: backticks became command
  substitution and swallowed two file paths, including the one pointer that made a memory
  useful. Never route content containing backticks, `$` or backslashes through `-c` or a
  heredoc.
- **Escapes leaked one language into another.** Generating Rust from Python string literals
  put a literal `\u{2014}` into comment text. Content must be **literal in the tool call**, not
  a string inside a string.
- **Line arithmetic stole an attribute.** Inserting by index instead of by seen context put a
  test between a doc comment and its `fn`, silently un-testing a regression guard.

**A generator script is the exception, not the tool of choice.** When one is genuinely warranted,
write it with the Write tool and run it by path — that pattern never produced shell corruption. And
**read back anything a shell wrote.** *(Validated 2026-09-01 by the tour → lab rename, which
genuinely warranted five: reading back is what caught a falsified historical filename and three
mangled quotations.)*

**The corruption is a habit that operates on small files too.** A large file *pressures* Claude
toward generators, but the memory case was a single short file. **Do not treat file size as the
risk factor**, and do not offer this rule as an argument for a refactor — that justification is
charter Decision 12(b), and it does not need the help.

**DO NOT COMMIT TROUBLESHOOTING INSTRUMENTATION, AND DO NOT CALL AN UNCONFIRMED FIX A FIX**
*(Doug, 2026-08-03, after the LHS-width episode)*. Ten commits went into one 40 %-width bug:
**two were pure instrumentation and four were fixes that did not work.**

- **A probe lives in the working tree until it earns permanence.** It reaches Doug's running
  app by being *edited* — he builds from the tree — so committing adds nothing and pushing adds
  less. Commit it only once it is something the repository should keep, and say why.
- **A fix that cannot be reproduced locally is a hypothesis.** Say so in the subject line, not
  three paragraphs down. Four of those commits read as fixes and were not.

**The cost is not tidiness.** This repository is **public**, and `docs/upstream-strategy.md`
stakes Doug's credibility with Rumoca maintainers on work that is *reproducible and honestly
bounded*. A log showing six superseded commits for one bug reads as thrashing, whatever the
messages say. The failure was applying a work-product ritual — green suite, commit, push — to a
probe, using *"is this verified?"* as the test instead of *"should the repository keep this?"*

**THE QUESTION APPLIES TO SCRIPTS AND ONE-OFF TOOLING TOO, and it went unasked on 2026-09-01.**
Five generator scripts were written for the tour → lab rename and all five committed without the
test ever being applied. **They probably do earn permanence** — a rename of that shape recurs, and
they are the record of exactly what was substituted and what was deliberately protected. **The
defect is that the question was never asked**, which is the rule firing and Claude not hearing it.
**Ask it out loud for anything single-use before committing it.**

**TAG A CLAIM OF ABSENCE, or it rots unnoticed.** The must-fire rule pointed at silence; this
is the same principle pointed at **absence**. When a document says something is not built,
tag it so the claim is checkable:

```markdown
Sorting the corpus is not built. <!-- unbuilt: survey::sort_rows -->
```

**Name the symbol as it will actually be spelled**, because the mechanism only fires when the
target *does* resolve — **a misspelled target is silently permanent**, and a tag that resolves
nothing is indistinguishable from a claim that is still true. `doc_citations::claims_of_absence_are_still_true`
fails if the target resolves; its doc comment carries the four stale cases and why a wrong
*negative* is the error nobody catches. Coverage is expected to be low — tag when you write the
claim, the way provenance tags do.

**AND A TAG ON WORK THAT MUST NOT BE DONE IS DELETED, NOT KEPT** *(2026-09-01)*. `unbuilt:` exists
to **invite** a later session to build the thing, so an absence tag on something ruled out is a
recruitment notice. `last_walked` marked the absence of walk-tracking derived from the action
trail — work Doug had by then retired twice — and it went with the paragraph carrying it.
**When a claim of absence becomes a claim of prohibition, the tag is the wrong instrument.**

**WHEN TO REFACTOR is charter Decision 12(b)** — Claude's comprehension, his ability to
maintain, or testability, and **never a line count.** The three complexity lints are declined
for that reason (`hrw/Cargo.toml` carries it).

### DEFAULT TO TEACHING, NOT TO BUILDING — a standing instruction, not a mood

**Doug, 2026-08-08:** *"I will finally begin a serious walk through the labs and try to shift our
conversation to be about my education rather than about HRW features."* The reason: building
features had crowded out the learning they exist to serve, and a session that produces no
learning has missed its purpose however much code it ships.

**When Doug reports something during a lab session, the first question is *"what does this teach,
and is it true?"*** — not *"what should we build?"* A feature is warranted when it unblocks the
learning; [`docs/ideas.md`](docs/ideas.md) is where the rest goes. **Treat an hour of HRW polish
during a session as a cost** — and charter Decision 14 raised that cost rather than lowering it,
because the hour now competes with an exchange that teaches directly.

**Neither the labs nor the UI are fundamental — the mathematics as Rumoca implements it is.** So
a mismatch may be fixed by changing the *pane*, and on 2026-08-13 one was. But **labels must
expose Rumoca's structure, not a pedagogically convenient one**; when prose and pane disagree,
**Rumoca is the arbiter.**

**AN ANSWER IS A PRIMARY ARTIFACT OF HRW'S PURPOSE, SO NOTHING MAY TAX IT** *(Doug,
2026-11-05)*: *"One of the ways that HRW helps me to learn is to serve as a platform for your
answers… I am concerned about such authoring guidance interfering with your ability to provide
good answers. Also, the latency for your answers is way too long. If anything, we need to find
ways to reduce that latency."*

**This decided the removal of the Play button** (`DECISIONS.md`, same day). A recording feature
had produced a defect, the defect had produced an authoring rule for Answers, and the rule was
the thing he objected to — a feature with no educational purpose constraining the one artifact
that has nothing else. **So an authoring rule on Answers now needs a reason beyond "the labs
have one", and a feature that imposes one is suspect rather than the rule being justified.**
*(The no-bold rule is the worked example: it was derived for Answers from a lab ruling, by
sound argument, and was still wrong. `docs/fixture-labs/README.md` carries why.)*

**And latency is a cost to minimise, not a neutral.** Most of it is fact-gathering, which is the
value; the waste is verification ritual. *(Both paragraphs were written about the HRW Answer,
which was removed 2026-11-07 along with its checker, `examples/check_answer`; they hold
unchanged for an answer on the platform. The node-link checker survives as `node_link_check`,
for the fixture labs.)*

**ANSWERS ARE GIVEN ON THE ANSWERING PLATFORM, NEVER IN HRW — AND CLAUDE CHOOSES THE SURFACE.**
Doug, 2026-11-07: *"When answering questions, you are free to use this chat window, a VS code tab,
System Modeler or Wolfram Desktop in whichever way you believe would be most effective."* **Any of
the four, alone or combined, chosen by what will teach best — no surface is a default to depart
from with permission.** A sentence in the chat; a derivation in a tab where the mathematics
renders; a run in System Modeler; a computation in Wolfram Desktop. **Committing an answer into the
repository stays his call.** *(This said "chat text by default; a richer VS Code tab when he asks"
for one morning — narrower than his ruling, and Claude's own wording.)*

**The division behind it is charter Decision 19** (ratified 2026-11-07): HRW causes questions;
VS Code (the hub), System Modeler and Wolfram Desktop answer them; the conversation controls them.
**Read it there.** Why his 2026-09-02 *"answer through HRW"* ruling lost is in `DECISIONS.md`.

**What survives of the old rule is its TELL, pointed somewhere new, and it is still silent when it
fails.** A text-only answer looks finished even when a pane would have shown the thing — Doug gets
a good answer and neither of us notices. So **when an answer wants a pane, drive HRW there**
through the request channel (a `follow` list of `hrw://` links in `screenshot-request.json`)
rather than describing the click. **The link forms are `app.rs`'s `parse_hrw_link`, which is the
roster** — read the match rather than any count here. The recorded instance is 2026-09-02, an
answer that said *"worth asking System Modeler"* when `hrw://systemmodeler/` exists.
**Describing an action HRW can perform is still the tell.**

**WHEN DOUG CORRECTS AN ANSWER, EDIT THE ANSWER — do not reply in chat and leave it standing.**
**Since 2026-11-07 "the answer" is the rich answer in its VS Code tab**, which Doug iterates on
in place; the rule is unchanged, only where the document lives.
*(Doug named this 2026-09-02: "it is great that you are iteratively improving your answer rather
than creating a sort of conversational thread which follows your original answer.")* **This is a
third reason an Answer earns its place**, beside *richer than text* and *a route through panes*:
a chat thread accretes, so the wrong original stays at the top and the reader reconstructs the
truth from four messages, while **the Answer simply becomes right.**

**The failure is silent in this project's usual way**: replying *"you're right, it's actually X"*
leaves a document asserting something false, with the correction in a conversation that scrolls
away — which is the same reason the *why* must live in the repository. Today's Answer took four
corrections and stayed one document.

**ORDER THE LINKS: A LOAD COMES FIRST.** `source`, `follow`, `stage/node`, `stage/frame`,
`stage/equation` and `SwitchStage` all **require a loaded specimen** — with none, HRW refuses rather
than half-applying, because a pending state would fire later and send the reader somewhere no link
pointed. **The same Answer put two specimen-requiring links above its first `load`**, so the first
two things Doug could click were guaranteed to be refused, and he reported them as broken.

**That report is the third of its kind, and every time the reason was on screen.** A refused link
notifies in the **status bar**, which reads as *nothing happened* to anyone not looking there — the
observation the labs' *an expectation must say WHERE to look* rule is built from. **Say it in the
answer, wherever it is given**, once, near the first link.

**When a 🎯 capture arrives, locate the passage in the file the capture names.** The emitted text
is what the pane *rendered*, so it will not match the markdown byte-for-byte.

**AND WHEN NO CAPTURE ARRIVES, SAY SO RATHER THAN GUESSING WHICH PASSAGE WAS MEANT** *(2026-09-01)*.
The hook reports the state on every prompt, including *"`focus.json` predates this HRW session"* —
**that line is information, not noise.** Asked to explain "this statement" with nothing captured,
reporting the absence and naming the likely candidates costs one exchange; guessing wrong costs an
explanation of the wrong sentence, which Doug has no reason to suspect.

**The rest is owned elsewhere and must not be restated here** — prose runs only to the first
prediction, and one lab at a time ([`docs/fixture-labs/README.md`](docs/fixture-labs/README.md));
concepts now, details later, and the two things Claude cannot judge
([`docs/working-with-doug.md`](docs/working-with-doug.md)).

### Two signals that a file has outgrown what Claude can hold

**State the trigger as "exceeds what Claude can hold, WITH DEFECTS TO SHOW FOR IT", never as
"large".** Size is the heuristic this policy exists to refuse: it would equally have licensed
splitting `worker.rs`, which was larger throughout the `app.rs` arc, caused none of the trouble,
and whose production code is still one file. The arc's record is
[`docs/app-split-plan.md`](docs/app-split-plan.md).

**Handoff frequency is the second signal, and it MEASURES rather than triggers.** A model change
and a file growing cannot be told apart by counting handoffs, so use it only across a stable model
and **say which model when recording a count.** **Claude has no reliable introspective access to
his own context size and must not estimate one** — that number belongs to the tooling.


**The human reader is Doug, and he named two scenarios** *(2026-08-05)* that pull in opposite
directions, so the policy is **two-tier**.

**Scenario 1 — he reads to understand and asks.** *"so long as you can answer my questions about
the code which you wrote, then all will be well."* **The rule this creates is on CLAUDE, not on the
code: always be able to answer.** Its consequence is that **the *why* must live in the repository,
not in a conversation that scrolls away** — a comment, `DECISIONS.md`, or a doc. Code whose
rationale exists only in chat violates this the moment the session ends, and it rules out
constructs whose behaviour Claude would have to guess at.

**Scenario 2 — he edits the visualizations himself.** *"I will likely make changes to the code by
myself and then request that you comprehend, improve and test the code which I've written."* Those
files are therefore held to **human** comprehension, Doug specifically — decades of C/C++/Java, new
to Rust and egui. The surface: **`canvas.rs`, `incidence_view.rs`, `matching_anim.rs`,
`tarjan_anim.rs`, `spyplot.rs`**, plus any new custom-painted view. Four rules follow:

- **The barrier is idiom, not length.** A linear sequence of paint calls is the *easy* kind of code
  for a C++ programmer; closures capturing state, iterator chains, `impl Trait` and borrow-checker
  dances around `&mut Ui` are not. **Prefer the plain form even when idiomatic Rust is terser**, and
  comment the egui idiom where it appears.
- **Keep geometry named and single-sourced** — `tarjan_anim::equation_world_pos` is the pattern, so
  drawing and camera-aiming cannot disagree about where a thing sits.
- **These are the least-testable files in the project**, and `egui_kittest` cannot reach
  `incidence_view.rs` cells or `spyplot.rs` — **exactly the code he will edit.** So **push logic out
  of the paint path into checkable data**, as `Plot::problems()` and `IncidenceMatrix::problems()`
  do. **When touching these files, move a computation out before adding one in.**
- **This binds as files are touched, never as a campaign.** *(Confirmed live 2026-09-01 — Doug: "I
  do expect to make edits to some of the visualization logic." It is no longer the hypothetical
  "eventually" of 2026-08-05. **Some**, though: the five files are the measured surface, not a list
  he has committed to, so a campaign would still be Claude rewriting files nobody asked about.)*

**AND SCENARIO 2 IS THE ONE COUNTERWEIGHT TO CHARTER DECISION 12(b), which is worth stating so a
later session does not apply the wrong one here.** Everywhere else, code is refactored for
**Claude's** comprehension and never for a human's. **In these five files a human reader binds** —
Doug specifically, new to Rust and egui. Applying 12(b) here produces terser idiomatic Rust that
serves nobody, because the person who has to read it is the one who cannot.

**The `crates/rumoca-*` instrumentation is not covered by any of this** and stays under
`[workspace.lints]`, complexity lints included, because it is offered to human maintainers
**now**. `docs/upstream-strategy.md` puts HRW itself last among deliverables, being the only one
asking for maintenance burden.

**THREE STANDING PROHIBITIONS ARE CHARTER DECISION 12**, not craft, and only Doug amends them:
**(a)** do not optimise HRW to widen test scope — and `worker.rs`'s compile path is extracted
*around*, never restructured; **(b)** refactor for Claude's comprehension, never a line count;
**(c)** the composition primitives are frozen. **Read the charter, not a summary.**

**No heuristic name-matching** — [`docs/identity-and-provenance.md`](docs/identity-and-provenance.md).
No substring search ever decides identity. Cited by six source files.

**Documents divide by audience, and so does who judges them** ([`DECISIONS.md`](DECISIONS.md),
2026-08-01). Everything except READMEs is **Claude's, maintained without asking** —
reorganise, condense, delete a rotted file, correct a stale claim, all on Claude's own
judgement. **READMEs and their further reading are for Doug and Rumoca maintainers**, and the
test is whether a reader acts without asking Claude; an index link is not an endorsement, and
a README states facts it does not own **by reference, never transcription**. **`hrw/README.md`'s
value case is a joint rewrite** — keep that file accurate and current, but **do not invest in
persuasion alone**: whether prose lands is the one signal Claude cannot generate, and the
solo attempt at explanation (`end_to_end_tour.md`) is the project's clearest failure.

**THE TECH-DEBT TRIGGER WORTH REMEMBERING IS "WHO CAUGHT IT?"** — **toolchain, nothing to sweep;
a human, the code lives somewhere nothing checks.** The property is **verifiability, not Rust**, so
adding a test, a non-vacuity guard or a loud failure is often cheaper than converting anything.
*(2026-09-01 supplied two: Doug caught the `experiment` collision, and grep caught five broken
links no test resolves.)* **Both triggers and the debt itself are in
[`docs/tech-debt.md`](docs/tech-debt.md)**; the forward one — each phase boundary, scoped to what
the next phase touches — is procedure and lives there.

---

## Current work

> ### ⟶ READ THIS FIRST — THE SEQUENCE AND ITS GATES, stated by Doug 2026-09-19
>
> **Everything below is queued behind something.** Doug set the order after ratifying charter
> v1.13, and **most of what this project has planned is NOT yet due.**
>
> | # | what | gate that opens it |
> |---|---|---|
> | 1 | **learning the math and algorithms of Modelica compilation** | **NOW — this is where he is** |
> | 2 | ~~rebase onto 0.10.0~~ | **DONE 2026-11-04** — see the box below |
> | 3 | learning simulation | **OPEN NOW** — the rebase was its gate |
> | 4 | iterating [`docs/diagnosing-models.md`](docs/diagnosing-models.md) toward a prescriptive method | *after* he has begun 3 |
> | 5 | learning the MicroDuck; modelling a servo in Modelica | **hardware arrives — several months out** |
> | 6 | building the HRW comparison feature (`ideas.md` #88) | a servo model exists to compare |
>
> **So the standing instruction is restraint.** *"Effectively, I am by far the limiting factor"*
> (2026-09-19). **Do not propose gated work early**, do not treat a gate as a blocker to route
> around, and do not read a plan's existence as a schedule. The plans are written down precisely
> so neither of us has to carry them.
>
> **What IS live: step 1.** Compilation-stage questions, labs, and anything serving them.
> `connect-expansion`'s unconnected-potential passage is owed and is squarely in that phase.
>
> **One correction this supersedes.** Claude said on 2026-09-19 that VVUQ Stage A was *"available
> now"* because it needs no hardware. **Available is not next** — it sits after step 3 at the
> earliest, and Doug's *"fine for now"* on Stage A settled its *ordering within the programme*,
> not its position in this queue.
>
> ### ⟶ IN FLIGHT: GPUI REPLACES EGUI, ONE VIEW AT A TIME (charter v1.24, 2026-12-10)
>
> **Build no new egui view.** egui gets fixes only, and is deleted when the GPUI window is
> complete. The window draws what HRW computes and computes nothing itself; a view's data
> still goes in shared Rust first. Where this file says egui is Doug's native tool, or prefers
> egui for building, read GPUI. Evidence, build rules and what is unproved: `DECISIONS.md`,
> 2026-12-10. **What is ported and what is not:
> [`docs/gpui-port.md`](docs/gpui-port.md)**, the one list; egui goes only when every line is
> checked. The window is `hrw/gpui`, a workspace of its own: run `cargo run -- <Model.mo>`
> from there. `cargo run --example shot` draws any tab to a picture with no screen; look at
> one, small and large, before telling Doug a view is ready.
>
> **Every function and every test of the egui window has its counterpart** (2026-12-10).
> Doug ran it from VS Code that day, is very happy with how it looks and feels, and stepped
> a replay to its end. What is left needs him: a build and run on Windows. **His order (2026-12-10): he tests the window in
> detail from 2026-12-11, we fix each defect he finds, and only then is egui deleted.** The tests
> marked *moves unchanged* in the list then move out of egui's files. Bring his window to a
> view with a `follow` list in `screenshot-request.json` (the reply has no picture on Linux);
> look at a view yourself with `shot`, which takes the same `hrw://` links, or `all`.
>
> ### ⟶ NEXT: REPORT PARITY — THE FIRST PASS OVER EVERY STAGE IS DONE (Doug, 2026-12-04)
>
> **Each stage view was rebuilt under charter Decisions 21 and 22**: the stage's
> transformation, its aggregates, backward links to its input, and Rumoca instrumented
> wherever the relation is not recorded. Readable views: Instantiate, Flatten, DAE,
> Simplify, Structural, Index reduction. Summaries above the tree (`stage_summaries.rs`):
> Parse, Resolve, Typecheck, Initialization, Events, Solve lowering. **Report parity was
> decided the same night (`DECISIONS.md`, 2026-12-04 night): the report takes egui's stage
> tabs and sub-view tabs, same names and order, and an embedded source panel; only live
> debugging stays egui-only.** Done: the frame and source panel (step 1); the static views —
> DAE's equation sheet, the reducer's search, Spy-plot, Incidence (step 2); the Simulation
> tab, with every report carrying a real run (step 3); the six replays (step 4). **Report
> parity is done**: every egui tab and sub-view is in the report, except live debugging.
> The long-range goal stays: an animated Pantelides view a reader with basic calculus can
> follow; aggregates serve understanding of a stage, visualizations will be needed for the
> algorithms. Lessons so far: `docs/visualizing-rumoca.md`.
>
> **The two surfaces have different readers (Doug, 2026-12-04).** *"VS Code is where I will
> ask questions and learn. Egui is where I will use HRW as a person who understands Rumoca
> and who is attempting to experiment with compilation and simulation for models of
> interest."* So a summary may use Rumoca's terms without explaining them; the
> explanation happens in the conversation, from an exported report. That is why report
> parity matters, and why the views keep Rumoca's own names.
>
> ### ⟶ THE REPORT FOR RAMP-UP, EGUI AFTER IT — charter v1.20, Decision 20, narrowed 2026-12-03
>
> **While Doug ramps up, new views go into the compilation report**, a VS Code tab; egui
> stays his tool for after ramp-up and is not retired.
> `hrw --report --file <Model.mo>` (`src/compile_report.rs`) writes one self-contained page;
> the bridge extension's *HRW: Open Compilation Report* runs it and shows it, and
> the page's `+` and *Add to question* gather items into a tray that reaches the next prompt
> through the hook, once (`report-items.json`; values looked up in Rust from the JSON beside
> the page). Since report parity (box above) it has egui's stage and sub-view tabs and an
> embedded source panel. **A report can carry a walk-through** (`--walk <file.json>`,
> `compile_report::Walk`): stops Claude writes in answer to a question, each a stage and path
> checked to resolve before the page is written, stepped with ◀ ▶; `--open` shows it in a
> VS Code tab. **The guide** (`docs/ideas.md` #94) has begun: chapters in `docs/guide/*.md`, their
> example walks in `docs/guide/examples/`, rendered by `hrw --guide [chapter] [--open]`
> (`src/guide.rs`), which refuses a chapter whose code links or example stops do not resolve.
> **Claude can see a page**
> (2026-12-03): `chromium-browser --headless --no-sandbox --screenshot=<png> file://<page>`
> renders a static view, and Doug still verifies interaction inside the VS Code webview.
> **Doug's decisions of 2026-12-03 narrow this to the ramp-up period** (`DECISIONS.md`,
> *live HRW stays egui; the Question Bar stays*): after ramp-up live HRW, in egui, is his main
> tool, with *File → Export compilation report* for long discussions and the **Question Bar
> kept** for single questions. A view that exists in both is drawn twice but **computed once,
> in shared Rust**. Following works like the report's *Find variable* and is not context
> data. Export never recompiles; the report page gathers items and the question is typed in chat.
>
> ### ⟶ THE 0.11.0 REBASE IS IN PROGRESS, on `hrw-rebase-0.11.0` — started 2026-11-28
>
> **Base: the `v0.11.0` tag (`e357a1369`), since 2026-12-02** (step 0b; `DECISIONS.md`, *the
> base moved*). The rebase began 2026-11-28 on the release commit `ddbece0d6`, 25 commits
> earlier; `pre-v0.11.0-tag-move` tags the tip before the move and `pre-0.11.0-rebase` the tip
> before the rebase. On the tag: survey outcomes unchanged, sweep rows identical, step 3c
> re-run, Doug's smoke test passed, force-pushed 2026-12-03. Done before the move: steps 0–7, 3c/3d and the tearing fix (Doug chose
> to show both plans). Step 10 is done on Linux; steps 8 (Doug's smoke test) and 9 (About reads
> 0.11.0) are done, and step 11's tech-debt sweep ran on 2026-11-28 (its open items, two of them
> Doug's decisions, are in `docs/tech-debt.md` under *Open items the 2026-11-28 post-rebase
> sweep found*). The MSL fidelity sweep ran on Linux 2026-11-29 (`examples/measure_fidelity.rs`):
> 2,776 checked, no violations, 15 unchecked because HRW's own step capture outgrows 8 GB
> (`docs/tech-debt.md` open item 13). **Still open: the System Modeler oracle**
> (Windows only until Wolfram's tools are installed here; Doug's call). Progress is recorded in
> `DECISIONS.md`, 2026-11-28. The `rumoca` CLI crate now needs `libudev` to build
> (`systemd-devel` on Fedora).
>
> ### ⟶ `hrw-rebase-0.10.4` is the PREVIOUS branch — hopped 2026-11-04, same day as the 0.10.0 rebase
>
> **`hrw-rebase-0.10.0` is older still.** `hrw-rebase-0.10.4` sits on
> `upstream/main@590ac739` (version 0.10.4); `pre-0.10.4-rebase` tags the pre-hop tip. The hop
> itself is in [`DECISIONS.md`](DECISIONS.md).
>
> **UPSTREAM NOW HAS TAGS** *(2026-11-06)* — `v0.10.0`…`v0.10.4`, and our base is **after**
> `v0.10.4`, so step 0's *prefer a tag* is live next time. *(This box said none existed.)*
>
> **WHEN TO REBASE AGAIN — the rule is `docs/updating-rumoca.md` step 0** *(Doug's decision,
> 2026-11-08; it replaces 11-06's "revisit on `v0.10.5` or when it settles", which never fires if
> the pace never drops)*. Rebase on **the next upstream tag**; **or, by 2026-11-27** (three weeks
> after the 0.10.4 rebase closed) **with no tag, onto `upstream/main` anyway**; **or earlier** for a
> specific need, such as an upstream fix for D3. On 11-08 there was still no tag after `v0.10.4`,
> `upstream/main` was **116** commits past our base, and **8 crate files** were changed on both
> sides. Waiting is not free.
>
> **THE 11-27 BACKSTOP WAS DEFERRED FOR v0.11.0 — Doug's decision, 2026-11-26, superseded 11-28
> by starting on the release commit (above).** Step 0 ran that
> day: no tag, `upstream/main` **285** commits past our base, **17** crate files changed on both
> sides — but release PR **#755 (0.11.0)** was open, blocked only on review and 5 failing checks.
> So: **wait for the `v0.11.0` release and rebase onto its tag** — Doug: *"We will wait for the
> v0.11.0 release."* **No fallback date**; do not invent one, and never rebase onto the unmerged
> `release/0.11.0` branch. *(D3 was expected fixed by #746; step 3c re-ran the reproduction on
> 2026-11-28 and it is **still present**, with numbers identical to v0.10.4.)*
>
> **No commit mixes `crates/` with `hrw/`, and it must stay true** — that is what keeps the
> instrumentation a clean cherry-pick. *(Do not spell the commit count here; it rots.)*
>
> **THE MAINTAINER INVITED DOUG TO SUBMIT PRs** *(2026-11-04)*. That reorders
> `docs/upstream-strategy.md`, whose ordering assumed cold outreach: the gifts were meant to buy
> exactly the opening that now exists. **F1 — the formatting fix — was the lead candidate and is
> DEAD**; 0.10.4 is `cargo fmt --check` clean. The strongest candidate now is instrumenting
> `rumoca-phase-solve::state_selection`, which is private, exactly as `prepare_for_solve` was
> before `watch_prepare_for_solve`. *(Partly done 2026-11-26: `rumoca_phase_solve::preparation_trace`
> now records state selection's route and the states it selected. The search inside it still has
> no seam.)*
>
> ### ⟶ THE 0.10.4 REBASE IS COMPLETE — closed 2026-11-06, all ten steps
>
> **Nothing of it is owed and there is no resume order.** The account, the sweep's numbers and the
> three defects found while closing are in [`DECISIONS.md`](DECISIONS.md), *the 0.10.4 rebase is
> closed*. **Do not restate them here.**
>
> **Four things that still bind.**
>
> - **A green fidelity row has no denominator.** A check that passes and a check that had nothing
>   to look at write the identical row, so the corpus sweep does not say F4 was *exercised* — its
>   repair rests on falsification against `specimens/ArrayFamily.mo`. Open in `docs/tech-debt.md`;
>   `docs/reports.md` carries why a rebase threatens the report in two ways and only one is loud.
> - **`src/field_help.json` is regenerated and current.** Night 8's *"deliberately stale, do not
>   regenerate"* instruction is **spent** — do not re-apply it.
> - **A stage with no IR has not necessarily been skipped** (`Stage::says_not_reached`);
>   `value.is_none()` is a different question.
> - **Re-check a reported fix on the screen, not on a green suite** — on step 8 two of four
>   Settings defects were caused by the fix before them. `hrw://window/settings` reaches the dialog.
>
> **Only a real stage-tab click writes `focus.json`.** Links followed through the screenshot
> harness capture nothing, so a measurement needing that file needs Doug.
>
> ### ⟶ HRW QUESTIONS ARE ASKED IN HRW AND ANSWERED HERE — `?` delivers them (2026-11-07)
>
> **Doug asks in the Question Bar (named the Context Bar until 2026-11-07, charter v1.18); HRW writes the question WITH its context to
> `.hrw-bridge/question.json`; he types `?` in the chat; the hook prints it. ANSWER FROM THE
> CONVERSATION** — the chat, a VS Code tab, System Modeler or Wolfram Desktop, whichever is most
> effective (Claude's choice); committed only when he asks.
> **If the question says "this" and its referent is unclear, ASK Doug** *(2026-11-07)*. HRW
> resolved it for a few hours (point, then follow, then stage, shown as `this = …`), and Doug
> removed that: *"for me, 'this' often means the entire assembled context."* Read the
> question against **its own `context`** in `question.json` — **never the live `pointing at:`
> line**, which may have moved since. The hook labels the two; do not mix them.
>
> **Used, and Doug's verdict was "much better"; the HRW Answer feature is REMOVED** (same day,
> after charter Decision 19 was ratified). Lab mode then showed fixture labs only (it went
> on 2026-12-04), and nothing reads `.hrw-bridge/answer.md`. What went and what stayed is in `DECISIONS.md`, *2026-11-07
> (later still)*. The account and the superseded referent-naming candidate are in
> [`docs/ideas.md`](docs/ideas.md) #92.
>
> ### ⟶ v0.10.4 REDUCES THE CANONICAL INDEX-3 DAE, and it is not Pantelides
>
> **`CartesianPendulum` simulates**, on **2** integrated coordinates — the chart is `{y, der(y)}`,
> the same pair System Modeler picks. The rod constraint holds to **4.6e-12** and `lambda` peaks at
> the hand-computed 3*mg*. **The `pantelides_ladder` is green, all five rungs**, and `ideas.md` #83
> is closed by upstream.
>
> **`prepare_for_solve`'s reducer still REFUSES this model** — its Holonomic lane finds the rod
> constraint, attempts it, and reports `would_create_vacuous_residual`, because differentiating
> `x² + y² = L²` and substituting it back leaves `0 = 0`. The reduction happens in
> `rumoca-phase-solve`'s **state selection**, which picks independent coordinates on the constraint
> manifold. **So one phase reports failure and the next succeeds. Do not read the reducer's report
> as the compiler's verdict** — **five** HRW defects were that mistake.
>
> **The fifth: the banner was fixed on 11-04 and the TAB STAYED RED**, a stage outcome being that
> fact's second home. `Flagged` is amber, not red (`stage_tabs::tab_color`), and
> `note_is_error`'s other callers followed on 2026-11-07 — two keep it on purpose, and
> `docs/tech-debt.md`'s 11-05 entry says which and why.
>
> **The root cause went on 2026-11-26** (`DECISIONS.md`, *the tabs show one real
> preparation*): the Index reduction tab was HRW running the reducer itself on the DAE before
> solve lowering's simplifications — a run Rumoca never makes — patched afterwards by a
> reconcile step to agree with lowering. Every tab from Simplify to Solve lowering now reads one
> observed run of solve lowering, the reducer's refusal and state selection's recovery appear
> in the same tab (`route`), and `Drivetrain`'s "5 / 3 / 3" is gone: the real run integrates
> 3 everywhere.
>
> **This is not a branch of `hrw`.** Both descend from `main`; `hrw` is 1199 commits of HRW work on
> 0.9.20 and still points at 2026-09-25, while the 0.10.0 branch took upstream's v0.10.0 (PR #340)
> with the `hrw/` tree **ported on top** at `668c89c9` — so HRW's per-commit history is on `hrw` and
> is not an ancestor here. Nothing is stranded: `hrw` has not moved since before the port.
>
> **All five re-models the rebase recruited have landed, and `worker::AWAITING_REMODEL` is empty.**
> The roster mechanism is kept and re-aimed — an empty roster now asserts that *no* stage claims to
> be undisplayable and *no* test is still ignored for a re-model.
>
> **`alias_anim` and `ic_plan_anim` are DELETED, not re-modelled.** Alias elimination is not a
> Rumoca phase on 0.10.0 (upstream deleted `rumoca-phase-structural/src/eliminate/`) and no
> specimen's equation count shrinks any more; initialization publishes pins, not an `IcBlock`
> sequence. Do not go looking for either view, and do not restore them from git without reading
> `docs/tech-debt.md` first.
>
> **There is a new upstream seam and it is ours.** `watch_prepare_for_solve` + `ReductionWatcher`
> in `rumoca-phase-structural`, committed separately from `hrw/` for a clean cherry-pick. It is what
> makes live reduction stepping a real session rather than a recording wearing a live label.
> *(Superseded 2026-11-27: that seam reduced the raw DAE, not the simplified one solve lowering
> reduces. Live stepping now uses `preparation_trace::set_live_listener` inside the real
> `prepare_runtime_observed` run. `watch_prepare_for_solve` and `ReductionWatcher` were removed from the fork on 2026-11-28, Doug's
> decision, so an upstream PR offers one live seam, not two.)*
>
> #### The question the old boxes below were gated on is ANSWERED: the rebase bought the plots
>
> Measured from the committed traces, 2026-11-04 — **18 of 28 specimens simulate**, and every one
> of the 10 failures is a specimen *authored* to fail. Of the 14 with states, **13 have moving
> states**; the one frozen specimen is `CapacitorLoop`, where a capacitor pinned across an ideal
> source correctly carries no current. **On 0.9.20 the figure was 13 of 18 frozen.**
>
> Two reproducers check out against a closed form rather than against "it moved":
> `LoopWithInertia`'s `w` now starts at **0** and reaches **1** against `w = 1 - exp(-10t)` — it
> started at the steady state 1.0 on 0.9.20 — and `RcCircuit`'s charging current decays from
> -0.05 to ~0 where it used to flat-line.
>
> **`StabilizedPendulum` simulates**, `lambda` is solved (0 → 17.9, peak 29.4), and the trajectory
> is a pendulum swinging through 180° with `x² + y² = 0.9996` against `L² = 1` at the final sample.
> **That unblocks specimen-ladder rungs 4 and 5**, which needed exactly the state-plus-algebraics
> combination that used to flat-line.
>
> *A caution about how that was measured, because the first attempt was wrong in this project's
> usual way: `simulation.json` is written even when the run FAILED, so counting `min == max` over
> its variables scored `OverInitRc`'s failed run as a frozen trajectory. Read `manifest.json`'s
> `simulation.simulated` first.*
>
> #### Owed, and only Doug can close them
>
> - **Run `docs/fixture-labs/index-reduction.md`.** Stations 2-6 were re-authored against the
>   0.10.0 search on 2026-11-04 and have had no reader. Station 4 is the one to watch: it argues
>   that a `held` pass is progress from two equation names a pass apart, which may read as
>   arithmetic rather than as insight.
>
> *(Two items left on 11-05: Debug on Index Reduction was pressed 11-04, and F1 is dead.)*
>
> ### ⟶ THE INITIALIZATION ARC IS CLOSED — fixed upstream, and the file-it ruling is MOOT
>
> **The 2026-09-04 defect** — several models taking the value that zeroes a state's derivative
> instead of its `start` — **is fixed by the release we are on, measured not inferred.**
> `RcCircuit` charges `0 → 5` against the closed form; every specimen the entry correlated now
> initializes. [`docs/upstream-issues.md`](docs/upstream-issues.md) records the resolution with
> the original preserved; the whole arc is in [`DECISIONS.md`](DECISIONS.md).
>
> **Three rulings inside it are spent. Do not re-apply any of them:** *do not rebase yet* (the
> rebase happened), *do not fix it in the fork, wait for the release* (the release fixed it), and
> *this entry is ready to file* (there is nothing left to report). The `msl_roots()` single-root
> breakage it predicted is applied and working.
>
> **What survives is one actionable item: `.hrw-bridge/specimens/CompliantDrive.mo` is already
> oracle-validated and was blocked ONLY on this defect.** A motor driving a geared load through a
> compliant shaft — in System Modeler `load.w` climbs `0 → 26.1 rad/s`, shaft torque rings at
> **ω = 32.35 rad/s** decaying 2.59 → 1.16 N·m, and `rotor.w` is exactly `2 x load.w`. **It is
> now promotable**, and only the curated ritual is left (`// purpose:`, notebook trace,
> `purpose.md`, corpus baseline).
>
> **CLAUDE CAN RUN THE ORACLE HIMSELF, so oracle-first costs Doug nothing** — but **use
> `scripts/oracle.wls`, not the MCP server, for anything beyond a single model**:
> [`docs/long-runs.md`](docs/long-runs.md) carries why, and it cost 90 minutes to learn.
>
> ### ⟶ A STANDING FACT ABOUT THE VS CODE EXTENSION — the 2026-09-03 arc that left it is closed
>
> **`hrw/vscode-extension/out/` is gitignored, so a commit
> touching the extension does not reach the running VS Code until `npm run build` plus
> *Developer: Reload Window*.** Doug always launches HRW under the debugger — his words — so the
> bridge is his primary instrument, and a stale build reports the old schema while looking
> current. **Say so in the same message as any extension change**, the way a `crates/` edit's MSL
> re-parse is priced.
>
> **The OOM arc is closed.** egui's debug-only `Id` map is O(2^depth) in nesting; HRW aborted at a
> 94 GB commit. Account in [`DECISIONS.md`](DECISIONS.md) and [`docs/upstream-issues.md`](docs/upstream-issues.md)
> **E1**; the guard is `doc_citations::egui_debug_id_diagnostics_stay_off_in_dev_builds`.
>
> **Two things are owed.** **E1 is written and NOT FILED** — Doug's call, and its measurements are
> all against `0.35.0`, so re-run the reproducer on egui `master` before filing rather than trusting
> the source-read. And `every_documented_source_path_exists` reads *another* project's
> `crates/<name>/src/*.rs` as a workspace path, which cost E1 its GitHub links; teaching it about
> URLs is a `src/` change nobody has made.
>
> **AND A THIRD DEFECT CLASS IN THE SAME ANSWER, 2026-09-03 — Doug: *"I don't see this in Solve
> Lowering."*** He was right three times over: `discrete_real_updates` is an **Events** summary
> field that I attributed to Solve lowering; there is no `Minus` node; and **Solve lowering has no
> expression tree at all** — it holds a straight-line instruction program (`LoadY`, `LoadP`,
> `Unary`, `Binary`) over numbered registers, which is what *lowering* names. `Y[1]` was my
> shorthand for `problem.layout.bindings.v.Y.index`, borrowed from `solve-lowering.md` **without
> the table that grounds it**.
>
> **The pattern, now three for three: every wrong claim in that Answer was a NOTATION or a
> LOCATION, never a number.** Each number checked out against the trace — seven `p_scalars`, index
> 1, one Events update. What failed was *where I said to look* and *what I said it would look
> like*. **So verify an answer's pointers against the trace, not only its counts** — a count is
> checked by `docs/specimen-notebook/`, and nothing checks a pointer in an answer, wherever it is
> given. (That Answer lived in `.hrw-bridge/answer.md`, removed 2026-11-07; the rule outlived it.)
>
> ### ⟶ HOW THIS SECTION WORKS — and three guards the 2026-09-01 document review left behind
>
> **The review and the tour → lab rename are closed, and their record is
> [`DECISIONS.md`](DECISIONS.md), *2026-09-01*.** This box carried them for two months under the
> title *"THE DOCUMENT REVIEW IS RUNNING"*, which stopped being true the day it was written — and it
> described the markdown-link checker gap twice, once as CLOSED and once as STILL OPEN. **The
> history was moved there on 2026-11-07, not deleted**: nothing else held it.
>
> **Three things from it still bind:**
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
> history the moment its arc closes.** `examples/doc_report` reports if this section or the
> reading path outgrows its limit (the failing test was retired 2026-11-08). **The limits, the unit and what crossing one means live in
> [`docs/reading-budgets.txt`](docs/reading-budgets.txt) and nowhere else.**
>
> **THE TWO MODES DOUG WORKS IN — running labs when he can focus, low-supervision work
> when he cannot — and the decision boundary that comes with them are in
> [`docs/working-with-doug.md`](docs/working-with-doug.md), under *Standing rules*.**
>
> ### ⟶ THE LABS — order, standing constraints, and nothing about progress
>
> **HRW NO LONGER SHOWS LABS (Doug, 2026-12-04)**, and has one layout — no Lab, Specimen
> or Debug mode. The lab files stay until their useful content is folded into the guide's
> chapters, then go; until then keep their links resolving and do not rework them.
> `DECISIONS.md`, 2026-12-04. What follows is the labs' history and still binds lab files.
>
> **Doug runs labs in compiler-phase order** *(2026-08-22)*: **dae-construction → matching (→
> matching-live) → blt-ordering → tearing → index-reduction → initialization → solve-lowering →
> events**. **That is a rule about sequence, not a report on position.** *(It said "which is
> `the-pipeline.md`'s own numbering" until 2026-11-26, when the route list was folded into that
> lab's walk through HRW's tabs, which puts Events before Solve lowering. Neither is Rumoca's run
> order exactly: Events is a tab, not a phase — DAE construction records the event data, and solve
> lowering lowers it — so running events last, after solve-lowering, stands.)*
>
> **The iteration loop, the gate traps and the one-lab-at-a-time rule are in
> [`docs/fixture-labs/README.md`](docs/fixture-labs/README.md)** — read before touching a lab.
>
> **`connect-expansion` was rewritten 2026-08-30 under the provoke-questions rules and again
> 2026-08-31 under code-grounding** — its opening walks `connections/mod.rs` and every code name is
> an `hrw://src` link. *(A fact about the artifact. Whether anyone has read it is not recorded, by
> the rule below.)*
>
> *(Retitled 2026-09-01. It read "THE WALK IS THE MODE", asserting a mode from 2026-08-21 that this
> session was not in — a rename, a charter and two sweeps — and it carried a "WHERE THE WALK IS"
> pointer naming the current and next lab. **That was walk-tracking in prose, which the rule below
> forbids in exactly those words.**)*
>
> **NOTHING TRACKS OR REPORTS WHAT HAS BEEN RUN, IN A MARKER OR IN PROSE** *(Doug, 2026-09-01)*:
> *"that discipline was turning education into a chore, including frequent pesters from you about
> the need to walk labs."* The `walked:`/`authored:` markers went on 2026-08-31 — *"that
> bookkeeping doesn't yield enough value"* — **and this section went on doing it by hand anyway**,
> keeping a backlog of which stops had no reader yet and surfacing it every session. That is the
> pestering, and it is what a session reads first. **Do not reintroduce it in either form**; judge
> from the conversation. **Doug runs a lab when he wants to, in whatever order he likes.**
>
> **`index-reduction.md` carries a harder bar**, staked in public: **index reduction explained to
> anybody with only basic calculus** — the bar is PREDICTION, not comprehension. That constraint,
> the provoke-questions rules and the one-lab-at-a-time rule are all in
> [`docs/fixture-labs/README.md`](docs/fixture-labs/README.md); read it before touching a lab.
>
> **REFACTORING IS QUEUED, NOT IN FLIGHT: `app.rs` then `worker.rs`, with bug discovery as the
> stated goal** — Doug's standing order, 2026-08-21, unworked since. The seam heuristic, why the
> goal changes it, and the column-read audit are in
> [`docs/app-split-plan.md`](docs/app-split-plan.md) §3b.
>
> **THE ONE UNVERIFIABLE CLAIM LEFT IN `connect-expansion.md` Act 1** is there because **Flatten →
> Connections has no `view.json` publisher**, and it is the only pane that shows connection sets.
> Publishing it is: give its data type a `to_bridge_json`, then one arm in
> `App::publish_current_view`.
>
> ## Open questions a lab session may hit
>
> - **RESOLVED 2026-11-26, and it was HRW's defect: `Drivetrain`'s state-count inconsistency.**
>   Index reduction "demoting nine states to three" while solve lowering reported 9 was HRW running
>   the reducer itself on the DAE before solve lowering's simplifications. The real run integrates 3
>   everywhere (`DECISIONS.md`, *the tabs show one real preparation*). **The `docs/upstream-issues.md`
>   entry built on it still needs re-reading against the real run** before anyone treats it as
>   Rumoca's.
> - **RESOLVED 2026-09-02, and it was HRW's defect rather than Rumoca's.** `RcCircuit`'s one
>   `synthetic_root_conditions` with no `when` clause is correct: the field counts roots Rumoca
>   had to *synthesise* because no relation supplied one — here, over the MSL Resistor's
>   `R.T_heatPort`. **HRW published it as `zero_crossing_conditions`**, which reads as a claim
>   about all zero crossings; `BouncingBall` then showed **0**, a bouncing ball apparently
>   detecting no contact. **A renamed field is a claim, and no fidelity check could catch this
>   one because every value was right — the defect was in the label.** The upstream entry built
>   on it is retracted.
> - **`#77`** — a live lab needs three panes and the layout has two. **Largely resolved 2026-08-12**
>   (`docs/ideas.md` #77, `DECISIONS.md`); labs are **taller** now, which is the correct trade.
>   **What survives is only the genuine three-pane case** — HRW at half width beside VS Code — so
>   `matching-live.md` alone may still want a layout change; do not build one for the other eight.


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
> 2. **A DOCS commit runs no tests.** The gate regenerates the lab catalogue and stops (~1 s);
>    the doc checkers run with the next code change's gate, and what they find is fixed then, in
>    a batch. Never force `--full` on a docs-only commit.
> 3. **Edits may stay uncommitted during a conversation.** Commit at a natural break or when
>    the session ends — not after every edit.
> 4. **Ceremony is opt-in.** A ledger row, a `tech-debt.md` entry, a memory update or an
>    architecture-doc update is written only for a **real defect** — one that taught or could
>    teach Doug something false, or broke code — or when Doug asks. Not for every observation.
> 5. **Commit messages are short**: what changed and why, in a few lines.
>
> *Code changes keep their bar*: tests, comments and the FULL gate when `src/`, `examples/` or
> `crates/` change. The point is that prose and conversation stopped paying it.

- **The gate is green before every commit that touches code**, via the runner:
  `cargo run -p hrw --example gate`. It decides DOCS, FAST or FULL from the working tree;
  `gate_policy` is the rule and has tests. **A DOCS diff — only `.md`/`.txt` under `hrw/` — runs
  no tests and no clippy (cost rule 2), so HRW may stay open.**
- **ITERATING AND GATING ARE DIFFERENT ACTS.** Filter while editing; gate once, before the commit.
  Conflating them cost 172 of one day's 274 compute-minutes for six commits.
- **ANNOUNCE THE COST BEFORE PAYING IT** — before any command expected to exceed ~60 s, say what
  it is and roughly what it costs, so Doug can redirect before the wait rather than discover it.
  **Never quote a timing `examples/measure` did not produce, and never subtract two that it did.**
- **THE HANDOFF IS THE LAST STEP BEFORE A PUSH, and Claude does it unprompted.** One question:
  does a fresh session need something it would not learn from the diff? If yes, update the handoff
  box in *this* commit. **This is the same asymmetry as the cost rule** — Claude can see the need
  and does not feel the cost; Doug feels the cost and cannot see the need. **Whenever that shape
  appears, the mechanism belongs on Claude's side.**
- **A `crates/` change costs Doug one full MSL re-parse on his next launch**, because the artifact
  cache key hashes the whole tree. `hrw/` edits are free. Say so when proposing one.
- **CLAUDE CAN NOW LOOK AT THE WINDOW — use it** *(2026-11-04)*. Launch HRW, write
  `.hrw-bridge/screenshot-request.json` with an increasing `seq`, a `why`, and `follow` (a list of
  `hrw://` links), then read `.hrw-bridge/screenshot-result.json` and the PNG it names. The links
  go through `dispatch_hrw_link`, the same path a click takes. **This is the only instrument that
  sees the painter-drawn half of HRW** — matrices, graphs, animations, every tab row — which
  `egui_kittest` cannot see at all, and which until now only Doug could check. On its first run it
  confirmed three of that day's fixes that the suite could only confirm indirectly.
  - **Read `notice` and `error` in the result, every time.** A refused link leaves a window that
    looks entirely healthy, and a failed shot leaves the *previous* request's PNG on disk.
  - **`hrw://window/settings|using-hrw|about` opens a floating window** *(2026-11-05)*. Until then
    every verb was a route to a **pane**, and the three menu-driven windows had none — so three
    Settings layout defects were fixed in two days without Claude once looking at the dialog. A
    layout question is about the screen; this is what reaches it. `FloatingWindow::ALL` is the
    roster and `every_floating_window_is_reachable_by_link` fails by name for a fourth.
  - **HRW must be closed before the gate**, which relinks `hrw.exe`; the runner says so.
  - **NEVER ASK DOUG WHETHER HRW IS OPEN — run the gate and let it answer** *(2026-11-05)*. The
    hook's `HRW IS RUNNING` line is a `Get-Process` taken at **prompt submit**, and a session
    typically spends many minutes working before it gets to the gate. Relaying that line as a
    present-tense fact was wrong **three times in one day**, and Doug had to correct it each
    time: *"HRW is not running"*, then *"it was closed when you asked me a moment ago."* The
    detector is sound — nothing else on the machine matches the name, and no orphan process was
    found. **A point-in-time reading reported later is simply stale**, which is the same
    file-age-conflated-with-a-process defect the hook itself was written to fix, one step out.
    The gate fails fast on the relink and names the cause, so asking buys nothing and spends a
    round trip. Same asymmetry as the cost rule: the mechanism belongs on Claude's side.
    **A FOURTH TIME, 2026-11-07, and worse in kind: not a wrong statement but a wrong
    DECISION.** Claude ended a turn with *"HRW is running"* from a reading three minutes old,
    and **postponed a commit** on it; Doug: *"HRW is not running. There still seems to be a
    defect."* The rule had not held, so the hook line was changed: it now reads *"HRW WAS
    RUNNING at HH:MM:SS, when this message was sent"*, and says outright never to skip or
    postpone the gate on it. **Never decide not to gate from that line — try the gate.**
  - **`cargo run -p hrw --example capture_suite [specimen] [pane|window]`** walks every canvas
    sub-view of a specimen against a *running* HRW and writes `.hrw-bridge/capture-suite.md`. It
    is the complement of `every_offered_sub_view_has_something_to_draw` and a **survey, not a
    gate** — run it after a rebase, after touching a painter, after a stage re-model. Its first
    run found three defects; `ideas.md` #91 holds the costs of widening it past one specimen.
  - **`region: "pane"` for a pane, the default window for chrome.** The first defect this found
    was a *tab row*, which a crop would have cut out.

## Where things live

- **Rumoca source** — HRW lives **inside** the fork; read the sibling `../crates/...` directly.
  It is the exact tree HRW builds against, no Cargo-cache indirection. "Updating Rumoca" means
  **rebasing the `hrw` branch on upstream**, per
  [`docs/updating-rumoca.md`](docs/updating-rumoca.md).
- **[`docs/compiler-phases/`](docs/compiler-phases/) — the closest thing that exists to Rumoca
  documentation.** *(Corrected 2026-09-01. It was described here as "Claude's teaching database"
  whose contents should be Doug's questions rather than Claude's explanations — which is not what
  it is, is not how it came to exist, and caused a session to propose deleting 8,650 lines of it.)*
  **Claude wrote these files for Doug BEFORE HRW existed**, and Doug copied them in; upstream
  Rumoca has no equivalent. Start at
  [`the-chain-of-problems.md`](docs/compiler-phases/the-chain-of-problems.md).
  **They are reference, and their maintenance trigger is the Rumoca version bump** — steps 6 and 7
  of [`docs/updating-rumoca.md`](docs/updating-rumoca.md), which own it. **Keep them.** Two tests
  in `src/doc_citations.rs` check that their 41 `crates/` citations still resolve, which is what
  makes a rebase surface what moved.
  **They describe Rumoca as of the last refresh and carry no provenance tags**, so between
  refreshes read them as a map rather than as a verified claim — the source is the arbiter.
  **`the-chain-of-problems.md` is cited from six places in `src/`**; do not move it.
- **[`docs/question-ledger.md`](docs/question-ledger.md)** — Doug's questions verbatim and what
  made each click. **Scan it before answering in a familiar area.** A repeat branches two ways
  demanding opposite responses: the concept is hard (try a different angle), or the thing is not
  visible in HRW (a feature request, better than any Claude invents).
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
- **[`docs/fixture-labs/`](docs/fixture-labs/) — labs that are *tests*, not explanations.**
  Versioned, unlike the removed HRW **Answer** (`.hrw-bridge/answer.md`, gitignored). **Only justified because
  something runs them:** `fixture_lab_links_all_resolve` parses every link on every test run.
  Three rules, each bought with a defect, and the README carries what each cost:
  - **One lab per capability, narrow** — the scarce resource is Doug's attention per
    expectation, not his sessions (`docs/ideas.md` #49).
  - **An expectation must say WHERE to look** — he reported "nothing happened" at a stop
    correctly refused with the reason on screen, in the status bar the lab never named.
  - **Every `**Expected:**` line must be violable.** Hedged expectations teach him to read
    them loosely, and terser prose does not license looser claims.
- **[`docs/specimen-notebook/`](docs/specimen-notebook/)** — per specimen: `trace/` (durable
  per-stage IR + manifest, from `cargo run --example gen_trace -- <Model>`, **generated and
  therefore correct by construction — any number about a specimen is read from here**) and
  `purpose.md` (why it exists; rendered as the Purpose tab).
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

- **The egui `update()` loop never blocks and never calls the compiler or solver directly.**
  Compilation and simulation run on a worker thread, results returned over a channel.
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
  `stage_tabs::no_compilation_stage_is_missing_from_the_tab_roster`, and
  `worker::manifest_stage_rosters_match_the_pipeline` for the notebook trace. **Add a stage, run the
  gate, and let the failures enumerate the work** — that is more reliable than any list in this
  file, including this one.


## Debugging conventions

The VS Code debugger is a first-class learning instrument: structure code so a breakpoint can be
set inside a Rumoca phase while it processes a specimen.

- Breakpoints belong in **actions** (button handlers, worker tasks), **never in the per-frame
  paint path.** Keep compile/simulate logic out of rendering code.
- `[profile.dev.package]`: keep full debug info on all Rumoca crates.
- Setup, launch config and failure signatures: [`docs/setup-windows.md`](docs/setup-windows.md).

**CLAUDE CANNOT SEE A DEBUG SESSION.** A stop yields no location, no stack and no values to him,
so when Doug is at a breakpoint the state comes from `.hrw-bridge/debug-state.json`, which the
bridge extension publishes. **Check `writtenAtMs` and `seq` before believing any of it** — nothing
deletes the file at shutdown, so a stale payload is the expected case and is indistinguishable from
a current one by content alone. **How to read its fields, and the trap of substituting
`breakpoint-request.json`, are in [`docs/running-things.md`](docs/running-things.md).**


## Specimen craft

*(The charter settles what a specimen IS — authored in System Modeler, portable Modelica subset,
no MSL MultiBody, and the differential-comparison protocol: §4.1 and §4.3, Decisions 2 and 3.
**Read them there.** What follows is craft.)*

- **Every specimen carries a one-line `// purpose:` comment**, phenomenon-focused, plus a
  `docs/specimen-notebook/<Model>/` trace and `purpose.md`. **A new specimen must also be wired
  into the corpus outcome baseline**, or `the_corpus_outcome_matrix_is_unchanged` fails by name.
- **Scratch specimens live in `.hrw-bridge/specimens/`** — written mid-conversation to answer a
  question, listed within a second, and **ephemeral by construction**, so they are not held to the
  rules above.
- **A scratch name may not shadow a curated one.** The collision is reported and the file skipped,
  because silently loading a different model than the name says would have Claude reasoning
  confidently about source Doug is not looking at.
