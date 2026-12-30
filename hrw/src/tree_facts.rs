//! **What a tree knows about its rows**, with no drawing: what a row says on hover, what
//! can be followed from it, which class it leads to, what the stage before it held.
//!
//! The tree renders any `serde_json::Value` and knows nothing about Rumoca's types
//! (charter §4.4). Everything it can say beyond the value itself arrives in
//! [`TreeOptions`], and the functions here combine the two.
//!
//! These lived in the egui window's tree and its app state until 2026-12-10. They were
//! moved unchanged, so that both windows asked the same functions and the answers outlived
//! egui (deleted 2026-12-11). [`TreeSource`] gathers a compile's inputs to them, and
//! [`visible_rows`] lists the rows of a tree that is partly open; the GPUI window
//! (`hrw/gpui`) uses both.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use crate::bridge::Seg;
use crate::equation_sheet::EquationSheet;
use crate::identifier_index::IdentifierIndex;
use crate::worker::{DefInfo, DefKind, StageBundle, StageKind, is_def_id_key};

/// A class's own resolved IR, opened from a tree row that names it
/// (`FromWorker::DefTree`).
pub struct ClassIr {
    /// Its qualified name.
    pub name: String,
    pub value: Value,
    /// The definitions it refers to, so that one can go on from here.
    pub definitions: BTreeMap<u64, DefInfo>,
}

/// What the tree knows about a stage's rows, bundled so the functions here take one
/// argument rather than six. [`TreeSource::options`] builds it.
#[derive(Default, Clone, Copy)]
pub struct TreeOptions<'a> {
    /// The identifiers being followed, highlighted wherever any is mentioned: one variable,
    /// or every instance of one declaration (2026-12-23). Empty when nothing is followed.
    pub tracked: &'a [String],
    /// Every variable name in the compiled model.
    ///
    /// **The ground truth for what is trackable.** The first attempt decided
    /// syntactically — any string shaped like a dotted identifier — which marked
    /// `causality: "None"`, `op: "Add"`, and `quantity: "Angle"` as trackable
    /// and offered to track them. Roughly half the marks were meaningless, and
    /// when everything is marked nothing is: that over-marking *was* the
    /// discoverability problem. A name is trackable when the model actually has
    /// a variable by that name, and nothing else will do.
    ///
    /// `None` (no successful compile yet) means nothing is offered — a wrong
    /// offer is worse than no offer.
    pub known_variables: Option<&'a HashSet<String>>,
    /// Variable name -> the class that declares it, when that is not the
    /// model. Lets "↪ Go to *Class*" work from a variable name, not only
    /// from a DefId field.
    pub declaring_classes: Option<&'a HashMap<String, String>>,
    /// Variable name -> the source line that declares it.
    ///
    /// **The bridge back to the Modelica**, and the only one available for stages
    /// downstream of Flatten: the DAE IR carries no `Location` at all (measured
    /// 2026-08-05 — 41 locations in Parse, 15 in Instantiate, 2 in Flatten, 0 in the
    /// DAE), so a node's origin has to be recovered by *name* from the identifier
    /// index, which is built from Parse where the locations still exist.
    ///
    /// `None` before a successful compile, exactly like `known_variables`: a wrong
    /// line is worse than no line, since it would send the reader to a declaration
    /// that is not the one on screen.
    pub variable_lines: Option<&'a HashMap<String, crate::identifier_index::IndexedVariable>>,
    /// Node path -> the source line that node came from.
    ///
    /// **The equation half of "where did this come from?"**, and deliberately keyed by
    /// *path* rather than by anything the tree would have to interpret. A variable is
    /// found by name; an equation has no name, only a position — and teaching this
    /// widget that `f_x[3]` is an equation would break the one rule it has kept since
    /// the charter (§4.4): **it renders any `serde_json::Value` and knows nothing
    /// about Rumoca types.**
    ///
    /// So the caller, which does know the DAE's shape, supplies the map;
    /// `equation_sheet` builds it with the same `describe_path` the tree uses, so the
    /// two formats agree by construction rather than by being kept in step.
    ///
    /// Empty for every stage but the DAE, which is also what keeps the per-row lookup
    /// cheap: no map, no path string built.
    pub path_lines: Option<&'a HashMap<String, u32>>,
    /// Node path -> that node's equation, rendered as Modelica text.
    ///
    /// **The same keying as `path_lines`, deliberately**, because it answers the same
    /// kind of question about the same kind of node and the mechanism was already here.
    /// An equation has no name, only a position, and this widget must go on knowing
    /// nothing about Rumoca types (charter §4.4).
    ///
    /// Doug, 2026-09-04, pointing at `conditions.equations_f_c[0]` — **99 lines of JSON,
    /// 10 levels deep, encoding `c[1] = h <= 0`**: *"might it be possible for the events
    /// stage tree to use the IR for each equation node to provide a complete,
    /// human-readable equation in a tooltip"*.
    ///
    /// The text is **HRW's rendering, not Rumoca's output** — Rumoca never emitted that
    /// string — so `row_hover` labels it. Built by `equation_text` from the typed IR while
    /// the worker still holds it, never re-derived from the JSON on screen.
    pub path_equations: Option<&'a crate::equation_text::Rendered>,
    // The egui window's `holding_selection`, `jump_to` and `highlight` went on
    // 2026-12-16: nothing read them after that window was deleted. The GPUI window
    // keeps its found and pointed-at rows itself (`hrw/gpui/src/tree_view.rs`).
}

