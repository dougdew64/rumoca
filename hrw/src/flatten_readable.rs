//! **Live HRW's readable Flatten view** — the tree Flatten is given beside the equations
//! Flatten made of it, the view the compilation report draws in its Flatten stage (Doug,
//! 2026-12-04: bring the egui views "into functional parity with the static reports").
//!
//! **The model's source is the left-hand source view**, not a column here (Doug's "one
//! source view", the same day). A `connect` line's number there is a link: `App` hands
//! the click to [`FlattenViewState::light_connect`], and lights the lines this view's
//! selection names ([`Lit::lines`]) through `specimen_source::LineLinks`. The report keeps
//! its own source column, having no left-hand pane.
//!
//! **Drawn twice, computed once** (charter Decision 20). Everything shown comes from
//! [`crate::flatten_view::FlattenView`], the struct whose `to_json` the report embeds:
//! the printed equations and their colours, the origin groups and their headings, the
//! connection sets each `connect` line and equation belongs to, the tree's counts and the
//! sentence each node says. What a click lights is [`FlattenView::lit_by_sets`], or a
//! tree node's own `flat_equations`. This file only lays that out in egui.
//!
//! # Reading this file (written for Doug's Scenario 2: he may edit it)
//!
//! A straight sequence of egui calls in screen order: [`flatten_view_ui`] splits the
//! pane, [`tree_ui`] draws the left column, [`equations_ui`] the right.
//! Clicks are collected into a [`Click`] while drawing and applied once at the end, so
//! one frame never shows a selection half-applied. [`coloured`] turns a line and its
//! colour runs into an egui `LayoutJob`, egui's "one label, many styles" text.

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};

use crate::flatten_view::{FlattenView, Lit};
use crate::instance_tree::TreeNode;

/// Under the equations when the model has source: where its `connect` lines are now.
const CONNECT_HINT: &str = "Click a connect line\u{2019}s number in the source on the \
     left to light the equations of its connection set.";

/// What the reader has chosen in the view. Kept in the viewport, so returning to the
/// stage finds the same rows lit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FlattenViewState {
    /// The rows lit by the last click.
    pub(crate) lit: Lit,
    /// The tree node whose count was clicked, by instance path.
    pub(crate) lit_node: Option<String>,
    /// Bring the first lit equation into view on the next frame (then cleared).
    scroll_equations: bool,
    /// The source line to bring into view in the left-hand source, once `App` takes it
    /// ([`Self::take_source_line`]).
    source_line: Option<u32>,
}

impl FlattenViewState {
    /// **A `connect` line's number was clicked in the left-hand source**: light the
    /// equations of its sets, and the line. A line that is not a linked `connect` lights
    /// nothing.
    pub(crate) fn light_connect(&mut self, view: &FlattenView, line: u32) {
        let Some(c) = view
            .connects
            .iter()
            .find(|c| c.line == line && !c.sets.is_empty())
        else {
            return;
        };
        self.lit = view.lit_by_sets(&c.sets);
        self.lit_node = None;
        self.scroll_equations = true;
    }

    /// **Light one flat equation**, as the DAE sheet's backward link asks ("this flat
    /// equation in Flatten"), and bring it into view.
    pub(crate) fn light_equation(&mut self, row: usize) {
        self.lit = Lit {
            equations: vec![row],
            lines: Vec::new(),
        };
        self.lit_node = None;
        self.scroll_equations = true;
    }

    /// The source line an equation click asked the left-hand source to show, once.
    pub(crate) fn take_source_line(&mut self) -> Option<u32> {
        self.source_line.take()
    }
}

/// A click, collected while drawing and applied after.
enum Click {
    /// An equation of a set: light the set, and bring its `connect` lines into view.
    Equation(usize),
    /// A tree node's count of flat equations.
    Subtree(String, Vec<usize>),
}

