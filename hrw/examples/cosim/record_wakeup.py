#!/usr/bin/env python3
"""Record the controller and the kernel together, while the controller waits for its deadlines, and
put three of the waits in deadline_wait.html, which timelines.html opens inside a wait.

    python3 record_wakeup.py          # asks for your password, because the kernel's events need root
    python3 record_wakeup.py --page   # only make the page's data again, from recordings/

Two runs of the real controller with the real Rumoca, in lockstep, one cycle every 100 ms:

    quiet     the machine as it is
    busy      the same, with two endless loops per processor, so that a thread that is ready
              may have to wait for its turn

Neither program runs under strace. perf writes down the kernel's own events on every processor,
with the names of the functions that led to each, and with times from CLOCK_MONOTONIC, the clock
that the controller's deadlines are on. So the deadline, the kernel's events and the late_us in
controller.csv can be compared without joining two runs. Recording an event takes time, about a
microsecond or more each, so the steps look longer than they are without it.

Only perf runs as root. The recordings stay in recordings/, which git ignores: they name every
program that ran on the machine meanwhile. The page calls those "another thread".

The waits on the page are chosen by rule, so that a new recording has the same three:

    quiet     the wait whose late_us is the median of the quiet run
    chosen    the median of the busy run's waits in which the thread was ready and ran at once
    queued    the busy run's wait in which the thread was ready, and not running, for longest

Every wait of both runs is checked first: the clock that late_us was read from must lie between the
kernel's record of the sleep's end and the controller's next system call.
"""
import csv, json, os, re, shutil, signal, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
RUMOCA = os.path.join(HERE, '../../../target/release/rumoca')
OUT = os.path.join(HERE, 'recordings')
RUNS = {'quiet': (6, 0), 'busy': (25, 2)}  # seconds, endless loops per processor
EVENTS = ['syscalls:sys_enter_clock_nanosleep', 'syscalls:sys_exit_clock_nanosleep',
          'syscalls:sys_enter_sendto', 'syscalls:sys_enter_recvfrom', 'syscalls:sys_exit_recvfrom',
          'timer:hrtimer_start', 'timer:hrtimer_cancel', 'timer:hrtimer_expire_entry', 'timer:hrtimer_expire_exit',
          'irq_vectors:local_timer_entry', 'irq_vectors:local_timer_exit', 'irq_vectors:reschedule_entry',
          'irq_vectors:call_function_single_entry', 'power:cpu_idle', 'sched:sched_waking', 'sched:sched_wakeup',
          'sched:sched_migrate_task', 'sched:sched_wake_idle_without_ipi', 'sched:sched_switch']
DEADLINE_REGISTER = ['-e', 'msr:write_msr', '--filter', 'msr == 0x6e0']  # IA32_TSC_DEADLINE
SETTLE = 2.5  # seconds for perf to start


def endless(count):
    """Processes that only compute, named "busy" so that the recording can tell them apart."""
    pids = []
    for _ in range(count):
        pid = os.fork()
        if pid == 0:
            open('/proc/self/comm', 'w').write('busy')
            parent = os.getppid()
            while True:
                for _ in range(2_000_000):
                    pass
                if os.getppid() != parent:
                    os._exit(0)
        pids.append(pid)
    return pids


def listening(port):
    return any(line.split()[1].endswith(f':{port:04X}') for line in open('/proc/net/udp').readlines()[1:])


