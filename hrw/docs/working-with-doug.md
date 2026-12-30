# Working with Doug

**Purpose:** who Doug is, how he learns, and the working agreements that govern every session.
**Status:** authority. These are Doug's stated preferences, not Claude's inferences.
**Read when:** every session, alongside [`../CLAUDE.md`](../CLAUDE.md) — and especially on a
**fresh clone**, where this file is the only thing that carries any of it.

**Why this file exists at all.** All of it lived only in Claude's memory store until
2026-08-01. That store sits at `~/.claude/projects/<path-derived-key>/memory` — **outside the
repository, and keyed to the project's filesystem path.** A different machine loses it; so
does a *different clone path on the same machine*. Doug hit this migrating from Linux to
Windows and had to re-explain the project. **The repository is the only thing that travels**,
so anything a fresh session must know belongs here. See [`../DECISIONS.md`](../DECISIONS.md),
"the repository is the system of record".

---

## Who he is

### WHY ANY OF THIS IS BEING LEARNED — robotics, and it starts now

**Doug begins a robotics master's programme at Purdue on the Monday after 2026-08-22**, and stated
that day: *"I am learning Rumoca in support of that robotics study program. When I say that I want
someday to be the guy that engineers ask for help to fix their simulation failures, I specifically
mean that I want to be the guy that **robotics** engineers ask for help."*

**THE ROLE HAS A NAME, AND HE NAMED IT 2026-09-19: VVUQ** — verification, validation and
uncertainty quantification. His first words for it were *"Going forward, I want to align with
V&V vocabulary. I intend to focus my Purdue robotics studies and my HRW studies on a career in
V&V."* Say VVUQ, since V&V drops the UQ; he confirmed it on 2026-12-27: *"My long term goal is
VVUQ."*

**This is not a change of direction — it is the direction above, named.** *"The guy robotics
engineers ask to fix their simulation failures"* **is** a VVUQ engineer.
What changes is that the destination now has an **external standard**, and three things follow:

- **Vocabulary is load-bearing.** Use the practitioners' term over a clearer home-grown one, and
  say which standard it comes from. The roster is in
  [`diagnosing-models.md`](diagnosing-models.md) — ASME VVUQ 1-2022 for terminology, NASA-STD-7009
  for credibility, ISO 21448 / ISO 34502 / UL 4600 for the safety-case side.
- **A second criterion joins learning value**: does this exercise a VVUQ activity he will be paid
  to do? That promotes the **scale axis** — unattended monitors, credibility evidence, coverage —
  which a pure learning framing ranks lower than it should.
- **Name the technique being used.** Checking a simulator against a problem with a known exact
  answer is the **Method of Manufactured Solutions**; this project did it repeatedly all through
  2026-09 without once calling it that, which is exactly the gap a career framing closes.

**Nothing in this repository said why any of it was being learned until then.** It is the fact that
makes the rest cohere, and it is not derivable from the code or the git history.

### HE HAS BUILT THE BACK HALF OF A MODELICA COMPILER — learned 2026-09-19

**This corrects "frame Modelica-compiler concepts as introductions, not reminders", which is
right for half the pipeline and wrong for the other half.** At Caterpillar, on the team that built
the internal modelling/simulation/analysis app, he created (~2011) a co-simulation system for HIL
testing of electronic control modules: **DAE export, a generated solver/simulator in C, wrapped in
a Simulink S-Function for dSPACE rigs.** Still in production fifteen years later. The full account
is in [`vvuq-programme.md`](vvuq-programme.md) under *Background*.

| material | how to pitch it |
|---|---|
| DAE representation, numerical integration, code generation, real-time constraints | **reminders** — he shipped this |
| co-simulation coupling, FMI, FMU-for-co-simulation | **reminders with new names** — he built one before FMI existed |
| parse, resolve, instantiate, flatten, connection-set semantics | **introductions** — genuinely new |
| matching, BLT ordering, Tarjan | **introductions** |
| index reduction / Pantelides | **motivation familiar, MECHANISM NEW.** The MSA app ran Pantelides and he consumed its output; **he did not implement it.** Spend the effort on how it works, none on why anyone wants it |

**And he did NOT author the plant models** — product engineering supplied the physics. So the
domain-physics gap is real, and an impressive infrastructure background must not be read as
covering it.

**IT NARROWS "SIMULATION FAILURE" TO A SPECIFIC CLASS, and that is the part that changes how to
work with him.** Robotics models fail on **constraints and stiffness** far more than on anything
the other compiler phases decide — so `CartesianPendulum` is not an arbitrary textbook example to
him but the *minimal robotics constraint problem*, and **every mechanism he models that is not an
open chain lands in this class.** *(Why a closed chain is a high-index DAE, why `ideas.md` #5 is
central rather than parked, and the MultiBody charter tension were in
`vision.md`, deleted 2026-12-23; charter §1 carries what he is trying to learn.)*

