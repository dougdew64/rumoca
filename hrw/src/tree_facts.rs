//! **What a tree knows about its rows**, with no drawing: what a row says on hover, what
//! can be followed from it, which class it leads to, what the stage before it held.
//!
//! The tree renders any `serde_json::Value` and knows nothing about Rumoca's types
//! (charter §4.4). Everything it can say beyond the value itself arrives in
//! [`TreeOptions`], and the functions here combine the two.
//!
//! These lived in the egui tree (`crate::tree`) and in `App` until 2026-12-10. They were
//! moved unchanged, so that both windows ask the same functions and the answers outlive
//! egui. [`TreeSource`] gathers a compile's inputs to them, and [`visible_rows`] lists
//! the rows of a tree that is partly open; the GPUI window (`hrw/gpui`) uses both.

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

/// What the tree knows, and how it should present itself.
///
/// Bundled for the same reason as `TreeActions` — these would otherwise be
/// three more positional arguments on an already-long signature.
#[derive(Default, Clone, Copy)]
pub struct TreeOptions<'a> {
    /// Whether HRW is holding selected text, which decides if the row menu offers
    /// *"Point at selection"* beside *"Point at this node"*. See
    /// `TreeActions::point_at_selection` for why the item lives in this menu at all.
    pub holding_selection: bool,
    /// The identifier being tracked, highlighted wherever it is mentioned.
    pub tracked: Option<&'a str>,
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
    /// specimen. Lets "↪ Go to *Class*" work from a variable name, not only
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
    /// Scroll this node into view and open everything above it, for one frame.
    ///
    /// The "jump to the followed identifier" control. Set for a single frame:
    /// forcing the ancestors open also *stores* that state in egui, so once the
    /// jump has happened the headers stay open on their own and the user can
    /// collapse them again. Held longer, it would pin the scroll and take the
    /// headers out of the user's hands — the complaint that sank "Reveal
    /// identifiers" as a mode.
    pub jump_to: Option<&'a [Seg]>,
    /// The row a node link pointed at, washed in [`colors::JUMP_FILL`] so it is
    /// findable after the scroll.
    ///
    /// Distinct from `jump_to`, which lasts one frame and only scrolls. Highlighting on
    /// that alone would flash for a single frame; this outlives it.
    pub highlight: Option<&'a [Seg]>,
}

/// What a row *is*: its rendered equation, its field's documentation, and where it was
/// declared. Empty when nothing is known. [`row_hover`] adds what can be done with it.
pub fn row_documentation(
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

/// What a tree row's tooltip should say.
///
/// Three things, in decreasing generality, and the order matters: the field's
/// own Rumoca documentation first (it is what a reader most often wants), then
/// what a left-click will do, then what a right-click additionally offers.
///
/// **Appending rather than replacing** is the point. Discoverability must not
/// cost the documentation already there — field help is the app's fast, no-AI
/// tier, and burying it under interaction hints would trade a real answer for a
/// hint about how to ask for one.
///
/// Every row is left-clickable, so the "point at" line is unconditional. Only
/// rows naming a variable the model actually knows can be followed, so that
/// line depends on `trackable`.
pub(crate) fn row_hover(
    doc: Option<&String>,
    trackable: Option<&str>,
    declared_at: Option<u32>,
    equation: Option<&str>,
) -> String {
    let mut out = row_documentation(doc, declared_at, equation);
    out.push_str(crate::POINT_AT_HOVER);
    if let Some(name) = trackable {
        out.push_str(&format!(
            "\n\nRight-click to follow {name} through every stage."
        ));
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
        // Look up the numeric id in the def_index (populated by the worker from
        // Rumoca's resolver output). `as_u64()` returns None for non-number values.
        if let Some(info) = def_index.get(&scalar.as_u64()?) {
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
/// [`is_prose_field`]).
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
    def_index.get(&scalar.as_u64()?).map(DefInfo::label)
}

// Single O(N) pre-pass: collect pointers to every Value node that is an
// ancestor of a leaf matching `tracked`. During rendering, nodes in this
// set get `default_open(true)` so the path to the tracked identifier is
// fully expanded without re-running the subtree at every level.
pub(crate) fn collect_tracked_ancestors(
    value: &Value,
    tracked: &str,
    ancestors: &mut HashSet<*const Value>,
) -> bool {
    // `fold`, not `any`: `any` short-circuits at the first matching child, so
    // later siblings were never visited and their ancestors never recorded —
    // the tree opened the path to the *first* mention only. Every child must be
    // run for every path to be openable.
    let dominated = match value {
        Value::Object(map) => map.iter().fold(false, |found, (k, v)| {
            let here = if k == tracked {
                true
            } else if crate::identifier_index::is_prose_field(k) && matches!(v, Value::String(_)) {
                // A prose field's string is human text, not code — see
                // `is_prose_field`. Its contents must not drag the whole subtree
                // open as though the identifier were mentioned there.
                false
            } else {
                collect_tracked_ancestors(v, tracked, ancestors)
            };
            found || here
        }),
        Value::Array(arr) => arr.iter().fold(false, |found, v| {
            let here = collect_tracked_ancestors(v, tracked, ancestors);
            found || here
        }),
        Value::String(s) => {
            crate::identifier_index::same_variable(s, tracked)
                || crate::source_view::mentions_identifier(s, tracked)
        }
        _ => false,
    };
    if dominated {
        ancestors.insert(value as *const Value);
    }
    dominated
}

/// For each variable, the class that declares it — when that is not the
/// specimen.
///
/// A flattened name like `src.V` has no declaration in the specimen source:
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
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| def_index.get(&id))
            .filter(|info| matches!(info.kind, DefKind::Class))
            .map(|info| info.name.clone());
        if let Some(class) = class {
            out.insert(var.name.clone(), class);
        }
    }
    out
}

