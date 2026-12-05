//! Animated Tarjan SCC stepper — replays Tarjan's strongly connected
//! component algorithm frame by frame on the equation dependency graph.
//!
//! The animation uses `TarjanFrame`s recorded by the traced Tarjan
//! in `rumoca_phase_structural::tarjan`. Each frame captures one
//! algorithmic decision (visit a node, explore/tree/back edge, pop SCC)
//! plus a snapshot of the DFS stack and discovered SCCs.
//!
//! The stepper renders a node-per-equation grid with:
//! - DFS stack: highlighted nodes currently on the Tarjan stack
//! - Discovered SCCs: colored blocks for each discovered component
//! - Current edge: directional highlight showing the exploration
//!
//! Controls: play/pause, step forward/back, reset, speed slider.

use std::collections::HashSet;

use eframe::egui;

use rumoca_phase_structural::{
    MatchingRecord, StructuralRecord, TarjanRecord, TarjanStepRecord as TarjanStep,
};

use crate::canvas::Canvas;
use crate::incidence_view::IncidenceMatrix;
use crate::playback::{Animated, Playback};
use crate::truncate_label;

/// How much of an equation's residual fits under a graph node.
///
/// **Tight, and knowingly so.** A 97-node `Drivetrain` graph has nodes close enough
/// that a long label would overlap its neighbours, and this is the budget that keeps
/// them apart. The cost is that a short residual like `0 = der(phi) - w` does not fit
/// either — it is 16 characters — so even the smallest model shows an elided label.
///
/// That is survivable only because the elision is now **visible**: see
/// [`crate::truncate_label`], whose doc records what this budget silently produced
/// before 2026-11-04. Whether the budget itself should scale with the node count or
/// the zoom is open, and is a measurement nobody has taken — the graph has no hover,
/// so a label is all a node says, which raises the stakes on getting it right.
const NODE_LABEL_MAX_CHARS: usize = 12;

/// Where equation `i` sits in world space, for a graph of `n_nodes` equations.
///
/// **The single source of truth for this view's layout.** Drawing and camera aiming both
/// call it, so they cannot disagree about where an equation is — a link that aimed at a
/// position the renderer did not use would land near-but-wrong, which is worse than not
/// aiming at all because nothing on screen says it missed.
pub fn equation_world_pos(i: usize, n_nodes: usize) -> egui::Pos2 {
    let cols = grid_cols(n_nodes);
    egui::pos2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5)
}

/// Columns in the square-ish grid the nodes are laid out on.
fn grid_cols(n_nodes: usize) -> usize {
    (n_nodes as f32).sqrt().ceil().max(1.0) as usize
}

/// Which discovered component each node belongs to, `None` for a node no
/// component has closed over yet.
///
/// **Moved out of `draw_graph` on 2026-08-23**, under the standing rule for the
/// five files Doug edits himself: *move a computation out before adding one in*.
/// An opening-frame arm was added to this view that day, and this is what paid
/// for it. The map is what colours a node, so having it outside the painter
/// means his edits land on a rendering step whose input he can read.
///
/// **It also removes a panic from the paint path.** The inline version indexed
/// `map[node]` directly, so a component naming a node at or beyond `n_nodes`
/// would panic *while painting* — the least debuggable place in the app, since
/// it fires once per frame with no stack a user can act on. Such a node is
/// skipped instead: a renderer draws what it can place and says nothing about
/// what it cannot.
///
/// That case cannot arise from `tarjan_scc_with_trace`, whose components are
/// built from the same node range — this is defence against a future caller,
/// and `a_component_naming_an_unplaceable_node_is_skipped` is what makes the
/// choice explicit rather than accidental.
fn scc_membership(n_nodes: usize, sccs: &[Vec<usize>]) -> Vec<Option<usize>> {
    let mut map = vec![None; n_nodes];
    for (i, scc) in sccs.iter().enumerate() {
        for &node in scc {
            // `get_mut` rather than `map[node]`: out of range means unplaceable,
            // not fatal.
            if let Some(slot) = map.get_mut(node) {
                *slot = Some(i);
            }
        }
    }
    map
}

/// Seconds between auto-advance frames.
const FRAME_INTERVAL: f64 = 0.5;

/// Animation state for Tarjan SCC discovery — supports recorded and live modes.
pub struct TarjanAnimation {
    /// Cursor, timing and live-session state — see [`Playback`].
    playback: Playback<TarjanRecord>,
    n_nodes: usize,
    node_names: Vec<String>,
    /// Which unknown columns each equation touches, and the column names.
    ///
    /// Kept so "is this node the tracked variable's equation?" is answered
    /// structurally. It used to be answered by substring-searching the
    /// pretty-printed equation text, which is exactly the heuristic
    /// name-matching `docs/identity-and-provenance.md` rules out.
    rows: Vec<Vec<usize>>,
    unknown_names: Vec<String>,
    adj: Vec<Vec<usize>>,
}

