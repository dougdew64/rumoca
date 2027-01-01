#!/usr/bin/env python3
"""Record the runs that lateness.html draws, and put them in the page.

    python3 -B record_lateness.py          # record every run (about 12 minutes), then fill the page
    python3 -B record_lateness.py --page   # fill the page again from the recordings kept

Needs Linux, the tank controller built (tank-level/build), g++ with FlatBuffers, and
target/release/rumoca. Run it when nothing else is running. Each run is the real controller and
the real Rumoca, with nothing tracing them. What is kept of each, in recordings/lateness/:

    controller.csv      the readings, the answers and late_us, by the controller
    rumoca_trace.csv    the level, and the inflow each pass used, by Rumoca

The runs, all with TANK_PERIOD_MS=100 unless a delay is given:

    lockstep and realtime, quiet and busy     60 s, three of each; the page draws the first of each
    busy                                      two endless loops per processor, begun 0.1 s after the
                                              controller, so that both kinds of run start alike
    less slack                                timer slack of 1 ns, not 50 us, by prctl
    delay-N                                   TANK_DELAY_PASSES=N, in lockstep, as fast as it goes
    long-N                                    the same for 400 s, with a copy of main.cpp whose
                                              setpoint stays at 1 m
    realtime-delay-N                          the same delay with the plant not waiting

Worked out here, not recorded: which reading each pass's inflow answers. The control law is run
again on the recorded levels, and the answer equal to the inflow, in all 32 bits, is looked for.
Every number in the page's sentences is computed here, and a story the runs do not bear out stops
the script.
"""
import csv, ctypes, json, os, re, shutil, signal, struct, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
TANK = HERE + '/tank-level'
RUMOCA = HERE + '/../../../target/release/rumoca'
KEPT = HERE + '/recordings/lateness'
PAGE = HERE + '/lateness.html'
CONTROLLER = TANK + '/build/tank_controller'
PACED = {'TANK_PERIOD_MS': '100'}
PR_SET_TIMERSLACK = 29
LIBC = ctypes.CDLL(None)
LOOPS = 2 * os.cpu_count()
SWEEP = (0, 1, 5, 10, 13, 14)


# ── Recording ───────────────────────────────────────────────────────────────────────────
def record(name, mode='lockstep', env=PACED, loops=0, slack_ns=None, program=CONTROLLER):
    folder = f'{KEPT}/{name}'
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder + '/build')
    for f in os.listdir(TANK):
        if f.endswith(('.toml', '.mo', '.fbs')):
            shutil.copy(f'{TANK}/{f}', folder)
    shutil.copy(TANK + '/build/tank.bfbs', folder + '/build')
    text = open(folder + '/rumoca-scenario.toml').read()
    assert text.count('mode = "lockstep"') == 1
    open(folder + '/rumoca-scenario.toml', 'w').write(text.replace('mode = "lockstep"', f'mode = "{mode}"'))

    def start(command, log, **more):
        return subprocess.Popen(command, cwd=folder, stdin=subprocess.DEVNULL, stdout=open(f'{folder}/{log}', 'w'),
                                stderr=subprocess.STDOUT, **more)
    plant = start([RUMOCA, 'sim', '-c', 'rumoca-scenario.toml'], 'plant.log')
    while ':4244 ' not in subprocess.run(['ss', '-Hlun'], capture_output=True, text=True).stdout:
        assert plant.poll() is None, 'Rumoca did not start'
        time.sleep(0.01)
    time.sleep(0.3)
    # The controller inherits the slack, and keeps it across exec.
    less = (lambda: LIBC.prctl(PR_SET_TIMERSLACK, ctypes.c_ulong(slack_ns), 0, 0, 0)) if slack_ns else None
    ctl, busy = start([program], 'ctl.log', env=dict(os.environ, **env), preexec_fn=less), []
    try:
        if loops:
            time.sleep(0.1)
            busy = [subprocess.Popen(['sh', '-c', 'while :; do :; done']) for _ in range(loops)]
        assert ctl.wait(900) == 0, name
    finally:
        for b in busy:
            b.kill()
            b.wait()
        plant.send_signal(signal.SIGINT)
        plant.wait(20)
    time.sleep(0.3)
    print(name, open(folder + '/ctl.log').read().split('\n')[-3], flush=True)


