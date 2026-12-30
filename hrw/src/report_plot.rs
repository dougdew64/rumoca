//! **The report's Simulation tab** — the page's counterpart of the window's
//! Simulation tab (`gpui/src/window/run.rs`, `gpui/src/plots.rs`), from
//! `simulation_view::to_json` (Doug, 2026-12-04: the report takes the window's tabs,
//! egui's then, Simulation included).
//!
//! Laid out as the window lays it out: the trajectory plot, then *Solver diagnostics* — the step
//! size on a log axis and the BDF order, each step held flat over the interval it covered
//! and an overshoot's discarded tail dashed (`plot_labels::run_drawings`) — or the note
//! that the backend reports no steps. The three plots share one x span and one y-axis
//! width, so a time sits at the same x in each, and their x axes move together: scroll to
//! zoom, drag to pan, double-click to reset. Every label is Rust's: the axes and the
//! legend sentence (`simulation_view`), the solver steps' hover text
//! (`plot_labels::solver_step_label` per step, its off-step format repeated here), and the
//! trajectory's, which follows `plot_labels::trajectory_label`'s format, published as
//! decimal places.
//!
//! Every plot marks each event Rumoca entered Event Mode for, dashed, and a walk's moments in
//! the system, solid and labelled (`box._moments`); the pointer on a marker shows its detail,
//! worded in Rust (`simulation_view::markers_json`, `compile_report::CheckedMoment::detail`).
//!
//! What the window has that the page does not is live: the stop-time slider, the
//! tolerance menu and *Start simulation* start runs; the page states what its run used.

