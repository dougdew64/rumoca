#!/usr/bin/env python3
"""Record what late, doubled, and out-of-turn messages do, and put it in late_message.html, sent_twice.html
and out_of_turn.html with the code of both programs.

    python3 -B record_faults.py                 # record every run again, and copy the code
    python3 -B record_faults.py late            # only one page (or: twice, turn)
    python3 -B record_faults.py [which] --code  # only copy the code again

Every fault is caused on purpose by relay/, as its command line says; record_relay.py tells how the runs are
made (a network of their own, an order every 100 ms) and recorded the lost order. The pictures' runs are under
strace. The levels that a page compares come from runs without strace.

In realtime an order may reach the plant just before its look or just after it. The runs here are of the
commoner kind: the order comes after the look, and waits in the queue for the next one. Each run is repeated
until it is of that kind, and asserts say so.
"""
import re, signal, statistics, subprocess, sys, time

import record_relay as rr   # starts this program again in a network of its own, unless --code
import record_timelines as rt
import record_waits as rw
import side_by_side as sbs
from side_by_side import CTL, LOOP, UDP
from record_relay import ASKS, DOOR, FRAME, WAITS, after, micro, milli

WARNS = ('ctl', CTL + 'main.cpp', 'const long step = static_cast<long>(sensor->step());', 'followed step',
         {'gap': ['const long step', 'if (previous_step >= 0', 'followed step']})
DT = ('ctl', CTL + 'main.cpp', 'const double dt = t - previous_time;', 'controller.update(',
      {'dt': ['const double dt'], 'law': ['controller.update(']})
MEMORY = ('ctl', CTL + 'pi_controller.hpp', 'const double error = setpoint - measurement;', 'integral_ = candidate;',
          {'law': ['const double error', 'const double candidate', 'const double unclamped'],
           'keeps': ['if (!pinned_high', 'integral_ = candidate;']})
LOOK = [('plant', FRAME, 'SimPacingMode::AsFastAsPossible | SimPacingMode::Realtime => {', '}',
         {'loop-look': ['self.drain_udp(']}),
        ('plant', UDP, 'pub fn drain<', 'set_nonblocking(false)',
         {'look': ['set_nonblocking(true)', 'self.socket.recv_from('], 'take': ['handle(']})]
TIMER = ('ctl', CTL + 'periodic_timer.hpp', 'std::int64_t wait() {', 'return (to_ns(now)',
         {'next': ['advance(deadline_, period_);'], 'sleep': ['clock_nanosleep(CLOCK_MONOTONIC']})
LOCK = rw.CODE['lockstep']
RECV = next(b for b in LOCK if 'ssize_t n = 0;' == b[2])
SEND = next(b for b in LOCK if 'pub fn send(' == b[2])
WAIT = [b for b in LOCK if b[2] in ('SimPacingMode::Lockstep => {', 'let Some(n) = udp.recv_blocking(', 'pub fn recv_blocking(')]
GIVES_UP = next(b for b in LOCK if 'No sensor packet' in b[2])
CODE = {
    'late': [rw.RECEIVE, GIVES_UP, rw.HOLD, TIMER, RECV, *WAIT, LOOK[0], rw.STEP, LOOK[1], SEND],
    'twice': [rw.RECEIVE, WARNS, DT, rw.HOLD, RECV, *WAIT, LOOK[0], rw.STEP, LOOK[1], SEND],
    'turn': [rw.RECEIVE, WARNS, DT, MEMORY, rw.HOLD, RECV, LOOK[0], rw.STEP, LOOK[1], SEND],
}
PAGE = {'late': 'late_message.html', 'twice': 'sent_twice.html', 'turn': 'out_of_turn.html'}
SLEEPS = ['wait', 'next', 'sleep']
TAKES = ['loop-look', 'look', 'take']


# ── Runs ────────────────────────────────────────────────────────────────────────────────
class Run(rr.RelayRun):
    """A run under strace, with tcpdump beside it: each order's way from the relay to the plant, and the time
    since the one before."""

    def __init__(self, mode, faults, seconds=8):
        super().__init__('fault', mode, faults, {'TANK_DURATION': str(seconds)})

    def start_plant(self):
        self.out = open(self.dir + '/dump.txt', 'w')
        self.dump = subprocess.Popen(['tcpdump', '-Z', 'root', '-i', 'lo', '-n', '-l', '-ttt', 'udp', 'dst', 'port', '4245'],
                                     cwd=self.dir, stdout=self.out, stderr=open(self.dir + '/dump.err', 'w'))
        while 'listening' not in open(self.dir + '/dump.err').read():
            time.sleep(0.01)
        super().start_plant()

    def end(self):
        super().end()
        rr.stop(self.dump)
        return self

    def told(self):
        r = rr.Told(self.end())
        r.warnings = [l for l in open(self.dir + '/ctl.log').read().split('\n') if l.startswith('Warning')]
        r.gaps = [l for l in open(self.dir + '/dump.txt').read().split('\n') if ' > 127.0.0.1.4245' in l]
        return r


def until(mode, faults, good, seconds=8):
    """Run it until the run is of the kind that the sentences describe."""
    for _ in range(12):
        r = Run(mode, faults, seconds).told()
        if good(r):
            return r
    raise SystemExit(f'{faults}: no run was of the kind that the page describes')


