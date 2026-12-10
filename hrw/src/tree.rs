//! The generic serde-value tree inspector — the primary IR exploration widget.
//!
//! ## Design decision (Charter §4.4 / Decision 6)
//!
//! Instead of building a bespoke tree widget for each compiler phase (one for
//! the parsed AST, another for resolved IR, etc.), there is ONE generic tree
//! that renders *any* `serde_json::Value`. Every Rumoca IR type implements
//! `serde::Serialize`, so we convert each phase's output to a `Value` and
//! hand it to this tree. The tree knows nothing about Rumoca types — it just
//! renders JSON objects as collapsible nodes, arrays as indexed lists, and
//! scalars as colored leaves.
//!
//! **Why `serde_json::Value`?** It is the "universal IR" — any Rust struct
//! that derives `Serialize` can be converted to it via `serde_json::to_value`.
//! This means the tree inspector automatically supports new IR types and new
//! compiler phases without any code changes.
//!
//! ## Click/capture flow
//!
//! Every row in the tree is interactive. Nothing here asks anything — the tree
//! records *what the user acted on* into [`TreeActions`], the app turns that
//! into a bridge focus file (see `bridge.rs`), and the user asks their actual
//! question in the Claude Code chat.
//!
//! - **Left-click** a row to point at it — recording the node's *key-path*, its
//!   address from the stage root, like `components.inertia.type_def_id`.
//! - **Right-click** opens a context menu: Point at, Follow (for names the model
//!   knows), Show-in-debugger, **↪ Go to *Class*** (for DefId fields *and* for
//!   variable names, via `TreeOptions::declaring_classes`), and Copy-text.
//!
//! Inputs the tree needs — what is tracked, which names are real variables, how
//! to expand — arrive as [`TreeOptions`]. Both are bundles rather than long
//! parameter lists; see their docs for why.
//!
//! **Vocabulary note:** the user-facing verbs are "Point at" and "Follow"
//! (renamed 2026-07-28). The code's nouns — `TreeActions::capture`,
//! `TreeActions::track`, `focus.json` — deliberately stay, because they are
//! also the wire format Claude reads, and renaming a protocol buys nothing.
//! Expect the two vocabularies to differ here; that is intended, not drift.
//!
//! The key-path is accumulated as the recursive run descends: each level
//! pushes its segment (`Seg::Key` or `Seg::Index`) onto a `Vec<Seg>` path,
//! and pops it when returning. This keeps the tree entirely type-agnostic
//! while still giving Claude an exact JSON-path address.
//!
//! ## Cross-stage diff highlighting
//!
//! The `prev` parameter carries the *previous* stage's IR at the same path.
//! When a leaf value differs from `prev` (e.g., `def_id` going from `null`
//! to a real id between Parse and Resolve), it is painted green. This makes
//! it visually obvious what each compiler phase changed.

use std::collections::{BTreeMap, HashMap, HashSet};

use eframe::egui;
use serde_json::Value;

use crate::bridge::Seg;
pub use crate::tree_facts::TreeOptions;
use crate::tree_facts::{
    collect_tracked_ancestors, def_annotation, mentions_tracked, nav_target, path_equation,
    path_line, row_hover, trackable_name,
};
use crate::worker::DefInfo;

// Green highlight for values that changed from the previous stage.
// Using a fixed color rather than a theme color because the "changed" semantic
// is specific to the cross-stage diff and needs to stand out from normal text
// in both light and dark themes.
const CHANGED_COLOR: egui::Color32 = crate::colors::OK_GREEN;