/// What a row *is*: its rendered equation, its field's documentation, and where it was
/// declared. Empty when nothing is known. `row_hover` adds what can be done with it.
fn row_documentation(
    doc: Option<&String>,
    declared_at: Option<u32>,
    equation: Option<&str>,
) -> String {
    let mut out = String::new();
    // **The equation goes FIRST, above the field documentation.** For a node that is an
    // equation, `c[1] = h <= 0` is the answer and *"Condition equations: c := f_c(...)"*
    // is context for it. The 99-line node Doug pointed at on 2026-09-04 needed the one
    // line, not the category.
    //
    // **And it is labelled as a rendering.** Rumoca emitted an expression tree, never
    // this string; presenting HRW's pretty-printer output as though it came from the
    // compiler is the invented-content failure in tooltip dress, and *a derived view
    // declares that it is derived.*
    if let Some(eq) = equation {
        out.push_str("HRW rendering of this node:\n    ");
        out.push_str(eq);
        out.push_str("\n\n");
    }
    if let Some(doc) = doc {
        out.push_str(doc);
        out.push_str("\n\n");
    }
    // **Where this came from, before what you can do with it.**
    //
    // Doug, 2026-08-05, resuming the DAE lab: *"I'm not able to relate anything in
    // the DAE tree to the Modelica source from which the tree was derived."* He
    // reported it as a UI problem constrained by screen real estate; measuring found
    // the real cause is that **source locations decay through the pipeline** — 41 of
    // them in Parse, 15 in Instantiate, 2 in Flatten, **0 in the DAE**. No pane can
    // show what the data does not carry.
    //
    // But a *variable* is recoverable without any of that: the identifier index is
    // built from Parse, which still has every location, so the declaration line is a
    // **fixed fact known in advance** — which Charter Decision 8 says belongs on
    // screen rather than behind a question, and Decision 9 says is worth a tooltip
    // because a tooltip costs no attention and no real estate.
    //
    // **Equations are the half this cannot reach**, and they need `Location` carried
    // through flatten and DAE construction — a Rumoca change, logged separately.
    if let Some(line) = declared_at {
        out.push_str(&format!("Declared at line {line} of the model source.\n\n"));
    }
    out
}

// Check whether a scalar leaf is a DefId that resolves to a *class* definition.
// If so, return the class's fully-qualified Modelica name (e.g.,
// "Modelica.Mechanics.Rotational.Inertia") — this becomes the target of the menu's
// "↪ Go to <Class>" item. If the DefId resolves to something that isn't
// a class (a variable, a function), navigation doesn't apply and we return None.
pub(crate) fn nav_target(
    key: &str,
    scalar: &Value,
    def_index: &BTreeMap<u64, DefInfo>,
    opts: &TreeOptions<'_>,
) -> Option<String> {
    // Fields whose name ends with `_def_id` or similar carry DefIds.
    if is_def_id_key(key) {
        // Look up the id in the def_index (populated by the worker from Rumoca's
        // resolver output). A DefId is a decimal string in Rumoca's JSON since
        // 0.11.1, so it is read through `bridge::wide_id`.
        if let Some(info) = def_index.get(&crate::bridge::wide_id(scalar)?) {
            // Only class definitions are navigable — you can "go to" a class,
            // but not to a variable or built-in.
            return (info.kind == crate::worker::DefKind::Class).then(|| info.name.clone());
        }
        return None;
    }
    // A variable name is navigable too, when the model says which class
    // declares it: `src.V` goes to `src`'s type. Same menu item, same
    // navigation stack — the vocabulary stays consistent whether you found the
    // class through a DefId field or through the variable itself.
    let name = trackable_name(key, scalar, opts)?;
    opts.declaring_classes?
        .get(crate::identifier_index::strip_der(&name))
        .cloned()
}

/// The source line for a node, looked up by its path.
///
/// **Returns `None` immediately when there is no map**, which is the cheap path and
/// the common one: only the DAE stage supplies `path_lines`, so every other stage
/// pays a null check rather than a string build. `describe_path` allocates, and doing
/// it per row per frame across a large tree would be a real cost in the paint path.
pub(crate) fn path_line(path: &[Seg], opts: &TreeOptions<'_>) -> Option<u32> {
    let map = opts.path_lines?;
    if map.is_empty() {
        return None;
    }
    map.get(&crate::bridge::describe_path(path)).copied()
}

/// The rendered equation for a node, looked up by its path.
///
/// Same cheap-path discipline as [`path_line`]: no map or an empty one returns before
/// `describe_path` allocates, so the stages with nothing renderable pay a null check per
/// row rather than a string build.
pub(crate) fn path_equation<'a>(path: &[Seg], opts: &TreeOptions<'a>) -> Option<&'a str> {
    let map = opts.path_equations?;
    if map.is_empty() {
        return None;
    }
    map.get(&crate::bridge::describe_path(path))
}

/// The identifier a leaf names, if it names one.
///
/// Offered as "Follow …" in the row menu. Deliberately conservative: the tree
/// renders every string in the IR, most of which are not variable names, and a
/// Track action on a description or a file path would be noise that tracks
/// nothing.
///
/// Accepts a flat variable name — dot-separated identifier components, possibly
/// wrapped in `der(…)` — and nothing else. Prose fields are excluded for the
/// same reason they are excluded from tracked highlighting (see
/// [`crate::identifier_index::is_prose_field`]).
pub(crate) fn trackable_name(key: &str, value: &Value, opts: &TreeOptions<'_>) -> Option<String> {
    if crate::identifier_index::is_prose_field(key) {
        return None;
    }
    let Value::String(s) = value else { return None };
    let known = opts.known_variables?;
    let bare = crate::identifier_index::strip_der(s);
    (known.contains(bare) || known.contains(s.as_str())).then(|| s.clone())
}

