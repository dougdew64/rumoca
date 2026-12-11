# HRW Observatory

**A tool for learning how a Modelica compiler works, by watching a real one.**
[Modelica](https://modelica.org) is a language for describing physical systems (pendulums,
circuits, vehicles) as equations, which a compiler turns into a simulation. HRW runs
[Rumoca](https://github.com/CogniPilot/rumoca) as a library on a model you open, shows what
every compiler stage did to it, and simulates the result. Each view reads data Rumoca recorded
during the run that produced the simulation, not an approximation made afterwards, and that
claim is checked: across 2,776 models of the Modelica Standard Library, HRW invented nothing
and omitted nothing ([how](#does-it-tell-the-truth)).

**Questions work by pointing.** Click a matrix row, a variable or a source line, and it goes
into your next question to Claude, with its exact data. You can then ask *"what did index
reduction do for **this** equation?"* without describing which equation you mean. Linguists
call words like *this*, which take their meaning from what is being pointed at, *deixis*.

**Built with Claude Code.** HRW is more than 100,000 lines of Rust, built by one developer
working with Claude Code.

![HRW compiling and simulating a Cartesian pendulum](docs/images/egui-compile-and-simulate.png)
*A pendulum written in x–y coordinates, compiled and simulated. The tabs along the top are
Rumoca's stages, from Parse to Simulation; below the plot are the solver's step size and order.*

![The exported compilation report in VS Code, beside a question to Claude about it](docs/images/report-and-chat.png)
*The same compile exported as a report in VS Code. A row of the index-reduction matrix was
clicked into the question tray (bottom right), and Claude's answer about **this** equation is
in the chat on the left.*

HRW lives in a fork of Rumoca ([`dougdew64/rumoca`](https://github.com/dougdew64/rumoca)),
on the `hrw-rebase-0.11.0` branch.

---

## What it does that reading the source does not

**A compiler's phases are legible; its algorithms are not.** Rumoca's public API exposes each
phase's *result* — the IR after parsing, after flattening, after index reduction. What it
cannot expose is the *process*: the intermediate states that exist only mid-run and vanish
before any result is returned. **Those states are where the mathematics lives.**

That is why HRW moved *into* the Rumoca workspace. It adds observation hooks to the compiler
crates — **additive and semantics-preserving**, so HRW stays faithful to real Rumoca and the
work can be offered upstream.

| | What you get |
|---|---|
| **Thirteen stage tabs** | Parse → Resolve → Instantiate → Typecheck → Flatten → DAE → Simplify → Structural → Index reduction → Initialization → Events → Solve lowering → Simulation. Each shows its IR as a tree and says what the stage did to its input. Simplify, Structural and Index reduction show the steps solve lowering's preparation took, in the run that simulates |
| **Six animated algorithms** | Matching, Tarjan/BLT, index reduction, tearing, connection expansion and `pre()` lowering, each replaying the steps Rumoca recorded during the compile |
| **Live debugger stepping** | For five of the six (not `pre()` lowering): the real algorithm pauses at each step and the animation follows. Not a re-implementation — the actual Rumoca code |
| **Source ↔ equation traceability** | Find a variable and see where it went in every stage; click a DAE equation and see the source line it came from |
| **A compilation report** | Any compile exported as one self-contained page with the same stage tabs and views, opened in VS Code beside the chat |
| **A verified corpus** | Fidelity checks over **2,776 MSL models**, zero violations |

## Does it tell the truth?

**This is the question an observatory has to answer**, because an observer fails silently: a
feature that breaks gets noticed, while a view that quietly misreports looks exactly like a
view that works.

So HRW checks itself against the compiler it observes. Eight checks (F2–F7, F9 and F10) —
**HRW must invent nothing and omit nothing** — run at two scales: the curated specimens on every
commit, and the full Modelica Standard Library before anything is published.

- **2,776 MSL models checked, zero violations** (the 2026-12-03 sweep,
  [`docs/reports/msl-fidelity-report.csv`](docs/reports/msl-fidelity-report.csv), with
  [provenance](docs/reports/msl-fidelity-report.meta.json))
- 15 more exceeded the run's per-process memory ceiling and were **not checked**; the artifact
  **says so** rather than omitting them
- **The first sweep found two real bugs in HRW itself** — both weeks old, both introduced by
  ordinary work, neither suspected by anyone

**What it does not establish**, stated plainly because one visible overreach costs more than
several missing checks: that *Rumoca* is correct — only that HRW agrees with it — and nothing
about the rendered UI. See [`docs/fidelity-plan.md`](docs/fidelity-plan.md).

## Built to work *with* a reasoner

HRW is half of a pair. The other half is Claude.

The premise: **assembling a question's context is a mouse job; answering it is not.** So HRW
does the part a UI is good at — you point at a node, follow a variable, and it emits an exact
description of what you are looking at. The explanation comes from a reasoner that reads that
description. Neither half is asked to do the other's work, and **what HRW emits is exact rather
than approximate**: a missing fact is recoverable, a false one is not.

The channel runs both ways. Claude can answer with a *walk-through* — a sequence of stops
through a compilation report, each checked to resolve before the page is written — or with a
chapter of the guide ([`docs/guide/`](docs/guide/)), when a question needs more than prose.

---

## Getting started

**[`docs/setup-windows.md`](docs/setup-windows.md)** — from a bare machine to a running app,
and on to live-trace debugging; its last section covers Linux (Fedora). HRW's window is
GPUI, so far built and run on Linux only. The short version:

```sh
git clone https://github.com/dougdew64/rumoca.git && cd rumoca && git checkout hrw-rebase-0.11.0
# (not `hrw`: that branch is frozen before the 0.10.4 rebase)
# stage MSL 4.1.0 into hrw/vendor/msl/  — a fresh clone has none; see the setup guide
cd hrw/gpui    # the window is its own workspace, on stable Rust
cargo run -- ../specimens/CartesianPendulum.mo
```

In VS Code, the launch entry is *Debug HRW (GPUI window)*.

## Documentation

**[`docs/README.md`](docs/README.md) is the index** — every document, what it is for, and
whether it is live.

| Start here | For |
|---|---|
| [`docs/CHARTER.md`](docs/CHARTER.md) | Purpose, scope, and binding decisions |
| [`docs/vision.md`](docs/vision.md) | What this is ultimately for |
| [`docs/architecture.md`](docs/architecture.md) | How the code works |
| [`docs/compiler-phases/the-chain-of-problems.md`](docs/compiler-phases/the-chain-of-problems.md) | Why the pipeline has the shape it has |
| [`DECISIONS.md`](DECISIONS.md) | Every nontrivial implementation choice, with rationale |
| [`CLAUDE.md`](CLAUDE.md) | Working agreements for Claude |

## Layout

```
hrw/
├── src/               # HRW's shared Rust: the worker, every view's data, the report and guide writer
├── gpui/              # HRW's window (GPUI), a cargo workspace of its own on stable Rust
├── examples/          # Tools run with `cargo run -p hrw --example …`: the gate, trace generation, sweeps
├── tests/             # Integration tests
├── specimens/         # Modelica models, authored in Wolfram System Modeler
├── lib/               # Modelica libraries a test loads (PlanarMechanics)
├── vendor/msl/        # Gitignored — staged MSL 4.1.0
├── vendor/katex/      # KaTeX (MIT), inlined into the guide's pages
├── vscode-extension/  # The HRW Debugger Bridge (out/ gitignored)
├── scripts/           # One-off rename scripts and the System Modeler oracle
├── docs/              # Charter, architecture, compiler phases, guide, specimen notebook
└── .hrw-bridge/       # Gitignored — runtime scratch: reports, the Claude bridge, debugger state
```

Build and test `hrw` from the **workspace root** with `-p hrw`, or from `hrw/` directly. The
window builds, runs and tests from `hrw/gpui` (`cargo run`, `cargo test`).

---

<!-- ============================================================================
     CAPTURES — read before shooting anything.

     The two screenshots above (docs/images/) were taken by Doug on 2026-12-09:
     CartesianPendulum in the egui window (deleted 2026-12-11; Doug is retaking
     the first in the GPUI window) with x and y plotted, and its exported report in
     VS Code beside the chat, after asking "What did index reduction do for this
     equation?" about row 4 of the After incidence. Nothing checks a screenshot
     against the current UI, and Claude cannot regenerate one, so RETAKE them
     when the views they show change. (Captures used to be taken at fixture-lab
     stops, which made a stale one detectable; HRW stopped showing labs on
     2026-12-04, so that check is gone.)

     GitHub's video rules, which are specific:
       - A committed .mp4 referenced by a RELATIVE PATH does NOT play inline;
         it renders as a link.
       - Inline video only works for assets uploaded through GitHub's own
         uploader: drag the file into an issue or PR comment, take the
         `user-attachments` URL it returns, and paste that URL here.
       - Animated GIF DOES play inline from a committed relative path, but has
         no audio, no seek bar, and gets large fast.
       - So: GIF for the short hero loop; uploaded MP4 for anything narrated or
         longer than ~10 seconds.

     AUDIENCE. The opening Doug approved on 2026-12-09 leads with learning and
     with asking by pointing. A Rumoca maintainer would ask instead "what does
     this show me about my compiler that I could not otherwise see?" (the
     incidence matrices, the reduction replay, the fidelity table), and
     docs/upstream-strategy.md argues that framing should lead. That remains
     an argument on the record, not a decision.

     The value case is a joint rewrite -- Doug supplies the learner judgement,
     which Claude cannot generate (DECISIONS.md, 2026-08-01, "the signal Claude
     cannot generate"). This file stays accurate and current, and does NOT
     invest in persuasion written solo.
     ============================================================================ -->
