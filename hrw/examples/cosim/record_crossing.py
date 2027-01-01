#!/usr/bin/env python3
"""Record one run in which a message crosses, is sent to nobody, and waits in a queue, and put it in
crossing.html with the code of both programs.

    python3 -B record_crossing.py          # record the run again, and copy the code
    python3 -B record_crossing.py --code   # only copy the code again

One run of the real controller and the real Rumoca, in lockstep, an order every 100 ms, both under
strace (record_timelines.py runs them). The controller starts first. Later the plant is stopped with
SIGSTOP for more than a third of a second and then goes on. Three times `ss` lists the two sockets.

When a message reaches the queue is not recorded: strace sees the calls, and `ss` what is there when
it looks. What the page says about a time, a size or a value is from this run.
"""
import json, os, re, signal, subprocess, sys, time

import record_timelines as rt

HERE = os.path.dirname(os.path.abspath(__file__))
PAGE = HERE + '/crossing.html'
ROOT = os.path.normpath(HERE + '/../../..')
SS = ['ss', '-uanp', 'sport = :4242 or sport = :4244']
rt.CALLS = 'trace=socket,bind,connect,recvfrom,sendto,clock_nanosleep,exit_group'

# ── The code ────────────────────────────────────────────────────────────────────────────
CTL = 'hrw/examples/cosim/tank-level/controller/'
LOOP = 'crates/rumoca-sim/src/scheduled_sim/executor.rs'
UDP = 'crates/rumoca-transport-udp/src/lib.rs'
# (whose, file, the text that the first line and the last line hold, {part: texts its lines hold}).
# The last line is the first one, from the first line on, that holds its text.
BLOCKS = [
    ('ctl', CTL + 'main.cpp', 'const auto received =', 'stop_requested);',
     {'main-receive': ['const auto received =', 'socket.receive(', 'stop_requested);']}),
    ('ctl', CTL + 'main.cpp', 'std::this_thread::sleep_for(std::chrono::milliseconds(20));', 'continue;',
     {'pause': ['sleep_for'], 'send-again': ['socket.send(']}),
    ('ctl', CTL + 'main.cpp', '// Paced: hold the command', 'socket.send(',
     {'wait': ['timer->wait()'], 'main-send': ['socket.send(']}),
    ('ctl', CTL + 'udp_socket.hpp', 'fd_ = ::socket(', 'if (::connect(',
     {'open': ['::socket(', '::bind('], 'connect': ['::connect(']}),
    ('ctl', CTL + 'udp_socket.hpp', 'void send(std::span', 'refused_ = true;',
     {'send': ['::send(']}),
    ('ctl', CTL + 'udp_socket.hpp', 'ssize_t n = 0;', 'fail("recv");',
     {'recv': ['::recv('], 'refused': ['errno == ECONNREFUSED', 'refused_ = true;', 'return std::nullopt;']}),
    ('plant', LOOP, 'SimPacingMode::Lockstep => {', 'return self.idle_without_packet',
     {'loop-wait': ['self.wait_for_command(']}),
    ('plant', LOOP + ' fn run_one_frame(', 'self.apply_model_inputs(state, session, engine, input_runtime)?;', 'self.emit_payloads(',
     {'step': ['self.apply_model_inputs(', 'advance_session_to('], 'loop-send': ['self.emit_payloads(']}),
    ('plant', LOOP, 'let Some(n) = udp.recv_blocking(', 'Ok(true)',
     {'loop-wait': ['udp.recv_blocking('], 'unpack': ['apply_fb_datagram(']}),
    ('plant', LOOP, 'let bytes = fb.pack.pack(&frame);', 'udp.send(&bytes);',
     {'loop-send': ['fb.pack.pack(', 'udp.send(']}),
    ('plant', UDP, 'pub fn bind(', 'set_read_timeout(',
     {'open': ['UdpSocket::bind('], 'timeout': ['set_read_timeout(']}),
    ('plant', UDP, 'pub fn recv_blocking(', 'self.socket.recv_from(',
     {'recv': ['self.socket.recv_from(']}),
    ('plant', UDP, 'pub fn send(', 'self.socket.send_to(',
     {'send': ['self.socket.send_to(']}),
]