def record(name):
    seconds, loops = RUNS[name]
    where = tempfile.mkdtemp(prefix='wakeup-')
    os.makedirs(where + '/build')
    for f in os.listdir(f'{HERE}/tank-level'):
        if f.endswith(('.toml', '.mo', '.fbs')):
            shutil.copy(f'{HERE}/tank-level/{f}', where)
    shutil.copy(f'{HERE}/tank-level/build/tank.bfbs', where + '/build')
    data, busy, plant, ctl = f'{OUT}/{name}.perf', [], None, None
    print(f'{name}: about {SETTLE + seconds + 4:.0f} s', flush=True)
    perf = subprocess.Popen(
        ['sudo', 'perf', 'record', '-a', '-k', 'CLOCK_MONOTONIC', '-m', '4M', '-g', '--kernel-callchains', '-o', data,
         *[x for e in EVENTS for x in ('-e', e)], *DEADLINE_REGISTER, '--', 'sleep', str(SETTLE + seconds + 3)],
        stdout=subprocess.DEVNULL, stderr=open(f'{OUT}/{name}.perf.log', 'w'))
    try:
        time.sleep(SETTLE)
        if perf.poll() is not None:
            raise SystemExit('perf stopped:\n' + open(f'{OUT}/{name}.perf.log').read())
        busy = endless(loops * os.cpu_count())
        plant = subprocess.Popen([RUMOCA, 'sim', '-c', 'rumoca-scenario.toml'], cwd=where, stdin=subprocess.DEVNULL,
                                 stdout=open(where + '/plant.log', 'w'), stderr=subprocess.STDOUT)
        for _ in range(2000):
            if listening(4244):
                break
            time.sleep(0.005)
        time.sleep(0.3)
        ctl = subprocess.Popen([f'{HERE}/tank-level/build/tank_controller'], cwd=where, stdin=subprocess.DEVNULL,
                               stdout=open(where + '/ctl.log', 'w'), stderr=subprocess.STDOUT,
                               env=dict(os.environ, TANK_PERIOD_MS='100', TANK_DURATION=str(seconds - 2)))
        code = ctl.wait(seconds + 10)
    finally:
        for pid in busy:
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
        for p in (plant, ctl):
            if p and p.poll() is None:
                p.send_signal(signal.SIGINT)
                try:
                    p.wait(4)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
    perf.wait()
    shutil.copy(where + '/controller.csv', f'{OUT}/{name}.csv')
    said = open(where + '/ctl.log').read().strip().splitlines()[-1]
    with open(f'{OUT}/{name}.txt', 'w') as text:  # root, to name the kernel's functions
        subprocess.run(['sudo', 'perf', 'script', '-i', data, '--ns', '-F', 'comm,pid,tid,cpu,time,event,trace,ip,sym'],
                       stdout=text, stderr=open(f'{OUT}/{name}.script.log', 'w'))
    shutil.rmtree(where)
    json.dump({'pid': ctl.pid, 'plant': plant.pid, 'exit': code, 'slack_ns': int(open('/proc/self/timerslack_ns').read()),  # inherited by the controller
                'kernel': os.uname().release,
               'date': time.strftime('%Y-%m-%d'), 'processors': os.cpu_count(), 'busy': len(busy)},
              open(f'{OUT}/{name}.json', 'w'))
    cycles = sum(1 for _ in open(f'{OUT}/{name}.csv')) - 1
    timers = sum(1 for line in open(f'{OUT}/{name}.txt') if 'hrtimer_start' in line and re.search(rf'\b{ctl.pid}\b', line))
    lost = re.findall(r'[Ll]ost.*', open(f'{OUT}/{name}.perf.log').read())
    if timers >= cycles - 2:  # the last rows may be written without a wait
        os.remove(data)  # the text holds all of it
    else:
        lost.append('INCOMPLETE: tell Claude, and keep recordings/ as it is')
    print(f'  controller: exit {code}: {said}\n  its timer was set {timers} times in {cycles} cycles', *lost, sep='\n  ' if lost else '')


# ── From a recording to the page ────────────────────────────────────────────────────────
PAGE = os.path.join(HERE, 'deadline_wait.html')
HEAD = re.compile(r'^\s*(.{1,16}?)\s+(-?\d+)/(-?\d+)\s+\[(\d+)\]\s+(\d+)\.(\d{9}):\s+(\w+:\w+): ?(.*)$')
SWITCH = re.compile(r'^(.*):(\d+) \[\d+\] (\S+) ==> (.*):(\d+) \[\d+\]')
AWAKE = 4294967295  # what power:cpu_idle writes when a processor leaves a sleep state
NTH = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth']


