# HRW Project Charter

**Purpose:** the project's purpose, scope, method, and binding decisions.
**Status:** authority — the most binding document here. Amended deliberately, never drifted
from.
**Read when:** any design question whose answer might contradict a settled decision. Do not
re-litigate one of its decisions in-session; amend the charter or accept it.

**How Rumoca Works — a mastery project in the mathematics and computer science of modeling and simulating deterministic systems**

*Adopted July 2, 2026. Amended to v1.1 on July 18, 2026 (Decision 2 rewritten: specimen systems changed from Chicago/Bloomington-Normal infrastructure to robot subsystems, for time-constraint and Purdue-alignment reasons; consequential edits throughout Sections 2, 4, 5, 6, and 7). **Amended to v1.2 on August 4, 2026: Decision 7 — Accuracy — added at Doug's direction, after fictions were found in the observatory's log and UI that the fidelity programme was structurally unable to detect. It is the first decision to state a rank against the others. Amended to v1.3 on August 5, 2026: Decision 8 — The instrument assumes the reasoner — recording the noun/verb formulation as a guiding principle and adopting its consequence as binding on what UI gets built. Amended to v1.4 the same day: Decision 9 — Minimize learning friction — stating the hierarchy education → accuracy → low friction, and that accuracy outranks friction where they conflict. Amended to v1.5 on August 24, 2026: Decision 7 gains a second justification — accuracy and consistency are preconditions of *Claude's* ability to reason about and maintain the codebase, not only of Doug's learning — and consistency is stated as a test subordinate to what it serves. Amended to v1.6 on September 1, 2026: Decision 10 — The documents are constitutional; conclusions are not rules — after a document review found that the only genuine rule-versus-rule contradiction in the governing documents existed solely because an earlier conversational conclusion had been written down as a rule. Amended to v1.7 the same day: Decision 11 — Four documents, and what decides where a thing goes — adopting Doug's division (his decisions in the charter, Claude's craft in CLAUDE.md, procedure in running-things.md, history in DECISIONS.md) and the who-authored-it test that routes between them. Amended to v1.8 the same day: Decision 12 — three standing prohibitions on the observatory's own code, moved here from `CLAUDE.md` under Decision 11's test, since each was Doug's ruling sitting where ordinary maintenance could erode it. Amended to v1.9 the same day: Decision 13 — constitutional content is timeless and principled — after Decision 2's candidate robot portfolio was found already falsified, seven weeks old and undetectable by any checker, demonstrating that a clause can pass Decision 10 and still rot. Decision 2 was rewritten under it the same day, dropping the candidate kit portfolio, seven product names, the URDF technique note and an amendment rationale this log already carried; the three clauses that bind — physically owned robots, glass-box eligibility, and the multirotor exclusion — are unchanged in force. Amended to v1.10 the same day: Decision 14 — a walk is a lab session, not a reading — retiring the self-sufficient-prose model that `docs/fixture-labs/README.md` was built around, after the 🎯 capture made the conversational loop part of the walk itself; it supersedes no charter decision and extends Decision 8 from the panes to the prose. Amended to v1.11 the same day: Decision 15 — tours are labs and Claude is the lab instructor — replacing the concept rather than the label, after Decision 14 left the activity correctly described and wrongly named; it binds the sequence (reimagine, then rename atomically) and records that the rename buys clarity rather than capability. Amended to v1.12 the same day: Decision 16 — prefer a ruling to a rule, and a mechanism to both — after a 25-item sweep found six defects that were all one shape (prose doing by hand what a mechanism already did) and four failures the same day that only mechanisms caught; it distinguishes rules that encode a judgement, which rot, from those that implement a check, which hold, and makes asking Doug for a ruling the default for the first kind. Amended the same day, before its first pass had deleted anything: a **third category** — a judgement about Claude's own habits whose failure is silent — survives with no mechanism behind it, because what rots in an ordinary judgement is the context, and a disposition has none. Amended to v1.13 on September 19, 2026, drafted by Claude and **ratified by Doug the same day**: Section 1 gains the destination the purpose chain has always been missing: Doug states that HRW and the physically owned robot are educational means to a professional end — a senior role in VVUQ, specialising in scenario validation. Nothing is retracted; the existing proxy claim becomes the first link of a longer chain rather than the whole of it. Section 2 widens in-scope to the VVUQ activities that end requires. Decision 2's actuator-transparency clause is scoped rather than dropped, because the phase that is beginning *needs* actuator opacity — parameters that must be identified from measurement are the exercise, not an obstacle. Decision 17 gives the destination binding force, since a purpose that ranks nothing changes nothing. **Amended to v1.14 on September 25, 2026, drafted by Claude and ratified by Doug the same day: Decision 18 — Claude is also the lecturer, and a lecture drives the instrument. Nothing is retracted. Claude's draft read Decision 15's clause "Cellier is the textbook author, and the lecture lives elsewhere" as assigning the lecturer's role away, and Doug corrected that on ratification: the clause says what a lab is not, and assigns the lecture to nobody — the seat was never filled because it was never addressed. Both roles coexist because, in Doug's words, "just because Cellier wrote books does not mean that he is the lecturer for those books; lecturing is an entirely different exercise than authoring." The decision further records the consequence nobody foresaw — that a lecture, though read outside the observatory, drives the observatory, because a measured claim Doug cannot check is trust rather than knowledge, so a claim HRW cannot display is a feature request. That extends Decision 8 one step further out than Decision 14 did: the lecture assumes the instrument. **Amended to v1.15 the same day, on Doug's proposal: Decision 14's first role is renamed *lab guide* → *lab author*. No role, boundary or obligation changes — only the name, which was a fossil of the tour vocabulary ("You are the HRW tour guide. I am the tourist") that the September 1 pass substituted rather than reconsidered. Decision 15 had rejected the term the same day it was coined, and its own rename ruling names "lab guide" as the example of a half-translation that looks finished; the charter predicted this failure in writing and shipped it. `author` is the charter's own word for the activity, settled by Decision 18 hours earlier. Doug's quoted words are left verbatim throughout. The same pass restored Decision 15's corrupted `tour`→`lab` clause, which the bulk substitution had rewritten to the meaningless `lab`→`lab`.** **Amended to v1.16 on November 7, 2026, at Doug's direction: Section 1 no longer describes Rumoca's IR crates as "pure data."** v0.10.0 falsified it — `rumoca-ir-dae`'s `Dae` has private fields, is not `Clone`, and is reachable only through `dae.inspect(…)` — and `CLAUDE.md` recorded the falsification on November 3 while this document, the most binding in the repository, went on asserting it. **Under Decision 13 the clause was removed rather than replaced**: what binds is the strict phase boundaries and the documented invariants, while how a crate stores its data is a perishable specific, and substituting a new description would have repeated the defect with a later date on it. Found by a fresh read of the mandatory path after a model change: another charter clause that became false in silence, the failure Decision 13 was adopted to name. **Amended to v1.17 the same day, drafted by Claude and ratified by Doug: Decision 19 — HRW causes questions; the platform answers them; the conversation controls the platform.** It makes binding an agreement from July 19, 2026 that was recorded only in `DECISIONS.md` — HRW is a viewer and thin emitter — and adds Doug's clarification of its purpose: *"HRW is used to cause me to ask questions. I learn by asking questions."* It names VS Code, System Modeler and Wolfram Desktop as the answering platform, with VS Code as its hub and the conversation as its controller, and gives Claude free choice among them when answering. Nothing is retracted. **Amended to v1.18 the same day, at Doug's direction: the Context Bar is renamed the Question Bar** (Decision 19, *"What this decision names"*). Doug: *"the entire reason for assembling context is to ask a question."* Nothing is retracted. **Amended to v1.19 the same day, at Doug's direction: Decision 19 stops citing the `this =` resolver**, which Doug removed that evening — *"for me, "this" often means the entire assembled context. … If ever I use "this" in a question and you need clarification, then you should ask."* Its example of a provoking feature is now the Question Bar's Text field, and the bar no longer claims to make *"this"* certain. Nothing else is retracted. **Amended to v1.20 on December 2, 2026, drafted by Claude and ratified by Doug: Decision 5 is refined to forbid only a standalone web app or website, and Decision 20 — the conversation is the center; everything built is designed for VS Code — is adopted.** Both came from the same day: Rumoca's own browser viewer, shown in a VS Code tab, then HRW's first compilation report, from which Doug selected an error and asked about it in the chat. Section 2's out-of-scope sentence follows Decision 5. Nothing else is retracted. **Amended to v1.21 on December 3, 2026, drafted by Claude and ratified by Doug: Decision 12(c)'s frozen composition primitives drop following**, leaving one point-at and the background. Doug ruled the same day that finding a variable is navigation, not context, once the compilation report's *Find variable* proved simpler than HRW's Follow and HRW was changed to work the same way; the code had already removed following from the capture, so this brings the charter back into agreement with it. Nothing else is retracted. **Amended to v1.22 on December 4, 2026, drafted by Claude and ratified by Doug: Decision 21 — HRW is an explanatory layer atop Rumoca's facts — and Decision 22 — a stage's views show the transformation that stage performed — are adopted, and Decisions 19 and 8 are narrowed so they no longer read against them.** Doug, the same day: *"the big opportunity in this project is for you to add educationally valuable layers of information and explanation atop Rumoca"*, with "no fictions" clarified as a rule about the lower layer Rumoca provides; and, of the stage views, *"My goal when looking at a stage's subview is to understand the transformation which was performed (or attempted) by that stage. Forward references do not help me to understand that stage's transformation."* Decision 19's *"a feature that answers belongs on the platform"* had read as forbidding the explanatory layer in HRW, which its author never meant: it removed answers to Doug's open questions, not explanation of what is on screen. Nothing else is retracted. **Amended to v1.23 on December 9, 2026, drafted by Claude and ratified by Doug: Decision 23 — a ruling overrides anything, once; a conflict is named first.** Decisions 10 and 16 had distinguished a ruling from a rule without saying which wins; Doug settled it while reviewing HRW's lessons for project starter templates. Nothing is retracted. **Amended to v1.24 on December 10, 2026, drafted by Claude and ratified by Doug: Decision 6 names GPUI in place of egui.** Doug chose it after using a trial of each; the egui window is replaced one view at a time and then deleted. **Amended to v1.25 on December 23, 2026, at Doug's direction: Section 1 names the project's framing, Rumoca in Context**, after *Calculus in Context*, with the Chernobyl accident (the HCF project) as the context; Section 5 names HCF as an adjacent project. Nothing is retracted. **Amended to v1.26 on December 23, 2026, at Doug's direction: the labs are retired from the charter.** Decision 14 is rewritten around walks, keeping its principle (the prose provokes, the conversation teaches) and its hazard rule; Decision 15 is retired except its ruling that HRW stays closed when Claude says it must; Decisions 18 and 19 lose their references to labs; the closed UI review is marked closed. Nothing else is retracted. **Amended to v1.27 on December 23, 2026, at Doug's direction: the remaining references to labs as current are removed** from Decisions 8, 9, 19 and 20 (a walk, a walk stop or prose takes their place). Dated history and Doug's quoted words that mention labs are left as written. Nothing is retracted. **Amended to v1.28 on December 24, 2026, drafted by Claude and ratified by Doug: Decision 24 — compute once; every surface only draws.** The rule had lived as one clause of Decision 6 about the window; Doug asked for it in the charter after seeing that it had put nearly all of the window's views into the compilation report at almost no cost. Nothing is retracted. **Amended to v1.29 on December 25, 2026, at Doug's direction, drafted by Claude and ratified by Doug the same day: Section 1 states that how Rumoca works includes how it participates in co-simulation, and Section 2 puts co-simulation in scope** (software-in-the-loop now, hardware-in-the-loop once there is hardware), with controller code in C or C++. Doug: if that scope was not clear from the charter, *"then I've done a poor job of expressing the scope in the charter, and we need to amend the charter."* Nothing is retracted. **Amended to v1.30 the same day, at Doug's direction: Sections 1 and 2 name Rumoca's own coupling to an external controller process** (lockstep packet exchange) beside FMI, after Claude found it in Rumoca's scheduled simulation having first described only a stepping session with a master of the project's own. Nothing is retracted. Amended to v1.31 the same day: a statement in Section 1, removed by v1.39. **Amended to v1.32 on December 27, 2026, drafted by Claude and ratified by Doug: Section 1 states what HRW has become, an integrated learning environment, and Decision 25 records the lesson that made it one.** Doug, after the first co-simulation walk: a few recent decisions *"all of a sudden enabled us to finally figure out what this project is for and which direction to take this project"*. They were retiring the labs; moving Q&A into the conversation and building reports so that it could happen there; GPUI; HCF as context and its integration; walks and their *Before you start*; and co-simulation. They share one pattern. Each removed something HRW was trying to do itself, or brought in context from outside it. "Compilation report" becomes "report" in the current text, since a report now carries walks and runs as well as the compile; dated history keeps the old words. Section 4.4, written for the egui window, is rewritten for the GPUI window, and Decision 6's account of the move from egui is put in the past tense, at Doug's direction the same day. Nothing is retracted. **Amended to v1.33 on December 27, 2026, drafted by Claude and ratified by Doug: Section 1 states how HRW improves on textbooks**, just-in-time reading through a walk's *Before you start*, after Doug named it the improvement the project had been looking for. Nothing is retracted. **Amended to v1.34 the same day, drafted by Claude and ratified by Doug: Decision 26 — The conversation has a window in HRW** — a chat window that is a second view of the one conversation, which amends Decisions 19 and 20 and retires the Question Bar once the chat works. **Amended to v1.35 on December 29, 2026, drafted by Claude and ratified by Doug: Section 5 gains HCSF**, and with it the division of files: new plants, controllers and controller tests live in HCSF, except those that demonstrate or test a feature of HRW. Nothing is retracted. **Amended to v1.36 on December 30, 2026, at Doug's direction, to match decisions already made:** Section 1 says that controller development now leads the learning sequence, beside the foundational study; Decision 24 no longer gives live debugging as its example, since HRW has none; Decision 19 names the chat where it named the Question Bar, and Decision 26 records that the bar is retired; and Section 6 no longer cites the kit portfolio that v1.9 removed from Decision 2. **Amended to v1.37 on December 30, 2026, at Doug's direction:** Section 4.2 adopts the map of the stack, of which the seven arcs are one layer; Decision 25 says how the map is used, and that a feature meant to teach names what it teaches. **Amended to v1.38 the same day, drafted by Claude and ratified by Doug:** Section 1 says that HRW is built for one learner, names his three destinations in order, and puts C++ and Linux first; Decision 25 has a feature meant to teach serve the nearest destination first. **Amended to v1.39 the same day, at Doug's direction:** Section 1 gives the first destination its own reason, that controller development and VVUQ stand on it, and the statement added by v1.31 is removed. **Amended to v1.40 on December 31, 2026, at Doug's direction:** Decision 27 keeps both the views and the code pages, and says what each is for; Decision 28 says what a lesson is; and Section 5 amends v1.35, so that where a plant or controller lives depends on what it is for. Doug, principal. This charter is the HRW analog of the HCW Project Constitution: a standing statement of purpose, scope, method, and binding decisions, amended deliberately rather than drifted from.*

