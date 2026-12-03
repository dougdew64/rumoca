/**
 * The pure half of *HRW: Compilation Report for This File*: where the report is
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

/** One gathered item: a tree row or stage (`node`), or selected text (`text`). */
export interface ReportItem {
    kind: 'node' | 'text';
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
    /** The variable the page was following when the set last changed, if any. */
    following?: string | null;
    /** Where the items were gathered, when not a compilation report (a guide chapter). */
    from?: string | null;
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
        if (!raw || (raw.kind !== 'node' && raw.kind !== 'text')) { continue; }
        if (raw.kind === 'text' && (typeof raw.text !== 'string' || !raw.text.trim())) { continue; }
        const item: ReportItem = {
            kind: raw.kind,
            stage_key: raw.stage_key ?? null,
            stage_name: raw.stage_name ?? null,
            path: Array.isArray(raw.path) ? raw.path.map(String) : [],
        };
        if (raw.kind === 'text') { item.text = raw.text; }
        items.push(item);
    }
    return {
        version: 2,
        sent_at_ms: nowMs,
        model: m.model ?? null,
        source: m.source ?? null,
        report: reportPath,
        report_id: m.report_id ?? null,
        following: typeof m.following === 'string' && m.following ? m.following : null,
        from: typeof m.from === 'string' && m.from ? m.from : null,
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

/** Live HRW's *Export compilation report* asks for a page to be opened here. */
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

/** A guide page asks for an example's report: the page's path, or `undefined`. */
export function openPageRequest(message: unknown): string | undefined {
    const m = message as { kind?: unknown; page?: unknown } | null;
    return m && m.kind === 'open-page' && typeof m.page === 'string' && m.page ? m.page : undefined;
}

/** A guide page asks to open code: the file and 1-based line, or `undefined`. */
export function openCodeRequest(message: unknown): { path: string; line: number } | undefined {
    const m = message as { kind?: unknown; path?: unknown; line?: unknown } | null;
    if (!m || m.kind !== 'open-code' || typeof m.path !== 'string' || !m.path) { return undefined; }
    const line = typeof m.line === 'number' && Number.isInteger(m.line) && m.line >= 1 ? m.line : 1;
    return { path: m.path, line };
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
 * Reports and guide pages are all written beneath it, and a restored tab needs it to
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

// ---- The guide (`hrw/src/guide.rs`) ----

/** Where the guide's chapters are written, relative to the repository root. */
export const GUIDE_DIR = path.join('hrw', 'docs', 'guide');

/** The chapter a file is, by its stem, if it is a `.md` directly in the guide's folder. */
export function guideChapterStem(repoRoot: string, file: string): string | undefined {
    const dir = path.resolve(repoRoot, GUIDE_DIR);
    if (path.dirname(path.resolve(file)) !== dir || path.extname(file).toLowerCase() !== '.md') {
        return undefined;
    }
    return path.basename(file, path.extname(file));
}

/** A chapter's title: its first `# ` heading, or its stem when it has none. */
export function chapterTitle(markdown: string, stem: string): string {
    const heading = markdown.split('\n').find(line => line.startsWith('# '));
    return heading ? heading.slice(2).trim() : stem;
}

/** The page `hrw --guide <stem>` writes. */
export function guidePagePath(repoRoot: string, stem: string): string {
    return path.join(repoRoot, 'hrw', '.hrw-bridge', 'guide', `${stem}.html`);
}

/** The cargo command line that builds one chapter (and its examples' reports). */
export function cargoGuideArgs(stem: string): string[] {
    return ['run', '-q', '-p', 'hrw', '--', '--guide', stem];
}

/** Only Modelica files have a model to report on. */
export function isModelicaFile(file: string): boolean {
    return path.extname(file).toLowerCase() === '.mo';
}
