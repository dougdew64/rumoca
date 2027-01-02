#!/usr/bin/env python3
"""Record what one lost order does, in lockstep and in realtime, and put it in lost_order.html with the
code of both programs.

    python3 -B record_relay.py            # record every run again, and copy the code
    python3 -B record_relay.py --code     # only copy the code again

The order is lost by ../relay, on purpose: this computer lost none by itself in these runs (UdpRcvbufErrors
stayed 0). Every run is the real controller, the real Rumoca and the relay, an order every 100 ms.

Everything runs in a network namespace of its own (unshare -Urn): a private copy of Linux's network, with
its own ports, its own counters, and nobody else's messages. It also lets tcpdump run without sudo.

- Three runs under strace, for the pictures: one lost order in lockstep, in realtime, and in lockstep with a
  controller that waits for ever, which Linux's tools look at while it waits.
- Runs without strace, with and without the relay, in which tcpdump writes down each message's time: how
  much the relay itself adds. Then realtime runs that lose the same order, for what it costs.
"""
import os, re, shutil, signal, statistics, struct, subprocess, sys, tempfile, time

import record_timelines as rt
import record_waits as rw
import side_by_side as sbs
from side_by_side import CTL, LOOP, UDP

if '--code' not in sys.argv and os.environ.get('RELAY_NAMESPACE') != '1':
    os.execvpe('unshare', ['unshare', '-Urn', sys.executable, '-B', *sys.argv], dict(os.environ, RELAY_NAMESPACE='1'))

RELAY = rt.HERE + '/relay/build/relay'
rt.CALLS = rw.rt.CALLS
LOST = 51        # the order that answers the jump of the level we want, when order 1 is used in the first pass
FRAME = rw.FRAME

CODE = [
    *rw.CODE['lockstep'][:2],
    ('ctl', CTL + 'main.cpp', 'const long step = static_cast<long>(sensor->step());', 'followed step',
     {'gap': ['const long step', 'if (previous_step >= 0', 'followed step']}),
    *rw.CODE['lockstep'][2:],
    ('plant', FRAME, 'SimPacingMode::AsFastAsPossible | SimPacingMode::Realtime => {', '}',
     {'loop-look': ['self.drain_udp(']}),
    ('plant', UDP, 'pub fn drain<', 'set_nonblocking(false)',
     {'look': ['set_nonblocking(true)', 'self.socket.recv_from('], 'take': ['handle(']}),
]
micro, milli, after, ended = rw.micro, rw.milli, rw.after, rw.ended
ASKS, DOOR = rw.ASKS, rw.DOOR


# ── A run with the relay ────────────────────────────────────────────────────────────────
class RelayRun(rt.Run):
    """A run under strace with the relay between the two. The controller comes first and is refused until the
    relay opens its side, so its first order is used in one of the plant's first passes."""
    ports = {'ctl': 4242, 'plant': 4245}

    def __init__(self, name, mode, faults=(), env={}):
        self.name, self.mode, self.events, self.terminal = name, mode, [], None
        self.dir = folder(name, mode, relay=True)
        self.epoch = time.time() - time.monotonic()
        self.env = dict(os.environ, **rt.P100, **env)
        self.relay = relay(self.dir, faults)
        self.start_controller(False)
        time.sleep(0.05)
        self.start_plant()

    def end(self):
        super().end()
        stop(self.relay)
        return self


def folder(name, mode, relay):
    """A folder to run in: the model, and the scenario in `mode`, with the relay's ports or the usual ones."""
    out = tempfile.mkdtemp(prefix=name + '-', dir=rt.OUT)
    os.makedirs(out + '/build')
    shutil.copy(rt.TANK + '/build/tank.bfbs', out + '/build')
    for f in ('TankLevel.mo', 'tank.fbs'):
        shutil.copy(f'{rt.TANK}/{f}', out)
    text = open(f'{rt.TANK}/rumoca-scenario{"-relay" if relay else ""}.toml').read()
    assert text.count('\nmode = "lockstep"') == 1
    text = re.sub(r'path = "rumoca_trace\w*.csv"', 'path = "trace.csv"', text)
    open(out + '/rumoca-scenario.toml', 'w').write(text.replace('\nmode = "lockstep"', f'\nmode = "{mode}"'))
    return out


