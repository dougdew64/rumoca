#!/usr/bin/env python3
"""Record how each program waits, in lockstep and in realtime, and put it in lockstep_wait.html and
realtime_wait.html with the code of both programs.

    python3 -B record_waits.py                  # record both runs again, and copy the code
    python3 -B record_waits.py lockstep         # only one of them (or: realtime)
    python3 -B record_waits.py [which] --code   # only copy the code again

Each page is one run of the real controller and the real Rumoca, an order every 100 ms, both under strace
(record_timelines.py runs them). In lockstep the controller is stopped once with SIGSTOP and goes on; later
the plant is stopped for longer than the controller's patience. In realtime nobody is stopped.

Every time and value the page gives is from that run. strace slows each call a little, so the plant's drift is
faster here than it is without it. Where the sentences say why, they say what the code does.
"""
import re, signal, sys, time

import record_timelines as rt
import side_by_side as sbs
from side_by_side import CTL, LOOP, UDP

rt.CALLS = 'trace=socket,bind,connect,recvfrom,sendto,clock_nanosleep,exit_group'
FRAME = LOOP + ' fn run_one_frame('

# ── The code: what sbs.code() says each entry is ────────────────────────────────────────
RECEIVE = ('ctl', CTL + 'main.cpp', 'const auto received =', 'stop_requested);',
           {'main-receive': ['const auto received =', 'socket.receive(', 'stop_requested);']})
HOLD = ('ctl', CTL + 'main.cpp', '// Paced: hold the command', 'socket.send(',
        {'wait': ['timer->wait()'], 'main-send': ['socket.send(']})
STEP = ('plant', FRAME, 'self.apply_model_inputs(state, session, engine, input_runtime)?;', 'self.emit_payloads(',
        {'step': ['self.apply_model_inputs(', 'advance_session_to('], 'loop-send': ['self.emit_payloads(']})
CODE = {
    'lockstep': [
        RECEIVE,
        ('ctl', CTL + 'main.cpp', 'std::cerr << "No sensor packet for "', 'return 1;',
         {'gives-up': ['std::cerr', '<< previous_step', 'return 1;']}),
        HOLD,
        ('ctl', CTL + 'udp_socket.hpp', 'timeval tv{};', 'SO_RCVTIMEO, &tv',
         {'limit': ['timeval tv{};', 'tv.tv_sec', 'tv.tv_usec', 'SO_RCVTIMEO']}),
        ('ctl', CTL + 'udp_socket.hpp', 'ssize_t n = 0;', 'return std::nullopt;',
         {'recv': ['::recv('], 'nothing': ['errno == EAGAIN', 'return std::nullopt;']}),
        ('plant', LOOP, 'SimPacingMode::Lockstep => {', 'return self.idle_without_packet',
         {'loop-wait': ['self.wait_for_command('], 'idle': ['if !viewer_packet', 'self.idle_without_packet']}),
        STEP,
        ('plant', LOOP, 'let Some(n) = udp.recv_blocking(', '};',
         {'loop-wait': ['udp.recv_blocking('], 'nothing': ['return Ok(false);']}),
        ('plant', LOOP + ' fn handle_signals(', 'if self.quit.load(', 'return Ok(FrameControl::Break);',
         {'quit': ['if self.quit.load(']}),
        ('plant', UDP, 'pub fn bind(', 'set_read_timeout(', {'limit': ['set_read_timeout(']}),
        ('plant', UDP, 'pub fn recv_blocking(', 'self.socket.recv_from(', {'recv': ['self.socket.recv_from(']}),
        ('plant', UDP, 'pub fn send(', 'self.socket.send_to(', {'send': ['self.socket.send_to(']}),
    ],
    'realtime': [
        RECEIVE,
        HOLD,
        ('ctl', CTL + 'periodic_timer.hpp', 'std::int64_t wait() {', 'return (to_ns(now)',
         {'next': ['advance(deadline_, period_);'], 'sleep': ['clock_nanosleep(CLOCK_MONOTONIC'],
          'late': ['clock_gettime(', 'return (to_ns(now)']}),
        ('ctl', CTL + 'periodic_timer.hpp', 'static void advance(', 't.tv_nsec =',
         {'next': ['to_ns(t) + by.count()']}),
        ('plant', FRAME, 'let frame_start = Instant::now();', 'let first_packet_timeout',
         {'begins': ['let frame_start']}),
        ('plant', FRAME, 'SimPacingMode::AsFastAsPossible | SimPacingMode::Realtime => {', '}',
         {'loop-look': ['self.drain_udp(']}),
        STEP,
        ('plant', FRAME, 'if matches!(self.mode, SimPacingMode::Realtime) && self.realtime', 'thread::sleep(',
         {'left': ['frame_start.elapsed()', 'let target', 'if elapsed < target'], 'sleep': ['thread::sleep(']}),
        ('plant', UDP, 'pub fn drain<', 'set_nonblocking(false)',
         {'look': ['set_nonblocking(true)', 'self.socket.recv_from('], 'take': ['handle(']}),
        ('plant', UDP, 'pub fn send(', 'self.socket.send_to(', {'send': ['self.socket.send_to(']}),
    ]}


