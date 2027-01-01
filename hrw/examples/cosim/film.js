// How a film plays: it holds at each new sentence long enough to read it, and can be paused, stepped,
// dragged and linked to. The page has loaded code_page.js, and has said ACTS (the film's moments),
// LENGTH, $, and draw(moment, u), which draws the picture.

let at = 0, on = false, hold = 0, last = 0, here = -1;
const actAt = s => ACTS.findLastIndex(a => a.from <= s + 1e-6), reading = a => 1000 * Math.min(14, Math.max(2.5, a.say.split(/\s+/).length / 3.3));
function show(s) {
  at = Math.max(0, Math.min(LENGTH, s)); const i = actAt(at), a = ACTS[i];
  if (i !== here) { here = i; $('say').textContent = a.say; }
  $('at').value = at; $('at').setAttribute('aria-valuetext', a.say); draw(a, Math.min(1, (at - a.from) / a.moves));
}
const atStart = () => Math.abs(at - ACTS[here].from) < 1e-6;
function play() { if (at >= LENGTH) show(0); on = true; last = performance.now(); hold = atStart() ? last + reading(ACTS[here]) : 0; $('go').textContent = 'Pause'; requestAnimationFrame(step); }
function stop() { on = false; $('go').textContent = at >= LENGTH ? 'Play again' : 'Play'; }
let frame = 0;
function step(now) {
  if (!on || now === frame) return; frame = now;
  const dt = Math.min(.1, Math.max(0, now - last) / 1000); last = now;
  if (now >= hold) { const next = at + dt, a = ACTS[here + 1]; if (a && next >= a.from) { show(a.from); hold = now + reading(a); } else { show(next); if (at >= LENGTH) return stop(); } }
  requestAnimationFrame(step);
}
/** To another sentence; the film plays on from there if it was playing. */
function go(i) { show(ACTS[Math.max(0, Math.min(ACTS.length - 1, i))].from); if (on) { last = performance.now(); hold = last + reading(ACTS[here]); } else stop(); }
/** Back to where this sentence began, or to the one before when that was just now. */
function back() { const begun = at - ACTS[here].from; go(begun > .8 || at >= LENGTH ? here : here - 1); }
$('go').onclick = () => on ? stop() : play(); $('back').onclick = back; $('at').max = LENGTH; $('at').oninput = () => { stop(); show(+$('at').value); stop(); };
addEventListener('keydown', e => { if (e.key === ' ' && !e.target.closest('button')) { e.preventDefault(); $('go').click(); } });
document.addEventListener('visibilitychange', () => { if (document.hidden) { if (on) stop(); } else begin(); });

// The sentence's box keeps the height of the longest one, so that nothing moves as the film plays.
const fit = () => { const p = $('say'), was = p.textContent; p.style.minHeight = '0'; let most = 0; for (const a of ACTS) { p.textContent = a.say; most = Math.max(most, p.offsetHeight); } p.textContent = was; p.style.minHeight = `${most}px`; };
new ResizeObserver(() => { const w = $('film').offsetWidth; if (w !== fit.w) { fit.w = w; fit(); } }).observe($('film'));

const FIGURES = { film: { box: $('film'), place: () => `film/${ACTS[here].name}`, tells: () => `${ACTS[here].say} [A moment of the film]`, step: d => d < 0 ? back() : go(here + 1), seen: () => Math.max(1, inSight($('film'))) } };
let begun = false;
function begin() { if (begun || document.hidden) return; begun = true; if (!matchMedia('(prefers-reduced-motion: reduce)').matches) setTimeout(() => { if (at === 0 && !on) play(); }, 1200); }
function follow() { const [, name] = linkedTo().split('/'), i = name ? ACTS.findIndex(a => a.name === name) : 0; if (i < 0) lostLink(`no moment "${name}" in the film`); if (on) stop(); show(ACTS[Math.max(0, i)].from); stop(); }

addEventListener('hashchange', follow); follow(); begin(); arrowKeys(() => Object.values(FIGURES)); inATab(FIGURES);
