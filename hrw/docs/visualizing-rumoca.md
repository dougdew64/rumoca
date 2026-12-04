# Visualizing Rumoca: what Flatten is teaching us

**Purpose:** the lessons learned while building visualizations and animations of Rumoca, so
later phases (index reduction, BLT, the solver) start from them rather than relearning them.
**Status:** live, added to as each kind is built and iterated.
**Read when:** before building a new view or animation of any phase.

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

## Kind 2: an animation of Flatten (not yet built)

To be recorded when built: the capture seam chosen in `rumoca-phase-flatten`, what the
steps are, how playback is driven, and what iterating on it taught.
