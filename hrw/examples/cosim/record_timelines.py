#!/usr/bin/env python3
"""Record the runs that timelines.html draws, and put them in the page.

    python3 record_timelines.py            # record every scenario, then rebuild the page's data
    python3 record_timelines.py frozen     # record only some; the others keep their data
    python3 record_timelines.py --loop     # only find again which lines of the loop run where
    python3 record_timelines.py --untraced # time the first scenario's waits without strace (prints only)
    python3 record_timelines.py --at LINK  # print the moment a copied link names (reads the page)

Needs Linux, strace, g++ with gcov, both controllers built, and target/release/rumoca. Each scenario runs the
real controller and the real Rumoca, both under strace, which writes down when each system call
began and ended, on one clock. From the calls:

    recvfrom that blocks       waiting for the other program
    clock_nanosleep            waiting for the clock
    sendto                     a message leaves (its bytes are decoded: which reading, what inflow)
    everything else            work

Each scenario also gets named moments: what the program knows at each, and a sentence for it:

    t, level, inflow           recorded: decoded from the messages, all 32 bits of each
    setpoint, late_us          recorded: controller.csv
    the deadline               recorded: the argument of clock_nanosleep
    error, P, I                recomputed: the real pi_controller.hpp, with main.cpp's gains and its
                               apply_key(), is run on the recorded readings and keys from the first
                               one on. The recording is refused unless every inflow it gives equals
                               the one that was sent.

Which lines of the loop run comes from gcov: the same scenario once more, with the same main.cpp
built to count its lines, and the counts taken where the picture begins and ends.

strace slows every system call a little, so work looks longer here than it is without it. Where
nothing but speed decides who waits, that changes who does: see `untraced`.
Recordings go to a temporary folder; only the times and values the page draws are kept.
"""
import csv, glob, json, os, pty, re, shutil, signal, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
RUMOCA = os.path.join(HERE, '../../../target/release/rumoca')
PAGE = os.path.join(HERE, 'timelines.html')
OUT = tempfile.mkdtemp(prefix='timelines-')
CALLS = 'trace=recvfrom,sendto,clock_nanosleep,read,write,bind,exit_group'
CONTROLLER = os.path.join(HERE, 'tank-level/controller')
COUNTING = None  # while lines are counted: the program that counts, and where to start and stop
P100 = {'TANK_PERIOD_MS': '100'}
PRINTS = 'prints its status line'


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


def working():
    return Run('working', env={'TANK_SLOW_MS': '1', 'TANK_DURATION': '5'}).end()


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
    return Run('misses', mode='realtime', env=dict(P100, TANK_DURATION='3')).end()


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
    plant = {'waits': [], 'sends': [], 'reads': [], 'prints': [], 'end': None}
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
        elif call.startswith('write(2'):  # Rumoca's status line, in several small writes
            if plant['prints'] and not any(t > plant['prints'][-1][0] for t, _ in plant['reads']):
                plant['prints'][-1][1] = at + took
            else:
                plant['prints'].append([at, at + took])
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

    slow = run.env.get('TANK_SLOW_MS')

    def ctl_wait(w):
        if w[2] == 'plant':
            return 'other', 'waits for a Sensor', 'receive'
        if w[2] == 'deadline':
            return 'clock', 'waits for its deadline', 'wait'
        if slow:
            return 'work', f'takes {slow} ms to work out the command', 'slow'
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
    # The status line is work too, but not a step of the tank. It lasts until the plant reads
    # its next Command, or begins to wait for one.
    for begun, _ in plant['prints']:
        a = ms(begun)
        i = next((i for i, s in enumerate(plant_lane) if s[2] == 'work' and s[0] < a < s[1]), None)
        if i is None or not plant['sends'] or begun < plant['sends'][0][0]:
            continue
        start, stop, *rest = plant_lane[i]
        b = min([ms(t) for t, _ in plant['reads'] if t > begun] + [stop])
        plant_lane[i:i + 1] = [[start, a, *rest], [a, b, 'work', PRINTS, '']] + ([[b, stop, *rest]] if b < stop else [])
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
    told = Story(run, ctl, plant, rows, ctl_lane, plant_lane, opened, ms, t1).tell()
    return {**told, 'end': ms(t1), 'ctl': ctl_lane, 'plant': plant_lane, 'messages': messages, 'late': late, 'marks': marks}


# ── What the program knows, and a sentence, for each moment ─────────────────────────────
REPLAY = r"""
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <optional>
#include <string>
#include "pi_controller.hpp"
FROM_MAIN
int main() {  // reads "setpoint level t keys" per cycle, as the loop did, and calls what it calls
    PiController controller(kGains);
    Operator op;
    float inflow = 0.0f;
    double setpoint, level, t, previous = 0.0;
    char keys[64];
    while (std::scanf("%la %la %la %63s", &setpoint, &level, &t, keys) == 4) {
        for (const char* key = keys; *key != 0; ++key) {
            if (*key != '-') apply_key(*key, op, controller, setpoint, level, inflow);
        }
        const double error = op.manual ? NAN : setpoint - level;
        inflow = static_cast<float>(op.manual ? op.manual_command
                                              : controller.update(setpoint, level, t - previous));
        previous = t;
        std::printf("%a %a %a %a %d\n", error, kGains.kp * error, controller.integral(),
                    static_cast<double>(inflow), op.manual);
    }
}
"""


