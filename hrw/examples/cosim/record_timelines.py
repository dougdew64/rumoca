#!/usr/bin/env python3
"""Record the runs that timelines.html draws, and put them in the page.

    python3 record_timelines.py            # record every scenario, then rebuild the page's data
    python3 record_timelines.py frozen     # record only some; the others keep their data
    python3 record_timelines.py --loop     # only find again which lines of the loop run where
    python3 record_timelines.py --at LINK  # print the moment a copied link names (reads the page)

Needs Linux, strace, g++ with gcov, both controllers built, and target/release/rumoca. Each scenario runs the
real controller and the real Rumoca, both under strace, which writes down when each system call
began and ended, on one clock. From the calls:

    recvfrom that blocks       waiting for the other program
    clock_nanosleep            waiting for the clock
    sendto                     a message leaves (its bytes are decoded: which reading, what inflow)
    everything else            work

The scenarios in MOMENTS also get what the program knows at each moment, and a sentence for it:

    t, level, inflow           recorded: decoded from the messages, all 32 bits of each
    setpoint, late_us          recorded: controller.csv
    the deadline               recorded: the argument of clock_nanosleep
    error, P, I                recomputed: the real pi_controller.hpp, with the gains in main.cpp, is
                               run on the recorded readings from the first one on. The recording is
                               refused unless every inflow it gives equals the one that was sent.

Which lines of the loop run comes from gcov: the same scenario once more, with the same main.cpp
built to count its lines, and the counts taken where the picture begins and ends.

strace slows every system call a little, so work looks longer here than it is without it.
Recordings go to a temporary folder; only the times and values the page draws are kept.
"""
import csv, glob, json, os, pty, re, shutil, signal, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
RUMOCA = os.path.join(HERE, '../../../target/release/rumoca')
PAGE = os.path.join(HERE, 'timelines.html')
OUT = tempfile.mkdtemp(prefix='timelines-')
CALLS = 'trace=recvfrom,sendto,clock_nanosleep,read,bind,exit_group'
CONTROLLER = os.path.join(HERE, 'tank-level/controller')
COUNTING = None  # while lines are counted: the program that counts, and where to start and stop
P100 = {'TANK_PERIOD_MS': '100'}


# ── Running a scenario ──────────────────────────────────────────────────────────────────
def child_of(pid):
    for _ in range(400):
        kids = open(f'/proc/{pid}/task/{pid}/children').read().split()
        if kids:
            return int(kids[0])
        time.sleep(0.005)
    raise SystemExit('strace started nothing')


