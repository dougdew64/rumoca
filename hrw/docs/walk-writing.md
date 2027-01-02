# Writing a walk-through

**Purpose:** how Claude writes a walk-through of one model's compile and run, unasked, and how a
second pass reviews it.
**Status:** live. Followed by the headless Claude that HRW's window starts (*Write a model walk* on
the Source tab's Summary, *Write a walk for the run* on the Simulation tab, *Write a walk for the
co-simulation* on a scenario's, a stage's *Write a walk of …*, `src/walk_writer.rs`), and by any session writing a walk by hand.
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

The reader is Doug: decades of C/C++ (compare with Rust, never C++), built a DAE export and a generated C solver for HIL rigs, so
DAEs, integration and code generation are reminders. Name the textbook algorithm and the Modelica Specification section where one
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
- `walk.previous.json` — only when the walk is written again: the walk it replaces, to revise
  (*Writing a walk again*, below).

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
- **Every pronoun must have one clear referent; where it does not, repeat the noun** (Doug,
  2026-12-27, on *"In this reactor steam adds it"*). It holds for *it, its, they, that, this, one*
  and *the two*, in stories, text, *Why* and captions. Look hardest at a sentence whose neighbour
  was edited: a sentence put in between takes the referent away.
- **Never type a number from the run.** Write `{{event(1):.4}}`, `{{max(v)}}`,
  `{{at(solver.order, event(1))}}`: the mark is read from the run when the walk is checked, so it
  cannot be wrong and cannot go stale.
- `[[src: der(h) = v]]` links the one source line holding that text.
- `[[hrw://src/crates/rumoca-compile/src/parse.rs#expanded_document_source | the expansion]]`
  links Rumoca's code (a stage walk's, *Stage walks* below): a file under the repository and a
  symbol defined in it, both checked.
- `[[hrw://page/examples/cosim/timelines.html#frozen/first-missed-deadline | that moment]]`
  opens a page of recorded runs **in a VS Code tab**, at a named moment; the check refuses a moment
  the page does not have. `python3 examples/cosim/record_timelines.py --at '#frozen/reads-S8'`
  prints what the page holds there. The walk stays at its stop. Tell the reader what to look at,
  and to come back. The `question` may carry such a link too, or one to the code, but no mark that
  reads the run.
- `[[hrw://stage/SolveLowering/node/events.root_conditions | root condition 0]]` links a place
  in the compile. **Link stages by their HRW names** (`SolveLowering`, `IndexReduction`,
  `Events`, …), not by the stop keys; the node path is dotted, with `[i]` for an index.
- `diagram` (optional) draws a picture from the compile's data under the stop's text:
  `{ "kind": "tree", "path": [...], "depth": 3 }`, a subtree of the stop's stage, a box per
  node, laid out by HRW (`src/diagram.rs`). Add `"file": "Rbmk.mo"` on a `parse` stop to
  draw from another file of the compile unit. **The walk names the place; it never draws.**
  A path that does not resolve, or a diagram of more than 60 boxes, refuses the walk: start
  deeper, or lower `depth`. A diagram leaves out positions and empty, null or false fields,
  and draws a token as its text; say nothing about what it leaves out as if it were absent
  from the tree. Two more kinds, on a `parse` stop, are drawn from the parser's own record of
  this compile (`.parse_traces`): `{ "kind": "tokens", "line": 101 }`, every token the scanner
  made on that line (whitespace faint, since the parser skips it), and
  `{ "kind": "derivation", "line": 101, "rule": "component_clause" }`, the grammar rules the
  parser applied to the first `component_clause` on that line, down to its tokens. Both take
  `file` for another file of the compile unit.
- `figure` (optional) draws a **figure or a film from the run** under the stop's text
  (*Figures and films*, below).
- `[[hrw://breakpoint/src/crates/rumoca-phase-parse/src/elements.rs#process_component_clause |
  process_component_clause]]` offers a **breakpoint** at that function: one click arms it, and
  it stops there when the code next runs under the debugger (*Debug HRW (GPUI window)*, then a
  compile). Rust or C++ in the repository, by a name or by `#line:` (*Stage walks*);
  the check refuses anything else. A co-simulation's controller stops under *Debug co-simulation
  controller*; any other C++ program needs an entry of its own. VS Code
  removes these breakpoints when a debugging session ends.
