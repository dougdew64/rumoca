(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  const page = window.hrwGather;
  const vscode = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : null;
  // VS Code hands its API out once per page, so the page's other script (the Parse
  // Summary's links to source, `openSource`) borrows it from here.
  window.hrwVscode = vscode;
  // Where the page is, now that the extension can be told (`hrwReportPosition`).
  if (vscode && window.hrwReportPosition) window.hrwReportPosition();
  if (vscode) {
    // Record this page's own file (the extension marks it in <head>), so VS Code can
    // reopen the tab on it after a reload.
    const marker = document.querySelector('meta[name="hrw-page"]');
    if (marker) vscode.setState({ page: marker.content });
  }
  // A page shown inside another has no extension to talk to: what is added there goes to the
  // outer page's tray, through `page.forward`.
  const forward = page && page.forward;
  if (!page || !(vscode || forward)) return;
  document.body.classList.add('gather');

  const addText = el('button', 'add-text', 'Add to question');
  const tray = el('aside', 'tray');
  const head = el('div', 'head');
  const title = el('span');
  const clear = el('button', null, 'Clear');
  head.append(title, clear);
  const list = el('ol');
  const status = el('div', 'status');
  tray.append(head, list, status);
  document.body.append(addText);
  if (!forward) document.body.append(tray);

  let items = [];
  // True once the set went with a message (or was replaced from another report):
  // the next add starts a new set instead of growing one already asked about.
  let spent = false;
  let pendingText = null;

  function label(item) {
    // An item with no stage path (selected text outside a stage) is named by its page.
    const where = item.path.length ? item.path.join(' > ') : '(whole stage)';
    const base = item.stage_key || (item.stage_name && item.path.length) ?
      `${item.stage_name || '?'}: ${where}` : (item.stage_name || 'this page');
    if (item.kind !== 'text') return base;
    const t = item.text.length > 60 ? item.text.slice(0, 57) + '...' : item.text;
    return `"${t}" in ${base}`;
  }

  function draw(message) {
    tray.style.display = items.length || message ? 'block' : 'none';
    tray.classList.toggle('delivered', spent);
    title.textContent = `Question items (${items.length})`;
    list.replaceChildren(...items.map((item, i) => {
      const li = el('li', null, label(item));
      const x = el('button', null, '×');
      x.title = 'Remove';
      x.addEventListener('click', () => { items.splice(i, 1); save(); });
      li.append(x);
      return li;
    }));
    if (message !== undefined) status.textContent = message;
  }

  function save() {
    spent = false;
    draw(items.length ? 'Saving...' : 'Cleared.');
    vscode.postMessage(Object.assign({ kind: 'items' }, page.meta(), { items }));
  }

  function add(item) {
    if (forward) { forward(item); return; }
    if (spent) { items = []; spent = false; }
    const same = (a) => a.kind === item.kind && a.stage_key === item.stage_key &&
      JSON.stringify(a.path) === JSON.stringify(item.path) && a.text === item.text;
    if (!items.some(same)) items.push(item);
    save();
  }

  // The matrices add a block or row by click rather than by a `+` (`report_matrix`).
  window.hrwAddItem = add;

  clear.addEventListener('click', () => { items = []; save(); });

  page.root.addEventListener('click', (e) => {
    const button = e.target.closest('button.add');
    if (!button) return;
    e.preventDefault(); // inside a <summary>, a click would also open or close it
    e.stopPropagation();
    add(Object.assign({ kind: 'node' }, page.locate(button)));
  });

  addText.addEventListener('mousedown', (e) => e.preventDefault()); // keep the selection
  addText.addEventListener('click', () => {
    if (pendingText) add(pendingText);
    pendingText = null;
    addText.style.display = 'none';
    window.getSelection().removeAllRanges();
  });

  document.addEventListener('mouseup', (e) => {
    if (e.target === addText || tray.contains(e.target)) return;
    setTimeout(() => {
      const sel = window.getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed || !sel.toString().trim()) {
        addText.style.display = 'none';
        pendingText = null;
        return;
      }
      const range = sel.getRangeAt(0);
      let e = range.commonAncestorContainer;
      if (e.nodeType !== 1) e = e.parentElement;
      pendingText = Object.assign({ kind: 'text', text: range.toString() }, page.locate(e));
      const rects = range.getClientRects();
      const last = rects.length ? rects[rects.length - 1] : range.getBoundingClientRect();
      addText.style.left = Math.max(4, Math.min(last.right + 6, window.innerWidth - 140)) + 'px';
      addText.style.top = Math.max(4, Math.min(last.bottom + 4, window.innerHeight - 34)) + 'px';
      addText.style.display = 'block';
    }, 0);
  });
  document.addEventListener('scroll', () => { addText.style.display = 'none'; }, true);

  // The extension answers every save, so a failed write is never silent.
  window.addEventListener('message', (event) => {
    const reply = event.data || {};
    if (reply.kind === 'items-saved') {
      draw(items.length ? 'Your next message in the Claude chat carries these. Type your question there.' : 'Cleared.');
    } else if (reply.kind === 'items-failed') {
      draw('Not saved: ' + reply.error);
    } else if (reply.kind === 'items-delivered') {
      spent = true;
      draw('Delivered with your message. Adding an item starts a new set.');
    } else if (reply.kind === 'items-replaced' && items.length) {
      spent = true;
      draw('Items gathered in another report replaced these; they will not be delivered.');
    }
  });
})();
