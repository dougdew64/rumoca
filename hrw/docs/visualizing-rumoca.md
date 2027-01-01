# Visualizing Rumoca: what Flatten is teaching us

**Purpose:** the lessons learned while building visualizations and animations of Rumoca, so
later phases (index reduction, BLT, the solver) start from them rather than relearning them.
**Status:** live, added to as each kind is built and iterated.
**Read when:** before building a new view or animation of any phase, or a code page.

Doug, 2026-12-03: Flatten is the **proving ground** for what is and is not possible in HRW.
Two kinds of picture are built there first, each then iterated, and the lessons land here.
**In every case: accuracy first, and no HRW-based fictions.**

## The two kinds, and the constraint that separates them

1. **A visualization of a result**: a stage's output rearranged into the shape of the idea.
   Safe to build from the IR alone, because nothing is invented: every element drawn is a
   field Rumoca wrote. Example: the instance tree (`src/instance_tree.rs`).
2. **An animation of a process**: a phase's steps, in order. True **only** if it plays back
   steps Rumoca recorded during the real run (a capture scope, as
   `rumoca_phase_flatten::connections::trace` and `rumoca_phase_solve::preparation_trace`
   do). An animation scripted from the before and after states is a re-enactment presented
   as the compiler, the fiction HRW spent weeks removing. So an animation of a phase with no
   capture point starts with a `crates/` change.

## A view or a code page

Both are kept, because they answer different questions (charter Decision 27). **A view replays the
mathematics and has no code**, so do not add code to one. **A code page shows how the program
carries the algorithm out.** The first code pages are the tank's: `examples/cosim/timelines.html`,
and the blocks that open from it, such as `examples/cosim/deadline_wait.html`.

Every code page keeps to this design:

- A recorded run, never a scripted one, with each moment named and linkable, and a sentence for it.
- The code taken from the source, whole, with the lines the run never reached dimmed. The kernel's
  code is not in this repository, so its functions and events are named, with a sentence each.
- It says what is recorded and what is recomputed, and which tool made the recording.
- **Two runs are never joined as if they were one**: each tool slows a program differently.

**A view or a code page that explains with a metaphor keeps to [`metaphors.md`](metaphors.md).**

