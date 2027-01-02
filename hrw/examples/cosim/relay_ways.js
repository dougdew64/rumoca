// The way of each message between the controller, the relay and the plant, drawn between three lines. The pages with the
// relay use it (lost_order.html, late_message.html, sent_twice.html, out_of_turn.html), and load it after code_page.js.

/** The moments stand at equal distances, so the picture is not to scale. RUNS[id].paths holds the messages. */
function ways(id) {
  return (all, go) => {
    const W = 1130, LEFT = 104, RIGHT = 40, H = 196, LINE = { ctl: 34, relay: 92, plant: 150 }, box = el('div', { className: 'fig' });
    const svg = document.createElementNS(NS, 'svg'); svg.setAttribute('viewBox', `0 0 ${W} ${H}`); svg.setAttribute('role', 'img'); svg.setAttribute('aria-label', 'The way of each message between the controller, the relay and the plant');
    const step = (W - LEFT - RIGHT) / (all.length - 1), X = i => LEFT + i * step;
    const x = t => { const i = all.findIndex(m => m.at >= t); if (i < 0) return X(all.length - 1); if (!i) return X(0); const a = all[i - 1].at, b = all[i].at; return X(i - 1 + (b > a ? (t - a) / (b - a) : 1)); };
    for (const [who, name] of [['ctl', 'controller'], ['relay', 'relay'], ['plant', 'plant']]) { svgEl('path', { d: `M${LEFT} ${LINE[who]}H${W - RIGHT}`, stroke: 'var(--dash)', 'stroke-width': 1.5 }, undefined, svg); svgEl('text', { x: LEFT - 12, y: LINE[who] + 5, 'text-anchor': 'end' }, name, svg); }
    const first = all[0].at, last = all.at(-1).at, labels = [], hidden = new Set();
    // Where many ordinary messages fall between two moments, lines would hide everything: their number is written instead.
    for (let i = 1; i < all.length; i++) {
      const inside = RUNS[id].paths.filter(p => p.at > all[i - 1].at && p.at < all[i].at && ['passed', undefined].includes(p.done) && p.left !== null);
      if (inside.length > 14) { inside.slice(2, -2).forEach(p => hidden.add(p)); labels.push([X(i - .5), (LINE.ctl + LINE.relay) / 2 + 5, `… ${inside.length - 4} more …`, 'middle']); }
    }
    for (const p of RUNS[id].paths.filter(p => !hidden.has(p))) {
      const done = p.done ?? (p.left === null ? 'lost' : 'passed'), order = p.from === 'ctl', what = `${order ? 'order' : 'reading'} ${p.n}`, sent = { lost: `${what} is lost`, delayed: `${what} is held back`, swapped: `${what} is held back`, held: `${what} is held back` }[done];
      const colour = order ? 'var(--ctl)' : 'var(--plant)', to = order ? 'plant' : 'ctl', g = svgEl('g', {}, undefined, svg); svgEl('title', {}, `${what}: ${p.value}${done === 'passed' ? '' : `, ${{ lost: 'lost by the relay', copy: 'the copy that the relay sent' }[done] ?? 'held back by the relay'}`}`, g);
      // A message drawn as vertical would look like part of the frame, so each leg is a little wide.
      const leg = (a, b, y0, y1, dash) => { if (a < first || a > last) return; const x0 = x(a), x1 = Math.max(x(Math.min(b, last)), x0 + 10); svgEl('path', { d: `M${x0} ${y0}L${x1} ${y1}`, stroke: colour, 'stroke-width': 2.5, ...(dash && { 'stroke-dasharray': '5 4' }) }, undefined, g); svgEl('circle', { cx: x1, cy: y1, r: 4, fill: colour }, undefined, g); return x1; };
      const end = done === 'copy' ? undefined : leg(p.at, p.relay, LINE[p.from], LINE.relay);
      if (sent && end !== undefined) {
        if (done === 'lost') svgEl('path', { d: `M${end - 9} ${LINE.relay - 9}l18 18m0 -18l-18 18`, stroke: 'var(--warn)', 'stroke-width': 3.5 }, undefined, g);
        else svgEl('path', { d: `M${end} ${LINE.relay}H${p.left === null ? W - RIGHT : Math.max(end + 6, x(Math.min(p.left, last)))}`, stroke: 'var(--warn)', 'stroke-width': 5, opacity: .75 }, undefined, g);
        labels.push([end + 15, LINE.relay + (order ? -9 : 20), sent, 'start']);
      }
      if (p.left !== null && p.read !== null) leg(Math.max(p.left, p.relay), p.read, LINE.relay, LINE[to], done === 'copy');
      else if (p.left !== null && done !== 'passed') leg(p.left, p.left, LINE.relay, LINE[to], true); // it left, and nobody took it
    }
    for (const [lx, ly, text, anchor] of labels) svgEl('text', { x: lx, y: ly, class: 'name', 'text-anchor': anchor, style: 'paint-order:stroke;stroke:var(--card);stroke-width:5px' }, text, svg);
    const mark = svgEl('path', { stroke: 'var(--ink)', 'stroke-width': 1.5 }, undefined, svg); svgEl('text', { x: W - RIGHT, y: H - 8, 'text-anchor': 'end', class: 'soft' }, 'The moments, at equal distances: not to scale', svg);
    all.forEach((m, i) => { const r = svgEl('rect', { x: X(i) - step / 2, y: 0, width: step, height: 172, fill: 'transparent', style: 'cursor:pointer' }, undefined, svg); r.onclick = () => go(i); });
    box.append(svg); return { box, show(i) { mark.setAttribute('d', `M${X(i)} 14V168`); } };
  };
}
