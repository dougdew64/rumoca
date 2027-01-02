// A page that follows both programs at once: crossing.html, lockstep_wait.html and realtime_wait.html.
// The page has loaded code_page.js, holds its recorded moments in #runs and both programs' code in #code
// (side_by_side.py), and has said SCENES: each scene's id, name, what it is about, and the event its times count from.
// lost_order.html, late_message.html, sent_twice.html and out_of_turn.html have a third program between the two, the relay: its moments say what the relay does, and its queues have their ports.

const RUNS = JSON.parse(document.getElementById('runs').textContent), CODE = JSON.parse(document.getElementById('code').textContent);
document.getElementById('date').textContent = RUNS[SCENES[0].id].date;
const DOES = { clock: 'Asleep, waiting for a time', message: 'Asleep, waiting for a message', works: 'Running', stopped: 'Stopped: it gets no processor', starting: 'Still starting: it has no socket yet', gone: 'Ended', relay: 'Asleep, waiting for a message from either side' };
const RELAY = 'relay' in RUNS[SCENES[0].id].moments[0], HOUSES = RELAY ? ['ctl', 'relay', 'plant'] : ['ctl', 'plant'];
const WHO = { ctl: 'Controller', plant: 'Plant (Rumoca)', relay: 'Relay (causes the fault)' }, COLOUR = { ctl: 'var(--ctl)', plant: 'var(--plant)', relay: 'var(--soft)' };
// Each queue: whose it is, its port, its name, and who sends to it.
const QUEUES = RELAY ? [['relay', 4244, 'relay', 'ctl'], ['plant', 4245, 'plant', 'ctl'], ['relay', 4243, 'relay', 'plant'], ['ctl', 4242, 'controller', 'plant']] : [['ctl', 4242, 'controller', 'plant'], ['plant', 4244, 'plant', 'ctl']];
const clock = ms => Math.abs(ms) < 1 ? `${Math.round(Math.abs(ms) * 1000)} µs` : Math.abs(ms) < 1000 ? `${Math.abs(ms).toFixed(1)} ms` : `${(Math.abs(ms) / 1000).toFixed(2)} s`;