class Run:
    def __init__(self, name, mode='lockstep', first='plant', env={}, tank='tank-level', keys=False):
        self.name, self.tank, self.mode, self.events, self.terminal = name, tank, mode, [], None
        self.dir = tempfile.mkdtemp(prefix=name + '-', dir=OUT)
        self.epoch = time.time() - time.monotonic()  # the timer's clock, on strace's
        self.env = dict(os.environ, **env)
        os.makedirs(self.dir + '/build')
        for f in os.listdir(f'{HERE}/{tank}'):
            if f.endswith(('.toml', '.mo', '.fbs')):
                shutil.copy(f'{HERE}/{tank}/{f}', self.dir)
        shutil.copy(f'{HERE}/{tank}/build/tank.bfbs', self.dir + '/build')
        scenario = self.dir + '/rumoca-scenario.toml'
        text = open(scenario).read()
        assert text.count('mode = "lockstep"') == 1
        open(scenario, 'w').write(text.replace('mode = "lockstep"', f'mode = "{mode}"'))
        if first == 'plant':
            self.start_plant()
            while 'htons(4244)' not in self.trace('plant'):
                time.sleep(0.01)
            time.sleep(0.35)
            self.start_controller(keys)
        else:
            self.start_controller(keys)
            self.after_send(2 if tank == 'tank-level-2' else 6, 0.005)  # Rumoca comes late
            self.start_plant()

    def trace(self, who):
        try:
            return open(f'{self.dir}/{who}.strace', errors='replace').read()
        except FileNotFoundError:
            return ''

    def strace(self, who, command, stdin, *more):
        return subprocess.Popen(
            ['strace', *more, '-ttt', '-T', '-xx', '-s', '64', '-e', CALLS, '-o', f'{who}.strace', *command],
            cwd=self.dir, env=self.env, stdin=stdin,
            stdout=open(f'{self.dir}/{who}.log', 'w'), stderr=subprocess.STDOUT)

    def start_plant(self):
        self.plant = self.strace('plant', [RUMOCA, 'sim', '-c', 'rumoca-scenario.toml'], subprocess.DEVNULL, '-f')
        self.plant_pid = child_of(self.plant.pid)

    def start_controller(self, keys):
        stdin = subprocess.DEVNULL
        if keys:
            self.terminal, stdin = pty.openpty()
        program = COUNTING[0] if COUNTING else f'{HERE}/{self.tank}/build/tank_controller'
        self.ctl = self.strace('ctl', [program], stdin)
        self.ctl_pid = child_of(self.ctl.pid)
        if COUNTING:
            threading.Thread(target=self.count_between, args=COUNTING[1:], daemon=True).start()

    def count_between(self, begin, end):
        """Forget the lines counted before `begin`, and write the counts down at `end`."""
        for moment, number in ((begin, signal.SIGUSR1), (end, signal.SIGUSR2)):
            if moment is None:
                continue
            pattern, n = moment
            while len(re.findall(pattern, self.trace('ctl'))) < n:
                if self.ctl.poll() is not None:
                    return
                time.sleep(0.002)
            time.sleep(0.07)  # the controller is waiting again, and the next cycle has not begun
            os.kill(self.ctl_pid, number)

    def signal(self, who, number, label):
        self.events.append([time.time(), who, label])
        os.kill(self.plant_pid if who == 'plant' else self.ctl_pid, number)

    def key(self, k):
        self.events.append([time.time(), 'key', k])
        os.write(self.terminal, k.encode())

    def after_send(self, n, seconds):
        """Return `seconds` after the controller's n-th command."""
        while self.trace('ctl').count('sendto(') < n and self.ctl.poll() is None:
            time.sleep(0.002)
        time.sleep(seconds)

    def end(self):
        code = self.ctl.wait(100)
        if self.plant.poll() is None:
            os.kill(self.plant_pid, signal.SIGINT)
            try:
                self.plant.wait(4)
            except subprocess.TimeoutExpired:
                os.kill(self.plant_pid, signal.SIGKILL)
                self.plant.wait()
        print(f'{self.name}: exit {code}:', open(f'{self.dir}/ctl.log').read().strip().splitlines()[-1])
        time.sleep(0.4)
        return self


def unpaced():
    return Run('unpaced', env={'TANK_DURATION': '5'}).end()


def paced():
    return Run('paced', env=dict(P100, TANK_DURATION='1.5')).end()


def first():
    return Run('first', first='controller', env=dict(P100, TANK_DURATION='1')).end()


def first2():
    return Run('first2', first='controller', env=dict(P100, TANK_DURATION='1'), tank='tank-level-2').end()


def frozen():
    r = Run('frozen', env=dict(P100, TANK_DURATION='2'))
    r.after_send(8, 0.03)
    r.signal('plant', signal.SIGSTOP, 'frozen')
    r.after_send(9, 0.25)
    r.signal('plant', signal.SIGCONT, 'resumed')
    return r.end()


def crash():
    r = Run('crash', env=P100)
    r.after_send(8, 0.03)
    r.signal('plant', signal.SIGKILL, 'killed')
    return r.end()


def asked():
    r = Run('asked', env=P100)
    r.after_send(8, 0.03)
    r.signal('plant', signal.SIGINT, 'asked to stop')
    return r.end()


def ctrlc():
    r = Run('ctrlc', env=dict(P100, TANK_TIMEOUT_MS='0'))
    r.after_send(8, 0.03)
    r.signal('plant', signal.SIGSTOP, 'frozen')
    r.after_send(9, 0.6)
    r.signal('ctl', signal.SIGINT, 'Ctrl-C')
    r.ctl.wait(5)
    os.kill(r.plant_pid, signal.SIGCONT)
    return r.end()


def manual():
    r = Run('manual', env=dict(P100, TANK_DURATION='3'), keys=True)
    for n, k in ((12, 'm'), (14, 'u'), (16, 'm')):
        r.after_send(n, 0.045)
        r.key(k)
    return r.end()


def keeping():
    return Run('keeping', mode='realtime', env={'TANK_DURATION': '3'}).end()


def misses():
    # Where in the run a command misses its pass depends on how the two timers start and drift.
    return Run('misses', mode='realtime', env=dict(P100, TANK_DURATION='60')).end()