flow = lambda m: float(m['value'].split()[0])
busy = lambda r, who, t, yes, no=(): list(yes) if r.state(who, t) in ('works', 'message') else list(no)


def one_look(r, *orders):
    """Whether the plant took these orders in one look: it sent no reading in between."""
    a, b = min(m['read'] for m in orders), max(m['read'] for m in orders)
    return not any(a < s[1] < b for s in r.sends('plant'))


def usual(r, n):
    """The commoner kind of realtime run: the orders before order n came after a look, and waited for the next."""
    return all(m['read'] and m['read'] - m['left'] > .05 for m in r.orders[n - 8:n - 1])


def ctl_at(r, t):
    """The controller's lines at a time."""
    return {'message': ASKS, 'clock': SLEEPS}.get(r.state('ctl', t), [])


# ── A message comes late ────────────────────────────────────────────────────────────────
def late():
    out = {}
    # 1. Lockstep: order 51 is held back for 300 ms.
    r = until('lockstep', ['--delay order:51:300'], lambda r: flow(r.orders[50]) == 1.0)
    o, n = r.orders[50], r.orders[51]
    back = next(m for m in r.readings if m['at'] > o['read'])
    quick = [m for a, m in zip(r.orders[50:], r.orders[51:]) if m['at'] - a['at'] < .05]
    calm = r.orders[quick[-1]['n']]
    still, looks = r.tank(o['at']), [c for c in r.receives('plant') if 'EAGAIN' in c[3] and o['at'] < c[2] < o['read']]
    assert r.tank(o['read'] - 1e-5) == still and looks and not r.warnings and .29 < o['left'] - o['arrived'] < .31
    assert quick[0]['n'] == n['n'] + 1 and quick == r.orders[quick[0]['n'] - 1:quick[-1]['n']] and calm['at'] - quick[-1]['at'] > .05
    out['lockstep'] = r.scene(o['at'], [
        ('order-leaves', o['at'], ['main-send'], DOOR, WAITS,
         'Lockstep. The level we want has just risen to 1 m, and order 51 is the controller\'s answer: 1 m³/s.',
         'The controller posts an important letter.'),
        ('relay-holds-it', o['arrived'] + 1e-4, ctl_at(r, o['arrived'] + 1e-4), DOOR, ('relay', 'Holds order 51 back for 300 ms, on purpose'),
         'The relay takes the order and keeps it for 300 ms. It would pass any other message on in the meantime, but none comes: in lockstep only one message is ever on its way.',
         'The third house puts the letter on a shelf.'),
        ('all-wait', (o['arrived'] + o['left']) / 2, ASKS, DOOR, ('relay', 'Holds order 51 back for 300 ms, on purpose'),
         f'All three wait. The plant\'s receive has returned with EAGAIN, and Rumoca has asked again. It will do so {len(looks)} times in all. The tank\'s time stands still at {still:.1f} s. So far this is what a lost order looks like.',
         'Both sleep by their doors.', ('plant', looks[0])),
        ('relay-lets-it-go', o['left'], ASKS, DOOR, ('works', 'Sends order 51 on, 300 ms late'),
         'The 300 ms are over, and the relay sends the same 20 bytes on.',
         'The third house posts the letter at last.'),
        ('plant-takes-it', o['read'], ASKS, DOOR, WAITS,
         f'The plant takes the order, and moves the tank from {still:.1f} s to {still + .1:.1f} s with it, as it would have done 300 ms earlier. For the tank no time has passed.',
         'The bell rings. To the plant this is simply the next letter.', ('plant', o['take'])),
        ('controller-hurries', n['at'], ['main-send'], DOOR if r.state('plant', n['at']) == 'message' else [], WAITS,
         f'The controller has its reading, and its next deadline passed long ago. So it does not sleep: order 52 leaves {milli(n["at"] - back["read"])} after the reading came. It sends {len(quick) + 1} orders in this way, one right after the other.',
         'The controller\'s alarm has rung while it slept by the door. It catches up.'),
        ('back-on-its-clock', calm['at'], ['main-send'], DOOR, WAITS,
         f'Order {calm["n"]} waits for its deadline again. The clock on the wall has lost nothing, and neither has the tank: no order is missing, and each was used in its own pass.',
         'Everybody is back in the old rhythm.'),
    ])

    # 2. Realtime: order 50 is held back for 250 ms, and is overtaken by orders 51 and 52.
    def good(r):
        a, b, c = r.orders[49:52]
        return (usual(r, 50) and flow(a) < .5 and flow(b) == flow(c) == 1.0 and a['read'] and c['read'] and c['read'] < a['read']
                and one_look(r, a, c) and not one_look(r, a, b))
    r = until('realtime', ['--delay order:50:250'], good)
    old, first, second, nxt = r.orders[49:53]
    look = after([c for c in r.receives('plant') if 'EAGAIN' in c[3]], old['at'])
    moved = after(r.sends('plant'), old['read'])
    wrong, right = after(r.sends('plant'), first['read']), after(r.sends('plant'), nxt['read'])
    assert look[2] < first['at'] and not r.warnings
    at = next(i for i, l in enumerate(r.gaps) if r.orders[0]['read']) + 48
    order_at_plant = sorted([m for m in r.orders + r.copies if m['left']], key=lambda m: m['left'])
    place = order_at_plant.index(old)
    lines = r.gaps[place - 3:place + 3]
    gap = lambda m: m['left'] - order_at_plant[order_at_plant.index(m) - 1]['left']
    for m, l in zip(order_at_plant[place - 3:place + 3], lines):
        assert abs(float(l.split()[0].split(':')[-1]) - gap(m)) < 3e-3, (l, gap(m))
    shelf = ('relay', 'Holds order 50 back for 250 ms, on purpose')
    out['realtime'] = r.scene(old['at'], [
        ('order-leaves', old['at'], ['main-send'], [], WAITS,
         f'Realtime. The controller sends order 50: {flow(old):.3f} m³/s. It does not know yet that the level we want has risen. So this is an ordinary order, and nothing in it is wrong.',
         'The controller posts an everyday letter.'),
        ('relay-holds-it', old['arrived'] + 1e-4, ctl_at(r, old['arrived'] + 1e-4), [], shelf,
         'The relay keeps it for 250 ms.', 'The third house puts it on a shelf.'),
        ('plant-looks', look[2], ctl_at(r, look[2]), ['loop-look', 'look'], shelf,
         f'The plant looks and finds nothing. It makes its pass with the order before, {flow(r.orders[48]):.3f} m³/s. That order was almost the same, so nobody could see this pass in a plot.',
         'The letterbox is empty, and the pump stays as it is.', ('plant', look)),
        ('newer-one-overtakes', first['left'], ['main-send'], [], ('works', 'Passes order 51 on; order 50 is still here'),
         'Now the controller has read that the level we want is 1 m. Order 51 says 1 m³/s. The relay passes it on at once, although order 50 is still on its shelf.',
         'A newer and important letter goes past the old one.'),
        ('pump-opens', first['read'], ctl_at(r, first['read']), TAKES, shelf,
         'The plant takes order 51, and the pump opens fully.', 'The plant reads the important letter, and opens the pump.', ('plant', first['take'])),
        ('old-one-let-go', old['left'], ctl_at(r, old['left']), [], ('works', 'Sends order 50 on, 250 ms late'),
         f'Order 52 has gone through as well, and it waits in the plant\'s queue. Now the relay lets order 50 go. It lines up behind order 52.',
         'The third house posts the old letter. It falls on top of the newer one.'),
        ('plant-takes-both', old['read'], ctl_at(r, old['read']), TAKES, WAITS,
         'In its next pass the plant takes everything from the queue, in the order of arrival: first order 52, then order 50. Each one replaces the one before. An order does not say when it was written, so the plant can\'t know that the last one is the oldest.',
         'The plant reads both letters, and does what the last one says.', ('plant', second['take']), ('plant', old['take'])),
        ('pump-closes', (old['read'] + moved[1]) / 2, ctl_at(r, moved[1]), ['step'], WAITS,
         f'So the pump goes back from 1 to {flow(old):.3f} m³/s for one pass, while the tank is far too low. Nobody prints a warning.',
         'The plant turns the pump down, because an old letter said so.'),
        ('right-again', nxt['read'], ctl_at(r, nxt['read']), TAKES, WAITS,
         'Order 53 comes as usual, and the pump opens again. The old order had its way for one pass.',
         'The next letter puts it right.', ('plant', nxt['take'])),
        ('in-tcpdump', right[1] + .02, ctl_at(r, right[1] + .02), [], WAITS,
         'How could you find this from outside? tcpdump was running, and wrote down each order on its way to the plant. With -ttt each line begins with the time since the line before. The rhythm is about 100 ms. Then comes a gap of about 200 ms, where order 50 is missing, and later two short ones of about 50 ms, where an order came that had no business there.',
         'Somebody stood in the street with a stopwatch.', ['sudo tcpdump -i lo -n -ttt udp dst port 4245      (six of its lines)', '\n'.join(lines)]),
    ])

    # 3. Realtime: orders 50 and 51 change places.
    def good(r):
        a, b = r.orders[49:51]
        return usual(r, 50) and flow(a) < .5 and flow(b) == 1.0 and a['read'] and b['read'] < a['read'] and one_look(r, a, b)
    r = until('realtime', ['--swap order:50'], good)
    old, new, nxt = r.orders[49:52]
    look = after([c for c in r.receives('plant') if 'EAGAIN' in c[3]], old['at'])
    moved = after(r.sends('plant'), old['read'])
    shelf = ('relay', 'Holds order 50 until order 51 has left, on purpose')
    out['swapped'] = r.scene(old['at'], [
        ('order-leaves', old['at'], ['main-send'], [], WAITS,
         f'Realtime again. Order 50 leaves the controller: {flow(old):.3f} m³/s.', 'The controller posts an everyday letter.'),
        ('relay-holds-it', old['arrived'] + 1e-4, ctl_at(r, old['arrived'] + 1e-4), [], shelf,
         'This time the relay waits for a message, and not for a time: order 50 may go when order 51 has gone.',
         'The third house lets the next letter go first.'),
        ('next-one-leaves', new['at'], ['main-send'], [], shelf,
         'Order 51 leaves the controller: 1 m³/s.', 'The important letter is posted.'),
        ('both-go', old['left'], ctl_at(r, old['left']), [], ('works', 'Sends order 51, and then order 50'),
         f'The relay sends order 51 on, and {micro(old["left"] - new["left"])} later order 50.',
         'Two letters go out, the wrong one first.'),
        ('plant-takes-both', old['read'], ctl_at(r, old['read']), TAKES, WAITS,
         'The plant takes both in one look, and the last one counts. That is order 50. Order 51 did arrive, and it was even in time, but it never reached the pump.',
         'The plant reads both, and does what the last one says.', ('plant', new['take']), ('plant', old['take'])),
        ('pump-stays', (old['read'] + moved[1]) / 2, ctl_at(r, moved[1]), ['step'], WAITS,
         f'The tank moves with {flow(old):.3f} m³/s. To the pump it is as if order 51 had been lost.',
         'The pump stays as it was.'),
        ('pump-opens', nxt['read'], ctl_at(r, nxt['read']), TAKES, WAITS,
         'Order 52 opens the pump, one pass later than order 51 would have.', 'The next letter puts it right.', ('plant', nxt['take'])),
    ])

    # 4. Lockstep: a reading that is held back for longer than the controller's patience.
    run = Run('lockstep', ['--delay reading:50:1200'], 60)
    run.ctl.wait(30)
    time.sleep(0.5)
    r = run.told()
    m = r.readings[49]
    silent = after([c for c in r.receives('ctl') if 'EAGAIN' in c[3]], 0)
    words = open(run.dir + '/ctl.log').read().strip().split('\n')[-1]
    assert r.ended < m['left'] and m['read'] is None and 'No sensor packet' in words
    last = after([c for c in r.receives('plant') if 'EAGAIN' in c[3]], m['left'])
    shelf = ('relay', 'Holds reading 50 back for 1,200 ms, on purpose')
    out['patience'] = r.scene(m['at'], [
        ('reading-leaves', m['at'], ASKS, ['loop-send', 'send'], WAITS,
         'Lockstep once more, and now a reading: number 50, the one which says that the tank has reached 5 s.',
         'The plant posts its answer.'),
        ('relay-holds-it', m['arrived'] + 1e-4, ASKS, DOOR, shelf,
         'The relay keeps it for 1,200 ms. Both programs wait, as they did for the late order.',
         'The third house puts it on a shelf.'),
        ('controller-gives-up', silent[2], ['main-receive', 'recv', 'nothing', 'gives-up'], DOOR, shelf,
         f'After 1 s without a reading the controller prints: “{words}”',
         'The controller has waited long enough.', ('ctl', silent)),
        ('controller-gone', r.ended + .001, [], DOOR, shelf,
         'It ends. The reading is still on its way.', 'The controller leaves its house for good.'),
        ('relay-lets-it-go', m['left'], [], DOOR, ('works', 'Sends reading 50 on, 1,200 ms late'),
         f'{milli(m["left"] - r.ended)} after the controller has gone, the relay sends the reading on. Nobody has port 4242 any more, so Linux throws the message away. (It counts such messages in UdpNoPorts.)',
         'The letter comes to an empty house.'),
        ('plant-waits-on', last[2], [], DOOR, WAITS,
         'The plant waits for an order that nobody will send. The reading was only late, but the run is over.',
         'The plant sleeps by its door.', ('plant', last)),
    ])
    out['lockstep']['date'] = time.strftime('%Y-%m-%d')

    late_kind = lambda r: first_full(r) == 5.2
    out['compare'] = compare('realtime', {
        'none': ([], late_kind),
        'late': (['--delay order:50:250'], lambda r: first_full(r) == 5.2 and r['flow'][53] < .5),
        'swapped': (['--swap order:50'], lambda r: first_full(r) == 5.3)}, (52, 53, 54, 60, 80, 100, 199))
    return out


