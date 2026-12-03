/**
 * *HRW: Open Compilation Report* — its declared surface and the pure
 * helpers behind it (`src/report_command.ts`, which imports no `vscode`).
 */
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
    ITEMS_FILE,
    ITEMS_SEEN_FILE,
    OPEN_ACK_FILE,
    OPEN_REQUEST_FILE,
    cargoReportArgs,
    findRepoRoot,
    itemsRecord,
    isModelicaFile,
    openAck,
    openCodeRequest,
    openPageRequest,
    parseOpenRequest,
    bridgeDirOf,
    restoredPage,
    withPageMarker,
    cargoGuideArgs,
    chapterTitle,
    guideChapterStem,
    guidePagePath,
    repoRootFromExtension,
    reportOutPath,
    wasDelivered,
} from '../out/report_command.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PKG = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf-8'));

describe('compilation report command surface', () => {
    it('declares the command', () => {
        const cmds = PKG.contributes.commands.map(c => c.command);
        assert.ok(cmds.includes('hrw.compilationReport'));
    });

    it('offers it only on Modelica files, in every menu that lists it', () => {
        const entries = Object.values(PKG.contributes.menus)
            .flat()
            .filter(m => m.command === 'hrw.compilationReport');
        const menus = Object.entries(PKG.contributes.menus)
            .filter(([, list]) => list.some(m => m.command === 'hrw.compilationReport'))
            .map(([name]) => name)
            .sort();
        // `editor/context` is the right-click inside the text; `editor/title/context`
        // is the right-click on the tab. Doug looked for it in the first, which
        // only had the second (2026-12-02).
        assert.deepEqual(menus, ['commandPalette', 'editor/context', 'editor/title/context', 'explorer/context']);
        for (const entry of entries) {
            assert.equal(entry.when, 'resourceExtname == .mo');
        }
    });

    it('is registered by the extension, before the early return', () => {
        const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf-8');
        const register = src.indexOf('registerReportCommand(context, output)');
        const earlyReturn = src.indexOf('No .hrw-bridge directory found');
        assert.ok(register > 0, 'activate() must call registerReportCommand');
        assert.ok(register < earlyReturn,
            'registered after the bridge check, the command would not exist on a fresh checkout');
    });

    it('restores report and guide tabs after a reload', () => {
        // VS Code restores a webview tab only for a view type with a serializer, and only
        // if the extension activates for it.
        const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf-8');
        const register = src.indexOf('registerReportSerializer(context, output)');
        const earlyReturn = src.indexOf('No .hrw-bridge directory found');
        assert.ok(register > 0 && register < earlyReturn, 'registered before the early return');
        assert.ok(src.includes("registerWebviewPanelSerializer('hrwCompilationReport'"),
            'for the view type the tabs are created with');
        assert.ok(src.includes("createWebviewPanel(\n            'hrwCompilationReport'"),
            'which is the type the tabs are created with');
        assert.ok(PKG.activationEvents.includes('onWebviewPanel:hrwCompilationReport'),
            'and the extension activates to restore them');
        // The page records its path, under the name the serializer reads.
        const rust = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'compile_report.rs'), 'utf-8');
        assert.ok(rust.includes("meta[name=\"hrw-page\"]") && rust.includes('vscode.setState({ page: marker.content })'));
        assert.equal(restoredPage({ page: '/r/hrw/.hrw-bridge/guide/flatten.html' }), '/r/hrw/.hrw-bridge/guide/flatten.html');
        assert.equal(restoredPage(withPageMarkerState()), undefined);
    });
});

function withPageMarkerState() { return { page: '' }; }