def slow():
    return Run('slow', mode='realtime', env={'TANK_SLOW_MS': '120', 'TANK_DURATION': '8'}).end()


# ── Reading strace ──────────────────────────────────────────────────────────────────────
def calls(text):
    """(thread, start, call, seconds) for each line; a call strace split in two is joined, and
    one that never returned (the process was killed) lasts until the trace ends."""
    begun, at = {}, 0.0
    for line in text.splitlines():
        m = re.match(r'(?:(\d+) +)?(\d+\.\d+) (.*)$', line)
        if not m:
            continue
        thread, at, call = m[1] or '0', float(m[2]), m[3]
        cut = call.find('<unfinished ...>')  # at the end, or before ') = ?' when killed
        if cut >= 0:
            begun[thread] = (at, call[:cut].rstrip())
            continue
        took = re.search(r'<([\d.]+)>$', call)
        rest = re.match(r'<\.\.\. \w+ resumed>(.*)$', call)
        if rest and thread in begun:
            start, head = begun.pop(thread)
            yield thread, start, head + rest[1], float(took[1]) if took else at - start
        else:
            yield thread, at, call, float(took[1]) if took else 0.0
    for thread, (start, head) in begun.items():
        yield thread, start, head + ', ...) = ?', at - start


def payload(call):
    m = re.search(r'"((?:\\x[0-9a-f]{2})*)"', call)
    return bytes(int(x, 16) for x in re.findall(r'\\x([0-9a-f]{2})', m[1])) if m else b''


def reading(call):
    """(step, time, level) of a Sensor, found the way FlatBuffers finds them: by its vtable."""
    b = payload(call)
    table = struct.unpack_from('<I', b)[0]
    slots = table - struct.unpack_from('<i', b, table)[0] + 4
    at = [table + struct.unpack_from('<H', b, slots + 2 * k)[0] for k in range(3)]
    return struct.unpack_from('<I', b, at[0])[0], *(struct.unpack_from('<f', b, a)[0] for a in at[1:])


def sensor(call):
    return reading(call)[0]


def inflow(call):
    return struct.unpack('<f', payload(call)[-4:])[0]


def read(run):
    """The run as the page draws it, times in seconds since the epoch."""
    ctl = {'waits': [], 'sends': [], 'reads': [], 'readings': [], 'deadlines': [], 'keys': [], 'end': None}
    for _, at, call, took in calls(run.trace('ctl')):
        if call.startswith('recvfrom(3'):
            result = call.split(') = ')[-1]
            got = sensor(call) if result[0].isdigit() else None
            ctl['waits'].append([at, at + took, 'plant', got, result])
            if got is not None:
                ctl['reads'].append([at + took, got])
                ctl['readings'].append(reading(call))
        elif call.startswith('clock_nanosleep'):
            ctl['waits'].append([at, at + took, 'deadline' if 'ABSTIME' in call else 'pause', None, ''])
            if 'ABSTIME' in call:
                s, ns = re.search(r'tv_sec=(\d+), tv_nsec=(\d+)', call).groups()
                ctl['deadlines'].append(int(s) + int(ns) * 1e-9 + run.epoch)
        elif call.startswith('sendto(3'):
            ctl['sends'].append([at, inflow(call)])
        elif call.startswith('read(0') and '= 1' in call:
            ctl['keys'].append([at, payload(call).decode()])
        elif call.startswith('exit_group'):
            ctl['end'] = at
    plant = {'waits': [], 'sends': [], 'reads': [], 'end': None}
    traced = list(calls(run.trace('plant')))
    opened = next(c for c in traced if 'htons(4244)' in c[2])
    socket = re.match(r'bind\((\d+)', opened[2])[1]
    for thread, at, call, took in traced:
        if thread != opened[0]:
            continue
        if call.startswith(f'recvfrom({socket},'):
            got = re.search(r'\) = \d', call)
            # In realtime the plant only looks whether a command has come. In lockstep it waits;
            # a call that returned within 20 us found one there already.
            if run.mode == 'lockstep' and took > 2e-5:
                plant['waits'].append([at, at + took, 'command', bool(got)])
            if got:
                plant['reads'].append([at + took, inflow(call)])
        elif call.startswith('clock_nanosleep'):
            plant['waits'].append([at, at + took, 'clock', False])
        elif call.startswith(f'sendto({socket},'):
            plant['sends'].append([at, sensor(call)])
        elif call.startswith(('exit_group', '+++')) and plant['end'] is None:
            plant['end'] = at
    rows = list(csv.DictReader(open(run.dir + '/controller.csv')))
    return ctl, plant, rows, opened[1], run.events