/// The whole view: the tree beside the equations (the equations alone when Instantiate
/// left no tree).
pub(crate) fn flatten_view_ui(ui: &mut egui::Ui, view: &FlattenView, state: &mut FlattenViewState) {
    let full = ui.available_rect_before_wrap();
    let mut click: Option<Click> = None;
    let right_rect = if view.tree.is_some() {
        // Two equal columns, as the report's grid gives them.
        let half = (full.width() - 8.0) / 2.0;
        let left_rect = egui::Rect::from_min_size(full.min, egui::vec2(half, full.height()));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
        left.strong(crate::flatten_view::TREE_TITLE);
        left.separator();
        tree_ui(&mut left, view, state, &mut click);
        egui::Rect::from_min_max(egui::pos2(left_rect.max.x + 8.0, full.min.y), full.max)
    } else {
        full
    };
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
    equations_ui(&mut right, view, state, &mut click);
    ui.allocate_rect(full, egui::Sense::hover());

    // The scroll request was honoured by this frame's drawing.
    state.scroll_equations = false;
    match click {
        Some(Click::Equation(set)) => {
            state.lit = view.lit_by_sets(&[set]);
            state.lit_node = None;
            state.source_line = state.lit.lines.first().copied();
        }
        Some(Click::Subtree(path, equations)) => {
            state.lit = Lit {
                equations,
                lines: Vec::new(),
            };
            state.lit_node = Some(path);
            state.scroll_equations = true;
        }
        None => {}
    }
}

/// The right column: the heading, the hint, then each origin group's equations.
fn equations_ui(
    ui: &mut egui::Ui,
    view: &FlattenView,
    state: &FlattenViewState,
    click: &mut Option<Click>,
) {
    use crate::flatten_view::{GROUPS, equation_note};
    ui.strong(view.title());
    if view.source.is_some() {
        ui.weak(CONNECT_HINT);
    }
    ui.separator();
    let mut scroll_pending = state.scroll_equations;
    egui::ScrollArea::both()
        .id_salt("flatten_readable_equations")
        .auto_shrink(false)
        .show(ui, |ui| {
            for (origin, title) in GROUPS {
                let rows: Vec<_> = view
                    .equations
                    .iter()
                    .filter(|e| e.origin == *origin)
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                ui.add_space(4.0);
                ui.strong(format!("{title} ({})", rows.len()));
                for e in rows {
                    let lit = state.lit.equations.contains(&e.index);
                    let row = lit_frame(lit).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new(e.index.to_string()).monospace().weak());
                            let job = coloured(ui, &e.text, &e.colours);
                            match e.set {
                                Some(set) => {
                                    let r = ui
                                        .add(egui::Label::new(job).sense(egui::Sense::click()))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(
                                            "Light the other equations of this connection set, \
                                             and the connect lines that formed it in the source",
                                        );
                                    if r.clicked() {
                                        *click = Some(Click::Equation(set));
                                    }
                                }
                                None => {
                                    ui.label(job);
                                }
                            }
                            let note = equation_note(view, e);
                            if !note.is_empty() {
                                ui.label(egui::RichText::new(note).small().weak());
                            }
                        });
                    });
                    if lit && scroll_pending {
                        row.response.scroll_to_me(Some(egui::Align::Center));
                        scroll_pending = false;
                    }
                }
            }
        });
}

/// The tree Flatten is given: the hint, then the nodes, the root open.
fn tree_ui(
    ui: &mut egui::Ui,
    view: &FlattenView,
    state: &FlattenViewState,
    click: &mut Option<Click>,
) {
    let Some(root) = view.tree.as_ref() else {
        return;
    };
    ui.weak(crate::flatten_view::TREE_HINT);
    ui.add_space(4.0);
    egui::ScrollArea::both()
        .id_salt("flatten_readable_tree")
        .auto_shrink(false)
        .show(ui, |ui| node_ui(ui, root, true, state, click));
}