def relay(where, faults=()):
    options = [x for f in faults for x in (f.split() if f.startswith('--') else ('--lose', f))]
    p = subprocess.Popen([RELAY, *options], cwd=where,
                         stdout=open(where + '/relay.log', 'w'), stderr=subprocess.STDOUT)
    while 'Waiting' not in open(where + '/relay.log').read():
        assert p.poll() is None, open(where + '/relay.log').read()
        time.sleep(0.005)
    return p


def stop(p):
    if p.poll() is None:
        p.send_signal(signal.SIGINT)
    p.wait(5)


def relay_rows(where, epoch=0.0):
    """relay.csv: {(direction, n): (arrived, what was done, left)}, in seconds on strace's clock. The second row of
    a message sent twice is under (direction, n, 'copy')."""
    out = {}
    for line in open(where + '/relay.csv').read().splitlines()[1:]:
        way, n, _, arrived, done, left = line.split(',')
        out[(way, int(n), 'copy') if done == 'copy' else (way, int(n))] = (int(arrived) * 1e-9 + epoch, done, int(left) * 1e-9 + epoch if left else None)
    return out


class Told(rw.Told):
    """One run with the relay, and what is true at a time in it. Each message is two: to the relay, and on."""

    def __init__(self, run):
        self.rows, self.copies = relay_rows(run.dir, run.epoch), []
        super().__init__(run)

    def messages(self, who, other):
        way = 'order' if who == 'ctl' else 'reading'
        count = max(k[1] for k in self.rows if k[0] == way)
        # The plant's first reading may wait for the relay, which looks for the plant only every 20 ms.
        early = .03 if who == 'plant' else .01
        sends = [c for c in self.sends(who) if self.rows[way, 1][0] - early < c[1]]
        out, leaving = [], []
        for n, s in zip(range(1, count + 1), sends):
            arrived, done, left = self.rows[way, n]
            # The two clocks are one, read by two programs: strace and the relay.
            assert -2e-4 < arrived - s[1] < (early if n == 1 else 5e-3), (way, n, arrived - s[1])
            value = f'{rt.inflow(s[4]):.3f} m³/s' if who == 'ctl' else f'{rt.reading(s[4])[2]:.4f} m'
            m = {'from': who, 'n': n, 'value': value, 'at': s[1], 'send': s, 'arrived': max(arrived, s[1]),
                 'left': left, 'take': None, 'read': None}
            m['done'] = done
            out.append(m)
            leaving.append(m)
            if (way, n, 'copy') in self.rows:
                self.copies.append({**m, 'done': 'copy', 'left': self.rows[way, n, 'copy'][2]})
                leaving.append(self.copies[-1])
        # The other program takes them in the order in which they left the relay, which is not always their own.
        leaving = sorted((m for m in leaving if m['left'] and not (who == 'plant' and m['left'] > self.ended)), key=lambda m: m['left'])
        for m, take in zip(leaving, self.took(other)):
            assert rt.payload(m['send'][4]) == rt.payload(take[4]) and m['left'] < take[2] + 2e-4, (m, take)
            m.update(take=take, read=take[2])
        return out

    def scene(self, zero, rows):
        """Each row: name, time, the code each program is at, what the relay does, what happens, the letters,
        and what to show: calls as strace wrote them, or [[caption, text]]."""
        plain = [(name, t, ctl, plant, say, letters, *(s for s in shown if isinstance(s, tuple)))
                 for name, t, ctl, plant, _, say, letters, *shown in rows]
        out = super().scene(zero, plain)
        every = self.orders + self.readings + self.copies
        for m, (_, t, _, _, does, _, _, *shown) in zip(out['moments'], sorted(rows, key=lambda r: r[1])):
            m['relay'], m['notes']['relay'] = does
            m['sockets']['relay'] = True
            m['queue'] = []
            for q in every:
                front, back = (4244, 4245) if q['from'] == 'ctl' else (4243, 4242)
                if q['at'] <= t < q['arrived'] and q['done'] != 'copy':
                    m['queue'].append({'from': q['from'], 'value': q['value'], 'port': front})
                elif q['left'] and q['read'] and q['left'] <= t < q['read']:
                    m['queue'].append({'from': q['from'], 'value': q['value'], 'port': back})
            lists = [s for s in shown if isinstance(s, list)]
            if lists:
                m['shown'] = lists
        begin, end = rows[0][1] - 1e-3, max(r[1] for r in rows) + 1e-3
        place = lambda t: round((t - zero) * 1e3, 3)
        out['paths'] = [{'from': q['from'], 'n': q['n'], 'value': q['value'], 'at': place(q['at']),
                         'relay': place(q['arrived']), 'left': q['left'] and place(q['left']),
                         'read': q['read'] and place(q['read']), 'done': q['done']}
                        for q in every if begin <= q['at'] <= end]
        return out