# ── From a run to what the page draws ───────────────────────────────────────────────────
def draw(run, begin, end):
    """The window from `begin` to `end`, each a function of (ctl, plant) giving a time."""
    ctl, plant, rows, opened, events = read(run)
    t0, t1 = begin(ctl, plant), end(ctl, plant)
    ms = lambda t: round((t - t0) * 1e3, 3)
    inside = lambda t: t0 <= t <= t1

    def lane(waits, stop, name_wait, name_work):
        """Waits, and the work between them, cut to the window."""
        merged = []
        for w in sorted(waits):
            if merged and merged[-1][2] == w[2] == 'command' and not merged[-1][3] and w[0] - merged[-1][1] < 1.5e-3:
                merged[-1] = [merged[-1][0], w[1], w[2], *w[3:]]
            else:
                merged.append(list(w))
        out, at, last = [], None, None
        for w in merged:
            if at is not None and w[0] > at:
                out.append([at, w[0], *name_work(last, w)])
            out.append([w[0], w[1], *name_wait(w)])
            at, last = w[1], w
        if stop and at is not None and stop > at:
            out.append([at, stop, *name_work(last, None)])
        return [[ms(max(a, t0)), ms(min(b, t1)), *rest] for a, b, *rest in out if b > t0 and a < t1]

    slow = run.name == 'slow'

    def ctl_wait(w):
        if w[2] == 'plant':
            return 'other', 'waits for a Sensor', 'receive'
        if w[2] == 'deadline':
            return 'clock', 'waits for its deadline', 'wait'
        if slow:
            return 'work', 'takes 120 ms to work out the command', 'slow'
        return 'clock', 'waits before sending again', 'resend'

    def ctl_work(before, after):
        if before[2] == 'plant' and before[3] is None:
            if 'REFUSED' in before[4]:
                return 'work', 'learns its last send was refused', 'resend' if after else 'refused'
            if 'RESTART' in before[4] or 'EINTR' in before[4]:
                return 'work', 'sees the Ctrl-C flag, and returns', 'ctrlc'
            return 'work', 'gives up: nothing came', 'silence'
        if before[2] == 'plant':
            sends_now = after and after[2] == 'plant'
            return 'work', f'reads Sensor {before[3]}, computes' + (' and sends' if sends_now else ''), 'compute'
        return 'work', 'sends the Command', 'send'

    ctl_lane = lane(ctl['waits'], ctl['end'], ctl_wait, ctl_work)
    plant_lane = lane(plant['waits'], plant['end'],
                      lambda w: ('other', 'waits for a Command', '') if w[2] == 'command'
                      else ('clock', 'sleeps until its next pass', ''),
                      lambda b, a: ('work', 'steps the tank, sends a Sensor' if a else 'exits without answering', ''))
    ice = [ms(t) for t, who, what in events if who == 'plant' and what in ('frozen', 'resumed')]
    if ice:
        a, b = ice[0], ice[1] if len(ice) > 1 else ms(t1)
        plant_lane = ([[s, min(e, a), *r] for s, e, *r in plant_lane if s < a] + [[a, b, 'frozen', 'frozen', '']]
                      + [[max(s, b), e, *r] for s, e, *r in plant_lane if e > b])

    messages = []
    delivered = iter(plant['reads'])
    for j, (at, value) in enumerate(ctl['sends']):
        lost = at < opened or bool(plant['end'] and at > plant['end'])
        arrives = None if lost else next(delivered, [None])[0]
        if inside(at):
            earlier = [n for t, n in ctl['reads'] if t < at]
            messages.append({'from': 'ctl', 'at': ms(at), 'read': None if arrives is None else ms(min(arrives, t1)),
                             'unread': arrives is None or arrives > t1, 'lost': lost,
                             'answers': earlier[-1] if earlier else None, 'inflow': round(value, 4)})
    taken = {n: t for t, n in ctl['reads']}
    for at, n in plant['sends']:
        if inside(at):
            got = taken.get(n)
            messages.append({'from': 'plant', 'at': ms(at), 'read': None if got is None else ms(min(got, t1)),
                             'unread': got is None or got > t1, 'lost': False, 'step': n})

    # Pass p logs row p, then waits; how late that wait returned is in row p + 1.
    late = []
    deadlines = [w for w in ctl['waits'] if w[2] == 'deadline']
    for p, w in enumerate(deadlines):
        if p + 1 < len(rows) and inside(w[1]):
            v = int(rows[p + 1]['late_us'])
            late.append({'at': ms(w[1]), 'deadline': ms(w[1] - v * 1e-6), 'us': v})
    marks = [{'at': ms(t), 'who': who, 'label': label} for t, who, label in events if inside(t)]
    marks += [{'at': ms(t), 'who': 'keyread', 'label': k} for t, k in ctl['keys'] if inside(t)]
    if inside(opened):
        marks.append({'at': ms(opened), 'who': 'plant', 'label': 'opens its port'})
    for who, side in (('ctl', ctl), ('plant', plant)):
        if side['end'] and inside(side['end']):
            marks.append({'at': ms(side['end']), 'who': who, 'label': 'exits'})
    more = {}
    if run.name in MOMENTS:
        more = moments(run, ctl, plant, rows, ctl_lane, plant_lane, marks, ms, t1)
    return {**more, 'end': ms(t1), 'ctl': ctl_lane, 'plant': plant_lane, 'messages': messages, 'late': late, 'marks': marks}