/// One node: a leaf, or a branch that remembers whether it is open by its path.
fn node_ui(
    ui: &mut egui::Ui,
    n: &TreeNode,
    open_by_default: bool,
    state: &FlattenViewState,
    click: &mut Option<Click>,
) {
    if n.children.is_empty() {
        ui.horizontal(|ui| node_head_ui(ui, n, state, click));
        return;
    }
    egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        egui::Id::new(("flatten_readable_tree", n.path.as_str())),
        open_by_default,
    )
    .show_header(ui, |ui| node_head_ui(ui, n, state, click))
    .body(|ui| {
        for child in &n.children {
            node_ui(ui, child, false, state, click);
        }
    });
}

/// A node's line: its name, its type, and its sentence, whose count is the link.
fn node_head_ui(
    ui: &mut egui::Ui,
    n: &TreeNode,
    state: &FlattenViewState,
    click: &mut Option<Click>,
) {
    let mut name = egui::RichText::new(&n.name).monospace().strong();
    if state.lit_node.as_deref() == Some(n.path.as_str()) {
        name = name.underline();
    }
    if n.disabled {
        name = name.italics().weak();
    }
    ui.label(name);
    if !n.type_name.is_empty() {
        ui.label(egui::RichText::new(&n.type_name).monospace().weak());
    }
    let facts = n.facts();
    ui.spacing_mut().item_spacing.x = 0.0;
    ui.label(egui::RichText::new(&facts.before).small());
    if let Some(link) = &facts.link
        && ui
            .link(egui::RichText::new(link).small())
            .on_hover_text("Light the equations Flatten made from this part of the tree")
            .clicked()
    {
        *click = Some(Click::Subtree(n.path.clone(), n.flat_equations.clone()));
    }
    if !facts.after.is_empty() {
        ui.label(egui::RichText::new(&facts.after).small());
    }
}

/// A frame that paints the lit highlight behind its contents, or nothing.
fn lit_frame(lit: bool) -> egui::Frame {
    let frame = egui::Frame::NONE;
    if lit {
        frame.fill(crate::colors::LIT_FILL)
    } else {
        frame
    }
}