Only chosen scenarios exist so far. The second kind, *my run*, and the pages for the compiler's
algorithms are designed but wait ([`ideas.md`](ideas.md) #108).

## Kind 1: the instance tree beside Flatten's equations (built 2026-12-03)

What it is: the Flatten view's left column has a second tab, *The tree Flatten is given*.
Each component sits under the class instance that owns it; each node says how many
equations its class holds and how many flat equations and asserts Flatten made from its
subtree, and that count lights those equations on the right.

**Lessons so far:**

- **Draw the IR's own links, not a shape inferred from names.** Instantiate does not nest;
  it keeps two flat tables (`components`, `classes`) joined by `owner_class_id` and
  `owner_component_id`. Following those links is exact. Nesting by splitting dotted names
  would usually give the same picture and would be a guess.
- **The structure of the data is itself a lesson.** That the "tree" is two linked tables
  was invisible in the raw JSON view, and is a fact about how Rumoca works.
- **Show a mismatch; never smooth it over.** `R`'s class holds 8 equations; Flatten makes 7
  equations and 1 assert (the `assert` goes to a separate list). Showing both counts
  side by side turned an apparent loss into something to learn.
- **Say what a count counts.** The root's "65 flat equations" is not Flatten's 94: the 29
  connection equations have no component origin. The hint says so, or the number would
  teach something false.
- **Show what is absent.** Disabled conditional components are not in the tables at all;
  the overlay lists them by path, and the tree shows them greyed under their parent.
- **Prove it on the real compile, not only on fixtures.** The chapter's slow test checks
  `R`'s counts in Drivetrain's report, built from a real compile.
- **Test craft:** a lazily built branch fills on its `toggle` event, which fires
  asynchronously, so a page test must wait a tick after opening one.
- **A walk must stop on the picture, not on the data behind it** (Doug, 2026-12-04). The
  first instance-tree walk stepped between rows of the raw tables, collapsed, and never
  showed the tree's shape. A stop can now name a view's node (`WalkStop::tree`); it opens
  the branches down to the node, closes those an earlier stop opened, and lights its
  equations. One stop on the raw rows stays, to show how Rumoca actually stores it.

## Kind 1 again: the anatomy of an instance (built 2026-12-04)

What it is: the report's Instantiate stage opens with the instance tree beside a card for
the chosen part: its component instance, the class instance it owns, that body's equations,
branch choices and members (`src/instance_view.rs`). Doug: a report of raw trees is "a huge
missed opportunity" next to what an answer in chat layers on.

- **Quote the source through the IR's spans; never re-print the AST.** Each equation,
  binding and branch condition is the byte range its `span` names, sliced from the file
  the DAE stage's id→file index names. Text from a printer would be a reconstruction; a
  slice is what the class wrote. A file whose length no longer matches the index is named
  and not quoted.
- **A flag's name is a claim about its meaning; check it against a case.** A badge saying
  "from a modification" for `binding_from_modification` read well, and was wrong for
  `R.T`, whose `T_ref` is written in Resistor's extends modifier while the flag is false.
  The badge now carries Rumoca's field name, and every binding shows where it is written,
  which answers the question the flag only seems to.
- **Say why a value is what it is, in the model's terms** (Doug, 2026-12-04, of the root's
  hint *"no declaration made it, so it has no owner component"*: "a helpfully meaningful
  statement"). A raw `owner_component_id: none` is true and teaches nothing; one clause
  tying the value to its cause turns a field into a fact about Modelica. Most worth it where
  a value is null, empty, false or a bare id.
- **An id means something only in the numbering that issued it.** Naming `class_def_id`
  through the Resolve-built def index looked right and returned `Complex.'+'.c2` for the
  Resistor: the compile instantiates from a tree with its own DefId numbering. The slow test
  on the real compile caught it; a fixture never could have, since it numbers both sides
  alike. Before joining two stages by an id, check that one tree issued both.
- **Answers in chat are the specification.** The card was designed from a diagram drawn
  in answer to a question; the report should carry what the answers keep having to add.

## Both views in live HRW too (2026-12-04)

Live HRW's Instantiate and Flatten stages draw the report's views from the same Rust the page
embeds (`src/instance_view.rs`, `src/flatten_view.rs`). The window that drew them then was egui's
(`instance_anatomy.rs`, `flatten_readable.rs`, deleted 2026-12-11); the GPUI window draws them in
`gpui/src/views/instance.rs` and `gpui/src/views/flatten.rs`.

- **Move the words into Rust before drawing twice.** Group headings, hints and each tree
  node's sentence lived in the page's script; they are now `flatten_view::GROUPS`,
  `TreeNode::facts` and their neighbours, and both drawings print them. A test fixture
  built as hand-written JSON broke at once, because it lacked the new fields. Build
  fixtures from the Rust types, so they carry whatever `to_json` writes.
- **A tab names a stage, and that is a claim about whose data it shows.** Flatten's
  *Equations* tab drew the equation sheet, which is built from the DAE: 97 equations for
  Drivetrain where Flatten made 94, and a state/algebraic split Flatten never makes. It
  surfaced only when comparing the egui tabs with the report's view. The sheet now sits
  under DAE, where every number on it is that stage's.

## Kind 2: an animation of Flatten (not yet built)

To be recorded when built: the capture seam chosen in `rumoca-phase-flatten`, what the
steps are, how playback is driven, and what iterating on it taught.

## DAE construction's transformation, recorded (2026-12-04)

The first view built under charter Decisions 21 and 22: the DAE sheet says what DAE
construction did with Flatten's equations, from `rumoca_phase_dae::trace`.

- **Instrument the relation; never infer it from order.** In 23 of 25 test models the DAE is
  the binding equations followed by the flat equations in order, and an order-and-span
  mapping would have looked right. ArrayFamily (8 flat equations → one structured family)
  and ThresholdCounter (3 → 2) are exactly where it would have been wrong.
- **Measure at the choke point, then account for every part.** The trace measures the
  equation counts before and after each input, so each input owns the exact range it
  added; the tests assert every DAE equation is owned once and every flat row is routed
  or set aside with a reason, so a missed path is a failure, not a silent shift.
- **A measurement can be true and still teach something false.** ThresholdCounter's
  `above = x > threshold` added nothing to any count while its row was lowered, and the
  first sentence said so: "was lowered and added no equation". It is a discrete-value
  assignment, staged and installed when construction finishes. The trace now records each
  row's route — Rumoca's own decision — and the sentence says where the row went.
- **Count what the reader will look for.** "Made 0 continuous equations" was true of
  ArrayFamily's residuals and hid its one structured family; the first sentence counts
  both.

## What Simplify did, recorded (2026-12-04)

The Simplify stage's view (`simplify_view.rs`, drawn by the report's Simplify stage and by the
GPUI window's `gpui/src/views/transforms.rs`; egui's `simplify_readable.rs` went on 2026-12-11): each of the four source transforms, the equations it rewrote before and
after, and the alias classes the quotient merged. Drivetrain: the quotient merges 53
variables onto 19 representatives (11 loop currents become `L.i`) and rewrites 72 of 97
equations; constant folding rewrites 6, turning the grounded node voltage into `0`.

- **Pair by the rebuild's record, not by position.** The transforms rebuild the DAE in
  `rebuild_equations`, which keeps owner order by construction; the instrumentation still
  has that loop record each output owner's source (`start_owner_maps`), so the pairing is
  Rumoca's statement, and a rewrite leads back to its DAE equation through every
  transform's map.
- **A real-compile number exposed a mis-attribution that predated the view.** The slow
  test expected the quotient's 53 variables and read 76: HRW's Simplify stage had been
  publishing two quotients, Simplify's `Source` one and the `FormalDerivatives` one state
  selection applies later, in index reduction. Each now sits on the stage that ran it.
  A fixture could not have caught it; the count on the real compile did.
- **Aggregates are the layer's strongest form** (Doug, 2026-12-04: the view "demonstrates
  the value of layering and reporting aggregates atop Rumoca's data"). The raw record was
  97 rewrites and 19 debug strings; what teaches is the count (72 of 97), the grouping (11
  currents are one current) and the invariant (the equation count did not move). Each
  aggregate is computed from the record and checked on the real compile. Lead with the
  aggregate, and let the individual rows be the evidence under it.
- **When two Rumoca types share a field name in one stage, rename the key and route the
  tooltip to the field.** `RewrittenEquation::before` is equation text and
  `Transform::before` is a shape; field help routes by key, so the text is published as
  `before_equation`, routed to Rumoca's own doc for `before`.

<!-- The egui window was deleted on 2026-12-11; these files went with it. -->
<!-- historical: src/flatten_readable.rs -->
<!-- historical: src/instance_anatomy.rs -->
<!-- historical: src/simplify_readable.rs -->
