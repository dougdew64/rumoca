# Writing a walk-through

**Purpose:** how Claude writes a walk-through of one model's compile and run, unasked, and how a
second pass reviews it.
**Status:** live. Followed by the headless Claude that HRW's window starts (the walk chooser's
*Write a walk for the run* or *Write a model walk*, `src/walk_writer.rs`), and by any session writing a walk by hand.
**Read when:** writing or reviewing a walk.

## What a walk is for

HRW is for learning **the mathematics and algorithms of compiling and simulating Modelica models**
as Rumoca implements them. A walk is a tour of one run that explains **what happened in the
mathematics, and which features of the model or which stages of the compile caused it.** A bouncing
ball's walk is about root finding, events and BDF restarts, not about balls (Doug, 2026-12-17;
`DECISIONS.md`).

**But the engineering decides where to look** (Doug, 2026-12-22). A walk chosen from the
mathematics alone misses what the model is for: `Night` has 276 variables, and the ones its
account is about, reactivity and six core powers, are mathematically no more eventful than the
rest. So when the model has a project (*The model's project*, below), read it, choose the stops
and curves it says matter, and give a stop a **story**: what the modelled system is doing there,
from the project, beside `text`'s account of what Rumoca did. The pairing is the point: the reader
can ask whether a feature of the run is the system's physics or the solver's doing.

The reader is Doug: decades of C/C++, built a DAE export and a generated C solver for HIL rigs, so
DAEs, integration and code generation are reminders; matching, BLT, tearing and index reduction
are newer to him. Name the textbook algorithm and the Modelica Specification section where one
applies. Plain sentences, one idea each.

**Accuracy outranks everything.** A walk that says something false teaches it, and the reader
cannot tell which sentence was wrong. Every claim comes from the job folder or from Rumoca's source;
where it is your reasoning rather than something the data shows, say so in the sentence.

## The job folder

- `report.json` — everything the report page shows, as data. It can be megabytes: read it with
  `jq`, a section at a time. The parts that matter most:
  - `.simulation.summary` — the run in sentences: samples, states, step sizes, BDF orders,
    restarts, and **every event with its cause and the root that crossed**. **Start here.**
  - `.simulation.events[]` — `{time, cause, roots: [{index, line, text}], deadlines}`, as
    Rumoca reported them.
  - `.simulation.diagnostics.steps[]` — each accepted step: `start`, `h`, `order`.
  - `.simulation.series[]` — `{name, values}`, against `.simulation.times`.
  - `.stage_summaries.<stage>` — each stage's result in sentences.
  - `.stages[]` — `{key, name, outcome, value}`: each stage's IR. `key` is what a stop's
    `stage` names (`dae`, `index_reduction`, `events`, `solve_lowering`, …).
  - `.source_panel.lines` — the source, line by line.
- `source.mo` — the model's text (absent for a library model).
- `job.json` — the model's name and stop time, and, when the model has a file, `model_file`
  and `project`.
- `questions.md` — only when the walk is written again: Doug's questions about the walk it
  replaces (*Questions asked about a walk*, below). Read it before choosing the stops.

## The model's project

`project` is the folder whose `hrw-project.toml` claims the model (`src/project.rs`), and you
may read all of it. A model no manifest claims has no project, and its walk has no stories.

**Start from `.project` in `report.json`**: the project's own account of this model, read from
its manifest. `.chapters[]` are the chapters that use the model (`name`, and the `narration`
and `page` files); `.drives[]` are the films and figures its runs draw, each labelled as the
page's sources table labels it, with the data file and the tool that wrote it;
`.not_from_model[]` are curves on those pages that are **not** the model's (a published figure
read by eye, say), which a story must never attribute to the model. `.status` is `listed`;
`unlisted` means the project names no chapter for this model, so choose from its README alone.

For a model of HCF (*How Chernobyl Failed*, `~/dev/hcf`) the project also holds:

- the model's **folder**: the component models it is built from (`Rbmk.mo`) and a
  `README.txt` saying what each model shows and **which variables to plot**. Read these first;
  the model's author has already said what matters.
- the **chapters** (`chapters/*.txt`) narrating what the models simulate, and each chapter's
  **sources table** (`chapters/*-sources.md`) citing the documents behind every fact;
- the project's own `CLAUDE.md`, which says how its facts are checked.

Use the project for three things only:

1. **Choosing.** Which question the walk asks, which moments get stops, which curves each stop
   shows. Prefer what the project says matters over what is merely eventful.
2. **Stories.** A stop's `story` says what the system is doing at that stop, in the project's
   terms. **Every story names where it comes from** (`from`): the project file, and the source
   that file cites for the fact, as precisely as it cites it. **Never write a story from memory**:
   a fact the project does not state is left out, however sure you are. A number in a story is
   still a mark read from the run, and where the run is the project's own model, say so ("the
   model's calculation"), as the project does.

A story describes; it does not explain Rumoca. What Rumoca and the solver did stays in `text`,
checked against the run as always. A model without a project gets no stories.

