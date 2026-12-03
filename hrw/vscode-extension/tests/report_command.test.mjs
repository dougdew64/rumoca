/**
 * *HRW: Compilation Report for This File* — its declared surface and the pure
 * helpers behind it (`src/report_command.ts`, which imports no `vscode`).
 */
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
    SELECTION_FILE,
    cargoReportArgs,
    findRepoRoot,
    selectionRecord,
    isModelicaFile,
    repoRootFromExtension,
    reportOutPath,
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
});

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

    it('turns a page selection into the record the hook reads', () => {
        const record = selectionRecord({
            kind: 'selection',
            model: 'Rover',
            source: '/m/Rover.mo',
            text: 'der(v)',
            stage_key: 'dae',
            stage_name: 'DAE',
            path: ['equations', 3, 'rhs'],
        }, '/r/Rover.html', 1234);
        assert.deepEqual(record, {
            version: 1,
            sent_at_ms: 1234,
            model: 'Rover',
            source: '/m/Rover.mo',
            report: '/r/Rover.html',
            stage_key: 'dae',
            stage_name: 'DAE',
            path: ['equations', '3', 'rhs'],
            text: 'der(v)',
        });
    });

    it('refuses anything that is not a non-empty selection', () => {
        for (const bad of [null, {}, { kind: 'other', text: 'x' }, { kind: 'selection', text: '   ' }]) {
            assert.equal(selectionRecord(bad, '/r.html', 0), undefined, JSON.stringify(bad));
        }
    });

    it('writes every field the hook prints, under the name the hook reads', () => {
        // The hook is Rust (hrw/src/context_hook.rs, report_selection); a renamed
        // field on either side would print an empty line, not an error.
        const hook = fs.readFileSync(path.join(__dirname, '..', '..', 'src', 'context_hook.rs'), 'utf-8');
        assert.ok(hook.includes(`bridge.join("${SELECTION_FILE}")`), 'the hook reads the file this writes');
        const record = selectionRecord({ kind: 'selection', text: 'x' }, '/r.html', 0);
        const fn = hook.slice(hook.indexOf('fn report_selection'));
        const read = [...fn.slice(0, fn.indexOf('\n}\n')).matchAll(/s\["([a-z_]+)"\]/g)].map(m => m[1]);
        assert.ok(read.length >= 5, `found the hook's reads: ${read}`);
        for (const field of read) {
            assert.ok(field in record, `the hook reads "${field}", which the extension does not write`);
        }
    });

    it('accepts only .mo files', () => {
        assert.equal(isModelicaFile('/m/Rover.mo'), true);
        assert.equal(isModelicaFile('/m/ROVER.MO'), true);
        assert.equal(isModelicaFile('/m/rumoca-scenario.toml'), false);
    });
});