WAITS = ('relay', '')
passes = lambda m: ('works', f'Passes {"order" if m["from"] == "ctl" else "reading"} {m["n"]} on')


# ── The two runs of the pictures ────────────────────────────────────────────────────────
def lockstep():
    run = RelayRun('lockstep-lost', 'lockstep', [f'order:{LOST}'], {'TANK_DURATION': '60'})
    run.ctl.wait(30)
    time.sleep(0.45)
    r = Told(run.end())
    out = {}

    # 1. An ordinary pass, two before the lost one.
    o = r.orders[LOST - 3]
    back = next(m for m in r.readings if m['at'] > o['read'])
    assert r.rows['order', o['n']][1] == 'passed' and back['read']
    rest = after(r.sleeps('ctl'), back['read'])
    held = [c for c in r.sleeps('ctl') if c[2] <= o['at']][-1]
    out['through'] = r.scene(o['at'], [
        ('all-asleep', held[2] - .002, ['wait'], DOOR, WAITS,
         'Three programs run now, and all three are asleep. The controller waits for its deadline, the plant for an order, and the relay for a message from either side.',
         'There is a third house between the two. All three people are asleep.'),
        ('order-leaves', o['at'], ['main-send'], DOOR, WAITS,
         f'The controller sends order {o["n"]} to port 4244, as always. But now the relay has that port. The controller can\'t see the difference.',
         'The controller posts a letter to the address it has always used. The third house has that address now.'),
        ('relay-has-it', (o['arrived'] + o['left']) / 2, ASKS if r.state('ctl', o['arrived']) == 'message' else ['main-send'], DOOR, passes(o),
         f'The relay takes it {micro(o["arrived"] - o["at"])} after the controller began to send. It looks at the number of the message, and not at what is in it. Then it sends the same bytes to port 4245.',
         'The third house counts the letter, and posts it again, unopened.'),
        ('plant-wakes', o['read'], ASKS, DOOR, WAITS,
         f'The plant takes the order, {micro(o["read"] - o["at"])} after the controller began to send it. Linux has carried the message twice.',
         'The bell wakes the plant.'),
        ('reading-leaves', back['at'], ASKS, ['loop-send', 'send'], WAITS,
         'The plant has made its pass, and sends the reading to port 4243. That is the relay\'s other socket.',
         'The plant posts its answer. It goes to the third house too.'),
        ('controller-wakes', back['read'], ASKS, DOOR if r.state('plant', back['read']) == 'message' else ['loop-send', 'send'], WAITS,
         f'The reading has come back through the relay. The round trip took {micro(back["read"] - o["at"])}, with strace slowing two of the three programs. Under the pictures is a comparison without strace.',
         'The bell wakes the controller.'),
    ])

    # 2. The order is lost.
    o = r.orders[LOST - 1]
    assert r.rows['order', LOST][1] == 'lost' and rt.inflow(o['send'][4]) == 1.0, o
    empty = [c for c in r.receives('plant') if 'EAGAIN' in c[3] and c[2] > o['at']]
    silent = after(r.receives('ctl'), o['at'])
    before = [c for c in r.receives('plant') if c[1] < o['at']][-1]
    words = open(run.dir + '/ctl.log').read().strip().split('\n')[-1]
    assert 'EAGAIN' in silent[3] and r.ended > silent[2] and len([c for c in empty if c[2] > r.ended]) >= 3 and empty[0] is before
    lost = ('works', f'Loses order {LOST}, on purpose')
    still = r.tank(o['at'])
    assert r.tank(empty[-1][2]) == still
    out['lockstep'] = r.scene(o['at'], [
        ('order-leaves', o['at'], ['main-send'], DOOR, WAITS,
         f'The level we want has just risen from 0.5 m to 1 m, and order {LOST} is the controller\'s answer: {rt.inflow(o["send"][4]):.0f} m³/s, the most the pump can give. The controller sends it. Its call returns 20, as for every order.',
         'The controller posts an important letter.', ('ctl', o['send'])),
        ('relay-loses-it', o['arrived'], ASKS if r.state('ctl', o['arrived']) == 'message' else ['main-send'], DOOR, lost,
         'The relay takes the message, and does not send it on. Nothing else happens. No program gets an error, and Linux has done its work: it delivered the message to the relay.',
         'The third house takes the letter in, and never posts it again. Nobody is told.'),
        ('both-wait', o['arrived'] + .05, ASKS, DOOR, WAITS,
         'The plant waits for the order. The controller waits for the reading that the plant would send after that order. Each waits for the other.',
         'Both sleep by their doors. Each waits for a letter that the other will only write when its own has come.'),
        ('plant-gets-up', empty[0][2], ASKS, DOOR + ['limit'], WAITS,
         f'The plant\'s limit of 100 ms passes, and its receive returns with EAGAIN. Rumoca looks whether somebody asked it to stop, and then waits again. It does not ask for the order, and it does not say that one is missing.',
         'The plant gets up, finds nothing, and lies down again.', ('plant', empty[0])),
        ('still-waiting', o['at'] + .55, ASKS, DOOR, WAITS,
         f'Half a second later nothing has changed. The plant has woken {sum(c[2] < o["at"] + .55 for c in empty)} times, and the tank\'s time is still {still:.1f} s.',
         'The two are still by their doors.'),
        ('controller-gives-up', silent[2], ['recv', 'nothing', 'gives-up'], DOOR, WAITS,
         f'The controller\'s limit is 1 s. It passes, and the controller prints: “{words}”',
         'The controller gets up. No letter for so long: it believes that the other house is empty.', ('ctl', silent)),
        ('controller-gone', r.ended + .001, [], DOOR, WAITS,
         'Then it ends. Its question was the wrong one: Rumoca has not stopped. From the controller\'s side, a lost message and a plant that hangs look the same.',
         'The controller leaves its house for good.'),
        ('plant-waits-on', empty[-1][2], [], DOOR, WAITS,
         f'The plant goes on waiting. The tank\'s time stays at {still:.1f} s, and the pump at its last order, {float(r.orders[LOST - 2]["value"].split()[0]):.3f} m³/s. One message of 20 bytes was lost, and the run is over.',
         'The plant gets up, looks, and lies down, and would do so for ever.', *[('plant', c) for c in empty[-3:]]),
    ])
    out['through']['date'] = time.strftime('%Y-%m-%d')
    return out