3. **Moments.** The walk's `moments` mark on every plot the instants the project's record names
   (a valve closing, a button pressed, a signal), each a solid line labelled with a few words.
   Rumoca's own events are marked beside them, dashed, by HRW: never write those. Each moment's
   `at` is its time in the run, taken from the model's own statement of its time base
   (`Night.mo`: *"Time zero is 01:23:00"*), and its `from` is cited as a story's is. Label with
   the record's clock where it has one (`"01:23:40 EPS-5 button"`). Choose the moments the
   walk's stops talk about, not every line of a chronology.

## The walk file

The format is `compile_report::Walk` in `src/compile_report.rs`, and the marks its prose may
carry are listed at the top of `src/walk_marks.rs`. **Read both before writing.** In short:

```json
{ "title": "…", "question": "…",
  "stops": [
    { "stage": "simulation", "plot": { "show": ["v"], "from": "event(1) - 0.02", "to": "event(1) + 0.03" },
      "story": { "text": "…", "from": ["hcf/chapters/….txt", "INSAG-7, Annex I, p. 71"] },
      "text": "…", "why": "…" },
    { "stage": "events", "path": ["roots", 0], "text": "…", "why": "…" } ],
  "moments": [
    { "at": "40", "label": "01:23:40 EPS-5 button", "from": ["hcf/models/Night.mo, header; INSAG-7 Annex I, Table I-I"] } ] }
```

- A stop is a **place**: a node of a stage's IR (`stage` + `path`), a whole stage (empty
  `path`), a node of Flatten's instance tree (`tree`), or the plots (`stage: "simulation"` with
  `plot`: which curves, over which window).
- **Never type a number from the run.** Write `{{event(1):.4}}`, `{{max(v)}}`,
  `{{at(solver.order, event(1))}}`: the mark is read from the run when the walk is checked, so it
  cannot be wrong and cannot go stale.
- `[[src: der(h) = v]]` links the one source line holding that text.
- `[[hrw://stage/SolveLowering/node/events.root_conditions | root condition 0]]` links a place
  in the compile. **Link stages by their HRW names** (`SolveLowering`, `IndexReduction`,
  `Events`, …), not by the stop keys; the node path is dotted, with `[i]` for an index.
- **No `t_end`.** The walk is about the run in `report.json`.
- `text` is what to look at; `why` is the mathematics behind it, shown beneath, open.
- `story` (optional) is what the system is doing, from the model's project, shown above `text`
  in its own band with its `from` beneath it. A story with an empty `from` is refused.
- `moments` (optional) are the system's instants, marked on the plots. A moment with an empty
  `from`, or an `at` outside the run, is refused. `text` may then point at the pair a reader
  sees: a moment on a dashed line is one the model schedules (a time event); a moment with no
  dashed line beside it is one the model computes, or does not reproduce.

## The method

1. **Read the model's project, if it has one, then the run's summary, then the source.** The
   project says which variables and moments the model is for; choose among those first. Then
   find what is *interesting to the mathematics*:
   events and why there are as many as there are, restarts, where the step size or the order
   changes, states that index reduction chose or demoted, equations that tearing or
   simplification removed, a variable whose curve breaks.
2. **Pick one question the run answers**, and make it the walk's `question`. One question, four to
   six stops. *"A bounce is a jump in v. How does Rumoca find it, what does the solver do there,
   and which parts of the compile decided that?"*
3. **Order the stops top-down**: the whole run first; then the moment that matters, close up;
   then the stage of the compile that caused it, with links into it. Each feature of the run should
   end at the compile stage that produced it.
4. **Zoom the plots** to the moment each stop is about, with windows written as marks
   (`event(1) - 0.02`), and show only the curves that stop talks about: one y-axis for variables
   of different sizes shows none of them.
5. **End a stop with a question** where it helps (*Before the next stop: …*), answered by the
   next stop.
6. **Check it**, with the command you were given, until it passes.
7. **Reread every sentence against the data**, as the review pass below does, before you finish.

## What the data does not show

The diagnostics show *what* the solver did, never *why*: its step and order rules are inside
Rumoca's solver. **Say what happened; where you explain why, say it is your reasoning**, or read
the solver's source and cite it. The two sentences the BouncingBall walk first got wrong were both
of this kind: *"loads h, the first state"*, when the program only loads h, and a reason for the
step growing that the data did not show.

Do not explain the physics of the system in `text` or `why` beyond what the mathematics needs.
The physics belongs in a stop's `story`, from the model's project, with its sources.

## Model walks

A **model walk** (Doug, 2026-12-23) teaches the model itself: what it is for, how it is built,
what each part says, where every number comes from, and what it assumes. It is about no run, so
it has **no plot stops** and reads nothing from `report.json`'s `simulation`. The job folder's
`job.json` says `"kind": "model"`.

Its stops, top-down:

1. **The question the model answers**: a stop on the whole Flatten stage, with the model's own
   header quoted by `[[src: …]]` and, where the project has one, a story from its narrative.
2. **Its structure**: a `tree` stop on Flatten's instance tree, saying what the components are
   and why there are as many as there are (Night: six copies of one core, one per account).
3. **Each component that carries the account**, one stop each: its equations as `[[src: …]]`
   links, what each term means, and the source the physics comes from, as a story.