---

## 1. Purpose and central proposition

The purpose of HRW is mastery of the mathematics and computer science required to model and simulate deterministic physical systems. This is the top short- and medium-term learning priority, undertaken in preparation for and alongside the Robotics MS at Purdue beginning Fall 2026.

**The destination, stated September 19, 2026 (v1.13).** Until now this chain stopped at the degree, and never said what the degree was for. Doug: *"My goal is to pursue a career in VVUQ. My hope is to specialize in scenario validation… This HRW project is an educational means to my professional end of becoming a VVUQ safety engineer. Likewise, the MicroDuck is an educational means to my professional VVUQ end."*

So the purpose chain runs:

> understand Rumoca → understand the necessary mathematics and CS → **practise VVUQ competently** → **a senior VVUQ role, specialising in scenario validation**

**This retracts nothing.** The proxy claim below was and remains the bet of the first link; what changes is that it is a link rather than the terminus. Every decision adopted through v1.12 stands unaltered.

**What it adds is a second ranking criterion**, stated as Decision 17: where two pieces of work teach comparably, the one that exercises a VVUQ activity Doug will be paid to perform is preferred. It does not disturb the hierarchy of Decision 9 — education, then accuracy, then friction — and it does not outrank Decision 7.

**Rumoca in Context, stated December 23, 2026 (v1.25).** Doug takes his framing from the textbook *Calculus in Context* (the Five Colleges Calculus Project): calculus is best learned in a context, such as an epidemic; differential equations are at the center; and a differential equation is, on one level, a language for saying what a system does and, on another, machinery for calculating what was said. *"For me, Modelica is an improvement of the differential equation language. And, Rumoca is the improvement of the calculation machinery. I believe that learning about Rumoca is best done in context."* **His context is the Chernobyl accident**, through the HCF project ("How Chernobyl Failed"), whose content he intends to bring into HRW. So HRW is approached as **Rumoca in Context**: a question about the machinery is asked about a model whose system meaning is known, and the two levels are kept side by side, as a walk stop's *In the system* and *In Rumoca* sections already keep them. This retracts nothing. The context serves the learning of Rumoca and does not become the subject: HRW does not study nuclear engineering, and Decision 7 binds the system-level statements as it binds the rest.

**Rumoca as a participant, stated December 25, 2026 (v1.29).** How Rumoca works includes how it takes part in a co-simulation, where it is one participant among several. Doug: *"Learning "How Rumoca Works" reasonably includes learning how Rumoca participates in co-simulation."* His work at Caterpillar was this practice from the other side: DAE export, a generated C solver and a Simulation S-Function for dSPACE hardware-in-the-loop rigs. So the project studies Rumoca in the loop: a Modelica plant run by Rumoca, coupled to controller code written in C or C++, stepped together through the interfaces the practice uses: an FMI co-simulation master, and Rumoca's own coupling to an external controller process, which exchanges packets with it in lockstep as robotics and flight-controller software-in-the-loop (SIL) testing does. This retracts nothing: it states what the scope always meant and the text did not say. SIL and hardware-in-the-loop (HIL) testing are verification activities, so this serves the destination (Decision 17) as well as the proxy claim below.

**An integrated learning environment, stated December 27, 2026 (v1.32).** HRW is where Doug's strands of study meet. In his words: *"I will enjoy a tremendously integrated educational experience for many years, with you as a teaching assistant."* The strands are:

- **Mathematics.** Calculus and differential equations, reviewed to meet a walk's *Before you start*. The same review serves his Purdue classes.
- **Modelling.** *Modelica by Example*, read and its models written, which teaches modelling and how Rumoca compiles models.
- **Controllers.** C++ and Linux study aimed at controllers for embedded Linux, run against Rumoca plants in HRW. This serves the destinations below and his Purdue classes.
- **Rumoca itself.** Rust, GPUI, and the mathematics and algorithms the project began with.

HRW is thereby his **controller lab bench**: he writes a controller, HRW hosts Rumoca's own loop with it, and a walk and a report show what Rumoca did. This retracts nothing. It is the purpose chain above, with the means named.

**Built for one learner, stated December 30, 2026 (v1.38).** HRW is built for one learner. Its features are chosen from three things: where Doug is going, where he is now, and the order that connects them. Doug sets the first, agrees to the second, and can change the third at any time. Where he is going, nearest first:

1. **Embedded software, in C++ and Linux**, the foundation that controller development and VVUQ stand on.
   - Write a C++ program that owns its resources, reports failures and can be tested without hardware.
   - Make it wake on a period, measure how late it wakes, and explain why.
   - Exchange messages with another process, and handle lost, late or malformed ones.
   - Find a fault in a running program he did not write.
2. **Controller development**, which the Purdue degree supports.
   - Model a plant and choose gains for a reason he can state.
   - Show how much delay, disturbance and change in the plant the controller can take.
   - Explain a surprising run, and say whether the controller, the model or the solver caused it.
3. **VVUQ, specialising in scenario validation**, the destination above.
   - State what a simulation is trusted for, and the evidence for that.
   - Put a range on a result, not just a number.
   - Choose scenarios and argue that they cover the intended use.

**Two modes of learning, stated December 30, 2026 (v1.36; reordered v1.38).** C++ and Linux lead, practised by writing controllers, and the questions a controller's run raises lead to control theory, mathematics, Modelica and Rumoca as they are needed. Beside it runs a traditional front-to-back study of the foundations, calculus and differential equations first. *"Neither mode is sufficient. Both modes are essential."*

**Just-in-time reading, stated December 27, 2026 (v1.33).** HRW improves on a textbook without replacing it. A textbook keeps its order and its depth; a walk on a model or controller Doug is running decides which part of it he reads, and when. Its *Before you start* names only the readings that run depends on, each a verified section rather than a chapter, and says what in the run needs it. Doug, the same day: *"I will now have a context for any textbook reading and will only read what I need at that time."* So a reading arrives with its question already asked, and the strands above meet in a run rather than in a syllabus. This retracts nothing: it states what *Before you start* is for, which v1.32 named as the means of the mathematics strand without saying why it works.

