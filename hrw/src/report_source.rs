//! **The compilation report's source panel** — the page's counterpart of the window's
//! left-hand source pane (`gpui/src/window/source.rs`), decided by Doug on 2026-12-04:
//! the report takes the window's layout (egui's then), with an embedded source panel so
//! an exported report stands on its own.
//!
//! As in the window, this is the only place the page draws the model's source, and the
//! stage views reach into it rather than carrying copies: the view on screen gives the
//! panel the lines its selection lights and the line numbers that link back into it.
//! The number rather than the statement is the link, because the statement's names are
//! links already: each follows its variable, as a click on a name does in the window.
//!
//! `window.hrwSourcePanel(box, panel, follow)` draws `panel` (`compile_report::
//! source_panel_json`: the file's name, lines and colouring) into `box` and returns the
//! panel's handle: `mark` (*Find variable*'s matches), `setLinks` and `light` (for the
//! stage view on screen), and `onName` (what a click on a name does). `window.hrwPaint`
//! is the painter it uses, shared with the Flatten view's equations.

/// Styles for the panel. The colour classes are `source_tokens::page_css`.
pub const SOURCE_PANEL_CSS: &str = r#"
.source-panel { border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px; overflow: auto;
  position: sticky; top: calc(var(--bars-h, 0px) + 0.5rem); max-height: calc(100vh - var(--bars-h, 0px) - 1rem); }
.source-panel .sp-title { position: sticky; top: 0; z-index: 1; padding: 0.35rem 0.6rem; font-weight: 600;
  background: var(--vscode-editorWidget-background, Canvas); border-bottom: 1px solid var(--vscode-panel-border, #8884); }
.source-panel .sp-src { font: 12.5px/1.5 var(--vscode-editor-font-family, ui-monospace, monospace); white-space: pre; }
.source-panel .sp-line { padding: 0 0.6rem 0 0; }
.source-panel .sp-line .no { display: inline-block; width: 2.6rem; text-align: right; margin-right: 0.6rem; opacity: 0.5; }
.source-panel .sp-line a.no { opacity: 1; }
.source-panel .sp-line.lit { background: #c9644233; }
.source-panel a.sp-name { color: inherit; text-decoration: none; cursor: pointer; }
.source-panel a.sp-name:hover { text-decoration: underline; }
.source-panel .empty { padding: 0.5rem 0.6rem; }
.source-panel mark.fv-found { color: inherit; background: #ffd54f70; border-radius: 2px; }
.source-panel mark.fv-found.via { background: #ffd54f30; }
.source-panel mark.fv-found.current { background: #ffd54fb0; outline: 1px solid #ffd54f; }
"#;

/// The panel's script. See the module doc.
pub const SOURCE_PANEL_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  // Paint text[from, to) into parent: the runs Rust classified coloured
  // (`source_tokens::colour_lines`, as [start16, end16, class]), *Find variable*'s
  // matches (`marks`, as {s, e, cls, title}) wrapped in <mark>, and clickable names
  // (`names`, as {s, e, name}) wrapped in a link.
  function paint(parent, text, spans, from, to, marks, names) {
    marks = marks || [];
    names = names || [];
    const cuts = new Set([from, to]);
    for (const [s, e] of spans) { cuts.add(s); cuts.add(e); }
    for (const m of marks) { cuts.add(m.s); cuts.add(m.e); }
    for (const n of names) { cuts.add(n.s); cuts.add(n.e); }
    const at = Array.from(cuts).filter((p) => p >= from && p <= to).sort((x, y) => x - y);
    let open = null, openMark = null;
    for (let i = 0; i + 1 < at.length; i++) {
      const a = at[i], b = at[i + 1];
      const span = spans.find(([s, e]) => s <= a && b <= e);
      const mark = marks.find((m) => m.s <= a && b <= m.e) || null;
      const name = names.find((n) => n.s <= a && b <= n.e) || null;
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
      let node = span ? el('span', span[2], piece) : document.createTextNode(piece);
      if (name) {
        const link = el('a', 'sp-name');
        link.dataset.name = name.name;
        link.title = `Find ${name.name}`;
        link.append(node);
        node = link;
      }
      into.append(node);
    }
  }
  window.hrwPaint = paint;

  window.hrwSourcePanel = function (box, panel, follow) {
    const api = { mark() { return null; }, setLinks() {}, light() {}, onName: null };
    box.append(el('div', 'sp-title', panel ? panel.file : 'Source'));
    if (!panel) {
      box.append(el('div', 'empty', 'This model has no source file on the page: a library model is compiled by name.'));
      return api;
    }
    // The names a click follows: where name resolution put each followable variable
    // itself (`follow.source`, [line, start16, end16, via]; a `via` match names a
    // component holding the variable, so clicking it would follow the wrong name).
    const namesAt = new Map();
    for (const [name, found] of Object.entries((follow && follow.source) || {})) {
      for (const [line, s, e, via] of found) {
        if (via) continue;
        if (!namesAt.has(line)) namesAt.set(line, []);
        namesAt.get(line).push({ s, e, name });
      }
    }
    const src = el('div', 'sp-src');
    box.append(src);
    let links = new Map();
    const rows = panel.lines.map((text, i) => {
      const line = i + 1;
      const row = el('div', 'sp-line');
      row.dataset.line = String(line);
      const spans = (panel.colours && panel.colours[i]) || [];
      let marks = [];
      row._draw = function (newMarks) {
        if (newMarks !== undefined) marks = newMarks;
        row.textContent = '';
        const link = links.get(line);
        if (link) {
          const no = el('a', 'no fv-link', String(line));
          no.title = link.title;
          no.addEventListener('click', (ev) => { ev.preventDefault(); link.click(); });
          row.append(no);
        } else {
          row.append(el('span', 'no', String(line)));
        }
        paint(row, text, spans, 0, text.length, marks, namesAt.get(line));
      };
      row._draw();
      src.append(row);
      return row;
    });
    src.addEventListener('click', (ev) => {
      const name = ev.target.closest('a.sp-name');
      if (name && api.onName) { ev.preventDefault(); api.onName(name.dataset.name); }
    });
    // Bring a row into view inside the panel, without moving the page.
    function show(row) {
      if (!row) return;
      const title = box.querySelector('.sp-title');
      const offset = row.getBoundingClientRect().top - box.getBoundingClientRect().top;
      box.scrollTop += offset - (title ? title.offsetHeight : 0) - 24;
    }
    // *Find variable*: mark every match, the current one strongest, and bring the
    // current one into view.
    let marked = new Set();
    api.mark = function (name, found, current) {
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
      for (const [line, m] of byLine) {
        if (!rows[line - 1]) continue;
        rows[line - 1]._draw(m);
        marked.add(line);
      }
      if (current !== null && current !== undefined && found && found[current]) {
        const row = rows[found[current][0] - 1];
        show(row);
        return row || null;
      }
      return null;
    };
    // The stage view on screen: which line numbers link into it ({title, click} by
    // line), or none. Replacing the links clears what the last view lit.
    api.setLinks = function (next) {
      const touched = new Set([...links.keys(), ...((next && next.keys()) || [])]);
      links = next || new Map();
      for (const line of touched) if (rows[line - 1]) rows[line - 1]._draw();
      api.light([]);
    };
    // Light the lines the stage view's selection relates to, and show the first.
    api.light = function (lines) {
      for (const r of src.querySelectorAll('.sp-line.lit')) r.classList.remove('lit');
      const lit = lines.map((n) => rows[n - 1]).filter(Boolean);
      for (const r of lit) r.classList.add('lit');
      show(lit[0]);
    };
    return api;
  };
})();
"#;
