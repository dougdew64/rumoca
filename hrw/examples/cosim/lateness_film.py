#!/usr/bin/env python3
"""Put the recorded runs in lateness_film.html, and check what its sentences say.

    python3 -B lateness_film.py

It records nothing: it reads what record_lateness.py kept in recordings/lateness.
"""
import json, os, re, time

from record_lateness import HERE, KEPT, Run, median

PAGE = HERE + '/lateness_film.html'
RUNS = {'quiet': 'lockstep-quiet-1', 'busy': 'lockstep-busy-1', 'half': 'delay-5', 'one': 'delay-10'}
HELD = {'quiet': 0, 'busy': 0, 'half': 5, 'one': 10}      # passes each order is kept back


def main():
    R = {k: Run(n) for k, n in RUNS.items()}
    for k, r in R.items():
        assert r.first == 0
        # The pump follows each order that many passes after the reading it answers.
        assert all(r.q[i + 1 + HELD[k]] == r.answers[i] for i in range(len(r.q) - 1 - HELD[k])), k
    quiet, busy, half, one = R.values()
    at = lambda r, t: r.h[round(t * 10) - 1]
    # "65 millionths", the middle one, and one well into the run
    close = quiet.late.index(65, 120)
    assert median(quiet.late) == 65
    # "about three in four left almost at once", "about 5 thousandths"
    worst = busy.late.index(max(busy.late))
    assert abs(sum(v < 200 for v in busy.late) / len(busy.late) - .75) < .04 and 4750 < busy.late[worst] < 5250
    print('busy: under 200 us', sum(v < 200 for v in busy.late), 'of', len(busy.late), 'middle', median(busy.late))
    # "the fastest flow the pump can give, and then slower and slower flows": PiController's u_max is 1
    after = quiet.q[50:131]
    assert after[0] == 1 and after[-1] < .5 and all(a >= b for a, b in zip(after, after[1:]))
    # "rests near the line", by the end of that moment
    assert .98 < at(quiet, 13) < 1
    # "a hundred times the longest wait", "starts a little higher here"
    assert 95 < 500000 / busy.late[worst] < 105 and .03 < at(one, 5) - at(quiet, 5) < .07
    # one second: over the line from 7.6 s to 9.3 s, under it to 12.7 s, and each wave smaller
    assert at(one, 7.6) < 1 <= at(one, 7.7) and at(one, 9.3) >= 1 > at(one, 9.4) and at(one, 12.7) < 1 <= at(one, 12.8)
    far = [max(abs(at(one, t / 10) - 1) for t in range(a, b)) for a, b in ((77, 94), (94, 128), (128, 144), (144, 178), (178, 194), (194, 228))]
    assert far[0] > far[2] > far[4] and far[1] > far[3] > far[5] and max(abs(at(one, t / 10) - 1) for t in range(280, 341)) < .01
    data = {'date': time.strftime('%Y-%m-%d', time.localtime(os.path.getmtime(f'{KEPT}/{RUNS["quiet"]}/controller.csv'))), 'close': close, 'worst': worst}
    for k, r in R.items():
        data[k] = {'held': HELD[k], 'h': [round(v, 5) for v in r.h[:345]], 'q': [round(v, 4) for v in r.q[:345]], 'answers': [round(r.answers[i], 4) for i in range(345)]}
        if k in ('quiet', 'busy'):
            data[k]['late'] = r.late
    page = open(PAGE).read()
    m = re.search(r'(<script type="application/json" id="data">)(.*?)(</script>)', page, re.S)
    text = '{\n' + ',\n'.join(f'"{k}": ' + json.dumps(v, separators=(',', ':')) for k, v in data.items()) + '\n}'
    open(PAGE, 'w').write(page[:m.start(2)] + '\n' + text + '\n' + page[m.end(2):])


if __name__ == '__main__':
    main()
