//! **The compilation report's replays** — the page's counterparts of live HRW's ▶ views
//! (Doug, 2026-12-04: the report takes the window's tabs, egui's then; the replays are
//! step 4).
//!
//! One player for all of them, laid out as the window's replay control row (egui's
//! then, `gpui/src/views/replay.rs` now): ▶ Play / ⏸ Pause, ⏮ Reset, ◀ Back, Step ▶, the
//! frame label (`crate::frame_label`, sent per frame from Rust), and the speed in
//! milliseconds, starting at the view's own interval. **Without the window's Debug
//! button**: a live session drives a real run from a breakpoint, which is a live feature
//! the report does not have.
//!
//! Each replay's frames are composed in Rust (each animation's `to_json`), and a renderer
//! here draws one frame; the player owns the cursor.

/// The frame labels for a replay of `n` frames (`crate::frame_label`).
pub fn frame_labels(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| crate::frame_label(i, n, crate::LiveState::Idle))
        .collect()
}

/// A replay with its frames' labels, and what to say while it has none.
pub fn labelled(mut replay: serde_json::Value) -> serde_json::Value {
    let n = replay["frames"].as_array().map_or(0, Vec::len);
    replay["labels"] = serde_json::json!(frame_labels(n));
    replay["no_frames"] = serde_json::json!(crate::frame_label(0, 0, crate::LiveState::Idle));
    replay
}

/// What a frame says, without how it is drawn: what a question asked at this frame
/// carries (`bridge::AnimationView::frame_context`).
pub fn frame_context(frame: &serde_json::Value) -> serde_json::Value {
    let mut said = frame.clone();
    if let Some(said) = said.as_object_mut() {
        for drawn in ["icon", "color", "marks", "state", "strong", "details_weak"] {
            said.remove(drawn);
        }
    }
    said
}