// If this leaf is a `def_id`, `type_def_id`, or `base_def_id` field whose
// numeric value is in the def_index, return a human-readable label like
// "model Modelica.Mechanics.Rotational.Inertia". This annotation is displayed
// inline after the numeric value, turning opaque integers into meaningful names.
pub(crate) fn def_annotation(
    key: &str,
    scalar: &Value,
    def_index: &BTreeMap<u64, DefInfo>,
) -> Option<String> {
    if !is_def_id_key(key) {
        return None;
    }
    // `DefInfo::label` returns "kind name" (e.g., "model Inertia").
    def_index
        .get(&crate::bridge::wide_id(scalar)?)
        .map(DefInfo::label)
}

/// For each variable, the class that declares it — when that is not the
/// model.
///
/// A flattened name like `src.V` has no declaration in the model source:
/// `src` is a component of the model, and `V` is a parameter of *its* type,
/// `Modelica.Electrical.Analog.Sources.ConstantVoltage`. Without this, "where
/// did this come from?" had no answer for such names — most of a real model,
/// since most components are library instances.
///
/// ## What this resolves, and what it does not
///
/// Only the **first** path segment is resolved, against the model's own
/// components in the Resolve IR. For `src.V` that is exact: `V` really is
/// declared in `src`'s type. For a deeper name like `gear.flange_a.tau` it
/// yields `gear`'s type, which *contains* the declaration rather than being
/// it — resolving further would mean walking into library class IRs that are
/// only loaded on demand. The UI therefore says "component `src` is a …"
/// rather than "`V` is declared in …", which is true in both cases.
pub fn declaring_classes(
    stages: &StageBundle,
    def_index: &BTreeMap<u64, DefInfo>,
    sheet: Option<&EquationSheet>,
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let (Some(resolve), Some(sheet)) = (stages.get(StageKind::Resolve).value.as_ref(), sheet)
    else {
        return out;
    };
    let Some(components) = resolve.get("components").and_then(|c| c.as_object()) else {
        return out;
    };
    for var in &sheet.variables {
        let Some((head, _)) = var.name.split_once('.') else {
            continue;
        };
        let class = components
            .get(head)
            .and_then(|c| c.get("type_def_id"))
            .and_then(crate::bridge::wide_id)
            .and_then(|id| def_index.get(&id))
            .filter(|info| matches!(info.kind, DefKind::Class))
            .map(|info| info.name.clone());
        if let Some(class) = class {
            out.insert(var.name.clone(), class);
        }
    }
    out
}

/// The previous stage's IR, aligned to the *current* stage's tree root, for
/// the "changed by this stage" green highlight. `None` for Parse (no
/// previous). Where structures differ (e.g. Resolve's class tree vs the
/// Instantiate overlay) few paths align, so little highlights — as intended.
pub fn previous_value<'a>(
    stage: StageKind,
    stages: &'a StageBundle,
    model: Option<&str>,
) -> Option<&'a Value> {
    match stage {
        StageKind::Parse => None,
        // Parse's root is the StoredDefinition; the class is under classes.<model>.
        StageKind::Resolve => stages.parse.value.as_ref()?.get("classes")?.get(model?),
        StageKind::Instantiate => stages.resolve.value.as_ref(),
        StageKind::Typecheck => stages.instantiate.value.as_ref(),
        StageKind::Flatten => stages.typecheck.value.as_ref(),
        // **No diff for DAE.** Its predecessor is the flat model, whose
        // shape shares almost no paths with the DAE's partitioned form —
        // the highlight would light up everything and mean nothing. The
        // interesting comparison is not path-wise; it is the partition
        // itself, which is what the stage exists to show.
        StageKind::Dae => None,
        // Transform records, not IR — no path-aligned prior.
        StageKind::Simplify => None,
        // The structural report is a different shape from the flat model —
        // no path-aligned previous, so nothing to highlight.
        StageKind::Structural => None,
        // Diff the reduced report against the raw one: for an already-index-1
        // model they're identical (nothing highlights); for a reduced
        // high-index model the raw report is absent (it was singular).
        StageKind::IndexReduction => stages.structural.value.as_ref(),
        // Initialization's pins are their own shape — no path-aligned prior.
        StageKind::Initialization => None,
        // The event partitions are their own shape — no path-aligned prior.
        StageKind::Events => None,
        // The SolveModel is a different shape from the DAE — no path-aligned prior.
        StageKind::SolveLowering => None,
        // Simulation is a plot, not IR — no tree, no prior.
        StageKind::Simulation => None,
    }
}

/// **Does this scalar mention the followed variable?** Prose fields are excluded: a name
/// occurring inside human-written text is a coincidence, not a mention.
pub(crate) fn mentions_tracked(key: &str, scalar: &Value, tracked: &[String]) -> bool {
    let Value::String(s) = scalar else {
        return false;
    };
    !crate::identifier_index::is_prose_field(key)
        && tracked.iter().any(|tracked| {
            crate::identifier_index::same_variable(s, tracked)
                || crate::source_view::mentions_identifier(s, tracked)
        })
}

