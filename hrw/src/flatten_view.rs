//! **Flatten, made readable**: the model as written beside the equations Flatten made
//! of it, with each `connect` linked to the equations of its connection set.
//!
//! A report's Flatten stage was a JSON tree of `Binary` / `VarRef` nodes, and a guide
//! chapter about Flatten could show nothing else (Doug, 2026-12-03: *"that compilation
//! report is mostly just lists of unexpanded nodes"*). This computes what a reader
//! needs instead; [`FLATTEN_VIEW_JS`] draws it in the report's Flatten stage, and the
//! guide's Flatten chapter opens that report rather than drawing a copy (Doug,
//! 2026-12-03).
//!
//! # Where each part comes from
//!
//! - **Equation text**: each Flatten residual deserialized back into Rumoca's own
//!   `rumoca_core::Expression` and printed by [`crate::expr_format::format_expr`], the
//!   printer HRW's other views use. Written `0 = …` because Flatten stores residuals.
//! - **Grouping**: each equation's `EquationOrigin`, as Rumoca recorded it.
//! - **Connection sets**: Rumoca's own record of connection expansion
//!   (`rumoca_phase_flatten::connections::trace`, captured during the compile), not a
//!   reconstruction: each set's kind, the scope its `connect`s were declared at, and
//!   its variables. An equation belongs to the set containing its variables.
//! - **`connect` lines**: the Resolve stage's root `Connect` equations, with their
//!   source lines. A `connect(a, b)` belongs to the root-scope sets with a variable
//!   under `a` or `b`, on whole path segments (`src.p.v` is under `src.p`).
//!
//! # What is not linked, and why
//!
//! **Flatten makes equations per connection SET, not per `connect`**, and keeps no
//! record of which statement produced which equation: the spans on connection
//! equations point at the connector member's declaration in the library (checked
//! 2026-12-03 on Drivetrain), not at the `connect`. So a `connect` line links to its
//! set's equations, which is the true relation. A set formed by `connect`s inside a
//! library component has no line in the model's source; its rows say which
//! component's scope it came from. A `connect` written with subscripts or inside a
//! `for` is not linked yet.

use serde_json::{Value, json};

use rumoca_phase_flatten::connections::trace::{ConnectionFrame, ConnectionStep};

/// One equation Flatten produced, readable.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatEquation {
    /// Its position in the flat model's equation list (`equations[index]`).
    pub index: usize,
    /// `0 = …`, or a note that it could not be printed.
    pub text: String,
    /// Its colouring (`source_tokens::colour_printed`): the lexer's, with each
    /// variable reference the printer wrote coloured by its kind in the flat model's
    /// variables table, as parameter, constant or variable.
    pub colours: Vec<crate::source_tokens::ColourSpan>,
    /// `component`, `connection`, `flow_sum`, `unconnected_flow`, `binding`, or `other`.
    pub origin: &'static str,
    /// What the origin names: the component, the joined pair, the flow sum, or the variable.
    pub detail: String,
    /// The connection set it came from, if any (an index into [`FlattenView::sets`]).
    pub set: Option<usize>,
}

/// One connection set, as Rumoca's connection expansion recorded it.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionSet {
    pub kind: String,
    /// Where its `connect`s were declared: empty for the model itself, else a component path.
    pub scope: String,
    pub variables: Vec<String>,
}

/// One `connect` statement in the model's own source.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectStatement {
    /// 1-based source line.
    pub line: u32,
    pub a: String,
    pub b: String,
    /// The sets it belongs to: one per member kind (the potential set, the flow set).
    pub sets: Vec<usize>,
}

/// Everything the side-by-side view draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlattenView {
    pub equations: Vec<FlatEquation>,
    pub sets: Vec<ConnectionSet>,
    pub connects: Vec<ConnectStatement>,
    /// The model's source, by line, when it is a file.
    pub source: Option<Vec<String>>,
    /// The source's colouring, line by line (`crate::source_tokens::colour_lines`):
    /// the same Rumoca-over-lexer colouring HRW's source pane paints.
    pub source_colours: Option<Vec<Vec<crate::source_tokens::ColourSpan>>>,
    /// The instance tree Flatten was given (`crate::instance_tree`), when the caller
    /// has Instantiate's value; drawn as the left column's other tab.
    pub tree: Option<crate::instance_tree::TreeNode>,
}

/// The equation groups, in the order both drawings list them: each origin
/// [`FlatEquation::origin`] can take, and its heading.
pub const GROUPS: &[(&str, &str)] = &[
    ("component", "Equations the components bring"),
    ("connection", "Potential equalities, from connection sets"),
    ("flow_sum", "Flow sums, from connection sets"),
    ("unconnected_flow", "Unconnected flows, set to zero"),
    ("binding", "Bindings"),
    ("other", "Other"),
];

/// The left column's tab headings.
pub const SOURCE_TITLE: &str = "The model as written";
pub const TREE_TITLE: &str = "The tree Flatten is given";

/// Under the equations, when there is source to click.
pub const CONNECT_HINT: &str = "Click a connect line to see the equations of its connection set.";

/// Above the tree. **Says what a count counts**, or the root's 65 would read as
/// Flatten's 94 (`docs/visualizing-rumoca.md`).
pub const TREE_HINT: &str = "Instantiate\u{2019}s instances, nested by its owner links. \
     Click a count of flat equations to light the equations Flatten made from that part \
     of the tree. The counts are of equations from equation sections; the equations \
     connection sets make are grouped by set on the right, and are not counted here.";

/// An equation row's note: the component it came from, or the component whose own
/// `connect`s formed its set. Empty when the group heading already says it all.
pub fn equation_note(view: &FlattenView, e: &FlatEquation) -> String {
    if e.origin == "component" {
        return e.detail.clone();
    }
    match e.set.and_then(|s| view.sets.get(s)) {
        Some(set) if !set.scope.is_empty() => format!("connect inside {}", set.scope),
        _ => String::new(),
    }
}

/// What a click lights: equations by index and source lines by number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lit {
    pub equations: Vec<usize>,
    pub lines: Vec<u32>,
}

impl FlattenView {
    /// The right column's heading.
    pub fn title(&self) -> String {
        format!("What Flatten makes: {} equations", self.equations.len())
    }