class Event:
    __slots__ = ('at', 'cpu', 'tid', 'kind', 'text', 'calls')

    def __init__(self, at, cpu, tid, kind, text):
        self.at, self.cpu, self.tid, self.kind, self.text, self.calls = at, cpu, tid, kind, text, []

    def value(self, name):
        return re.search(rf'(?:^| ){name}=(\S+)', self.text)[1]


def events(name):
    """What perf wrote, in order of time: each event with the functions that led to it, innermost first."""
    found, last = [], None
    for line in open(f'{OUT}/{name}.txt', errors='replace'):
        if not line.strip():
            last = None
        elif last and line[0] in ' \t' and not HEAD.match(line):
            last.calls.append(sys.intern(line.split()[1]))
        elif m := HEAD.match(line):
            last = Event(int(m[5]) * 10**9 + int(m[6]), int(m[4]), int(m[3]), sys.intern(m[7].split(':')[1]), m[8].strip())
            found.append(last)
        else:
            raise SystemExit(f'{name}: cannot read this line: {line}')
    return sorted(found, key=lambda e: e.at)


class Recording:
    def __init__(self, name):
        self.name, self.events = name, events(name)
        self.meta = json.load(open(f'{OUT}/{name}.json'))
        self.rows = list(csv.DictReader(open(f'{OUT}/{name}.csv')))
        self.pid = self.meta['pid']
        self.mine = [i for i, e in enumerate(self.events) if e.tid == self.pid and e.kind.startswith('sys_')]
        self.waits = [Wait(self, n, i) for n, i in enumerate(i for i in self.mine if self.events[i].kind == 'sys_enter_clock_nanosleep')
                      if n + 1 < len(self.rows)]


class Wait:
    """One call of PeriodicTimer::wait(). Times are in ns, on the controller's clock."""

    def __init__(self, rec, n, asks):
        ev, pid = rec.events, rec.pid
        self.rec, self.n, self.i, self.asks = rec, n, asks, ev[asks]
        self.step, self.late_us = int(rec.rows[n]['step']), int(rec.rows[n + 1]['late_us'])  # the row after says it
        self.k = next(j for j in rec.mine if ev[j].kind == 'sys_exit_clock_nanosleep' and j > asks)
        self.returns = ev[self.k]
        self.next = next(ev[j] for j in rec.mine if j > self.k)
        inside = ev[asks:self.k]
        self.sets = next((e for e in inside if e.kind == 'hrtimer_start' and e.tid == pid and 'hrtimer_wakeup' in e.text), None)
        if self.sets is None:
            raise SystemExit(f'{rec.name}, wait {n}: no timer was set')
        self.deadline, self.latest = int(self.sets.value('softexpires')), int(self.sets.value('expires'))
        timer = self.sets.value('hrtimer')
        self.expires = [e for e in inside if e.kind == 'hrtimer_expire_entry' and e.value('hrtimer') == timer][-1]
        self.wakes = next(e for e in inside if e.kind == 'sched_waking' and f'pid={pid} ' in e.text)
        self.ready = next(e for e in inside if e.kind == 'sched_wakeup' and f':{pid} ' in e.text and e.at >= self.wakes.at)
        self.runs = next(e for e in inside if e.kind == 'sched_switch' and e.at >= self.ready.at and f':{pid} [' in e.text.split('==>')[1])
        self.sleeps = next(e for e in inside if e.kind == 'sched_switch' and e.tid == pid)
        self.queued = self.runs.at - self.ready.at
        read = self.deadline + self.late_us * 1000  # late_us is cut to whole microseconds
        if not self.returns.at <= read + 1000 or not read <= self.next.at or self.next.kind != 'sys_enter_sendto':
            raise SystemExit(f'{rec.name}, wait {n}: late_us does not agree with the kernel')
        self.one_place = len({e.cpu for e in (self.asks, self.expires, self.runs, self.returns)}) == 1