describe('report command helpers', () => {
    const extension = path.join('/repo', 'hrw', 'vscode-extension');

    it('finds the repository root from the extension folder', () => {
        assert.equal(repoRootFromExtension(extension), path.resolve('/repo'));
    });

    it('accepts a candidate only if it holds hrw/Cargo.toml', () => {
        const present = new Set([path.join('/repo', 'hrw', 'Cargo.toml')]);
        const exists = file => present.has(file);
        // The unresolved symlink's "two up" is ~/.vscode: refused, so the
        // workspace folder after it is used.
        assert.equal(findRepoRoot(['/home/u/.vscode', '/repo'], exists), '/repo');
        assert.equal(findRepoRoot(['/home/u/.vscode'], exists), undefined);
    });

    it('resolves the extension symlink before going two folders up', () => {
        // The real install is a symlink; this is the case the arithmetic test missed.
        const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf-8');
        assert.match(src, /repoRootFromExtension\(fs\.realpathSync\(context\.extensionPath\)\)/);
    });

    it('the installed extension really resolves to this repository', () => {
        // On this machine the extension is installed as a symlink to this folder.
        // Skipped where it is not installed.
        const home = process.env.HOME ?? '';
        const dir = path.join(home, '.vscode', 'extensions');
        const link = fs.existsSync(dir)
            ? fs.readdirSync(dir).find(d => d.startsWith('dougdew64.hrw-debugger-bridge'))
            : undefined;
        if (!link) { return; }
        const root = repoRootFromExtension(fs.realpathSync(path.join(dir, link)));
        assert.equal(findRepoRoot([root], fs.existsSync), root);
        assert.equal(root, path.resolve(__dirname, '..', '..', '..'));
    });

    it('writes the report under hrw/.hrw-bridge/reports, named after the file', () => {
        assert.equal(
            reportOutPath('/repo', '/models/Rover.mo'),
            path.join('/repo', 'hrw', '.hrw-bridge', 'reports', 'Rover.html'),
        );
    });

    it('asks HRW for exactly one file target and the output path', () => {
        assert.deepEqual(cargoReportArgs('/models/Rover.mo', '/out/Rover.html'), [
            'run', '-q', '-p', 'hrw', '--', '--report', '--file', '/models/Rover.mo', '--out', '/out/Rover.html',
        ]);
    });

    it('turns the page\'s tray into the record the hook reads', () => {
        const record = itemsRecord({
            kind: 'items',
            model: 'Rover',
            source: '/m/Rover.mo',
            report_id: 'Rover@1',
            following: 'wheelbase',
            items: [
                { kind: 'node', stage_key: 'dae', stage_name: 'DAE', path: ['equations', 3, 'rhs'] },
                { kind: 'text', stage_key: 'dae', stage_name: 'DAE', path: [], text: 'der(v)' },
            ],
        }, '/r/Rover.html', 1234);
        assert.deepEqual(record, {
            version: 2,
            sent_at_ms: 1234,
            model: 'Rover',
            source: '/m/Rover.mo',
            report: '/r/Rover.html',
            report_id: 'Rover@1',
            following: 'wheelbase',
            from: null,
            items: [
                { kind: 'node', stage_key: 'dae', stage_name: 'DAE', path: ['equations', '3', 'rhs'] },
                { kind: 'text', stage_key: 'dae', stage_name: 'DAE', path: [], text: 'der(v)' },
            ],
        });
    });

    it('refuses what is not an items message, and drops items with nothing to ask about', () => {
        for (const bad of [null, {}, { kind: 'selection', text: 'x' }, { kind: 'items' }]) {
            assert.equal(itemsRecord(bad, '/r.html', 0), undefined, JSON.stringify(bad));
        }
        const record = itemsRecord({
            kind: 'items',
            items: [null, { kind: 'other' }, { kind: 'text', text: '   ' }, { kind: 'node', path: ['a'] }],
        }, '/r.html', 0);
        assert.deepEqual(record.items, [{ kind: 'node', stage_key: null, stage_name: null, path: ['a'] }]);
        assert.deepEqual(itemsRecord({ kind: 'items', items: [] }, '/r.html', 0).items, [],
            'an empty set is a record, so the caller can clear the file');
    });

    it('reads delivery the way the hook writes it', () => {
        assert.equal(wasDelivered({ items_mtime_ms: 1700000000123 }, 1700000000123.75), true);
        assert.equal(wasDelivered({ items_mtime_ms: 1700000000122 }, 1700000000123.75), false,
            'a set changed after delivery is not delivered');
        assert.equal(wasDelivered(null, 1), false);
    });

    it('writes every field the hook prints, under the name the hook reads', () => {
        // The hook is Rust (hrw/src/context_hook.rs, report_items and print_items);
        // a renamed field on either side would print an empty line, not an error.
        const hook = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'context_hook.rs'), 'utf-8');
        assert.ok(hook.includes(`bridge.join("${ITEMS_FILE}")`), 'the hook reads the file this writes');
        assert.ok(hook.includes(`bridge.join("${ITEMS_SEEN_FILE}")`), 'and writes the file this watches');
        assert.ok(hook.includes('"items_mtime_ms"'), 'under the field wasDelivered reads');
        const record = itemsRecord({
            kind: 'items',
            items: [{ kind: 'text', text: 'x' }],
        }, '/r.html', 0);
        const fnText = (name) => {
            const from = hook.slice(hook.indexOf(`fn ${name}`));
            return from.slice(0, from.indexOf('\n}\n'));
        };
        const body = fnText('report_items') + fnText('print_items');
        const recordReads = [...body.matchAll(/\br\["([a-z_]+)"\]/g)].map(m => m[1]);
        const itemReads = [...body.matchAll(/\bitem\["([a-z_]+)"\]/g)].map(m => m[1]);
        assert.ok(recordReads.length >= 4, `found the hook's record reads: ${recordReads}`);
        assert.ok(itemReads.length >= 4, `found the hook's item reads: ${itemReads}`);
        for (const field of recordReads) {
            assert.ok(field in record, `the hook reads "${field}", which the extension does not write`);
        }
        for (const field of itemReads) {
            assert.ok(field in record.items[0], `the hook reads item "${field}", which the extension does not write`);
        }
    });

    it('reads HRW\'s open request and answers it the way HRW reads the answer', () => {
        assert.deepEqual(
            parseOpenRequest({ version: 1, seq: 7, page: '/r/Rover.html', model: 'Rover', source: '/m/Rover.mo' }),
            { seq: 7, page: '/r/Rover.html', model: 'Rover', source: '/m/Rover.mo' },
        );
        for (const bad of [null, {}, { version: 2, seq: 1, page: '/p' }, { version: 1, page: '/p' },
            { version: 1, seq: 1, page: '' }]) {
            assert.equal(parseOpenRequest(bad), undefined, JSON.stringify(bad));
        }
        assert.deepEqual(openAck(7), { seq: 7, opened: true });
        assert.deepEqual(openAck(7, 'no page'), { seq: 7, opened: false, error: 'no page' });

        // The other side is Rust (hrw/src/compile_report.rs). A renamed file or
        // field would leave HRW waiting out its timeout on every export.
        const rust = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'compile_report.rs'), 'utf-8');
        assert.ok(rust.includes(`OPEN_REQUEST_FILE: &str = "${OPEN_REQUEST_FILE}"`));
        assert.ok(rust.includes(`OPEN_ACK_FILE: &str = "${OPEN_ACK_FILE}"`));
        const writer = rust.slice(rust.indexOf('pub fn request_open'), rust.indexOf('pub enum OpenAck'));
        for (const field of ['version', 'seq', 'page', 'model', 'source']) {
            assert.ok(writer.includes(`"${field}":`), `HRW writes "${field}"`);
        }
        const reader = rust.slice(rust.indexOf('pub fn read_open_ack'));
        for (const field of Object.keys(openAck(1, 'x'))) {
            assert.ok(reader.includes(`ack["${field}"]`), `HRW reads "${field}"`);
        }
    });

    it('reads a guide page\'s requests to open an example or code, and nothing else', () => {
        assert.equal(openPageRequest({ kind: 'open-page', page: '/g/examples/a.html' }), '/g/examples/a.html');
        for (const bad of [null, {}, { kind: 'open-page' }, { kind: 'open-page', page: '' }, { kind: 'items', page: '/p' }]) {
            assert.equal(openPageRequest(bad), undefined, JSON.stringify(bad));
        }
        assert.deepEqual(openCodeRequest({ kind: 'open-code', path: '/r/a.rs', line: 584 }), { path: '/r/a.rs', line: 584 });
        assert.deepEqual(openCodeRequest({ kind: 'open-code', path: '/r/a.rs', line: 'x' }), { path: '/r/a.rs', line: 1 },
            'a bad line opens the file at its top rather than nowhere');
        assert.equal(openCodeRequest({ kind: 'open-code' }), undefined);
        // The page's side is Rust (hrw/src/guide.rs's GUIDE_JS): the kinds and fields must match.
        const rust = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'guide.rs'), 'utf-8');
        assert.ok(rust.includes("kind: 'open-page', page:"), 'the guide posts open-page with page');
        assert.ok(rust.includes("kind: 'open-code', path:") && rust.includes('line: Number('), 'and open-code with path and line');
        assert.equal(itemsRecord({ kind: 'items', from: 'the guide chapter "Flatten"', items: [] }, '/g.html', 0).from,
            'the guide chapter "Flatten"');
    });

    it('marks a page with its own path, and finds its bridge directory', () => {
        const html = '<!doctype html>\n<html>\n<head>\n<title>t</title></head><body></body></html>';
        const marked = withPageMarker(html, '/r/hrw/.hrw-bridge/guide/a "b".html');
        assert.ok(marked.includes('<head>\n<meta name="hrw-page" content="/r/hrw/.hrw-bridge/guide/a &quot;b&quot;.html">'), marked);
        assert.equal(withPageMarker('<p>no head</p>', '/p').startsWith('<meta name="hrw-page"'), true);
        assert.equal(bridgeDirOf('/r/hrw/.hrw-bridge/guide/examples/x.html'), '/r/hrw/.hrw-bridge');
        assert.equal(bridgeDirOf('/r/hrw/.hrw-bridge/reports/Rover.html'), '/r/hrw/.hrw-bridge');
        assert.equal(bridgeDirOf('/elsewhere/page.html'), undefined);
        for (const bad of [null, {}, { page: 3 }]) {
            assert.equal(restoredPage(bad), undefined, JSON.stringify(bad));
        }
    });

    it('knows the guide: which files are chapters, their titles, pages and build', () => {
        const repo = path.resolve('/repo');
        assert.equal(guideChapterStem(repo, '/repo/hrw/docs/guide/flatten.md'), 'flatten');
        assert.equal(guideChapterStem(repo, '/repo/hrw/docs/guide/examples/x.md'), undefined, 'not a subfolder');
        assert.equal(guideChapterStem(repo, '/repo/hrw/docs/guide/flatten.json'), undefined);
        assert.equal(guideChapterStem(repo, '/repo/hrw/docs/flatten.md'), undefined);
        assert.equal(chapterTitle('Intro\n# Flatten\n\ntext', 'flatten'), 'Flatten');
        assert.equal(chapterTitle('no heading', 'flatten'), 'flatten');
        assert.equal(guidePagePath(repo, 'flatten'), path.join(repo, 'hrw', '.hrw-bridge', 'guide', 'flatten.html'));
        assert.deepEqual(cargoGuideArgs('flatten'), ['run', '-q', '-p', 'hrw', '--', '--guide', 'flatten']);
        // The page path is the Rust side's (hrw/src/guide.rs): `out_dir()` is the bridge's
        // `guide` folder, and each chapter is written as `<stem>.html`.
        const rust = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'guide.rs'), 'utf-8');
        assert.ok(rust.includes('.join("guide")') && rust.includes('format!("{stem}.html")'));
        assert.ok(rust.includes('"--guide"'), 'and it answers --guide');
    });

    it('offers the guide commands where a chapter is', () => {
        const commands = PKG.contributes.commands.map(c => c.command);
        assert.ok(commands.includes('hrw.openGuideChapter') && commands.includes('hrw.openGuideChapterFile'));
        for (const menu of ['commandPalette', 'explorer/context', 'editor/context', 'editor/title/context']) {
            const entry = PKG.contributes.menus[menu].find(e => e.command === 'hrw.openGuideChapterFile');
            assert.ok(entry, `${menu} offers Open as Guide Chapter`);
            const dirRule = /resourceDirname =~ \/(.*)\/$/.exec(entry.when);
            assert.ok(entry.when.includes('resourceExtname == .md') && dirRule, entry.when);
            const dir = new RegExp(dirRule[1]);
            assert.ok(dir.test('/home/d/rumoca/hrw/docs/guide'), 'a chapter folder matches');
            assert.ok(dir.test('C:\\r\\hrw\\docs\\guide'), 'on Windows too');
            assert.ok(!dir.test('/home/d/rumoca/hrw/docs/guide/examples'), 'not the examples folder');
        }
        const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf-8');
        assert.ok(src.indexOf('registerGuideCommands(context, output)') < src.indexOf('No .hrw-bridge directory found'),
            'registered before the early return');
    });

    it('names its commands the HRW way, and hides Clear Armed Breakpoints until it applies', () => {
        // Doug's palette cleanup, 2026-12-03: one category, no "HRW:" in titles (the
        // palette adds it; right-click menus are shorter without it).
        for (const c of PKG.contributes.commands) {
            assert.equal(c.category, 'HRW', `${c.command} carries the HRW category`);
            assert.ok(!c.title.startsWith('HRW'), `${c.command}'s title does not repeat it: ${c.title}`);
        }
        const clear = PKG.contributes.menus.commandPalette.find(e => e.command === 'hrw.clearArmedBreakpoints');
        assert.equal(clear?.when, 'hrw.hasArmedBreakpoints', 'shown only while something is armed');
        const src = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf-8');
        const update = src.slice(src.indexOf('function updateStatus()'));
        assert.ok(update.slice(0, update.indexOf('\n}\n')).includes("'setContext', 'hrw.hasArmedBreakpoints'"),
            'updateStatus sets the key, so the palette and the status bar agree');
    });

    it('accepts only .mo files', () => {
        assert.equal(isModelicaFile('/m/Rover.mo'), true);
        assert.equal(isModelicaFile('/m/ROVER.MO'), true);
        assert.equal(isModelicaFile('/m/rumoca-scenario.toml'), false);
    });
});