# ── A message comes twice ───────────────────────────────────────────────────────────────
def ss(run):
    text = subprocess.run(['ss', '-uanp'], capture_output=True, text=True).stdout
    kept = [re.sub(r',pid=\d+,fd=\d+', '', l.rstrip()) for l in text.split('\n') if re.search(r'^State|127.0.0.1:424[25] ', l)]
    return [time.time(), '\n'.join(kept)]


def unread(seen):
    """What ss gives as Recv-Q of the controller's socket."""
    return int(next(l for l in seen[1].split('\n') if re.search(r'127.0.0.1:4242 +127', l)).split()[1])


def twice():
    out = {}
    # 1. Lockstep: order 51 comes twice.
    for _ in range(8):
        run = Run('lockstep', ['--twice order:51'], 10)
        run.after_send(80, 0.05)
        seen = ss(run)
        r = run.told()
        o, n = r.orders[50], r.orders[51]
        if flow(o) == 1.0 and unread(seen) == 960:
            break
    else:
        raise SystemExit('no reading was seen waiting')
    copy = r.copies[0]
    one, two, three = r.readings[50:53]
    asleep = after(r.sleeps('ctl'), one['read'])
    assert o['read'] < one['at'] < copy['read'] < two['at'] < n['at'] < two['read'] and not r.warnings
    assert asleep[1] < two['at'] + .05 and len(r.orders) + 1 == len([m for m in r.readings]), (len(r.orders), len(r.readings))
    far = next(m for m in r.orders if m['at'] > seen[0] - .06)
    waited = [m['read'] - m['arrived'] for m in r.readings[52:80]]
    assert min(waited) > .05
    out['lockstep'] = r.scene(o['at'], [
        ('order-leaves', o['at'], ['main-send'], DOOR, WAITS,
         'Lockstep. Order 51 leaves the controller: 1 m³/s. It is sent once.', 'The controller posts one letter.'),
        ('relay-sends-two', copy['left'], ctl_at(r, copy['left']), DOOR, ('works', 'Sends order 51 twice, on purpose'),
         f'The relay sends it on, and {micro(copy["left"] - o["left"])} later the same 20 bytes again.',
         'The third house copies the letter, and posts both.'),
        ('plant-takes-one', o['read'], ctl_at(r, o['read']), DOOR, WAITS,
         'The plant takes one message out of the queue, and makes one pass, as always.', 'The bell rings. The plant takes one letter and goes to work.', ('plant', o['take'])),
        ('plant-takes-the-copy', copy['read'], ctl_at(r, copy['read']), DOOR, WAITS,
         'It asks for the next message, and the copy is there already. An order has no number. So to the plant this is the next order, and it makes another pass. The controller has not asked for this one.',
         'There is another letter at the door. The plant goes to work again.', ('plant', copy['take'])),
        ('second-reading', two['arrived'] + 2e-4, ctl_at(r, two['arrived'] + 2e-4), DOOR, WAITS,
         f'Two passes, two readings. The controller took the first one, for {rt.reading(one["send"][4])[1]:.1f} s, and sleeps until its deadline. The second one, for {rt.reading(two["send"][4])[1]:.1f} s, lies in its queue.',
         'Two answers come back. The controller is busy with the first. The second stays in the letterbox.'),
        ('controller-takes-an-old-one', two['read'], ASKS + ['gap'], ctl_plant(r, two['read']), WAITS,
         f'Order 52 has gone, and the controller asks for the next reading. It gets the one that has waited for {milli(two["read"] - two["arrived"])}. Its number is the next one, so there is nothing to warn about.',
         'The controller takes out the letter that has lain there all night.', ('ctl', two['take'])),
        ('another-waits', three['arrived'] + .03, ctl_at(r, three['arrived'] + .03), DOOR, WAITS,
         f'Meanwhile the plant has answered order 52, and that reading for {rt.reading(three["send"][4])[1]:.1f} s waits now. One comes and one goes in each pass, so the queue never gets empty. From here on the controller always answers a reading that is one pass old.',
         'There is always one letter in the box, and the controller always reads yesterday\'s.'),
        ('much-later', seen[0], ctl_at(r, seen[0]), DOOR, WAITS,
         f'{seen[0] - o["at"]:.1f} s later, and still so. ss shows it: Recv-Q of port 4242 is 960, the room that one small message takes up in Linux\'s memory. In lockstep it should be 0 at nearly every moment. One copy of one order did this, and nothing in the two programs will ever undo it.',
         'Still one letter in the box.', ['ss -uanp      (the lines of ports 4242 and 4245)', seen[1]]),
    ])

    # 2. Realtime: the same order twice.
    def good(r):
        o, c = r.orders[50], r.copies[0]
        return usual(r, 51) and flow(o) == 1.0 and one_look(r, o, c)
    r = until('realtime', ['--twice order:51'], good)
    o, copy, n = r.orders[50], r.copies[0], r.orders[51]
    moved = after(r.sends('plant'), copy['read'])
    heard = next(m for m in r.readings if m['at'] == moved[1])
    assert not r.warnings
    out['realtime'] = r.scene(o['at'], [
        ('order-leaves', o['at'], ['main-send'], [], WAITS, 'The same in realtime. Order 51 leaves the controller once.', 'The controller posts one letter.'),
        ('relay-sends-two', copy['left'], ctl_at(r, copy['left']), [], ('works', 'Sends order 51 twice, on purpose'),
         'The relay sends it on twice. The plant is asleep until its next pass, so both wait in its queue.', 'Two equal letters lie in the plant\'s box.'),
        ('plant-takes-both', copy['read'], ctl_at(r, copy['read']), TAKES, WAITS,
         'The plant wakes by its clock, and takes everything that has come: the order, and then the copy. The copy replaces an order that says the same.',
         'The plant reads both. They say the same.', ('plant', o['take']), ('plant', copy['take'])),
        ('one-pass', (copy['read'] + moved[1]) / 2, ctl_at(r, moved[1]), ['step'], WAITS,
         'Then it makes one pass, because in realtime the clock decides how many passes there are, and not the number of orders.',
         'It goes to work once.'),
        ('one-reading', heard['arrived'] + 1e-4, ctl_at(r, heard['arrived'] + 1e-4), [], WAITS,
         'One pass, one reading. The copy has left no trace, except in the relay\'s log and in tcpdump\'s.', 'One answer goes back.'),
        ('next-order', n['read'], ctl_at(r, n['read']), TAKES, WAITS, 'Order 52 is taken in its turn, and the run goes on as if nothing had happened.', 'The letters go on.'),
    ])

    # 3. Realtime: a reading twice.
    def good(r):
        m, c = r.readings[49], r.copies[0]
        return usual(r, 51) and m['read'] and c['read'] and r.readings[50]['read'] and r.orders[50]['at'] < c['read'] < r.orders[51]['at']
    r = until('realtime', ['--twice reading:50'], good)
    m, copy, later = r.readings[49], r.copies[0], r.readings[50]
    a, b = r.orders[50], r.orders[51]
    assert r.warnings == ['Warning: step 49 followed step 49'] and later['arrived'] < copy['read'] and b['at'] < later['read']
    out['reading'] = r.scene(m['at'], [
        ('reading-leaves', m['at'], ctl_at(r, m['at']), ['loop-send', 'send'], WAITS,
         'Now a reading, in realtime: the plant sends number 50 once.', 'The plant posts one answer.'),
        ('relay-sends-two', copy['left'], ctl_at(r, copy['left']), [], ('works', 'Sends reading 50 twice, on purpose'),
         'The relay sends it on twice.', 'The third house copies it.'),
        ('controller-takes-one', m['read'], ASKS, [], WAITS,
         'The controller takes one of them, works out order 51, and sleeps until its deadline. The copy stays in the queue.',
         'The controller takes one letter and sits down to answer it.', ('ctl', m['take'])),
        ('takes-the-copy', copy['read'], ASKS + ['gap', 'dt'], [], WAITS,
         f'Order 51 has gone. The controller asks for the next reading and gets the copy. A reading has a number, and so the controller notices. It prints: “{r.warnings[0]}” (It counts the steps from 0.)',
         'The same letter again. The controller says so aloud.', ('ctl', copy['take'])),
        ('answers-it-all-the-same', (copy['read'] + b['at']) / 2, SLEEPS, [], WAITS,
         'But it only warns. It works out an answer to the copy too. For its control law no time has passed since the last reading, so its memory does not grow. But the answer takes up a whole deadline, and the newest reading has been waiting since before the copy was taken.',
         'And then it answers the letter a second time, while the next one lies in the box.'),
        ('one-behind', later['read'], ASKS, [], WAITS,
         f'Only now does it take reading 51, {milli(later["read"] - later["arrived"])} after that came. In the passes before the copy a reading waited for {milli(r.readings[47]["read"] - r.readings[47]["arrived"])}. The controller is one pass further behind than before.',
         'The controller is a day behind with its letters.', ('ctl', later['take'])),
    ])
    out['lockstep']['date'] = time.strftime('%Y-%m-%d')
    out['compare'] = {
        'lockstep': compare('lockstep', {'none': ([], None), 'twice': (['--twice order:51'], None)}, (51, 55, 56, 60, 70, 80, 100, 199)),
        'realtime': compare('realtime', {'none': ([], lambda r: first_full(r) == 5.2), 'twice': (['--twice reading:50'], lambda r: first_full(r) == 5.2)},
                            (52, 60, 70, 80, 100, 199))}
    return out


