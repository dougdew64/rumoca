//! **The readable Instantiate view**: Instantiate's tree on the left, and on the right
//! the anatomy of whichever node is chosen — its component instance, the class instance
//! it owns, and that class instance's equations, branch choices and members.
//!
//! Doug, 2026-12-04: *"in the Instantiate portion of the compilation report, I ought to
//! be able to click on a component and see at least as good of a layout diagram"* as an
//! answer drew in chat. The raw value tree shows the same records, but as two flat
//! tables of serde output; the facts that make it make sense (which class wrote an
//! equation, where a binding came from) are spread over ids and spans.
//!
//! **Nothing here is inferred.** Every fact is a field of Rumoca's `InstanceOverlay`, or
//! the source bytes one of its spans points at:
//!
//! - Equations, bindings and branch conditions are quoted by slicing the file their
//!   `span` names, so the text is what the class wrote, not a re-print of the AST.
//! - Files are named through the DAE stage's id→file index (`source_map.files`, HRW's
//!   portable copy of Rumoca's `SourceMap`), and read from disk. A file whose length
//!   differs from the index's `content_bytes` is named but not quoted, since its bytes
//!   are no longer the ones the spans measured.
//! - "Written in" is the equation's own `source_scope`; "from a modification" is the
//!   component's `binding_from_modification`.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::{Value, json};

use crate::instance_tree::qualified_name;

/// The files Rumoca's spans point into: name, and text when it can be trusted.
#[derive(Debug, Default)]
pub struct SourceFiles {
    files: HashMap<u64, (String, Option<String>)>,
}

impl SourceFiles {
    /// From the DAE stage's id→file index, each file read under `root` (the
    /// repository; the index's names are workspace-relative). A file that is missing,
    /// or whose length is not the index's `content_bytes`, is kept by name only.
    pub fn from_dae(dae: &Value, root: &Path) -> Self {
        let mut files = HashMap::new();
        for entry in dae["source_map"]["files"].as_array().into_iter().flatten() {
            let (Some(id), Some(name)) = (
                crate::bridge::wide_id(&entry["source_id"]),
                entry["file"].as_str(),
            ) else {
                continue;
            };
            let text = std::fs::read_to_string(root.join(name))
                .ok()
                .filter(|t| Some(t.len() as u64) == entry["content_bytes"].as_u64());
            files.insert(id, (name.to_owned(), text));
        }
        Self { files }
    }

    /// From names and texts directly (tests, and a caller that already has them).
    pub fn from_texts(entries: &[(u64, &str, &str)]) -> Self {
        Self {
            files: entries
                .iter()
                .map(|&(id, name, text)| (id, (name.to_owned(), Some(text.to_owned()))))
                .collect(),
        }
    }

    /// The text of a file, when it can be trusted.
    fn text(&self, id: u64) -> Option<&str> {
        self.files.get(&id)?.1.as_deref()
    }

    /// Where a span (`{source, start, end}`) points: the file, its line, and the text
    /// it covers, each present only when known.
    fn place(&self, span: &Value) -> Value {
        let Some((name, text)) =
            crate::bridge::wide_id(&span["source"]).and_then(|id| self.files.get(&id))
        else {
            return json!({ "file": null });
        };
        let file = name.rsplit('/').next().unwrap_or(name);
        let range = span["start"].as_u64().zip(span["end"].as_u64());
        let (line, quoted) = match (text, range) {
            (Some(text), Some((start, end))) => {
                let (start, end) = (start as usize, end as usize);
                let line = text.get(..start).map(|t| t.matches('\n').count() + 1);
                (line, text.get(start..end).map(str::to_owned))
            }
            _ => (None, None),
        };
        json!({ "file": file, "path": name, "line": line, "text": quoted })
    }
}

/// `"Empty"` or `{"Parameter": token}` → `null` or `"parameter"`.
fn keyword(value: &Value) -> Value {
    value
        .as_object()
        .and_then(|o| o.keys().next())
        .map_or(Value::Null, |k| Value::String(k.to_lowercase()))
}

/// The span an expression carries on its one variant (`{"Terminal": {…, "span"}}`).
fn expression_span(expression: &Value) -> Option<&Value> {
    expression.as_object()?.values().next()?.get("span")
}

/// The last segment of a dotted class name (`…Interfaces.OnePort` → `OnePort`).
fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether a binding is its declaration's own default rather than a modification
/// written elsewhere: `true` when it is in the declaration's file, after the
/// declaration starts, with no `;` between (the same statement); `false` in another
/// file or statement; `null` when the file's text is not known.
///
/// A span test alone cannot decide it: a declaration's `source_location` covers its
/// type and name (`SI.Temperature T_ref`), not the default that follows. And in
/// Modelica a binding written outside its declaration can only come from a
/// modification, such as an extends clause's (`ConditionalHeatPort(T=T_ref)`).
fn in_declaration(declared: &Value, binding: &Value, files: &SourceFiles) -> Value {
    let (Some(d_src), Some(b_src)) = (
        crate::bridge::wide_id(&declared["source"]),
        crate::bridge::wide_id(&binding["source"]),
    ) else {
        return Value::Null;
    };
    if d_src != b_src {
        return Value::Bool(false);
    }
    let (Some(start), Some(at), Some(text)) = (
        declared["start"].as_u64(),
        binding["start"].as_u64(),
        files.text(d_src),
    ) else {
        return Value::Null;
    };
    let (start, at) = (start as usize, at as usize);
    match text.get(start..at) {
        Some(between) => Value::Bool(start <= at && !between.contains(';')),
        None => Value::Bool(false),
    }
}