# ── Reading a run ───────────────────────────────────────────────────────────────────────
micro = lambda s: f'{s * 1e6:.0f} µs' if s < .9995e-3 else f'{s * 1e3:.2f} ms'
milli = lambda s: f'{s * 1e3:.1f} ms'


def printed(call):
    """A line as strace prints it: the message's bytes left out, the address in letters."""
    text = re.sub(r'"((?:\\x[0-9a-f]{2})+)"', lambda m: '"…"' if len(m[1]) > 4 * 15 else
                  '"' + bytes.fromhex(m[1].replace('\\x', '')).decode() + '"', call)
    return re.sub(r'\s+= ', ' = ', text)


class Told:
    """One run, and what is true at a time in it."""

    def __init__(self, run):
        calls = sbs.read(run)
        self.run, self.ctl, self.plant = run, calls['ctl'], calls['plant']
        self.calls = calls
        self.opened = next(c[2] for c in self.ctl if c[0] == 'bind')
        self.ended = next(c[1] for c in self.ctl if c[0] == 'exit_group')
        self.pauses = []  # [who, from, to] of each stop
        for t, who, label in run.events:
            self.pauses.append([who, t, None]) if label == 'stopped' else self.pauses[-1].__setitem__(2, t)
        self.orders = self.messages('ctl', 'plant')
        self.readings = self.messages('plant', 'ctl')

    def sends(self, who):
        return [c for c in self.calls[who] if c[0] == 'sendto']

    def receives(self, who):
        return [c for c in self.calls[who] if c[0] == 'recvfrom']

    def took(self, who):
        return [c for c in self.receives(who) if c[3][0].isdigit()]

    def sleeps(self, who):
        return [c for c in self.calls[who] if c[0] == 'clock_nanosleep']

    def messages(self, who, other):
        kept = [c for c in self.sends(who) if who == 'ctl' or self.opened < c[1] < self.ended]
        out = []
        for s, r in zip(kept, self.took(other)):
            # strace rounds how long a call took: a receive may seem to end a few µs before the send.
            assert rt.payload(s[4]) == rt.payload(r[4]) and s[1] < r[2] + 5e-5, (s, r)
            value = f'{rt.inflow(s[4]):.3f} m³/s' if who == 'ctl' else f'{rt.reading(s[4])[2]:.4f} m'
            out.append({'from': who, 'at': s[1], 'read': r[2], 'value': value, 'send': s, 'take': r})
        return out

    def tank(self, t):
        sent = [c for c in self.sends('plant') if c[1] <= t]
        return rt.reading(sent[-1][4])[1] if sent else 0.0

    def state(self, who, t):
        if who == 'ctl' and not self.opened <= t < self.ended:
            return 'starting' if t < self.opened else 'gone'
        if any(w == who and a <= t < b for w, a, b in self.pauses):
            return 'stopped'
        inside = next((c for c in self.calls[who] if c[1] <= t < c[2]), None)
        if inside and inside[0] == 'recvfrom' and not (who == 'plant' and self.run.mode == 'realtime'):
            return 'message'
        return 'clock' if inside and inside[0] == 'clock_nanosleep' else 'works'

    def scene(self, zero, rows):
        """Each row: name, time, the code each program is at, what happens, the letters, the calls to show."""
        out = []
        for name, t, parts_ctl, parts_plant, say, letters, *shown in sorted(rows, key=lambda r: r[1]):
            out.append({
                'name': name, 'at': round((t - zero) * 1e3, 3), 'say': say, 'letters': letters,
                'ctl': self.state('ctl', t), 'plant': self.state('plant', t),
                'lit': {'ctl': parts_ctl, 'plant': parts_plant},
                'sockets': {'ctl': self.opened <= t < self.ended, 'plant': True},
                'queue': [{'from': m['from'], 'value': m['value']} for m in self.orders + self.readings
                          if m['read'] and m['at'] <= t < m['read']],
                'notes': {'plant': f'The tank\'s time, in its newest reading: {self.tank(t):.1f}\u00a0s'},
                **({'strace': [[who, printed(c[4]) if isinstance(c, list) else c] for who, c in shown]} if shown else {})})
        return {'moments': out}