    /// **What clicking a `connect` line, or an equation of a set, lights**: every
    /// equation of the given sets, and every `connect` line belonging to the first of
    /// them. The relation is Rust's ([`build`] linked each to its sets); the report's
    /// script applies the same rule through the links it was given.
    pub fn lit_by_sets(&self, sets: &[usize]) -> Lit {
        Lit {
            equations: self
                .equations
                .iter()
                .filter(|e| e.set.is_some_and(|s| sets.contains(&s)))
                .map(|e| e.index)
                .collect(),
            lines: sets
                .first()
                .map(|first| {
                    self.connects
                        .iter()
                        .filter(|c| c.sets.contains(first))
                        .map(|c| c.line)
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// Build the view from the Flatten and Resolve stages' values, the captured connection
/// frames, and the model's source text.
pub fn build(
    flatten: &Value,
    frames: &[ConnectionFrame],
    resolve: Option<&Value>,
    source_text: Option<&str>,
) -> FlattenView {
    let sets: Vec<ConnectionSet> = frames
        .iter()
        .filter_map(|frame| match &frame.step {
            ConnectionStep::SetFormed {
                kind,
                scope,
                variables,
            } => Some(ConnectionSet {
                kind: (*kind).to_owned(),
                scope: scope.clone(),
                variables: variables.clone(),
            }),
            _ => None,
        })
        .collect();
    let set_of = |var: &str| {
        sets.iter()
            .position(|s| s.variables.iter().any(|v| v == var))
    };

    let equations = flatten["equations"]
        .as_array()
        .map(|eqs| {
            eqs.iter()
                .enumerate()
                .map(|(index, e)| {
                    let (origin, detail, anchor) = describe_origin(&e["origin"], &e["residual"]);
                    let (text, colours) = equation_text(&e["residual"], &flatten["variables"]);
                    FlatEquation {
                        index,
                        text,
                        colours,
                        origin,
                        detail,
                        set: anchor.as_deref().and_then(set_of),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let connects = resolve.map(|r| root_connects(r, &sets)).unwrap_or_default();

    FlattenView {
        equations,
        sets,
        connects,
        source: source_text.map(|t| t.lines().map(str::to_owned).collect()),
        source_colours: source_text.map(crate::source_tokens::colour_lines),
        tree: None,
    }
}

/// `0 = <residual>`, printed by HRW's expression printer from Rumoca's own type, and
/// its colouring. Each name the printer wrote from a variable reference takes the
/// kind its entry in `variables` (the flat model's table) records; a name with no
/// entry there (`time`, an array element) keeps the lexer's colour.
fn equation_text(
    residual: &Value,
    variables: &Value,
) -> (String, Vec<crate::source_tokens::ColourSpan>) {
    match serde_json::from_value::<rumoca_core::Expression>(residual.clone()) {
        Ok(expr) => {
            const LEAD: &str = "0 = ";
            let (body, refs) = crate::expr_format::format_expr_with_refs(&expr);
            let text = format!("{LEAD}{body}");
            let names: Vec<(usize, usize, crate::source_tokens::SemanticKind)> = refs
                .iter()
                .filter_map(|r| {
                    let kind = variable_kind(variables.get(&r.name)?);
                    Some((LEAD.len() + r.start, LEAD.len() + r.end, kind))
                })
                .collect();
            let colours = crate::source_tokens::colour_printed(&text, &names);
            (text, colours)
        }
        Err(e) => (
            format!("(this equation could not be printed: {e})"),
            Vec::new(),
        ),
    }
}

/// A flat variable's kind for colouring, from its `variability` as Rumoca serializes
/// it: `"Empty"`, or an object keyed `Parameter`, `Constant` or `Discrete`.
fn variable_kind(variable: &Value) -> crate::source_tokens::SemanticKind {
    use crate::source_tokens::SemanticKind;
    let variability = &variable["variability"];
    if variability.get("Parameter").is_some() {
        SemanticKind::Parameter
    } else if variability.get("Constant").is_some() {
        SemanticKind::Constant
    } else {
        SemanticKind::Variable
    }
}

/// The origin's kind, what it names, and one variable that places the equation in a
/// connection set (for connection equations and flow sums).
fn describe_origin(origin: &Value, residual: &Value) -> (&'static str, String, Option<String>) {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    if let Some(o) = origin.get("ComponentEquation") {
        return ("component", text(&o["component"]), None);
    }
    if let Some(o) = origin.get("Connection") {
        let lhs = text(&o["lhs"]);
        return (
            "connection",
            format!("{lhs} = {}", text(&o["rhs"])),
            Some(lhs),
        );
    }
    if let Some(o) = origin.get("FlowSum") {
        return ("flow_sum", text(&o["description"]), first_var_ref(residual));
    }
    if let Some(o) = origin.get("UnconnectedFlow") {
        return ("unconnected_flow", text(&o["variable"]), None);
    }
    if let Some(o) = origin.get("Binding") {
        return ("binding", text(&o["variable"]), None);
    }
    let name = origin
        .as_object()
        .and_then(|m| m.keys().next().cloned())
        .unwrap_or_else(|| origin.to_string());
    ("other", name, None)
}

/// The first variable a residual reads, in tree order.
fn first_var_ref(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            if let Some(name) = map.get("VarRef").and_then(|r| r["name"]["name"].as_str()) {
                return Some(name.to_owned());
            }
            map.values().find_map(first_var_ref)
        }
        Value::Array(items) => items.iter().find_map(first_var_ref),
        _ => None,
    }
}

/// The model's own `connect` statements (Resolve's root equations) and the root-scope
/// sets each belongs to.
fn root_connects(resolve: &Value, sets: &[ConnectionSet]) -> Vec<ConnectStatement> {
    let Some(equations) = resolve["equations"].as_array() else {
        return Vec::new();
    };
    equations
        .iter()
        .filter_map(|e| {
            let c = e.get("Connect")?;
            let (a, line) = connector_path(&c["lhs"])?;
            let (b, _) = connector_path(&c["rhs"])?;
            let under = |v: &str, p: &str| {
                v.len() > p.len() && v.starts_with(p) && v.as_bytes()[p.len()] == b'.'
            };
            let mut in_sets: Vec<usize> = sets
                .iter()
                .enumerate()
                .filter(|(_, s)| s.scope.is_empty())
                .filter(|(_, s)| s.variables.iter().any(|v| under(v, &a) || under(v, &b)))
                .map(|(i, _)| i)
                .collect();
            in_sets.dedup();
            Some(ConnectStatement {
                line,
                a,
                b,
                sets: in_sets,
            })
        })
        .collect()
}

/// A `connect` argument's path (`src.p`) and its 1-based line, or `None` when it has
/// subscripts, which are not linked yet.
fn connector_path(reference: &Value) -> Option<(String, u32)> {
    let parts = reference["parts"].as_array()?;
    let mut names = Vec::new();
    let mut line = None;
    for part in parts {
        if !(part["subs"].is_null() || part["subs"].as_array().is_some_and(Vec::is_empty)) {
            return None;
        }
        let ident = &part["ident"];
        names.push(ident["text"].as_str()?.to_owned());
        line = line.or_else(|| ident["location"]["start_line"].as_u64());
    }
    Some((names.join("."), u32::try_from(line?).ok()?))
}

impl FlattenView {
    /// The view as the page's data.
    pub fn to_json(&self) -> Value {
        json!({
            "title": self.title(),
            "groups": GROUPS,
            "hints": {
                "connect": CONNECT_HINT,
                "tree": TREE_HINT,
                "source_title": SOURCE_TITLE,
                "tree_title": TREE_TITLE,
            },
            "equations": self.equations.iter().map(|e| json!({
                "index": e.index, "text": e.text, "origin": e.origin,
                "colours": crate::source_tokens::colours_json(std::slice::from_ref(&e.colours))[0],
                "detail": e.detail, "set": e.set, "note": equation_note(self, e),
            })).collect::<Vec<_>>(),
            "sets": self.sets.iter().map(|s| json!({
                "kind": s.kind, "scope": s.scope, "variables": s.variables,
            })).collect::<Vec<_>>(),
            "connects": self.connects.iter().map(|c| json!({
                "line": c.line, "a": c.a, "b": c.b, "sets": c.sets,
            })).collect::<Vec<_>>(),
            "source": self.source,
            "source_colours": self.source_colours.as_deref().map(crate::source_tokens::colours_json),
            "tree": self.tree.as_ref().map(crate::instance_tree::TreeNode::to_json),
        })
    }
}

/// Styles for the side-by-side view, in the report's Flatten stage.
pub const FLATTEN_VIEW_CSS: &str = r#"
.flatten-view { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 0.75rem; margin: 0.5rem 0 1rem; }
.flatten-view.no-source { grid-template-columns: minmax(0, 1fr); }
.flatten-view .fv-col { border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px; max-height: 70vh; overflow: auto; }
.flatten-view .fv-title { position: sticky; top: 0; z-index: 1; padding: 0.35rem 0.6rem; font-weight: 600;
  background: var(--vscode-editorWidget-background, Canvas); border-bottom: 1px solid var(--vscode-panel-border, #8884); }
.flatten-view .fv-src { font: 12.5px/1.5 var(--vscode-editor-font-family, ui-monospace, monospace); white-space: pre; }
.flatten-view .fv-line { padding: 0 0.6rem 0 0; }
.flatten-view .fv-line .no { display: inline-block; width: 2.6rem; text-align: right; margin-right: 0.6rem; opacity: 0.5; }
.flatten-view .fv-group { padding: 0.3rem 0.6rem 0.1rem; font-weight: 600; font-size: 0.9em; opacity: 0.85; }
.flatten-view .fv-eq { font: 12.5px/1.5 var(--vscode-editor-font-family, ui-monospace, monospace); padding: 0 0.6rem 0 1.2rem; }
.flatten-view .fv-eq .no { opacity: 0.5; margin-right: 0.5rem; }
.flatten-view .fv-eq .why { font: 11.5px system-ui, sans-serif; opacity: 0.65; margin-left: 0.6rem; }
.flatten-view .fv-eq[data-set] { cursor: pointer; }
.flatten-view .lit { background: #c9644233; border-radius: 3px; }
.flatten-view .fv-hint { padding: 0.3rem 0.6rem; font-size: 0.85em; opacity: 0.75; }
.flatten-view .fv-eq.hit, .flatten-view .fv-eq.holds-hit { background: #f2c94c55; }
.flatten-view .fv-tabs { display: flex; gap: 0.25rem; align-items: center; }
.flatten-view button.fv-tab { font: inherit; font-weight: 600; border: 1px solid transparent; border-radius: 4px;
  background: none; color: inherit; padding: 0.1rem 0.5rem; cursor: pointer; opacity: 0.6; }
.flatten-view button.fv-tab.on { opacity: 1; border-color: var(--vscode-panel-border, #8886); }
.flatten-view .fv-tree { font: 12.5px/1.6 var(--vscode-editor-font-family, ui-monospace, monospace); padding: 0 0.6rem 0.5rem; }
.flatten-view .fv-tree details > details, .flatten-view .fv-tree details > .fv-leaf { margin-left: 1.2rem; }
.flatten-view .fv-tree summary { cursor: pointer; }
.flatten-view .fv-leaf { padding-left: 0.95rem; }
.flatten-view .fv-node-name { font-weight: 600; margin-right: 0.5rem; }
.flatten-view .fv-node-type { opacity: 0.6; margin-right: 0.6rem; }
.flatten-view .fv-facts { font: 11.5px system-ui, sans-serif; opacity: 0.85; }
.flatten-view .fv-node.disabled { opacity: 0.5; font-style: italic; }
.flatten-view .fv-node.on .fv-node-name { text-decoration: underline; }
.flatten-view mark.fv-found { color: inherit; background: #ffd54f70; border-radius: 2px; }
.flatten-view mark.fv-found.via { background: #ffd54f30; }
.flatten-view mark.fv-found.current { background: #ffd54fb0; outline: 1px solid #ffd54f; }
.fv-raw { margin: 0.75rem 0 0.25rem; font-size: 0.9em; opacity: 0.75; }
"#;

/// Draws a [`FlattenView`] into an element: `window.hrwDrawFlattenView(el, view, opts)`.
/// With `opts.paths`, equation rows carry the report's `data-path` (`equations › i`) and
/// a `+`, so the tray and *Find variable* work on them. **Clicking a `connect` line lights
/// the equations of its set, and clicking such an equation lights the lines of its set**;
/// that is all it computes, from the links Rust made.
pub const FLATTEN_VIEW_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  // The groups, headings, hints and each tree node's sentence come from Rust
  // (`flatten_view::GROUPS`, `TreeNode::facts`), which live HRW prints too.
  // Paint text[from, to) into parent, colouring the runs Rust classified
  // (`source_tokens::colour_lines`, as [start16, end16, class] per line), and
  // wrapping *Find variable*'s matches (`marks`, as {s, e, cls, title}) in <mark>.
  function paint(parent, text, spans, from, to, marks) {
    marks = marks || [];
    const cuts = new Set([from, to]);
    for (const [s, e] of spans) { cuts.add(s); cuts.add(e); }
    for (const m of marks) { cuts.add(m.s); cuts.add(m.e); }
    const at = Array.from(cuts).filter((p) => p >= from && p <= to).sort((x, y) => x - y);
    let open = null, openMark = null;
    for (let i = 0; i + 1 < at.length; i++) {
      const a = at[i], b = at[i + 1];
      const span = spans.find(([s, e]) => s <= a && b <= e);
      const mark = marks.find((m) => m.s <= a && b <= m.e) || null;
      let into = parent;
      if (mark) {
        if (openMark !== mark) {
          open = el('mark', mark.cls);
          open.title = mark.title;
          parent.append(open);
          openMark = mark;
        }
        into = open;
      } else {
        openMark = null;
      }
      const piece = text.slice(a, b);
      into.append(span ? el('span', span[2], piece) : piece);
    }
  }
  window.hrwDrawFlattenView = function (box, view, opts) {
    opts = opts || {};
    box.classList.add('flatten-view');
    if (!view.source && !view.tree) box.classList.add('no-source');
    const lit = (selector) => {
      for (const e of box.querySelectorAll('.lit')) e.classList.remove('lit');
      const found = Array.from(box.querySelectorAll(selector));
      for (const e of found) e.classList.add('lit');
      return found;
    };
    // Bring a row into view inside its own column, without moving the page: the
    // reader is looking at the figure, and the page jumping is the wrong answer.
    const show = (row) => {
      if (!row) return;
      const col = row.closest('.fv-col');
      const title = col.querySelector('.fv-title');
      const offset = row.getBoundingClientRect().top - col.getBoundingClientRect().top;
      col.scrollTop += offset - (title ? title.offsetHeight : 0) - 24;
    };
    // The left column: the model as written, and the tree Instantiate gives Flatten
    // (`instance_tree`), as two tabs when both exist.
    const panes = {};
    if (view.source || view.tree) {
      const left = el('div', 'fv-col');
      const title = el('div', 'fv-title fv-tabs');
      left.append(title);
      const tabs = [];
      if (view.source) tabs.push(['written', view.hints.source_title]);
      if (view.tree) tabs.push(['tree', view.hints.tree_title]);
      for (const [key, label] of tabs) {
        const tab = el(tabs.length > 1 ? 'button' : 'span', 'fv-tab', label);
        tab.dataset.pane = key;
        title.append(tab);
        const pane = el('div', 'fv-pane');
        pane.dataset.pane = key;
        panes[key] = pane;
        left.append(pane);
      }
      const choose = (key) => {
        for (const pane of Object.values(panes)) pane.hidden = pane.dataset.pane !== key;
        for (const tab of title.querySelectorAll('.fv-tab')) tab.classList.toggle('on', tab.dataset.pane === key);
      };
      title.addEventListener('click', (e) => {
        const tab = e.target.closest('button.fv-tab');
        if (tab) choose(tab.dataset.pane);
      });
      choose(tabs[0][0]);
      box._choosePane = choose;
      box.append(left);
    }
    if (view.source) {
      const col = panes.written;
      const src = el('div', 'fv-src');
      const connectAt = new Map(view.connects.map((c) => [c.line, c]));
      const rows = [];
      view.source.forEach((text, i) => {
        const row = el('div', 'fv-line');
        row.dataset.line = String(i + 1);
        const spans = (view.source_colours && view.source_colours[i]) || [];
        const c = connectAt.get(i + 1);
        if (c && c.sets.length) {
          row.classList.add('connect');
          row.dataset.sets = c.sets.join(' ');
        }
        // Drawn by a function, so *Find variable* can redraw a line with its marks.
        row._draw = function (marks) {
          row.textContent = '';
          row.append(el('span', 'no', String(i + 1)));
          if (c && c.sets.length) {
            // Only the statement is the link, not its indentation or the line number;
            // its text keeps its colouring inside the link.
            const indent = text.match(/^\s*/)[0];
            const link = el('a', 'fv-link');
            paint(link, text, spans, indent.length, text.length, marks);
            link.title = 'Show the equations of the connection set(s) this connect belongs to';
            row.append(indent, link);
            link.addEventListener('click', () => {
              const sel = c.sets.map((s) => `.fv-eq[data-set="${s}"]`).join(',');
              const found = lit(sel + `, .fv-line[data-sets~="${c.sets[0]}"]`);
              show(found.find((r) => r.classList.contains('fv-eq')));
            });
          } else {
            paint(row, text, spans, 0, text.length, marks);
          }
        };
        row._draw([]);
        rows.push(row);
        src.append(row);
      });
      col.append(src);
      // *Find variable* in the source (`source_mentions`, placed by Rust as
      // [line, start16, end16, via]): mark every match, the current one strongest,
      // and bring the current one into view inside the column.
      let marked = new Set();
      box._markSource = function (name, found, current) {
        for (const n of marked) rows[n - 1]._draw([]);
        marked = new Set();
        const byLine = new Map();
        (found || []).forEach(([line, s, e, via], k) => {
          const cls = 'fv-found' + (via ? ' via' : '') + (k === current ? ' current' : '');
          const title = via
            ? `via component ${via}: Rumoca resolved this name to ${via}, and ${name} belongs to it`
            : `${name}: Rumoca resolved this name to the variable itself`;
          if (!byLine.has(line)) byLine.set(line, []);
          byLine.get(line).push({ s, e, cls, title });
        });
        for (const [line, marks] of byLine) {
          if (!rows[line - 1]) continue;
          rows[line - 1]._draw(marks);
          marked.add(line);
        }
        if (current !== null && current !== undefined && found && found[current]) {
          const row = rows[found[current][0] - 1];
          if (row) { box.scrollIntoView({ block: 'nearest' }); show(row); }
          return row;
        }
        return null;
      };
    }
    const col = el('div', 'fv-col');
    col.append(el('div', 'fv-title', view.title));
    if (view.source) col.append(el('div', 'fv-hint', view.hints.connect));
    for (const [origin, title] of view.groups) {
      const rows = view.equations.filter((e) => e.origin === origin);
      if (!rows.length) continue;
      col.append(el('div', 'fv-group', `${title} (${rows.length})`));
      for (const e of rows) {
        const row = el('div', 'fv-eq');
        row.dataset.index = String(e.index);
        row.append(el('span', 'no', String(e.index)));
        paint(row, e.text, e.colours || [], 0, e.text.length);
        if (e.note) row.append(el('span', 'why', e.note));
        if (e.set !== null && e.set !== undefined) {
          row.dataset.set = String(e.set);
          row.addEventListener('click', (ev) => {
            if (ev.target.closest('button')) return;
            const rows = lit(`.fv-eq[data-set="${e.set}"], .fv-line[data-sets~="${e.set}"]`);
            show(rows.find((r) => r.classList.contains('fv-line')));
          });
        }
        if (opts.paths) {
          row.dataset.path = JSON.stringify(['equations', String(e.index)]);
          const add = el('button', 'add');
          add.title = 'Add to question';
          row.append(add);
        }
        col.append(row);
      }
    }
    box.append(col);
    if (view.tree) drawTree(panes.tree, view.tree, view.hints.tree);
  };

  // The tree Flatten is given: each component under the class instance that owns it
  // (Rust followed Instantiate's owner links), with what its class holds and what
  // Flatten made of its subtree. A count of flat equations is a link that lights them.
  function drawTree(pane, tree, hint) {
    const box = pane.closest('.flatten-view');
    pane.append(el('div', 'fv-hint', hint));
    // Mark a node's head and light the equations Flatten made from its subtree.
    function lightSubtree(n, head) {
      for (const s of pane.querySelectorAll('.fv-node.on')) s.classList.remove('on');
      head.classList.add('on');
      const rows = Array.from(box.querySelectorAll('.fv-eq'))
        .filter((r) => n.flat_equations.includes(Number(r.dataset.index)));
      for (const e of box.querySelectorAll('.lit')) e.classList.remove('lit');
      for (const r of rows) r.classList.add('lit');
      if (rows[0]) {
        const col = rows[0].closest('.fv-col');
        const title = col.querySelector('.fv-title');
        const offset = rows[0].getBoundingClientRect().top - col.getBoundingClientRect().top;
        col.scrollTop += offset - (title ? title.offsetHeight : 0) - 24;
      }
    }
    // Each node's drawn element by instance path, as it is built (branches are
    // built lazily), so a walk stop can find what it opened.
    const drawn = new Map();
    // The node's sentence, as Rust worded it (`TreeNode::facts`); its count of flat
    // equations is the link that lights them.
    function facts(n) {
      const out = el('span', 'fv-facts');
      out.append(n.facts.before);
      if (n.facts.link) {
        const link = el('a', 'fv-link', n.facts.link);
        link.title = 'Light the equations Flatten made from this part of the tree';
        link.addEventListener('click', (ev) => {
          ev.preventDefault();
          ev.stopPropagation();
          lightSubtree(n, ev.target.closest('.fv-node'));
        });
        out.append(link);
      }
      out.append(n.facts.after);
      return out;
    }
    function node(n, depth) {
      const head = el('span', 'fv-node' + (n.disabled ? ' disabled' : ''));
      head.append(el('span', 'fv-node-name', n.name));
      if (n.type) head.append(el('span', 'fv-node-type', n.type));
      head.append(facts(n));
      head.dataset.path = n.path;
      if (!n.children.length) {
        const leaf = el('div', 'fv-leaf');
        leaf.append(head);
        drawn.set(n.path, { head });
        return leaf;
      }
      const d = el('details', 'fv-branch');
      const s = el('summary');
      s.append(head);
      d.append(s);
      d.open = depth === 0;
      let built = false;
      const fill = () => {
        if (built) return;
        built = true;
        for (const c of n.children) d.append(node(c, depth + 1));
      };
      if (d.open) fill();
      d.addEventListener('toggle', () => { if (d.open) fill(); });
      drawn.set(n.path, { head, branch: d, fill });
      return d;
    }
    const top = el('div', 'fv-tree');
    top.append(node(tree, 0));
    pane.append(top);

    // The nodes from the root down to `path`, or null if there is none.
    function chain(n, path) {
      if (n.path === path) return [n];
      for (const c of n.children) {
        const rest = chain(c, path);
        if (rest) return [n, ...rest];
      }
      return null;
    }
    // A walk stop at a tree node: show the tree tab, open every branch from the root
    // down to the node and the node itself, so its children show, then mark it and
    // light its equations. Filling is called directly, because the `toggle` event
    // that would fill a branch fires only after this returns.
    box._revealTree = (path) => {
      box._choosePane('tree');
      const nodes = chain(tree, path) || [];
      // Close what an earlier stop opened off this path, so each stop shows the
      // tree's shape around its own node.
      const onPath = new Set(nodes.map((n) => drawn.get(n.path)).filter(Boolean).map((at) => at.branch));
      for (const d of pane.querySelectorAll('details.fv-branch[open]')) {
        if (!onPath.has(d)) d.open = false;
      }
      for (const n of nodes) {
        const at = drawn.get(n.path);
        if (at && at.branch) { at.fill(); at.branch.open = true; }
      }
      const target = nodes[nodes.length - 1];
      const at = target && drawn.get(target.path);
      if (!at) return;
      for (const c of pane.querySelectorAll('.fv-node.current')) c.classList.remove('current');
      at.head.classList.add('current');
      lightSubtree(target, at.head);
      const col = at.head.closest('.fv-col');
      const title = col.querySelector('.fv-title');
      const offset = at.head.getBoundingClientRect().top - col.getBoundingClientRect().top;
      col.scrollTop += offset - (title ? title.offsetHeight : 0) - 24;
    };
  }
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(step: ConnectionStep) -> ConnectionFrame {
        ConnectionFrame {
            step,
            sets_so_far: 0,
            equations_so_far: 0,
        }
    }

    fn var_ref(name: &str) -> Value {
        json!({ "VarRef": { "name": { "name": name, "component_ref": null,
            "resolved_function": null, "instance_id": null, "generated": false },
            "subscripts": [], "span": { "source": 1, "start": 0, "end": 0 } } })
    }

    fn sub(a: Value, b: Value) -> Value {
        json!({ "Binary": { "op": "Sub", "lhs": a, "rhs": b, "span": { "source": 1, "start": 0, "end": 0 } } })
    }

    fn add(a: Value, b: Value) -> Value {
        json!({ "Binary": { "op": "Add", "lhs": a, "rhs": b, "span": { "source": 1, "start": 0, "end": 0 } } })
    }

    fn connect(a: &[&str], b: &[&str], line: u64) -> Value {
        let parts = |names: &[&str]| -> Value {
            json!(
                names
                    .iter()
                    .map(|n| json!({ "ident": { "text": n,
                "location": { "start_line": line } }, "subs": null }))
                    .collect::<Vec<_>>()
            )
        };
        json!({ "Connect": { "lhs": { "parts": parts(a) }, "rhs": { "parts": parts(b) } } })
    }

    /// **The equations are printed, grouped by Rumoca's origins, and placed in Rumoca's
    /// own connection sets**; each `connect` line links to the root-scope sets with a
    /// variable under either of its connectors, on whole path segments.
    #[test]
    fn equations_and_connects_link_through_the_connection_sets() {
        let flatten = json!({ "equations": [
            { "residual": sub(var_ref("R.v"), var_ref("R.p.v")), "origin": { "ComponentEquation": { "component": "R" } } },
            { "residual": sub(var_ref("src.p.v"), var_ref("R.p.v")), "origin": { "Connection": { "lhs": "src.p.v", "rhs": "R.p.v" } } },
            { "residual": add(var_ref("src.p.i"), var_ref("R.p.i")), "origin": { "FlowSum": { "description": "src.p.i + R.p.i = 0" } } },
            { "residual": sub(var_ref("m.a.phi"), var_ref("m.b.phi")), "origin": { "Connection": { "lhs": "m.a.phi", "rhs": "m.b.phi" } } },
        ]});
        let frames = [
            frame(ConnectionStep::SetFormed {
                kind: "potential",
                scope: String::new(),
                variables: vec!["src.p.v".into(), "R.p.v".into()],
            }),
            frame(ConnectionStep::SetFormed {
                kind: "flow",
                scope: String::new(),
                variables: vec!["src.p.i".into(), "R.p.i".into()],
            }),
            frame(ConnectionStep::SetFormed {
                kind: "potential",
                scope: "m".into(),
                variables: vec!["m.a.phi".into(), "m.b.phi".into()],
            }),
            // `R.pp` must not be read as under `R.p`.
            frame(ConnectionStep::SetFormed {
                kind: "potential",
                scope: String::new(),
                variables: vec!["R.pp.v".into(), "x.v".into()],
            }),
        ];
        let resolve = json!({ "equations": [connect(&["src", "p"], &["R", "p"], 30)] });
        let view = build(&flatten, &frames, Some(&resolve), Some("model M\nend M;"));

        assert_eq!(view.equations[0].text, "0 = R.v - R.p.v");
        assert_eq!(
            (view.equations[0].origin, view.equations[0].detail.as_str()),
            ("component", "R")
        );
        assert_eq!(view.equations[0].set, None);
        assert_eq!(
            view.equations[1].set,
            Some(0),
            "a potential equality is in its potential set"
        );
        assert_eq!(view.equations[2].origin, "flow_sum");
        assert_eq!(
            view.equations[2].set,
            Some(1),
            "a flow sum is in its flow set"
        );
        assert_eq!(
            view.equations[3].set,
            Some(2),
            "a library-scope set is still a set"
        );
        assert_eq!(view.connects.len(), 1);
        assert_eq!(view.connects[0].line, 30);
        assert_eq!(
            (view.connects[0].a.as_str(), view.connects[0].b.as_str()),
            ("src.p", "R.p")
        );
        assert_eq!(
            view.connects[0].sets,
            [0, 1],
            "both of its sets, not the library's, not R.pp's"
        );
        assert_eq!(view.source.as_ref().map(Vec::len), Some(2));
    }

    /// **The drawn view links both ways**, in real Chromium: clicking a `connect` line
    /// lights the equations of its sets and no others; clicking one of those equations
    /// lights its line. Must-fire: a view that drew rows but linked nothing would leave
    /// the lit lists empty.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_drawn_view_links_a_connect_to_its_equations() {
        let flatten = json!({ "equations": [
            { "residual": sub(var_ref("R.v"), var_ref("R.p.v")), "origin": { "ComponentEquation": { "component": "R" } } },
            { "residual": sub(var_ref("src.p.v"), var_ref("R.p.v")), "origin": { "Connection": { "lhs": "src.p.v", "rhs": "R.p.v" } } },
            { "residual": add(var_ref("src.p.i"), var_ref("R.p.i")), "origin": { "FlowSum": { "description": "src.p.i + R.p.i = 0" } } },
        ]});
        let frames = [
            frame(ConnectionStep::SetFormed {
                kind: "potential",
                scope: String::new(),
                variables: vec!["src.p.v".into(), "R.p.v".into()],
            }),
            frame(ConnectionStep::SetFormed {
                kind: "flow",
                scope: String::new(),
                variables: vec!["src.p.i".into(), "R.p.i".into()],
            }),
        ];
        let resolve = json!({ "equations": [connect(&["src", "p"], &["R", "p"], 3)] });
        let view = build(
            &flatten,
            &frames,
            Some(&resolve),
            Some("model M\n  // parts\n  connect(src.p, R.p);\nend M;"),
        );
        let page = format!(
            "<!doctype html><html><head><style>{FLATTEN_VIEW_CSS}</style></head><body><div id=\"v\"></div>\
             <script type=\"application/json\" id=\"d\">{}</script><script>{FLATTEN_VIEW_JS}</script></body></html>",
            view.to_json().to_string().replace('<', "\\u003c")
        );
        let driver = r#"<script>
          window.hrwDrawFlattenView(document.getElementById('v'),
            JSON.parse(document.getElementById('d').textContent), { paths: true });
          const out = {};
          const lit = () => Array.from(document.querySelectorAll('.lit'))
            .map((e) => e.classList.contains('fv-eq') ? 'eq ' + e.dataset.path : 'line ' + e.textContent.trim());
          out.rows = document.querySelectorAll('.fv-eq').length;
          out.connect_lines = document.querySelectorAll('.fv-line.connect').length;
          const link = document.querySelector('.fv-line.connect .fv-link');
          out.link_text = link.textContent;
          out.link_has_href = link.hasAttribute('href');
          out.link_classes = Array.from(link.querySelectorAll('span')).map((x) => x.className);
          out.line1_classes = Array.from(document.querySelectorAll('.fv-line')[0].querySelectorAll('span'))
            .map((x) => x.className);
          link.click();
          out.after_line = lit();
          document.querySelector('.fv-eq[data-set="1"]').click();
          out.after_eq = lit();
          document.getElementById('test-result').textContent = JSON.stringify(out);
        </script>"#;
        let result = crate::compile_report::tests::drive_page(&page, "", driver);
        let out: Value =
            serde_json::from_str(&result).unwrap_or_else(|e| panic!("{result:?}: {e}"));
        assert_eq!(out["rows"], 3);
        assert_eq!(out["connect_lines"], 1, "only the connect line is linked");
        assert_eq!(
            out["link_text"], "connect(src.p, R.p);",
            "the link is the statement, not its indentation or line number"
        );
        assert_eq!(
            out["link_has_href"], false,
            "no href for VS Code's webview to scroll to"
        );
        assert!(
            out["link_classes"]
                .as_array()
                .is_some_and(|c| !c.is_empty()),
            "the linked statement keeps its colouring: {}",
            out["link_classes"]
        );
        assert!(
            out["line1_classes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == "tk-keyword"),
            "`model` is painted as a keyword: {}",
            out["line1_classes"]
        );
        assert_eq!(
            out["after_line"],
            json!([
                "line 3  connect(src.p, R.p);",
                "eq [\"equations\",\"1\"]",
                "eq [\"equations\",\"2\"]"
            ]),
            "the line lights both of its sets' equations, and not R's own equation"
        );
        assert_eq!(
            out["after_eq"],
            json!(["line 3  connect(src.p, R.p);", "eq [\"equations\",\"2\"]"]),
            "an equation lights its set's line"
        );
    }

    /// **The tree tab draws Instantiate's tree, and a node's count lights exactly the
    /// equations of its subtree**: with source and tree both present the left column
    /// has two tabs, the tree's branches nest by owner links, and clicking `R`'s count
    /// lights R's equation and not the connection equation.
    #[test]
    fn the_tree_tab_lights_a_subtrees_equations() {
        let page = tree_fixture_page();
        let driver = r#"<script>
          window.onerror = (m) => { document.getElementById('test-result').textContent = JSON.stringify({ error: String(m) }); };
          (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const box = document.getElementById('v');
          window.hrwDrawFlattenView(box, JSON.parse(document.getElementById('d').textContent), { paths: true });
          const out = {};
          out.tabs = Array.from(box.querySelectorAll('button.fv-tab')).map((t) => t.textContent);
          out.tree_hidden_first = box.querySelector('.fv-pane[data-pane="tree"]').hidden;
          box.querySelector('button.fv-tab[data-pane="tree"]').click();
          out.tree_hidden_after = box.querySelector('.fv-pane[data-pane="tree"]').hidden;
          const r = Array.from(box.querySelectorAll('.fv-tree details'))
            .find((d) => d.querySelector('summary .fv-node-name').textContent === 'R');
          r.open = true;
          await wait(20); // a branch builds its children on its toggle event
          out.members = Array.from(r.querySelectorAll(':scope > .fv-leaf .fv-node-name')).map((n) => n.textContent);
          out.disabled = r.querySelector('.fv-node.disabled .fv-facts').textContent;
          const link = r.querySelector('summary .fv-link');
          out.link = link.textContent;
          link.click();
          out.lit = Array.from(box.querySelectorAll('.fv-eq.lit')).map((e) => e.dataset.index);
          document.getElementById('test-result').textContent = JSON.stringify(out);
          })();
        </script>"#;
        let result = crate::compile_report::tests::drive_page(&page, "", driver);
        let out: Value =
            serde_json::from_str(&result).unwrap_or_else(|e| panic!("{result:?}: {e}"));
        assert!(
            out.get("error").is_none(),
            "the page threw: {}",
            out["error"]
        );
        assert_eq!(
            out["tabs"],
            json!(["The model as written", "The tree Flatten is given"])
        );
        assert_eq!(
            out["tree_hidden_first"], true,
            "the source is the first tab"
        );
        assert_eq!(out["tree_hidden_after"], false);
        assert_eq!(out["members"], json!(["v", "heatPort"]));
        assert_eq!(
            out["disabled"],
            "disabled: its condition is false, so it does not exist"
        );
        assert_eq!(out["link"], "1 flat equation");
        assert_eq!(
            out["lit"],
            json!(["0"]),
            "R's equation, not the connection equation"
        );
    }

    /// **A walk stop at a tree node shows the tree's shape down to it**
    /// (`_revealTree`): the tree tab is chosen, every branch from the root to the
    /// node is open at once (not after a `toggle` event), the node alone is marked
    /// current, and a branch node lights its subtree's equations.
    #[test]
    fn a_walk_stop_opens_the_tree_down_to_its_node() {
        let page = tree_fixture_page();
        let driver = r#"<script>
          window.onerror = (m) => { document.getElementById('test-result').textContent = JSON.stringify({ error: String(m) }); };
          const box = document.getElementById('v');
          window.hrwDrawFlattenView(box, JSON.parse(document.getElementById('d').textContent), { paths: true });
          const out = {};
          const current = () => Array.from(box.querySelectorAll('.fv-node.current')).map((n) => n.dataset.path);
          box._revealTree('R.v');
          out.tree_shown = !box.querySelector('.fv-pane[data-pane="tree"]').hidden;
          out.open = Array.from(box.querySelectorAll('.fv-tree details[open] > summary .fv-node'))
            .map((n) => n.dataset.path);
          out.leaf_current = current();
          out.leaf_lit = Array.from(box.querySelectorAll('.fv-eq.lit')).map((e) => e.dataset.index);
          box._revealTree('R');
          out.branch_current = current();
          out.branch_lit = Array.from(box.querySelectorAll('.fv-eq.lit')).map((e) => e.dataset.index);
          box._revealTree('');
          out.root_open = Array.from(box.querySelectorAll('.fv-tree details[open] > summary .fv-node'))
            .map((n) => n.dataset.path);
          document.getElementById('test-result').textContent = JSON.stringify(out);
        </script>"#;
        let result = crate::compile_report::tests::drive_page(&page, "", driver);
        let out: Value =
            serde_json::from_str(&result).unwrap_or_else(|e| panic!("{result:?}: {e}"));
        assert!(
            out.get("error").is_none(),
            "the page threw: {}",
            out["error"]
        );
        assert_eq!(out["tree_shown"], true, "the tree tab is chosen");
        assert_eq!(out["open"], json!(["", "R"]), "root and R are open");
        assert_eq!(out["leaf_current"], json!(["R.v"]));
        assert_eq!(out["leaf_lit"], json!([]), "a variable has no equations");
        assert_eq!(out["branch_current"], json!(["R"]), "only the new stop");
        assert_eq!(out["branch_lit"], json!(["0"]));
        assert_eq!(
            out["root_open"],
            json!([""]),
            "a stop closes branches an earlier stop opened off its path"
        );
    }

    /// A page holding the Flatten view of a resistor `R` (one equation, plus one
    /// connection equation) with its tree: `R.v` and a disabled `R.heatPort` under `R`.
    fn tree_fixture_page() -> String {
        let flatten = json!({
            "equations": [
                { "residual": sub(var_ref("R.v"), var_ref("R.p.v")), "origin": { "ComponentEquation": { "component": "R" } } },
                { "residual": sub(var_ref("src.p.v"), var_ref("R.p.v")), "origin": { "Connection": { "lhs": "src.p.v", "rhs": "R.p.v" } } },
            ],
            "variables": { "R.v": { "variability": "Empty" } }
        });
        let qn =
            |p: &str| json!({ "parts": p.split('.').map(|s| json!([s, []])).collect::<Vec<_>>() });
        let instantiate = json!({
            "classes": {
                "1": { "owner_component_id": null, "equations": [], "connections": [1] },
                "16": { "owner_component_id": 15, "equations": [1], "connections": [] }
            },
            "components": {
                "15": { "owner_class_id": 1, "qualified_name": qn("R"), "type_name": "Resistor" },
                "18": { "owner_class_id": 16, "qualified_name": qn("R.v"), "type_name": "SI.Voltage" }
            },
            "disabled_components": ["R.heatPort"]
        });
        let mut view = build(&flatten, &[], None, Some("model M\nend M;"));
        view.tree = crate::instance_tree::build(&instantiate, Some(&flatten), "M");
        format!(
            "<!doctype html><html><head><style>{FLATTEN_VIEW_CSS}</style></head><body><div id=\"v\"></div>\
             <script type=\"application/json\" id=\"d\">{}</script><script>{FLATTEN_VIEW_JS}</script></body></html>",
            view.to_json().to_string().replace('<', "\\u003c")
        )
    }

    /// **The pages colour a source exactly as HRW's source pane does**: both take
    /// `source_tokens::colour_lines`, checked line by line on a real specimen file.
    #[test]
    fn the_pages_colour_as_hrws_source_pane_does() {
        let text = include_str!("../specimens/Drivetrain.mo");
        let view = build(&json!({ "equations": [] }), &[], None, Some(text));
        let pane = crate::source_view::SourceHighlight::new(text);
        let colours = view.source_colours.expect("a source has colours");
        assert_eq!(colours.len(), text.lines().count());
        for (i, line) in colours.iter().enumerate() {
            assert_eq!(line.as_slice(), pane.colours(i), "line {}", i + 1);
        }
        assert!(
            colours
                .iter()
                .flatten()
                .any(|c| c.kind == crate::source_tokens::SemanticKind::Type),
            "Drivetrain's component types are coloured as types"
        );
    }

    /// **An equation's names are coloured by what the flat model says they are**: the
    /// printer's own references, classified from the variables table. A name with no
    /// entry keeps the lexer's colour, and a parameter's name is not coloured by its
    /// spelling (`R.R` and `R.v` differ only in the table).
    #[test]
    fn equation_names_take_their_kind_from_the_variables_table() {
        use crate::source_tokens::SemanticKind;
        let flatten = json!({
            "equations": [{ "residual": sub(var_ref("R.v"), add(var_ref("R.R"), var_ref("time"))),
                            "origin": { "ComponentEquation": { "component": "R" } } }],
            "variables": {
                "R.v": { "variability": "Empty" },
                "R.R": { "variability": { "Parameter": { "text": "parameter" } } }
            }
        });
        let view = build(&flatten, &[], None, None);
        let e = &view.equations[0];
        assert_eq!(e.text, "0 = R.v - (R.R + time)");
        let kinds: Vec<(&str, SemanticKind)> = e
            .colours
            .iter()
            .map(|c| (&e.text[c.start_byte..c.end_byte], c.kind))
            .collect();
        assert!(
            kinds.contains(&("R.v", SemanticKind::Variable)),
            "{kinds:?}"
        );
        assert!(
            kinds.contains(&("R.R", SemanticKind::Parameter)),
            "{kinds:?}"
        );
        assert!(kinds.contains(&("0", SemanticKind::Number)), "{kinds:?}");
        assert!(
            !kinds.iter().any(|(t, _)| *t == "time"),
            "time has no entry in the table, so it is not given a kind: {kinds:?}"
        );
        assert_eq!(
            view.to_json()["equations"][0]["colours"],
            json!([
                [0, 1, "tk-number"],
                [4, 7, "tk-variable"],
                [11, 14, "tk-parameter"]
            ]),
            "the pages get the same runs"
        );
    }

    /// A `connect` with subscripts is not linked (rather than guessed at), and an
    /// unprintable residual says so instead of vanishing.
    #[test]
    fn what_cannot_be_linked_or_printed_says_so() {
        let mut c = connect(&["a"], &["b"], 4);
        c["Connect"]["lhs"]["parts"][0]["subs"] = json!([{ "Expression": 1 }]);
        let view = build(
            &json!({ "equations": [{ "residual": { "Nonsense": 1 }, "origin": { "Reinit": { "state": "x" } } }] }),
            &[],
            Some(&json!({ "equations": [c] })),
            None,
        );
        assert!(view.connects.is_empty());
        assert!(
            view.equations[0]
                .text
                .starts_with("(this equation could not be printed")
        );
        assert_eq!(
            (view.equations[0].origin, view.equations[0].detail.as_str()),
            ("other", "Reinit")
        );
    }
}