The central proposition — the bet the whole project rests on — is a proxy claim:

> **When I completely understand the mathematical and computer-science hows and whys of the Rumoca compiler pipeline, as exercised by a selected set of specimen systems, I will thereby understand the necessary math and CS.**

Rumoca is fit for this role because a Modelica compiler's pipeline is a physical enumeration of the subject itself. Parsing and intermediate representations exercise compiler CS; flattening exercises the semantics of component-based physical modeling; matching and BLT decomposition exercise graph algorithms (bipartite matching, Tarjan SCC) and sparse linear-algebraic structure; Pantelides index reduction exercises DAE theory; initialization and BDF integration exercise numerical analysis, stiffness, and automatic differentiation. Understanding is demonstrated per specimen, not claimed in the abstract: the unit of proof is a specific model traced through a specific phase with the intermediate representations observed and explained.

Rumoca's own architecture cooperates with this purpose. It is a multi-crate Rust workspace with strict phase boundaries (parse → resolve → typecheck → instantiate → flatten → DAE) and architectural invariants documented in numbered SPEC files. The crate DAG is the syllabus; the spec directory is the pattern language. This is a designed system in the Rickover sense — consistent patterns from which details can be inferred — and the design rules are written down.

## 2. Scope

**In scope (near/medium term).** Deterministic continuous-time and hybrid (event-driven) systems; the full Rumoca pipeline from Modelica source to simulation results; the linear algebra, graph theory, numerical analysis, and compiler CS that the pipeline embodies; differential validation against Wolfram System Modeler; instrumentation tooling built for observation of the above.

**Widened by the destination (v1.13).** Also in scope: **validation against measured data** from a physically owned robot; **uncertainty quantification** — propagation, global sensitivity analysis, and calibration of parameters from measurement; **simulation campaigns** and the criteria that decide which runs are admissible evidence; **coverage assessment** against a declared operating domain; and **safety-case argumentation** over simulation evidence. These are not a new subject bolted on. They are what the existing subject is *for* once the destination is stated, and each rests on the deterministic layer this project already builds. The programme that sequences them is [`vvuq-programme.md`](vvuq-programme.md).

**Widened to co-simulation (v1.29).** Also in scope: **co-simulation in which Rumoca is a participant**. That covers Rumoca's stepping and FMI-facing interfaces, and its own coupling to an external process; the coupling at communication steps and its timing; whatever steps the participants, an FMI master or Rumoca's own loop; and the controller code on the other side of the coupling, in C or C++, the languages of the practice. **Software-in-the-loop** is in scope now; **hardware-in-the-loop** is in scope once there is hardware to put in the loop. A co-simulated run is a run like any other: Decision 7 binds what HRW shows of it, and the controller code is held to the same standard of sourcing as a model.

**Deferred, not abandoned.** Stochastic methods (stochastic calculus, estimation, filtering, stochastic control), the geometry of rotation (SO(3)/SE(3) — the parked first spine of the robotics curriculum), and optimization. These arrive via Purdue coursework on their own schedule. The deterministic layer built here is their substrate, not their competitor: an SDE is this project's ODE core plus a diffusion term; Kalman-Bucy is a linear system plus Gaussian uncertainty propagation. Mastering the deterministic layer first is prerequisite-building, not deferral.

**Out of scope (near/medium term).** A standalone web application or website (Decision 5, v1.20: pages viewed inside VS Code are in scope). No pages are published; Astro and the islands/WASM embedding architecture are shelved intact for HCW's eventual public face. All tooling builds native. The deliverable of this project is understanding — specimen models, trace logs, the archetype catalog, and possibly upstream contributions — not artifacts for an audience. The production process is the education.

## 3. Binding decisions

**Decision 1 — Priority.** The top short/medium-term learning priority is the math and CS of modeling and simulating deterministic systems, with complete understanding of Rumoca on the specimen set as the operational definition of success.

**Decision 2 — Specimen systems (amended v1.1; transparency clause scoped v1.13).** Specimens are drawn from the subsystems of one or more physically owned robots, built from open-source kits and modeled in Modelica from their published design documents. Kits must be glass-box enough to teach: open hardware design documents with computable mass properties, open controller logic, and actuator transparency — with at least one fully transparent actuator included, so the electrical archetypes have a specimen with no opacity at all. Multirotor aircraft are excluded from this layer; mechanically a single rigid body, their richness lies entirely in the deferred scope.

> **The transparency requirement serves VERIFICATION, and the validation phase needs its opposite (v1.13).** *"At least one fully transparent actuator"* was adopted so that a model could be checked against known ground truth — you cannot tell whether a simulator solved the equations correctly if you do not know what the equations were. That reason is unchanged and the clause stands **for that purpose**.
>
> **But an actuator whose parameters are published cannot teach validation**, because validation begins where ground truth ends. A hobby servo's internal position loop, gear ratio, friction and backlash are not published; identifying them from measurement **is** the exercise — *input pedigree* in NASA-STD-7009's terms — and a fully characterised actuator would remove it.
>
> **So the clause binds the verification specimens and does not bind the validation specimens.** A robot acquired for the validation phase is not disqualified by actuator opacity; it is qualified by it. At least one transparent actuator must still exist **somewhere in the specimen set**, so the verification archetypes keep their no-opacity case — it need not be on the same robot.

**Decision 3 — Authoring toolchain.** Modelica models are authored in Wolfram System Modeler. This serves an independent professional goal — skilled use of Wolfram's applications — and is accepted despite System Modeler being a black box, because Decision 4 renders the opacity harmless.

**Decision 4 — Compilation and simulation toolchain.** Models are compiled and simulated with Rumoca, the glass box. Every specimen therefore runs through two independent compilers, constituting a standing differential-testing rig. Disagreement between the toolchains is the most valuable event the setup can produce: it is either a Modelica semantic subtlety (learning), a Rumoca defect (contribution), or undisclosed System Modeler behavior (exactly what the glass box exists to see around). Once Rumoca's pipeline is transparent, System Modeler ceases to be opaque in any way that matters — it becomes a reference oracle, a well-upholstered instance of the same pipeline.

**Decision 5 — No standalone web app (refined v1.20, December 2, 2026).** HRW is not deployed as a website or run as a standalone web application. Pages HRW writes or serves for viewing inside VS Code, such as a report, belong to the platform Decision 19 names and are permitted. That such a page would also run when VS Code itself runs in a browser does not make HRW a web app. Astro shelved; nothing foreclosed. *(Until v1.20 this read "No web deployment… Native builds only", which forbade the VS Code tabs Decision 20 now makes the default home.)*

**Decision 9 — Minimize learning friction (adopted v1.4, August 5, 2026).** *Numbered 9 for reading order; adopted alongside the refinement to Decision 8.*

**The hierarchy, in Doug's words:**

> *"My top priority for this HRW effort is my education. Therefore, a first corollary is that HRW accuracy is required. A second, and new, corollary is a UI design principle: we should strive in the HRW UI to minimize learning friction."*

So the three sit in a fixed relation, and it is worth stating plainly because they are sometimes mistaken for peers:

1. **The purpose** — Doug's education (Section 1, Decision 1). Everything else is derived.
2. **First corollary — accuracy** (Decision 7). An inaccurate instrument does not teach less; it teaches something false.
3. **Second corollary — low friction** (this decision). An accurate instrument that costs attention to operate spends the attention that was meant for learning.

**Friction is anything between Doug and the idea**: a click he should not have needed, a search for a walk named after a phase when he was thinking of a specimen, a question he has to type whose answer was already known, a rebuild he did not know he needed, a pane that makes him wonder whether it is telling the truth.

**Attention is the scarce resource, not time.** *The scarce resource is Doug's attention per expectation*, and that holds for the whole interface.

**RANK: ACCURACY OUTRANKS FRICTION.** Decision 7 ranks above everything in this repository, this decision included. Where reducing friction would cost accuracy — a summary that saves a click by asserting something unverified, a default that guesses — **accuracy wins and the friction stays.** The two rarely conflict, and naming the winner in advance keeps a plausible trade from being made quietly.

**This decision explains the same day's refinement to Decision 8.** The test *"would Claude answer this better?"* had `field_help` queued for deletion; Doug objected that *"What is this field for?"* has an answer known in advance and *"can therefore be answered much more quickly with tool tips and such."* **That objection was this principle, before it had a name** — a tooltip costs zero attention, and a typed question costs a context switch. Decision 8 asks *whether the answer is fixed*; **Decision 9 says why that matters.**

**Decision 8 — The instrument assumes the reasoner (adopted v1.3, August 5, 2026).** *Numbered 8 for reading order; adopted after Decision 7.*

**The guiding formulation, which predates this decision and is now recorded where it survives a clone:**

> **The noun is assembled by mouse; the verb is an unbounded utterance.**

Doug points, clicks and selects to assemble the *noun* — a specimen, a stage, a node, a frame, a walk stop. The *verb* is whatever he then says about it, in natural language, and it has no fixed vocabulary: *"explain this"*, *"why is this singular"*, *"demonstrate how Rumoca responds to a failure in the typecheck phase"*. **No menu can enumerate the verbs**, which is why the noun must be self-sufficient — complete enough that any verb can be applied to it.

**The consequence, stated by Claude on August 5, 2026 and adopted as binding:**

> **The picker does not need to be smart, because Claude is the smart part.** Grouping, filtering, prerequisite chains, faceted search — all of it is UI built to answer questions Claude answers better, from the same data, with the advantage of knowing what was actually asked. **Building it would be building a worse Claude.**

**So the test for any proposed UI feature is: IS THE ANSWER KNOWN IN ADVANCE?**

- **Fixed answer, stable question → build it into the UI.** *"What is this field for?"* has one answer that does not depend on what else is being asked. A tooltip delivers it in **zero seconds without breaking focus**, where asking Claude costs a context switch, a typed question and a wait. **For this class the UI is strictly better, not merely acceptable.**
- **Answer depends on the question actually being asked → leave it to Claude.** *"Why is this system singular?"* has no answer knowable in advance, because the useful answer depends on what Doug is trying to understand. Building UI for it means guessing the question, and guessing is what a reasoner is for.

*(Refined 2026-08-05, the same day, after Doug corrected a first formulation of this test. It read "would Claude answer this better, given the same data?" — which is a different and worse question, because it ignores **latency and focus**. Under it, `field_help` was listed for deletion. Doug: "Many questions such as 'What is this field for?' have answers which will always be known in advance and can therefore be answered much more quickly with tool tips and such." He is right, and the crude test would have removed something good.)*

