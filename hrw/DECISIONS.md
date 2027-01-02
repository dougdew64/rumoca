# DECISIONS — HRW Observatory

Running log of nontrivial implementation choices, newest last. One line + rationale each.
See `docs/CHARTER.md` for binding decisions; this file records the smaller calls made in-session.

> **VOCABULARY NOTE — entries before 2026-09-01 say "tour", and that is deliberate.** Charter
> Decision 15 renamed the concept to a **lab**, its unit from `stop` to `station`, and Claude's role
> from guide to **instructor**; every live document and all of `src/` moved in one atomic pass.
> **This file did not, because it is history and does not bind** (Decision 11). An entry dated
> 2026-07-22 reading *"guided tours drive backlog prioritization"* is a true statement about what
> was decided that day — rewriting it would have Doug deciding something he did not. Same rule that
> keeps the deleted `end_to_end_tour.md` under its real name. **Read `tour` here as `lab`, `stop` as
> `station`, and do not "fix" it.
>
> **LINK TARGETS ARE THE EXCEPTION, and they were repointed on 2026-09-01.** A quotation is a claim
> about what was said; **a link is a claim about where a file is *now*.** So the display text keeps
> the historical name — `` `docs/fixture-tours/README.md` `` — while
> the target follows the file. `doc_citations::every_markdown_link_in_a_governing_document_resolves`
> fails by name if one stops resolving.**

## Arc 1 — Parse → Resolve → Typecheck

- **2026-07-18 — Dependencies added.** `eframe 0.35` (charter-blessed shell), `serde_json`
  (vehicle for the generic serde-value tree — the AST derives `Serialize` unconditionally),
  `anyhow` (Rumoca's parse API returns `anyhow::Result`). Path deps on `rumoca-phase-parse` and
  `rumoca-ir-ast` (relative `../rumoca/crates/...`). No feature flags needed — serde is always on
  in `rumoca-ir-ast`. *Pending user ratification per charter "ask before adding a dependency."*
- **2026-07-18 — Build on stable toolchain.** Rumoca pins `nightly-2026-02-27`, but its own comment
  says that pin exists only for WASM threading; the parse/ir-ast crates and their native transitive
  deps compile on the installed `stable 1.96.0`. HRW is native-only (Decision 5), so no toolchain
  file is added. Revisit if a later arc's crate needs a nightly feature natively.
- **2026-07-18 — Worker serializes IR to `serde_json::Value`, not the AST type.** The worker thread
  runs the phase and converts its output to a generic value *before* sending it over the channel, so
  the UI thread never links against Rumoca IR types and the tree inspector stays phase-agnostic
  (charter §4.4). Channel messages: `ToWorker::Parse{path}` / `FromWorker::Parsed{path, result}`.
- **2026-07-18 — File picker = directory scan, not a native dialog.** Arc 1 lists `*.mo` in a
  specimen directory (default `<manifest>/specimens`, editable in-app) rather than pulling in `rfd`.
  Matches charter §4.4 ("file picker over the export directory") with one fewer dependency; revisit
  if arbitrary-location browsing is wanted.
- **2026-07-18 — `SingleInertia.mo` smoke-test specimen.** Authored by Claude directly from the
  arc-1 archetype (single rotating inertia + ideal torque source, §4.2.1) in the portable subset, to
  give the instrument a real input and back an end-to-end unit test. It is a *placeholder*: not yet
  round-tripped through System Modeler, so the §4.3 differential test is still open.
- **2026-07-18 — WSLg Wayland → X11 fallback in `main`.** WSLg advertises `WAYLAND_DISPLAY=wayland-0`
  but the socket lives under `/mnt/wslg/runtime-dir` while `XDG_RUNTIME_DIR=/run/user/1000`, so the
  path winit resolves is absent and it dies with `NoCompositor`. winit 0.30 no longer honors
  `WINIT_UNIX_BACKEND` and forbids a second event loop (retry-after-failure gives `RecreationAttempt`),
  so `main` probes the exact socket winit would use (`UnixStream::connect`) *before* `run_native`; if
  unreachable and `DISPLAY` is set, it removes the Wayland env so winit selects X11. Keeps Wayland
  where it genuinely works. The harmless `libEGL … DRI3` warnings are Mesa's software-GL fallback.
- **2026-07-18 — `.vscode/` debug config pins CodeLLDB.** `launch.json` provides CodeLLDB (`type:
  lldb`) launch configs for the app and the unit tests; `settings.json` sets
  `rust-analyzer.debug.engine = vadimcn.vscode-lldb` so the "Debug" CodeLens uses CodeLLDB instead of
  falling back to the cpptools/GDB engine (only cpptools was installed). Charter Decision 6 mandates
  CodeLLDB, and its Rust-aware formatters are what make IR values legible while single-stepping a
  phase. Requires installing the CodeLLDB extension (`vadimcn.vscode-lldb`).

## Arc 1 — dependency loading (MSL) for resolve

- **2026-07-18 — Library MSL = official reference MSL 4.1.0, staged in `vendor/msl/` (gitignored).**
  Downloaded the `ModelicaStandardLibrary_v4.1.0` release — the version Rumoca is tested against.
  *Not* System Modeler's bundled copy: SM ships a Wolfram-specific `ModelicaServices` that references
  `WSMServices`, which Rumoca can't resolve. The standard `Modelica` package is identical in both, so
  this doesn't compromise the differential test. Source roots used: `Modelica 4.1.0`,
  `ModelicaServices 4.1.0`, `Complex.mo`.
- **2026-07-18 — Load dependencies via `rumoca-compile`'s `Session`, not the umbrella `Compiler`.**
  The `Compiler`'s source-driven planner only loads roots the model *names*, and does not follow
  `uses()`; loading `Modelica` alone left `ModelicaServices`/`Complex` unloaded → MSL internally
  unresolvable. The `Session` lets us load ALL configured roots unconditionally (as
  `SourceRootKind::DurableExternal`). Dropped the `rumoca` umbrella dep (pulled clap/minijinja/sim).
- **2026-07-18 — Persistent `Session` on the worker; extract only the user model's IR.**
  `session.resolved()` resolves the whole aggregate (user model + MSL): ~1.9s cold, ~0.3s incremental,
  but ~430MB if serialized whole. So we keep the Session alive (load MSL once), and per stage serialize
  only the user model's class via `ClassTree::get_class_by_qualified_name` (~4–13KB). Model name comes
  from parse; `session.qualify_model_name(uri, name)` handles a `within` clause.
- **2026-07-18 — Typecheck stage DEFERRED to Arc 2.** Whole-tree pre-instantiation
  `rumoca_phase_typecheck::typecheck(ResolvedTree)` fails on the full MSL (1454 MSL-internal errors,
  returns no tree). The clean, model-scoped typecheck is `typecheck_instanced`, which runs *after*
  instantiation via the reachable-closure pipeline (`compile_model_strict_reachable_with_recovery`) —
  Arc 2 machinery. Per CLAUDE.md ("stop and ask" on later-arc machinery), shipped Parse + Resolve;
  the Typecheck tab is disabled with an explanatory tooltip. **Doug's decision (2026-07-18): defer the
  typecheck stage to Arc 2**, where `typecheck_instanced` (post-instantiation) gives a proper
  model-scoped typed tree — keeping the curriculum build order. (Removed the `rumoca-phase-typecheck`
  direct dep until the stage lands.)

## Arc 1 — Claude bridge (question-driven help)

- **2026-07-19 — Help = question-answering, not a static lookup table.** The planned help feature
  (memory `arc1-dogfood-then-help`) was a field/concept lookup layer keyed by field-path. Superseded:
  the most valuable question in an IR observatory is *provenance/causation* ("where did this come
  from, which phase made it, why does it look like this"), which a static table answers poorly and a
  reasoning agent with the specimen + IR + Rumoca source + phase docs in context answers well. So help
  is reframed as **asking Claude about a concrete result** from inside the app. (Doug's reframing;
  Claude moved the mechanism off build-time hard-coding — see next.)
- **2026-07-19 — Runtime bridge, not build-time pre-instrumentation.** Doug's first sketch hard-coded
  the specimen path at build time so Claude could pre-instrument, dropping the file chooser. Rejected:
  hard-coding creates no channel from the running app to Claude, and pre-instrumentation is *guessing*
  what will be asked, whereas a runtime handoff carries the **exact** node clicked. Chosen: the app is
  a **thin emitter** — on "Ask Claude about this" it writes one JSON *focus file*
  (`<manifest>/.hrw-bridge/focus.json`, gitignored, repo-relative so it's stable across Claude Code
  sessions); Doug then asks in the Claude Code chat and Claude reads the file. No rebuild, any
  specimen, keeps the charter §4.4 chooser. No new dependencies (serde_json only). The fuller "answer
  rendered inside the app" mode (needs `egui_commonmark`) and an autonomous `Monitor`-watched mode are
  deferred, ratify-first.
- **2026-07-19 — Span-ascent for provenance.** Rumoca IR carries source provenance pervasively
  (`rumoca_core::Location` = byte offsets + `file_name`; `Span` = byte offsets + opaque `SourceId`),
  but a clicked leaf usually has none of its own. `bridge.rs` walks the serde tree *up* from the
  clicked node to the tightest enclosing `location`/`span`, then slices that byte range from source
  (expanded to whole lines). Fully generic — no Rumoca types — so the one-generic-tree rule (§4.4)
  holds. `Location` is preferred (self-contained file_name); `span` falls back to the specimen file.
- **2026-07-19 — Learnings accumulate in a per-specimen HRW lab notebook, Doug-authored.**
  `docs/specimen-notebook/<Specimen>.md` (template + README committed) records specimen↔Rumoca-feature findings
  — HRW's own record, kept distinct from the rumoca clone's `docs/compiler-phases` (Doug's canonical
  phase docs, *never* silently written by Claude). **Doug authors**; Claude drafts on request and
  challenges. Rationale: the goal is Doug learning Rumoca, and writing the synthesis is the learning —
  auto-populating would defeat the purpose. The bridge produces the conversations; keepers get
  promoted into the notebook by hand.
- **2026-07-19 — Bridge improvement 1: resolve the DefIds.** The opaque integers Resolve produces
  (`def_id`, `type_def_id`, `base_def_id`) are now resolved to their definitions. The worker owns the
  resolved tree, so it does the lookup (deterministic → app side, per the thin-emitter/thick-reasoner
  line): after extracting the model, it scans the IR for DefId-valued keys, resolves each via
  `ClassTree.def_map` + `get_class_by_qualified_name`, and ships a `DefId → DefInfo {name, kind,
  class_type, file_name, line}` map (`worker::DefInfo`) alongside the stage results. Two surfaces
  consume it: the tree annotates DefId leaves inline (`type_def_id: 27579 → model Modelica.…Inertia`),
  and the bridge focus carries the whole map as `def_resolutions` so Claude follows real pointers. No
  new dependency — `def_map` iteration reads `DefId`'s public `.0` field, so `rumoca-core` stays out
  of the direct deps. Component *own* def_ids may or may not resolve (depends on `def_map` membership);
  the high-value `type_def_id` class links are verified end-to-end (`resolves_def_ids_against_msl`).
- **2026-07-19 — Bridge improvement 2: cross-stage Parse↔Resolve diff.** A node focus now carries the
  *same* node before (Parse) and after (Resolve) name resolution, plus a scalar-delta `changes` list,
  so "what did Resolve do here?" is answered from data. Node correspondence is by **class-relative
  path**: `class_subtree` auto-detects each stage's user class (descend `classes.<model>` when the
  root wraps it — the parsed `StoredDefinition` — else the root already is the class — the resolve
  extract), so the same node lines up whether captured from either tab, without changing either tab.
  The app passes both `parse_value`/`resolve_value` in `Ask`; `bridge::build_cross_stage` + `diff`
  compute it. **Known limitation (dogfooding finding):** the raw diff mixes ~2 semantic changes
  (`def_id`, `type_def_id` null→id) with ~14 bookkeeping ones (parse records `file_name` as a basename
  and one `SourceId`; the session re-registers the document under its full URI, so `location.file_name`
  and `span.source` churn everywhere). Per thin-emitter/thick-reasoner, Claude categorizes these in its
  answers rather than the app filtering — a code-level filter/categorization is a candidate refinement.
- **2026-07-19 — Bridge improvement 3: DefId navigation ("go to definition").** A `def_id`/`type_def_id`
  that resolves to a class is now a doorway, not a dead-end label. Right-click → "↪ Go to <name>" sends
  `ToWorker::OpenDef(qualified_name)`; the worker extracts that class from the resolved tree
  (`get_class_by_qualified_name`) and returns its IR + its own `def_index` (so navigation recurses).
  The UI keeps a browser-style nav stack (← Back / ⌂ Specimen / breadcrumb) and renders the navigated
  class in the **same** generic tree (charter §4.4) — no new view widget. Capturing inside a navigated
  class writes a node focus scoped to it (model = class name, no cross-stage since library classes have
  no Parse stage here); no bridge changes were needed. Serves the "reach more context conveniently"
  goal (convenient context-identification × context-sensitive explanation).
- **2026-07-19 — 🐞 "Show this being set (debugger)" — one-click debug capture.** The debugger walk
  (watch a field get assigned in a Rumoca phase) was a headline feature but clumsy to invoke. The app
  can't drive VS Code's debugger, so per thin-emitter/thick-reasoner it does the *capture* and Claude
  does the *arming*: a context-menu item tags the focus with `request: "debug-where-set"` (the focus
  now carries a `request` field). Claude reads that, maps the field → the exact Rumoca assignment site
  (`docs/debug-set-sites.md`, keyed by function so line drift doesn't break it — re-located in the
  clone at arm-time), and rewrites the `preRunCommands` of the `.vscode/launch.json` "Debug HRW — break
  where Claude armed" config. User flow: right-click → 🐞 → "debug" → launch that config → select the
  specimen. The one irreducible step (launching the debug config) is VS Code's; everything up to it is
  automated. Tier-2 upgrade (a `Monitor` watcher that arms the instant 🐞 is clicked, no cue) is
  offered but not built.

## Arc 1 — repo/dependency reorganization

- **2026-07-19 — `docs/compiler-phases` moved into HRW; Rumoca switched to a pinned git dependency.**
  Doug's phase-explanation docs (11 phases + drill-downs) were the only fork-only content in his
  local Rumoca clone (`dougs-docs` branch = official `upstream/main` + 2 docs-only commits; `crates/`
  byte-identical to upstream). Verified, then: (1) moved `docs/compiler-phases/` into this repo next to
  `docs/specimen-notebook/` (source links de-linked to crate-relative inline-code refs, since HRW has no
  `crates/`); (2) switched `Cargo.toml` from path deps on `../rumoca` to **git deps on official
  `github.com/CogniPilot/rumoca` pinned to `rev = 8cdc7419`** — the exact commit HRW was built
  against. Rationale: a path dep tracks whatever the clone is checked out to (unpinned); a `rev` +
  committed `Cargo.lock` is immutable and reproducible — the real fix for "always build against the
  correct Rumoca version." Build + all tests pass against the fetched official crates. Consequence:
  Rumoca source now lives in `~/.cargo/git/checkouts/` (read-only, hash-named); the 🐞 debugger still
  works (basename breakpoints + default dev debug info); no editable clone unless kept aside for a
  future arc that instruments Rumoca. HRW no longer depends on Doug's fork or local clone.

## Arc 2 — advanced (with Arc-1 ritual items deferred)

- **2026-07-19 — Advanced Current Arc to Arc 2 (Instantiate → Flatten) with two Arc-1 close-out items
  deferred.** The Arc-1 help-system + reorg work is committed/pushed (commit `23f8ccc`). Two close-out
  ritual items are intentionally left open so arc progress isn't blocked while Doug thinks through the
  workflow: (1) **the differential test** — round-tripping `RotationalInertia.mo` through System
  Modeler vs Rumoca (ritual #1); (2) **the per-specimen lab notebook** (`docs/specimen-notebook/`, still just
  template + README). Doug's decision (2026-07-19): advance to Arc 2 now and **revisit round-tripping
  + notebooking after he has given the matter consideration** — their absence is deliberate, not an
  oversight. CLAUDE.md's Current Arc section updated to Arc 2 and carries this deferral note.

## Arc 2 prep — generic field-help panel + Rumoca-update process

- **2026-07-19 — Two-tier explanations: a generic (build-time) tier alongside the specific (bridge)
  tier.** Doug's dogfooding insight: waiting for Claude to explain *what a field is* (generic) is
  wasteful when only the *why did this one happen* (specific) needs runtime reasoning. So the RHS
  "About this field" panel shows, instantly on left-click, the field's own Rumoca `///` doc — 194
  fields extracted from the pinned `rumoca-ir-ast` into `src/field_help.json`, embedded via
  `include_str!` (`src/field_help.rs`). Keyed by field name (v1; type-path disambiguation deferred).
  A "Read: Phase N" button opens the matching `docs/compiler-phases` chapter in VS Code's Markdown
  **preview** (scoped `workbench.editorAssociations` in `.vscode/settings.json`). This resurrects the
  originally-superseded lookup layer, correctly scoped to the generic tier; the bridge + chat `explain`
  remain the specific tier.
- **2026-07-19 — Field-help regeneration is a committed one-command tool, not an ad-hoc script.**
  `cargo run --example gen_field_help` (`examples/gen_field_help.rs`) locates `rumoca-ir-ast`'s source
  via `cargo metadata` (robust to the cargo-cache hash/rev — no hard-coded path) and rewrites
  `src/field_help.json`. Verified byte-identical to the original ad-hoc extraction. The broader
  "what to do after a Rumoca pin bump" process lives in `docs/updating-rumoca.md`: compiler + tests
  drive code fixes, one command refreshes field help, `docs/compiler-phases` is Doug-only.
- **2026-07-19 — Rumoca version in Help/About is derived, not hand-maintained.** A `build.rs` reads
  `rumoca-compile`'s version + git commit from `Cargo.lock` (`cargo:rerun-if-changed=Cargo.lock`) and
  emits them as `HRW_RUMOCA_VERSION`/`HRW_RUMOCA_REV`; the About dialog shows them via `env!(...)`. So
  it always matches what was compiled in and can never drift — a pin bump refreshes it automatically
  on the next build (no manual step; the checklist just says "verify About shows the new rev").

## Arc 2 — increment 2 (instantiate + instanced-typecheck stages)

- **2026-07-19 — Instantiate/Typecheck tabs show real IR via direct phase calls; two new deps.** The
  high-level reachable pipeline exposes only `flat`/`dae`, not the intermediate `InstancedTree` or
  typed tree. So the worker calls the phase crates directly: `rumoca_phase_instantiate::instantiate_model(&resolved, model)`
  → the `InstanceOverlay` (Instantiate tab), then `rumoca_phase_typecheck::typecheck_instanced(&tree,
  &mut overlay, model)` enriches the *same* overlay in place (Typecheck tab). Added `rumoca-phase-instantiate`
  and `rumoca-phase-typecheck` as direct git deps (same pin) — **accepted dependencies** (charter
  "ask before adding"): required because the pipeline doesn't surface the intermediates and
  rumoca-compile doesn't re-export the phase functions.
- **2026-07-19 — HRW's pipeline order is Resolve → Instantiate → instanced-Typecheck → Flatten,
  diverging from Rumoca's nominal phase numbering (typecheck=3 before instantiate=4).** HRW cannot use
  the nominal phase-3 whole-tree typecheck (fails on the full MSL — the Arc-1 deferral). It uses
  `typecheck_instanced`, which types the instantiated overlay and therefore runs *after* instantiate.
  The tab is labeled "Typecheck (instanced)" with a tooltip; `docs/compiler-phases` phase numbers are
  left intact (they describe Rumoca's nominal phases, and are Doug's authoritative reference).
- **2026-07-19 — Per-stage "changed vs previous" green highlight + stage-file diff publishing.** Each
  compile writes every stage's full IR to `.hrw-bridge/stages/<name>.json` (`bridge::write_stages`),
  which the focus references so Claude diffs any pair on request. In-app, each stage's tree paints a
  leaf value green when it differs from the previous stage's value at the same path (`CHANGED_COLOR`,
  driven by `App::previous_stage_value` + `prev` threaded through `tree_ui`). **Standing expectation:
  every pipeline stage added in later arcs must be wired into BOTH mechanisms** (see the file-by-file
  checklist in Claude's memory `hrw-stage-diff-highlight-extend`).

## Arc 3 — Matching & BLT

- **2026-07-20 — Advanced to Arc 3 (charter §4.2.3): structural analysis (matching / BLT / tearing).**
  A **Structural** stage tab renders `build_structural_report(&CompilationResult.dae)` — max matching
  (equation↔unknown), BLT blocks (scalar vs coupled, with tearing). Added `rumoca-phase-structural`
  as a direct git dep (same pin) — **accepted** (Doug: "add any dependencies you need"); required
  because the rich `StructuralReport` isn't re-exported by rumoca-compile. The report types aren't
  `Serialize`, so `worker::{structural_to_json, block_to_json, tearing_to_json}` build the JSON. The
  stage is wired into the diff-highlight (previous = None; the report has no path-aligned prior) and
  stage-file publishing per the standing rule.
- **2026-07-20 — Custom `egui::Painter` canvas for the Arc-3 views, NOT `egui_graphs`.** Decision
  driven by Doug's criterion ("choose the egui route that most empowers you to implement the view
  enhancements I'll request during dogfooding, don't be limited by egui"). A graph library is an
  abstraction that caps what enhancements are expressible; a raw `Painter` canvas draws every pixel
  (matrices, spy-plots, highlights, block outlines, hover, click-to-capture) with no ceiling and plugs
  straight into the bridge (hit-test → capture). Incidence view + BLT spy-plot both built on one
  reusable canvas scaffold (pan/zoom/pointer→cell).
- **2026-07-20 — Finding: the Drivetrain is structurally singular (high-index).** `build_structural_report`
  reports 93/97 matched (unmatched are connector flows/potentials at the ideal gears). The *ideal*
  (rigid) gears impose position constraints → high index → not matchable without index reduction
  (Pantelides, Arc 4). Not a specimen defect; the arc's coupled-block study comes from the
  feedback-loop specimen (increment 4). RotationalInertia (a plain ODE) analyzes cleanly (12 scalar
  blocks, 0 coupled).
- **2026-07-20 — Increment 2: the first custom view is a BLT block spy-plot, NOT a raw incidence
  matrix.** Scouting the structural API found the raw incidence (`eq_unknowns` — each equation's set
  of referenced unknowns, the off-diagonal sparsity) is built by `incidence::build_incidence`, which
  is `pub(crate)`; `matching` and `equation_label` are private too. `build_solver_sparsity_triplets`
  is public but is RHS-only Jacobian sparsity in solver-column order with no names — it won't line up
  with the matching. So the only public, named, matching-consistent data is `StructuralReport.matching`
  + `.blocks`. Doug chose (over "reimplement incidence in HRW" and "make build_incidence pub upstream")
  to **build the BLT block spy-plot from the report now** — the arc's real payoff, honest and robust.
  `src/spyplot.rs` draws the diagonal blocks (scalar cells + coupled boxes with tearing) in BLT order;
  inter-block (lower-triangular) couplings are *not* drawn because they need the unexposed incidence,
  and reproducing it in HRW risks a subtly-wrong matrix the charter's phase-boundary rule forbids.
  Built on `src/canvas.rs`, a reusable pan/zoom canvas scaffold (world↔screen transform, drag-pan,
  scroll-zoom-about-pointer, fit-to-content) for every future custom-`Painter` view. Spy-plot blocks
  are clickable → capture `blocks[i]` into the bridge, so the visual emitter feeds the question
  channel. A `Spy-plot | Tree` toggle keeps the generic report tree available.
- **2026-07-20 — Increment 3: the coupled-block specimen `ProportionalLoop.mo`.** An *idealized*
  proportional servo inner loop: `error = reference - measurement`, `command = Kp*error`,
  `measurement = plantGain*command`. Every relation is algebraic — the servo's integrating dynamics
  are deliberately removed — so the feedback closes on itself with no state to break it. Self-contained
  (portable subset, no MSL; follows the `SingleInertia` style). Rumoca flattens it to 3 equations / 3
  unknowns forming **one coupled BLT block of size 3** (`coupled_block_count == 1`); tearing picks
  `command` as the single iteration variable (residual `f_x[0]`), then solves `error` and `measurement`
  causally. This is the first specimen whose spy-plot shows an **orange coupled box** (the whole 3x3)
  with a tearing report on hover — the object of study for the matching/BLT arc. Guarded by
  `worker::tests::proportional_loop_has_a_coupled_block` (and RotationalInertia's test now also asserts
  `coupled_block_count == 0`, so the scalar-vs-coupled distinction can't silently regress). The
  System Modeler differential round-trip stays deferred per the arc's standing note.
- **2026-07-20 — Per-specimen lab notebook activated: trace + narrative.** Doug un-deferred the
  `docs/specimen-notebook/` notebook, arriving (during design discussion) at a concrete shape: **specimen +
  durable compilation trace + Claude-written narrative**. Each `docs/specimen-notebook/<Model>/` holds `trace/`
  (the six stage IR files — parse…structural — + `manifest.json` stamping the Rumoca rev + an FNV-1a
  specimen hash) and `narrative.md` (the grounded story of that specimen's compilation, foregrounding
  the designed phenomenon, citing specific trace locations, linking to `docs/compiler-phases` + external
  math references). **Why trace-anchored:** the trace is ground truth, so every "interesting" claim in
  the narrative is checkable and a trace diff flags staleness — the guard against confident-but-wrong
  AI prose. **Why not just docs/compiler-phases:** those are Doug's *generic* phase theory; the notebook
  is Claude's *specimen-specific* synthesis (links back to them). `ProportionalLoop` is the pilot.
  - **Trace generator (`examples/gen_trace.rs`):** required a **bin→lib split** — added `src/lib.rs`
    exposing the modules + `worker::compile_specimen` (headless, reuses the exact worker path so traces
    are byte-identical to the app's). `main.rs` now `use hrw::app`. Accepted: cleaner architecture,
    unblocks headless tooling; no behavior change.
  - **Trace vs bridge stages:** the bridge already writes all stages to `.hrw-bridge/stages/` but those
    are transient + gitignored; the trace is the *durable, committed* snapshot. The narrative
    foregrounds the arc's boundary (flatten→structural) but the trace carries **all six** stages —
    restricting it would be arbitrary since the app computes them all anyway (Doug's point).
  - **UI:** a **"Read: specimen narrative"** button in the right panel (beside the generic-chapter
    button), shown only when `docs/specimen-notebook/<model>/narrative.md` exists — closes the dual-emitter loop
    (visual channel → durable narrative). `editorAssociations` now opens `docs/specimen-notebook/**/*.md` in
    Markdown preview too. Regeneration on pin bump is `docs/updating-rumoca.md` step 5.
- **2026-07-20 — Three spy-plot-diversity specimens: `MixedLoop`, `TwoLoops`, `NonlinearLoop`.** Added
  to fill gaps in what the BLT spy-plot had shown (previously only all-scalar or one all-consuming
  coupled box). Each self-contained (portable subset), with a trace + narrative and a worker test
  guarding its block structure: **MixedLoop** → `[scalar, coupled(3), scalar]` (a loop bracketed by
  scalar solves — makes BLT *ordering* visible; note `output` is a reserved Modelica keyword, so the
  sink variable is `result`); **TwoLoops** → two `coupled(2)` blocks in series (two orange boxes,
  sequenced by data dependency); **NonlinearLoop** → structurally *identical* to `ProportionalLoop`
  (one `coupled(3)`, tear `command`) because incidence is blind to nonlinearity — the difference is
  numerical (the torn residual is nonlinear → Newton), which makes it the bridge to the
  simulation/convergence-narrative idea (`docs/ideas.md` #1). Tests:
  `worker::tests::{mixed_loop_has_scalar_and_coupled_blocks, two_loops_has_two_coupled_blocks,
  nonlinear_loop_has_a_coupled_block}`.
- **2026-07-20 — Specimen purpose hints in the file + UI (docs/ideas.md #2).** Convention: a
  `// purpose: <one-line>` comment in each specimen states the compiler phenomenon it exercises,
  kept distinct from the Modelica description string (which stays a faithful model description).
  The app scans it at rescan (`app::read_purpose`, no compile — so hints show even for a specimen
  that fails to compile) and renders it as weak, truncated subtext (+ hover for the full line) under
  each filename in the LHS list, turning the list into an index of what each specimen teaches. All
  seven specimens carry one; convention recorded in CLAUDE.md's specimen rules. Adding the comment
  shifted source spans, so all traces were regenerated (only `structural.json` was unaffected — the
  analysis is span-free); the four narratives that quoted an FNV hash now reference `manifest.json`
  instead (robust to any future source tweak).
- **2026-07-20 — Advanced to Arc 4 (charter §4.2.4): index reduction (Pantelides / dummy derivatives).**
  Arc 3 (Matching & BLT) closed: observatory renders the structural phase (Structural stage + BLT
  spy-plot), traces captured (the 7-specimen notebook). Gates 1 (differential test) + 3 (debugger
  single-step) accepted as deferred/unconfirmed — Doug is separately weighing whether they stay gates
  (docs/ideas.md #4). **De-risk scout before advancing:** confirmed Rumoca is NOT blocked-on-upstream —
  `rumoca-phase-structural::dae_prepare` is a public module with dummy-derivative index reduction
  (`expand_compound_derivatives`, `promote_der_algebraics_to_states`, `eliminate_derivative_aliases`,
  `symbolic_time_derivative_for_expr`, constrained dummy-state reduction, direct state demotion). Arc-4
  increment plan (CLAUDE.md): scout dae_prepare + capture before/after on Drivetrain (already high-index,
  no new library needed) → wire the Index-reduction stage/view → build the portable-subset planar
  mechanics library (revolute joint, rigid link, fixed; no MSL MultiBody) → author the four-bar linkage
  specimen (index-3 → reduced).
- **2026-07-20 — Arc 4 step 1: Rumoca DOES index-reduce; funnel identified + wired.** Scout finding:
  `cr.dae` is the RAW (pre-reduction) DAE — that's why `build_structural_report` reports Drivetrain
  singular (97/97, 93 matched; the 4 unmatched are constraint forces `emf.p.v`, `shaft.flange_a.tau`,
  `load.flange_a.f`, `wall.flange.f`). `eliminate::eliminate_trivial` only does trivial-alias removal
  (97→39 eqs) and leaves the singularity. The **full** index reduction is rumoca-sim's internal
  `prepare_dae_for_structural_analysis` (`solve_lowering/structural_lowering.rs`, `pub(super)`), a 9-step
  funnel over the **public** `rumoca_phase_structural::dae_prepare::*` fns (demote_exact_alias →
  demote_direct_assigned → reduce_constrained_dummy → index_reduce_missing_state_derivatives →
  demote_no_assignable → eliminate_derivative_aliases → demote_no_retained → expand_compound_derivatives
  → substitute_standalone_state_derivatives). HRW **replicates that funnel** in
  `worker::index_reduce_for_structural_analysis(&mut Dae)` (rather than depend on rumoca-sim, whose entry
  is `pub(super)`) — legitimate since it's Rumoca's own public fns in Rumoca's own documented order, but
  it **couples to that order**: guarded by `worker::tests::drivetrain_index_reduces_from_singular_to_solvable`
  (before = singular Err, after funnel = Ok), which fails loudly if a pin bump reorders/renames the funnel.
  Verified: Drivetrain singular (97/97, 93 matched) → after funnel Ok (97 eq, 1 coupled block). Added
  `rumoca-ir-dae` as a direct dep (accepted) to name `rumoca_ir_dae::Dae` for the funnel signature.
- **2026-07-20 — Arc 4 step 2: Index-reduction observation wired into the observatory.** New
  `StageKind::IndexReduction` tab (after Structural), fed by `worker::index_reduction_stage` — runs the
  funnel on a clone of `cr.dae`, then `build_structural_report` on the reduced DAE. **Structural stays
  on the RAW DAE (the singular "before"); Index reduction shows the reduced "after"** — the two tabs are
  the Arc-4 contrast side by side. For Drivetrain: Structural = singular (no IR), Index reduction = OK
  (97 eq, 87 blocks incl. 1 coupled); for an index-1 model the two are identical (a `// note` says so).
  Followed the full new-stage checklist: worker field + `FromWorker::Compiled`; app `StageKind`/field/
  init/reset/`drain_worker`/`current_stage`/`stage_name`/tab/`last_successful_stage` (Index reduction is
  now the furthest clean stage) / `previous_stage_value` (diffs vs raw Structural) / `write_stages`
  (`index_reduction.json`); the **BLT spy-plot generalized** to both report stages (was Structural-only);
  `field_help::chapter_for_stage` → `phase6_dae_construction/index_reduction.md`; `gen_trace` STAGES +
  by_name (traces regenerated — Drivetrain now carries `index_reduction.json`); Drivetrain narrative +
  notebook README updated (the Arc-4 forward reference is now fulfilled). Guarded by
  `worker::tests::drivetrain_index_reduction_stage_recovers_singular`.
- **2026-07-20 — Arc 4 step 3: FINDING — Rumoca's Rust-path index reduction handles LINEAR high-index but
  not NONLINEAR holonomic constraints; four-bar linkage DEFERRED, Arc 4 reframed around Drivetrain.**
  Drafted the hand-built planar mechanics library (`lib/PlanarMechanics.mo`: Frame connector, Fixed,
  Revolute, FixedTranslation, Body — portable subset, no MSL MultiBody) and a pendulum to validate it.
  It flattens fine, but its structural report is singular AND does not index-reduce. Isolated the cause:
  the *barest* textbook Cartesian pendulum (5 eqs, point mass, `x²+y²=L²`, no library) is ALSO not reduced
  — so it is **not** a library-formulation bug but the **nonlinear holonomic constraint**. Rumoca's funnel
  (dummy-state demotion + `eliminate_trivial`) reduces *linear* constraints (Drivetrain's ideal gears →
  singular→solvable ✅) but not `x²+y²=L²` (leaves the tension `F` + constraint unmatched). The charter's
  four-bar linkage (§4.2.4) has nonlinear loop-closure, so it hits the same wall. **Doug's decision:
  reframe Arc 4 around `Drivetrain`** (linear high-index, already demonstrated in steps 1–2); document the
  nonlinear limitation as a finding (possible upstream contribution); **park** the planar library
  (kept + parse-guarded by `worker::tests::planar_mechanics_library_parses`) and defer the four-bar.
  Kept the funnel completion (`eliminate_trivial` + `apply_elimination_substitutions_to_dae`) from this
  investigation — it makes the reduction faithful to rumoca-sim's real sequence (Drivetrain still reduces).
  Honest caveat: proven the *public* reduction API doesn't handle it; the full private sim path
  (`remove_duplicate_continuous_equations` is `pub(super)`) or the CasADi target may differ — unconfirmed.
- **2026-07-20 — Arc 4 closed; advanced to Arc 5 (charter §4.2.5): initialization & IC planning.** Arc 4
  done (reframed): index reduction is observable on Drivetrain (Structural singular → Index reduction
  solvable); the nonlinear-constraint four-bar + planar library are parked/deferred (docs/ideas.md #5).
  Close-out gates 1 (differential test) + 3 (debugger single-step) accepted as deferred/unconfirmed (still
  under review, docs/ideas.md #4). **Arc-5 de-risk scout:** confirmed `rumoca-phase-structural::ic_plan` is
  public — `build_ic_plan(dae, n_x) -> Vec<IcBlock>` (ScalarDirect / ScalarNewton / TornBlock / CoupledLM)
  + `build_ic_relaxation_hint` for singular initial subsystems; the flat model carries `initial_equations`.
  Not blocked-on-upstream. Specimen: the RC/RL blow-up case (the 2025 bug; likely upstream-contribution
  source). Increment plan in CLAUDE.md: scout build_ic_plan on RC/RL → wire an Initialization stage/view →
  author the RC/RL specimen.
- **2026-07-20 — Arc 5 steps 1–2: Initialization / IC-planning stage wired.** Scout confirmed
  `rumoca-phase-structural::build_ic_plan(dae, n_states)` + `build_ic_relaxation_hint` are public and
  produce a rich plan for a simple RC circuit (21 blocks: 20 ScalarDirect + 1 ScalarNewton, plus a
  relaxation hint dropping the redundant ground-KCL equation and pinning `gnd.p.i`). New
  `StageKind::Initialization` tab (after Index reduction), fed by `worker::initialization_stage` →
  `ic_plan_to_json` (IcBlock carries `rumoca_core::Expression`, so build JSON like structural; solutions
  serialized via serde into the tree). Empty plan (n_eq ≤ n_states, a pure ODE) → an info note. Followed
  the full new-stage checklist (worker field/compile; app StageKind/field/init/reset/store/current_stage/
  stage_name/tab/last_successful_stage/previous_stage_value(None)/write_stages; field_help →
  phase7/ic_plan.md; gen_trace STAGES+by_name, traces regenerated). Specimen `RcCircuit.mo` (MSL
  electrical) + narrative added. The charter's RC/RL **blow-up (failure)** case is a deliberate later
  iteration — this establishes the IC-plan mechanism first. Guarded by
  `worker::tests::rc_circuit_has_an_ic_plan`.
- **2026-07-20 — Arc 5 (blow-up): `CapacitorLoop` — the "where it fails and why" specimen.** A capacitor
  directly across an ideal voltage source: `C.v` is a state yet algebraically pinned to `src.V`, so no
  consistent t=0 state exists (degenerate/ill-posed). The observatory flags it: **Structural = singular**
  (13/14, `gnd.p.i` unmatched), **Index reduction = STILL singular** (7/8) — the decisive contrast with
  Drivetrain (singular→reduced): index reduction rescues genuine high index, not ill-posedness. Guarded by
  `worker::tests::capacitor_loop_is_singular_and_irreducible`. **Finding + honest gap:** the failure
  surfaces at Structural/Index-reduction, and `build_ic_plan` still emits a (untrustworthy) plan. A *pure*
  user-initialization over-determination (conflicting `initial equation`s — the tested-then-removed
  `OverInitRc`) is NOT surfaced today because `build_ic_plan` ignores the user's initial equations →
  future enhancement `docs/ideas.md #6` (make the Initialization stage report init-system determinacy).
- **2026-07-20 — Idea #6 implemented: Initialization stage flags over-determined user init.** The
  Initialization stage now computes a `determinacy` block from the DAE — explicit initial conditions
  (`initialization.equations` + states with `fixed == Some(true)`) vs states — and flags **over-determined**
  init (surplus > 0) with a red note. Rumoca's `rumoca-phase-dae::balance` is the *continuous* balance
  (states+alg vs f_x), not init-specific, so it wouldn't catch this; computed the init count directly.
  **Under-determination intentionally NOT flagged**: a state with no explicit condition initializes from
  its `start` attribute (calibrated empirically — RcCircuit surplus −1 and SingleInertia −2 are well-posed;
  only OverInitRc's +1 is a real over-specification). Specimen `OverInitRc.mo` (RcCircuit + `C.v = 0` and
  `der(C.v) = 0`) restored + narrative; the two Arc-5 blow-ups now cover both kinds: CapacitorLoop
  (structural) and OverInitRc (init-determinacy). Guarded by
  `worker::tests::over_init_rc_is_flagged_over_determined` (+ RcCircuit asserts it is NOT mis-flagged).
- **2026-07-20 — Advanced to Arc 6 (charter §4.2.6): events & hybrid structure; specimen reframed to
  `BouncingBall`.** Arc 5 closed (initialization observable: RcCircuit IC plan + relaxation; CapacitorLoop
  structural blow-up + OverInitRc init-determinacy blow-up). **Arc-6 de-risk scout:** Rumoca's hybrid
  structure is all in **public** `rumoca-ir-dae` fields on `cr.dae` — `dae.discrete.{real_updates(f_z),
  valued_updates(f_m)}`, `dae.conditions.{equations(f_c), relations}`, `dae.events.{synthetic_root_conditions,
  scheduled_time_events}`. Not blocked-on-upstream; no new dep. **Specimen reframe (as Doug directed, à la
  Arc 4):** the charter's stick-slip-friction / joint-limit specimen needs the parked planar mechanics
  library, and Doug's suggested MSL `IdealDiode` rectifier **fails Rumoca's typecheck** (too demanding, like
  MSL MultiBody). So Arc 6 uses **`BouncingBall`** — the archetypal self-contained hybrid
  (`when h <= 0 then reinit(v, -e*pre(v))`), which compiles cleanly and produces 1 condition/relation
  (`h <= 0`) + 1 discrete update (the reinit). Increment plan (CLAUDE.md): wire an **Events** stage
  rendering the hybrid partitions → author + narrate BouncingBall. "Step-mode plotting" (running + plotting
  discontinuities) is a stretch bridging to Arc 7 (simulation core), not required for the compile-level
  event structure.
- **2026-07-20 — Arc 6 step 2: Events (hybrid structure) stage wired.** New `StageKind::Events` tab (after
  Initialization), fed by `worker::events_stage` → `events_to_json`, reading the DAE's public hybrid
  partitions directly (`dae.conditions.{equations,relations}`, `dae.discrete.{real_updates,valued_updates}`,
  `dae.events.{synthetic_root_conditions,scheduled_time_events}`) — expressions serialize, no new dep. A
  smooth model → an info note "no events". Full new-stage checklist (worker field/compile; app StageKind/
  field/init/reset/store/current_stage/stage_name/tab/last_successful_stage/previous_stage_value(None)/
  write_stages; field_help → phase6_dae_construction/dae_construction.md; gen_trace STAGES+by_name, traces
  regenerated → all specimens gain events.json). Specimen `BouncingBall.mo` + narrative: the archetypal
  hybrid (`when h<=0 then reinit(v,-e*pre(v))`) → 1 condition/relation (`h<=0`) + 1 discrete update (the
  reinit); first specimen with a non-empty Events tab. Guarded by
  `worker::tests::bouncing_ball_has_events_smooth_model_has_none`. "Step-mode plotting" (run + plot) is
  deferred to Arc 7 (simulation core).
- **2026-07-20 — Arc 6 closed; advanced to Arc 7 (charter §4.2.7): the simulation core.** Arc 6 done
  (compile-level hybrid structure observable via the Events tab: BouncingBall's `h <= 0` condition + reinit;
  smooth models "no events"). **Arc 7 crosses from static IR inspection to live execution** — the biggest
  inflection — covering the two remaining phases: **solve lowering** (phase 8, the gap Doug flagged) +
  **simulation** (phase 9). **Arc-7 de-risk scout:** Rumoca's sim is library-callable, not blocked-on-upstream
  — `rumoca-phase-solve::lower_dae_to_solve_model(&dae) -> SolveModel`, then
  `rumoca-sim::simulate_solve_model(&SolveModel, &SimOptions) -> SimResult` (Auto / RK45 / BDF-diffsol) or the
  stepwise `SimulationSession::{new, step(dt), time(), state()}` (ideal for the step-and-render loop). New
  deps to ratify (simulation + egui_plot are charter-pre-blessed §4.4/Decision 6; the specific crates are
  not yet): `rumoca-sim` (+ a solver feature: `solver-rk45` non-stiff / `solver-diffsol` BDF-stiff), likely
  `rumoca-phase-solve` + `rumoca-ir-solve`, and `egui_plot`. Increment plan (CLAUDE.md): confirm deps + scout
  run SingleInertia → trajectories → Solve-lowering observation → worker-thread sim runner + egui_plot pane
  (step-mode) → stiff bench-actuator specimen + BouncingBall discontinuity plot.
- **2026-07-20 — Arc 7 increment 1: HRW can RUN a simulation (deps added, proven).** Added `rumoca-sim`
  (default features `native-solvers` = both `solver-rk45` + `solver-diffsol`/BDF — Doug chose Auto mode) and
  `rumoca-phase-solve` (both pinned to `8cdc7419`). Path: `rumoca_phase_solve::lower_dae_to_solve_model(&dae)
  -> SolveModel` (solve lowering, phase 8) → `rumoca_sim::simulate_solve_model(&sm, &SimOptions)` →
  `SimResult { times: Vec<f64>, names: Vec<String>, data: Vec<Vec<f64>> (data[var][t]), n_states, ... }`.
  `SimOptions::default()` = t 0..1, rtol/atol 1e-6, solver Auto (diffsol BDF). Verified numerically:
  SingleInertia runs to t=2 with `w(t)=t` (`w(2) ≈ 2.0`) — guarded by
  `worker::tests::single_inertia_simulates_to_a_correct_trajectory`. **Cost accepted:** diffsol pulls
  linear-algebra crates, so build/binary are heavier now (first build +~45s). Next: a Solve-lowering
  observation (the SolveModel — closes phase 8) → worker-thread sim runner + egui_plot pane (step-mode).
- **2026-07-20 — Arc 7 #2: Solve-lowering stage (closes the phase-8 gap).** New `StageKind::SolveLowering`
  tab (after Events), fed by `worker::solve_lowering_stage` → `rumoca_phase_solve::lower_dae_to_solve_model(&cr.dae)`
  → `serde_json::to_value(&SolveModel)` (SolveModel derives Serialize, so the generic tree renders it — no
  new type dep). The SolveModel is the solvable form the simulator consumes (keys: problem, artifacts,
  initial_y, parameters, variable_meta, …). This instruments **phase 8 (solve lowering)**, the gap Doug
  flagged when auditing docs/compiler-phases. Full new-stage checklist (worker field/compile; app StageKind/
  field/init/reset/store/current_stage/stage_name/tab/last_successful_stage/previous_stage_value(None)/
  write_stages; field_help → phase8_solve_lowering/solve_lowering.md; gen_trace STAGES+by_name, all traces
  regenerated → +solve_lowering.json). Guarded by `worker::tests::single_inertia_lowers_to_a_solve_model`.
- **2026-07-20 — Arc 7 #3: worker-thread simulation runner + egui_plot pane.** A new **Simulation** tab
  (last, `▶`) with a Run button + stop-time slider; Run dispatches `ToWorker::Simulate { path, model, t_end }`
  to the worker, which compiles → `lower_dae_to_solve_model` → `simulate_solve_model` and returns
  `FromWorker::Simulated { SimData }` (plain `{ times, names, data[var][t], n_states }` — no Rumoca types
  cross into the UI). The pane plots each variable's trajectory with `egui_plot`. Runs on the worker thread
  (UI never blocks); Simulation is on-demand (not a compile stage), so it has an empty placeholder `Stage`
  for `current_stage` and is rendered specially (not a tree). **Dependency note:** used `egui_plot = "0.36"`
  — egui_plot's version numbers are **offset** from egui's (egui_plot 0.35 → egui 0.34; **0.36 → egui 0.35**),
  so "0.35" pulled a second egui version; 0.36 unifies on egui 0.35. Verified end to end:
  `worker_simulate_runs_bouncing_ball` (the hybrid model's events are handled by the solver — ball stays
  above the floor) + `single_inertia_simulates_to_a_correct_trajectory` (w(2) ≈ 2). Next: #4 (stiff
  bench-actuator specimen) + step-mode plotting for discontinuities.
- **2026-07-20 — Arc 7 #4: the stiff bench-actuator specimen (`BenchActuator`).** A DC motor
  (`ConstantVoltage → R → L → RotationalEMF`) spinning up an `Inertia` — the canonical stiff pairing
  (fast winding `L/R ≈ 1e-4 s` vs slow rotor `J = 0.05`, ~1000×). Full-pipeline round trip: raw Structural
  is **singular** (grounded-circuit reference redundancy, 47/48), but **index reduction resolves it** (unlike
  CapacitorLoop — it's a linear redundancy), solve lowering succeeds, and it **simulates** (Auto → BDF/diffsol
  copes with the stiffness where RK45 would crawl): `L.i` spikes toward `V/R = 12 A` then eases as back-EMF
  grows (~10.9 A @ 0.5 s), `load.w` ramps slowly (~11.4 rad/s). First specimen you *run*; guarded by
  `worker::tests::bench_actuator_simulates_stiff_spinup`. Note: the charter's Damper-to-Fixed friction made
  the **initializer** fail to converge (`initial variable projection plan did not converge`), so the specimen
  is the friction-free motor→inertia form. Step-mode plotting for discontinuities logged as `docs/ideas.md` #8.

- **Arc 7 UI: context-sensitive right-hand panel.** The RHS panel used to be unconditionally titled
  "About this field" with tree-item help + doc links — wrong on the Simulation tab (no tree, no field).
  Split into `App::right_panel` which dispatches on view: `right_panel_simulation` (a "Simulation" panel:
  model name, plot-control hints, a plan-ahead placeholder — *"capture a curve or time window to ask Claude
  about the run"* — the seat for the future plot-question view) when `nav.is_empty() && stage==Simulation`,
  else `right_panel_field_help` (the old generic field help). Both share `right_panel_read_links` (the
  "Read: <phase chapter>" + "Read: specimen narrative" buttons). Added a `Simulation → phase9_simulation/
  simulation.md` mapping to `field_help::chapter_for_stage`.

- **Arc 7 #4: step-mode / discontinuity plotting.** The simulator resamples onto a uniform time grid
  (no event times in `SimResult`), so a reinit at an event lands *between* two samples and a plain line
  interpolates a misleading diagonal across the jump. Fix: `worker::discontinuity_segments(&[f64])`
  splits a series into contiguous index ranges, breaking where `|Δ| > max(range·0.08, 6·median|Δ|)`
  (for BouncingBall's `v` the smooth step ~0.06 and the bounce jump ~8 differ ~40×, a clean gap); the
  plot draws one polyline per segment so egui never slopes a line through the discontinuity. GATED on
  `SimData.has_discontinuities` = "the DAE has a discrete update (`reinit` f_z or `when` assignment f_m)":
  without the gate a smooth-but-stiff transient (BenchActuator's current spike, 0→~11 in one grid step)
  would false-trigger. Chose the DISCRETE-UPDATE gate over "has any event" because BenchActuator carries
  a bare zero-crossing (`zero_crossing_conditions: 1`) yet no update — so its trajectories are continuous.
  Honest rendering = a break (gap) at the jump, not a fabricated vertical/step riser at an endpoint (we
  don't know the exact event time). Closes `docs/ideas.md` #8.

- **Arc 7 closed (2026-07-21) — the seven-arc curriculum is complete.** The observatory now instruments
  the whole Rumoca pipeline Parse → … → Solve lowering → Simulation (static IR through live execution).
  Close-out ritual: (2) panes render the IR ✓ (Solve lowering + Simulation tabs); (4) traces captured ✓
  (gen_trace includes solve_lowering); (1) differential test + (3) debugger single-step remain
  satisfiable-by-acceptance per Doug's standing reconsideration of those gates; (5) CLAUDE.md advanced.
  The charter has no Arc 8 — subsequent work is drawn from docs/ideas.md, the deferred items, or a new
  charter decision, chosen with Doug rather than assumed.

- **HRW moved INTO the Rumoca fork as a workspace member (2026-07-21).** Pass one (the seven-arc
  curriculum) hit the ceiling of Rumoca's *public API*, which exposes phase *results* (the IR) but not
  the algorithms' internal *process* (Pantelides iterating, matching's augmenting paths, BDF order/step
  control, Newton iterations) — exactly what deep learning requires. So pass two must **instrument
  Rumoca internals**, which means depending on a branch of Doug's fork. Given that, moved HRW itself
  into the fork (`github.com/dougdew64/rumoca`, branch `hrw`) as a top-level workspace member `hrw/`,
  swapping the 9 `rumoca-* = { git, rev = 8cdc7419 }` deps for `path = "../crates/rumoca-*"`. Rationale:
  pass-two features are intrinsically two-sided (a hook inside a phase + HRW's render of it), so a
  monorepo gives **atomic co-evolution** (one commit changes phase + consumer), path-dep iteration
  (`cargo run -p hrw`, no rev-bump), seamless debugger stepping, and one toolchain/profile
  (`hrw` inherits Rumoca's `optimized+debuginfo` dev profile — the charter's debugger tuning, now free).
  Charter-consistent: Decision 6 already blesses "path dependency on the workspace." Doug values
  learning over HRW's independent identity, and aims to **upstream the instrumentation (and possibly
  HRW) and become a Rumoca maintainer**. Mechanics: `hrw` branch cut from the pin `8cdc7419` (v0.9.20,
  the exact code HRW knew); `git subtree add --prefix=hrw` preserved HRW's full history under `hrw/`;
  MSL provisioned at `hrw/vendor/` (gitignored copy); `build.rs` now reads the commit from the
  workspace git HEAD (path deps carry no git rev). Disciplines: hooks are **additive, observation-only**
  (semantics-preserving → faithful to real Rumoca, clean rebases) and shaped to be **upstreamable**;
  keep HRW in `hrw/` and hooks separable so an upstream PR is a clean cherry-pick of Rumoca-only changes.
  Verified: `cargo build -p hrw` + `cargo test -p hrw` green (29 tests) in the workspace. "Updating
  Rumoca" is now **rebasing the `hrw` branch on upstream**, not a pin bump (see `docs/updating-rumoca.md`).

- **Pass two: re-implement Arcs 1–7 with internal Rumoca access, then the log view (2026-07-21).**
  Now that HRW is in-workspace, revisit each of the seven arcs to deliver *richer* stage views than the
  public-API-only pass one allowed, then build a log view as the payoff. Key mechanic: across a crate
  boundary a phase's `pub(crate)` internals aren't reachable, so "using non-public APIs" means
  **additively widening visibility / adding observation hooks in `../crates/rumoca-*`** — it *is* the
  instrumentation, held to the additive/observation-only/upstreamable discipline. Sequence Doug set:
  **(1) re-implement Arcs 1–7** (per arc: scout the crate → expose additively → render → re-wire into
  the per-stage systems + notebook), **(2) the log view** — compilation + simulation log with
  **timestamps** and far more phase/solver detail than was possible (per-phase timing was impossible
  when phases 5–9 come from one opaque `compile_model_strict_reachable_with_recovery` call). The log
  view is the deliberate *proof the migration was worthwhile*. Pass one is the baseline to surpass, not
  discard. Highest-confidence early unlocks: the **incidence-matrix view** (Arc 3 — deferred in pass one
  *because incidence was `pub(crate)`*) and the **real Pantelides/dummy-derivative process** (Arc 4 —
  pass one only replicated it via public `dae_prepare` and couldn't do nonlinear constraints). Remaining
  per-arc instrumentation opportunities captured in `docs/ideas.md` (#19–#22).

## Guided tours and backlog prioritization

- **2026-07-22 — Guided tours drive backlog prioritization.** The `docs/compiler-phases/` documents
  (written pre-HRW as standalone theory) are being re-envisioned as **guided tour scripts** —
  walkthroughs that leverage HRW + specimens to teach each phase interactively. The prioritization
  principle for the ideas backlog becomes: *build the feature that the next guided tour needs.* The
  workflow: design the tour → identify HRW gaps → build those features (from the backlog) → write
  the tour. Features must be general-purpose HRW enhancements, not tour-specific widgets. The
  backlog's prioritization table (top of `docs/ideas.md`) maps each item to the tour(s) that need
  it. Claude acts as a curriculum-aware product manager: designing tours, identifying prerequisite
  features, and sequencing work by learning value.

- **2026-07-22 — Algorithm trace instrumentation in Rumoca crates (matching + Tarjan).** Added
  `MatchingStep`, `MatchingFrame`, `maximum_matching_with_trace()` to `rumoca-phase-structural::matching`
  and `TarjanStep`, `TarjanFrame`, `tarjan_scc_with_trace()` to `rumoca-phase-structural::tarjan`. Both
  modules widened from `mod` to `pub mod`. The traces record every algorithmic decision (explore edge,
  find free variable, displace match, assign pair, visit node, back edge, SCC found) with a snapshot of
  the state at that moment. HRW replays these traces frame-by-frame in `matching_anim.rs` and
  `tarjan_anim.rs` (UI tabs "Matching ▶" and "BLT ▶" in the structural view). Design: the trace is
  computed **on-demand in HRW** from the parsed incidence data (no JSON bloat in the structural report
  or specimen traces), and the algorithm logic stays in Rumoca (no duplication). This is the first
  animated stepping (ideas backlog #9), proving the concept for future algorithms (Pantelides, tearing,
  Newton). The instrumentation follows the additive/observation-only/upstreamable discipline.

- **2026-07-24 — Simulate specimens in Wolfram System Modeler until Rumoca's simulator matures.**
  Rumoca's simulator (diffsol BDF + RK45) is not yet reliable enough for production use as a
  reference. Until it improves, develop a discipline of simulating each specimen in System Modeler
  as the ground-truth reference — use those results for learning, trajectory comparison, and
  validating Rumoca's output when it works. HRW's simulation tab and solver diagnostics (#29)
  remain in place for studying Rumoca's solver behavior, but System Modeler is the authoritative
  simulation tool for now.

- **Separate HRW VS Code extension for debugger bridge** (`hrw/vscode-extension/`). The `debug`
  chat shortcut now uses `vscode.debug.addBreakpoints()` via a file-watching bridge instead of
  rewriting `launch.json` `preRunCommands` — breakpoints are set on the running debug session
  without restart. A separate extension (not modifying the upstream Rumoca extension in
  `packages/vscode/`) avoids rebase conflicts, keeps HRW-specific features cleanly separated, and
  preserves the upstream contribution path. The extension watches `.hrw-bridge/breakpoint-request.json`
  for requests written by Claude during `debug`. Breakpoints **accumulate** per specimen and are
  cleared automatically when the specimen changes. The specimen list's context menu offers
  **Recompile** to re-run compilation and hit armed breakpoints (the worker calls
  `session.remove_document()` before `update_document()` to bypass the session's
  content-comparison cache).

- **2026-07-25 — Generic field help delivered as tooltips, not the RHS panel.** Tree node
  field help (doc-comment strings from `field_help.json`) now appears as hover tooltips on
  tree items — instant, zero-click, at the point of attention. The RHS panel previously
  displayed this same text on click, consuming an entire panel for a sentence of reference.
  Tooltips are the better delivery mechanism for this kind of "what is this?" help. With
  field help removed, the RHS panel had no remaining purpose and was removed entirely (below).
  Comprehensive tooltip coverage across other widgets is tracked as idea #33.

- **2026-07-25 — Right panel removed entirely; two-column layout.** With field help
  delivered as tooltips, the right panel had no remaining content — the "Read: phase
  chapter" and "Read: specimen narrative" buttons were its only other occupants, and
  their content is more naturally accessed in VS Code alongside HRW. Removed: the
  entire `right_panel` / `right_panel_field_help` / `right_panel_simulation` /
  `right_panel_read_links` rendering path, `show_right_panel` toggle, View menu
  checkbox, and `narrative_exists` field. The panel layout simplified from three
  columns (left + center + right) to two (left + center), giving the center panel
  more space. Net -341 lines across 4 files. The two-tier help model is now: fast
  tier = tooltips (field_help.json), specific tier = Claude bridge capture + "explain"
  chat shortcut.
- **2026-07-25 — Three UI modes: Tour / Specimen / Debug.** Replaced `show_left_panel: bool` with
  `UiMode` enum. Tour mode: 50/50 split, tour guide on left. Specimen mode: 50/50 split, specimen
  list (top third) + narrative (bottom two-thirds) on left. Debug mode: left panel hidden (VS Code
  alongside). Mode selector in View menu. Behaviour documented in `docs/architecture.md` § Panel layout and UI modes (design doc retired 2026-07-28).
- **2026-07-25 — Dependency added: `egui_commonmark 0.24`.** Renders markdown (tour content,
  specimen narratives) inside egui. No-default-features (image loading disabled — we embed no
  images). Used by both tour mode and specimen mode left panels.
- **2026-07-26 — Tour specimen changed: GearWithBrake → MotorWithBrake.** GearWithBrake's
  initialization fails (Rumoca limitation) and simulation produces all-constant trajectories — a
  spurious equilibrium from the failed IC solve. MotorWithBrake uses BenchActuator's proven EMF
  structure (which simulates dynamically despite the same IC limitation) plus a `when`/`elsewhen`
  speed-limit event. It exercises every compiler phase: index reduction (1 EMF demotion), events
  (2 conditions, 1 discrete update), and stiff dynamics (38/51 variables dynamic). GearWithBrake
  remains a valid specimen for studying index reduction with IdealGear; it is just no longer the
  tour specimen.
- **2026-07-26 — Index Reduction tab redesigned: Before/After split view.** The raw (singular) DAE's
  incidence and partial matching are now computed alongside the reduced system and embedded in a
  `"before"` sub-object in the stage JSON. The Index Reduction tab shows: (1) a status banner
  (Singular vs Index-1), (2) a Summary sub-tab (leftmost, full-width — the reduction funnel), (3) a
  Before/After split for the Incidence view, (4) Spy-plot, Matching, and BLT for the After system
  only (BLT/full-matching requires non-singularity), (5) Animate and Tree as full-width views.
  `matching::maximum_matching` widened from `pub(crate)` to `pub` in rumoca-phase-structural (additive,
  upstreamable). Summary-first tab pattern is a pilot for potential adoption on other phase tabs.
- **2026-07-27 — Live trace debugging repaired on Windows; five coordinated changes.** The Debug
  button's breakpoint never fired after the WSL2→Windows move. Root cause was not the bridge but
  the anchor itself: `LAST_FRAME_INDEX` was written by `live_trace_breakpoint` and read nowhere,
  so at the workspace's `[profile.dev] opt-level = 1` the store was dead-store-eliminated, the
  function became a bare `ret`, and the MSVC linker's `/OPT:ICF` folded it onto every other empty
  function in the binary (notably eframe's `App::raw_input_hook`). Breakpoints on the anchor
  therefore fired from eframe's render loop — reported, correctly, as "Paused on breakpoint" in an
  unrelated crate. `#[inline(never)]` does not prevent this: it protects the function, not the body.
  Fixes: (1) the anchor now has a body that survives optimization — a real reader
  (`last_frame_index`) plus `black_box`, guarded by `breakpoint_anchor_store_is_observable`;
  (2) `[profile.dev.package.rumoca-phase-structural] opt-level = 0`, which *lowers* opt-level for
  debuggability (opposite in purpose to the four speed overrides above it) and restores readable
  locals; (3) `WGPU_BACKEND=gl` in the launch configs — a D3D12 device does not survive the long
  pauses live trace depends on, and the loss surfaced as an `egui-wgpu` staging-buffer panic on the
  main thread with exit code 101; (4) a breakpoint pre-warm (`App::tick_prewarm`) that arms and
  removes the anchor once at startup, so the first Debug click does not pay for the cold line-table
  load — previously the first click of every session missed and the second worked; (5) all-threads
  stepping aliases (`ns`/`si`/`so`) committed to `.vscode/launch.json`, having previously lived in
  an untracked `~/.lldbinit`. Full write-up in `docs/architecture.md` § Live trace debugging on
  Windows; setup in `README.md`.
- **2026-07-27 — `ms-vscode.cpptools` / `cppvsdbg` kept as a secondary debug adapter.** Added while
  CodeLLDB was (wrongly) suspected of misreading PDB debug info. It reproduced the fault
  identically, which is what proved the problem lay in the binary rather than in either reader.
  Retained because it reads PDB natively and reports moved breakpoints honestly, where CodeLLDB
  silently kept a stale entry — a useful cross-check. CodeLLDB remains primary: it has the
  Rust-aware formatters and the thread run-mode control that all-threads stepping requires, so
  charter Decision 6 and the `CLAUDE.md` debug stack are unchanged.
- **2026-07-27 — Root `.vscode/` configs force-added.** `.gitignore:18` excludes `.vscode/`, so the
  launch/tasks/settings files that live trace depends on were untracked and would not have survived
  a clone. Tracked via `git add -f`, the same mechanism by which `hrw/.vscode/` is already tracked,
  rather than editing upstream's `.gitignore` — which keeps the upstream rebase workflow clean. Any
  new file under a `.vscode/` directory needs `git add -f`.
- **2026-07-27 — `hrw/README.md` added.** Setup guide for reproducing the environment on a fresh
  Windows machine: toolchain, the gitignored MSL vendor staging step, the gitignored VS Code
  extension build step, required launch settings, and a failure-signature table. Supersedes the
  setup checklist in `README.md` (the migration doc was retired 2026-07-28; its diagnosis lives in `docs/architecture.md`).
- **2026-07-27 — Bridge targets the anchor's body statement, not its signature.** Debuggers skip a
  function prologue, so a breakpoint requested on the `pub fn` line resolves one line lower. The
  bridge and the debugger therefore disagreed about the location, and a bridge-armed breakpoint sat
  alongside a hand-set one as a second entry in VS Code's Breakpoints list. `find_live_trace_line`
  now walks signature → opening brace → first non-blank, non-comment line, structurally rather than
  by a fixed offset, so it survives edits to the anchor (guarded by
  `find_live_trace_line_targets_first_body_statement`). Complementary change in the extension:
  `isDuplicate` now checks all of `vscode.debug.breakpoints` instead of only the ones it armed, so a
  hand-set breakpoint suppresses the bridge's — and because `handleRemove` only removes what the
  extension added, the user's breakpoint survives the end of the session.
- **2026-07-27 — Playback controls return when a live session finishes (`playback_applies`).**
  Play/Pause and the speed slider were gated on `!is_live`, and `live_rx` is never cleared once
  `start_live` sets it — so `is_live()` stays true for the animation's lifetime and the controls
  vanished permanently after any use of the Debug button. Since the three-tier design (snapshot →
  replay → live trace) exists so the tiers reinforce each other, losing replay as the price of live
  trace was backwards. Playback is now suppressed only *while* a session runs
  (`playback_applies(is_live, live_finished)`), which had to be applied both to the control row in
  `lib.rs` and to the `playing && !is_live()` advance guards in all three animations — changing only
  the former would have rendered a Play button that did nothing. The "Live (done)" badge stays, since
  it is still true and worth knowing.
- **2026-07-27 — Animation controls survive the empty-frames state; `live_done` normalized to
  `true` for recorded animations.** Two loose ends from the playback fix. (1) All three animations
  early-returned when `frames` was empty, *before* rendering the control row — so while a live
  session sat at the startup gate waiting for the first Continue, the entire row vanished, Reset
  included, leaving no way to back out. The controls now render first and the empty case returns
  after them; `frame_label` shows "No frames yet" rather than "Frame 1/0". Everything downstream was
  already guarded by `if let Some(frame) = self.current_frame()`, so no other code had to change.
  (2) `MatchingAnimation`/`TarjanAnimation` initialized recorded animations with `live_done: false`
  while `ReductionAnimation` used `true`. `true` is correct — for a recorded animation the honest
  answer to "is a live session still running?" is no — and `live_debug_lifecycle` relies on it as a
  breakpoint-cleanup safety net, releasing an armed breakpoint when no live session is coming. With
  `false` that net was inert for two of the three views, so a stray armed breakpoint could leak.
  **Corrected 2026-08-20 — everything after the first dash is now false, and the guard it
  produced never worked.** The safety net was deleted on 2026-08-08 (`docs/ideas.md` #74) and
  `live_debug_lifecycle` with it; and measured that day, the two per-view tests this entry
  motivated **pass with `live_done` flipped back to `false`**, because `live_state` answers from
  `is_live()` before reading the flag. `true` remains correct on the honesty argument alone. See
  the 2026-08-20 entry at the end of this file.
- **2026-07-27 — UI rule: controls are enabled/disabled, never shown/hidden (`LiveState`).** Doug:
  "Buttons should not be disappearing. Instead, buttons should be disabled (or enabled as
  appropriate)." A control that vanishes gives no clue the action exists or why it is unavailable,
  and the row reflows under the pointer as it goes. The Debug button and the whole playback row now
  render unconditionally, with `add_enabled` and `on_disabled_hover_text` explaining the state.
  Driven by a new `LiveState` enum (`Idle` / `Arming` / `Running` / `Finished`) replacing the
  `is_live` + `live_finished` boolean pair, which could not express two of the four states: `Arming`
  (the breakpoint handshake takes several frames during which the view still holds the *recorded*
  animation, so `is_live()` is false and controls stayed enabled right after the click) and the
  distinction that makes `Finished` re-enable everything (`live_rx` is never cleared, so `is_live()`
  stays true for the animation's lifetime). `arming` cannot be derived inside an animation — it comes
  from `App::is_arming`, which checks whether `pending_live_debug` names that view's algorithm.
  Starting a session now also clears any timed playback, so it cannot resume when the session ends.
- **2026-07-27 — Debug button moved onto the animation control row.** Layout is now
  `[Play/Pause] [Reset] [Back] [Step] | Frame n/m | Speed | [Debug]  <badge>` — playback, then the
  frame/speed group, then a divider, then the live debug controls, with the status badge moved from
  the head of the row to the tail. The Debug button is rendered by `animation_controls` rather than
  by the caller so the row stays together, but it cannot arm a session itself (that needs the
  bridge, the model name, and `pending_live_debug`), so it returns its click and `app.rs` acts on
  it. `live_debug_lifecycle` accordingly split into `live_debug_poll` (handshake only, renders
  nothing) and `start_live_debug` (invoked on the click), plus `has_live_debug_data` for the
  enablement test. The `ui()` of all three animations and `animation_controls` are `#[must_use] ->
  bool` so a dropped click is a compile error. Known consequence: when a view has no data at all,
  there is no control row, so the Debug button is absent rather than present-and-disabled — accepted
  because the entire animation UI is absent in that state, not just one control.
- **2026-07-27 — Stage tab renamed "Typecheck (instanced)" → "Typecheck".** The parenthetical made
  the tab the widest in the bar for a distinction almost no reading of the tab needs. The nuance it
  carried is unchanged and still one hover away: the tooltip continues to explain that this is the
  model-scoped instanced typecheck, running *after* Instantiate rather than in Rumoca's nominal
  phase-3 slot. Amends the label choice in the 2026-07-19 pipeline-order entry above; the ordering
  decision itself is unchanged.
- **2026-07-27 — Compiled-model name removed from the stage tab row.** The row was short on
  horizontal space and the same identity is already visible in the specimen list and the tree
  breadcrumb, so the label and its leading separator are gone. **`self.model` itself is unchanged
  and must stay** — it is compilation state that the label happened to display, not display state:
  it supplies `model` in the Claude bridge's `focus.json`, the specimen key for
  `arm_live_trace_breakpoint`, the gate for capture actions, the specimen-notebook narrative lookup,
  and the tree root label/breadcrumb. Removing it would silently degrade the bridge. A comment at
  the former label site records this.
- **2026-07-27 — Index-reduction animation opens on a `Start` frame.** The replay began on the first
  `BeginState` ("Round 0: searching for a constraint to differentiate for state emf.phi"), which
  announces an *intention* and so read as though reduction had already happened on opening the pane
  — and no frame anywhere showed the unreduced system, which is precisely what an animation about
  what reduction *changed* has to establish. `IndexReductionStep::Start { states, equations }` plus
  `emit_index_reduction_start` (crate commit 09634b15) record it; HRW emits it at both trace sites
  (recorded, in `worker.rs`; live, in `reduction_anim.rs` so the first Continue after the startup
  gate lands on it) and renders it as "Starting point: N states, M equations — nothing reduced yet"
  with a states table laid out like the "Demoted states" table so before/after read as a pair.
  Emission is an explicit call rather than something the traced passes do for themselves: the
  pipeline runs two traced passes back to back and only their combined output is one animation, so
  self-emission would put a second start mid-replay. The snapshot is the DAE *as tracing begins*,
  not the raw DAE — `demote_exact_alias_component_states` and `demote_direct_assigned_states` run
  untraced beforehand — so it is labelled "starting point" rather than "original system".
- **2026-07-27 — Tracked-identifier matching excludes prose fields; Modelica text shares one visual
  language.** Two fixes in the same family as the lexer work. (1) `tree.rs` matched the tracked
  identifier against every `Value::String` in the IR, including `description` — so `Real h "height
  of h"` highlighted the description and expanded the path to it when tracking `h`, claiming a use
  where the variable is only talked about. Fixed by field, not by content: `PROSE_FIELDS`
  (`description`, `comment`, `file_name`) are excluded. Lexing would be the wrong tool here — those
  strings are not Modelica, so tokenizing them would be a category error; what matters is which
  field the string came from. The list is deliberately short because listing a field wrongly hides
  real matches, the worse failure. (2) The equation sheet rendered equations as plain monospace and
  tested `eq.text.contains(tracked)` — a raw substring match that shaded whole equations containing
  `height` when tracking `h`. Equations are `expr_format` output and therefore Modelica-shaped, so
  they now route through `source_view::modelica_job`, sharing the source view's syntax colouring,
  with the tracked identifier highlighted per token rather than by tinting the row. Canvas-painted
  axis labels (incidence rows, Tarjan nodes) still render unstyled — per-token colour there means
  measuring and placing runs by hand, which is a larger change.
- **2026-07-27 — Colour rule: foreground carries syntax, background carries relationship.** Applying
  syntax highlighting to the Flatten source map exposed a channel conflict rather than an oversight:
  its equation column used *foreground* colour (`cat.color()`) to mark equations linked to the
  selected source line, so syntax colouring would have put "this is a keyword" and "this is
  selected" on the same channel, with the selection cue losing. Settled it as a rule instead of a
  workaround — relationship cues (selected, line-linked, tracked) move to background; foreground
  means syntax everywhere. The source-lines column already worked this way, so the linked cue now
  reads identically on both sides of the view, and the category is still carried by the group header
  above each block. `modelica_job` became the `ModelicaText` builder in the same change: it was
  about to reach six positional parameters including two adjacent colours, exactly the transposable
  signature logged as tech debt for `animation_controls` earlier the same day. Line-number gutters
  go through `append_plain` so they are never coloured as if they were code.
- **2026-07-27 — Highlight tints were premultiplied wrongly; and a relationship cue must actually
  vary.** Two corrections found by testing the source map. (1) `TRACKED_FILL`,
  `TRACKED_FILL_MEDIUM`, and `SOURCE_MAP_LINK` used `Color32::from_rgba_premultiplied` with
  full-strength RGB and a low alpha. Premultiplied form requires every channel to be **≤ alpha**, so
  these rendered as near-opaque additive washes rather than the faint tints their alphas implied.
  Harmless while the text underneath was uncoloured; the moment syntax colouring landed the wash
  buried it and no syntax colour was distinguishable. Fixed with a `const fn tint()` doing the
  premultiplication (`from_rgba_unmultiplied` is not `const` in this egui version). This makes every
  tracked highlight across the app genuinely translucent — the alphas now mean what they say.
  (2) The source map's flat-equations column carried a "linked to the selected line" cue — first as
  `cat.color()` foreground, then, in the Option A change, as a background. It never conveyed
  anything: that list is already *filtered* to the selected line's equations, so the cue was true of
  every visible row and false of none. Removed. The filter and the "N equations from line X" header
  are the signal. The source-lines column keeps its highlight because it is *unfiltered*, so there
  its cue genuinely picks out a subset. Sharpens the colour rule: background carries relationship,
  **and a relationship cue is only worth a channel when it varies across what is on screen**.
- **2026-07-27 — Trackability by ground truth; "Reveal identifiers"; declaring-class lookup.** Three
  changes to make "where did this come from?" work from any stage. (1) `trackable_name` first
  decided *syntactically* — any string shaped like a dotted identifier — which in a real Flatten IR
  marked `causality: "None"`, `op: "Add"`, and `quantity: "Angle"` as trackable and offered to track
  them. Roughly half the marks were meaningless, and when everything is marked nothing is: that
  over-marking *was* the discoverability problem Doug reported. Trackability now asks the model —
  the set of variable names from `EquationSheet.variables`, which includes library-origin variables
  that `IdentifierIndex` omits. No compiled model means nothing is offered; a wrong offer is worse
  than none. (2) A "Reveal identifiers" checkbox expands every path leading to a variable. This
  needed `CollapsingHeader::open(Some(true))`, not `default_open`, which applies only the first time
  a header is shown and is ignored once egui has stored its state — so the checkbox initially did
  nothing. The two reasons to expand are kept distinct in `Expansion`: the reveal toggle *forces*
  (an explicit mode, untick to regain control), tracking only *suggests* (it persists, so you must
  still be able to collapse). (3) `build_declaring_classes` resolves a flat name's first path
  segment against the model's components to the class that declares it, so `src.V` reports
  "in `Modelica.Electrical.Analog.Sources.ConstantVoltage`" with a Go-to-definition button reusing
  the existing nav stack, instead of the previous dead end. Only the first segment resolves —
  deeper names give the containing component's type — so the wording is "in", never "declared in".
- **2026-07-27 — Glyphs are limited to ones this codebase already renders.** The tracking bar's
  clear button used `\u{2715}` (✕ MULTIPLICATION X), which none of egui's bundled fonts covers, so
  it drew as a tofu box. HRW already makes every bundled font a fallback for both families, but
  that only helps when *some* bundled font has the glyph. Changed to `\u{00d7}` (×), which is
  Latin-1 and present in every text font including the monospace one. The "Track" menu item added
  the same day used `\u{25ce}`, chosen without checking — also replaced, with `\u{1f3af}` (🎯),
  already rendered by the Tarjan view, and deliberately not a magnifier since 🔎 Capture sits
  directly above it in the same menu. **Rule: pick glyphs already used elsewhere in `hrw/src`;**
  anything else is a silent tofu risk that only surfaces in manual testing.
- **2026-07-27 — Capture and tracking are one concept: context assembly; the "Tracking" bar becomes
  a Context Bar.** Doug, on testing Phase 4: the difference between captured and tracked has no
  better answer than *point versus thread* — capture is one node with its provenance, tracking is
  one identifier across every stage. Both exist only to assemble context for questions to Claude.
  The UI treated them asymmetrically for no reason: capture is persistent state shown transiently
  (a status line), tracking is persistent state shown permanently but **never emitted**. So the one
  thing actually in Claude's context was invisible, and the visible one was not context at all.
  The Context Bar replaces the Tracking bar and is governed by one rule — **it renders what will be
  emitted, nothing more and nothing less** — which makes it honest by construction and means it
  cannot exist until tracking emits. Compound capture and Context Bar are therefore one piece of
  work, and that work is now Phase 5. Design in `docs/context-assembly.md` (renamed from
  `tracking-as-capture.md`).
- **2026-07-27 — The tracking bar carries context and the controls that change it; navigation moves
  out.** Testing Phase 4 raised the question of whether the bar's "Go to definition" button belongs
  in the Context Bar that will replace it. It does not: the bar's job is to state what Claude will
  receive, and navigation changes nothing about that. The `[x]` clear buttons *do* belong, because
  they mutate what gets emitted. But deleting the button outright would have made the action
  unreachable when tracking was started from the equation sheet or source view, where there is no
  tree row to right-click. Resolution: **the fact stays, the chrome goes** — the declaring class is
  rendered as a link rather than as text plus a button, so the bar reads as context and one of its
  facts happens to be navigable. Separately, `nav_target` now resolves a variable name to its
  declaring class, not just DefId fields, so "↪ Go to …" appears in the tree row menu for
  identifiers too — navigation lives with the other actions, and the same menu item means the same
  thing whether the class was found through a DefId or through the variable.
- **2026-07-28 — Phase 4 complete; canvas views deferred to a new Phase 7.** Reverse identifier
  tracking is done for the widget-based views: one `set_tracked_identifier` entry point, scroll-to-
  line on change, following from the equation sheet and from the IR tree's row menu (the tree being
  on every stage tab, which makes the gesture ambient), trackability decided by the model rather
  than by string shape, the declaring-class lookup, and the rule that tracking never answers with
  silence. The canvas-painted views — incidence and spy-plot row/column labels, Tarjan nodes,
  reduction rows — are **deliberately postponed**. Doug's reasoning: wiring them now risks "a code
  mess ... that we would have to clean up later", because Phase 5 turns every tracking entry point
  into an *emission* point, and Phase 6 may change what a label even is. Phase 7 pairs that work
  with idea #38 (syntax highlighting for canvas labels) since both require labels to stop being a
  single `painter.text` call and become laid-out, measured, hit-testable runs — one code region, so
  one phase. **Phase 4's more valuable outcome was diagnostic**: it exposed that capture and
  tracking are one concept wearing two vocabularies, that the UI showed emitted context transiently
  and un-emitted context permanently, and that "where did this come from?" is not always a source
  line. Phases 5 and 6 exist because of what Phase 4 turned up.
- **2026-07-28 — Heuristic name-matching removed; the tracking plan's principle is now honoured.**
  `docs/cross-stage-tracking-plan.md` opens with *"No heuristic name-matching. All mappings use
  Rumoca's typed provenance"* — and `matches_tracked`, used by every stage view to decide
  highlighting, was a whole-word **substring search**. Digging in showed why: the structural report
  Rumoca emits carries *names only* (`"unknown": "src.n.i"`), no `def_id`, so the views genuinely
  had only strings. But the heuristic was never "using names" — flat names are canonical and name
  exactly one variable. It was **fuzzy search over them**, and `matches_tracked` conflated two
  different questions. Identity ("is this unknown the tracked variable?") is now `same_variable`:
  exact equality modulo one `der(...)`, which is all the fuzziness ever bought. Membership ("does
  this equation mention it?") is answered **structurally** where the data exists —
  `tarjan_anim::equation_mentions` reads the incidence matrix's `rows[eq]`, which the structural
  phase already computed, instead of substring-searching pretty-printed equation text. Where a
  caller holds only text, `source_view::mentions_identifier` asks the **lexer**: `height` is one
  token and not a mention of `h`, and identifiers inside string literals and comments are excluded.
  `matches_tracked` and its word-boundary scanner are deleted — the heuristic is gone rather than
  contained. Also consolidated three copies of `der(...)`-stripping into
  `identifier_index::strip_der`.
- **2026-07-25 (recorded 2026-07-28) — Identifier tracking is an HRW interaction, not a VS Code
  extension one.** Carried forward from the retired `cross-stage-tracking-plan.md`, where it was a
  design decision with no DECISIONS entry. A VS Code-extension path for selecting and highlighting
  identifiers was evaluated and rejected: context selection belongs where the IR is rendered, and
  the extension's job is narrower — arming breakpoints on request, which it still does. Keeping the
  interaction in HRW is also what lets the source view, the stage views, and the bridge share one
  notion of what is being followed.
- **2026-07-28 — Four completed-plan documents retired.** `end-to-end-tour-plan.md` (initiative
  complete), `ui-modes-design.md` (three-mode UI shipped; the *behaviour* is documented in
  `architecture.md` § Panel layout and UI modes, and the decisions already have entries here),
  `windows-migration.md` (migration complete; the durable diagnosis lives in `architecture.md`
  § Live trace debugging on Windows and the setup in `README.md`), and
  `cross-stage-tracking-plan.md` (superseded by `source-tooling-plan.md`). Durable content was
  folded out first, not discarded: the **no-heuristic-name-matching principle** and the **inventory
  of provenance Rumoca preserves** moved into `source-tooling-plan.md`, and the HRW-not-extension
  decision is recorded above. **Rationale for deleting rather than archiving:** git holds every
  deleted file, so nothing is lost — but nobody greps deleted files, so stale plans in `docs/` cost
  attention on every read and risk being mistaken for current intent. `DECISIONS.md` already *is*
  the project's history; a second archive would compete with it and be read by no one.
- **2026-07-28 — A mention is the whole dotted path, not a matching leaf; and instrumented Rumoca
  crates must stay clippy-clean.** Two corrections found by testing the Context Bar.
  (1) The first real `explain` on `__pre__.overSpeed` emitted **four mentions in Parse and Resolve**
  — stages where that variable does not exist. `source_view::identifier_is` accepted a bare
  `overSpeed` because the tracked name ends with `.overSpeed`, and `mentions_identifier` used it
  per-token. Membership now reconstructs the dotted path around each identifier token
  (`dotted_path_ending_at`) and compares the **whole path** with `same_variable`, so `a.phi` is not
  a mention of `b.phi`. `identifier_is` survives, documented as deliberately leaf-tolerant and
  restricted to *highlighting a token inside text already identified as relevant* — never to decide
  whether text mentions a variable. **The governing rule (Doug):** correctness in the Context Bar
  and emitted context outranks reach — the reasoner can relate `overSpeed` to `__pre__.overSpeed`
  from the names, but it cannot recover from a false count. One shared implementation of the path
  walk now lives in `source_view`; `identifier_index::clickable_spans` calls it.
  (2) Checking this with clippy showed the **instrumentation had introduced six clippy errors** into
  `rumoca-phase-structural`, which is clippy-clean at the fork point (verified against `8cdc7419` in
  a scratch worktree). Rumoca denies these via `[workspace.lints]`, so an upstream PR would have
  failed CI — a direct violation of the *upstreamable* half of the instrumentation discipline. All
  six are fixed in the algorithm crates, not silenced: `IndexReductionStep::Differentiated` boxes
  its two `Expression`s (they made every frame in a trace pay 360 bytes), the traced
  missing-derivative pass takes `demoted_so_far: &[String]` (it reads the accumulator; only its
  demoting sibling extends it), the per-state candidate filter is extracted as
  `differentiable_candidate_equations`, Tarjan's SCC pop is extracted as `pop_scc`, and the traced
  augmenting path uses `continue` guards. **Standing rule: run `cargo clippy -p <rumoca-crate>`
  after touching an instrumented Rumoca crate** — `cargo test` passes right through these.
- **2026-07-28 — The lexer scans characters, not bytes, in its catch-all arm.** Clicking `overSpeed`
  in MotorWithBrake's source crashed HRW instantly. `modelica_lex::tokenize` matches ASCII in every
  arm, so any non-ASCII character fell to the catch-all, which advanced **one byte** — splitting a
  3-byte em dash into three tokens with boundaries inside the character. `source[tok.start..tok.end]`
  then panicked. The trigger was not the specimen: following an identifier lexes every code-bearing
  string in every stage's IR, and Rumoca's structural note reads *"…before it can be solved — see the
  Index Reduction tab."* **The lexer is the right place to fix it, not the slicing callers** — a
  defensive slice at each call site would hide the next such bug, while the guarantee "token
  boundaries fall between characters" is checkable once and relied on everywhere. It is now stated in
  the module docs alongside the tiling guarantee and asserted inside `assert_tiles`, so every
  existing corpus test enforces it too. **Why the tests missed it:** they lex Modelica, and Modelica
  is ASCII — `non_ascii_inside_comments_and_strings_is_safe` put the accents inside comments and
  strings, where scanning is delimiter-driven and never reaches the catch-all. Prose written by the
  *compiler* is the text that carries an em dash, and it only reaches the lexer because Phase 5's
  following searches IR strings. New tests cover bare non-ASCII directly and cover the whole
  click path on real IR (`following_an_identifier_walks_every_stage_without_panicking`).
- **2026-07-28 — HRW writes a crash and diagnostic log, designed for Claude.** Doug, after the
  em-dash crash: *"you have done an amazing job of troubleshooting problems. But, that might not
  always be possible… we have skipped a step in creating HRW."* The gap is not "we lack a log" but
  **when HRW dies, the evidence dies with it** — it is a windowed app, so a panic's stderr usually
  goes nowhere, and the crash was diagnosed only because that particular path happened to be
  re-creatable headlessly. A crash in the paint path or one depending on GPU state would have left
  nothing. Two design choices are worth recording because both invert the obvious one:
  (1) **the backtrace is the less useful half.** Location says where the process died; it rarely
  says why the app was there, and *that* is what costs hours to reconstruct. So the centrepiece is
  `App::diagnostic_snapshot` — specimen, model, stage tab, detail view, nav stack, the assembled
  noun, live-trace arming, which animation at which frame, which stage IRs exist. The field list is
  the 2026-07-28 debugging session's findings turned into code, not a guess.
  (2) **an action ring buffer, because the cause is usually the action before last.** State alone is
  a still photograph; the buffer is a reproduction script. Recorded at four choke points, not at
  every UI site.
  Two files: `crash-<utc>.json` from the panic hook, and `session.json` rewritten per user action so
  that deaths running *no* hook (stack overflow, driver `SIGSEGV`, hard kill) still leave something.
  `Help ▸ Write diagnostic snapshot` covers problems that never kill the app — Doug asked for
  "crashes *and other problems*". Written for Claude, so nothing is summarised
  away — same rule as [the emitter principle above]. `build.rs` gained `HRW_GIT_DIRTY`: without it
  the stamped rev is actively misleading mid-session, naming a commit whose code is not what ran.
  Date formatting is hand-rolled (Hinnant's `civil_from_days`) rather than taking a date
  dependency for two format strings. `examples/crash_probe.rs` verifies the panic path, which
  **cannot** be a unit test — the harness installs its own hook and catches the unwind.
- **2026-07-28 — The capture carries the IR *around* an address, what was on screen, and where the
  phase code lives.** Doug: *"Design the context captures in a way which will best enable you to
  answer my 'Explain' questions. You are the consumer of context, not me."* Five changes, each
  measured against what the first two real `explain` answers cost to produce rather than guessed at:
  (1) **Mentions carry a neighbourhood.** An address alone makes the reader open the stage file *and*
  already know what to look for. Following `__pre__.overSpeed` gave the path
  `discrete_updates.valued_updates_f_m[0].rhs.If.else_branch.VarRef.name.name`, and the decisive fact
  — `generated: true` on the object above the leaf, meaning the variable is *manufactured by the
  Events phase* — took four reads of `events.json` to find. `enclosing_context` now spends a byte
  budget **greedily upward**, returning the largest ancestor that fits, so a small leaf brings its
  whole equation and a leaf in a 1014-entry map brings just its parent. No per-case rule needed.
  (2) **A sibling *window centred on the hit*, not the first N.** The other decisive finding —
  Solve lowering makes a `__pre__` companion for everything the event logic samples — came only from
  keys adjacent to the hit. The first 40 keys of that map would have said nothing. Position is an
  exact fact, so this stays inside the emit-facts-not-interpretation rule. Verified against real IR:
  the window now contains `__pre__.c`, `__pre__.c[1..2]`, `__pre__.load.w`, `__pre__.maxSpeed`.
  *(Where those slots come from was misattributed until 2026-07-29; see the idea #40 entry.)*
  (3) **`view`** — a point made in a tree and one made paused at animation frame 12 previously
  produced *identical* files, though in the second case the frame is most of the question.
  (4) **`phase_source`** — stage → crate + entry function, so the algorithm can be read rather than
  inferred from its output. That is what the in-workspace move was for. A test asserts every named
  crate directory exists, because a confidently wrong pointer is worse than none.
  (5) **The caps re-justified on need, not file size.** `MAX_NODE_BYTES` 16 KiB → 256 KiB: the old
  limit was perverse, degrading the *largest and most interesting* nodes to a list of key names.
  `MAX_MENTION_PATHS` 12 → 40, plus a second tier `MAX_MENTION_CONTEXTS` = 6 — `paths` answers
  *where*, `contexts` answer *what it looks like*. `MAX_CHANGES` stays 400, and the asymmetry is
  deliberate: the others bound how much surrounding IR to carry, where more is better; that one
  bounds a list of differences, and a 400-entry diff has stopped being informative anyway.
  `find_mentions` now collects `Vec<Seg>` rather than rendered strings — a formatted `a.b[0].c`
  cannot be navigated back, and re-parsing one is guesswork the moment a key contains a dot, which
  in `bindings.__pre__.overSpeed` it does. `examples/capture_probe.rs` prints the capture for a real
  specimen, because whether it carries what a reader would hunt for is answered by *reading the
  emitted value*, not by a shape assertion.
- **2026-07-28 — "Point at" and "Follow" everywhere; the status bar loses its bridge role.** The
  menus said "Capture" and "Track" while the Context Bar said "Pointing at" and "Following" — two
  vocabularies for one concept, and the bar's were the better ones (see `context-assembly.md`).
  Renamed in **UI labels, hover text, help, and docs**; the wire format and internal identifiers
  (`focus.json`, `Focus`, `AskRequest`, `TreeActions::capture`/`track`) deliberately stay, because
  renaming a protocol Claude already reads buys nothing and breaks continuity with recorded
  sessions. The `instructions` string inside `focus.json` *is* updated, so a reader of that file
  does not meet a third vocabulary. Glyphs: only codepoints HRW already renders (U+2715 was a tofu
  box here once), so 🎯 goes to "Point at" and 🔎 to "Follow" — and the magnifier fits *better* on
  Follow, since following is a search across every stage in which absence counts as much as
  presence. **The status bar's confirmation is gone**: `status_line` returns `Option<String>` and a
  successful point returns `None`. It was not merely redundant with the bar — it stated the point
  once and then went stale, so two surfaces claiming to describe what Claude has could disagree,
  which is the failure this whole design keeps meeting. Two exceptions survive because the bar
  cannot express them: an emission **failure** (silence would leave the bar describing context that
  was never written) and the **debugger** request (it asks the user to do something next, and an
  instruction is not a confirmation). `bridge_status` is renamed `notice`, its remaining traffic
  being genuinely transient — "specimen not found", "diagnostic written to …", a stage-file write
  failure.
- **2026-07-28 — The surface determines the verb; the hover says which, and admits the send.** Doug,
  testing: left-clicking a source identifier *follows*, left-clicking a stage tab *points at* —
  "is that merely a leftover of our previous design, or is that intentional?" Both. The rule is
  coherent — **where every clickable thing is a name, following is the only thing a name affords;
  where they are nodes, most are not names at all** — and underneath it sits a hard constraint: a
  source token has no IR address, so "point at" is not even expressible in the source view. But it
  was never *decided*: the source-view click came from Phase 3/4's reverse tracking, before the two
  primitives were named. Now written into `context-assembly.md`.
  Doug then made the sharper point: *"It's as though we are conflating 'point at' with 'select'… a
  mere point-at doesn't really suggest a side effect."* True — every left-click writes `focus.json`.
  **"Select" was rejected anyway**, for two reasons. It misdescribes in the other direction
  (selection is expected to be free, local and private; this is none of those), and taken seriously
  it is a *behaviour* change rather than a rename: it implies a later explicit **Send**, which costs
  a click per question and reintroduces the bar/file disagreement this design has already fixed
  twice. Worth recording *why* the publish is eager: in classic noun-verb, selection can be free
  because the app sees the verb — here the verb is typed in another process, so HRW never learns a
  question was asked and must publish speculatively on every change to the noun. **Eager publication
  is forced by the split that makes the paradigm work.**
  The fix is therefore neither renaming nor re-architecting: the **gesture announces itself**.
  `follow_hover` / `POINT_AT_HOVER` live in `lib.rs`, shared so the wording cannot drift across the
  five surfaces, and they name the verb *and* admit the send. The Context Bar answered "which did I
  just do?" afterwards; the hover answers it beforehand, which is where the ambiguity lived. Tree
  hovers **append** to the field's Rumoca doc rather than replacing it — field help is the fast,
  no-AI tier, and burying a real answer under directions for asking one is a bad trade. The variable
  grid's hover also still read "track" after the rename; routing it through the shared helper fixes
  that and prevents the next drift.
- **2026-07-28 — The point is clearable, and clearing it emits `kind: "none"` rather than the current
  stage.** Doug, testing: *"I am currently pointing at something. How do I clear that so that I am
  pointing at nothing? I'd like to ask for an explanation of only what I'm following."* He could
  not. The Context Bar's Following row had a `×`; the Pointing at row had none, so a point could only
  ever be **replaced**, never removed — `pointed_at = None` happened in exactly one place, `open()`,
  meaning the only escape was reloading the specimen, which recompiles and discards everything
  including what he was following. A plain asymmetry, invisible from the code and caught in a minute
  of use.
  The emitted half is the load-bearing one. The no-point path already existed (following with
  nothing pointed at is normal) but emitted `Focus::Stage` — which claims *"pointing at the Typecheck
  stage as a whole"*, a claim the user makes by clicking a tab and **not** one they made by clearing.
  Attributing it would be the confident lie the whole design exists to prevent, so `Focus::Nothing`
  was added, emitting `kind: "none"`. Deliberately **not** `Ask { focus: Option<Focus> }`: absence
  must be *stated, not implied* — an omitted field reads as "unknown", `kind: "none"` reads as
  "deliberately empty, the thread is the whole subject". Same reasoning as `mentions: 0`. The
  `instructions` string says so explicitly, including *"do not fall back to describing the current
  stage"*, since a reader who guesses would guess wrong in the one case the user was most explicit
  about. `emit_focus` guards against `Nothing` by returning rather than panicking — a UI path must
  not abort the app to report a programming error.
- **2026-07-28 — The empty context states itself, and `request` is a property of the point.** Doug:
  *"What happens if neither a follow nor a point-at are set, and I request 'debug'?"* Nothing bad —
  no breakpoint can be armed on nothing, since `arm_live_trace_breakpoint` belongs to the animation
  Debug button and `debug-where-set` can only come from a tree row, which necessarily creates a
  point. But the question exposed two places still practising **absence by implication**, the thing
  this design eliminates everywhere else:
  (1) **The Context Bar vanished when nothing was assembled**, making "I have nothing" indistinguishable
  from "the bar is not rendering" — and that is precisely the state a user is in just before asking a
  question that quietly has nothing behind it. It now says so, once a specimen is loaded (before
  that there is genuinely nothing to say, and the status bar carries the opening hint).
  (2) **`request` defaulted to `"explain"` with no point**, claiming an intent never expressed. It is
  a property of the *point* — "explain this node" versus "show me where this node gets set" — so it
  is now `null` whenever `kind` is `"none"`. Null rather than omitted, for the same reason
  `kind: "none"` beats a missing `kind`. The `instructions` string says so, and adds the rule that
  matters most for this state: **if both are absent, say nothing has been assembled rather than
  answering from `stage` or from whatever was captured before.**
- **2026-07-28 — Jump to the followed identifier, rather than search for it.** Doug: *"That
  ['Reveal identifiers'] checkbox has never really delivered the benefit which I had hoped for. Even
  after I check the box, I struggle to find the identifier which is being tracked."* He proposed a
  tree search feature (idea #11). **Search was the wrong shape for this problem**, and the reason is
  worth keeping: search asks the user to *type what they are looking for*, but HRW already knows —
  they said which identifier they are following. The missing piece was never the query, it was the
  **jump**.
  Why Reveal failed, precisely: it is a *mode* that expands every path leading to **any** trackable
  name, so to surface one identifier it surfaces N. It makes the haystack bigger. It was built to
  answer "what can I follow here?", and that question got a better answer later anyway — the
  `known_variables` ground-truth fix that stopped underlining `op: "Add"`. Left in place for now
  rather than removed on a prediction; Phase 6's "reveal as action not mode" is where it gets
  settled, and `Expansion::force_open` is already logged in `tech-debt.md` as existing only for it.
  **The design constraint that mattered most: one match list, not two.** `bridge::mention_paths`
  wraps the same walk that produces `tracking.paths` in the emitted context, with the cap
  parameterised (the emitted list is sampled for a reader; the jump list is uncapped so cycling can
  reach every occurrence). A separate matcher written for the UI would have been a second definition
  of *mention* — the app highlighting one set of nodes while telling Claude about another, which is
  the drift this phase was spent removing. A test asserts the two lists are identical node for node.
  Mechanics worth knowing: `jump_to` is set for **one frame**. Forcing a header open with
  `open(Some(true))` also *stores* that state, so after the jump the ancestors stay open on their own
  and remain collapsible; held longer it would re-scroll every frame and take the headers out of the
  user's hands — the Reveal complaint again. The jump also clears `viewing_log`, since the matches
  live in a stage IR and a jump with the log showing would look broken. `0 matches` renders as "not
  in <stage>", which is information of the same kind as `mentions: 0`.
  This is half of idea #11 (find-and-jump); the query half remains, and now reuses this plumbing.
- **2026-07-28 — A synthesized name reports its origin instead of claiming a declaration.** Following
  `__pre__.overSpeed` emitted `declared_at_line: 41` — where `overSpeed` is declared. The number was
  real (a generated variable inherits its base's span) but the **field name asserted a declaration
  that does not exist**, and a reader trusting it would look at line 41 and find a *different*
  variable. Same species as the phantom `request` and `kind: "stage"` for a cleared point; found in
  an `explain` and fixed on both surfaces, because the Context Bar told the identical lie
  ("— declared at line 41") and bar and file must agree *and* both be honest.
  Now: `tracking.generated` carries `{kind: "pre-slot", base: "overSpeed", note: …}`, the line is
  retained under `span_inherited_from_base_at_line`, and the bar reads `— generated: pre(overSpeed)`
  with the explanation on hover. `declared_at_line` / `declared_in_class` are emitted only for names
  that really are declared.
  **Recognition goes through `rumoca_core::pre_slot_base`, never a string match.**
  `crates/rumoca-core/src/ir_primitives/generated_names.rs` is the owning definition of the
  convention and states the contract outright: *"Consumers must never string-match `\"__pre__\"`
  directly — construct slot names with `pre_slot_name` and recover structure with `pre_slot_base` /
  `is_pre_slot`."* Spelling it out here would re-derive a convention that crate owns and would break
  silently the day it changes. Worth noting how this was found: `phase_source` pointed at
  `rumoca-ir-dae`, reading from there led to `generated_names.rs`, and the contract came with it —
  which is exactly what that field was added for.
- **2026-07-28 — Phase breakpoints fire only on the first compile of a model: Rumoca's compile
  cache.** Four rounds of misdiagnosis, worth recording so the fifth does not happen.
  Breakpoints in `rumoca-phase-dae::pre_lowering` verified but never fired, while a breakpoint in
  `rumoca-phase-structural` fired every time — **identical build flags, both path-dep crates, both
  `opt-level = 0`, both `debuginfo = 2`** (measured from `cargo build -v`, not assumed). The cause is
  `CompiledSourceRoot::compile_cache`, an `IndexMap<String, PhaseResult>` keyed by model name:
  `compile_model_strict_reachable_with_recovery` returns the cached result, so the phases do not run
  on any reselect. Structural kept firing only because HRW calls `build_structural_report` *itself*,
  outside the cached call. Confirmed by loading a model the process had never compiled — all three
  breakpoints fired immediately.
  **What made it expensive:** each wrong hypothesis was individually reasonable and each cost a
  relaunch. `opt-level = 1` dropping line tables was real (it is why a breakpoint in the `hrw`
  package will not bind at all — that package still has no override) but was not this. The recorded
  windows-migration finding that CodeLLDB mis-binds breakpoints in path-dep `crates/rumoca-*` was
  reached for as an authority and **is at best incomplete** — a path-dep breakpoint fired fine here.
  It is left in `launch.json` because the symptom it describes (pausing at an unrelated address in
  `epi.rs`) is different from this one, but it should not be treated as settled.
  **Method note, the actual lesson:** the answer came from a three-way experiment — one breakpoint
  in HRW's own package, one in a phase crate known to work, one in the target — run in a single
  specimen load. Serial single-hypothesis fixes cost four rounds; the experiment that distinguished
  them cost one. Prefer the discriminating test over the next plausible fix. It also required
  distrusting a *negative* result: an earlier probe "proved" the function was never called, when in
  fact the probe had failed to compile and its errors had been discarded.
- **2026-07-28 — HRW compiles uncached, and builds itself unoptimized. Debuggability over speed.**
  Doug, deciding both: *"This project is for learning, not for production performance. Debuggability
  is of the highest priority."*
  (1) **`compile_model_strict_reachable_uncached_with_recovery`** at both production call sites.
  Rumoca's compile cache returned an identical `PhaseResult` for any model already compiled in the
  process — so the IR was right but **the phases did not run**, which for an observatory is the
  wrong kind of correct: "watch the compiler work" has to mean the compiler worked. It also made
  phase breakpoints fire exactly once per model per session.
  **Measured before switching** (one session, MSL loaded — the case a reselect hits): MotorWithBrake
  302 ms cached vs 297 ms uncached; BouncingBall 271 vs 261. **Within noise.** The cache skipped DAE
  construction, the part worth watching, while resolve and MSL reachability — which dominate —
  ran either way. The old behaviour paid for a compile and withheld the observable part of it, so
  this costs nothing and there was never a real trade-off. `examples/compile_timing.rs` reproduces
  the table; keep it, so the next person tempted to re-enable the cache has the number.
  (2) **`[profile.dev.package.hrw] opt-level = 0`.** `hrw` was the one package still inheriting
  `[profile.dev] opt-level = 1`, so breakpoints in HRW's own worker, bridge and UI would not bind at
  all — the observatory could debug the compiler but not itself, in a project whose charter calls the
  debugger a first-class learning instrument. This one does have a real cost: HRW's per-frame code is
  now unoptimized, so watch for sluggishness on large trees and revert if it bites.
- **2026-07-28 — Recompiling the same specimen keeps the assembled context.** Doug, the first time
  the phase breakpoints actually fired: *"After I requested 'debug' and you set breakpoints, it seems
  that you also cleared the captured context as my context bar is now empty."* Not the breakpoint
  request — `open()` cleared `pointed_at` and `tracked_identifier` unconditionally, and hitting a
  phase breakpoint *requires* a recompile. **The workflow was self-defeating: assembling context to
  ask for breakpoints, then destroying that context in order to reach them.** Neither half was wrong
  on its own, which is why it survived until the two were used together.
  Clearing is right when the specimen **changes** — a key-path addresses one model's IR and means
  nothing in another's. For a reselect the IR is normally identical, so the point still resolves.
  "Normally" is not "always" (the file may have been edited between loads), so a retained point is
  **validated** against the new IR rather than assumed to survive: `bridge::node_exists` re-walks the
  key-path, and a dangling point is dropped **out loud** via `notice`. Keeping it would leave the bar
  naming a node that no longer exists over an emitted `subtree: null`.
  Three deliberate asymmetries. The **follow is not validated** — it is a name, not an address, and a
  name matching nothing is already reported honestly as `mentions: 0` in every stage; dropping it
  would discard a deliberate choice to answer a question the emitted context answers better. **Stage
  and specimen points cannot dangle**, so they are exempt by construction. And the **jump match list
  is always invalidated**, even on a reselect, because `refresh_jump_matches` caches on
  `(stage, name)` — both unchanged across a recompile while the IR underneath them is not.
  A surviving point or follow triggers re-emission, since the focus file otherwise describes the
  previous compile's IR: same node, different values, and a stale subtree is worse than an absent one.
- **2026-07-28 — cppvsdbg is the preferred debug adapter; all-threads stepping was never
  LLDB-specific.** Doug verified both halves end to end under cppvsdbg: breakpoints in path-dep
  `crates/rumoca-phase-dae` bound and fired, and live-trace stepping of index reduction advanced the
  animation with plain **F10**. He uses cppvsdbg going forward.
  **The correction that matters:** all-threads stepping was treated for weeks as a CodeLLDB
  capability that cppvsdbg lacked — it is the reverse. **LLDB defaults to stepping one thread and
  must be told otherwise** (hence the `ns`/`si`/`so` aliases); the Visual Studio debugger already
  runs all threads on a step. The aliases are a workaround for a default, not access to a feature.
  That misreading is why cppvsdbg sat unused as a "cross-check" while the live-trace requirement was
  believed to rule it out.
  `launch.json` now lists cppvsdbg **first** (VS Code's default pick), `README.md` promotes
  `ms-vscode.cpptools` to required, and `architecture.md` §4 carries the adapter comparison.
  **Left explicitly unsettled:** the recorded claim that CodeLLDB mis-binds breakpoints in path-dep
  crates. It predates the compile-cache discovery, which produces a near-identical symptom and
  accounted for every case investigated that day, and it has not been re-tested. Marked *suspect*
  rather than deleted — it may still be real, and the honest state is "unverified", not "wrong".
  Anyone returning to CodeLLDB should retest it on a model the process has not yet compiled.
- **2026-07-28 — Phase 5 closed; the context-assembly primitives are frozen pending evidence.** Doug,
  after testing the full loop end to end — follow from the specimen source, jump to the node in a
  tree, point at it, `explain`, then breakpoints that fire: *"Until I can demonstrate with practical
  scenarios why we need to change the context assembly primitives, we will keep them as they are."*
  **The frozen set:** one point-at (node / stage / specimen) + one follow (an identifier across all
  stages) + the always-captured background. Two candidates were designed and deliberately **not**
  built: **multiple simultaneous `follow` items** (Doug's own idea, deferred by him pending
  experience) and a **third "compare these two" primitive** (Claude's suggestion, declined because
  comparison already works well as *background* via `cross_stage`, so a manual version would be
  labour rather than capability).
  **The reasoning is about evidence, not conservatism.** This is new interaction design with no prior
  art — the noun is assembled rather than selected, and published eagerly because the verb is typed
  in another process — so intuition about what is missing is untrustworthy. An argument that
  something would be *more expressive* does not count; a scenario Doug actually hit does. Phase 5's
  own history supports the rule: every genuine defect it produced (the phantom `request`, `kind:
  "stage"` for a cleared point, the un-clearable point, the wrong empty-state hint, context destroyed
  by recompile) was found by **using** the thing, not by reasoning about it.
  Enriching what the existing primitives *emit* is explicitly unaffected and still encouraged — a
  different axis, governed by "Claude is the context consumer".
- **2026-07-29 — `Playback<T>` and `Animated`: the animation debt paid, with frame content folded
  in.** The three animation views each declared the *same seven fields* (`frames`, `cursor`,
  `playing`, `interval`, `elapsed`, `live_rx`, `live_done`) and carried five **byte-identical**
  methods over them, plus ~30 lines of identical timing prologue in each `ui()`.
  `ReductionAnimation` was those seven fields and nothing else.
  **A generic struct, not a trait.** A trait would have shared the *behaviour* and left the state
  declared three times, so it could still drift apart. `Playback<T>` shares both; each view now owns
  one and keeps only what is genuinely its own (matrix geometry for matching and Tarjan, nothing at
  all for reduction). `Animated` is the small trait *on top*, for the one thing that cannot be
  generic — what the current frame means. Named `Animated` rather than `AnimationView` so it cannot
  be confused with `bridge::AnimationView`, the emitted shape it feeds; both appear in `app.rs`.
  Rolled up with the two items that were the same refactor from other angles: `animation_controls`
  went from **8 positional parameters to 4** (its four transposable `&mut`s — two adjacent bools —
  became `PlaybackControls`), and `app.rs` lost two further copies of "which animation is on
  screen?" to `on_screen_animation()`.
  **Why now, having been deliberately deferred:** the deferral assumed Phase 7 would rework these
  views first. Idea #40 adds a **fourth** view before Phase 7, so copying the pattern again would
  have left Phase 7 four near-duplicates and made `live_state` identical in four files.
  **Folded in: `Animated::current_frame_context`.** The capture's `view.animation` carried position
  only, so a question asked while paused on frame 12 said *where* Doug was but not *what he was
  looking at* — frames live in memory and appear in no stage IR. Each view already computes a
  human-readable step description in order to draw it; `reduction_anim`'s was split out of
  `render_step` as `step_summary` and is now handed to the capture unchanged, so screen and emitted
  context cannot give different accounts of one frame. This matters for the route Doug named into
  the algorithms: watch, get confused, ask — *before* knowing enough to phrase a question about the
  algorithm itself. The crash log gets it too, since a crash mid-animation is among the harder ones
  to reproduce.
  Measured: `matching_anim` −68 lines, `tarjan_anim` −55, `playback.rs` +324 of which roughly half
  is tests and rationale. **Line count is up; duplication is down from three copies to one** — which
  was the point.
- **2026-07-29 — Idea #40 delivered: `pre()` lowering is replayable, and phases take an observer
  rather than a `LiveTrace`.** The `__pre__.x` slots appear in the Events IR, in Solve lowering's
  parameter vector, and **in no source file** — they are synthesized because a `when` equation needs
  a value to hold when no branch fires and a DAE cannot say "unchanged". Reading the phase's output
  shows the slot already existing; only a replay shows it being made.
  **The observer is a callback, not `LiveTrace`.** This idea was written partly to test whether
  `LiveTrace` generalises beyond the structural phases. The answer turned out to be better than
  yes: **the phases do not need it.** `LiveTrace` lives in `rumoca-phase-structural`, and a
  dependency from DAE construction onto structural analysis would run backwards through the
  pipeline. `rumoca-phase-dae` takes `Option<&dyn Fn(&PreLoweringFrame)>`; HRW owns the `LiveTrace`
  and hands over a closure that pushes into it. The phase crate never learns `LiveTrace` exists.
  That is the more upstreamable shape and the existing three could migrate to it (logged).
  **Tracing had to wrap DAE construction, not the pass.** `pre()` lowering runs *inside*
  `to_dae_with_options`, so by the time HRW holds a DAE the slots exist and the `pre()` calls are
  gone — replaying the pass on that DAE traces nothing. Hence `to_dae_with_options_traced`, and
  hence the worker carrying `cr.flat`: the flat model is the last artifact from before the pass ran.
  **`Playback<T>` generalised.** `PreLoweringAnimation` declares no cursor, no timing, no channel,
  and compiled first try — the payoff from sequencing the animation debt ahead of this work rather
  than after it, which was the whole argument for reordering.
  **Hosted on the Events stage** as a sub-tab rather than a new `StageKind`: the slots exist because
  of `when` equations and Events is the stage that shows them, and a new stage would have to be
  wired into every per-stage system to say something that belongs beside what is already there.
- **2026-07-29 — Live-debug variants compare by derived equality, not a hand-written pair list.**
  Doug: *"The Play button works, but when I click the Debug button nothing happens."* Not the new
  view's plumbing — `live_debug_poll` and `is_arming` both decided "is the pending session this
  view's?" by enumerating matching pairs *by hand*:
  `(Matching, Matching) | (Tarjan, Tarjan) | (Reduction, Reduction)`. Adding a fourth variant
  compiled cleanly and **silently never matched**, so the click armed nothing, showed no "Arming…"
  badge, and produced no error. `matches!` over tuple patterns has no exhaustiveness check to fail.
  Fixed by deriving `PartialEq` and comparing with `==`, which **cannot go stale**. That removes the
  class rather than the instance: the next view added will work without touching the arming code.
  A test iterates `PendingLiveDebug::ALL` (test-only, since nothing in the app enumerates variants —
  which is precisely why the omission was silent) and asserts each variant is recognised while
  arming *and* is not mistaken for another view's session.
  Worth noting as the second silent-omission bug of this shape: the same day, `on_screen_animation`
  replaced three copies of "which animation is showing?" for the same reason. Both were the
  `hrw-stage-diff-highlight-extend` rule — every new view must be wired into *all* per-stage systems
  — failing in the direction where the compiler cannot help.
- **2026-07-29 — All four traced phases take an observer callback; `LiveTrace` is one implementation
  of it, not the interface.** Completes the migration idea #40 proposed. `matching`, `tarjan`,
  index reduction and `pre()` lowering now take `Option<rumoca_core::FrameObserver<'_, F>>` — a
  plain `&dyn Fn(&F)` defined once in `rumoca-core`.
  **The change was forced, not chosen.** Instrumenting `rumoca-phase-dae` the old way would have
  meant taking `Option<&LiveTrace<F>>`, with `LiveTrace` living in `rumoca-phase-structural` — a
  dependency from DAE construction onto structural analysis, pointing the wrong way down the
  pipeline. A callback needs no dependency at all, and lets a consumer buffer, stream, count or
  debugger-step frames without any phase being changed to allow it. It is also the more upstreamable
  contract: CogniPilot can implement whatever observer they like rather than adopting HRW's.
  Two incidental wins. The observer takes `&F` rather than `F`, so **an untraced run allocates
  nothing and a watching one clones only if it decides to keep the frame** — the old code cloned
  every frame on the live path. And the crate tests now demonstrate the intended usage instead of
  exercising a type only HRW uses.
  `LiveTrace` stays in `rumoca-phase-structural`, re-documented as *one implementation* of an
  observer. HRW wires it up as `Some(&|f| lt.push(f.clone()))` at three call sites. Moving it out is
  a separate change with its own risks: it carries `live_trace_breakpoint`, the debugger anchor, and
  both the `opt-level = 0` override and `bridge::find_live_trace_line` are keyed to that file.
- **2026-07-29 — A running live session shows no frame total.** Doug, stepping all four animations:
  *"Instead of showing 1/11, 2/11 … 11/11 the frame report shows 1/1, 2/2 … 11/11."* Correct, and the
  reason is sharper than an off-by-one. In a live session frames arrive **one at a time** from the
  algorithm thread and the cursor follows the newest, so the count so far always equals `cursor + 1`.
  The denominator was not wrong arithmetic — it was a **claim about the total**, and `3/3` says *you
  are at the end* on every single frame, when the algorithm may have fifty steps left.
  The total is genuinely unknown until the session finishes, so the honest rendering is to omit it:
  `Frame 3 · live`. Once `Finished` the frames are an ordinary recorded trace, the total is real, and
  `n/total` returns. Recorded playback was never affected.
  **Not caused by the `Playback<T>` refactor** — the old `start_live` also began with an empty frame
  vector, so this had been true since live tracing was built. It surfaced now because Doug stepped
  all four animations in one sitting after the observer migration, which is the kind of scrutiny a
  single view never got. Same species as the phantom `request` and `kind: "stage"`: **a field that
  prints the one number available rather than the one that is true.**
- **2026-07-29 — Text summaries beside the visual animations too.** Doug, after using the reduction
  and `pre()` replays: *"Originally, I had incorrectly assumed that the only animations which would
  be helpful would be the ones which included visualizations of mathematical objects such as
  matrices. But, your text-only animations… are tremendously helpful. If nothing else, the text only
  playbacks provide useful summaries of what I will find if I decide to step through the algorithm
  code."*
  So matching and Tarjan gained a **running-state panel** under their step line, in the shape the two
  text-only views already had: a one-line statement of what the algorithm is *for*, then where it
  has got to. Matching shows `Matched 3 of 8 — still unmatched: …`; Tarjan shows blocks closed,
  stack depth, and the largest block so far. All counts come from the frame's own snapshot, so they
  track the algorithm rather than reporting the final answer early.
  Two design notes. **Naming what is *not* yet matched is the useful half** — a system ending with an
  unmatched equation is structurally singular, which is exactly what the Index Reduction stage
  exists to fix, so the unmatched list is the bridge between the two stages. And **stack depth is
  the number worth watching in Tarjan**: a component closes only when the stack unwinds to a node
  whose lowlink never fell below its own index, so a deep stack means "still inside something that
  might be one big block".
  The data was already being emitted — `matched_so_far`, `sccs_found_so_far` and `stack_depth` went
  into `current_frame_context` for the capture on 2026-07-29 and were never rendered. The capture
  knew more than the screen did.

- **2026-07-29 — Three more animations: tearing, alias elimination, IC planning.** Doug: *"Implement
  animations for tearing, alias elimination, initial condition planning and connection expansion"*
  (connection expansion follows separately — it needs `rumoca-phase-flatten` instrumented). Three
  design calls fell out of building them.

  **(1) Not every phase hides a search, and the views say which they are.** Tearing is a genuine
  greedy algorithm: it counts appearances, picks a winner, and the cascade of causal assignments
  that follows is the payoff. Alias elimination and IC planning are not — the elimination pass walks
  a list and substitutes, and the IC plan is already computed by the time HRW holds the report.
  So the tearing view is a **replay** with a Debug button and a live trace; the other two are
  **reveals** of recorded lists, with no Debug button, and each module's doc comment says so
  explicitly. Giving all three the same chrome would have been easier and would have taught
  something false.

  **(2) The tearing view rebuilds from the DAE rather than reading the report.** Every other
  animated view is built from the stage JSON. Tearing cannot be: it works in each coupled block's
  own `0..n` index space, and `StructuralReport` has already translated back to names. So
  `walk_blocks` redoes incidence → matching → BLT → `block_local_incidence` and re-runs the
  algorithm with an observer. Recorded and live playback call the *same* walk, so they cannot
  diverge. This is also why the Rumoca side needed `pub mod blt` and `pub fn block_local_incidence`
  (commit `e3124880`) — the *result* was already public; the way back into the algorithm's index
  space was not.

  **(3) The Structural and Index Reduction tabs tear different DAEs.** They describe different
  systems, and a high-index model's raw DAE has no full matching — hence no blocks, hence nothing
  to tear. `App::tearing_dae` re-runs the reduction funnel for the Index Reduction tab rather than
  caching a second DAE the two tabs would have to keep in sync; it is pure and cheap.

  Also added `src/test_support.rs` (`dae_for(model)`), because a view that *reconstructs* compiler
  state has a failure mode hand-built frames cannot catch — the reconstruction can be wired to the
  wrong index space and every unit test still passes. One end-to-end test per such view closes that
  gap; it returns `Option` so a missing specimen skips rather than fails.

- **2026-07-29 — Connection expansion animated; recorded only, deliberately.** The fourth of Doug's
  four requested animations, and the first to need a *new crate* instrumented
  (`rumoca-phase-flatten`, commit `edaa2bb8`). The thing worth seeing is MLS §9.2's asymmetry — a
  potential set of *n* connected variables becomes *n − 1* equality equations, a flow set of the
  same *n* becomes exactly one sum-to-zero equation (Kirchhoff) — plus the fact that connection sets
  are transitive, since they are built by union-find. Neither survives into the flat model.

  **No Debug button, and the reason is plumbing not principle.** The phase *is* instrumented for a
  live trace, unlike alias elimination and IC planning where there is genuinely nothing to trace.
  But re-running flatten needs the resolved `ClassTree` — which contains the whole MSL — and the
  instance overlay, on the UI thread. The right fix is a **worker-side live-debug path**: spawn the
  traced re-run where the tree already lives and stream frames back over the existing channel. That
  would also let the three views that currently clone a DAE into the app stop doing so. Logged in
  `docs/ideas.md` #9 rather than half-built here. The distinction matters for honesty: this view's
  missing Debug button means "not yet", the other two mean "never".

  **The re-run must match the real flatten.** `worker::record_connection_frames` re-runs instantiate
  + typecheck + flatten with an observer, and its `FlattenOptions` must equal `rumoca_compile`'s own
  `flatten_options_for_tree()` — `strict_connection_validation: true` above all, since that is what
  makes an incompatible-connector model fail rather than expand. Recorded frames from different
  options would describe a flatten that never happened. The end-to-end worker test exists for
  exactly this: a unit test on the animation type would show zero frames and call it a pass.

## Arcs 4-7 — closure record (moved out of `CLAUDE.md` 2026-08-01)

Pass one built the whole pipeline observatory under a self-imposed **public-API-only**
constraint, which is **now lifted** — HRW lives in the Rumoca workspace and may reach internal
phase state. Pass one remains the **baseline to surpass, not discard**: its stage views,
specimens, notebook and tests are the reference pass two enriches. This record moved here
because a closed arc is a decision, not current work, and it was crowding the file that gets
read at the start of every session.

- **Arc 4 closed** — index reduction on `Drivetrain`. The nonlinear four-bar + planar library
  (`lib/PlanarMechanics.mo`) parked/deferred; see `docs/ideas.md` #5.
- **Arc 5 closed** — initialization observable: `RcCircuit` IC plan + relaxation; `CapacitorLoop`
  structural and `OverInitRc` init-determinacy blow-ups.
- **Arc 6 closed (2026-07-20)** — compile-level hybrid structure is observable. The Events tab
  shows `BouncingBall`'s condition (`h <= 0`) plus discrete reinit; smooth models show
  "no events".
- **Arc 7 closed (2026-07-21) — the simulation core** (charter §4.2.7), the biggest inflection
  (static IR → live execution). **Solve lowering** (phase 8 — DAE → `SolveModel`, via
  `rumoca-phase-solve::lower_dae_to_solve_model`) as a stage tab, and **Simulation** (phase 9 —
  a worker-thread runner calling `rumoca-sim::simulate_solve_model`; Auto solver = BDF-via-diffsol
  for stiff, RK45 otherwise, plotted in an `egui_plot` pane). The UI never blocks and never
  shells out to the CLI. Ran start-simple: `SingleInertia` → `BouncingBall` → the stiff
  `BenchActuator`. **Step-mode plotting** landed (`worker::discontinuity_segments` breaks the
  line at reinit jumps, gated on `SimData.has_discontinuities`; `series_color` pins per-variable
  colour), closing the Arc-6-deferred "discontinuities render as discontinuities" and
  `docs/ideas.md` #8. Closed the "solve lowering not instrumented" gap (Doug, 2026-07-20).

**The log view** — delivered — a pane streaming compilation and simulation log messages with
timestamps and far more phase/solver detail than the public API could give. Per-phase timing was
impossible when phases 5-9 arrived from one opaque
`compile_model_strict_reachable_with_recovery` call. **Doug's proof the in-workspace migration
was worthwhile.**

**Delivered 2026-07-29 — four more phase animations** (tearing, alias elimination,
initial-condition planning, connection expansion), bringing the total to eight. Building them
established a distinction to preserve: **not every phase hides a search.** Tearing and connection
expansion are real processes with reasons that exist only mid-run, so they are *replays*; alias
elimination and IC planning are lists computed before HRW sees them, so they are *reveals* with
no Debug button, and their module docs say why. Connection expansion is instrumented for a live
trace but has no Debug button *yet* — re-running flatten needs the whole MSL on the UI thread;
the fix is a worker-side live-debug path (`docs/ideas.md` #9). New Rumoca instrumentation:
`rumoca-phase-structural` (`pub mod blt`, `block_local_incidence`) and `rumoca-phase-flatten`
(`connections::trace`, `flatten_ref_with_options_traced`) — the first non-structural, non-DAE
crate instrumented.

**Close-out gates under review.** Doug is separately weighing whether the differential test
(System Modeler round-trip) and the debugger single-step should remain arc close-out gates at
all — Arcs 3 and 4 closed with both accepted (deferred / unconfirmed). Until he decides, treat
them as **satisfiable-by-acceptance, not hard blockers** (`docs/ideas.md` #4).

**Superseded work order (Doug, 2026-07-28)** — its items 3-5 (attempt the tour, refactor
`bridge.rs`, source-tooling Phases 6-7) were written before the tour was attempted and found
wanting; the answer-platform plan superseded them, and it is now itself retired to
`docs/history/`. Items 1-2 (animation debt, idea #40) were delivered. The reasoning is preserved
in `docs/history/answer-platform-plan.md`.

## Documentation audience — two readerships, one boundary (2026-08-01)

Doug, setting the convention:

> README.md files and the files to which they link should be written with the assumption
> that those files are for me to read and might also be read by rumoca maintainers. There
> should be README.md and linked files wherever it is necessary for me and rumoca
> maintainers to learn without having to ask you for help.

This supersedes the blanket form recorded earlier the same day (*"the documents are
primarily for Claude's consumption"*), which was true of most documents and wrong about
READMEs — and being wrong about the boundary meant every README got written in a register
aimed at the wrong reader.

### The two readerships, and what each fails at

| | Audience | The failure |
|---|---|---|
| **README.md and its further reading** | Doug, and Rumoca maintainers | **the reader has to ask Claude** |
| everything else | Claude | Claude acts on something stale |

**The human criterion is testable, and that is the point.** "Readable" is a judgement;
*"a maintainer got from a fresh clone to a running HRW without asking"* is a fact, in the
same way a fixture tour's expectation is violable or it is not. It also has a cost behind
it: `docs/upstream-strategy.md` orders deliverables by **their** cost to accept, and HRW is
already the item asking for the most. Needing Claude in the loop to evaluate it is more of
exactly that cost.

### The boundary: an index link is not an endorsement

"Files to which they link" is transitive, and `docs/README.md` is an **index** that
deliberately links to nearly everything. Read literally, the convention would make
`ideas.md`, `tech-debt.md` and the compiler-phases database human-facing, and the
Claude-facing category would vanish.

So the rule is about what a README **promises**, not what it mentions:

> **A README must let its reader finish the job without following any link into a
> Claude-facing document.**

Links are therefore of two kinds, and an index says which:

- **Further reading** — held to the human standard. `setup-windows.md`, `CHARTER.md`,
  `reports.md`, `compiler-phases/the-chain-of-problems.md`.
- **Working notes, listed so Doug can audit what exists** — not held to it. `ideas.md`,
  `tech-debt.md`, `question-ledger.md`, `DECISIONS.md`, the per-phase drill-downs.

### Facts by reference, never by transcription

**Human-facing prose is precisely what this project has watched rot.**
`end_to_end_tour.md` was human-facing prose, and it died asserting a 7x7 incidence matrix
on a tab that shows 48 equations — uncaught for weeks because nothing checks prose. A
convention that produces more of it, unprotected, re-creates the failure we spent
2026-08-01 removing.

So:

> **A README states facts it does not own by REFERENCE, not by transcription.** Counts,
> outcomes and measurements point at the generated artifact — a report CSV and its
> provenance sidecar, a specimen `trace/`, a fixture tour — rather than repeating numbers
> in prose.

`docs/reports/README.md` is the pattern: "2,614 of 2,626" sits beside a link to the CSV and
its `meta.json`. Written as prose alone it would be wrong by the next sweep.

### Where a README is required

Wherever a human would otherwise have to ask. Written 2026-08-01 to close the gaps this
convention exposed: `specimens/`, `docs/fixture-tours/`, `vscode-extension/`,
`docs/compiler-phases/`. Already present: `hrw/README.md`, `docs/README.md`,
`docs/reports/README.md`, `scripts/README.md`, `docs/specimen-notebook/README.md`.

**The repo root `README.md` is upstream Rumoca's and stays untouched** — editing it would
conflict on every rebase, and keeping the fork cleanly cherry-pickable outranks a pointer.

### The maintenance division — who owns what, and which signal only Doug can give

Amendment, 2026-08-01, same session:

> Most of the documents exist for your consumption. So, you should maintain the content of
> those documents so as best to enable you to help me learn. But we must ensure that the
> content of the README.md files is appropriate for human readers such as me and rumoca
> maintainers. [...] I will provide feedback as a learner for that file.

| Scope | Written and maintained by | Judged by |
|---|---|---|
| Everything except READMEs | Claude, for **Claude's** effectiveness at helping Doug learn | Claude — fewer wrong answers, less re-derivation |
| README.md files | Claude | **Doug** — did he act on it without asking? |
| `hrw/README.md`'s value case | **Both, deliberately together** | a maintainer, and a learner |

**Claude maintains its own documents without asking.** Reorganising, condensing, deleting a
rotted file, correcting a stale claim — these need no approval, because the standard is
whether they make Claude a better teacher and Claude can evaluate that directly.

#### "For now I am the only learner" is a constraint, not a placeholder

It rules out writing the learner half for a generic Modelica-curious developer, which is the
default and is vague enough to reach nobody. The concrete reader is **someone learning the
mathematics of robotics through a compiler that implements it** — decades of C/C++/Java, new
to Rust, wanting Pantelides to stop being a word. Specific enough to write against, and
specific *because* it is Doug.

#### The signal Claude cannot generate

**Whether a README lands is not self-checkable.** Claude can verify a README's *facts* — the
link checker, the control-character test, the by-reference rule all do that mechanically — but
not whether it teaches or persuades. The precedent is not hypothetical: `end_to_end_tour.md`
was Claude's solo attempt at explanation and it was worthless, while the animations nobody
asked for were the best thing the project produced.

So the standing shape is: **speculative features, freely. Speculative persuasion, not at
all.** Until the joint rewrite, Claude's job on `hrw/README.md` is to keep it accurate and
current and to **stop short of investing in the value case**, because that is precisely the
artifact Claude gets wrong alone.

#### Open, and not to be settled unilaterally

**Which audience the page opens with.** `upstream-strategy.md` argues the maintainer framing
should lead, since HRW is the deliverable asking for the most maintenance burden — and the
capture plan in `hrw/README.md` currently records that argument. **It is recorded there as an
argument, not adopted as a decision.** The two audiences want different first images, and that
choice belongs to the joint rewrite.

## The repository is the system of record; memory is a cache (2026-08-01)

Doug, describing what he lost migrating this project from Linux to Windows:

> I learned during that migration that much of what you understood about the project would be
> lost. In other words, your understanding was apparently captured in files that are not part
> of the project. In the near future, I'm going to attempt to clone this project on a
> different windows machine and hope that when I do, you'll immediately understand my top
> priority and other such stuff without me having to re-explain everything.

**Measured the same day: 39 memory files, 1,600 lines, none of them in the repository.** They
live at `~/.claude/projects/<key>/memory`, and **the key is derived from the project's
filesystem path** — so this is not only a machine boundary. **Clone to a different path on the
same machine and the memory is equally gone.**

### The rule

> **The repository is the system of record. Memory is an accelerator, never the sole carrier.
> Memory may duplicate the repo freely; where a memory holds something the repo does not,
> that is a portability bug rather than good hygiene.**

**This deliberately overrides the default memory discipline**, which says *don't save what the
repo already records* — a rule optimising for non-duplication. Followed literally it
**guarantees** the migration failure, because every memory is then by construction something
the repo does not say.

### What the reconciliation found

Of 38 memories, **9 carried claims the repository did not**, and they were the ones a fresh
session most needs and least infers: who Doug is, how he learns, what Claude is expected to do
unprompted, and the standing quality bar. Ported 2026-08-01 into
[`docs/working-with-doug.md`](docs/working-with-doug.md) (new),
`docs/context-assembly.md`, `docs/vision.md` and
this file.

**A keyword sweep is not sufficient to find them.** Two of the nine passed a naive grep and
were false negatives: "the cost of being wrong" matched a *memory-safety* warning in the
fidelity runner, and "Claude is the consumer" matched a comment about *crash files*. Same
words, unrelated claims. **The check has to be "is this claim carried", not "does this phrase
appear."**

### The standing check

**When writing a memory, name where it belongs in the repo** — the same way a bug now arrives
with a test. If the answer is "nowhere", that is the finding.

## The cost of being wrong collapses — but only where it is detected (2026-07-29)

Recorded here 2026-08-01; it had lived only in memory, and it is the insight several other
decisions rest on. Claude's formulation, which Doug answered with "EXACTLY":

> Not that the reasoner is smart, but that **the cost of being wrong collapses**, so you can
> afford to think out loud and reverse yourself the same afternoon.

It explains why speculative **features** are permitted, why the tech-debt trigger could move
from calendar to phase boundary, and why this project reversed its own philosophy twice in one
day at no cost.

**But the collapse is maintained, not free.** What kept the cost low on 2026-07-29 was
concrete: a test suite that caught four mistakes; **probing instead of reasoning** (the
contamination bug hid behind a fix placed in the wrong function and was found only by printing
guard state); the System Modeler oracle; verify-before-asserting; and Doug correcting Claude
directly. **Those are the mechanism, not fastidiousness.**

**Doug's sharpening, without which this inverts into permission to be casual:**

> The most effective way for us to continue moving fast in this project is to slow down and
> take the time necessary to detect bugs so that the costs of those bugs can be limited to
> reverts and not investigations.

**Wrong-and-caught-now is cheap; wrong-and-caught-later is expensive; the two are
indistinguishable at the moment of being wrong.** So detection is not a tax on speed, it *is*
the speed. And the curve is not linear — a revert is minutes and loses one change, while an
investigation is hours and **may not converge**.

**The one place wrong stays expensive: stored claims.** A mistake in conversation costs one
exchange. A mistake written into the repo as fact costs months and is indistinguishable from
knowledge later — the `rank_deficiency: 7` bug, the stale handoff, the tour's 7×7 matrix.
**Speed on actions, care on records.**

**Operationally:** the full suite before every commit, not a filtered subset; stash-check to
decide pre-existing versus introduced *before* diagnosing; track the clippy count across a
change. And **Claude cannot run the GUI** — for UI work it must say which parts are
test-verified and which are only reasoned, rather than letting a report imply more than
happened.

## No Test mode — one corpus list with a filter instead (2026-08-01)

Doug, questioning his own earlier decision:

> More than once, we have both likened test mode to specimen mode. The more that I have
> thought about that, the more that I have questioned whether it makes sense to have a new
> test mode. After all we could simply add the MSL examples to the specimen list.

**Dropped before it was built.** `docs/ideas.md` #52 is now the merged design; #53's deferred
"should the two modes merge?" is answered.

### Why "mode" was the wrong unit

Every existing mode changes the left panel **and the interaction loop** — Tour reads stops and
clicks links, Specimen picks from a list and inspects, Debug arms and steps. **Test mode's loop
is *pick from a list, inspect the pipeline*, which is Specimen mode's loop exactly.** What
differed was the list's source and its columns: a data question wearing a layout question's
clothes. Two modes with the same layout, the same right-hand side and the same gestures read as
important in a plan and as noise in the app.

### The report composition argues FOR merging, which is what settled it

`docs/reports.md` calls the three reports load-bearing — survey → *eligible*, fidelity →
*trustworthy*, oracle → *findings* — and that looked like justification for a dedicated
surface. It is the opposite.

**The interesting question is never "show me the fidelity report."** It is the **join**:
*fidelity-green **and** oracle-mismatched*, because `reports.md` makes fidelity-green a
precondition of a mismatch being admissible. **Three views make that join something you do in
your head; one list with filter predicates makes it a query** — which is exactly the "query
axes over the corpus" #53 calls the enabler for everything else.

So the reports do not want three views. **They want to be columns and filters over one row
set.**

### What replaces it

One list widget over **three visible sources** — curated `specimens/`, scratch
`.hrw-bridge/specimens/`, and the 2,626 MSL rows — with **the filter as a prerequisite, not an
enhancement**: 18 files need none, 2,644 do. That is probably the real reason this felt like it
needed its own mode.

**Merge the widget, not the corpora.** Curated specimens have properties MSL rows do not — a
`purpose.md`, a generated trace, System Modeler round-trip intent — and the sources stay
visibly distinct, the same care #53 already required of scratch specimens.

**Filing state does not go in the list.** Unfiled / filed / fixed-upstream is the status of a
finding you intend to send upstream, not a property of a model, and it has a home in
`docs/upstream-issues.md` under the standing rule that Claude never files. The list may *show*
it as a column; the list is not where it is *managed*. **A corpus browser that grows a workflow
becomes a bug tracker.**

### What would prove this wrong

**A question that genuinely cannot be expressed as a filter over the joined rows.** That would
mean something Test-mode-shaped was right after all, and it should reopen #52 rather than be
worked around. Recorded so the signal is recognisable rather than rationalised away.

### The sequencing survives unchanged

#53 said to build the filter *before* deciding whether the modes merge. That still holds — not
because the answer is unclear now, but because **the filter is required either way.** It is the
one piece no decision changes, which makes it the safe thing to build while the rest is cheap
to reverse.

## Parse means "what parsing this file produced" — and will not be scoped

*2026-08-01, Doug.* When the Parse stage was fixed to parse a library model's
declaring file, the payload for a multi-class file turned out to be large:
`Blocks/Continuous.mo` serialises to **~4-5 MB**, most of it classes the reader
did not ask for. Claude raised scoping the tab to the requested class as an
option, in the UI and to cut the fidelity sweep's cost.

**Rejected, and the rule is general.** Doug: *"If 'parse' meant 'what parsing
this file produced' before our code changes, it should continue to mean the exact
same thing after our code changes. So, no scoping to reduce parse payloads or
anything like. I will pay the costs in the UI and during the run of the fidelity
test. As always, we are striving for correctness and accuracy."*

**A stage's meaning is not a performance knob.** Scoping would have made the tab
cheaper by making it answer a *different question* than its name promises, and a
reader comparing Parse to Resolve would have been comparing two things neither of
which was what they thought. That the cheaper version would still have looked
plausible is exactly what makes it the wrong trade.

**Do not re-propose scoping, truncating, or lazily materialising the Parse stage
as a cost measure.** If cost becomes a genuine blocker, the honest moves are to
make the *tree viewer* handle large values better, or to bound the *sweep*, not to
change what the stage contains. Related: `docs/ideas.md` on tree rendering.

## Claude is the primary consumer of HRW's code, and decides its tests and shape

*2026-08-02, Doug.* Setting the purpose of the UI pause, and of testing generally:

> *"My primary testing goal for this project is to provide the verification which you
> declared earlier that you need to be effective. If you are effective, then we maintain
> feature development velocity. If you are not effective, then this project will grind to
> a halt. So, you will decide what tests you need and when to implement those tests as you
> refactor. … You are the primary consumer of this code. You must do what you need to
> this code to make it work for you."*

**This is a delegation of judgement, not of purpose.** It extends
`feedback-claude-is-the-context-consumer` from `focus.json` to the source itself: Doug reads
HRW's code rarely and by audit, so code shaped for a human reader optimises for a reader who
is not there. Claude picks the tests, the seams and the timing, unasked.

### The limit, stated so it is not quietly overrun

**Claude's effectiveness is instrumental. Doug's understanding is the goal.** Where the two
diverge, understanding wins — the standing rule *"DO NOT optimise HRW to widen test
scope"* is exactly that case already decided, and this mandate does not touch it. A change
that makes the code easier for Claude while making HRW a worse instrument is a bad change,
however much velocity it buys.

### The standard Claude is held to

**Refactor where there is evidence of friction, never where code merely looks large.** The
same rule as *"start from the tour holes"*: items that arrive with evidence are the only
ones whose priority is not a judgement call. Evidence means a defect the structure caused, a
change that could not be made confidently, or a question that could not be answered without
running something.

**Every refactoring commit names the friction it removes.** That is what keeps the delegation
auditable: Doug cannot review 9,562 lines, but he can read a claim and ask whether it is true.

### The evidence on the table as of 2026-08-01

- **The file's size caused defects directly.** `app.rs` at 9,562 lines pushed Claude to edit
  by generated scripts with string anchors instead of targeted edits. That mechanism caused
  attribute theft twice in one day (silently disabling a regression guard), leaked Rust
  escapes into comment text, and produced one blind global replace Doug was right to reject.
  **This is not an aesthetic argument.** It is the editing tax made visible as bugs.
- **105 fields on `App` make blast radius unpredictable.** Threading one new field through
  `FromWorker::Compiled` meant hunting every construction site; changing `source` meant
  tracing by hand whether it fed the compile. That tracing is the tax that slows everything.
- **Reasoning was wrong repeatedly where measurement was right.** *"Fidelity is unaffected"*,
  *"a library model has no file to show"*, *"layout cannot be tested"* — three confident
  claims, all false, all caught by running something. **So the highest-value investment is
  making things cheap to check, not making them pleasant to read.**

---

## 2026-08-03 — The DAE gets a tab, and the node link loses its mandatory sub-view

**The pipeline built a DAE and never showed it.** `StageKind` ran
`Flatten → Structural`, so the artifact the whole chain is organised around — the MLS
Appendix B partition into `x`/`y`/`u`/`p`/`z`/`m` and `f_x`/`f_z`/`f_m`/`f_c` — was the one
thing a tour about DAE construction could not point at. `docs/fixture-tours/dae-construction.md`
had to teach it from its *neighbours*, inferring the count from Flatten's balance check on one
side and Structural's `n_unknowns` on the other.

**This was not the "phase internals" change it looked like.** Doug flagged it as a departure
from depending only on phase-boundary IR, and it is worth recording why it is not:
`rumoca-ir-dae` is a **boundary IR**, exactly like `rumoca-ir-flat`; `Dae` already implements
`Serialize`; and HRW already **held** the value in `cached_dae`. No `crates/rumoca-*` file was
touched. **The whole change was a missing tab** — which is its own small lesson about how a
gap can look structural when it is clerical.

The stage note reports what the tour needs without opening anything:
`2 state(s), 0 algebraic(s), 2 continuous equation(s)`.

**Three guard tests caught the wiring the checklist names**, rather than the wiring being
remembered: `stage_file_names_covers_all_pipeline_stages`, `stage_kind_all_is_exhaustive`
(11 → 12) and `stage_pairs_names_match_stage_file_names` each failed until their system knew
about `Dae`. That is the CLAUDE.md rule *"new pipeline stages must be wired into ALL per-stage
systems"* being enforced instead of merely written down.

### The hole the new tab exposed

`HrwLink::PointAtNode` carried a **mandatory** `SubView`, while `SwitchStage` had carried an
`Option<SubView>` since it was written. The consequence went unnoticed for as long as it did
because nothing had wanted it: **five stages — Parse, Resolve, Instantiate, Typecheck and now
DAE — render one generic tree and have no `SubView` variants at all**, so no
`stage/<Stage>/<SubView>/node/<path>` could name a node in any of them. **The richest noun in
the link vocabulary was unavailable on precisely the stages with the least else to point at.**

`stage/<Stage>/node/<path>` now parses, and `describe()` renders it back. **The four-segment
form is still refused** for a stage with no such sub-view: a link naming a view that does not
exist is malformed, not silently downgraded to "somewhere in the stage" — the quiet-wrong-place
failure a link checker cannot see.

**The checker found this, before the tour was walked.** Every `hrw://stage/Dae/Tree/node/…`
in the rewritten tour failed to parse, and `fixture_tour_links_all_resolve` said so on the
next test run. That is the case `docs/fixture-tours/` exists to buy, and it paid here for the
first time on a link form rather than a typo.

`a_node_link_reaches_every_stage_including_the_tree_only_ones` checks the **property over
`StageKind::ALL`**, not the five known names, so a tree-only stage added later fails the test
rather than quietly inheriting the hole.

---

## 2026-08-03 — Tour prose becomes load-bearing, and curriculum tours split from capability tours

**Doug's instruction:** assume thorough explanations beat terse ones until he says otherwise;
assume **the prose of a tour is load-bearing**, not captioning; and link out to System Modeler
or Wolfram Desktop where those answer better than prose.

**The apparent conflict with the fixture-tour rules is not real, and getting that right is the
whole decision.** Those rules cap **claims**, not **words**. *"Every `**Expected:**` line must
be violable"* exists because a hedged expectation teaches Doug to read expectations loosely —
it says nothing about how much explanation surrounds one. The first `dae-construction.md` was
terse in its *prose* because its *claims* had to be tight; that was a conflation, not a
constraint the rules imposed.

**The rule that did collide is *"one capability per tour, and keep it narrow"*,** whose stated
reason is that the scarce resource is *attention per expectation*. That reason is about
**capability** tours, where Doug's surplus attention produces off-stop findings about HRW. A
curriculum tour spends attention on the **concept**. So `docs/fixture-tours/README.md` now
separates the two kinds, and states what survives in both: **claims stay austere and
trace-sourced however long the prose gets; length is bought with explanation, never with
hedging.**

### The echo-chamber risk, and why it did not block this

CLAUDE.md records that the project's clearest failure was `end_to_end_tour.md`, a solo attempt
at explanation, and that **stored regenerable prose builds an echo chamber a later session
mistakes for fact**. That rule was waiting on evidence of real use, and Doug supplying the
instruction *is* that evidence — the precondition is met, not overridden.

The residual risk is narrow and real: long explanations can launder a plausible guess into the
repository. The existing mitigation fits without inventing anything — **load-bearing claims
carry provenance; untagged prose is a lead, not a fact**. A paragraph that cannot be tagged is
a signal that the explanation has run past what was verified.

### The division of labour between the four instruments

Settled here rather than re-derived per tour:

| | Answers | Uniquely because |
|---|---|---|
| **HRW** | what *Rumoca* did | the only view of this compiler's internals |
| **System Modeler** | what a mature independent implementation does | independence (the oracle), plus actual trajectories |
| **Wolfram Desktop** | what the *mathematics* says | symbolic; the algorithm by hand; the general case |
| **Tour prose** | **why the step exists at all** | purpose is not visible in any of the three |

**The last row is the one not to outsource.** No tool can show why a phase is in the pipeline,
because that is about the problem being solved rather than the artifact produced.

Two stops in `dae-construction.md` were rewritten as excursions on this basis. *"`phi` is a
state"* could only be restated in prose; System Modeler plotting `phi(t)` against a flat `J`
makes it **ostensive**. And *"2 equations, 3 unknowns is not simulable"* invites the reading
*"no solution"*, which is **backwards** — `Solve` returns a one-parameter family, and Wolfram's
own `Solve::svars` warning is an independent implementation reaching Rumoca's `ED001` in
different vocabulary. `docs/fixture-tours/notebooks/dae-balance.nb` carries it, including the
identity **balance = −(nullity)**, which connects the compiler's integer to rank-nullity.

### The defect the rewrite found

**The DAE stage rendered a blank tab for its own failure.** On `UnbalancedShaft`, every stage
*downstream* said "not reached (ToDae failed earlier)" while the phase that actually refused
said nothing — because `flatten_stage` had adopted the `FailedPhase::ToDae` error in 2026-07-29,
correctly at the time, since Flatten was then the last tab before Structural. **The succeeding
stage reported the failure and the failing stage reported nothing.**

`dae_absent_stage` fixes it **additively** — Flatten keeps its copy. The DAE tab now carries
`rumoca::todae::ED001`, the counts, the balance, the `reading` line, and the MLS §4.9 guidance.
`the_dae_stage_explains_its_own_absence` checks the **property**: every stage with no IR must
say something, and the one that failed is not the silent member of that set.

This is the pane-is-a-reporter rule reaching a pane that had already shipped, and it is the
first time a *curriculum* tour found a defect — the mechanism `project-tours-multiply-testing`
predicted, arriving from the direction nobody had aimed it.

---

## 2026-08-03 — Tours can run themselves (the Play button)

**Why:** Doug shared an HRW screenshot on LinkedIn and it drew immediate interest. Explaining
*what a tour is* in prose, to people who have never seen the tool, turned out to be harder than
showing one — so a tour needs to walk itself for long enough to be screen-recorded.

`src/autoplay.rs` is **pure**: `Duration` and `&str` arithmetic, no egui, no `App`, and no clock
of its own — `Autoplay::tick` is *told* how much time passed. That is the whole reason a timing
feature is testable at all. **A schedule that can only be checked by watching it is a schedule
nobody checks**, and the two properties that matter (the run lasts exactly as long as promised;
a stop with more prose gets more time) are plain assertions here and stopwatch work anywhere
else.

### The three decisions that shape a watchable recording

1. **A beat is a link, not a stop.** `dae-construction.md` has 7 stops and ~20 links. Advancing
   per *stop* gives seven jumps separated by stillness; advancing per *link* keeps something
   moving — the tree opens, a node highlights, another highlights — which reads as a
   demonstration rather than a slideshow.

2. **Time is weighted by prose length.** Stops are not equal, and prose length is a crude but
   good proxy now that the prose is load-bearing. A stop that sets up the phase earns longer
   than one that points at a field.

3. **The clock stops while the app is busy.** A `load` beat compiles a specimen. Counting the
   compile against the dwell would spend the budget on a spinner and cut away exactly as the
   interesting frame arrived. `tick` takes a `busy` flag and does not advance.

   **This is the one place the promised duration is deliberately not honoured**, and the trade
   is the right way round: a recording that runs eight seconds long is fine; one that cuts away
   mid-compile is not. `real_elapsed()` reports the true cost.

**Focus pauses the walk, and only its own pause lifts.** An external stop brings Wolfram or
System Modeler forward; a clock still running behind another window would advance HRW while
nobody was watching, and the recording would return to a tour that had moved on. Focus
returning resumes — but a *user* pause survives the round trip, or pressing Pause and then
clicking any other window would silently restart the take. The two pauses are indistinguishable
in `phase()` and must not behave alike, which is why `paused_by_focus` exists and is tested.

**Run length is a picker, not a constant** (30s / 60s / 90s / 3min, default 90s). These are
conventional social-video lengths rather than a measured optimum; the guidance moves and the
judgement is the author's.

### Where the state lives, and who decided

The two fields went on `App` first, and **`app_does_not_regrow_its_field_count` refused them** —
its message asks *"does the new field belong on App, or on the pane that owns it?"* The answer
was `TourState`: autoplay plays *this* tour and means nothing without one. The seam is the one
`TourState` already documents — the pane holds its own world, and `App` keeps the consequences,
since dispatching a beat needs `dispatch_hrw_link` and holding the clock needs `compiling`.
**The ratchet did the design review**, which is what it was built for.

**The prose scrolls with the walk**, proportionally rather than by heading. `egui_commonmark`
lays out its own content and exposes no per-heading anchor, so there is nothing to scroll *to*.
Proportional scrolling drifts when stops differ in length; the stop caption above the pane
covers that, and the alternative was no scrolling at all.

---

## 2026-08-03 — The matching tour, and two more defects in the tool that exists to prevent them

`docs/fixture-tours/matching.md` — three acts on one algorithm, chosen from the corpus by
counting displacement steps rather than by guessing which specimen was interesting:

| Specimen | Frames | Displacements | Act |
|---|---|---|---|
| BouncingBall | 8 | **0** | 1 — greed works |
| ProportionalLoop | 16 | **2** | 2 — greed fails, the algorithm backs up |
| CapacitorLoop | 114 | 34 | 3 — no augmenting path exists |
| TwoLoops / MixedLoop / RcCircuit / Drivetrain | 36 / 42 / 233 / 795 | 12 / 14 / 78 / 242 | too large to walk |

`ProportionalLoop` is **the smallest model in the corpus where matching has to back up**, which
is what makes the Act 1 / Act 2 pair one concept apart — the same design that worked for
`SingleInertia` against `UnbalancedShaft`.

**Act 2's real payload was not planned.** Reading the finished matching showed that **no
equation is matched to the variable on its own left-hand side**: `error = reference -
measurement` solves for `measurement`, `command = controllerGain * error` solves for `error`,
and `measurement = plantGain * command` solves for `command`. Every Modelica introduction says
`=` is an equation rather than an assignment; this is the compiler visibly doing it, on three
lines that each *look* like assignments. That came out of the trace, not out of a plan for the
tour.

### Act 3 needed no instrumentation, because the trace was stale

The scouting note said CapacitorLoop had no matching animation (`structural has_ir=false`), and
that looked like a Rumoca instrumentation job: retain the partial matching on failure. **It was
already retained.** `structural_stage`'s `Err` branch builds the incidence, re-runs
`maximum_matching`, and emits `incidence` + `matching` + `error` via `Stage::recovered` — the
committed trace simply predated that code and nobody had regenerated it.

**A stale generated artifact reads exactly like a missing feature.** The manifest even
contradicted itself in a way that should have been the tell: `structural has_ir=false` while
`initialization`, `events` and `solve_lowering` all had IR, which cannot happen if the pipeline
really stopped at structural. Regenerating cost one command and saved a Rumoca change that was
not needed.

### `frame_index` was wrong twice, in the same session, in the same way

The tool exists so a tour author does not guess a frame number, because **a wrong-but-valid
index resolves fine and lands on the wrong step, and no link checker can see it**. It was
committing that error itself, twice:

1. **Off by one.** It printed 0-based indices and closed with *"Frames are 0-based here and in
   `hrw://…/frame/<n>`."* Links are **1-based** (`parse_hrw_link` does `checked_sub(1)`, so the
   number matches the on-screen counter). Every link written from its output pointed one frame
   early. Fixed by removing the arithmetic rather than correcting it: it now prints the
   fully-formed link under each frame, through `app::frame_link`, which
   `a_frame_link_round_trips_through_the_parser` binds to the parser.

2. **Wrong names.** It printed `mat.equation_names()` — `f_x[0] (top-level model equation)` —
   but `MatchingAnimation::from_incidence` stores `mat.equation_texts()`, so the animation
   labels that equation `error - (reference - measurement)`. An author quoting the tool wrote an
   expectation naming **a string that never appears on screen**, and the walk would fail on a
   stop where nothing was wrong. Caught by auditing the drafted tour against
   `matching_anim::step_description` rather than by trusting the tool.

**The pattern worth keeping:** both were found by checking the tool against the *rendering path*
before walking anything. An authoring aid that is confidently wrong is worse than none, because
its output is trusted precisely where the author has no independent knowledge — and neither
fault could fail a test, since both produce links that parse and resolve.

---

## 2026-08-03 — Four attempts at one scroll, and why measuring ended it

The autoplay scroll took **four tries**. Recording the sequence because each failure
was a *different* wrong idea, and the last one is a rule rather than a fix.

| # | Approach | Why it failed |
|---|---|---|
| 1 | `fraction()` — the **clock** | Advances every frame, so the prose crept continuously. Worst under a deliberately paused animation. |
| 2 | Beat **ordinal**, `index / (n-1)` | Constant distance per beat regardless of text between them. A stop with seven links and one with a single link moved the page equally. |
| 3 | **Character offset** over the document | Rendered height per character is not constant: prose wraps in a narrow panel, a code block does not. Compounded by multiplying the fraction by the scroll *range* rather than the content height. |
| 4 | **Measure it** | Split the markdown at the link's line, render both halves, and read the cursor between them. Exact by construction. |

**Ideas 1–3 were all estimates, and the third was wrong in both directions at once** —
which is what finally made the point. A constant can correct a bias; nothing corrects an
estimator whose error changes sign with the content. **When a position can be measured,
measuring is not the expensive option — it is the only one that terminates.**

This is the second instance of the rule the LHS-divider episode produced ("the sixth
attempt came from instrumenting rather than theorising"), reached from the other
direction: there the fix came from *observing* the running app, here from making the app
*report its own geometry*. Same principle, and `source_view.rs`'s
`source_scroll_offset` was already the worked example — a widget's own state is a number
the app can keep, and a number can be asserted on.

### The other half: two clocks, not one

`fraction()` (time) and `travel_t()` (position) look like the same quantity and are not.
The progress bar tracks time; the text tracks the beat. Two of the four failures came
from conflating them — attempt 1 directly, and the *"the link is not shown during the
compile"* bug because the travel ran off `in_beat`, which is deliberately frozen while
busy. **When the reader is shown the link** and **how long the beat lasts** are separate
questions; `since_dispatch` answers the first and runs regardless of `busy`, so the text
leads and the right-hand side follows.

### What Doug's reports were worth

Every one named the symptom precisely enough to distinguish the causes: *"the scrolling
never pauses"*, then *"advanced by a constant number of tour prose lines"*, then *"the
link which caused all of the changes on the RHS is not being shown … scrolls to a
position below the link"* — that last one was **two bugs in one sentence**, and reading
it as one is why attempt 3 shipped. **A report that separates its symptoms deserves a fix
that separates its causes.**

---

## 2026-08-04 — "Reveal identifiers" deleted, and the rule it leaves behind

> **A view option must not mutate state the user owns.**

Doug, walking `dae-construction.md`: *"if I check the box to reveal identifiers, I can't
uncheck the box to restore a tree to the condition it had been in before checking the box."*

### The mechanism, which the code had half-noticed

`CollapsingHeader::default_open` is ignored once egui has remembered a header's state, so the
toggle used `open(Some(true))` — which **writes** *open* into that memory. Unticking therefore
returned **control** and not **state**: you could collapse things again, by hand, one at a
time, with no record of which had been closed before. `tree.rs` even said *"an explicit mode
the user turns off to get control back"* — accurate, and it never noticed that control is not
what the user wanted back.

**A checkbox promises reversibility.** This one was a one-way door in a toggle's clothing, and
that mismatch is the defect independent of whether the feature was useful.

### It was already recorded as failed, twice, and shipped anyway

- `app.rs` — *"'Reveal identifiers' tried to solve this by expanding every path that leads to
  **any** trackable name — which surfaces N nodes to reveal one, making the haystack bigger."*
  Follow → jump-to-match replaced it.
- `tree.rs` — *"which is exactly how 'Reveal identifiers' failed: the node was revealed and the
  user still could not find it."*
- A third site names it as the anti-pattern to avoid: releasing forced-open headers after a
  jump, so as not to repeat *"the 'Reveal identifiers' complaint all over again."*

**Three passes routed around it and none removed it.** That is the finding worth keeping: **a
comment saying "X failed" is not the same as deleting X**, and a superseded control left on
screen still costs the user a wrong turn. Doug's report is the third record of this defect and
the first from use.

### What went, what stayed

Gone: the checkbox, `App::expand_trackable`, the `FrameIntent` round trip, `TreeOptions::
expand_trackable`, and `collect_trackable_ancestors`. `force_open` **stays** — `jump_to` still
needs it, for exactly one frame, which is the rationing the rule implies.

Kept: the identifier **count**, now a plain label that also says what to do
(*"right-click an underlined value to follow one"*). It is a fact about the model, it costs one
line, and it was never the part that misbehaved.

`MAX_APP_FIELDS` lowered 58 → 57. **A ratchet only ratchets if removals tighten it**; leaving
the bound would bank a free slot for the next field to take without argument.

### Where the rule applies next

Anything that "shows more" by **forcing** rather than **filtering**. A filter is a rendering
choice and is reversible for free; a force writes into state the user owns and cannot be undone
without snapshotting it. If revealing identifiers is ever wanted again, it should hide
non-matching rows rather than open matching ones.

---

## 2026-08-04 — Accuracy is a precondition of the charter's purpose, not a property of its tooling

**Doug, after a day spent removing fictions from the log and UI:**

> *"My top priority continues to be education. HRW is merely a tool to help me learn. In order
> for me to learn about Rumoca, HRW must accurately represent Rumoca. That is why we've
> invested so much time and effort in fidelity testing. However, today I realized that although
> HRW had been faithfully representing Rumoca's IR, HRW had been using fictions in its logging
> and in its UI."*

He asked the diagnostic question directly — *why did you implement fictions?* — and proposed a
hypothesis: that beginning the project on Rumoca's public API, and instrumenting Rumoca only
grudgingly afterwards, had left a standing preference for an HRW-side workaround over a
compiler change. **The hypothesis is substantially correct and is not the whole cause.** Both
halves are recorded, because a partial diagnosis would have produced a partial fix.

### Cause 1 — a cost asymmetry, exactly as Doug guessed

Every change to a `crates/rumoca-*` file carries a checklist: additive, observation-only,
semantics-preserving, upstreamable, clippy-clean under `[workspace.lints]`, committed
separately for a clean cherry-pick. Every change inside `hrw/` carries none. Each rule is
individually right; **their cumulative effect is that when two paths reach the same pane, the
ungated one wins.**

The decisive evidence is what happened when the ambiguity was removed. Doug: *"we can make
rumoca api changes as necessary — it is much better to defend a rumoca api change to the repo
maintainers than to defend replays."* **Every replay in HRW was replaced by capture scopes in
about two days.** Nothing technical had blocked them. They were **unpriced, not difficult.**

### Cause 2 — the constraint forced the replay; it never forced the silence

Before HRW moved in-workspace, Rumoca's public API exposed each phase's *result* and not its
*process*, so showing an augmenting path meant re-running matching against the IR. **Given that
constraint the replay was the only way to show the algorithm at all, and it was faithful.**

**The fiction was that HRW never said it was a replay.** A pane labelled *"HRW re-ran matching
to show this; Rumoca's own run is not observable through the public API"* would have been true,
equally educational, and would have applied visible pressure to the exact gap that was later
closed. **No API ceiling forces silence about the ceiling.** This is why the rule adopted today
is about the **label**, not the mechanism.

### Cause 3 — the fidelity programme verified the noun, and its success felt global

F1-F9 asked *is HRW's representation of the IR what Rumoca produced?* — 2,626 models, 2,614
green, zero violations. Every fiction removed was about a **verb**: which phase ran, in what
order, nested inside what, what it declined to do, whether it ran at all.

**Not one of those checks could have caught a single fiction.** A fabricated BLT block is
well-formed, round-trips through JSON, and resolves every path. A replay is *by construction*
indistinguishable in its output — that is what makes it a good replay. The "DAE pipeline"
bracket was a string in a log no F-check reads.

**The hazard is the confidence, not the gap.** A corpus-scale zero makes *"is HRW faithful?"*
feel answered when the answer given was to a strict subset. This is the must-fire rule's own
failure mode — observers that look like they work — operating on a whole verification
programme rather than a function. Recorded in `fidelity-plan.md` as a scope table, and cited
from `CLAUDE.md` so the split travels with every citation of the sweep.

### Cause 4 — a schema demands to be filled

Every stage has a tab; every tab has subtabs. When the compiler produces nothing, the pane has
a **hole**, and a hole reads as a bug in a way a wrong number does not. The low-resistance move
is to fill it. **This pressure is independent of the API question** — unrestricted access to
every Rumoca internal would not remove it — which is why "state the absence" is written as a
rule and not left to judgement.

### Cause 5 — there was no rule to violate

`CLAUDE.md` forbade *missing* reports (must-fire), *unchecked* claims of absence, and
*misidentified* things (no heuristic name-matching). **Nothing forbade invented content.** So
no fiction ever felt like a violation: each was written as *"here is a way to show him this"*,
and HRW's tests check data while the falsehood lived in what the pane **claimed**.

### What was adopted

- **Charter Decision 7 — Accuracy**, amending to v1.2. The first decision to state a **rank**
  against the others. It sits in the charter rather than a rules file because §1's central
  proposition is a *proxy claim*, and **the proxy holds only while the observatory is
  faithful**: a distorting instrument does not slow the bet down, it silently substitutes a
  different subject.
- **A new first rule in `hrw/CLAUDE.md`** — nothing HRW shows may be invented, with the three
  corollaries (absence stated, derivation declared, log describes what happened) and the
  noun/verb trap named so it is recognisable in a new dress.
- **A rank 0 in `tech-debt.md`**, above "anything that forces Claude to guess". **A gap is
  recoverable and a fiction is not**: a gap sends Doug to ask, a fiction sends him away
  satisfied and wrong, with nothing to prompt a second look.
- **Root `CLAUDE.md`** states the inversion directly: when HRW cannot observe something, the
  answer is to instrument Rumoca — never to approximate, re-run or invent it.

### What was deliberately NOT done

**The fictions are fixed and the gap that allowed them is not**, and no attempt was made to
close it today. Verb claims are protected by roughly a dozen assertions in `worker.rs`, all
written where a fiction had already been found. Logged in `tech-debt.md` with the shape worth
exploring — **provenance as data on the pane rather than an implicit fact about which branch
built it**, which would let one test cover the class instead of one test per fiction. **Do not
read the fictions' removal as the debt being paid.**

---

## 2026-08-05 — HRW is refactored for Claude's comprehension, not a human's

**Doug, after reviewing why the three complexity lints were declined:**

> Undoubtedly, that lint rule is motivated by the need to keep functions small enough that human
> beings can comprehend and maintain functions. For HRW, no human being has yet needed to
> comprehend or maintain any functions. Instead, at least so far, you have been doing the
> comprehending and maintaining. … We will refactor HRW functions when doing so improves your
> ability to comprehend or maintain those functions, or will improve your ability to test those
> functions and keep them correct.

**This settles a question the UI pause left open.** `ui-pause-plan.md` recorded that *"the claim
that `app.rs`'s size causes editing defects is unproven either way"* and named the honest test as
whether `ui-findings.md`'s R-series stops recurring. The policy above **replaces the metric**:
the question is no longer *is it big* but *does it degrade the one reader it has*.

### What the evidence actually shows, measured the same day

**Length bit twice this week, and both times the cause was local context at the edit point:**

- The `Provenance` enum landed **between `#[derive(Clone, Default)]` and `struct Stage`**, so the
  derive applied to the enum. Editing a region not read in full.
- `events_stage` hit a borrow error after a match was restructured without seeing that `json` was
  moved in the arms.

**It did not bite where the lint would have fired.** Roughly eight edits to `compile_target`
(**1,085 lines**, six times the lint's threshold) across trace routing, log nesting, bracket
naming and provenance — no comprehension failure. It is linear and heavily commented.

**So length is a weak proxy for what actually degrades Claude**, which is (a) whether the whole
unit around an edit point is visible, and (b) whether there is a callable seam. `compile_target`
is hard to *test* because it takes `&mut self` and emits through a closure. **Not because it is
long.**

### The caveat that keeps this honest

**Claude is a poor sensor for his own comprehension failures.** Both defects above were caught by
the **compiler**, not by Claude noticing confusion — so "Claude reports he can maintain it" is
weak evidence and must not be the whole basis.

The reliable signal already exists: `tech-debt.md`'s **trigger 2, code that has produced defects
only a human caught.** If a function begins producing defects Doug finds and Claude does not, the
criterion has fired whatever Claude reports about comprehending it.

### Scope, and the condition for revisiting

**`hrw/` only.** The `crates/rumoca-*` instrumentation stays under `[workspace.lints]`, complexity
lints included, because it is offered to human maintainers *now*.

**The condition that changes this: a human needing to read HRW.**
`docs/upstream-strategy.md` orders deliverables by their cost to accept and puts HRW **last**,
being the only one asking for maintenance burden. The day HRW is offered upstream, human
comprehension stops being hypothetical.

---

## 2026-08-05 — the human reader is Doug, and the policy is two-tier

**Amends the same day's decision above**, which said HRW is refactored for Claude's
comprehension. Doug named the future in which a human reads HRW as **definite, not
hypothetical** — and it is him, in two scenarios that pull opposite ways.

### Scenario 1 — he reads to understand and asks Claude

> *"I will need to gain a rough understanding of all of this HRW code which you have written.
> When that happens, I will likely ask you questions about the HRW code here in this
> conversation. … so long as you can answer my questions about the code which you wrote, then
> all will be well."*

**The rule this produces binds Claude, not the code.** Its one real consequence: **the rationale
must live in the repository, not in the conversation.** A comment, a `DECISIONS.md` entry, a
doc — anywhere durable. Code whose *why* exists only in chat fails this rule the moment the
session ends, and no amount of local clarity substitutes.

**This is why the heavy commenting stays**, and it now has a stated purpose rather than being a
style preference: the comments are the answer to a question Doug has not asked yet.

### Scenario 2 — he edits the visualizations himself

> *"Eventually, it will become impractical for me to describe to you the details of
> visualizations which I want. So, for those bits of HRW code, I will likely make changes to the
> code by myself and then request that you comprehend, improve and test the code which I've
> written."*

**Measured surface**: `canvas.rs` (681), `incidence_view.rs` (1,056), `matching_anim.rs` (957),
`tarjan_anim.rs` (870), `spyplot.rs` (594) — the five files with substantial custom painting.
The paint code itself is roughly 800 lines across `incidence_view::ui` (221),
`matching_anim::draw_matrix` (203), `spyplot::ui` (154), `tarjan_anim::draw_graph` (118) and
`canvas::show` (115).

**The barrier for Doug is Rust/egui idiom, not function length.** A 203-line linear sequence of
paint calls is the *comfortable* kind of code for someone with decades of C/C++/Java. What is
hard is closures capturing state, iterator chains where a loop would do, `impl Trait`, and
borrow dances around `&mut Ui`. **Prefer the plain form in these files even when terser Rust
exists**, and comment the egui idiom, because this is where he is learning it.

### The finding that came out of measuring it

**The files Doug will edit are the three surfaces the test harness cannot reach** —
`incidence_view.rs` cells, `spyplot.rs`, and scroll configuration (`tech-debt.md`, "UI testing
debt"). **The code with the weakest safety net is the code about to acquire a second author.**

**The response is not to try to test drawing.** It is to **push logic out of the paint path into
checkable data**, the way `Plot::problems()` and `IncidenceMatrix::problems()` were built on
2026-08-04: a thin renderer over verified data means an edit lands on a surface whose
correctness is visible on screen, while the parsing that fails invisibly stays behind a test.
**Rule: when touching these files, move a computation out before adding one in.**

**Applied to new visualization code and to files as they are touched — not as a campaign.** Doug
said *eventually*.

## Line endings

- **2026-08-07 — `hrw/.gitattributes` pins `* text=auto eol=lf`, scoped to `hrw/`.** Found on a
  second Windows machine: Git for Windows ships `core.autocrlf=true` in its **system** config, so
  a fresh clone converted 2,056 files to CRLF and two tests failed. **Scoped to `hrw/` rather
  than the repo root** because all 41 files stored with CRLF in the index live under
  `crates/rumoca-*` — a root-level rule would put line-ending churn in a PR to CogniPilot, and
  the instrumentation discipline requires upstream cherry-picks to stay clean. A local
  `git config core.autocrlf false` fixes one clone; the attributes file fixes every clone, which
  is the same lesson as the memory store that did not survive the move.

  **The finding worth keeping is not the CRLF, it is the false reason.**
  `app_does_not_regrow_its_field_count` splits `app.rs` on `"\n}\n"` and its `.expect()` reads
  *"the App struct must be closed by a `}` at column 0"* — untrue; the struct is closed and the
  line is `"}\r"`. **A parse that fails for an environmental reason blames the thing it was
  parsing**, sending the next session after a defect that does not exist. Guarded by
  `doc_citations::the_working_tree_is_checked_out_with_lf_endings`, which checks the attributes
  file still exists and then names the real cause.

## 2026-08-08 — the live-trace anchor stays armed between runs on Windows

`app::RELEASE_ANCHOR_AT_SESSION_END` is `cfg!(not(windows))`, gating the five `on_complete`
closures and the safety net in `live_debug_poll`. **Only the first Debug press of a debug session
worked before this**; every later one armed `live_trace.rs:173`, VS Code drew it hollow, and the
algorithm ran to completion without stopping — silently, with the animation reaching "Live (done)"
exactly as a successful run does.

**The cause is a platform fact worth keeping: `cppvsdbg` will not re-bind a breakpoint at a
location the extension removed earlier in the same debug session.** The teardown that created that
situation exists only as an LLDB SIGSTOP/SIGCHLD workaround, and Windows has no SIGSTOP.

**Gated rather than deleted**, because the LLDB rationale is real where LLDB runs, and one constant
with the measurement written above it is cheaper to re-decide than a deletion is to reconstruct.
**Three releases stay ungated** — a `start_live` that failed to spawn, a specimen change, and app
exit — because each ends the breakpoint's *reason to exist* rather than merely pausing it. Leaving
it armed between runs costs nothing: `live_trace_breakpoint` is unreachable outside a live session.

> **⚠ SUPERSEDED THE SAME DAY — the gate was deleted, not kept.** See the entry below,
> *"the LLDB session-end teardown is gone, not gated"*. The paragraph above stands as the
> reasoning at the time; it is no longer a description of the code.

**The diagnosis is worth more than the fix.** Three confident explanations were eliminated by
evidence, not reasoning — `isDuplicate` (killed by the output channel), the safety net firing during
`wait_for_debugger` (killed by reading `live_state`), and the new `#72` tracker poisoning the adapter
(killed by a control: a hand-set breakpoint at the same line bound and hit on every press). **The
control was free and decisive**, because `handleRemove` never touches a breakpoint the extension did
not arm, so it isolates the remove/re-add cycle from the line, the anchor and the session.

**And the regression test was vacuous on the first attempt.** It branched on
`RELEASE_ANCHOR_AT_SESSION_END`, so forcing the gate to `true` took the other branch and passed. It
now branches on `cfg!(windows)` — the platform, not the value under test — and was verified
must-fire by breaking the gate. **A test that reads the value under test cannot fail**, and only
running the break reveals it. See `docs/ideas.md` #74.

## 2026-08-08 — the live-trace frame delay is two-tier, chosen by the app

`crate::live_frame_delay(breakpoint_armed)` returns **150 ms** when a breakpoint was acked and
**20 ms** when none was. `app.rs` picks it and passes it into all five `start_live` functions,
which previously hard-coded 20 ms.

**The sleep in `LiveTrace::push` is the only window in which egui can draw the frame just sent.**
After it, `live_trace_breakpoint` is reached and `cppvsdbg` freezes every thread including the
UI's — so whatever is on screen at that instant stays there for as long as the user is stopped,
and the lag cannot recover by waiting. A 60 Hz vsync interval is 16.7 ms, so a 20 ms budget gave
egui about **1.2 frame periods** to wake, drain the channel and complete a paint, starting from
wherever it was in its own cycle.

**Measured, not theorised** (`docs/ideas.md` #73): stepping `ProportionalLoop`, the screen was in
step at `frame_index` 3 and 12 and **one frame behind at 11**. An intermittent lag is worse than a
constant one — a tour cannot describe it, and the learner reads it as their own mistake. The first
reading was in step and had already been generalised into "Act 5 can promise synchronization";
only a third reading caught it.

**Two tiers rather than one larger number**, because the delay also applies when no breakpoint is
armed, and there nothing pauses: the sleep is pure wall-clock. At 150 ms a thousand-frame
`Drivetrain` trace would sleep for two and a half minutes with nobody watching any single frame.

**The app chooses, not the animation.** Only `app.rs` knows whether the handshake was *acked*, and
`#71`'s rule is that a timeout is not an ack — a session that believed it was being stepped when it
was not would pay 150 ms per frame for nothing.

**The test asserts a margin, not the number.** `a_stepped_session_clears_a_vsync_interval_with_margin`
requires at least four vsync intervals, because pinning `== 150ms` would pass for a value that had
drifted back under the interval by some other route. Both tests were verified must-fire by setting
the stepped delay back to 20 ms and watching them fail.

## 2026-08-08 — the breakpoint ack carries a verdict, and "cannot say" is one of them

`BreakpointAck` replaces a `bool` with four variants: `Armed`, `NotArmed(reason)`, `Unreportable`,
`Pending`. **`replied()` ends the handshake; only `is_armed()` licenses the claim.** The extension
answers one question -- *does an ENABLED breakpoint now exist at every requested line?* -- rather
than the old `{"acked": true}`, which meant "I read your request" and which HRW consumed as
"a breakpoint exists".

**`#74`'s fix is what made this urgent.** Leaving the anchor armed between runs means every Debug
press after the first correctly arms nothing, so the ack's least informative case became its
routine one. A second bug surfaced while fixing it: `isDuplicate` never checked `bp.enabled`, and
disabled breakpoints stay in `vscode.debug.breakpoints` -- so one click of *Disable All
Breakpoints* reported a dead line as covered, acked true, and ran to completion in silence.
`isDuplicate` is deleted; `findExisting` returns the breakpoint so the caller can read the flag,
which a bool could never express.

**`Unreportable` is Doug's call** (*"honesty matters. Loud crashes are better than silent or
dishonest bugs"*). Reading a legacy ack as armed reinstates `#71`'s fiction; reading it as a plain
failure blames the wrong thing and silently breaks live trace against a stale build. It gets its
own message naming the fix. **Not a hypothetical branch** -- it is exactly the state this machine
was in for twelve days, because `git pull` runs no `tsc`, and under the old ack that build was
indistinguishable from a working one.

**The decision logic lives in `vscode-extension/src/arm_verdict.ts`, which imports no `vscode`**,
so `node --test` reaches it. Same move as `debug_state.ts`, same reason: `extension.ts` imports
`vscode` and cannot be tested at all. `extension.ts` keeps only the mapping from
`vscode.debug.breakpoints` into plain records, and the VS Code calls.

**Partial success is failure, and an empty request is not vacuously satisfied.** One dead line
sinks a request that armed another, and "every one of zero lines is armed" is precisely the
true-but-useless answer this change exists to remove.

Verified must-fire by removing the `enabled` check and watching four TypeScript tests fail.

## 2026-08-08 — the LLDB session-end teardown is gone, not gated

`RELEASE_ANCHOR_AT_SESSION_END` lasted a few hours. Doug, on being told what it was: *"you
mentioned some macOS cruft being in our code. Do we need that? If not, eliminate it."* It is
deleted, and with it the `on_complete` parameter on all five `start_live` functions — its only
purpose was calling the release — and the `LiveState` argument to `live_debug_poll`, which was
read for nothing else once the safety net went.

**It was never macOS cruft; it was pre-migration cruft.** The SIGSTOP work landed 2026-07-24
(`0270968a`) under **CodeLLDB**, before the 07-27 move to `cppvsdbg`. **There is not one mention
of macOS anywhere in this repository's docs.** Naming it correctly matters, because "macOS
support" sounds like a portability commitment and "a workaround for the debugger we stopped
using" does not.

**Three reasons deletion beat gating**, reversing the same day's earlier decision:

- **Nothing tests the LLDB path.** A `cfg`-gated branch no CI job and no machine ever compiles is
  an untested claim, and this repository's rule is that such claims rot silently.
- **It is the mechanism that destroyed the feature.** A disabled copy of the code that caused the
  bug is an invitation for its return.
- **It removed a branch from the regression test.** While the release was gated, the test had to
  branch too — and its first draft branched on *the constant itself*, so forcing the gate took the
  other path and passed. The gate's existence is what created that trap; deleting it retires the
  whole class. The test now asserts unconditionally.

**What survived, deliberately:** `OutputCapture`'s `#[cfg(unix)]` arms in `worker.rs` are paired
with `#[cfg(windows)]` arms — a portable abstraction, three small functions, not cruft.
`main.rs`'s Linux Wayland/X11 probing is flagged to Doug rather than removed unasked.

**And the sweep found something worse than the cruft: two `hrw/` citations inside upstream-bound
crates.** `live_trace.rs` pointed at `hrw/docs/windows-migration.md`, **deleted in `77754d61`** —
a dangling cross-repo pointer in code destined for CogniPilot, naming a directory upstream does
not have. `pre_lowering.rs` pointed at `hrw/DECISIONS.md`. Both removed, in a separate commit so
the cherry-pick stays clean. **`doc_citations` cannot catch these** — it scans HRW's tree, not
`crates/rumoca-*`, which is a real gap in a rule the project relies on.

## 2026-08-08 — tour line numbers are generated from the source, not transcribed

`matching_ledger.rs` derives the emit site of every `MatchingStep`, the per-frame recursion depth,
and a full ledger per specimen; `examples/gen_matching_reference.rs` writes them to
`docs/compiler-phases/phase7_structural_analysis/matching-live-reference.md`; and
`the_generated_reference_is_current` compares disk against a fresh generation. Same
generate-and-compare shape as `tour::catalogue`, and for the same reason: **a checker that
reimplements what it checks drifts from it.**

**The problem it closes is one `CLAUDE.md` already names** — tours quote line numbers, nothing
compiles a Markdown table, so they go stale silently and a learner following one is simply
confused. Until now the only thing keeping that table honest was Doug stepping a debugger.

**Three quantities turned out to be derivable** that had each cost a walk: emit sites (scanned from
source, attributed to the `emit_matching_frame(` **call** line — the line a stack reports), depth
(recovered from the step sequence, since `TryDisplace` descends and `DisplaceOk`/`DisplaceFail`
return), and the ledger itself (the real traced algorithm re-run over the specimen's *recorded*
incidence from its notebook trace — no compile, no MSL, so it stays in the fast suite).

**The derivation is pinned against measurement, not against itself.** Both debugger walks are
hard-coded as the oracle for the depth derivation, and the generated `TwiceDefined` ledger must
reproduce the nine frames Doug stepped. A derivation checked only against its own output is the
vacuous test this project hit the same morning.

**Verified must-fire** by shifting `matching.rs` two lines: every emit site moved and the test
failed. Its message reports the **first differing line** rather than both documents — a whole-file
`assert_eq!` printed 6 KB to say one number changed, and a failure nobody can read is a failure
nobody acts on.

**`maximum_bipartite_matching.md` stopped carrying the numbers.** It keeps only the two properties
that are about the algorithm rather than about lines: that `TryEquation`/`EquationFailed` are
emitted outside `augment_traced`, and that `DisplaceOk`/`DisplaceFail` share one emit so a line
number cannot tell you which occurred. **A number written in two places goes stale in one of them**
— `EquationFailed` was published as 137 when the call is at 133.

**The boundary, stated because it will be tempting to forget:** generation replaces what is in the
source. It does not replace what the walks learned about the *instrument*, it cannot represent the
two `augment_traced:243` give-ups that emit no frame at all, and it cannot tell whether a tour's
promised rhythm survives a human. Three confident claims were falsified by Doug walking that day,
and a test written from the same wrong model would have agreed with all three.

### 2026-08-09 — `architecture.md`'s derived numbers are generated into marker-delimited regions

**The problem, found on a familiarisation read.** `architecture.md` is marked 👤 in
`docs/README.md` — written for Doug and for Rumoca maintainers — and `docs/README.md` states in
the same table the rule it was breaking in twenty places: *a 👤 document states facts it does not
own by reference, never by transcription.* **Every one of its twenty module line counts was
understated, several by more than 3×** (`app.rs` cited at "~3,850" against 12,570; `worker.rs`
called "the largest module" when it is the second). Worse than any count, **the pipeline it
described had ten stages and was missing `Dae`**, added 2026-08-03 — so the document showed the
chain jumping Flatten → Structural with the phase they both depend on absent, which is exactly the
fiction `worker.rs` had already been corrected for in the *log* on 2026-08-04.

**Same failure as the deleted `end_to_end_tour.md`** — prose carrying a number nothing checks.
`doc_citations` verifies cited *paths* resolve; nothing could see a cited *count* drift.

**The shape is `tour::catalogue`'s, with one deliberate difference.** Generator in the **library**
(`src/arch_doc.rs`) so `architecture_regions_are_current` checks the same code that writes the
file; thin `examples/gen_architecture.rs`; generate-and-compare test naming the command. The
difference: `CATALOGUE.md` is generated *whole*, which works because every word of it is derived.
`architecture.md` is 1,900 lines of hand-written reasoning, so regenerating the file would destroy
the part worth having — hence **three marker-delimited regions** (`pipeline-stages`,
`module-sizes`, `app-field-groups`) rewritten in place, prose untouched.

**A missing marker is an `Err`, never a silent no-op**, because the alternative is the
stale-negative trap in a new dress: a splice that skipped a region it could not find would leave
the stale numbers and report success, and the currentness test would then pass on a document the
generator had never edited.

**The stage roster reads `StageKind::ALL` itself**, not a text parse of it — and publishes all
**three** namings per stage (`name` / `slug` / `log_name`), whose divergence once made two stages
describable in a capture and unreachable by the link built from it. Module sizes are **scanned,
not listed**, so a new module cannot be silently absent. `App` field groups are parsed from the
`// ---- N. Title ----` headers, delimiting the struct exactly as
`doc_citations::app_does_not_regrow_its_field_count` does; the hand-written list they replace
still carried a **Bridge** group that had been extracted and lacked the **Breakpoint pre-warm**
group added after it, **while the count stayed accidentally correct at 15** — the shape of error a
total is powerless to catch.

**Non-vacuity, twice.** `every_pipeline_stage_is_named_in_the_hand_written_prose` reads the
document with the generated regions *stripped*, or it would be satisfied by the generator's own
table; it is the check that would have caught the missing `Dae`, and its doc comment states the
honest bound — strong for compound names like "DAE construction", weak for "Events". `module_sizes`
carries a floor of 30 files, because an empty table is a well-formed table and would read as "this
crate has no modules" rather than "the scan broke".

**Verified must-fire twice, not argued.** Editing `arch_doc.rs` changed its own line count and the
test failed unprompted; then `app.rs`'s row was hand-edited back to the original lie of 3,850 and
the test failed naming the command.

**The test count is deliberately NOT generated.** The document claimed "270 tests" in one place and
"~411 fast / ~59 slow" in another. A generator counts 624 `#[test]` attributes where `cargo test`
reports 549, because `#[cfg(…)]` gates some out — so a derived count next to a suite printing a
different one replaces one stale number with **two live ones that disagree**. The prose points at
the command; the suite owns that number.

Suite 549 fast, 0 failed. Clippy exit 0. The two new files are rustfmt-clean; `hrw/`'s
pre-existing formatting drift is `docs/format-and-app-plan.md`'s separate work and was left alone.

### 2026-08-12 — the left panel's minimum width is points, not a fraction of the window

**Doug, on a 13" laptop:** *"When I drag the vertical divider to the left, the vertical divider
refuses to go left beyond a certain horizontal position. However, the right edge of the LHS content
continues to move leftward as I continue my attempted leftward drag."*

**Reproduced headlessly, which took getting the size right.** The panel has an intrinsic minimum
width set by its own content — the tour-list rows and the autoplay controls — measured at **189–205
points and independent of window width**, because content does not care how big the screen is. The
floor HRW set was `MIN_LEFT_FRACTION` = 15 % *of the window*, and the two only ever agreed by
coincidence:

```text
window 1280pt   15% floor = 192pt   content min ~192pt   agree, no symptom
window  640pt   15% floor =  96pt   content min ~189pt   DISAGREE
```

Below the content minimum the outer rect holds where the content needs it while the inner `Ui` keeps
taking the dragged width. Measured at 640pt wide, tour mode, dragging left: panel frozen at 189.2
while inner went 200.0 → 136.0 → 91.2 → 77.6, **gap growing 21 → 112 points**. *(The divergence is
measured; the exact egui path producing it is not, and the fix does not need it.)*

**Why nobody saw it for three weeks, and it is the interesting part.** HRW runs at `DEFAULT_ZOOM` =
**2.0**, so a 13" 1280×720 screen gives it **~640×360 points** to lay out in.
`the_chrome_stays_on_screen_at_every_width` already tests 1600, 1280, 1024 and 800 — but those are
*points*, and at 800 points the 15 % floor is still above the content minimum. **The defect lives
below 800 points, and until this week nobody ran HRW there.** A width sweep that stops above the
failure region is a sweep that reports the layout is fine.

**The fix:** one `SplitState::width_range(avail)` owning the range, with **two floors and the larger
winning** — `max(avail * MIN_LEFT_FRACTION, MIN_LEFT_POINTS)`, then `.min(max_w)` so a narrow enough
window cannot invert the range. Both the stored-width clamp and `size_range` now read that one
function; they were previously two copies of the same expression, and a floor added to one and not
the other is the next version of this bug.

**A behaviour change worth stating:** at 1280 points the divider's leftmost position moves from 15 %
to ~16.6 %, because `MIN_LEFT_POINTS` (210) exceeds 15 % of it. That is the width the content
actually needs, so the divider now stops where the content stops — which is the whole point.

**Verified must-fire by reverting**, not by argument: with `MIN_LEFT_POINTS` set to 0 the new test
fails with *"640x360 tour=true, pointer at x=160: the panel is 189.2pt wide but its content was laid
out against 136.0pt — a 53.2pt gap"*.

**The test's first failure was its own non-vacuity guard, and the guard was right.** At 500×340 the
panel already sits at its content minimum, so there is no travel to give and the drag legitimately
moves nothing. Requiring movement there was wrong; the requirement is now per-size and stated, so a
synthetic drag that silently misses the handle still fails rather than passing vacuously.

**`inner_width` earned permanence.** It went in as a probe — the outer width was *correct throughout
the defect*, so nothing already recorded could see the divergence. It stays because the regression
test reads it, which is the same reason `fraction` exists: a layout property is checkable only once
the app records the number.

**And a process note, because it nearly cost the diff.** Running `rustfmt` on whole files reformatted
**unrelated pre-existing code** in `app.rs` (the `TourSource::Fixture` closure, the `path_lines`
blocks) — 34 deletions burying a two-line fix. Reverted both files to `HEAD` and re-applied only the
fix, then checked `rustfmt --check`'s *line numbers* to confirm the new code is clean while leaving
`hrw/`'s known drift to `docs/format-and-app-plan.md`. **`cargo fmt` is not a safe incidental step in
a crate that is not yet formatted.**

**This is quantitative evidence for `ideas.md` #77.** At 640 points the tour pane cannot be narrower
than ~33 % of the window, whatever the divider does, because that is what its content needs. The
two-pane split is not squeezable to fit a 13" screen — recorded in #77 rather than acted on, since
the layout design is Doug's call.

Suite 550 fast, 0 failed. Clippy exit 0.

### 2026-08-12 — `DEFAULT_ZOOM` 2.0 → 1.0, because zoom multiplies the display's scaling

**Doug's instruction**, after the divider fix measured what the old value cost him on a 13" laptop.

**The mechanism, from egui's own documentation:**
`pixels_per_point = zoom_factor × native_pixels_per_point`. **Zoom does not replace the display's
scaling, it multiplies it.** So on a Windows laptop at 150 % scaling a 2.0 zoom is an *effective 3.0*,
and a 1920-pixel panel gave HRW **640 points** of layout width instead of 1280.

**2.0 was right where it was written and wrong once the platform moved.** It predates the WSL2 →
native-Windows port (2026-07-27), and under WSLg a hi-dpi panel is commonly reported as
`native_pixels_per_point = 1.0` — so the 2.0 *was* the DPI scaling. Native Windows reports the real
value and the compensation began double-counting, silently, three weeks ago.

**What that one number cost**, both found this same day:

- **The tours were unwalkable on his laptop** (`docs/ideas.md` #77): at 640 points the tour panel
  cannot go below ~33 % of the window, because its content needs ~210 points. At 1280 points that is
  16 %, and the ordinary 40/60 split gives ~512pt of prose and ~768pt of stage view — the regime a
  large display was always in. **#77 is no longer blocking**, and it says so now; the three-pane live
  case survives, since HRW at half width is ~640 points again.
- **The divider defect** fixed in the entry above lived below 800 points, which is why HRW's own width
  sweep never reached it.

**The general lesson, recorded because it is bigger than this constant:** *a UI constant that
compensates for a platform quirk becomes a bug when the platform changes, and it does not announce
itself.* Nothing failed. Nothing logged. The only symptom was "HRW feels cramped", for three weeks.

**A limitation stated rather than fixed, because it is Doug's call.** `App::new` calls
`set_zoom_factor` on **every** startup, and `zoom_factor` is part of egui's persisted `Options` (no
`serde(skip)` — checked in the egui source) — so a zoom chosen with the Settings slider is
**overwritten before it is ever read**. Startup is therefore deterministic, the same property
`clear_persisted_split` protects, but it means the slider is not a durable per-machine preference.
This matters because Doug works across machines with different displays, including one where the
scaling may be under-reported. The fix, if wanted, is to apply the default only when nothing was
persisted. **Advice given earlier in the session — "set it with the slider" — was wrong for this
reason, and the constant's doc comment now records it.**

**Two comments written earlier the same day were corrected rather than left**, since they asserted
`DEFAULT_ZOOM = 2.0` as current: `MIN_LEFT_POINTS` and
`the_left_panel_content_never_detaches_from_the_divider`. The regression test **keeps** its 640- and
500-point cases deliberately: a small window or a raised zoom returns to that regime in one gesture,
and a test pinned to the current default would stop covering the failure the moment the default moved
again.

**Not verified, and it is the part that matters to a reader:** whether the text is comfortable on a
13" panel at native scaling. Claude cannot run the GUI. The layout arithmetic is test-verified; the
legibility is Doug's judgement, and the Settings slider (range 0.75–3.0) is the knob if 1.0 is wrong.

Suite 550 fast, 0 failed. Clippy exit 0 — which covers the binary, where `cargo test` does not.

### 2026-08-12 — the tour pane scrolls horizontally, because a scroll axis sizes its parent

**Doug, after the divider fix:** *"when I switch to tour mode, the vertical divider correctly
repositions… when I open a specimen and then attempt to drag the vertical divider, the divider does
not move. Instead, only the right edge of the LHS tour content moves."* **A second cause with the
same signature as the first, and his wording named it exactly** — it was the tour content, not the
specimen.

**Measured, with the real documents rather than fixtures:**

```text
no tour loaded     panel opens 512pt (the 40% default), drags freely to 213pt, gap ~19pt
real tour loaded   panel opens 899pt and is FROZEN; inner width still follows the pointer
                   (376 → 276 → 226 → 194), so the gap reached 705pt
```

**A vertical-only `ScrollArea` reports its content's full width as the width it wants**, and
`egui_commonmark` wraps neither tables nor code blocks — `the-mathematics.md` has a 178-character
line. So the tour panel's minimum width *became the widest table in the document*, egui sized the
panel to it, and the divider had nothing to give. `ScrollArea::both()` makes wide content **scroll
instead of push**. Wrapping is not the alternative: a Markdown table does not wrap into anything
readable.

**It had also been silently taking 70 % of the window while reporting a 40 % default.** That is a
large part of the cramping on a 13" screen, on top of the zoom.

**Why the regression test written hours earlier missed it, which is the lesson.** It used
`App::test_default` (no tour text) and `test_set_walked_state` (one short line of seeded source), so
**every width in the LHS was small and every drag worked.** A fixture narrow enough to pass is a
fixture that tests nothing about width. The test now **loads `the-mathematics.md` from disk** and
additionally asserts the panel *opens* at ≤55 % — the assertion that names this defect directly, and
the one that fails with *"the panel opened at 70% of the window (899.2pt)"* when the axis is
reverted. Must-fire verified that way.

**A documented claim was falsified, and correcting it matters more than the fix.**
`docs/tech-debt.md` recorded scroll-area configuration as **the third surface `egui_kittest` cannot
reach**, on the grounds that `both()` vs `vertical()` is *"config, not behaviour — nothing observable
differs"*, with three tests deleted for passing on unfixed code. **Every measurement behind that was
correct and every one was taken *inside* the scroll area** — row rects, `content_size.x`, wrap mode.
What differs is **the size of the enclosing panel**, and nobody asked about the container. A scroll
axis is precisely a claim about how a widget negotiates size with its *parent*.

The three deleted tests were still rightly deleted; concluding the surface was unreachable was not.
The entry's own prescription — *"drive a horizontal scroll and observe the offset move"*, still not
ergonomic in `egui_kittest` — was also wrong: the way in was to measure the parent's width, available
the whole time. Corrected in `tech-debt.md` and in `CLAUDE.md` (three surfaces → two), with the
transferable rule recorded: **when a null result is about to become "this cannot be tested", check
whether every probe was aimed at the same level.** Eight days, and it took a user-reported symptom
that named the container.

**One existing test was passing because of the bug.** `a_link_far_down_a_long_tour_still_dispatches`
synthesized a pointer click, which worked only because the inflated 899pt panel made the document
short enough for that link to fall inside the viewport. With the correct width, prose wraps more, the
document is taller, the link is below the fold, and egui does not deliver pointer interaction outside
a scroll area's clip rect. Switched to `click_accesskit`, which is documented as reaching widgets that
are not visible and matches what that test asserts — **dispatch, not reachability**. The pointer path
stays covered by the near-top sibling on a link genuinely on screen, so neither test now depends on
the pane being mis-sized.

**A consequence to expect, stated because it is a real cost:** at 40 % rather than 70 % the tour
prose wraps more, so tours are taller and scroll further. That is the correct trade — the width is
the reader's to choose — but it is a change in feel.

**And a repeat of my own process error, logged because once was evidently not enough.** A `cd` left
the shell inside `hrw/`, so `rustfmt --check hrw/src/app.rs` matched nothing and reported **zero**
formatting findings on a file known to have seven. A tool that silently finds nothing is
indistinguishable from a clean result — the same shape as everything else in this file. Every such
check now carries an explicit `cd` to the repo root in the same command.

Suite 550 fast, 0 failed. Clippy exit 0. Not committed.

### 2026-08-12 — a tour link can resolve and still be wrong; both failures now have checkers

**Doug, walking `connect-expansion.md`:** *"Act 2 describes content which is displayed in the
Flatten → Equations sub tab, yet contains a link for RcCircuit → Structural → Summary, and that link
actually navigates to RcCircuit → Structural → Incidence."* And separately: *"the Connect sub-tour
has this equation text: `f_x[19]  connection equation: src.p.v = R.p.v` but in the Flatten →
Equations sub-tab that equation is shown with `0 = src.p.v - R.p.v`."*

**Two different defect classes, and neither was reachable by any existing check.**

#### 1. Six links named a sub-view their specimen does not offer

`Summary` exists on the **Structural** stage only for a **singular** system — it is the
singular-system explanation. `RcCircuit` is not singular, so the app **refused the link, said so in
the status bar, and left the sub-view where it was**. The reader sees the stage change and the wrong
view, with the explanation in a pane nobody told them to look at. **The code is correct throughout;
the tours were wrong.**

`fixture_tour_links_all_resolve` passed every one of them and was right to: it checks the *grammar*,
and `Structural/Summary` is a real stage plus a real sub-view. Availability is a property of the
**specimen**, which the grammar cannot see.

**Six links, three tours, and a walk found one:**

| tour | link | now |
|---|---|---|
| `connect-expansion` Act 2 | `RcCircuit/Structural/Summary` | `RcCircuit/Flatten/EquationSheet` |
| `blt-ordering` Act 1 | `RcCircuit/Structural/Summary` | `RcCircuit/Structural/SpyPlot` |
| `blt-ordering` Act 2 | `ProportionalLoop/Structural/Summary` | `.../SpyPlot` |
| `tearing` Act 1 | `ProportionalLoop/Structural/Summary` | `.../SpyPlot` |
| `tearing` Act 3 | `TwoLoops/Structural/Summary` | `.../SpyPlot` |
| `tearing` Act 4 | `MixedLoop/Structural/Summary` | `.../SpyPlot` |

**`SpyPlot` rather than `Tree`, chosen from what each act asks the reader to do.** All five of those
acts describe block structure — *"23 blocks and 0 coupled"*, *"two coupled blocks of size 2"*,
*"three blocks, in this order"* — which is exactly what the spy-plot draws, and the tearing report
each one then quotes is in the hover text. It is also **the app's own fallback** for a non-singular
Structural stage (`app.rs`, the default-sub-view block), so the link now agrees with where HRW would
have put the reader anyway. `connect-expansion` Act 2 is the exception: it counts equations *by
origin category*, which is the equation sheet, and Doug had already identified the right pane.

**The prose was rewritten with the links**, because five acts said *"the summary reports"*. Each now
names the spy-plot and says **where to look** — `fixture-tours/README.md`'s second rule, of which
this is the second recorded instance.

**The checker:** `app::tests::every_tour_sub_view_link_is_available_for_its_specimen`. Singularity
comes from the **committed manifest** (`docs/specimen-notebook/<Model>/trace/manifest.json`, whose
per-stage `note` is the same string the app reads), and the verdict from
`App::structural_view_available_from_stage` — **the same function the app calls**, extracted from
`structural_view_available` for exactly this purpose, so the check cannot drift from the behaviour.
No compile required. `Animate` and `AliasAnim` also depend on frames captured at compile time, which
a trace cannot settle, so the predicate returns `None` and they are **counted as unchecked rather
than assumed to pass**; no tour links to either today, and the count says so if one starts to.

#### 2. Quoted equation text was real text from the wrong pane

**Neither string was invented, and that is what made it invisible.** Rumoca stores every continuous
equation as an expression that must equal zero, so the equation sheet prints the **residual** form
`0 = src.p.v - R.p.v`, while the structural report writes a **label** for a human reading a
matching: `f_x[19] (connection equation: src.p.v = R.p.v)`. Both appear verbatim in the trace. The
tour quoted one and sent the reader to the other.

**So this is a provenance error, not a fabrication** — a new species for this repository, which has
so far caught *invented* content (the 2026-08-04 fictions) and *stale* content (the twenty rotted
line counts). Here every string was true and current, and in the wrong place. No spell-check, link
check, or count check can see that.

Act 2 now quotes the residual form, and **the two renderings are explained rather than hidden** —
the act closes by naming both and why they differ, which turns the defect into the lesson that
Rumoca stores residuals.

**Audited the rest:** only `connect-expansion` carried block-form pane text. The other inline quotes
across the nine tours — `0 - (src.p.i + src.n.i)`, the two `Matched: equation 0 (…)` strings — are
verbatim from the traces and were left alone.

**The checker:** `doc_citations::tests::equation_text_quoted_in_tours_matches_the_traces` harvests
every `equation` label and every `equation_text` residual from every committed `structural.json`,
then requires each quoted string in a tour to appear in that union. Eight strings checked today.
**What it deliberately does not do** is verify the string came from the pane the tour points at —
that needs the equation sheet, built from a live `Dae`. It catches invented and drifted text; the
pane attribution stays the author's job, which is precisely why the doc comment says so.

**Both checkers verified must-fire by reverting**, not by argument: restoring `src.p.v = R.p.v`
fails with *"connect-expansion.md:84 residual not in any trace"*, and the link checker fails naming
all six links with the specimen's note quoted beside each.

#### The pattern worth keeping

**A checker that validates *form* will pass content that is wrong in *fact*.** `parse_hrw_link`
answers *"is this a link?"*; the question that mattered was *"is this link true of this specimen?"*
The same gap produced both defects here and the `architecture.md` rot three days ago: in every case
something was mechanically checked and the thing that mattered was one level up from what the check
could see. **When adding a checker, write down what it cannot see** — both new tests do, in the
doc comment, next to what they can.

Suite 552 fast, 0 failed. Clippy exit 0. `CATALOGUE.md` and `architecture.md` regenerated, since
tour text and source sizes both moved.

---

## 2026-08-15 — "Do we have evidence?" — the sites were enumerated by the data, not by Claude

Doug, after the `blocks[]` id fix landed: *"Do we have an evidence-based reason to conclude that
we have fixed all id bugs? Or should we pause and perform an id-focused tech debt sweep?"*

**The honest answer was no, and looking for the evidence produced two more findings inside three
minutes.** That is the whole justification for what was built.

### Why a sweep was the wrong instrument

**Four writers had been found in four attempts** — `incidence.rows`, `matching`,
`blocks[].id`, `blocks[].ids` — each discovered by looking harder after the previous fix had
felt complete, twice because Doug asked whether it was. A fifth (`blocks[].tearing`) turned up
while writing the recommendation. **Manual enumeration was not converging**, and a sweep finds
today's instances while leaving tomorrow's to the same process that had already missed five.

**And the check that existed was partly vacuous.** `an_equation_id_names_the_same_equation_in_every_pane`
asserts on coupled blocks, but it runs on `RcCircuit`, whose `coupled_block_count` is **0** — so
those assertions were code that never executed. The field worked; nothing was checking that it
did. This is exactly the non-vacuity failure the fidelity rules already warn about, arriving in a
test written two hours earlier.

### What was built instead

`lib::unidentified_equation_labels` walks a published stage tree, finds every decorated label
(`f_x[19] (connection equation: …)`), and requires the bare id to be recoverable **from the same
JSON object**. It asserts a *property*, not a spelling: both shapes in use —
`{"equation": …, "id": …}` and `{"equations": […], "ids": […]}` — satisfy it, because what a
capture needs is that the identity is in the node it captured.

**Inverting who enumerates is the point.** A stage that grows a new equation-naming field next
month fails on arrival instead of waiting to be pointed at.

### What it found that a field-name scan could not

- **`blocks[].tearing.residual_equations`** — labels as **bare array elements with no field name
  at all**, which is why a scan for `"<key>": "f_x[…"` was blind to them.
- **`blocks[].tearing.causal_sequence[].equation`**.
- **`index_reduction.json`'s `before.matching[].equation` — 321 of them**, an entire stage writer
  nobody had looked at. That pane could identify none of the equations it named.

`partial_matching_to_json` had `inc.equation_refs` in hand, so that one publishes the
**authoritative** id rather than a derivation.

### Two checks, deliberately not one

- **Fast, over every committed trace** (`tests_equation_identity`, ~0.5 s, no compile) — covers
  every specimen including the coupled and torn shapes `RcCircuit` cannot reach.
- **Slow, over a live compile of `TwoLoops`** (`a_coupled_model_identifies_every_equation_it_publishes`)
  — guards against the traces going stale relative to the writers, **which they had, for seven
  specimens**. It opens by asserting `coupled >= 2` and `torn >= 1`, so it fails loudly rather
  than quietly reverting to the scalar-only path.

### What was scoped around, and written down rather than hidden

Regenerating the notebook to prove the fix exposed that the traces predate the pipeline *and*
that regenerating writes **6,604 machine-specific absolute paths**. Only `structural.json` and
`index_reduction.json` were kept; 85 files were restored. Full account, including why
normalising the path brushes the accuracy rule, in `docs/tech-debt.md`.

Suite 660 passed, 0 failed (full gate). Clippy exit 0, fmt clean. `architecture.md` regenerated.

---

## 2026-08-15 — `git diff` cannot see an untracked file, and two checks built on it read as complete

Doug, reading the VS Code git view after the notebook commit: *"you did not modify files for all
21 specimens… it appeared that you did not modify files for the IncompatibleConnect or the
UndefinedRef specimens."*

Correct, and the reason was a defect. **Those two specimens had never had a notebook trace at
all** — only `purpose.md` — so their first traces were *added* in the preceding commit rather
than *modified* in the notebook one.

### How they landed in the wrong commit

The equation-id work regenerated the whole notebook to prove the fix, then deliberately restored
everything except `structural.json` and `index_reduction.json` to keep the commit scoped. The
restore was built on:

```bash
git diff --name-only -- 'hrw/docs/specimen-notebook/*/trace/*.json'
```

**`git diff` lists modified tracked files. It does not list untracked ones.** Every file of those
two traces was new, so the restore never saw them — and the verification immediately afterwards,
`git diff -- … | grep -c dougd` returning **0**, was blind for exactly the same reason. Two
checks, one blind spot, and the zero read as proof.

This is the shape the whole day kept producing: **a check that covers one of two categories and
gives no sign that a category is missing.** Same as the equation ids, where each equation is named
in three arrays and one had been fixed. `git status --short` would have shown both categories —
untracked files appear as `??` — and it was in fact run, but piped through `head`.

### The consequence that mattered more than the misfiled commit

**Two of 21 specimens had no notebook trace, and nothing in the repository could say so.** The
misplacement is cosmetic; this is not. The notebook is where *"any number about a specimen is
read from"*, and for those two there was nothing to read.

**And the currency test written that same hour had the same hole.** It walks the *notebook* and
skips a directory with no manifest — so a specimen with no trace is not a failure there, it is an
absence, and absences are what that loop is structurally unable to report. Fixed by driving the
coverage half from `specimens/` instead, comparing on the manifest's own `specimen` field (the
notebook directory is named by *model*, which need not equal the file stem). Verified must-fire by
removing a manifest and watching it name the specimen.

**The transferable rule: when a check walks the artefact, it can only find things that are wrong
in the artefact — never things missing from it.** Coverage has to be driven from the source of
truth, in the opposite direction from correctness.

---

## 2026-08-15 — a test armed a breakpoint in Doug's editor, and deleting the file was the bug

Doug: *"During test runs, you are setting a breakpoint in live_trace.rs. But, you are not
clearing that breakpoint when testing is complete."*

**`.hrw-bridge/` is not a fixture directory.** `BREAKPOINT_REQUEST_FILE` is built from
`CARGO_MANIFEST_DIR`, so it is the live bridge of Doug's running VS Code. A test calling
`arm_live_trace_breakpoint` is not simulating anything: the extension's watcher fires and a real
breakpoint appears in his editor, on a line he never chose.

### Why the existing cleanup did not clean up

`live_trace_breakpoint_arm_remove_and_ack` did call `remove_live_trace_breakpoint()` — and then
ended with `fs::remove_file(BREAKPOINT_REQUEST_FILE)`.

**`extension.ts` consumes a request by reading it, acting, and unlinking it.** A request deleted
before its watcher fires is a request that never happened. So arm → remove → delete has an
ordering where the **arm** is applied and the **remove** is discarded, which is the one ordering
that strands a breakpoint. The cleanup looked like cleanup and was the defect.

**Leaving a removal request in place is the correct end state**, and it is what the app already
does: every `remove_live_trace_breakpoint` call site in `app.rs` writes the file and never
deletes it. The extension picks it up on the next watcher event or on its next activation.

### The fix, and why it is a guard

`bridge::tests::DisarmAnchor` — an RAII guard whose `Drop` writes the removal. **The case that
matters is a panic**: an assertion failing between arm and remove is exactly when a stranded
breakpoint would be left behind, and a cleanup line at the end of the test body cannot run then.
`the_disarm_guard_survives_a_panic` drives it through `catch_unwind`.

**Verified end to end, not by argument:** with the bridge cleared, running the test left
`breakpoint-request.json` present; three seconds later the file was **gone** and an ack had
appeared — the extension had consumed the removal.

### One assertion deliberately not made

The first draft asserted the ack file was absent afterwards. It is not HRW's file to promise:
the extension writes it asynchronously, and asserting the absence of something another process
may create at any moment is a flake waiting for a slow machine. A stale ack is harmless —
`arm_live_trace_breakpoint` deletes it before every real arm.

### What the experiment also revealed: the installed extension is stale

The ack came back as `{"acked": true}`, the **pre-#75 legacy payload**. The current source writes
a full `ArmVerdict`. `vscode-extension/out/` was built **2026-08-08 07:35** while
`src/extension.ts` and `src/arm_verdict.ts` were last changed **2026-08-09 18:34**, and
`out/arm_verdict.js` does not exist at all.

**So Doug's editor is running the build that cannot report what it armed** — exactly the case
`docs/ideas.md` #75 describes, live rather than hypothetical. HRW handles it correctly
(`BreakpointAck::Unreportable`), so nothing is broken; but breakpoint arming cannot be *verified*
on that machine until `npm run build` and a window reload. This is the per-machine setup step
`CLAUDE.md` already names, and it had silently not been done.

## 2026-08-17 — the tour hub links both ways, and sorts first

**The friction, in Doug's words:** *"I encountered yet again an annoying bit of friction which
happens when there's a top-level tour which links to subordinate tours. I really want to be able
to navigate backward from a subordinate tour to the top-level tour so that I can then navigate
downward to another subordinate tour. I know that this begs for something like a browser back
button and forward button, but I don't want to use up those buttons for tours as I would probably
prefer to have those buttons for use in the RHS later on."*

`the-mathematics.md` links into ten phase tours; **none of the ten linked back.** So the chain was
a tree walked depth-first with no return edge: every hop between phases meant opening the picker,
in which the hub sat alphabetically at **position 21 of 23**, indistinguishable from its own
children.

### What was built, and what was declined

| # | change | status |
|---|---|---|
| 1 | two `hrw://tour/the-mathematics` back-links per phase tour — after the H1, and in the closing section | **built** |
| 2 | the overview hoisted to the top of the picker, separator beneath | **built** (`TourState::picker_order`) |
| 3 | a dedicated "▲ up" button in the transport bar | **declined** |

**#3 was declined on two counts, and the second is the stronger one.** It costs panel width, and
`MIN_LEFT_POINTS` is already set by the transport bar — the same floor the 13" screen work
(`ideas.md` #77) spent a day lowering. But more: **thirteen of the twenty-three tours have no
parent.** The capability tours and the six `failure-*` tours hang off nothing, so the button would
be dead or lying most of the time it was on screen, and a control whose meaning depends on which
document is loaded is the kind of affordance Doug has to *test* rather than read.

**Doug's reservation of Back/Forward is respected, not worked around.** Those buttons remain
unclaimed for the RHS (`ideas.md` #78). A back-link inside the document is a different thing from
history navigation: it is a fixed edge in the tour graph, and it means the same thing on every
visit — which history does not.

### The `hrw://` form is the whole point, and two tours had the other one

`solve-lowering.md` and `matching-live.md` already referenced the overview, as
`[the-mathematics.md](the-mathematics.md)`. **HRW's commonmark renderer hands that to the
operating system** — it opens a text editor, or nothing at all. In a diff it is indistinguishable
from a working back-link, which is why the checker reports *"a way back that goes nowhere"*
separately from *"no way back"*: they need different fixes and only one of them looks unfinished.

### Why this needed a checker rather than ten edits

**A missing back-link is invisible from inside the tour that lacks it.** Every other tour checker
asks *"is what this document says true?"*, and a document with no way back says nothing false. The
ten tours were internally perfect and the chain was still a dead end at each stop — the same shape
as the Context Bar's omitted background and the notebook's two absent specimens: **a partial
report leaves no gap where the missing part was.**

The property therefore lives across *two* files, which is precisely what nothing checked. It is
also the part most likely to rot: an eleventh row in the overview's table is one edit in one file,
and the second edit is the one that gets forgotten.
`doc_citations::every_tour_the_overview_links_to_links_back` derives the roster from the overview's
own links, so adding a row brings the new tour under the check automatically.

### The ordering was extracted rather than left inline

`TourState::picker_order` returns the ordered tours **and the separator index**, because the
boundary and the order are the same fact and computing them twice is how they disagree. It exists
as a function because the position of a row inside a popup that only exists while open is awkward
to assert, and the ordering is the part that can be wrong — `format-and-app-plan.md`'s rule that
no extraction lands without a test that could not have been written before it.

**The hoist is ordering, not filtering or ranking**, so charter Decision 8 holds: every tour is
still offered, and the hoist encodes a fixed fact about the set (one of these is the hub) rather
than a judgement about which tour is relevant now.

**Both new tests were reverted and checked.** Deleting the hoist prints the tour list with
`the-mathematics` at index 21 — Doug's symptom, in the failure message.

## 2026-08-17 — the tour unit is a stop, and each kind of tour has its own activity

**Doug:** *"The tours are fundamentally important for this HRW project. We have to get the concepts
and names right."* The plan and its full reasoning are
`docs/tour-kinds-plan.md` (later `lab-kinds-plan.md`, deleted 2026-12-23); this is the decision and what it cost.

### The unit is a stop, because the top-level noun is already "tour"

*"'Act' is something that I associate with a theater or movie script."* The association is the
word's origin, and it fights the design: a script's acts are watched, while the README's own rule
says the falsifiable numbers make the reader *"an instrument rather than an audience"*. **A tour
has stops** — importing a second metaphor put two on one job, which is what the template's own rule
2 forbids one level down.

**Nobody had ever chosen it.** `dae-construction.md` shipped with Stops on 2026-08-03;
`matching.md` shipped with Acts later the *same day*, its commit message using both words in
adjacent sentences. The discrepancy stood for thirteen days.

### "Observations" was proposed, and the right half of it was kept

Doug's intermediate proposal. Dropped as the unit name for two reasons: `README.md` already used
*"a list of observations"* for the **failure mode**, and — the same argument that killed "Act" — an
observation is made *after* looking, so naming the unit for its second half drops the prediction.

**What survived is that it names something real that had no word: what Doug produces.** A stop is
the document's; an observation is his.

### Concept, not math, and not curriculum

*Math* is wrong for `solve-lowering` (memory layout) and `connect-expansion` (language semantics).
*Curriculum* was already taken — `CHARTER.md` §4.2 uses it for the seven-arc programme — so the
kind had been borrowing the charter's word for something broader. **Concept removes an overload.**

### The corpus supplied a refinement nobody claimed

Doug: *"each kind of tour might have different activities at its stops."* Counted across 22 tours:
`Predict` is **0** in all 12 non-concept tours and **~1 per stop** in all 10 concept tours;
`Expected` is at **every stop of every kind**.

**So the invariant is `Expected`, not the activity** — a violable claim is what makes a tour a test
rather than an explanation, and `Predict` is merely how a *concept* tour earns one.

**This corrected a framing that was steering work.** Claude had written, two turns earlier, that
the other twelve tours were *"unconverted, not differently designed"*. Zero predictions across
twelve tours **with no gradient anywhere** is a design. Conversions stop at the concept tours, and
`a_tour_predicts_if_and_only_if_its_kind_says_so` now fails in **both** directions.

### The collision was real, was four lines, and three of them the rename created

**The rule: `stop` is a noun only for a tour stop.** The verb is free — *"the compile stops at
Parse"* cannot be misread — which is why 13 of the corpus's ~17 noun uses were already correct.

`matching-live.md` held three (the debugger sense) and `failure-typecheck.md` one that **shipped
ambiguous**: `Stop 4 — Compare with a stop`, whose own table column reads `stops at`. Both
colliding senses already had better words here — **anchor** and **break** for the debugger, *halt*
for the compile — so every fix is a correction rather than a dodge. The live tour also carried a
`Scene 0`, more theatrical than Act; it became `Stop 0`, following `frame-seeking.md`'s existing
one.

**A claim withdrawn:** that the capability tours coexisting with the ⏹ Stop button proved the
collision tolerable. **No tour references the transport bar at all**, so there was never any
contact to be evidence of — arguing from an absence of contact as though it were tested
coexistence.

### Quotations stay verbatim, references update

Twelve lines quote Doug saying "Act" and are untouched forever; 36 surrounding references were
updated. **Editing a quotation so it matches a later rename falsifies the record** this
repository's discipline rests on. `DECISIONS.md` and `CHARTER.md` were not touched at all.

### What was declined

**A bug-report template**, because no instance exists — and it is the first kind whose reader is
**not Doug**, which flips who judges it under the two-audience rule and means his walk cannot
validate one. **Changing `parse_stops`** so Play walks only numbered stops: a real imprecision
(`CATALOGUE.md` lists "What this tour cannot check" as a stop) but it changes autoplay behaviour
and deserves its own decision. **Renaming the ⏹ Stop button**: no contact surface.

### The risk this carries, and its guard

A documented convention can become a checklist Claude writes *to*, and checklist-driven writing
degrades invisibly from the inside. **The checkers verify structure only** — kind declared,
predictions present or absent, an Expected per stop — **and never prose, judgement, or what makes a
stop worth stopping at.** The concept template is frozen at the shape Doug validated by walking it.

**The signal that this went wrong is his report that a tour reads as going through the motions**,
and no test can find it.

### The hub is renamed too — `the-mathematics` → `the-concepts` (same day)

**Doug:** *"Let's rename 'the-mathematics' to 'the-concepts' to be consistent with all of the work
which you just completed."* 45 live references across 19 files, plus the file itself and the H1.

**The tour kind and the hub had drifted apart in the same way the kind and the charter had.** The
kind became *concept* because `solve-lowering` is memory layout and `connect-expansion` is language
semantics — and the hub that routes into all ten was still called the mathematics, so the entry
point contradicted the taxonomy at the first click.

**Two mentions of mathematics inside the tour were deliberately kept**, because they say something
true rather than naming the file: *"compiling it is six mathematical problems"*, and the reading
order note *"if you want more mathematics than the machinery, walk 3 → 4 → 5 first"*. **That
sentence is in fact the argument for the rename** — it distinguishes the mathematical tours from
the rest, which is precisely why the whole set could not be called mathematics.

**`DECISIONS.md` keeps the old slug**, on the rule the Act→Stop rename established: this file
records what was decided when, and the hub really was called `the-mathematics` then. **The old name
is written here so a future grep still finds the trail** — which is the one thing a historical
record owes when a name it uses stops resolving.

Gate: 689 lib + 2 `msl_resolve` green, clippy clean, both generators run.

## 2026-08-17 — a stage reported zero while its own frames recorded four

**Doug, having walked the phase-1 tours:** *"one of the tours was way, way too short: the index
reduction tour."* He asked for a bigger tour. What the investigation found was a **false claim**,
and then something larger behind it.

### The false claim

`index-reduction.md` Stop 3 read *"**zero.** `differentiated_rows` is empty… **The textbook
mechanism was not needed**"* — the tour's most interesting line, in the tour named for the
algorithm that differentiates.

**`Drivetrain` differentiates at least four times.** A test that has been passing the whole time
asserts it against the frames captured from the run:

```rust
let n_differentiated = index_reduction_frames.iter()
    .filter(|f| matches!(&f.step, IndexReductionStep::Differentiated { .. })).count();
assert!(n_differentiated >= 4, "expected at least 4 differentiations, got {n_differentiated}");
```

**`differentiated_rows` does not mean what its name says.** `finish_report` builds it by scanning
the **final** DAE for equations still carrying an `index_reduction:d_dt_for_` origin marker — so it
counts *survivors*, not differentiations. Step 10, `eliminate_trivial`, removes 77 equations and
takes them with it.

**The lesson was built on the field's name rather than its semantics**, which is the same failure
as the `f_x[19]` citation eight days earlier: a real thing, read too quickly, asserted confidently.

### Three facts the corrected stop now carries, and one it cannot

Reading the ten steps closed a second gap. The tour said *"77 eliminations and the demotion steps"*
did the work, which reads as though elimination reduced the states. It did not: **one step demoted
all six** — `reduce_constrained_dummy_derivatives`, named for the dummy-derivative method that is
Pantelides' standard companion. The 77 eliminations are a later simplification of the *equation*
count.

What the stop still cannot do is **show** the differentiations. They are in the reduction
**animation**, which the tour never opens.

### And the thing behind it: the Index Reduction stage is a re-run, and nothing says so

`worker.rs` clones the compiler's DAE and runs **HRW's own funnel** over it —
`index_reduce_for_structural_analysis`, calling Rumoca's `dae_prepare` steps **in an order HRW
maintains**. Its own doc comment is candid: *"HRW mirrors Rumoca's funnel order… re-verify it
against `rumoca-sim/src/solve_lowering/structural_lowering.rs` on a Rumoca pin bump."*

<!-- historical: rumoca-sim/src/solve_lowering/structural_lowering.rs -->

*(The quoted path named 0.9.20 and is kept verbatim: this file is history, and the pin bump the
comment anticipated turned out to be the v0.10.0 rebase, which deleted both the funnel and HRW's
mirror of it. The tag keeps that checkable without editing the record.)*

**The steps are Rumoca's and the data is Rumoca's; the ORDER is HRW's.** Under `CLAUDE.md` that is
a legitimate derived view — *"re-running a phase to observe it is sometimes the only way to see
inside it, and that is legitimate when labelled."*

**It is not labelled.** Neither `reduction_view.rs` nor `index-reduction.md` says the tab is a
re-execution rather than an observation of the compile. So a reordering upstream would leave the
tab looking identical and being wrong, and a reader has no way to know which he is seeing. Logged
as debt rather than fixed in passing, because the honest fix is upstream observability rather than
a disclaimer.

### Who caught it

**Doug, and not by finding an error.** He reported that a tour *felt thin* — an aesthetic
observation, three steps removed from a wrong number — and the investigation it triggered found a
false claim, a misread field, a misattributed mechanism and an unlabelled derived view.

**The toolchain could not have caught any of them.** Every checker in this repository asks whether
a document agrees with a trace; the trace itself said zero. **Nothing cross-checks a stage's
summary against the frames captured from the same run**, which is the gap that let a pane report
zero while its own animation showed four.

## 2026-08-18 — the Index Reduction tab became an observation, and the pendulum ended the story

Four commits, following one report: Doug walked the phase-1 tours and said the index-reduction
one was *"way, way too short"*. The account of steps 1–2 is in the 2026-08-17 entry; this records
3 and 4.

### The mirror is gone

`worker.rs` re-ran Rumoca's preparation funnel on a clone of the compiled DAE, calling
`dae_prepare`'s steps **in an order HRW maintained by hand**. Legitimate under `CLAUDE.md` — a
derived view — but unlabelled, and `updating-rumoca.md` step 3 (re-verify the order on a rebase)
was the only guard.

**It had already drifted.** The real funnel runs `scalarize_equations` first, because
`SimOptions::scalarize` defaults to true and the simulation path takes the default. HRW's copy
never had that step, so the tab was describing a funnel the compiler does not run.

Rumoca gained `prepare_dae_for_structural_analysis_observed` and its two-level sibling
`..._fully_observed`; the pre-existing entry point delegates, so **one implementation** rather
than two that can drift. HRW now watches the real funnel and the copy is deleted.

**Two observers rather than one**, because they differ in volume by two orders of magnitude: the
step observer fires nine or ten times, the inner one fires per candidate, per differentiation and
per demotion. A consumer wanting the funnel's shape should not pay for the animation's detail.

**And `_with_trace` variants are parallel implementations, not wrappers**, so
`the_traced_and_untraced_reduction_agree` pins them. Without it, supplying an observer could
quietly change what the compiler computes.

**Verified rather than assumed:** differentiation counts are unchanged corpus-wide (Drivetrain 6,
GearWithBrake 5, BenchActuator 1), so `scalarize` is a no-op on these specimens. The committed
traces changed in exactly three inspected ways, and no number moved.

**A correction the switch forced upstream:** diffing the new API's output against the mirror
showed the API *losing* two counts the hand-written copy had. `FunnelStepOutcome::Rewrote(n)` was
added, kept distinct from `Demoted(n)` because rewriting a row and demoting a state are different
acts and a consumer showing "n" needs to know which noun it counts.

### `CartesianPendulum`, and what it settled

Built to give the tour a model small enough to differentiate by hand. It answered a larger
question instead: **Rumoca compiles the canonical index-3 DAE and does not reduce it.** Every
funnel step reports zero; the system is left structurally singular with unmatched equation
`f_x[4]` — the constraint `x² + y² = L²` — against unmatched unknown `lambda`, its force.

**Rumoca's index reduction is pattern-based, not general Pantelides.** Its step names each target
a shape, and the pendulum matches none: all four states have derivative rows, and the constraint
is nonlinear in two of them at once. **Every other constraint in the corpus is an alias**, which
is why this was invisible — `Drivetrain` reduces nine states to three without ever needing the
general algorithm.

Filed in `upstream-issues.md` as a question rather than a defect claim, since "intended and
missing", "intended and deferred" and "deliberately out of scope" are all reasonable answers and
the right diagnostic differs for each.

### What the whole chain says about who catches what

**The entry point was an aesthetic report** — a tour felt thin — and four defects sat under it,
none of which any checker was looking for. The toolchain caught none; it caught the
*consequences* once each was named. That is `tech-debt.md`'s trigger 2 in its purest form, and
the trigger fired on dissatisfaction rather than on a wrong number.

## 2026-08-19 — the specimen source pane left app.rs, and enumeration is why the second attempt worked

**`specimen_source_ui` and `SourceViewState` moved to `src/specimen_source.rs`** (397 lines;
app.rs 13,838 → 13,507). The same function had been attempted and reverted hours earlier.

**The difference was method, not effort.** The first attempt rewrote by regex and learned the
shape from the compiler's errors, hitting four obstacles one at a time — a method call rather
than a field, multiline `self` accesses, a mutated parameter, and a local shadowing the
parameter. The second listed all four before editing, then scripted ~90% of the rewrite anyway.
**Three of the four were one-line fixes once seen.** Recorded in `docs/app-split-plan.md` as the
predictor for every remaining rendering function.

**The pane returns `Option<String>` — the clicked identifier — and `App` performs the follow.**
`set_tracked_identifier` is shared with the tree and the equation sheet, so pushing it into the
pane would give the pane a policy it does not own and would cost it the `&mut self` it just shed.

**`SourceViewState`'s nine fields became `pub(crate)`.** The unavoidable price of a state struct
crossing a module boundary, with the `Viewport` precedent; the alternative was leaving the state
behind, which would reduce what app.rs holds without reducing what it declares.

**Two modules, not one.** The plan groups this with `source_map_ui` as a single *concern*; they
ship separately because both already sit inside the ~1,500-line target and merging would have
meant renaming `source_map.rs` in the same commit. Concern is the ordering unit, not the file.

## 2026-08-19 — the equation sheet pane left app.rs, and its justification was found in a comment

**`equation_sheet_ui` moved to `src/equation_sheet_view.rs`** (446 lines, 208 of them tests;
app.rs 12,194 → 12,008). Named `_view` after the `incidence_view` / `reduction_view` precedent —
`equation_sheet.rs` holds the data and is already 1,540 lines, so the pane could not join it
without pushing that module past the ~1,500 target.

**The pane returns `Option<SheetClick>` — `Equation(Option<usize>)` | `Variable(String)` — and
`App` performs both follows.** Two accumulators collapsed into one report, which is sound because
each was set by a distinct widget and egui delivers a press to one widget per frame. The old
`clicked_row: Option<Option<usize>>` conflated *was there a press* with *is the row highlighted
now*; the enum separates them.

**`has_incidence` is a `bool` parameter rather than a computation that moved.** It reads
`stage_views.incidence` and `stages` — two groups the pane never otherwise touches — so passing
the answer costs one parameter where moving the question would have cost two state groups.

**The extraction's justification was already written down in `ui_tests.rs`**, by a session that
had tried to test the sheet and concluded it "belongs with the tests that compile a specimen
behind `slow-tests`". Against a free function taking `Option<&EquationSheet>` the sheet is
constructed by the test, and six of them run in 0.04 s. **The note was corrected in place rather
than deleted** — a comment explaining why something is untestable is a coupling measurement
someone else already took, and that is now the sweep to run next.

## 2026-08-19 — the report sub-view row left app.rs, and its `App` method was a question

**`report_sub_view_row_ui` moved to `src/report_sub_view.rs`** (541 lines, 320 of them tests;
app.rs 12,008 → 11,857). Zero build errors on the first attempt — the second such run, after
`ContextBarState`.

**The row takes a `TabAvailability` struct rather than the predicate that fills it.** Four of the
nine tabs exist only for some models, and `App::structural_view_available` decides — four times,
mid-render. **A press can be deferred to the caller and a question cannot**, because the answer is
needed before the widget is drawn, so the caller answers all four first. That is the inverse of
the callback pattern the four previous extractions established.

**The predicate stayed on `App` for a reason the parameter-list rule does not cover.** Its inputs
are nearly all in the pane's signature, so the rule alone would have allowed the move; what
decided it is that `DECISIONS.md`, `docs/fidelity-plan.md` and `worker.rs` all cite
`structural_view_available` / `structural_view_available_from_stage` by name as the one predicate
the tab bar and the `hrw://` link guard share. **A helper also stays when documents outside the
code name where it lives.**

**The parameter is `&mut StructuralView`, not `&mut Viewport`.** Every access was
`self.viewport.structural`, so the narrowest borrow is one field of one group — the unit is
neither the field nor the group but the smallest borrow that compiles.

**`default_sub_view_for` is a pure function, and separating it exposed an asymmetry.** Only
Summary and Animate are redirected to the spy plot on a stage change, because they are the two
views non-singular Structural does not offer; Incidence and Tree carry over. Ten tests now run in
0.03 s against a hand-built `StageBundle`, on a pane that previously needed an `App`, a worker and
a compiled specimen to reach at all. Two are must-fire and both were probed by reverting.

**A defect found on the way: `apply_pending_view_and_seek` had been carrying this row's doc
comment since `545b4aaa` (2026-08-16)**, having been inserted between that doc block and its `fn`
line. Same trap as the `#[test]` and `#[derive]` orphanings already recorded — the general form is
that anything binding downward is stolen by an item inserted above it. Nothing catches the doc
case; the exact detector ("the orphaned item ends up undocumented") is filed in
`docs/app-split-plan.md`, unbuilt.

## 2026-08-19 — the stranded alias view, found by the extraction that had just landed

**`AliasAnim` was missing from the stage-change redirect list.** Three structural sub-views are
Index-Reduction-only — Summary, Animate, AliasAnim — and `default_sub_view_for` redirected only
the first two, because the Aliases tab was added after that condition was written.

**Symptom, on `RcCircuit`, `TwoLoops`, `ProportionalLoop` and `MixedLoop`** (non-singular, with
non-empty `reduction.eliminations` in their committed traces): choose Aliases on Index Reduction,
click Structural. The selection survived, Structural offers no such tab, so the row drew nothing
highlighted — and the panel rendered the alias view against the Structural report, which carries
no eliminations, producing *"(no alias eliminations in this report)"* for a model with several.
**Absence filled rather than stated**, and no checker here compares a pane's claim against a
different stage's report.

**Fixed twice, deliberately.** `default_sub_view_for` now redirects all three, guarded by a test
that asserts them as a **set** so a fourth such view fails there rather than on screen. And
`App::clamp_structural_sub_view` checks the *result* of all three doors that write
`viewport.structural` — the tab row, the stage-change default and the `hrw://` link guard each had
their own guard while nothing checked the outcome, which is how a door added without its guard got
through. It falls back to Tree and **notifies**: after the first fix there is no known path to it,
so a silent clamp would hide exactly the regression it exists to catch.

**Doug's question is what turned it up.** The asymmetry had been written into the plan as a
*finding* — "only Summary and Animate are redirected" — and he asked whether that was a bug
report. It was not, as written; checking it made it one. **A behaviour described neutrally is not
a behaviour that has been judged**, and the write-up read as though it had been.

## 2026-08-20 — the compile replays get their own cache, and the misfiling was a third lifetime

**`CompileViewCaches` (`compile_caches.rs`) splits four replays out of `StageViewCaches`** —
`reduction_anim`, `connection_anim`, `ic_plan_anim` and `pre_lowering_anim`. The first three were
in `StageViewCaches`; the fourth had been sitting on `App` as `cached_pre_lowering_anim`, cleared
by one hand-written line at compile completion, and the plan had it filed as an *asymmetry to
decide* — "which behaviour is intended is a real question". Doug decided: per-compile, for all
four.

**The struct's own doc was the evidence.** `StageViewCaches` promises *"views derived from a
stage's report, all valid for exactly one stage"*, and that is checkable by reading the build
sites: the eight that stay all call `stages.get(self.stage)` or branch on `self.stage`; the three
that left never mentioned it. Each of the four appears on **exactly one stage**, so its input
cannot vary with the stage. The original 2026-08-02 lifetime measurement found three families and
missed this one — because three of its four members were already sitting inside another family,
wearing its lifetime.

**The behaviour was not a design, and the reason is `reset_for`'s single call site.** It is called
only from `report_sub_view_row_ui`, which draws only on Structural and Index Reduction — so
`built_for` never held any other stage, and the rule actually in force was *"a replay restarts if
you happened to pass through a report stage in between."* Events → Flatten → Events dropped
nothing; Flatten → Structural → Flatten dropped the connection replay. Since
`Playback::recorded` starts at `cursor: 0, playing: false`, the cost was losing your place: paused
on frame 12 of the index-reduction replay, clicking Structural to compare and clicking back put
you on frame 0. **It also removed a way to strand a live session** — a live replay owns the
receiving end of the trace channel, and dropping it mid-run left the algorithm thread pushing into
a closed channel with the armed breakpoint released by nothing.

**`a_replay_keeps_its_place_across_a_stage_switch` drives the real paint path**, and the first
draft did not. That draft set the four cache fields, called `reset_for`, and asserted they
survived — which cannot fail, because they are in a different struct now: it asserted the refactor
rather than the behaviour. The shipped test paints `frame_ui`, walks the IC plan to block 2,
switches to Structural and back, and asserts `(2, 3)`. Must-fire verified by restoring the old
clearing at the row's call site; it fails with `(0, 3)`, exactly the number its message names.

## 2026-08-20 — a stranded sub-view was drawing the wrong phase's animation, and one arm of eight explains it

**`report_ready` was missing from the `StructuralView::Animate` arm of the central panel's
dispatch chain**, and present on the other seven. `viewport.structural` deliberately survives a
stage change (it is a camera), and `clamp_structural_sub_view` returns early on every non-report
stage — also deliberately — so that guard was the only thing between a left-behind `Animate` and
another stage's pane. Because the arm sits above the Events, Initialization and Flatten arms, it
won: choose **Animate ▶** on Index Reduction, click **Events**, and the index-reduction replay was
drawn under the Events tab, with the Events sub-view row above it offering Tree / pre() lowering.

**Third instance of the stranded-sub-view class and the worst-looking.** The alias defect
(2026-08-19) was *absence filled* — a pane claiming a model had no alias eliminations when it had
several. This is **presence substituted**: a correct animation of the wrong phase, under another
phase's tab, with nothing on screen admitting it. The two earlier fixes were both about *which
sub-view is selected*; this one is about **whether the dispatch honours a selection the current
stage does not offer**, which no amount of clamping on report stages could have reached.

**Found by a probe asking a different question.** While splitting `CompileViewCaches` out, the new
test's precondition failed: the IC plan cache was `None` when the pane should have built it. Three
wrong guesses preceded the answer (`nav`, `selected`, `ui_mode`), and the fourth probe printed the
chain's guards. **The lesson is the one already recorded for the divider — instrument rather than
theorise** — with a second half worth adding: *a test whose precondition fails is a finding, not
an obstacle.* The temptation was to fix the fixture until the precondition passed.

## 2026-08-20 — five docs described a deleted safety net, and the guard two of them cited was vacuous

**The stale symbol was `live_debug_lifecycle`**, named by `matching_anim.rs` twice, `playback.rs`
and `tarjan_anim.rs`, each describing a breakpoint-cleanup safety net that was deliberately deleted
on 2026-08-08 (`docs/ideas.md` #74). `app-split-plan.md` counted **four** sites; there are **five**
— `playback.rs`'s test doc describes the same mechanism without naming the function, so the grep
that found the others missed it. **A stale-mechanism sweep cannot be a symbol grep**, which is the
transferable half.

**The plan called this "a question about behaviour" that had to be established before the prose
could be rewritten. It was already answered in the repository, twice**, and needed verifying rather
than establishing: `docs/ideas.md` #74 names the three releases it deliberately left ungated, and
the comment on `App::live_breakpoint_armed` lists the same three. Confirmed against the call sites
— five `start_live`-returned-`None` releases in the `*_anim_ui` panes, two specimen-change releases
(`open` and the `Compiled` reselect branch), and `release_live_breakpoint_at_exit` — plus the
manual `HRW: Clear Armed Breakpoints` for the late-ack case HRW cannot see. **None of the eight
reads a `LiveState`.** That is the whole difference: the deleted net asked the *animation* "is
anything running?", and every surviving release asks the *app* "was I told a breakpoint exists?" —
a guess about the world replaced by a record of what the bridge said.

**And the correction that matters more than the prose: the must-fire guard was vacuous.**
`matching_anim` and `tarjan_anim` each carry a `recorded_animation_reports_no_live_session`, written
after the 2026-07-27 regression in which `live_done` was `false` for two of three views. Flipping
`Playback::recorded` back to `false` and running the fast suite fails **exactly one** test —
`playback::tests::a_recorded_animation_reports_no_running_session`, which reads the flag directly.
**Both purpose-written guards stay green**, because `live_state` returns `Idle` from `is_live()`
being false and never consults `live_finished()`.

**They are kept, with corrected docs, because they hold a real property one layer up**: a recorded
view must report `Idle` or `LiveState::is_busy` disables its Debug button and playback controls
forever. `alias_anim` and `ic_plan_anim` hardcode `Idle`, and `connection_anim` still carried a
hardcoded stub *after* gaining a live path — that is the class these catch. What changed is what
they claim to catch.

**The shape to look for: a test named for a field it cannot see.** Both were written at the view
layer for a defect in a type two layers down, and the abstraction between them (`live_state`
short-circuiting on `is_live()`) makes the flag unreachable. Nothing about the test reads as wrong;
it asserts a true thing and passes for a reason unrelated to its name. **Ask which line of the
implementation the assertion actually exercises** — the same question the ack-path seam turned up
in a different dress, where the property under test belonged to the gate and not the poll.

**`docs/architecture.md` needed no change** and is worth naming as the counter-example: its account
of the live-debug path already says the session end does not release the breakpoint and that the
code which did is deleted. It was updated when the behaviour changed; the five source comments were
not, because nothing links a doc comment to the field whose behaviour it describes.

## 2026-08-20 — the navigation view left `app.rs`, and the two trees' shared options are a defect

**`nav_view.rs`** takes the `else` of `if self.nav.is_empty()` out of `central_panel_ui`
(552 → 484; `app.rs` 12,273 → 12,250). **The branch was on no list** — the `_ui` census, the
coupling table and both "next" boxes enumerate what is *inside* the `if`, and the `else` is their
sibling. The `matrix_panes` rule (*a router is a list; find the member shaped differently*) was
being applied one level too deep: **find the outermost list first, then descend.**

**−23 lines, the smallest reduction of any extraction here, and deliberately not what it rests
on.** It buys eight tests in 0.08 s on a pane previously reachable only by building an `App` with
a worker and pushing a `NavEntry` — the precondition that failed four times during the
`CompileViewCaches` work the same day. And the jump/highlight suppression became **a property of
the pane**, applied over whatever the caller passes, where it had been two `None`s in a literal
that were correct because whoever wrote them was paying attention.

**Two identical seven-field `TreeOptions` literals — 100 lines apart, verbatim comment included —
became `App::specimen_tree_options`.** Neither copy was near the other, so no column-read and no
region scan could have seen the duplication; it took moving one of them.

**And that helper asserted something false, which is the finding.** It hands **both** trees the
specimen's `tracked`, `known_variables`, `declaring_classes`, `variable_lines` and `path_lines`,
so a library class reached by "Go to definition" can be underlined, offered for Follow, and show
*"declared at line N"* naming a line of the specimen's file. **Presence substituted, not absence
filled** — the same class as the stranded `Animate` arm.

**Doug's ruling (2026-08-20): the navigated tree is annotated from the class or not at all**, and
since nothing indexes an MSL class's own variables or source lines, today that means **not at
all**. ~~`nav_view_ui` blanks all five.~~ **Fixed 2026-08-20 — and the edit was not this one;
see the entry below.** The five were the whole of `TreeOptions`, so the *parameter* went.

**Why it hid, which is the transferable half.**
`docs/identity-and-provenance.md` forbids *substring* search deciding identity and prescribes
exact equality modulo one `der(…)`. **All five comply as written.** What they step outside is the
rule's **unstated precondition — that both sides are the same model**, true of everything until
go-to-definition existed. Exact equality across two namespaces is a collision wearing identity's
clothes, and nothing flagged it because the rule it violates was never written down.

**The confirming detail is what the fix does not remove:** `def_index` is per-`NavEntry`, the
class's own DefId table resolved structurally by the worker, and is not one of the five — so
"Go to definition" keeps working *through DefIds* while the name-matched shortcuts go. The
structural route that document prescribes survives untouched, which is the rule working rather
than a coincidence.

- **2026-08-20 — `nav_view_ui` takes NO `TreeOptions`, rather than blanking five fields.** The
  fix above was queued as *"blank the other five"*; counting the struct changed the edit.
  `TreeOptions` has **seven** fields, `jump_to` and `highlight` were already blanked there, and
  five plus two is all of them — so the planned literal was *"ignore this parameter entirely"*,
  and a parameter that is wholly ignored is a lie in the signature. The pane now hands `tree_ui`
  a `TreeOptions::default()` and the caller cannot pass one.

  **Decided on a future field, not on tidiness.** The blanking literal would have ended in
  `..opts`, so an eighth `TreeOptions` field flows straight through to the navigated tree and
  silently re-opens the defect. A blanking literal **fails open** on tomorrow's field; a missing
  parameter **fails closed** — the same class as the `_ =>` arm found inside the live-debug
  cluster. `field_help` stays, and is the exception that proves the rule: it maps a *field name*
  to Rumoca's documentation for that field, so it describes the IR's schema rather than any one
  model.

  **The cost is a deleted test, recorded rather than glossed.**
  `a_jump_target_is_not_honoured_against_a_navigated_class` worked by passing a stage's jump
  target in and cannot be written without a parameter. **A property that moves from a test into
  the type system takes its test with it**; a test that can only be made to fail by re-adding a
  parameter is theatre.

- **2026-08-20 — `egui_kittest` can drive a context menu, and this project had never tried.**
  `node.click_secondary()` + `run_steps(2)` opens `Response::context_menu` and its items are
  ordinary queryable labels. Nine `.context_menu(` call sites existed and **zero** tests had
  opened one. It matters beyond this fix: none of the five annotations changes a tree row's
  *label*, so "🔎 Follow", "📄 Show … in the Modelica source" and "↪ Go to …" are invisible to
  every query-by-label test until a right-click. **An assertion surface that had been treated as
  unreachable** — same correction shape as the `matrix_panes` narrowing of the
  "panes cannot be tested" claim.

- **2026-08-20 — `arch_doc::module_sizes()` recurses, and rows are keyed by path relative to
  `src/` rather than by `file_name()`.** The scan was one `read_dir` with no `is_dir` branch, so
  a module in a subdirectory did not exist to a generated table that prints *"Every file under
  `src/`"* — **scanned rather than listed and silently incomplete anyway**, which is the exact
  failure its own doc comment was written to prevent. Nothing under `src/` had ever had a
  subdirectory, so the bug needed one to exist before it could bite; the queued move of
  `app.rs`'s 5,613 test lines into a submodule is what would have created it.

  **The row key is the decision, not the recursion.** Recursing while still keying on
  `file_name()` names the new module `` `tests.rs` `` — ambiguous on sight, and it **collides
  outright** the moment a second module grows a `tests.rs`, which is the obvious next thing to
  happen. The relative path is unique by construction and reads as a location. It is joined with
  `/` on every platform deliberately: the key is printed into a document a test requires to be
  byte-identical to a fresh generation, and `std::path`'s separator would make that table differ
  by the machine that generated it.

  **`MIN_MODULES` could not have caught this, and the shape is worth keeping.** It is a *floor*,
  so it only ever sees the row count fall; a whole subdirectory going unscanned makes the count
  fail to **rise**. Same class as `recorded_animation_reports_no_live_session` — a non-vacuity
  guard that cannot fire on the change it appears to cover. The scan was split into
  `scan_modules(root)` (recursion, key, sort — no floor) so
  `the_scan_recurses_and_keys_rows_by_relative_path` can run against a temp tree: a test that
  only becomes meaningful once someone happens to create a subdirectory is not a guard. Its
  equal-line pair (`bbb.rs`, `zz/aaa.rs`) makes **one** assertion fire on all three regressions —
  dropping the recursion, keying on `file_name()`, and tiebreaking on the old key. Both were
  verified by perturbation.

- **2026-08-20 — `RUST_TEST_THREADS = "1"` moves from prose into `.cargo/config.toml`.** The
  parallel harness **deadlocks** this suite: two tests race on process-global state —
  `worker::OutputCapture` hijacks fd 1/2 for the whole process, and `focus.json` is a fixed path —
  and the test binary then sits at 1–2 GB with **frozen CPU time**, every thread in `Wait`, and
  never returns. It was already documented as *"always pass `--test-threads=1`"* in `CLAUDE.md`
  and in `docs/app-split-plan.md`, **and that did not prevent a third occurrence** (2026-08-19
  twice, 2026-08-20 once, the last costing about ninety minutes). Prose cannot stop a bare
  `cargo test`, so the setting now makes the *forgetful* invocation correct.

  **The hang is uniquely expensive because it is SILENT, and that is the part worth remembering.**
  `OutputCapture` owns fd 1, so once it is stuck **libtest's own result lines go into the capture
  pipe** rather than to the terminal. The run stops reporting where it got to, so the ordinary
  diagnostic — *which test was last?* — reads as a partial line from whichever test happened to
  flush, and accuses the wrong one. The reliable signal is not the output at all: it is **frozen
  CPU time on a process whose threads are all in `Wait`**, which distinguishes "hung" from "slow"
  in fifteen seconds and needs no output whatsoever.

  **Verified by perturbation in both directions**, since a setting that silently does nothing
  would be worse than none: `cargo test -p hrw --lib worker::tests` from the workspace root, with
  no flag, timed out at 300 s *before* and finished in 12.4 s *after*. Placement is the workspace
  root rather than `hrw/`, and that is the whole point — cargo reads config from the CWD upward,
  so an `hrw/.cargo/config.toml` is not read when running `-p hrw` from the root, which is exactly
  how the third occurrence happened.

  **The cost is about two seconds and is already paid**: hrw's 47 worker tests hold a global
  `Mutex<WorkerState>` (Rumoca's `Session` is not thread-safe), so they serialize whatever
  `--test-threads` says — `docs/ideas.md` #48 measured it. **This is not a reversal of #48.**
  That item ruled out the *concurrency work* (per-test bridge directories, de-globalising the
  stdout capture, per-thread workers) on a two-second speed return, and that ruling stands
  untouched; this decision changes a default, not an architecture.

  **It carries an upstream note in the file itself.** The line is HRW-motivated, applies to
  `crates/rumoca-*` tests as well, and is **not** part of the instrumentation intended for a
  CogniPilot PR — so it is marked for dropping when a cherry-pick is prepared.
- **2026-08-21 — the default artifact pane leaves `central_panel_ui` as `artifact_pane.rs`, and
  returns its one complaint instead of posting it.** The router's final `else` — the arm with no
  gate, and the only pane the five tree-only stages ever show. It is the first extraction to shed
  `&mut App` entirely: its two mutations (`context.jump_target = None` and `notify`) were already
  deferred until after the stage borrow ended, so they became an `Option<String>` return and the
  caller performs both. `resolve_jump_target` moved with it, being its only production caller, and
  the validated path now travels as `Option<&[Seg]>` rather than being cloned per frame.

  **`has_content_beside_the_error` is a separate `pub(crate)` predicate rather than an inline
  expression**, because it is the question the whole pane turns on — *beside* or *instead of* —
  and splitting it out is what makes that decision assertable without painting. The rule it
  encodes is that `Stage::note_is_error()` is true for **both** abnormal outcomes, so the test is
  what the value holds, never what the outcome was: `recovered` carries a real IR *plus* an error
  and both belong on screen; `err_with_details` carries only `{"error": …}` and a tree there would
  render the error payload as an IR.

  **This is the guard for a defect Doug reported on 2026-08-05** — *"there is no tree in the
  failing typecheck stage view"* — which was fixed then and asserted by nothing since, because
  reaching the pane required an `App`, a worker and a specimen driven to a failing stage. Must-fire
  verified by forcing the predicate's call site to `false`: exactly one test fails by name, and the
  pure-predicate test stays green.

- **2026-08-21 — eight doc comments in `app/tests.rs` are reattached to the tests they describe.**
  Two merged blocks, of three and four summaries, each sitting above a test that owned only the
  last of them; every orphaned owner had no doc comment at all. The cause is one commit shape —
  a new test's doc appended to the **end** of the previous test's block with the new `#[test]`
  below it, so Rust merges the `///` runs and the older test silently loses its summary
  (`17f01978` is the clearest instance). **This is the fourth appearance of the class `CLAUDE.md`
  records, and the first at scale.**

  **The detector is kept in `docs/app-split-plan.md` rather than `scripts/`**, which is the
  run-driver inventory and would have gained an entry nothing invokes; the tool sits beside the
  sweep it is owed for. **It is not a test yet, and the blocker is the noise floor rather than the
  idea:** measured precision on `app/tests.rs` was 8 of 12, and across `src/*.rs` it reports 83
  hits — a hit count, not a defect count, since the prose-heavy modules skew it. The
  complementary zero-doc detector would have caught all eight victims but cannot be the check,
  because that file keeps 39 deliberately undocumented tests.

- **2026-08-21 — `frame_ui`'s Specimen left panel splits in two, at two levels of the same
  question.** `App::specimen_panel_ui` keeps the panel (the `SplitState` frame, and the specimen
  list's navigation, which calls `open` / `open_library_model` / `emit_focus` and is therefore the
  caller's policy); the Purpose pane leaves for `specimen_purpose.rs` beside its twin
  `specimen_source.rs`. **Both cuts were located the same way: at each level a two-member choice
  had one member already extracted and one still inline.** Recorded because it is cheaper than the
  field-count reading the arc started with, and it generalises — anywhere one arm of a `match` or
  an `if` chain has already left, the arm that has not is the next seam.

  **`App` resolves the note and drains the markdown link hooks; the pane renders.** The same split
  `tour_panel_ui` uses for the tour's prose, so an `hrw://` link inside a purpose note is
  dispatched by the one caller that already dispatches the tour's, and `purpose_ui` returns
  nothing.

  **Two consequences, recorded as consequences and not claimed as returns.** The memo
  `cached_purpose_notes` was `HashMap<PathBuf, …>` keyed by a *model name*, and is now
  `HashMap<String, …>` — the type had been asserting something false. And the old Purpose arm's
  `if hrw_link_action.is_none()` guard was **unfalsifiable**: the tour and specimen panels are
  arms of one `ui_mode` comparison and cannot both run, so a condition that reads as an
  interaction between two panels described one that does not exist. Neither ever misbehaved.

  **The memo caches misses as well as hits**, which is what keeps a filesystem call out of the
  paint path for an unnoted model — the hazard `SourceViewState::load_error` closes on the source
  side — and it had never been asserted. It is now, by seeding the map with an answer the disk
  cannot produce. Must-fire verified by three perturbations (bypass the memo, misspell the
  notebook directory, drop the placeholder arm); each fails exactly one test by name.

## 2026-08-21 — the doc-comment sweep, and the detector missed the instance that motivated it

- **The two-summary detector became a per-file ratchet, not a zero.**
  `doc_citations::tests_orphaned_docs::no_doc_block_gains_a_second_summary` carries a budget per
  file, measured after triaging the whole tree: **87 hits, 79 distinct blocks, 25 real orphans in
  24 blocks — precision ~29 %**, all reattached. **Forty files are at zero**, which is the whole
  argument for per-file over one total: a merged block in any of them fails by name and line
  instead of nudging a counter nobody can attribute. `worker.rs` (19), `bridge.rs` (9) and
  `app.rs` (9) hold more than half the remaining budget.

  **The precision figure is about the STOCK and is not a flow rate.** It says what fraction of the
  hits standing that day were defects, and nothing about the next one — so a failure means *go and
  look*, and raising a budget takes the reasoning in the same commit. Same contract as
  `app_does_not_regrow_its_field_count`.

- **The detector does not find the one orphan `app-split-plan.md` had already filed by name.**
  `lib.rs:132` — `LiveState`'s rationale sitting above `STEPPED_FRAME_DELAY` — is invisible to it,
  because the new summary wraps onto a **second line** and the detector requires a one-line
  paragraph. It was fixed by hand from the plan's own pointer. **Relaxing that condition takes the
  tree from 87 hits to 169** (229 at three lines), so recall costs roughly one false positive per
  extra find; condition 3 stays and the blind spot is documented on the test. *A detector that
  misses its own motivating example is worth measuring rather than assuming* — the same shape as
  the scroll-area correction, where a measurement at one setting became a claim about the
  mechanism.

- **Three variants of the defect, and only one has an owner to match by name.** The plan's triage
  shortcut (list a file's undocumented items, match the orphan to one) resolved **22 of 25**. The
  other three have nothing to match: two were **superseded by a rewrite** — `structural_error_to_json`
  and `tearing_to_json` each carried *two summaries for one function*, the newer written above the
  older instead of replacing it — and one had an owner that **moved to another module**.

- **The third variant is this arc's own product, and it earns a rule.** `app.rs` still held the
  Context Bar's design rule (*"it renders what will be emitted, nothing more, nothing less"*,
  *"three rows and no fourth"*, the `docs/context-assembly.md` pointer) after `context_bar_ui`
  left for `context_bar.rs` on 2026-08-19; a grep confirmed it existed **nowhere else** before it
  was moved. **After moving a pane, check whether its rationale moved with it** — the compiler
  enforces that the code left and says nothing about the prose that explained it, and there are
  eighteen extractions behind this file.

- **Two smaller consequences, recorded as consequences.** `tarjan_anim.rs`'s `final_sccs` had a
  `#[must_use]` stranded *between* two doc blocks by the same merge; it now sits below its own
  doc. And the Tarjan **edge rule** — *equation A depends on B when A references a variable
  matched to B* — survived only inside a stale `from_incidence` summary, so it moved to
  `build_dep_graph`, which builds that graph and had never stated what an edge means.

## 2026-08-21 — three rulings from the post-`app.rs` review, and one of them is about rules

Doug's review of the whole arc, paragraph by paragraph, after the split closed. Recorded here
because the conversation that produced them scrolls away and two of the three **contradict what
the repository said the previous day**.

- **THE REFACTOR'S RETURN WAS DEFECTS, NOT LINES — so refactoring resumes with defects as the
  stated goal.** The two curves separate cleanly: `app.rs` shed **7,961 lines and 5,613 of them
  (71 %) came from one move that refactored nothing**, while the defect yield held steady across
  the whole arc — eight found by extracting, the last three iterations each still turning
  something up. **`app.rs` resumes, then `worker.rs`.** This is trigger 3 (testability), never a
  line-count target.

  **Two consequences that change how the work is chosen.** Seams were mostly picked by
  *cheapness* (the coupling table, the zero-`self` sweep); **with defects as the goal, pick by
  where defects are likely** — never-closely-read code, untestable code, and sibling clusters
  where one member may differ. And **four of the eight defects came from one tool**, the
  column-read of a list of siblings, which **needs no extraction at all** — so it runs as a cheap
  parallel activity rather than as a side effect of moving code.

- **THE `worker.rs` CONTROL EXPERIMENT IS ABANDONED**, and it was never going to yield a
  measurement. Its outcome variable was confounded (handoff frequency cannot separate a growing
  file from the Opus 4.6 → 5 change), and **a control must differ in one variable** while
  `worker.rs` differed in many — a rarely-edited compile path against UI code edited constantly
  throughout. A control in name only. **The compile-path prohibition is unchanged**, now carrying
  its revision condition: *"until we have an evidence-based reason to change our policy"* —
  and **evidence-based means brought to Doug, not concluded in-session.**

- **A RULE IS ALSO A CLAIM ABOUT ITS SCOPE, AND SCOPE ERROR IS THIS REPOSITORY'S MOST FREQUENT
  FAILURE.** Doug: *"we didn't immediately perform the obvious refactor of test code out of
  `app.rs` because of an incorrect interpretation of a policy."* The policy was
  `format-and-app-plan.md`'s *no extraction lands without a test that could not have been written
  before it* — written to block **splitting a function to satisfy a lint**, and read as governing
  **a file-level move of a `#[cfg(test)]` module**, which buys no test *because it is not
  claiming to*. It deferred the largest, safest step of the arc.

  **Four instances of the identical shape** — a statement true in one domain applied in a wider
  one — had each been filed as a separate correction: `fmt` missing from a two-gate rule; a claim
  about pixels read as a claim about panes; three null results inside a widget generalised into a
  property of the widget; and this. **Naming them as one class is the finding.**

  **Two mechanisms, both now in `CLAUDE.md`.** *State what a rule does NOT forbid, beside what it
  does* — the proven template being *"REPLAY means two things, and only one is forbidden."* And
  the interpretive half: *a policy blocking something obviously valuable and zero-risk is evidence
  about the policy, not about the action.*

  **Two contributing causes worth keeping separately.** A **quality bar became a discouragement
  for the second time** — the first was the Rumoca instrumentation checklist, where the ungated
  path won and fictions accumulated; here it ran the other way, the gated act deferred *because*
  it was gated. The fix is the one that worked before: **price it explicitly, out loud.** And **a
  plan organised around one kind of act hides every other kind** — `app-split-plan.md` was
  structured around *seams*, so an act that was not a seam had no row and stayed invisible.

- **TEST TIME IS SUBTRACTING FROM LEARNING TIME, and `#48` is the immediate next task.** Method
  agreed and recorded in `docs/ideas.md` #48: measure before committing to a lever; cost reduction
  ranks above selective execution (a cheaper test still runs, a skipped one is a silent wrong
  negative); cut `t_end` but pay for it with a **non-vacuity assertion per test**, since
  `BouncingBall`'s bounce is an *event* and a short `t_end` would leave three assertions passing
  while checking nothing; and change `t_end` **at the call site**, never in a specimen's
  `experiment` annotation, which is part of the System Modeler differential-test contract.

## 2026-08-22 — closed arcs move out of `CLAUDE.md`, because the mandatory path was the wall

**Doug's stated worst case for this project is hitting a wall we cannot recover from.** Measurement
on 2026-08-22 found it forming in the documents rather than the code.

**The number that matters is not total markdown (41,190 lines) but the MANDATORY PATH — what a
session must read before its first action:** `CLAUDE.md` + `working-with-doug.md` + `CHARTER.md` +
`docs/README.md` = **2,529 lines**, of which `CLAUDE.md` was 78 %.

**`CLAUDE.md`'s growth: 154 lines on 2026-07-26 → 2,320 on 2026-08-21.** It had been pruned twice
already — 526→317 on 08-01 and 2,320→1,730 on 08-21 — **and regrew +229 in the single day after the
second prune.** That is the load-bearing fact: *a one-time cleanup is measurably insufficient*, so
this decision pairs the prune with a ratchet.

### The defect was duplication, not growth — and the file's own rule already forbade it

`## Current work` was **882 lines, 45 % of the file**, holding **15 ✅ closed markers.** Five boxes
explicitly named their canonical home and then restated it anyway — *"the full ledger is
`docs/ideas.md` #48"*, followed by 130 lines of the ledger. `CLAUDE.md` already said: **"A ✅ box is
history the moment its arc closes — move it to the plan or to `DECISIONS.md`."** The rule existed
and was unenforced.

**Doug ruled that the pointers land here rather than staying in `CLAUDE.md`**, so that file keeps
one line naming this record and nothing per-arc.

### What moved, and where each record actually lives

**Every deletion was verified against its target before removal** — the mitigation for the one real
risk, which is Claude removing something load-bearing and not noticing.

| closed arc | was | the record, verified |
|---|---:|---|
| `#48` — the gate under a minute | 130 lines | [`docs/ideas.md`](docs/ideas.md) **#48**, 598 lines |
| the `app.rs` split | 54 | `docs/app-split-plan.md` (deleted 2026-12-23), 2,526 lines |
| the tour transport bar | 31 | `docs/ui-findings.md` **C16** |
| the pendulum oracle run | 65 | [`docs/upstream-issues.md`](docs/upstream-issues.md), index-reduction entry |
| orphaned doc comments | 33 | the checker's own doc comment — `doc_citations::tests_orphaned_docs` |
| the arc sequence, steps 1–7 | 132 | this file's Arc records and `docs/ideas.md` #19–#22 |
| stale: the 2026-08-09 vacation note, the 2026-08-08 memory-store handoff, per-machine setup | 72 | superseded; setup is [`docs/setup-windows.md`](docs/setup-windows.md) §6/§8 |

**Result: `CLAUDE.md` 1,959 → 1,400; `Current work` 882 → 323.**

### DEIXIS — the one item with no other home, preserved in full

Doug, 2026-08-19: *"I'd like to enjoy the convenience of deixis when asking questions about
statements which you've made in tours. Currently, it seems that I have to copy / paste those tour
statements."*

**He does not need to paste, and that is the immediate relief:** the tours are on disk, so *"the
Newton paragraph in the intro"* or *"Stop 2's table"* is enough to find the exact text. He had been
pasting because nobody said so.

1. **Publish which tour is selected — ✅ BUILT 2026-08-19.** `diagnostic_snapshot` carries `"tour"`,
   so the name identifies the document. **Read the capture before asking Doug which tour he means.**
2. **Publish which stop is on screen — RECOMMENDED AGAINST, and do not re-propose it.** Four
   reasons, in the order that decides it:
   - **It does not deliver the request.** He wants to point at *statements*; this publishes *stops*,
     and a stop is often a page.
   - **It fails in the normal reading position.** With two or three stops visible, "this" is
     ambiguous again.
   - **Its claimed side benefit does not exist.** It was said to make `stop/<slug>` links land
     precisely; that shipped 2026-08-17 via the byte offset and `scroll_to_cursor`.
   - **The cost falls on a pane in constant use** — N markdown documents per frame, where the code
     warns that two is *"not free of consequence"*.

**If statement-level deixis still matters after living with #1**, the answer is not #2 — it is
capturing *what was selected* rather than *where the pane is scrolled*. Do not design it until #1
has been used and found wanting.

## 2026-08-23 — this repository is PUBLIC: the stranger test for what it records

[`docs/upstream-strategy.md`](docs/upstream-strategy.md) stakes Doug's credibility with the Rumoca
maintainers on what is in this repository, and this file already carries the same principle for
commit noise — *a log showing six superseded commits for one bug reads as thrashing, whatever the
messages say.* **It had never been applied to prose about Doug.**

**The test is not "is it personal". It is: what does a stranger supply when the context is
missing?** A reader arrives without the conversation that produced a sentence and fills the gap
themselves — and some statements survive that while others invert.

- ✅ ***"UI layout work was problematic, so it is minimised"*** carries its own context. The
  audience — robotics engineers — supplies *"yes, UI is a tar pit"* and reads **engineering
  judgement**. Naming where you deliberately did **not** invest is part of `upstream-strategy.md`'s
  *"honestly bounded"*, so it **raises** credibility rather than costing it.
- ❌ **A statement about interior state arrives stripped of its reason**, and the default a stranger
  supplies is rarely the true one.

**Record what Doug decided, ruled or predicted** — that is the record of who decided what, and a
public engineering repository is the right home for it. **Anything that fails the stranger test
belongs in Claude's memory store, not in `docs/`.**

*(Held in memory as well, which is keyed to a filesystem path and does not travel — so it is
written here for the machine that has never seen it.)*

## 2026-08-23 — every replay opens on a frame where nothing has happened

**Doug, walking the two views night 2 had just fixed:** *"Each of those views is opening to frame 1,
with progress already having been made in their algorithms."* He was right, and it was **not** that
night's change — the diff removed a scroll wrapper and left `take(done)` byte-identical. `let done =
done + 1` had been there since the commit that created both views.

**He also recalled the design, correctly:** *"we had implemented the concept of a frame 0. For frame
0, no progress had been made or even attempted yet. And for frame 0, there was an opportunity to
provide some sort of introductory status message."* That is `09634b15`, a month earlier, for index
reduction — whose commit message describes the identical symptom: *"nothing in the trace described
the system before reduction, which is the one thing a replay needs in order to show what reduction
changed."*

### The audit, which is the part worth keeping

Eight animated views, three tiers:

| tier | views | frame 0 |
|---|---|---|
| explicit `Start` step | `reduction`, `tearing`, `connection`, `pre_lowering` | nothing done, nothing attempted |
| opens on an announced intention | `matching` (`TryEquation`), `tarjan` (`Visit`) | an attempt already in progress |
| opened on a completed step | `alias`, `ic_plan` | **the defect** |

**The split is not arbitrary — it follows where the frames come from.** The four compliant views are
fed by Rumoca capture scopes, which emit a `Start` frame. The two broken ones parse a report *list*,
where the list elements are the events and nothing represents "before". A structural cause, not an
oversight in two files.

### What was done

`AliasStep` and `IcStep` wrap their payloads with a `Start` variant, so the frame list is
`[Start, …]` and **the cursor now IS the count of work done** — 0 at the opening frame. Both carry
the clapper board and `ANIM_EXPLORE` of the existing four (`34c22d56`: a start icon, not a finish
flag). Neither builds an opening frame when there is nothing to open, so `is_empty()` still tells
the truth about a model that eliminated nothing.

**Tour-safe, and that was checked rather than assumed.** No tour links to `AliasAnim` or `IcPlan`
frames, and no tour prose describes their numbering. The links that exist name `MatchingAnim`
frames 5, 6 and 41.

### ⟶ TIER 2 WAS RULED ON THE SAME DAY: DO IT, AND THE REASONING IS THE KEEPER

**Doug:** *"if some animation panes open with no attempt yet made to begin their algorithms, but
two animation panes begin after progress has been made, then that is an inconsistency which causes
learning friction. I am fine with paying the cost of eliminating learning friction. However,
accuracy is even more important than consistency. **Would enforcing the consistency worsen the
accuracy?**"*

**The answer, and it is the generalisable part: no — if the opening frame comes from Rumoca; yes —
if HRW synthesises one.** All four compliant views got theirs from a capture scope, recording a real
state at the real entry point. So `matching` and `tarjan` were instrumented the same way
(`d5f9ef9a`), which makes the before-state **captured where it was previously absent**. Accuracy
improved rather than paying for consistency.

**The risk was never in the panes — it was in the tours**, where a shifted frame index keeps
resolving and silently teaches the wrong step. `fixture_tour_links_all_resolve` checks that a link
parses, not that it lands on the moment the prose describes.

**And the audit turned up one more thing, in the fix itself.** The alias opening frame was stating a
number HRW *computed* (`n_unknowns + eliminations.len()`) where the other four state numbers Rumoca
*recorded* — so enforcing consistency of the frame would have left an inconsistency of provenance.
The reduction stage already carried `before.n_unknowns`; the view reads that now, and a test holds
the captured number against the old derivation on a real compile. **Asking whether consistency costs
accuracy is what found it**; a straight "make them match" would have shipped the weaker number.

**Ruled and done 2026-08-23** — `d5f9ef9a` (Rumoca), `eaa2f791` (HRW, tours, provenance).


## 2026-08-24 — consistency is a test, and it runs in both directions

**Charter v1.5 records the decision; this holds the application, the hazard and the worked
examples.** Doug, after three weeks of watching sessions: *"basing decisions upon HRW accuracy and
consistency benefits not only my learning experience, but also your ability to reason about this
project… When you are making decisions, I want you to apply the same principles which I apply."*

### Why it is a second justification and not a restatement

Accuracy has been justified since v1.2 in Doug-facing terms: an inaccurate instrument teaches him
something false. **That argument is strongest where he looks.** The new one binds everywhere,
including code he will never read, because the project's continuity runs through Claude's
comprehension — no human has yet needed to maintain HRW's code.

**It is continuous with something already settled.** `CLAUDE.md` has said since 2026-08-05 that the
trigger for refactoring is *Claude's* comprehension, maintenance and testability degrading, never a
line count. This generalises that from one class of decision to all of them.

### The decision procedure, and it is Doug's own from the other side

His: *"whenever I'm uncertain about how to apply the consistency principle, I ask myself how my
educational experience would be impacted… I would be opposed to a change which makes some aspect of
the project more consistent at the expense of my educational experience."*

Claude's: **would this change improve or worsen my ability to reason about and maintain this
codebase?** Same shape, same refusal. Consistency is instrumental, so where the proxy and its
purpose diverge, the purpose wins.

### THE HAZARD, and it is why the test is phrased in consequences

**Claude is a poor sensor for his own comprehension failures** — `CLAUDE.md` measures this twice,
and both failures were caught by the compiler rather than by noticing confusion. A test that asks
Claude to introspect therefore rests on the one instrument known to be unreliable.

So the test is biased toward what can be checked rather than felt:

- Would this let me **write a test I cannot write now**?
- Would it let me **answer a question by reading one place instead of three**?
- Would it make **a claim and its mechanism the same size**?

*"Do I understand it better"* is the version that rots. These have answers.

### Uniformity of MEANING, never symmetry of shape

The distinction is load-bearing, because "value consistency" is one bad reading away from becoming a
licence to churn — the human-comprehension heuristic the complexity lints were declined for.

**The worked example is the same day's cache fix.** `compile_views` and `stage_views` are
invalidated differently: stage views are built from reports, which `CompileProgress` delivers, while
the replays are built from frames, which arrive only with `Compiled`. A shape-level urge would unify
them and **make the code wrong** — dropping the replays mid-compile blanks every animation with
nothing to rebuild from. The consistency win was *explaining* the asymmetry, not removing it.

**The counter-example, from the same night:** the `has_*` predicates answer one question — *does this
model have data for this tab* — from three different sources. Each is individually correct. Together
they cost the most reading of anything in that column read, to establish there was no defect. That
is the shape the principle targets: one question, three answers.

### One phrasing changed for the public reader

Doug's sentence was *"I am entirely dependent upon you to keep this project moving forward."* It is
recorded above as a fact about the project's structure rather than about him — **the continuity runs
through Claude's comprehension; no human has yet needed to maintain this code** — which is equally
true, carries the same weight for a future session, and does not invert when read by a stranger.
`DECISIONS.md`'s 2026-08-23 entry on this public repository is the rule being applied.

## 2026-08-25 — the compile path survives a panicking phase, and throws its session away

**Doug ruled it on the principles, and the ruling is also the first worked example of the
`worker.rs` prohibition being revised the way its own text says it may be.** `CLAUDE.md` records
that the prohibition is *"revisable on evidence"* and that evidence goes **to Doug** — a session
may measure, never conclude in-session that the measurement authorises proceeding. That is exactly
what happened: a test measured what a panic does today, the finding went to Doug, and he ruled.

**What was measured.** There was no `catch_unwind` anywhere in `worker.rs`. A panic in any Rumoca
phase unwound the worker thread, so the request that caused it was **never answered**; the UI kept
polling a channel nothing would write to, and learned only when it next *sent* something. If Doug
clicked nothing, nothing told him — a dead compiler and a slow one were indistinguishable.

**Why the obvious fix was not the fix.** Bare `catch_unwind` keeps a `Session` that a panic left
half-mutated, and carrying it into the next compile risks IR that is **subtly wrong rather than
absent**. This project ranks that below a hang: a hang is visibly broken, and wrong IR teaches
something false that Doug cannot distinguish from truth. Rust names the hazard directly — the
`UnwindSafe` bound exists to force the question, and `AssertUnwindSafe` here is honest **only
because the caller discards the state**.

**So: catch, report, rebuild.** The panic becomes an answer, the panic text reaches the log, and
`WorkerState` is replaced rather than reused. The cost is one MSL reload on the next compile.

**No stage is marked `Failed`, and that follows from the same day's C20 ruling.** HRW does not know
which phase panicked, and `Outcome::Failed` means *"the pipeline stopped here"* — so attributing it
to any stage would invent the control-flow claim C20 had just removed from four sites. Putting it on
Parse would be the worst available choice: Parse is the one stage that demonstrably did run. Every
stage states its own absence instead, and the unattributable fact lives in the log.

**One defect found while building it, not predicted by the proposal.** `LiveDebugConnections` owes
no response but owns a `done` flag that `handle` sets *after* the call, so a panic skipped it and
left the live `Playback` waiting on a session that had already ended — the same hang, in the one arm
that answers nothing. It is signalled on the panic path now.

## 2026-08-25 — what the gate actually costs, measured rather than inferred

**Doug asked why two expensive tests were needed. The premise was wrong, and it was Claude's
premise.** Three back-to-back runs of the full slow suite on one tree, with one build up front so
compilation could not confound:

| run | | seconds |
|---|---|---:|
| 1 | full suite | 244.98 |
| 2 | the two corpus tests skipped | 219.51 |
| 3 | full again | 246.72 |

**The two corpus tests cost ~26 s** — about 10 % of the suite, for six defects found on their first
runs. The two full runs bracket to within **1.7 s**, so run-to-run variance is **0.7 %**.

**Two of Claude's claims died here.**

- *"The gate tripled because of these tests."* Wrong by an order of magnitude. It came from
  comparing gate totals across runs with **different diffs and different rebuild amounts** — the
  third instance that day of quoting a number measured in one context as if it applied in another
  (the others: the notebook step's cost by subtraction, and an isolated 68 s run passed off as a
  marginal cost).
- *"Suite variance is wide."* It was justified by `CLAUDE.md`'s **240 s, 287 s and 10,780 s**
  line — and **Claude had corrected that same line hours earlier**, recording the 10,780 s as a
  sleeping machine, then cited the pre-correction version anyway.

**The derived estimate was the reliable one.** *8 specimens compiled only by these tests × 3.4 s per
compile ≈ 27 s* landed within a second of the measurement, while the directly-observed 68 s figure
misled — because it was the cost of running one test **alone in a cold process**, where nothing else
had populated the shared specimen cache.

### Where the gate's time actually goes: specimen compiles, and it was already written down

**This section replaces a wrong answer, and the wrongness is the useful part.** Claude first claimed
~198 s of the gate's test step was COMPILATION and that "the lever is the build matrix, not the test
list", with a tidy mechanism attached: cargo fingerprints per feature set, so HRW is built four
separate times. The mechanism is real. **The cost is not.** Measured after one genuine edit:

| variant | rebuild |
|---|---:|
| default features (the generators) | 9.0 s |
| `clippy --all-targets` | 13.6 s |
| test harness, `slow-tests` | 15.0 s |
| test harness, `notebook-check` | 14.4 s |
| the gate's actual build command | **23.7 s** |

**Nothing in the gate is dominated by building HRW.** The gate's test step, run verbatim after a
real invalidation, is **268 s** — 245 s of harness time and ~23 s of build.

**The 442.7 s that started the whole investigation was a single anomalous sample**, and three
successive explanations were constructed on top of it before anyone re-ran it.

**And the answer was already in `CLAUDE.md`.** `docs/ideas.md` #48, measured 2026-08-21: *"72
compiles at ~3.4 s and 10 MSL loads at ~4.4 s are 92 % of the run."* 72 x 3.4 = 245 s, which is the
suite time to within a second. **The gate costs what it costs because every specimen compile
re-resolves the whole MSL** — a two-equation specimen costs 3.4 s and the same file with no MSL
loaded costs 0.03 s.

**So there is no new lever here, and #48 already names the real one.** The five levers it rules out
by measurement stay ruled out. What this episode adds is only a correction: **do not go looking for
gate time in the build.**

**The transferable lesson is about method, not cargo.** Four confident explanations were offered in
one exchange — the tests are expensive, the variance is wide, the build matrix is the lever, the
feature fingerprinting is the mechanism — and measurement killed all four. Each was reasoned from
real facts and each rested on a number never checked against the case at hand. **The answer was in
the mandatory reading path the entire time.** Read the instrument before explaining it, and check
whether the question already has a recorded answer before deriving one.

## 2026-08-25 (night 5) — a perturbation that trips a DIFFERENT guard proves nothing

**Found while doing the adversarial re-read that item 3 asked for.** Three of the day's checkers
had never been made to fail: `a_healthy_compile_logs_every_phase_once_in_pipeline_order`,
`every_bracket_is_timed_and_none_costs_less_than_its_contents`, and
`a_panic_in_a_fire_and_forget_request_still_signals_its_done_flag`. All three fire correctly. The
finding is in *how the first attempt failed to establish that.*

**The attempt:** make `bracket_phase_name` refuse to recognise `"Flatten"`, so the observed phase
list would lose an entry and the order check would fire. Both bracket tests did fail — **on a
runtime assert inside `worker.rs` that rejects a bracket naming no known phase.** The perturbation
never reached the assertion under test. Read carelessly, two red tests look like proof; they were
proof of a *third* guard, sitting upstream of both.

**So a must-fire perturbation has to be chosen against the guard it is aimed at, and the failure
message read to confirm which assertion actually fired.** The working perturbations were ones that
kept every upstream invariant satisfied: renaming Flatten's bracket to `"Typecheck"` — a *valid*
phase name, so the name guard stays quiet while the order becomes wrong — and stripping the `ms`
from `run_stage!`'s close, which leaves the name intact and only the timing missing.

**This is the must-fire rule's own blind spot.** The rule says silence must be a failure, never a
pass. It does not say *whose* failure — and in a codebase with layered guards, the outermost one
answers first and looks like the answer.

## 2026-08-26 — what removing the stale-resolve workaround cost: INCONCLUSIVE, and why

**The measurement came back backwards, which is more useful than a number would have been.**

| state | median of 3 | spread |
|---|---:|---|
| workaround **removed** | 200.8 s | 10.6 % |
| workaround **restored** | **164.7 s** | 7.5 % |

The suite is **faster with the workaround than without it.** Removing work cannot make a suite
slower, so one of two things is true and this measurement cannot say which.

**Drift.** The two states were measured *sequentially*, ten minutes apart. `examples/measure`
interleaves with `--versus` precisely to stop that — but `--versus` compares two **commands**, and
these are two **code states**, which it cannot alternate. So the fallback was the exact method the
tool was built to replace, used within hours of building it.

**Or a real effect.** The workaround rebuilt the `Session` after a resolve failure, giving a *fresh*
one with no accumulated resolved state. That could genuinely make later compiles cheaper — meaning
the rebuild was buying performance while its stated purpose was correctness, and removing it left a
heavier session behind.

**Neither is asserted.** Distinguishing them needs runs that alternate code states, which nothing
here can do today.

### What this does not change

**The removal was correct on its own terms** — the workaround cleared state that nothing creates.
If the performance effect turns out to be real, the answer is a **deliberate** session reset with a
stated reason and a measured benefit, not the reinstatement of a mitigation for a bug that does not
exist. *(`upstream-issues.md` #1, withdrawn.)*

### The tool's limitation, recorded where it will be found

`measure --versus` controls for **when**, between two commands. It has **no way to compare two code
states**, and doing so sequentially reproduces the confound it exists to remove. A future version
could take two git revisions and alternate them; until it does, **a code-state A/B is not something
this tool can make trustworthy**, and any such comparison should say so rather than quote a
difference.

**Earlier readings that this retires:** the ~250 s suite times recorded against the workaround-
present tree, and the single 198 s / 200.5 s gate steps recorded after its removal, were all
sequential single or few samples across differing conditions. None supports a claim about what the
workaround cost.

## 2026-08-26 — a deliberate session reset makes compiles SLOWER. Do not re-propose it

**Measured, then removed.** Item 3 had left open whether the withdrawn stale-resolve
workaround was accidentally buying performance by shedding accumulated resolved state — the
suite had appeared *faster* with it than without, which cannot be true as stated. Doug asked
for a deliberate reset if it would help. It does not.

| arm | per compile | spread |
|---|---:|---|
| no reset | **1.8 s** | 3.2 % |
| reset every 2 compiles | **2.2 s** | 2.3 % |

**−0.40 s per compile against a 0.07 s noise band** — roughly six times the noise, both arms
stable. Rebuilding costs more than the state it sheds is worth. **The earlier "removal made
the suite slower" was drift**, as suspected, so removing the workaround cost nothing.

### The technique, which is the transferable part

**Two code states cannot be compared by measuring them ten minutes apart**, and
`examples/measure --versus` interleaves two *commands*, not two code states. The way through
was to put both behaviours in **one binary** behind a runtime knob, then alternate them
batch by batch **inside a single process** — A B A B A B. Drift then hits both arms equally,
and what survives is the effect.

Every clean comparison this day produced used that shape; every confused one compared runs
taken at different times. **When an A/B is between code states, make them one binary first.**

### Why the knob is not in the tree

It answered its question and `CLAUDE.md` is explicit: *a probe lives in the working tree
until it earns permanence.* Shipping a dormant knob would leave a reader wondering whether
to turn it on. The answer is no, and it belongs here rather than in dead code.

**A fidelity check was run before any of this, because it could have vetoed the idea
outright.** Doug declined `ideas.md` lever B on the ground that DefIds are observable in the
pane and in every committed trace. Compiling `Drivetrain`, rebuilding the session, and
compiling again yields **byte-identical DefId keys and names** — lever B renumbered because
it compiled in a *bare* session, and reloading the same MSL is deterministic. **That ruling
does not reach session rebuilds**, which is worth knowing independently of this result.

## 2026-08-30 — the Context Bar arc, and what a day of UI reports says about the blind spot

**Fourteen commits, and Doug reported every defect but one.** That ratio is the finding,
not the bar.

### What changed, in one place because the commits are the detail

- **Always on screen** (`ef500a88`), on an argument that beat mine. I priced the change as
  *"modest — it makes the bar stop lying"*. Doug: *"A context bar is novel for me. I need to
  learn to assume its presence and to make frequent use of it, just like I needed decades ago
  to learn to assume the presence of GUI menu bars."* **An affordance you have to check for
  is not one**, and that is the argument the stage tab row had already won on 2026-08-02 —
  *"report the empty state, never vanish"* — applied to the tabs and not to the bar beneath
  them.
- **Three categories, named and coloured** (`0bd238fe`, `fd1b7d65`): `Always`, `Pointing at`,
  `Following`. Two colours were fixed by the palette rather than chosen — `JUMP_FILL`'s own
  note already says *"Cyan, deliberately not gold. Gold means followed."*
- **The tour is Always-context**, not a fourth primitive. The frozen primitives are one
  point-at and one follow; a tour is ambient, like specimen and stage. `session.json` had
  carried it since 2026-08-19, so the bar was under-reporting what Claude already had. The
  **stop** stays declined.
- **Advice left the row** for the hover, and the gate collapses / `has_specimen` removal are
  in `87cc3780` and `f87d58fc`.

### THE PART WORTH KEEPING: every defect today was a claim its mechanism did not deliver

Not one was a crash or a wrong number. Each was **something asserting more than it did**:

| the claim | what was true |
|---|---|
| a row labelled `Always` | rendered only once something was pointed at or followed |
| a separator between Log and Parse | orphaned when the ▶ it divided moved away, three commits earlier |
| a `has_specimen` flag | always `true`; its third arm unreachable |
| a pencil glyph marking scratch specimens | in no bundled font, so a box marking nothing |
| two ▶ controls | disagreeing about when a run was possible |
| a test named `…shows_every_fixture…` | (2026-08-22, same shape, already on record) |

**This is the lens `docs/unattended-runs.md` already leads with**, and a day of it says the
lens is aimed correctly and should stay.

### AND THE BLIND SPOT IS SHARPER THAN "LAYOUT"

`CLAUDE.md` records *"defects only a human caught"* as the one reliable signal for Claude's
comprehension failing. Today produced eight, and they cluster:

**Claude can verify content and cannot verify presentation.** A separator, a spinner, a glyph
and a colour put **no node in the accessibility tree**, so no headless test reaches any of
them. Three of today's fixes shipped with that stated plainly instead of a guard that could
not fail.

**But the boundary is narrower than it looks, and two of today's tests prove it** — the same
correction this repository has already made once about `matrix_panes`:

- The spinner is invisible; **what it displaces is not.** `the_simulation_label_does_not_move_while_a_run_is_going`
  measures the label's `x` across `sim_running`, and caught a 26pt jump.
- A colour is invisible; **whether two colour constants are equal is not.**
  `the_three_context_categories_have_distinct_colours` guards the convergence that would end
  reading-by-category — not theoretical, since `TRACKED_GOLD`, `ANIM_EXPLORE` and
  `SCRATCH_SPECIMEN` are byte-identical under three names.

**So the rule is: when a painted thing is untestable, look for what its presence MOVES, or
what its identity DEPENDS ON.** That would have caught the extra divider too — Parse's `x`
shifts when a rule is added before it.

### A method note, because it cost the most time today

**`has_glyphs` has false negatives** — it reported U+25B6 absent while ▶ was rendering on the
run button and prefixing 101 tour hyperlinks. It is trustworthy for a `true` and not for a
`false`, and the note lives on the test that uses it. I acted on one of its false negatives
in conversation before checking, and told Doug that ⚠ and 🔍 were probably boxes. They are not.

## 2026-08-30 (evening) — pointing at tour prose, and three silent failures of one mechanism

**Doug named four frictions in asking about tour text**, and the fourth is the one that
decided the design: switching to VS Code, finding the `.md`, locating the passage in source,
and — *"HRW deixis really doesn't work in the middle of our conversation"* — a bare
*"What is this?"* having no referent unless he prefaced it.

### What was built

- **Select prose → 🎯 → ask.** The passage becomes the *point*, so the Context Bar shows it
  and `focus.json` carries it. His two rulings, implemented as given: **only the button
  captures** (an ordinary Ctrl+C must not silently change what Claude has), and the text is
  the **rendered** prose, not the markdown source.
- **A `UserPromptSubmit` hook** reports the capture on every prompt, converting *"Claude must
  remember to read the bridge"* into *"Claude is always told"*.
- **`.claude/settings.json` now travels.** He asked the right question — *"will your proposal
  work if I switch machines?"* — and it would not have. A hook absent on the other machine
  fails **silently**.

### THE TYPES CHANGED, AND THAT WAS THE POINT

`PointedAt.stage` became `Option<StageKind>`; `PointKind` and `Focus` each gained a
`TourPassage`. The shortcut was concrete: store whichever stage happened to be selected. It
would have written *"pointed at in Parse"* about a sentence of prose, into the one file Claude
reads to know its subject. Doug, shown the choice: *"Accuracy is a requirement. No shortcuts.
Add types as necessary to ensure accuracy."*

### THE PART WORTH KEEPING: ONE MECHANISM, THREE ORDERINGS, THREE SILENT FAILURES

Getting the selected text out of egui needs a copy round trip — `has_selection()` is public,
the text never is. **Three attempts, and only the third works:**

| attempt | why it found nothing |
|---|---|
| read `ctx.output()` next frame | `end_pass` does `std::mem::take(&mut viewport.output)` |
| `Context::on_end_pass` | registers into `CallbackPlugin`, added at `context.rs:733` — **four lines before** `LabelSelectionState` at `737`, and plugins run in registration order |
| our own `Plugin` | added in `App::new`, after all four built-ins |

**And a fourth failure beside them:** the button used `clicked()`, which fires at mouse-**up** —
but egui clears the selection at mouse-**down**, so the button was no longer drawn and the
click was never observed at all.

**Not one of these had a symptom of its own.** The button did nothing, four times, and Doug
could only report what he could see — that it appeared on a caret, that it vanished when
pressed, that the icon was uncoloured. **Two of those three cosmetic reports were the clue that
located a functional bug**, and his diagnosis of the third was better than mine: *"the button is
probably disappearing because the selection is disappearing. However, it seems incorrect to me
that the selection is disappearing when I click the button."* That was the fix.

### WHAT ACTUALLY BROKE THE DEADLOCK WAS A FILE'S MTIME

`session.json` is written **only when HRW records an action**. `capture_tour_passage` records
one — so the file never moving *proved* the capture had never run, which two rounds of reading
the code had not settled. **A fact about when a diagnostic is written was worth more than the
diagnostic's contents.**

That same fact was a defect in the hook, wearing the disguise of the fix: it took the *age* from
`focus.json` and the *content* from `session.json`, printing *"captured 8m ago"* over state that
was minutes stale. It now reports both freshnesses and says outright when the capture file
predates the session.

### THE TRANSFERABLE RULE

**When a mechanism has failed twice in ways that produce no symptom, stop reading and write a
test for the property being got wrong.** `the_copy_catcher_runs_after_plugins_registered_before_it`
stands an emitter in for `LabelSelectionState` and fails by name if the ordering regresses. It
should have been the second act, not the fourth.

## 2026-08-30 — tour prose becomes pointable, so it is written to PROVOKE questions

**Doug, on the day the 🎯 capture worked:** *"You are the HRW tour guide. I am the tourist.
Before this feature, I could only point at items in the HRW RHS… Now, I can point at items in
the tour… This means that you can be more terse in your tour prose as I can always ask you
questions about your prose. The tours can focus more on being tours and less on being like
textbooks."*

### Why the prose was long, which is the whole argument

**A tour could not be asked questions**, so every confusion it might provoke had to be answered
inline. That is *the textbook's constraint* — `docs/vision.md` already names
it in the we-do row: *"a textbook must work an example before asking you to try, because it
cannot respond."* **The tours inherited it for PROSE long after HRW had removed it for PANES.**

Exposition was doing two jobs: being the walk, and pre-empting every question. The second is
now unnecessary, and it was never the one the project decided to compete on — `vision.md`
concedes *"I-do — general theory"* to the textbook outright.

### IT STRENGTHENS THE PEDAGOGY, WHICH IS DOUG'S FRAMING AND IS BETTER THAN "SHORTER"

- **we-do**: a prediction is only worth making about something not yet explained. **Long
  exposition front-loads the answer and weakens the step it precedes.** Terser prose leaves more
  genuinely unknown at the moment of predicting.
- **you-do**: a dense paragraph is a wall to replace; a claim plus a pointer is something he can
  rewrite in his own words. And **the questions he asks are the raw material** — what he had to
  ask about is what his own version should say.

### The safety argument, which makes this more than a style preference

**An omitted explanation costs one question; an over-reaching one costs a false belief he cannot
detect.** Prose written to pre-empt questions is prose written *past what was verified* — which
is where `differentiated_rows` and the fabricated BLT blocks came from. Less exposition is less
surface for the failure this repository exists to prevent, and the capture makes the trade cheap.

### The boundary, recorded because terseness is the easy half to overdo

**Fewer claims, never looser ones.** It applies to *exposition* only:
`**Expected:**` lines stay exact and violable, and vagueness is not brevity — *"the system is
singular"* is terse and checkable, *"things go wrong"* is neither. Depth moves to
`docs/compiler-phases/`, which already exists for *"detail that is true but premature"* and only
now becomes practical, because he can pull it on demand instead of meeting it uninvited.

### Where it is written down, and how it is applied

Rules in `docs/fixture-tours/README.md`; pedagogy in
`docs/vision.md`, under the I-do / we-do / you-do frame it modifies.

**One tour at a time, as he walks it** — the existing conversion rule, unchanged. **`connect-expansion`
is first, at his request**, because it is the tour he has been using to get the format right.
Its ten `walked:` regions mean any prose edit inside one **re-dates that marker in the same
commit**, which is the acknowledgement `walked_prose_never_changes_silently` demands.

## 2026-08-31 — the walked:/authored: machinery is retired, and "protect it before it is needed" has a failure mode

**Doug withdrew both goals it served**: replacing Claude's tour prose with his own (`vision.md`
you-do continuation 3), and tracking which tours he has walked. 731 lines removed, 54 added.

### The signal I built and did not read

**`authored:` was used exactly zero times in the seven days it existed.** `walked:` had ten uses,
all deleted the day before. Both protected *Doug editing tour files*, and the 🎯 capture replaced
editing with asking — so **the premise failed, not the mechanism.**

**And his diagnosis was better than the obvious one.** He said *"we have been spending a lot of
time running checkers"*; the checkers cost **6 seconds**. What cost time was the **ceremony** —
and the day before, I had to build a *second* mechanism purely to let a sanctioned deletion pass
the gate.

**⟶ A MECHANISM THAT NEEDS ANOTHER MECHANISM TO PERMIT ITS INTENDED USE IS THE SIGNAL.** That one
was two hours old when it was deleted, and I wrote it without noticing what it was telling me.

### The tension with a principle this repository still holds, and should

`docs/vision.md` says each you-do continuation should be *"protected and enabled
**before** it is needed — the acceptance criterion captured while it is cheap, not on the day it is
wanted."* That principle produced `authored:`, which was never used at all.

**The principle is not wrong, and #1 is the proof**: `pantelides_ladder` was built ahead of need
and is genuinely load-bearing. **What distinguishes them is whether the GOAL was settled.** #1 is a
goal Doug has restated repeatedly and staked a degree on. #3 was a plausible-sounding step named
once in passing, and building its apparatus made it feel more committed than it was.

**So the refinement: protect a continuation ahead of need when the GOAL is settled, not when the
step merely sounds plausible.** Cheap insurance on an unsettled goal is not cheap — it accrues
prose, ceremony and a sunk cost that argues for the goal.

### What is lost, stated rather than glossed

Nothing now makes a silently lost tour correction **loud**. The mitigations are that Doug re-walks
tours and that the prose is short enough to read whole. That is weaker than a checker, and it is
the trade he chose knowingly.

## 2026-08-31 — tour prose is grounded in Rumoca's code; the textbook supplies the question

**Doug:** *"rather than provide tour explanations which seem abstractly mathematical in the same
way that textbook explanations are, perhaps it would be better to use that textbook math as
inspiration for providing explanations which are grounded in Rumoca code reality."* His stated
reason is the one that makes this more than taste: *"it would be easier for you to provide tour
explanations which you could check for correctness."*

**He was right, and the evidence was one hour old.** He had just caught three prose errors in
`connect-expansion`, all abstract, and every one would have been stopped by grounding:
`generate_equality_equations` refutes "nor an equality"; `UnionFind` storing no edges refutes "an
edge in each of several graphs"; one global `potential_uf` refutes "one graph per member".

**The asymmetry that makes it a rule.** An abstract claim has nothing to be wrong against — no
reading refutes it, no checker can, and it surfaces only when it collides with something months
later. A grounded claim is refutable in minutes, **and Doug can refute it himself by opening the
file**, which shifts verification to the one participant who cannot currently do any.

**Two boundaries recorded with it, because a rule stating only its positive half is this
repository's most-repeated correction.** Where there is no code counterpart the gap is often the
lesson — `node` exists precisely because Rumoca has none — so abstract models stay legal and must
be **labelled as the reader's**. And the failure mode is *true, checkable and useless*: naming a
type teaches nothing, while the contrast and the rationale are what land.

**Recorded in `docs/fixture-tours/README.md`** and applied first to
`connect-expansion`'s opening, at his request. The mandatory-reading budget rose 862 → 902 to hold
it, with the reasoning on the constant.

## 2026-08-31 — the grounding rule sharpens: an abstraction must PREDICT, not merely be labelled

**Recorded eight hours after the agreement it corrects**, which is the point. The morning's rule
said an abstract model is legal when **labelled** as the reader's. One sentence then took **four
passes** to fix — each stating a textbook abstraction that was correctly labelled and still
worthless: union-find *"starts with singletons"*, which Rumoca's never does, because
`get_or_insert_idx` is reachable only from `union` and therefore always arrives paired with a merge.

**Doug:** *"Textbooks are typically frustratingly useless because they make claims which cannot be
verified against code such as Rumoca's. Moreover, the claims made by textbooks very often just don't
make sense to a reader who is attempting to think through a possible implementation… Going forward,
textbook-style abstractions which cannot be mapped to Rumoca code probably don't belong in HRW
tours. After all, I can always get those textbook-style abstractions from textbooks."*

**The new test: an abstraction earns its place by predicting something the code does.** `node` earns
it (node count × 2 predicts the set count) though Rumoca has none; `the graph` earns it (its
components *are* the sets); `the singleton` earns nothing and is gone. **Labelling stands and is no
longer sufficient** — labelling a useless abstraction only makes it honestly useless.

**And the failure mode it names:** *the textbook model of a data structure is not that structure's
behaviour in a given program.* Recognising the algorithm is not reading it. **Read the callers, not
the algorithm's reputation.**

**Why this is a positioning claim and not a style rule.** A textbook's claims are unfalsifiable *in
principle* for its reader — there is no artifact to check them against, so a wrong claim reads
exactly like a right one. Here there is Rumoca, and both participants can check. Doug's four
objections were each an **implementer's** question, the kind a textbook never answers. Recorded in
`docs/vision.md` as HRW being a **complement** to textbooks; the operational test
and its worked cases are in
`docs/fixture-tours/README.md`. Budget 913 → 930.

## 2026-08-31 — the introduction builds the model, the stops reinforce or break it

**Doug**, after a morning spent entirely on one introduction: *"Reading that introduction helps me
to form the mental model which I use during the tour stops. The tour stops help to reinforce the
mental model which I've formed or to determine that I've formed an incorrect mental model. …
Please select stops which will help me to reinforce my mental model and which will challenge my
mental model."*

**Two things follow, and the second is the useful one.**

**The introduction is load-bearing, not preamble** — a stop can only reinforce or break a model the
reader actually holds, so intro work is stop work done in advance. That is the retrospective
justification for the morning: four passes on one sentence looked expensive and was not.

**And composed with *an abstraction earns its place by predicting*, it becomes a completeness test.**
If abstractions earn their place only by predicting, the intro's abstractions and the stops'
predictions are **the same list seen twice**. So: an abstraction with no stop is untested confidence;
a stop tracing back to no abstraction is trivia. Selection is also for **both jobs** — only-reinforce
manufactures false confidence, only-challenge never consolidates.

**Its first application found holes in `connect-expansion`:** nine intro claims, five stops, three
claims no stop touches. Two are untestable in `RcCircuit` (pairing by name needs a mismatched pair;
potential-global vs flow-per-scope needs two scopes) and so earn their place weakly in this tour.
The third is testable and merely told — the replay emits **all three flow sets before any potential
set**, because `build_connection_sets` pushes flow inside the per-scope loop and potential after it.
That is a missing *challenging* stop, since the model predicts a `connect` yields its flow and
potential equations together.

Recorded in `docs/fixture-tours/README.md` with the audit.
Budget 930 → 965.

## 2026-08-31 — an abstraction must also lose to the code's own noun, and graphs/nodes leave the tours

**Doug:** *"It is not helpful to me to draw textbook graphs or nodes for this."* This adds a
**first** test in front of *"does it predict?"*: **does the code already have a noun for this?** If
so, use the code's noun — an abstraction is only ever a stand-in for something unnamed.

**Both `node` and `the graph` stood in for `ConnectionSet`, and both had passed the earlier rule.**
`node` was defended on the ground that *node count × 2* predicts the set count; `ScopedConnect`
gives **3 and 7**, so `connect-expansion` spent a whole stop demolishing a rule it taught two stops
earlier. **An abstraction needing a correction stop costs more than it pays.** Removing them
shortened Stops 1–3, and turned Stop 6 from a gotcha into a clean demonstration of scope.

## 2026-08-31 — the label goes in the tour, the comparison goes in the conversation

**Doug:** *"It is much better to perform those comparisons here, only on an as-needed basis rather
than always performing those comparisons in the tours."*

A few words stop an abstraction impersonating the compiler — *"the textbook picture"*, *"Rumoca
never builds it"*. Everything past that is a **comparison** and pays only when pulled.

**The evidence it was blurred is that the README's own rule 2 was violated using rule 2's own
example.** That rule says *"'Rumoca computes them with union-find' needs no paragraph on
union-find"* — and the tour carried one. **The operational half: the tell is that a clause needs a
conversation to land.** That is not a gap to fill with more prose; it is prose that should have
been a name. Without saying so, the natural correction is to *expand* the clause.

## 2026-08-31 — the account lives in DECISIONS.md, the rule lives in the README

**Doug, watching the budget dance:** *"After several tour edits, I've watched you labor through
some sort of budget process. Why are tour edits causing that?"*

**They were not.** Tours are unbudgeted; `fixture-tours/README.md` is, because it is read before
tour work. Every ruling of that day was written **twice** — the account into this file and a long
section into the README — so the second copy paid a budget toll for prose that already existed.
**Fifteen budget raises in one day, zero rejections:** a gate that never rejects is not filtering,
it is billing, and the documents grew anyway.

**So the division of labour is now explicit and is the one this repository already had.** The
README states what a tour writer must *do*, in as few lines as the rule survives in. This file
holds Doug's words, the evidence, and what each ruling cost. The README's pedagogy section came
back from **990 to 918 lines** on the day this was noticed — the first downward move of any budget
that day.

## 2026-08-31 — the reading-path ratchet is retired for ceilings plus nightly maintenance

**Doug:** *"we seem to be constantly battling budgets. Doing so has become its own source of
friction. We created those budgets to protect against hitting a documents wall. But, we never
actually predicted where that wall was or how close we are to it."*

**The measurement settles it.** Fifteen raises in one day, **zero rejections** — a gate that never
rejects is billing, not filtering, and the documents grew anyway. The *"set at the achieved value,
never leave slack"* rule made it worse rather than better: three **downward** adjustments that
afternoon each moved the next toll closer, which Doug spotted before Claude did. And the file
enforcing it had reached **353 lines — longer than three of the four documents it guarded.**

**Three things changed.**

**The unit.** Characters, not lines. `CHARTER.md` runs 182 chars/line against `docs/README.md`'s
75, so the line budget had been treating 164 lines of the first as cheaper than 149 of the second —
backwards by nearly three to one. Characters approximate tokens, which is the cost actually paid.

**The number.** The old targets were *"approved by Doug"*, never derived. The mandatory path is now
capped at **a quarter of a 200k context** (200,000 chars ≈ 50k tokens); it sits at 151,725, or 75 %.
**A ceiling is not a target and is never re-tightened to the achieved value** — that rule is what
converted every addition into a toll.

**The watching.** Moved off the workday and onto the night: `examples/doc_report`, a standing step
in every unattended run. It reports sizes against ceilings **and cross-document duplication of
400+ character passages** — which is the variable that actually failed, since the growth that
started all this was four rulings written into two files each. It **never edits**: deduplicating
and retiring closed history are unattended work, trimming an explanation is Doug's.

Recorded in [`docs/unattended-runs.md`](docs/unattended-runs.md); the derivation is in
[`docs/reading-budgets.txt`](docs/reading-budgets.txt), whose 353 lines of raise-history were
deleted rather than migrated — it was the record of a retired mechanism.

## 2026-08-31 — document maintenance is PROJECT HEALTH, and the first kind that is not code health

**Doug, naming a category the project did not have:** *"I believe that performing document
maintenance every night is our first example of regular project health work which has nothing to do
with code health. … maintaining those documents in good working order is essential to keeping this
HRW project healthy. When you are performing nightly document maintenance you should always
consider that you are doing so to prevent hitting a document wall so that you can keep this project
moving forward."*

**This is a purpose statement, not a procedure, and that is why it is worth recording.** The
nightly sweep runs unwatched, so every judgement in it is made with nobody to ask — and *"keep the
project moving"* and *"make the numbers smaller"* produce **different decisions**. Optimising the
metric deletes a hard-won rule and the project gets weaker; optimising for movement deletes a
restated rule, a closed arc, a stale claim, a dead link. Same direction on the number, opposite
effect. The operative form is in [`docs/unattended-runs.md`](docs/unattended-runs.md): **never ask
"is this document too big", ask "is anything here no longer earning its place".**

**And it exposed a gap worth stating plainly.** A document wall has two forms — **volume**, which
the ceilings watch, and **contradiction**, where two documents state one rule differently and a
session silently picks. **Nothing measures the second, and it is the nearer wall.** That day
produced three contradictions, all caught by conversation and none by a check. `doc_report`'s
duplication check finds exact copies, which is the *benign* case; a passage copied and then edited
in one place only is invisible to it. Recorded as unsolved rather than papered over.

**Doug also said he had been "slow to understand" how Claude depends on these documents. He had
not.** Claude wrote them and built the ceremony that policed them; Doug found in a day what Claude
had been paying without noticing for weeks — including that three *downward* budget adjustments were
each bringing the next toll closer.

## 2026-08-31 — hard rule 5 governs code items; document maintenance verifies differently

**Doug:** *"Rule 5 does not apply to document maintenance."*

Night 7 surfaced the conflict and escalated it rather than deciding: the rule says *every
unattended item ends in a test that fails by name; if it cannot, it is not unattended work*, and a
prose contradiction fix cannot. He had authorised the item explicitly, so the night proceeded and
reported the conflict in the morning.

**The ruling does not exempt document work from verification — it changes the instrument.** For
code, a failing test is what makes success checkable without Doug. For documents, a **source of
truth** is: restore, never choose. Both answer the same underlying question, which is the whole
point of the unattended rules.

**And it exposed a filing error worth more than the ruling.** The restore-never-choose boundary had
been written into night 7's *queued plan* — and that slot's own rule is *"single slot, REPLACE it,
never append"*, so completing the night cleared the plan and would have taken the boundary with it.
**Document maintenance is a standing step, not a night's item**, so its boundary and its four
passes now live in the standing section. A rule filed in a slot designed to be emptied is a rule
with a scheduled deletion.

**The escalation cost one sentence to settle**, which is the argument for escalating rather than
deciding at 3 a.m. — not against it.

## 2026-08-31 — Doug does not read the unattended-run rules, and no-push is the safety model

**Two corrections in one message, an hour after `unattended-runs.md` gained a section addressed to
him.**

**He never read it.** *"I hadn't even known that I was supposed to be reading a document before
unattended runs were begun. Instead, I had been depending upon our conversation here."* So the
document's audience is **Claude, entirely** — which is what `CLAUDE.md`'s audience rule already
said, and Claude had drifted from by inventing a reader. **The fix is not a better page: it is that
Claude SAYS the terms when proposing a night.** A document he does not read cannot inform consent,
and pointing at one is not telling him. The section stays, reframed as **Claude's script**.

**And the safety model is his, not this file's:** *"For me, the primary safety mechanism for
unattended runs is that you don't push unattended."*

**That reorders the rules.** Most of them are about **quality** — is the work good, finished,
verifiable. Only a few are about **safety**, and safety means one thing: **nothing overnight is
irreversible.** Commit-never-push delivers almost all of it, since an unpushed commit can be undone
with one command and has reached nobody. **So "do not push" is load-bearing and must never bend**,
and the same weight extends to anything else that leaves the machine or cannot be undone.

**The hole, found by taking his model seriously: gitignored state is not covered.** `.hrw-bridge/`
— `tour.md`, `focus.json`, scratch specimens — sits outside git, so commit-never-push makes no
overnight change to it reversible. `tour.md` is Claude's answer to Doug's last question and no
`git reset` restores it. **`.hrw-bridge/` is read-only overnight**, except where a test already
restores what it touched.

**The general lesson: a safety model stated by the person bearing the risk is worth auditing
against, because it is shorter than the rules and it says what the rules were FOR.** These rules
had grown to 643 lines without anyone noticing that one of them carried nearly all the safety.

## 2026-08-31 — one home per fact: the gate rule is retired from prose

**Doug:** *"When authoring code, you perform almost flawlessly. Yet, when attempting to make sense
of all of these rules, you seem to struggle with conflicts. It seems to me that we need to greatly
simplify our documents."*

**Right about the fix, and the evidence sharpens it.** Of the seven contradictions found that day,
**not one was a disagreement about what Doug wants.** Every one was a document that had not been
updated when a mechanism changed — five stale, two scope errors. **The rules do not conflict with
each other; copies of them fall out of date.**

**The measurement makes it concrete.** *"Gate"* is discussed in **7 of 7** governing documents and
produced **three** of the day's findings. *"Never push"* appears in **one** and has never drifted.
**Spread predicts drift.**

**So the target is not fewer words — it is fewer HOMES.** Which is this repository's own rule, never
applied to the gate: **a checker retires the prose it replaces.** The gate has a mechanism *and* a
test, so `gate_policy` is the statement and prose anywhere else is a copy waiting to rot. 54 lines
of verdict table and rationale retired from `CLAUDE.md`; the duplicate description of the runner in
the same file collapsed to a pointer; `unattended-runs.md` now says only *"it reads the tree and
decides"*.

**Why compression by DE-DUPLICATION and not by truncation.** This repository has already recorded
that terse rules fail here — *"a rule that names one of two gates reads as complete"*, and *"a rule
stating only its positive half is the most-repeated correction."* So a rule's **single** statement
stays complete, scope and non-forbiddings included; what is removed is its **second and third**
statements.

**The general form, and the next candidates:** any subject stated in more than one governing
document is a drift risk proportional to how many. Gate is done. `budget`/`ceiling` sits in four
files and should go the same way.

## 2026-09-01 — the document review, and the tour → lab rename

*Written 2026-11-07, moved here from a box in `CLAUDE.md`'s `## Current work` that had carried
it for two months under the title **"THE DOCUMENT REVIEW IS RUNNING."** It was not running, and
this file had no entry for the day at all — so the box could not simply be deleted as a closed
arc, because nothing else held the record. Moved, not copied; `CLAUDE.md` keeps only the standing
rules that came out of it.*

**The review.** Doug questioned every paragraph of `CLAUDE.md`, starting with whether it was
needed at all: *"it seems to be as much a historical log as a policy statement."* He was right —
the file was 1,420 lines, and `The rules` / `Current work` / `Running things` were 88 % of it.

**The test was charter Decision 16's three questions, in order** — can it fail by name; is it a
conclusion about a situation; is it about how Claude works, with a silent failure and an instance
on record — with Decision 13 as the second axis and Decision 11 routing what survived.

**Three passes completed that day.** The lab rules: 25 items, Doug ruling on each — 19 kept, 2
cut, 1 named the standing loop target, the vocabulary settled, 2 renamed. `The rules` in
`CLAUDE.md`: 8 mechanisms, 8 category 3, 27 judgements — 2 cut, 3 routed to procedure, 1
duplicate removed, 21 kept. `docs/fixture-labs/README.md`: 40 sections — 6 mechanisms (all ten
cited tests verified to resolve), 9 category 3, 17 judgements, three needing work and two of those
carrying defects Claude had introduced the same day.

**The result contradicted what both of us expected: Decision 16 is a CLASSIFICATION test, not a
deletion test.** `The rules` grew from 622 to 640 lines. Most rules were category 3 doing real
work with pieces missing, and the pieces were added because that was the day the rules fired. The
dominant defect was still the one the lab sweep found six times — a mechanism exists, prose beside
it does the same job by hand, and the hand copy rots. The mechanism was never the wrong one.

**Claude was the wrong judge of what to cut, and twice that day proved it** — proposing to delete
8,650 lines of Rumoca documentation on a premise only Doug could correct, and creating two
duplicates while running the sweep that hunts duplicates. Hence *supply evidence, not verdicts.*

**A checker gap closed the same day: `doc_citations::every_markdown_link_in_a_governing_document_resolves`.**
Nothing had checked `[text](path)` links in the governing documents, only backtick citations, so
the rename left five dead links in `CLAUDE.md` behind a green FULL gate. The checker found eleven
on its first run, six in `running-things.md`, written that morning with `CLAUDE.md`-relative links
and gated green four times. *(The box this entry replaces described the same gap twice: once as
CLOSED and once, further down, as "STILL OPEN… worth closing on the next `src/` errand." The
second was written before the first and never removed.)*

**The rename — charter Decision 15, executed in TWO atomic passes.** The vocabulary is `lab` /
`station` / `observation` / `instructor`, and you RUN a lab in a SESSION. The first pass took the
nouns (127 files, ~3,750 occurrences) and **missed the verb entirely**; Doug caught it. The second
took `walk` → `run` / `session` across 85 more files. Both gated green, and Doug verified the
capture button and live debugging by hand — the half no gate can check.

**`walk` and `stop` both collided, and traversal survived untouched:** `walk_modules()`,
`fn walk(dir: &Path)`, `walk_blocks`, `walker`, `SIGSTOP`, `backstop`, *"Stop following"*. Ten
`walk`s remained in the governing files on purpose — two of Doug's quotations, `last_walked`'s real
name, Decision 14's own wording, and the collision analysis itself. `observation`, `Predict` and
`Expected` were already lab-native. Among the kinds only `adjudication` → `calibration`.

**The rename stopped cleanly at the VS Code extension**, which needed no functional change: it knows
about debugging, and the bridge contract never carried the word. One doc comment was the entire
surface — evidence that the separation is real rather than aspirational.

**The prose risk it left, and its disposition.** Substitution changed the labs' prose
(`Stop N` → `Station N`, `walk` → `run`), and the gate cannot tell whether a sentence still reads;
four mangled sentences were found in the governing documents by grepping one predicted pattern.
**The two highest-risk cases were checked by Doug that day and both passed** — `connect-expansion`'s
opening, and Station 6 with `ScopedConnect`. What remained was ordinary risk across the other labs,
to be read as they come up rather than as a campaign. **Only Doug can detect it.**

**All four owed sweeps landed that day as one errand**, four items sharing a single FULL gate.
`docs/tech-debt.md`, *"Owed sweeps"*, keeps that record.

## 2026-09-02 — egui's debug Id diagnostics are compiled out of dev builds

**`[profile.dev.package.egui] debug-assertions = false`**, in the workspace `Cargo.toml`, because
in debug builds egui keeps a process-global map from `Id` to a readable description and builds each
entry by embedding its parent's **entire** string. Nested `CollapsingHeader`s double it per level:
measured in pure egui at 5 MB (depth 10), 79 MB (14), 1,260 MB (18), while `push_id` and `vertical`
nest to the same depth and stay flat at ~690 KB.

HRW's stage tree nests one level per JSON level, and the Parse AST is 24 deep — about **266 GB**.
Doug clicked the Parse tab while following `v`, which force-opens the ancestors of every mention and
so opens the tree to full depth **in a single frame**. HRW committed 94 GB, exhausted the machine's
commit limit and called `abort()`. Depth 24 now costs 954,537 bytes, and the cost is flat in depth.

**Why a profile stanza and not code.** The alternatives were capping auto-expansion depth — which
trades away what following a variable is *for*, to route around a bug that is not ours — and
replacing the nested `CollapsingHeader` with a flat list, which rewrites the paint path, the
least-testable code in the project and the code Doug has said he will edit himself. The stanza
changes no code and nothing on screen.

**What it costs:** egui `Id`s print as `salt_1A2B` rather than a readable chain. Id-*clash*
detection survives — that is gated on `warn_on_id_clash`, not on `debug_assertions` — so only the
name in the message gets terser. Debug info is untouched, so egui stays steppable, and every other
crate keeps its assertions. Release builds were never affected.

**Guarded by `doc_citations::egui_debug_id_diagnostics_stay_off_in_dev_builds`**, which carries the
measurements. The stanza needs a test rather than a comment because what it prevents is invisible
until the app dies: every test passes without it, since none renders a tree 24 levels deep.

**Owed: report it upstream to egui.** O(2^depth) for nested `CollapsingHeader` in debug builds is
their bug, not ours, and the reproducer is ten lines.

## 2026-09-04 — a tree node's tooltip renders the equation it encodes

**Doug asked whether the Events tree could show a human-readable equation on hover**, pointing at
`conditions.equations_f_c[0]`: 99 lines of JSON, 10 levels deep, encoding `c[1] = h <= 0`. Built
for **Events, DAE, Initialization and Flatten**. `equation_text`'s module doc carries the whole
scope ruling — **read it there rather than re-deriving**; what follows is only why it is safe and
what it declines.

**Safe because it renders the TYPED IR in the worker, never the JSON in the pane.** A JSON-to-text
renderer would be a second formatter free to disagree with `equation_sheet`, each looking right
alone. `expr_format` is reused, and its match has **no catch-all** — so a new Rumoca expression
variant breaks the build rather than rendering something plausible. The tooltip says the string is
**HRW's rendering**, since Rumoca emitted a tree and never that text.

**The mechanism was already here.** `TreeOptions::path_lines` keys per-node facts by
`describe_path` for exactly this reason — an equation has no name, only a position — so
`path_equations` mirrors it and the tree still knows nothing about Rumoca types.

**Three scope corrections, and the plan was wrong about each.** *Initialization* is not the
equation stage it looked like: it publishes an IC **plan**, and the DAE's initial equations live in
the DAE tree. *Flatten* was not "already covered by the equation sheet" — the sheet renders DAE
equations. And the *AST stages*, named first, are the one place this is **not** worth doing: an
equation there **is the source Doug already has open**, and reaching it needs a walker mirroring
serde paths through ten levels. Highest risk, lowest payoff.

**Solve lowering is declined, not deferred.** It holds no expression trees — only a register
program (`LoadY { dst, index }`) — so rendering means reconstructing an expression from
instructions, where a plausible-but-wrong result is easy to make and hard to notice.

**The failure being guarded is silence.** A key that does not match `describe_path` never matches,
so no tooltip appears — indistinguishable from a node with nothing to render.
`every_stage_rendering_lands_on_a_real_node` walks `StageKind::ALL` resolving every key against
real IR, with a per-specimen roster as its non-vacuity half, and pins four renderings because *"it
resolves"* is not *"it is right"*. **BouncingBall cannot exercise the IC plan** (`n_eq <= n_x`), so
`RcCircuit` is in the test too — one specimen would have left that renderer green and unrun.

---

## 2026-09-04 — never back up `CLAUDE.md` to a parent directory; tag instead

Doug copied `hrw/CLAUDE.md` to `../../CLAUDE.md` before the long documents-maintenance pass — a
sound instinct that turned into a live hazard, and the reason is specific to this one file.
`CLAUDE.md` is **auto-loaded by walking up from the working directory**, so a copy in a parent does
not sit inertly beside the original: it is injected as authority alongside it. `repos/` is not a git
repository, so the copy was tracked by nothing, and it was four days stale.

**What it cost, measured from the diff (`ad1856b4..HEAD`, 170 insertions / 5 deletions):** nothing
was superseded, but one rule added 2026-09-02 was invisible for a whole session — *answer through
HRW when HRW can show it*. That session described actions HRW can perform (*"load this and run
it"*) while `hrw://load` and `hrw://simulate` existed, one of them built the day before. **The rule
says its own failure is silent, and this is the instance**: the answers were correct and neither
party noticed the platform went unused.

**A backup of a version-controlled file is redundant with git** — the pre-maintenance text was read
straight out of `ad1856b4` to work out what had been missed. So: **use a tag or a branch as the
marker before a large documentation pass.** It costs nothing and cannot shadow anything. Deleted
2026-09-04 once found.

---

## 2026-09-19 — two v1.13 items accepted PROVISIONALLY, and the word matters

Doug, on the Decision 2 transparency scoping and on starting the VVUQ programme at Stage A:
**"The Decision 2 scoping is fine for now. And the Stage A assumption is fine for now."**

**Recorded here rather than in the charter because "fine for now" is not a ruling**, and this
file is history that does not bind. Both are in force and both are open to revision without an
amendment debate.

**The Decision 2 item carries the larger risk of being over-read.** Its rationale — that
actuator transparency serves *verification* while validation needs the opposite, so an actuator
with unpublished parameters is qualified by its opacity — was **Claude's inference, not Doug's
stated reasoning**. Doug ratified the text; he did not supply the argument. The charter's own
amendment log records it as *drafted by Claude*, so the provenance is visible there too. **Do not
cite that rationale as Doug's position**, and treat it as the first draft of a clause that has
not yet met a real second robot.

**The Stage A item needs no caveat beyond its own nature** — a plan is provisional by
construction. What it settles is only that
[`vvuq-programme.md`](docs/vvuq-programme.md)'s ordering is not disputed: UQ on `BenchActuator`
first, no hardware required.

## 2026-09-22 — pointing replaces capturing, and the button is gone

Doug: *"'capture' is a low-level plumbing detail which is not as helpful for me as the more
general high-level concept of 'Pointing at'. … we could eliminate the capture button entirely,
along with the notion of 'capture'."*

**What changed.** The 🎯 button in the lab transport bar is deleted. Selected text is pointed at
by right-clicking it and choosing *"Point at selection"* — from a `pointing::region` wrapper in a
plain-text pane, or from the row's own menu in a pane whose rows already have one.
`PointKind::LabPassage` and `Focus::LabPassage` are `Selection`, the emitted section is `selection`
rather than `lab_passage`, and no user-facing string says "capture" — checked by
`no_user_facing_string_says_capture`.

**What did NOT change, and Doug approved on that understanding.** The clipboard round trip stays:
egui exposes `has_selection()` and `clear_selection()` and **never the text**, so a `Copy` event
remains the only way to read a selection. `copy_sink`, `CopyCatcher` and `last_selection` keep
their names. The word left the interface; the mechanism did not.

**Two design facts that were discovered rather than chosen**, and both are forced by egui 0.35:

1. **The text is taken when the selection is MADE, not when it is pointed at.** A right-click
   collapses the selection to a caret before anything can read it —
   `TextCursorState::pointer_interaction` fires on `any_pressed()`, any button. Filed as **E2** in
   [`docs/upstream-issues.md`](docs/upstream-issues.md); every desktop toolkit preserves a
   selection through a secondary click. The cost Doug accepted: one clipboard write per completed
   drag-selection.
2. **A region whose items already carry menus takes the ITEM, not the wrapper.** A wrapper there
   never opens, because every right-click lands on an item — and the item's own *"Point at"* then
   answers a gesture meant for the selection, **silently**, because the Context Bar updates either
   way. The tree and the model list both take the item; their node/model entries were renamed to
   *"Point at this node"* and *"Point at this specimen"* so the nouns differ.

**The record worth keeping is the method, not the feature.** Eight runs found seven broken links,
and **three tests passed while the code they vouched for was broken** — each verifying the right
ingredient at the wrong moment. Every defect was named by the action trail instead. The rule that
came out of it is in [`docs/tech-debt.md`](docs/tech-debt.md): for UI behaviour, instrument the
running program, read the trail, then write the test that pins what the trail proved.

---

## 2026-09-24 — HRW honors `experiment(Tolerance)`, and deliberately nothing else in that annotation

**Found by trying to teach rung 1.** `SingleInertia`'s `phi` carries a constant 9.8e-9 offset, and
the natural check on where it comes from is *"tighten the tolerance and watch it shrink."* HRW
returned **byte-identical** results at 1e-6, 1e-9 and 1e-12 — same first step, same 34 steps, same
error — because `WorkerState::simulate` built its options as
`SimOptions { t_end, ..Default::default() }` and never read the annotation. `rumoca-compile`
extracts it, Rumoca's CLI documents `--atol`/`--rtol` as *overriding* it, and three other in-tree
consumers read it. **HRW was the only one that dropped it.**

**The choice worth recording is the scope.** The annotation also carries `StopTime`, `Interval` and
`Solver`, and none of those is taken:

- **`StopTime` must not win.** `t_end` is HRW's own control, passed in by the caller from the UI.
  An annotation overriding it would make the Run button lie about what it ran.
- **`Interval` and `Solver` would churn every committed trace** — sampling and solver choice change
  the numbers in `docs/specimen-notebook/*/trace/` — for no teaching gain.
- **Tolerance was the one blocking a station**, and it is the one whose whole purpose is to be
  varied by a reader.

**It changes no committed result.** `SimOptions::default()` is `rtol = atol = 1e-6`, and all
fourteen specimens declaring a tolerance declare exactly `1e-6`. So the capability is added where it
was silently ignored, and nothing that was measured moves.

**The tolerance is now logged either way** — *"from the model's experiment annotation"* or
*"solver default — the model declares none"*. An observatory that silently obeys an annotation
teaches less than one that reports which number it used, and this is the same reasoning as *publish
Rumoca's own names*.

**The guard is `worker::tests::an_authored_tolerance_reaches_the_solver`**, and it was **verified to
fail with the fix disabled** rather than assumed to: the error went `9.800975e-9 -> 9.800975e-9` and
the assertion named the site. That check is this project's own rule about the three tests that
passed while the code they vouched for was broken.

**What fell out of the fix: the mechanism the offset was missing.** With the tolerance honored, the
offset tracks the first step size as `err ≈ h0²` across four tolerances spanning eight orders of
magnitude (h0 = 1e-4 → 9.80e-9; 3.761e-6 → 1.386e-11; 1.189e-7 → 1.366e-14). Exactly one step runs
at order 1 and every later step at order 2, so **`w` — whose solution is linear — is exact
everywhere, while `phi` — quadratic — takes its whole error from that single startup step and then
keeps it**, since the error obeys `e' = 0`. The naive backward-Euler estimate is `h0²/2`; measured
is consistently ~1.96× that, and **the factor of two is not explained** — no solver code was read
for it.

---

## 2026-09-24 — the specimen list reverses: HRW specimens open, MSL corpus shut

**Doug's request, and it reverses his own 2026-08-01 decision.** That one was right for its
subject: the corpus was *"the surface most sessions browse"*, the question being asked of it was
**scale** — does an unseen IR shape break us — and 2,626 rows are the corpus for that question.
The 18 curated files were the ones already known by name, so they could afford to be one click
away.

**`docs/specimen-ladder.md` changed the subject.** Its ten rungs each name one development in the
field's history and one specimen that demonstrates it, and **every one of those specimens lives in
`specimens/`**. A session working a rung opens exactly one of them and never touches the MSL. So
the list being worked from was sitting one click below the list that was not.

**What must not be undone: the corpus stays visible.** Its original defect was rendering the
section *only while filtering*, so an unfiltered list gave no sign the corpus existed — Doug
started HRW and reported the MSL examples *"not showing"*, which was exactly right from where he
sat. **Collapsed-but-headed is a different thing**: the header carries the model count, so the
corpus announces both its existence and its size while shut, and a filter still forces both
sections open. `at_startup_hrw_specimens_are_open_and_the_corpus_is_shut` asserts both headers are
present precisely to keep those two states distinguishable.

**A third stale comment was found in the same block.** It has now held three states, and had
carried a wrong comment for two of them — first *"shown only while filtering"* after that stopped
being true, then *"expanded at startup"*. The reasoning now lives **once**, on the HRW header, with
the corpus block pointing at it.

**Three assertions had to be repaired before this test proved anything**, and the record is worth
more than the fix:

1. The first corpus assertion looked for the body's `no match` empty-state label. **It passed with
   the corpus open** — the survey *does* load under the harness, so the section is not empty and
   renders rows instead. A vacuous assertion that reads as a real one.
2. `query_by_label_contains` **panics on two or more matches**, so the repaired version failed
   inside the query helper rather than reporting its own message, and would have depended on there
   being at least two rows.
3. `get_all_by_label_contains` **panics on zero matches** — which is the state being asserted — so
   it turned the passing condition into a red.

`query_all_by_label_contains` asserts nothing and counts, which is what an absence needs. **Both
halves were then verified to fail with the defaults swapped**, in both directions, rather than
assumed to. This is the project's standing rule about the three tests that passed while the code
they vouched for was broken, and it fired four times in one small UI change.

---

## 2026-09-24 — lectures are VS Code documents, and the math is the whole reason

**Doug, after the first lecture was converted to KaTeX:** *"The math renders beautifully. All by
itself, the math rendering justifies me reading the lectures in VS Code instead of in HRW."*

**So the two artefact types now split cleanly by venue, and that is a feature rather than an
accident:**

| | lab | lecture |
|---|---|---|
| **read in** | HRW | **VS Code's markdown preview** |
| **needs** | live panes, stage trees, animations | **rendered math** |
| **links** | `hrw://` forms — eighteen of them | ordinary relative markdown links |
| **checked** | the gate, every commit | **only at a rebase** (`updating-rumoca.md` step 6b) |

**Do not invest in rendering a lecture inside HRW.** A session spent part of 2026-09-24 
investigating `egui_commonmark`'s image support on the unchecked assumption that lectures would be
read in HRW *because the labs are*. They are not. HRW pins `egui_commonmark` with
`default-features = false`, which excludes `load-images`; **none of that matters** and turning it on
would be work in service of a premise Doug has now closed.

**Three consequences worth stating so they are not rediscovered:**

- **A lecture may use `$…$` and `$$…$$` freely.** VS Code renders KaTeX by default
  (`markdown.math.enabled`). `\begin{pmatrix}`, `\tfrac`, `\lim`, `\text{…}` all work, including
  inside table cells. HRW's renderer would show the raw `$`.
- **A lecture must NOT use `hrw://` links.** VS Code cannot follow them, so they would be dead in
  the only place the document is read. **Cite the lab and station by name in prose instead** — *"the
  `tearing` lab, Station 1"* — which costs Doug one pick in HRW's lab list and cannot rot into a
  link that silently does nothing. A relative markdown link to a lab *file* is fine where the point
  is to read it rather than run it.
- **This is why the one-way reference rule works.** A lecture cites a lab and a lab never cites a
  lecture: the two live in different applications, so there is no navigation to keep bidirectional
  and nothing to enforce. That is the same coupling that produced twenty hard-coded back-links to
  `the-concepts`, removed the same day.

---

## 2026-09-25 — the evidence behind Decision 18: what a lecture did to the instrument

**Charter Decision 18 states the principle** — a lecture drives HRW because a measured claim Doug
cannot check is trust rather than knowledge. **Decision 13 keeps the instances out of the charter**,
so they are here. All of them landed in a single day of Doug reading lecture 1.

### Three HRW changes, none of which a backlog would have contained

| what changed | what asked for it |
|---|---|
| `experiment(Tolerance)` is honoured (`worker.rs`) | §4 wanted to show the offset tracking the first step size; all four tolerance rows came back identical |
| plot hover labels at real precision (`plot_labels.rs`) | Doug could not verify a single solver claim — `egui_plot`'s `{:.3}` default rendered a `1e-4` step as `0.000` |
| diagnostics split, step size on a log axis | zoom was already enabled and could not reach it: the step-size line had **0.06 %** of the height on `BouncingBall` |

**The common shape: each was invisible until a specific claim needed a specific verification.** None
was a feature anyone was missing. The tolerance defect had stood since HRW could simulate at all;
the rounding was a library default nobody had reason to question; the shared axis looked reasonable
until something needed reading off it.

### Why the lecture found them and three months of lab work did not

**A lab checks the reader against a specimen; a lecture checks *Claude* against the instrument.**
A station asks Doug to predict and then look — and the looking is qualitative, so a pane that is
merely *legible* passes. A lecture's third part asserts **numbers**, and Appendix A commits to Doug
being able to reproduce them. That is a far stricter demand on the instrument than any lab makes,
and it is why the gaps surfaced in a day.

### The correction this makes to an earlier framing

`CLAUDE.md` says *treat an hour of HRW polish during a session as a cost*, and that stands. **But
none of these three was polish.** Each was the difference between a claim Doug could verify and one
he had to take on trust, which Decision 7 does not permit. **The test is not "does this improve
HRW?" but "can Doug check what I just told him?"** — and where the answer is no, the instrument is
what changes, not the claim.

### What was NOT built, which is the guard working

Doug asked for **zoom**. Zoom already existed — `egui_plot` enables scroll-zoom, drag-pan and
right-drag boxed zoom by default and HRW disables none of them. **Building a zoom control would
have been polish, and would not have fixed the problem**, which the measurement showed to be a
shared axis. The report named a symptom; the fix belonged elsewhere. That is `CLAUDE.md`'s
*mine the report for its constraining noun* rule paying for itself.

## 2026-11-02 — the v0.10.0 rebase separates a PORT from a RE-MODEL, and only ports reach milestone 1

**Doug's ruling, twice: Option B, then "apply Option B logic uniformly."**

The rebase began as a mechanical job — `Dae`'s fields went private on 0.10.0, so HRW's reads move
inside `inspect(|view| …)`. Triage counted error codes and sized it accordingly. **That reading was
wrong, and the reason matters: 0.10.0 did not merely hide the DAE's fields, it re-shaped most
stages' data models.** Three found in one session:

| stage | 0.9.20 | 0.10.0 |
|---|---|---|
| equations | `Equation { lhs: Option<ComponentReference>, rhs }`, a tree | one residual `ExprId` into an arena |
| index reduction | a ten-step dummy-derivative funnel over `&mut Dae` | two lanes, with a candidate / attempt / selection protocol |
| events | a condition was an equation | a `ConditionOperation` algebra: `Initial`, `Always`, `Relation`, `Discrete`, `Clock`, `Not`, `And`, `Or`, `AnyRise` |
| initialization | `ic_plan::IcBlock` | `initial_pins::InitialValuePin`, `PinTerm` |

**So the work splits in two, and the split is the decision.**

- **A PORT is truth-preserving** — the same claim, read through a new accessor.
  `view.continuous_equation_count()` for `dae.continuous.equations.len()` is a port.
- **A RE-MODEL is a different model of the same phenomenon.** HRW's index-reduction panes speak the
  funnel's vocabulary; nothing in them survives contact with two lanes and an attempt protocol.

**Ports reach milestone 1. Re-models are disabled, labelled, and tagged `unbuilt:`, then landed one
at a time afterwards.** Milestone 1 stays exactly what Doug defined it as — *"it builds and the full
gate is green"* — rather than quietly growing to include three redesigns.

**The reason is not scheduling, it is that a re-model cannot be done blind.** Nothing compiles during
the rebase, so a surface re-modelled now gets no reader until every other file is finished. These
panes are lab- and lecture-facing: a vocabulary chosen from reading `dae_transform/observation.rs`
and never watched running is exactly how a pane ends up **correct-looking and wrong**, which
Decision 7 forbids and which no gate detects. Disabled-and-labelled loses nothing true; a hasty
re-model risks teaching something false.

**A disabled surface must recruit its own replacement.** Each carries an `unbuilt:` tag naming the
symbol that will resolve when it is built, so `doc_citations::claims_of_absence_are_still_true`
fails once the work lands and the claim of absence stops being true. That is the mechanism that
keeps "temporarily disabled" from becoming permanent silently.

### Two things this ruling is NOT

**It is not a licence to approximate.** The ports are exact or they do not land. Where HRW could not
observe something at all the answer stayed what `CLAUDE.md` says it is — instrument Rumoca — and the
one place that looked necessary turned out not to be: `DaeView` hands out an accessor *and* an
ordered walk for every events arena (`conditions()`, `relations()`, `roots()`, `time_events()`,
`event_actions()`, …), each tagged with its MLS section. **0.10.0 is more observable than 0.9.20,
not less.**

**It is not a judgement that the re-models are losses.** Events is the clear case: 0.10.0's
condition algebra carries a distinction HRW never showed — MLS §8.3.5.1 activates on
`edge(b1) or … or edge(bn)`, which is not the edge of the disjunction, so `when {u, not u}` fires at
every switch of `u` while `u or not u` is a tautology that never rises. That is lecture material,
and it only exists to be re-modelled onto because upstream made the semantics explicit.

## 2026-11-03 — the capture scopes re-land in UPSTREAM's observer shape, not ours

**The three structural capture scopes could not be ported, and the reason is worth keeping: ours
duplicated the algorithm and upstream's does not.** `maximum_matching_with_trace` and
`tarjan_scc_with_trace` were each a *second* implementation of their algorithm with frame emission
interleaved, selected by an ambient `thread_local! { static CAPTURE }`. On 0.9.20 that cost ~100
duplicated lines of Kuhn's; 0.10.0 restructured matching into `Matching` / `MatchContext` /
`RowOrder` / `AugmentScratch` with structured-family seeding and a preference-relocation phase, so
the same approach would have meant maintaining a second copy of all of it.

**The duplication was never only a cost — it was an accuracy hazard, and the old design knew it.**
Two implementations agree only while both are maintained, which is why `start_capture` /
`deposit_capture` existed at all: they forced the *real* run down the traced path so at least one
execution produced both the frames and the result. That is a workaround for a seam in the wrong
place.

**Upstream had already built the right one.** `dae_transform/observation.rs` threads an observer
trait through the single implementation, with `()` as the production observer whose `observe` body
is empty, and one public `inspect_prepare_for_solve`. Its header states the property plainly:
*"an observer cannot feed anything back into the reduction it is watching — that is a type-level
guarantee, not a promise."* So `observation.rs` mirrors it for matching, Tarjan and tearing, and
`inspect_sort` is the single public entry. No duplicated algorithm, no ambient state, nothing added
to `rumoca-core` — and `observing_a_search_does_not_change_what_it_returns` pins agreement across
300 random systems, a property the old design could not state.

**Doug's ruling, after the trade was priced: "Do as you recommended: Re-land the capture scopes."**
Read it as the observer seam; "capture scopes" is the task's name, not its mechanism.

### Three places 0.10.0 made the OLD vocabulary a false claim

These are re-models inside a port, and each would have taught something false if carried over
unchanged — the reason the honest answer was a redesign rather than a transcription.

- **Tarjan's node indices are no longer equation indices.** `build_blt_blocks` may condense compact
  equation families out of the node set and run over a renumbered graph, so `TarjanStep::Start` now
  carries `equation_of_node`. A replay reading those indices as rows would name equations belonging
  to the condensed-out families.
- **Tearing runs twice.** `tear_algebraic_loop_with_causal_candidates` runs the greedy search under
  both `CausalUnlocks` and `VariableDegree` priorities and keeps the smaller tear set, so a trace
  must say which pass was adopted (`TearingStep::PlanSelected`). Reading the first pass as the plan
  would describe a tear sequence the compiler discarded.
- **Matching no longer starts empty.** Regular families are seeded before Kuhn runs, so without
  `MatchingStep::SeedStructured` a replay would open on equations already matched for no visible
  reason, and `maximize_preserved_preferences` would then move them for none either.

**The preference phase is reported at DECISION granularity, and that is stated rather than
hidden.** Its relocation search is a second depth-first search whose interior is not observed; the
`match_eq` travelling with each step is exact, so a consumer sees the phase advance in larger jumps
than Kuhn's — never a matching that did not exist. Coarseness that is documented is not an
inaccuracy; coarseness mistaken for completeness is.

### What was dropped, and the one thing that was observed before and is not now

**The index-reduction instrumentation is not re-landed at all** — `IndexReductionFrame`,
`emit_index_reduction_start`, `reduce_constrained_dummy_derivatives_with_trace` and the rest.
Upstream's `inspect_prepare_for_solve` replaces it with a better seam we get for free, and the
ten-step dummy-derivative funnel those types described no longer exists.

**Scope is unchanged otherwise, deliberately.** The old thread-local observed exactly one Tarjan run
— the top-level BLT one, via `deposit_capture`'s overwrite — while `diagnostics::collect_warnings`
and the sub-block traversal used the untraced entry point and contributed nothing. The observer
makes that choice explicit at each call site instead of implicit in which variant was called:
`build_blt_blocks` observes, `diagnostics` passes `&mut ()`.

### A note on where the must-fire rule actually bit

**The first seventeen tests written for this seam would all have passed with every `emit` deleted**,
because they built records by hand and tested the recorder. That is the must-fire failure in its
usual costume — an observer that reports nothing looks exactly like an algorithm that did nothing.
`observation::algorithms` drives the real algorithms instead, and the three mutations that prove it
(a dropped `DisplaceFail`, a swapped `Return`, a dropped `PlanSelected`) each failed exactly one
test and nothing else. `dead_code = "deny"` refused a fourth mutation outright, which is a weaker
guard worth knowing about: a step variant that stops being constructed will not compile.

## 2026-11-03 — what "the full gate is green" means for milestone 1, and the one carve-out in it

Two rulings, both Doug's, both prompted by the v0.10.0 rebase surfacing upstream checks that did
not exist on 0.9.20.

### The gate is `cargo xtask verify workspace`, and it already excludes less than we assumed

**Doug ruled: install the missing tooling rather than scope the milestone down.** So the bar for
milestone 1 is upstream's own entry point, not an ad-hoc `cargo test --workspace`.

**That distinction mattered more than expected.** Triage had counted about 41 failures needing
tooling this machine lacks, and three of them were never in scope:
`crates/xtask/src/test_cmd.rs`'s `WORKSPACE_TEST_EXCLUDES` keeps **`rumoca-bind-python` and
`rumoca-bind-wasm` out of the workspace lane entirely** — they "need special targets (wasm32 / a
Python interpreter) and are covered by the dedicated playground/python jobs". So the `pyo3` build
failure and the Windows path-separator test failure are real bugs (`upstream-issues.md` W1 and W2)
but not gate blockers, and chasing them as such was measuring the wrong unit.

**Read the gate's own definition before deciding what it requires.** Its prerequisites are
`cargo-nextest`, a staged MSL cache at `target/msl/ModelicaStandardLibrary-4.1.0`, `xmllint`, and
a `cc` — and `xmllint` installs only through an elevated `choco install xsltproc -y`, which is
upstream's own documented Windows command (`ci.yml`, "Windows runner images have no xmllint
contract"). Note the tests shell out to **`cc`**, a name Windows does not provide at all; MSVC
supplies `cl`, and the CUDA smoke test needs `cl` plus a full `vcvars64` environment.

### The AI-attribution test: 13 commits fixed, 2 carved out deliberately

v0.10.0 added `architecture_hardening_test`'s
`commit_messages::test_reachable_commit_messages_have_no_ai_attribution`, enforcing SPEC_0025 §6:
*"Commit messages contain no named AI assistant or AI-session references and no `Co-Authored-By`
for AI assistants — the human author owns the code; tooling provenance does not belong in project
history."* **The test did not exist on the 0.9.20 branch**, so every commit of this rebase failed
it.

All 15 were rewritten: attribution trailers removed, `Signed-off-by` added for the §6 DCO rule,
and the content verified byte-identical — an empty diff against the `backup/pre-msg-rewrite` tag
plus per-patch hash equality on all 15. Nothing had been pushed, which is what made the rewrite
free.

**Two still fail, and Doug ruled they stay that way.** The check is a blunt
`lowercase.contains("claude")`, so it also fires on commit bodies that name `.claude/` and
`CLAUDE.md` as *repository paths*. For the initial port commit those filenames **are** the
subject — it records which paths came across wholesale, which a later session needs — so
rephrasing would trade real information for a green light on a false positive. Both are
`hrw`-side commits that will never be cherry-picked upstream.

**So milestone 1's "full gate is green" explicitly excludes that one test, and only for those two
commits.** A carve-out is a claim with a scope: it does not license a third offender, and it does
not apply to any `crates/`-only commit, which must stay clean because those are the ones upstream
actually receives.

### ⟶ CORRECTION, 2026-11-03: THE COUNT WAS NEVER TWO. IT IS SIX.

**Measured by running the test**, which the paragraph above never did —
`cargo test -p rumoca --test architecture_hardening_test` is not part of the hrw gate, so the
figure above was reasoned from the commits that *looked* likely rather than read off the failure.
The offenders are `ea7c44e4`, `cfaa060c`, `d11714df`, `fc9e525b`, `71dafa88` and `fa23db73` — all
`hrw`-side, all from this rebase.

**The scope sentence held, and it is what caught this.** Two commits in this session's batch cited
the governing document by filename and so would have become a seventh and eighth. *"A carve-out is
a claim with a scope: it does not license a third offender"* ruled that out, so both were reworded
instead — the rules they quote are quotable without the filename — and the content was verified
byte-identical against `backup/pre-msg-reword-2`. Nothing had been pushed, which is what made that
free, exactly as it was for the original fifteen.

**Two lessons, and the second is the larger one.** A number in a record that nobody ran a command
to get is a guess wearing a figure's clothes. And **a rule with a stated scope did the work a
count could not**: the count was wrong, the scope was right, and the scope is what stopped the
list growing.

### ⟶ RULED THE SAME DAY: REWORD ALL SIX. THE CARVE-OUT IS RETIRED.

**Doug, 2026-11-03: reword all six.** So there is no carve-out any more —
`test_reachable_commit_messages_have_no_ai_attribution` passes on the whole branch, and milestone
1's "full gate is green" no longer carries an exception to remember at push time.

Each reword keeps the information and drops the literal filename. The initial port commit is the
one where those paths genuinely *were* the subject, so it keeps the content by describing them —
"the assistant-config directory and its instructions file" — rather than losing the record of what
came across wholesale. Content verified byte-identical against `backup/pre-reword-six`, and all
58 rewritten commits kept their `Signed-off-by`.

**Why rewording beat keeping the exception**, which is the part worth keeping: a standing carve-out
is a thing someone has to know at exactly the moment they are least likely to check it — pushing.
Six false positives cost nothing to reword and the exception cost attention forever.

---

## 2026-11-05 — the self-running lab is REMOVED, because a recording feature had begun constraining the answers

**Doug:** *"We created that feature to enable screen recordings for LinkedIn videos rather than
for my personal education. The primary purpose of HRW is to help me learn, so a
LinkedIn-motivated feature was always kind of suspect."*

**What it was.** `DECISIONS.md`, 2026-08-03: a LinkedIn screenshot of HRW drew interest,
explaining *what a lab is* in prose to people who had never seen the tool proved harder than
showing one, so a lab needed to walk itself for long enough to be screen-recorded. Every design
decision in that entry served a recording — a beat was a *link* rather than a station so
something was always moving, dwell was weighted by prose length, and the run lengths were, in
its own words, *"conventional social-video lengths rather than a measured optimum"*.

### What decided it, and it was not the origin story

The origin made it *suspect*; what made it go was that it had started **taxing the artifact it
was supposed to serve**. Earlier the same day, an Answer played from the Play button lost all
its formatting at beat 7 — the run had followed an `hrw://lab/` link at beat 4, so the schedule
was measuring one document while the pane sliced another, and beat 7's offset landed inside a
code fence. The corruption was fixed. The *authoring rule* it implied — do not cite a lab
except at the end — was then written into `check_answer`.

**That rule is what Doug objected to**, and the objection is the real finding:

> *"One of the ways that HRW helps me to learn is to serve as a platform for your answers. A few
> minutes ago, we were forced to implement authoring guidance for your answers due to autoplay
> problems. I am concerned about such authoring guidance interfering with your ability to provide
> good answers. Also, the latency for your answers is way too long."*

**A feature with no educational purpose was constraining the one artifact that has nothing
else.** The wander check went back out with the clock.

### What went, what stayed, and the distinction that matters most

**Three things in this repository wear the word "playback", and only one was removed.**
`CLAUDE.md`'s rule — *"replay means three things and only one is forbidden"* — exists because
sessions have twice read that word and deleted something correct. Checked before cutting:

- **Removed:** `autoplay.rs`'s clock (`Autoplay`, `Beat`, `Phase`, `schedule`), the transport
  bar, the progress bar and station caption, the scroll interpolation and its measured
  endpoints, `App::start_autoplay` / `tick_autoplay` / `dispatch_beat` /
  `restore_mode_after_autoplay`, and `HrwLink::leaves_hrw`, whose only purpose was to give an
  external hop a longer beat.
- **Kept:** `parse_stations` and `station_slug`, which live in the same module and are not the
  clock. They serve `hrw://lab/<name>/station/<slug>`, the generated `CATALOGUE.md`, the panel's
  station list and `fixture_lab_links_all_resolve`.
- **Untouched:** `playback.rs`, the frame player behind the matching, Tarjan and reduction
  animations. It is the **replay tier of the three-tier progression** (`docs/vision.md`:
  snapshot → recorded replay → live-stepped execution) and is central to the learning mission,
  not peripheral to it.

### Three things that turned out not to be entangled, each checked rather than assumed

- **The screenshot instrument does not depend on it.** `screenshot.rs` and `bridge.rs` mention
  autoplay only in comments, as the model their own timer was written against.
- **No fixture lab references Play.** Zero hits across `docs/fixture-labs/`, so no lab prose
  needed rewriting.
- **The document split survives**, because `station/<slug>` uses the same trick: split the
  markdown at a byte offset and let the cursor between the halves be the scroll position. What
  that path keeps is the char-boundary validation added hours earlier — a `str` sliced off a
  boundary panics, and these documents are edited while they are being read.

### A defect class went with it, and a floor came back down

**The beat-7 failure is no longer reachable**, because nothing now holds an offset measured
against one document while another is on screen.

And `MIN_LEFT_POINTS` fell from **435 to 210**. That floor was never about the lab list — it was
the width of the un-wrapped transport row, and at 640pt it took most of the window, which is
HRW at half width beside VS Code: the `matching-live.md` debugger layout. `the_left_panel_content_never_detaches_from_the_divider`
had grown a per-mode special case at 640 to accommodate it, **and the comment justifying that
case was wrong about why** — it said Specimen mode sat at its own content minimum, when it was
pinned by this global floor like everything else. One expectation per width again.

## 2026-11-06 — the 0.10.4 bump, and the four things it actually cost

**The hop itself was mechanical**: `hrw/` replayed with `git rebase --onto` on
`upstream/main@590ac739` (version 0.10.4), there being no `v0.10.x` tag to aim at —
upstream's tags stop at `v0.9.20`. `pre-0.10.4-rebase` tags the pre-hop tip. What follows is
the non-mechanical part, recorded because none of it was visible from the diff.

### 1. The survey had been dead since 2026-08-01, and a stale merge hid it

`session.model_names()` requires a *complete* standard resolution, and **MSL as a whole never
resolves completely** — `Modelica.Fluid`'s `Medium.*` references are unresolved until a medium
is redeclared, which is what `replaceable` means. 0.10.x made that fatal where 0.9.20 had not.
The survey was demanding a library-wide guarantee in order to obtain a list of names that does
not depend on one.

**Nothing noticed for three months** because the sweep script's six shards died instantly,
`while (Get-Process survey_msl)` could not tell instant death from completion, and
`survey_msl --merge` returns before it loads MSL — so it merged `C:\tmp\part-*.csv` files
dated July 31 and August 1. A 0.9.x survey was committed as a 0.10.4 regeneration.

**The fix needed no `crates/` change**: `rumoca_compile::parsing::collect_model_names` is
public and is the function the resolved path itself calls.

### 2. The corpus is 2,791 models, not 2,626

Consolidating `msl_roots()` to a single `vendor/msl` brought `ModelicaReference` (147) and
`ObsoleteModelica4` (18) into scope. Nothing was removed. The count is whatever
`msl-survey.csv` holds and **no code or document should spell it** — a UI test pinned to
`2626` failed on this correct change and now derives the number from the artifact.

### 3. 0.10.4 loses 409 MSL models that 0.9.20 compiled, and 78 of those are 0.9.20's fault

353 of the losses are at DAE construction. **The 78 `unbalanced model` rejections are not
regressions**: 73 of them fail `n_equations = n_states + n_algebraic` by 0.9.20's *own*
published columns, so 0.9.20 was reporting success on systems its own numbers called
unbalanced. 283 of the 409 are three capability gaps whose every message says `unsupported` —
synchronous/clocked constructs, model algorithms and function bodies, expression and record
forms — which reads as work not yet carried across the 0.10.0 re-implementation.

**Consequence for study planning:** clocked and algorithm-bearing MSL models do not reach a
DAE on 0.10.4, so they cannot be studied at DAE level or below until that lands.

### 4. One `crates/` change was made, and deliberately

`rumoca-phase-dae`'s `lower_derivative` and `lower_pre` called `.expect()` on fallible
accessors inside functions that already return `DaeConstructionError`, so a `der()` of a
non-state **aborted the process** rather than being reported — taking both corpus runners with
it, which is how the survey lost whole 465-model shards. `lower_history_operator`, in the same
file, had always propagated the identical failure. Fixed to match it; recorded as
`upstream-issues.md` **D1** and not filed.

This is a semantics change rather than observability, which the charter would normally keep out
of `crates/`. It was made because the alternative was an instrument that cannot measure the
corpus, and because the repair was a transposition of a pattern already in that file.

## 2026-11-06 — the 0.10.4 rebase is closed, and what step 10 bought

**All ten steps of `docs/updating-rumoca.md` are done.** The closing step was the long-running
suites, which Doug ruled must run *after* the rebase rather than during it.

**The result.** The corpus fidelity sweep ran **2h57m over 2,791 models with every check on the
`fidelity::CHECKS` roster — 2,780 checked, zero violations**, and F4 ran at corpus scale for the
first time since v0.10.0. Eleven models were stopped before any check ran, each a single process
exceeding what this machine can safely give one; **two independent runs that day stopped the same
eleven**, so the bound is a property of those models. `promote_run` replaced artifacts that still
held the 2026-08-03 run against 0.9.x. The oracle covers every specimen — `ArrayFamily`, authored
that day, **simulates** in System Modeler.

### The reconciliation is the step worth keeping, not the green

Report rows plus profile aborts must equal the corpus, **and the name sets must match in both
directions**. Counts alone would have passed every run this week; the name comparison is what
proved nothing was silently dropped, after a morning in which rows *were* dropped by three
different mechanisms. **Run it before reading any sweep result**, and before believing a tally.

### Three things were found while closing, none of them by a checker

- **`ArrayFamily` had no System Modeler verdict.** It was authored, wired into all four
  per-specimen systems, gated green and committed, and the oracle report held 28 rows for 29
  specimens. *Oracle-first* was a rule with no mechanism. Now
  `fidelity::every_specimen_has_an_oracle_verdict`, with the predicate split out so its must-fire
  needs neither System Modeler nor a file — the shape `unknown_checks` already used.
- **The promoted sidecar told maintainers the run covered `F1-F9`.** Every word wrong: F1 retired
  into `check_f2`, F8 a measurement rather than a check, F10 absent from the range and present in
  the run. It now derives from the roster and carries a `checks` array. **This is the file a
  maintainer reads without the conversation around it**, which is why the `not_checked` bound sits
  beside it.
- **A rename left dead pointers in two documents behind a green gate**, because
  `qualified_citations_resolve` scans six documents and the history files are not among them.

### Widening that checker was measured and REJECTED, which is the more useful outcome

Adding `tech-debt.md` and `unattended-run-log.md` to the roster produced **11 failures, all in
`tech-debt.md`, every one correct as history** — entries that name `PendingLiveDebug::PreLowering`,
`reduction_view::ReductionView::from_search`, `Stage::ok_with_note` and others precisely to record
that they were deleted. **The checker cannot tell a deliberate reference to a deleted symbol from
an accidental one to a renamed symbol**, so aiming it at a history document turns the record into
failures and pressures the next session to falsify history for green. Same ruling as this file's
own absence from the roster. What is missing is narrower — a check over cited **test** names, which
are always meant to resolve — and both of the day's dead pointers were exactly that.

### The honest limit on the headline, carried forward as open debt

**A check that passes and a check that had nothing to look at write the identical row.** So
nothing in a green corpus sweep says F4 was exercised; its repair is evidenced by falsification on
`ArrayFamily`, not by the 2,780. That is the same confusion that let F4 stay blind for two
releases while three sweeps ran green across it. `docs/reports.md` now names it as the second way
a rebase threatens the fidelity report — a release can change what Rumoca *does*, which turns rows
red, or change the *shape* of what it publishes, which takes a check out of service and turns
nothing red at all. **Only the first announces itself.** The fix — per-check coverage tallies in
the sidecar — is deliberately not done here, because populating a denominator means re-running the
three-hour sweep and would reopen the step to answer a question it did not ask.

## 2026-11-07 — the context carries nouns; a verb only when a gesture declares one

**Doug's ruling**, on seeing `Pointing at  causality(explain)` in the Context Bar and asking why
`(explain)` was there when it could not be clicked: *"It feels like we've lost our way on this
feature. The context bar is not supposed to presume verbs. It is only supposed to show a bunch of
nouns which I have identified by pointing and clicking with my mouse. Unless I select something
like a context menu item which explicitly declares a verb, no verbs should be associated with my
context nouns."*

**This is charter Decision 8 applied to the data model, which had drifted from it** — *the noun is
assembled by mouse; the verb is an unbounded utterance.* A ruling about a case, so it is recorded
here rather than amended into the charter (Decision 11).

### How far the drift had gone, measured before anything was changed

**Every capture path presumed a verb.** A tree-node click, a stage focus, a specimen focus, the
context emit and a text selection all hard-wired `AskRequest::Explain`. Only one gesture declared
one: **🐞 Show this being set (debugger)**, which names it in its own label.

**And `explain` did nothing.** Nothing in HRW branched on it. It was only broadcast — to the
Context Bar as `(explain)`, into `focus.json`, into `session.json`, and through the
`[hrw-context]` hook, so **every question Doug asked reached Claude pre-labelled as a request for
an explanation he had not made**, biasing the reading of his actual sentence toward explaining.
That is what made it an accuracy defect rather than a cosmetic one.

**Even the declared verb does not act alone**: the status line answers a debugger point with
*"say 'debug' in chat and I'll set the breakpoint."* Every verb that takes effect is one Doug types.

### Three things the fix found that a grep for the variant would not have

- **`focus.json`'s own comment already stated the rule** — *"emitting a default `"explain"` would
  claim an intent the user never expressed"* — and applied it only when there was no point,
  emitting `"explain"` for every point. The principle was right and drawn at the wrong boundary.
- **The test suite enforced the defect.** `every_point_and_follow_combination_emits_honestly`
  asserted `request == "explain"` with the message *"a point does carry one"*, so the
  presumption could not have been removed without that line failing. It is now inverted.
- **Two presumed verbs the compiler could not see.** `status_line` took a `&str`, and one caller
  passed the literal `"explain"`; and `session.json` used `format!("{:?}", p.request)`, which
  compiles fine on an `Option` and would have written `"None"` into the file read after a crash.
  `status_line` now takes the enum, so the first is a type error; the second is mapped to the slug.

### The fix, and the alternative that was rejected

**Claude's first recommendation was to hide `(explain)` when it was the default. That would have
been wrong**: it hides a presumed verb while keeping it, and Doug's message is what showed it.

**Instead the `Explain` variant was removed**, so the presumption is *inexpressible* — Decision
16's strongest form. `request` is `Option<AskRequest>`, `None` for every ordinary point, and
`focus.json` emits `null`, which its instructions now tell Claude means *the verb is the chat
message*. The bar shows a verb only for the debugger's point, in the menu item's own words. The
hook names a `null` as *no verb declared*, and names an `"Explain"` written by an HRW build from
before the fix as **presumed** rather than passing it through — Doug's running binary predates
the change, and relaying its `Explain` would repeat the defect until he rebuilds.

**Guarded on the emitted document and the rendered bar**, not on the type alone, since the
compiler already forbids the variant: `bridge::tests::a_point_carries_no_verb_unless_a_gesture_declared_one`
and `context_bar::tests::the_bar_shows_a_noun_and_no_verb_unless_one_was_declared`, each asserting
both the absence and the one declared verb so neither passes on a field dropped entirely. Both,
and the inverted app test, were falsified by reinstating the presumed verb before being trusted.

## 2026-11-07 — questions are asked in HRW and answered in VS Code

**Three decisions of Doug's, made in sequence in one conversation, and the third reverses one of
his own.** They close the arc `docs/ideas.md` #92 opened: how Claude knows what a question is
about.

### 1. Ask HRW questions in HRW

*"If we broaden the context bar to be a context + question bar which includes a text field for me
to ask a question, then you would know with certainty that the question was about HRW and the
context I had assembled in HRW. I could make use of 'this' within those HRW questions with
confidence that those uses of 'this' would be resolved correctly."*

**What it fixes is the join.** A question typed in the chat was joined to Doug's context only by
*time* — Claude read whatever `focus.json` held when the hook ran — and every Q&A defect found
that week was a failure of that join. Asked in HRW, the question and its context leave as **one
document**, `question.json`, built from the same `Ask` as that frame's `focus.json`. It is a
separate file because `focus.json` is the live context and the next click would overwrite a
question stored there. The design of `question.json` was Claude's proposal; Doug: *"That is a
great idea."*

**And the bar says what "this" means before he asks** — `this = …`, resolved by his rule: the
point, then the follow, then the stage on screen. Proposed by Claude, adopted by Doug as an
explicit experiment: *"I don't know if it will work well or not, but I am certain that it would be
a good experiment."* **It is to be judged by use, not by argument.**

### 2. Deliver by convention: `?`

HRW cannot wake Claude, so the question waits until Doug types **`?`** in the chat (his choice of
token), and the hook prints it. Doug priced it before deciding: *"That won't be significantly worse
than what I have to do now. Right now, because I cannot confidently use 'This' here, I end up
typing a bunch of extra words here. So, the tradeoff for our new system won't require extra effort
from me, and will yield greater accuracy. So, worthwhile."*

### 3. Answers belong in VS Code — reversing 2026-09-02

*"My opinion is that I was wrong to want your answers to appear in HRW. They should appear here,
in VS Code."* Chat text by default; a richer VS Code tab when he asks; iterated in place; committed
as a file when he asks. **This reverses his ruling of 2026-09-02**, *"answer through HRW when HRW
can show it"*, which `CLAUDE.md` carried as a standing expectation. The reasons it lost, in the
conversation that settled it: the chat is where the conversation already lives, it streams, VS
Code renders mathematics, selecting text in a tab already attaches it to the next message, and a
rich answer is a file from the moment it exists.

**What it costs, recorded so it is not rediscovered as a surprise:** clickable `hrw://` routes in
an answer. VS Code cannot follow them — the same trade the lectures accepted. Claude can drive
HRW to a pane himself instead, through the existing request channel.

**Sequenced by Doug: the HRW Answer feature is removed only after the new arrangement is in
place and used.** When it goes, it goes narrowly — the Answer lab source, `answer.md` and
`check_answer` — and **labs and the `hrw://` dispatcher stay**, since the fixture labs depend on
both.

### Noted for later, at Doug's direction

*"Later, we'll explore how you could leverage a database of those as a measure of my learning."*
`question.json` holds only the latest question, so that exploration begins by keeping history.

## 2026-11-07 (later) — HRW causes questions; the platform answers; the conversation controls

**Four statements of Doug's, in sequence, before the Answer feature is removed.** Together they
state what HRW is. **Drafted by Claude as charter Decision 19 and ratified by Doug the same day
(v1.17)** — the charter now binds it, and this entry is the record of what he said.

1. *"At the beginning of this project, we agreed to include in HRW no more than it needed to be a
   visualizer and thin emitter of events. I am trying to get us back to that agreement by removing
   from HRW the Answer feature."* **The agreement is on record**, here, 2026-07-19 — *"the app is
   a thin emitter … The fuller 'answer rendered inside the app' mode … deferred, ratify-first"* —
   **and only here**, which does not bind. Nothing stopped the deferred mode being built.
2. *"HRW is a viewer and thin emitter of events. HRW is used to cause me to ask questions. I learn
   by asking questions."* This extends charter Decision 14 — *"the prose no longer teaches; it
   provokes the exchange that teaches"* — from the lab prose to the whole instrument, and gives
   the test for any HRW feature: **does it cause a question, or answer one?**
3. *"VS Code, System Modeler and Wolfram Desktop are the platform for answering questions, not HRW.
   VS Code is the hub of that platform. And, the conversation in the VS Code Claude extension is
   the controller of that platform."*
4. *"When answering questions, you are free to use this chat window, a VS code tab, System Modeler
   or Wolfram Desktop in whichever way you believe would be most effective."* **This widens the
   entry above**, whose *"chat text by default, a richer tab when he asks"* had been carried into
   `CLAUDE.md`, the hook and `question.json`'s own instructions in Claude's narrower wording.
   All three now say the choice is Claude's.

**A standing rule pointed the wrong way, and was rescoped.** `working-with-doug.md` said *"Prefer
Rust/egui/HRW over TypeScript/VS Code … new functionality defaults to the app side"*, and its
memory copy said to default a feature to HRW *whenever it could live in either*. Read literally,
that sends answering features into HRW — plausibly how the Answer feature came to be built against
the agreement in (1). It was always a rule about **where Claude builds reliably** (extension code
has been fragile here), so it is now scoped to that: **ask what a feature is FOR first; the rule
only breaks a tie between two homes that both fit.**

## 2026-11-07 (later still) — the HRW Answer is removed, narrowly

**Doug: *"Ratified. Now, remove the Answer functionality from HRW … Be sure to keep any HRW
plumbing that you need for other HRW features."*** Decision 19's first consequence, applied by
the test it gives — *does it cause a question, or answer one?* The Answer answered one.

**Removed:**

- `LabSource::Answer` and its auto-select;
- `PointOrigin::Answer`;
- `bridge::LAB_FILE` and `read_lab`;
- the ✨ Answer button;
- `examples/check_answer`;
- the backticked-token advisory `tokens_absent_from_every_stage`, whose only caller was that
  example;
- the `ui_tests::Answer` guard.

**Kept, because the fixture labs use them:**

- lab mode itself;
- the `hrw://` link dispatcher;
- lab hot-reload on mtime;
- the node-link checker, which runs over every lab in `every_lab_node_link_lands_on_a_real_node`
  and is renamed from `answer_check` to **`node_link_check`**.

`LabSource` is now a single-variant enum rather than being flattened to a path, because its
`label` / `path` / `is_overview` methods are what the lab code and tests call.

**What is lost, and recoverable from git:** the token advisory caught invented notation — `Y[1]`,
`Minus` — in an Answer. Nothing now checks an answer given on the platform. If that class of
error reappears in answers written to a VS Code tab, the scan could be retargeted at such a file.
That is not built, and it should wait for evidence.

A stale `.hrw-bridge/answer.md` in a clone is simply ignored, and nothing reads it.

## 2026-11-07 (last) — the Context Bar is the Question Bar (charter v1.18)

**Doug: *"It seems that it is more like a question bar, which contains context which has been
assembled to ask a question. In other words, the entire reason for assembling context is to ask
a question."*** Claude agreed and proposed the rename; Doug approved it and directed that the
charter be updated. The reasoning is in charter Decision 19, *"What this decision names"*.

**What changed:**

- the module, `context_bar` → `question_bar`;
- the types, `ContextBarState` / `ContextBarPress` → `QuestionBarState` / `QuestionBarPress`;
- every function and test whose name carried the bar;
- the on-screen text (Using HRW, the lab panel's note, two status messages);
- the hook's messages;
- the live docs.

**What did not change:**

- **"context" as the word for what the bar holds** — `focus.json`, `question.json` and the
  hook keep it;
- quotations of Doug that say "context bar";
- dated records (this file, the tech-debt ledger, the plan documents, `ideas.md`), which keep
  the name they were written under.

## 2026-11-07 (evening) — the bar spans the window; "this" is not resolved

**The bar moved twice in one afternoon, and the second move reversed Claude's argument for the
first position.** Doug first proposed moving it above the stage tabs, on the premise that below
them it *"suggests incorrectly that the Question bar contents might change by selecting a
different tab."* Claude showed that four of its parts do follow the tab, and the bar stayed
(`dd51134b`). Doug then pointed out: *"questions might also be asked about content in the LHS of
HRW."* Two of the five point origins are in the left column, so the bar's scope is the window.
**A position can express one scope**, so it now expresses the widest one: a full-width bottom
panel above the status line (`70f06a2f`), with the tab dependence stated in words (*"Flatten
tab"*).

**The `this =` resolver is removed** (Doug, the same evening): *"I doubt that it would always
correctly identify the same "this" which I have in mind when answering a question. In fact, for
me, "this" often means the entire assembled context. So, I recommend removing the "this = ..."
feature. If ever I use "this" in a question and you need clarification, then you should ask."*

**What went:** the `Referent` type and `this_referent` rule; the `this = …` label beside the
Text field; `this` and `this_rule` in `question.json`; the hook's `this =` line on `?`; the
hook's *"so 'this' is not an HRW point"* on every prompt; *"about this"* in the field's
placeholder.

**What replaced it:** `question.json`'s instructions and the hook's `?` output both say *if the
question says "this" and its referent is unclear, ask Doug*. The question still carries the
whole context, which is what "this" usually means to him.

**Why a resolver is the wrong shape here**, beyond his verdict: it is confidently wrong whenever
his referent differs from its pick, and the output gives neither side a sign that it differed.
Asking is one line of conversation; a wrong silent pick is an answer to a question he did not
ask. **Do not reintroduce one.**

**The charter followed, as v1.19, at Doug's direction.** Decision 19 had cited *"a `this =`
beside a question field"* as an example of a provoking feature, and said the Question Bar
*"is what makes 'this' certain"*. The example is now the Question Bar's Text field, and the
claim is cut.

## 2026-11-26 — HRW builds on Linux; the context hook is Rust, not PowerShell

**HRW now builds and runs on the Fedora XPS**, natively rather than under WSL2 (where egui was
too slow, the reason for going Windows-only). Setup is in `docs/setup-windows.md`, *On Linux*.

**The `[hrw-context]` hook was the one thing that could not come along**: `hrw-context.ps1`
needed Windows PowerShell. Of three options — install `pwsh` on both machines, port to bash, or
rewrite in Rust — **Doug chose the rewrite**. Bash would have been a second 385-line copy to keep
in step, and `pwsh` is on neither machine.

- **`src/context_hook.rs` holds the logic**, a line-for-line port carrying the script's
  comments; **`src/bin/hrw-context.rs` is a thin `main`**. `cargo build -p hrw` builds both,
  so building the app builds the hook (`default-run = "hrw"` keeps `cargo run -p hrw` the app).
- **The behavioural tests now run everywhere.** They were `#[cfg(windows)]` and spawned
  `powershell`; they now call `context_hook::report` with a fixed clock and process probe.
  `the_hook_matches_real_action_kinds` reads `POINT_KINDS`/`EMIT_KINDS` instead of parsing
  the script.
- **`.claude/settings.json` calls the binary and echoes a tagged *"THE HOOK DID NOT RUN"* line
  if it is missing**, so an unbuilt clone is loud. It relies on Claude Code running hook
  commands in a POSIX shell on Windows too (Git Bash, which resolves `hrw-context` to
  `hrw-context.exe`) — **verified on Linux only**; check the first prompt on Windows.
- **Two observable changes:** the process line's time is now UTC and says so (no time-zone
  dependency), and the seen-file key is `question_mtime_ms` — an old seen-file reads as unseen,
  costing one extra "waiting" reminder.

## 2026-11-26 — The tabs show one real preparation: Simplify through Solve lowering are one observed Rumoca run

**Doug: *"HRW's tabs should accurately report what Rumoca does. And then the labs should be
based upon those tabs. It's clear that we need to fix those tabs to be accurate, and accurately
ordered. And then we can fix the labs."*** He approved a five-step plan and then: *"Complete all
five steps of your proposal."*

**What was wrong, found while rewriting `the-pipeline.md`.** Only Resolve through DAE were
observations of Rumoca's run. Structural and Index reduction were HRW calling
`inspect_structural_report` / `inspect_prepare_for_solve` **on the DAE as built**;
Initialization was HRW's own count over the reducer's pins, which never read `initial equation`
sections (`OverInitRc`'s `C.v` showed as "only guessed"); Solve lowering was a separate
`lower_solve_problem` whose result was discarded; and the simulation lowered a third time
inside `rumoca-sim`. But Rumoca's solve path first **folds evaluable parameters, inlines
annotated calls, quotients aliases and folds constants**, then analyses and reduces the
result — so for any model those transforms change, the tabs showed an execution Rumoca never
performs. `Drivetrain`'s "9 → 5" and `TwiceDefined`'s ten-frame displacement walk were both
that; `reconcile_reduction_with_lowering` existed to patch the disagreement.

**What replaced it.**

- **Rumoca, additive and observation-only** (`07718fcb1`, upstreamable):
  `rumoca_phase_structural::preparation_trace` records every structural analysis on the solve
  path (why it ran, its report or typed error, its incidence, its search) and every reduction
  record; `rumoca_phase_solve::preparation_trace` records each source transform, the
  state-selection route and the integrated selection; `rumoca_sim::prepare_runtime_observed` +
  `simulate_prepared_runtime_with_optional_step_records` split the `Auto` simulate entry so a
  caller can inspect the lowering and integrate that artifact. (`75f844c42` documents
  `InitializationSolveSystem`'s fields, for the Initialization tooltips.)
- **HRW** (`worker/preparation.rs`): compile runs `prepare_runtime_observed` under both
  scopes; every tab from **Simplify** (new) to Solve lowering reads that run; Initialization
  shows the plan Rumoca lowered, row by row, in its own roles; Events adds the lowered
  partition; Run integrates the retained runtime when the source is unchanged.
- **Order**: Parse … Dae, **Simplify**, Structural, Index reduction, Initialization, Events,
  Solve lowering, Simulation. Events stays a tab, not a phase, and its tooltip says so.

**Findings the real run produced, which the labs must now absorb:** `CapacitorLoop` integrates
**0** states; `Drivetrain` merges 53 aliases, then reduces to `mount.s_rel`, `L.i`, `mount.v_rel`;
`TwiceDefined`'s matching gives up at once, because constant folding leaves `0 = 1 - time`
mentioning no unknown — so **`matching-live`'s displacement walk is not on the real path** and
that lab needs a different specimen. The lab audit is the next step and was not part of these
five.

**Kept deliberately.** `inspect_prepare_for_solve` and `inspect_structural_report` stay in
Rumoca (other callers use them); HRW no longer calls them. The NaN-trace retry still re-runs
`simulate_with_diagnostics` on a failure, and says so in the log. Run still compiles the model
again to read its tolerance — that compile is shown in no tab.

## 2026-11-27 — Two silent test-harness defects, and F2's oracle moved to the real run

Found getting the slow suite green after the 11-26 change.

- **`OutputCapture` could hang forever.** It redirects the process's fds 1 and 2, and two
  captures on different threads interleaved like a stack popped out of order: one restored the
  other's pipe onto fd 1, so the first one's `Drop` waited for EOF forever. The slow suite sat for
  7 h on 44 s of CPU. A capture now holds a process-wide lock for its whole life
  (`overlapping_captures_on_two_threads_both_finish_with_their_own_output`).
- **Tracing could silently drop a Rumoca callsite for good — in the app too.** With only HRW's
  dispatcher registered, tracing-core (0.1.36, `has_just_one`) computes a callsite's cached
  interest from the *first-reaching thread's* default; a callsite first reached on a thread with no
  subscriber is then `never` everywhere. A second, inert dispatcher stays registered
  (`worker::TRACING_KEEPS_TWO`), reproduced by
  `a_callsite_first_reached_on_another_thread_is_still_traced`.
- **F2 compared the tabs against the wrong system.** Its oracle was `build_incidence` on the raw
  DAE and HRW's own `prepare_for_solve` — not a run Rumoca makes — and reported 273 "violations"
  once the tabs showed the real run. It now uses `fidelity::RealRunOracles`, from the same
  `prepare_runtime_observed` call: 0 violations. The MSL sweep's size cap now skips F2 on both
  subjects above it, not only the reduced one.

Five tests that asserted HRW-computed facts were rewritten against the real run (InitProbe's plan,
the pendulum's recovery route, three MSL classes solve lowering refuses, the simulate log's
provenance, the corpus matrix's new Simplify column).

## 2026-11-27 (later) — The comprehensive audit under *every tab observes the run that simulates*

Doug: *"Start with the tabs, and then complete the lab audit. Fix all defects identified in
either audit."*

**Tabs — four defects, each now pinned by a test reaching the real run:**

- **Parse was HRW's own second parse** (`parse_to_ast` on the file's text) beside the session's,
  which expands extension constructs first. It now reads the session's parse
  (`the_parse_tab_is_the_sessions_own_parse`), rendering errors exactly as before.
- **Live debug sessions stepped a run Rumoca never makes**: `observe_sort` and
  `watch_prepare_for_solve` on the raw DAE, beside a playback of the simplified one. For
  `Drivetrain` the two matchings differ. A Rumoca-side live listener
  (`preparation_trace::set_live_listener`, its own commit) now lets a session watch the real
  preparation (`a_live_session_steps_the_frames_the_compile_recorded`,
  `a_live_reduction_session_steps_the_tabs_search`).
- **A parse failure left a `Resolve` bracket open** — a phase announced that never ran.
- **The reduction banner wrote its own mechanism** (*"selected N coordinates on the constraint
  manifold"*) where the run's route says *"recovered via formal derivatives"*; it quotes the
  route now. And a "raw DAE" phrase where the system is the simplified one.

Proven-on-path tests were added for Resolve (the tree is the compile's), for Run integrating the
tabs' preparation, and `no_tab_is_built_from_a_phase_hrw_runs_itself`, a source scan rostering
every Rumoca phase call HRW's production code makes.

**Labs — every one of the 22 was read against the regenerated traces**, by four parallel
audits whose findings were re-verified before each edit. **The failure labs were the worst and
predate 11-26**: four of six taught outcomes the corpus no longer has — Resolve and Typecheck
"flagged and carrying on" when both stop the compile, an unbalanced count "failing at Flatten"
when DAE construction owns it, OverInitRc "refused at a count" when the plan keeps a surplus
check that the run evaluates and refuses (residual 50). `initialization.md`, `events.md` and
`solve-lowering.md` quoted fields that no longer exist; `matching-live.md` Station 3 walked a
displacement the real run never takes, and now walks `CapacitorLoop`'s. The specimen
`purpose.md` files carried two fabrications — a tab note never written and a code phrase that
exists nowhere — and those are gone too.

**The pattern:** none of this was caught because the labs and purpose files are checked for
link *resolution*, never for claims. The rule's test requirement covers tabs; prose that reports
a tab is a reporter too, and nothing checks it yet beyond this audit.

## 2026-11-27 (later still) — The rebase procedure checked HRW against HRW, so it changed

Doug asked how the 0.10.4 rebase closed confident while the tabs from Simplify onward showed a
run Rumoca never makes. **The procedure's evidence was self-comparison**: tests pinning HRW's
assumptions, traces written by the stages the tabs read, a fidelity oracle that was HRW's own
reading. Step 3 went further and told the rebase to keep HRW's copy of the preparation funnel in
Rumoca's order, which is maintaining the defect. Step 6 grepped labs for renamed code, which no
changed outcome trips. And the visible symptoms (Drivetrain 5 / 3 / 3, the pendulum "refused"
yet simulating) were patched to agree instead of diagnosed.

`docs/updating-rumoca.md` now: lists the real-path tests in step 3 and drops the funnel bullet;
adds **3d**, reading upstream's diff of the simulate path with one line per change naming the tab
it affects; makes step 6 a claim check of every lab against the new traces, pinning what it
corrects; adds to step 8 that the rebase is not closed while two tabs disagree; and replaces the
rule of thumb's "green build + sane diffs is in good shape" with explicit closing conditions.
Also corrected: `hrw/CLAUDE.md`'s open question on Drivetrain's state count, and the
`upstream-issues.md` re-diagnosis that read HRW's 9 → 5 as Rumoca's.

## 2026-11-28 — The 0.11.0 rebase (in progress): what upstream changed on the path that simulates

**Target.** `ddbece0d6`, the merge of release PR #755 (0.11.0), with no `v0.11.0` tag yet. Doug
chose it on 11-28, with the condition that the base is re-checked against the tag before the costly
steps. `pre-0.11.0-rebase` tags the old tip. The rebase is 287 upstream commits and 217 of ours,
with 26 crate files changed on both sides. The replay needed three hand resolutions: the solver's
session construction and `rumoca-phase-structural`'s export list, twice. It also needed one
crates-only fix-up, `rebase(sim)`, so the step-observed entries validate, dispatch `FixedStep` and
convert errors exactly as upstream's unobserved run does.

**Step 3d: one line per change on the path.** Most entries come from a read-only review. **(V)**
means I verified it in code; the rest are the review's reading.

- **Parse:** source ranges are fuller (488d6d5f2). This is visible in the traces as equation labels
  gaining their last character. **(V)**
- **Resolve, Typecheck, Instantiate:** acceptance fixes and new errors on bad models. No specimen
  changed outcome. **(V, from the traces)**
- **Flatten:** package constants through medium aliases, enum literal identity, and a new
  component-occurrence field. These matter for MSL medium models; plain ones only gain the field.
  *(Corrected the same day, by the widened step 3d below: the occurrence field is in `rumoca-ir-flat`
  but no Flatten trace carries it. It shows on DAE, where every residual row gains `occurrence`
  (RcCircuit's DAE trace has 16, its Flatten trace 0), and in Solve lowering's
  `program_occurrences`. Also new here: String comparisons and initial algorithms decided at
  translation. **(V)**)*
- **DAE construction:** the session now calls `to_dae_with_options` (793765e2b), which is identical
  to `to_dae_with_evidence` under default options. **(V)** `bridge::phase_source` still names the
  old function and needs correcting. Also new: function-body definedness and carried record-field
  states. *(Corrected: "record-field states" are the assigned states of a function's returned
  record fields, not state variables, and solve lowering refuses a model that needs one.)*
- **Simplify and Index reduction:** the state-selection priority rule changed (1091f347d), so a
  nonzero unfixed `start` now beats a default guess. `prefer` is honoured through min/max/smooth
  (94de857b2), and a refusal now prints **ES017**. **HRW dropped that warning**, because the
  capture after the preparation was never drained. It is fixed with a must-fire test,
  `a_preparation_warning_reaches_the_log`. **(V)**
- **Structural / Solve lowering:** a new post-BLT step,
  `order_algebraic_projection_by_execution_reads` (4b6059e31), at `phase-solve/src/lib.rs:306`.
  **(V)** The run may execute algebraic blocks in a different valid order than the Structural
  tab's BLT. `blt-ordering.md`'s "that *is* the evaluation order" needs softening.
- **Events:** condition memories for conditions that cannot change during a run are no longer
  lowered. `RcCircuit` lost two (`P[7]`, `P[8]`), and the summary counts are unchanged. **(V)**
  Also new: noEvent assertions are checked at accepted steps, so a run can now fail where it
  passed.
  *(**Corrected the same day; the cause above was false, and it carried a (V).** The (V) checked
  that something went, not what or why. The change is 3aef2ffe3 (#746): a condition of an assert
  that no trigger reads is no longer refreshed, and its slot stays zero
  (`phase-solve/src/lower/events/condition_memory.rs`). **Nothing was "lost" from the layout**:
  `condition_memory_parameter_indices` is `[7, 8, 9]` before and after, and `p_scalars` is 12.
  What went is `discrete.update_targets`, which held `P[7]` and `P[8]` and is now empty.
  RcCircuit's only assert is the MSL Resistor's `1 + alpha*(T_heatPort - T_ref) >= eps`,
  triggered `always`. `solve-lowering.md`'s "watched like any other" was false on 0.11.0 and is
  corrected; step 6's claim check missed it. The same drop shows in BenchActuator, Drivetrain,
  MotorWithBrake, OverInitRc and ScopedConnect. And the accepted-step check covers every unclocked
  error assertion (`has_unclocked_error_assertions`), not only noEvent ones. **(V)**)*
- **Run:** the BDF Newton Jacobian now comes from the compiled model Jacobian (188a1372a), and
  NDF-order error control and a midpoint defect check were added. diffsol moved from `vendor/` to
  a git dependency. The traces move within solver noise; `CartesianPendulum`'s state minimum moved
  1%. **(V, from the traces)** Also new: an opt-in `SettingsCollector` that HRW does not use yet,
  and `FixedStep`, which `Auto` never selects.
- **Unaffected:** the wasm, codegen, GPU and trace-compare work. *(Corrected: one commit filed as
  a WGSL fix, 55efe9fd8, also changes `phase-solve/src/lower/algebraic_family.rs`, turning a panic
  into a refusal.)*

**Step 3d re-run the same day over every crate on the path**, after the procedure was widened
(R1, `docs/tech-debt.md`): 171 upstream commits, of which the first pass's lines covered 24, 99
reach no tab, and **48 can change a tab with no line above**. A review agent classified them;
the lines below marked **(V)** I checked in the traces or code. The rest are fixes to model
features no specimen uses, listed so the next reader knows they were seen:

- **Solve lowering:** the SolveProblem gains `cartesian_pairs` and `mechanical_step` (6af20bde9);
  HarmonicOscillator carries `pairs [[0,1]]`. Programs gain `program_occurrences`, and their
  registers are compacted (HarmonicOscillator `dst 3` → `2`), a renumbering with no change in
  meaning. **(V, from the traces)**
- **Instantiate / Typecheck:** attribute source scopes for `min` and `nominal` now end at the
  declaring type (`ThermodynamicTemperature`), so the MSL specimens' traces changed content while
  no outcome changed. The commit is likely 2a99a4391, not bisected. **(V, from the traces)**
- **Index reduction, Solve lowering, Initialization** (all in 3aef2ffe3, from its body): an
  undriven input gets a trial value in state selection; a conditional inside `smooth`
  differentiates; an unfoldable derivative coefficient is "unknown" rather than refused;
  input-fixed discrete equations are seeded before the first refresh.
- **Show in no specimen trace** (every trace diffed from `pre-0.11.0-rebase`, with spans,
  version stamps and HRW's own fields removed): Instantiate (ac80c42b9 dotted modifiers, 503cf1038, e034c555e
  record bindings over field modifiers, b973b57e4 conditional components); Flatten (9038fb2d8,
  5ddea5a0f, cba304204, eef6e0ade, 08e006d53, 7bcff773f, dfe658bf4, bd485ed06, 2c92b3df2); DAE
  (88c0cdb86 `fill`, 9d0baa3b7, bdde5c93d `break`, 9afab3bef, 9be357a9a); Simplify and Index
  reduction (aa8cc5b7f, 8bb714fe0, c3aa8ea22, 465a82f28, 1ada2c5bb); Solve lowering and
  Initialization (bb63e7e87, 4090805aa homotopy, bcb62a0e6, 2c328af34, 8cc258033, ee33ca99e,
  c7631c83f, b55eafce2, 26df04cf8); Events (ec7b12ff0, 6fefaaf6f `delay`); Run (7d7244565,
  d16e5ba48).

**What no tab changed:** every specimen halts or simulates where it did on 0.10.4. The 31 manifests
differ only in version stamps and one sample count.

**Step 6, the claim check, run for the first time under the new procedure.** Two reviewers checked
22 labs and their purpose pages against the new traces, and every finding was re-verified before
any edit. The rebase itself changed four facts: the pendulum residuals (4.6e-12 became round-off,
2.9e-06 became 1.3e-06), the two `lambda` peaks, `blt-ordering.md`'s "*the* evaluation order", and
the version stamps. **The check also found three defects that predate this rebase:**

- **`CartesianPendulum`'s chart is not `{y, der(y)}`. The run switches charts**, between `y` and
  `x`, at 0.495, 0.878 and 1.683 s to *t* = 2. This was measured by probing Rumoca's own
  `simulate_with_diagnostics`, sample by sample. Rumoca's `state_coordinate` metadata names only
  the starting chart, and HRW passed it through faithfully; **the lab and two purpose pages read
  that label as the whole run.** The trace gave it away: the chart's `final` is `x`'s value. All
  three are corrected.
- **`MeasuredOscillator`'s row is at line 20, not 22.** My comment edit to the specimen on 11-27
  moved it, and I did not update the two places citing it.
- **The Structural tab's tearing is not the tearing the run iterates on, for `ProportionalLoop` and
  `MixedLoop`.** Solve lowering's `proven_tearing::retear_unproven_blocks` (upstream `d91ce4069`,
  before 0.10.4) re-tears any block whose causal step divides by a coefficient with no proof it is
  nonzero. `ProportionalLoop`'s structural plan solves `error` from `command = controllerGain*error`,
  which divides by a parameter. So the run tears `error` with residual `f_x[2]`, where the tab shows
  `command` with residual `f_x[0]`. **This is the same class of defect as 11-26: a tab showing a
  step the run then replaces.** **Fixed the same day, by Doug's decision to show both plans.**
  Each coupled block in the prepared system's report now carries `run_tearing`, read from the
  plan while the lowered model is borrowed. It uses Rumoca's names: rows as `EquationRef`s
  labelled by `equation_label`, and unknowns by `SolveProblem::solver_name`. The block is paired
  by its exact set of equation references and says whether the run keeps the plan. The
  Structural tab gets it only when its blocks are identical to the prepared system's; otherwise
  it says the run's tearing is on Index reduction's `after`, because equation numbers are not
  comparable across systems. The spy-plot tooltip shows the run's plan, and an amber line under
  the Tearing animation says when the run does not iterate on the plan being animated. The test
  `the_structural_tab_shows_the_runs_tearing_beside_the_structural_one` checks the run's tear
  variable against the Solve lowering stage's own plan. **Across the corpus the run re-tears
  ProportionalLoop, MixedLoop, NonlinearLoop and ScopedConnect, and on prepared systems
  Drivetrain, GearWithBrake and both pendulums;** TwoLoops and LoopWithInertia keep the
  structural plan. `tearing.md` gained a Station 2 on the proof rule, and
  `structural-vs-numerical-rank.md` Station 2 now connects it to the pattern-only claim.

**Step 10, on Linux, the night of 2026-11-27.**
- **Passed:**
  - clippy on the `rumoca` CLI crate, now that `libudev` is installed;
  - `suite_core`'s step-observation tests;
  - the full slow suite (1086);
  - MSL resolve;
  - the notebook check;
  - the ignored set.
- **The ignored set first failed on my own test:** `a_preparation_warning_reaches_the_log_inner`
  is ignored so that only its outer test runs it. A plain `--ignored` run hit the harness's
  `eprintln!` interception. It now checks only when the outer test's environment marker is set,
  and the outer test fails if the child skipped. Its must-fire check was re-run: removing the
  drain turns it red.
- **Not run, and both need the Windows machine:** the MSL fidelity sweep (its driver and
  memory watchdog are `measure-fidelity.ps1`, and this machine has no PowerShell) and the System
  Modeler oracle (no `wolframscript`).
- **Step 3c** re-tested the eleven open Rumoca entries; each one's note is in `upstream-issues.md`.
  **D3 is still present**, and `CLAUDE.md`'s "probably fixed" was wrong. **Entry 2 changed shape**:
  a `Pin`-to-`Flange` connect is now accepted silently by every stage.
- **The roster had three stale names:** Resolve (`Session::resolved`, a mode the worker avoids),
  Flatten (the cached compile) and DAE. `every_phase_source_names_a_defined_function` checks that
  a name *exists*, not that it is the one called, so none of the three failed it. The pipeline doc
  comment was also attached to the wrong function, `locate_library_model`, and has moved to
  `compile_target`.

**Steps 8 and 9, 2026-11-28 — Doug.** He ran the smoke test on screen, and it passed. Help →
About reads 0.11.0. **Still open:** the two Windows-only parts of step 10, which wait for the
Windows machine in Chicago; the check of the base against the `v0.11.0` tag once it exists; and
step 11. Doug agreed to the post-rebase tech-debt sweep, which has not started.

**Step 11, the post-rebase sweep, 2026-11-28 morning.** Three review agents read the rebase's
diff and the 11-26/27 rewire (crates, HRW code, prose); every finding was checked before it was
fixed. **No divergence from upstream in what runs.** Fixed: a Resolve failure now reports the
strict run's diagnostics (it asked a `Standard`-mode query; equal on every specimen), and the
roster guard sees session queries; Simplify's tooltips are `DaeShape`'s own (they borrowed other
types' docs); a test pins the `Auto` split against `simulate_with_diagnostics`; about 25 stale
passages. **Two open items are Doug's**: whether a failed Resolve should show the recovered tree,
and whether to drop the fork's unused `watch_prepare_for_solve`. The full list is in
`docs/tech-debt.md`. The `crates/` commits cost one MSL re-parse on the next launch.

## 2026-12-02 — The compilation report, and charter v1.20: Claude is the center, so build for VS Code

**What happened.** Comparing HRW's Q&A with the ila textbook's (select text in a browser
page in VS Code, send it, ask in the chat), Doug found Rumoca already serves a browser UI:
`rumoca sim` on an interactive scenario runs a native simulation with an HTTP and WebSocket
server (`rumoca_sim::web`, `rumoca-transport-websocket`), and Rumoca's VS Code extension
shows the page in a tab. Its batch runs write a self-contained results report
(`build_results_html_document`). Both existed before HRW began in July.

**Decided, in order.** A live page served by Rumoca was considered, then a fork-only
`crates/rumoca-observatory` crate behind a route hook, then dropped for a **static report**
when Doug saw the results report: a report needs no server, so HRW can write it itself with
no `crates/` change. Built: `hrw --report --file <Model.mo>` (or `--msl <Name>`)
(`src/compile_report.rs`), the VS Code command *HRW: Compilation Report for This File*,
and *Send to Claude* on the page, delivered by the hook on Doug's **next message, once**
(`context_hook::report_selection`; Doug chose that over waiting for `?`). The selection is
frozen by the click, the binding the Question Bar gave questions on 2026-11-07.

**Charter v1.20, ratified by Doug:** Decision 5 forbids only a standalone web app; Decision
20 makes VS Code the default home for anything built. His words: *"you are the center of
gravity of my learning experience, not HRW."*

**Found on the way.** The extension is installed as a symlink, so `context.extensionPath`
is the link and "two up" was `~/.vscode`; the arithmetic-only test missed it, and a test
against the real install now covers it. Upstream: `examples/simulation/rumoca-scenario.ball.toml`
fails as documented, because an empty `[signals]` makes `requires_scheduled_loop` true.
Not yet in `docs/upstream-issues.md`.

## 2026-12-02 — The base moved from `ddbece0d6` to the `v0.11.0` tag (step 0b)

**The condition Doug set on 2026-11-28 is met.** `v0.11.0` was tagged 2026-11-29 at
`e357a1369`, 25 commits after our base, which is its ancestor. The 251 fork commits were
rebased onto the tag (`pre-v0.11.0-tag-move` marks the old tip). Three conflicts:
`rumoca-compile`'s typecheck call, reshaped upstream to return unit-metadata warnings (the
three `observe::record_*` calls kept their places in the new `match`); the same crate's
`source_roots` exports (both sides kept); and `Cargo.lock` (re-locked in its own commit). The
fork's crate diff is 56 files before and after; `hrw/` is byte-identical. The rebase's
conflict markers carried a carriage return, because the fork's commit subjects end in one.

**Step 3d — the 23 commits on the path that simulates** (`cargo tree` roster; (V) = checked
in code or traces):

- `1a7533ae9` OpenModelica compatibility policies: none — opt-in, and HRW's session is
  `SessionConfig::default()`, strict (V, code). **But it moved the Typecheck entry point** to
  `typecheck_instanced_with_unit_metadata_policy`; `phase_source` fixed in `f77c084c1`, caught
  by `every_phase_source_entry_is_called_where_it_says` (V).
- `ee7eadeee` `displayUnit` kept through DAE construction: **DAE tab** gains `display_unit`,
  schema 54 → 55, in 15 specimens' traces (V, traces).
- `cfe5192c1` CUDA FMI batching: reaches Solve lowering's code, but the host simulation passes
  `BINARY64`, which `arithmetic_profile()` already returned, and the event-lowering change is a
  refactor; Solve lowering traces are byte-identical (V, traces).
- `092d5a26d` sessions from prepared components; `983222c3b`, `3c9254c55` lint and exports:
  none — `SimulationSession` and FMI admission, not `prepare_runtime_observed` (V, code).
- `c4450c801`, `ca42f4a81`, `039fbafaf`, `b0ef7a0d6`, `5227dfb12` solver and runtime:
  **Simulation** moves at solver tolerance in 11 specimens (worst physical change 2.4e-6 of
  range; CartesianPendulum's internal `$state_coordinates[1]` minimum moved 1%, a chart
  coordinate) (V, traces). Which commit causes it was not bisected.
- `3aeedb552` eval-dae Integer subscripts, `1fb4b7baa` eval-flat output dims, `db1ecd5bd`
  delay ranges: none in the specimens, whose Flatten and DAE traces show no other change (V,
  traces); MSL coverage is the survey's.
- `d357df323`, `7ae7b758e`, `054cf6e26`, `fcfa95c07` GPU, CUDA and Cranelift code generation;
  `a17ff5b06`, `9b8839930`, `b710a34c3`, `5d39c158f` FMI and Solve IR proofs; `e357a1369` CI:
  none — code generation, FMI and proof paths HRW's simulation does not take; not separately
  verified beyond unchanged traces.

**Found by running the fork-changed crates' own tests, none caused by the move** (all four were
already true before it; nobody had run the `rumoca` crate's architecture tests):

1. `rumoca-phase-dae`'s `value_recursion_bound_is_reported_on_a_small_stack` overflows, because
   the fork's workspace `Cargo.toml` builds that crate at `opt-level = 0` for stepping; at
   upstream's level 1 all 535 tests pass (533 at the pristine tag).
2. Upstream's SPEC_0025 §6 test fails on commit messages containing "claude" or an AI
   co-author line: 9 of the fork's 29 crate commits.
3. Upstream's public-API test flags `preparation_trace::set_equation_renderer`, public but
   called only from `hrw/`.
4. Upstream's 2,000-line limit (SPEC_0021): the fork pushed four files over it
   (`rumoca-compile` `session.rs`, `rumoca-phase-structural` `dae_transform.rs`, `rumoca-sim`
   `diffsol.rs`, `rumoca-solver` `fmi_me/session.rs`).

Each would fail upstream CI on a PR carrying that code or those messages; `docs/tech-debt.md`
holds them.

**The runs on the tag (2026-12-03):**

- **Survey:** 2,791 models, outcome counts identical to the release commit's (2,074
  success). Eleven rows changed, all in the speed tier only. Three models hit the 3 GB
  ceiling and passed at 8 GB.
- **Fidelity sweep:** 2,776 checked, no violations, and the rows are byte-identical to
  2026-11-29's once sorted. The same 15 models are unchecked (tech-debt item 13). The promoted
  report was built from sorted input, so its diff is the metadata and the memory profile.
- **Step 3c:** every open entry was re-tested or re-checked; each note is in
  `upstream-issues.md`. Nothing was fixed by the 25 commits. D3 has the same numbers, and
  `ConnectAcrossDomains` now simulates (all zeros) where 11-28 had not tried. The ignored set
  is two tests, both pass, and neither waits on an upstream defect.

**Closed 2026-12-03:** Doug's smoke test passed, and the branch was force-pushed. Doug also
ruled that `crates/` commits drop the Claude co-author line (`running-things.md`, *Touching a
Rumoca crate*).

## 2026-12-03 — One set of views, live or exported; the Question Bar moves into the report

> **SUPERSEDED THE SAME DAY** by *live HRW stays egui; the Question Bar stays*, below.
> Option 3 and the Question Bar's removal rested on a misunderstanding, which Doug
> corrected. The two-period plan, logic in Rust, Chromium, and gathering items in the
> report still stand.

**Doug's decisions, not yet in the charter** (he wants more discussion before amending it):

- **Two periods.** While ramping up, Doug works in VS Code: he right-clicks a `.mo` file for
  a compilation report, and perhaps a simulation report, and asks Claude about it. Once ramped
  up, he works mainly in live HRW, and exports a report when he wants to ask Claude about a
  model. Decisions 8, 19 and 20 were written for the first period only.
- **Option 3: HRW's views become VS Code pages**, one implementation of each, fed either by a
  running HRW or by an exported report. Chosen on accuracy: a view implemented twice, in egui
  and in HTML, can disagree with itself. The rejected options were growing egui alongside the
  report (two implementations) and building views in the report first and egui later (the port
  is the copy).
- **Logic stays in Rust**; a page only draws what Rust hands it. HRW's tests are Rust, so
  anything a page computes would be untested.
- **Doug installs Chromium** so Claude can render and screenshot a page. Until then only Doug
  can verify a page's layout.
- **An export is a fuller context capture, so HRW's Question Bar goes.** Questions are asked
  only in VS Code, from an opened report. The Question Bar survives as part of the report's own
  interface, so a question can reference several items of one compilation or simulation.
  **The page gathers the items and the question is typed in chat** (Doug chose this over typing
  it in the page): a webview cannot start Claude's turn, so typing in the page would need a
  second message to deliver it, and this keeps Decision 8's split, the noun assembled by
  mouse and the verb in words.

**Rules that follow:** an export writes the bundle on screen and never recompiles; live and
exported data come from one Rust serializer; and while an egui pane and its page counterpart
both exist they are a duplicate, so the egui pane goes once its replacement is proven.

## 2026-12-03 (later) — Live HRW stays egui; the Question Bar stays

**Doug's correction of the entry above.** Choosing option 3 was a misunderstanding: he
pictures the live app, after ramp-up, as HRW's own egui window, not as pages in VS Code.

- **While ramping up**, he right-clicks `.mo` files for compilation (and later simulation)
  reports in VS Code tabs, and asks Claude from them.
- **After ramp-up**, he works mainly in live HRW, for what a static report cannot do. He
  exports a report when he wants a long discussion of one model, and **asks a single
  question through HRW's Question Bar**, which therefore stays. (Claude had not removed it:
  the removal was paused because it contradicted charter Decision 19 and item 1 was unproven.)
- **Following works the same in both**: the report's *Find variable* model is the one
  wanted, so HRW's Follow changes to match it, and **following stops being context data**
  (it is navigation, and a gathered item already records what was being found).

**So views exist twice, in egui and in the report**, and the accuracy argument that chose
option 3 now binds how: **the logic is shared Rust, and both sides draw what it returns**
(the matcher for following is `bridge::mention_index`, held equal to `mention_paths`). A
duplicate drawing is a cost accepted; a duplicate computation is not.

**Charter:** Decision 20's "the egui window is not the default home for new work" now holds
for the ramp-up period only. The amendment is still to be discussed.

**Built the same day:** HRW's *Find variable* bar (`src/find_bar.rs`) above the stage tabs,
counts on each tab worded as the report's, ← → across stages in pipeline order, all
computed by `compile_report::mentions_by_stage`. Following left the context: no `tracking`
section in `focus.json`, no *Following* row in the Question Bar, nothing in `session.json`
or the hook. **This removes a primitive charter Decision 12(c) froze** ("one point-at, one
follow, background"), on Doug's ruling; he ratified 12(c)'s amendment the same day (v1.21). Placement and
pointing are his to judge after trying it.

## 2026-12-03 (evening) — The guide begins: the Flatten chapter, and two dependencies

**Doug's vision is `docs/ideas.md` #94**: a living "How Rumoca Works" guide read in VS Code,
whose figures are compilation reports with walk-throughs, and whose answers accumulate under
disclosure triangles; HRW becomes its lab later. He chose Markdown chapters in the repository,
the Flatten chapter first, and to judge the rest from use.

- **`hrw --guide [chapter] [--open]`** (`src/guide.rs`) renders `docs/guide/*.md` to pages in
  `.hrw-bridge/guide/`. **A chapter is written only if everything it can check holds**: every
  code link (`code:<path>#<text>`, resolved to the line where the text is, so a link names a
  symbol rather than a line number) and every example's stops in a real compile of its
  specimen. Rebuilding after a Rumoca rebase is therefore the check that the chapter is still
  true; `the_flatten_chapter_builds` runs it in the full gate.
- **One tray for both pages.** The report's gathering code became `compile_report::GATHER_JS`,
  shared by the guide, so selecting prose in a chapter and asking works as in a report; the hook
  names the chapter and section.
- **Dependencies, approved by Doug the same day:** `pulldown-cmark` 0.13.6 (`html` feature; it
  was already in `Cargo.lock` through another crate, and the feature adds its companion
  `pulldown-cmark-escape`), and **KaTeX 0.19.1** (MIT), vendored in `vendor/katex/` (minified
  script, stylesheet, the 20 `woff2` fonts; 600 KB), committed as an exception to the ignored
  `/vendor`, and inlined into each page with its fonts as `data:` URIs so a page is one file.
- **The Flatten material was checked against v0.11.0 first** (`compiler-phases/phase5_flatten/
  flatten.md` carries what holds and what is stale). The chapter names code rather than copying
  structs, which is how that file went stale.

**Found while building, and kept as checks:** a code link whose target has spaces is not a link
to the Markdown parser unless written `](<code:…>)`, and would have reached the page as plain
text, checked by nothing; the build now refuses it. And the first build refused one of the
chapter's own links (`…_policy()` where the source writes `…_policy(`).

## 2026-12-03 (night) — Modelica colouring from Rumoca's language server, in every source view

**Doug asked for Modelica colouring in the chapters' and reports' source views, then that
HRW's own source pane colour the same way.** `src/source_tokens.rs::colour_lines` is the one
computation: Rumoca's semantic tokens (`rumoca_tool_lsp::handle_semantic_tokens`, what the
Rumoca VS Code extension colours with) laid over HRW's lexer, painted from one palette
(`colors::semantic_color`) by HRW's source pane, the lab panel's code, and, as generated CSS,
the report and the guide. A test holds the pages' colouring equal to the pane's, line by line.

- **Dependency, approved by Doug the same day:** `rumoca-tool-lsp`, without its `server` and
  `simulation` features (the workspace already declares it so). Its result is read in the
  Language Server Protocol's documented token encoding through serde, so `lsp-types` is not
  needed as well.
- **Three levels of colouring, and this is the middle one.** Spelling (the lexer), grammar
  (Rumoca's classifier walks the syntax tree: types, declared components as parameter or
  variable, call heads), and meaning (what a reference refers to), which needs name
  resolution the compile does not record per reference: `docs/ideas.md` #93's instrumentation
  would serve both its Find-in-source and meaning-level colouring.
- **What Rumoca's classifier does not emit (checked):** comments, description strings, and
  keywords outside the tree (`parameter`, `equation`, `end`), so the lexer remains the base;
  and only the **first** part of a qualified type name (`semantic_tokens.rs`,
  `type_name.name.first()`), so `Modelica.Electrical…Resistor` colours `Modelica` alone, in
  Rumoca's editor and here alike. A candidate upstream fix, not patched in the fork, since
  the views are meant to show Rumoca's colouring.

## 2026-12-03 (late) — Find variable in the source, from the compile's own name resolution (#93)

**Doug: "Let's implement #93 now"**, choosing name resolution instrumented in Rumoca over the
editor's find-references, and "via component R" matches for a member the source never spells.

- **Rumoca side** (one `crates/` commit, no HRW in it): `rumoca_core::reference_trace`, a
  thread-local capture scope in `connections::trace`'s shape, in `rumoca-core` because two
  phases report into it. Instantiate reports declarations, scalar connect endpoints and the
  components their leading parts name; Flatten's `qualify_cr_inner` reports each expression
  reference, wrapped around the whole decision so every branch reports what it returned.
- **The leading parts are exact by construction, not inferred**: an endpoint's path is the
  scope prefix plus one segment per written part (`component_ref_to_qualified_name`), so part
  *i* names that many segments. Flatten's expression references do not report their leading
  parts yet; only connects needed them for "via component".
- **"Via component" is instance-path containment** (`R` holds `R.v`, `R.p` holds `R.p.v`), a
  structural fact about two compiler-produced paths. Where two matches start together (`R`
  and `R.p` in a connect), the longer is kept.
- **The source pane's gold on a clickable name is gone.** It came from matching a name's last
  part (`identifier_is`) and could disagree with name resolution on screen; the gold now marks
  only what resolution found.
- **Not reported at first:** modifier names and leading parts in equations, closed the same
  evening after measuring the specimens (20 of 32 have modifiers; 3 have a dotted reference
  in an equation). Range connects (none in the specimens), nested modifiers and `extends`
  modifiers remain, and the source count's hover says so, so the count is never silently
  short. A modifier is reported only when its name is a component of the modified class,
  so `start =` is never claimed to be an instance.

## 2026-12-03 (late) — Flatten's equations coloured by meaning, from the flat model itself

**Doug asked for colouring in the Flatten view's equation list.** Rumoca's classifier needs a
parsed file, which a printed `0 = R.v - …` is not, so the base is HRW's lexer. The meaning layer
needs no instrumentation: Flatten has already resolved every name, so the printer records where
it wrote each variable reference (`expr_format::format_expr_with_refs`), and each is coloured by
its `variability` in the flat model's variables table: parameter, constant or variable
(`source_tokens::colour_printed`). Nothing matches printed text against names. Same palette as
the source column, so a parameter looks the same on both sides.

**Later the same evening, the guide's figures went** (Doug: the chapter's source view and
equation list duplicated the report's Flatten stage). The Flatten chapter now opens Drivetrain's
report through an example card (`docs/guide/examples/drivetrain-flatten.json`), a walk with one
whole-stage stop, which lands on the stage's top where its view sits. The ```` ```figure ````
block, `figure_html` and the guide's copy of the view's script are removed: a chapter shows
the compile by opening a report, so there is one drawing of each view.


## 2026-12-04 — The equation sheet moves to DAE; egui's labs feature is to be retired

**Flatten's *Equations* and *Source Map* tabs showed the DAE.** Both draw `EquationSheet`,
which `equation_sheet::build` makes from the typed DAE, so for Drivetrain the Flatten tab
listed 97 equations (DAE construction adds 3 `binding_equation`s) where Flatten made 94, and
sorted variables into states and algebraics, which Flatten never does. Found while planning
egui parity with the report. Doug agreed the fix: the two tabs move to the DAE stage
(`DaeView`, slugs unchanged: `Dae/EquationSheet`, `Dae/SourceMap`), where every number they
show is that stage's; Flatten keeps `Tree | Connections ▶` and gains the report's readable
Flatten view next. `sub_view_rows::tests::flatten_offers_no_tab_built_from_the_dae` holds it.

**Doug, same day: the egui labs feature will probably be removed** — *"it never really worked
all that well."* Helpful, reusable lab content folds into the guide's chapters and the rest is
deleted. Until then the labs' links are kept resolving (the five `Flatten/EquationSheet` links
now name `Dae/EquationSheet`), but no lab is reworked.

## 2026-12-04 (later) — One source view, clicks that stay put, File → Open, one layout

Doug's observations on live HRW after the parity work, decided the same session:

1. **One source view.** The specimen file was drawn three times (the left-hand Source tab,
   DAE → Source Map, Flatten → Source & equations' left column), each with its own
   features. Only the left-hand view stays; DAE's line↔equation link and Flatten's
   connect→set link move into it. Source Map is deleted; Flatten's egui view keeps its tree
   tab. The report keeps its source column (a page has no left-hand pane), and the
   Instantiate card's quoted snippets stay (they quote library files that are not open).
2. **A click acts in its own view; leaving it is an explicit link.** DAE → Equations sent an
   equation click to Structural → Incidence, where Simplify has rewritten the equation (23 of
   Drivetrain's 97 rows read the same), and a variable click switched the left pane. Now a
   click selects in place and lights the source lines; Structural is a labelled link on the
   selected row that says it shows the equation after Simplify.
3. **The model list goes.** It held a fixed third of the left panel. Replaced by
   **File → Open…** (a regular file dialog for `.mo` files) and **File → Open library
   model…** (a searchable window over the MSL corpus, with outcomes); Recompile becomes
   File → Reload, and Point at moves with them.
4. **One layout.** Lab and Debug modes go now (Debug was only a layout: left panel hidden,
   model dropdown in the tab row; the animations' Debug buttons work in any mode). The left
   panel gains a collapse toggle, which was Debug mode's only use. Folding lab content into
   chapters and deleting the lab files is separate, later work.

## 2026-12-04 (evening) — Charter v1.22: the explanatory layer, and stage views show transformations

Doug, after noting that the DAE sheet's equations linked forward (to Structural) while its
variables linked back (to the source): stage views should show the transformation the stage
performed, and forward references do not help with that. Then, worried that earlier rulings
would read against it, he stated what HRW is for: an educationally valuable explanatory layer
atop Rumoca, with "no fictions" a rule about the lower layer Rumoca provides. Claude found
Decision 19 ("a feature that answers belongs on the platform") reading against the layer, and
Decision 8's tone against ambitious layers; Doug ratified Decisions 21 and 22 and the narrowing
of 19 and 8 the same day.

**The instance that showed the boundary.** DAE construction records each equation's origin (a
source class equation with its Instantiate class instance — 65 of 65 in Drivetrain match that
instance's equation spans — a connection, a flow balance, or a binding) but not which flat
equation it came from. In 23 of 25 specimens the DAE is the added binding equations followed by
the flat equations in order; ArrayFamily folds 8 flat equations into one structured family
(which is also why its DAE sheet is empty) and ThresholdCounter turns 3 into 2. An order-and-span
mapping would be wrong exactly where DAE construction does something worth seeing, so the
relation is to be instrumented in `rumoca-phase-dae`, the first application of Decision 22.

## 2026-12-04 (night) — The report takes egui's layout: stage tabs, sub-view tabs, a source panel

After the first pass gave every stage a transformation summary, Doug decided the report's
layout. The report was one page of stacked, collapsible stages, each showing its readable
view and then its raw tree, with no source pane; egui shows one stage at a time, with
sub-view tabs and the source on the left.

1. **Egui's tabs.** The report gets stage tabs and, within a stage, the same sub-view tabs as
   egui, with the same names in the same order. *"I want as much as possible for the reports
   to be similar to the egui tabs."* The only difference allowed is live debugging, which
   egui has and the report will not; otherwise the functionality is the same.
2. **An embedded source panel**, as in egui's left panel, rather than leaning on VS Code's
   editor: an exported report must stand on its own, because it is what Doug asks questions
   about.
3. **What parity means:** the same stages, sub-views, names, order and numbers, computed once
   in Rust and drawn by each surface (Decision 20). The drawing may differ where egui and
   HTML differ.
4. **Order of work:** the frame and the source panel; then the static sub-views the report
   lacks (Incidence, Spy plot, Connections, PreLowering, the reducer's search); then the
   Simulation plots; the animations last, Pantelides first among them.

This supersedes the 2026-12-04 (later) entry's "the report keeps its source column (a page
has no left-hand pane)": the report now has a left-hand pane. The report-only tools (find a
variable, walks, the `+` that adds a row to a question) stay; they serve asking questions.

## 2026-12-10 (night) — a debugger can step an algorithm the GPUI window is showing

The question that could have stopped the port: while a debugger holds the process at each
step, does the window show that step? `hrw/gpui/scripts/live_proof.sh` runs Rumoca's real
matching of CartesianPendulum under `lldb` on a headless `mutter`, and fails unless every
step is drawn before the next stop. It passed, 19 of 19, with one stop held for 90 seconds.
"Drawn" means the desktop asked for the next frame, not that anyone saw it. Not covered: a
pointer moving over the frozen window, VS Code's own adapter, and Windows.

## 2026-12-10 (later) — a tree's facts are shared, and the DAE tree names its lines again

Porting the tree to the GPUI window moved what a row says and offers out of the egui code
into `src/tree_facts.rs`, and the error summary into `src/error_blocks.rs`; both windows use
them. A test on a real compile then found a defect egui had carried since the 0.10.0 rebase:
**no DAE equation's row said which source line it came from.** The line map was keyed
`f_x[i]`, an address the 0.10.0 DAE does not have, and its test only asked what the keys
began with. Structured families had neither text nor line. Both are keyed by the owner's
place in `storage.continuous_equation_operations` now, and
`equation_sheet::tests::an_equations_row_names_that_equation_and_its_line` checks each
against the provenance the DAE serializes at that address.

## 2026-12-10 — Charter v1.24: the GPUI window replaces the egui window

Doug raised GPUI when Zed gave it its own repository, and said he had learned to minimise his
requests for UI changes because egui's layout was so troublesome (the left-panel episodes of
2026-08-12 to 08-19 are the record). After trying a GPUI version of HRW's report view, and then
one with HRW's real compiler inside it, he ratified the replacement: one view at a time, egui
deleted when the GPUI window is complete, and tested at least as thoroughly.

**What was measured first** (the trial is `~/dev/hrw-gpui`, local only, commit `597d5b2`):

- **Layout.** A copy of the August control bar, at six window widths, eight divider positions
  and up to four extra buttons: the panel is always as wide as the divider says. Without the
  one rule that fixes the panel's width, the August defect returns exactly.
- **One program.** HRW's library builds on stable Rust 1.100 unchanged. GPUI 0.3.0 does not
  build on the workspace's pinned nightly (`trim_prefix_suffix`).
- **Same answers.** All 31 specimens in both builds: identical stage outcomes, and the 22
  simulations match bit for bit.
- **Drawing.** A 5,000 x 5,000 matrix in about 11 ms a frame; 100 curves of 10,000 samples in
  about 93 ms, after thinning to pixel columns.

**Decided with it:**

1. **The window is its own Cargo workspace inside this repository**, with its own
   `rust-toolchain.toml` (stable) and lock file, using `hrw` by path. Rumoca's pinned nightly,
   its workspace and its lock file do not change, so nothing here reaches an upstream PR.
2. **That workspace must restate Rumoca's `[patch.crates-io]` for `diffsol`.** A patch applies
   only in the workspace that states it; without it the public crate is used silently, and
   CartesianPendulum and Drivetrain compile but fail to simulate. A test is owed that fails
   when the two disagree.
3. **GNOME on Wayland leaves the window's frame to the app** and GPUI leaves it to us.

**Not yet proved:** the animations, live debugger stepping, the Question Bar, the link channel,
and the window on Windows with the compiler included (the trial without it type-checks there).

## 2026-12-10 (late night) — live debugging in the GPUI window

- **Debug runs a phase live from the GPUI window**, on the same five replays as egui. The
  handshake with VS Code and the live steps are shared Rust (`live_debug.rs`, removed 2026-12-30); egui keeps
  its own copy of the handshake until it is deleted, with the wording and the timeout shared.
- **A live run sends only its new steps.** Each animation now makes its page data one frame at
  a time (`Animated::frame_json`), and the recorded replay is all of those frames, so the two
  cannot differ. Tests compare every step of a live run with the recorded ones.
- **`hrw/gpui` gives HRW and every Rumoca crate line numbers.** Built from that workspace they
  are dependencies, which got none, so a breakpoint VS Code sets by file and line would have
  been shown and never stopped. Found before anyone pressed Debug there.
  `tests/same_compiler.rs` fails when a crate is missed, and `live_proof.sh` now sets its
  breakpoint by file and line and drives the real window. It had set it by function name,
  which works without line numbers, so it could not have noticed.

## 2026-12-10 (late night, later) — the GPUI window's menus, links, notes and classes

- **Links are parsed in `src/links.rs` and carried out by each window.** What opens something
  outside HRW, and every refusal's wording, is shared. In the GPUI window a link to a model that
  is not compiled yet waits for its page; picking another tab meanwhile cancels it.
- **Which models there are** (specimens, scratch specimens, the library's list, purpose notes) is
  `src/models.rs`, shared. The GPUI library window lists every match rather than the first 200.
- **The text size is the window's base font size**: element sizes are in rems (`theme::size`),
  painted text multiplies by `theme::scale`. Settings are in `.hrw-bridge/gpui-settings.json`.
- **A screenshot request is followed, but answered without a picture**: GPUI cannot photograph a
  live window on Linux. `examples/shot.rs` takes the same links.
- **A click in a class now reaches the Question Bar.** `asking::PointKind::ClassNode` carries the
  class; in egui such a point was written to `focus.json` but the bar went on showing the last one.
- **`view.json` is the part of the page the view is drawn from**, for every sub-tab, not three.
- `pulldown-cmark` is a direct dependency of `hrw/gpui`; the egui window already built it.

## 2026-12-10 (night, last) — selecting text in the GPUI window, and the list is complete

- **Text selection is this window's own** (`gpui/src/selection.rs`), since GPUI has none: the
  source, the log, notes and stage pages. Ctrl+C copies; a right click copies or points. A drag
  no longer copies by itself, which egui did only because a right click there lost the selection.
  Not selectable yet: text inside the stage views and replays. Trees have *Copy text*.
- **`simulation.json` is kept in step with the run** here too; it had been missed.
- **The list compared every egui test with this window** and found four things to fix: a library
  model compiling said "No model is open", its source did not name or open at its declaration,
  a followed variable's class was not a link, and Transforms had no way back to the DAE.

<!-- The egui window was deleted on 2026-12-11; these files went with it. -->
<!-- historical: hrw/src/app.rs -->
<!-- historical: src/canvas.rs -->
<!-- historical: src/find_bar.rs -->
<!-- historical: src/report_sub_view.rs -->
<!-- historical: src/specimen_source.rs -->

## 2026-12-11 — the egui window is deleted

Doug, after testing the GPUI window in detail: *"The gpui UI seems to be working correctly."*
Windows was the last unchecked line of the port list; he uses Windows only for the System
Modeler oracle now, which needs no HRW window, so the window was deleted without it.

- **What went**: `app.rs` and its tests, `ui_tests.rs`, every file that only drew egui, egui's
  parts of the files that also hold shared logic, the `capture_suite` example (which
  photographed the running egui window; `gpui/examples/shot.rs all` replaced it), the egui
  launch entries, and the `eframe`, `egui_plot`, `egui_commonmark`, `egui_kittest`, `rfd` and
  `png` dependencies. About 34,000 lines. `830b60d04` is the last commit with egui in it.
- **How the cut was made**: a throwaway reachability pass over every item, from what the GPUI
  window, the examples, the hook and `hrw --report/--guide` use. An item was removed only if it
  was reachable while egui existed and is not now. The compiler and the tests found the rest.
- **What moved instead of going**: the tests marked *moves unchanged* in `gpui-port.md`, to the
  files that hold their logic (the link tests to `src/links/tests.rs`); the Structural tab rule
  egui's `App` held (`stage_view::structural_view_offered_by_*`, `matrix_reports`); the link
  extractor (`links::hrw_links_in_order`); and the matrix captions, into `compile_report.rs`.
- **`colors::Colour` is HRW's own type** now, not egui's `Color32`. Translucent colours are
  stored unmultiplied, which is what every remaining reader wanted. `series_color` keeps egui's
  golden-ratio hues, computed in place.
- **Tests that only checked egui's drawing went**, each with a counterpart in the GPUI window's
  tests (the port list said which). Tests of a shared rule that egui happened to hold were
  rewritten against the rule: the equation sheet's family heading, the Simplify sentence, the
  tearing running state, the tree's field help, the lab sub-view check.
- **Guards that read egui's source were pointed at the window, or retired.** The source scans now
  include `gpui/src`; the "no animation re-runs a phase" guard reads the report and the window.
  Retired: the `App` field-count ratchet, the scroll-area rules, the stranded-sub-view clamp, the
  live-gate pairing, and the absence-message scan, which knew only egui's widget calls.
- **`hrw` is now only the pages**: `hrw --report` and `hrw --guide`. Run without them it says how
  to open the window.
- **Documents**: the history files are tagged `historical:` for the files they name; the
  architecture notes and the Windows setup guide say at the top that they were written for egui.
  Comments in shared code that say *"as egui draws it"* describe what was the reference, and are
  left for a later pass.

## 2026-12-16 — closed arcs moved out of `CLAUDE.md`'s Current work

The reading budgets were crossed (`docs/reading-budgets.txt`: Current work 31,645 of 30,000;
the mandatory path 218,691 of 200,000), and Current work still carried four closed arcs — the
0.10.x rebase branches, the 0.10.4 rebase's close, the v0.10.4 pendulum, initialization and
extension arcs. Under the 2026-08-22 rule (*closed arcs move out of `CLAUDE.md`*) they are moved
here verbatim; `CLAUDE.md` keeps only what still binds, as two short boxes. Two items were stale
when moved: *a green fidelity row has no denominator* was fixed 2026-11-07 (tech-debt 11-07 item
8), and the owed `index-reduction.md` run was a lab-tracking item the labs rule forbids, from
before HRW stopped showing labs.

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
> fact's second home. `Flagged` is amber, not red (the window's `theme::outcome`), and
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
> **E1**. HRW no longer uses egui (2026-12-11), so its guard went with it.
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

Moved the same day, the report-parity box (the first part of it; what still binds stayed):

> ### ⟶ REPORT PARITY IS DONE — THE FIRST PASS OVER EVERY STAGE TOO (Doug, 2026-12-04)
>
> **Each stage view was rebuilt under charter Decisions 21 and 22**: the stage's
> transformation, its aggregates, backward links to its input, and Rumoca instrumented
> wherever the relation is not recorded. Readable views: Instantiate, Flatten, DAE,
> Simplify, Structural, Index reduction. Summaries above the tree (`stage_summaries.rs`):
> Parse, Resolve, Typecheck, Initialization, Events, Solve lowering. **Report parity was
> decided the same night (`DECISIONS.md`, 2026-12-04 night): the report takes the window's
> stage tabs and sub-view tabs, same names and order, and an embedded source panel; only live
> debugging stays in the window.** Done: the frame and source panel (step 1); the static views —
> DAE's equation sheet, the reducer's search, Spy-plot, Incidence (step 2); the Simulation
> tab, with every report carrying a real run (step 3); the six replays (step 4). **Report
> parity is done**: every tab and sub-view is in the report, except live debugging. The GPUI
> window takes its tabs and their data from the report's.
> The long-range goal stays: an animated Pantelides view a reader with basic calculus can
> follow; aggregates serve understanding of a stage, visualizations will be needed for the
> algorithms. Lessons so far: `docs/visualizing-rumoca.md`.

## 2026-12-17 — plot walks come from HCF, and serve HCSF too

**Walks that narrate a simulation (plot stops, the `{{…}}` and `[[src: …]]` marks of
`walk_marks.rs`, and the GPUI window's walk panel, `gpui/src/window/walk.rs`) were built
for Doug's two planned projects beyond HRW, not for HRW's own stages.** They came out of
his planning, in another conversation, of **HCF ("How Chernobyl Failed")** and **HCSF
("How Controlled Systems Fail"**, already in `docs/controller-testing.md`). Both need a
simulation narrated stop by stop, with every number read from the run and every claim
tied to a line of the model. The first walk toured a Chernobyl model of HCF's
(`VoidFeedback.mo`, outside this repository); that model was retired the same night and
its walk deleted. Doug: it was his first engineering education in HRW.

**Corrected the same night by Doug: the Chernobyl walk was a detour from HRW's purpose.**
*"This project is for learning the math and algorithms of the compilation and simulation
of Modelica models. This project is not for studying engineering matters, such as the
Chernobyl disaster. However, a simulation walkthrough feature does make sense for this
project"* — to walk through a run and discuss the mathematics of what happened, or how a
feature of the run came from the compile or the model. **So in HRW a simulation walk is
about Rumoca**: the solver's steps and order at an event, a state the compile chose, an
equation that produced a curve. HCF and HCSF are where engineering narration belongs.
The marks guarantee the numbers and the source lines; they do not check the words between
them, so a walk is reread whenever its model changes.

## 2026-12-17 (later) — walks about Rumoca: events, solver marks, links into the compile

Doug asked for walks Claude writes **without his asking questions first**: about the math of
a run, and how a feature of it came from the compile. Three things were missing, and the
Simulation Summary's own gap was the same one (it counted restarts, and said neither when nor
why). Built together, and the first walk written that way is
`.hrw-bridge/walks/bouncing-ball.json` (gitignored).

- **Which root fired was Rumoca's alone to know, so Rumoca reports it** (`MeStepObserver::
  observe_event`, `MeEventRecord`, `RunObservation::events`): time, `MeEventCause`, and the
  root-condition positions whose indicators changed, read through the indicator plan. HRW
  could have guessed the root from which trajectory jumped; that is the inference this project
  instruments instead of making.
- **A root is named by its program's span, and only in the shown file**
  (`simulation_view::root_sources`), as `equation_sheet` treats spans: a library file's span
  resolved against the model's text would name a real line that is the wrong one. Positions
  map to programs through `output_placements`; `ProgramRanges` is not read, so its roots stay
  numbered and unnamed rather than guessed.
- **`SimData` keeps `SimEvent`, a field-for-field copy**, because Rumoca's record is
  `#[non_exhaustive]` and HRW's tests must make events.
- **The marks read the solver as variables** (`solver.h`, `solver.order`, sampled at each
  step's start) **and events by number** (`event(N)`, `event_count`), so a walk's every
  number about the solver is read, not typed. **Prose links `[[hrw://… | words]]`** are
  checked by the window's own link parser against the report's data, so a link that passes is
  one both surfaces follow.
- **The Summary lists the moments** (each event with its cause and root, and when each restart
  began), so the facts a walk narrates are on a tab Doug can check it against.

## 2026-12-18 — walks written on request, in the background

Doug, after opening the BouncingBall walk through the file chooser and a mistyped command:
walks should take no friction to get, and their files should be Claude's business, not his.
He asks questions here, in the chat, never in the window.

- **One click, never automatic.** He first wanted a walk for every run. Writing one takes
  minutes, and a walk is tied to the model's text, so while a model is being edited every run
  would start a write the next edit makes stale; Doug saw the same with models opened in quick
  succession. *File → Write a walk for this run* writes one for the model and run on screen,
  and asking again opens the one written (`walk_writer::Job`, keyed by name, text, stop time
  and tolerance).
- **A separate, headless Claude writes it** (`claude -p`, found on the PATH or inside Claude
  Code's VS Code extension), following `docs/walk-writing.md`: the method the BouncingBall walk
  was written by, which until now lived only in one conversation. It may read the repository,
  write only its job folder, and run two commands, the window's own `--check-walk` and `jq`.
- **A second pass reviews it as a sceptic**, because the check proves the numbers, lines and
  links but not the sentences, and both claims the BouncingBall walk first got wrong were
  sentences. The window says exactly that when a written walk opens.
- **Export carries the open walk, opening at the stop on screen**, so a question that comes up
  mid-walk moves to the report beside the chat in one click.

## 2026-12-18 (later) — the chat hears which walk stop and which curves are on screen

Doug asked about "the highlighted variable" mid-walk, and Claude guessed wrong: nothing told
the chat which stop or curve he meant, and the plot's names could not be selected to paste.

- **The window's legend names are selectable text** (`selection::Area`); the dot beside each
  hides or shows its curve, so selecting a name no longer toggles it. The window's heading says
  so; the report page keeps its own, where a click on a name still toggles.
- **`session.json` carries the open walk** (title, file, stop, the stop's place) **and the
  curves on the trajectories plot** with their time window, and the prompt hook prints both
  (`walk open:`, `plots show:`). Stepping a stop and toggling a curve are recorded actions,
  so the file is rewritten; zooming is not, so the window can lag the screen, and the hook's
  doc comment says so.

## 2026-12-18 (later still) — the stop time starts at the model's, and a walk names its run

Doug spent a walk on a 2 s run of `Night`, meant to run for 50: the slider ignored the model,
and the walk menu did not say which run it would describe.

- **The slider starts at `experiment(StopTime = …)`**, as Rumoca read it (the compile now
  carries `experiment_stop_time`), with "from the model's experiment(StopTime)" beside it. The
  2026-09-24 rule stands — the run takes the slider's value, never the annotation's — because
  the value is on screen where it can be seen and changed. The reader's choice survives a
  reload of the same model; a new model's annotation takes over, and a model without one
  does not inherit the last model's.
- **The walk menu names the stop time** ("Write a walk for the run to t = 50 s"), the run is
  made again first when the run on screen used other settings, and the status line names
  the run being written about.

## 2026-12-22 — a model is compiled with its folder, as Rumoca compiles it

Doug opened HCF's `Day.mo` and HRW stopped at Resolve: `Day` is built from `Rbmk.mo` in the
same folder, which `rumoca compile Day.mo` finds and HRW did not. **An accuracy defect, not a
convenience**: HRW compiled a different set of files than Rumoca does.

- **A specimen is registered with its compile unit**, Rumoca's own rule
  (`collect_compile_unit_source_files`: the folder's `.mo` files, or the enclosing package),
  which the CLI, the language server and the Python binding all load. `worker.rs`'s
  `register_specimen` serves the stage compile, the simulation and the live connection debug.
- **The previous unit is dropped** when the next is registered, for the reason
  `last_specimen_uri` records; and **a file inside a loaded library brings no siblings**, as
  the compiler skips the unit for a file a source root serves.
- **`specimens/` now compiles as one unit**, broken specimens included, exactly as
  `rumoca compile specimens/BouncingBall.mo` does; the corpus outcome matrix and
  `a_broken_specimen_does_not_poison_the_next_compile` are unchanged.

## 2026-12-22 (later) — walks read the model's project, and a stop can tell the system's story

Doug: a walk of `Night` chosen from the mathematics alone would miss reactivity, which is what
the model is for, and HCF already says what matters. *"This would enable me to work with you in
a project such as HCF to develop narratives and supporting models, and then bring all of that
to HRW for Rumoca-level analysis."*

- **The writer reads the model's project**: the git repository holding the model file (its
  folder when there is none), read only, beside the HRW repository (`walk_writer::Job::project`).
  The guide's *The model's project* says what to read and what to use it for: choosing stops
  and curves, and stories.
- **A stop may carry a `story`** (`compile_report::Story`): what the modelled system is doing
  there, from the project, with `from` naming the project file and the source it cites. A
  story with no `from` refuses the walk; its numbers are marks read from the run; the review
  removes any fact the cited files do not state. **Doug chose the layout: stacked, story
  first**, in a tinted band with its sources, then Rumoca's account under its own heading, then
  *Why*, in the window and on the page alike.
- **A run of more than 12 curves starts with none plotted** (`simulation_view::shown_at_first`),
  with a note saying why, in the window and on the page; a walk's stop still chooses its own.
  **The window's trajectories can be drawn on a log axis** (a check box beside the axis
  heading); zero and negative values are not drawn, and the heading says so. The page has no
  log axis yet.

## 2026-12-23 — every walk stop has both headings; the walk chooser opens on the walks

- **Every stop shows *In the system* and *In Rumoca***, in the window and on the page. A stop
  with no story says so (`compile_report::NO_STORY`): Doug, *"it's actually informational to
  be made aware that nothing was available for a section for a step."* The question, before
  the first stop, has neither.
- **File → Open walk-through… opens in `.hrw-bridge/walks/`, showing `walk.json` files**, with
  every `.json` one filter away for hand-written walks. GPUI's chooser can name neither, so on
  Linux the window asks the desktop portal itself (`ashpd`, the version GPUI already builds);
  elsewhere it keeps GPUI's.
- **The walk panel keeps half the column at every stop** (the commit before this one), so the
  source below it no longer moves.
- **The walk's sections, styled (Doug, same day)**: headings bright and text muted
  (`theme::MUTED`), space between sections, no bar and no tint on *In the system*, and the
  *Why* nested inside *In Rumoca*, indented under its own smaller heading, because it
  explains that section's text and level with the headings it read as a third section.
- **Each walk section selects on its own** (`markdown::Note::named`): every note in the window
  had shared one selection area, so a drag in one section lit the same lines in the others,
  and a walk's text pointed at was reported as *the specimen's purpose note*, a false origin.
  It is now `PointOrigin::Walk`, naming the section.
- **The walk's headings, again (Doug, same day)**: the place line kept, under an **On screen**
  heading; headings now larger, white and ruled, because they had read weaker than a bold
  lead-in such as **The run.** in the text; and the *Why* no longer a sub-section but more of
  *In Rumoca*'s text, a paragraph below it.
- **A written walk opens only on its own model** (`walk_writer::fit`): its folder's
  `job.json` names the model, and a walk for another is refused before its stops are
  checked, since a stop on a whole stage or a shared variable name resolves on any model.
  A walk written for an earlier text of the same model (`source.mo` differs) opens with a
  warning above its stops. Hand-written walks have no folder record and keep only the stop
  checks.

## 2026-12-23 (later) — event markers on the plots: Rumoca's and the system's

- **Every event Rumoca entered Event Mode for is a dashed line on every plot** (Doug, *"not
  only Rumoca event markers but also System event markers"*), in the window and on the page,
  with an *Events* check box. The pointer on one shows its time, Rumoca's cause and each root
  that crossed (`simulation_view::markers_json`, computed once; neither surface words an
  event). No labels on the lines: state events crowd (Night has two 0.02 s apart).
- **A walk's `moments` are the system's instants**, solid, coral and labelled
  (`compile_report::Moment`), checked like a story: a source is required, and the time must
  fall in the run. The pair is the point: a moment on a dashed line is one the model
  schedules; one without is computed by the model, or not reproduced.
- **A root written in a neighbour file is named now.** Night's seven unnamed state events were
  `h >= h_breaking` and `h >= h_fail` in `Rbmk.mo`: `root_sources` searched only the model's
  own file. The run carries its compile unit as compiled (`SimData::unit_sources`, from the
  session's documents), and a root names its file when it is not the model's own.

## 2026-12-23 (later still) — choosing curves: a browser, not a list of every variable

- **The legend lists only the curves on the plot** (Doug: the list of every variable took
  the room above the plot, was unsorted, and *"I usually don't even know which variable to
  look for"*). Curves are added from a browser **beneath** the plot, in the window and on the
  page (`variable_browser`, computed once).
- **The browser is a tree in the model's structure** (`soviet` › `kin` › …), sorted with
  numbers in order, with a filter (a plain substring: a reader's search, not an identity
  decision) and *Hide constants*, on by default.
- **Marks are facts**: *state* (`is_state`), *condition* (a root condition's program loads
  it: `LoadY` indices through Solve lowering's `layout.bindings`, never a match on the
  condition's text), *constant* (every sample equal). **Start here** lists the moving states
  and the condition variables. Night's first view shows the six cores' reactivity and states.
- **`hrw://plot/<names>[?from=&to=]`** (same day): an answer sets up the plot it describes,
  as a walk's plot stop does. Refused whole, with the reason, without a run, for a name the
  run lacks, or for an empty window; never half-applied.
- **A right click on a variable's name in the source** (same day) selects it and opens the
  selection's menu with *Follow* and *Add to plot ▸*, whose submenu lists every instance of
  the declaration (`IdentifierIndex::instances_at`: the variables recorded on that line that
  the name refers to) and *All*. A left click still follows the first instance only, which
  for a declaration with several instances is arbitrary; the submenu shows them all.
- **Shared pages name the file, never its path** (same day, Doug: reports are to be
  shared). The page's `source` is `Night.mo`; the JSON beside it keeps `source_path` for the
  hook. Old pages had `/home/…`, which named the user and, for Night, a folder HCF had left.
- **Add to plot says why when nothing can be plotted** (same day): Doug right-clicked a
  parameter, `t_button`, and met a submenu with every entry greyed, which read as broken.
  The item now reads *Add to plot: the run has no curve for it (a parameter or constant
  has none)*, or *run the model first*, and opens nothing.
- **A click on a name in the source follows every instance of its declaration** (same day,
  Doug: *"following all six is at least not arbitrary"*). Following holds a set
  (`FindState::members`); the box reads `P_MW (6 instances)`, every view marks all of them
  (trees, sheet, Flatten, matrices, replays, search, six gold curves), and each stage counts
  a place mentioning any of them once. Typing a name in *Find variable* still follows one,
  as the report page's does.

## 2026-12-23 (evening) — model walks, and the Model tab

- **A model walk teaches the model itself** (Doug: *"the walk writer could teach me about the
  model itself"*): its purpose, structure, components, parameters and their sources, and its
  assumptions. It is about no run: its own kind of job (`walk_writer::WalkKind::Model`,
  `written/<Model>-model-<key>/`, keyed by the model's text), written from the guide's
  *Model walks* section.
- **`{{param(NAME)}}`** reads a parameter as Flatten recorded its binding: a literal, or the
  literal of the variable it names. An expression is refused rather than evaluated, since
  computing it would be HRW's arithmetic standing in for Rumoca's. A model's comments are
  quoted with `[[src: …]]`, which is already a checked quote: the text must be on one line.
- **The Purpose tab became the Model tab**: *Write a model walk*, *Write a walk for the
  run*, the model's written walks (a click opens one in the walk panel, over the source its
  links light), then the specimen's purpose note.
- A `param`-only walk starts no run (`walk_marks::reads_the_run`); found by the Model tab's
  test, which waited for a run the walk never needed.
- **An exported page carries every walk that describes it** (same day, Doug: *"Will the
  report exporter include the simulation walk and the model walk?"*): the walk open in the
  window, at its stop, and each finished walk for the model, a model walk when written for
  the current text, a run's walk only when written for the run the page carries (its own
  job), since its numbers are that run's. The page chooses among them in the walk panel; a
  walk that fails its check is left out and named (`walks_left_out`).

## 2026-12-23 (night) — the report is dark in any browser, and is called a report

- **The page is dark everywhere** (Doug: in Firefox it came up white). It had followed the
  system's light or dark setting outside VS Code; now it is dark by default, black behind,
  and light only inside a light VS Code theme (`body.vscode-light`). The source colours
  follow the same rule (`source_tokens::page_css`).
- **File → Export report**: the page carries walks as well as the compile.
- **The walk panel comes first, then Find variable, then the tabs**, on the page and in the
  window with the source panel hidden. The walk chooser is labelled *Walk*, so a model
  walk's entry is just *Model*.
- **Walks are named *Model: …* or *Run: …*** where they are chosen
  (`walk_writer::WalkKind::label`); a walk HRW did not write is named by its title. The
  page's *Walk* label is set like *Find variable*, with room below the chooser.
- **The window has a walk chooser** (Doug: only the walk opened last could be seen): the
  walk panel's head is *Walk* and the open walk, which lists every walk written for the
  model, read as it opens, then ✕; ◀ ▶ and the status are a second row, so a long title is
  cut short instead of pushing ✕ down.

## 2026-12-23 (night, later) — walks are HRW's data: one chooser, no files to find

Doug: *"The walk files seem like they are HRW system data which you and HRW are
maintaining. So, it's not clear why I should need to be aware of where those files are or
need to open them explicitly."*

- **The walk panel's chooser is the one place for walks.** With a model and no walk open the
  panel is the chooser row alone; its list holds the model's walks and, at its foot, *Write
  a model walk* and *Write a walk for the run to t = …*. The File menu's *Open
  walk-through…* and *Write a walk* went, and so did the file chooser (and with it the
  `ashpd` and `url` dependencies); the Model tab's buttons and list went, and the tab is
  *Purpose* again, which Doug means to rework.
- **Opening a model opens its newest model walk** written for the text as it is, at its
  question (`walk::open_model_walk_if_due`). A run's walk never opens by itself: opening one
  sets the stop time and starts a run, which waits for a click.
- **`hrw://walk/<name.json>`** opens a walk Claude writes in the chat, from the bridge's
  `walks/`: one file name, never a path. The two hand-written walks there were deleted;
  their tracked copies are `docs/walk-examples/` and the guide's examples.
- **A walk can be written again** (Doug, same evening): once the model or run has a walk,
  its chooser entry reads *Write … again*. The new walk is written beside the old one
  (`walk_writer::Job::staged`, a `.next` folder listed nowhere) and replaces it only once
  both passes and the check have passed, so a rewrite that fails leaves the old walk.
- **A page says how far its walks are checked** (Doug: pages are shared now): under the
  walk panel's head, `compile_report::WALK_CHECKED_NOTE` says the numbers, source lines and
  links are checked against the page's compile and run, and the sentences and stories are
  not. Someone sent a page has no other way to tell.

## 2026-12-23 (night, last) — HCF is the context for learning Rumoca

Doug: *"the HCF project breathed new life into HRW by giving me an interesting context for
learning Rumoca. That context helps me, a lot. We're going to continue in that HCF
direction."* The goal is unchanged (the mathematics and algorithms of Modelica compilation
and simulation); HCF's models (`Night.mo`, `Day.mo`) are where the questions come from, and
walks keep Rumoca's account primary with HCF's story as its sourced context.
- **Questions asked about a walk are recorded beside it** (Doug: *"Your idea is very
  good"*): `walk_writer::QUESTIONS` (`questions.md` in the job folder), appended by the
  answering session as `docs/walk-writing.md`, *Questions asked about a walk*, says; the
  context hook names the file whenever a walk HRW wrote is open. *Write it again* carries
  the file to the new walk, whose writer answers each question in the walk and whose
  reviewer checks each is answered; the chooser says how many it will answer. The walk
  chooser's second click now closes its list (it closed and reopened). Idea 2, walks that
  teach the algorithm at its stage, is `docs/ideas.md` #100.

## 2026-12-23 (night, last) — the sweep before the 0.11.1 rebase

Doug asked for a comprehensive sweep before rebasing on v0.11.1. Four review agents, each
finding checked before fixing; the account is `docs/tech-debt.md`'s 2026-12-23 row. The ones
that taught something false: events named from the wrong root (HRW read root position i as
program i; now Rumoca's `program_index_for_output`), roots named from another preparation's
record or text, a crossing past the roots called a root rather than a delay, and a run's walk
whose sentences described another run with no warning, in the window or on a shared page.
Six items left open are listed there.

## 2026-12-23 (night) — The 0.11.1 rebase: what changed, and what HRW had to follow

**Target.** The `v0.11.1` tag (`efcc9a7d2`), from the `v0.11.0` tag (`e357a1369`). Upstream `main`
has moved past it; the rule is a tag. `pre-0.11.1-rebase` tags the old tip, and the work is on
`hrw-rebase-0.11.1`. 430 of our commits replayed over 136 upstream ones; 33 crate files had
changed on both sides, and nine conflicts were resolved by hand, all by keeping both sides
(upstream's fields, exports or code beside ours). One crates-only follow-up records upstream's
new state-selection route (`dbd1c33e5`).

**The one change that reaches almost everything: a `SourceId` and a `DefId` are decimal strings
in JSON** (upstream 5ee8dab2e, SPEC_0007's 64-bit id rule). Every HRW read of them with
`as_u64()` returned `None` silently: spans named no file, DefId navigation and the "declared in
class" link went dead. They read through `bridge::wide_id` now, which takes either form, and the
tests that caught each one are named on it. **DefIds are content-derived**, so Resolve and the
tree the compile instantiates from agree; the instance card said the opposite and was corrected,
and `tree_facts::def_index_for` still withholds labels from later stages until every specimen is
checked (an open item).

**Step 3d, upstream's diff of the path that simulates**, read by a review agent and checked where
it mattered:
- **State selection gained a route**, `prepare_with_input_derivatives` (ac419bdb7): a singular
  system reading an input gets `der(u)` and is prepared again. Our trace recorded nothing for it;
  `SelectionRoute::InputDerivativesAdded` / `…Trimmed` now do, tested on upstream's own model.
- **A `partial` root class is refused at state selection** (MLS §4.6), so two MSL classes stop
  earlier than before (`BooleanMIMOs`, `Icons.Block`); the fidelity test pins where.
- **Solve lowering re-tears in three ways after BLT**, not one (`retear_unproven_blocks`,
  `tear_merged_blocks`, `clipped_feedback::reduce`); HRW's note on a run's tearing names all
  three and says it does not tell them apart.
- **Instantiate numbers instances in a different order** (upstream's extends-order change), so
  the guide's Instantiate chapter and its walk now quote component 20 for `R.v` and 23 for
  `R.p.v`.
- **Not yet observed:** at a sample tick coinciding with a relation, the ME session runs a
  second right-limit pass inside one event boundary (20d68e715), which HRW reports as one event;
  and a step can now skip its indicator scan (d9a39b8d0). Neither is wrong on screen; both are
  noted for the events lab.
- None of `upstream-issues.md`'s entries looks fixed; D3 and E3 are to be re-tested (step 3c).

**The traces** (31 specimens): no stage outcome or note changed; run values moved only by
round-off (≤ 1e-12). **Found on the way: Drivetrain's and GearWithBrake's state-selection search
records a different number of candidate trials in a debug and a release build** (the same
selection and result; deterministic within a build), so traces are generated in debug, as the
verifier runs and as `updating-rumoca.md` already said.

Also: the window's `[patch]` for `diffsol` went, since Rumoca now depends on its fork directly;
five Instantiate breakpoint lines moved; field help regenerated.

## 2026-12-23 (late) — The cleanup after the 0.11.1 rebase: what Doug retired, and why

Doug asked for a cleanup of the project while the long runs went, covering what Claude had
listed: retired features, the rulebook, the backlogs, dead code, egui leftovers. **Each deletion
below was Doug's ruling on evidence Claude supplied** (size, last change, what cites it, what the
document says about itself), under the guard that Claude is the wrong judge of what to cut.

- **Ten plan documents deleted**: `app-split-plan`, `sweep-2026-08-19`, `lab-kinds-plan`,
  `writing-a-lab`, `pointing-plan`, `history/answer-platform-plan`, `ui-pause-plan`,
  `format-and-app-plan`, `verification-plan`, `source-tooling-plan`. Each was finished, moot or
  written for the egui window. Their live parts moved first: the `worker.rs` refactor order to
  `tech-debt.md`, the tree and canvas design to `ideas.md` #11 and #38.
- **`tech-debt.md` cut from 5,172 lines to about 190**, and **`ideas.md` from 7,369 to about
  3,300**, by two read-only reviewers' classification of every section and item. Closed and
  obsolete ideas keep their numbers as one-line rows, because code and documents cite them.
- **The labs are retired** *(Doug: "Yes")*. HRW stopped showing them on 2026-12-04, and folding
  them into guide chapters would have meant writing chapters for every stage ahead of Doug's
  learning, against how the Instantiate and Flatten work went. The files, their notebooks, the
  lab-only tests and code (`lab.rs`, `autoplay.rs`, `hrw://lab`, the catalogue, the gate's lab
  lane) go. When Doug reaches a stage, its explanation comes as a walk or an answer, drawing on the
  deleted lab in git history and checked against the source then.
- **`docs/compiler-phases/` is deleted** *(Doug: "I never read them")*. It was Claude's reference,
  written before HRW, 9,100 lines with no marks of what still held; the 0.11.1 rebase found its
  Resolve chapter describing DefIds as they were before. A stale map is worse than none for
  Claude, who reads the source and the traces. **This overrides `CLAUDE.md`'s "Keep them"**, which
  was written on 2026-09-01 after a session proposed deleting them on the wrong premise that they
  were Doug's notes; Doug ruled knowing what they are.
- **The guide is deleted and `ideas.md` #94 is superseded by walks** *(Doug)*. Its two chapters
  were never read; walks do its job, explanation tied to real stops in a real run, and are used.
- **The egui mentions in shared code stay**: every one is already marked as history ("egui's
  then", "deleted 2026-12-11").
- **Six more documents deleted** *(Doug, on the same evidence)*: `ui-findings.md` (an egui-era
  findings log), `context-assembly.md` (the delivered design of the question context, written for
  egui's Context Bar; anything still binding moves into the Question Bar's code comments),
  `question-ledger.md` (dormant since 2026-11-02; questions now live in the chat and in each walk's
  `questions.md`), and the three documents written for Doug to read that he had not: `vision.md`,
  `dae-pendulum.md` and `specimen-ladder.md`. `unattended-runs.md`, its log and `remote-wolfram.md`
  stay. `docs/lectures/` stays, to be invested in later.

## 2026-12-23 (late) — HCF stays separate, gets a manifest, and Claude may change it from here

Doug, after the analysis recorded in `docs/ideas.md` #101: **HCF stays a separate project**
(its own public repository, `dougdew64/hcf`); **HCF gains a manifest and whatever other changes
HRW needs to use it well**; and **Claude makes those changes to HCF from HRW conversations, as
necessary**. This replaces the earlier standing rule that HRW sessions do not edit HCF's files.
When Claude edits HCF, HCF's rules govern, not HRW's: read its `DECISIONS.md` first, commit each
piece as it lands, push only when Doug asks (a push to its `main` publishes the site), and put
nothing private in it. HCF is also the template for HMS, so the manifest describes a kind of
project rather than HCF in particular.

## 2026-12-23 (night) — Step 10 of the 0.11.1 rebase: the survey, the sweep and the slow sets

- **Survey (2,791 models): 0.11.1 compiles 2,086, against 2,074 on 0.11.0.** Twelve models move
  from failing at DAE construction to compiling: eleven QuasiStatic FundamentalWave machine
  models (the induction and synchronous machine examples among them) and `ComplexExpression`.
  The three Spice3 four-bit adders exceed the parallel run's 3 GB per-model limit, as on 0.11.0,
  and were re-run alone at 8 GB, all succeeding; their rows were replaced and the sidecar says so.
- **Fidelity sweep: 2,774 checked, zero violations.** 17 not checked, stopped for memory:
  the old 15, less `SMEE_Generator_Polyphase` and `PlanarLoops_analytic` (now checked, `ok`), plus
  four QuasiStatic machine examples that compile only since 0.11.1. They read `crashed:signal-9`
  rather than `aborted:proc-ceiling` because the run's scope cap (10 GB) fired before the
  watchdog's own per-process limit, which was not set below it; same meaning, unchecked.
- **Found by promoting it, and fixed before committing:** `promote::not_checked_sentence` counted
  only the three `aborted:*` verdicts, so 17 `crashed:*` models produced an empty sentence — the
  sidecar claiming by silence that every model was checked. It now counts every verdict that is
  not `ok`; its test includes verdicts the known kinds do not name.
- **Slow tests: 912 passed, 1 failed**, `architecture_regions_are_current`, from today's cleanup
  deleting two examples (regenerated in the cleanup pass). **Ignored set: 6 passed, 1 failed**,
  `walk_writer::tests::real_writer`, a manual tool that panicked without its environment variable;
  it now says so and returns (fixed in the same day's cleanup pass). **`msl_resolve` and the notebook check passed.**
- **Also found:** passing `--help` to `survey_msl` started an unguarded full survey that overwrote
  the committed survey; stopped at once and the file re-merged from the run's parts, identical
  (`tech-debt.md` item 11).

<!-- historical: src/autoplay.rs -->
<!-- historical: src/guide.rs -->

## 2026-12-23 (night) — Step 11: the post-rebase tech-debt sweep

Three read-only reviewers (the crate diff against v0.11.1; HRW's code across the rebase and the
cleanup; the live documents), each finding checked before fixing.

- **Crates** (a separate commit): `rumoca-phase-instantiate/src/lib.rs` was 2,001 lines, one over
  upstream's limit (SPEC_0021), from the fork's reference-trace call; it moved into
  `declaration_trace.rs`. `rumoca-compile/src/lib.rs` failed rustfmt after the conflict merge.
  Docs that 0.11.1 made false were narrowed: a `FormalChart::Primary` chart can belong to a
  preparation state selection discards under input derivatives; a tearing plan is the structural
  phase's, which solve lowering may re-tear; the step recorder does not report input events. HRW
  and Doug's name came out of crate comments. A typecheck-error path cloned its diagnostics with no
  observer open. The input-derivative test now asserts the whole route sequence (added, a
  preparation, trimmed, a second preparation) in a panic-safe scope.
- **HRW**: HRW's own source index published 64-bit `source_id`s as JSON numbers, which the report
  page's `JSON.parse` rounds, so an index entry disagreed on screen with the spans naming it; it
  now publishes decimal strings, and `wide_id` has a test of its own. Stale text HRW still emitted
  (a focus.json note about labs, `check_machine`'s extension warning), a dead `Walk.specimen`
  field, a dead page variable, the extension's dead `from` field, the matching reference's
  leftover functions, and comments naming the guide, the labs or closed items as open. The
  instance card's DefId sentence now says it is Rumoca's contract, not yet checked by HRW.
  `survey_msl` refuses unknown arguments and requires `--out`.
- **Documents**: about sixty present-tense mentions of labs, the guide, `--guide`, deleted
  documents and the old branch name. **One charter sentence (Decision 9's "the labs rule already
  says so") was edited and reverted**: the charter is Doug's, and v1.26 did not cover it.
- **Lost in the tech-debt cut and restored**: whether two vendored libraries belong to the survey's
  corpus (item 12). A reviewer had reported it answered; the old text showed it still open.
- **Open**: items 1–8 and 12–16 of `docs/tech-debt.md`, among them the DefId guard (7), the
  discarded-preparation display (13) and solve lowering's unobserved re-tears (14).

## 2026-12-23 (night) — `architecture.md` becomes a map for Doug; its detail moves out whole

**The 2026-08-23 trade changed, and Doug changed it.** `architecture.md` was kept as lookup
insurance and deliberately not improved for reading, because nobody read it. On 2026-12-23 Doug
began reading HRW's source and will write GPUI views, so a reader exists and asked for a map.
Charter v1.27 went with it (no references to labs as current).

- **`architecture.md`** is now a map of about 330 lines: HRW in one picture, the layers, the
  Incidence matrix followed from Rumoca's recording hook to the screen, where a new view goes,
  the GPUI ideas with the nearest C++ idea and the file that explains each, running and looking,
  and the two generated tables (unchanged, still checked).
- **Nothing was cut; it moved whole.** The subsystem detail went to
  `docs/architecture-reference.md`, which keeps the insurance role and is now covered by
  `qualified_citations_resolve`. The Windows live-trace record went to the end of
  `docs/setup-windows.md` (its sections renamed "precaution 1–5"). The testing architecture and
  the scale and safety rules (old §11) went to the end of `docs/long-runs.md`, which already was
  their *how*. Every pointer to the old sections, in documents and code comments, was updated.


## 2026-12-23 (night) — The history moved out of CLAUDE.md's rules

Doug's cleanup order: CLAUDE.md's rules section keeps each rule and its scope, and its history comes here. **The section as it stood before the rewrite is kept below, verbatim**, so no account is lost — several (the must-fire rule's seven silent bugs, for one) lived nowhere else. Where it and the current CLAUDE.md differ in what they require, CLAUDE.md binds.

<details><summary>CLAUDE.md's rules section, before 2026-12-23</summary>

**ACCURACY IS THE PRECONDITION OF EDUCATION AND OUTRANKS EVERYTHING** — features, polish,
performance, and the cost of a change to the Rumoca crates. **This is charter Decision 7 and only
the charter states it**; read it there rather than any summary. What follows here is operational:
what the charter does *not* say.

**A STAGE'S OUTCOME IS A CLAIM TOO: `Outcome::Failed` means "the pipeline stopped here", so at most
ONE stage per compile may carry it.** Four sites once painted whole runs of stages `Failed` for a
single stop; `the_corpus_outcome_matrix_is_unchanged` pins it now.

**"REPLAY" MEANS THREE THINGS AND ONLY ONE IS FORBIDDEN — judge by where the frames came from,
never by the word.** **Playback** of frames recorded during the real compile is the animation
feature and is **correct** (`worker::StructuralFrames` and the other recorded frames, drawn through `playback::Animated`). **A live debug session** genuinely re-runs a phase
because that is what was asked for (`live_debug::LiveKind::Reduction`, run by `gpui/src/window/debug.rs`) and must not be "fixed".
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
account, and a test in egui's window (deleted 2026-12-11) is what forced the choice rather than
leaving a stub.

**AND THE FOURTH WAY, WHICH IS THE ONE TO REACH FOR FIRST: INSTRUMENT RUMOCA INSTEAD OF DELETING
THE PATH** *(2026-11-04)*. `live_debug::LiveKind::Reduction` (egui's `PendingLiveDebug::Reduction` then) — the example named two paragraphs up as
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
while `fixture_lab_links_all_resolve` covered the labs (deleted with them, 2026-12-23). **A document that cites is reporting, and an
unresolved citation is silence passing.** Expect the noun to widen again rather than treating the
current list as the boundary.

**A PANE IS A REPORTER TOO, so a new pane that reports something ships with a headless
test** (added 2026-08-01). The Context Bar showed three true things and silently omitted a
fourth — the background — for weeks, because **a partial report leaves no gap where the
missing part was**: everything on screen was correct. Doug caught it; nothing could have.
The window's tests (`gpui/tests/window.rs`) find drawn elements by name and click them;
`gpui/examples/shot.rs` draws any view to a picture. **Not growing the debt is free.**

**WHEN A NULL RESULT IS ABOUT TO BECOME "THIS CANNOT BE TESTED", CHECK WHETHER EVERY PROBE WAS
AIMED AT THE SAME LEVEL.** Three null results inside one widget became a property of the widget and
stopped anyone looking for eight days; a claim about the **pixels** was read as a claim about the
**panes**, and egui's `matrix_panes.rs` had six tests available the whole time it was filed as untestable.
**A wrong *negative* is the error nobody catches, because acting on it means not looking.**

**AND THE CHEAPEST DRESS IT WEARS IS A FILTERED GREP** *(2026-09-04)*. Claude reported that the
simulation plot did not honour the follow, from `grep "tracked" | grep -iE "plot|sim"` — which
demands both terms on **one line**. The feature was there and had been: the binding is `let
tracked = self.tracked_identifier;`, carrying neither word, and the empty result read as absence.
Doug had nothing followed at the time, so the screen agreed. **A second filter is a claim that
the thing you seek and the word you chose share a line**, which for a binding is usually false —
so grep the symbol alone and read the hits, or grep the file.

**A STANDING LIMIT ON WHAT CLAUDE CAN VERIFY AT ALL.** In the egui window two layout defects were
**reported by Doug, not caught by a test**: a clipped child is still found by a test that looks
elements up, so a widget can be correct to the test and wrong on the screen. Look at a picture
(`shot`) as well, and **where only the screen can show it, his report *is* the verification.**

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
test ever being applied. They were kept as the record of what was substituted, and deleted on
2026-12-23 with the other one-off rename scripts, since git holds that record too. **The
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

#### DEFAULT TO TEACHING, NOT TO BUILDING — a standing instruction, not a mood

**Doug, 2026-08-08:** *"I will finally begin a serious walk through the labs and try to shift our
conversation to be about my education rather than about HRW features."* The reason: building
features had crowded out the learning they exist to serve, and a session that produces no
learning has missed its purpose however much code it ships.

**When Doug reports something during a learning session, the first question is *"what does this teach,
and is it true?"*** — not *"what should we build?"* A feature is warranted when it unblocks the
learning; [`docs/ideas.md`](docs/ideas.md) is where the rest goes. **Treat an hour of HRW polish
during a session as a cost** — and charter Decision 14 raised that cost rather than lowering it,
because the hour now competes with an exchange that teaches directly.

**Neither the walks nor the UI are fundamental — the mathematics as Rumoca implements it is.** So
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
sound argument, and was still wrong. The labs' README carried why; it is in git history.)*

**And latency is a cost to minimise, not a neutral.** Most of it is fact-gathering, which is the
value; the waste is verification ritual. *(Both paragraphs were written about the HRW Answer,
which was removed 2026-11-07 along with its checker, `examples/check_answer`; they hold
unchanged for an answer on the platform.)*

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
rather than describing the click. **The link forms are `links.rs`'s `parse_hrw_link`, which is the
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
observation behind the rule that an explanation must say WHERE to look. **Say it in the
answer, wherever it is given**, once, near the first link.

**When a 🎯 capture arrives, locate the passage in the file the capture names.** The emitted text
is what the pane *rendered*, so it will not match the markdown byte-for-byte.

**AND WHEN NO CAPTURE ARRIVES, SAY SO RATHER THAN GUESSING WHICH PASSAGE WAS MEANT** *(2026-09-01)*.
The hook reports the state on every prompt, including *"`focus.json` predates this HRW session"* —
**that line is information, not noise.** Asked to explain "this statement" with nothing captured,
reporting the absence and naming the likely candidates costs one exchange; guessing wrong costs an
explanation of the wrong sentence, which Doug has no reason to suspect.

**The rest is owned elsewhere and must not be restated here** — concepts now, details later,
and the two things Claude cannot judge ([`docs/working-with-doug.md`](docs/working-with-doug.md)).

#### Two signals that a file has outgrown what Claude can hold

**State the trigger as "exceeds what Claude can hold, WITH DEFECTS TO SHOW FOR IT", never as
"large".** Size is the heuristic this policy exists to refuse: it would equally have licensed
splitting `worker.rs`, which was larger throughout the `app.rs` arc, caused none of the trouble,
and whose production code is still one file. The arc's record was `docs/app-split-plan.md`,
deleted 2026-12-23 and in git history.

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
to Rust and GPUI. The surface: **the GPUI window, `gpui/`**, which he means to write himself (it
was egui's five painter files until the egui window went on 2026-12-11). Four rules follow:

- **The barrier is idiom, not length.** A linear sequence of paint calls is the *easy* kind of code
  for a C++ programmer; closures capturing state, iterator chains, `impl Trait` and borrow-checker
  dances around a borrowed `Context` are not. **Prefer the plain form even when idiomatic Rust is
  terser**, and explain each GPUI idea once, where it first appears.
- **Keep geometry named and single-sourced** — `tarjan_anim::equation_world_pos` is the pattern, so
  drawing and camera-aiming cannot disagree about where a thing sits.
- **Painting is the hardest part to test, and it is the code he will edit.** So **push logic out
  of the paint path into checkable data in shared Rust**, as `Plot::problems()` and
  `IncidenceMatrix::problems()` do. **When touching the window, move a computation out before adding
  one in.**
- **This binds as files are touched, never as a campaign.** *(Confirmed live 2026-09-01 — Doug: "I
  do expect to make edits to some of the visualization logic." It is no longer the hypothetical
  "eventually" of 2026-08-05. **Some**, though: a campaign would still be Claude rewriting files
  nobody asked about.)*

**AND SCENARIO 2 IS THE ONE COUNTERWEIGHT TO CHARTER DECISION 12(b), which is worth stating so a
later session does not apply the wrong one here.** Everywhere else, code is refactored for
**Claude's** comprehension and never for a human's. **In the window a human reader binds** —
Doug specifically. Applying 12(b) here produces terser idiomatic Rust that
serves nobody, because it is written for a different reader.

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

</details>

## 2026-12-23 (night) — HRW reads a model's project from the project's manifest (HCF first)

Doug's order: slices 1–3 of the HCF integration (`docs/ideas.md` #101).

- **HCF** (its own repository, under its rules; committed, not pushed): `hrw-project.toml` at its
  root lists its chapters and, for each model, the chapters that use it, the films and figures its
  runs draw (each labelled as the page's sources table labels it, with the data file and the tool
  that wrote it), the pages that run it live, and the curves that are not a model's (the
  post-button seconds, INSAG-7 Fig. II-11 read by eye). `tools/manifest.py` checks every entry
  against HCF's files, and fails on a label that is not a row of its page's sources table. Three
  stale lines in HCF were fixed after compiling all five model files through HRW.
- **HRW**: `src/project.rs` finds the manifest by walking up from the model's folder and tells
  four cases apart (listed, unlisted, plain, unreadable) by path alone, never by name; a copy
  elsewhere is plain on purpose. The page data carries `project`; the window's Purpose tab shows
  the project's section above the specimen's note; the walk writer's project is now the
  manifest's root (it was the git repository holding the model, a guess), and
  `docs/walk-writing.md` sends it to `.project` first.
- **A defect found on the way**: `hrw --report` ignored the model's `experiment(StopTime)`, which
  the window honours, so a report of `Night` showed 2 of its 50 seconds.
  `compile_report::report_stop_time` now follows the window's rule, with a test.
- **Still open, for Doug**: where walks are stored and how they stay honest when a model changes
  (#101's questions).

## 2026-12-24 — Walks are committed in `hrw/walks/`; questions are temporary

*Its question half is superseded by the next entry: questions are not recorded at all.*

Doug: walks are HRW's system data and belong in this repository, which already holds
non-sensitive personal material by his choice; and his questions need never be committed, since
a rewrite improves the walk and the walk carries the answer.

- **Committed**: `hrw/walks/<project>/<Model>/<walk>/` (`bridge::WALKS_DIR`), holding `walk.json`,
  `source.mo` (the text it was written for, which tells a stale walk), `done.json`, and a
  `job.json` without the machine's absolute paths. `<project>` is the manifest's short name
  (`HCF`), or `plain`. `every_committed_walk_is_whole_and_reads` checks each.
- **Not committed**: the job folder under `.hrw-bridge/walks/written/` keeps `report.json` (17 MB
  for Night, rebuildable), the logs, the draft, and `questions.md`.
- **A rewrite revises**: the published walk is carried into the rewrite as `walk.previous.json`
  and the writer keeps what still checks (`docs/walk-writing.md`, *Writing a walk again*), so an
  earlier answer survives a later rewrite without the question that prompted it. Until now a
  rewrite started over, which is why questions had been kept for ever.
- **Questions are used up**: once the rewrite passes and is published, the questions it was given
  are deleted; one asked meanwhile waits (`Job::replace_with`). Accepted cost: a question asked on
  one machine and not yet rewritten into a walk does not travel.
- **HRW writes into `hrw/walks/` and does not commit**; walks are committed with the session's
  other work. The two existing Night walks were moved there.
- Tests never touch the repository's walks: under `cfg(test)` and the `sandbox-bridge` feature
  `WALKS_DIR` is redirected as `BRIDGE_DIR` is, and any other bridge folder gets a store inside
  it (`walk_writer::walks_store`).

## 2026-12-24 — Walks improve from the conversation, on Doug's word; questions are not recorded

Same day as the entry above, and it supersedes its question half. Doug: he cannot know when
asking whether a question should change a walk; the answer and the exchange after it decide, so
after a few he may ask for the questions and answers to improve the walk. That also hands the
walk the answers *as they stand after the debate*, which a recorded one-to-three-sentence
summary written before he reacted could not. And most questions are not for the walk: *"I
definitely do not want to pollute walks with answers for every one of my questions."*

- **Nothing records questions.** `questions.md`, its counting, the hook's line about it and the
  chooser's "answering N questions" are gone.
- **When Doug asks, the answering session revises the walk in the conversation**, under the
  guide's rules, in the job folder; `examples/revise_walk` runs the check, the review pass and
  publication (`walk_writer::review_and_publish`). The guide's section *Improving a walk from the
  conversation*.
- ***Write it again* stays, for a stale walk**, and still revises rather than starting over.
- **The cost accepted**: until he asks, the chat is the only record, and compaction keeps only its
  gist; so he asks while it is fresh. The beta question of 2026-12-23 was a test and is not folded
  in (Doug).

## 2026-12-24 — Parse's Summary: a table of every file Parse covered, then an account of the stage

Doug asked for stage narratives filled from a template, in the Summary sub-view, statistics
first (*"the richer the facts, the greater the value"*). Version 1 is Parse:
`src/parse_view.rs`, with the template in `docs/stage-narratives/parse.md`.

- **The facts are the session's, read as Parse runs**, not recomputed: each file's tree is the
  one Rumoca stored, and whether a file was parsed on this compile is read from
  `Session::revision()`, which `update_document` advances only when it parses. That surfaced a
  fact nothing showed before: on a second compile the compile unit's other files are *kept*,
  not parsed, and only the opened file (removed first) is parsed again.
- **One row per file**, because a compile unit can be large: HRW's specimens share one folder,
  so every specimen's compile parses about thirty files.
- **Code links are found by name at build time** (`parse_view::CODE`), the defence against what
  killed `docs/compiler-phases/`: `every_code_link_resolves` fails when a rebase moves one.
- **Links open in VS Code from both surfaces, and hold no absolute path**: a shared page names
  no path (2026-12-23), so a link is a base (`repo`, or `model`, the opened file's folder) and a
  path under it (`parse_view::Base`). The report posts `open-file` to the extension, which
  resolves it against the repository or the `source_path` in the JSON beside the page; the
  window resolves it against its compile and calls `hrw::links::open_in_vscode`. A path that
  climbs out of its base opens nothing. The gate caught the first version, which wrote absolute
  paths into the page (`a_specimen_report_holds_the_real_compile`).
- **The window's note widget now sizes table columns by their text** (`markdown::column_widths`),
  scrolling sideways when wide; equal shares made fifteen columns unreadable. Prose columns stop
  at forty characters and wrap, for the purpose notes' tables.
- No Rumoca crate changed. What would need one (tokens, the parse's own time) is listed in the
  template's *Not in version 1*.

## 2026-12-24 — Stage walks: a walk of how a stage works, from its Summary; code links in walk prose

Doug: the Summary's narrative gives the facts to a reader who knows parsing, and should not carry
the one-time explanation of the concepts; he wants *"a button to generate a walk of parsing"*,
with stops in the code, specific to HRW, Rumoca and the model, the narrative feeding the prompt.

- **A third walk kind, `WalkKind::Stage(StageKind)`** (`job.json` kind `stage:parse`), keyed by the
  model, its text and the stage, written from Parse's Summary (*Write a walk of Parse*, then *Open
  the walk of Parse* / *Write it again*). It needs no run; the window's model-walk code became
  `write_compile_walk`, shared by both. The chooser lists stage walks after the model walk.
- **Its outline is the Summary's narrative** (`.parse_view.narrative` in `report.json`); the guide's
  new *Stage walks* section says each stop goes problem first, then this model's instance (a tree
  node and its source line), then the code that did it, and that every claim about Rumoca comes
  from the code read in this checkout. The review pass checks code claims against the code.
- **Walk prose may link code**: `[[hrw://src/<file>#<symbol> | words]]`, resolved by the existing
  `bridge::resolve_source` and **refused by the check when the file or symbol is not there**
  (`compile_report::a_walk_links_only_to_code_that_is_there`), so a stale link fails when the walk
  is written. The window follows it into VS Code; the report posts `open-file` with base `repo`.
- Arming a breakpoint at a stop's code is next (`docs/ideas.md` #103, Doug: *"Let's ensure that we
  do not forget"*). Parse stays the only stage with a Summary narrative and a stage walk until
  Doug has learned Parse (his choice).
- The narrative went to the past tense the same day: it is an account of what happened (Doug).

## 2026-12-24 — Parse's compile unit can be seen; how the libraries were got is said; walks draw diagrams from the data

Doug's review of the first Parse walk found two weaknesses Claude named, and asked for diagrams.

- **Every file Parse covered has its tree in view.** The worker sends each file's tree with the
  facts (the session's own); the page carries `parse_unit` (file → tree) and Parse gains a
  *Compile unit* sub-view (`stage_view::UNIT_VIEW`, a link slug too). A walk stop may name a
  `file` and land there. In the window, that tree's rows refuse *show source*, *point at* and
  *debug*, which assume the opened file and the Parse stage's tree; a neighbour's row would have
  lit a line of the wrong file.
- **How the libraries' trees were got is a fact, not a guess.** HRW's memo now keeps Rumoca's
  `cache_status` with the documents, and records when a call reused the memo by whether the
  parse ran at all (`parse_view::LibraryLoad`). The Summary's first paragraph says which.
- **Diagrams are data-bound, like plots** (`src/diagram.rs`): a stop names a kind and a place,
  HRW lays out what the data holds there as boxes and lines, and both surfaces draw that one
  list (SVG in the report, `gpui/src/views/diagram.rs` in the window). Claude never draws: a
  freehand diagram would teach Claude's picture of Rumoca, unchecked. The first kind is `tree`;
  it leaves out positions and empty, null or false fields, draws a token as its text, and says
  so under every diagram; more than 60 boxes is refused. Token strips and the derivation need
  Rumoca instrumentation (the scanner's tokens; parol's rule applications) and are next.

## 2026-12-24 — Rumoca's parse observed as it runs; token and derivation diagrams; walk breakpoints

- **Instrumentation, in `rumoca-phase-parse`** (`parse_trace`): a capture scope, the shape of
  `rumoca-phase-structural`'s preparation trace. Rumoca parses with parol's tree *trimmed*, which
  tells a tree builder nothing; inside a scope the same parse runs untrimmed into a recording
  builder (`parse_into_observed`, the generated `parse_into` less the trim, pinned to it by a test
  that reads the generated file). Trimming changes only what the builder is told, so the AST is
  the same (tested). The record is every token the scanner made, whitespace and comments marked
  as skipped, and every rule node with its parent and token span; parol's own root is recorded as
  it is, unnamed. Observation only, additive, a candidate upstream API.
- **HRW opens the scope around registration's own `update_document` calls**, so the trace is of
  the session's parse, not a second one; a file the session keeps unparsed shows the trace of the
  parse that made its tree. The first trace is the file's; later ones are recovery passes over
  patched text and are not kept. Traces reach the page as `parse_traces`, compact arrays.
- **Two diagram kinds from it**: `tokens` (one line, a box per token with the grammar's kind
  name; a kind parol named after its regular expression is cut short with its number, nothing
  renamed) and `derivation` (the rules the parser applied to one construct, down to the tokens;
  single-part chains folded into one box naming the ends and the count; rules that matched
  nothing left out). Both say so under the diagram.
- **Walk breakpoints** (`ideas.md` #103): `hrw://breakpoint/src/<file>#<symbol>`, resolved as
  `hrw://src` is but only for Rust files, refused by the walk check when it does not resolve, and
  armed add-only through the existing request file (window) or the extension's `handleAdd`
  (report).

## 2026-12-24 — Three columns: the walk, the source, the stages

Doug: the walk view on the left, the Modelica source in the middle, the stages on the right, the
first two toggled from the View menu. A walk stop explains, lights a source line and opens a
stage view, so the three are now side by side, and the walk has the whole height its diagrams
need (it had half a column).

- **The walk chooser is part of the walk's column and is seen only with it** (Doug's ruling).
  Anything that opens a walk shows the column.
- **View → Walk (Ctrl+J), View → Source (Ctrl+B)**; what is shown and each column's share of
  the width are `settings::Layout`, kept in `gpui-settings.json`. `window::column_widths`
  keeps every shown column and the stages at `MIN_PANEL` while the window allows; with the
  walk hidden the source column behaves exactly as the old left panel.
- **The window's tests start with the walk column hidden**: most are about the source and the
  stages and were laid out with two columns; `three_columns_follow_their_dividers` and the
  walk tests show it.

## 2026-12-24 — HRW never parses to colour; the source is coloured from the compile's own tree

Doug hit stop 3's breakpoint on `parse_to_syntax`, and the stack was HRW's source pane colouring
Night.mo (`source_tokens::classify` parsed the text itself, a second parse approved on
2026-12-03 and on the roster as "colouring only"). A breakpoint in Rumoca's parser could not
tell that parse from the compile's. Fix, chosen over a conditional breakpoint (unreliable on a
Rust string) and over "press F5 past it" (a habit, not a fix):

- **`source_tokens::colour_lines(text, tree)`** takes the compile's tree, the Parse stage's
  value, used only when it is the tree of exactly that text (Parse's facts: not expanded, the
  same length; `compile_report::parse_tree_of`). Without one the lexer alone colours; an
  equation snippet, which is not a file and never parsed, always did in effect.
- **The window shows the lexer's colours at open and Rumoca's when the page lands**
  (`Session::accept_page` takes the page's source panel). The report colours from the tree.
- **`the_source_is_coloured_from_the_compiles_tree`** checks the page's colours against a fresh
  parse's, so nothing on screen changed; the roster's "colouring only" entry is gone, and no
  production code in HRW calls the parser now.
- **The roster checker read `pub(crate) mod tests` as production code**, so `compile_report.rs`'s
  tests counted; it now accepts a visibility prefix.
- The same day, `rumoca-phase-parse` became `opt-level = 0` in debug builds (both workspaces):
  at 3, `process_component_clause` was folded into its one caller and stop 6's breakpoint never
  stopped (confirmed: no symbol in the binary). Doug: education and accuracy over speed, so long
  as HRW stays usable.

## 2026-12-24 — A symbol's line is its definition, never a call that opens a line

Doug armed stop 3's breakpoint on `parse_to_syntax`, reloaded, and nothing stopped. The request
had armed line 397 of `rumoca-phase-parse/src/lib.rs`, `parse_to_syntax(source, file_name)…`, a
call inside `parse_to_ast_with_errors`: `bridge::line_defining` tried its two shapes line by line,
and the enum-variant shape (name opening the line, then `(`) matched the call before the `fn` on
line 417. Only HRW's colouring parse went through that call, so the earlier "hit" was there, and
Claude's guess that inlining had moved it was wrong. Fixed: a keyword definition anywhere in the
file wins, the variant shape is only the fallback, and a keyword match must end the name. Code
links (`hrw://src`) used the same search and opened at the call too.

## 2026-12-24 — Every Rumoca crate has full debug info in the window's build

At Doug's breakpoint in `parse_to_syntax` the debugger showed a stack and no variables.
`CLAUDE.md` said *"keep full debug info on all Rumoca crates"*, and nothing had kept it: Rumoca's
workspace moved to `debug = "line-tables-only"` on 2026-09-10 (`62fb0324d`, for its test
binaries' size), and the GPUI window, built on 2026-12-10, copied Rumoca's settings crate by crate.
Doug: *"Do as the line already declares. And ensure that the original declaration remains. HRW is
for my education, and full variable information at breakpoints enables me to learn more."*

- **`hrw/gpui/Cargo.toml`**: all 33 Rumoca crates `debug = "full"`; optimization levels stay
  Rumoca's. Rumoca's root workspace keeps its line tables, so its test binaries keep their budget.
- **`tests/same_compiler.rs`** now fails when a Rumoca crate here has less than full debug info,
  and lets the window carry more debug info than Rumoca's workspace, never less: the declaration
  has a mechanism behind it (Decision 16).
- **Cost, measured:** the window binary went from about 430 MB to about 1060 MB; a rebuild of the
  window after a Rumoca change took about four minutes here.
- **Doug's standing ruling for walk breakpoints**: the crate is built at `opt-level = 0`, done
  without asking (`CLAUDE.md`, Debugging conventions).

## 2026-12-24 — A walk is out of date when any file of its compile unit changes

A walk compared only its model's own file (`source.mo`) with the file now, so a parameter changed
in `Rbmk.mo` left `Night`'s walks looking current while a simulation walk's numbers were the old
run's. Doug asked whether a parameter change needs the walks regenerated; this was the gap.

- **Parse records each file's fingerprint** (`FileFacts::fingerprint`, FNV of the session's text),
  `Compiled::unit_key` hashes the unit's other files by path and fingerprint, every walk job
  records it in `job.json` (`Job::of_unit`), and `walk_writer::fit` compares it with the compile on
  screen. A file added to the unit or taken out of it changes the key too.
- **From the compile, not from disk**: an edit not yet reloaded leaves the walk current, since the
  window still shows the compile it describes.
- **The key is portable**: paths relative to the model's folder and line endings read as `\n`,
  since it is committed with the walk and Doug works on Windows too. And **`publish` keeps it**:
  the first version wrote it only into the job folder, and the committed `job.json`, which the
  window reads, dropped it. The test checked the job folder; it now checks the published walk.
- **The unit is Rumoca's, so it is wide**: for `Night`, all six files in HCF's `models/`, so an edit
  to `Day.mo` marks `Night`'s walks too. That over-warns where Night uses none of `Day.mo`; HRW
  cannot tell which classes a walk's account depends on, and a warning too many is the safe side.
- **Walks written before this recorded no unit** and are judged by their own file, as before.
  Night's three were given today's key by hand (`b0e0298e60f4f525`, from a real compile), which is
  right because every file of the unit is unchanged since 2026-12-21 and the walks are later.
- Tests: `an_edit_to_a_neighbour_makes_a_walk_out_of_date`, and
  `a_neighbours_edit_changes_the_compiles_unit_key` on real compiles of a two-file folder.

## 2026-12-24 — The context hook prints where the debugger is stopped

Doug, after I read `debug-state.json` with a command at every step: *"Any reduction of friction in
this area will be beneficial."* `context_hook::report_debug_stop` prints the stop with every
prompt (location, eight frames, locals cut at 300 characters, a string's bytes left out); the
extension already published everything needed, so only the Rust hook changed.

## 2026-12-24 — Claude sees Doug's breakpoints, the report tab's place, and every change on screen

Doug: *"I really, really wish that you could see 100% of what I do for HRW and VS Code."* That
day I told him a breakpoint was armed, then guessed why it was not; he had cleared it himself.
Every gap that could be closed was closed the way the debugger stop was: the writer publishes a
file in `.hrw-bridge/`, and the prompt hook prints it.

- **Breakpoints**: the extension writes `breakpoints.json` at start and on every change
  (`editor_state.ts`), each enabled or not and armed by HRW or not; the hook says `UNKNOWN` when
  nothing was published, never "none". Whether the debugger bound one is still not visible to an
  extension.
- **The report tab**: the page posts its stage, sub-view and walk stop (`hrwReportPosition` in
  `compile_report.rs`), the extension writes `report-view.json` with whether the tab is on screen,
  and `closed` when it closes.
- **HRW's window**: `session.json` is written when the snapshot changes as well as on an action
  (`diagnostics::flush_session`), so a stage tab or a panel no longer waits for the next click. A
  plot's zoom and the log's count alone do not write.
- **Not closable**: the screen itself (Wayland) and what Doug reads. Open editors and errors were
  already reachable through Claude's VS Code tools, on demand.

## 2026-12-24 — A walk opens with "Before you start"

Doug, after finishing the Parse walk: decide a walk's prerequisites before its stops, and link a
reading for each. *"If you add something to a walk's 'Before you start' section which I already
know, then I will just skip that item."* Then: the same for model and run walks.

- **Every walk lists `prerequisites`**, each `{concept, why, read}`; `read` must be an id on HRW's
  list of verified readings (`src/prerequisites.json`), or absent, which draws *no reading on HRW's
  list yet*. A writer cannot invent a chapter or a URL; each entry was fetched and checked the day
  it joined. Drawn once in Rust (`prerequisites::to_html`, `to_markdown`) for both surfaces.
- **Step 0 of the guide's method**, for every kind of walk.
- **Night's three walks have them.** Not found, and so marked: a reading for parol and LL(k)
  grammars (its book has no such page), and for the point-kinetics equations (the DOE reactor
  theory handbook's official PDF is gone, and the DOE training site's copies fail TLS).
  Scholarpedia's DAE and BDF articles were not usable either (expired certificate).
- **Later the same day: the DOE handbook.** Doug downloaded DOE-HDBK-1019/1-93 and 1019/2-93 into
  HCF's reference library (`~/dev/hcf/sources/doe_reactor_theory_v1.pdf`, `_v2.pdf`; not in git,
  as nothing in that folder is). Three readings cite their modules and pages from the handbooks'
  own tables of contents. Their links are OSTI's: Volume 2's full text (checked to be Volume 2),
  and Volume 1's catalog record, since OSTI holds no copy of it. The point-kinetics equations
  themselves still have no reading: the handbook teaches the precursor groups, the period and
  prompt criticality, not the equations.
- **And Lamarsh.** Doug has Lamarsh and Baratta, *Introduction to Nuclear Engineering*, third
  edition (2001), in print; chapter 7, *The Time Dependent Reactor*, section 7.2, *Reactor
  Kinetics*, from his copy, is now the point-kinetics reading. Its link is Open Library's record of
  that ISBN; the entry says it is a print book checked against his copy, not a page fetched.

## 2026-12-25 — A file's model is Rumoca's inference or the reader's choice

Doug asked why HRW compiled only a file's first class, since Modelica allows many per file. It
was HRW's own shortcut (`ast.classes.keys().next()`, commented *"the file declares one"*), false
for HCF's files: only `Day` could be run from `Day.mo`, never `DayWhatIf`. His ruling: *"As usual,
let's do as Rumoca does"*, with a chooser in the window for when inference fails.

- **Rumoca:** the inference `rumoca` applies without `--model` (one top-level model, one candidate,
  or the one named after the file) moved from the CLI into
  `rumoca_compile::parsing::infer_model_candidates`, public, and the CLI calls it. Its four CLI
  tests pass unchanged. The Python binding keeps its own copy (`infer_model_name_from_session`);
  the upstream pull request should point it at the same function.
- **HRW:** a file compile infers the model by that function, from the compile's own parse, or
  compiles the model the reader chose (`ToWorker::CompileFileAs`). When neither names one, nothing
  after Parse runs and the stages say why (`no_model_note`). The reply carries the candidates
  (`model_choice`); `hrw --report --file` takes `--model`.
- **The window:** beside the file's name, a *Model* chooser lists the file's models when it has
  more than one, the inferred one marked, and says *Choose a model* when Rumoca cannot infer. The
  choice is kept while the same file is compiled again, not across a restart.

## 2026-12-25 — Walks are written from what they are about; the chooser only chooses

Doug found the window inconsistent: a stage's Summary had its walk's buttons, while the model
walk and the run's walk were written from the walk chooser. His ruling: buttons in the Source
and Simulation views that work as the stage's do, and *"the walk chooser should only enable
choosing of walks."* One helper now draws every walk's buttons (`walk_bar` in
`gpui/src/window/walk.rs`): *Write …* until the walk is written, then *Open …* and *Write it
again*, and *Claude is writing …* while it is written. The model walk's are above the source;
the run's are beside the stop time and tolerance, which decide the run it will be about (a row
of its own pushed the plot browser down, which a window test caught).

## 2026-12-26 — A scenario opens with the scheduled run's preparation

Step 1 of `docs/cosimulation-plan.md`. A batch run and `rumoca sim -c`'s scheduled run share
the compile (stages 1–6) but not the preparation (stages 7–12): one Rumoca call takes the run's
options, and the scheduled run's carry the scenario's initial inputs. So `ToWorker::CompileScenario`
(`WorkerState::compile_scenario`) resolves the scenario and prepares the run through Rumoca's own
functions, the ones the CLI now calls (`scheduled_sim::scenario::ResolvedScenario`,
`scheduled_sim::prepare`; crates commits `ed5f3c9ee`, `b52566091`), and `compile_target` takes
that preparation as one new argument, `None` for every other caller: with it, stages 7–12 observe
the run's own model and options, and the runtime is not kept for the batch Run. Proven, not
assumed: the tank's batch preparation fails at stage 12 while its scenario's succeeds, and HRW's
DAE equals the run's (serialized, minus the source map); both tests were broken on purpose and
failed. Refused before compiling, with the reason on every stage and none `Failed`: a scenario
Rumoca runs as a batch simulation, and a solver other than `auto`. `hrw --report --scenario`
draws the same; its Simulation tab says the co-simulation is not run yet rather than showing a
batch run Rumoca never makes for a scenario. HRW now builds rumoca-sim with the seven scheduled
features.

## 2026-12-26 — The window runs a scenario's co-simulation

Steps 2–5 of `docs/cosimulation-plan.md`, built straight through by Doug's ruling (no waiting
for James; commit and push as it goes). **HRW runs Rumoca's own loop, never one of its own**:
`scheduled_sim::run_hosted` with an `executor::LoopHost` (stop flag, pacing override, terminal
and viewer off) and an observer of each pass (`PassRecord`), crates commits `8fd4d881c` and
`4b82e8abe`. `hrw::cosim` holds everything the window draws from (Decision 24): the run, the
batching, the passes as a `SimData`, the view's data, and the scenario refusals that
`compile_scenario` now shares. A co-simulation runs until stopped, so the worker gives it a
thread of its own (`spawn_cosimulation`) and keeps answering compiles; a panic there ends the run
with the panic as its error, because an unanswered run would show as running forever. **Choices
the plan had not settled**: the pacing chooser offers Rumoca's three modes by Rumoca's names, and
the controller's timer stays the controller's setting rather than appearing as an HRW option it
does not control; the plot grows in place (`Plots::grow`) so a batch every 50 ms does not reset
the reader's curves and zoom; the source row says *from <scenario>*; the tank's compiled schema is
a committed test fixture (`tests/fixtures/tank.bfbs`, 460 bytes) so the UDP test needs no `flatc`.
The C++ controller gained a periodic timer (`TANK_PERIOD_MS`) and an operator console with
bumpless transfer back from manual. Must-fire checks: the pass-input recording and the plot's
growing were each broken on purpose and their tests failed.

## 2026-12-27 — A co-simulation's solver steps, and a walk that keeps its run

Doug's order after testing the tank in lockstep: the scenario filter, *Pacing* capitalised, then
the solver's steps inside each pass and a walk of a co-simulation run.

- **The steps come from Rumoca's existing observer, now lent to a live session**
  (`SimulationSession::observe_steps`, crates commit `c6d0918dd`): the scheduled loop records a
  pass's accepted steps and events into `PassRecord::steps` and `::events`, only when a host
  observes passes. On the tank driven by the C++ controller this shows each command restarting
  the integrator's history (`set_inputs`), so every pass begins again at BDF order 1 with small
  steps; with a constant input the order climbs to 5 and steps run past a pass's end.
- **The file chooser filters through the desktop's portal**, because GPUI 0.3's
  `PathPromptOptions` has no filter (`gpui/src/scenario_chooser.rs`); elsewhere it falls back to
  GPUI's chooser, unfiltered. The filter is `*.toml`: nothing in a file name marks a scenario.
- **A co-simulation walk keeps the run it is about** (`run.json`, `walk_writer::RECORDING`),
  because a co-simulation cannot be run again to the same result, and opening the walk puts that
  run back on the Simulation tab; it is refused while a co-simulation runs, rather than checked
  against a run its sentences do not describe. Its key is the model, its text and the run. HRW
  keeps passes as its own `cosim::Pass`, since Rumoca's event record cannot be made outside Rumoca
  and a walk must read its run back. The writer gets the run's exchange (`.cosimulation` in
  `report.json`) and may read the scenario's folder for the controller's source; the guide's
  *Co-simulation walks* says what to look for.
- **A false sentence found on the way**: the Summary's first line, a batch run's, called a
  co-simulation's last pass its "stop time" and said "0 of them states", which the passes do not
  record; a co-simulation now has its own first line.

Must-fire: the per-pass steps (dropped on purpose, the test failed), and the walk's run put back
(skipped on purpose: the walk then read the other run's 0.799 under its own sentences, and the
test failed).

## 2026-12-27 — "Report", and a co-simulation's report

Doug: reports now carry walks and runs as well as the compile, so **"Compilation Report" is
"Report"** in every label: the VS Code command (*HRW: Open Report*), the page's title (*Report:
<Model>*), the hook's context line, and prose. The identifiers (`compile_report`,
`hrw.compilationReport`, the webview type) keep their names: renaming them buys nothing a reader
sees and would orphan a restored VS Code tab. The charter and this file keep the old words, as
history.

**A scenario's report carries its co-simulation**: *File → Export report* writes the run on
screen as the Simulation tab (`Compiled::export_cosimulation`, the same page data a co-simulation
walk is written from), with that run's walk, and the pass exchange in the JSON beside the page.
Refused while a co-simulation runs; before one has run, the page says why there is no run. The
note it says that with had gone false (*"HRW does not run co-simulations yet"*) and is corrected.

## 2026-12-27 — The tech-debt sweep after co-simulation

Doug: *"We've made a lot of big changes recently. Let's perform a comprehensive tech debt
sweep."* Scoped to the 72 commits since the last sweep (`8d97e4414`), as `tech-debt.md` says of a
sweep after heavy change: three read-only reviewers (the crate diff, HRW's code, the documents),
every finding checked before it was fixed, and the open items re-read.

- **The most serious was found re-reading an open item**: item 15 said Rumoca never reports an
  input event, and that it did not matter because *"HRW writes no inputs"*. Co-simulation writes
  them on every pass, so a co-simulation whose input reaches a `when` clause would have had its
  Summary say Rumoca entered Event Mode at no time. Rumoca now reports it
  (`correlate_input_write`; crates commit), with a test on a model whose input drives a `when`.
  **A premise an open item rests on is a claim like any other**, and new work can falsify it.
- **Fixed in Rumoca**: an embedded lockstep wait without a transport spun a CPU core (measured:
  1.49 s of CPU in a 1.50 s wait, none after); the host's stop printed "quit requested"; a pass in
  the multirate scheduler reported no inputs though the model ran under the held ones; two docs
  claimed the pacing comes only from the scenario and that input events are not reported.
- **Fixed in HRW** (each with a test): a co-simulation walk stayed checked against its kept run
  after a new run replaced it on screen (it now closes and says why); a scenario's report with no
  run drew its Simulation tab as failed (`mark_not_run`); a co-simulation could start after the
  scenario or its model was edited, preparing other files than the tabs showed (refused until
  reloaded); a kept run took the open scenario's name and its text from disk at export (the run
  now keeps both, and a mismatched name is refused); the settings line did not name the run's
  pacing; the Model chooser turned a scenario into a plain model. Stale present-tense claims in
  `CLAUDE.md`, the plan, `ideas.md`, `controller-testing.md` and the practice scenario.
- **Open**: items 18–23 of `tech-debt.md`, among them a long co-simulation slowing the window (18)
  and splitting the scheduled-sim work into separate pull requests (23). **For Doug**: four stale
  rows in `docs/README.md`, Decision 6's present-tense *"during the move"*, and the tank walk's
  sentence that Rumoca's pass record does not report input events, which this sweep made false.


## 2026-12-27 — Three folders renamed, and "specimen" renamed by meaning

Doug: *"We have an "examples" directory, a "practice" directory and a "specimens" directory …
It's an unusual name for a project like this."* Four commits: the headless tools moved from
`examples/` to `tools/` (still Cargo examples, listed in `Cargo.toml`), `practice/` became
`examples/`, `specimens/` became `test-models/` with the notebook and scratch folder, and then the
word itself.

- **"Specimen" meant three things, so it was renamed by meaning, not replaced.** The curated
  corpus is **test models**; the file a compile was given is the **opened file** in prose and
  `compile_file`, `simulate_file`, `register_file`, `Focus::File` in code (HRW already said
  `Asked::File`); the model loaded by name or on screen is the **model**; Claude's throwaway ones
  are **scratch models** (`.hrw-bridge/scratch-models/`). A blanket "test model" would have
  written a new falsehood: `compile_specimen` compiled `Night.mo` as readily as `RcCircuit.mo`.
- **Published keys changed with their readers**: focus `kind`/`file` (was `"specimen"`), the
  breakpoint request's `model` (the extension, rebuilt), the screenshot result's `model`,
  `session.json`'s `opened` and `left_tab`, the trace manifests' `file`/`file_fnv1a`.
- **Kept as they were**: the charter's word (*specimen systems*, §4.1, §4.3; amended only by
  Doug), this file, the run log, quotations of Doug and of old messages, names of things since
  deleted (`docs/specimen-ladder.md`, `App::specimen_tree_options`, "Specimen mode"), and the
  test models' own `.mo` comments, whose bytes the committed traces record (changing them would
  mean regenerating 25 traces for wording alone).
- **The traces had to be regenerated, and the first commit should have done it.** Rumoca's source
  id is a hash of the file's workspace-relative path, so moving `specimens/` changed every
  `source` id the traces record; rewriting the path strings (commit `4959e78ca`) left the hashes
  stale, and its gate did not run the notebook check. Regenerated here; only ids moved.
- **Found while regenerating: a release build records fewer failed state-selection attempts.**
  `Drivetrain`'s Structural trace lists 15 `DirectCandidate` attempts from a debug build and 12
  from a release build, deterministically, at `ee6089e2d` and today alike (GearWithBrake: 23 in
  debug); the outcome is the same. The traces follow the documented debug procedure. Cause not
  investigated: it is reproduced but not yet shown to be a defect, so it is not an upstream issue.

## 2026-12-27 — Figures and films in a run's walk, drawn from the run

Doug, after moving to Claude Opus 5.6: the Parse walk's graphics helped, the run walk had none,
and HCF's chapters open with films, so *"please regenerate the already-existing simulation walk
for the Night.mo model … include helpful graphics and text which supports those graphics."*

- **New drawing code rather than artwork in the walk**, because the diagrams' rule is what makes a
  picture trustworthy here: the walk names, HRW draws from Rumoca's data (`src/figure.rs`). Five
  kinds, three of them films. Each is general: none knows about Night.
- **Frames are computed once, in shared Rust**, and both surfaces only show them (Decision 24): the
  report swaps SVG (`Figure::to_json`), the window paints (`gpui/src/views/film.rs`).
- **A figure refuses rather than misleads**: a balance whose terms do not make its total, a root
  whose name in the Events stage is not the run's, a caption after the film's end.
- **A film stands on its last frame** until played, so a stop reads as a whole picture too.
- **The walk was refreshed against a new report**: the old one predated `1af2d3f03`, so its BDF
  orders were each one step early. With them right, all 28 events restart at order 1.
- **Found on the way**: in the soviet copy the run's greatest power is on the same sample as the
  event where `rho >= beta` turns false, which the point-kinetics equation explains.
- `prepare_walk` makes a run walk's job folder without the window, and walk marks gain `count`.

## 2026-12-27 — An open walk redraws from a draft

Doug asks about a walk by exporting a report, because the report is beside the chat. Out of that
came the mode he likes best, a document in a VS Code tab that he reads, selects in and asks to have
improved, with no build between versions. A walk is data, so it can be read and improved the same
way, in the window.

- **The window follows `draft.json` in the walk's job folder** (`walk_writer::DRAFT`,
  `gpui/src/window/walk/draft.rs`). It has a name of its own because the folder's `walk.json` stays
  after publishing and can be older than the committed walk.
- **An edit is checked before it is shown**; one that fails leaves the last good version up, with
  the reason. The reader's stop, scroll, film and plots stay unless the edit changed them.
- **What the last edit wrote is marked by paragraph**, compared with every paragraph the walk had,
  so inserting or moving a stop marks only what is new.
- **The published walk changes only through `revise_walk`**, which takes the draft up, reviews it
  and removes it. *Write it again* refuses while a draft exists, since writing clears the folder.
- **This is the first of two pieces.** The second, a chat in the window that is a view of the
  same conversation, needs Doug's ruling on charter Decision 19 and is not begun.

## 2026-12-27 — The chat in HRW is built, and the Question Bar is gone

Charter Decision 26. Doug chose the layout from mock-ups drawn on his own window: the chat is the
source column's third tab, and the box a question is typed in stays under all three. A panel along
the bottom, which Claude had argued for, was the worst of three once drawn.

- **One file per question and one per answer, each with one writer** (`src/chat.rs`). A question
  waits exactly while it has no answer file, so `question.json`, `question-seen.json` and the
  hook's memory of what it had shown are gone.
- **A shell script wakes Claude** (`scripts/hear-question.sh`): the session runs it in the
  background and its ending is the event. It touches a file while it waits, which is how the
  window can say whether anybody is listening, rather than promise it.
- **A question keeps its place** (model, walk and stop, tab, replay step, curves and time, and
  what was pointed at), and a click goes back. **Whatever can have become something else is
  checked first**: the text by fingerprint, a source line by its words, a walk's stop by its
  place, a run by its end. What differs is said.
- **An answer's `hrw://` link into a model is refused while another model is on screen.**
- **Opening a stage tab no longer replaces something pointed at on purpose**: the tab is in the
  question's place anyway.
- **An answer never takes the reader to it**: the Chat tab is marked when another is in front.
- The text field wraps in the box (`TextField::wrapped`), because Doug's questions are paragraphs.

## 2026-12-27 — The source is a tab beside the stages, and the middle column is the chat's

Doug, after trying the chat: he asked to combine the source and the purpose note, and to put them
at the right. This replaces the entry above where it says the chat is a third tab.

- **Source is the first tab, with *Summary* and *Modelica***, because every stage's tab opens on a
  Summary (Doug). The Summary starts with the file's own words (the model's description string and
  each class's, read from Rumoca's parse), because most models have no purpose note; the project's
  section and the note follow, each saying where it comes from (`src/source_summary.rs`).
- **The cost, accepted: the source is no longer on screen with a stage.** So the Source tab names
  the lines a view lit and opens at them, a line number that leads into a view goes to that
  view's tab, and a stage keeps its place while the source is looked at. A split view is not
  built; it waits for Doug to miss it.
- **A file whose model Rumoca cannot infer opens on the Source tab**, where the model is chosen.
- An answer that comes while the chat's column is hidden is said in the status line.

## 2026-12-27 — A place on a plot can be pointed at, and it carries the equations behind it

Doug: *"point at a plot and then ask a question such as 'Why did this variable's value suddenly
increase?'"* (`ideas.md` #90.)

- **The facts are gathered when it is pointed at** (`src/curve_point.rs`), so a later run cannot
  change what the question was about. They name no cause; variables solved together are said to be.
- **They follow the equations back** through every variable that changed, up to 16. One equation is
  often a renaming (`rho_void = steam.reactivity.rho`), which explains nothing by itself.
- **What an equation reads comes from Rumoca's variable identities**
  (`collect_same_instant_reads`), because the incidence lists only unknowns and so leaves out
  states. The prepared system's rows gained `reads` and `written_at`, and the Events stage lists the
  definitions of discrete variables, which it only counted. No Rumoca crate changed.
- **The facts cover the time the mark covers on screen**: at a jump several samples share a pixel,
  and the one clicked can be just past the event.
- **A co-simulation gives its samples only.** Rumoca prepares that run itself, so the stage tabs'
  equations are not claimed to be its own.

- **2026-12-28: a pointed-at stretch of a plot carries the variables behind the curve all through
  the stretch, not only at its ends** (`curve_point.rs`, `side_by_side`). Doug's first real
  question, why `soviet.rho_void` rises so fast, was answered by values in the middle (`a_eq` far
  ahead of `a`), and Claude had to run `Night` again outside HRW to get them. Each variable also
  has its least and greatest value over every sample, since a long stretch lists only some. And a
  variable whose two ends are equal but which moved in between now counts as having varied, so
  the equations behind it are followed.

- **2026-12-28: a pointer finds a curve by its drawn line, not by its samples, and a Shift-drag
  takes the nearest curve however far** (`gpui/src/plots.rs`). Doug could not mark the peak of
  `soviet.rho_dollars`: on a steep line the samples each side of the pointer are too far away to
  count. The drag marks at the pointer's times and is never refused while a curve is shown; a right
  click still needs a curve within reach, since its menu names the sample.

- **2026-12-28: a recorded co-simulation without a scenario text is recorded again without the
  field** (`cosim::recording_json`). Doug saw *Write a walk for the co-simulation* offered beside
  the tank's own open walk. The walk is found by a hash of its kept run, and the field added on
  2026-12-27 was written as `null` when that older run was read back, which changed the hash. A
  test now finds every committed co-simulation walk from its kept run.

- **2026-12-28: File → Open Recent lists scenarios too** (`settings::Recent`). Doug found the
  tank's missing: opening a scenario never recorded it. It is listed as a scenario, not as the
  model it names, so choosing it brings the co-simulation back.

- **2026-12-28: the tank controller has a debug entry** (*Debug tank controller*, in both
  `launch.json` files, with a task that builds it unoptimised in `build/debug`). HRW and a
  controller run as two sessions in one VS Code window. `TANK_TIMEOUT_MS=0` keeps the controller
  waiting while the plant is stopped at a breakpoint; by default it gives up after 1 s, as before.
  Checked against the real plant by pausing each side for 2.5 s.

- **2026-12-28: a walk's arrows visit its opening page**, between the last stop and the first, in
  the window and on the report page. They went round the stops only, so *Before you start* could
  not be reached again without reopening the walk, and Doug reported it.

- **2026-12-28: HRW reads its list of verified readings from the repository, and no longer compiles
  it in** (`prerequisites.rs`). Doug found a newer edition of *Feedback Systems* and was surprised
  that correcting the link needed a rebuild. A link is content, so a correction now shows the next
  time a walk is opened. A walk may still cite only the list, and a missing or malformed list
  refuses the walk and says why. The PID reading is now the second edition's Chapter 11.

- **2026-12-28: Doug tries a change before the gate, one gate covers a batch, and a build in his
  learning loop is a defect** (`CLAUDE.md`, cost rules 6 to 8). Four small fixes that day had each
  waited for a full gate of 8 to 11 minutes before reaching his window. He accepted the cost: a
  fault the closest tests miss shows up later, at the gate. A change to the facts HRW shows about
  Rumoca is still gated first.
- **2026-12-28: a commit of walks or readings alone runs only their own checks** (the gate's
  CONTENT verdict, `gate_policy::is_content_only`). Correcting a link in the list of readings
  counted as code, because the file sits in `hrw/src/`.

- **2026-12-28: `hrw://src` links reach C++, and any line by what it reads** (`bridge::resolve_source`).
  Doug asked why the tank lesson's `while (true)` was not a link. A C++ function or type is found by
  name; a place with no name by `#line:` and its text, which must be on exactly one line. A line
  number was not offered, for the old reason: it goes wrong without a word when the code moves.

- **2026-12-28: a walk's breakpoint link works in C++ as in Rust** (`bridge::resolve_breakpoint`, and
  the report page's in the extension), so the tank lesson sets the controller's breakpoint by a click.

- **2026-12-29: one debug entry for every co-simulation's controller** (Doug's request): *Debug
  co-simulation controller* replaces *Debug tank controller*. `scripts/build-controller.sh` finds the
  co-simulation the focused file belongs to, builds it, and points a fixed link at it, because a launch
  entry can name the focused file's own folder but cannot look above it for the scenario.
- **2026-12-29: the Simulation tab warns when no controller can reach the scenario**, naming the
  sections it lacks (`cosim::missing_for_controller`, Rumoca's own `has_fb` test). A warning, not a
  refusal: a plant driven by the scenario's own inputs is a run Rumoca supports.
- **2026-12-29: a batch run is started and stopped as a co-simulation is** (Doug found the two
  inconsistent): *Start simulation* and *Stop* in the Simulation tab's row, and no ▶ beside the tab; F5
  starts either kind. Stop is real: Rumoca's `HostStopGuard` ends the integration at its next budget
  check.
- **2026-12-29: a batch run is drawn while it goes, and a stopped one is kept** (Doug: he stops a
  run because of something he saw early in it). Rumoca already held the rows and dropped them, and
  showed them to nobody before the end; now an installed observer is lent the trace so far
  (`MeStepObserver::observe_trace`) and a host's stop returns the run up to there, to a caller that is
  told so (`RunObservation::host_stop`). In HRW the run stays *going* until all of it is in, so
  reports and walks still wait for the whole run; a stopped run says so first wherever it is
  described (`RunEnd`), and a walk is never written about one. Past 20,000 solver steps a run going
  shows its curves without its steps, so the window stays free to press *Stop*. Found on the way: the
  steps' hover labels were made in time quadratic in the steps, 22 s for 100,000; now one pass.
- **2026-12-29: the plots can show only a run's last seconds, sliding along with it** (Doug asked;
  `plots/showing.rs`). In the model's seconds, not solver steps, whose sizes vary. The height fits
  what is in view, so it changes as the run goes; zooming or moving the plots pauses the sliding.
  Only the view changes: every sample is kept. The whole run stays the default, and the choice holds
  from one run to the next until HRW closes.
- **2026-12-29: the Simulation tab shows *Summary* and *Plots* before there is a run** (Doug found it
  unlike the other tabs, and its controls moved down when a run started). The controls stay beneath
  the sub-tabs, the same under both; a view with nothing yet says what it waits for.
- **2026-12-29: the gate hides its own package from the builds it starts** (`tools/gate.rs`). Doug
  found HRW compiling many crates again after a gate, with no code changed: `cargo run` sets
  `CARGO_MANIFEST_DIR`, `CARGO_PKG_*` and
  `OUT_DIR`, and `ring`'s build script reruns when they change.
- **2026-12-29: the chat is the window's left column and the walk the middle one** (Doug asked for
  the two to change places). Each keeps its own width and its own key; the View menu lists them in
  the same order.
- **2026-12-29: a finished reload says so in the status line, and says what changed** (Doug reloaded
  while watching the source and saw nothing happen: only the Log tab showed it). It compares the
  model's text, the scenario's, and what else the compile read.
- **2026-12-29: `examples/walk_video.rs` draws a co-simulation walk as a video** (Doug, to share):
  HRW's own window, off screen, joined by `ffmpeg`. Its gliding time axis is the video's alone. The
  videos themselves stay out of git.
- **2026-12-29: a co-simulation can be debugged one solver step at a time** (Doug asked, to learn
  the solver and to show plant and controller under one debugger): *Debug* on the Simulation tab,
  from a time he types. Each step is drawn, then the run stops inside Rumoca. Rumoca reported steps
  only when their pass ended, so it now also tells a host of each step as it is accepted, with the
  states there (`LoopHost::step_watcher`). Only the states are drawn at a step: the other variables
  have no value until the pass ends, and HRW does not compute one. With the breakpoint off the run
  goes at full speed, which is noticed by how soon the breakpoint's function returns.
- **2026-12-29: a co-simulation's last passes arrive while it waits, and the window says it is
  waiting** (Doug: his controller had finished, the count stood at about 400 of 600, and *Stop*
  stayed enabled). Passes were handed over only when another arrived; now a thread of their own
  does it (`cosim::hand_over`). The run is not ended for the reader: over UDP a finished controller
  and one paused at a breakpoint look the same.
- **2026-12-30: Rumoca and a controller can be debugged together without HRW** (Doug, after live
  debugging proved unstable; the cause is not known): the launch entry *Debug Rumoca co-simulation*,
  with its own build in `target/debug-cosim`. His first run of it had no problems, which points at
  HRW's window or live debugging rather than VS Code, and does not prove it.
- **2026-12-30: the tank controllers send their first command again only when Rumoca was not
  listening** (a refused datagram, seen because the socket is now connected). They used to send it
  every second until answered; with the plant held at a breakpoint in its first pass the copies
  queued, and the controller stayed about 21 passes behind for the whole run.
- **2026-12-30: live debugging is removed from HRW** (Doug, after stepping Rumoca and his controller
  without HRW: *"There were no distractions from HRW code which had been added solely to enable a
  feature which in hindsight seems suspect"*). Gone: *Debug* on five replays and on a co-simulation,
  the threads and channels behind them, the breakpoint handshake with VS Code, and the replay
  states that existed for it. **Why**: the call stack held HRW's code as well as Rumoca's, and HRW
  had to show a program that is stopped while being that program. It had been unstable for as long
  as it existed; the cause was never found. **Kept**: the replays, a walk's breakpoint links
  (`hrw://breakpoint/…`; only the anchors in HRW's own file went), *Show this being set*, and the
  VS Code extension as it was. Rumoca's hooks for it stay in `crates/` unused by HRW
  (`preparation_trace::set_live_listener`, `connections::trace::start_live`,
  `LoopHost::step_watcher`): whether to offer them upstream or remove them is Doug's call.
- **2026-12-30, from Doug's trial of that removal.** *Events* starts unchecked on the plots, in the
  window and the report. A step's words above Matching ▶ and BLT ▶ have the room the longest
  step needs, up to five lines, then they scroll. The two *Step through Instantiate* launch
  entries (2026-12-05) are gone with their program, build task, lldb script and staleness test:
  a walk's breakpoint links do their job in the real compile.
- **2026-12-30: controller development leads what Doug learns, beside a front-to-back foundational
  study** (his words and what follows from them: `docs/working-with-doug.md`, *Two modes of
  learning*). It ends "Parse only, before any other stage" (2026-12-24).
- **2026-12-30: a comprehensive tech-debt sweep** (Doug), over the diff since 2026-12-27, with three
  read-only reviewers. Its defects are in `docs/tech-debt.md`'s ledger. The choices: a location's
  file is found by its source id among the names the compile recorded, and an excerpt is refused
  rather than guessed (`bridge::SourceFiles`); DefIds are labelled at every stage, since they are
  derived from the declaration and agreed at all 1,530 places compared in the committed traces;
  Rumoca reports accepted steps only when something is integrated, and a live session leaves out
  the RK-like integrator's as a batch run does; a long co-simulation's drawings are spaced by what
  the last one cost, never dropped; edits to `hrw/tests/` and `hrw/test-models/` take the full
  gate, which alone runs them.
- **2026-12-30: a map of the stack, and a record kept by its IDs** (Doug; charter v1.37). One data
  file, `docs/stack-map.json`, from which `gen_stack_map` writes the document and the grid. What HRW
  does for a cell is derived from the targets it names (`stack_map::Support`), never typed as a
  color, and a test checks that each target exists and still says the words it was chosen for. A
  value merely present in a stage's tree does not count as showing an idea, the map's own sources do
  not count as pointing to one, and a link counts as shown only if every idea on it is.
  `docs/learned.md` lists what Doug has demonstrated and starts empty. `docs/calculus-in-hrw.md` is
  folded into the map's mathematics layer and gone.
- **2026-12-30: this public repository records Doug's goals and what he knows, and nothing about
  what he does not** (Doug). Documents were reworded to match; git history is left as it is.
- **2026-12-30: the map's green is Doug's to give** (charter v1.38). Claude had marked 48 of 74 ideas
  as shown, often because code that uses the idea existed. Now `support` is only a proposal, drawn
  gray, and a cell's color follows from its review (`stack_map::Review`): the three-part test, agreed with Doug
  a layer at a time and printed as a table in the document. C++ and Linux came first: none of 17 is green. The
  destinations are in the charter; the map does not yet say which ideas each one needs.
- **2026-12-30: lateness is HRW's to measure, not Rumoca's** (Doug: *"we should not pollute Rumoca
  with a lateness concern which it doesn't care about"*). `src/plant_clock.rs` reads HRW's clock as
  each pass of a co-simulation is observed, and a realtime run shows how far the plant is behind it,
  with the passes that got no command, for `linux.timers`, `linux.scheduling` and `rumoca.pacing`.
  A count of commands does not show lateness: a command that misses its pass is taken up by the
  next, so every pass can have one and each be old. The tank controller gained `TANK_SLOW_MS`, and
  starts its timer at the first Sensor.
- **2026-12-30: the walk chooser lists drafts never published**, marked as drafts (Doug), so a new
  walk is read in HRW before it is published. An export leaves them out unless one is open.
- **2026-12-31: the tank controllers' loop is explained by timelines, not by diagrams in comments**
  (Doug tried the comments and had them reverted). `examples/cosim/timelines.html` draws one
  recorded run per situation; `record_timelines.py` records both programs with `strace`, because
  HRW's own recording has the plant's passes but cannot see the controller waiting.
  **A link names a moment by what happens** (`timelines.html#frozen/first-missed-deadline`), so
  links survive a new recording, and `doc_citations` fails on one that does not.
  Every scenario has such moments. **A walk opens the page with `hrw://page/…#scenario/moment`**, and
  the walk's own check refuses a moment that the page lacks: the walk leads, the page is explored.
- **2026-12-31: a block of the timelines opens in place, and is a page of its own underneath** (Doug
  asked for the stacks behind the blocks). `deadline_wait.html` is the first: what the kernel does
  while the controller waits. Each block has its own recording and says which tool made it, because
  `strace`, kernel tracing and Rumoca's own recording slow a program differently: **two runs are
  never shown as one**. What the pages share is in `code_page.js` and `code_page.css`; each draws its
  own picture. `record_wakeup.py` needs sudo for `perf` alone, and the raw recording is ignored by
  git, since it names every program on the machine.
- **2026-12-31: a lesson that compares runs has a page of its own, `lateness.html`** (Doug's walk
  *Late, and it doesn't matter*). A walk keeps one run and HRW plots only that one, so runs laid
  over each other are drawn on a page the walk opens, one step per picture. `record_lateness.py`
  computes every number in its sentences, and stops if the runs no longer bear the story out. The
  delay is a setting of the tank's controller, `TANK_DELAY_PASSES` (`delay_line.hpp`), and not
  `TANK_SLOW_MS`, which is a different effect.
- **2026-12-31: views, code pages, lessons, and where a plant lives** (Doug; charter v1.40, Decisions
  27 and 28 and Section 5).
  - **The ▶ views and the code pages are both kept**: a view replays the mathematics and has no code; a
    code page shows how the program does it. Code pages are chosen scenarios kept in git, or *my run*,
    made on demand; only the first kind exists. The tank's timelines page stays as it is.
  - **The controller and simulation stacks get code pages first.** The compiler's wait; their design
    is `docs/ideas.md` #108.
  - **A plant or controller that explains an idea lives in HRW, beside its walk.** One that investigates
    a failure, or that Doug writes from a blank file, lives in HCSF. Since v1.35 every new
    one had gone there, except those that demonstrate or test a feature of HRW, which still stay here.
  - **Lessons are walks, fewer and deeper.** The first was asked for as fifteen minutes, and Doug judged
    it worth a day, so a lesson has no set length and the next waits for the last to be finished.
  - **The map stays as it is**, unless a lesson shows that it needs a change. Its reviews, a layer at a
    time, wait; lessons decide what is built.
  - **The pages a walk opens belong in VS Code, not the browser** (charter Decision 20 as it stands), so
    that text selected on one can go with a question in the chat, as a report's can. Built the
    same evening: the next entry.
- **2026-12-31: pages of recorded runs open in VS Code tabs, with the report's tray** (Doug, so he can
  select text and ask in the chat). HRW asks the bridge extension through the file an export uses, and
  says so if VS Code does not answer. The tray has one source for both, `src/gather.js`. An item
  from a page names the page, tab and moment, and a button beside each moment sends its sentence and
  recorded values. In a browser the pages still work, without the tray. After a reload VS Code wakes a
  tab only when it is looked at, so opening a page first closes its sleeping tab (`sleepingTabs`).
- **2026-12-31: a question is asked where Doug is looking, not where its topic belongs.** The split had
  been by topic, system questions in HRW's chat and the rest in VS Code's. The pages of recorded runs
  are about the system and open in VS Code, so the split no longer fitted. It is one conversation
  either way.
- **2026-12-31: a walk's text says where each part of it happens** (Doug, on seeing a lesson about Linux
  and a controller stand wholly under *In Rumoca*). Five headings, written in the text as `## In Linux`
  and checked (`walk_sections.rs`): plant, controller, loop, Linux, Rumoca. Doug asked for *plant* in
  place of *system*: the plant is simulated, the system is real, and validation compares the two, so
  *In the system* stays what it was, a story with its source cited. A walk with no headings is drawn
  as before; one with them shows only those it uses, which narrows the 2026-12-23 rule that every
  stop shows both.
- **2026-12-31: a picture of its own shows the plant waiting, and the first says what `strace` changed**
  (Doug asked why the plant's bar was solid in lockstep, and suggested `TANK_SLOW_MS`). The page had said
  that each Command was there before the plant looked. That was the recording's doing: without `strace` the
  plant sleeps in most receives, for a few µs (`record_timelines.py --untraced` measures it from inside
  the plant). Where speed alone decides who waits, a traced run may show the wrong one waiting.
  Rumoca's status line is now a piece of the plant's bar, and no longer called a step of the tank.
- **2027-01-01: a walk may have a short film to watch first** (Doug asked for one before *Late, and it
  doesn't matter*, and was very pleased with it). `examples/cosim/lateness_film.html` plays by itself,
  holds at each sentence, and is drawn from the walk's recorded runs; `lateness_film.py` fills it, and
  stops if the runs no longer bear the sentences out. The walk's opening page links to it, so a walk's
  question now takes the same links as its stops, in the window and in an exported report. One film,
  and no general film maker.
- **2027-01-01: plant simulation and control first, for about two months, on the tank; then compilation**
  (Doug). The tank-level scenarios are where films, walks and code pages are worked out, and the ones
  that exist are to be improved, not only added to. Compilation follows, and its goal is a film of
  Pantelides' algorithm that someone with only basic calculus can understand.
- **2027-01-01: the walk column has contents, not a drop-down** (Doug: with many more walks and films to
  come, the list would be hard to understand; titles alone do not say which walk is out of date).
  `contents.json` beside a model's walks groups them by subject, in a suggested order; an entry is one
  idea, with its question, film, walk and pages. Nothing records what has been read. A walk the file
  does not name is still listed, last, and a test holds the committed files to naming everything. A
  model without the file lists its walks as before. The exported report keeps its own list.
- **2027-01-01: a film, its walk and its pages use one set of words** (Doug). On the tank they are the
  film's: *order*, *reading*, *the level we want*, *deadline*. The code's own word is given once.
- **2027-01-01: a metaphor is a claim, and it shows its mapping** (Doug). Films, walks, code pages and
  views may explain with one. Neither a metaphor nor showing the real thing is the default; when both
  look promising, Doug chooses. The rules are in `docs/metaphors.md`, a file of its own because the four
  had no rules file in common. Settled with it: a walk written by a button uses only a metaphor Doug has
  already chosen, a metaphor never stands unlabelled under *In Rumoca*, and it may explain a walk's own
  central idea even where books cover it. The compare-with-Rust rule (2026-12-24) now covers programming
  constructs only.
- **2027-01-01: the walk column is now *Explanations*** (Doug), in View and in the documents: it holds
  films and pages as well as walks. A walk is still called a walk. Older entries and the code's own
  names (`show_walk`, `toggle_walk_column`) keep the old word, so saved settings still work.
- **2027-01-01: the film, the tank's walks and the code pages are about `tank-level` only** (Doug).
  `tank-level-2` is his own copy, modified to learn from, and is left for later. The timelines page no
  longer compares the two, and the test no longer checks its quotations against the copy. The copy and the
  walk of its own run stay as they are.
- **2027-01-01: what many plants share is a topic, explained once** (Doug). Contents held only a plant's own
  material, and how the two programs talk and wait belongs to every co-simulation. A topic has contents
  of its own (`walks/topics/`), listed with or without a model open; a plant names the topics it builds
  on, and links to them instead of explaining again. The first is *How the plant and the controller talk
  and wait*; the timelines page and the wake-up page moved into it. Index reduction can be one later.
  A topic's walk is a walk of one plant's run, kept with that plant's walks; the topic names it and the
  scenario it is about, and opening it opens that scenario first (`contents::Example`).
- **2027-01-01: its film is a metaphor, letters between two houses** (Doug chose it over showing the
  programs directly). Where a person sleeps says what the program waits for. Every event is from the
  timelines page's recorded runs. The two films share one player, `examples/cosim/film.js`.
- **2027-01-01: the topic takes one idea at a time, each with a walk and a page of both programs' code**
  (Doug). The first is *A message crosses*: `examples/cosim/crossing.html`, from one run recorded by
  `record_crossing.py`, with `ss` reading the queues. Only the code that runs at the moment shown is open,
  so a call and the function it reaches are seen together. A walk now has a heading for a metaphor,
  `## In the metaphor`. Explanations include Linux commands that show the mechanism (Doug).
- **2027-01-01: every stop says how its plot belongs to its words** (Doug, on *A message crosses*, whose plots
  were only loosely related). Where nothing plotted can show the point, the stop says so. Linux tools are
  introduced by why they are needed, not only by how to run them.
- **2027-01-01: the topic's other two ideas are waiting in lockstep and waiting in realtime** (Doug). Their
  pages, `lockstep_wait.html` and `realtime_wait.html`, are each one run recorded by `record_waits.py`. The
  three side-by-side pages share their drawing (`side_by_side.js`, `.css`) and the recorders what they read
  (`side_by_side.py`). In the lockstep walk's own run the controller was stopped for three seconds on
  purpose, to show that a plot against the tank's time can't show a wait.
- **2027-01-01: the earlier walks and pages follow the rules made with the topic** (Doug). *Late, and it
  doesn't matter*, *The plant does not wait* and the walk of the solver now say how each plot belongs to
  the words, show Linux commands where one shows the mechanism, and use the letters only for talking and
  waiting. The film about lateness keeps its direct drawing, and the one-time lockstep lesson its words.
  HRW's plot and Summary say *order*. **The solver's walk alone says *command***, because its plots have a
  BDF order. `prepare_walk` can make a walk's job folder again from the run the walk keeps.
- **2027-01-01: faults are caused on purpose, by a relay between the two programs** (Doug). `examples/cosim/relay`
  takes each one's place for the other and loses or holds back the messages its command line names, by
  direction and number, so that a fault can be repeated. It knows nothing about tanks, and neither program is
  changed. Every walk and page says that the fault was injected, and by what. How much the relay itself adds
  was measured and is on the page. Each scenario asks what each program did and whether that was good for the
  plant; a program that responds badly is shown as it is. The first is one lost order, *An order is lost*
  (`lost_order.html`, `record_relay.py`), in the topic about talking and waiting. Its metaphor is a third house,
  not a postman: ordinary messages have nobody in between except Linux. The walk also shows how to look for a
  lost message with Linux's own tools. Its run was repeated until the lost order was one that came in time.
- **2027-01-01: the other faults are three walks, each with a page** (Doug): *A message comes late* (with two orders
  that change places), *A message comes twice*, and *A reading goes missing, or comes out of turn*. The relay got
  `--twice` and `--swap`. Each fault was first run in both pacings, for orders and for readings, and the walks
  show those that taught something; `record_faults.py` records them. In realtime a run is of one of two
  kinds, by whether an order comes just before the plant's look or just after it. These walks use the commoner
  kind, the second, and say so. **Two findings, shown as they are and not repaired:** the controller answers
  a reading that it has just called out of turn, and after an old one its
  integral counts again a time that it had already dealt with; and it takes one reading in each cycle, so one copy in lockstep leaves it a pass behind for good.
  A program that starts late or quits needs no relay, and the timelines page and *Waiting in lockstep* have both.
