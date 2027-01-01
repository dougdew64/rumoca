// What every page of named moments does: timelines.html and the blocks it opens. A page draws its
// own picture and writes its own values; links, stepping by key and following the code are here.

const NS = 'http://www.w3.org/2000/svg';
const el = (tag, at = {}, text) => { const e = document.createElement(tag); Object.assign(e, at); if (text !== undefined) e.textContent = text; return e; };
const svgEl = (tag, at, text, parent) => { const e = document.createElementNS(NS, tag); for (const k in at) e.setAttribute(k, at[k]); if (text !== undefined) e.textContent = text; parent.append(e); return e; };

/** The button copies a link to this page at what `place()` names, "scenario/moment". */
function copyLink(button, place) {
  button.onclick = async () => {
    const link = `${head('hrw-url') ?? location.href.split('#')[0]}#${place()}`; let done = true;
    try { await navigator.clipboard.writeText(link); } catch { const t = el('textarea', { value: link }); document.body.append(t); t.select(); done = document.execCommand('copy'); t.remove(); }
    if (done) { button.textContent = 'Copied'; setTimeout(() => button.textContent = 'Copy link', 1200); } else prompt('Copy this link:', link);
  };
}

/** What the page that opened this tab wrote in its head, such as this page's file; undefined in a browser. */
const head = name => document.querySelector(`meta[name="${name}"]`)?.content;

// In a VS Code tab there is no address to carry a place, so the extension says it here.
let asked = head('hrw-place');

/** What the address names after "#", with the notice of an earlier bad link taken away. */
function linkedTo() {
  document.querySelector('.lost')?.remove();
  const to = asked ?? location.hash.slice(1); try { return decodeURIComponent(to); } catch { return to; }
}

/** A link that names nothing here says so, and opens nothing else. */
function lostLink(why) {
  document.querySelector('main').prepend(el('p', { className: 'lost', role: 'alert' }, `This link leads nowhere: there is ${why}. It may be from an earlier recording.`)); scrollTo(0, 0);
}

/** The arrow keys step through the picture that is most in sight. */
function arrowKeys(figures) {
  addEventListener('keydown', e => {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key], f = figures().reduce((a, b) => b.seen() > a.seen() ? b : a);
    if (!d || !f.seen() || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    e.preventDefault(); f.step(d);
  });
}

/** How much of an element is in sight, in pixels. */
function inSight(e) { const r = e.getBoundingClientRect(); return Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); }

/** Light the rows of code for which `on(row number)`, and scroll their box to them. */
function lightRows(box, rows, on) {
  let top = null; rows.forEach((d, i) => { const lit = on(i); d.classList.toggle('on', lit); if (lit) top ??= d; });
  if (top && box.offsetParent) { const a = top.offsetTop, z = rows.findLast(d => d.classList.contains('on')).offsetTop + 20; if (a < box.scrollTop || z > box.scrollTop + box.clientHeight) box.scrollTop = Math.max(0, a - 40); }
}

/** The next moment, after `here`, at which `ran` begins to hold: [its index, whether that was only by going back to the start]. */
function nextMoment(moments, here, ran) {
  const begins = (m, j) => ran(m) && !(j && ran(moments[j - 1]));
  const i = moments.findIndex((m, j) => j > here && begins(m, j));
  return i >= 0 ? [i, false] : [moments.findIndex(begins), true];
}

// ---- In a VS Code tab ----
//
// The extension (vscode-extension/src/page_tab.ts) writes this page's file in its head, and adds
// the tray a report has (src/gather.js), so that text, or a whole moment, can go with a question in
// the chat. In a browser none of this does anything.

/** Is this page shown inside another? In VS Code every tab is a frame, so there the head says it. */
const within = head('hrw-page') ? head('hrw-within') !== undefined : parent !== window;

/** What a frame needs to show the page `file` inside this one: in VS Code, its text, which the extension put here. */
function framed(file) {
  const blocks = document.getElementById('hrw-blocks');
  return blocks ? { srcdoc: JSON.parse(blocks.textContent)[file] } : { src: file };
}

/** The button that adds the moment on show to the question; nothing in a browser. */
const addMoment = () => head('hrw-page') ? [el('button', { type: 'button', className: 'add', title: 'Add this moment, with what the page says there, to your question' }, ' Add to question')] : [];

/**
 * Tell the tray and the extension about this page's pictures, by name. Each has `box`, its part of
 * the page; `place()`, "scenario/moment"; `tells()`, what the page says there; and `seen()`. A part
 * that follows a picture without being inside it names it in `data-at`.
 */
function inATab(figures) {
  if (!head('hrw-page')) return;
  const file = head('hrw-page').split(/[\\/]/).pop(), all = () => Object.values(figures);
  const owner = e => all().find(f => f.box.contains(e)) ?? figures[e.closest('[data-at]')?.dataset.at];
  window.hrwGather = {
    root: document.body,
    meta: () => ({ model: null, source: null, report_id: null, page: file }),
    locate(e) {
      const f = owner(e), at = { stage_key: null, stage_name: file, path: f ? f.place().split('/') : [] };
      return e.matches('button.add') ? { ...at, kind: 'moment', text: f.tells() } : at;
    },
    forward: within ? item => parent.postMessage({ hrwItem: item }, '*') : undefined,
  };
  // A link to another file: another page in a tab of its own, a source file in an editor.
  addEventListener('click', e => {
    const to = e.target.closest?.('a[href]')?.getAttribute('href');
    if (!to || to.startsWith('#') || /^[a-z]+:/i.test(to)) return;
    e.preventDefault(); e.stopPropagation(); open(to);
  }, true);
  const open = to => within ? parent.postMessage({ hrwOpen: to }, '*') : window.hrwVscode?.postMessage({ kind: 'open-link', to });
  if (within) { document.documentElement.style.colorScheme = getComputedStyle(parent.document.documentElement).colorScheme; return; }
  addEventListener('message', e => {
    if (e.data?.kind === 'go') { asked = e.data.place; dispatchEvent(new Event('hashchange')); return; }
    if (![...document.querySelectorAll('iframe')].some(f => f.contentWindow === e.source)) return;
    if (e.data.hrwItem) window.hrwAddItem?.(e.data.hrwItem); else if (e.data.hrwOpen) open(e.data.hrwOpen);
  });
  // Where the reader is: for the chat, and to come back to when VS Code reloads the tab.
  let told; setInterval(() => {
    const f = all().reduce((a, b) => b.seen() > a.seen() ? b : a), place = f.seen() ? f.place() : null;
    if (!window.hrwVscode || place === told) return;
    told = place; window.hrwVscode.postMessage({ kind: 'position', where: place }); window.hrwVscode.setState({ page: head('hrw-page'), place });
  }, 1000);
}
