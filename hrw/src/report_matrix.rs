//! **The compilation report's Spy-plot and Incidence views** — the page's counterparts of
//! live HRW's custom-painted canvases (`crate::spyplot`, `crate::incidence_view`), added
//! when Doug decided the report takes the window's tabs (egui's then, 2026-12-04).
//!
//! Everything the picture says is Rust's: `spyplot::Plot::to_json` and
//! `incidence_view::IncidenceMatrix::to_report_json` give the cells, blocks, matching,
//! labels (already truncated), hover text and, per followable name, what is highlighted
//! when that name is followed. This module only lays it out: an SVG with HRW's colours
//! (from `crate::colors`), the level-of-detail thresholds the window uses too
//! ([`GRID_FROM`], [`NAMES_FROM`]), drag to pan, scroll to zoom, double-click to fit.
//!
//! **One click differs, because it is a live feature**: the window's click points at the
//! block or row; the page's adds the same node (`blocks › i`, `incidence › rows › i`)
//! to the question, in VS Code, through the tray (`compile_report::GATHER_JS`).

use crate::colors;
use crate::colors::Colour;

/// A matrix's cells get grid lines from this many screen pixels per cell, in the report
/// and in the GPUI window (`gpui/src/views/matrix.rs` reads it from here). The script
/// below spells it out; `the_scripts_thresholds_are_these` keeps the two the same.
pub const GRID_FROM: f32 = 6.0;
/// And row and column names from this many pixels per cell (at the normal text size).
pub const NAMES_FROM: f32 = 16.0;

fn rgba(c: Colour, alpha: f32) -> String {
    let [r, g, b, a] = c.parts();
    format!("rgba({r}, {g}, {b}, {:.3})", (f32::from(a) / 255.0) * alpha)
}