def replay(tank, cycles):
    """error, P, I, inflow and manual for each (setpoint, level, t, keys), from the real code."""
    folder = f'{HERE}/{tank}/controller'
    text = open(folder + '/main.cpp').read()
    pieces = [re.search(p, text, re.M | re.S)[0] for p in (
        r'^constexpr PiController::Gains kGains.*?;$', r'^struct Operator \{.*?^\};', r'^std::string apply_key\(.*?^\}')]
    source = OUT + '/replay.cpp'
    open(source, 'w').write(REPLAY.replace('FROM_MAIN', '\n'.join(pieces)))
    subprocess.run(['g++', '-std=c++20', '-O2', '-I', folder, source, '-o', OUT + '/replay'], check=True)
    told = '\n'.join(' '.join(float(v).hex() for v in c[:3]) + ' ' + (c[3] or '-') for c in cycles)
    out = subprocess.run([OUT + '/replay'], input=told, capture_output=True, text=True, check=True).stdout
    known = lambda v: None if v == 'nan' or v == '-nan' else float.fromhex(v)
    return [[*map(known, line.split()[:4]), line.split()[4] == '1'] for line in out.splitlines()]


NTH = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth']


class Story:
    """Every moment of the picture: its name, what runs, what the program knows, a sentence.

    A name says what happens and to which message, never when: a link must survive a new
    recording. In lockstep the message numbers are the same in every run of a scenario. In
    realtime they depend on when the controller joined, so there a name counts from that.
    """

    def __init__(self, run, ctl, plant, rows, ctl_lane, plant_lane, opened, ms, t1):
        self.run, self.ctl, self.plant, self.ms, self.end = run, ctl, plant, ms, ms(t1)
        self.ctl_lane, self.plant_lane, self.opened, self.rows = ctl_lane, plant_lane, ms(opened), rows
        self.lockstep, self.out = run.mode == 'lockstep', []
        self.period = float(run.env.get('TANK_PERIOD_MS', 0))
        self.reads, self.readings = [ms(t) for t, _ in ctl['reads']], ctl['readings']
        for row, got in zip(rows, self.readings, strict=True):
            assert int(row['step']) == got[0] and abs(float(row['level']) - got[2]) < 1e-5, (row, got)
        ends = self.reads[1:] + [float('inf')]
        self.keys = [[(ms(t), k) for t, k in ctl['keys'] if a <= ms(t) < b] for a, b in zip(self.reads, ends)]
        self.cycles = replay(run.tank, [(float(row['setpoint']), level, t, ''.join(k for _, k in keys))
                                        for row, (_, t, level), keys in zip(rows, self.readings, self.keys)])
        sent = [v for t, v in ctl['sends'] if ms(t) > self.reads[0]]
        wrong = [(got[0], c[3], v) for got, c, v in zip(self.readings, self.cycles, sent) if c[3] != v]
        assert not wrong, f'recomputed inflow differs from the one sent: {wrong[:3]}'
        assert all((row['mode'] == 'manual') == c[4] for row, c in zip(rows, self.cycles))
        self.checked = len(sent)
        self.waits = [(ms(w[0]), ms(w[1])) for w in ctl['waits'] if w[2] == 'deadline']
        self.deadlines = [ms(t) for t in ctl['deadlines']]
        over = ms(plant['end']) if plant['end'] else float('inf')
        delivered, self.commands = iter(plant['reads']), []
        for t, _ in ctl['sends']:
            at, lost = ms(t), ms(t) < self.opened or ms(t) > over
            read = None if lost else next(delivered, [None])[0]
            n = self.newest(at)
            self.commands.append({'at': at, 'lost': lost, 'read': None if read is None else ms(read),
                                  'tag': f'C{self.readings[n][0]}' if n >= 0 else 'the first Command', 'n': n})
        self.sensors = [(ms(t), n) for t, n in plant['sends']]
        self.over = over
        # Parts of the loop that not every burst of work runs.
        _, lines = the_loop()
        at = lambda text: next(i for i, line in enumerate(lines) if text in line)
        self.line = {'timer': at('timer.emplace('), 'keys': at('console.key()'),
                     'manual': at('op.manual_command);'), 'auto': at('controller.update('), 'last': len(lines)}
        self.line['after keys'] = next(i for i in range(self.line['keys'], len(lines)) if lines[i].startswith('        setpoint ='))

    # What is so at a time.
    def newest(self, at):
        return sum(r <= at + 1e-6 for r in self.reads) - 1

    def upcoming(self, n):
        """The tag of the Sensor after reading n."""
        if n + 1 < len(self.readings):
            return f'S{self.readings[n + 1][0]}'
        return f'S{self.readings[n][0] + 1}' if n >= 0 else 'the first Sensor'

    def tag(self, letter, n):
        """A message in a moment's name: its own number, or, in realtime, its place in the run."""
        if self.lockstep:
            return f'{letter}{self.readings[n][0]}' if n < len(self.readings) else f'{letter}{self.readings[-1][0] + 1}'
        return f'{"sensor" if letter == "S" else "command"}-{n + 1}'

    def unread(self, at):
        return [c for c in self.commands if c['at'] <= at and not c['lost'] and (c['read'] is None or c['read'] > at)]

    def knows(self, at, line):
        n = self.newest(at)
        begun, ended = (sum(w[i] <= at + 1e-6 for w in self.waits) for i in (0, 1))
        late = 0 if n < 0 else int(self.rows[ended]['late_us']) if ended < len(self.rows) else 'never logged'
        deadline = self.deadlines[begun - 1] if begun else 'not set yet' if self.period else 'no timer'
        # A key read later in this burst has not acted yet.
        c = n - 1 if n >= 0 and any(t > at for t, _ in self.keys[n]) else n
        error, p, i, inflow, manual = self.cycles[c] if c >= 0 else (None, None, 0.0, 0.0, False)
        _, t, level = self.readings[n] if n >= 0 else (None, None, None)
        now = {'t': t, 'setpoint': float(self.rows[n]['setpoint']) if n >= 0 else None, 'level': level, 'error': error, 'P': p,
               'I': i, 'inflow': inflow, 'late_us': late, 'heard_from_plant': n >= 0, 'deadline': deadline,
               # Locals of the loop's body end with it: none of them exists during receive().
               'gone': n >= 0 and line in ('receive', 'refused', 'silence', 'ctrlc', ''),
               'next': round(deadline + self.period, 3) if begun else None}
        if any(c[4] for c in self.cycles):
            now['op.manual'] = manual
        return now

    @staticmethod
    def state(lane, at):
        return next((s for s in lane if s[0] <= at < s[1]), None)

    def controller_now(self, at):
        n, s = self.newest(at), self.state(self.ctl_lane, at)
        if s is None:
            return 'The controller has exited.' if at >= self.ctl_lane[-1][1] else 'The controller is just starting.'
        line, c = s[4], self.tag('C', n) if self.lockstep and n >= 0 else f'C{self.readings[n][0]}' if n >= 0 else ''
        if line == 'wait' and self.knows(at, line)['deadline'] < at - 1:
            return f'The controller has {c} ready, and its deadline is past, so the clock does not hold it back.'
        if line in ('send', 'compute') and any(k['n'] == n and k['at'] <= at for k in self.commands):
            return f'The controller has just sent {c or "the first Command"}.'
        return {'wait': f'The controller waits for its clock, with {c} ready.',
                'receive': f'The controller waits for {self.upcoming(n)}.',
                'compute': f'The controller is working out {c}.',
                'slow': f'The controller is still working out {c}.',
                'send': f'The controller is sending {c or "the first Command"}.',
                'resend': 'The controller pauses, to try again.' if s[2] == 'clock' else 'The controller has just been refused.',
                }.get(line, 'The controller is about to exit.')

    def plant_now(self, at):
        if at >= self.over:
            return 'The plant has exited.'
        if at < self.opened:
            return 'Rumoca is not listening yet.'
        s, left = self.state(self.plant_lane, at), [c['tag'] for c in self.unread(at)]
        lies = f'{" and ".join(left)} {"lies" if len(left) == 1 else "lie"} unread in its socket'
        if s is None or s[2] == 'other':
            if left:
                return f'{left[0][0].upper()}{left[0][1:]} is on its way to the plant.'
            done = [n for t, n in self.sensors if t <= at]
            return f'The plant waits for {f"C{done[-1]}" if done else "the first Command"}.'
        doing = {'frozen': 'The plant is frozen', 'clock': 'The plant sleeps until its next pass',
                 'work': 'The plant is still printing its status line' if s[3] == PRINTS else
                         'The plant is still busy with its step'}[s[2]]
        return f'{doing}, and {lies}.' if left else doing + '.'

    def add(self, name, at, line, says, skip=(), also=None):
        self.out.append({'name': name, **({'also': also} if also else {}), 'at': at, 'line': line, 'say': says, 'skip': list(skip), 'now': self.knows(at, line)})

    # The moments.
    def controller(self):
        silence = float(self.run.env.get('TANK_TIMEOUT_MS', 1000))
        ends = f'only a Sensor, {silence / 1000:.0f} s of silence, or Ctrl-C' if silence else 'only a Sensor or Ctrl-C'
        tries, missed, at_line = 0, 0, self.line
        if self.ctl_lane[0][0] > 1:  # the picture begins before the program does anything
            first = self.commands[0]['at']
            self.add('before-the-controller', 0.0, '', 'The controller has not started. The plant already runs, pass after pass, '
                     'with the inflow it began with.')
            self.add('sends-the-first-command', first, '', 'The controller starts, and sends its first Command before the loop: '
                     f'inflow 0, since nothing is measured yet. {self.plant_now(first)}')
        for i, (a, b, kind, _, line) in enumerate(self.ctl_lane):
            n = self.newest(a)
            c = f'C{self.readings[n][0]}' if n >= 0 else 'the first Command'
            before = self.ctl_lane[i - 1] if i else None
            if line == 'wait':
                behind = a - self.deadlines[sum(w[0] <= a + 1e-6 for w in self.waits) - 1] if i else 0
                says = (f'timer->wait() sets its deadline and finds it {behind:.0f} ms in the past, so it returns without '
                        f'sleeping. Nobody waits: {c} is ready to go.' if behind > 0 else
                        f'{c} is worked out, but the timer holds it back until the deadline. {self.plant_now(a)}')
                self.add(f'waits-after-{self.tag("S", n)}', a, line, says)
            elif line == 'send' and before and before[4] == 'resend':
                tries += 1
                self.add(f'try-{tries}', a, 'resend', f'The pause is over, and the controller sends the first Command again. {self.plant_now(a)}')
            elif line == 'send':
                late = self.knows(a, line)['late_us']
                if before and before[4] == 'slow':
                    woke = f'After {before[1] - before[0]:.0f} ms of work, {c} is ready.'
                elif late == 'never logged':
                    woke = 'The deadline has come.'
                elif late > 5000:
                    woke = (f'late_us is {late:,}: the loop is {late / 1000:.0f} ms behind its deadline. That is not a slow '
                            'wake-up; it never slept.')
                else:
                    woke = f'The deadline has come, and the program woke {late / 1000:.2f} ms after it.'
                lost = any(k['lost'] and a <= k['at'] <= b for k in self.commands)
                gone = 'Nobody has the plant\'s port open any more, so the kernel drops it.' if lost else self.plant_now(a)
                self.add(f'sends-{self.tag("C", n)}', a, line, f'{woke} {c} leaves now. {gone}')
            elif line == 'receive':
                wait = max((w for w in self.ctl['waits'] if self.ms(w[0]) <= a + 1e-6 and w[2] == 'plant'), key=lambda w: w[0])
                there = [k for t, k in self.sensors if t <= a and (n < 0 or k > self.readings[n][0])]
                coming = self.upcoming(n)
                if 'REFUSED' in wait[4]:
                    known = 'no time limit applies before the first Sensor, but ' if n < 0 else ''
                    name = f'waits-after-try-{tries}' if n < 0 else f'waits-for-{self.tag("S", n + 1)}'
                    says = (f'The controller asks for a Sensor: {known}receive() returns at once, because the kernel has noted that '
                            f'the last send was refused. {self.plant_now(a)}')
                elif there and n >= 0:
                    name = f'waits-for-{self.tag("S", n + 1)}'
                    says = f'{c} has gone. {coming} is already in the controller\'s socket, so receive() returns at once. {self.plant_now(a)}'
                else:
                    name = f'waits-for-{self.tag("S", n + 1)}'
                    clock = ', and the clock cannot end this wait' if self.period else ''
                    how = ends if n >= 0 else 'only a Sensor or Ctrl-C, for there is no time limit yet'
                    says = f'{c[0].upper()}{c[1:]} has gone. The controller waits for {coming}{clock}: {how} can. {self.plant_now(a)}'
                    says = says.replace(', for there is no time limit yet can.', ' can, for there is no time limit yet.')
                    if not self.period:
                        says = says.replace(f'{coming}: only', f'{coming}. Only').replace(' can', ' can end this wait', 1)
                self.add(name, a, line, says)
                if self.run.name == 'frozen':
                    due, k = self.knows(a, line)['next'], 1  # the deadline of C(n + 1)
                    while due <= a:  # passed while an earlier Sensor was awaited, and named there
                        due, k = round(due + self.period, 3), k + 1
                    while due < b:
                        missed += 1
                        self.add(f'{NTH[missed - 1]}-missed-deadline', due, line, f'The deadline for C{self.readings[n][0] + k} passes, '
                                 f'and the controller does not notice. It is still inside receive(), waiting for {coming}; only '
                                 f'timer->wait() looks at the clock. {self.plant_now(due)}')
                        due, k = round(due + self.period, 3), k + 1
            elif line == 'compute':
                self.burst(a, b, before)
            elif line == 'slow':
                self.add(f'works-on-{self.tag("C", n)}', a, line, f'TANK_SLOW_MS makes {c} take {self.run.env["TANK_SLOW_MS"]} ms, as a long computation '
                         f'would. {self.plant_now(a)}')
            elif line == 'resend' and kind == 'work':
                self.add(f'try-{tries}-is-refused', a, line, 'Nothing was received, and heard_from_plant is false, so nobody was there '
                         f'yet: the controller pauses, then sends again. {self.plant_now(a)}')
            elif line == 'resend':
                self.add(f'pause-before-try-{tries + 1}', a, line, f'The controller sleeps {self.pause()} before it tries again. '
                         f'Nothing that Rumoca does can end this pause early. {self.plant_now(a)}')
            elif line == 'refused':
                self.add('learns-the-plant-is-gone', a, line, 'Nothing was received, but heard_from_plant is true, so this is not a '
                         'plant that has yet to start. socket.refused() says that it is gone, and the program ends.')
            elif line == 'silence':
                self.add('gives-up', a, line, f'{silence / 1000:.0f} s has passed without a Sensor. Nothing was refused, so the program '
                         'cannot tell why; it says so and ends.')
            elif line == 'ctrlc':
                self.add('sees-the-flag', a, line, 'The signal has ended receive() with nothing received, and stop_requested is set, '
                         f'so main returns. {self.plant_now(a)}')
        if self.ctl['end'] and self.ms(self.ctl['end']) < self.end:
            self.add('controller-exits', self.ms(self.ctl['end']), '', 'The controller has ended; controller.csv is written.')

    def pause(self):
        return '20 ms' if self.run.tank == 'tank-level' else '1 s'

    def burst(self, a, b, before):
        """From receive()'s return to the next stop: a reading, perhaps keys, perhaps the send."""
        n, line, keys = self.newest(a), self.line, []
        c, s, manual = f'C{self.readings[n][0]}', f'S{self.readings[n][0]}', self.cycles[n][4]
        waited = before[1] - before[0] if before else 0
        keys = [k for k in self.keys[n] if a <= k[0] <= b]
        branch = [line['auto'] if manual else line['manual']]
        skip = branch + ([] if n == 0 else [line['timer']]) + list(range(line['keys'] + 1, line['after keys']))
        sent = next((k['at'] for k in self.commands if k['n'] == n and a <= k['at'] <= b), None)
        old, newer = a - next(t for t, k in self.sensors if k == self.readings[n][0]), 0
        newer = sum(t <= a and k > self.readings[n][0] for t, k in self.sensors)
        says = f'{s} arrives, after a wait of {waited:.0f} ms.' if waited > 5 and self.lockstep else f'{s} arrives.'
        if old > 20:
            says = f'The controller takes {s} from its socket: it is {old:.0f} ms old' + (f', and {newer} newer {"one waits" if newer == 1 else "ones wait"} behind it.' if newer else '.')
        if n == 0:
            says += ' It is the first: heard_from_plant becomes true' + (', and the timer starts, so its deadlines count from here.' if self.period else '.')
        if keys:
            says += f' The program then looks for keys, and finds one. {self.plant_now(a)}'
            skip = [i for i in range(line['last']) if i > line['keys'] or i == line['timer']]
        else:
            work = f'takes the operator\'s inflow for {c}' if manual else f'works out {c}'
            says += f' In one burst the controller reads the keys, writes a row of controller.csv and {work}. {self.plant_now(a)}'
        self.add(f'reads-{self.tag("S", n)}', a, 'compute', says, skip)
        for at, key in keys:
            was, i, now = self.cycles[n - 1], self.cycles[n][2], self.cycles[n][3]
            did = (f'raises the operator\'s inflow by 0.05, to {now:.4f}.' if key == 'u' else
                   f'switches the pump to manual, which holds the inflow where it was: {now:.4f}.' if manual else
                   f'gives control back. take_over_from() sets the integral so that the output starts from the operator\'s {was[3]:.4f}; '
                   f'after this cycle\'s own update I is {i:.4f}, and the inflow {now:.4f}.')
            self.add(self.key_name('reads', at, key), at, 'keys', f'console.key() finds {key}, and apply_key() {did} {c} will carry it.',
                     branch)
        if sent is not None:
            self.add(f'sends-{self.tag("C", n)}', sent, 'send', f'{c} leaves at once: there is no timer to hold it. {self.plant_now(sent)}')

    def key_name(self, verb, at, key):
        """`presses-m`, and `presses-m-again` for the second of the run."""
        earlier = sum(k == key and self.ms(t) < at for t, k in (self.ctl['keys'] if verb == 'reads' else
                      [(t, k) for t, who, k in self.run.events if who == 'key']))
        return f'{verb}-{key}' + ('' if not earlier else '-again')

    def plant_in_lockstep(self):
        labels = {self.ms(t): what for t, who, what in self.run.events if who == 'plant'}
        woken = None
        for a, b, kind, says, _ in self.plant_lane:
            if a <= 0 or a < self.opened - 0.5:
                continue
            done = [n for t, n in self.sensors if t <= a]
            c = f'C{done[-1]}' if done else 'the first Command'
            if kind == 'frozen':
                woken = b
                self.add('plant-freezes', a, self.where(a), f'SIGSTOP freezes the plant while it waits for {c}. Nothing tells the '
                         f'controller. {self.controller_now(a)}')
            elif a == woken:
                self.add('plant-resumes', a, self.where(a), f'SIGCONT lets the plant run again. {c} is already in its socket, so it has '
                         f'nothing to wait for. {self.controller_now(a)}')
            elif says == PRINTS:
                self.add(f'plant-prints-after-S{done[-1]}', a, self.where(a), 'Every 10 passes Rumoca prints a line about its progress, and '
                         f'only then looks for {c}. {self.controller_now(a)}')
            elif kind == 'other' and b - a > 0.5:  # a shorter wait is not there in every run, so it gets no name
                if done:
                    self.add(f'plant-waits-after-S{done[-1]}', a, self.where(a), f'The plant has finished its step. Only {c} can end its '
                             f'wait. {self.controller_now(a)}')
        for at, what in labels.items():
            if what == 'killed':
                self.add('plant-is-killed', at, self.where(at), 'SIGKILL ends Rumoca on the spot, and the kernel closes its port. Nothing '
                         f'tells the controller. {self.controller_now(at)}')
            if what == 'asked to stop':
                self.add('plant-is-asked-to-stop', at, self.where(at), 'SIGINT reaches Rumoca, which notes the request. But it is waiting '
                         f'for a Command, and goes on waiting. {self.controller_now(at)}')
        # From the messages, not from the lane: a plant that finds a Command waiting does not stop.
        for c in self.commands:
            if c['read'] is None or not 0 < c['read'] < self.end:
                continue
            at, reply = c['read'], next((n for t, n in self.sensors if t > c['read']), None)
            name = f'plant-reads-{c["tag"]}' if c['n'] >= 0 else 'plant-reads-the-first-command'
            does = (f'The plant takes {c["tag"]}, steps the tank 0.1 s with that inflow, and sends S{reply}.' if reply is not None else
                    f'{c["tag"]} ends the plant\'s wait. Rumoca takes it, sees the request to stop, and exits without answering.')
            self.add(name, at, self.where(at), f'{does} {self.controller_now(at)}')
        if 0 < self.opened < self.end:
            self.add('plant-opens-its-port', self.opened, self.where(self.opened), 'Rumoca has compiled the model and opens its port. '
                     f'From now on a Command is kept for it. {self.controller_now(self.opened)}')
        if self.over < self.end and 'killed' not in labels.values():
            self.add('plant-exits', self.over, self.where(self.over), 'Rumoca has exited, and its port is closed. The last Command was '
                     f'delivered, so nothing was refused, and nothing tells the controller. {self.controller_now(self.over)}')

    def plant_in_realtime(self):
        count = {0: 0, 2: 0}
        k = 0
        for a, b, kind, _, _ in self.plant_lane:
            if a <= 0:
                continue
            if kind == 'clock':
                if k:
                    self.add(f'plant-sleeps-after-pass-{k}', a, self.where(a), f'The pass is done, and the plant sleeps until its next one is '
                             f'due, whatever the controller does. {self.controller_now(a)}')
                continue
            k += 1
            took = [c for c in self.commands if c['read'] is not None and a - 0.01 <= c['read'] <= b]
            newest = [n for t, n in self.sensors if t < a][-1]
            name, reply = f'pass-{k}', next((n for t, n in self.sensors if a <= t <= b + 0.01), None)
            if not took and not any(c['at'] < a for c in self.commands):
                found = 'No Command has ever come, so the plant keeps the inflow it began with.'
            elif not took:
                count[0] += 1
                name = f'{NTH[count[0] - 1]}-pass-without-a-command'
                found = 'It finds no Command, and does not wait for one: it keeps the old inflow.'
                late = next((c for c in self.commands if c['at'] > a), None)
                if late and late['at'] - a < 5:
                    found += f' {late["tag"]} leaves {late["at"] - a:.2f} ms after the pass began.'
            else:
                c = took[-1]
                old = newest - self.readings[c['n']][0] if c['n'] >= 0 else None
                found = f'It finds {" and ".join(x["tag"] for x in took)}'
                if len(took) > 1:
                    count[2] += 1
                    name = f'{NTH[count[2] - 1]}-pass-with-two-commands'
                    found += ', and uses the newer'
                found += ('.' if old is None else ', which answers the newest Sensor: it is in time.' if old == 0 else
                          f'. The newest Sensor is S{newest}, so this answer is {old} Sensor{"s" if old > 1 else ""} old.')
            self.add(name, a, self.where(a), f'The plant\'s next pass begins. {found} It steps the tank and sends S{reply}. {self.controller_now(a)}',
                     also=f'pass-{k}' if name != f'pass-{k}' else None)

    def where(self, at):
        """What the controller runs at a time that is the plant's."""
        s = self.state(self.ctl_lane, at)
        if s is None:
            return ''
        line = 'resend' if s[4] == 'send' and self.newest(at) < 0 else s[4]
        if line == 'compute' and any(k['n'] == self.newest(at) and k['at'] <= at for k in self.commands):
            return 'send'
        if line == 'compute' and any(t <= at for t, _ in self.keys[self.newest(at)]):
            return 'keys'
        return line

    def tell(self):
        self.controller()
        self.plant_in_lockstep() if self.lockstep else self.plant_in_realtime()
        for t, who, what in self.run.events:
            at = self.ms(t)
            if who == 'key':
                self.add(self.key_name('presses', at, what), at, self.where(at), f'The operator presses {what}. Nothing wakes up: the key lies in '
                         f'the terminal until the loop looks for keys, after the next Sensor. {self.controller_now(at)}')
            if who == 'ctl':
                self.add('ctrl-c', at, self.where(at), 'SIGINT reaches the controller. The handler only sets stop_requested, but a signal '
                         f'also interrupts the system call that waits. {self.plant_now(at)}')
        self.out = sorted((m for m in self.out if 0 <= m['at'] <= self.end), key=lambda m: m['at'])
        before = None
        for m in self.out:
            m['changed'] = [k for k, v in m['now'].items() if k not in ('gone', 'next') and before and before[k] != v]
            before = m['now']
            if m['line'] in ('compute', 'keys') and not m['skip']:  # a moment of the plant's, in the same burst
                m['skip'] = next(o['skip'] for o in reversed(self.out[:self.out.index(m)]) if o['line'] == m['line'] and o['skip'])
        names = [n for m in self.out for n in (m['name'], m.get('also')) if n]
        assert len(set(names)) == len(names), f'two moments share a name: {names}'
        return {'moments': self.out, 'checked': self.checked}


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