**This is not an argument for a poor UI**, and the refinement makes that clearer. A noun must be *assemblable* — findable, selectable, unambiguous — and known facts about it should be **on screen, not on request**. What the decision forbids is UI that **infers**: ranking by importance, recommending what to look at next, summarising in place of the artifact, filtering by guessed intent. Those depend on the unasked question, and they are verbs wearing a widget.

**Clarified v1.22 (Decision 21): explanation beside the artifact is not inference.** A statement HRW derives from Rumoca's facts — why a value is what it is, what a stage did to its input — has an answer fixed by those facts, so it passes this decision's own test, and Decision 21 makes such statements the purpose of HRW rather than a tolerated extra. What stays forbidden is the line this paragraph draws: a summary **in place of** the artifact, and anything that guesses at the unasked question. Beside the artifact, never instead of it.

**Worked example, the one that produced the decision.** With fourteen prepared lessons, the obvious feature was a smarter picker: group by kind, order by pipeline phase, index by specimen, track prerequisites. All of it was dropped. What was built instead was a **catalogue Claude could read** and a **link form that opened a lesson at a stop** — so the answer to *"demonstrate a typecheck failure"* was prose plus links into the prepared material, rather than a filter Doug had to operate. The lessons have since been retired; walks inherit the pattern, since Claude writes a walk in answer to a question rather than Doug picking one from a menu.

**Why this project can make this trade when others cannot.** Claude's presence here is continuous rather than occasional (`hrw-works-with-claude-not-without`). A feature that depends on the reasoner being present is a liability in software shipped to absent users and is simply the design here. **HRW is an education project with one user and one collaborator**, and the charter's Section 2 already says the deliverable is understanding rather than artifacts for an audience.

**The standing consequence: a periodic UI review asking what the interface is doing that Claude would do better.** Logged in [`tech-debt.md`](tech-debt.md) in August 2026 and closed as moot on December 17, 2026, when the egui window it was written for was gone; the question stands for the GPUI window, to be asked when its interface next grows.

**Decision 7 — Accuracy, and its rank (adopted v1.2, August 4, 2026).** *Numbered 7 and placed here for reading order; adopted after Decisions 1-6.* **Everything the instrumentation displays must be traceable to something the compiler actually did on the run being observed.** Absence is stated, never filled with a plausible substitute; a view derived by the observatory rather than recorded from the compiler declares itself as derived; and the ordering, nesting and attribution of a log are claims about what happened, held to the same standard as its contents.

**Rank: accuracy outranks every other consideration in the instrumentation** — features, polish, performance, completeness of a pane, and the cost of a change to the Rumoca crates. Where the two conflict, the Rumoca change is the cheap option, because Decision 6's glass box is worth nothing if the glass distorts.

**Rationale, from the failure that produced this decision.** On August 4, 2026, after a corpus-scale fidelity programme had reported 2,614 models green with zero violations, Doug run the first two curriculum labs and found the observatory's log and UI carrying fictions: a named phase that does not exist, phases re-run and presented as the compilation, and decomposition blocks rendered for a system the compiler had refused to decompose. **The fidelity programme could not have caught any of them** — it verifies that a structure matches what Rumoca produced, and a fabricated structure is well-formed while a replay's output is identical by construction. Doug's statement of the principle:

> *"My top priority continues to be education. HRW is merely a tool to help me learn. In order for me to learn about Rumoca, HRW must accurately represent Rumoca."*

**Consequence, binding: the work stops for accuracy whenever accuracy requires it** — *"we will pause and fix code as often as necessary in order to deliver accuracy."* A day removing fictions is curriculum work, not a detour from it. This is a standing authorisation and does not need to be re-sought.

**Why it belongs in the charter rather than a rules file.** Section 1's central proposition is a *proxy claim*: understanding Rumoca yields the underlying math and CS. **The proxy holds only while the observatory is faithful.** An instrument that misrepresents the compiler does not slow the bet down — it silently substitutes a different subject, and the learner cannot tell which parts were substituted. Accuracy is therefore a precondition of the charter's purpose, not a quality attribute of its tooling.

**Amended v1.5, August 24, 2026 — accuracy serves a second end, and consistency becomes a test.** Doug, after watching how the work actually goes: *"basing decisions upon HRW accuracy and consistency benefits not only my learning experience, but also your ability to reason about this project."* The education argument is strongest where he looks. **This one reaches every part of the codebase, including plumbing he will never read, because the project's continuity runs through Claude's comprehension — no human has yet needed to maintain HRW's code.**

**Consistency is subordinate to what it serves, and the test runs in both directions.** Doug asks how a change would affect his education, and refuses a consistency gain that costs it. Claude asks **whether the change improves or worsens his ability to reason about and maintain this code**, and refuses on the same terms. It means uniformity of *meaning* — one fact in one place, a claim the size of its mechanism — and **never symmetry of shape**: `compile_views` and `stage_views` are invalidated differently *because their sources differ*, and a rule that pushed them together would have made the code wrong. This generalises the refusal already recorded for the complexity lints, where a proxy for comprehension enforced against comprehension is worse than no proxy. Application, hazard and worked examples: [`../DECISIONS.md`](../DECISIONS.md), 2026-08-24.

**Decision 10 — The documents are constitutional; conclusions are not rules (adopted v1.6, September 1, 2026).** *Numbered 10 and placed here because it governs the same thing Decision 7 does — what is allowed to bind.*

**Only what binds in ALL cases belongs in a document a session must read before acting.** A conclusion reached in conversation is a **ruling about one case**. It is recorded in `DECISIONS.md`, which is a record and does not bind, or it is not recorded at all. **It is not promoted to a rule because it was interesting.**

**Doug's reasoning, September 1, 2026, and the danger is specific:**

> *"Whenever we reach an interesting conclusion, you tend to add another rule to your documents… That creates bloat in your documents. Worse, it risks creating contradictions. I'm an inconsistent human being. If you record as a rule every conclusion which we reach, inevitably, you will record a contradiction in your rules. And that means that you will have propagated my inconsistencies to you."*

**That is the mechanism, not a tidiness complaint.** Doug's judgements are made in a moment and are allowed to differ across moments — that is what being a principal means. Recording each one as a durable rule converts a sequence of reasonable rulings into a set of simultaneous constraints, some of which conflict. Claude then reasons from contradictory premises and cannot tell which binds.

**It is already evidenced.** On September 1, 2026 the only genuine rule-versus-rule contradiction in the governing documents was the two-pass lab model (August 15) against code-grounding (August 31). **It existed solely because the August 15 conclusion had been written down as a rule.** Every other contradiction found that week was a mechanism and its description drifting apart — a different failure with a different fix.

**The consequence, binding: when uncertain, ask for a ruling rather than write a rule.** Doug: *"If ever you are uncertain when needing to make a decision, you can simply ask me for a ruling. As you wrote, what we really need is a better feedback loop, not more rules."* A ruling costs one exchange and binds one case; a rule costs a line in every future session and binds every case, including the ones nobody considered.

**And this decision is why the charter is where it sits.** A rule about how rules are made is constitutional by construction, so it is amended deliberately and by Doug — which is also the only self-consistent way to adopt it, since adding it to a rules file would be an instance of the habit it forbids.

**Decision 11 — Four documents, and what decides where a thing goes (adopted v1.7, September 1, 2026).** *The filing rule Decision 10 needs in order to be actionable.*

**Doug's words: *"your decisions in the charter, my craft in CLAUDE.md, procedure in running-things.md, history in DECISIONS.md."***

| document | holds | authored by |
|---|---|---|
| **`CHARTER.md`** | purpose, scope, and standing **decisions** | **Doug** |
| **`CLAUDE.md`** | the working **craft** that binds every session | **Claude**, learned from defects |
| **`docs/running-things.md`** | **procedure** — commands, gates, diagnostic tells | either; it is operational |
| **`DECISIONS.md`** | **history** — what was ruled, when, and why | either; **it does not bind** |

**THE ROUTING TEST IS WHO AUTHORED IT.** *Did Doug decide it, or did Claude learn it?* A thing may
bind in all cases without being a decision of the principal: *"use the Edit tool, never a shell
heredoc"* binds always and is craft, learned from three silent corruptions — putting it in the
charter would make Doug the amender of Claude's working habits. Conversely *"do not optimise HRW to
widen test scope"* binds because **Doug said so**, and belongs here however operational it sounds.

**The failure this prevents is a decision of Doug's living in a rules file**, where Claude may
compress, generalise or quietly supersede it in the course of ordinary maintenance. A charter
decision can only be amended deliberately and by him — which is the whole point of having one.

**And the corollary that makes Decision 10 usable: when something binds but is neither a decision
nor craft, it is a RULING, and rulings go to `DECISIONS.md` or nowhere.** That is the default, not
the exception.

**Decision 12 — Three standing prohibitions on the observatory's own code (adopted v1.8, September 1, 2026).** *Moved to the charter under Decision 11's who-authored-it test: each was Doug's ruling, and each had been living in `CLAUDE.md` where ordinary maintenance could erode it.*

**(a) Do not optimise HRW to widen test scope** *(2026-07-31)*. Measurement showed HRW's **compile path**, not the checks, costs 30 s and 3.5 GB on a 4,193-equation model. Doug: *"we should not redesign worker.rs's compile path. Perhaps ever… If some models cannot be fidelity-tested within our limits, so be it."* The stage JSON trees, equation sheet, identifier index and animation frames **are the product**. Raising a timeout or memory ceiling when measurement justifies it is calibration, not optimisation, and is fine.

**Revisable on evidence, and that condition is part of the decision** *(2026-08-21)*: *"until we have an evidence-based reason to change our policy, let's maintain our prohibition."* **"Evidence-based reason" means bringing the evidence to Doug**, never concluding in-session that a measurement authorises proceeding. Splitting `worker.rs` into modules is **not** a redesign of the compile path and needs no permission; changing how the MSL session is loaded, cached or shared does. So `worker.rs` carries a boundary `app.rs` never had: **extract around the compile path, do not restructure it.**

**(b) Refactor for Claude's comprehension, not for a human's** *(2026-08-05)*. Doug: *"no human being has yet needed to comprehend or maintain any functions [in HRW]… We will refactor HRW functions when doing so improves your ability to comprehend or maintain those functions, or will improve your ability to test those functions and keep them correct."* **The trigger is one of those three and never a line count** — which is why the three complexity lints are declined: they encode a human-comprehension heuristic and would reward splitting a function to satisfy the lint.

