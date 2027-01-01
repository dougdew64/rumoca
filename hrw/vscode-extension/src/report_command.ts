/**
 * The pure half of *HRW: Open Report*: where the report is
 * written and how HRW is asked to write it. No `vscode` import, so the tests can
 * load it from `out/` with plain Node.
 *
 * The command runs `hrw --report --file <file> --out <page>` through cargo from the
 * repository root, then shows the page in a VS Code tab. See `hrw/src/compile_report.rs`.
 */
import * as path from 'path';

/** The extension lives at `<repo>/hrw/vscode-extension`, so the repo root is two up. */
export function repoRootFromExtension(extensionPath: string): string {
    return path.resolve(extensionPath, '..', '..');
}

/**
 * The Rumoca repository to run cargo in: the first candidate that holds
 * `hrw/Cargo.toml`, or `undefined` if none does.
 *
 * **The extension path is a symlink, and that is why this checks.** VS Code
 * reports `~/.vscode/extensions/dougdew64.hrw-debugger-bridge-0.1.0`, the link,
 * not `<repo>/hrw/vscode-extension`, so "two up" from it was `~/.vscode` and
 * cargo found no `Cargo.toml` (2026-12-02). The caller passes the resolved
 * extension path first and the workspace folders after it; a candidate is only
 * accepted after looking for the file, never by its shape.
 */
export function findRepoRoot(
    candidates: string[],
    exists: (file: string) => boolean,
): string | undefined {
    return candidates.find(dir => exists(path.join(dir, 'hrw', 'Cargo.toml')));
}

/** Reports go beside HRW's other bridge files, which git ignores. */
export function reportOutPath(repoRoot: string, modelFile: string): string {
    const base = path.basename(modelFile, path.extname(modelFile));
    return path.join(repoRoot, 'hrw', '.hrw-bridge', 'reports', `${base}.html`);
}

/**
 * The cargo command line. The debug profile is the one Doug's HRW launches use,
 * so it is usually already built and its MSL cache is warm.
 */
export function cargoReportArgs(modelFile: string, outPath: string): string[] {
    return ['run', '-q', '-p', 'hrw', '--', '--report', '--file', modelFile, '--out', outPath];
}

/** The file the prompt hook reads (`hrw/src/context_hook.rs`, `report_items`). */
export const ITEMS_FILE = 'report-items.json';
/** The file the hook writes once it has printed the items. */
export const ITEMS_SEEN_FILE = 'report-items-seen.json';

/**
 * One gathered item: a tree row or stage (`node`), selected text (`text`), or a moment of a
 * page of recorded runs, with what the page says there (`moment`).
 */
export interface ReportItem {
    kind: 'node' | 'text' | 'moment';
    stage_key: string | null;
    stage_name: string | null;
    path: string[];
    text?: string;
}

/** What the report page posts whenever its tray of items changes. */
export interface ItemsMessage {
    kind: 'items';
    model: string;
    source: string;
    report_id: string | null;
    /** A page of recorded runs, by its file's name; a report has none. */
    page?: string | null;
    /** The variable the page was following when the set last changed, if any. */
    following?: string | null;
    items: ReportItem[];
}

/**
 * The record written for the hook, or `undefined` when the message is not an
 * items message. Malformed items are dropped, and so is a text item with no text,
 * since there is nothing to ask about; an empty set is a valid record (the caller
 * removes the file, so nothing is delivered).
 */
export function itemsRecord(
    message: unknown,
    reportPath: string,
    nowMs: number,
): Record<string, unknown> | undefined {
    const m = message as Partial<ItemsMessage> | null;
    if (!m || m.kind !== 'items' || !Array.isArray(m.items)) {
        return undefined;
    }
    const items: ReportItem[] = [];
    for (const raw of m.items as Partial<ReportItem>[]) {
        if (!raw || (raw.kind !== 'node' && raw.kind !== 'text' && raw.kind !== 'moment')) { continue; }
        if (raw.kind !== 'node' && (typeof raw.text !== 'string' || !raw.text.trim())) { continue; }
        const item: ReportItem = {
            kind: raw.kind,
            stage_key: raw.stage_key ?? null,
            stage_name: raw.stage_name ?? null,
            path: Array.isArray(raw.path) ? raw.path.map(String) : [],
        };
        if (raw.kind !== 'node') { item.text = raw.text; }
        items.push(item);
    }
    return {
        version: 2,
        sent_at_ms: nowMs,
        model: m.model ?? null,
        source: m.source ?? null,
        report: reportPath,
        page: typeof m.page === 'string' && m.page ? m.page : null,
        report_id: m.report_id ?? null,
        following: typeof m.following === 'string' && m.following ? m.following : null,
        items,
    };
}

/**
 * Whether the hook has printed the set now in the items file: its seen file names
 * the items file's mtime, in whole milliseconds as the hook reads it.
 */
export function wasDelivered(seen: unknown, itemsMtimeMs: number): boolean {
    const s = seen as { items_mtime_ms?: unknown } | null;
    return !!s && s.items_mtime_ms === Math.floor(itemsMtimeMs);
}

/** Live HRW's *Export report* asks for a page to be opened here. */
export const OPEN_REQUEST_FILE = 'report-open-request.json';
/** The reply HRW waits for (`compile_report::read_open_ack`). */
export const OPEN_ACK_FILE = 'report-open-ack.json';

/** An export HRW wants shown (`compile_report::request_open` writes it). */
export interface OpenRequest {
    seq: number;
    page: string;
    model: string;
    source: string;
}