def record_all():
    for n in SWEEP:
        record(f'delay-{n}', env={'TANK_DELAY_PASSES': str(n)})
    source, copy = TANK + '/controller', KEPT + '/controller-at-1m'
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(source, copy)
    text, was = open(copy + '/main.cpp').read(), '    if (t < 35.0) return 1.0;\n    return 0.7;'
    assert text.count(was) == 1
    open(copy + '/main.cpp', 'w').write(text.replace(was, '    return 1.0;'))
    subprocess.run(['g++', '-std=c++20', '-O2', '-I', TANK + '/build', copy + '/main.cpp', '-o', copy + '/controller', '-lflatbuffers'], check=True)
    for n in (13, 14):
        record(f'long-{n}', env={'TANK_DELAY_PASSES': str(n), 'TANK_DURATION': '400'}, program=copy + '/controller')
        record(f'realtime-delay-{n}', 'realtime', dict(PACED, TANK_DELAY_PASSES=str(n)))
    record('less-slack', slack_ns=1)
    for i in (1, 2, 3):
        for mode in ('lockstep', 'realtime'):
            record(f'{mode}-quiet-{i}', mode)
            record(f'{mode}-busy-{i}', mode, loops=LOOPS)


# ── Reading a run ───────────────────────────────────────────────────────────────────────
f32 = lambda x: struct.unpack('f', struct.pack('f', x))[0]


class Run:
    def __init__(self, name):
        def rows(f):
            return list(csv.DictReader(open(f'{KEPT}/{name}/{f}')))
        ctl, plant = rows('controller.csv'), rows('rumoca_trace.csv')
        self.name = name
        self.t = [round(float(r['model:time']), 1) for r in plant]
        self.h = [float(r['model:h']) for r in plant]
        self.q = [float(r['model:q_in']) for r in plant]
        self.out = [float(r['model:q_out']) for r in plant]
        self.first = int(ctl[0]['step'])                      # the first reading the controller got
        self.late = [int(r['late_us']) for r in ctl[1:]]      # one for each command after a reading
        self.answers = self.law(plant)
        # The law run again gives what the controller wrote, to the six digits it wrote.
        assert all(abs(self.answers[int(a['step'])] - float(b['inflow'])) < 1e-6 for a, b in zip(ctl, ctl[1:])), name

    def law(self, plant):
        """main.cpp's schedule and gains, and pi_controller.hpp's update(), on each reading."""
        integral, before, out = 0.0, 0.0, {}
        for i in range(self.first, len(plant)):
            t, level = f32(float(plant[i]['model:time'])), f32(self.h[i])
            setpoint = 1.0 if self.name.startswith('long') and t >= 5 else 0.5 if t < 5 else 1.0 if t < 35 else 0.7
            error = setpoint - level
            candidate = integral + 0.4 * error * (t - before)
            asked = 2.0 * error + candidate
            if not (asked > 1 and error > 0 or asked < 0 and error < 0):
                integral = candidate
            out[i], before = f32(min(1.0, max(0.0, asked))), t
        return out

    def missed(self):
        """The passes, from the controller's first answer on, whose inflow is not the answer to the
        newest reading but the command before it (the first one, 0, comes before any answer)."""
        found = []
        for i in range(self.first + 1, len(self.q)):
            if self.q[i] != self.answers[i - 1]:
                assert self.q[i] == self.answers.get(i - 2, 0.0), (self.name, i)
                found.append(i)
        return found

    def swing(self, a, b):
        part = [h for t, h in zip(self.t, self.h) if a <= t <= b]
        return max(part) - min(part)