def realtime():
    """Runs until the lost order is the one that answers the jump."""
    for _ in range(12):
        run = RelayRun('realtime-lost', 'realtime', [f'order:{LOST}'], {'TANK_DURATION': '8'})
        r = Told(run.end())
        o = r.orders[LOST - 1]
        # The plant looks with a receive that returns at once; a pass begins with such a look.
        looks = [c for c in r.receives('plant') if c[1] > o['at']]
        sent = r.sends('plant')
        was, now = rt.inflow(r.orders[LOST - 2]['send'][4]), rt.inflow(o['send'][4])
        n = r.orders[LOST]
        in_time = [m for m in r.orders[LOST - 12:LOST - 1] if m['read'] - m['left'] < .05]
        if was < .5 and now == 1.0 and len(in_time) == 11 and n['read'] - n['left'] < .05:
            break
    else:
        raise SystemExit('the lost order was never the one that answers the jump')
    look = looks[0]
    assert 'EAGAIN' in look[3] and look[2] < n['at']
    answer = after(sent, look[2])
    heard = next(m for m in r.readings if m['at'] == answer[1])
    step, t, level = rt.reading(answer[4])
    reading = next(m for m in r.readings if m['at'] > n['read'])
    lost = ('works', f'Loses order {LOST}, on purpose')
    sleep = after(r.sleeps('plant'), answer[1])
    out = r.scene(o['at'], [
        ('order-leaves', o['at'], ['main-send'], [], WAITS,
         f'The same moment in realtime: the level we want has just risen to 1 m, and the controller sends order {LOST}, {now:.0f} m³/s. The plant sleeps until its next pass.',
         'The controller posts the same important letter. The plant sleeps by an alarm clock of its own.'),
        ('relay-loses-it', o['arrived'], ASKS if r.state('ctl', o['arrived']) == 'message' else ['main-send'], [], lost,
         'The relay takes the order, and does not send it on.',
         'The third house keeps the letter.'),
        ('plant-looks', look[2], ASKS, ['loop-look', 'look'], WAITS,
         'The plant\'s next pass begins. It looks into its queue, finds nothing, and the call returns at once.',
         'The plant looks in its letterbox: nothing.', ('plant', look)),
        ('moves-with-the-old-flow', (look[2] + answer[1]) / 2, ASKS, ['step'], WAITS,
         f'It does not wait. The tank moves by one pass, with the flow of the order before: {was:.3f} m³/s in place of {now:.0f}. Rumoca does not write down that this pass had no order.',
         'The plant leaves the pump as the last letter said, and goes on with its work.'),
        ('reading-comes', heard['read'], ASKS + ['gap'], ['loop-send', 'send'] if r.state('plant', heard['read']) == 'works' else [], WAITS,
         f'The controller gets its reading in time, as always. It checks the reading\'s number, and {step} is the next one. An order has no number, and nobody checks that one is missing. So neither program notices anything.',
         'The next letter from the plant comes as usual. It does not say: I got none from you.'),
        ('next-order', n['at'], ['main-send'], [], WAITS,
         f'The controller works out order {n["n"]} from that reading, and it is {n["value"]} again. It is no second copy: every order is worked out afresh from the newest reading.',
         'The next letter says the same as the lost one. Nobody planned that.'),
        ('plant-takes-it', n['read'], ASKS if r.state('ctl', n['read']) == 'message' else ['main-send'], ['loop-look', 'look', 'take'], WAITS,
         f'The plant finds it in its next pass. The pump opens fully now, {milli(n["read"] - look[2])} later than it would have without the loss.',
         'This one arrives. The plant opens the pump, one pass late.', ('plant', n['take'])),
        ('and-on', reading['read'], ASKS, ['loop-send', 'send'] if r.state('plant', reading['read']) == 'works' else [], WAITS,
         f'From here the run is like any other. One message of 20 bytes was lost, and {len(r.orders) - LOST} more orders followed it in this run.',
         'The letters go on.'),
    ])
    return {'realtime': out}