/// Build the equation dependency graph from a matching result.
/// Factored out so both `from_incidence` and `start_live` can use it.
///
/// The edge rule, which is what makes the graph Tarjan runs on meaningful:
/// **equation A depends on equation B when A references a variable matched to
/// B**. Tarjan's SCC search is then traced over that graph.
/// *(Reattached here 2026-08-21 from a stale `from_incidence` summary that the
/// capture scopes had superseded — it was the only statement of the edge rule
/// in this file.)*
/// Pick the traversal whose node indices address `mat`'s rows.
///
/// **A compile can run Tarjan more than once**, and the runs do not share a
/// numbering: `build_blt_blocks` may condense compact equation families out of
/// the node set and traverse a renumbered graph, where node `i` is equation
/// `equation_of_node[i]`. The old capture was one flat `Vec`, which silently
/// assumed a single traversal over equation indices.
///
/// So the segment is *selected* rather than assumed: it must declare `None` for
/// its numbering — meaning nodes are equation indices — and span exactly this
/// matrix's equation count. **Returning `None` is the right answer when no
/// segment qualifies**: a condensed traversal's indices name rows belonging to
/// the families that were condensed away, so drawing it on this matrix would
/// label the wrong equations.
/// The unknown-to-equation half of a matching, from the equation-to-unknown
/// half the trace records.
///
/// Exact rather than approximate: a matching is a one-to-one correspondence, so
/// `match_var[v] = Some(eq)` exactly when `match_eq[eq] == Some(v)`. The trace
/// carries only one direction because that is the direction the algorithm
/// mutates; `build_dep_graph` needs both.
fn invert_matching(record: &MatchingRecord, n_var: usize) -> Vec<Option<usize>> {
    let mut match_var: Vec<Option<usize>> = vec![None; n_var];
    for (eq, var) in record.match_eq.iter().enumerate() {
        if let Some(v) = var
            && *v < match_var.len()
        {
            match_var[*v] = Some(eq);
        }
    }
    match_var
}

fn traversal_addressing(segments: &[Vec<TarjanRecord>], n_eq: usize) -> Option<&[TarjanRecord]> {
    segments.iter().find_map(|segment| {
        matches!(
            segment.first().map(|record| &record.step),
            Some(TarjanStep::Start {
                n_nodes,
                equation_of_node: None,
            }) if *n_nodes == n_eq
        )
        .then_some(segment.as_slice())
    })
}

fn build_dep_graph(
    mat: &IncidenceMatrix,
    match_eq: &[Option<usize>],
    match_var: &[Option<usize>],
) -> Vec<Vec<usize>> {
    let n_eq = mat.n_eq();
    let mut adj = vec![Vec::new(); n_eq];
    for (eq, cols) in mat.rows().iter().enumerate() {
        for &col in cols {
            if match_eq[eq] == Some(col) {
                continue;
            }
            if let Some(&Some(owner)) = match_var.get(col)
                && owner != eq
                && !adj[eq].contains(&owner)
            {
                adj[eq].push(owner);
            }
        }
    }
    for deps in &mut adj {
        deps.sort_unstable();
    }
    adj
}

impl TarjanAnimation {
    /// Build from **frames captured during the compile**.
    ///
    /// Both searches come from the run that produced the BLT blocks on screen:
    /// `tarjan_frames` is the SCC search itself, and the dependency graph it ran over
    /// is rebuilt from the captured *matching*'s final state rather than by matching
    /// again. `adj` is a data structure the view needs in order to draw — deriving it
    /// is not the same as re-running the algorithm being animated.
    ///
    /// `match_var` is inverted from `match_eq` rather than captured: the two are
    /// exact inverses by construction, so storing both would be a second copy of one
    /// fact and a chance for them to disagree.
    ///
    /// **Returns `None` when either capture is empty.** *(Corrected 2026-08-04: this
    /// said "falls back to a faithful re-derivation", which was true until the
    /// fallback was removed that day for drawing blocks the compiler never built.
    /// The caller states the absence instead.)*
    pub fn from_captured_frames(
        mat: &IncidenceMatrix,
        matching_frames: &[MatchingRecord],
        tarjan_segments: &[Vec<TarjanRecord>],
    ) -> Option<Self> {
        let n_eq = mat.n_eq();
        if n_eq == 0 {
            return None;
        }
        // One segment per traversal, and only the one numbered in equation
        // indices can be drawn on this matrix — see `traversal_addressing`.
        let (Some(last), Some(tarjan_frames)) = (
            matching_frames.last(),
            traversal_addressing(tarjan_segments, n_eq),
        ) else {
            // No usable SCC search was captured — say so rather than running
            // one now.
            return None;
        };
        // **The frames must describe this matrix.** Same hazard as
        // `MatchingAnimation::from_captured_frames`: this view also renders on the
        // Index Reduction tab, where `mat` is the reduced system while the capture is
        // from the raw one. `match_eq`'s length is the equation count of the system
        // that produced it, so it is the check.
        // Length **and** column bounds — a count alone cannot tell two systems of the
        // same size apart, and index reduction can produce exactly that. See the
        // longer note in `MatchingAnimation::from_captured_frames`.
        if last.match_eq.len() != n_eq || last.match_eq.iter().flatten().any(|&v| v >= mat.n_var())
        {
            return None;
        }

        let adj = build_dep_graph(mat, &last.match_eq, &invert_matching(last, mat.n_var()));
        Some(Self {
            playback: Playback::recorded(tarjan_frames.to_vec(), FRAME_INTERVAL),
            n_nodes: n_eq,
            node_names: mat.equation_texts().to_vec(),
            rows: mat.rows().to_vec(),
            unknown_names: mat.unknown_names().to_vec(),
            adj,
        })
    }