/// What the user asked the tree to do this frame.
///
/// Bundled rather than passed as four separate `&mut Option<_>` out-parameters:
/// `tree_ui` was already at ten arguments and `node_ui` at thirteen, both under
/// `#[allow(clippy::too_many_arguments)]`, and adding `track` would have made a
/// transposable signature worse. Each field is `None` unless the user acted.
#[derive(Default)]
pub struct TreeActions {
    /// Left-click capture — the key-path of a node to explain.
    pub capture: Option<Vec<Seg>>,
    /// The menu's "↪ Go to *Class*" — a class name to navigate to.
    pub nav_to: Option<String>,
    /// "Show this being set" — the key-path to arm a breakpoint for.
    pub debug: Option<Vec<Seg>>,
    /// "Follow this identifier" — reverse tracking (idea #37) from any stage.
    pub track: Option<String>,
    /// **"Point at selection" — the reader wants the highlighted TEXT, not this node.**
    ///
    /// A tree row's own menu is the only menu a right-click in this pane can reach: wrapping
    /// the pane in a `pointing::region` was tried on 2026-09-22 and **the region menu never
    /// opened once**, because every right-click lands on a row. Worse, the row menu's "Point
    /// at" then answered a gesture meant for the selection by capturing the node — a silent
    /// substitution that looked like success in the Question Bar, since it updates either way.
    ///
    /// So the item belongs *in this menu*, beside the node one, rather than in a second menu
    /// that cannot be reached. Shown only when text is actually held, so the two appear
    /// together only when both are genuinely available.
    pub point_at_selection: bool,
    /// "Show in the Modelica source" — the 1-based line a variable is declared on.
    ///
    /// A *line* rather than a name, because the tree already resolved it: passing the
    /// name would make the app repeat a lookup the tree has just done, and give the
    /// two a chance to disagree about which declaration was meant.
    pub show_source_line: Option<u32>,
}

/// Render a `serde_json::Value` as a collapsible tree widget.
///
/// This is the top-level entry point. It creates an empty key-path and begins
/// the recursive descent into `node_ui`.
///
/// # Parameters
///
/// * `ui` — egui drawing context
/// * `root_label` — label shown at the tree's root node (e.g., the stage name)
/// * `value` — the IR to render, as a generic JSON value
/// * `prev` — the previous stage's IR for diff highlighting (`None` if no
///   previous stage exists, e.g., for Parse which is the first stage)
/// * `actions` — output: what the user asked for this frame (see [`TreeActions`])
/// * `def_index` — lookup table mapping numeric DefIds to their resolved names,
///   so `type_def_id: 27579` renders with an inline annotation like
///   `-> model Modelica.Mechanics.Rotational.Inertia`
pub fn tree_ui(
    ui: &mut egui::Ui,
    root_label: &str,
    value: &Value,
    prev: Option<&Value>,
    actions: &mut TreeActions,
    def_index: &BTreeMap<u64, DefInfo>,
    field_help: &HashMap<String, String>,
    opts: TreeOptions<'_>,
) {
    let mut path: Vec<Seg> = Vec::new();
    let mut expansion = Expansion::default();

    // **The root opens by itself.** Doug, 2026-08-04: *"the trees are displayed
    // entirely collapsed until I interact with them. Yet, entirely collapsed is not
    // useful. I almost always expand the root tree node."*
    //
    // A fully collapsed tree shows one line — the stage name and a child count — so
    // every visit began with the same click, and `dae-construction.md` names children
    // of the root (`x`, `p`, `f_x`, `metadata`) that were not on screen to be named.
    //
    // **`default_open`, deliberately not `force_open`.** `default_open` applies only
    // when egui has no remembered state for the header, so it is a *suggestion for the
    // first showing* and a reader who collapses the root keeps it collapsed. Forcing
    // would open it again every frame and take it out of their hands — which is the
    // rule "Reveal identifiers" was deleted for on 2026-08-04 (`DECISIONS.md`): **a
    // view option must not mutate state the user owns.**
    //
    // One level only. Opening the children too would trade a tree that shows nothing
    // for one that shows everything, and the second stage of the DAE has 20-odd keys.
    expansion.default_open.insert(value as *const Value);

    if let Some(t) = opts.tracked {
        collect_tracked_ancestors(value, t, &mut expansion.default_open);
    }
    // Every ancestor of the jump target, so the row exists to be scrolled to.
    // `force_open`, not `default_open`: the whole point is to open headers the
    // user has already collapsed, and `default_open` is ignored once egui has
    // remembered a header's state.
    if let Some(target) = opts.jump_to {
        let mut node = value;
        expansion.force_open.insert(node as *const Value);
        for seg in target {
            let Some(next) = seg.get_in(node) else { break };
            expansion.force_open.insert(next as *const Value);
            node = next;
        }
    }
    node_ui(
        ui, 0, root_label, value, prev, &mut path, actions, def_index, field_help, opts, &expansion,
    );
}