# ── Looking for it with Linux's tools ───────────────────────────────────────────────────
def find_it():
    """The lockstep run again, with a controller that waits for ever, and nothing traced from the start. The
    tools look while both programs wait."""
    where = folder('find-it', 'lockstep', relay=True)
    say = lambda *command: subprocess.run(command, capture_output=True, text=True, cwd=where).stdout.rstrip()
    tidy = lambda text: '\n'.join(line.rstrip() for line in text.split('\n'))
    dump = subprocess.Popen(['tcpdump', '-Z', 'root', '-i', 'lo', '-n', '-l', 'udp', 'portrange', '4242-4245'],
                            stdout=open(where + '/dump.txt', 'w'), stderr=open(where + '/dump.err', 'w'))
    while 'listening' not in open(where + '/dump.err').read():
        time.sleep(0.01)
    between = relay(where, [f'order:{LOST}'])
    plant = subprocess.Popen([rt.RUMOCA, 'sim', '-c', 'rumoca-scenario.toml'], cwd=where, stdin=subprocess.DEVNULL,
                             stdout=open(where + '/plant.log', 'w'), stderr=subprocess.STDOUT)
    while 'The plant is there' not in open(where + '/relay.log').read():
        time.sleep(0.01)
    ctl = subprocess.Popen([rt.TANK + '/build/tank_controller'], cwd=where, stdin=subprocess.DEVNULL,
                           env=dict(os.environ, TANK_PERIOD_MS='100', TANK_TIMEOUT_MS='0'),
                           stdout=open(where + '/ctl.log', 'w'), stderr=subprocess.STDOUT)
    while 'Lost order' not in open(where + '/relay.log').read():
        time.sleep(0.01)
    begin, out = time.time(), []
    time.sleep(2)

    def at(name, say_, letters, *shown):
        out.append({'name': name, 'at': round((time.time() - begin) * 1e3, 3), 'say': say_, 'letters': letters,
                    'ctl': 'message', 'plant': 'message', 'relay': 'relay', 'lit': {'ctl': ASKS, 'plant': DOOR},
                    'sockets': {'ctl': True, 'plant': True, 'relay': True}, 'queue': [],
                    'notes': {'plant': 'The tank\'s time, in its newest reading: 5.0 s', 'relay': ''}, 'shown': list(shown)})

    at('it-stands-still', 'Nothing moves any more, and neither the controller nor Rumoca has printed an error. (This controller was started with TANK_TIMEOUT_MS=0, so it waits for ever, and we can look for as long as we like.) Forget the relay for a moment: where would you begin?',
       'It is quiet in the street. Why?')
    ps = tidy(say('ps', '-o', 'pid,stat,comm', '-C', 'rumoca,relay,tank_controller'))
    assert ps.count('\n') == 3, ps
    at('are-they-running', 'First question: are the programs still there? ps lists them. S under STAT means asleep, and T would mean stopped. All of them are there and asleep. So none has crashed.',
       'Is anybody still at home? Everybody is, and everybody is asleep.', ['ps -o pid,stat,comm -C rumoca,relay,tank_controller', ps])
    sockets = tidy(say('ss', '-uanp'))
    sockets = re.sub(r'(?m)^(State.*?Port)(Process.*)$', r'\1 \2', sockets)
    assert all(f'127.0.0.1:{p} ' in sockets for p in (4242, 4243, 4244, 4245)), sockets
    at('who-has-which-port', 'Second: has each program its port, and does a message lie in a queue that nobody reads? ss lists the sockets. Every Recv-Q is 0, so no message waits anywhere. And the list shows something you may not have expected: the controller\'s partner, port 4244, belongs to a program called relay.',
       'Which letterboxes are up, and is there a letter in one? All are empty.', ['ss -uanp', sockets])
    traced = []
    for who, pid in (('tank_controller', ctl.pid), ('rumoca', plant.pid)):
        p = subprocess.run(['timeout', '-s', 'INT', '0.45', 'strace', '-e', 'trace=recvfrom', '-p', str(pid)],
                           capture_output=True, text=True)
        # Ending strace cuts its last line short, and says so in the middle of it.
        text = re.sub(r'strace: Process \d+ detached\n\s*<detached \.\.\.>', ',   … and it has not returned yet', p.stderr)
        traced.append([f'strace -e trace=recvfrom -p $(pgrep -x {who})',
                       '\n'.join(l for l in tidy(text).split('\n') if l and 'ttached' not in l)])
    assert 'EAGAIN' in traced[1][1] and all('not returned' in text for _, text in traced), traced
    at('what-do-they-wait-for', 'Third: what does each program wait for? strace -p looks into a program that is already running. Both are inside a receive. The controller waits for a reading, and the plant for an order. That is the whole trouble: each waits for the other. So some message never arrived. Which one, and where did it go?',
       'Where does each of them sleep? Both by the door.', *traced)
    counters = tidy(say('nstat', '-az', 'UdpInErrors', 'UdpNoPorts', 'UdpRcvbufErrors'))
    assert all(re.search(rf'{name}\s+0\s', counters) for name in ('UdpRcvbufErrors', 'UdpInErrors', 'UdpNoPorts')), counters
    at('did-linux-drop-it', 'Fourth: did Linux throw a message away? It counts when it does. UdpRcvbufErrors counts messages for which a queue had no room: 0. UdpNoPorts counts messages to a port that nobody had: 0 as well. So Linux threw nothing away. (These counters began at 0 for this recording. On your machine they count since it was started, so look twice, before and after.)',
       'Did the post lose it? The post keeps a book, and the book says no.', ['nstat -az UdpInErrors UdpNoPorts UdpRcvbufErrors', counters])
    dump.send_signal(signal.SIGINT)
    dump.wait(5)
    lines = [l for l in tidy(open(where + '/dump.txt').read()).split('\n') if ' IP ' in l]
    ways = [re.search(r'\.(\d+) > 127\.0\.0\.1\.(\d+)', l).groups() for l in lines]
    assert ways[-1] == ('4242', '4244') and ways[-5:-1] == [('4242', '4244'), ('4243', '4245'), ('4245', '4243'), ('4244', '4242')], ways[-6:]
    at('which-way-did-it-go', 'Fifth: how far did it get? tcpdump writes down every message that passes, and it was started before the trouble began. Read the last lines. A whole pass is four messages: 4242 to 4244, 4243 to 4245, 4245 to 4243, and 4244 to 4242. The last pass has only its first. The order reached port 4244, and never left from 4243. So it was lost between those two ports, and ss has told us who has both.',
       'Somebody watched the street. The last letter went into the third house, and none came out.', ['sudo tcpdump -i lo -n udp portrange 4242-4245      (its last nine lines)', '\n'.join(lines[-9:])])
    rows = open(where + '/relay.csv').read().splitlines()
    assert rows[-1].startswith(f'order,{LOST},20,') and rows[-1].endswith(',lost,')
    at('ask-the-relay', f'Last: ask that program itself. Its log says that order {LOST} was lost, as its command line had asked. In ordinary runs there is no relay. But the questions are the same for any program between two others: who is there, who waits for what, and how far did the message get?',
       'The third house keeps a book too, and owns up.', ['tail -4 relay.csv', '\n'.join(rows[-4:])])
    for p in (ctl, plant, between):
        stop(p)
    return {'find-it': {'moments': out}}