def code():
    out = []
    for who, file, first, last, parts in BLOCKS:
        file, _, inside = file.partition(' ')  # for a text found twice, the function that holds it
        lines = open(f'{ROOT}/{file}').read().split('\n')
        begin = next(i for i, line in enumerate(lines) if inside in line)
        at = [i for i, line in enumerate(lines) if first in line and i >= begin]
        assert len(at) == 1 or inside, (file, first, at)
        end = next(i for i in range(at[0], len(lines)) if last in lines[i])
        shown = lines[at[0]:end + 1]
        named = [next((p for p, texts in parts.items() if any(t in line for t in texts)), None) for line in shown]
        # In receive(), two returns are of a timeout; only the one after ECONNREFUSED is the note's.
        if 'refused' in parts:
            note = next(i for i, line in enumerate(shown) if 'errno == ECONNREFUSED' in line)
            named = [None if p == 'refused' and i < note else p for i, p in enumerate(named)]
        assert set(parts) <= set(named), (file, first, parts, named)
        out.append({'who': who, 'file': file, 'first': at[0] + 1, 'lines': shown, 'parts': named})
    return out


# ── The run ─────────────────────────────────────────────────────────────────────────────
def record():
    looks = []

    def look():
        before = time.time()
        said = subprocess.run(SS, capture_output=True, text=True, check=True).stdout
        looks.append([before, time.time(), '\n'.join(line.rstrip() for line in said.rstrip().split('\n'))])

    run = rt.Run('crossing', first='controller', env=dict(rt.P100, TANK_DURATION='1.5'))
    look()  # Rumoca has been started, and has no socket yet
    while 'htons(4244)' not in run.trace('plant'):
        time.sleep(0.002)
    sent = run.trace('ctl').count('sendto(')
    run.after_send(sent + 5, 0.03)
    run.signal('plant', signal.SIGSTOP, 'stopped')
    time.sleep(0.01)
    look()
    run.after_send(sent + 6, 0.02)
    look()
    run.after_send(sent + 6, 0.28)
    run.signal('plant', signal.SIGCONT, 'goes on')
    return run.end(), looks


def read(run):
    """The calls of each program's main thread: [name, start, end, result, the text of the call]."""
    out = {}
    for who in ('ctl', 'plant'):
        traced = list(rt.calls(run.trace(who)))
        # The thread that opens the socket of this program's port is the one that uses it.
        thread, fd = next((t, re.match(r'bind\((\d+)', c)[1]) for t, _, c, _ in traced
                          if c.startswith('bind(') and ('htons(4242)' if who == 'ctl' else 'htons(4244)') in c)
        out[who] = []
        for t, at, call, took in traced:
            name = call.split('(')[0]
            if t != thread or not (name == 'clock_nanosleep' or call.startswith((f'{name}({fd},', f'{name}({fd} '))):
                continue
            out[who].append([name, at, at + took, call.rsplit(') = ', 1)[-1], call])
    return out