**(c) The composition primitives are frozen** — one point-at, and the background *(refined v1.21, December 3, 2026)*. Following was a third until Doug ruled that finding a variable is navigation, not context: HRW's *Find variable* and a report's emit nothing, and a question about a variable is asked by pointing at it, or from a report's gathered items. A third "compare" primitive, and multiple `follow` items while following was context, were considered and deliberately not built. **Do not re-propose them, or the return of following to the context, from first principles**; a practical scenario demonstrating a need is what reopens this.

**Decision 13 — Constitutional content is timeless and principled (adopted v1.9, September 1, 2026).** *The second axis of Decision 10: that one governs whether a thing may bind, this one governs whether what it names can expire.*

**Doug's words, September 1, 2026:** *"Constitutional information and rules should be timeless and principled. Names of robot products are not timeless or principled."*

**The rule: a decision names a PROPERTY where the property is what binds, and names a THING only where the thing itself is the decision.** Decision 3 names Wolfram System Modeler, Decision 4 names Rumoca and Decision 6 names the UI framework (Rust/egui then, GPUI since v1.24) — correctly, because in each case swapping the named thing would change what was decided. Decision 2 named seven robot kits, which were merely *instances satisfying a criterion*; the criterion was the decision, and the instances were illustration wearing a decision's clothes.

**This is not a restatement of Decision 10, and the difference is what makes it worth adopting.** Decision 10 asks *"is this a rule, or a conclusion about one case?"* Decision 2 is a genuine rule — it binds specimen selection — so it **passes** Decision 10 and rotted regardless. A clause can bind in all cases and still name something with a shelf life. The two tests fail independently and must both be applied.

**It is evidenced, and the evidence is that the charter was already wrong.** Decision 2's candidate portfolio was falsified within seven weeks: Doug's first robot was ordered September 2026 and is not among the seven kits named. **Nothing in the repository could detect it** — no checker reads the charter's prose, no document cites Decision 2, and none of the seven names appears anywhere else. A charter clause became false in silence, which is the wrong-negative failure the absence-tag rule exists for: acting on a false clause means not looking.

**The perishable classes to watch: product and vendor names, version numbers, prices, vendor availability, institutional affiliations, and candidate lists marked "pending."** A list that is explicitly not yet decided is not a decision at all, and does not belong in a document of decisions.

**Where the cut material goes.** Perishable specifics that remain useful are planning, not history: they belong in [`ideas.md`](ideas.md), which is numbered, expected to age, and binds nothing.

**Decision 14 — The prose provokes; the conversation teaches (adopted v1.10, September 1, 2026; rewritten v1.26, December 23, 2026, when the labs were retired).**

**Doug's words, September 1, 2026:** *"by adding the capture button, you've changed what a run is. The conversational loop is now part of the run."* Said of the labs, and true of everything since.

**What Claude writes ahead of time supplies the route and the claims; the explanation happens in the conversation.** A walk gives which run, which stage, which stop, in what order, with claims that must be true and are checked against the run; Claude explains on demand, at the point of confusion, in the chat or from an exported report. **Prose written in advance does not try to pre-empt every question; it provokes the exchange that teaches.** A lecture (Decision 18) is the exception by design: it derives, because derivation is its job.

**AND THE HAZARD IT CREATES, which is binding.** A conversation delivers Claude's errors at the moment Doug is most receptive to them, in the register most likely to be believed — the *effective but false* quadrant, which he cannot detect precisely because it landed. **So Decision 7 governs without exception: a walk's claims stay machine-checked even though Claude is present to answer.** Claude's presence is not a substitute for a checker; it is the reason one is needed.

*(Until v1.26 this decision described lab sessions and defined two roles, lab author and lab instructor. The labs were retired on December 23, 2026; the account is in `DECISIONS.md`.)*

**Decision 15 — Labs are labs, and Claude is the lab instructor (adopted v1.11, September 1, 2026; retired v1.26, December 23, 2026).** Doug retired the labs on December 23, 2026, so the decision that named them and governed their rename has no subject. Its text is in git history and its account in `DECISIONS.md`. **One ruling in it was never about labs and still binds:** *"HRW will remain closed whenever you tell me that it must be closed"* (Doug, September 1, 2026) — standing authorisation, which covers the gate on Windows while the window holds its binary. The obligation is Claude's: **say so explicitly, and say when it may be reopened.**

**Decision 16 — Prefer a ruling to a rule; prefer a mechanism to both (adopted v1.12, September 1, 2026).** *Decision 10 forbade promoting conclusions into rules. This says what should exist instead, and it is the stronger claim.*

**Doug's words, September 1, 2026:** *"What I've learned while working with you during the past few months is that you are remarkably capable at figuring things out just-in-time. So capable that we will be best served by having fewer rules and instead having you ask me questions if you want a ruling."*

**THE DISTINCTION THAT MAKES THIS ACTIONABLE: a rule either encodes a JUDGEMENT or implements a MECHANISM, and they have opposite futures.**

| | what it is | what happens to it |
|---|---|---|
| **judgement** | a conclusion reached once, in one context, written down as standing guidance | **rots.** The context moves and the text does not. Claude can re-derive it better in the moment, with the code in front of him. |
| **mechanism** | a check that fails by name when something is wrong | **holds.** It covers what Claude cannot see from the inside, and being capable does not touch it. |

**So: delete rules that tell Claude what to conclude. Keep mechanisms that fail by name when he is wrong.** The first kind is regenerable on demand and, where it is genuinely uncertain, is **a question for Doug** — a ruling costs one exchange and binds one case, while a rule costs a line in every future session and binds cases nobody considered.

**The evidence is from the day this was adopted, and it runs both ways — which is why the decision is a distinction rather than a simple "fewer rules".**

Six defects found in one sweep were **all the same shape**: prose doing by hand what a mechanism already did, and the hand copy was always the stale one — run-tracking that survived its own repeal as prose, a directory described by a purpose it had never had, `Predict` counts outliving the checker that superseded them, three roster tables, and a duplicate created while fixing a pointer. **The mechanism was never the wrong one.**

And four failures the same day were caught by mechanisms rather than by capability, all Claude's: reaching for a shell-generated edit that would have corrupted silently; writing a bare `hrw://tour/` that a checker rejected, the third instance of that trap; a must-fire revert-and-check that confirmed a new guard actually fired; and proposing a name **one commit after recording the collision-check discipline and not running it**. None was a failure of just-in-time reasoning. Each was invisible from the inside at the moment it was made.

**That asymmetry is the whole justification, and it is already this project's standing finding: Claude is a poor sensor for his own comprehension failures.** A rule covering something he can work out is dead weight that will eventually mislead. A mechanism covering something he cannot detect is the only thing standing between a mistake and a silent one.

**The operational default, binding:** when something seems to want writing down, ask **which of the two it is.** If it is a judgement, ask Doug for a ruling and record it in `DECISIONS.md`, which does not bind. If it can be made to fail by name, **build the check instead of writing the rule** — and prefer, where possible, the strongest form: a design in which the error cannot be expressed at all.

**AMENDED THE SAME DAY — THERE IS A THIRD CATEGORY, AND THE TWO-WAY SPLIT WOULD HAVE DELETED IT.** *(Found when the first pass under this decision reached `CLAUDE.md`; Doug ruled the amendment.)*

**A JUDGEMENT ABOUT CLAUDE'S OWN HABITS, WHOSE FAILURE IS SILENT, SURVIVES — even with no mechanism behind it.** The counterexample that forced this is *"edit files with the Edit/Write tools; do not generate source text through a shell."* No test enforces it. By the plain reading above it should go, and Claude would re-derive it or ask. **He would not have asked**, because on the day this decision was adopted he reached for a shell script to make three identical edits and was not uncertain at all — only the written rule stopped him, and all three of that rule's failure modes are silent: the tool reports success while the content is corrupted.

**The discriminator is why a judgement rots, and this kind does not.** An ordinary judgement decays because **the context moves and the text does not.** A judgement about Claude's own habits has no moving context — the reflex to reach for a generator is as live now as when it first corrupted a file. What ages is the world, not the disposition.

**So the test is three questions, in order:**

1. **Can it fail by name?** → build the mechanism; delete the prose.
2. **Is it a conclusion about a situation?** → it rots. Ask Doug for a ruling; `DECISIONS.md` if anything.
3. **Is it about how Claude works, and would its absence fail silently?** → **keep it, and say that is why.** These are few, they name a defect Claude actually caused, and none of them can be re-derived in the moment by the person who needs them.

**Category 3 is narrow by construction and must not become a refuge.** *"Claude might get this wrong"* is true of everything and justifies nothing. The bar is a **recorded instance** — a defect that happened, of a kind Claude does not detect from the inside. Without that, it is category 2.

**And note who benefits from a wide category 3**: these rules exist because Claude broke things, so preserving them flatters his own reliability. **Claude is the interested party here and should propose category 3 sparingly, with the instance named.**

**Decision 6 — Instrumentation (amended v1.24, December 10, 2026).** A Rust observatory application with a native GPUI window, developed in Visual Studio Code with the Claude Code extension, with the VS Code debugger treated as a first-class learning instrument. The app loads a System Modeler-authored model, compiles it via Rumoca linked as a library (git/path dependency on the Rumoca workspace, since v0.8+ distributes binaries via GitHub releases rather than crates.io), and runs simulations — so that a breakpoint can be set inside a compiler phase while it processes a specimen. Your model, their phase, your breakpoint: the curriculum in one gesture.

**GPUI replaced egui, one view at a time.** Doug chose it on December 10, 2026, after using both: *"For look and feel, the choice is a no-brainer. GPUI is much better than egui."* egui's layout had also made him hold back requests for UI changes, and that cost was invisible until he named it.

**The move is complete.** New native views were built only in GPUI while the egui window kept working, and the egui window was deleted on December 11, 2026, once every function and test it had had a counterpart. The GPUI window is tested at least as thoroughly as the egui window was.

**What does not change.** Accuracy (Decision 7) binds the new window exactly as it bound the old: it draws what HRW computes and computes nothing itself (Decision 24 states the rule for every surface). Decision 20 stands, so the report remains the first home for learning views.

**Decision 17 — The destination ranks work (adopted v1.13, September 19, 2026).** *Section 1 states the destination; a purpose that ranks nothing changes nothing, so this is what gives it force.*

**Where two pieces of work teach comparably, prefer the one that exercises a VVUQ activity Doug will be paid to perform.** That is the whole decision. It is a tie-breaker, not a new top priority.