# ── What the program knows, and a sentence, for each moment ─────────────────────────────
REPLAY = r"""
#include <cstdio>
#include "pi_controller.hpp"
GAINS
int main() {  // reads "setpoint level t" per cycle, as the loop did, and calls what the loop calls
    PiController controller(kGains);
    double setpoint, level, t, previous = 0.0;
    while (std::scanf("%la %la %la", &setpoint, &level, &t) == 3) {
        const float inflow = static_cast<float>(controller.update(setpoint, level, t - previous));
        previous = t;
        std::printf("%a %a %a %a\n", setpoint - level, kGains.kp * (setpoint - level),
                    controller.integral(), static_cast<double>(inflow));
    }
}
"""


def replay(cycles):
    """error, P, I and inflow for each (setpoint, level, t), from the real PiController."""
    gains = re.search(r'^constexpr PiController::Gains kGains.*?;$', open(CONTROLLER + '/main.cpp').read(), re.M)[0]
    source = OUT + '/replay.cpp'
    open(source, 'w').write(REPLAY.replace('GAINS', gains))
    subprocess.run(['g++', '-std=c++20', '-O2', '-I', CONTROLLER, source, '-o', OUT + '/replay'], check=True)
    told = '\n'.join(' '.join(float(v).hex() for v in c) for c in cycles)
    out = subprocess.run([OUT + '/replay'], input=told, capture_output=True, text=True, check=True).stdout
    return [[float.fromhex(v) for v in line.split()] for line in out.splitlines()]