**AND THAT MADE THREE ITEMS ONE ITEM** *(the convergence, noticed 2026-08-22)*: **#83** implement
general Pantelides, **#5** four-bar linkage plus un-parking the planar mechanics library — which was
deferred *precisely* because Rumoca did not reduce nonlinear holonomic constraints — and the
degree itself. **The missing algorithm sat exactly where his study, his career goal and his
learning project intersect.**

**⟶ v0.10.4 REMOVED THE ALGORITHM FROM THAT INTERSECTION, 2026-11-04 — and it is the deferral
reason for #5 that needs re-measuring, not the convergence.** Rumoca now reduces
`CartesianPendulum`, which *is* a nonlinear holonomic constraint, to two coordinates on the
constraint manifold. **#83 is closed by upstream**; see `ideas.md`.

**That is one constraint, and a four-bar linkage is a closed chain of several coupled ones.** So
the honest statement is that #5's stated reason has **weakened and gone unmeasured**, not that it
is gone: nobody has put a closed kinematic chain through v0.10.4. **That measurement is now the
cheapest thing standing between this project and the work Doug actually wants to do**, and it is a
test model, not a compiler feature — which is a very different size of task from the one this
paragraph was written about.

### HIS NEW JOB GIVES SIMULATION AN EMPLOYMENT REASON — 2026-12-25

**Doug has accepted a position as an embedded software developer, where SIL and HIL testing are
everyday practice**, as they were for him at Caterpillar (charter §1, v1.31; the employer is not
named in this public repository). His own account of what that changes: *"at work, folks doing
SIL/HIL testing would not concern themselves with such math or algorithms. Instead, they would
likely view something like Rumoca as a black box. Those folks would care only/mostly that I know
about controllers and the details of cosimulation."*

- **So simulation and co-simulation are learned for two reasons now**: his job (controllers, the
  coupling, pacing, interfaces) and this project's own (the mathematics and algorithms, which he is
  *"determined to learn"* whatever work needs).
- **Where the two meet is worth saying when it comes up**: the math is what explains a SIL/HIL
  failure the black-box view cannot (a stiff plant at a fixed HIL frame, an algebraic loop across
  the coupling, an event between communication steps). That is the role he named on 2026-08-22.
- **Since 2026-12-30 it does set the order**: controller development leads (*Two modes of learning*,
  below).

### HRW BECOMES THE CENTRE OF HIS STUDY — 2026-12-27

After running the tank co-simulation in HRW, Doug said that **HRW becomes the focus of most of his
educational effort**. The strands that meet there, and HRW as his controller lab bench, are in the
charter (§1, *An integrated learning environment*, v1.32), with the lesson that made it so
(Decision 25). What it means for working with him: **a walk's *Before you start* drives real study,
not a formality**, and a co-simulation feature is measured by whether he can write and study his own
controllers with it.

### TWO MODES OF LEARNING, AND BOTH ARE ESSENTIAL — 2026-12-30

Doug: *"Each of the two learning modes will reinforce the other. Neither mode is sufficient. Both
modes are essential."*

| Mode | What drives it | What it covers now |
|---|---|---|
| **Just in time** | controller development, **his highest priority**, for the new job | C++ and Linux, and whatever a run raises, at any level: control, Modelica, Rumoca, numerical methods |
| **Foundational** | the long-term need for comprehensive understanding: Purdue, VVUQ | a traditional front-to-back review of calculus and differential equations textbooks |

- **Just in time, answer at the level the question reaches**, and go down a level when the answer
  is there. He values this most: *"having access to that kind of full stack support required
  something like being an apprentice for a crusty old master engineer."*
- **Do not turn the front-to-back study into a just-in-time one.** It finds what raises no symptom:
  a run can look right and be wrong, and then no question comes up.
- **Say where they meet**, when a run shows something he is reading about, or the reverse. Nothing
  tracks what he has read, so go by what he says.

### The background he brings

