# Parse — narrative template

**Purpose:** a draft template for a model-specific account of the Parse stage, from which a
narrative would be generated for the open model and drawn in Parse's Summary sub-view.
**Status:** live plan — iterated with Doug (2026-12-24). **Version 1 is built**: `src/parse_view.rs`
(facts, table, narrative), drawn by the report and by the window.
**Read when:** working on stage narratives or stage walks.

## Where it goes (Doug, 2026-12-24)

**In the Summary sub-view, not a new one:** a table of statistics first, then the narrative.
**The richer the facts, the greater the value**, so the table should hold every fact Rumoca can
give about this stage, and where Rumoca cannot give one yet, the answer is to instrument it.

### Version 1, as built (2026-12-24)

- **Facts**: the worker reads them from Rumoca's session as Parse runs
  (`WorkerState::parse_facts`, `update_and_observe` in `src/worker.rs`) and sends them with the
  compile. Each file's tree is the session's own; whether a file was parsed on this compile is
  read from `Session::revision()`, which `update_document` advances only when it parses.
- **Table**: one row per file of the compile unit, the opened file first. Columns: parsed on this
  compile (or kept from an earlier one), `update_document` time, lines, bytes, expanded, errors,
  classes, components, equations, initial equations, algorithm sections, extends, imports,
  distinct type names. A file's name opens it in VS Code.
- **Narrative**: the template below, filled from the facts. Its code links are found by the
  text their line starts with (`parse_view::CODE`), and `every_code_link_resolves` fails by name
  when a rebase moves one away.
- **Report**: links open in an editor tab beside the report (the extension's `open-file`
  message). **Window**: the Summary is a note drawn from `ParseView::markdown`, and a link opens
  through `hrw::links::open_in_vscode`.
- **Replaced**: Parse's old Summary lines (`stage_summaries::parse`), which only a compile with
  no facts still shows.

### Not in version 1

| Statistic | Source | What it needs |
|---|---|---|
| top-level classes of every file | the Parse tree | dropped from the table for width; the narrative names the opened file's, and every file's tree is in Parse's *Compile unit* view (2026-12-24) |
| expressions, AST nodes, deepest nesting | the Parse tree | computable |
| comments, annotations | the Parse tree | to check |
| tokens | the lexer | counted nowhere yet; every token is in the parser's trace (`rumoca_phase_parse::parse_trace`, 2026-12-24), which the token and derivation diagrams draw |
| time of the parse alone, without expansion and bookkeeping | inside `update_document` | instrumenting Rumoca |
| which library classes the model uses | Resolve's bindings | Resolve's data |

## How to read this

- **The narrative is an account of what happened, so it is in the past tense** (Doug,
  2026-12-24); the template below predates that and is in the present.
- Plain text is the same for every model.
- `{slot}` is filled from the open model's compile. Every slot names where its fact comes from
  in the table below, because the narrative is only as true as its slots.
- A `[if …]` paragraph appears only when its condition holds for this model.
- The code pointers are part of the fixed text, so they go stale on a rebase, the way the deleted
  `docs/compiler-phases/` did. A test should check that each one still resolves
  (`bridge::phase_source` is the model to follow).

---

## The template

**1. Before you open anything.** When HRW starts, Rumoca parses the libraries HRW loads
(`{libraries}`, `{library_documents}` files), usually from its on-disk cache, and keeps them in
the session. So `{library_names}` is already parsed before any model is opened
(`hrw/src/worker.rs`, `load_libraries`).
[if `{uses_libraries}` is empty] `{model}` uses none of them; they are parsed anyway.

**2. File → Open.** HRW, not Rumoca, reads `{file}` into a string. It also reads the other files
of its *compile unit*, Rumoca's rule for what is compiled together: `{compile_unit}`. `rumoca
compile` loads the same set (`register_specimen`, `collect_compile_unit_source_files`). So Parse
covers `{compile_unit_count}` files, not one.
[if the model is inside a loaded library] `{model}` is a library model: its file was parsed with
the library at step 1, so nothing is parsed now and this stage only reads that tree.

**3. Rumoca's Parse, once per file.** HRW hands each file's text to `Session::update_document(uri,
text)` (`crates/rumoca-compile/src/session/session_impl.rs`). Inside, two things happen:

- **Expansion.** Rumoca rewrites its extension constructs into standard Modelica text first
  (`expanded_document_source`, `crates/rumoca-compile/src/parse.rs`).
  [if `{expanded_files}` is empty] `{model}` uses none, so its text passes through unchanged.
  [else] `{expanded_files}` were rewritten; the Tree sub-view shows the tree of the rewritten
  text, which is the program Rumoca compiles.
- **The parser.** The grammar is written in `crates/rumoca-phase-parse/src/modelica.par`; a tool
  called parol generates an LL(k) parser from it, in C++ terms a generated recursive-descent
  parser. It produces one `StoredDefinition` per file: `{file}` holds `{top_classes}`.
  Parse never fails outright: on a syntax error it keeps the errors and a best-effort tree.
  [if `{parse_errors}` is not empty] Here it found `{parse_errors}`.

**4. What Parse does not do.** It does not look up names. `{model}` declares
`{example_declaration}`; after Parse, `{example_type}` is only a name in a tree, and nothing has
found the class it names. That is Resolve's job.

So Parse turns each file's text into a tree, file by file, and nothing more.

---

## Where each slot comes from

| Slot | Source | In version 1? |
|---|---|---|
| `{model}`, `{file}` | the compile's specimen | yes |
| `{libraries}`, `{library_documents}` | `load_libraries`' roots and return value | yes |
| `{uses_libraries}` | which library classes Resolve bound | no: needs Resolve's data, and the paragraph is left out |
| `{compile_unit}`, `{compile_unit_count}` | the files `register_specimen` handed to the session | yes |
| which files were kept, not parsed | `Session::revision()` around each `update_document` | yes (a sentence the template did not have) |
| `{expanded_files}` | the text the session stored against the text it was given | yes |
| `{top_classes}` | the Parse tree, `classes` | yes |
| `{parse_errors}` | the session's document (`parse_errors`, `parsed`) | yes |
| `{example_declaration}`, `{example_type}` | the first component of the opened file's first class | yes |

---

## Filled in for Night (the chat answer of 2026-12-24 this template came from)

**1. Before you open anything.** When HRW starts, it parses the whole Modelica Standard Library,
usually from Rumoca's on-disk cache. So the MSL is already parsed before you open a model,
even though Night doesn't use it.

**2. File → Open.** HRW reads `Night.mo` into a string. It also reads the other `.mo` files in
the same folder: Rbmk.mo, Day.mo, Push.mo and the rest. So Parse covers several files, not one
root file.

**3. Rumoca's Parse, once per file.** HRW hands each file's text to
`Session::update_document(uri, text)`. Expansion: Night uses no extension constructs, so its
text passes through unchanged. The parser produces a `StoredDefinition` for each file, which is
the tree in the Tree sub-view.

**4. What Parse does not do.** Night declares `RbmkNightCore soviet(scram = 1);`. After Parse,
`RbmkNightCore` is only a name in a tree; finding the class it names is Resolve's job.