/// Which nodes to open, and how firmly.
///
/// The distinction is not cosmetic. `CollapsingHeader::default_open` applies
/// only the **first** time a header is shown; once egui has stored that
/// header's state — frame one — it is ignored. So a set computed later cannot
/// move anything through `default_open`. Forcing with `open(Some(true))` works,
/// but **writes** the open state into egui's memory, which is why forcing is
/// rationed to things that last one frame.
///
/// **"Reveal identifiers" was the counter-example, removed 2026-08-04.** It
/// forced open every path to any variable and stayed on until unticked — and
/// unticking could not put the tree back, because the forcing had already
/// overwritten what the user had collapsed. Doug: *"if I check the box to reveal
/// identifiers, I can't uncheck the box to restore a tree to the condition it
/// had been in before checking the box."* The rule it produced is in
/// `DECISIONS.md`: **a view option must not mutate state the user owns.**
///
/// So `force_open` now serves only `jump_to`, which lasts a single frame:
/// afterwards the headers are open on their own and the user may collapse them.
/// Tracking only *suggests* via `default_open`, because it persists and you must
/// still be able to collapse things while it is on.
#[derive(Default)]
struct Expansion {
    /// Opened if the header has no remembered state — the path to a tracked
    /// identifier.
    default_open: HashSet<*const Value>,
    /// Opened regardless of remembered state. **Only `jump_to` uses this now**,
    /// and only for one frame — see the note above on why forcing is rationed.
    force_open: HashSet<*const Value>,
}