after = lambda found, t: next(c for c in found if c[1] >= t)
ended = lambda found, t: next(c for c in found if c[2] >= t)
ASKS = ['main-receive', 'recv']
DOOR = ['loop-wait', 'recv']


# ── Lockstep ────────────────────────────────────────────────────────────────────────────
def lockstep():
    run = rt.Run('lockstep-wait', env=dict(rt.P100, TANK_DURATION='60'))
    run.after_send(6, 0.03)
    run.signal('ctl', signal.SIGSTOP, 'stopped')
    time.sleep(0.36)
    run.signal('ctl', signal.SIGCONT, 'goes on')
    run.after_send(run.trace('ctl').count('sendto(') + 6, 0.03)
    run.signal('plant', signal.SIGSTOP, 'stopped')
    run.ctl.wait(10)
    time.sleep(0.2)
    run.signal('plant', signal.SIGCONT, 'goes on')
    time.sleep(0.55)
    r = Told(run.end())
    (_, stop, on), (_, stop2, on2) = r.pauses
    empty = lambda c: 'EAGAIN' in c[3]
    out = {}

    # 1. An ordinary cycle, before anybody is stopped.
    order = r.orders[3]
    sent, taken = order['send'], order['take']
    reading = after(r.sends('plant'), taken[2])
    asked, heard = ended(r.receives('ctl'), reading[1]), ended(r.took('ctl'), reading[1])
    again = after(r.receives('plant'), reading[1])
    rest = after(r.sleeps('ctl'), heard[2])
    held = [c for c in r.sleeps('ctl') if c[2] <= sent[1]][-1]
    assert taken[1] < held[2] and not empty(taken) and again[1] < rest[2] and asked == heard
    before = r.tank(taken[1])
    out['turns'] = r.scene(sent[1], [
        ('plant-asks', taken[1] + 1e-6, ['wait'] if r.state('ctl', taken[1] + 1e-6) == 'clock' else [], DOOR,
         f'Rumoca has sent a reading, and now it asks Linux for the next message. The queue is empty. So Linux doesn\'t return from the call: it puts Rumoca to sleep.',
         'The plant goes to its door. The letterbox is empty, so it lies down there.', ('plant', 'recvfrom(   … and nothing more, until the call returns')),
        ('both-asleep', (max(taken[1], held[1]) + held[2]) / 2, ['wait'], DOOR,
         f'Both programs are asleep. The controller has an order ready, and holds it until its deadline. Nothing of Rumoca\'s loop runs, so nothing can move the tank: its time stands still at {before:.1f} s.',
         'The controller sleeps by its alarm clock, the plant by its door.'),
        ('order-leaves', sent[1], ['main-send'], DOOR,
         'The deadline has come, and the controller sends its order. That one message ends the plant\'s wait. Rumoca has no timer here.',
         'The controller posts its letter. The plant\'s bell will ring because of it, and for no other reason.'),
        ('plant-wakes', taken[2], ASKS if r.state('ctl', taken[2]) == 'message' else ['main-send'], DOOR,
         f'The plant\'s call returns, {micro(taken[2] - sent[1])} after the controller\'s call began. Rumoca slept for {milli(taken[2] - taken[1])} inside this one call: strace writes the length of each call at the end of its line.',
         'The bell wakes the plant, and it takes out the letter.', ('plant', taken)),
        ('tank-moves', (taken[2] + reading[1]) / 2, ASKS if r.state('ctl', (taken[2] + reading[1]) / 2) == 'message' else [], ['step'],
         'Only now does Rumoca move the tank, by one pass of 0.1 s. One order, one pass. Meanwhile the controller waits the same way: it has asked Linux for a reading, and sleeps.' if asked[1] < taken[2] else
         'Only now does Rumoca move the tank, by one pass of 0.1 s. One order, one pass.',
         'The plant works at its desk. The controller sleeps by its own door.'),
        ('controller-wakes', heard[2], ASKS, ['loop-send', 'send'] if r.state('plant', heard[2]) == 'works' else DOOR,
         f'The reading ends the controller\'s wait, and the two have changed places. This wait lasted {micro(heard[2] - heard[1])}, about as long as the plant needed.',
         'The bell wakes the controller.', ('ctl', heard)),
        ('plant-asks-again', max(again[1], rest[1]) + 1e-6, ['wait'], DOOR,
         f'Rumoca is asleep in its next receive already. The tank\'s time is now {r.tank(again[1]):.1f} s, and will stay so until another order comes.',
         'The plant is by its door again.'),
    ])

    # 2. The controller is stopped, and no order comes.
    nothing = [c for c in r.receives('plant') if empty(c) and stop < c[2] < on]
    first, last = nothing[0], nothing[-1]
    second = after(r.receives('plant'), first[2])
    late = after(r.sends('ctl'), on)
    late_sleep = [c for c in r.sleeps('ctl') if c[2] <= late[1]][-1]
    woken = ended(r.took('plant'), late[1])
    moved = after(r.sends('plant'), woken[2])
    still = r.tank(stop)
    assert len(nothing) >= 3 and r.tank(moved[1] - 1e-6) == still and first[1] < stop
    out['no-order'] = r.scene(stop, [
        ('controller-stopped', stop, [], DOOR,
         'The controller is stopped, as pkill -STOP does it, and Linux gives it no processor. Rumoca is asleep in its receive. Nothing tells it that no order will come.',
         'The controller can\'t be woken now, not even by its alarm clock. The plant sleeps by its door, and knows nothing of this.'),
        ('limit-passes', first[2], [], DOOR + ['limit'],
         f'{milli(first[2] - first[1])} after Rumoca asked, Linux wakes it with no message. Rumoca had set a limit of 100 ms when it opened the socket. The call returns an error, EAGAIN: nothing came, try again. (Linux keeps a limit like this one only roughly.)',
         'The plant gets up by itself. The bell has not rung, and the letterbox is empty.', ('plant', first)),
        ('looks-round', (first[2] + second[1]) / 2, [], ['nothing', 'idle', 'quit'],
         'This is what the limit is for. Rumoca looks whether somebody asked it to stop, with q or Ctrl-C. Nobody did. It does not move the tank.',
         'The plant looks round: did anybody ask it to stop?'),
        ('waits-again', second[1] + 1e-6, [], DOOR,
         f'So it asks for a message again, {micro(second[1] - first[2])} after the last call returned.',
         'It lies down by the door again.'),
        ('still-nothing', last[2], [], DOOR,
         f'This is the {["third", "fourth", "fifth"][len(nothing) - 3]} receive that ended with nothing. The tank\'s time is still {still:.1f} s. In lockstep, no order means no pass, however long it takes.',
         'The plant gets up again, and finds nothing again.', *[('plant', c) for c in nothing]),
        ('controller-goes-on', on, ['wait'], DOOR,
         f'The controller may run again. Its deadline has passed long ago, so timer->wait() returns without sleeping.',
         'The controller wakes. Its alarm should have rung long ago.'),
        ('order-at-last', late[1], ['main-send'], DOOR,
         f'The order leaves, {milli(late[1] - stop)} after the controller was stopped.',
         'The letter is posted at last.', ('ctl', late_sleep)),
        ('plant-wakes', woken[2], ASKS if r.state('ctl', woken[2]) == 'message' else ['main-send'], DOOR,
         'This time the plant\'s receive returns with a message.',
         'The bell rings, and the plant takes out the letter.', ('plant', woken)),
        ('tank-moves-on', moved[1], ASKS if r.state('ctl', moved[1]) == 'message' else [], ['loop-send', 'send'],
         f'The tank has moved from {still:.1f} s to {r.tank(moved[1]):.1f} s: one pass, as always. In the tank\'s time the stop never happened, and a plot against that time shows nothing of it.',
         'The plant posts its reading. It says nothing about the wait.'),
    ])

    # 3. The plant is stopped, and no reading comes.
    lost = after(r.sends('ctl'), stop2)
    silent = after(r.receives('ctl'), lost[1])
    leave = r.ended
    got = ended(r.took('plant'), on2)
    answer = after(r.sends('plant'), got[2])
    rest = [c for c in r.receives('plant') if empty(c) and c[1] > answer[1]]
    words = open(run.dir + '/ctl.log').read().strip().split('\n')[-1]
    step = re.search(r'after step (\d+)', words)[1]
    assert empty(silent) and leave < on2 and len(rest) >= 3 and answer[3].startswith('32'), (silent, answer)
    out['no-reading'] = r.scene(lost[1], [
        ('plant-stopped', stop2, ['wait'], [],
         'Now the plant is stopped, while the controller sleeps until its deadline.',
         'This time it is the plant that can\'t be woken.'),
        ('order-sent', lost[1], ['main-send'], [],
         'The controller sends its order at the deadline. Linux takes it, and puts it in the plant\'s queue.',
         'The controller posts its letter, and knows nothing of this.'),
        ('controller-asks', silent[1] + 1e-6, ASKS + ['limit'], [],
         'Then it asks for a reading. It has set a limit too, but one of 1 s: ten times as long as the plant\'s.',
         'The controller lies down by its own door.', ('ctl', 'recvfrom(   … and nothing more, until the call returns')),
        ('limit-passes', silent[2], ['recv', 'nothing'], [],
         f'After {silent[2] - silent[1]:.2f} s its call returns with the same error, EAGAIN.',
         'The controller gets up by itself. The letterbox is empty.', ('ctl', silent)),
        ('gives-up', leave - 1e-6, ['gives-up'], [],
         f'The same error, and another decision. The controller prints “{words.split(";")[0]}”, and ends. The limits are the two programs\' own choices: Linux only keeps the time.',
         'The controller gives up, and leaves its house for good.'),
        ('plant-goes-on', on2, [], DOOR,
         'The plant may run again. The controller\'s socket went away with the controller. The order is still in the plant\'s queue.',
         'The plant can be woken again. Across the street there is no letterbox any more.'),
        ('takes-the-order', got[2], [], DOOR,
         f'Rumoca takes the order, {got[2] - lost[1]:.2f} s after it was sent. An order doesn\'t say when it was sent, and in lockstep that does no harm: the tank hasn\'t moved meanwhile.',
         'The plant takes out the last letter.', ('plant', got)),
        ('reading-to-nobody', answer[1], [], ['loop-send', 'send'],
         'It makes the pass, and sends the reading that the controller waited for. No socket has port 4242 now, and the call returns 32 as always.',
         'The plant posts its answer to an address with no letterbox.', ('plant', answer)),
        ('goes-on-waiting', rest[2][2], [], DOOR,
         f'Rumoca waits for the next order, 100 ms at a time. Here are its first three receives. It would go on like this until an order came, or until somebody asked it to stop. The tank\'s time stays at {r.tank(rest[2][1]):.1f} s.',
         'The plant sleeps by its door, gets up, looks, and lies down again.', *[('plant', c) for c in rest[:3]]),
    ])
    out['turns']['date'] = time.strftime('%Y-%m-%d')
    return out