def the_parts(lines):
    """The lines that can run at each kind of moment, as ranges: which did run is gcov's to say."""
    at = lambda text, start=0: next(i for i in range(start, len(lines)) if text in lines[i])
    receive, wait, slow, timer = at('stop_requested);'), at('timer->wait();'), at('(slow_ms));'), at('        if (timer) {')
    timer = at('        if (timer) {', slow)
    nothing, body = receive + 1, at('// The first deadline is counted')
    return {'receive': [[1, receive]], 'ctrlc': [[nothing, at('return 0;')]], 'resend': [[nothing, at('continue;')]],
            'refused': [[nothing, at('return 1;')]], 'silence': [[nothing, body - 1]],
            'compute': [[nothing, nothing], [body - 1, timer]], 'keys': [[at('console.key()'), timer]],
            'slow': [[slow, slow]], 'wait': [[wait, wait]], 'send': [[wait + 1, len(lines) - 1]]}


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


def waits_after(n):
    """Where the controller begins to wait, once its n-th Command has gone: a picture that began
    inside a wait, or inside the work, would tell only the rest of it."""
    return lambda ctl, plant: next(w[0] for w in ctl['waits'] if w[2] == 'plant' and w[0] > ctl['sends'][n][0])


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
    'unpaced': (waits_after(19), send(23, -5e-5)),
    'working': (waits_after(20), send(23, -5e-5)),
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