# ── What the relay itself adds ──────────────────────────────────────────────────────────
def packets(file):
    """(time, from port, to port) of each UDP message that tcpdump kept, times in seconds."""
    data = open(file, 'rb').read()
    magic, = struct.unpack_from('<I', data)
    assert magic == 0xa1b23c4d, hex(magic)  # nanoseconds, this machine's byte order
    at, out = 24, []
    while at < len(data):
        s, ns, kept, _ = struct.unpack_from('<4I', data, at)
        frame = data[at + 16:at + 16 + kept]
        out.append((s + ns * 1e-9, *struct.unpack_from('>HH', frame, 14 + (frame[14] & 15) * 4)))
        at += 16 + kept
    return out


def plain_run(name, mode, with_relay, duration, faults=()):
    """A run that nothing traces but tcpdump: its messages' times, and the level at the end of each pass."""
    where = folder(name, mode, with_relay)
    dump = subprocess.Popen(['tcpdump', '-Z', 'root', '-i', 'lo', '-n', '-U', '--time-stamp-precision=nano',
                             '-w', 'dump.pcap', 'udp', 'portrange', '4242-4245'],
                            cwd=where, stdout=subprocess.DEVNULL, stderr=open(where + '/dump.err', 'w'))
    while 'listening' not in open(where + '/dump.err').read():
        time.sleep(0.01)
    between = relay(where, faults) if with_relay else None
    ctl = subprocess.Popen([rt.TANK + '/build/tank_controller'], cwd=where, stdin=subprocess.DEVNULL,
                           env=dict(os.environ, TANK_PERIOD_MS='100', TANK_DURATION=str(duration)),
                           stdout=open(where + '/ctl.log', 'w'), stderr=subprocess.STDOUT)
    time.sleep(0.05)
    plant = subprocess.Popen([rt.RUMOCA, 'sim', '-c', 'rumoca-scenario.toml'], cwd=where, stdin=subprocess.DEVNULL,
                             stdout=open(where + '/plant.log', 'w'), stderr=subprocess.STDOUT)
    assert ctl.wait(duration + 30) == 0, open(where + '/ctl.log').read()
    stop(plant)
    time.sleep(0.2)
    stop(dump)
    if between:
        stop(between)
    rows = [l.split(',') for l in open(where + '/trace.csv').read().splitlines()[1:]]
    return {'packets': packets(where + '/dump.pcap'), 'where': where,
            'level': {round(float(t) * 10): float(h) for t, h, *_ in rows},
            'flow': {round(float(t) * 10): float(q) for t, _, q, *_ in rows}}