/// What one compile tells its trees, beyond the values themselves.
pub struct TreeSource {
    known_variables: Option<HashSet<String>>,
    declaring_classes: HashMap<String, String>,
    identifiers: Option<IdentifierIndex>,
    def_index: BTreeMap<u64, DefInfo>,
}

impl TreeSource {
    pub fn new(
        stages: &StageBundle,
        sheet: Option<&EquationSheet>,
        identifiers: Option<IdentifierIndex>,
        def_index: BTreeMap<u64, DefInfo>,
    ) -> Self {
        Self {
            known_variables: sheet.map(|s| s.variables.iter().map(|v| v.name.clone()).collect()),
            declaring_classes: declaring_classes(stages, &def_index, sheet),
            identifiers,
            def_index,
        }
    }

    /// The options for one stage's tree. **Each stage gets its own line map, or none**:
    /// Flatten numbers equations differently from the DAE, so one shared map would
    /// resolve confidently and wrongly. The renderings travel on the stage they describe.
    pub fn options<'a>(
        &'a self,
        stage: StageKind,
        stages: &'a StageBundle,
        sheet: Option<&'a EquationSheet>,
        tracked: &'a [String],
    ) -> TreeOptions<'a> {
        TreeOptions {
            tracked,
            known_variables: self.known_variables.as_ref(),
            declaring_classes: Some(&self.declaring_classes),
            variable_lines: self.identifiers.as_ref().map(|i| &i.variables),
            path_lines: sheet.and_then(|s| match stage {
                StageKind::Dae => Some(&s.node_lines),
                StageKind::Flatten => Some(&s.flat_node_lines),
                _ => None,
            }),
            path_equations: Some(&stages.get(stage).rendered),
        }
    }

    pub fn identifiers(&self) -> Option<&IdentifierIndex> {
        self.identifiers.as_ref()
    }

    pub fn declaring_classes(&self) -> &HashMap<String, String> {
        &self.declaring_classes
    }

    /// **What each DefId names, in any stage's tree.** Built from the Resolve stage's tree.
    /// Rumoca derives a DefId from the declaration itself (since 0.11.1), so a later stage's
    /// ids mean the same: `a_def_id_names_one_declaration_in_every_stage`. An id Resolve's
    /// tree does not hold (a library's) has no entry.
    pub fn definitions(&self) -> &BTreeMap<u64, DefInfo> {
        &self.def_index
    }
}

/// What a row holds, which decides its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// An object or an array: it opens.
    Branch {
        open: bool,
    },
    Null,
    /// A number or a boolean.
    Plain,
    Text,
}

/// One row of a tree, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The node's address from the stage's root; its length is the row's depth.
    pub path: Vec<Seg>,
    pub key: String,
    pub kind: RowKind,
    /// The value, or a branch's size: `{5}` fields, `[3]` items.
    pub text: String,
    /// What a definition's number stands for, such as `model Modelica…Inertia`.
    pub annotation: Option<String>,
    /// The stage before this one held something else here.
    pub changed: bool,
    /// Mentions the followed variable.
    pub tracked: bool,
    /// Names a variable of the model, so it can be followed.
    pub followable: bool,
}

/// **The rows a partly open tree shows**, top to bottom. Only open branches are entered,
/// so a tree of a hundred thousand nodes costs what its visible rows cost.
pub fn visible_rows(
    label: &str,
    value: &Value,
    prev: Option<&Value>,
    def_index: &BTreeMap<u64, DefInfo>,
    opts: &TreeOptions<'_>,
    open: &HashSet<Vec<Seg>>,
) -> Vec<Row> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    add_rows(
        label, value, prev, def_index, opts, open, &mut path, &mut out,
    );
    out
}

#[allow(clippy::too_many_arguments)]
fn add_rows(
    key: &str,
    value: &Value,
    prev: Option<&Value>,
    def_index: &BTreeMap<u64, DefInfo>,
    opts: &TreeOptions<'_>,
    open: &HashSet<Vec<Seg>>,
    path: &mut Vec<Seg>,
    out: &mut Vec<Row>,
) {
    let size = match value {
        Value::Object(map) => Some(format!("{{{}}}", map.len())),
        Value::Array(items) => Some(format!("[{}]", items.len())),
        _ => None,
    };
    let Some(size) = size else {
        out.push(Row {
            path: path.clone(),
            key: key.to_owned(),
            kind: match value {
                Value::Null => RowKind::Null,
                Value::String(_) => RowKind::Text,
                _ => RowKind::Plain,
            },
            text: leaf_text(value),
            annotation: def_annotation(key, value, def_index),
            changed: prev.is_some_and(|p| p != value),
            tracked: mentions_tracked(key, value, opts.tracked),
            followable: trackable_name(key, value, opts).is_some(),
        });
        return;
    };
    let is_open = open.contains(path);
    out.push(Row {
        path: path.clone(),
        key: key.to_owned(),
        kind: RowKind::Branch { open: is_open },
        text: size,
        annotation: None,
        changed: false,
        tracked: value.is_object() && opts.tracked.iter().any(|t| t == key),
        followable: false,
    });
    if !is_open {
        return;
    }
    let mut child = |seg: Seg, key: &str, value: &Value, prev: Option<&Value>| {
        path.push(seg);
        add_rows(key, value, prev, def_index, opts, open, path, out);
        path.pop();
    };
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                child(Seg::Key(k.clone()), k, v, prev.and_then(|p| p.get(k)));
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let prev = prev.and_then(|p| p.get(i));
                child(Seg::Index(i), &i.to_string(), v, prev);
            }
        }
        _ => {}
    }
}