def moments(run, ctl, plant, rows, ctl_lane, plant_lane, marks, ms, t1):
    """Every moment of the picture: its name, the line, what the program knows, a sentence.

    A name says what happens and to which message, never when: a link must survive a new
    recording. In lockstep the message numbers are the same in every run of a scenario.
    """
    assert run.mode == 'lockstep' and all(row['mode'] == 'auto' for row in rows), 'not handled yet'
    reads, readings = [ms(t) for t, _ in ctl['reads']], ctl['readings']
    first = readings[0][0]
    for row, got in zip(rows, readings, strict=True):
        assert int(row['step']) == got[0] and abs(float(row['level']) - got[2]) < 1e-5, (row, got)
    cycles = replay([(float(row['setpoint']), level, t) for row, (_, t, level) in zip(rows, readings)])
    sent = [v for _, v in ctl['sends'][1:]]  # the first Command answers no Sensor
    wrong = [(got[0], c[3], v) for got, c, v in zip(readings, cycles, sent) if c[3] != v]
    assert not wrong, f'recomputed inflow differs from the one sent: {wrong[:3]}'
    waits = [w for w in ctl['waits'] if w[2] == 'deadline']
    period = float(run.env['TANK_PERIOD_MS'])

    def knows(at, line):
        n = sum(r <= at + 1e-6 for r in reads) - 1
        begun = sum(ms(w[0]) <= at + 1e-6 for w in waits)
        ended = sum(ms(w[1]) <= at + 1e-6 for w in waits)
        deadline = ms(ctl['deadlines'][begun - 1])
        return {'t': readings[n][1], 'setpoint': float(rows[n]['setpoint']), 'level': readings[n][2],
                'error': cycles[n][0], 'P': cycles[n][1], 'I': cycles[n][2], 'inflow': cycles[n][3],
                'late_us': int(rows[ended]['late_us']), 'heard_from_plant': True, 'deadline': deadline,
                # Locals of the loop's body end with it: none of them exists during receive().
                'gone': line == 'receive', 'next': round(deadline + period, 3)}

    def state(lane, at):
        return next((s for s in lane if s[0] <= at < s[1]), lane[-1])

    def newest(at):
        return first + sum(r <= at + 1e-6 for r in reads) - 1

    def controller_now(at):
        line, n = state(ctl_lane, at)[4], newest(at)
        if line == 'wait' and knows(at, line)['deadline'] < at - 1:
            return f'The controller has C{n} ready, and its deadline is past, so the clock does not hold it back.'
        if line == 'send' and any(ms(t) <= at for t, _ in ctl['sends'][n - first + 1:]):
            return f'The controller has just sent C{n}.'
        return {'wait': f'The controller waits for its clock, with C{n} ready.',
                'receive': f'The controller waits for S{n + 1}.',
                'compute': f'The controller is working out C{n}.',
                'send': f'The controller is sending C{n}.'}[line]

    def plant_now(at):
        kind, says = state(plant_lane, at)[2:4]
        gone_out = sum(ms(t) <= at for t, _ in ctl['sends']) - 2 + first
        taken = sum(ms(t) <= at for t, _ in plant['reads']) - 2 + first
        unread = f', and C{gone_out} lies unread in its socket' if gone_out > taken else ''
        if kind == 'frozen':
            return f'The plant is frozen{unread}.'
        if kind == 'other':
            return f'C{gone_out} is on its way to the plant.' if gone_out > taken else f'The plant waits for C{taken + 1}.'
        return 'The plant is still busy with its step.'

    out, missed = [], 0

    def add(name, at, line, says):
        out.append({'name': name, 'at': at, 'line': line, 'say': says, 'now': knows(at, line)})

    for i, (a, b, _, _, line) in enumerate(ctl_lane):
        n, long = newest(a), b - a
        if line == 'wait':
            behind = a - ms(ctl['deadlines'][sum(ms(w[0]) <= a + 1e-6 for w in waits) - 1]) if i else 0
            if behind > 0:
                says = (f'timer->wait() sets its deadline and finds it {behind:.0f} ms in the past, so it returns '
                        f'without sleeping. Nobody waits: C{n} is ready to go.')
            else:
                says = f'C{n} is worked out, but the timer holds it back until the deadline. {plant_now(a)}'
            add(f'waits-after-S{n}', a, line, says)
        elif line == 'send':
            late = knows(a, line)['late_us']
            woke = (f'late_us is {late:,}: the loop is {late / 1000:.0f} ms behind its deadline. That is not a slow wake-up; '
                    'it never slept.' if late > 5000 else
                    f'The deadline has come, and the program woke {late / 1000:.2f} ms after it.')
            add(f'sends-C{n}', a, line, f'{woke} C{n} leaves now. {plant_now(a)}')
        elif line == 'receive':
            add(f'waits-for-S{n + 1}', a, line, f'C{n} has gone. The controller waits for S{n + 1}, and the clock cannot end this '
                f'wait: only a Sensor, 1 s of silence, or Ctrl-C. {plant_now(a)}')
            due, k = knows(a, line)['next'], 1  # the deadline of C(n + 1)
            while due <= a:  # passed while an earlier Sensor was awaited, and named there
                due, k = round(due + period, 3), k + 1
            while due < b:
                missed += 1
                nth = ['first', 'second', 'third'][missed - 1]
                add(f'{nth}-missed-deadline', due, line, f'The deadline for C{n + k} passes, and the controller does not notice. '
                    f'It is still inside receive(), waiting for S{n + 1}; only timer->wait() looks at the clock. {plant_now(due)}')
                due, k = round(due + period, 3), k + 1
        elif line == 'compute':
            waited = ctl_lane[i - 1][1] - ctl_lane[i - 1][0]
            after = f'S{n} arrives, after a wait of {waited:.0f} ms.' if waited > 5 else f'S{n} arrives.'
            add(f'reads-S{n}', a, line, f'{after} In one burst the controller reads the keys, writes a row of '
                f'controller.csv and works out C{n}. {plant_now(a)}')
    for a, b, kind, says, _ in plant_lane[1:]:
        k = sum(ms(t) <= a + 1e-6 for t, _ in plant['reads']) - 2 + first
        if kind == 'frozen':
            add('plant-freezes', a, state(ctl_lane, a)[4], f'SIGSTOP freezes the plant while it waits for C{k + 1}. '
                f'Nothing tells the controller. {controller_now(a)}')
            continue
        if any(m['label'] == 'resumed' and m['at'] == a for m in marks):
            add('plant-resumes', a, state(ctl_lane, a)[4], f'SIGCONT lets the plant run again. C{k + 1} is already in its '
                f'socket, so it has nothing to wait for. {controller_now(a)}')
        elif kind == 'other' and b - a > 1:  # a shorter wait is not there in every run, so it gets no name
            add(f'plant-waits-after-S{k + 1}', a, state(ctl_lane, a)[4], f'The plant has finished its step. Only C{k + 1} can '
                f'end its wait. {controller_now(a)}')
    # From the messages, not from the lane: a plant that finds a Command waiting does not stop.
    for k, (t, _) in enumerate(plant['reads'], first - 1):
        if 0 < ms(t) < ms(t1):
            add(f'plant-reads-C{k}', ms(t), state(ctl_lane, ms(t))[4], f'The plant takes C{k}, steps the tank 0.1 s with that '
                f'inflow, and sends S{k + 1}. {controller_now(ms(t))}')
    out.sort(key=lambda m: m['at'])
    before = None
    for m in out:
        m['changed'] = [k for k, v in m['now'].items() if k not in ('gone', 'next') and before and before[k] != v]
        before = m['now']
    names = [m['name'] for m in out]
    assert len(set(names)) == len(names), f'two moments share a name: {names}'
    return {'moments': out, 'checked': len(sent)}