def round_trips(run):
    """From the moment an order is on its way until the reading it caused is on its way to the controller, µs."""
    out, sent = [], None
    for t, a, b in run['packets']:
        if (a, b) == (4242, 4244):
            sent = t
        elif (a, b) == (4244, 4242) and sent is not None:
            out.append((t - sent) * 1e6)
            sent = None
    return out[5:]  # the first ones come while Rumoca is still starting


def crossing(run):
    """How long after an order set out for the relay it set out again for the plant, µs."""
    out, sent = [], None
    for t, a, b in run['packets']:
        if (a, b) == (4242, 4244):
            sent = t
        elif (a, b) == (4243, 4245) and sent is not None:
            out.append((t - sent) * 1e6)
            sent = None
    return out[5:]


def compare(times=5):
    spread = lambda v: {'median': round(statistics.median(v)), 'most': round(sorted(v)[int(len(v) * .99)]), 'count': len(v)}
    lock = {k: [plain_run('lockstep', 'lockstep', k == 'with', 20) for _ in range(times)] for k in ('without', 'with')}
    one = lock['without'][0]
    upto = range(1, 200)
    same = all(r['level'][i] == one['level'][i] and r['flow'][i] == one['flow'][i]
               for rs in lock.values() for r in rs for i in upto)
    trips = {k: [t for r in rs for t in round_trips(r)] for k, rs in lock.items()}

    def jump(run):
        """The first pass with the full flow: the one that follows the order which answers the jump."""
        return next(i for i in range(45, 70) if run['flow'][i] == 1.0)

    real = {k: [plain_run('realtime', 'realtime', k == 'with', 20) for _ in range(times)] for k in ('without', 'with')}
    hops = [t for r in real['with'] for t in crossing(r)]
    dropped, tries = [], 0
    while len(dropped) < times:
        tries += 1
        assert tries < 8 * times
        r = plain_run('realtime-lost', 'realtime', True, 20, [f'order:{LOST}'])
        # Kept only if the lost order was the one that answers the jump: then no order of a full flow came
        # before it. The relay's log has no flows, so the controller's own file says what order 51 was.
        flows = [float(l.split(',')[4]) for l in open(r['where'] + '/controller.csv').read().splitlines()[1:]]
        if flows[LOST - 1] == 1.0 and flows[LOST - 2] < 0.5:
            dropped.append(r)
    levels = lambda rs, i: [r['level'][i] for r in rs]
    far = {}
    for i in (52, 60, 70, 80, 100, 150, 199):
        far[i / 10] = {'kept': [round(v, 4) for v in levels(real['with'], i)], 'lost': [round(v, 4) for v in levels(dropped, i)],
                       'without': [round(v, 4) for v in levels(real['without'], i)]}
    return {'date': time.strftime('%Y-%m-%d'), 'runs': times, 'lockstep': {k: spread(v) for k, v in trips.items()}, 'same': same,
            'realtime': spread(hops), 'jump': {k: [jump(r) / 10 for r in rs] for k, rs in {**real, 'lost': dropped}.items()},
            'levels': far}


def main():
    runs = None
    if '--code' not in sys.argv:
        subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
        found = find_it()  # first, while the namespace's counters are still at 0
        runs = {**lockstep(), **realtime(), **found, 'compare': compare()}
    sbs.write('lost_order.html', CODE, runs)


if __name__ == '__main__':
    main()