**It does not disturb the hierarchy.** Decision 9 stands: education, then accuracy, then friction. Decision 7 stands: accuracy outranks everything, including this. **Decision 17 operates only among options that are already equal on those grounds**, which is precisely where prior guidance ran out and choices were made on whim.

**What it actually re-ranks, and this is its point.** The gaps are not evenly spread. On the reference axis of [`diagnosing-models.md`](diagnosing-models.md) this project sits entirely in the top row: everything has been checked against closed forms or a second simulator. Three activities are unserved — **uncertainty quantification**, **coverage assessment**, and **safety-case argumentation** — and they are the three most senior parts of the job. Under this decision they outrank further work in the areas already well served.

**A guard, because this decision could become a licence.** *"It is professionally relevant"* must not become an argument for work that teaches nothing, any more than *"Claude needs it"* was allowed to become one (see the guards on that framing in `working-with-doug.md`). **The tie-breaker applies after comparable learning value is established, never instead of it.** If a proposal's case rests mainly on career relevance, that is the signal it has not earned its place on the primary criterion.

**Decision 18 — Claude is also the lecturer, and a lecture drives the instrument (adopted v1.14, September 25, 2026).** *Decision 15 said the lecture lives elsewhere. It never said where, or who gives it. This decides both.*

**Doug's decision, September 25, 2026:** *"When we converted tours to labs, we agreed that your role was to be a lab instructor… Now, we've added lectures. That means that you have an additional role which is that of lecturer."*

**Nothing in Decision 15 was retracted by this decision; Decision 15 was itself retired in v1.26.** *(Claude's draft called this a retraction of that decision's clause "Cellier is the textbook author, and the lecture lives elsewhere". Doug corrected the reading on ratification, and the correction is the substance of this paragraph.)* **That clause is about what a lab is, not about who lectures.** It contrasts the lab session with the lecture in order to say the lab is not one; it assigns the lecture to nobody. **The lecturer's seat was never filled — it was never addressed.** This fills it.

**And the reason both can be true at once is that authoring is not lecturing.** Doug: *"Just because Cellier wrote books does not mean that he is the lecturer for those books. Lecturing is an entirely different exercise than authoring."* **A textbook is written for every reader and sequenced by its subject; a lecture is delivered to one student and sequenced by what he is about to need.** Cellier remains the textbook author — unchanged, and no obstacle, because the two roles were never the same job.

**What the three months before this decided nothing about, but did demonstrate:** the labs went on assuming mathematics Doug had not been given, and the textbook did not supply it in this order, at this moment, against this instrument. Doug learned more in two hours from one derivation written for him than from months of lab work. **That is evidence the seat needed filling, not evidence anyone had filled it wrongly.**

**The lecture motivates and derives; the run checks.** Being wrong while reading is invisible; being wrong against a run is not, which is why a lecture's numbers are re-measured at every rebase.

### A lecture drives the instrument, though it lives outside it

**This is the part that was not foreseen, and it is the reason this decision binds rather than merely records a title.**

A lecture is an ordinary document, read outside the observatory. It has no dependency on HRW, and nothing about it suggests it should change HRW at all. **It changes HRW anyway, by this route:**

> a lecture makes a **measured claim** about Rumoca → Decision 7 requires that claim be true → **a truth Doug cannot check is trust, not knowledge** → he must be able to see the evidence → **HRW must be able to show it.**

**So a lecture claim that HRW cannot display is a feature request, and the lecture is what discovers it.** The mechanism matters more than any example: it predicts that each lecture will surface instrument gaps that no backlog would have contained, because the gap is only visible once a specific claim needs a specific verification.

**This extends Decision 8 exactly as Decision 14 did, one step further out.** Decision 14 carried *the instrument assumes the reasoner* from the panes to the prose inside HRW. This carries it to prose outside HRW: **the lecture assumes the instrument**, and where the instrument cannot answer, the instrument is what changes.

**Two guards, because this could become a licence to build.**

- **It does not outrank Decision 9's hierarchy or `CLAUDE.md`'s standing instruction to default to teaching rather than building.** A lecture that *would like* a feature is not a warrant; a lecture whose claim Doug **cannot otherwise verify** is.
- **The obligation is verification, not convenience.** Where a claim can already be checked by other means — a committed trace, a second simulator, arithmetic on paper — the instrument owes nothing, and saying so is part of the lecture's job.

**The evidence that produced this decision is history and lives in [`../DECISIONS.md`](../DECISIONS.md)**, under Decision 13: constitutional content states the principle, not the instances that revealed it.

**Decision 19 — HRW causes questions; the platform answers them; the conversation controls the platform (adopted v1.17, November 7, 2026; amended by Decision 26: an answer may be shown in HRW).** *Numbered 19 for reading order. It makes binding an agreement that existed from the first week and was never placed where it would bind.*

**Doug's words, November 7, 2026, in the order he said them:**

> *"At the beginning of this project, we agreed to include in HRW no more than it needed to be a visualizer and thin emitter of events. I am trying to get us back to that agreement."*
>
> *"HRW is a viewer and thin emitter of events. HRW is used to cause me to ask questions. I learn by asking questions."*
>
> *"VS Code, System Modeler and Wolfram Desktop are the platform for answering questions, not HRW. VS Code is the hub of that platform. And, the conversation in the VS Code Claude extension is the controller of that platform."*
>
> *"When answering questions, you are free to use this chat window, a VS code tab, System Modeler or Wolfram Desktop in whichever way you believe would be most effective."*

**Three roles, and each belongs to exactly one part of the system:**

| part | role |
|---|---|
| **HRW** | a **viewer** and **thin emitter of events**, whose purpose is to **cause Doug's questions** |
| **VS Code, System Modeler and Wolfram Desktop** | the **platform that answers** them, with **VS Code as its hub** |
| **The conversation in the VS Code Claude extension** | the **controller** of that platform |

**THE TEST FOR ANYTHING HRW DOES: DOES IT CAUSE A QUESTION, OR ANSWER ONE?** Doug learns by asking, so the instrument's job is the asking. *(Narrowed v1.22: "answer" here means answering the open questions Doug asks in the conversation — the HRW Answer this decision removed. It does not mean explaining what is on screen; that is Decision 21's explanatory layer, and it belongs in HRW's views and in the reports alike.)* A pane, a walk's stop, the Question Bar's Text field — each provokes. **A feature that answers belongs on the platform, not in HRW.** This extends Decision 14 — prose written in advance *"provokes the exchange that teaches"* — from that prose to the whole instrument, and it is Decision 8 seen from the other side: if the instrument assumes the reasoner, it must not try to be one.

**CLAUDE CHOOSES HOW TO ANSWER.** When answering, Claude may use **this chat, a VS Code tab, System Modeler or Wolfram Desktop, in whichever way he judges most effective** — one of them or several, in any combination: a sentence in the chat, a derivation in a tab where the mathematics renders, a simulation run in System Modeler, a computation in Wolfram Desktop. **The criterion is what will teach best, and the judgement is Claude's.** No surface is a default to be departed from with permission.

**Committing an answer into the repository is the one thing that stays Doug's call.** An answer is written for one question; making it a file that every later session reads is a different act, and he decides when it is worth it.

### What this decision does NOT forbid

*(A rule is a claim about its scope, and its non-forbiddings cost one clause each.)*

- **HRW emitting a question.** The chat sends Doug's question out beside the context it is about, in one document. That is emission, not answering.
- **HRW showing facts known in advance.** A field's tooltip answers *"what is this field for?"* in zero seconds. Decision 8 already ruled that a fixed answer to a stable question belongs on screen; this decision does not reopen it.
- **HRW explaining what it shows (v1.22).** Statements, groupings, visualizations and links derived from Rumoca's facts — the explanatory layer of Decision 21 — are what HRW's views are for. This decision was never about them, and read as forbidding them it would cut away the project's main opportunity.
- **The conversation driving HRW.** The controller may open a pane, load a specimen or step an animation in HRW to answer a question. The viewer shows; the controller decides what it shows.
- **A link in a walk or an answer that sends Doug to System Modeler or a notebook.** A stop that says *compare this with System Modeler* is provoking a question. Whether HRW's `hrw://systemmodeler` and `hrw://notebook` links stay is an application of this test, to be decided on its own — not settled here.

### Why it belongs here, and why it drifted

**It was decided on 2026-07-19 and recorded only in `DECISIONS.md`**, which is history and does not bind: *"the app is a thin emitter … The fuller 'answer rendered inside the app' mode … and an autonomous `Monitor`-watched mode are deferred, ratify-first."* **Nothing bound it, so nothing stopped the deferred mode being built** — the HRW Answer feature was exactly "answer rendered inside the app". Under Decision 11 a decision of Doug's about what HRW *is* belongs in the charter, where it can only be amended deliberately and by him.

**It names its tools, as Decisions 3 and 6 already name System Modeler and VS Code** (Decision 13). What binds is the **division** — HRW causes questions, the platform answers, the conversation controls — and that survives a change of tool. Were VS Code or Wolfram Desktop replaced, the roles would pass to the replacement and this decision would not change.

**Its first consequence was the removal of the HRW Answer feature**, narrowly — the Answer source, `answer.md` and `check_answer` — keeping the `hrw://` link dispatcher, which other features used. Doug sequenced that removal after the question bar had been used; it had been, and the removal followed the ratification.

### What this decision names (v1.18)

**The strip that holds what Doug has pointed at and followed is the QUESTION BAR, not the Context Bar.** Doug, November 7, 2026: *"It seems that it is more like a question bar, which contains context which has been assembled to ask a question. In other words, the entire reason for assembling context is to ask a question."*

**A name is a claim about purpose, and the old one claimed the wrong purpose.** "Context Bar" named the bar for what it holds, as if assembling context were an end in itself. Under this decision nothing in HRW is assembled for its own sake: the context exists so that a question can be asked about it, and its only reader is the conversation that answers. The bar holds both halves of one question — **its context**, built by pointing and following, and **the question itself**, typed into its field.

**"Context" stays the word for what the bar holds.** The question's context is what `focus.json` and `question.json` carry and what the hook reports; only the container is renamed. Quotations of Doug that say "context bar" are not rewritten, and dated records keep the name they were written under.

**Decision 20 — The conversation is the center; everything built is designed for VS Code (adopted v1.20, December 2, 2026).** Doug learns by asking questions, and the conversation with Claude in VS Code is where they are answered. So anything built for his learning, such as reports, views, walks, or a context channel, is designed to work inside VS Code, where that conversation is: it shows in a VS Code tab or editor, and it can hand Claude exactly what he is looking at. HRW's native window (egui then, GPUI since v1.24) is kept while it is useful, and is not the default home for new work.