// Render one node of the JSON tree recursively.
//
// This is the heart of the tree inspector. It pattern-matches on the three
// `serde_json::Value` variants that have children (Object, Array) vs leaves
// (everything else), and recurses into children.
//
// ## egui id management
//
// egui identifies widgets by id. If two sibling nodes have the same label
// (e.g., two array elements both labeled "0"), their CollapsingHeaders would
// collide. `push_id(salt, ...)` wraps each node in a unique id scope using
// the sibling index as salt, preventing collisions.
//
// ## The path accumulation pattern
//
// `path` is a mutable Vec that acts as a stack. Before recursing into a child:
//   path.push(Seg::Key("field_name"))   // or Seg::Index(i) for arrays
// After returning:
//   path.pop()
// At any point during the run, `path` holds the complete address from the
// root to the current node. When the user clicks, we snapshot it (`path.to_vec()`).
//
// ## Interaction contract
//
// Each row must be "interacted" (sense clicks) exactly ONCE. Interacting twice
// causes egui to register the widget id twice, which breaks click detection.
// For Objects/Arrays, the CollapsingHeader already senses clicks (it's the
// clickable header). For scalars, `leaf_ui` creates a sensed Label. Neither
// caller adds a second `.interact()` call.
#[allow(clippy::too_many_arguments)]
fn node_ui(
    ui: &mut egui::Ui,
    salt: usize,
    key: &str,
    value: &Value,
    prev: Option<&Value>,
    path: &mut Vec<Seg>,
    actions: &mut TreeActions,
    def_index: &BTreeMap<u64, DefInfo>,
    field_help: &HashMap<String, String>,
    opts: TreeOptions<'_>,
    expansion: &Expansion,
) {
    let force_open = expansion.force_open.contains(&(value as *const Value));
    let should_expand = force_open || expansion.default_open.contains(&(value as *const Value));
    // Compared by path, not by pointer: the jump target comes from
    // `bridge::mention_paths`, which addresses nodes rather than holding
    // references to them. `path` here is already this node's own path.
    let is_jump_target = opts.jump_to.is_some_and(|target| target == path.as_slice());
    let is_highlighted = opts
        .highlight
        .is_some_and(|target| target == path.as_slice());
    // A washed row has to be drawn *behind* the widget, and egui has no row
    // background — so the highlight is a painted rect sized to the row after the fact.
    // Cheaper and more reliable than restyling every widget kind the tree can emit.
    let row_top = ui.cursor().top();
    let painted = ui.push_id(salt, |ui| match value {
        Value::Object(map) => {
            let hint = format!("{{{}}}", map.len());
            let is_tracked = opts.tracked.is_some_and(|t| key == t);
            let resp = egui::CollapsingHeader::new(if is_tracked {
                header_tracked(key, &hint)
            } else {
                header(key, &hint)
            })
            .default_open(should_expand)
            // `open` overrides remembered state; `default_open` cannot.
            .open(force_open.then_some(true))
            .show(ui, |ui| {
                for (i, (k, v)) in map.iter().enumerate() {
                    path.push(Seg::Key(k.clone()));
                    node_ui(
                        ui,
                        i,
                        k,
                        v,
                        prev.and_then(|p| p.get(k)),
                        path,
                        actions,
                        def_index,
                        field_help,
                        opts,
                        expansion,
                    );
                    path.pop();
                }
            });
            if resp.header_response.clicked() {
                actions.capture = Some(path.to_vec());
            }
            scroll_if_jump_target(is_jump_target, &resp.header_response);
            // **An equation's origin, found by path.** Nothing here knows this node
            // is an equation — it looks up the path it is already carrying, and the
            // caller decided what that path means. Skipped entirely when there is no
            // map, which is every stage but the DAE, so no path string is built.
            let node_line = path_line(path, &opts);
            // **An equation is an object, so this arm is the one that matters.** A
            // `dae::Equation` renders as a struct — `conditions.equations_f_c[0]` is an
            // object header, not a leaf — which is exactly the row Doug hovers.
            let node_equation = path_equation(path, &opts);
            row_menu(
                &resp.header_response,
                path,
                actions,
                &format!("{key} {hint}"),
                None,
                // No name to follow: an equation is a position, not an identifier.
                None,
                node_line,
                opts.holding_selection,
            );
            let doc = field_help.get(key);
            if doc.is_some() || node_line.is_some() || node_equation.is_some() {
                resp.header_response.clone().on_hover_text(row_hover(
                    doc,
                    None,
                    node_line,
                    node_equation,
                ));
            }
        }
        Value::Array(arr) => {
            let hint = format!("[{}]", arr.len());
            let resp = egui::CollapsingHeader::new(header(key, &hint))
                .default_open(should_expand)
                .open(force_open.then_some(true))
                .show(ui, |ui| {
                    for (i, v) in arr.iter().enumerate() {
                        path.push(Seg::Index(i));
                        node_ui(
                            ui,
                            i,
                            &i.to_string(),
                            v,
                            prev.and_then(|p| p.get(i)),
                            path,
                            actions,
                            def_index,
                            field_help,
                            opts,
                            expansion,
                        );
                        path.pop();
                    }
                });
            if resp.header_response.clicked() {
                actions.capture = Some(path.to_vec());
            }
            scroll_if_jump_target(is_jump_target, &resp.header_response);
            row_menu(
                &resp.header_response,
                path,
                actions,
                &format!("{key} {hint}"),
                None,
                None,
                None,
                opts.holding_selection,
            );
        }
        scalar => {
            let changed = prev.is_some_and(|p| p != scalar);
            let is_tracked = mentions_tracked(key, scalar, opts.tracked);
            let (resp, copy_text) = leaf_ui(ui, key, scalar, def_index, changed, is_tracked, &opts);
            if resp.clicked() {
                actions.capture = Some(path.to_vec());
            }
            scroll_if_jump_target(is_jump_target, &resp);
            let trackable = trackable_name(key, scalar, &opts);
            // Resolved once, for both the tooltip and the menu item — one lookup, so
            // the two cannot name different declarations.
            let declared_line = trackable.as_deref().and_then(|n| {
                opts.variable_lines.and_then(|m| {
                    m.get(n)
                        .or_else(|| m.get(crate::identifier_index::strip_der(n)))
                        .map(|v| v.source_line)
                })
            });
            row_menu(
                &resp,
                path,
                actions,
                &copy_text,
                nav_target(key, scalar, def_index, &opts),
                trackable.clone(),
                declared_line,
                opts.holding_selection,
            );
            // Explain the underline. Appended to the field's own help rather
            // than replacing it, so discoverability does not cost the
            // documentation that is already there.
            resp.clone().on_hover_text(row_hover(
                field_help.get(key),
                trackable.as_deref(),
                // The same value the menu item uses — resolved once above, so the
                // tooltip and the jump can never name different declarations.
                declared_line,
                // A leaf is a scalar, so this is almost always `None` — passed for
                // consistency rather than because a rendering is expected here.
                path_equation(path, &opts),
            ));
        }
    });

    // Wash the row a node link pointed at. Painted *behind* what was just drawn, using
    // the vertical span the row actually occupied — a header with its children open
    // covers many lines, and washing all of them would drown the tree, so only the
    // header's own line is marked.
    if is_highlighted {
        let row = egui::Rect::from_min_max(
            egui::pos2(ui.min_rect().left(), row_top),
            egui::pos2(
                ui.min_rect().right(),
                row_top + ui.spacing().interact_size.y,
            ),
        );
        ui.painter().rect_filled(row, 2.0, crate::colors::JUMP_FILL);
    }
    let _ = painted;
}