/// **The def index, only for the stage whose tree issued its ids** (found 2026-12-04).
/// `def_index` is built from the Resolve stage's tree, and the compile instantiates from
/// a tree with its own DefId numbering: in Drivetrain, Instantiate's `emf` is DefId 104
/// while Resolve's 104 is `src`. Handing the index to the Instantiate, Typecheck or
/// Flatten tree would label a DefId with another definition's name and send *Go to* to
/// the wrong class, in the inspector and in what the bridge publishes. So every other
/// stage gets none.
pub fn def_index_for(
    stage: Option<StageKind>,
    def_index: &BTreeMap<u64, DefInfo>,
) -> &BTreeMap<u64, DefInfo> {
    static NO_DEFS: BTreeMap<u64, DefInfo> = BTreeMap::new();
    if stage == Some(StageKind::Resolve) {
        def_index
    } else {
        &NO_DEFS
    }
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
pub(crate) fn mentions_tracked(key: &str, scalar: &Value, tracked: Option<&str>) -> bool {
    let (Some(tracked), Value::String(s)) = (tracked, scalar) else {
        return false;
    };
    !crate::identifier_index::is_prose_field(key)
        && (crate::identifier_index::same_variable(s, tracked)
            || crate::source_view::mentions_identifier(s, tracked))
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
        tracked: Option<&'a str>,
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
            ..Default::default()
        }
    }

    pub fn identifiers(&self) -> Option<&IdentifierIndex> {
        self.identifiers.as_ref()
    }

    pub fn declaring_classes(&self) -> &HashMap<String, String> {
        &self.declaring_classes
    }

    /// Every definition Resolve numbered, whatever the stage.
    pub fn definitions(&self) -> &BTreeMap<u64, DefInfo> {
        &self.def_index
    }

    pub fn def_index(&self, stage: StageKind) -> &BTreeMap<u64, DefInfo> {
        def_index_for(Some(stage), &self.def_index)
    }

    /// How many variables the model has that a tree can offer to follow.
    pub fn variable_count(&self) -> Option<usize> {
        self.known_variables.as_ref().map(HashSet::len)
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
        tracked: value.is_object() && opts.tracked == Some(key),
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
    /// Interaction hints must never cost the field documentation.
    ///
    /// The field help is HRW's fast, no-AI tier — the answer a reader most
    /// often wants. Replacing it with a hint about how to ask a question would
    /// trade a real answer for directions to one.
    #[test]
    fn row_hover_appends_to_field_help_rather_than_replacing_it() {
        let doc = "The variable's causality: input, output, or none.".to_owned();

        let with_doc = row_hover(Some(&doc), None, None, None);
        assert!(
            with_doc.starts_with(&doc),
            "documentation comes first: {with_doc}"
        );
        assert!(
            with_doc.contains("Point at"),
            "and the gesture is still named: {with_doc}"
        );

        // Every row is left-clickable, so the point-at line is unconditional.
        let bare = row_hover(None, None, None, None);
        assert!(bare.contains("Point at"), "{bare}");
        assert!(
            !bare.contains("Right-click"),
            "nothing to follow here: {bare}"
        );
        assert!(
            !bare.contains("Declared at"),
            "a row with no known declaration must not claim one: {bare}"
        );

        // **The declaration line, which is the whole point of the addition.**
        //
        // Doug could not relate a DAE tree node to the Modelica it came from, and
        // the DAE IR carries no locations at all — so this line is recovered by
        // *name* from the identifier index, which is built from Parse where the
        // locations survive.
        let located = row_hover(None, Some("w"), Some(7), None);
        assert!(
            located.contains("Declared at line 7"),
            "the origin must be stated, and stated first: {located}"
        );
        assert!(
            located.find("Declared at").unwrap() < located.find("Point at").unwrap(),
            "where it came from precedes what you can do with it: {located}"
        );

        // Only rows naming a known variable offer the second verb.
        let followable = row_hover(Some(&doc), Some("emf.phi"), None, None);
        assert!(followable.starts_with(&doc));
        assert!(followable.contains("Point at"));
        assert!(followable.contains("follow emf.phi"), "{followable}");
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
        let hover = row_hover(Some(&doc), None, None, Some("c[1] = h <= 0"));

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
        let plain = row_hover(Some(&doc), None, None, None);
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
        // Specimen-declared variables have no declaring *class* — the source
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

    #[test]
    fn collect_tracked_ancestors_finds_string_leaf() {
        let tree = json!({"a": {"b": "target"}});
        let mut set = HashSet::new();
        let found = collect_tracked_ancestors(&tree, "target", &mut set);
        assert!(found);
        assert!(set.contains(&(&tree as *const Value)));
    }

    #[test]
    fn collect_tracked_ancestors_finds_nested_match() {
        let inner = json!({"name": "h"});
        let tree = json!({"components": [inner]});
        let mut set = HashSet::new();
        let found = collect_tracked_ancestors(&tree, "h", &mut set);
        assert!(found);
        assert!(
            set.len() >= 2,
            "root and at least one intermediate should be in the set"
        );
    }

    #[test]
    fn collect_tracked_ancestors_returns_false_when_absent() {
        let tree = json!({"a": 1, "b": "other"});
        let mut set = HashSet::new();
        let found = collect_tracked_ancestors(&tree, "missing", &mut set);
        assert!(!found);
        assert!(set.is_empty());
    }

    #[test]
    fn collect_tracked_ancestors_matches_object_key() {
        let tree = json!({"h": 42});
        let mut set = HashSet::new();
        let found = collect_tracked_ancestors(&tree, "h", &mut set);
        assert!(found);
    }

    #[test]
    fn collect_tracked_ancestors_finds_mentions_lexically() {
        let mut set = HashSet::new();
        assert!(
            collect_tracked_ancestors(&json!({"eq": "der(h) - v"}), "h", &mut set),
            "`der(h) - v` mentions h"
        );
        // The point of using the lexer rather than a substring search: `h` is
        // part of `height`, not a mention of it.
        set.clear();
        assert!(
            !collect_tracked_ancestors(&json!({"eq": "height - v"}), "h", &mut set),
            "`height` is one identifier, not a mention of h"
        );
    }

    /// `Real h "height of h"` must not read as a use of `h`.
    ///
    /// The description is prose about the variable, not code referring to it,
    /// so tracking `h` must neither highlight it nor expand the path to it.
    #[test]
    fn collect_tracked_ancestors_ignores_prose_fields() {
        for field in crate::identifier_index::PROSE_FIELDS {
            let tree = json!({ *field: "height of h" });
            let mut set = HashSet::new();
            let found = collect_tracked_ancestors(&tree, "h", &mut set);
            assert!(
                !found,
                "{field} is prose; a name inside it is not a mention"
            );
            assert!(set.is_empty(), "{field} must not drag its ancestors open");
        }
    }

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

    /// The exclusion is by field, not by content — code-bearing strings must
    /// still match, or tracking stops working where it matters most.
    #[test]
    fn collect_tracked_ancestors_still_matches_code_fields() {
        let tree = json!({ "equation": "der(h) - v", "description": "height of h" });
        let mut set = HashSet::new();
        assert!(
            collect_tracked_ancestors(&tree, "h", &mut set),
            "the equation still mentions h even though the description is ignored"
        );
    }

    #[test]
    fn collect_tracked_ancestors_rejects_substring_in_key() {
        let tree = json!({"height": 1.0});
        let mut set = HashSet::new();
        let found = collect_tracked_ancestors(&tree, "h", &mut set);
        assert!(!found, "key 'height' should not match tracked 'h'");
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
        let file = crate::manifest_path!("specimens", "BouncingBall.mo");
        let message = crate::worker::compile_specimen(std::path::Path::new(file), Vec::new())
            .expect("no libraries to load");
        let Ok(compiled) = crate::compiled::Compiled::from_message(message) else {
            panic!("a compile");
        };
        let stage = StageKind::Dae;
        let value = compiled.stages.dae.value.as_ref().expect("a DAE");
        let opts = compiled.tree_options(stage, None);
        let help = crate::field_help::FieldHelp::load();
        let help = help.for_stage(stage);
        let def_index = compiled.trees.def_index(stage);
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
        let source = std::fs::read_to_string(file).expect("the specimen");
        let declared = source
            .lines()
            .nth(variable.line.expect("a line") as usize - 1);
        assert!(
            declared.is_some_and(|l| l.contains("Real h")),
            "{declared:?}"
        );
    }
}