Doug, after the first question asked from a compilation report: *"It has taken me a while to come to terms with what now seems obvious: you are the center of gravity of my learning experience, not HRW. Anything which we create needs to be designed to work within VS Code, where you are."*

**What it extends.** Decision 19 named VS Code as the hub where questions are answered. This decision moves what *causes* the questions there too, so that a question, its context and its answer share one window.

**What it does not change.** Accuracy (Decision 7) binds every view wherever it is drawn, and every view still observes the run that simulates. Nor does it retire the native window by decree (egui then, GPUI since v1.24): a native pane goes only when its VS Code counterpart has proven better in use.

**Decision 21 — HRW is an explanatory layer atop Rumoca's facts (adopted v1.22, December 4, 2026).**

Doug:

> *"The big opportunity in this project is for you to add educationally valuable layers of information and explanation atop Rumoca. The HRW layer should be all about creating those educationally valuable layers of information and explanation. Now, earlier I declared that HRW should not create fictions. When I declared that, I was referencing the lower level layer of information which is already available from Rumoca. HRW should not substitute fictions for any of that lower level layer which Rumoca provides. At most, we should instrument Rumoca as necessary to build educationally valuable layers of information and explanation atop Rumoca. The educationally valuable layers of information and explanation which you build in HRW should enable you to provide better answers here and should enable you to create spectacularly helpful statements and visualizations in the reports and egui."*

**Two layers, and each has its own rule.**

| layer | what it is | its rule |
|---|---|---|
| **The lower layer: Rumoca's facts** | what the compiler produced and recorded on the run being observed — the IR of every stage, its traces, the capture scopes | **Never substituted.** HRW does not re-run, approximate, rename or infer a fact Rumoca did not record. Where a fact the upper layer needs is missing, **Rumoca is instrumented** (additively, observation-only, as the workspace rules require). This is Decision 7's ground, and "no fictions" was always about it. |
| **The upper layer: HRW's explanation** | statements, groupings, visualizations and links that make the facts teach — why a value is what it is, how one stage's output relates to another's, what a transformation did | **Built on the lower layer, and true.** Every statement is derived from facts Rumoca recorded, and says nothing they do not support. Within that, it should be ambitious: it is the purpose of HRW, not an embellishment. |

**The boundary, by example.** *"These three DAE equations were added by DAE construction from bindings"* is upper-layer: each carries Rumoca's own `binding_equation` origin. *"DAE equation 40 came from flat equation 37"*, inferred from order and matching spans, would plant a fact in the lower layer that Rumoca never recorded — a fiction, however often the inference happens to be right — and the answer is to have DAE construction record it.

**Whom it serves.** The layer serves Doug in the reports and in the native window (egui then, GPUI since v1.24), and it serves Claude: the same derived structure that makes a view teach is what lets an answer in the conversation be precise. So it is designed to be read by both — a statement Claude computes for a view is one Claude can cite.

**What it extends and what it narrows.** It extends Decision 7: a derived view already had to declare itself as derived; this decision says such views are the point. It narrows Decision 19, whose test read as forbidding explanation in HRW, and clarifies Decision 8, whose ban on inference stands — beside the artifact, never instead of it. **It does not loosen accuracy in any way**: a false statement in the upper layer teaches something false exactly as a fiction in the lower one does.

**Decision 22 — A stage's views show the transformation that stage performed (adopted v1.22, December 4, 2026).**

Doug:

> *"My goal when looking at a stage's subview is to understand the transformation which was performed (or attempted) by that stage. Forward references do not help me to understand that stage's transformation."*

**So each stage view is built around one question: what was this stage given, and what did it make of it?** Its content is the stage's output related to its input; its links point back to that input — the previous stage's output, and through it to the source — and **none point forward** to a later stage. A failed or partial stage is shown by what it attempted with what it was given.

**What a stage's input is, is a fact about the compiler**, so this decision leans on Decision 21: where Rumoca does not record how an output came from its input, the relation is instrumented, never inferred.

**What it does not forbid.** Going forward through the pipeline is still possible — the stage tabs do it — and the conversation may drive HRW anywhere. What a stage view does not do is spend its links on the next stage instead of explaining its own.

**Decision 23 — A ruling overrides anything, once; a conflict is named first (adopted v1.23, December 9, 2026).** *Completes Decisions 10 and 16, which distinguished a ruling from a rule but never said which wins.*

**Doug's words, December 9, 2026:** *"A ruling is a one-off which can override anything else. When a ruling would conflict with a rule or other such precedent, you alert me to the conflict before acting upon the ruling. When multiple rulings conflict with a rule or other such precedent, then we consider revising the rule or other precedent."*

1. **A ruling outranks everything in the case it was made for**: this charter, `CLAUDE.md`, procedure, and precedent in `DECISIONS.md`. Below a ruling the order is charter, then `CLAUDE.md`, then `docs/running-things.md`; `DECISIONS.md` records and does not bind (Decision 11).
2. **Name the conflict before acting.** When a ruling would contradict a written rule or precedent, Claude says which one, in the conversation, before acting on the ruling. The ruling still wins. The point is that Doug overrides knowingly, never by accident.
3. **Repeated overrides are the signal to revise.** A ruling that overrode a rule or precedent is recorded in `DECISIONS.md`, so a pattern can be seen. When several have conflicted with the same one, Claude proposes revising it, rather than leaving a rule standing that keeps being overridden.

**What this does NOT do:** it does not turn a ruling into a rule. A ruling still binds only its own case (Decision 10); this decision settles precedence within that case.

**Decision 24 — Compute once; every surface only draws (adopted v1.28, December 24, 2026).** Everything HRW shows, whether a stage's facts, a summary, a walk and its checks, a diagram, a plot or a table, is computed once, in shared Rust, into data. Every surface that shows it, the report and the GPUI window alike, draws that data and computes nothing. A new view's data is built and tested in shared Rust before either surface draws it.

*Why.*
- The surfaces cannot disagree, because there is only one computation to be wrong; that serves accuracy (Decision 7).
- Everything that decides what is true lives where tests can reach it, away from painting code, which is the hardest to test.
- Each view reaches the report almost free, which serves Decision 20, and reaches the window too.
- One computation is what Claude can reason about and maintain (v1.5).

*What it does not forbid.* A surface may lay out, scroll, select, hover, fold, and turn data into its own drawing primitives. It may not filter, count, match, or decide what anything means. Where a surface needs something the data lacks, the data gains it. What the window starts at the reader's request, such as a co-simulation, is computed by shared Rust on that request, not by the window.

**Decision 25 — The questions come from outside HRW; HRW shows what Rumoca does with them (adopted v1.32, December 27, 2026).** HRW found its direction by giving up two roles and taking in two kinds of context.

- **It gave up setting Doug's work and answering his questions inside the window.** The labs were retired (v1.26), and answers moved to the conversation (Decision 19).
- **It took in what a model is *for*, and what a run is *for*.** HCF supplies the first (v1.25). The models and controllers Doug writes supply the second.

So **a proposed feature is judged by which way it moves HRW**:

- toward bringing a model, a controller or a project's account in as a question;
- toward showing Rumoca's facts more accurately and more fully (Decisions 7 and 21);
- or toward HRW deciding what Doug should do next, or answering in the window, which history says fails.

**The map guides what HRW builds (added v1.37, December 30, 2026).**

- **A feature meant to teach names the idea or link it teaches**, by its ID on the map (Section 4.2). Any other feature says what friction or inaccuracy it removes.
- **Such a feature serves the nearest destination first** (Section 1, v1.38). An empty cell off that route is not a task.
- **A cell is green only when Doug agrees that HRW really teaches the idea (v1.38)**: he can see it happen in a real run, HRW explains it there, and he can change something and see the result change.
- **The map never limits what can be asked.** An empty cell is not in itself a task, and a question the map does not contain is as welcome as one it does.
- **What to teach next is decided outside HRW** and arrives as a request.

*What it does not forbid.*

- The explanatory layer of Decision 21. A walk explains *this* model and *this* run from checked data, and its *Before you start* sends what a book can teach to the book.
- Claude proposing work in the conversation.
- Tools HRW needs to host a context, such as hosting a co-simulation. HRW runs Rumoca's loop, never its own, so the controller stays the question and Rumoca stays the subject.

**Decision 26 — The conversation has a window in HRW (adopted v1.34, December 27, 2026).**

Doug: *"I do not want two separate conversations with you. I really wish that there was a way to have a chat window in HRW."*

**There is one conversation, and HRW may show it.** HRW has a chat window where Doug asks questions and reads the answers. It is a second view of the conversation in VS Code, never a conversation of its own: the same Claude answers, with the same memory, and everything asked and answered in HRW also appears in VS Code. HRW never starts a Claude of its own to answer a question.

**The context belongs to the chat.** The chat replaced the Question Bar, which was kept until the chat worked so that there was always a way to ask. A context line above the chat's text box shows what goes with the next question. It holds one pointed-at thing, as Decision 12(c) says. The context stays with the question in the history, where a click returns HRW to that place, or says why it cannot.

**HRW draws the answers and does not write them.** Accuracy (Decision 7) binds an answer wherever it is shown.

**HRW is for questions and for changes to a walk's draft.** Approvals, such as commits, publishing and changes to code, are typed in VS Code: what is typed in HRW reaches Claude as a notification, not as Doug's own message.

**What this amends.** Decision 19: an answer may now be shown in HRW; the conversation still gives it, and HRW still causes the questions. Decision 19's naming section: the bar is the context line again. Decision 20: the conversation is still the center, and HRW is now one of its two windows.

**What it does not change.** The report, walks, System Modeler and Wolfram Desktop keep their roles, and Claude still chooses how best to answer.

**Decision 27 — The views and the code pages are both kept; each answers its own question (adopted v1.40, December 31, 2026).**

