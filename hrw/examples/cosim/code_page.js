// What every page of named moments does: timelines.html and the blocks it opens. A page draws its
// own picture and writes its own values; links, stepping by key and following the code are here.

const NS = 'http://www.w3.org/2000/svg';
const el = (tag, at = {}, text) => { const e = document.createElement(tag); Object.assign(e, at); if (text !== undefined) e.textContent = text; return e; };
const svgEl = (tag, at, text, parent) => { const e = document.createElementNS(NS, tag); for (const k in at) e.setAttribute(k, at[k]); if (text !== undefined) e.textContent = text; parent.append(e); return e; };

/** The button copies a link to this page at what `place()` names, "scenario/moment". */
function copyLink(button, place) {
  button.onclick = async () => {
    const link = `${location.href.split('#')[0]}#${place()}`; let done = true;
    try { await navigator.clipboard.writeText(link); } catch { const t = el('textarea', { value: link }); document.body.append(t); t.select(); done = document.execCommand('copy'); t.remove(); }
    if (done) { button.textContent = 'Copied'; setTimeout(() => button.textContent = 'Copy link', 1200); } else prompt('Copy this link:', link);
  };
}

/** What the address names after "#", with the notice of an earlier bad link taken away. */
function linkedTo() {
  document.querySelector('.lost')?.remove();
  const to = location.hash.slice(1); try { return decodeURIComponent(to); } catch { return to; }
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