# What a picture must show; a recording without it is made again. When a command meets a pass
# depends on how the two programs' timers happen to start.
MUST = {'misses': {'first-pass-without-a-command', 'first-pass-with-two-commands'}}  # and no second one

# Where each picture begins and ends, for counting: after so many messages sent, or received.
SENT, GOT = r'sendto\(', r'recvfrom\(3.*\) = \d'
COUNTED = {
    'paced': ((SENT, 5), (SENT, 10)), 'first': ((SENT, 3), (GOT, 3)), 'frozen': ((SENT, 7), (SENT, 13)),
    'crash': ((SENT, 6), None), 'asked': ((SENT, 6), None), 'ctrlc': ((SENT, 6), None),
    'manual': ((SENT, 11), (SENT, 18)), 'keeping': ((SENT, 8), (SENT, 13)), 'misses': (None, (SENT, 8)),
    'slow': (None, (SENT, 10)),
}

BRIEF = ('unpaced', 'working')


def block(page, name):
    m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', page, re.S)
    return m, json.loads(m[2].strip() or '{}')


def fill(page, name, text):
    m, _ = block(page, name)
    return page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):]


def record(name):
    for _ in range(40):
        run = draw(globals()[name](), *WINDOWS[name])
        names = {m['name'] for m in run['moments']}
        if name not in MUST or names >= MUST[name] and not any(n.startswith('second-') for n in names):
            return run
    raise SystemExit(f'{name}: no recording shows {MUST[name]}')