/** The request, or `undefined` when the file is not a well-formed version-1 request. */
export function parseOpenRequest(raw: unknown): OpenRequest | undefined {
    const r = raw as Partial<OpenRequest> & { version?: unknown } | null;
    if (!r || r.version !== 1 || typeof r.seq !== 'number' || typeof r.page !== 'string' || !r.page) {
        return undefined;
    }
    return {
        seq: r.seq,
        page: r.page,
        model: typeof r.model === 'string' ? r.model : path.basename(r.page, path.extname(r.page)),
        source: typeof r.source === 'string' ? r.source : r.page,
    };
}

/** The reply to request `seq`: opened, or not and why. */
export function openAck(seq: number, error?: string): Record<string, unknown> {
    return error === undefined ? { seq, opened: true } : { seq, opened: false, error };
}

/**
 * The page's HTML with a marker naming its own file, so the page can record it as its
 * webview state (`vscode.setState`, in `GATHER_JS`) and VS Code can hand it back after a
 * reload (`registerWebviewPanelSerializer`). The page cannot know its own path otherwise:
 * the extension sets its HTML as a string.
 */
export function withPageMarker(html: string, page: string): string {
    const escaped = page.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');
    const marker = `<meta name="hrw-page" content="${escaped}">`;
    return html.includes('<head>') ? html.replace('<head>', `<head>\n${marker}`) : marker + html;
}

/** The page a restored tab showed, from the state the page recorded, or `undefined`. */
export function restoredPage(state: unknown): string | undefined {
    const s = state as { page?: unknown } | null;
    return s && typeof s.page === 'string' && s.page ? s.page : undefined;
}

/**
 * The bridge directory a page lives under: its nearest ancestor named `.hrw-bridge`.
 * Report pages are all written beneath it, and a restored tab needs it to
 * write gathered items where the hook reads them.
 */
export function bridgeDirOf(page: string): string | undefined {
    let dir = path.dirname(page);
    while (dir !== path.dirname(dir)) {
        if (path.basename(dir) === '.hrw-bridge') { return dir; }
        dir = path.dirname(dir);
    }
    return undefined;
}

/** A file a report page asks to see in an editor tab (Parse's Summary links). */
export interface OpenFile {
    path: string;
    /** 1-based, or `undefined` for the top of the file. */
    line?: number;
}

/**
 * The file an `open-file` message asks for, or `undefined` when the message is not
 * one, or names a file this should not open. A shared page holds no absolute path
 * (Doug, 2026-12-23), so the message names a base and a path under it
 * (`hrw/src/parse_view.rs`, `Base`): `repo`, the repository (Rumoca's and HRW's
 * sources), or `model`, the folder of the model the report is of, where only a
 * Modelica file opens. A path that climbs out of its base, or a file that is not
 * there, opens nothing: the page is HRW's own, but the check keeps a webview from
 * opening anything else on the machine.
 */
export function openFileTarget(
    message: unknown,
    roots: { repo: string; model?: string },
    exists: (file: string) => boolean,
): OpenFile | undefined {
    const m = message as { kind?: unknown; base?: unknown; path?: unknown; line?: unknown } | null;
    if (!m || m.kind !== 'open-file' || typeof m.path !== 'string' || !m.path || path.isAbsolute(m.path)) {
        return undefined;
    }
    const root = m.base === 'repo' ? roots.repo : m.base === 'model' ? roots.model : undefined;
    if (!root) { return undefined; }
    const base = path.resolve(root);
    const file = path.resolve(base, m.path);
    if (!file.startsWith(base + path.sep) || !exists(file)) { return undefined; }
    if (m.base === 'model' && !isModelicaFile(file)) { return undefined; }
    const line = typeof m.line === 'number' && Number.isInteger(m.line) && m.line > 0 ? m.line : undefined;
    return { path: file, line };
}

/**
 * **The breakpoint an `arm-breakpoint` message asks for** (a walk's
 * `hrw://breakpoint/src/…` link, `docs/ideas.md` #103), or `undefined` when the
 * message is not one or names a place a breakpoint should not go: only a Rust or C++ file
 * under the repository that exists, at a line from 1. HRW's walk check resolved the
 * line from the symbol; this only keeps the page from arming anything else.
 */
export function breakpointTarget(
    message: unknown,
    repoRoot: string,
    exists: (file: string) => boolean,
): { path: string; line: number } | undefined {
    const m = message as { kind?: unknown; base?: unknown; path?: unknown; line?: unknown } | null;
    if (!m || m.kind !== 'arm-breakpoint' || m.base !== 'repo') { return undefined; }
    if (typeof m.line !== 'number' || !Number.isInteger(m.line) || m.line < 1) { return undefined; }
    const target = openFileTarget(
        { kind: 'open-file', base: 'repo', path: m.path, line: m.line },
        { repo: repoRoot },
        exists,
    );
    if (!target || !['.rs', '.cpp', '.cc', '.hpp', '.h'].includes(path.extname(target.path))) { return undefined; }
    return { path: target.path, line: m.line };
}

/**
 * The folder of the model a report is of: the directory of `source_path` in the JSON
 * beside the page (`compile_report::data_path`), which keeps the path the page leaves
 * out. `undefined` for a library model or a page without one.
 */
export function modelFolderOf(beside: unknown): string | undefined {
    const b = beside as { source_path?: unknown } | null;
    const source = b && typeof b.source_path === 'string' ? b.source_path : '';
    return isModelicaFile(source) ? path.dirname(source) : undefined;
}

/** Only Modelica files have a model to report on. */
export function isModelicaFile(file: string): boolean {
    return path.extname(file).toLowerCase() === '.mo';
}
