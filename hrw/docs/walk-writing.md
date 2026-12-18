# Writing a walk-through

**Purpose:** how Claude writes a walk-through of one model's compile and run, unasked, and how a
second pass reviews it.
**Status:** live. Followed by the headless Claude that HRW's window starts (*File → Write a walk
for this run*, `src/walk_writer.rs`), and by any session writing a walk by hand.
**Read when:** writing or reviewing a walk.

## What a walk is for

HRW is for learning **the mathematics and algorithms of compiling and simulating Modelica models**
as Rumoca implements them. A walk is a tour of one run that explains **what happened in the
mathematics, and which features of the model or which stages of the compile caused it.** It is not
about the engineering the model represents: a bouncing ball's walk is about root finding, events
and BDF restarts, not about balls (Doug, 2026-12-17; `DECISIONS.md`).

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
- `job.json` — the model's name and stop time.

## The walk file

The format is `compile_report::Walk` in `src/compile_report.rs`, and the marks its prose may
carry are listed at the top of `src/walk_marks.rs`. **Read both before writing.** In short:

```json
{ "title": "…", "question": "…",
  "stops": [
    { "stage": "simulation", "plot": { "show": ["v"], "from": "event(1) - 0.02", "to": "event(1) + 0.03" },
      "text": "…", "why": "…" },
    { "stage": "events", "path": ["roots", 0], "text": "…", "why": "…" } ] }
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

## The method

1. **Read the run's summary, then the source.** Find what is *interesting to the mathematics*:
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

Do not explain the physics of the system beyond what the mathematics needs.

## The review pass

A second Claude rereads the finished walk, **as a sceptic, not as its author**. For every sentence:

- **Is it in the data?** Find it in `report.json` or `source.mo`. A number must be a mark.
- **Is it reasoning?** Then the sentence must say so, and it must be sound. A claim about why
  Rumoca did something needs Rumoca's source behind it, or a hedge.
- **Does each place show what the sentence says it shows?** Open the node in `report.json`.
- **Is a word wrong?** "Rises" of a value that falls, "first" of one that is second, "always" of
  something seen three times.

Remove or hedge what fails; do not add new material. Then check the walk again.

## The worked example

[`walk-examples/bouncing-ball.json`](walk-examples/bouncing-ball.json) is the first walk written
this way, for `specimens/BouncingBall.mo` run to t = 2. A test checks it against a real compile
and run (`compiled::tests::the_worked_example_walk_checks_against_a_real_run`), so it stays a walk
that resolves.