def ctl_plant(r, t):
    return DOOR if r.state('plant', t) == 'message' else []


# ── A reading goes missing, or comes out of turn ────────────────────────────────────────
def memory(where):
    """What the controller remembers: its control law worked out again from its own file, and checked against
    the orders it sent. Each row: the reading's time, dt, the error, the order, and the memory afterwards."""
    rows = [l.split(',') for l in open(where + '/controller.csv').read().split('\n')[1:] if l]
    kept, before, out = 0.0, 0.0, []
    for row, after_it in zip(rows, rows[1:]):
        t, wanted, level = float(row[0]), float(row[2]), float(row[3])
        dt, error = t - before, wanted - level
        grown = kept + .4 * error * dt
        u = 2 * error + grown
        if not (u > 1 and error > 0) and not (u < 0 and error < 0):
            kept = grown
        order = min(1, max(0, u))
        assert abs(order - float(after_it[4])) < 1e-4, (row, order, after_it)
        before = t
        out.append((t, dt, error, order, kept))
    return out


def turn():
    out = {}
    # 1. Reading 50 is lost.
    good = lambda r: usual(r, 50) and r.orders[49]['at'] < r.readings[50]['arrived'] and flow(r.orders[50]) == 1.0
    r = until('realtime', ['reading:50'], good)
    m, nxt, o = r.readings[49], r.readings[50], r.orders[50]
    asks = after(r.receives('ctl'), m['arrived'])
    assert r.warnings == ['Warning: step 50 followed step 48'] and nxt['read'] < o['at'] and asks[1] < nxt['arrived'] and m['read'] is None
    gap = o['at'] - r.orders[49]['at']
    assert abs(gap - .1) < .01
    used = after(r.sends('plant'), o['read'])
    out['lost'] = r.scene(m['at'], [
        ('reading-leaves', m['at'], ctl_at(r, m['at']), ['loop-send', 'send'], WAITS,
         'Realtime. The plant sends reading 50, the first one which says that the tank has reached 5 s. At that moment the level we want rises to 1 m.',
         'The plant posts an important answer.'),
        ('relay-loses-it', m['arrived'] + 1e-5, ctl_at(r, m['arrived'] + 1e-5), [], ('works', 'Loses reading 50, on purpose'),
         'The relay does not send it on.', 'The third house keeps it.'),
        ('controller-waits', asks[1] + 1e-3, ASKS, [], WAITS,
         'The controller has sent order 50, and asks for the next reading. Nothing has come. So it sleeps in its receive. In realtime the plant does not wait for it, and goes on making passes.',
         'The controller sleeps by its door.'),
        ('next-one-comes', nxt['read'], ASKS + ['gap', 'dt'], [], WAITS,
         f'The next reading comes, and its number is not the next one. The controller prints: “{r.warnings[0]}” (It counts the steps from 0.) Here a program notices a loss, because readings are numbered.',
         'The next letter has number 51. The controller says aloud that one is missing.', ('ctl', nxt['take'])),
        ('uses-it', (nxt['read'] + o['at']) / 2, SLEEPS, [], WAITS,
         'It works out its order from the newest level, as always. For its memory it needs the time since the last reading. It takes that from the two readings, so it counts 0.2 s and not 0.1 s. Nothing has to be repaired.',
         'It answers the letter that it has. The letter says what day it is, so the controller knows how long the silence was.'),
        ('order-in-time', o['at'], ['main-send'], [], WAITS,
         f'Order 51 even leaves at its usual deadline, {milli(gap)} after order 50. In this run a reading used to lie in the queue for a while before the controller took it, so there was time to spare.',
         'The answer goes out at the usual hour.'),
        ('pump-opens', o['read'], ctl_at(r, o['read']), TAKES, WAITS,
         'The plant takes it, and the pump opens fully. That is the same pass as in the runs without a fault.', 'The plant opens the pump.', ('plant', o['take'])),
    ])

    # 2. Readings 50 and 51 change places.
    def good(r):
        a, b = r.readings[49:51]
        return usual(r, 50) and a['read'] and b['read'] and len(r.warnings) == 3 and flow(r.orders[50]) == 1.0
    r = until('realtime', ['--swap reading:50'], good)
    old, new = r.readings[49:51]
    o, n = r.orders[50], r.orders[51]
    assert new['read'] < o['at'] < old['read'] < n['at']
    shelf = ('relay', 'Holds reading 50 until reading 51 has left, on purpose')
    out['swapped'] = r.scene(old['at'], [
        ('reading-leaves', old['at'], ctl_at(r, old['at']), ['loop-send', 'send'], WAITS, 'Reading 50 leaves the plant.', 'The plant posts an answer.'),
        ('relay-holds-it', old['arrived'] + 1e-4, ctl_at(r, old['arrived'] + 1e-4), [], shelf,
         'The relay keeps it until the next one has gone.', 'The third house lets the next letter go first.'),
        ('both-go', old['left'], ctl_at(r, old['left']), [], ('works', 'Sends reading 51, and then reading 50'),
         'Reading 51 comes, and the relay sends both on, the newer one first.', 'Two letters go out, the newer one first.'),
        ('takes-the-newer', new['read'], ASKS + ['gap', 'dt'], [], WAITS,
         f'The controller takes reading 51 and prints: “{r.warnings[0]}” It answers with order 51, and sleeps until its deadline.',
         'The controller answers the newer letter, and says that one is missing.', ('ctl', new['take'])),
        ('takes-the-older', old['read'], ASKS + ['gap', 'dt'], [], WAITS,
         f'Then it takes reading 50 and prints: “{r.warnings[1]}” Now it could know that this one is old. It uses it all the same.',
         'Then it reads the older one, and says that the numbers run backwards.', ('ctl', old['take'])),
        ('time-runs-back', (old['read'] + n['at']) / 2, SLEEPS, [], WAITS,
         'It works out the time since the last reading: minus 0.1 s. With the next reading it will count plus 0.2 s. Here the error hardly changes between the two, and the controller does not touch its memory anyway while the pump is fully open. So nothing bad comes of it.',
         'It is yesterday again, and then suddenly tomorrow. This time no harm is done.'),
        ('order-from-an-old-level', n['at'], ['main-send'], [], WAITS,
         f'Order 52 answers the older level: {n["value"]}. That is what the newer one would have given too.',
         'The answer is the same.'),
    ])

    # 3. Reading 50 comes 1.2 s late.
    def good(r):
        m = r.readings[49]
        return usual(r, 50) and m['read'] and len(r.warnings) == 3 and r.warnings[1].startswith('Warning: step 49 followed step 6')
    r = until('realtime', ['--delay reading:50:1200'], good, 20)
    m = r.readings[49]
    o = after([x['send'] for x in r.orders], m['read'])
    o = next(x for x in r.orders if x['send'] is o)
    before, then = r.orders[o['n'] - 2], r.orders[o['n']]
    nxt = next(x for x in r.readings if x['read'] and x['read'] > m['read'] + .01)
    table = memory(r.run.dir)
    i = next(i for i, row in enumerate(table) if row[1] < 0)
    assert abs(table[i][1] + table[i + 1][1] - .1) < 1e-6 and table[i][4] == table[i - 1][4] and flow(o) == 1.0 and flow(before) < .8
    jump, usual_growth = table[i + 1][4] - table[i][4], table[i + 1][2] * .4 * .1
    top = max(rt.reading(x['send'][4])[2] for x in r.readings)
    assert top > 1.003
    words = '   reading of     dt        error      order    memory\n' + '\n'.join(
        f'{t:8.1f} s {dt:+8.1f} s {e:8.3f} m {u:8.3f} {k:9.4f}' for t, dt, e, u, k in table[i - 3:i + 4])
    shelf = ('relay', 'Holds reading 50 back for 1,200 ms, on purpose')
    out['late'] = r.scene(m['at'], [
        ('reading-leaves', m['at'], ctl_at(r, m['at']), ['loop-send', 'send'], WAITS, 'Reading 50 leaves the plant once more.', 'The plant posts an answer.'),
        ('relay-holds-it', m['arrived'] + 1e-4, ctl_at(r, m['arrived'] + 1e-4), [], shelf,
         'The relay keeps it for 1,200 ms, and passes all the others on.', 'The third house puts it on a shelf, and forgets it there.'),
        ('others-pass', (m['arrived'] + m['left']) / 2, ctl_at(r, (m['arrived'] + m['left']) / 2), [], shelf,
         'For more than a second all goes well. The controller has warned once that a reading is missing, and the level rises.',
         'The other letters come as usual.'),
        ('relay-lets-it-go', m['left'], ctl_at(r, m['left']), [], ('works', 'Sends reading 50 on, 1,200 ms late'),
         'Now the old reading goes to the controller.', 'Somebody finds the old letter, and posts it.'),
        ('controller-takes-it', m['read'], ASKS + ['gap', 'dt'], [], WAITS,
         f'The controller takes it and prints: “{r.warnings[1]}” It says that the level is {m["value"]}. In truth the tank is at {[x for x in r.readings if x["at"] < m["read"]][-1]["value"]} by now.',
         'The controller reads the old letter as if it had come from today.', ('ctl', m['take'])),
        ('answers-the-past', o['at'], ['main-send'], [], WAITS,
         f'It answers a level that is long gone. The order jumps from {before["value"]} to {o["value"]}, and with the next one it is back at {then["value"]}. This pulse lasts one pass.',
         'It answers a letter about a day that is over.'),
        ('time-counted-twice', nxt['read'] + 2e-5, ['dt', 'law', 'keeps'], [], WAITS,
         f'The lasting harm comes with the next reading. The last time that the controller knows is now 5.0 s. So for its memory {table[i + 1][1]:.1f} s seem to have passed, and not 0.1 s. The memory adds up error times time, and here it grows by {jump:.3f} in one step, in place of about {usual_growth:.3f}. But only the last 0.1 s was new. About half of the rest had been counted already, and the other half had been left out on purpose, because the pump was fully open then.',
         'The next letter is from today. So the controller believes that it has waited for more than a second, and counts that time once more.',
         ['The control law, worked out again from controller.csv', words]),
        ('too-high', max(r.readings, key=lambda x: rt.reading(x['send'][4])[2])['at'], ctl_at(r, max(r.readings, key=lambda x: rt.reading(x['send'][4])[2])['at']), ['loop-send', 'send'], WAITS,
         f'The memory is too large now, and the controller gives a little too much water for a long time. The level rises to {top:.4f} m, above the 1 m that we want. In the run without a fault it comes up from below and never passes 1 m in these 20 s. One reading did this, and it was not even wrong: it was late.',
         'And for a long time it pours a little too much.'),
    ])
    out['lost']['date'] = time.strftime('%Y-%m-%d')
    same = lambda r: first_full(r) == 5.2
    out['compare'] = compare('realtime', {
        'none': ([], same), 'lost': (['reading:50'], same), 'swapped': (['--swap reading:50'], same), 'late': (['--delay reading:50:1200'], same)},
        (52, 60, 65, 70, 80, 100, 120, 199))
    return out


