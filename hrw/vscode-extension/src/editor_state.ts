/**
 * What Doug has set up in VS Code, published for Claude: his breakpoints, and
 * where the report tab is (Doug, 2026-12-24: *"I really, really wish that you
 * could see 100% of what I do for HRW and VS Code."*).
 *
 * ## Why
 *
 * Claude cannot see VS Code. On 2026-12-24 he told Doug a breakpoint was still
 * armed, then explained why it was not, and both were guesses: Doug had cleared
 * it himself. The same pattern as `debug_state.ts` closes it: the extension
 * writes what VS Code already knows to a file in `.hrw-bridge/`, and the prompt
 * hook (`hrw/src/context_hook.rs`) prints it with every message.
 *
 * ## Why this file has no `vscode` import
 *
 * As in `debug_state.ts`: everything here is a pure function over plain data,
 * so `node --test` exercises the real code. The extension only gathers the
 * inputs and writes the result.
 *
 * ## Absence is stated
 *
 * Both payloads carry `writtenAtMs`. `breakpoints: []` means VS Code had none;
 * a missing file means nothing was published, which the hook says differently.
 * A report tab that closes writes `closed: true`, so a closed tab never reads as
 * the one on screen.
 */

/** Doug's breakpoints, inside `.hrw-bridge/`. */
export const BREAKPOINTS_FILE = 'breakpoints.json';

/** Where the report tab is, inside `.hrw-bridge/`. */
export const REPORT_VIEW_FILE = 'report-view.json';

/** One breakpoint as VS Code holds it, flattened by the extension. */
export interface RawBreakpoint {
    /** `source` for a line in a file, `function` for a function name. */
    kind: 'source' | 'function';
    /** A source breakpoint's file. */
    path?: string;
    /** A source breakpoint's line, 1-based. */
    line?: number;
    /** A function breakpoint's name. */
    name?: string;
    enabled: boolean;
    condition?: string | null;
    /** Armed by HRW or a walk's link, rather than set by hand. */
    armedByHrw: boolean;
}

export interface BreakpointsState {
    version: 1;
    writtenAtMs: number;
    breakpoints: RawBreakpoint[];
}

/**
 * The payload for `breakpoints.json`: every breakpoint, in file and line order,
 * so the same set always reads the same way.
 */
export function buildBreakpointsState(
    breakpoints: RawBreakpoint[],
    writtenAtMs: number,
): BreakpointsState {
    const sorted = [...breakpoints].sort((a, b) => {
        const ka = `${a.kind}\u0000${a.path ?? a.name ?? ''}`;
        const kb = `${b.kind}\u0000${b.path ?? b.name ?? ''}`;
        if (ka !== kb) { return ka < kb ? -1 : 1; }
        return (a.line ?? 0) - (b.line ?? 0);
    });
    return {
        version: 1,
        writtenAtMs,
        breakpoints: sorted.map(bp => ({
            kind: bp.kind,
            path: bp.path,
            line: bp.line,
            name: bp.name,
            enabled: bp.enabled,
            condition: bp.condition || null,
            armedByHrw: bp.armedByHrw,
        })),
    };
}

/** Where a report page is, as the page itself says it (`position` messages). */
export interface ReportPosition {
    /** The stage tab's key (`parse`) and name (`Parse`). */
    stage: string | null;
    stageName: string | null;
    /** The sub-view's label (`Summary`). */
    view: string | null;
    /** The walk in the walk panel, and the stop on screen (1-based), if any. */
    walk: string | null;
    stop: number | null;
    stops: number | null;
    /** The stop's place, as the panel heads it. */
    where: string | null;
}

/**
 * The position in a page's `position` message, or `undefined` for any other
 * message. Every field is checked, and a wrong type becomes `null`: the page is
 * HRW's own, but a field read as data must not be prose that happened to arrive.
 */
export function reportPosition(message: unknown): ReportPosition | undefined {
    if (!message || typeof message !== 'object') { return undefined; }
    const m = message as Record<string, unknown>;
    if (m.kind !== 'position') { return undefined; }
    const text = (v: unknown): string | null => (typeof v === 'string' && v !== '' ? v : null);
    const count = (v: unknown): number | null =>
        (typeof v === 'number' && Number.isInteger(v) && v > 0 ? v : null);
    return {
        stage: text(m.stage),
        stageName: text(m.stageName),
        view: text(m.view),
        walk: text(m.walk),
        stop: count(m.stop),
        stops: count(m.stops),
        where: text(m.where),
    };
}

export interface ReportViewState {
    version: 1;
    writtenAtMs: number;
    /** The page file the tab shows. */
    page: string;
    /** The tab was closed: nothing below describes a tab on screen. */
    closed: boolean;
    /** Whether the tab was showing (not behind another tab) and focused. */
    visible: boolean;
    active: boolean;
    position: ReportPosition | null;
}

/** The payload for `report-view.json`. A closed tab keeps no position. */
export function buildReportView(
    page: string,
    position: ReportPosition | null,
    tab: { visible: boolean; active: boolean; closed: boolean },
    writtenAtMs: number,
): ReportViewState {
    return {
        version: 1,
        writtenAtMs,
        page,
        closed: tab.closed,
        visible: !tab.closed && tab.visible,
        active: !tab.closed && tab.active,
        position: tab.closed ? null : position,
    };
}