/// A scalar as a tree shows it: text in quotes.
fn leaf_text(scalar: &Value) -> String {
    match scalar {
        Value::String(s) => format!("{s:?}"),
        other => other.to_string(),
    }
}

/// What can be said about, and done with, one row. Looked up when a row is hovered or
/// right-clicked, not for every row drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct RowDetails {
    /// [`row_documentation`]; empty when nothing is known.
    pub documentation: String,
    /// The row as text, for *Copy*.
    pub text: String,
    /// The class *Go to* opens.
    pub class: Option<String>,
    /// The variable *Follow* follows.
    pub follow: Option<String>,
    /// Where it was declared or written: a line of the model's source, from 1.
    pub line: Option<u32>,
}

pub fn row_details(
    row: &Row,
    root: &Value,
    def_index: &BTreeMap<u64, DefInfo>,
    field_help: &HashMap<String, String>,
    opts: &TreeOptions<'_>,
) -> Option<RowDetails> {
    let mut value = root;
    for seg in &row.path {
        value = seg.get_in(value)?;
    }
    let is_branch = matches!(row.kind, RowKind::Branch { .. });
    let follow = trackable_name(&row.key, value, opts);
    let declared = follow.as_deref().and_then(|name| {
        let lines = opts.variable_lines?;
        lines
            .get(name)
            .or_else(|| lines.get(crate::identifier_index::strip_der(name)))
            .map(|v| v.source_line)
    });
    let line = declared.or_else(|| is_branch.then(|| path_line(&row.path, opts)).flatten());
    let text = match (&row.annotation, is_branch) {
        (Some(label), _) => format!("{}: {}  \u{2192} {label}", row.key, row.text),
        (None, true) => format!("{} {}", row.key, row.text),
        (None, false) => format!("{}: {}", row.key, row.text),
    };
    Some(RowDetails {
        documentation: row_documentation(
            field_help.get(&row.key),
            line,
            path_equation(&row.path, opts),
        )
        .trim_end()
        .to_owned(),
        text,
        class: nav_target(&row.key, value, def_index, opts),
        follow,
        line,
    })
}

#[cfg(test)]
mod tests {
    /// The field's help comes first, and where the variable is declared is said only when
    /// it is known. The DAE carries no source locations, so that line comes by name from
    /// the identifier index, which is built from Parse.
    #[test]
    fn a_row_says_its_field_help_and_where_it_is_declared() {
        let doc = "The variable's causality: input, output, or none.".to_owned();
        let known = row_documentation(Some(&doc), Some(7), None);
        assert!(known.starts_with(&doc), "{known}");
        assert!(known.contains("Declared at line 7"), "{known}");
        let unknown = row_documentation(Some(&doc), None, None);
        assert!(!unknown.contains("Declared at"), "{unknown}");
        assert!(row_documentation(None, None, None).is_empty());
    }

    /// A rendered equation leads the tooltip, is labelled as HRW's, and displaces nothing.
    ///
    /// Three claims, and the middle one is the accuracy claim. Rumoca emitted an
    /// expression *tree*; the string `c[1] = h <= 0` is HRW's pretty-printer output, and
    /// presenting it unlabelled would be the invented-content failure in tooltip dress.
    ///
    /// **Placed after the preceding test's closing brace**, which is the rule this very
    /// addition broke on its first attempt: anchored on `#[test]`, it landed *below* the
    /// neighbour's doc comment and adopted it, leaving that test undocumented.
    /// `no_doc_block_gains_a_second_summary` caught it. Fourth instance on record.
    #[test]
    fn a_rendered_equation_leads_the_tooltip_and_says_whose_it_is() {
        let doc = "Condition equations: c := f_c(relation(v)) (MLS B.1d).".to_owned();
        let hover = row_documentation(Some(&doc), None, Some("c[1] = h <= 0"));

        assert!(
            hover.contains("c[1] = h <= 0"),
            "the equation is there: {hover:?}"
        );
        assert!(
            hover.contains("HRW rendering"),
            "and is marked as HRW's rendering rather than Rumoca's output: {hover:?}",
        );
        assert!(
            hover.find("c[1] = h <= 0") < hover.find(doc.as_str()),
            "the equation comes before the field's category, which is context for it",
        );
        assert!(hover.contains(&doc), "and the field help is not displaced");

        // Without a rendering the tooltip is exactly what it was — no empty section, no
        // stray label. Most nodes in most stages take this path.
        let plain = row_documentation(Some(&doc), None, None);
        assert!(
            !plain.contains("HRW rendering"),
            "no label with nothing to label"
        );
        assert!(plain.contains(&doc));
    }

    use super::*;
    use serde_json::json;

    // --- nav_target ---