    /// Start a live debug session for Tarjan's algorithm.
    ///
    /// **Takes the compile's matching steps and the DAE since the v0.10.0
    /// rebase.** It used to re-run matching over the pane's rows purely to
    /// build the dependency graph, then run Tarjan over that — two
    /// reconstructions from a projection of the system. The graph now comes
    /// from the matching the compile actually produced, and the SCC search
    /// being stepped is `sort`'s own, over the DAE itself.
    ///
    /// **No completion callback**, and deliberately — see
    /// [`crate::matching_anim::MatchingAnimation::start_live`]. The
    /// `on_complete` that used to release the anchor breakpoint here was an
    /// LLDB SIGSTOP workaround, and releasing it is what broke every Debug
    /// press after the first (`docs/ideas.md` #74).
    pub fn start_live(
        mat: &IncidenceMatrix,
        matching_frames: &[MatchingRecord],
        dae: std::sync::Arc<rumoca_ir_dae::Dae>,
        frame_delay: std::time::Duration,
    ) -> Option<Self> {
        let n_eq = mat.n_eq();
        if n_eq == 0 {
            return None;
        }
        // Same addressing check as `from_captured_frames`: the graph is drawn
        // on this matrix, so the matching it is built from must describe this
        // matrix's system.
        let last = matching_frames.last()?;
        if last.match_eq.len() != n_eq || last.match_eq.iter().flatten().any(|&v| v >= mat.n_var())
        {
            return None;
        }
        let adj = build_dep_graph(mat, &last.match_eq, &invert_matching(last, mat.n_var()));

        let (rx, done) =
            crate::live_trace::spawn_structural_live(dae, frame_delay, "tarjan-debug", |record| {
                match record {
                    StructuralRecord::Tarjan(tarjan) => Some(tarjan),
                    StructuralRecord::Matching(_) | StructuralRecord::Tearing(_) => None,
                }
            })?;

        Some(Self {
            playback: Playback::live(rx, done, FRAME_INTERVAL),
            n_nodes: n_eq,
            node_names: mat.equation_texts().to_vec(),
            rows: mat.rows().to_vec(),
            unknown_names: mat.unknown_names().to_vec(),
            adj,
        })
    }

    /// Aim this view's camera at equation `i`, if it exists.
    ///
    /// Out-of-range indices are ignored rather than clamped: a lab naming an equation
    /// this model does not have is a **bug in the lab**, and silently aiming somewhere
    /// plausible would hide it. Returns whether the aim was taken, so the caller can
    /// tell "aimed" from "that equation is not here".
    pub fn aim_at_equation(&self, canvas: &mut Canvas, i: usize) -> bool {
        if i >= self.n_nodes {
            return false;
        }
        canvas.request_center_on(equation_world_pos(i, self.n_nodes));
        true
    }

    pub fn is_empty(&self) -> bool {
        self.playback.is_empty()
    }
}

impl Animated for TarjanAnimation {
    fn which(&self) -> &'static str {
        "tarjan"
    }

    /// Where playback stands: `(cursor, frame count)`.
    ///
    /// Exists for the crash log (`diagnostics.rs`). "Which animation, at which
    /// frame" is one of the first things worth knowing about a crash in an
    /// animated view, and both fields are otherwise private.
    fn position(&self) -> (usize, usize) {
        self.playback.position()
    }

    fn live_state(&self, arming: bool) -> crate::LiveState {
        self.playback.live_state(arming)
    }

    /// The step description the view is drawing, plus how many strongly
    /// connected components have been closed so far.
    ///
    /// `sccs_so_far` is the frame's own snapshot, so it tracks the algorithm
    /// rather than the final block structure — Tarjan closes components one at a
    /// time as the stack unwinds, and *when* each closes is the thing worth
    /// watching. `step` is shared with the on-screen label.
    fn current_frame_context(&self) -> Option<serde_json::Value> {
        let frame = self.playback.current()?;
        let (_, desc) = step_description(&frame.step, &self.node_names);
        Some(serde_json::json!({
            "step": desc,
            "sccs_found_so_far": frame.sccs_so_far.len(),
            "stack_depth": frame.stack.len(),
            "n_nodes": self.n_nodes,
        }))
    }

    /// Seek is delegated to [`Playback`], so all eight views agree on what a frame
    /// index means and on refusing an out-of-range one.
    fn seek(&mut self, n: usize) -> bool {
        self.playback.seek(n)
    }
}