- `prerequisites` (every walk lists them; *The method*, step 0) are what the walk builds on,
  drawn as *Before you start* under the question: each `{ "concept": "…", "why": "…",
  "read": "<id>" }`. **`read` is an id from HRW's list of verified readings,
  `src/prerequisites.json`, and nothing else**: an id not on it refuses the walk. **A concept
  with no reading on the list is not listed**: the walk explains it, at the stop that first
  needs it (*The method*, step 0). Never put a book, chapter or URL in the walk yourself. (An
  item without `read`, drawn as *no reading on HRW's list yet*, is from before that rule.)
- **No `t_end`.** The walk is about the run in `report.json`.
- `text` is what to look at; `why` is the mathematics behind it, shown beneath, open.
- **Headings in `text` say where each part of it happens** (Doug, 2026-12-31). A paragraph of its
  own, exactly one of these, each at most once in a stop; any other refuses the walk. With no
  heading the text stands under *In Rumoca*, so use them whenever it is about anything else, as a
  co-simulation's usually is. Only the headings a stop uses are shown, and `why` continues the last.
  - `## In the plant`: what the simulated plant does.
  - `## In the controller`: the controller's program, its schedule, control law and settings.
  - `## In the loop`: what the two do together and neither does alone, such as a swing.
  - `## In Linux`: sleeping, interrupts, the scheduler, the network.
  - `## In Rumoca`: compiling, solving, the co-simulation's passes.
  - `## In the metaphor`: a picture that explains, such as the letters. Its pieces are tied to the real
    ones there, and where it misleads is said there (*Metaphors*, below).

  *In the system* is the real thing, and only a `story`, which cites its source, stands under it.
- `story` (optional) is what the system is doing, from the model's project, shown above `text`
  in its own band with its `from` beneath it. A story with an empty `from` is refused.
- `moments` (optional) are the system's instants, marked on the plots. A moment with an empty
  `from`, or an `at` outside the run, is refused. `text` may then point at the pair a reader
  sees: a moment on a dashed line is one the model schedules (a time event); a moment with no
  dashed line beside it is one the model computes, or does not reproduce.

## The method

0. **Decide the prerequisites first** (Doug, 2026-12-24): the concepts the walk will build on
   and not teach, each with its reading from `src/prerequisites.json`. **Assume no prior
   knowledge**: *"If you add something to a walk's 'Before you start' section which I already
   know, then I will just skip that item."* So list everything the walk assumes, the
   mathematics, the compiler concepts, Modelica and Rust alike, with no guess at what he
   already knows. This fixes the walk's floor: what is below it is linked, not explained,
   and what is above it is the walk's, or is left to his questions. Say in each `why` which
   stops need it.

   **The readings teach what is general; the walk teaches what no reading can** (Doug,
   2026-12-24: *"if a concept is discussed in a book, web page or other such resource, then it
   should be sufficient to merely reference that concept in the 'Before you start' section … If
   you cannot identify and link such a resource, then you should explain the concept in the
   walk. In general, the walks should attempt to provide the scenario, model, simulation and
   Rumoca details which will not be available in the resources"*). So test each paragraph: could
   a book say this? Then it is a prerequisite, named and linked, and the walk does not teach it.
   Only this scenario, this model, this run or Rumoca's code can say it? Then it is the walk's.
   A concept no reading on the list covers is explained in the walk, briefly, where it is first
   needed.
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
   **Every stop says how its plot belongs to its words** (Doug, 2027-01-01): which point or curve to look
   at, and what it has to do with the text, in a line that begins **Look at the plot:**. Choose the window so
   that the thing talked about is in it. Where no plot can show it, say so and why; where the stop is about
   something else, say that the plot doesn't matter there. A plot nobody mentions makes the reader look for a
   connection that is not there.
   Name a place by its time: a curve has no dots to count. Read a pass's value between two passes
   (`at(q_in, 0.35)` for the pass at 0.3 s), and look at the drawn number: exactly on a pass it can be the one before.
5. **End a stop with a question** where it helps (*Before the next stop: …*), answered by the
   next stop. **A question marked *Predict, then try it* is the other kind** (Doug, 2026-12-30): it
   asks about a run the walk does not show, the reader's own run answers it, and **the walk never
   does**. Neither the writer nor the review pass adds the answer or hints at it; say in the stop
   that the answer is not given, and how to make the run. Why: `working-with-doug.md`, *How to
   tell whether he has learned*.
6. **Check it**, with the command you were given, until it passes.
7. **Reread every sentence against the data**, as the review pass below does, before you finish.

## Figures and films

Doug, 2026-12-27, asked for a run walk whose graphics explain as the Parse walk's do. A stop of
any walk with a run may carry a `figure` (`src/figure.rs`; each kind's fields are
`FigureSpec`'s). **As with a diagram, the walk names variables and an event; HRW draws, from the
run's samples, steps and events.** A figure that cannot be drawn truly refuses the walk.

| `kind` | what it shows | fields |
|---|---|---|
| `solver` | a film of the run as the solver lived it: curves against the clock, joined to every step below, coloured by order | `show` (above zero: the scale is logarithmic), `level`, `captions` |
| `event` | a film of one event close up: the steps to it, what was kept, the restart, the climb back | `event` (from 1), `show` for a time event |
| `balance` | a film of a sum and its parts, each bar starting where the last ended | `terms` (`var`, `label`, `colour`), `total`, `unit`, `symbol`, `level`, `beside`, `from`, `to`, `captions` |
| `lanes` | whose relation caused each event, over the one order all share | `from`, `to` |
| `crossings` | when each variable first passed a value, against a recorded time | `of`, `above`, `record`, `symbol` |

`walks/HCF/Night/Night-7984f09d5d0c970b/` uses all five. What it taught:

- **One figure, one idea, and the text says what to look at.** Name the part to watch (*"watch
  the bottom bar, not the big ones"*). A film nobody was told how to read is decoration.
- **Prefer the figure that shows a cause.** The plots beside the walk already show what happened;
  a figure earns its place by showing why: a sum's parts, a step thrown away.
- **Captions carry the story of a film**: `{ "at": "<expression>", "text": "…" }`, shown from that
  moment, with the film held while they are read. Number marks work in them; links do not. Three
  to six, each on a moment where something turns (`tmax(…)`, `first(…)`, `event(N)`). An `event`
  film writes its own.
- **Pair two figures of one kind to teach a difference**: a scheduled event, then one that had to
  be found.
- **Do not repeat in prose what the figure's own words say**, and check every general phrase
  (*"a hundredfold"*, *"every"*) against all the events, not the one you looked at.
- **Look at it** before you finish: `WALK=<walk.json> FILM=6 cargo run --example shot -- …` from
  `hrw/gpui` draws each stop and six frames of each film.

## Metaphors

**Read [`metaphors.md`](metaphors.md) before using one.** If HRW's window started you, there is nobody
to ask: explain directly, unless Doug has already chosen a metaphor for the idea. The review pass
checks a metaphor against the same file.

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

## Stage walks

A **stage walk** (Doug, 2026-12-24) teaches **how one compilation stage works**, on this model,
through Rumoca's code. The stage's Summary already says *what* the stage did on this compile;
the walk teaches the concepts behind it, which Doug needs once and the Summary should not carry.
`job.json` says `"kind": "stage:<key>"` (`stage:parse`). It is about no run: **no plot stops**,
and nothing from `report.json`'s `simulation`. Parse's is the first; the rules below are general,
and the section *Parse* after them is particular.

**Its outline is the stage's Summary**: `.<key>_view` in `report.json` (`.parse_view`), whose
`narrative` is the account of what the stage did, paragraph by paragraph (each a list of spans:
`text`, `strong`, `code`, and `link` with its `base` and `path`), and whose `files` and `stats`
are the table. **Follow the narrative's order**, and give each of its claims the stop that
teaches the concept behind it. The facts the walk states about this compile come from there or
from the stage's tree; the walk adds the *how*, never a different *what*.

Each stop, in this order:

1. **The problem first.** What the stage must solve at this step, in a sentence or two, before
   any mechanism (Doug learns top-down, problem before solution).
2. **The model's own instance.** The stop's place shows this model's piece of the stage's output
   (a node of its tree), and the prose quotes the source line it came from with `[[src: …]]`.
3. **The code that did it**, linked: `[[hrw://src/<file from the repository root>#<symbol> |
   the words]]`, for example
   `[[hrw://src/crates/rumoca-phase-parse/src/modelica.par#component_clause | the grammar rule]]`.
   The symbol is a function, struct, enum, const or type name, an enum variant or field that
   opens its line, or a grammar rule's name. **A C++ file works too** (a function, class, struct,
   enum or namespace). For a place with no name, such as a loop, `#line:` and the line's text
   without its spaces: `main.cpp#line:while(true)`, which must be on exactly one line; close every
   parenthesis it opens. **The check refuses a link whose file or symbol is
   not in this checkout**, so a link that passes points at real code; that it points at the
   *right* code is yours to make true.

Rules particular to a stage walk:

- **Read every function you link, and claim only what it does.** A claim about how Rumoca works
  comes from the source in this checkout: never from a function's name, a comment's promise, or
  memory of how compilers usually work. Where you reason beyond what you read, say so.
- **Name the textbook concept once, where it first appears** (for Parse: token, lexer, grammar,
  LL(k), recursive descent, abstract syntax tree, error recovery). One with a reading is named,
  not taught: its reading is in *Before you start* (step 0). One with no reading is explained,
  and a programming construct may be compared with **Rust**'s, never C++'s (Doug, 2026-12-24: *"I would rather
  that we instead be forward looking and compare to Rust if possible."*).
- **Past tense for what happened on this compile; present for how the code works.** *"Parse made
  one `StoredDefinition` for Night.mo"*, but *"`update_document` returns early when the text is
  unchanged"*.
- **Stay in the stage, and link back, never forward** (charter Decision 22). The next stage
  appears only as what this one left undone, as the Summary's last paragraph says.
- **Stories are rare.** A stage is about Rumoca, not the modelled system; give a story only where
  the project says something about the stage itself.
- Six to nine stops.

### What the first stage walk taught

Night's Parse walk (`walks/HCF/Night/Night-parse-0f00a08ac0bdd24b/`, 2026-12-24) was the first
stage walk, and Doug's verdict on finishing it is the measure for the ones after it: *"I
feel like I could begin asking you questions … The main thing is that your walk explained just enough for me to
begin asking questions. You did a good job by not explaining too much."* And: *"Your walk is not
ideal, but it's a great first attempt upon which we can build."*

**So a stage walk succeeds when it starts the questions, not when it finishes the subject.** What
did that, and is worth keeping:

- **Restraint.** Each stop explained one thing and stopped. A walk that tried to teach parsing
  whole would have left nothing to ask.
- **It named the fundamentals it rests on.** By naming each textbook concept once where it
  appeared (token, grammar, derivation, LL(k), abstract syntax tree), it told him what to go and
  read before asking about Rumoca's specifics. That is a result, not a shortfall: the reading is
  his, the questions come after.
- **It gave him starting points in Rumoca**: code links, two breakpoints that stopped where the
  prose said, and one declaration followed through tokens, derivation and tree.
- **It ended on what the stage leaves undone** (a type name still unresolved), which is where the
  next stage's questions begin.

**Still open.** Doug did not say what is not ideal; ask him before changing these rules for it.
One improvement noted the same day and not yet made: the breakpoint stop could say that a file
kept from an earlier compile never reaches the parser, so its breakpoint does not fire for it.

### What the first *Before you start* taught

Night's Model walk listed *Modelica by Example* among its readings (2026-12-24). The next day
Doug began typing its examples into `hrw/examples/modelica-by-example/` and simulating them in
HRW: *"Although the opportunity had been there for a long time, I've just now begun learning
Modelica by authoring models here in VS Code and then opening those in HRW. All of this is
happening because you listed the Modelica by Example site in the "Before you start" list."*

**So a reading he can practise from is worth more than one he can only read.** What did it:

- **The reading was named at the moment it was needed**, by a walk he was about to take, not on
  a list of things worth reading someday. The opportunity had existed for months.
- **The reading has examples to type and run, and HRW runs them.** The book supplies the order
  and the model; HRW shows what Rumoca does with what he typed; the conversation answers what
  neither does. Prefer such a reading when the list offers a choice.
- **It changed how Doug sees textbooks**, which much of this project was a reaction against:
  *"this HRW experience has made following along in a textbook seem better"*
  (`working-with-doug.md`, *How he learns*). So a walk sending him to a textbook is not a
  retreat from HRW's purpose: the textbook gives the sequence, and HRW and the conversation make
  following it active.

### Parse

- **The stage's tree is the opened file's `StoredDefinition`.** A stop's `path` starts at it:
  `["classes", "Night", "components", "soviet"]`. **Every other file of the compile unit has its
  tree too**, in Parse's *Compile unit* view (`.parse_unit` in `report.json`, keyed by the
  file's name as the Summary's table shows it): a stop with `"file": "Rbmk.mo"` and a `path`
  in that file's tree opens it there. Use one where the prose is about that file.
- **Use diagrams where a structure is the point**: the AST node a declaration became, and an
  expression's tree, where precedence is nesting (`k_rise`'s binding). A diagram is of a
  small subtree; a whole class is too big to read.
- **Show the scanner and the parser at work on the same declaration**: a `tokens` diagram of
  its line, where tokens are the concept, then a `derivation` of its rule, where LL(k) and
  recursive descent are (the derivation is the parser's descent, top-down, and a folded chain
  is the expression grammar's levels of precedence), then a `tree` of the AST node it became.
  Read `modelica.par` for the rules the derivation names.
- **Offer a breakpoint where a stop's code can be stepped through** (`docs/ideas.md` #103): at
  the function that does what the stop explains (`update_document`, `parse_to_syntax`,
  `process_component_clause`), and say in the prose what Doug will see when it stops. One or
  two in a walk, where stepping teaches more than reading.
- **How the libraries' trees were got is in the Summary** (`.parse_view.libraries` and the
  narrative's first paragraph): from Rumoca's on-disk cache, parsed, or reused from an earlier
  load in the same run of HRW. Say which, as the Summary does.
- **The narrative's code links are the starting points**: `register_file`, `update_document`,
  `expanded_document_source`, `modelica.par`, `parse_to_syntax`, `StoredDefinition`, each
  resolved in `.parse_view.narrative`. Follow them into the code and link what you find there.
- **Show the grammar at work on one declaration of this model**: the rule in `modelica.par` that
  matched it, the generated parser's part in that, and the AST struct it filled
  (`crates/rumoca-ir-ast/src/nodes.rs`), with the tree node as the stop.
- **What happened on this compile is in the Summary**: which files were parsed and which kept
  (`stats`, *Parsed*), and that nothing was expanded or failed. Say what the table says, in
  the past tense, and teach why it could be so.

## Co-simulation walks

A **co-simulation walk** (2026-12-27) is a tour of **one co-simulation run**: a Rumoca plant and
a controller in its own process, exchanging packets once per pass (`docs/cosimulation-plan.md`).
It teaches what happened **between the two**: what the controller sent, what Rumoca set on the
model, how the solver covered each pass, and what went back. `job.json` says
`"kind": "cosimulation"`, and names the `scenario` the run was made from.

**The run cannot be made again to the same result**, since the controller and its operator
decide it, so the walk keeps it (`run.json` beside the walk) and is always checked against it.
Never write `t_end`.

What the job folder adds:

- `.cosimulation` in `report.json`: the scenario's file name and `scenario_text` (the TOML:
  its `[sim] dt`, its routes, which model inputs the controller drives), the `pacing` the run
  used, how it `ended`, and `passes[]`, each `{pass, time, received, inputs, sent, steps,
  events}`: what the packets received decoded to, by route; the inputs set on the model before
  it advanced; what the sensor packet carried; the solver's accepted steps during the pass
  (`start_time`, `accepted_time`, `order`); and any event it entered Event Mode for. These are
  Rumoca's own records (`PassRecord`), field for field.
- `.simulation` is the run as the window draws it: **one sample per pass**, at the time the pass
  ended, and `.simulation.diagnostics.steps[]` the solver's steps, all passes joined. A curve
  is sampled at the passes, never between them; say so where a reader might take it for more.
- **The scenario's folder** (`job.json`'s `scenario`) holds the model and **the controller's
  source**. Read the controller to say what it does (its law, its gains, its period), and quote
  or cite the file for each claim about it: like a story, it is never from memory. The
  controller is not Rumoca, so what it does belongs in `story`-like sentences with the file
  named, and what Rumoca did in `text`.

- **A realtime run also has HRW's clock** (2026-12-30, `src/plant_clock.rs`): `.simulation.clock`,
  how many milliseconds the plant was behind the clock at the end of each pass, and which passes
  got no order (the plot and the Summary say *order*, as the walks do; the code says *command*). In a mark: `clock.behind`, `clock.missed`. **Say that HRW measured it**: Rumoca
  has no notion of lateness, and is not to be given one. A lockstep run has none, by design.
- **"Every pass got a command" does not mean every command was in time.** A command that misses
  its pass is taken up by the next one, so each pass still gets one, answering an older reading.
  Work out which reading a command answers from the control law before saying what lateness cost.

What to look for, beyond a run's walk:

- **The order of a pass**, as Rumoca's loop runs it in lockstep: wait for the controller's
  command, set the inputs, advance one `dt`, send the sensor. Read it in
  `crates/rumoca-sim/src/scheduled_sim/executor.rs` and link what you cite. A command therefore
  answers the sensor of the pass before; the `received` and `sent` columns show it.
- **What the solver does inside a pass.** Steps may run past a pass's end, the value at the
  pass's time then interpolated, so a pass can end with no step of its own; the steps show it.
- **What an input change does to the solver.** `set_inputs` restarts the integrator's history
  when an input changes (`crates/rumoca-solver/src/fmi_me/session/inputs.rs`, its doc comment).
  Look in the steps for what that does to the order and the step size after each change, and
  say only what the data shows.
- **Between two passes the input is held**: the model sees the value set at the pass's start
  for the whole `dt`. Show it on `q_in` (or whichever input the scenario drives) against the
  plant's response.

Stops, top-down: the whole run and what the controller was asked to do; one pass close up
(its `received`, `inputs`, `sent`, and steps, with `from`/`to` a pass's start and end as
numbers or marks); the solver's response to the controller's changes; then where in Rumoca's
loop and session that behaviour comes from.

## Lessons

A **lesson** is a walk that teaches one idea, at any level of the stack (Doug, 2026-12-31; charter
Decision 28). It is written when he asks for it, and the rules above hold for it too.

- **One idea**, and it starts from something he already knows.
- **Every effect has a switch.** Show the effect with its cause on, and again with its cause off.
  That takes more than one run, and a walk keeps only one, so runs laid over each other go on a page
  the walk opens (`[[hrw://page/…]]`); `examples/cosim/lateness.html` is the first.
- **The walk leads; the page is explored.** Say what to look at on the page, then to come back.
- **One set of words** for a film, its walk and the pages they open (Doug, 2027-01-01). On the tank: *order*
  (a flow; the code's command, `Command`), *reading* (`Sensor`), *the level we want* (setpoint), *deadline*
  (drawn as a tick), *pass*, *plant*. Give the code's own word once, where the reader will first meet it.
  A walk about the solver says *command* instead, and says why: its plots have a BDF *order*.
- **Explain what many plants share once, in a topic**, and link to it (Doug, 2027-01-01). A topic has its
  own contents, `walks/topics/<topic>/contents.json`, and a plant's contents name the topics it
  `builds_on`. The first, `talking-and-waiting`, is how messages cross between any plant and its
  controller, and what each program waits for; a co-simulation walk, film or page links to its film
  (`[[hrw://page/examples/cosim/talking_film.html#film/by-the-door | …]]`) and does not explain it again.
  Its metaphor is letters between two houses, and its mapping is under the film.
- **Give a Linux command that shows the mechanism** (Doug, 2027-01-01, on `ss -uanp`): it connects the
  highest level of the stack to the lowest. The first time a tool appears, say what it is, **why it is needed**
  (what nothing else on screen can show), what each option does, and how to read what it prints. Run it yourself
  first.
- **A topic's walk** is a walk of one plant's run, published with that plant's walks. The topic's contents name
  it by its path from `walks/`, with the `example` (the scenario or model, from `hrw/`) to open for it.
- **Put it in the contents**: `walks/<project>/<Model>/contents.json` lists each idea with its question,
  film, walk and pages, in the order to take them. A test fails on one left out. When a walk replaces
  another, mark the old one `early` or delete it.
- **Do not size a lesson by the clock.** It takes as long as it takes. Lessons are few and deep, and
  the next one waits until he says he has finished the last. Deep does not mean long: the depth is
  in what he can explore and ask.

The first is *Late, and it doesn't matter* (`walks/plain/TankLevel/TankLevel-cosim-c2f2a781dfdd1cc0/`).

## The review pass

A second Claude rereads the finished walk, **as a sceptic, not as its author**. For every sentence:

- **Is it in the data?** Find it in `report.json` or `source.mo`. A number must be a mark.
- **Is it reasoning?** Then the sentence must say so, and it must be sound. A claim about why
  Rumoca did something needs Rumoca's source behind it, or a hedge.
- **Does each place show what the sentence says it shows?** Open the node in `report.json`.
- **Is every pronoun's referent clear?** If a reader could take it two ways, write the noun.
- **Does the stop say what its plot has to do with its words?** And is that in the window shown?
- **Is a word wrong?** "Rises" of a value that falls, "first" of one that is second, "always" of
  something seen three times.
- **In a stage walk, does each claim about Rumoca's code match the code its link opens?**
  Read the function, not its name. A claim the code does not bear out is removed or hedged.
- **Is a story's every fact in the files its `from` names?** Open them. A fact found nowhere
  there is removed, not hedged: a story is the project's claim, and a guess is not. The same
  for each moment: its time and its words must be in the files its `from` names.

Remove or hedge what fails; do not add new material. Then check the walk again.

## Improving a walk from the conversation

Doug asks about walks in the chat, never in the window (charter Decision 19), and **nothing is
recorded while he asks** (Doug, 2026-12-24). Whether a question should change a walk is decided
by the answer and the exchange after it, so it is his call and comes afterwards: when he asks
for the questions and answers to improve the walk, the walk changes; until then it does not.
Most questions are not for the walk at all, and a walk is not a record of everything asked.

**When he asks**, the answering session revises the walk itself, in the conversation:

**The window shows the revision as it is made** (Doug, 2026-12-27; `gpui/src/window/walk/draft.rs`),
so a walk is iterated as a document is: he reads a stop, asks for a change here, and the stop
redraws where he is reading, with a bar beside what the edit wrote. **Edit a copy of the
published walk named `draft.json` in the job folder** (`walk_writer::DRAFT`); an open walk
follows it within a second, no build. An edit that does not check is not shown, and the panel says
why: after each edit read `app.walk.draft` in `.hrw-bridge/diagnostics/session.json` (`problem`,
`changed`). **Edit only when he asks for a change; a question is answered in the chat.** Publish
only when he says so: `revise_walk` takes the draft up and removes it. To drop a draft, delete it.

1. **Find the walk's job folder**: `.hrw-bridge/walks/written/<walk>/`, named as the walk's
   folder in `hrw/walks/` is (the hook's `walk open:` line gives the walk's file). It holds the
   `report.json` the walk is checked against. When it is not on this machine, or is older than
   the Rumoca it describes, make it afresh: `cargo run -p hrw --example prepare_walk --
   <Model.mo>` for a run's walk (it puts the published walk back beside the new report), or
   *Write it again* in the window.
2. **Edit `draft.json` there** (first a copy of the published `walk.json`), under every rule above. Fold in what he asked for, from the
   answers **as they stand after the exchange**: his corrections, the settled result. An answer
   becomes the walk's prose, not a quotation of the chat: places that resolve, marks read from
   the run, stories that cite their sources. Put each in the stop it belongs to, or a stop added
   for it, and change nothing he did not ask about.
3. **Run `cargo run -p hrw --example revise_walk -- <job folder>`**: the check, the review pass
   below, and publication to `hrw/walks/` (`walk_writer::review_and_publish`). An answer the
   review removes as unsupported is said to Doug, not left looking as if the walk carries it.
4. **Tell Doug what changed**, stop by stop, and that the window lists the new version.

### Writing a walk again

*Write it again* **revises the walk; it does not start over.** It is for a walk gone stale (the
model edited, a Rumoca change), and the walk it replaces is in the job folder as
`walk.previous.json`. The writer **starts from it** and keeps every stop and sentence that the
current `report.json` and the project still support, so what an earlier revision added survives
this one. What no longer checks is corrected, not kept.

## The worked example

[`walk-examples/bouncing-ball.json`](walk-examples/bouncing-ball.json) is the first walk written
this way, for `test-models/BouncingBall.mo` run to t = 2. A test checks it against a real compile
and run (`compiled::tests::the_worked_example_walk_checks_against_a_real_run`), so it stays a walk
that resolves.