def look_up(link):
    """Print what the page holds for a link to a moment."""
    _, runs = block(open(PAGE).read(), 'runs')
    scenario, _, name = link.split('#')[-1].partition('/')
    known = runs.get(scenario, {}).get('moments', [])
    i = next((i for i, m in enumerate(known) if name in (m['name'], m.get('also'))), None)
    if i is None:
        raise SystemExit(f'no moment "{name}" in "{scenario}"; it has: ' + ', '.join(m['name'] for m in known))
    run, m = runs[scenario], known[i]
    zero = next(x['at'] for x in run['messages'] if x['from'] == 'ctl')
    print(f"{scenario}/{name}, {m['at'] - zero:.3f} ms\n{m['say']}\nline: {m['line']}\n{json.dumps(m['now'])}\nchanged: {m['changed']}")
    for who in ('ctl', 'plant'):
        s = next((s for s in run[who] if s[0] <= m['at'] < s[1]), None)
        print(f'{who}:', f'{s[3]}, {s[0] - zero:.3f} to {s[1] - zero:.3f} ms' if s else 'not running')
    for x in run['messages']:
        if x['at'] <= m['at'] and (x['read'] is None or x['read'] > m['at']):
            print('on its way or unread:', x)
    print('before:', known[i - 1]['name'] if i else None, ' after:', known[i + 1]['name'] if i + 1 < len(known) else None)