# ── Levels, from runs that nothing traces ───────────────────────────────────────────────
def first_full(run):
    return next((i for i in range(45, 70) if run['flow'][i] == 1.0), 0) / 10


def compare(mode, kinds, passes, times=3):
    """For each kind of run, `times` runs: the middle level at the end of each pass, and how far apart they were."""
    out = {'runs': times, 'at': [i / 10 for i in passes], 'kinds': {}}
    for name, (faults, good) in kinds.items():
        kept, tries = [], 0
        while len(kept) < times:
            tries += 1
            assert tries < 10 * times, (name, 'no run was of the kind described')
            r = rr.plain_run('compare', mode, True, 20, faults)
            if not good or good(r):
                kept.append(r)
        levels = [[r['level'][i] for r in kept] for i in passes]
        out['kinds'][name] = {'level': [round(statistics.median(v), 4) for v in levels],
                              'apart': round(max(max(v) - min(v) for v in levels), 4), 'tries': tries,
                              'highest': round(statistics.median(max(r['level'].values()) for r in kept), 4)}
    return out


def main():
    which = [a for a in sys.argv[1:] if a in PAGE] or list(PAGE)
    if '--code' not in sys.argv:
        subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    for page in which:
        sbs.write(PAGE[page], CODE[page], None if '--code' in sys.argv else {'late': late, 'twice': twice, 'turn': turn}[page]())


if __name__ == '__main__':
    main()