/// Styles for the player and the renderers.
pub const REPLAY_CSS: &str = r#"
.rp-controls { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; margin: 0.25rem 0 0.5rem; }
.rp-controls .rp-sep { width: 1px; align-self: stretch; background: var(--vscode-panel-border, #8886); margin: 0 0.25rem; }
.rp-controls input[type=range] { width: 9rem; }
.rp-frame p { margin: 0.2rem 0; }
.rp-frame .rp-weak { opacity: 0.65; }
.rp-frame .rp-strong { font-weight: 600; }
.rp-frame .rp-icon { font-size: 16px; margin-right: 0.4rem; }
.rp-frame .rp-goal { font-style: italic; }
.rp-frame .rp-warn { color: #c98a00; margin-top: 0.5rem; }
.rp-frame table.rp-sequence { border-collapse: collapse; }
.rp-frame table.rp-sequence td { padding: 0.05rem 0.6rem 0.05rem 0; }
.rp-frame table.rp-sequence tr:nth-child(even) { background: #8881; }
.rp-frame .rp-mono { font-family: var(--vscode-editor-font-family, ui-monospace, monospace); }
.rp-frame .rp-lanes { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 1rem; }
.rp-frame .rp-mono { white-space: pre; }
.rp-frame .rp-lanes .rp-mono { white-space: pre-wrap; overflow-wrap: anywhere; }
.rp-graph { position: relative; height: 65vh; border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px;
  overflow: hidden; cursor: grab; user-select: none; }
.rp-graph svg { width: 100%; height: 100%; display: block; }
.rp-graph .rp-bg { fill: var(--vscode-input-background, #8881); }
.rp-graph .rp-edges line { stroke: currentColor; stroke-opacity: 0.25; }
.rp-graph .rp-node { fill: var(--vscode-button-secondaryBackground, #8884); stroke: currentColor; stroke-opacity: 0.6; }
.rp-graph .rp-labels text { fill: currentColor; fill-opacity: 0.8; font-family: system-ui, sans-serif; }
"#;

/// The player and the renderers: `window.hrwReplay(box, replay, render)` draws the
/// controls and calls `render(frameIndex, into)` whenever the cursor moves;
/// `window.hrwReplayRenderers` holds each view's renderer, by its slug.
pub const REPLAY_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  window.hrwReplay = function (box, replay, render) {
    const n = replay.frames.length;
    if (n === 0) {
      // Never offered empty (`replays_json`), but a player must not index frame 0.
      box.append(el('p', 'rv-weak', replay.no_frames));
      return;
    }
    const controls = el('div', 'rp-controls');
    const play = el('button', null, '▶ Play');
    const reset = el('button', null, '⏮ Reset');
    const back = el('button', null, '◀ Back');
    const step = el('button', null, 'Step ▶');
    const label = el('span', 'rp-label');
    const speedLabel = el('span', null, 'Speed:');
    const speed = el('input');
    speed.type = 'range'; speed.min = 50; speed.max = 2000;
    speed.value = Math.round(replay.interval * 1000);
    const speedText = el('span');
    controls.append(play, reset, back, step, el('span', 'rp-sep'), label, el('span', 'rp-sep'), speedLabel, speed, speedText);
    const frame = el('div', 'rp-frame');
    // What persists between frames (a replay's canvas, which keeps its zoom), below the
    // frame's text.
    const keep = el('div', 'rp-keep');
    box.append(controls, frame, keep);
    let cursor = 0, playing = false, timer = null;
    function show() {
      label.textContent = replay.labels[cursor];
      play.textContent = playing ? '⏸ Pause' : '▶ Play';
      back.disabled = playing || cursor === 0;
      step.disabled = playing || cursor + 1 >= n;
      back.title = back.disabled && !playing ? 'Already at the first frame' : '';
      step.title = step.disabled && !playing ? 'Already at the last frame' : '';
      speedText.textContent = speed.value + 'ms';
      frame.replaceChildren();
      render(cursor, frame, keep);
    }
    function tick() {
      if (!playing) return;
      // Hidden (another tab is showing): pause, rather than play on unseen.
      if (box.offsetParent === null) { playing = false; show(); return; }
      if (cursor + 1 >= n) { playing = false; show(); return; }
      cursor += 1; show();
      timer = setTimeout(tick, Number(speed.value));
    }
    play.addEventListener('click', () => {
      if (playing) { playing = false; clearTimeout(timer); show(); return; }
      if (cursor + 1 >= n) cursor = 0;
      playing = true; show();
      timer = setTimeout(tick, Number(speed.value));
    });
    reset.addEventListener('click', () => { playing = false; clearTimeout(timer); cursor = 0; show(); });
    back.addEventListener('click', () => { if (cursor > 0) { cursor -= 1; show(); } });
    step.addEventListener('click', () => { if (cursor + 1 < n) { cursor += 1; show(); } });
    speed.addEventListener('input', () => { speedText.textContent = speed.value + 'ms'; });
    box._seek = (i) => { playing = false; clearTimeout(timer); cursor = Math.max(0, Math.min(n - 1, i)); show(); };
    show();
  };

  // A matrix replay's canvas, made once in `keep` and given each frame's marks.
  function matrixFrame(r, i, keep, opts) {
    if (!keep._matrix) {
      keep._matrix = el('div');
      keep.append(keep._matrix);
      window.hrwDrawMatrix(keep._matrix, 'replay', r, opts || {});
      if (window.hrwFollowed !== undefined && keep._matrix._follow) keep._matrix._follow(window.hrwFollowed);
    }
    const f = r.frames[i];
    // A matching frame's pairs (`match_eq`), each drawn with Rust's `pair_marks`, under
    // the step's own marks.
    const pairs = [];
    if (f.match_eq && r.pair_marks) {
      f.match_eq.forEach((col, row) => {
        if (col === null || col === undefined) return;
        for (const m of r.pair_marks) pairs.push(Object.assign({}, m, { r: row, col }));
      });
    }
    keep._matrix._marks(pairs.concat(f.marks));
  }

  const NS = 'http://www.w3.org/2000/svg';
  function svg(tag, attrs, parent) {
    const e = document.createElementNS(NS, tag);
    for (const k in attrs) e.setAttribute(k, attrs[k]);
    if (parent) parent.append(e);
    return e;
  }

  // **BLT ▶'s graph** (`tarjan_anim::to_json`), drawn once in `keep` as the data lays it
  // out — nodes on `tarjan_anim`'s grid, the dependency edges faint — with pan and zoom
  // (drag, scroll, double-click to fit). `_frame(f)` colours it for one frame.
  function graph(r, keep) {
    const frame = el('div', 'rp-graph');
    keep.append(frame);
    const root = svg('svg', {}, frame);
    const world = svg('g', {}, root);
    const [cols, rows] = r.grid;
    svg('rect', { class: 'rp-bg', x: -1, y: -1, width: cols + 2, height: rows + 2 }, world);
    const edges = svg('g', { class: 'rp-edges' }, world);
    for (const [a, b] of r.edges) {
      svg('line', { x1: r.nodes[a].x, y1: r.nodes[a].y, x2: r.nodes[b].x, y2: r.nodes[b].y, 'vector-effect': 'non-scaling-stroke' }, edges);
    }
    const active = svg('line', { 'stroke-width': 2.5, 'vector-effect': 'non-scaling-stroke' }, world);
    const nodes = r.nodes.map((n) => {
      const c = svg('circle', { class: 'rp-node', cx: n.x, cy: n.y, r: 0.3, 'stroke-width': 1.5, 'vector-effect': 'non-scaling-stroke' }, world);
      const t = svg('title', {}, c);
      t.textContent = n.name || '';
      return c;
    });
    const rings = svg('g', {}, world);
    const labels = svg('g', { class: 'rp-labels' }, world);
    r.nodes.forEach((n) => {
      const t = svg('text', { x: n.x, y: n.y + 0.42, 'text-anchor': 'middle', 'dominant-baseline': 'hanging' }, labels);
      t.textContent = n.label;
    });
    let scale = 1, tx = 0, ty = 0;
    function apply() {
      world.setAttribute('transform', `translate(${tx},${ty}) scale(${scale})`);
      const show = scale >= r.label_zoom;
      labels.style.display = show ? '' : 'none';
      labels.setAttribute('font-size', Math.min(scale * 0.2, 14) / scale);
    }
    function fit() {
      const w = frame.clientWidth || 800, h = frame.clientHeight || 500;
      scale = Math.max(1, Math.min(w / (cols + 2), h / (rows + 2)));
      tx = (w - (cols + 2) * scale) / 2 + scale; ty = (h - (rows + 2) * scale) / 2 + scale;
      apply();
    }
    frame.addEventListener('wheel', (ev) => {
      ev.preventDefault();
      const b = frame.getBoundingClientRect();
      const sx = ev.clientX - b.left, sy = ev.clientY - b.top;
      const next = Math.max(0.5, Math.min(400, scale * Math.exp(-ev.deltaY * 0.0015)));
      tx = sx - (sx - tx) * (next / scale); ty = sy - (sy - ty) * (next / scale); scale = next; apply();
    }, { passive: false });
    let drag = null;
    frame.addEventListener('mousedown', (ev) => { drag = { x: ev.clientX, y: ev.clientY, tx, ty }; });
    window.addEventListener('mouseup', () => { drag = null; });
    frame.addEventListener('mousemove', (ev) => {
      if (!drag || !ev.buttons) return;
      tx = drag.tx + ev.clientX - drag.x; ty = drag.ty + ev.clientY - drag.y; apply();
    });
    frame.addEventListener('dblclick', fit);
    fit();
    if (window.ResizeObserver) {
      let sized = frame.clientWidth > 0;
      new ResizeObserver(() => { if (!sized && frame.clientWidth > 0) { sized = true; fit(); } }).observe(frame);
    }
    let followed = window.hrwFollowed || null;
    let current = null;
    frame._frame = function (f) {
      current = f;
      f.state.forEach((k, i) => {
        const c = nodes[i];
        c.style.fill = k === null || k === undefined ? '' : k === -1 ? r.stack_fill : r.palette[k % r.palette.length];
        c.style.stroke = f.visit === i ? r.visit_stroke : '';
      });
      if (f.edge) {
        const a = r.nodes[f.edge.from], b = r.nodes[f.edge.to];
        active.setAttribute('x1', a.x); active.setAttribute('y1', a.y);
        active.setAttribute('x2', b.x); active.setAttribute('y2', b.y);
        active.style.stroke = f.edge.color; active.style.display = '';
      } else {
        active.style.display = 'none';
      }
      rings.replaceChildren();
      const hit = new Set((followed && Object.prototype.hasOwnProperty.call(r.follow, followed) && r.follow[followed]) || []);
      for (const i of hit) {
        svg('circle', { cx: r.nodes[i].x, cy: r.nodes[i].y, r: 0.36, fill: 'none', stroke: r.tracked_color, 'stroke-width': 2.5, 'vector-effect': 'non-scaling-stroke' }, rings);
      }
      Array.from(labels.children).forEach((t, i) => { t.style.fill = hit.has(i) ? r.tracked_color : ''; });
    };
    // *Find variable*: a ring, as in the window, on each node whose equation mentions the name.
    frame._follow = function (name) { followed = name; if (current) frame._frame(current); };
    frame.classList.add('mx');
    return frame;
  }

  window.hrwReplayRenderers = {
    // **BLT ▶** (`tarjan_anim`): the step, the goal, the blocks closed, and the graph.
    TarjanAnim(r, i, into, keep) {
      const f = r.frames[i];
      const head = el('p');
      head.append(el('span', 'rp-icon', f.icon), f.heading);
      into.append(head);
      const goal = el('p', 'rp-weak');
      goal.append('Goal: ', r.goal);
      into.append(goal);
      const progress = el('p');
      const closed = el('span', 'rp-strong', f.closed);
      closed.style.color = r.closed_color;
      progress.append(closed);
      for (const note of f.notes) progress.append(' ', el('span', 'rp-weak', note));
      into.append(progress);
      if (!keep._graph) keep._graph = graph(r, keep);
      keep._graph._frame(f);
    },
    // **Tearing ▶** (`tearing_anim`): the step in its Rust-chosen colour, the goal, what is torn
    // and causal so far, the solve sequence, and the run-plan sentence.
    TearingAnim(r, i, into) {
      const f = r.frames[i];
      const head = el('p', 'rp-strong');
      head.append(el('span', 'rp-icon', f.icon));
      const text = el('span', null, f.heading);
      text.style.color = f.color;
      head.append(text);
      into.append(head);
      const goal = el('p', 'rp-goal', r.goal);
      goal.style.color = r.goal_color;
      into.append(goal, el('p', null, f.torn), el('p', null, f.causal));
      if (f.sequence.length) {
        into.append(el('p', 'rp-strong', r.sequence_heading));
        const table = el('table', 'rp-sequence');
        for (const row of f.sequence) {
          const tr = el('tr');
          row.forEach((cell, k) => tr.append(el('td', k ? 'rp-mono' : null, cell)));
          table.append(tr);
        }
        into.append(table);
      }
      if (f.run_plan) into.append(el('p', 'rp-warn', f.run_plan));
    },
    // **Connections ▶** (`connection_anim`): the step, its set's variables or the
    // equations it generated, the goal, the progress line, and the lanes so far.
    Connections(r, i, into) {
      const f = r.frames[i];
      const head = el('p', 'rp-strong');
      head.append(el('span', 'rp-icon', f.icon));
      const text = el('span', null, f.heading);
      text.style.color = f.color;
      head.append(text);
      into.append(head);
      for (const v of f.variables) into.append(el('div', 'rp-mono', v));
      for (const e of f.equations) { const d = el('div', 'rp-mono', e); d.style.color = r.equation_color; into.append(d); }
      const goal = el('p', 'rp-goal', r.goal);
      goal.style.color = r.explore_color;
      into.append(goal, el('p', null, f.progress));
      if (!f.lanes.length) return;
      into.append(el('hr'));
      const intro = el('p', 'rp-goal', r.lanes_intro);
      intro.style.color = r.explore_color;
      into.append(intro);
      const lanes = el('div', 'rp-lanes');
      for (const lane of f.lanes) {
        const col = el('div');
        const h = el('p', 'rp-strong', lane.heading);
        h.style.color = lane.color;
        col.append(h);
        for (const set of lane.sets) {
          col.append(el('p', 'rp-strong', set.heading));
          for (const v of set.variables) col.append(el('div', 'rp-mono', v));
          if (!set.equations.length) col.append(el('div', 'rp-weak rp-goal', r.not_yet));
          for (const e of set.equations) { const d = el('div', 'rp-mono', e); d.style.color = r.equation_color; col.append(d); }
        }
        lanes.append(col);
      }
      into.append(lanes);
    },
    // **pre() lowering ▶** (`pre_lowering_anim`): the site and its terms, the current
    // one marked, then every site with the current one coloured.
    PreLowering(r, i, into) {
      const f = r.frames[i];
      if (f.heading !== null) {
        const head = el('p');
        const icon = el('span', 'rp-icon', f.icon);
        icon.style.color = f.color;
        head.append(icon, el('span', 'rp-strong', f.heading));
        into.append(head);
        for (const d of f.details) into.append(el('p', 'rp-weak', d));
        for (const [term, current] of f.terms) {
          const t = el('div', 'rp-mono' + (current ? '' : ' rp-weak'), term);
          if (current) t.style.color = f.color;
          into.append(t);
        }
      }
      into.append(el('p', 'rp-strong', f.sites_heading));
      for (const [line, current] of f.sites) {
        const t = el('div', 'rp-mono' + (current ? '' : ' rp-weak'), line);
        if (current) t.style.color = r.current_color;
        into.append(t);
      }
    },
    // **Matching ▶** (`matching_anim::frame_text`, and `matrixFrame` above): the step, the goal,
    // how much is matched, and the matrix with the partial matching and the step marked.
    MatchingAnim(r, i, into, keep) {
      const f = r.frames[i];
      const head = el('p');
      head.append(el('span', 'rp-icon', f.icon), f.heading);
      into.append(head);
      const goal = el('p', 'rp-weak');
      goal.append('Goal: ', r.goal);
      into.append(goal);
      const progress = el('p');
      const matched = el('span', 'rp-strong', f.matched);
      matched.style.color = f.complete ? r.complete_color : r.progress_color;
      progress.append(matched);
      if (f.unmatched) progress.append(' ', el('span', 'rp-weak', f.unmatched));
      into.append(progress);
      matrixFrame(r, i, keep);
    },
    // **Reduction ▶** (`reduction_anim::frame_text`): the record, its details, and the
    // running line.
    Animate(r, i, into) {
      const f = r.frames[i];
      const head = el('p', f.strong ? 'rp-strong' : null);
      if (f.icon) head.append(el('span', 'rp-icon', f.icon));
      head.append(f.heading);
      into.append(head);
      for (const d of f.details) into.append(el('p', f.details_weak ? 'rp-weak' : null, d));
      into.append(el('p', 'rp-weak', f.running));
    },
  };
})();
"#;