# strace slows both programs, and that decides who waits when nothing else does. This times the
# plant's receives from inside its own process instead, which costs it two reads of the clock.
TIMER = r"""
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <time.h>
static struct { long ns, slept; } took[20000];
static int n;
static long now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000000000L + t.tv_nsec; }
static long sleeps(void) { struct rusage u; getrusage(RUSAGE_THREAD, &u); return u.ru_nvcsw; }
static void tell(void) {
    FILE* f = fopen(getenv("TIMER_OUT"), "w");
    for (int i = 0; i < n; i++) fprintf(f, "%ld %ld\n", took[i].ns, took[i].slept);
    fclose(f);
}
ssize_t recvfrom(int s, void* b, size_t l, int f, struct sockaddr* a, socklen_t* al) {
    static ssize_t (*real)(int, void*, size_t, int, struct sockaddr*, socklen_t*);
    if (!real) { real = dlsym(RTLD_NEXT, "recvfrom"); atexit(tell); }
    const long slept = sleeps(), began = now();
    const ssize_t got = real(s, b, l, f, a, al);
    const long ended = now();
    if (got > 0 && n < 20000) { took[n].ns = ended - began; took[n++].slept = sleeps() - slept; }
    return got;
}
"""


def untraced():
    """How long the plant waits in the first picture's scenario, over whole runs without strace."""
    open(OUT + '/timer.c', 'w').write(TIMER)
    subprocess.run(['gcc', '-std=gnu11', '-O2', '-shared', '-fPIC', OUT + '/timer.c', '-o', OUT + '/timer.so'], check=True)
    for i in range(3):
        run = Untraced('untraced', env={'TIMER_OUT': f'{OUT}/took', 'TANK_DURATION': '60'}).end()
        rows = [[int(v) for v in line.split()] for line in open(f'{OUT}/took')][1:]  # the first waited for the controller
        us = sorted(ns / 1e3 for ns, _ in rows)
        print(f'  {len(rows)} receives; the plant slept in {sum(s > 0 for _, s in rows)}; median {us[len(us) // 2]:.1f} us, '
              f'longest {us[-1]:.0f} us, over 20 us: {sum(v > 20 for v in us)}')