def moments(run, looks):
    calls = read(run)
    ctl, plant = calls['ctl'], calls['plant']
    stop, go = (t for t, _, _ in run.events)
    sends = lambda who: [c for c in calls[who] if c[0] == 'sendto']
    took = lambda who: [c for c in calls[who] if c[0] == 'recvfrom' and c[3][0].isdigit()]
    after = lambda found, t: next(c for c in found if c[1] >= t)
    ended = lambda found, t: next(c for c in found if c[2] >= t)
    opened = next(c for c in plant if c[0] == 'bind')
    bytes_of = lambda call: rt.payload(call[4]).hex(' ')
    micro = lambda s: f'{s * 1e6:.0f} µs'

    def state(who, t):
        if who == 'plant' and t < opened[1]:
            return 'starting'
        if who == 'plant' and stop <= t < go:
            return 'stopped'
        inside = next((c for c in calls[who] if c[1] <= t < c[2]), None)
        return {'clock_nanosleep': 'clock', 'recvfrom': 'message'}.get(inside and inside[0], 'works')

    # An order or a reading is in the queue, or on its way there, from its send to the end of the receive
    # that took it out. One sent before the plant's socket is open reaches no queue.
    messages = []
    for who, other in (('ctl', 'plant'), ('plant', 'ctl')):
        kept = [c for c in sends(who) if who == 'plant' or c[1] > opened[2]]
        for s, r in zip(kept, took(other)):
            assert bytes_of(s) == bytes_of(r) and s[1] < r[2], (s, r)
            value = f'{rt.inflow(s[4]):.3f} m³/s' if who == 'ctl' else f'{rt.reading(s[4])[2]:.4f} m'
            messages.append({'from': who, 'at': s[1], 'read': r[2], 'bytes': bytes_of(s), 'value': value})

    def scene(zero, rows):
        out = []
        for name, t, parts_ctl, parts_plant, say, letters, *more in rows:
            there = [m for m in messages if m['at'] <= t < m['read']]
            out.append({'name': name, 'at': round((t - zero) * 1e3, 3), 'say': say, 'letters': letters,
                        'ctl': state('ctl', t), 'plant': state('plant', t),
                        'lit': {'ctl': parts_ctl, 'plant': parts_plant},
                        'sockets': {'ctl': True, 'plant': t >= opened[1]},
                        'queue': [{k: m[k] for k in ('from', 'value')} for m in there],
                        **(more[0] if more else {})})
        assert [m['at'] for m in out] == sorted(m['at'] for m in out), [(m['name'], m['at']) for m in out]
        return out

    LAST = 'The last four bytes are the flow, as a 32-bit number.'
    shows = lambda c, words: {'message': {'bytes': bytes_of(c), 'words': words}}
    out = {}

    # 1. An ordinary crossing: the third order that the plant took, both programs asleep before it.
    third = [m for m in messages if m['from'] == 'ctl'][2]
    order = next(c for c in sends('ctl') if c[1] == third['at'])
    taken = next(c for c in took('plant') if c[2] == third['read'])
    reading = after(sends('plant'), taken[2])
    heard = ended(took('ctl'), reading[1])
    again = after([c for c in ctl if c[0] == 'clock_nanosleep'], heard[2])
    flow, (_, t, level) = rt.inflow(order[4]), rt.reading(reading[4])
    assert state('ctl', order[1] - .001) == 'clock' and state('plant', order[1] - .001) == 'message'
    assert state('plant', again[1] + .001) == 'message'
    back = after([c for c in plant if c[0] == 'recvfrom'], reading[1])
    settled = max(again[1], back[1]) + 1e-6
    out['crosses'] = {'moments': scene(order[1], [
        ('both-asleep', order[1] - .001, ['wait'], ['loop-wait', 'recv'],
         'Both programs are asleep, each inside a call to Linux. The controller waits for a time, its next deadline. The plant waits for a message.',
         'The controller sleeps by its alarm clock. The plant sleeps by its door.'),
        ('order-leaves', order[1], ['main-send', 'send'], ['loop-wait', 'recv'],
         f'The controller hands Linux an order of {len(rt.payload(order[4]))} bytes. The address on it was fixed earlier, by connect(): port 4244. Linux puts a copy in the queue of the socket that has that port.',
         'The controller posts a letter. The port is part of the address on it, and the letterbox is the plant\'s.',
         shows(order, f'The order, as it was sent. {LAST}')),
        ('plant-wakes', taken[2], ['main-receive', 'recv'] if state('ctl', taken[2]) == 'message' else ['main-receive'] if order[2] < taken[2] else ['main-send', 'send'], ['loop-wait', 'recv'],
         f'{micro(taken[2] - order[1])} after the controller\'s call began, the plant\'s call returns. Linux has copied the order into the plant\'s own memory, and taken it out of the queue.',
         'The bell wakes the plant. It takes the letter out, and the letterbox is empty again.',
         shows(taken, 'The same bytes, as the plant received them.')),
        ('plant-works', (taken[2] + reading[1]) / 2, ['main-receive', 'recv'], ['unpack', 'step'],
         f'No message moves now. Rumoca checks the size, unpacks the flow, {flow:.3f} m³/s, gives it to the model as q_in, and advances the tank by 0.1 s.',
         'The plant is at its desk. The controller has gone to sleep by its own door.'),
        ('reading-leaves', reading[1], ['main-receive', 'recv'], ['loop-send', 'send'],
         f'The plant hands Linux a reading of {len(rt.payload(reading[4]))} bytes: the step\'s number, the tank\'s time {t:.1f} s and the level {level:.4f} m. It goes to port 4242, the controller\'s.',
         'The plant posts a letter of its own, to the other house.',
         shows(reading, 'The reading. Its last twelve bytes are the step, the time and the level.')),
        ('controller-wakes', heard[2], ['main-receive', 'recv'], ['loop-send', 'send'] if state('plant', heard[2]) == 'works' else ['loop-wait', 'recv'],
         f'{micro(heard[2] - reading[1])} after the plant\'s call began, the controller\'s call returns with the reading. The round trip took {micro(heard[2] - order[1])}.',
         'The bell wakes the controller.'),
        ('both-asleep-again', settled, ['wait'], ['loop-wait', 'recv'],
         'The controller has worked out the next order, and holds it until the next deadline. The plant is back in its call. Both are asleep, and both queues are empty.',
         'The controller is by its alarm clock, with a letter ready. The plant is by its door.'),
    ])}

    # 2. Nobody there: the first order of all.
    lost = [c for c in sends('ctl') if c[1] < opened[1]]
    assert len(lost) > 2 and len(sends('ctl')) - len(lost) >= 10
    first = lost[0]
    note = after([c for c in ctl if c[0] == 'recvfrom'], first[1])
    assert 'ECONNREFUSED' in note[3] and all(
        'ECONNREFUSED' in after([c for c in ctl if c[0] == 'recvfrom'], c[1])[3] for c in lost)
    rest = after([c for c in ctl if c[0] == 'clock_nanosleep'], note[1])
    kept = next(c for c in sends('ctl') if c[1] > opened[2])
    got, answer = took('plant')[0], took('ctl')[0]
    assert first[3].startswith('20') and looks[0][1] < opened[1] and looks[0][2].count('\n') == 1
    early = (looks[0][0] + looks[0][1]) / 2
    joined = next(c for c in ctl if c[0] == 'connect')
    out['nobody'] = {'moments': scene(first[1], [
        ('controller-opens', joined[2], ['open', 'connect'], [],
         'The controller starts first. It asks Linux for a socket, and for port 4242. Then it names the address it will send to. Nothing has been sent, and nobody has checked that address.',
         'The controller puts up its letterbox, and writes down the other house\'s address.'),
        ('order-to-nobody', first[1], ['main-send', 'send'], [],
         'It sends its first order. No socket has port 4244, so there is no queue to put it in, and Linux throws it away. The call still returns 20, as if all were well.',
         'The letter goes to an address with no letterbox. Linux throws it away.',
         shows(first, 'The first order: a flow of zero. These 20 bytes reach no one.')),
        ('the-note', note[2], ['main-receive', 'recv', 'refused'], [],
         'The next receive returns at once, with an error: ECONNREFUSED. Linux kept the error for the controller\'s socket, because connect() had tied that socket to one address.',
         'A note waits for the sender: nobody is here.'),
        ('a-pause', rest[1] + .005, ['pause'], [],
         'The controller sleeps for 20 ms, and will send the same order again. It does this each time the error comes back.',
         'The controller sleeps a little by its alarm clock.'),
        ('one-socket', early, ['pause'], [],
         'This is what ss listed while the controller went round this loop. There is one socket, port 4242. Nobody has port 4244.',
         'There is one letterbox in the street.', {'ss': looks[0][2]}),
        ('plant-opens', opened[2], ['pause'], ['open', 'timeout'],
         f'Rumoca opens its socket, and gets port 4244. From now on there is a queue. {len(lost)} orders were thrown away before this, and nothing brings them back.',
         'The plant puts up its letterbox.'),
        ('order-kept', kept[1], ['send-again', 'send'], ['loop-wait', 'recv'] if state('plant', kept[1]) == 'message' else [],
         'The controller sends the same order once more. This time Linux finds a socket with port 4244.',
         'The same words, in a new letter. This one is kept.'),
        ('plant-takes-it', got[2], ['main-receive', 'recv'], ['loop-wait', 'recv'],
         'The plant\'s first receive returns with it. The two can begin to take turns.',
         'The plant takes out its first letter.'),
        ('first-reading', answer[2], ['main-receive', 'recv'], ['loop-wait', 'recv'] if state('plant', answer[2]) == 'message' else ['loop-send', 'send'],
         'The first reading comes back. The controller has now heard from the plant, and never sends an order twice again.',
         'The controller gets its first letter.'),
    ])}

    # 3. Waiting in the queue: the order sent while the plant is stopped.
    waits = next(m for m in messages if m['from'] == 'ctl' and m['at'] > stop)
    sent = next(c for c in sends('ctl') if c[1] == waits['at'])
    out_of = next(c for c in took('plant') if c[2] == waits['read'])
    empty, full = looks[1], looks[2]
    queued = lambda text, port: int(re.search(rf'^\S+\s+(\d+)\s+\d+\s+127\.0\.0\.1:{port}\s', text, re.M)[1])
    assert stop < empty[0] and empty[1] < sent[1] and sent[2] < full[0] and full[1] < go < out_of[2]
    assert queued(empty[2], 4244) == 0 and queued(full[2], 4242) == 0
    held, size = queued(full[2], 4244), len(rt.payload(sent[4]))
    assert held > size
    out['waits'] = {'moments': scene(sent[1], [
        ('plant-stopped', stop + .001, ['wait'], [],
         'The plant is stopped, as kill -STOP does it. Linux gives the program no processor time at all. Its socket belongs to Linux, and is still there.',
         'The plant can\'t be woken, not even by the bell. Its letterbox is still up.'),
        ('empty-queue', (empty[0] + empty[1]) / 2, ['wait'], [],
         'ss lists both sockets. Recv-Q is what waits in each queue, and it is 0 for both.',
         'Both letterboxes are empty.', {'ss': empty[2]}),
        ('order-sent', sent[1], ['main-send', 'send'], [],
         f'The controller sends its order at the deadline. The call returns {size} after {micro(sent[2] - sent[1])}. It can\'t tell the controller that the plant is stopped.',
         'The controller posts its letter, and knows nothing of the other house.',
         shows(sent, f'The order, as it was sent. {LAST}')),
        ('order-waits', (full[0] + full[1]) / 2, ['main-receive', 'recv'], [],
         f'Now Recv-Q is {held} for port 4244. One order is waiting. Linux counts the memory that the message takes up, with its own bookkeeping, so {size} bytes of order count as {held}.',
         'The letter lies in the letterbox.', {'ss': full[2]}),
        ('plant-goes-on', go, ['main-receive', 'recv'], ['loop-wait', 'recv'],
         f'The plant may run again. The order has been in the queue for {(go - sent[1]) * 1e3:.0f} ms, and nothing has happened to it.',
         'The plant can be woken again.'),
        ('taken-at-last', out_of[2], ['main-receive', 'recv'], ['loop-wait', 'recv'],
         f'The plant\'s call returns at once, with the order that was waiting. The order is {(out_of[2] - sent[1]) * 1e3:.0f} ms old, but in lockstep the tank\'s time stood still meanwhile, so it still answers the newest reading.',
         'The plant takes the letter out.',
         shows(out_of, 'The same bytes, unchanged by the wait.')),
    ])}
    out['crosses']['date'] = time.strftime('%Y-%m-%d')
    return out


def fill(page, name, text):
    m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', page, re.S)
    return page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):]


def main():
    line = lambda v: json.dumps(v, ensure_ascii=False, separators=(',', ':'))
    page = open(PAGE).read()
    if '--code' not in sys.argv:
        # Rumoca may open its socket before ss has looked: then the run is made again.
        for _ in range(8):
            run, looks = record()
            if looks[0][2].count('\n') == 1:
                break
        runs = moments(run, looks)
        page = fill(page, 'runs', '{\n' + ',\n'.join(f'"{k}": {line(v)}' for k, v in runs.items()) + '\n}')
    page = fill(page, 'code', '[\n' + ',\n'.join(line(b) for b in code()) + '\n]')
    open(PAGE, 'w').write(page)


if __name__ == '__main__':
    main()