/// **The card's fixed sentences**, one home for both renderers (the report's page and
/// live HRW's Instantiate view), so they cannot drift apart.
pub const HINTS: [(&str, &str); 7] = [
    ("tree", "Click a part to see what Instantiate made of it."),
    ("component", "A declaration: its name, type and values."),
    (
        "class",
        "This use\u{2019}s own copy of the class body: its equations, connects and declarations, \
         with the use\u{2019}s conditions decided. It belongs to the component above.",
    ),
    (
        "root",
        "The root: no declaration made it, so it has no owner component.",
    ),
    (
        "primitive",
        "No class instance: its type is built in (is_primitive), so there is no body to copy.",
    ),
    ("no_class", "No class instance in the overlay."),
    (
        "modification_flag",
        "Rumoca sets this when the binding comes from the modification environment: modifiers \
         applied to this component from outside it, such as R(R = 0.5) on R.R. Flatten uses it \
         to decide where to look up the binding\u{2019}s names. An extends clause\u{2019}s \
         modifier is merged into the inherited declaration first, so it does not set it.",
    ),
];

/// One of [`HINTS`] by key.
pub fn hint(key: &str) -> &'static str {
    HINTS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, text)| text)
}

/// `"OnePort.mo, line 7"` for a placed span, as the card prints it.
fn at(p: &Value) -> String {
    match (p["file"].as_str(), p["line"].as_u64()) {
        (Some(file), Some(line)) => format!("{file}, line {line}"),
        (Some(file), None) => file.to_owned(),
        _ => "a file not known".to_owned(),
    }
}

/// **Why a component's value is what it is, in the model's terms** (Doug, 2026-12-04:
/// "a helpfully meaningful statement"). Each sentence is chosen by a rule on Rumoca's own
/// fields, so none is a guess; a case no rule covers says nothing rather than something
/// vague. `c` is the view's component (see [`build`]).
fn reasons(c: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let b = &c["binding"];
    let bound = !b.is_null();
    if b["from_modification"] == true {
        out.push(format!(
            "Its value is set by a modification, written at {} (binding_from_modification).",
            at(b)
        ));
    } else if b["in_declaration"] == false {
        out.push(format!(
            "Its value is set by a modification written outside its declaration, at {}. Rumoca \
             merged it into the declaration itself (as it does with an extends clause\u{2019}s \
             modifier), so it counts as the declaration\u{2019}s own binding and \
             binding_from_modification is false.",
            at(b)
        ));
    } else if b["in_declaration"] == true {
        out.push("Its value is its declaration\u{2019}s own default.".to_owned());
    }
    match c["variability"].as_str() {
        Some("parameter") if bound => out.push(
            "A parameter: fixed before the simulation starts, so it is not an unknown of the system."
                .to_owned(),
        ),
        Some("parameter") => out.push(
            "A parameter with no binding: Modelica takes its start value, or computes it at \
             initialization."
                .to_owned(),
        ),
        Some("constant") => out.push("A constant: fixed when the model is compiled.".to_owned()),
        Some("discrete") => out.push("Discrete: it changes only at events.".to_owned()),
        _ if !bound && c["primitive"] == true && c["causality"] != "input" => out.push(
            "No binding: it is an unknown, which the equations must determine.".to_owned(),
        ),
        _ => {}
    }
    out
}

/// Why a class instance holds no equations: its connects are what it brings, it is a
/// connector's body, or nothing is written there at all. `owner` is the view's
/// component that owns it (`None` for the root).
fn no_equations(class: &Value, owner: Option<&Value>) -> String {
    if class["connections"]
        .as_array()
        .is_some_and(|c| !c.is_empty())
    {
        "No equations are written in this class; what it brings is its connect statements, \
         which Flatten turns into equations."
            .to_owned()
    } else if owner.is_some_and(|o| o["connector"] == true) {
        "A connector declares variables and no equations. The equations involving its \
         variables come from the connect statements it appears in, which Flatten expands."
            .to_owned()
    } else {
        "No equations are written in this class or in the classes it extends.".to_owned()
    }
}

/// What `class_def_id` is. **Since 0.11.1 a DefId is derived from the definition
/// itself** (upstream 5ee8dab2e), so Resolve and the tree the compile instantiates from
/// give a definition the same one: Drivetrain's Resistor is the same 64-bit id in both.
/// Before, the two trees numbered DefIds separately (149 here, 4070 at Resolve), and
/// this sentence said so; it would now be false (rebase, 2026-12-23).
fn def_note(id: u64) -> String {
    format!(
        "{id}: the definition this body copies, as a DefId. Rumoca derives a DefId from \
         the definition itself, so Resolve should give it the same number (Rumoca's \
         contract; HRW has not yet checked it on every specimen); source_scope names the \
         class."
    )
}