/// Styles for the tab.
pub const PLOT_CSS: &str = r#"
.sim p { margin: 0.25rem 0; }
.sim .sim-error { color: #d14343; font-family: var(--vscode-editor-font-family, ui-monospace, monospace); white-space: pre-wrap; }
.sim .sim-warn { color: #d14343; }
.sim .sim-stop { font-weight: 600; }
.sim .sim-heading { font-weight: 600; margin-top: 0.75rem; }
.sim .sim-plot { position: relative; border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px;
  margin: 0.25rem 0 0.5rem; cursor: crosshair; user-select: none; }
.sim .sim-plot svg { display: block; width: 100%; height: 100%; }
.sim .sim-plot .axis text { fill: currentColor; fill-opacity: 0.7; font: 11px system-ui, sans-serif; }
.sim .sim-plot .axis line { stroke: currentColor; stroke-opacity: 0.15; }
.sim .sim-plot .plot-frame { fill: none; stroke: currentColor; stroke-opacity: 0.3; }
.sim .sim-plot .cursor { stroke: currentColor; stroke-opacity: 0.4; stroke-dasharray: 3 3; }
.sim .sim-plot path.curve { fill: none; }
.sim .sim-plot path.dashed { stroke-dasharray: 3 2; }
.sim .sim-plot .moment-label { font: 11px system-ui, sans-serif; }
.sim .sim-plot .moment-backing { fill: var(--page-bg); }
.sim .sim-events { display: inline-flex; gap: 0.3rem; align-items: center; cursor: pointer; font-size: 0.9em; }
.sim .sim-tip { position: absolute; z-index: 3; padding: 4px 8px; border-radius: 4px; pointer-events: none; white-space: pre;
  font: 12px/1.4 var(--vscode-editor-font-family, ui-monospace, monospace);
  background: var(--vscode-editorHoverWidget-background, Canvas); border: 1px solid var(--vscode-editorHoverWidget-border, #8886); }
.sim details.sim-legend { margin: 0.25rem 0; }
.sim .sim-legend-items { display: flex; flex-wrap: wrap; gap: 0.1rem 0.9rem; max-height: 9rem; overflow: auto;
  font: 12px var(--vscode-editor-font-family, ui-monospace, monospace); }
.sim .sim-legend-items span { cursor: pointer; display: inline-flex; gap: 0.3rem; align-items: center; }
.sim .sim-legend-items span.off { opacity: 0.35; }
.sim .sim-browse-heading { margin: 0.3rem 0.5rem 0.1rem; opacity: 0.7; font-size: 0.9em; }
.sim .sim-browse-controls { display: flex; gap: 0.8rem; align-items: center; margin: 0.2rem 0; }
.sim .sim-browse-filter { width: 18rem; font: inherit; padding: 2px 6px;
  color: inherit; background: var(--vscode-input-background, transparent); border: 1px solid var(--vscode-panel-border, #8886); border-radius: 4px; }
.sim .sim-browse-rows { max-height: 16rem; overflow: auto; border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px; padding: 0.2rem 0;
  font: 12px var(--vscode-editor-font-family, ui-monospace, monospace); }
.sim .sim-browse-var, .sim .sim-browse-branch { cursor: pointer; padding: 1px 0.5rem; display: flex; gap: 0.4rem; align-items: center; }
.sim .sim-browse-var:hover, .sim .sim-browse-branch:hover { background: var(--vscode-list-hoverBackground, #8882); }
.sim .sim-browse-var span { opacity: 0.75; }
.sim .sim-browse-var.on span { opacity: 1; }
.sim .sim-browse-var i { display: inline-block; width: 9px; height: 9px; border-radius: 50%; background: #8886; }
.sim .sim-mark { font-weight: normal; font-size: 0.85em; opacity: 0.7; border: 1px solid #8886; border-radius: 3px; padding: 0 3px; }
.sim .sim-browse-more { margin: 0.2rem 0.5rem; opacity: 0.7; }
.sim .sim-legend-items i { display: inline-block; width: 14px; height: 3px; }
"#;

/// The drawing script: `window.hrwDrawSimulation(box, sim)`; `box._follow(name)` draws the
/// followed series as the window does (gold, three pixels wide).
pub const PLOT_JS: &str = r#"
(function () {
  'use strict';
  const NS = 'http://www.w3.org/2000/svg';
  function svg(tag, attrs, parent) {
    const e = document.createElementNS(NS, tag);
    for (const k in attrs) e.setAttribute(k, attrs[k]);
    if (parent) parent.append(e);
    return e;
  }
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  // Tick positions at a "nice" step covering [lo, hi].
  function ticks(lo, hi, want) {
    const span = hi - lo;
    if (!(span > 0)) return [lo];
    const raw = span / want;
    const mag = Math.pow(10, Math.floor(Math.log10(raw)));
    const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) || 10 * mag;
    const out = [];
    for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : v);
    return out;
  }
  const fmt = (v) => {
    const a = Math.abs(v);
    return a !== 0 && (a < 1e-3 || a >= 1e5) ? v.toExponential(1) : String(+v.toPrecision(6));
  };
  // One y-axis width for every plot (the window's is `LEFT` in `gpui/src/plots.rs`,
  // 64 too), so the plots' x axes line up.
  const LEFT = 64, RIGHT = 12, TOP = 8, BOTTOM = 26;

  window.hrwDrawSimulation = function (box, sim) {
    box.classList.add('sim');
    if (!sim.simulated) {
      if (sim.settings) box.append(el('p', 'rv-weak', sim.settings));
      if (sim.error) box.append(el('p', 'sim-error', sim.error));
      if (sim.not_run) box.append(el('p', 'rv-weak', sim.not_run));
      return;
    }
    box.append(el('p', 'rv-weak', sim.settings));
    if (sim.non_finite) box.append(el('p', 'sim-warn', sim.non_finite));
    if (sim.termination) box.append(el('p', 'sim-stop', sim.termination));
    const times = sim.times;
    const span = sim.x_span || [times[0], times[times.length - 1]];
    const view = { x0: span[0], x1: span[1] };
    const plots = [];
    let followed = null;
    // Markers (`simulation_view::markers_json`): each event Rumoca entered Event Mode for,
    // dashed, in every plot; and a walk's moments in the system (`box._moments`), solid and
    // labelled on the trajectories. The pointer near one shows its detail.
    const markers = sim.markers || [];
    let moments = [];
    let showEvents = false; // until its box is checked, as in the window
    function drawMarkers(g, p, labelled) {
      const [top, bottom] = [TOP, p.height - BOTTOM];
      const inView = (m) => m.t >= view.x0 && m.t <= view.x1;
      if (showEvents) {
        for (const m of markers.filter(inView)) {
          const x = p.sx(m.t);
          svg('line', { class: 'marker event', x1: x, x2: x, y1: top, y2: bottom,
            stroke: sim.event_color, 'stroke-dasharray': '4 3', 'stroke-width': 1 }, g);
        }
      }
      // Labels go in rows, each moved down until it clears the one before it in its row.
      const rowEnds = [];
      for (const m of moments.filter(inView)) {
        const x = p.sx(m.t);
        svg('line', { class: 'marker moment', x1: x, x2: x, y1: top, y2: bottom,
          stroke: sim.moment_color, 'stroke-width': 1.5 }, g);
        if (!labelled) continue;
        const width = m.label.length * 6.5;
        // Right of its line, or left of it where the plot ends too soon (the window's rule).
        const [w] = [p.holder.clientWidth || 800];
        const start = x + 3 + width > w - RIGHT ? x - 3 - width : x + 3;
        let row = rowEnds.findIndex((end) => end < start);
        if (row < 0) { row = rowEnds.length; rowEnds.push(0); }
        rowEnds[row] = start + width + 6;
        const y = top + 12 + row * 14;
        // On the plot's background, so the lines behind it do not cross the words.
        svg('rect', { class: 'moment-backing', x: start - 2, y: y - 11, width: width + 4, height: 14 }, g);
        svg('text', { class: 'moment-label', x: start, y, fill: sim.moment_color }, g).textContent = m.label;
      }
    }
    // The marker within a few pixels of `px`, the nearer kind first: a moment, then an event.
    function markerNear(p, px) {
      const near = (list) => list.find((m) => Math.abs(p.sx(m.t) - px) <= 4);
      return near(moments) || (showEvents ? near(markers) : null);
    }
    // A large run starts with every curve hidden (`shown_at_first`, the window's rule).
    const hidden = new Set(sim.shown_at_first === false ? sim.series.map((s) => s.name) : []);

    // One plot: a frame with axes, whose `draw` maps data to the current x view.
    function plot(height, yRange, yTicks, yLabel, drawData, hoverLabel) {
      const holder = el('div', 'sim-plot');
      holder.style.height = height + 'px';
      const root = svg('svg', {}, holder);
      const axis = svg('g', { class: 'axis' }, root);
      const clip = 'c' + Math.random().toString(36).slice(2);
      const clipRect = svg('rect', {}, svg('clipPath', { id: clip }, svg('defs', {}, root)));
      const data = svg('g', { 'clip-path': `url(#${clip})` }, root);
      const frame = svg('rect', { class: 'plot-frame' }, root);
      const cursor = svg('line', { class: 'cursor' }, root);
      cursor.style.display = 'none';
      const tip = el('div', 'sim-tip');
      tip.hidden = true;
      holder.append(tip);
      const p = { holder, height };
      const size = () => [holder.clientWidth || 800, height];
      p.sx = (x) => { const [w] = size(); return LEFT + ((x - view.x0) / (view.x1 - view.x0)) * (w - LEFT - RIGHT); };
      p.sy = (y) => TOP + (1 - (y - yRange[0]) / (yRange[1] - yRange[0])) * (height - TOP - BOTTOM);
      p.xAt = (px) => { const [w] = size(); return view.x0 + ((px - LEFT) / (w - LEFT - RIGHT)) * (view.x1 - view.x0); };
      p.yAt = (py) => yRange[0] + (1 - (py - TOP) / (height - TOP - BOTTOM)) * (yRange[1] - yRange[0]);
      p.draw = function () {
        const [w, h] = size();
        for (const r of [clipRect, frame]) {
          r.setAttribute('x', LEFT); r.setAttribute('y', TOP);
          r.setAttribute('width', Math.max(0, w - LEFT - RIGHT)); r.setAttribute('height', Math.max(0, h - TOP - BOTTOM));
        }
        axis.replaceChildren();
        const yt = typeof yTicks === 'function' ? yTicks() : yTicks;
        for (const x of ticks(view.x0, view.x1, 8)) {
          const px = p.sx(x);
          svg('line', { x1: px, x2: px, y1: TOP, y2: h - BOTTOM }, axis);
          svg('text', { x: px, y: h - BOTTOM + 14, 'text-anchor': 'middle' }, axis).textContent = fmt(x);
        }
        for (const [y, text] of yt) {
          const py = p.sy(y);
          svg('line', { x1: LEFT, x2: w - RIGHT, y1: py, y2: py }, axis);
          svg('text', { x: LEFT - 6, y: py + 4, 'text-anchor': 'end' }, axis).textContent = text;
        }
        svg('text', { x: 12, y: TOP + (h - TOP - BOTTOM) / 2, 'text-anchor': 'middle',
          transform: `rotate(-90 12 ${TOP + (h - TOP - BOTTOM) / 2})` }, axis).textContent = yLabel;
        svg('text', { x: w - RIGHT, y: h - 3, 'text-anchor': 'end' }, axis).textContent = 'time';
        data.replaceChildren();
        // Under the curves, so a marker never hides one; labels only on the trajectories.
        drawMarkers(data, p, p === plots[0]);
        drawData(data, p);
      };
      p.cursorAt = function (x) {
        if (x === null) { cursor.style.display = 'none'; return; }
        const px = p.sx(x);
        cursor.setAttribute('x1', px); cursor.setAttribute('x2', px);
        cursor.setAttribute('y1', TOP); cursor.setAttribute('y2', height - BOTTOM);
        cursor.style.display = '';
      };
      holder.addEventListener('mousemove', (ev) => {
        const b = holder.getBoundingClientRect();
        const px = ev.clientX - b.left, py = ev.clientY - b.top;
        if (drag && ev.buttons) return;
        const x = p.xAt(px);
        for (const q of plots) q.cursorAt(x);
        let text = hoverLabel(x, p.yAt(py), px, py);
        const marker = markerNear(p, px);
        if (marker) text = marker.detail + (text ? '\n\n' + text : '');
        if (!text) { tip.hidden = true; return; }
        tip.textContent = text;
        tip.hidden = false;
        tip.style.left = Math.min(px + 14, b.width - tip.offsetWidth - 4) + 'px';
        tip.style.top = Math.min(py + 14, b.height - tip.offsetHeight - 4) + 'px';
      });
      holder.addEventListener('mouseleave', () => { tip.hidden = true; for (const q of plots) q.cursorAt(null); });
      // The x axes move together, as the window's plots share one time axis.
      holder.addEventListener('wheel', (ev) => {
        ev.preventDefault();
        const b = holder.getBoundingClientRect();
        const x = p.xAt(ev.clientX - b.left);
        const k = Math.exp(ev.deltaY * 0.0015);
        view.x0 = x - (x - view.x0) * k;
        view.x1 = x + (view.x1 - x) * k;
        redraw();
      }, { passive: false });
      let drag = null;
      holder.addEventListener('mousedown', (ev) => { drag = { x: ev.clientX, x0: view.x0, x1: view.x1 }; });
      window.addEventListener('mouseup', () => { drag = null; });
      holder.addEventListener('mousemove', (ev) => {
        if (!drag || !ev.buttons) return;
        const [w] = size();
        const dx = ((ev.clientX - drag.x) / (w - LEFT - RIGHT)) * (drag.x1 - drag.x0);
        view.x0 = drag.x0 - dx; view.x1 = drag.x1 - dx;
        redraw();
      });
      // Seeing the whole run again also fits the trajectories to the whole run, undoing
      // a walk stop's window (`box._show`).
      holder.addEventListener('dblclick', () => { view.x0 = span[0]; view.x1 = span[1]; fitTo = []; fitY(); redraw(); });
      plots.push(p);
      return holder;
    }
    function redraw() { for (const p of plots) p.draw(); }
    // A polyline through [x, y] points (null y breaks it), in screen space.
    function path(points, p) {
      let d = '', pen = false;
      for (const [x, y] of points) {
        if (y === null || y === undefined) { pen = false; continue; }
        d += (pen ? 'L' : 'M') + p.sx(x).toFixed(1) + ' ' + p.sy(y).toFixed(1);
        pen = true;
      }
      return d;
    }

    // ---- The trajectories ----
    // The vertical span fits the curves shown, over the whole run, as the window's does
    // (`Plots::y_span` in `gpui/src/plots.rs`): hiding a large curve lets the small ones
    // fill the plot.
    const yRange = [0, 1];
    // The window the trajectories are fitted to: none (the whole run), or a walk stop's.
    let fitTo = [];
    // Over the whole run, or, for a walk's plot stop, over the stop's window alone.
    function fitY(from = -Infinity, to = Infinity) {
      let lo = Infinity, hi = -Infinity;
      for (const s of sim.series) {
        if (hidden.has(s.name)) continue;
        s.values.forEach((v, i) => {
          if (v !== null && times[i] >= from && times[i] <= to) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
        });
      }
      if (!(lo < hi)) { lo = (isFinite(lo) ? lo : 0) - 1; hi = (isFinite(hi) ? hi : 0) + 1; }
      const pad = (hi - lo) * 0.05;
      yRange[0] = lo - pad;
      yRange[1] = hi + pad;
    }
    fitY();
    // The legend lists only the curves on the plot (Doug, 2026-12-23); a click on one
    // takes it off. The rest are added from the browser beneath the plot.
    const legend = el('details', 'sim-legend');
    legend.open = true;
    legend.append(el('summary', null, sim.legend));
    const items = el('div', 'sim-legend-items');
    legend.append(items);
    function drawLegend() {
      items.replaceChildren();
      for (const s of sim.series) {
        if (hidden.has(s.name)) continue;
        const item = el('span');
        const swatch = el('i');
        swatch.style.background = s.color;
        item.append(swatch, s.name);
        item.dataset.name = s.name;
        item.addEventListener('click', () => toggle(s.name));
        items.append(item);
      }
      legend.hidden = items.children.length === 0;
    }
    // Put a curve on the plot or take it off, everywhere it shows.
    function toggle(name) {
      if (hidden.has(name)) hidden.delete(name); else hidden.add(name);
      drawLegend();
      noneShown();
      fitY(...fitTo);
      redraw();
      drawBrowser();
    }
    box.append(legend);
    // While no curve is shown, the plot says why (`none_shown_note`).
    const noneNote = el('p', 'sim-none-shown', sim.none_shown || '');
    box.append(noneNote);
    function noneShown() {
      noneNote.hidden = !(sim.none_shown && hidden.size === sim.series.length);
    }
    noneShown();
    // The window's *Events* check box: shows or hides Rumoca's event markers.
    if (markers.length) {
      const toggle = el('label', 'sim-events');
      const check = document.createElement('input');
      check.type = 'checkbox';
      check.checked = showEvents;
      toggle.title = sim.events_toggle_tip;
      toggle.append(check, ' ' + sim.events_toggle);
      check.addEventListener('change', () => { showEvents = check.checked; redraw(); });
      box.append(toggle);
    }
    const label = sim.label;
    box.append(plot(sim.diagnostics ? 360 : 520, yRange, () => ticks(yRange[0], yRange[1], 6).map((y) => [y, fmt(y)]), 'value',
      (g, p) => {
        for (const s of sim.series) {
          if (hidden.has(s.name)) continue;
          const on = s.name === followed;
          for (const [a, b] of s.segments) {
            const pts = [];
            for (let i = a; i < b; i++) pts.push([times[i], s.values[i]]);
            svg('path', { class: 'curve', d: path(pts, p), stroke: on ? sim.tracked_color : s.color,
              'stroke-width': on ? 3 : 1 }, g);
          }
        }
      },
      (x, y, px, py) => {
        // The nearest sample in time, then the visible series nearest the pointer there.
        let i = 0, j = times.length - 1;
        while (j - i > 1) { const m = (i + j) >> 1; if (times[m] < x) i = m; else j = m; }
        const k = Math.abs(times[i] - x) <= Math.abs(times[j] - x) ? i : j;
        let best = null, dist = 12;
        const p = plots[0];
        for (const s of sim.series) {
          const v = s.values[k];
          if (hidden.has(s.name) || v === null) continue;
          const d = Math.abs(p.sy(v) - py);
          if (d < dist && Math.abs(p.sx(times[k]) - px) < 12) { dist = d; best = [s, v]; }
        }
        // `plot_labels::trajectory_label`: the series, its time and value, or the cursor.
        return best
          ? `${best[0].name}\nt = ${times[k].toFixed(label.t_decimals)}\nvalue = ${best[1].toFixed(label.value_decimals)}`
          : `t = ${x.toFixed(label.t_decimals)}\nvalue = ${y.toFixed(label.value_decimals)}`;
      }));

    // ---- The variable browser (`variable_browser`), appended beneath the plots ----
    // The window's browser: a filter, *Hide constants*, then *Start here* and the tree in
    // the model's structure, or the filtered names. Every word and every order is Rust's.
    const br = sim.browser || { tree: [], order: [], start_here: [], marks: [], meanings: {} };
    const expanded = new Set();
    let hideConstant = true;
    const folded = (i) => hideConstant && (br.marks[i] || []).includes('constant');
    const browser = el('div', 'sim-browser');
    browser.append(el('p', 'sim-browse-heading', br.heading || ''));
    const controls = el('div', 'sim-browse-controls');
    const filter = document.createElement('input');
    filter.type = 'search';
    filter.className = 'sim-browse-filter';
    filter.placeholder = br.filter_hint || '';
    const hideBox = el('label', 'sim-events');
    const hideCheck = document.createElement('input');
    hideCheck.type = 'checkbox';
    hideCheck.checked = true;
    hideBox.title = (br.meanings || {}).constant || '';
    hideBox.append(hideCheck, ' ' + (br.hide_constant || ''));
    controls.append(filter, hideBox);
    const rowsBox = el('div', 'sim-browse-rows');
    browser.append(controls, rowsBox);
    filter.addEventListener('input', () => drawBrowser());
    hideCheck.addEventListener('change', () => { hideConstant = hideCheck.checked; drawBrowser(); });
    function variableRow(i, label, depth) {
      const s = sim.series[i];
      const row = el('div', 'sim-browse-var' + (hidden.has(s.name) ? '' : ' on'));
      row.dataset.name = s.name;
      row.style.paddingLeft = (0.5 + depth) + 'rem';
      const dot = el('i');
      dot.style.background = hidden.has(s.name) ? '' : s.color;
      row.append(dot, el('span', null, label));
      for (const m of br.marks[i] || []) {
        const badge = el('b', 'sim-mark', m);
        badge.title = br.meanings[m] || '';
        row.append(badge);
      }
      row.addEventListener('click', () => toggle(s.name));
      return row;
    }
    // How many variables under a node the browser lists.
    const under = (n) => (n.series !== null && !folded(n.series) ? 1 : 0)
      + n.children.reduce((sum, c) => sum + under(c), 0);
    function treeRows(nodes, depth) {
      for (const n of nodes) {
        const count = under(n);
        if (count === 0) continue;
        if (n.children.length === 0) { rowsBox.append(variableRow(n.series, n.label, depth)); continue; }
        const open = expanded.has(n.path);
        const row = el('div', 'sim-browse-branch', `${open ? '\u25be' : '\u25b8'} ${n.label}  (${count})`);
        row.dataset.path = n.path;
        row.style.paddingLeft = (0.5 + depth) + 'rem';
        row.addEventListener('click', () => {
          if (open) expanded.delete(n.path); else expanded.add(n.path);
          drawBrowser();
        });
        rowsBox.append(row);
        if (open) {
          if (n.series !== null && !folded(n.series)) rowsBox.append(variableRow(n.series, n.label, depth + 1));
          treeRows(n.children, depth + 1);
        }
      }
    }
    function drawBrowser() {
      rowsBox.replaceChildren();
      const text = filter.value.trim().toLowerCase();
      if (text) {
        // `variable_browser::filtered`: names holding the text, in Rust's order.
        const found = br.order.filter((i) => sim.series[i].name.toLowerCase().includes(text) && !folded(i));
        for (const i of found.slice(0, br.matches_listed)) rowsBox.append(variableRow(i, sim.series[i].name, 0));
        if (found.length > br.matches_listed) {
          rowsBox.append(el('p', 'sim-browse-more', `and ${found.length - br.matches_listed}${br.more_matches_tail}`));
        }
        return;
      }
      const start = br.start_here.filter((i) => !folded(i));
      if (br.start_here.length) {
        rowsBox.append(el('p', 'sim-browse-heading', br.start_here_heading));
        for (const i of start) rowsBox.append(variableRow(i, sim.series[i].name, 0));
        rowsBox.append(el('p', 'sim-browse-heading', br.everything_heading));
      }
      treeRows(br.tree, 0);
    }
    drawLegend();
    drawBrowser();

    // ---- The plant behind the clock (`plant_clock`), for a realtime co-simulation ----
    if (sim.clock) {
      const ck = sim.clock;
      box.append(el('p', 'sim-clock-heading', ck.heading));
      let lo = Infinity, hi = -Infinity;
      for (const [, y] of ck.line) { lo = Math.min(lo, y); hi = Math.max(hi, y); }
      const pad = hi > lo ? (hi - lo) * 0.05 : 1;
      const cRange = [lo - pad, hi + pad];
      box.append(plot(120, cRange, () => ticks(cRange[0], cRange[1], 4).map((y) => [y, fmt(y)]), 'ms behind',
        (g, p) => {
          svg('path', { class: 'curve', d: path(ck.line, p), stroke: ck.color, 'stroke-width': 1.5 }, g);
          for (const [t, y] of ck.missed) svg('circle', { class: 'missed', cx: p.sx(t), cy: p.sy(y), r: 3, fill: ck.missed_color }, g);
        },
        (x) => {
          let best = 0;
          for (let i = 1; i < ck.line.length; i++) if (Math.abs(ck.line[i][0] - x) < Math.abs(ck.line[best][0] - x)) best = i;
          return ck.labels[best];
        }));
    }

    // ---- Solver diagnostics ----
    box.append(el('p', 'sim-heading', sim.diagnostics_heading));
    const dg = sim.diagnostics;
    if (!dg) {
      box.append(el('p', null, sim.no_diagnostics));
    } else {
      // `plot_labels::step_at`: the latest step covering the time.
      const stepAt = (x) => {
        for (let i = dg.steps.length - 1; i >= 0; i--) if (dg.steps[i].start <= x && x <= dg.steps[i].t) return i;
        return null;
      };
      const runs = (g, p, list, color, name) => {
        for (const run of list) {
          svg('path', { class: 'curve', d: path(run.kept, p), stroke: color, 'stroke-width': 1.5 }, g);
          if (run.discarded) svg('path', { class: 'curve dashed', d: path(run.discarded, p), stroke: color, 'stroke-width': 1.5 }, g);
        }
      };
      const range = (list) => {
        let a = Infinity, b = -Infinity;
        for (const run of list) for (const pts of [run.kept, run.discarded || []]) for (const [, y] of pts) { a = Math.min(a, y); b = Math.max(b, y); }
        return a < b ? [a, b] : [a - 1, b + 1];
      };
      // Step size on a log axis: ticks at whole decades, labelled as the step size they
      // stand for (`plot_labels::log_step_tick`'s clean-decade form).
      const [hlo, hhi] = range(dg.step_size);
      const hRange = [Math.floor(hlo), Math.ceil(hhi)];
      const decades = [];
      for (let k = hRange[0]; k <= hRange[1]; k++) decades.push([k, `1e${k}`]);
      const stepHover = (log) => (x, y) => {
        const i = stepAt(x);
        if (i !== null) return dg.steps[i].label;
        const shown = log ? Math.pow(10, y) : y;
        // `plot_labels::solver_step_label`'s off-step format; Rust writes no `+` in an
        // exponent, so neither does this.
        return `t = ${x.toFixed(6)}\ny = ${shown.toExponential(3).replace('e+', 'e')}`;
      };
      box.append(plot(140, hRange, decades, dg.step_axis,
        (g, p) => runs(g, p, dg.step_size, dg.step_color), stepHover(true)));
      const [olo, ohi] = range(dg.order);
      const oRange = [Math.min(0, olo) - 0.3, ohi + 0.3];
      const orders = [];
      for (let k = Math.ceil(oRange[0]); k <= oRange[1]; k++) orders.push([k, String(k)]);
      box.append(plot(110, oRange, orders, dg.order_axis,
        (g, p) => runs(g, p, dg.order, dg.order_color), stepHover(false)));
    }
    // Beneath the plots, as in the window.
    box.append(browser);
    box._follow = function (name) { followed = name; redraw(); };
    // A walk's moments in the system (`compile_report::check_moments`), each `{t, label,
    // detail}`, marked from now on.
    box._moments = function (list) { moments = list || []; redraw(); };
    box._redraw = redraw;
    // A walk's plot stop (`compile_report::attach_walk`): only these curves, over this
    // window, with the vertical span fitted to what they do inside it (a run's later
    // spike would otherwise flatten a stop about its first seconds). The legend says
    // which are shown, and the reader can change any of it afterwards.
    box._show = function (names, from, to) {
      hidden.clear();
      for (const s of sim.series) if (!names.includes(s.name)) hidden.add(s.name);
      drawLegend();
      drawBrowser();
      noneShown();
      view.x0 = from;
      view.x1 = to;
      fitTo = [from, to];
      fitY(from, to);
      redraw();
    };
    redraw();
    // Drawn while hidden, the plots had no width: draw again when they get one.
    if (window.ResizeObserver) new ResizeObserver(redraw).observe(box);
  };
})();
"#;