4. **The parameters that matter**: each value as `{{param(soviet.beta)}}`, never typed, and where
   the value comes from, quoted from the comment beside it with `[[src: …]]`, or from the
   project as a story. A binding that is an expression is not a `param`: quote its line.
5. **The assumptions and simplifications**, as the model's comments state them, each quoted,
   with what it costs.

Rules particular to a model walk:

- **Quote, don't paraphrase, what the model says of itself.** A comment quoted with
  `[[src: …]]` is checked: the text must be on exactly one line of the source. A paraphrase is
  checked by nothing.
- **A number is a `param`, or it is quoted.** Never type a parameter's value.
- **Where the narrative and the model disagree**, say so plainly in a stop, quoting both. That
  is the most useful thing a model walk can find.
- Rumoca's own account (`text`, `why`) is how the model is compiled: which stage made a
  component's equations, what Flatten made of a parameter's binding. Keep it short; the model is
  the subject.

## The review pass

A second Claude rereads the finished walk, **as a sceptic, not as its author**. For every sentence:

- **Is it in the data?** Find it in `report.json` or `source.mo`. A number must be a mark.
- **Is it reasoning?** Then the sentence must say so, and it must be sound. A claim about why
  Rumoca did something needs Rumoca's source behind it, or a hedge.
- **Does each place show what the sentence says it shows?** Open the node in `report.json`.
- **Is a word wrong?** "Rises" of a value that falls, "first" of one that is second, "always" of
  something seen three times.
- **Is a story's every fact in the files its `from` names?** Open them. A fact found nowhere
  there is removed, not hedged: a story is the project's claim, and a guess is not. The same
  for each moment: its time and its words must be in the files its `from` names.

Remove or hedge what fails; do not add new material. Then check the walk again.

**When the job folder has `questions.md`, check one thing more: each question is answered** in
the stop it was asked at, or in a stop added for it. An answer the review removes as unsupported
leaves its question unanswered; say so in the pass's last lines, rather than letting the walk
look as if it answered.

## Questions asked about a walk

Doug asks about walks in the chat, not in the window (charter Decision 19). **Each question asked
about a walk HRW wrote is recorded in its job folder**, `.hrw-bridge/walks/written/<walk>/questions.md`,
so that *Write it again* answers it in the walk itself and the next reader does not have to ask
(Doug, 2026-12-23: walks should get better from the questions asked about them). The context hook
names the file whenever a walk is open. **Questions are temporary**: the finished walk is
committed in `hrw/walks/`, the questions never are, and a rewrite that answers them deletes
them, since the walk now carries the answers.

**The answering session records**, after answering: one entry per question, appended, never
rewriting an earlier one.

```markdown
## Stop 3 — Flatten: the tree > soviet.hold
**Asked:** What is a binding equation?
**Answered:** A declaration's `= expression` becomes an equation of the flat model; Flatten
keeps it as the variable's binding rather than as a separate equation.
```

- The heading names the stop from the hook's `walk open:` line, which reads `stop 3 of 6:
  <place>`: write `Stop 3 — <place>`. At the walk's question (`at its question, before stop 1`)
  write `Before stop 1`; a question about the whole walk, `The whole walk`.
- `Asked` is Doug's question, in his words. `Answered` is one to three sentences of what the
  answer said; a wrong answer he corrected is recorded as corrected.
- A question asked from an exported page names its walk by title; find the walk under
  `hrw/walks/` by `walk.json`'s title, and record in the job folder of the same name under
  `.hrw-bridge/walks/written/`. An earlier version of a walk can share the title:
  take the one written for the model's text as it is (its `source.mo` is the file's text), and
  of those the newest `done.json`.
- A walk HRW did not write (opened by `hrw://walk/…`, or one of `docs/walk-examples/`) has no job folder; its
  questions are not recorded.

### Writing a walk again

*Write it again* **revises the walk; it does not start over.** The walk it replaces is in the job
folder as `walk.previous.json`, and the questions asked about it in `questions.md`. The writer:

- **starts from `walk.previous.json`** and keeps every stop and sentence that the current
  `report.json` and the project still support, so an answer an earlier rewrite added survives
  this one. What no longer checks (a model edited since, a Rumoca change) is corrected, not kept.
- **answers each question in the walk**: in the stop it was asked at, inside its sections (the
  system's story, or Rumoca's account), or in a stop added where it belongs. The answer recorded
  is a starting point, not a quotation; it obeys every rule above like any other sentence.
- **reads the questions as a map of what the walk failed to say.** Several about one stop mean
  the stop explains too little; a question about a term means the walk used it undefined.
- **never edits `questions.md`**. HRW deletes the questions the rewrite was given once the new
  walk has passed and is published; one asked while it was written waits for the next rewrite
  (`walk_writer::Job::replace_with`).

## The worked example

[`walk-examples/bouncing-ball.json`](walk-examples/bouncing-ball.json) is the first walk written
this way, for `specimens/BouncingBall.mo` run to t = 2. A test checks it against a real compile
and run (`compiled::tests::the_worked_example_walk_checks_against_a_real_run`), so it stays a walk
that resolves.
