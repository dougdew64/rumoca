"""What the recorders of crossing.html, lockstep_wait.html, realtime_wait.html and lost_order.html share: the code of both
programs as a page quotes it, and the calls of one traced run. side_by_side.js draws what they write."""
import json, os, re

import record_timelines as rt

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(HERE + '/../../..')
CTL = 'hrw/examples/cosim/tank-level/controller/'
LOOP = 'crates/rumoca-sim/src/scheduled_sim/executor.rs'
UDP = 'crates/rumoca-transport-udp/src/lib.rs'


def code(blocks):
    """Each block: (whose, file, the text that the first line and the last line hold, {part: texts}).
    The last line is the first one, from the first line on, that holds its text. After the file's name may
    stand a text to look below, for a first line found twice. A part's lines are found one after another."""
    out = []
    for who, file, first, last, parts in blocks:
        file, _, inside = file.partition(' ')
        lines = open(f'{ROOT}/{file}').read().split('\n')
        begin = next(i for i, line in enumerate(lines) if inside in line)
        at = [i for i, line in enumerate(lines) if first in line and i >= begin]
        assert len(at) == 1 or inside, (file, first, at)
        end = next(i for i in range(at[0], len(lines)) if last in lines[i])
        shown, named = lines[at[0]:end + 1], [None] * (end + 1 - at[0])
        for part, texts in parts.items():
            i = -1
            for text in texts:
                i = next(j for j in range(i + 1, len(shown)) if text in shown[j])
                assert named[i] is None, (file, text)
                named[i] = part
        out.append({'who': who, 'file': file, 'first': at[0] + 1, 'lines': shown, 'parts': named})
    return out


def read(run):
    """The calls of each program's main thread: [name, start, end, result, the text of the call]."""
    out, ports = {}, getattr(run, 'ports', {'ctl': 4242, 'plant': 4244})
    for who in ('ctl', 'plant'):
        traced = list(rt.calls(run.trace(who)))
        # The thread that opens the socket of this program's port is the one that uses it.
        thread, fd = next((t, re.match(r'bind\((\d+)', c)[1]) for t, _, c, _ in traced
                          if c.startswith('bind(') and f'htons({ports[who]})' in c)
        out[who] = []
        for t, at, call, took in traced:
            name = call.split('(')[0]
            if t != thread or not (name in ('clock_nanosleep', 'exit_group')
                                   or call.startswith((f'{name}({fd},', f'{name}({fd} '))):
                continue
            out[who].append([name, at, at + took, call.rsplit(') = ', 1)[-1], call])
    return out


def write(page, blocks, runs=None):
    """Put the code, and a new recording if there is one, into the page."""
    line = lambda v: json.dumps(v, ensure_ascii=False, separators=(',', ':'))
    text = open(f'{HERE}/{page}').read()

    def fill(name, what):
        m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', text, re.S)
        return text[:m.start(2)] + '\n' + what + '\n' + text[m.end(2):]
    if runs:
        text = fill('runs', '{\n' + ',\n'.join(f'"{k}": {line(v)}' for k, v in runs.items()) + '\n}')
    text = fill('code', '[\n' + ',\n'.join(line(b) for b in code(blocks)) + '\n]')
    open(f'{HERE}/{page}', 'w').write(text)