/// Bring a jumped-to row into view.
///
/// **Centred**, not merely made visible. A match scrolled to the very bottom
/// edge is technically on screen and practically still lost — which is exactly
/// how "Reveal identifiers" failed: the node was revealed and the user still
/// could not find it. That checkbox was removed on 2026-08-04; this is the
/// behaviour that replaced it.
fn scroll_if_jump_target(is_target: bool, resp: &egui::Response) {
    if is_target {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
}

// Right-click context menu for any tree row.
//
// This provides the "Point at", "Follow", "Show in debugger", "Go to
// definition", and "Copy text" actions. It is attached to the row's Response via
// `resp.context_menu(...)`, which egui shows on right-click.
//
// `resp` must already sense clicks (interacted exactly once by the caller).
// Interacting the same Response twice in a frame makes egui lose track of the
// widget id, breaking click detection. This is why the menu function takes a
// reference to an already-interacted Response rather than creating its own.
#[allow(clippy::too_many_arguments)]
fn row_menu(
    resp: &egui::Response,
    path: &[Seg],
    actions: &mut TreeActions,
    copy_text: &str,
    nav: Option<String>,
    track: Option<String>,
    // The line a trackable name is declared on, resolved by the caller. Pre-resolved
    // like `nav` and `track`, so the menu never repeats a lookup the row has done and
    // the two cannot disagree about which declaration was meant.
    declared_line: Option<u32>,
    holding_selection: bool,
) {
    resp.context_menu(|ui| {
        // Don't wrap menu labels — widen the menu to fit long "Go to <name>"
        // items (fully-qualified Modelica type names get long).
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        // "Point at", not "Capture". The user-facing verbs name the two ways a
        // question's subject gets assembled — pointing at one node, following
        // one identifier — rather than naming what the app does to a file. See
        // `docs/context-assembly.md`. The internal names (`actions.capture`,
        // `Focus`, the wire format) are deliberately unchanged: renaming those
        // would churn the emitted contract for a vocabulary change.
        if ui
            .button("\u{1f3af} Point at this node")
            .on_hover_text(
                "Make this node the subject of your next question, then ask in the chat.",
            )
            .clicked()
        {
            actions.capture = Some(path.to_vec());
            ui.close();
        }
        // **Only when text is held, and the nouns differ on purpose.** *"Point at"* beside
        // *"Point at selection"* was too fine a distinction for a menu whose failure mode is
        // picking the wrong one without noticing — so the node item says which node, and this
        // one appears at all only when there is a selection to mean. Doug's call, 2026-09-22.
        if holding_selection
            && ui
                .button("\u{1f3af} Point at selection")
                .on_hover_text(
                    "Make the text you highlighted the subject of your next question \u{2014} \
                     the characters, not this node.",
                )
                .clicked()
        {
            actions.point_at_selection = true;
            ui.close();
        }
        // Reverse tracking (idea #37) from any stage. The tree is the one view
        // present on every stage tab, so offering it here is what makes
        // "where did this come from?" an ambient gesture rather than a
        // per-view feature.
        if let Some(name) = &track
            && ui
                // Both glyphs in this menu are ones the app already renders.
                // egui ships far less than the whole of Unicode, and an
                // unproven codepoint shows as a tofu box — which U+2715 did in
                // the bar this menu feeds. The magnifier sits with "Follow"
                // because following *is* a search: the identifier is sought in
                // every stage, and where it is absent is as much the point as
                // where it is found.
                .button(format!("\u{1f50e} Follow {name}"))
                .on_hover_text(
                    "Follow this identifier through every stage: highlight it \
                     wherever it appears, count where it does not, and show \
                     where it is declared in the specimen source.",
                )
                .clicked()
        {
            actions.track = Some(name.clone());
            ui.close();
        }
        // **Straight to the declaration**, for when the question is "what did I
        // write?" rather than "where does this go?".
        //
        // Doug, 2026-08-05, after the declaration line landed in the tooltip: *"could
        // there be some way for me to click on a context menu item for a variable and
        // have the Modelica model/specimen be opened in the specimen mode, and then
        // have the Modelica source view be scrolled to that variable?"*
        //
        // Distinct from **Follow**, which is about the *pipeline* — highlight this
        // name in every stage, count where it is absent. This is one hop to one place
        // and back. Offering both is not redundancy: they answer different questions,
        // and Follow buries the source jump as a side effect of a bigger action.
        // **Offered for anything with a known origin, named or not.** A variable has a
        // name and is *declared*; an equation has only a position and is *written*. The
        // wording follows, because "where w is declared" would be wrong for an
        // equation and "line 9" alone would be wrong for a variable.
        if let Some(line) = declared_line {
            let (label, hint) = match track.as_ref() {
                Some(name) => (
                    format!("\u{1f4c4} Show {name} in the Modelica source"),
                    format!(
                        "Switch to the specimen's source view, scrolled to line {line} \
                         where {name} is declared."
                    ),
                ),
                None => (
                    "\u{1f4c4} Show in the Modelica source".to_owned(),
                    format!(
                        "Switch to the specimen's source view, scrolled to line {line}, \
                         where this was written."
                    ),
                ),
            };
            if ui.button(label).on_hover_text(hint).clicked() {
                actions.show_source_line = Some(line);
                ui.close();
            }
        }
        if ui
            .button("🐞 Show this being set (debugger)")
            .on_hover_text(
                "Point at this field so Claude can arm a breakpoint where Rumoca sets it.",
            )
            .clicked()
        {
            actions.debug = Some(path.to_vec());
            ui.close();
        }
        if let Some(name) = &nav
            && ui.button(format!("↪ Go to {name}")).clicked()
        {
            actions.nav_to = Some(name.clone());
            ui.close();
        }
        if ui.button("📋 Copy text").clicked() {
            ui.ctx().copy_text(copy_text.to_owned());
            ui.close();
        }
    });
}

// Render a single leaf (scalar) row: "key: value", with per-type coloring.
//
// ## Rendering approach
//
// Uses an egui `LayoutJob` — a rich-text builder that lets different parts of
// one label have different colors. The key is rendered in the normal text color,
// the value is colored by JSON type (strings = hyperlink blue, null = dim, etc.),
// and the resolved DefId annotation (if any) is in weak text.
//
// ## Hover highlight
//
// To make rows feel clickable, we paint a hover-highlight rectangle *behind*
// the text. The trick: `painter.add(Shape::Noop)` reserves a paint-order slot
// before the text is drawn; after layout, if the row is hovered, we fill that
// slot with a colored rectangle via `painter.set(bg, ...)`. This ensures the
// highlight is behind the text, not on top of it.
//
// ## Return value
//
// Returns `(Response, copy_text)` — the Response for click detection by the
// caller, and a plain-text string for the "Copy text" context menu action.
fn leaf_ui(
    ui: &mut egui::Ui,
    key: &str,
    scalar: &Value,
    def_index: &BTreeMap<u64, DefInfo>,
    changed: bool,
    is_tracked: bool,
    opts: &TreeOptions<'_>,
) -> (egui::Response, String) {
    // Reserve a paint slot up front so the hover highlight draws *behind* the
    // text rather than over it (shapes added later paint on top).
    let bg = ui.painter().add(egui::Shape::Noop);

    let visuals = ui.visuals();
    let (value, base_color) = match scalar {
        Value::Null => ("null".to_owned(), visuals.weak_text_color()),
        Value::Bool(b) => (b.to_string(), visuals.text_color()),
        Value::Number(n) => (n.to_string(), visuals.text_color()),
        Value::String(s) => (format!("{s:?}"), visuals.hyperlink_color),
        // Objects/arrays never reach here.
        other => (other.to_string(), visuals.text_color()),
    };
    // A value changed from the previous stage is highlighted green.
    let color = if changed { CHANGED_COLOR } else { base_color };
    let key_color = ui.visuals().text_color();
    let weak_color = ui.visuals().weak_text_color();

    let resolved = def_annotation(key, scalar, def_index);
    let copy_text = match &resolved {
        Some(label) => format!("{key}: {value}  → {label}"),
        None => format!("{key}: {value}"),
    };

    // Render the whole row as ONE click-sensing Label (a real widget, so it is
    // reliably hit-tested — a bare `ui.horizontal(...).response.interact(...)`
    // was not registering pointer events). A LayoutJob keeps the per-part
    // colors: key, value (typed), and the resolved-DefId annotation.
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let fmt = |c| egui::text::TextFormat {
        font_id: mono.clone(),
        color: c,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{key}: "), 0.0, fmt(key_color));

    // Underline values that name a variable, so the "Track" action in the row
    // menu is discoverable without hunting for it. Underline rather than colour
    // because colour in this row is fully committed already — value type, green
    // for changed, gold fill for tracked — whereas underline is free, and it
    // already means "clickable identifier" in the specimen source view. Same
    // vocabulary, no new one to learn.
    let mut value_fmt = fmt(color);
    if trackable_name(key, scalar, opts).is_some() {
        value_fmt.underline = egui::Stroke::new(1.0, color.gamma_multiply(0.6));
    }
    job.append(&value, 0.0, value_fmt);
    if let Some(label) = &resolved {
        job.append(&format!("  → {label}"), 0.0, fmt(weak_color));
    }

    let resp = ui.add(egui::Label::new(job).sense(egui::Sense::click()).extend());

    if is_tracked {
        let fill = crate::colors::TRACKED_FILL;
        let rect = resp.rect.expand2(egui::vec2(3.0, 1.0));
        ui.painter()
            .set(bg, egui::Shape::rect_filled(rect, 2.0, fill));
    } else if resp.hovered() {
        let fill = ui.visuals().widgets.hovered.weak_bg_fill;
        let rect = resp.rect.expand2(egui::vec2(3.0, 1.0));
        ui.painter()
            .set(bg, egui::Shape::rect_filled(rect, 2.0, fill));
    }
    (resp, copy_text)
}

// Build the collapsing-header title text: monospace "key  {hint}", where hint
// is a size indicator like "{5}" for objects or "[3]" for arrays.
fn header(key: &str, hint: &str) -> egui::RichText {
    egui::RichText::new(format!("{key}  {hint}")).monospace()
}

/// A tree header for a node on the followed identifier's path — the key plus a
/// short hint, in the follow colour. Distinct from a *pointed-at* row, which is
/// one row for one link rather than a thread through every stage.
fn header_tracked(key: &str, hint: &str) -> egui::RichText {
    egui::RichText::new(format!("{key}  {hint}"))
        .monospace()
        .color(crate::colors::TRACKED_GOLD)
        .strong()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_formats_key_and_hint() {
        let rt = header("components", "{5}");
        assert_eq!(rt.text(), "components  {5}");
    }

    #[test]
    fn header_tracked_formats_key_and_hint() {
        let rt = header_tracked("h", "[3]");
        assert_eq!(rt.text(), "h  [3]");
    }
}
