/**
 * Tests for what the extension tells Claude about VS Code (`editor_state.ts`):
 * Doug's breakpoints and where the report tab is.
 *
 * As with `debug_state.test.mjs`, these run the real module: it imports no
 * `vscode`, which is why it was split out. What is under test is that the
 * payloads say what VS Code holds and nothing else: a closed tab must not read
 * as the tab on screen, and a stray message must not become a position.
 */
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';

import {
    BREAKPOINTS_FILE,
    REPORT_VIEW_FILE,
    buildBreakpointsState,
    buildReportView,
    reportPosition,
} from '../out/editor_state.js';

const AT = Date.parse('2026-12-24T23:00:00.000Z');

describe('breakpoints.json', () => {
    it('lists every breakpoint in file and line order, with what it is', () => {
        const state = buildBreakpointsState([
            { kind: 'source', path: '/r/b.rs', line: 9, enabled: true, armedByHrw: false },
            { kind: 'source', path: '/r/a.rs', line: 20, enabled: false, condition: 'i > 2', armedByHrw: false },
            { kind: 'source', path: '/r/a.rs', line: 3, enabled: true, armedByHrw: true },
            { kind: 'function', name: 'parse_to_syntax', enabled: true, armedByHrw: false },
        ], AT);
        assert.equal(BREAKPOINTS_FILE, 'breakpoints.json');
        assert.equal(state.version, 1);
        assert.equal(state.writtenAtMs, AT);
        assert.deepEqual(
            state.breakpoints.map(b => `${b.path ?? b.name}:${b.line ?? ''}`),
            ['parse_to_syntax:', '/r/a.rs:3', '/r/a.rs:20', '/r/b.rs:9'],
        );
        const disabled = state.breakpoints.find(b => b.line === 20);
        assert.equal(disabled.enabled, false);
        assert.equal(disabled.condition, 'i > 2');
        assert.equal(state.breakpoints.find(b => b.line === 3).armedByHrw, true);
    });

    it('says none as an empty list, not as a missing file', () => {
        const state = buildBreakpointsState([], AT);
        assert.deepEqual(state.breakpoints, []);
    });
});

describe('report-view.json', () => {
    const MOVED = {
        kind: 'position', stage: 'parse', stageName: 'Parse', view: 'Summary',
        walk: "Parse: how Night.mo's text became a tree", stop: 3, stops: 9,
        where: 'Parse: classes',
    };

    it('reads a position from the page, and nothing from any other message', () => {
        const position = reportPosition(MOVED);
        assert.equal(position.stage, 'parse');
        assert.equal(position.view, 'Summary');
        assert.equal(position.stop, 3);
        assert.equal(position.stops, 9);
        assert.equal(reportPosition({ kind: 'items', items: [] }), undefined);
        assert.equal(reportPosition(null), undefined);
        assert.equal(reportPosition('position'), undefined);
    });

    it('turns a field of the wrong type into null rather than passing it through', () => {
        const position = reportPosition({ kind: 'position', stage: 7, stop: 0, stops: 2.5, where: '' });
        assert.equal(position.stage, null);
        assert.equal(position.stop, null, 'stops count from 1');
        assert.equal(position.stops, null);
        assert.equal(position.where, null);
    });

    it('records a tab on screen with its position', () => {
        const view = buildReportView('/b/reports/Night.html', reportPosition(MOVED),
            { visible: true, active: false, closed: false }, AT);
        assert.equal(REPORT_VIEW_FILE, 'report-view.json');
        assert.equal(view.page, '/b/reports/Night.html');
        assert.equal(view.closed, false);
        assert.equal(view.visible, true);
        assert.equal(view.active, false);
        assert.equal(view.position.walk, MOVED.walk);
    });

    it('records a closed tab as closed, with no position and not visible', () => {
        const view = buildReportView('/b/reports/Night.html', reportPosition(MOVED),
            { visible: true, active: true, closed: true }, AT);
        assert.equal(view.closed, true);
        assert.equal(view.visible, false);
        assert.equal(view.active, false);
        assert.equal(view.position, null);
    });
});