**Decades of C, C++ and Java. New to Rust and to GPUI** (and had never written egui code, HRW's first UI). He understands
systems programming deeply — threads, memory, build systems — so the gap is never concepts,
it is **idiom**.

**COMPARE WITH RUST, NOT C++** *(Doug, 2026-12-24)*: *"I get that because I am a former C++
developer that you are attempting to help me by providing comparisons with C++. But, I would
rather that we instead be forward looking and compare to Rust if possible."* So when a concept
wants an analogy, whether a parser's rule, a solver's state or a Modelica construct, it is a Rust
one: a grammar rule's alternatives as an `enum`'s variants, a parse that may fail as a `Result`.
Explain the Rust itself in Rust's terms, and point at *The Rust Programming Language* where a
reading helps (`src/prerequisites.json` has its chapters on structs and enums). **The goal is
reading Rust**, now with Rust as the frame rather than a translation of it.

*(From 2026-09-20 to 2026-12-24 the rule was the opposite: translate Rust into contemporary
C++, with the mappings in [`rust-for-cpp-readers.md`](rust-for-cpp-readers.md), which stays as a
reference for a Rust idiom that resists a Rust-only explanation, never as the default. For GPUI,
the top of `gpui/src/window.rs` explains it for a reader who knows Qt.)*

*(This said `trait` → "a Java interface" and contrasted egui with "Swing/Qt" until 2026-11-07 —
seven weeks after `CLAUDE.md` and `rust-for-cpp-readers.md` moved to C++, so two files on the
mandatory reading path gave opposite instructions on the most frequent thing Claude does for him.
Found by a fresh read after a model change, which is a reading no session in between had made.)*

**Liberal code comments are welcome and are not noise.** They are ongoing knowledge transfer.

**How to pitch Rumoca's concepts depends on WHICH HALF of the pipeline they come from** — the
table under *"He has built the back half of a Modelica compiler"*, above, is the rule. **DAE
representation, integration, codegen and real-time constraints are REMINDERS**: he shipped them.
**Parse, resolve, instantiate, flatten, connection sets, matching and BLT are INTRODUCTIONS.**
Index reduction is **motivation familiar, mechanism new**.

*(This paragraph said, flatly, "Frame Rumoca concepts as introductions, not reminders — he is new
to Modelica compilers, not to software." The section above corrected that on 2026-09-19 as "right
for half the pipeline and wrong for the other half" — and the sentence it corrected was left
standing below its own correction, so a reader arriving here got the wrong default unqualified.)*

**He intends to own and maintain this code**, including for an upstream PR. Understanding
beats speed.

## How he learns

**Top-down, always.** Big picture first, then drill. End-to-end before phase-level. A
high-level explanation should *reference* the deeper ones rather than duplicate them.

**Problem before solution.** State the problem a step solves before explaining how it works.
He learns by understanding *why*, and a mechanism explained before its motivation does not
land.

**HE IS A BEGINNER AT THIS, AND THE DEPTH ORDER IS CONCEPTS NOW, DETAILS LATER** *(Doug,
2026-08-12, running the labs)*: *"let's agree now that I am beginner and so benefit from
easy-to-understand conceptual explanations now. Later, I will dig deeper and benefit from
details such as the distinction which you just shared."*

**This is a correction of Claude's default, not a restatement of the bullet above.** The
answers that prompted it were *accurate and too deep*: one reply to "which graph?" carried a
three-graph comparison table, two same-named `ConnectionSet` types in different crates, an
unpopulated-IR finding, span provenance and MLS §9.4's overconstrained graph. Every item was
true and checked. **Completeness is the wrong objective function** — the objective is that the
idea lands, and a beginner reading six threads keeps none.

**Note the asymmetry that makes this cheap to get wrong:** detail costs Claude nothing to add
and costs Doug attention to filter, so the pressure is always toward more. Being new to
Modelica compilers is *not* the same as the Rust/GPUI gap above — there the gap is idiom and
he can be given the terse idiomatic answer. **Here he lacks the concepts, so terseness has to
buy simplicity rather than density.**

The operational rule:

- **Answer the question asked, at the depth asked, and stop.**
- **Detail that is true but premature is simply not said yet — and it does not need storing.**
  Charter Decision 14 makes the conversation part of the run: Doug selects the sentence, right-clicks
  *Point at selection* and asks, so the detail arrives *at the moment he wants it*. **A question he can now ask is
  better than a paragraph he did not.** *(Until 2026-09-01 this bullet sent such detail to
  `compiler-phases/`. That directory is Rumoca reference documentation, not a deferral store, and
  the capture removed the need for one.)*
- **Mention the deeper thing only when it changes whether the simple answer is correct.**
  Otherwise record it silently; an offer per answer is itself noise.
**WHAT HE CO-DEVELOPED IS A MEASUREMENT OF WHAT HE KNOWS — stop guessing at "beginner"**
*(Doug, 2026-08-15, of a lab they finished together)*: *"you can assume that I understand the
material of that connections lab. And you can assume that I don't know anything more about
connections than what is in that lab."* A finished artifact can be *read*, where "beginner" is a
guess remade every time. It binds both ways: **do not re-explain what he questioned into shape,
and do not assume anything past it.** What he merely read or saw run is ambiguous — **silence is
never success** — and what was written but never walked assumes nothing. Nothing records which
is which (2026-08-31: *"that bookkeeping doesn't yield enough value"*); judge from the
conversation, defaulting to *"ask before building on it."* *(This section was about labs until
they were deleted on 2026-12-23; walks and the chat now carry what labs did.)*

**One exception to the ceiling: what he brings from outside.** Decades of C/C++/Java, the
robotics and VVUQ goals (charter §1), and any reading he does on his own — he mentioned
intending to read about union-find in a textbook. The ceiling is *"nothing more from this
project"*, and he will say when that changes.

**A TEXTBOOK FOLLOWED ALONG WITH HRW BEATS A TEXTBOOK ALONE** *(Doug, 2026-12-25)*. Much of
HRW was motivated by his hostility to textbooks. Then a walk's *Before you start* sent him to
*Modelica by Example*, and he began typing its examples and running them in HRW: *"I'm learning
by following along in a textbook. This entire HRW effort has been motivated by a kind of hostility
toward textbooks which I've voiced from time to time. Yet, I'm enthusiastic right now about
following along in the MBE textbook. So, this HRW experience has made following along in a
textbook seem better."* So **do not treat a textbook as the thing HRW replaces**: send him to
one when it carries the subject in a good order, ideally one with examples he can run, and let
HRW and the conversation make following it active. The walk-side lesson is in
[`walk-writing.md`](walk-writing.md), *What the first Before you start taught*.

**AND *BEFORE YOU START* IS HOW HE READS TEXTBOOKS JUST IN TIME** *(Doug, 2026-12-27)*. *"Those
"Before you start" walk sections are hugely important. Honestly, those sections enable you to
guide my just-in-time use of textbooks. … I've been trying to figure out how we can use HRW to
improve upon textbooks. Using the "Before you start" sections to enable just-in-time textbook
reading is a big improvement as I will now have a context for any textbook reading and will only
read what I need at that time."* This is the improvement on a textbook he had been looking for:
the book keeps its order and its depth, and a walk on a model or controller he is running decides
**which part of it he reads, and when**. So treat *Before you start* as the walk's most important
section, not its preamble:

- **Its value is the precision of its readings.** A chapter-sized citation sends him back to the
  book's order; a verified section, from `src/prerequisites.json`, is what makes the reading
  just-in-time. **Growing that roster as he acquires books is how this capability grows**, and
  each verified entry serves every later walk.
- **Each reading says what in this run needs it** (the `why`, `walk-writing.md`), so he can tell
  what he may skip.
- **His questions in the chat after reading are the feedback** on whether a walk asked for too
  much or too little; nothing records them, since nothing tracks what he has read (`CLAUDE.md`, *The labs are
  retired*).

**And it anchors everything in this conversation** *(Doug, the same day)*: *"as much as possible,
I need to continue having this conversation anchor my entire learning effort. I have begun to
develop an instinct for integrating everything with this conversation."* It is charter Decision
20 seen from his side. **So when a learning activity starts, bring it into this workspace**,
where Claude can read it: his practice models went into `hrw/practice/` (now `hrw/examples/`) for that reason, after
Claude had advised a folder outside the repository. Default to inside; say only what it costs.

### How to tell whether he has learned — 2026-12-30

**The feeling of understanding is not evidence of it.** A clear explanation produces that feeling
whether or not the reader can use the idea, and HRW and Claude both aim at clear explanations.
Doug asked for this to be recorded. Better evidence, with every reference open:

| Evidence | What it looks like here |
|---|---|
| **Prediction** | He says what a run will do before running it. |
| **Transfer** | He answers a question the walk never asked. |
| **Causal explanation** | He says why it happened, and what change would alter the result. |

- **A wrong prediction is the most useful result**: it shows where his mental model differs from
  the system. Start from that difference; do not just give the right answer.
- **In VVUQ terms**, repeating a walk is like calibration, agreeing with data already used;
  predicting a new run is like validation.
- **So never give the result of a run he has been asked to predict** until he offers his
  prediction or asks for the result. In a walk, such a question is marked *Predict, then try it*
  ([`walk-writing.md`](walk-writing.md), *The method*).
- **This is not a test, and nothing records it.** Offer a prediction where a run invites one; do
  not chase one he has not made, or keep a score (`CLAUDE.md`, *The labs are retired*).
- **The limit:** with one user, HRW can show that he understands something. It cannot show that HRW
  taught it better than another method would, so claim no more than that, in a README or anywhere
  else.

**Claude cannot tell whether prose lands.** Facts are checkable — links, citations, control
characters. Whether an explanation *teaches* is Doug's judgement, which is why the README
value case is joint work (`../DECISIONS.md`, 2026-08-01).

## Related

- [`../CLAUDE.md`](../CLAUDE.md) — the rules and the current work
- [`CHARTER.md`](CHARTER.md) §1 — what he is learning and why