# ── Which lines of the loop run ─────────────────────────────────────────────────────────
SWITCH = """
#include <csignal>
extern "C" void __gcov_reset(void);
extern "C" void __gcov_dump(void);
namespace {
struct Switch {
    Switch() {
        std::signal(SIGUSR1, [](int) { __gcov_reset(); });
        std::signal(SIGUSR2, [](int) { __gcov_dump(); });
    }
} on;
}
"""


def the_loop():
    """The loop of main.cpp: its first line's number, and its lines."""
    lines = open(CONTROLLER + '/main.cpp').read().split('\n')
    first = lines.index('    while (true) {')
    lines = lines[first:lines.index('    }', first) + 1]
    return first + 1, lines


def the_calls(lines):
    """Where the loop stops in a system call: receive()'s first and last line, and wait()'s."""
    at = lambda text: next(i for i, line in enumerate(lines) if text in line)
    return {'receive': [at('const auto received ='), at('stop_requested);')], 'wait': at('timer->wait();')}


def count_lines(name, begin, end):
    """How often each line of the loop ran between two points of scenario `name`; None for a
    line that holds no code of its own."""
    global COUNTING
    build = tempfile.mkdtemp(prefix='count-', dir=OUT)
    open(build + '/switch.cpp', 'w').write(SWITCH)
    subprocess.run(['g++', '-std=c++20', '-O0', '--coverage', '-I', f'{HERE}/tank-level/build', CONTROLLER + '/main.cpp',
                    'switch.cpp', '-lflatbuffers', '-o', 'counting'], cwd=build, check=True)
    COUNTING = (build + '/counting', begin, end)
    globals()[name]()
    COUNTING = None
    data = next(f for f in glob.glob(build + '/*.gcda') if 'main' in f)
    told = json.loads(subprocess.run(['gcov', '--json-format', '--stdout', data], cwd=build, capture_output=True,
                                     text=True, check=True).stdout.splitlines()[0])
    counts = {}
    for line in next(f for f in told['files'] if f['file'].endswith('controller/main.cpp'))['lines']:
        n = line['line_number']
        counts[n] = max(counts.get(n, 0), line['count'])
    first, lines = the_loop()
    return [counts.get(first + i) for i in range(len(lines))]


def send(n, before=0.0):
    return lambda ctl, plant: ctl['sends'][n][0] - before


def gone(after):
    return lambda ctl, plant: ctl['end'] + after


def first_heard(cycles):
    return lambda ctl, plant: next(t for t, _ in ctl['reads']) + cycles * 0.1 + 0.005


def before_heard(n, lead):
    def at(ctl, plant):
        heard = ctl['reads'][0][0]
        return [s for s, _ in ctl['sends'] if s < heard][-n] - lead
    return at