/// Build the view from Instantiate's value. `None` when it has no single root class
/// instance (a failed or partial compile).
pub fn build(instantiate: &Value, files: &SourceFiles) -> Option<Value> {
    let classes = instantiate["classes"].as_object()?;
    let components = instantiate["components"].as_object()?;
    let roots: Vec<&String> = classes
        .iter()
        .filter(|(_, c)| c["owner_component_id"].is_null())
        .map(|(id, _)| id)
        .collect();
    let [root] = roots.as_slice() else {
        return None;
    };

    // component id -> the class instance it owns; class id -> its members.
    let mut class_of: HashMap<u64, u64> = HashMap::new();
    for (id, class) in classes {
        if let (Some(owner), Ok(id)) = (class["owner_component_id"].as_u64(), id.parse()) {
            class_of.insert(owner, id);
        }
    }
    let mut members: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut by_path: HashMap<String, u64> = HashMap::new();
    for (id, component) in components {
        let Ok(id) = id.parse::<u64>() else { continue };
        if let Some(owner) = component["owner_class_id"].as_u64() {
            members.entry(owner).or_default().push(id);
        }
        if let Some(path) = qualified_name(&component["qualified_name"]) {
            by_path.insert(path, id);
        }
    }
    // A disabled component sits under the class instance of the component its path
    // extends, or under the root when it is a top-level part.
    let root_id: u64 = root.parse().ok()?;
    let mut disabled: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for path in instantiate["disabled_components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let parent = path.rsplit_once('.').map_or("", |(p, _)| p);
        let owner = if parent.is_empty() {
            Some(root_id)
        } else {
            by_path.get(parent).and_then(|c| class_of.get(c)).copied()
        };
        if let Some(owner) = owner {
            disabled.entry(owner).or_default().push(path.to_owned());
        }
    }

    let quote_equation = |equation: &Value| {
        let mut placed = files.place(&equation["span"]);
        placed["written_in"] = qualified_name(&equation["source_scope"])
            .map(|s| Value::String(last_segment(&s).to_owned()))
            .unwrap_or(Value::Null);
        placed
    };
    let quote_all = |list: &Value| -> Vec<Value> {
        list.as_array()
            .into_iter()
            .flatten()
            .map(quote_equation)
            .collect()
    };

    let mut class_out = serde_json::Map::new();
    for (id, class) in classes {
        let Ok(n) = id.parse::<u64>() else { continue };
        let connections: Vec<Value> = class["connections"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let mut placed = files.place(&c["span"]);
                placed["text"] = Value::Null; // the span covers a name, not the statement
                placed["a"] = qualified_name(&c["a"]).map_or(Value::Null, Value::String);
                placed["b"] = qualified_name(&c["b"]).map_or(Value::Null, Value::String);
                placed
            })
            .collect();
        let branches: Vec<Value> = class["parameter_branch_selections"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| files.place(&b["span"]))
            .collect();
        let imports: Vec<Value> = class["resolved_imports"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let count = |key: &str| class[key].as_array().map_or(0, Vec::len);
        class_out.insert(
            id.clone(),
            json!({
                "id": n,
                "path": qualified_name(&class["qualified_name"]).unwrap_or_default(),
                "owner": class["owner_component_id"],
                "def_id": class["class_def_id"],
                "scope": qualified_name(&class["source_scope"]),
                "imports": imports,
                "equations": quote_all(&class["equations"]),
                "initial_equations": quote_all(&class["initial_equations"]),
                "algorithms": count("algorithms"),
                "initial_algorithms": count("initial_algorithms"),
                "connections": connections,
                "branches": branches,
                "members": members.get(&n).cloned().unwrap_or_default(),
                "disabled": disabled.get(&n).cloned().unwrap_or_default(),
            }),
        );
    }

    let mut component_out = serde_json::Map::new();
    for (id, c) in components {
        let Ok(n) = id.parse::<u64>() else { continue };
        let path = qualified_name(&c["qualified_name"]).unwrap_or_default();
        let binding = expression_span(&c["binding"]).map(|span| {
            let mut placed = files.place(span);
            placed["from_modification"] = c["binding_from_modification"].clone();
            placed["in_declaration"] = in_declaration(&c["source_location"], span, files);
            placed
        });
        component_out.insert(
            id.clone(),
            json!({
                "id": n,
                "name": path.rsplit('.').next().unwrap_or(&path),
                "path": path,
                "type": c["type_name"],
                "owner": c["owner_class_id"],
                "class": class_of.get(&n),
                "primitive": c["is_primitive"],
                "variability": keyword(&c["variability"]),
                "causality": keyword(&c["causality"]),
                "flow": c["flow"],
                "connector": c["is_connector_type"],
                "protected": c["is_protected"],
                "declared": files.place(&c["source_location"]),
                "binding": binding,
            }),
        );
    }

    // **Why each value is what it is** (`reasons`, `no_equations`, `def_note`): computed
    // here, once, so the report and live HRW say the same sentences (Decision 20).
    for c in component_out.values_mut() {
        c["reasons"] = json!(reasons(c));
    }
    for class in class_out.values_mut() {
        let owner = class["owner"]
            .as_u64()
            .and_then(|id| component_out.get(&id.to_string()));
        if class["equations"].as_array().is_some_and(Vec::is_empty) {
            class["no_equations"] = json!(no_equations(class, owner));
        }
        class["def_note"] =
            crate::bridge::wide_id(&class["def_id"]).map_or(Value::Null, |id| json!(def_note(id)));
    }

    Some(json!({
        "hints": HINTS.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "root": root_id,
        "classes": class_out,
        "components": component_out,
    }))
}