    /// A variable name navigates to the class that declares it, using the same
    /// menu item as a DefId field — so "↪ Go to *Class*" means one thing
    /// whether you found the class through a DefId or through the variable.
    #[test]
    fn nav_target_resolves_a_variable_to_its_declaring_class() {
        let index = BTreeMap::new();
        let known: HashSet<String> = ["src.V"].iter().map(|s| (*s).to_owned()).collect();
        let declaring: HashMap<String, String> = [(
            "src.V".to_owned(),
            "Modelica.Electrical.Analog.Sources.ConstantVoltage".to_owned(),
        )]
        .into_iter()
        .collect();
        let opts = TreeOptions {
            known_variables: Some(&known),
            declaring_classes: Some(&declaring),
            ..Default::default()
        };

        assert_eq!(
            nav_target("name", &json!("src.V"), &index, &opts).as_deref(),
            Some("Modelica.Electrical.Analog.Sources.ConstantVoltage")
        );
        // A derivative resolves through its base variable.
        assert_eq!(
            nav_target("name", &json!("der(src.V)"), &index, &opts).as_deref(),
            Some("Modelica.Electrical.Analog.Sources.ConstantVoltage")
        );
        // Model-declared variables have no declaring *class* — the source
        // view is where they are found, not the navigation stack.
        assert!(nav_target("name", &json!("h"), &index, &opts).is_none());
    }

    #[test]
    fn nav_target_returns_none_for_non_def_id_key() {
        let index = BTreeMap::new();
        assert!(nav_target("name", &json!(42), &index, &TreeOptions::default()).is_none());
    }

    #[test]
    fn nav_target_returns_none_for_missing_id() {
        let index = BTreeMap::new();
        assert!(nav_target("type_def_id", &json!(999), &index, &TreeOptions::default()).is_none());
    }

    #[test]
    fn nav_target_returns_none_for_non_class() {
        let mut index = BTreeMap::new();
        index.insert(
            42,
            DefInfo {
                name: "someVar".into(),
                kind: crate::worker::DefKind::Definition,
                class_type: None,
                file_name: None,
                line: None,
            },
        );
        assert!(nav_target("def_id", &json!(42), &index, &TreeOptions::default()).is_none());
    }

    #[test]
    fn nav_target_returns_class_name() {
        let mut index = BTreeMap::new();
        index.insert(
            100,
            DefInfo {
                name: "Modelica.Mechanics.Rotational.Inertia".into(),
                kind: crate::worker::DefKind::Class,
                class_type: Some("model".into()),
                file_name: None,
                line: None,
            },
        );
        assert_eq!(
            nav_target("type_def_id", &json!(100), &index, &TreeOptions::default()).as_deref(),
            Some("Modelica.Mechanics.Rotational.Inertia"),
        );
        // And as Rumoca writes a DefId since 0.11.1: a decimal string.
        assert_eq!(
            nav_target(
                "type_def_id",
                &json!("100"),
                &index,
                &TreeOptions::default()
            )
            .as_deref(),
            Some("Modelica.Mechanics.Rotational.Inertia"),
        );
    }

    #[test]
    fn nav_target_works_for_base_def_id() {
        let mut index = BTreeMap::new();
        index.insert(
            7,
            DefInfo {
                name: "Base.Model".into(),
                kind: crate::worker::DefKind::Class,
                class_type: Some("model".into()),
                file_name: None,
                line: None,
            },
        );
        assert_eq!(
            nav_target("base_def_id", &json!(7), &index, &TreeOptions::default()).as_deref(),
            Some("Base.Model")
        );
    }

    #[test]
    fn nav_target_returns_none_for_non_numeric_value() {
        let mut index = BTreeMap::new();
        index.insert(
            1,
            DefInfo {
                name: "X".into(),
                kind: crate::worker::DefKind::Class,
                class_type: Some("model".into()),
                file_name: None,
                line: None,
            },
        );
        assert!(
            nav_target(
                "def_id",
                &json!("not a number"),
                &index,
                &TreeOptions::default()
            )
            .is_none()
        );
    }

    // --- def_annotation ---

    #[test]
    fn def_annotation_returns_none_for_non_def_key() {
        let index = BTreeMap::new();
        assert!(def_annotation("name", &json!(42), &index).is_none());
    }

    #[test]
    fn def_annotation_returns_label_for_class() {
        let mut index = BTreeMap::new();
        index.insert(
            55,
            DefInfo {
                name: "Modelica.SIunits.Angle".into(),
                kind: crate::worker::DefKind::Class,
                class_type: Some("type".into()),
                file_name: None,
                line: None,
            },
        );
        assert_eq!(
            def_annotation("type_def_id", &json!(55), &index).as_deref(),
            Some("type Modelica.SIunits.Angle"),
        );
    }

    #[test]
    fn def_annotation_returns_label_for_definition() {
        let mut index = BTreeMap::new();
        index.insert(
            10,
            DefInfo {
                name: "someComponent".into(),
                kind: crate::worker::DefKind::Definition,
                class_type: None,
                file_name: None,
                line: None,
            },
        );
        assert_eq!(
            def_annotation("def_id", &json!(10), &index).as_deref(),
            Some("someComponent"),
        );
    }

    // --- collect_tracked_ancestors ---