WINDOWS = {
    'unpaced': (send(20, 5e-5), send(23, -5e-5)),
    'paced': (send(5, 0.02), send(9, -0.02)),
    'first': (before_heard(4, 0.002), first_heard(2)),
    'first2': (before_heard(2, 0.01), first_heard(2)),
    'frozen': (send(7, 0.02), send(12, -0.03)),
    'crash': (send(6, 0.02), gone(0.01)),
    'asked': (send(6, 0.02), gone(0.01)),
    'ctrlc': (send(6, 0.02), gone(0.0002)),
    'manual': (send(11, 0.02), send(17, -0.02)),
    'keeping': (send(8, 0.02), send(12, -0.03)),
    'misses': (send(0, 0.03), send(7, -0.03)),
    'slow': (send(0, 0.03), send(9, -0.02)),
}


MOMENTS = ['frozen']  # the scenarios with named moments, so far

# Where each picture begins and ends, for counting: after so many messages sent, or received.
SENT, GOT = r'sendto\(', r'recvfrom\(3.*\) = \d'
COUNTED = {
    'paced': ((SENT, 5), (SENT, 9)), 'first': (None, (GOT, 3)), 'frozen': ((SENT, 7), (SENT, 12)),
    'crash': ((SENT, 6), None), 'asked': ((SENT, 6), None), 'ctrlc': ((SENT, 6), None),
    'manual': ((SENT, 11), (SENT, 17)), 'keeping': ((SENT, 8), (SENT, 12)), 'misses': (None, (SENT, 7)),
    'slow': (None, (SENT, 9)),
}


def block(page, name):
    m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', page, re.S)
    return m, json.loads(m[2].strip() or '{}')


def fill(page, name, text):
    m, _ = block(page, name)
    return page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):]


def look_up(link):
    """Print what the page holds for a link to a moment."""
    _, runs = block(open(PAGE).read(), 'runs')
    scenario, _, name = link.split('#')[-1].partition('/')
    known = runs.get(scenario, {}).get('moments', [])
    i = next((i for i, m in enumerate(known) if m['name'] == name), None)
    if i is None:
        raise SystemExit(f'no moment "{name}" in "{scenario}"; it has: ' + ', '.join(m['name'] for m in known))
    run, m = runs[scenario], known[i]
    zero = next(x['at'] for x in run['messages'] if x['from'] == 'ctl')
    print(f"{scenario}/{name}, {m['at'] - zero:.3f} ms\n{m['say']}\nline: {m['line']}\n{json.dumps(m['now'])}\nchanged: {m['changed']}")
    for who in ('ctl', 'plant'):
        a, b, _, says, _ = next(s for s in run[who] if s[0] <= m['at'] < s[1])
        print(f'{who}: {says}, {a - zero:.3f} to {b - zero:.3f} ms')
    for x in run['messages']:
        if x['at'] <= m['at'] and (x['read'] is None or x['read'] > m['at']):
            print('on its way or unread:', x)
    print('before:', known[i - 1]['name'] if i else None, ' after:', known[i + 1]['name'] if i + 1 < len(known) else None)


def main():
    asked = sys.argv[1:]
    if asked[:1] == ['--at']:
        return look_up(asked[1])
    page = open(PAGE).read()
    _, runs = block(page, 'runs')
    _, loop = block(page, 'loop')
    first, lines = the_loop()
    if '--loop' in asked or not asked or loop.get('lines') != lines:
        loop = {'picture': {n: count_lines(n, *COUNTED[n]) for n in COUNTED},
                'run': {n: count_lines(n, None, None) for n in MOMENTS}}
    loop = {'first': first, 'lines': lines, 'calls': the_calls(lines), 'picture': loop['picture'], 'run': loop['run']}
    if '--loop' not in asked:
        for name in asked or WINDOWS:
            runs[name] = draw(globals()[name](), *WINDOWS[name])
    page = fill(page, 'runs', '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(runs[k], separators=(',', ':')) for k in WINDOWS if k in runs) + '\n}')
    # "</" would end the script element.
    page = fill(page, 'loop', json.dumps(loop, separators=(',', ':'), ensure_ascii=False).replace('</', '<\\/'))
    open(PAGE, 'w').write(page)


if __name__ == '__main__':
    try:
        main()
    finally:
        shutil.rmtree(OUT)