def median(v):
    return sorted(v)[len(v) // 2]


def apart(a, b, begin=0.0, end=99.0):
    """The most two runs' levels differ, and when."""
    return max((abs(x - y), t) for t, x, y in zip(a.t, a.h, b.h) if begin <= t <= end)


# ── The frames ──────────────────────────────────────────────────────────────────────────
def us(v):
    return f'{v / 1000:.1f} ms' if v >= 1000 else f'{v:.0f} µs'


def frames(R):
    q, b, less = R['lockstep-quiet-1'], R['lockstep-busy-1'], R['less-slack']
    rq, rb = R['realtime-quiet-1'], R['realtime-busy-1']
    d = {n: R[f'delay-{n}'] for n in SWEEP}
    line = lambda run, what='h', look='ctl', label='': {'run': run.name, 'what': what, 'look': look, 'label': label}
    level = lambda view, lines, y=(0.4, 1.3), **more: {'title': 'Water level, m', 'view': view, 'y': y, 'lines': lines, **more}
    dots = lambda *lines: {'title': 'How late each wake-up was', 'view': [0, 60], 'log': [1, 200000], 'lines': list(lines), 'rule': [100000, 'one whole pass: 100 ms']}
    F = {}

    # 1 to 3: the wake-ups
    slow = sum(v >= 500 for v in b.late)
    assert min(q.late) > 0 and median(less.late) < .6 * median(q.late) and max(b.late) < 100000 and slow > 30
    print('least late', min(q.late), min(less.late), min(b.late))
    F['wakeups'] = [
        {'name': 'quiet', 'say': f'One dot for each of {len(q.late)} wake-ups, in 60 s, on a quiet machine. None is on time. The least late came {us(min(q.late))} after its deadline, '
                                 f'and the middle one {us(median(q.late))}. The scale is squeezed: each line up is ten times later.',
         'panels': [dots(line(q, 'late', 'ctl', 'quiet'))]},
        {'name': 'less-slack', 'say': f'Orange: another run with one thing changed. The thread\'s slack, the extra time the kernel may take, is 1 ns and not 50 µs. The middle wake-up is now {us(median(less.late))} late, '
                                      f'not {us(median(q.late))}. The rest of the lateness stays: the interrupt and the switch to the thread still take time.',
         'panels': [dots(line(q, 'late', 'faint', 'slack 50 µs'), line(less, 'late', 'plant', 'slack 1 ns'))]},
        {'name': 'busy', 'say': f'Orange: two endless loops now run on every processor. Most wake-ups are no later than before, but {slow} of {len(b.late)} are half a millisecond late or more, and the worst is {us(max(b.late))} late. '
                                f'Even that is far below the top line, which is one whole pass.',
         'panels': [dots(line(q, 'late', 'faint', 'quiet'), line(b, 'late', 'plant', 'busy'))]}]

    # 4: the tank in lockstep
    assert all(R[f'lockstep-{k}-{i}'].h == q.h and R[f'lockstep-{k}-{i}'].q == q.q for k in ('quiet', 'busy') for i in (1, 2, 3)) and d[0].h == q.h
    F['tank'] = [
        {'name': 'quiet', 'say': 'The level in the quiet run. The dashed line is the level we want, which the code calls the setpoint.', 'panels': [level([0, 60], [line(q, label='quiet')], setpoint=True)]},
        {'name': 'busy-on-top', 'say': f'The busy run, in orange, laid over the quiet one. Its orders left up to {us(max(b.late))} after their deadlines.',
         'panels': [level([0, 60], [line(q, look='wide', label='quiet'), line(b, look='plant', label='busy')], setpoint=True)]},
        {'name': 'difference', 'say': 'One level minus the other, with the scale stretched more than a hundred times. It is zero at every one of the 600 passes, to the last bit. Three quiet runs and three busy ones all gave this same curve.',
         'panels': [{'title': 'Busy minus quiet, mm', 'view': [0, 60], 'y': [-3, 3], 'lines': [{'run': b.name, 'less': q.name, 'what': 'h', 'look': 'plant', 'label': 'busy minus quiet'}]}]}]

    # 5: realtime
    assert rq.first == rb.first, 'the two realtime runs did not start alike'
    mq, mb = rq.missed(), rb.missed()
    counts = {k: [len(R[f'realtime-{k}-{i}'].missed()) for i in (1, 2, 3)] for k in ('quiet', 'busy')}
    print('passes with a late order', counts, mq, mb, 'late_us there', [rq.late[i - 1 - rq.first] for i in mq])
    assert mq and len(mq) > len(mb) and rq.t[mq[-1]] < 5, 'the realtime story changed'
    far, when = apart(rq, rb)
    one, at = apart(d[1], d[0], 5)
    i = next(i for i in mq if i not in mb)
    late = rq.late[i - 1 - rq.first]                          # of the order that answers reading i - 1, and missed pass i
    span = [round(rq.t[mq[0]] - .3, 1), round(rq.t[mq[-1]] + .4, 1)]
    top = max(rq.q[mq[0] - 1:mq[-1] + 4]) * 1.25
    assert apart(d[1], d[0], 7, 34.95)[0] < .003
    F['realtime'] = [
        {'name': 'both', 'say': f'Realtime: the plant waits for nobody. Quiet and busy again, laid over each other. Now the two levels do differ, in these two runs by {far * 1000:.1f} mm at most, at t = {when} s. That is too little to see here.',
         'panels': [level([0, 60], [line(rq, look='wide', label='quiet'), line(rb, look='plant', label='busy')], setpoint=True)]},
        {'name': 'a-command-misses', 'say': f'Close up, the inflow that each pass used. In the quiet run the order for the pass to t = {rq.t[i]} s left only {us(late)} after its deadline. That pass did not use it. '
                                            f'The next pass did: {us(late)} late for the controller, a whole pass late for the tank. (Early in the run, a pass begins at about the moment of the deadline, so even a punctual order can miss.)',
         'panels': [{'title': 'Inflow used by each pass, m³/s', 'view': span, 'y': [0, top], 'fine': True,
                     'lines': [line(rb, 'q', 'plant', 'busy'), line(rq, 'q', 'ctl', 'quiet')],
                     'spans': [[round(rq.t[i] - .1, 1), rq.t[i], 'the pass it missed']]}]},
        {'name': 'what-it-cost', 'say': f'The levels\' difference, in millimetres. The quiet run had more late orders than the busy one: {len(mq)}, all in the first {rq.t[mq[-1]]:.1f} s, against {len(mb)}. '
                                        f'(Three runs of each: {", ".join(map(str, counts["quiet"]))} late when quiet, {", ".join(map(str, counts["busy"]))} when busy.) At t = 10 s the difference is {abs(rq.h[99] - rb.h[99]) * 1000:.2f} mm.',
         'panels': [{'title': 'Quiet minus busy, mm', 'view': [0, 10], 'y': [-3, 3], 'lines': [{'run': rq.name, 'less': rb.name, 'what': 'h', 'look': 'ctl', 'label': 'quiet minus busy'}]}]},
        {'name': 'every-command-late', 'say': f'Now make every order miss: each one is sent a whole pass late, on purpose. The level differs most just after the wanted level jumps: {one * 1000:.0f} mm, at t = {at} s. Two seconds after the jump it is off by less than 3 mm.',
         'panels': [level([4.5, 12], [line(d[0], look='wide', label='in time'), line(d[1], look='plant', label='every order one pass late')], y=(0.45, 1.05), setpoint=True)]}]

    # 6: how late is too late
    settle = {n: max(t for t, h in zip(d[n].t, d[n].h) if 5 < t < 35 and abs(h - 1) > .02) for n in SWEEP}
    peak = {n: max(h for t, h in zip(d[n].t, d[n].h) if t < 35) for n in SWEEP}
    long = {n: [R[f'long-{n}'].swing(a, a + 7) for a in (20, 390)] for n in (13, 14)}
    early, late14 = d[14].swing(14, 21), d[14].swing(27, 34)
    print('settle', settle, 'peak', peak, 'long', long, 'realtime', [(n, R[f'realtime-delay-{n}'].swing(27, 34), d[n].swing(27, 34)) for n in (13, 14)])
    assert long[13][1] < 1e-4 and long[14][1] > .9 * long[14][0] and settle[10] < 20 and d[13].swing(27, 34) < .65 * d[13].swing(14, 21)
    assert all(abs(R[f'realtime-delay-{n}'].swing(27, 34) - d[n].swing(27, 34)) < .005 for n in (13, 14))
    look = lambda n, before: [level([4, 35], ([line(d[before], look='faint', label=f'{before / 10:g} s' if before else 'no delay')] if before is not None else []) + [line(d[n], look='ctl', label=f'{n / 10:g} s' if n else 'no delay')], y=(0.4, 1.35), setpoint=True)]
    F['delay'] = [
        {'name': 'none', 'say': f'No added delay. The wanted level jumps to 1 m at t = 5 s, and the level is within 2 cm of it for good after t = {settle[0]:.1f} s.', 'panels': look(0, None)},
        {'name': 'half-a-second', 'say': f'Every order now reaches the pump 0.5 s late. The level starts later, and is within 2 cm for good after t = {settle[5]:.1f} s.', 'panels': look(5, 0)},
        {'name': 'one-second', 'say': f'1 s. The level now overshoots, to {peak[10]:.2f} m, and comes back. It still settles: within 2 cm for good after t = {settle[10]:.1f} s.', 'panels': look(10, 5)},
        {'name': '1300-ms', 'say': f'1.3 s. The level swings, and each swing is a little smaller than the last. A longer run, with the wanted level kept at 1 m, shows that it settles, but it takes more than a minute.', 'panels': look(13, 10)},
        {'name': '1400-ms', 'say': f'1.4 s: a tenth of a second more. The swings stop shrinking. A longer run, with the wanted level kept at 1 m, was still swinging at t = 400 s, {long[14][1] * 100:.0f} cm from top to bottom. This is too late.', 'panels': look(14, 13)}]
    seconds = next(t for t, h in zip(R['long-13'].t, R['long-13'].h) if t > 5 and all(abs(x - 1) <= .02 for u, x in zip(R['long-13'].t, R['long-13'].h) if u >= t))
    print('1.3 s settles to 2 cm at', seconds)
    assert 65 < seconds < 125

    # Why
    r = d[14]
    crest = max((h, t) for t, h in zip(r.t, r.h) if 19 < t < 23)
    k = r.t.index(crest[1])
    arrives = k + 15                                          # the pass that uses the answer to reading k
    assert r.q[arrives] == r.answers[k] == 0.0
    trough = min((h, t) for t, h in zip(r.t, r.h) if 23 < t < 26)
    after = max((h, t) for t, h in zip(r.t, r.h) if 26 < t < 29)
    acts = round(r.t[arrives] - .1, 1)                        # when that pass begins
    here = r.h[arrives - 1]
    print('why', crest, acts, here, trough, after)
    assert abs(here - 1) < .06 and abs(after[0] - crest[0]) < .01
    view = [19, 28]

    def why(name, say, dots_h, dots_q, spans=()):
        return {'name': name, 'say': say, 'panels': [
            level(view, [line(r, look='ctl', label='level')], y=(0.7, 1.3), setpoint=True, dots=dots_h, spans=list(spans)),
            {'title': 'Pump, m³/s', 'view': view, 'y': [-0.05, 1], 'lines': [line(r, 'answers', 'dashed', 'asked for'), line(r, 'q', 'plant', 'what the pump does')], 'dots': dots_q, 'spans': list(spans)}]}
    wait = [crest[1], acts, '1.4 s']
    turn = after[1] - crest[1]
    F['why'] = [
        why('the-top', f'The run with 1.4 s of delay, close up. At t = {crest[1]} s the level is at the top of a swing, {crest[0]:.2f} m. The controller sees it, and asks for the right thing: pump off.', [[crest[1], crest[0], 'the top']], [[crest[1], 0, 'pump off, please']]),
        why('the-order-arrives', f'The pump gets that order 1.4 s later, at t = {acts} s. By then the level is nearly back, at {here:.2f} m: orders sent earlier brought it down. Almost nothing is left to correct, and this is when the pump is off.', [[acts, here, 'almost right']], [[acts, r.q[arrives], 'the pump is off']], [wait]),
        why('the-bottom', f'The pump is off, and then too weak for a while, so the level runs on down, to {trough[0]:.2f} m at t = {trough[1]} s. The late order did not calm the swing. It kept the swing going.', [[trough[1], trough[0], 'the bottom']], []),
        why('and-round-again', f'The same thing happens on the way up, and the level is back at {after[0]:.2f} m. One full swing, down and up again, takes {turn:.1f} s. An order that comes about a quarter of a swing late pushes the swing on instead of stopping it.', [[crest[1], crest[0], ''], [after[1], after[0], 'as high']], [], [[crest[1], after[1], f'one full swing, {turn:.1f} s']])]
    return F


def main():
    if '--page' not in sys.argv:
        record_all()
    names = [n for n in sorted(os.listdir(KEPT)) if os.path.exists(f'{KEPT}/{n}/rumoca_trace.csv')]
    R = {n: Run(n) for n in names}
    F = frames(R)
    used = {}
    for frame in (f for v in F.values() for f in v):
        for l in (l for p in frame['panels'] for l in p['lines']):
            for n in filter(None, (l['run'], l.get('less'))):
                used.setdefault(n, set()).add(l['what'])
    data = {}
    for n, whats in used.items():
        r = R[n]
        data[n] = {'first': r.first}
        for w in whats:
            data[n][w] = ([round(v, 6) for v in r.h] if w == 'h' else [round(v, 4) for v in r.q] if w == 'q' else r.late if w == 'late'
                          else [None] * r.first + [round(r.answers[i], 4) for i in sorted(r.answers)])
    when = time.strftime('%Y-%m-%d', time.localtime(os.path.getmtime(f'{KEPT}/{names[0]}/controller.csv')))
    runs = {k: {'moments': v} for k, v in F.items()}
    page = open(PAGE).read()
    for name, value in (('runs', runs), ('data', {'date': when, 'loops': LOOPS, 'runs': data})):
        m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', page, re.S)
        text = '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(v, separators=(',', ':'), ensure_ascii=False) for k, v in value.items()) + '\n}'
        page = page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):]
    open(PAGE, 'w').write(page)
    for k, v in F.items():
        for f in v:
            print(f'{k}/{f["name"]}: {f["say"]}')


if __name__ == '__main__':
    main()
