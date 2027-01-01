#!/usr/bin/env python3
"""Put the recorded runs in talking_film.html, and check what its sentences say.

    python3 -B talking_film.py

It records nothing: it reads what record_timelines.py put in timelines.html.
"""
import json, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
PAGE, FROM = HERE + '/talking_film.html', HERE + '/timelines.html'


def block(page, name):
    m = re.search(rf'(<script type="application/json" id="{name}">)(.*?)(</script>)', page, re.S)
    return m, json.loads(m[2])


def taken(run):
    """What the film draws of a run, in ms after the picture's first order."""
    zero = next(m['at'] for m in run['messages'] if m['from'] == 'ctl')
    ms = lambda t: None if t is None else round(t - zero, 3)
    out = {who: [[ms(a), ms(b), kind] for a, b, kind, *_ in run[who]] for who in ('ctl', 'plant')}
    out['messages'] = []
    for m in run['messages']:
        kept = {'from': m['from'], 'at': ms(m['at']), 'read': ms(m['read']), 'lost': m['lost']}
        if m['from'] == 'ctl':
            kept['inflow'] = m['inflow']
        else:  # the reading, as the controller decoded it when it took it out
            now = next(x['now'] for x in run['moments'] if x['at'] >= m['read'] - 1e-6 and x['name'].startswith('reads-'))
            kept |= {'step': m['step'], 't': round(now['t'], 3), 'level': round(now['level'], 4)}
        out['messages'].append(kept)
    out['messages'].sort(key=lambda m: m['at'])
    out['tank'] = round(next(m['t'] for m in out['messages'] if m['from'] == 'plant') - .1, 3)
    opens = [ms(x['at']) for x in run['moments'] if x['name'] == 'plant-opens-its-port']
    if opens:
        out['opens'] = opens[0]
    return out


def check(film, runs):
    """Every sentence about a run, against the run."""
    state = lambda run, who, t: next((k for a, b, k in runs[run][who] if a <= t < b), None)
    sent = lambda run, who, a, b: [m for m in runs[run]['messages'] if m['from'] == who and a <= m['at'] < b]
    span = {m['name']: (m['run'], m['path'][0], m['path'][-1]) for m in film}
    for m in film:
        assert m['path'] == sorted(m['path']), m['name']
        assert all(runs[m['run']]['ctl'][0][0] <= t <= runs[m['run']]['ctl'][-1][1] for t in m['path']), m['name']
    # both asleep: the plant by its door, the controller by its clock
    for name in ('two-programs', 'asleep', 'by-the-door', 'by-the-clock', 'hold', 'wrong-speed', 'question'):
        run, _, t = span[name]
        assert (state(run, 'ctl', t), state(run, 'plant', t)) == ('clock', 'other'), name
    # lockstep: the alarm, the order, the bell, the step, the reading, and the next order is not posted yet
    (o,), (r,) = sent('paced', 'ctl', *span['order-leaves'][1:]), sent('paced', 'plant', *span['step'][1:])
    assert state('paced', 'ctl', o['at'] - 1) == 'clock' and state('paced', 'plant', o['at']) == 'other'
    assert span['bell'][1] < o['read'] < span['bell'][2] and state('paced', 'plant', o['read'] + .01) == 'work'
    assert state('paced', 'ctl', r['at']) == 'other' and span['reading'][1] <= r['read'] < span['reading'][2]
    assert not sent('paced', 'ctl', r['read'], span['hold'][2])
    # "the tank's time moves only when an order comes"
    for run in ('paced', 'first'):
        for m in sent(run, 'plant', -99, 1e9):
            assert any(0 < m['at'] - o['read'] < 1 for o in sent(run, 'ctl', -99, 1e9) if not o['lost']), m
    # "within two tenths of a thousandth of a second"
    assert max(m['read'] - m['at'] for m in sent('paced', 'ctl', -99, 1e9)) < .2
    # realtime: the plant never waits for a letter
    assert {k for *_, k in runs['misses']['plant']} == {'clock', 'work'}
    # an empty letterbox, the order just after, no one by the door, and a tenth of a second in the box
    _, a, b = span['empty']
    assert not [m for m in runs['misses']['messages'] if m['from'] == 'ctl' and m['read'] and a <= m['read'] < b] and sent('misses', 'plant', a, b)
    (late,) = sent('misses', 'ctl', *span['too-late'][1:])
    assert state('misses', 'plant', late['at']) == 'clock' and 95 < late['read'] - late['at'] < 105
    assert span['lies-there'][1] < late['read'] < span['lies-there'][2]
    # two orders, both taken out in one look, the first of them just too late for the look before
    _, a, b = span['two-orders']
    two = sent('misses', 'ctl', a, b)
    assert len(two) == 2 and all(442 < m['read'] < b for m in two) and two[0]['read'] < two[1]['read']
    assert 0 < two[0]['at'] - max(m['read'] for m in runs['misses']['messages'] if m['from'] == 'ctl' and m['read'] and m['read'] < two[0]['at']) < .05
    # one step of the tank in every tenth of a second
    steps = [m['at'] for m in sent('misses', 'plant', 0, 1e9)]
    assert all(99 < y - x < 101 for x, y in zip(steps, steps[1:]))
    # nobody there, then a letterbox, and the next order is kept
    assert sent('first', 'ctl', *span['nobody'][1:])[0]['lost'] and sent('first', 'ctl', *span['note'][1:])[0]['lost']
    _, a, b = span['found']
    (kept,) = sent('first', 'ctl', a, b)
    assert a < runs['first']['opens'] < kept['at'] and not kept['lost'] and sent('first', 'plant', a, b)


def main():
    page = open(PAGE).read()
    film = block(page, 'runs')[1]['film']['moments']
    _, recorded = block(open(FROM).read(), 'runs')
    runs = {name: taken(recorded[name]) for name in dict.fromkeys(m['run'] for m in film)}
    check(film, runs)
    m, _ = block(page, 'data')
    text = '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(v, separators=(',', ':')) for k, v in runs.items()) + '\n}'
    open(PAGE, 'w').write(page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):])


if __name__ == '__main__':
    main()