/// Styles for the two views, with HRW's colours (`crate::colors`).
pub fn matrix_css() -> String {
    format!(
        r#"
.mx {{ margin: 0.25rem 0 0.75rem; }}
.mx .mx-caption {{ opacity: 0.7; margin: 0.25rem 0; }}
.mx .mx-error {{ color: #d14343; opacity: 1; margin: 0.15rem 0; }}
.mx .mx-frame {{ position: relative; height: 70vh; border: 1px solid var(--vscode-panel-border, #8884);
  border-radius: 6px; overflow: hidden; cursor: grab; user-select: none; }}
.mx .mx-frame.dragging {{ cursor: grabbing; }}
.mx svg {{ width: 100%; height: 100%; display: block; }}
.mx .mx-bg {{ fill: var(--vscode-input-background, #8881); }}
.mx .mx-grid line {{ stroke: currentColor; stroke-opacity: {grid}; }}
.mx .mx-label {{ fill: currentColor; fill-opacity: 0.7; font-family: system-ui, sans-serif; }}
.mx .mx-hint {{ position: absolute; left: 6px; bottom: 4px; font-size: 11px; opacity: 0.6; pointer-events: none; }}
.mx .mx-tip {{ position: absolute; z-index: 3; max-width: 32rem; padding: 6px 9px; border-radius: 5px; pointer-events: none;
  font: 12.5px/1.45 system-ui, sans-serif; background: var(--vscode-editorHoverWidget-background, Canvas);
  border: 1px solid var(--vscode-editorHoverWidget-border, #8886); box-shadow: 0 2px 8px rgba(0,0,0,.25); }}
.mx .mx-tip .strong {{ font-weight: 600; }}
.mx .mx-tip .weak {{ opacity: 0.65; }}
.mx .mx-tip .mono {{ font-family: var(--vscode-editor-font-family, ui-monospace, monospace); white-space: pre-wrap; }}
.mx .mx-tip .small {{ font-size: 0.85em; }}
.mx .mx-tip hr {{ border: 0; border-top: 1px solid #8886; margin: 4px 0; }}
.mx .mx-tip .space {{ height: 4px; }}
.mx .matched {{ fill: {matched}; }}
.mx .coupled {{ fill: {coupled_fill}; stroke: {coupled}; }}
.mx .cell {{ fill: {cell}; }}
.mx .cell.faint {{ fill-opacity: 0.4; }}
.mx .cell.hover {{ fill: {hover}; }}
.mx .marker {{ fill: {marker}; }}
.mx .unmatched {{ fill: {unmatched}; }}
.mx .blt {{ fill: none; stroke: {blt}; }}
.mx .cross {{ fill: {cross}; }}
.mx .tracked-band {{ fill: {tracked_fill}; }}
.mx .tracked {{ fill: none; stroke: {gold}; }}
.mx .hover-scalar {{ fill: none; stroke: {matched}; }}
"#,
        grid = colors::GRID_ALPHA,
        matched = rgba(colors::OK_GREEN, 1.0),
        coupled_fill = rgba(colors::coupled_fill(), 1.0),
        coupled = rgba(colors::COUPLED_STROKE, 1.0),
        cell = rgba(colors::INCIDENCE_CELL, 1.0),
        hover = rgba(colors::INCIDENCE_HOVER, 1.0),
        marker = rgba(colors::MATCHED_MARKER, 1.0),
        unmatched = rgba(colors::UNMATCHED_BAND, 0.15),
        blt = rgba(colors::BLT_BOUNDARY, 1.0),
        cross = rgba(colors::INCIDENCE_HOVER, 0.12),
        tracked_fill = rgba(colors::TRACKED_FILL, 1.0),
        gold = rgba(colors::TRACKED_GOLD, 1.0),
    )
}

/// The drawing script: `window.hrwDrawMatrix(box, kind, m, opts)`, `kind` being `spy` or
/// `incidence` and `m` the Rust form above. `opts.path` is the node path a click adds
/// (`opts.stage`, `opts.stageName` name the stage). Returns nothing; `box._follow(name)`
/// applies *Find variable*.
pub const MATRIX_JS: &str = r#"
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
  // The thresholds, in screen pixels per cell: Rust's `GRID_FROM` and `NAMES_FROM`, which
  // the window's matrix view uses too.
  const GRID_ZOOM = 6, LABEL_ZOOM = 16;
  // Asked when drawing, not when this script loads: VS Code's API is the page's to set up.
  const inVscode = () => typeof acquireVsCodeApi === 'function';

  window.hrwDrawMatrix = function (box, kind, m, opts) {
    const spy = kind === 'spy';
    // `replay`: a matrix replay's canvas (Matching ▶): the incidence pattern
    // faint, and each frame's marks over it (`matrix_marks::Mark`, via `box._marks`).
    const replay = kind === 'replay';
    const nCols = spy ? m.n : m.n_unknowns;
    const nRows = spy ? m.n : m.n_equations;
    box.classList.add('mx');
    if (!replay) {
      const what = spy ? 'block' : 'cell';
      const hint = inVscode()
        ? `hover a ${what} to inspect, click to add it to the question`
        : `hover a ${what} to inspect`;
      box.append(el('p', 'mx-caption' + (m.problems.length ? ' mx-error' : ''), `${m.caption} — ${hint}`));
      for (const p of m.problems) box.append(el('p', 'mx-error', '⚠ ' + p));
    }
    const frame = el('div', 'mx-frame');
    box.append(frame);
    const root = svg('svg', {}, frame);
    const world = svg('g', {}, root);
    const tip = el('div', 'mx-tip');
    tip.hidden = true;
    const zoomHint = el('div', 'mx-hint', 'Zoom in to see row and column labels');
    frame.append(tip, zoomHint);

    const layer = (cls) => svg('g', cls ? { class: cls } : {}, world);
    svg('rect', { class: 'mx-bg', x: 0, y: 0, width: nCols, height: nRows }, world);
    const bands = layer();
    const followBands = layer();
    const crossLayer = layer();
    const grid = layer('mx-grid');
    const cells = layer();
    const overlay = layer();
    const markLayer = layer();
    // On a replay, the followed column is painted after the frame's marks, so over
    // them; on Incidence it is painted under the cells (`followBands`), as the window
    // paints them.
    const followTop = layer();
    const followLayer = layer();
    const hoverLayer = layer();
    const labels = layer('mx-labels');
    const line = (x1, y1, x2, y2) => svg('line', { x1, y1, x2, y2, 'vector-effect': 'non-scaling-stroke' }, grid);
    for (let c = 0; c <= nCols; c++) line(c, 0, c, nRows);
    for (let r = 0; r <= nRows; r++) line(0, r, nCols, r);
    const rect = (parent, cls, x, y, w, h, stroke) => svg('rect', Object.assign({ class: cls, x, y, width: w, height: h },
      stroke ? { 'stroke-width': stroke, 'vector-effect': 'non-scaling-stroke' } : {}), parent);

    // ---- The picture ----
    let cellAt = null;     // (col, row) -> what hovering it shows, or null
    let pathAt = null;     // (col, row) -> the node path a click adds, or null
    let tipFor = null;     // (col, row) -> [{kind, text}]
    let hoverDraw = null;  // (col, row) -> draws the hover marks
    if (replay) {
      m.equations.forEach((e, r) => {
        for (const c of e.unknown_columns || []) rect(cells, 'cell faint', c + 0.08, r + 0.08, 0.84, 0.84);
      });
      cellAt = (c, r) => (c >= 0 && c < nCols && r >= 0 && r < nRows ? { c, r } : null);
      pathAt = () => null;
      tipFor = (c, r) => [{ kind: 'weak', text: m.tip.row }, { kind: 'mono', text: m.equation_names[r] || '?' },
        { kind: 'space' }, { kind: 'weak', text: m.tip.col }, { kind: 'mono', text: m.unknown_names[c] || '?' }];
      hoverDraw = () => {};
    } else if (spy) {
      for (const b of m.blocks) {
        if (b.coupled) rect(overlay, 'coupled', b.start, b.start, b.size, b.size, 1.5);
        for (let i = 0; i < b.size; i++) rect(cells, 'matched', b.start + i + 0.12, b.start + i + 0.12, 0.76, 0.76);
      }
      const blockAt = (c, r) => m.blocks.find((b) => c >= b.start && c < b.start + b.size && r >= b.start && r < b.start + b.size) || null;
      cellAt = blockAt;
      pathAt = (c, r) => { const b = blockAt(c, r); return b ? opts.path.concat(['blocks', String(b.report_index)]) : null; };
      tipFor = (c, r) => blockAt(c, r).tooltip;
      hoverDraw = (c, r) => {
        const b = blockAt(c, r);
        if (b.coupled) rect(hoverLayer, 'coupled', b.start, b.start, b.size, b.size, 2.5).style.fill = 'none';
        else rect(hoverLayer, 'hover-scalar', b.start - 0.04, b.start - 0.04, 1.08, 1.08, 2);
      };
    } else {
      const colMatched = new Array(nCols).fill(false);
      m.equations.forEach((e) => { if (e.matched_column !== null && e.matched_column !== undefined) colMatched[e.matched_column] = true; });
      m.equations.forEach((e, r) => { if (e.matched_column === null || e.matched_column === undefined) rect(bands, 'unmatched', 0, r, nCols, 1); });
      colMatched.forEach((ok, c) => { if (!ok) rect(bands, 'unmatched', c, 0, 1, nRows); });
      const filled = new Set();
      m.equations.forEach((e, r) => {
        for (const c of e.unknown_columns || []) {
          filled.add(r * nCols + c);
          rect(cells, 'cell', c + 0.08, r + 0.08, 0.84, 0.84);
        }
      });
      m.equations.forEach((e, r) => {
        if (e.matched_column !== null && e.matched_column !== undefined) {
          svg('circle', { class: 'marker', cx: e.matched_column + 0.5, cy: r + 0.5, r: 0.2 }, overlay);
        }
      });
      for (const b of m.blt_blocks) {
        if (!b.equations.length || !b.unknowns.length) continue;
        const r0 = Math.min(...b.equations), r1 = Math.max(...b.equations);
        const c0 = Math.min(...b.unknowns), c1 = Math.max(...b.unknowns);
        rect(overlay, 'blt', c0, r0, c1 - c0 + 1, r1 - r0 + 1, b.coupled ? 2.5 : 1.5);
      }
      cellAt = (c, r) => (c >= 0 && c < nCols && r >= 0 && r < nRows ? { c, r } : null);
      pathAt = (c, r) => opts.path.concat(['incidence', 'rows', String(r)]);
      tipFor = (c, r) => {
        const e = m.equations[r] || {};
        const text = e.text || e.label || '?';
        const out = [{ kind: 'strong', text: filled.has(r * nCols + c) ? m.tip.filled : m.tip.empty },
          { kind: 'separator' }, { kind: 'weak', text: m.tip.row }, { kind: 'mono', text }];
        if (text !== e.label) out.push({ kind: 'weak small', text: e.label || '?' });
        out.push({ kind: 'space' }, { kind: 'weak', text: m.tip.col }, { kind: 'mono', text: m.unknowns[c] || '?' });
        return out;
      };
      hoverDraw = (c, r) => {
        rect(crossLayer, 'cross', 0, r, nCols, 1);
        rect(crossLayer, 'cross', c, 0, 1, nRows);
        if (filled.has(r * nCols + c)) rect(hoverLayer, 'cell hover', c + 0.08, r + 0.08, 0.84, 0.84);
      };
    }

    // ---- Pan and zoom ----
    let scale = 1, tx = 0, ty = 0, labelScale = null;
    function fit() {
      const w = frame.clientWidth || 800, h = frame.clientHeight || 600;
      scale = Math.max(0.5, Math.min((w - 24) / nCols, (h - 24) / (nRows + 1)));
      tx = (w - nCols * scale) / 2;
      ty = scale + 12;
      apply();
    }
    function apply() {
      world.setAttribute('transform', `translate(${tx},${ty}) scale(${scale})`);
      grid.style.display = scale >= GRID_ZOOM ? '' : 'none';
      const show = scale >= LABEL_ZOOM;
      labels.style.display = show ? '' : 'none';
      zoomHint.hidden = show;
      if (show && labelScale !== scale) drawLabels();
    }
    // The axis labels (egui's layout, kept): font 0.35 of a cell up to 14px,
    // columns at -45 degrees above the matrix, rows right-aligned to its left.
    function drawLabels() {
      labelScale = scale;
      labels.replaceChildren();
      const px = Math.min(scale * 0.35, 14);
      const size = px / scale;
      m.cols.forEach((name, c) => {
        const t = svg('text', { class: 'mx-label', 'font-size': size,
          transform: `translate(${c + 0.5},${-(px * 1.6) / scale}) rotate(-45)` }, labels);
        t.textContent = name;
      });
      m.rows.forEach((name, r) => {
        const t = svg('text', { class: 'mx-label', 'font-size': size, 'text-anchor': 'end',
          'dominant-baseline': 'middle', x: -(px * 0.5) / scale, y: r + 0.5 }, labels);
        t.textContent = name;
      });
    }
    const worldAt = (ev) => {
      const b = frame.getBoundingClientRect();
      return [(ev.clientX - b.left - tx) / scale, (ev.clientY - b.top - ty) / scale];
    };
    frame.addEventListener('wheel', (ev) => {
      ev.preventDefault();
      const b = frame.getBoundingClientRect();
      const sx = ev.clientX - b.left, sy = ev.clientY - b.top;
      const k = Math.exp(-ev.deltaY * 0.0015);
      const next = Math.max(0.2, Math.min(200, scale * k));
      tx = sx - (sx - tx) * (next / scale);
      ty = sy - (sy - ty) * (next / scale);
      scale = next;
      apply();
    }, { passive: false });
    let drag = null;
    frame.addEventListener('mousedown', (ev) => { drag = { x: ev.clientX, y: ev.clientY, tx, ty, moved: false }; });
    window.addEventListener('mouseup', () => { frame.classList.remove('dragging'); setTimeout(() => { drag = null; }, 0); });
    frame.addEventListener('dblclick', fit);

    // ---- Hover and click ----
    function drawTip(lines, ev) {
      tip.replaceChildren();
      for (const l of lines) {
        if (l.kind === 'separator') tip.append(el('hr'));
        else if (l.kind === 'space') tip.append(el('div', 'space'));
        else tip.append(el('div', l.kind, l.text));
      }
      if (inVscode() && !replay) {
        tip.append(el('div', 'space'), el('div', 'weak', spy
          ? 'click to add this block to the question'
          : 'click to add this equation’s incidence to the question'));
      }
      tip.hidden = false;
      const b = frame.getBoundingClientRect();
      const x = ev.clientX - b.left + 14, y = ev.clientY - b.top + 14;
      tip.style.left = Math.min(x, Math.max(4, b.width - tip.offsetWidth - 4)) + 'px';
      tip.style.top = Math.min(y, Math.max(4, b.height - tip.offsetHeight - 4)) + 'px';
    }
    let hovered = null;
    function hover(ev) {
      const [x, y] = worldAt(ev);
      const c = Math.floor(x), r = Math.floor(y);
      const at = cellAt(c, r);
      const key = at ? `${c},${r}` : null;
      if (key !== hovered) {
        hovered = key;
        hoverLayer.replaceChildren();
        crossLayer.replaceChildren();
        if (at) hoverDraw(c, r);
      }
      if (at) drawTip(tipFor(c, r), ev); else tip.hidden = true;
      return at ? [c, r] : null;
    }
    frame.addEventListener('mousemove', (ev) => {
      if (drag && ev.buttons) {
        const dx = ev.clientX - drag.x, dy = ev.clientY - drag.y;
        if (Math.abs(dx) + Math.abs(dy) > 3) { drag.moved = true; frame.classList.add('dragging'); }
        if (drag.moved) { tx = drag.tx + dx; ty = drag.ty + dy; apply(); tip.hidden = true; return; }
      }
      hover(ev);
    });
    frame.addEventListener('mouseleave', () => {
      tip.hidden = true; hovered = null; hoverLayer.replaceChildren(); crossLayer.replaceChildren();
    });
    frame.addEventListener('click', (ev) => {
      if (drag && drag.moved) return;
      const at = hover(ev);
      if (!at || !window.hrwAddItem) return;
      const path = pathAt(at[0], at[1]);
      if (path) window.hrwAddItem({ kind: 'node', stage_key: opts.stage, stage_name: opts.stageName, path });
    });

    // ---- Find variable: what the data highlights for the followed name ----
    box._follow = function (name) {
      followLayer.replaceChildren();
      followBands.replaceChildren();
      followTop.replaceChildren();
      const hit = name && m.follow && Object.prototype.hasOwnProperty.call(m.follow, name) ? m.follow[name] : undefined;
      if (hit === undefined) return;
      if (spy) {
        for (const i of hit) {
          const b = m.blocks[i];
          rect(followLayer, 'tracked', b.start - 0.04, b.start - 0.04, b.size + 0.08, b.size + 0.08, 2.5);
        }
      } else {
        rect(replay ? followTop : followBands, 'tracked-band', hit, 0, 1, nRows);
      }
    };
    // A replay frame's marks (`matrix_marks::Mark::to_json`), drawn as the window paints
    // them.
    box._marks = function (marks) {
      markLayer.replaceChildren();
      for (const k of marks) {
        const style = (e) => { e.style.fill = k.c; return e; };
        if (k.k === 'row') style(rect(markLayer, '', 0, k.r, nCols, 1));
        else if (k.k === 'cell') style(rect(markLayer, '', k.col + k.inset, k.r + k.inset, 1 - 2 * k.inset, 1 - 2 * k.inset));
        else if (k.k === 'marker') style(svg('circle', { cx: k.col + 0.5, cy: k.r + 0.5, r: k.radius }, markLayer));
        else if (k.k === 'stroke') {
          const e = rect(markLayer, '', k.col, k.r, 1, 1, k.w);
          e.style.fill = 'none'; e.style.stroke = k.c;
        }
      }
    };
    box._fit = fit;
    fit();
    // A pane drawn while hidden has no size yet: fit again when it gets one.
    if (window.ResizeObserver) {
      let sized = frame.clientWidth > 0;
      new ResizeObserver(() => { if (!sized && frame.clientWidth > 0) { sized = true; fit(); } }).observe(frame);
    }
  };
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The script's level-of-detail thresholds are Rust's, which the GPUI window reads: the
    /// two drawings of one matrix show grid and names at the same size.
    #[test]
    fn the_scripts_thresholds_are_these() {
        let line = format!("const GRID_ZOOM = {GRID_FROM}, LABEL_ZOOM = {NAMES_FROM};");
        assert!(MATRIX_JS.contains(&line), "MATRIX_JS no longer says {line}");
    }
}