| | the question it answers | what it shows |
|---|---|---|
| **A view** (the stages' ▶ replays) | What is the algorithm doing, and why does it work? | The mathematics, replayed. **It has no code, on purpose.** |
| **A code page** | How does this program carry it out? | The program's own code, beside a recorded run of it. |

Doug usually watches the view first, and opens the code page when the question is *how*. The views are what he expects to use most in the long run.

**Code pages come in two kinds, with one design.**

- **Chosen scenarios** are picked so that together they reach every important branch. They are checked carefully and kept in git.
- **My run** is made on demand from the model that is open, from the same recording that its view plays.

*What it does not forbid.* A walk may open either, and a view and a code page may link to each other. What a view does not do is carry the code itself.

**Decision 28 — Lessons are walks, and a lesson takes as long as it takes (adopted v1.40, December 31, 2026).**

- **A lesson has one idea.** It starts from something Doug already knows, and it shows the idea's effect with the cause switched on and with it switched off.
- **In a walk, Claude leads. In the pages a walk opens, Doug explores**, and then he goes back to the walk.
- **A lesson is not sized by the clock.** Lessons are few and deep, and the next one waits until Doug says he has finished the last.

*What it does not say.* Not every walk is a lesson: a walk of a run, a model or a stage keeps its own rules. Nor does depth mean more prose: Decision 14 stands, and the depth comes from exploring and from the conversation.

## 4. Method

### 4.1 Archetype-first specimen selection

Specimens are not selected by first understanding a real system deeply and then modeling it. They are selected the other way around. Each compiler phase is triggered by a specific equation-structure pathology, and the catalog of pathologies is small, closed, and system-agnostic: hierarchy and connection (flattening); algebraic loops — meshes with instantaneous constitutive relations (BLT simultaneous blocks); constraints coupling state variables — rigidly coupled storage elements (index > 1, Pantelides); implicit or over/under-specified conditions at t = 0 (initialization); conditional structure — thresholds, `when` clauses (events); coupled fast and slow dynamics (stiffness).

The method is to learn this archetype catalog first, then dress each archetype in specimen clothing — and, at the workbench, to examine the robot structure-first, asking of each subsystem not "what does the datasheet say" but "what kind of dynamical object is this." The archetype catalog is the field guide and the disassembled kit is the field: an open serial chain as clean ODE hierarchy; a parallelogram linkage as the loop-closure constraint (index 3); the servo's inner control loop closed around instantaneous relations as an algebraic loop; gearbox stick-slip, joint limits, and ground contact as `when`-clause structure; motor winding dynamics against link dynamics as the microseconds-to-tenths-of-seconds stiffness span. A robot is a denser archetype generator per cubic centimeter than any infrastructure system — every pathology in the catalog is present within arm's reach.

HRW specimens begin as structural toys — five to twenty lines of Modelica with placeholder parameters, written directly from the archetype, whose only job is to force a phase to do observable work. They are placeholders that get promoted: as each kit is built and examined, the toy's fake parameters are replaced with values from the kit's URDF and CAD mass properties, and the toy graduates into a validated model of the physical robot on the bench. Mechanical components are hand-built in a small planar (2D) mechanics library written from scratch in the portable subset — revolute joint, rigid link, ideal motor, friction, contact — rather than drawn from MSL MultiBody, which is the most demanding package a young compiler can ingest and would turn arcs into blocked-on-upstream investigations. Planar mechanics exhibits every archetype the 3D version does without requiring rotation-group machinery, keeping SO(3) properly parked per Decision 1 and providing the natural bridge when that spine un-parks.

### 4.2 The curriculum: one arc per phase

**The map of the stack (adopted v1.37, December 30, 2026).** The arcs below are one layer of a larger map, [`stack-map.md`](stack-map.md): from evidence through controls, modeling, mathematics, compilation, controller software and Linux down to hardware. The map names what Doug is learning with HRW's help. HRW shows Rumoca's own layer in full, shows the others where a run or real code reaches them, and points to a source for the rest. Every idea and every link between ideas has a permanent ID. How the map is used is Decision 25.

The curriculum has seven arcs, each anchored to a specimen designed to make that phase do nontrivial work, each producing a written chapter in HCW format discipline (every fact earns its place as evidence) plus a runnable specimen and a trace log of the IR before and after the phase.

1. **Parse → Resolve → Typecheck.** Specimen: a single rotating inertia driven by an ideal torque source — one joint of the arm, maximally simplified. Attention on AST shape, name resolution, span/diagnostic invariants.
2. **Instantiate → Flatten.** Specimen: a motor–gearbox–link drivetrain chain crossing electrical, rotational, and translational domains — the multi-domain connector semantics Modelica exists for. Where object orientation dies and equations are born: connector expansion, flow-sum generation, modifiers. Diff the output against a hand-flattened prediction.
3. **Matching and BLT.** Specimen: an ideal proportional feedback loop closed around instantaneous relations (the servo's inner loop, idealized), yielding a genuine simultaneous block. Maximum matching, Tarjan SCC. Preferred visualizations: fixed-layout bipartite incidence view; BLT as a spy plot.
4. **Index reduction (Pantelides).** Specimen: a four-bar / parallelogram linkage — the loop-closure constraint that makes multibody mechanics the index-3 domain Pantelides was invented for. Note the boundary fact that motivates the specimen: an open chain in joint coordinates is a plain ODE; the pathology enters only with closed chains or absolute coordinates.
5. **Initialization and IC planning.** Specimens: the resurrected 2025 RC/RL blow-up case, plus a linkage starting from an implicitly defined static equilibrium. The arc where the original bug lived, and where an early compiler most needs contributions.
6. **Events and hybrid structure.** Specimen: stick-slip friction in a joint, plus joint-limit stops — discrete events where the structure of the equations changes between sticking and sliding; step-mode plotting so discontinuities render as discontinuities.
7. **The simulation core.** Specimen: the bench actuator — motor winding dynamics (fast) coupled to mechanical load dynamics (slow), the canonical stiff pairing. BDF integration, exact AD Jacobians, mass matrices, solver fallback. Closes the loop back to arc 5's bug and forward to interactive re-simulation.

Codegen and templates (the MiniJinja rendering path) is studied when web deployment un-shelves; until then it is read for architecture, not mastered.

### 4.3 Differential-testing protocol

Definition of done for every specimen: compiles and runs equivalently in both System Modeler and Rumoca. Two disciplines follow. First, write to the portable Modelica subset — no Wolfram-flavored conveniences; Rumoca is tested against MSL 4.1.0 and is younger than System Modeler, and the constraint is a feature, forcing the modeling toward the standard's core semantics. Second, fix the comparison protocol before the first comparison: identical solver tolerances, identical initial conditions, explicit `experiment` annotations, and an agreed agreement metric (relative error on state trajectories; event-time differences). Sharper cross-checks are available through the Wolfram `SystemModel*` family — linearizing the same specimen in both toolchains and comparing A-matrices beats eyeballing trajectories, and exercises the Wolfram Language goal simultaneously.

### 4.4 The observatory

*(Rewritten for the GPUI window in v1.32. The egui window it replaced was deleted on December 11, 2026.)*

Shape follows the pipeline. The window opens a model, or a scenario for a co-simulation, and shows one tab per stage of the compile. Each tab shows that stage's result through one generic tree inspector, pointed at every stage, and through views that show the transformation the stage performed (Decision 22). The Simulation tab shows a run's trajectories with the solver's step size and order beneath them on one time axis, for a batch run or a co-simulation alike. A walk is read beside the source and the stages, and the compile, its run and its walks can be exported as a report for the conversation (Decision 20). The window computes none of it (Decision 24).

Engineering conventions: Rumoca is linked as a library (Decision 6). Compilation, simulation and co-simulation run on a worker thread, with results over a channel, so the window stays live and the debugger usable. Breakpoints belong in actions, never in the per-frame paint path. Full debug information is kept on the Rumoca crates being studied, and a crate a walk offers a breakpoint in is built steppable. VS Code is the debugger, through rust-analyzer and CodeLLDB.

The observatory is built incrementally, in the order the learning needs it, so its git history is itself a record of the curriculum.

## 5. Relationship to adjacent projects

**To Purdue.** As of v1.1 this is the primary adjacency: the specimen robots serve the MS coursework directly, and the deterministic modeling competency is the substrate for the curriculum's later layers (estimation, control, planning). The archetype catalog remains the join table — compiler phases on one side, now robot subsystems rather than city geography on the other. Rerun (rerun.io), the egui-based robotics visualization tool co-owning egui_plot, is noted as the likely convergence point of this tooling lineage and the robotics toolchain. The Crazyflie-class drone, PX4/ArduPilot ecosystem, and SO(3)/stochastic material are the queued specimens of the deferred layer.

**To HCW.** Demoted by v1.1 from instrument supplier to deferred beneficiary — shelved by the same charter mechanism that shelved Astro, intact and unforeclosed. The archetype catalog remains domain-blind: everything learned on robot specimens transfers to infrastructure specimens whenever HCW resumes, and the structure-first observation mode developed at the workbench is the same mode that will eventually run the two cities. Astro, WASM embedding, and the published simulation site remain HCW's long-term architecture, untouched.

**To HCF (v1.25).** "How Chernobyl Failed", Doug's narrative of the accident in Modelica models, narrated simulations and chapter pages, is HRW's context (Section 1, *Rumoca in Context*). HRW reads HCF's models and project files; HRW does not edit them.

**To HCSF (v1.35, amended v1.40).** "How Controlled Systems Fail", Doug's public project on controllers and plants that fail, supplies questions as HCF does. **Where a plant or controller lives depends on what it is for.** One that explains an idea lives in HRW, beside its walk. One that investigates a failure lives in HCSF, and so do the controllers Doug writes from a blank file. Its tests live with it. HRW also keeps what demonstrates or tests one of its own features. The tank-level co-simulation is HRW's, and HCSF uses it at a recorded commit. HRW runs and shows HCSF's scenarios; HRW does not edit them.

**To Rumoca upstream.** Contributions are a welcome byproduct, not an obligation. The differential rig and the initialization arc are the most likely sources. Contribution work follows the project's own gates (SPEC-governed invariants, MSL parity tests, the `rum` developer CLI).

## 6. Parked items

Three items are parked pending the principal's decision: the archetype catalog skeleton (entries: structural pathology, triggered phase, minimal toy sketch, "spotted on the robot" slot, promotion candidate) — deliberately held for further thought before drafting; final selection and acquisition of the robot kits; and whether HRW enters the daily briefing as a fourth thread or remains its own conversation track.

## 7. First action and amendment

The natural first build, when execution begins: the observatory's arc-1 skeleton — Rust workspace, eframe shell, file picker, AST tree inspector — pointed at the trivial single-inertia specimen authored in System Modeler and compiled through Rumoca as a linked library, run once under the debugger with a breakpoint in the parser to prove the whole instrument end to end. Note that this first action does not wait on kit acquisition: the arc-1 through arc-3 toys are writable from the archetypes alone, so the observatory and the kit orders can proceed in parallel.

This charter is amended the way it was written: by explicit decision, recorded here, not by drift. The proxy claim in Section 1 is the load-bearing wall; if it ever stops being true — if Rumoca stalls, or the pipeline proves too narrow a lens — the charter is revisited from Section 1 down, not patched from Section 6 up.