/// The view's styles.
pub const INSTANCE_VIEW_CSS: &str = r#"
.instance-view { display: grid; grid-template-columns: minmax(16rem, 2fr) 3fr; gap: 1rem; margin: 0.5rem 0 1rem; align-items: start; }
.instance-view .iv-col { border: 1px solid #8884; border-radius: 6px; padding: 0.5rem 0.75rem; max-height: 80vh; overflow: auto; }
.instance-view .iv-title { font-weight: 600; margin-bottom: 0.4rem; }
.instance-view .iv-hint { font-size: 0.85em; opacity: 0.75; margin: 0.2rem 0 0.5rem; }
.instance-view .iv-tree details > summary { cursor: pointer; list-style: revert; }
.instance-view .iv-tree details > *:not(summary), .instance-view .iv-tree .iv-leaf { margin-left: 1.1rem; }
.instance-view .iv-node { cursor: pointer; }
.instance-view .iv-node.chosen .iv-name { outline: 2px solid #c96442; outline-offset: 1px; }
.instance-view .iv-name { font-weight: 600; margin-right: 0.4rem; }
.instance-view .iv-type, .instance-view .iv-dim { opacity: 0.6; font-size: 0.9em; }
.instance-view .disabled { opacity: 0.5; font-style: italic; }
.instance-view .iv-crumbs { font-size: 0.9em; margin-bottom: 0.5rem; }
.instance-view .iv-box { border: 1px solid #8886; border-radius: 6px; padding: 0.4rem 0.6rem; margin: 0.4rem 0; }
.instance-view .iv-box.iv-class { border-color: #c9644299; margin-left: 1.2rem; }
.instance-view .iv-head { font-weight: 600; }
.instance-view .iv-kind { font-family: monospace; font-size: 0.8em; opacity: 0.7; margin-left: 0.5rem; }
.instance-view dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.1rem 0.8rem; margin: 0.3rem 0; }
.instance-view dt { font-family: monospace; font-size: 0.85em; opacity: 0.75; }
.instance-view dd { margin: 0; }
.instance-view .iv-section { font-weight: 600; margin-top: 0.5rem; font-size: 0.9em; }
.instance-view .iv-row { display: flex; gap: 0.8rem; justify-content: space-between; padding: 0.1rem 0; border-bottom: 1px dotted #8883; }
.instance-view .iv-row code, .instance-view .iv-code { white-space: pre-wrap; }
.instance-view .iv-where { opacity: 0.65; font-size: 0.85em; white-space: nowrap; }
.instance-view .iv-mod { background: #c9644233; border-radius: 3px; padding: 0 0.3rem; font-size: 0.85em; }
"#;

/// The view's script: `window.hrwDrawInstanceView(box, view, model)`.
pub const INSTANCE_VIEW_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
  // Rumoca's own flag, by its own name. `extract_binding` (rumoca-eval-ast) sets it
  // when the binding comes from the modification environment, the modifiers applied
  // to this component from outside it. An extends clause's modifier is merged into the
  // inherited declaration first, so it counts as the declaration's own (R.T).
  function modBadge() {
    const b = el('span', 'iv-mod', 'binding_from_modification');
    b.title = window.hrwInstanceHints.modification_flag;
    return b;
  }
  // "OnePort, line 7", with the file's full path as its hover.
  function where(p) {
    if (!p || !p.file) return el('span', 'iv-where', 'file not known');
    const w = el('span', 'iv-where', p.line ? `${p.file}, line ${p.line}` : p.file);
    w.title = p.path || p.file;
    return w;
  }
  window.hrwDrawInstanceView = function (box, view, model) {
    box.classList.add('instance-view');
    window.hrwInstanceHints = view.hints;
    const comps = view.components, classes = view.classes;
    const left = el('div', 'iv-col iv-tree');
    const right = el('div', 'iv-col iv-card');
    box.append(left, right);
    left.append(el('div', 'iv-title', 'The instance tree'));
    left.append(el('div', 'iv-hint', view.hints.tree));
    const heads = new Map(); // component id (or 'root') -> its head in the tree

    // ---- the tree, built lazily as branches open ----
    function memberNodes(classId, into) {
      const cls = classes[classId];
      for (const id of cls.members) into.append(treeNode(comps[id]));
      for (const path of cls.disabled) {
        const leaf = el('div', 'iv-leaf');
        const head = el('span', 'iv-node disabled');
        head.append(el('span', 'iv-name', path.split('.').pop()), el('span', 'iv-dim', 'disabled'));
        leaf.append(head);
        into.append(leaf);
      }
    }
    function headFor(c) {
      const head = el('span', 'iv-node');
      head.dataset.id = c.id;
      head.append(el('span', 'iv-name', c.name), el('span', 'iv-type', c.type || ''));
      if (c.class !== null && c.class !== undefined) {
        const n = classes[c.class].equations.length;
        if (n) head.append(el('span', 'iv-dim', ' · ' + plural(n, 'equation', 'equations')));
      }
      head.addEventListener('click', (e) => { e.preventDefault(); choose(c.id); });
      heads.set(c.id, head);
      return head;
    }
    function treeNode(c) {
      const cls = c.class !== null && c.class !== undefined ? classes[c.class] : null;
      if (!cls || (!cls.members.length && !cls.disabled.length)) {
        const leaf = el('div', 'iv-leaf');
        leaf.append(headFor(c));
        return leaf;
      }
      const d = el('details');
      const s = el('summary');
      s.append(headFor(c));
      d.append(s);
      let built = false;
      d._fill = () => { if (!built) { built = true; memberNodes(c.class, d); } };
      d.addEventListener('toggle', () => { if (d.open) d._fill(); });
      return d;
    }
    const rootDetails = el('details');
    const rootSummary = el('summary');
    const rootHead = el('span', 'iv-node');
    rootHead.append(el('span', 'iv-name', model), el('span', 'iv-type', 'the model'));
    rootHead.addEventListener('click', (e) => { e.preventDefault(); choose('root'); });
    heads.set('root', rootHead);
    rootSummary.append(rootHead);
    rootDetails.append(rootSummary);
    memberNodes(view.root, rootDetails);
    rootDetails.open = true;
    left.append(rootDetails);

    // Open the tree down to a component so its head exists and shows.
    function revealInTree(id) {
      const chain = [];
      for (let c = comps[id]; c; ) {
        chain.unshift(c);
        const owner = classes[c.owner];
        c = owner && owner.owner !== null ? comps[owner.owner] : null;
      }
      for (const c of chain.slice(0, -1)) {
        const head = heads.get(c.id);
        const d = head && head.closest('details');
        if (d) { d._fill && d._fill(); d.open = true; }
      }
    }

    // ---- the card ----
    function link(text, target) {
      const a = el('a', 'iv-go', text);
      a.addEventListener('click', (e) => { e.preventDefault(); choose(target); });
      return a;
    }
    function facts(rows) {
      const dl = el('dl');
      for (const [k, v] of rows) {
        if (v === null || v === undefined || v === false || v === '') continue;
        dl.append(el('dt', null, k));
        const dd = el('dd');
        if (v instanceof Node) dd.append(v); else dd.textContent = String(v);
        dl.append(dd);
      }
      return dl;
    }
    function classBox(cls, isRoot) {
      const b = el('div', 'iv-box iv-class');
      const head = el('div', 'iv-head');
      head.append(isRoot ? `class instance ${cls.id}: ${model}’s own body`
                         : `class instance ${cls.id}: the class body made for ${cls.path}`);
      head.append(el('span', 'iv-kind', 'ClassInstanceData'));
      b.append(head);
      b.append(el('div', 'iv-hint', isRoot ? view.hints.root : view.hints.class));
      const imports = cls.imports.map((p) => Array.isArray(p) ? `${p[0]} = ${p[1]}` : JSON.stringify(p)).join(', ');
      b.append(facts([
        ['owner_component_id', isRoot ? 'none' : String(cls.owner)],
        ['class_def_id', cls.def_note],
        ['source_scope', cls.scope],
        ['resolved_imports', imports],
      ]));
      const section = (title, rows, draw) => {
        b.append(el('div', 'iv-section', `${title} (${rows.length})`));
        for (const r of rows) b.append(draw(r));
      };
      const quoted = (q) => {
        const row = el('div', 'iv-row');
        row.append(el('code', null, q.text === null || q.text === undefined ? '(source not readable)' : q.text));
        const w = where(q);
        if (q.written_in) w.textContent = `${q.written_in} · ` + w.textContent;
        row.append(w);
        return row;
      };
      section('equations', cls.equations, quoted);
      if (cls.no_equations) b.append(el('div', 'iv-hint', cls.no_equations));
      if (cls.initial_equations.length) section('initial_equations', cls.initial_equations, quoted);
      if (cls.algorithms) b.append(el('div', 'iv-section', `algorithms (${cls.algorithms})`));
      if (cls.initial_algorithms) b.append(el('div', 'iv-section', `initial_algorithms (${cls.initial_algorithms})`));
      if (cls.connections.length) section('connections', cls.connections, (c) => {
        const row = el('div', 'iv-row');
        row.append(el('code', null, `a: ${c.a}   b: ${c.b}`), where(c));
        return row;
      });
      if (cls.branches.length) {
        section('parameter_branch_selections', cls.branches, (q) => {
          const row = quoted(q);
          row.firstChild.textContent = 'a branch chosen on ' + row.firstChild.textContent;
          return row;
        });
      }
      section('members', cls.members.map((id) => comps[id]), (c) => {
        const row = el('div', 'iv-row');
        const left = el('span');
        left.append(link(c.name, c.id), ' ', el('span', 'iv-type', c.type || ''));
        if (c.variability) left.append(' ', el('span', 'iv-dim', c.variability));
        if (c.binding && c.binding.text) left.append(' = ', el('code', null, c.binding.text));
        if (c.binding && c.binding.from_modification) left.append(' ', modBadge());
        else if (c.binding && c.binding.in_declaration === false) left.append(' ', el('span', 'iv-dim', 'set outside its declaration'));
        row.append(left);
        // Where the binding is written says more than the flag: R.T's `T_ref` is
        // written in Resistor's extends clause, and the flag is false for it.
        if (c.binding) row.append(where(c.binding));
        else if (c.class !== null && c.class !== undefined) row.append(el('span', 'iv-where', `has class instance ${c.class}`));
        return row;
      });
      for (const path of cls.disabled) {
        const row = el('div', 'iv-row disabled');
        row.append(el('span', null, `${path.split('.').pop()}: disabled, its condition is false (disabled_components)`));
        b.append(row);
      }
      return b;
    }
    function crumbs(id) {
      const out = el('div', 'iv-crumbs');
      out.append(link(model, 'root'));
      if (id === 'root') return out;
      const chain = [];
      for (let c = comps[id]; c; ) {
        chain.unshift(c);
        const owner = classes[c.owner];
        c = owner && owner.owner !== null ? comps[owner.owner] : null;
      }
      for (const c of chain) out.append(' › ', link(c.name, c.id));
      return out;
    }
    function choose(id) {
      for (const h of left.querySelectorAll('.iv-node.chosen')) h.classList.remove('chosen');
      if (id !== 'root') revealInTree(id);
      const head = heads.get(id);
      if (head) head.classList.add('chosen');
      right.replaceChildren(crumbs(id));
      if (id === 'root') {
        right.append(classBox(classes[view.root], true));
        return;
      }
      const c = comps[id];
      const b = el('div', 'iv-box iv-comp');
      const h = el('div', 'iv-head');
      h.append(`component instance ${c.id}: ${c.path}`, el('span', 'iv-kind', 'InstanceData'));
      b.append(h);
      b.append(el('div', 'iv-hint', view.hints.component));
      const ownerClass = classes[c.owner];
      const ownerLink = ownerClass
        ? link(`${c.owner} (${ownerClass.owner === null ? model + '’s body' : 'the body made for ' + ownerClass.path})`,
               ownerClass.owner === null ? 'root' : ownerClass.owner)
        : String(c.owner);
      let binding = null;
      if (c.binding) {
        binding = el('span');
        binding.append(el('code', null, c.binding.text === null || c.binding.text === undefined ? '(source not readable)' : c.binding.text), ' ', where(c.binding));
        if (c.binding.from_modification) binding.append(' ', modBadge());
      }
      b.append(facts([
        ['type_name', c.type],
        ['declared', where(c.declared)],
        ['owner_class_id', ownerLink],
        ['variability', c.variability],
        ['causality', c.causality],
        ['flow', c.flow ? 'true' : null],
        ['is_connector_type', c.connector ? 'true' : null],
        ['is_protected', c.protected ? 'true' : null],
        ['binding', binding],
      ]));
      for (const why of c.reasons) b.append(el('div', 'iv-hint iv-why', why));
      if (c.class !== null && c.class !== undefined) {
        b.append(classBox(classes[c.class], false));
      } else {
        b.append(el('div', 'iv-hint', c.primitive ? view.hints.primitive : view.hints.no_class));
      }
      right.append(b);
      if (head) {
        const col = head.closest('.iv-col');
        const offset = head.getBoundingClientRect().top - col.getBoundingClientRect().top;
        if (offset < 0 || offset > col.clientHeight - 20) col.scrollTop += offset - 40;
      }
    }
    box._chooseInstance = choose;
    choose('root');
  };
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn qn(path: &str) -> Value {
        json!({ "parts": path.split('.').map(|p| json!([p, []])).collect::<Vec<_>>() })
    }

    const MODEL: &str = "model M\n  Resistor R(R = 0.5);\nend M;\n";
    const LIB: &str =
        "model Resistor\n  parameter Real R = 1;\n  Real v;\nequation\n  v = R*2;\nend Resistor;\n";

    /// The model `M` holding `R`, whose Resistor body has one equation, a member `R.R`
    /// bound by a modification in the model's own file, `R.v`, and a disabled heat port.
    fn fixture() -> (Value, SourceFiles) {
        let eq_at = LIB.find("v = R*2").unwrap();
        let mod_at = MODEL.find("0.5").unwrap();
        let default_at = LIB.find("= 1").unwrap() + 2;
        let instantiate = json!({
            "classes": {
                "1": { "owner_component_id": null, "qualified_name": { "parts": [] },
                       "equations": [], "connections": [] },
                "16": {
                    "owner_component_id": 15, "qualified_name": qn("R"), "class_def_id": 149,
                    "source_scope": qn("Lib.Resistor"),
                    "resolved_imports": [["SI", "Modelica.Units.SI"]],
                    "equations": [{
                        "equation": {}, "source_scope": qn("Lib.Resistor"),
                        "span": { "source": 2, "start": eq_at, "end": eq_at + 7 }
                    }],
                    "connections": [], "parameter_branch_selections": []
                }
            },
            "components": {
                "15": { "owner_class_id": 1, "qualified_name": qn("R"), "type_name": "Resistor",
                        "variability": "Empty", "causality": "Empty", "is_primitive": false,
                        "source_location": { "source": 1, "start": 10, "end": 18 } },
                "17": { "owner_class_id": 16, "qualified_name": qn("R.R"), "type_name": "Real",
                        "variability": { "Parameter": {} }, "causality": "Empty", "is_primitive": true,
                        "binding_from_modification": true,
                        "binding": { "Terminal": { "span": { "source": 1, "start": mod_at, "end": mod_at + 3 } } },
                        "source_location": { "source": 2, "start": 17, "end": 33 } },
                "18": { "owner_class_id": 16, "qualified_name": qn("R.v"), "type_name": "Real",
                        "variability": "Empty", "causality": "Empty", "is_primitive": true,
                        "source_location": { "source": 2, "start": 40, "end": 47 } },
                "19": { "owner_class_id": 16, "qualified_name": qn("R.d"), "type_name": "Real",
                        "variability": { "Parameter": {} }, "causality": "Empty", "is_primitive": true,
                        "binding_from_modification": false,
                        "binding": { "Terminal": { "span": { "source": 2, "start": default_at, "end": default_at + 1 } } },
                        "source_location": { "source": 2, "start": 17, "end": 33 } }
            },
            "disabled_components": ["R.heatPort"]
        });
        let files = SourceFiles::from_texts(&[
            (1, "hrw/specimens/M.mo", MODEL),
            (2, "lib/Resistor.mo", LIB),
        ]);
        (instantiate, files)
    }

    /// **Every fact is a field or a quoted span**: the equation's text is the source's
    /// own bytes and names the class that wrote it; `R.R`'s binding is quoted from the
    /// model's file, with its line, and marked as a modification; the disabled heat
    /// port sits under `R`'s class instance; a built-in type owns no class instance.
    #[test]
    fn the_view_quotes_what_the_spans_point_at() {
        let (instantiate, files) = fixture();
        let view = build(&instantiate, &files).expect("one root");
        assert_eq!(view["root"], 1);
        let class = &view["classes"]["16"];
        assert_eq!(class["owner"], 15);
        assert_eq!(class["equations"][0]["text"], "v = R*2");
        assert_eq!(class["equations"][0]["written_in"], "Resistor");
        assert_eq!(class["equations"][0]["file"], "Resistor.mo");
        assert_eq!(class["equations"][0]["line"], 5);
        assert_eq!(class["members"], json!([17, 18, 19]));
        assert_eq!(class["disabled"], json!(["R.heatPort"]));
        assert_eq!(view["classes"]["1"]["members"], json!([15]));

        let r = &view["components"]["15"];
        assert_eq!(r["class"], 16);
        assert_eq!(r["declared"]["file"], "M.mo");
        assert_eq!(r["declared"]["line"], 2);
        let rr = &view["components"]["17"];
        assert_eq!(rr["variability"], "parameter");
        assert_eq!(rr["binding"]["text"], "0.5");
        assert_eq!(rr["binding"]["line"], 2);
        assert_eq!(rr["binding"]["file"], "M.mo");
        assert_eq!(rr["binding"]["from_modification"], true);
        assert_eq!(
            rr["binding"]["in_declaration"], false,
            "written in another file"
        );
        let d = &view["components"]["19"]["binding"];
        assert_eq!(d["text"], "1");
        assert_eq!(d["in_declaration"], true, "the declaration's own default");
        assert!(
            rr["class"].is_null(),
            "a built-in type has no class instance"
        );
        assert!(view["components"]["18"]["binding"].is_null());
    }

    /// **A binding is the declaration's own default only within its statement**: after
    /// the declaration starts, before any `;`. Past a `;`, before the declaration, or
    /// in another file, it was written elsewhere.
    #[test]
    fn a_default_is_a_binding_in_the_declarations_own_statement() {
        let files = SourceFiles::from_texts(&[(2, "lib/Resistor.mo", LIB)]);
        let decl = json!({ "source": 2, "start": 17 });
        let at = |text: &str| json!({ "source": 2, "start": LIB.find(text).unwrap() });
        assert_eq!(in_declaration(&decl, &at("1;"), &files), true);
        assert_eq!(
            in_declaration(&decl, &at("R*2"), &files),
            false,
            "past a `;`"
        );
        assert_eq!(
            in_declaration(&decl, &at("model"), &files),
            false,
            "before it"
        );
        assert_eq!(
            in_declaration(&decl, &json!({ "source": 3, "start": 0 }), &files),
            false,
            "another file"
        );
        let unknown = SourceFiles::default();
        assert!(in_declaration(&decl, &at("1;"), &unknown).is_null());
    }

    /// **A file whose bytes are not the ones the spans measured is named, not quoted**,
    /// and a span into an unknown file says so rather than guessing.
    #[test]
    fn a_changed_or_unknown_file_is_not_quoted() {
        let dir = std::env::temp_dir().join(format!("hrw-iv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mo"), "model A end A;").unwrap();
        let dae = json!({ "source_map": { "files": [
            { "source_id": "7", "file": "a.mo", "content_bytes": 14 },
            { "source_id": "8", "file": "a.mo", "content_bytes": 99 },
        ] } });
        let files = SourceFiles::from_dae(&dae, &dir);
        let good = files.place(&json!({ "source": 7, "start": 6, "end": 7 }));
        assert_eq!(good["text"], "A");
        let stale = files.place(&json!({ "source": 8, "start": 6, "end": 7 }));
        assert_eq!(stale["file"], "a.mo");
        assert!(stale["text"].is_null(), "a length mismatch is not quoted");
        assert!(files.place(&json!({ "source": 9 }))["file"].is_null());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **The page draws the anatomy of what is clicked**, in real Chromium: it opens on
    /// the root's body; clicking `R` in the tree shows its component instance, the class
    /// instance it owns with the quoted equation, and `R.R` marked as from a
    /// modification; clicking `R.R` there shows its binding and that it has no class
    /// instance. Must-fire: a card that drew nothing leaves these empty.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn clicking_a_part_draws_its_anatomy() {
        let (instantiate, files) = fixture();
        let view = build(&instantiate, &files).unwrap();
        let page = format!(
            "<!doctype html><html><head><style>{INSTANCE_VIEW_CSS}</style></head><body><div id=\"v\"></div>\
             <script type=\"application/json\" id=\"d\">{}</script><script>{INSTANCE_VIEW_JS}</script></body></html>",
            view.to_string().replace('<', "\\u003c")
        );
        let driver = r#"<script>
          window.onerror = (m) => { document.getElementById('test-result').textContent = JSON.stringify({ error: String(m) }); };
          const box = document.getElementById('v');
          window.hrwDrawInstanceView(box, JSON.parse(document.getElementById('d').textContent), 'M');
          const card = () => box.querySelector('.iv-card');
          const out = {};
          out.first = card().querySelector('.iv-head').textContent;
          out.first_hints = Array.from(card().querySelectorAll('.iv-class > .iv-hint')).map((h) => h.textContent);
          const dd = (key) => { const dt = Array.from(card().querySelectorAll('dt')).find((d) => d.textContent === key);
            return dt ? dt.nextElementSibling.textContent : null; };
          box.querySelector('.iv-tree .iv-node[data-id="15"]').click();
          out.heads = Array.from(card().querySelectorAll('.iv-head')).map((h) => h.textContent);
          out.def_row = dd('class_def_id');
          out.equation = card().querySelector('.iv-class .iv-row code').textContent;
          out.where = card().querySelector('.iv-class .iv-row .iv-where').textContent;
          out.mod = Array.from(card().querySelectorAll('.iv-class .iv-row'))
            .filter((r) => r.querySelector('.iv-mod')).map((r) => r.querySelector('a').textContent);
          out.disabled = card().querySelector('.iv-row.disabled').textContent;
          Array.from(card().querySelectorAll('.iv-class a.iv-go')).find((a) => a.textContent === 'R').click();
          out.leaf_head = card().querySelector('.iv-head').textContent;
          out.leaf_binding = card().querySelector('.iv-comp dd code').textContent;
          out.leaf_note = card().querySelector('.iv-comp > .iv-hint:last-child').textContent;
          out.crumbs = card().querySelector('.iv-crumbs').textContent;
          out.leaf_why = Array.from(card().querySelectorAll('.iv-comp > .iv-why')).map((h) => h.textContent);
          out.chosen = Array.from(box.querySelectorAll('.iv-node.chosen')).map((n) => n.dataset.id);
          box._chooseInstance(18);
          out.v_why = Array.from(card().querySelectorAll('.iv-comp > .iv-why')).map((h) => h.textContent);
          box._chooseInstance(19);
          out.d_why = Array.from(card().querySelectorAll('.iv-comp > .iv-why')).map((h) => h.textContent);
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
        assert!(
            out["first"]
                .as_str()
                .unwrap()
                .contains("M\u{2019}s own body"),
            "{}",
            out["first"]
        );
        assert_eq!(
            out["heads"],
            json!([
                "component instance 15: RInstanceData",
                "class instance 16: the class body made for RClassInstanceData"
            ])
        );
        assert_eq!(out["equation"], "v = R*2");
        assert_eq!(out["where"], "Resistor \u{b7} Resistor.mo, line 5");
        assert_eq!(out["mod"], json!(["R"]));
        assert!(
            out["disabled"]
                .as_str()
                .unwrap()
                .starts_with("heatPort: disabled")
        );
        assert_eq!(out["leaf_head"], "component instance 17: R.RInstanceData");
        assert_eq!(out["leaf_binding"], "0.5");
        assert!(
            out["leaf_note"]
                .as_str()
                .unwrap()
                .starts_with("No class instance: its type is built in"),
            "{}",
            out["leaf_note"]
        );
        assert_eq!(out["crumbs"], "M \u{203a} R \u{203a} R");
        assert_eq!(out["chosen"], json!(["17"]), "the tree follows the card");
        // Why each value is what it is, chosen by a rule on the fields.
        assert_eq!(
            out["first_hints"][1],
            "No equations are written in this class or in the classes it extends."
        );
        assert!(
            out["def_row"]
                .as_str()
                .unwrap()
                .starts_with("149: the definition this body copies, as a DefId."),
            "{}",
            out["def_row"]
        );
        assert_eq!(
            out["leaf_why"],
            json!([
                "Its value is set by a modification, written at M.mo, line 2 (binding_from_modification).",
                "A parameter: fixed before the simulation starts, so it is not an unknown of the system."
            ])
        );
        assert_eq!(
            out["v_why"],
            json!(["No binding: it is an unknown, which the equations must determine."])
        );
        assert_eq!(
            out["d_why"][0],
            "Its value is its declaration\u{2019}s own default."
        );
    }
}