# ── Realtime ────────────────────────────────────────────────────────────────────────────
def asked_for(call):
    """The time in a sleep's argument, in seconds."""
    s, ns = re.search(r'tv_sec=(\d+), tv_nsec=(\d+)', call[4]).groups()
    return int(s) + int(ns) * 1e-9


def passes(r):
    """The plant's passes: the sleep that ended, the looks, the reading, and the sleep at the end."""
    out, sleeps = [], r.sleeps('plant')
    for a, b in zip(sleeps, sleeps[1:]):
        looks = [c for c in r.receives('plant') if a[2] <= c[1] < b[1]]
        said = [c for c in r.sends('plant') if a[2] <= c[1] < b[1]]
        if len(said) == 1 and b[2] < r.ended:
            out.append({'woke': a, 'looks': looks, 'reading': said[0], 'sleep': b,
                        'orders': [m for m in r.orders if m['take'] in looks]})
    return out


def realtime():
    for _ in range(25):
        run = rt.Run('realtime-wait', mode='realtime', env=dict(rt.P100, TANK_DURATION='8')).end()
        try:
            r = Told(run)
        except AssertionError:  # strace was held up, and its times put a receive before its send
            continue
        every = passes(r)
        first = next(i for i, p in enumerate(every) if p['orders'])
        two = [i for i, p in enumerate(every) if len(p['orders']) == 2]
        if not every[first + 1]['orders'] and len(two) == 1 and 4 <= two[0] - first <= 30 \
                and all(len(p['orders']) == 1 for i, p in enumerate(every) if i > first + 1 and i not in two):
            break
        print('again: two orders at once in passes', [i - first for i in two])
    else:
        raise SystemExit('no such run')
    two = two[0]
    out = {}
    # The controller's deadlines are on CLOCK_MONOTONIC, strace's times are not.
    due = lambda c: asked_for(c) + r.run.epoch
    paced = [c for c in r.sleeps('ctl') if 'TIMER_ABSTIME' in c[4]]

    # 1. The plant looks, finds nothing, and goes on.
    p, q = every[first + 1], every[first + 2]
    look, (order,) = p['looks'][0], q['orders']
    sent = order['send']
    assert len(p['looks']) == 1 and 'EAGAIN' in look[3] and p['looks'][0][2] < sent[1]
    flow = r.orders[0]['value']
    assert all(r.state(who, p['woke'][2] - .02) == 'clock' for who in ('ctl', 'plant'))
    busy = lambda t: {'clock': ['wait', 'sleep'], 'message': ASKS[:1]}.get(r.state('ctl', t), [])
    out['looks'] = r.scene(sent[1], [
        ('plant-asleep', p['woke'][2] - .02, busy(p['woke'][2] - .02), ['sleep'],
         'In realtime the plant waits for a time, and not for a message. So does the controller. Each has a timer of its own.',
         'Both sleep by their alarm clocks. Nobody sleeps by the plant\'s door.'),
        ('plant-wakes', p['woke'][2], busy(p['woke'][2]), ['begins'],
         'The plant\'s sleep is over, and a pass begins. Rumoca writes down the time.',
         'The plant\'s alarm rings.', ('plant', p['woke'])),
        ('looks', look[2], busy(look[2]), ['loop-look', 'look'],
         f'It asks Linux for a message, but it has first told Linux not to let it wait. The queue is empty, and the call returns with EAGAIN after {micro(look[2] - look[1])}. In lockstep the same answer takes 100 ms to come.',
         'The plant looks in its letterbox as it goes past. It is empty.', ('plant', look)),
        ('moves-anyway', (look[2] + p['reading'][1]) / 2, busy((look[2] + p['reading'][1]) / 2), ['step'],
         f'No order, and Rumoca moves the tank all the same, with the flow of the first order: {flow}.',
         'The plant works at its desk, with the old letter.'),
        ('order-comes', sent[1], ['main-send'], ['sleep'] if r.state('plant', sent[1]) == 'clock' else [],
         f'The order is sent {micro(sent[1] - look[2])} after the plant looked. It wakes nobody, because nobody waits for it.',
         'The letter is posted. No bell rings.', ('ctl', sent)),
        ('order-lies', (sent[1] + q['woke'][2]) / 2, busy((sent[1] + q['woke'][2]) / 2), ['sleep'],
         'The order lies in the queue, and the plant sleeps until its own time comes.',
         'The letter lies in the letterbox.'),
        ('plant-takes-it', order['read'], busy(order['read']), ['loop-look', 'look', 'take'],
         f'The plant looks again in its next pass, and now the order is there. It is {milli(order["read"] - sent[1])} old.',
         'The next time it looks, the plant finds the letter.', ('plant', order['take'])),
        ('looks-once-more', q['looks'][-1][2], busy(q['looks'][-1][2]), ['loop-look', 'look'],
         'Rumoca looks until the queue is empty, and then goes on. If there had been two orders, the newer one would have counted.',
         'It feels once more in the letterbox. That was all.', ('plant', q['looks'][-1])),
    ])

    # 2. What each asks of Linux: a length of time, or a time.
    p, q = every[two + 6], every[two + 7]
    mine = next(c for c in paced if c[1] > p['woke'][2])
    sleep, next_mine = p['sleep'], after(paced, mine[2])
    left, over = asked_for(sleep), sleep[2] - sleep[1] - asked_for(sleep)
    begins, begins2 = p['woke'][2], sleep[2]
    gone, later = mine[2] - due(mine), asked_for(next_mine) - asked_for(mine)
    assert abs(later - .1) < 1e-7 and over > 0 and gone > 0 and p['woke'][1] < p['orders'][0]['at']
    assert mine[2] < sleep[2], 'the controller wakes first'
    far = lambda c: f'{asked_for(c):.6f}'
    out['sleeps'] = r.scene(sleep[1], [
        ('pass-begins', begins, busy(begins), ['begins'],
         'A pass of the plant begins, and Rumoca writes down the time. Everything it does about time in this pass is counted from here.',
         'The plant gets up, and looks at its watch.'),
        ('what-is-left', (p['reading'][2] + sleep[1]) / 2, busy((p['reading'][2] + sleep[1]) / 2), ['left'],
         f'The pass is done. It took {micro(.1 - left)}, so {left * 1e3:.3f} ms of its 100 ms are left.',
         'The plant has finished its work, and works out how long it may sleep.'),
        ('plant-sleeps', sleep[1] + 1e-6, busy(sleep[1] + 1e-6), ['sleep'],
         f'It asks Linux for a length of time: wake me in {left * 1e3:.3f} ms. That is a relative sleep. The 0 after the clock\'s name says so.',
         'It sets its alarm clock to ring after so many minutes.', ('plant', sleep)),
        ('controller-sleeps', mine[1] + 1e-6, ['wait', 'next', 'sleep'], ['sleep'] if r.state('plant', mine[1] + 1e-6) == 'clock' else [],
         f'The controller asks for a time: wake me when the clock shows {far(mine)} s. That is an absolute sleep, and TIMER_ABSTIME says so. Linux counts this clock from when the computer started. The time is the last deadline plus 100 ms.',
         'The controller sets its alarm clock to a time.', ('ctl', mine)),
        ('controller-wakes', mine[2], ['wait', 'late'], ['sleep'] if r.state('plant', mine[2]) == 'clock' else [],
         f'No sleep ends early, and hardly any ends exactly on time. The controller wakes {micro(gone)} after the time it asked for.',
         'The controller\'s alarm rings, a little late.'),
        ('plant-wakes', begins2, busy(begins2), ['begins'],
         f'The plant wakes too: it slept {micro(over)} longer than it asked for. Now it begins its next pass, writes down the time, and counts from there. Nothing remembers that it is late.',
         'The plant\'s alarm rings, a little late too. The plant looks at its watch, and starts from there.'),
        ('controller-next', next_mine[1] + 1e-6, ['wait', 'next', 'sleep'], ['sleep'] if r.state('plant', next_mine[1] + 1e-6) == 'clock' else [],
         f'The controller\'s next deadline is exactly 100 ms after its last one: {far(next_mine)} s. It is counted from the last deadline, and not from the late wake-up, so the lateness is not carried on.',
         'The controller sets its alarm to the next time in its list, whatever happened before.', ('ctl', next_mine)),
        ('plant-next', q['sleep'][1] + 1e-6, busy(q['sleep'][1] + 1e-6), ['sleep'],
         f'The plant asks for {asked_for(q["sleep"]) * 1e3:.3f} ms, counted from its late beginning. From one beginning to the next it took {(begins2 - begins) * 1e3:.3f} ms. The part over 100 is never made up.',
         'The plant sets its alarm again, for a little less than a full pass from now.', ('plant', q['sleep'])),
    ])

    # 3. Many passes: the two timers drift apart, and the orders feel it.
    base = every[first + 1]['woke'][2]
    shown = [(i, p) for i, p in enumerate(every) if i > first]
    late = [[i - first, round((p['woke'][2] - base - (i - first - 1) * .1) * 1e3, 3)] for i, p in shown]
    gone = [[k + 1, round((c[2] - due(c)) * 1e3, 3)] for k, c in enumerate(paced) if k < len(shown)]
    lay = [[i - first, round((m['read'] - m['at']) * 1e3, 3)] for i, p in shown for m in p['orders']]
    number = lambda i: i - first
    at = lambda i: every[i]['looks'][-1][2]
    waited = lambda i: (every[i]['orders'][-1]['read'] - every[i]['orders'][-1]['at'])
    behind = lambda i: dict(late)[number(i)] / 1e3
    last, half = len(every) - 1, (two + len(every)) // 2
    rows = [
        ('side-by-side', first + 2, lambda i: f'Pass {number(i)}. The controller\'s deadlines began with the first reading, so the plant and the controller start almost together. The plant looks a moment before each order comes, and so each order has to wait for the next look. This one lay in the queue for {milli(waited(i))}.',
         'The plant always looks a moment before the letter comes.'),
        ('last-miss', two - 1, lambda i: f'Pass {number(i)}. The plant has lost a little time in each pass: by now it begins {behind(i) * 1e3:.2f} ms later than a steady clock would have it. But it still looks before the order comes, and takes the one from the pass before, {milli(waited(i))} old.',
         'The plant rises a little later each day, and still just misses the letter.'),
        ('two-at-once', two, lambda i: f'Pass {number(i)}. Now the plant is {behind(i) * 1e3:.2f} ms late, and that is enough: the order has just come when it looks. It finds two, the old one and the new one, and the newer one counts. That one is only {micro(waited(i))} old.',
         'Today the letter came first. The plant finds two, and follows the newer one.'),
        ('in-time', two + 1, lambda i: f'Pass {number(i)}. From here on each order is used in the pass it was meant for. Nothing in either program was changed. Only the two timers moved against each other, by about a millisecond, and the orders\' wait went from about 100 ms to almost none.',
         'The letter is always there when the plant looks.'),
        ('later', half, lambda i: f'Pass {number(i)}. The plant goes on losing time: it is {behind(i) * 1e3:.1f} ms late. The controller isn\'t: each of its deadlines is where the first one put it. So each order lies in the queue a little longer: this one for {milli(waited(i))}.',
         'The plant rises later still, and the letter has lain there for a while.'),
        ('the-end', last, lambda i: f'Pass {number(i)}, the last one drawn. The plant is {behind(i) * 1e3:.1f} ms behind, and the order is {milli(waited(i))} old. Nobody changed either program, and still the time between sending an order and using it changed all through the run.',
         'The plant rises latest of all, and the letter is at its oldest since the plant began to find it in time.'),
    ]
    out['drift'] = r.scene(at(first + 2), [
        (name, at(i), busy(at(i)), ['loop-look', 'look'] + ['take'] * (len(every[i]['orders']) > 0), say(i), letters)
        for name, i, say, letters in rows])
    for m, (_, i, *_) in zip(out['drift']['moments'], rows):
        m['pass'] = number(i)
    out['drift']['chart'] = {'plant': late, 'ctl': gone, 'wait': lay}
    assert lay == sorted(lay, key=lambda v: v[0]) and two - 1 > first + 2
    out['looks']['date'] = time.strftime('%Y-%m-%d')
    return out


if __name__ == '__main__':
    for mode, recorded in (('lockstep', lockstep), ('realtime', realtime)):
        if mode in sys.argv or not {'lockstep', 'realtime'} & set(sys.argv):
            sbs.write(f'{mode}_wait.html', CODE[mode], None if '--code' in sys.argv else recorded())