    /// Trackability is decided by the model, not by the shape of the string.
    ///
    /// The first implementation accepted anything that *looked* like a dotted
    /// identifier, which marked `causality: "None"`, `op: "Add"`, and
    /// `quantity: "Angle"` as trackable — roughly half the marks in a real IR
    /// were meaningless, and when everything is marked nothing is.
    #[test]
    fn trackable_name_requires_a_real_variable() {
        let known: HashSet<String> = ["h", "gear.flange_a.tau"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let opts = TreeOptions {
            known_variables: Some(&known),
            ..Default::default()
        };
        let s = |v: &str| json!(v);

        assert_eq!(trackable_name("name", &s("h"), &opts).as_deref(), Some("h"));
        assert_eq!(
            trackable_name("name", &s("gear.flange_a.tau"), &opts).as_deref(),
            Some("gear.flange_a.tau")
        );
        // A derivative of a known variable is trackable; `strip_der` reduces it.
        assert_eq!(
            trackable_name("name", &s("der(h)"), &opts).as_deref(),
            Some("der(h)")
        );

        // Identifier-shaped, but not variables of this model — these are the
        // ones the syntactic version wrongly offered.
        assert!(trackable_name("causality", &s("None"), &opts).is_none());
        assert!(trackable_name("op", &s("Add"), &opts).is_none());
        assert!(trackable_name("quantity", &s("Angle"), &opts).is_none());
        assert!(trackable_name("kind", &s("scalar"), &opts).is_none());

        // Prose is excluded even when it happens to name a variable.
        assert!(trackable_name("description", &s("h"), &opts).is_none());
        // Non-strings offer nothing to track.
        assert!(trackable_name("count", &json!(42), &opts).is_none());
    }

    /// With no compiled model there is no ground truth, so nothing is offered —
    /// a wrong offer is worse than no offer.
    #[test]
    fn trackable_name_offers_nothing_without_a_model() {
        let opts = TreeOptions::default();
        assert!(trackable_name("name", &json!("h"), &opts).is_none());
    }

    // --- header / header_tracked ---

    // --- visible_rows ---

    fn opened(paths: &[&[Seg]]) -> HashSet<Vec<Seg>> {
        paths.iter().map(|p| p.to_vec()).collect()
    }

    fn key(k: &str) -> Seg {
        Seg::Key(k.to_owned())
    }

    /// Only open branches show what is in them, in the value's own order, and every row
    /// carries the address of its node.
    #[test]
    fn rows_show_what_is_open() {
        let value = json!({ "b": [10, { "deep": true }], "a": null });
        let rows = |open: &HashSet<Vec<Seg>>| -> Vec<String> {
            visible_rows(
                "Root",
                &value,
                None,
                &BTreeMap::new(),
                &TreeOptions::default(),
                open,
            )
            .iter()
            .map(|r| format!("{}{} {}", "  ".repeat(r.path.len()), r.key, r.text))
            .collect()
        };
        assert_eq!(rows(&opened(&[])), ["Root {2}"]);
        let mut top = rows(&opened(&[&[]]));
        top.sort();
        assert_eq!(top, ["  a null", "  b [2]", "Root {2}"]);
        // An open branch inside a closed one stays out of sight.
        assert_eq!(rows(&opened(&[&[key("b")]])), ["Root {2}"]);
        let deep = rows(&opened(&[&[], &[key("b")], &[key("b"), Seg::Index(1)]]));
        assert!(deep.contains(&"      deep true".to_owned()), "{deep:?}");
    }

    /// Green means *this stage changed it*: a value the stage before held differently,
    /// not one it did not have.
    #[test]
    fn a_row_is_changed_when_the_last_stage_held_something_else() {
        let rows = visible_rows(
            "Root",
            &json!({ "same": 1, "set": 7, "new": 3 }),
            Some(&json!({ "same": 1, "set": null })),
            &BTreeMap::new(),
            &TreeOptions::default(),
            &opened(&[&[]]),
        );
        let changed: Vec<&str> = rows
            .iter()
            .filter(|r| r.changed)
            .map(|r| r.key.as_str())
            .collect();
        assert_eq!(changed, ["set"]);
    }

    /// **On a real compile**: a DAE equation's row says the equation, the line it was
    /// written on and its field's documentation; a variable's row can be followed and
    /// leads to its declaration.
    #[test]
    fn a_real_trees_rows_say_where_they_came_from() {
        let file = crate::manifest_path!("test-models", "BouncingBall.mo");
        let message = crate::worker::compile_file(std::path::Path::new(file), Vec::new())
            .expect("no libraries to load");
        let Ok(compiled) = crate::compiled::Compiled::from_message(message) else {
            panic!("a compile");
        };
        let stage = StageKind::Dae;
        let value = compiled.stages.dae.value.as_ref().expect("a DAE");
        let opts = compiled.tree_options(stage, &[]);
        let help = crate::field_help::FieldHelp::load();
        let help = help.for_stage(stage);
        let def_index = compiled.trees.definitions();
        // Open everything.
        let mut open = opened(&[&[]]);
        let rows = loop {
            let rows = visible_rows("DAE", value, None, def_index, &opts, &open);
            let before = open.len();
            open.extend(
                rows.iter()
                    .filter(|r| matches!(r.kind, RowKind::Branch { .. }))
                    .map(|r| r.path.clone()),
            );
            if open.len() == before {
                break rows;
            }
        };
        let details: Vec<RowDetails> = rows
            .iter()
            .map(|r| row_details(r, value, def_index, help, &opts).expect("every row has a node"))
            .collect();
        let equation = details
            .iter()
            .find(|d| d.documentation.contains("HRW rendering") && d.line.is_some())
            .expect("an equation knows its text and its line");
        assert!(equation.documentation.contains("Declared at line"));
        let variable = details
            .iter()
            .find(|d| d.follow.as_deref() == Some("h"))
            .expect("the height can be followed");
        let source = std::fs::read_to_string(file).expect("the test model");
        let declared = source
            .lines()
            .nth(variable.line.expect("a line") as usize - 1);
        assert!(
            declared.is_some_and(|l| l.contains("Real h")),
            "{declared:?}"
        );
    }

    /// `src.V` is not declared in the test model — it is a parameter of `src`'s
    /// type. Resolving the component gives the class that declares it, which
    /// turns "not declared in this model" into a navigable answer.
    #[test]
    fn declaring_classes_resolves_a_component_type() {
        use crate::equation_sheet::{ClassifiedVariable, EquationSheet};

        let stages = StageBundle {
            resolve: crate::worker::Stage::ok(serde_json::json!({
                "components": {
                    "src": { "type_def_id": 6005 },
                    "plain": { "type_def_id": 4047 },
                }
            })),
            ..Default::default()
        };
        let mut def_index = BTreeMap::new();
        def_index.insert(
            6005u64,
            DefInfo {
                name: "Modelica.Electrical.Analog.Sources.ConstantVoltage".to_owned(),
                kind: crate::worker::DefKind::Class,
                class_type: Some("model".to_owned()),
                file_name: None,
                line: None,
            },
        );
        // A non-class definition must not be offered as a declaring class.
        def_index.insert(
            4047u64,
            DefInfo {
                name: "Modelica.Units.SI.Voltage".to_owned(),
                kind: crate::worker::DefKind::Definition,
                class_type: None,
                file_name: None,
                line: None,
            },
        );

        let var = |name: &str| ClassifiedVariable {
            name: name.to_owned(),
            kind: "parameter",
            unit: None,
            description: None,
            start: None,
            derivative_evidence: None,
        };
        let sheet = EquationSheet {
            variables: vec![var("src.V"), var("plain.x"), var("h"), var("nosuch.y")],
            ..Default::default()
        };

        let map = crate::tree_facts::declaring_classes(&stages, &def_index, Some(&sheet));
        assert_eq!(
            map.get("src.V").map(String::as_str),
            Some("Modelica.Electrical.Analog.Sources.ConstantVoltage")
        );
        assert!(
            !map.contains_key("plain.x"),
            "a non-class DefId is not a declaring class"
        );
        assert!(
            !map.contains_key("h"),
            "an unqualified name has no component to resolve"
        );
        assert!(
            !map.contains_key("nosuch.y"),
            "unknown components resolve to nothing"
        );
    }

    /// Parse has no stage before it; Instantiate is compared with Resolve.
    #[test]
    fn the_stage_before_is_what_a_change_is_measured_from() {
        let stages = StageBundle {
            resolve: crate::worker::Stage::ok(serde_json::json!({})),
            ..Default::default()
        };
        assert!(previous_value(StageKind::Parse, &stages, None).is_none());
        assert!(previous_value(StageKind::Instantiate, &stages, None).is_some());
    }

    /// **A DefId names the declaration Resolve gave it, in every stage that carries it**,
    /// across every test model's committed traces: a part of a component reference spells the
    /// declaration its id is for. That is what lets the Instantiate, Typecheck, Flatten and
    /// DAE trees be labelled from Resolve's index. (Until 0.11.1 each tree had its own
    /// numbering, and labelling one from another's index named the wrong class.)
    #[test]
    fn a_def_id_names_one_declaration_in_every_stage() {
        /// Each object with an id and a name of its own.
        fn named(value: &Value, see: &mut impl FnMut(u64, &str)) {
            match value {
                Value::Object(fields) => {
                    let id = fields.get("def_id").and_then(crate::bridge::wide_id);
                    let name = ["ident", "name"]
                        .into_iter()
                        .find_map(|key| fields.get(key)?.as_str());
                    if let (Some(id), Some(name)) = (id, name) {
                        see(id, name);
                    }
                    fields.values().for_each(|v| named(v, see));
                }
                Value::Array(items) => items.iter().for_each(|v| named(v, see)),
                _ => {}
            }
        }
        /// Resolve's declarations: a component or class sits under its own name.
        fn declared(value: &Value, under: &str, into: &mut BTreeMap<u64, String>) {
            match value {
                Value::Object(fields) => {
                    if let Some(id) = fields.get("def_id").and_then(crate::bridge::wide_id)
                        && !fields.contains_key("ident")
                    {
                        let name = fields.get("name").and_then(|n| n["text"].as_str());
                        into.insert(id, name.unwrap_or(under).to_owned());
                    }
                    for (key, v) in fields {
                        declared(v, key, into);
                    }
                }
                Value::Array(items) => items.iter().for_each(|v| declared(v, under, into)),
                _ => {}
            }
        }
        let notebook = std::path::Path::new(crate::manifest_path!("docs", "test-model-notebook"));
        let mut agreed: BTreeMap<&str, usize> = BTreeMap::new();
        for model in std::fs::read_dir(notebook).unwrap().flatten() {
            let read = |stage: &str| -> Option<Value> {
                let file = model.path().join("trace").join(format!("{stage}.json"));
                serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
            };
            let Some(resolve) = read("resolve") else {
                continue;
            };
            let mut index = BTreeMap::new();
            declared(&resolve, "", &mut index);
            for stage in ["instantiate", "typecheck", "flatten", "dae"] {
                let Some(later) = read(stage) else { continue };
                named(&later, &mut |id, name| {
                    let Some(declaration) = index.get(&id) else {
                        return;
                    };
                    assert_eq!(declaration, name, "{:?}, {stage}: DefId {id}", model.path());
                    *agreed.entry(stage).or_default() += 1;
                });
            }
        }
        // Must-fire: hundreds of ids were compared, in more than one stage.
        assert!(agreed["instantiate"] > 300, "{agreed:?}");
        assert!(agreed.len() > 2, "{agreed:?}");
    }
}