const HINT = 'Only the code that runs at this moment is open. Click a line, or the name of a folded piece, to go to the next moment it runs.';
const FIGURES = {};
function card(scene) {
  const all = RUNS[scene.id].moments, box = el('div', { id: scene.id });
  const bar = el('div', { className: 'bar' }), back = el('button', { type: 'button', ariaLabel: 'Previous moment' }, '←'), next = el('button', { type: 'button', ariaLabel: 'Next moment' }, '→'), copy = el('button', { type: 'button' }, 'Copy link');
  const slide = el('input', { type: 'range', min: 0, max: all.length - 1, step: 1, value: 0, ariaLabel: 'Moment' }); bar.append(back, next, slide, copy, ...addMoment()); copyLink(copy, () => `${scene.id}/${all[here].name}`);
  const title = el('div', { className: 'now' }), at = el('span', { className: 't' }), said = el('p', { className: 'said' }); title.append(el('b', {}, 'Moment'), at);
  const letters = el('p', { className: 'letters' }), street = el('div', { className: RELAY ? 'street three' : 'street' }), seen = el('div', { className: 'seen' });

  const houses = {}, holds = [];
  for (const who of HOUSES) { const h = el('div', { className: 'program' }), does = el('p'), note = el('p'); h.style.setProperty('--who', COLOUR[who]); h.append(el('h3', {}, WHO[who]), does, note); houses[who] = [h, does, note]; }
  const linux = el('div', { className: 'linux' }); linux.append(el('h3', {}, 'Linux: the queue of each socket'));
  for (const [, port, name] of QUEUES) { const row = el('div', { className: 'box' }), hold = el('div', { className: 'hold' }); row.append(el('span', {}, `port ${port}, ${name}`), hold); linux.append(row); holds.push(hold); }
  street.append(...(RELAY ? [houses.ctl[0], houses.relay[0], houses.plant[0], linux] : [houses.ctl[0], linux, houses.plant[0]]));

  // The code of both programs, side by side.
  const pair = el('div', { className: 'pair' }), told = el('p', { className: 'aside' }, HINT), rows = { ctl: [], plant: [] }, folds = { ctl: [], plant: [] }, boxes = {}, nothing = {};
  for (const who of ['ctl', 'plant']) {
    const side = el('div'), src = boxes[who] = el('div', { className: 'src' }), none = nothing[who] = el('p', { className: 'aside idle' }); side.append(el('h3', {}, who === 'ctl' ? 'The controller, in C++' : 'Rumoca, in Rust'), src); pair.append(side); src.append(none);
    for (const block of CODE.filter(b => b.who === who)) {
      // A block is open while one of its lines is marked; folded, it is its name alone, and a click goes to where it runs.
      const fold = el('section', { className: 'block' }), name = block.file.split('/').pop(), runs = m => m.lit[who].some(p => block.parts.includes(p)), least = Math.min(...block.lines.filter(t => t.trim()).map(t => t.search(/\S/)));
      const top = el('h4', { title: block.file }, `${name === 'lib.rs' ? 'rumoca-transport-udp/src/lib.rs' : name}, lines ${block.first} to ${block.first + block.lines.length - 1}`); top.onclick = () => goWhere(runs, 'This code'); fold.append(top); src.append(fold); folds[who].push([fold, runs]);
      block.lines.forEach((raw, i) => {
        const text = raw.slice(least), d = el('div'), deep = `(40px + ${Math.max(0, text.search(/\S|$/)) + 4}ch)`, n = block.first + i, part = block.parts[i]; d.style.paddingLeft = `calc(12px + ${deep})`; d.style.textIndent = `calc(-1 * ${deep})`;
        d.append(el('s', {}, String(n)), text || ' '); fold.append(d); rows[who].push([d, part]); d.onclick = () => goWhere(m => part && m.lit[who].includes(part), `Line ${n}`);
      });
    }
  }
  function goWhere(ran, what) {
    const [j, again] = nextMoment(all, here, ran); told.textContent = j < 0 ? `${what} is marked at no moment of this picture.` : again ? `${what} does not begin again in this picture; back to where it did.` : HINT; if (j >= 0) go(j);
  }

  let here = 0;
  const go = i => {
    here = Math.min(all.length - 1, Math.max(0, i)); const m = all[here]; slide.value = here; back.disabled = !here; next.disabled = here === all.length - 1;
    at.replaceChildren(`${here + 1} of ${all.length}`, el('span', { className: 'what' }, `${m.name.replaceAll('-', ' ')}; ${m.at === 0 ? scene.event : `${clock(m.at)} ${m.at < 0 ? 'before' : 'after'} ${scene.event}`}`)); said.textContent = m.say;
    letters.replaceChildren(el('b', {}, 'In the film\'s letters: '), m.letters);
    for (const who of HOUSES) {
      houses[who][1].textContent = DOES[m[who]]; houses[who][0].classList.toggle('absent', ['starting', 'gone'].includes(m[who])); houses[who][2].textContent = m.notes?.[who] ?? '';
    }
    for (const [i, [who, port, , from]] of QUEUES.entries()) {
      const hold = holds[i], mine = m.queue.filter(q => q.from === from && (!q.port || q.port === port)); hold.className = m.sockets[who] ? 'hold' : 'hold none'; hold.replaceChildren();
      if (!m.sockets[who]) hold.textContent = 'no socket, so no queue'; else if (!mine.length) hold.textContent = 'empty';
      for (const q of mine) { const b = el('b', {}, q.from === 'ctl' ? 'order' : 'reading'); hold.style.setProperty('--who', COLOUR[q.from]); hold.append(b, ` ${q.value}`); }
    }
    for (const who of ['ctl', 'plant']) {
      for (const [fold, runs] of folds[who]) fold.classList.toggle('folded', !runs(m));
      nothing[who].textContent = m.lit[who].length ? '' : m[who] === 'stopped' ? 'No line runs: the program is stopped.' : m[who] === 'gone' ? 'No line runs: the program has ended.' : 'None of the code below runs now.';
      lightRows(boxes[who], rows[who].map(r => r[0]), i => m.lit[who].includes(rows[who][i][1]));
    }
    seen.replaceChildren(...(m.shown ? m.shown.flatMap(([caption, text]) => [el('span', {}, caption), el('pre', {}, text)]) : m.strace ? [el('span', {}, `What strace wrote about the ${m.strace[0][0] === 'ctl' ? 'controller' : 'plant'}'s call${m.strace.length > 1 ? 's' : ''}:`), el('pre', {}, m.strace.map(s => s[1]).join('\n'))] : m.ss ? [el('span', {}, 'What ss -uanp listed then, for these two ports:'), el('pre', {}, m.ss)] : m.message ? [el('span', {}, m.message.words), el('pre', {}, m.message.bytes)] : [])); picture?.show(here);
  };
  next.onclick = () => go(here + 1); back.onclick = () => go(here - 1); slide.oninput = () => go(+slide.value);
  const picture = scene.picture?.(all, go); // a drawing of the scene's own, which follows the moment
  box.append(el('p', {}, scene.about), bar, title, said, ...(picture ? [picture.box] : []), letters, street, seen, pair, told);
  FIGURES[scene.id] = { box, place: () => `${scene.id}/${all[here].name}`, step: d => go(here + d), open: name => { const i = all.findIndex(m => m.name === name); if (i >= 0) go(i); return i >= 0; }, seen: () => box.hidden ? 0 : inSight(box),
    tells: () => { const m = all[here]; return `${m.say} [Controller: ${DOES[m.ctl]}. ${RELAY ? `Relay, which causes the fault on purpose: ${m.notes.relay || DOES[m.relay]}. ` : ''}Plant: ${DOES[m.plant]}. ${m.queue.length ? m.queue.map(q => `${q.from === 'ctl' ? 'An order' : 'A reading'} of ${q.value} is in the queue or on its way.`).join(' ') : 'The queues are empty.'}${(m.shown ?? []).map(([caption, text]) => ` ${caption}: ${text}`).join('')}${m.ss ? ` ss: ${m.ss}` : ''}${m.strace ? ` strace: ${m.strace.map(s => s[1]).join('; ')}` : ''}]`; }, go, now: () => here };
  return box;
}

const place = document.getElementById('scene'), tabs = document.getElementById('tabs'), buttons = {};
// The code boxes can only scroll to their lines once they are in sight.
const choose = id => { for (const s of SCENES) { document.getElementById(s.id).hidden = s.id !== id; buttons[s.id].ariaPressed = String(s.id === id); } FIGURES[id].go(FIGURES[id].now()); };
for (const s of SCENES) { place.append(card(s)); tabs.append(buttons[s.id] = el('button', { type: 'button' }, s.name)); buttons[s.id].onclick = () => choose(s.id); }
function follow() {
  const to = linkedTo(), [id, name] = to.split(/\/(.*)/s); if (!to) return choose(SCENES[0].id);
  if (!RUNS[id]) { choose(SCENES[0].id); return lostLink(`no picture "${id}"`); }
  choose(id); if (name !== undefined && !FIGURES[id].open(name)) lostLink(`no moment "${name}" in "${id}"`);
}
addEventListener('hashchange', follow); follow(); arrowKeys(() => Object.values(FIGURES)); inATab(FIGURES);