impl TarjanAnimation {
    /// What the graph is showing, in words.
    ///
    /// Companion to `matching_anim::render_running_state`, added for the same
    /// reason: the picture is only legible once you know what the algorithm is
    /// *for*, and where it has got to.
    ///
    /// Both numbers come from the frame's own snapshot, so they track the
    /// algorithm rather than the final block structure. The **stack depth** is
    /// the one worth watching: Tarjan closes a component only when the stack
    /// unwinds back to a node whose lowlink never fell below its own index, so
    /// a deep stack means "still inside something that might be one big block".
    fn render_running_state(&self, ui: &mut egui::Ui, frame: &TarjanRecord) {
        let (closed, notes) = self.progress(frame);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.weak("Goal:");
            ui.weak(GOAL);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(closed)
                    .strong()
                    .color(crate::colors::ANIM_PATH_FOUND),
            );
            for note in notes {
                ui.weak(note);
            }
        });
    }

    /// The progress line, composed once for both surfaces: the blocks closed, then the
    /// weak notes beside it (the stack, the largest block so far).
    fn progress(&self, frame: &TarjanRecord) -> (String, Vec<String>) {
        let closed = format!(
            "{} block{} closed of {} equations",
            frame.sccs_so_far.len(),
            if frame.sccs_so_far.len() == 1 {
                ""
            } else {
                "s"
            },
            self.n_nodes,
        );
        let mut notes = vec![format!("\u{2014} {} on the stack", frame.stack.len())];
        if let Some(largest) = frame.sccs_so_far.iter().map(Vec::len).max()
            && largest > 1
        {
            notes.push(format!("\u{00b7} largest block: {largest} equations"));
        }
        (closed, notes)
    }

    /// **The report's form** (Decision 20): the graph as egui lays it out
    /// (`equation_world_pos`, the dependency edges, labels truncated as egui truncates
    /// them), and per frame its text and its state — each node's closed block
    /// (`scc_membership`) or whether it is on the stack, the node being visited, and the
    /// edge the step is on, in egui's colour for it. For each followable name, the nodes
    /// egui rings in gold (`equation_mentions`, egui's rule).
    pub fn to_json(&self, followable: &[String]) -> serde_json::Value {
        use serde_json::json;
        let hex = |c: egui::Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
        let frames: Vec<serde_json::Value> = self
            .playback
            .frames()
            .iter()
            .map(|frame| {
                let (icon, heading) = step_description(&frame.step, &self.node_names);
                let (closed, notes) = self.progress(frame);
                let on_stack: HashSet<usize> = frame.stack.iter().copied().collect();
                let state: Vec<serde_json::Value> =
                    scc_membership(self.n_nodes, &frame.sccs_so_far)
                        .into_iter()
                        .enumerate()
                        .map(|(i, scc)| match scc {
                            Some(k) => json!(k),
                            None if on_stack.contains(&i) => json!(-1),
                            None => serde_json::Value::Null,
                        })
                        .collect();
                let edge = match &frame.step {
                    TarjanStep::ExploreEdge { from, to }
                    | TarjanStep::TreeEdge { from, to }
                    | TarjanStep::BackEdge { from, to }
                    | TarjanStep::Return { from, to } => Some(json!({
                        "from": from, "to": to,
                        "color": hex(match &frame.step {
                            TarjanStep::BackEdge { .. } => crate::colors::ANIM_FAIL,
                            TarjanStep::TreeEdge { .. } => crate::colors::ANIM_PATH_FOUND,
                            _ => crate::colors::ANIM_EXPLORE,
                        }),
                    })),
                    _ => None,
                };
                let visit = match &frame.step {
                    TarjanStep::Visit(v) => Some(*v),
                    _ => None,
                };
                json!({
                    "icon": icon, "heading": heading, "closed": closed, "notes": notes,
                    "state": state, "edge": edge, "visit": visit,
                })
            })
            .collect();
        let [r, g, b, _] = crate::colors::ANIM_EXPLORE.to_srgba_unmultiplied();
        json!({
            "interval": FRAME_INTERVAL,
            "goal": GOAL,
            "nodes": (0..self.n_nodes).map(|i| {
                let p = equation_world_pos(i, self.n_nodes);
                json!({
                    "x": p.x, "y": p.y,
                    "label": self.node_names.get(i).map_or_else(|| "?".to_owned(), |n| truncate_label(n, NODE_LABEL_MAX_CHARS)),
                    "name": self.node_names.get(i),
                })
            }).collect::<Vec<_>>(),
            "grid": [grid_cols(self.n_nodes), self.n_nodes.div_ceil(grid_cols(self.n_nodes))],
            "edges": self.adj.iter().enumerate().flat_map(|(from, deps)| deps.iter().map(move |&to| [from, to])).collect::<Vec<_>>(),
            "palette": crate::colors::SCC_PALETTE.iter().map(|&c| hex(c)).collect::<Vec<_>>(),
            "stack_fill": format!("rgba({r},{g},{b},0.7)"),
            "visit_stroke": hex(crate::colors::ANIM_PATH_FOUND),
            "closed_color": hex(crate::colors::ANIM_PATH_FOUND),
            "tracked_color": hex(crate::colors::TRACKED_GOLD),
            "label_zoom": crate::NODE_LABEL_ZOOM_THRESHOLD,
            "follow": followable.iter().filter_map(|name| {
                let nodes: Vec<usize> = (0..self.n_nodes).filter(|&i| self.equation_mentions(i, Some(name))).collect();
                (!nodes.is_empty()).then(|| (name.clone(), json!(nodes)))
            }).collect::<serde_json::Map<_, _>>(),
            "frames": frames,
        })
    }

    /// Whether equation `eq` references the tracked variable.
    ///
    /// Answered from the incidence matrix — `rows[eq]` holds exactly the
    /// columns that equation touches, which is the structural fact the
    /// structural phase computed. Previously this substring-searched the
    /// pretty-printed equation text, which could match a name occurring inside
    /// another name, inside a function call, or inside an origin label, and
    /// which `docs/identity-and-provenance.md` rules out as a standing principle.
    fn equation_mentions(&self, eq: usize, tracked: Option<&str>) -> bool {
        let Some(tracked) = tracked else { return false };
        let Some(col) = self
            .unknown_names
            .iter()
            .position(|n| crate::identifier_index::same_variable(n, tracked))
        else {
            return false;
        };
        self.rows.get(eq).is_some_and(|cols| cols.contains(&col))
    }

    /// Returns `true` on the frame the Debug button is clicked — the caller
    /// owns the bridge state needed to actually arm a session.
    #[must_use]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        canvas: &mut Canvas,
        tracked: Option<&str>,
        arming: bool,
        debug_enabled: bool,
    ) -> bool {
        self.playback.sync_live();
        let live = self.playback.live_state(arming);

        // Nothing to show at all — no recorded frames and no live session.
        if self.playback.is_empty() && !arming {
            ui.label("No Tarjan trace available.");
            return false;
        }

        let dt = ui.input(|i| i.stable_dt) as f64;
        if self.playback.tick(dt, live) {
            ui.ctx().request_repaint();
        }

        // --- Controls ---
        let debug_clicked =
            crate::animation_controls(ui, self.playback.controls(), live, debug_enabled);

        // A session is starting or the debugger is parked at the startup gate,
        // so no frames have arrived. The controls above stay rendered (disabled)
        // rather than the whole row vanishing until the first Continue.
        if self.playback.frames().is_empty() {
            ui.add_space(4.0);
            ui.label("Waiting for first frame from debugger\u{2026}");
            ui.ctx().request_repaint();
            return debug_clicked;
        }

        // --- Step description ---
        if let Some(frame) = self.playback.current() {
            ui.horizontal(|ui| {
                let (icon, desc) = step_description(&frame.step, &self.node_names);
                ui.label(egui::RichText::new(icon).size(16.0));
                ui.label(desc);
            });
            self.render_running_state(ui, frame);
        }

        ui.add_space(4.0);

        // --- Dependency graph visualization ---
        self.draw_graph(ui, canvas, tracked);

        debug_clicked
    }

    fn draw_graph(&self, ui: &mut egui::Ui, canvas: &mut Canvas, tracked: Option<&str>) {
        // Lay out nodes in a grid arrangement.
        let cols = grid_cols(self.n_nodes);
        let grid_rows = self.n_nodes.div_ceil(cols);
        let bounds = egui::Rect::from_min_size(
            egui::pos2(-1.0, -1.0),
            egui::vec2(cols as f32 + 2.0, grid_rows as f32 + 2.0),
        );
        let (_response, view, painter) = canvas.show(ui, bounds);

        let visuals = ui.visuals();
        let bg = visuals.extreme_bg_color;
        painter.rect_filled(view.to_screen_rect(bounds), egui::CornerRadius::ZERO, bg);

        let Some(frame) = self.playback.current() else {
            return;
        };

        let on_stack: HashSet<usize> = frame.stack.iter().copied().collect();
        let in_scc = scc_membership(self.n_nodes, &frame.sccs_so_far);

        let scc_colors = crate::colors::SCC_PALETTE;

        // Same function the camera aims with — see `equation_world_pos`.
        let node_pos = |i: usize| equation_world_pos(i, self.n_nodes);

        // Draw edges (dependency arrows).
        let edge_color = visuals.weak_text_color().gamma_multiply(0.3);
        for (from, deps) in self.adj.iter().enumerate() {
            for &to in deps {
                let p1 = view.to_screen(node_pos(from));
                let p2 = view.to_screen(node_pos(to));
                painter.line_segment([p1, p2], egui::Stroke::new(1.0, edge_color));
            }
        }

        // Highlight the current step's edge.
        match &frame.step {
            TarjanStep::ExploreEdge { from, to }
            | TarjanStep::TreeEdge { from, to }
            | TarjanStep::BackEdge { from, to }
            | TarjanStep::Return { from, to } => {
                let p1 = view.to_screen(node_pos(*from));
                let p2 = view.to_screen(node_pos(*to));
                let color = match &frame.step {
                    TarjanStep::BackEdge { .. } => crate::colors::ANIM_FAIL,
                    TarjanStep::TreeEdge { .. } => crate::colors::ANIM_PATH_FOUND,
                    _ => crate::colors::ANIM_EXPLORE,
                };
                painter.line_segment([p1, p2], egui::Stroke::new(2.5, color));
            }
            _ => {}
        }

        // Draw nodes.
        let node_radius = view.zoom() * 0.3;
        let font = egui::FontId::proportional((view.zoom() * 0.2).min(14.0));
        // Iterate `in_scc` rather than `0..n_nodes`: it is built as
        // `vec![None; self.n_nodes]` directly above, so the bounds are the same
        // by construction — and indexing a second collection by a range index is
        // what `needless_range_loop` warns about.
        for (i, scc_of_node) in in_scc.iter().enumerate() {
            let center = view.to_screen(node_pos(i));
            let fill = if let Some(scc_idx) = *scc_of_node {
                scc_colors[scc_idx % scc_colors.len()]
            } else if on_stack.contains(&i) {
                crate::colors::ANIM_EXPLORE.gamma_multiply(0.7)
            } else {
                visuals.widgets.inactive.bg_fill
            };
            let stroke_color = match &frame.step {
                TarjanStep::Visit(v) if *v == i => crate::colors::ANIM_PATH_FOUND,
                _ => visuals.widgets.inactive.fg_stroke.color,
            };
            painter.circle(
                center,
                node_radius,
                fill,
                egui::Stroke::new(1.5, stroke_color),
            );
            let is_tracked_node = self.equation_mentions(i, tracked);
            if is_tracked_node {
                painter.circle_stroke(
                    center,
                    node_radius + 2.0,
                    egui::Stroke::new(2.5, crate::colors::TRACKED_GOLD),
                );
            }
            if view.zoom() >= crate::NODE_LABEL_ZOOM_THRESHOLD {
                let label = self.node_names.get(i).map_or_else(
                    || "?".to_owned(),
                    |n| truncate_label(n, NODE_LABEL_MAX_CHARS),
                );
                painter.text(
                    center + egui::vec2(0.0, node_radius + view.zoom() * 0.12),
                    egui::Align2::CENTER_TOP,
                    label,
                    font.clone(),
                    if is_tracked_node {
                        crate::colors::TRACKED_GOLD
                    } else {
                        visuals.text_color().gamma_multiply(0.8)
                    },
                );
            }
        }
    }
}