/// `text` as one label of many colours: each run in `colours` (byte offsets into
/// `text`) in its kind's colour, the rest in the default text colour, all in the
/// monospace font.
fn coloured(ui: &egui::Ui, text: &str, colours: &[crate::source_tokens::ColourSpan]) -> LayoutJob {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let dark = ui.visuals().dark_mode;
    let plain = ui.visuals().text_color();
    let mut job = LayoutJob::default();
    let push = |job: &mut LayoutJob, piece: &str, color: egui::Color32| {
        job.append(
            piece,
            0.0,
            TextFormat {
                font_id: font.clone(),
                color,
                ..Default::default()
            },
        );
    };
    // Runs in order, skipping any that overlap one already painted or do not fall on
    // character boundaries, so every byte is painted exactly once.
    let mut runs: Vec<_> = colours.iter().collect();
    runs.sort_by_key(|c| c.start_byte);
    let mut at = 0;
    for c in runs {
        let usable = c.start_byte >= at
            && c.end_byte <= text.len()
            && c.start_byte < c.end_byte
            && text.is_char_boundary(c.start_byte)
            && text.is_char_boundary(c.end_byte);
        if !usable {
            continue;
        }
        if c.start_byte > at {
            push(&mut job, &text[at..c.start_byte], plain);
        }
        let color = crate::colors::semantic_color(c.kind, dark).unwrap_or(plain);
        push(&mut job, &text[c.start_byte..c.end_byte], color);
        at = c.end_byte;
    }
    if at < text.len() {
        push(&mut job, &text[at..], plain);
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flatten_view::{ConnectStatement, ConnectionSet, FlatEquation};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn leaf(name: &str, path: &str, flat_equations: Vec<usize>) -> TreeNode {
        TreeNode {
            name: name.to_owned(),
            path: path.to_owned(),
            type_name: "T".to_owned(),
            class_equations: Some(1),
            class_connections: 0,
            flat_equations,
            flat_asserts: 0,
            flat_variables: 1,
            disabled: false,
            children: Vec::new(),
        }
    }

    /// A model `M` with a component `R` bringing equation 0, and one `connect` on line 2
    /// whose potential set made equation 1.
    fn view() -> FlattenView {
        let eq =
            |index: usize, text: &str, origin: &'static str, set: Option<usize>| FlatEquation {
                index,
                text: text.to_owned(),
                colours: Vec::new(),
                origin,
                detail: "R".to_owned(),
                set,
            };
        let mut root = leaf("M", "", vec![0]);
        root.class_equations = Some(0);
        root.children = vec![leaf("R", "R", vec![0])];
        FlattenView {
            equations: vec![
                eq(0, "0 = R.v - R.i * R.R", "component", None),
                eq(1, "0 = a.p.v - R.p.v", "connection", Some(0)),
            ],
            sets: vec![ConnectionSet {
                kind: "potential".to_owned(),
                scope: String::new(),
                variables: vec!["a.p.v".to_owned(), "R.p.v".to_owned()],
            }],
            connects: vec![ConnectStatement {
                line: 2,
                a: "a.p".to_owned(),
                b: "R.p".to_owned(),
                sets: vec![0],
            }],
            source: Some(vec![
                "model M".to_owned(),
                "  connect(a.p, R.p);".to_owned(),
                "end M;".to_owned(),
            ]),
            source_colours: None,
            tree: Some(root),
        }
    }

    fn harness() -> Harness<'static, (FlattenView, FlattenViewState)> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 800.0))
            .build_ui_state(
                |ui, (view, state): &mut (FlattenView, FlattenViewState)| {
                    flatten_view_ui(ui, view, state);
                },
                (view(), FlattenViewState::default()),
            );
        h.run_steps(2);
        h
    }

    /// **The view says what the report says, and its clicks light what the report's
    /// do**: a `connect` line (clicked in the left-hand source, which hands it to
    /// `light_connect`) lights its set's equation and itself; that equation lights the set
    /// again and asks the source to show the line; a tree node's count lights the
    /// equations of its subtree. The headings and the node's sentence are the shared Rust
    /// strings.
    #[test]
    fn a_connect_an_equation_or_a_count_lights_what_flatten_made_of_it() {
        let mut h = harness();
        assert!(
            h.query_by_label("What Flatten makes: 2 equations")
                .is_some()
        );
        assert!(
            h.query_by_label("Equations the components bring (1)")
                .is_some()
        );
        assert!(
            h.query_by_label("Potential equalities, from connection sets (1)")
                .is_some()
        );

        assert!(
            h.query_by_label("connect(a.p, R.p);").is_none(),
            "the source is the left-hand view's, not a column here",
        );
        {
            let (view, state) = h.state_mut();
            state.light_connect(view, 3);
            assert_eq!(state.lit, Lit::default(), "line 3 is not a connect");
            state.light_connect(view, 2);
        }
        h.run_steps(2);
        assert_eq!(
            h.state().1.lit,
            Lit {
                equations: vec![1],
                lines: vec![2],
            },
            "a connect line lights its set's equations and its own line",
        );

        h.state_mut().1 = FlattenViewState::default();
        h.get_by_label("0 = a.p.v - R.p.v").click();
        h.run_steps(2);
        assert_eq!(h.state().1.lit.equations, vec![1]);
        assert_eq!(
            h.state_mut().1.take_source_line(),
            Some(2),
            "an equation of a set asks the source to show its connect line, once",
        );
        assert_eq!(h.state_mut().1.take_source_line(), None);

        assert!(h.query_by_label(crate::flatten_view::TREE_HINT).is_some());
        assert!(
            h.query_by_label("1 equation in its class \u{2192} ")
                .is_some(),
            "the node's sentence is `TreeNode::facts`",
        );
        // The root's count and R's are both "1 flat equation"; R's is drawn second.
        h.query_all_by_label("1 flat equation")
            .nth(1)
            .expect("R's count")
            .click();
        h.run_steps(2);
        assert_eq!(
            h.state().1.lit,
            Lit {
                equations: vec![0],
                lines: Vec::new(),
            },
            "a node's count lights the equations Flatten made from its subtree",
        );
        assert_eq!(h.state().1.lit_node.as_deref(), Some("R"));
    }
}