def middle(waits):
    waits = sorted(waits, key=lambda w: w.late_us)
    return waits[len(waits) // 2]


def us(ns, digits=0):
    return f'{ns / 1000:,.{digits}f}'


class Story:
    """The moments of one wait, each with a sentence made from what was recorded."""

    def __init__(self, wait):
        self.w, self.rec, self.cpu = wait, wait.rec, wait.expires.cpu
        self.loops, self.out = {}, []
        self.start, self.end = wait.asks.at - 12_000, wait.next.at + 8_000
        self.here = [e for e in self.rec.events if e.cpu == self.cpu and wait.asks.at - 10**7 <= e.at <= self.end]
        self.lane()

    def who(self, comm, tid):
        if tid == self.rec.pid:
            return 'ctl', 'the controller'
        if tid == 0:
            return 'idle', 'the idle thread'
        if tid == self.rec.meta['plant'] or comm == 'rumoca':
            return 'plant', 'Rumoca'
        if comm == 'busy':
            self.loops.setdefault(tid, len(self.loops) + 1)
            return 'loop', f'endless loop {self.loops[tid]}'
        return 'other', 'another thread'

    def lane(self):
        """What the processor did: turns, sleep, and the interrupts from the deadline on."""
        self.turns, self.irqs, self.sleep = [], [], []
        for e in self.here:
            if e.kind == 'sched_switch':
                m = SWITCH.match(e.text)
                if self.turns:
                    self.turns[-1][1] = e.at
                self.turns.append([e.at, self.end, *self.who(m[4], int(m[5]))])
            elif e.kind == 'cpu_idle':
                if int(e.value('state')) == AWAKE:
                    if self.sleep:
                        self.sleep[-1][1] = e.at
                else:
                    self.sleep.append([e.at, self.end, int(e.value('state'))])
            elif e.kind == 'local_timer_entry':
                self.irqs.append([e.at, self.end])
            elif e.kind == 'local_timer_exit' and self.irqs:
                self.irqs[-1][1] = e.at

    def turn(self, at):
        return next(t for t in reversed(self.turns) if t[0] <= at)

    def asleep(self, at):
        return next((s for s in self.sleep if s[0] <= at < s[1]), None)

    def state(self, number):
        return open(f'/sys/devices/system/cpu/cpu{self.cpu}/cpuidle/state{number}/name').read().strip().split('_')[0]

    def knows(self, at, has):
        w, asleep, irq = self.w, self.asleep(at), next((q for q in self.irqs if q[0] <= at < q[1]), None)
        thread = 'running' if at < w.sleeps.at or at >= w.runs.at else 'asleep' if at < w.ready.at else 'ready, waiting its turn'
        cpu = f'asleep, {self.state(asleep[2])}' if asleep else 'in the timer interrupt' if irq else 'runs ' + self.turn(at)[3]
        return {'deadline_': f'{w.deadline / 1e9:.6f} s', 'timer': 'none' if at < w.sets.at or at >= w.expires.at else f'0 to {us(w.latest - w.deadline)} µs',
                'thread': thread, 'processor': cpu, 'waited': None if at < w.ready.at else us(min(at, w.runs.at) - w.ready.at, 0) + ' µs',
                'late_us': f'{w.late_us:,} µs' if has else None}

    def add(self, name, at, says, lines, event=None, has=False):
        self.out.append({'name': name, 'at': (at - self.w.deadline) / 1000, 'say': says, 'lines': lines, 'event': event and event.kind,
                         'who': event and ('the controller' if event.kind.startswith('sys_') else self.turn(event.at - 1)[3]),
                         'calls': event.calls if event and not event.kind.startswith('sys_') else [], 'now': self.knows(at, has)})

    def tell(self):
        w, c, cpu = self.w, f'C{self.w.step}', f'processor {self.cpu}'
        since = lambda e: us(e.at - w.deadline)
        slack = us(w.latest - w.deadline)
        self.add('asks-to-sleep', w.asks.at, f'{c} is ready {us(w.deadline - w.asks.at)} µs early. wait() has moved its deadline on by one period, '
                 'and gives it to clock_nanosleep. The thread enters the kernel.', ['advance', 'sleep'], w.asks)
        self.add('sets-the-timer', w.sets.at, f'The kernel starts a timer for this thread. It may go off from the deadline to {slack} µs after it. '
                 f'Those {slack} µs are the thread\'s timer slack: they let one interrupt serve several timers.', ['sleep'], w.sets)
        after = self.turn(w.sleeps.at)
        self.add('thread-sleeps', w.sleeps.at, f'The thread gives up {cpu}, which goes to {after[3]}. '
                 + ('Nothing else is ready there.' if after[2] == 'idle' else 'The controller now costs no processor time.'), ['sleep'], w.sleeps)
        if after[2] == 'idle':
            e = next(e for e in self.here if e.kind == 'cpu_idle' and e.at > w.sleeps.at)
            self.add('processor-sleeps', e.at, f'With nothing to run, the idle thread puts {cpu} into a sleep state, {self.state(int(e.value("state")))}. '
                     'Until the deadline it will wake for other work and sleep again, many times.', ['sleep'], e)
        now, deep = self.turn(w.deadline), self.asleep(w.deadline)
        doing = f'{cpu.capitalize()} sleeps, in state {self.state(deep[2])}' if deep else f'{cpu.capitalize()} runs {now[3]}'
        self.add('deadline-passes', w.deadline, f'The deadline. Nothing happens: the kernel has {slack} µs more. {doing}.', ['sleep'])
        self.add('timer-is-due', w.latest, f'The slack is used up: the timer is due now. {doing}, until the interrupt comes.', ['sleep'])
        begins = next(e for e in reversed(self.here) if e.kind == 'local_timer_entry' and e.at <= w.expires.at)
        ends = next(e for e in self.here if e.kind == 'local_timer_exit' and e.at >= w.expires.at)
        if deep:
            e = next(e for e in self.here if e.kind == 'cpu_idle' and e.at > w.deadline)
            self.add('processor-wakes', e.at, f'{cpu.capitalize()} has left its sleep state, {us(e.at - w.latest, 1)} µs after the timer was due. '
                     'The interrupt woke it, and its handler has not started yet.', ['sleep'], e)
        self.add('interrupt-begins', begins.at, 'The handler of the processor\'s own timer starts. '
                 + (f'It has interrupted {now[3]}.' if now[2] != 'idle' else 'It has interrupted the idle thread.'), ['sleep'], begins)
        self.add('timer-expires', w.expires.at, 'The handler finds that our timer\'s time has passed, and calls the timer\'s function: hrtimer_wakeup.',
                 ['sleep'], w.expires)
        self.add('wakes-the-thread', w.wakes.at, 'hrtimer_wakeup asks for the controller\'s thread to be made ready.', ['sleep'], w.wakes)
        self.add('thread-is-ready', w.ready.at, f'The thread is ready: it is in {cpu}\'s queue. It is not running, because the interrupt\'s handler '
                 'still has the processor.', ['sleep'], w.ready)
        switches = [e for e in self.here if e.kind == 'sched_switch' and w.ready.at < e.at < w.runs.at]
        if switches or w.queued > 100_000:
            then = f'The scheduler lets {now[3]} go on. The controller\'s thread is ready, and waits for its turn.'
        else:
            then = 'The idle thread sees that a thread is ready.' if now[2] == 'idle' else f'{now[3].capitalize()} does not go on: the scheduler takes the processor from it.'
        self.add('interrupt-ends', ends.at, 'The handler ends. ' + then, ['sleep'], ends)
        for n, e in enumerate(switches):
            old, new = self.turn(e.at - 1), self.turn(e.at)
            self.add(f'{NTH[n]}-turn-ends', e.at, f'{self.ending(e, old)} The scheduler chooses {new[3]}, and not the controller\'s thread, which has been ready for '
                     f'{us(e.at - w.ready.at)} µs. The recording shows the choice, not the reason for it.', ['sleep'], e)
        old = self.turn(w.runs.at - 1)
        chosen = ('The idle thread gives way at once' if old[2] == 'idle' else self.ending(w.runs, old).rstrip('.') if switches or w.queued > 100_000
                  else f'The scheduler stops {old[3]}{self.unfinished(w.runs)}')
        self.add('controller-is-chosen', w.runs.at, f'{chosen}, and {cpu} switches to the controller\'s thread. The thread was ready for {us(w.queued)} µs, '
                 'and is still inside the kernel.', ['sleep'], w.runs)
        self.add('sleep-returns', w.returns.at, 'clock_nanosleep returns 0: the time was reached, and no signal ended the sleep. wait() goes on, in the program.',
                 ['sleep'], w.returns)
        rest = w.late_us * 1000 - (w.latest - w.deadline) - w.queued
        self.add('reads-the-clock', w.deadline + w.late_us * 1000, f'wait() reads the clock and takes the deadline from it: {w.late_us:,} µs late. '
                 f'Of these, {slack} are the slack, {us(w.queued)} the thread was ready and not running, and {us(rest)} are the other steps.', ['clock'], has=True)
        self.add('sends-the-command', w.next.at, f'{c} leaves, {since(w.next)} µs after its deadline.', ['send'], w.next, has=True)
        self.out.sort(key=lambda m: m['at'])
        before = None
        for m in self.out:
            m['changed'] = [k for k, v in m['now'].items() if before and v != before[k]]
            before = m['now']
        return self.out

    def ending(self, switch, old):
        """Why the thread that ran had to stop, as far as it was recorded."""
        tick = any(e.kind == 'hrtimer_expire_entry' and 'function=hrtick' in e.text and switch.at - 12_000 < e.at < switch.at for e in self.here)
        return f'{old[3].capitalize()}\'s turn ends: ' + ('the scheduler\'s own timer, hrtick, has gone off.' if tick else 'it gives up the processor, or is stopped.')

    def unfinished(self, switch):
        """When the running thread's turn was set to end, if that lay ahead."""
        set_for = [int(e.value('expires')) for e in self.here if e.kind == 'hrtimer_start' and 'function=hrtick' in e.text and e.at < switch.at]
        return f', whose turn had {us(set_for[-1] - switch.at)} µs left' if set_for and set_for[-1] > switch.at else ''

    def draw(self):
        w, rel = self.w, lambda t: round((t - self.w.deadline) / 1000, 3)
        thread = [[self.start, w.sleeps.at, 'ctl', 'runs'], [w.sleeps.at, w.ready.at, 'asleep', 'asleep'],
                  [w.ready.at, w.runs.at, 'ready', 'ready, waits its turn'], [w.runs.at, self.end, 'ctl', 'runs']]
        # Between falling asleep and the last turn before the deadline: too much to draw, so it is summed up.
        a, b = w.sleeps.at, max(self.turn(w.deadline)[0], (self.asleep(w.deadline) or [0])[0], w.deadline - 40_000)
        slept = sum(max(0, min(s[1], b) - max(s[0], a)) for s in self.sleep)
        turns = sum(1 for t in self.turns if a < t[0] < b and t[2] != 'idle')
        first = self.turn(a)
        head = min(first[1], b, a + 25_000)
        cpu = [[self.start, a, 'ctl', 'the controller']]
        parts = [[a, head, first[2], first[3]]] + [[head, b, 'mixed', (f'asleep {100 * slept / (b - a):.0f}% of the time, and ' if slept else '') + f'{turns} turns of other threads']]
        for t in self.turns:
            if t[1] > b:
                parts.append([max(t[0], b), t[1], t[2], t[3]])
        for x, y, kind, says in parts:
            nap = next((s for s in self.sleep if kind == 'idle' and s[0] < y and s[1] > x), None)
            if nap:
                cuts = [(x, max(x, nap[0]), 'idle', 'the idle thread'), (max(x, nap[0]), min(y, nap[1]), 'asleep', f'asleep, {self.state(nap[2])}'),
                        (min(y, nap[1]), y, 'idle', 'the idle thread')]
                cpu += [list(p) for p in cuts if p[1] > p[0]]
            else:
                cpu.append([x, y, kind, says])
        return {'start': rel(self.start), 'end': rel(self.end), 'cut': [rel(head), rel(b)], 'latest': rel(w.latest), 'cpu_number': self.cpu,
                'thread': [[rel(x), rel(y), k, t] for x, y, k, t in thread], 'cpu': [[rel(x), rel(y), k, t] for x, y, k, t in cpu],
                'irqs': [[rel(q[0]), rel(q[1]), q[0] <= w.expires.at < q[1]] for q in self.irqs if q[0] >= w.deadline]}


def code_lines():
    """PeriodicTimer::wait() and the lines of main.cpp around the call, with what each stands for."""
    def cut(file, first, last):
        lines = open(f'{HERE}/tank-level/controller/{file}').read().split('\n')
        a = next(i for i, l in enumerate(lines) if first in l)
        b = next(i for i, l in enumerate(lines) if i >= a and last(l))
        return {'file': file, 'first': a + 1, 'lines': lines[a:b + 1]}
    wait = cut('periodic_timer.hpp', '// Sleep until the next deadline', lambda l: l == '    }')
    main = cut('main.cpp', '// Paced: hold the command', lambda l: 'socket.send(' in l)
    parts = {'advance': ['advance(deadline_'], 'sleep': ['while (clock_nanosleep('], 'clock': ['timespec now{};', 'clock_gettime(', 'return ('], 'send': ['worst_late_us =', 'socket.send(']}
    for block in (main, wait):
        block['parts'] = [next((p for p, texts in parts.items() if any(t in l for t in texts)), None) for l in block['lines']]
    main['parts'] = ['call' if 'timer->wait()' in l else p for l, p in zip(main['lines'], main['parts'])]
    return [main, wait]


def make_page():
    quiet, busy = Recording('quiet'), Recording('busy')
    at_once = [w for w in busy.waits if w.queued < 20_000 and w.one_place]
    chosen = {'quiet': middle(w for w in quiet.waits if w.one_place), 'chosen': middle(at_once),
              'queued': max((w for w in busy.waits if w.one_place), key=lambda w: w.queued)}
    runs = {}
    for name, wait in chosen.items():
        story, waits = Story(wait), wait.rec.waits
        moments = story.tell()
        runs[name] = {'moments': moments, **story.draw(), 'command': f'C{wait.step}', 'waits': len(waits), 'median': middle(waits).late_us,
                      'worst': max(w.late_us for w in waits), 'waited': sum(w.queued >= 500_000 for w in waits), 'date': wait.rec.meta['date'], 'kernel': wait.rec.meta['kernel']}
    page = open(PAGE).read()
    for block, value in (('runs', '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(v, separators=(',', ':'), ensure_ascii=False) for k, v in runs.items()) + '\n}'),
                         ('code', json.dumps(code_lines(), separators=(',', ':'), ensure_ascii=False).replace('</', '<\\/'))):
        opening = f'<script type="application/json" id="{block}">'
        before, after = page.split(opening)
        page = before + opening + '\n' + value + '\n' + after[after.index('</script>'):]
    open(PAGE, 'w').write(page)
    for name, run in runs.items():
        print(f'{name}: {run["command"]},', ', '.join(m['name'] for m in run['moments']))


def main():
    if sys.argv[1:] == ['--page']:
        return make_page()
    if subprocess.run(['sudo', '-v']).returncode:
        raise SystemExit('The kernel\'s events need sudo.')
    os.makedirs(OUT, exist_ok=True)
    for name in sys.argv[1:] or RUNS:
        record(name)
    make_page()
    print('Recorded. Nothing else to do here.')


if __name__ == '__main__':
    main()