/// The goal sentence under the step, on both surfaces.
const GOAL: &str = "find groups of equations that must be solved together. A group \u{2014} a \
     strongly connected component \u{2014} is a set of equations each of which depends on the \
     others, so none can be solved first. Everything else can be ordered and solved one at a \
     time.";

fn step_description(step: &TarjanStep, names: &[String]) -> (&'static str, String) {
    let name = |i: usize| names.get(i).map(String::as_str).unwrap_or("?");
    match step {
        // Clapper board, as on every other opening frame — `34c22d56`.
        //
        // `equation_of_node` is deliberately not rendered: this animation only
        // ever draws a traversal whose nodes *are* equation indices
        // (`traversal_addressing` refuses the others), so for anything shown
        // here the map is `None` and saying so would be noise. A condensed
        // traversal never reaches this pane.
        TarjanStep::Start { n_nodes, .. } => (
            "\u{1f3ac}",
            format!("Starting point: {n_nodes} nodes, nothing visited and no component closed yet"),
        ),
        TarjanStep::Visit(v) => (
            "\u{1f50d}",
            format!("Visiting node {} ({}): assigned index/lowlink", v, name(*v)),
        ),
        TarjanStep::ExploreEdge { from, to } => (
            "\u{1f449}",
            format!(
                "Exploring edge {} ({}) \u{2192} {} ({})",
                from,
                name(*from),
                to,
                name(*to)
            ),
        ),
        TarjanStep::TreeEdge { from, to } => (
            "\u{1f332}",
            format!(
                "Tree edge: {} ({}) \u{2192} {} ({}) \u{2014} unvisited, recursing",
                from,
                name(*from),
                to,
                name(*to)
            ),
        ),
        TarjanStep::BackEdge { from, to } => (
            "\u{1f519}",
            format!(
                "Back edge: {} ({}) \u{2192} {} ({}) \u{2014} on stack, cycle detected!",
                from,
                name(*from),
                to,
                name(*to)
            ),
        ),
        TarjanStep::Return { from, to } => (
            "\u{21a9}",
            format!(
                "Returning from {} ({}) to {} ({}): updating lowlink",
                to,
                name(*to),
                from,
                name(*from)
            ),
        ),
        TarjanStep::SccFound { root, members } => {
            let member_names: Vec<&str> = members.iter().map(|&m| name(m)).collect();
            (
                "\u{1f3af}",
                format!(
                    "SCC found! Root: {} ({}). Members ({}): [{}]",
                    root,
                    name(*root),
                    members.len(),
                    member_names.join(", "),
                ),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equations land on a square-ish grid, one world unit apart, centred in their cell.
    ///
    /// This is the arithmetic camera aiming depends on. Claude cannot see whether the
    /// view then *looks* right — that is what the fixture lab is for — but it can
    /// check that aiming and drawing compute the same place, which is the failure that
    /// would be near-invisible: a camera landing one cell off looks plausible.
    #[test]
    fn equation_positions_tile_a_square_grid() {
        // 9 nodes -> 3 columns.
        assert_eq!(grid_cols(9), 3);
        assert_eq!(equation_world_pos(0, 9), egui::pos2(0.5, 0.5));
        assert_eq!(equation_world_pos(2, 9), egui::pos2(2.5, 0.5));
        assert_eq!(equation_world_pos(3, 9), egui::pos2(0.5, 1.5));
        assert_eq!(equation_world_pos(8, 9), egui::pos2(2.5, 2.5));

        // 10 nodes -> 4 columns (ceil(sqrt(10)) = 4), so the grid is ragged.
        assert_eq!(grid_cols(10), 4);
        assert_eq!(equation_world_pos(4, 10), egui::pos2(0.5, 1.5));

        // A single node must not divide by zero.
        assert_eq!(grid_cols(1), 1);
        assert_eq!(equation_world_pos(0, 1), egui::pos2(0.5, 0.5));
    }

    /// Aiming past the end is refused, not clamped.
    ///
    /// A lab naming an equation the model does not have is a bug *in the lab*.
    /// Clamping would aim somewhere plausible and hide it; refusing surfaces it, and
    /// the caller turns the `false` into a visible notice.
    #[test]
    fn aiming_past_the_last_equation_is_refused() {
        let anim = TarjanAnimation {
            playback: Playback::recorded(Vec::new(), FRAME_INTERVAL),
            n_nodes: 4,
            node_names: vec!["a".into(), "b".into(), "c".into(), "d".into()],
            rows: vec![Vec::new(); 4],
            unknown_names: Vec::new(),
            adj: vec![Vec::new(); 4],
        };
        let mut canvas = Canvas::default();
        assert!(
            anim.aim_at_equation(&mut canvas, 3),
            "the last equation is aimable"
        );
        assert!(
            !anim.aim_at_equation(&mut canvas, 4),
            "one past the end is not"
        );
        assert!(!anim.aim_at_equation(&mut canvas, 999));
    }

    use serde_json::json;

    fn sample_report() -> serde_json::Value {
        json!({
            "matching": [
                { "equation": "f_x[0]", "unknown": "der(x)" },
                { "equation": "f_x[1]", "unknown": "y" },
                { "equation": "f_x[2]", "unknown": "z" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 3,
                "n_var": 3,
                "unknown_names": ["der(x)", "y", "z"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [1, 2] },
                    { "equation": "f_x[2]", "unknowns": [0, 2] },
                ],
            }
        })
    }

    /// A recorded animation over [`sample_report`]'s system, from hand-built
    /// steps.
    ///
    /// **Replaces `TarjanAnimation::from_incidence`**, which ran matching and
    /// then Tarjan from scratch. The tests below assert playback behaviour —
    /// not empty, starts paused, reports no live session — and none cares where
    /// the steps came from, so running two real algorithms to get them made
    /// tests about a pause button depend on both.
    ///
    /// The steps must satisfy `traversal_addressing`: the opening `Start` has
    /// to declare `equation_of_node: None` and span this matrix's equation
    /// count, because that is the check stopping a condensed traversal's
    /// renumbered indices from being drawn on these rows.
    fn recorded_animation() -> TarjanAnimation {
        let mat = IncidenceMatrix::from_report(&sample_report()).expect("sample matrix");
        let n_eq = mat.n_eq();
        let matching = vec![MatchingRecord {
            step: rumoca_phase_structural::MatchingStep::Start {
                n_equations: n_eq,
                n_unknowns: mat.n_var(),
            },
            match_eq: (0..n_eq).map(Some).collect(),
        }];
        let record = |step: TarjanStep, stack: Vec<usize>, sccs: Vec<Vec<usize>>| TarjanRecord {
            step,
            stack,
            sccs_so_far: sccs,
        };
        let mut segment = vec![record(
            TarjanStep::Start {
                n_nodes: n_eq,
                equation_of_node: None,
            },
            Vec::new(),
            Vec::new(),
        )];
        // One singleton component per row: the smallest traversal that is a
        // real traversal.
        for node in 0..n_eq {
            segment.push(record(TarjanStep::Visit(node), vec![node], Vec::new()));
            segment.push(record(
                TarjanStep::SccFound {
                    root: node,
                    members: vec![node],
                },
                Vec::new(),
                (0..=node).map(|n| vec![n]).collect(),
            ));
        }
        TarjanAnimation::from_captured_frames(&mat, &matching, &[segment])
            .expect("the fixture steps address this matrix")
    }

    #[test]
    fn tarjan_animation_from_captured_frames_produces_frames() {
        let anim = recorded_animation();
        assert!(!anim.is_empty());
    }

    /// A recorded animation must report that no live session is running, so the
    /// Debug button and the playback controls stay enabled — see
    /// `recorded_animation_reports_no_live_session` in `matching_anim` for the
    /// full account, **including the correction**: this used to say
    /// `live_debug_lifecycle` depends on it, and that function no longer exists.
    #[test]
    fn recorded_animation_reports_no_live_session() {
        let anim = recorded_animation();
        assert_eq!(
            anim.live_state(false),
            crate::LiveState::Idle,
            "a recorded animation has no live session running",
        );
    }

    #[test]
    fn tarjan_animation_starts_paused() {
        let anim = recorded_animation();
        assert_eq!(anim.position().0, 0);
    }

    #[test]
    fn step_description_produces_text_for_all_variants() {
        let names = vec!["eq0".to_string(), "eq1".to_string()];
        let steps = vec![
            TarjanStep::Visit(0),
            TarjanStep::ExploreEdge { from: 0, to: 1 },
            TarjanStep::TreeEdge { from: 0, to: 1 },
            TarjanStep::BackEdge { from: 1, to: 0 },
            TarjanStep::Return { from: 0, to: 1 },
            TarjanStep::SccFound {
                root: 0,
                members: vec![1, 0],
            },
        ];
        for step in &steps {
            let (icon, desc) = step_description(step, &names);
            assert!(!icon.is_empty());
            assert!(!desc.is_empty());
        }
    }

    // `live_mode_receives_all_frames` is retired here for the same reasons it
    // was in `matching_anim`: channel draining is `Playback`'s and tested in
    // `playback::tests`, and spawning is `live_trace::spawn_structural_live`'s,
    // which all three animations now share. One test of the helper covers what
    // three animation-level tests did, where the code actually is.

    #[test]
    fn build_dep_graph_constructs_adjacency() {
        // 3 equations, 3 unknowns:
        //   eq0 references vars {0, 1}, matched to var 0
        //   eq1 references vars {1, 2}, matched to var 1
        //   eq2 references vars {0, 2}, matched to var 2
        //
        // Matching: eq0→var0, eq1→var1, eq2→var2
        //
        // Dependencies (off-diagonal references through matching):
        //   eq0 refs var1 (not its match) → var1 owned by eq1 → eq0 depends on eq1
        //   eq1 refs var2 (not its match) → var2 owned by eq2 → eq1 depends on eq2
        //   eq2 refs var0 (not its match) → var0 owned by eq0 → eq2 depends on eq0
        let mat = IncidenceMatrix::from_report(&sample_report()).unwrap();
        let match_eq = vec![Some(0), Some(1), Some(2)];
        let match_var = vec![Some(0), Some(1), Some(2)];

        let adj = build_dep_graph(&mat, &match_eq, &match_var);
        assert_eq!(adj.len(), 3);
        assert_eq!(adj[0], vec![1], "eq0 should depend on eq1");
        assert_eq!(adj[1], vec![2], "eq1 should depend on eq2");
        assert_eq!(adj[2], vec![0], "eq2 should depend on eq0");
    }

    #[test]
    fn build_dep_graph_no_self_loops() {
        // An equation that references its own matched variable should not
        // produce a self-loop in the dependency graph.
        let report = json!({
            "matching": [
                { "equation": "e0", "unknown": "u0" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 1,
                "n_var": 1,
                "unknown_names": ["u0"],
                "rows": [
                    { "equation": "e0", "unknowns": [0] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        let match_eq = vec![Some(0)];
        let match_var = vec![Some(0)];

        let adj = build_dep_graph(&mat, &match_eq, &match_var);
        assert!(
            adj[0].is_empty(),
            "self-reference through match should not create a dependency"
        );
    }

    #[test]
    fn build_dep_graph_unmatched_var_ignored() {
        // A variable that isn't matched to any equation should not create
        // dependencies (it has no owner equation to point to).
        let report = json!({
            "matching": [
                { "equation": "e0", "unknown": "u0" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 1,
                "n_var": 2,
                "unknown_names": ["u0", "u1"],
                "rows": [
                    { "equation": "e0", "unknowns": [0, 1] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        let match_eq = vec![Some(0)];
        let match_var = vec![Some(0), None];

        let adj = build_dep_graph(&mat, &match_eq, &match_var);
        assert!(
            adj[0].is_empty(),
            "unmatched variable should not create a dependency"
        );
    }

    /// **Each node is mapped to the component that closed over it.**
    ///
    /// Could not be written before `scc_membership` left `draw_graph`: the map
    /// was built inside the painter, and `egui_kittest` cannot reach a canvas.
    /// It decides what colour every node is drawn in, so a wrong map is a wrong
    /// picture with nothing on screen admitting it.
    #[test]
    fn scc_membership_maps_each_node_to_the_component_that_closed_it() {
        // Two components, and node 2 in neither yet — the state mid-traversal,
        // which is the whole reason this view exists.
        let map = scc_membership(4, &[vec![0], vec![1, 3]]);
        assert_eq!(map, vec![Some(0), Some(1), None, Some(1)]);

        // Before anything is closed, every node is unassigned. This is the
        // opening frame, and it must not colour a single node.
        assert_eq!(scc_membership(3, &[]), vec![None, None, None]);
    }

    /// **A component naming a node this graph cannot place is skipped, not fatal.**
    ///
    /// The inline version indexed `map[node]`, so this input panicked *while
    /// painting*. It cannot arise from `tarjan_scc_with_trace`, whose components
    /// come from the same node range — but a panic in the paint path fires once
    /// per frame and gives a user nothing to act on, so the renderer skips what
    /// it cannot place and draws the rest.
    #[test]
    fn a_component_naming_an_unplaceable_node_is_skipped() {
        let map = scc_membership(2, &[vec![0, 7]]);
        assert_eq!(map, vec![Some(0), None], "node 7 does not exist here");
        assert_eq!(scc_membership(0, &[vec![3]]), Vec::<Option<usize>>::new());
    }
}