class Untraced(Run):
    def strace(self, who, command, stdin, *more):
        env = dict(self.env, LD_PRELOAD=OUT + '/timer.so') if who == 'plant' else self.env
        # A shell is the parent, as strace is, so that the program is a child here too.
        return subprocess.Popen(['sh', '-c', '"$@"; exit $?', 'sh', *command], cwd=self.dir, env=env, stdin=stdin,
                                stdout=open(f'{self.dir}/{who}.log', 'w'), stderr=subprocess.STDOUT)

    def trace(self, who):  # nothing was traced; say that the port is open once the kernel does
        return 'htons(4244)' if ':1094 ' in open('/proc/net/udp').read() else ''


def main():
    asked = sys.argv[1:]
    if asked == ['--untraced']:
        return untraced()
    if asked[:1] == ['--at']:
        return look_up(asked[1])
    page = open(PAGE).read()
    _, runs = block(page, 'runs')
    _, loop = block(page, 'loop')
    first, lines = the_loop()
    if '--loop' in asked or not asked or loop.get('lines') != lines:
        loop = {'picture': {n: count_lines(n, *COUNTED[n]) for n in COUNTED},
                'run': {n: count_lines(n, None, None) for n in (*COUNTED, *BRIEF)}}
        # Too short to mark its beginning and end: what ran in every cycle ran in the picture.
        for n in BRIEF:
            loop['picture'][n] = [c and (c if c > 5 else 0) for c in loop['run'][n]]
    loop = {'first': first, 'lines': lines, 'parts': the_parts(lines), 'picture': loop['picture'], 'run': loop['run']}
    if '--loop' not in asked:
        for name in asked or WINDOWS:
            runs[name] = record(name)
    page = fill(page, 'runs', '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(runs[k], separators=(',', ':')) for k in WINDOWS if k in runs) + '\n}')
    # "</" would end the script element.
    page = fill(page, 'loop', json.dumps(loop, separators=(',', ':'), ensure_ascii=False).replace('</', '<\\/'))
    open(PAGE, 'w').write(page)


if __name__ == '__main__':
    try:
        main()
    finally:
        shutil.rmtree(OUT)
