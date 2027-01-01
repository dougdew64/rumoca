import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
    assemblePage, isPage, linkTarget, pageTitle, parsePageRequest, restoredPlace,
} from '../out/page_tab.js';
import { itemsRecord, parseOpenRequest } from '../out/report_command.js';

const hrw = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const repo = path.dirname(hrw);
const cosim = name => path.join(hrw, 'examples', 'cosim', name);
const read = f => fs.readFileSync(f, 'utf-8');

describe('a page of recorded runs in a tab', () => {
    it('reads a request, and a report request is not one', () => {
        const ask = { version: 2, seq: 7, page: '/p.html', place: 'delay/1300-ms' };
        assert.deepEqual(parsePageRequest(ask), { seq: 7, page: '/p.html', place: 'delay/1300-ms' });
        assert.equal(parseOpenRequest(ask), undefined);
        for (const wrong of [null, {}, { ...ask, version: 1 }, { ...ask, page: '' }, { ...ask, seq: 'x' }]) {
            assert.equal(parsePageRequest(wrong), undefined);
        }
    });

    it('shows only pages under hrw/', () => {
        assert.ok(isPage(cosim('lateness.html'), hrw));
        for (const wrong of ['/etc/x.html', cosim('code_page.js'), path.join(hrw, '..', 'x.html'), `${hrw}2/x.html`]) {
            assert.ok(!isPage(wrong, hrw), wrong);
        }
    });

    for (const name of ['lateness.html', 'deadline_wait.html', 'timelines.html']) {
        it(`puts everything ${name} loads into its text`, () => {
            const html = assemblePage(cosim(name), hrw, read, 'a/"b"');
            assert.doesNotMatch(html, /<link rel="stylesheet"/);
            assert.doesNotMatch(html, /<script src=/);
            assert.ok(html.includes(read(cosim('code_page.js'))), 'the shared script, character for character');
            assert.ok(html.includes(read(path.join(hrw, 'src', 'gather.js'))), 'the tray');
            assert.ok(html.includes('<meta name="hrw-place" content="a/&quot;b&quot;">'));
            assert.ok(html.includes(`<meta name="hrw-page" content="${cosim(name)}">`));
            assert.ok(!html.includes('<meta name="hrw-within"'));
            assert.notEqual(pageTitle(html, name), name);
        });
    }

    it('brings along the page shown inside the timelines', () => {
        const html = assemblePage(cosim('timelines.html'), hrw, read);
        const text = /<script type="application\/json" id="hrw-blocks">(.*?)<\/script>/s.exec(html)[1];
        assert.ok(html.indexOf('id="hrw-blocks"') < html.indexOf('function opener'));
        const inner = JSON.parse(text)['deadline_wait.html'];
        assert.ok(inner.includes('<meta name="hrw-within"') && inner.trimEnd().endsWith('</html>'));
    });

    it('opens what a link names, and nothing outside the repository', () => {
        const from = cosim('timelines.html');
        const to = (message, at = from) => linkTarget(message, at, repo, fs.existsSync);
        assert.deepEqual(to({ kind: 'open-link', to: 'lateness.html#delay/none' }), { page: cosim('lateness.html'), place: 'delay/none' });
        assert.deepEqual(to({ kind: 'open-link', to: 'tank-level/controller/main.cpp' }), { file: cosim('tank-level/controller/main.cpp') });
        assert.deepEqual(to({ kind: 'open-page', to: 'examples/cosim/timelines.html#frozen' }, '/r.html'), { page: from, place: 'frozen' });
        for (const wrong of [{ kind: 'open-link', to: 'none.html' }, { kind: 'open-link', to: '../../../../x' },
            { kind: 'open-page', to: 'Cargo.toml' }, { kind: 'items', to: 'lateness.html' }, null]) {
            assert.equal(to(wrong), undefined);
        }
    });

    it('keeps a gathered moment, its page and its place', () => {
        const item = { kind: 'moment', stage_key: null, stage_name: 'lateness.html', path: ['delay', 'none'], text: 'No added delay.' };
        const record = itemsRecord({ kind: 'items', page: 'lateness.html', items: [item, { ...item, text: ' ' }] }, '/p/lateness.html', 1);
        assert.equal(record.page, 'lateness.html');
        assert.deepEqual(record.items, [item], 'one with no words is dropped');
    });

    it('comes back where it was', () => {
        assert.deepEqual(restoredPlace({ page: '/p.html', place: 'a/b' }), { page: '/p.html', place: 'a/b' });
        assert.deepEqual(restoredPlace({ page: '/p.html', place: null }), { page: '/p.html', place: '' });
        assert.equal(restoredPlace({}), undefined);
    });
});
