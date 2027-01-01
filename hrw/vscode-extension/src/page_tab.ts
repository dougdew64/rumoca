/**
 * A page of recorded runs in a VS Code tab (Doug, 2026-12-31), such as
 * `hrw/examples/cosim/timelines.html`: what to put in the tab, and what its links open.
 *
 * In a browser such a page loads the files beside it and reads its place from the
 * address. A tab has neither, so the page's text is put together here with the files
 * it needs, its own name and its place. It also gets the tray a report has
 * (`hrw/src/gather.js`), so that what Doug selects goes with his next question.
 *
 * Nothing here needs the `vscode` module, so `tests/page_tab.test.mjs` runs it.
 */
import * as path from 'path';
import { pathToFileURL } from 'url';

/** HRW wants a page shown, at a place (`hrw::compile_report::request_open_page`). */
export interface PageRequest {
    seq: number;
    page: string;
    place: string;
}

/**
 * The request, or `undefined`. Version 2: an extension from before pages opened here
 * knows only version 1, and ignores this rather than show a page without its styles.
 */
export function parsePageRequest(raw: unknown): PageRequest | undefined {
    const r = raw as { version?: unknown; seq?: unknown; page?: unknown; place?: unknown } | null;
    if (!r || r.version !== 2 || typeof r.seq !== 'number' || typeof r.page !== 'string' || !r.page) {
        return undefined;
    }
    return { seq: r.seq, page: r.page, place: typeof r.place === 'string' ? r.place : '' };
}

/** Whether `file` is a page this may show: an .html file of HRW's own, under `hrw/`. */
export function isPage(file: string, hrwDir: string): boolean {
    const full = path.resolve(file);
    return path.extname(full) === '.html' && full.startsWith(path.resolve(hrwDir) + path.sep);
}

const attribute = (text: string): string =>
    text.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** The `<title>` of a page, for its tab. */
export function pageTitle(html: string, page: string): string {
    return /<title>([^<]+)<\/title>/.exec(html)?.[1] ?? path.basename(page);
}

/**
 * The page's whole text for a tab. `read` gives a file's text; `hrwDir` is where the
 * tray's own files are; `place` is where to open it, "scenario/moment".
 *
 * A page that shows another inside itself says so (`<meta name="hrw-block">`), and that
 * page's text comes along, put together the same way.
 */
export function assemblePage(
    page: string,
    hrwDir: string,
    read: (file: string) => string,
    place = '',
    within = false,
): string {
    const beside = (name: string): string => path.join(path.dirname(page), name);
    // A replacement given as a function: text from a file may hold `$&`.
    let html = read(page)
        .replace(/<link rel="stylesheet" href="([^":]+)">/g, (_, name) => `<style>\n${read(beside(name))}</style>`)
        .replace(/<script src="([^":]+)"><\/script>/g, (_, name) => `<script>\n${read(beside(name))}</script>`);
    const blocks: Record<string, string> = {};
    for (const [, name] of html.matchAll(/<meta name="hrw-block" content="([^"]+)">/g)) {
        blocks[name] = assemblePage(beside(name), hrwDir, read, '', true);
    }
    const head = [
        `<meta name="hrw-page" content="${attribute(page)}">`,
        `<meta name="hrw-url" content="${attribute(pathToFileURL(page).href)}">`,
        ...(place ? [`<meta name="hrw-place" content="${attribute(place)}">`] : []),
        ...(within ? ['<meta name="hrw-within" content="">'] : []),
        `<style>\n${read(path.join(hrwDir, 'src', 'gather.css'))}</style>`,
        // Before the page's own script, which reads it. `<` is escaped, so no text in it ends the script.
        ...(Object.keys(blocks).length
            ? [`<script type="application/json" id="hrw-blocks">${JSON.stringify(blocks).replace(/</g, '\\u003c')}</script>`]
            : []),
    ].join('\n');
    const tray = `<script>\n${read(path.join(hrwDir, 'src', 'gather.js'))}</script>\n`;
    const end = html.lastIndexOf('</body>');
    html = html.slice(0, end) + tray + html.slice(end);
    return html.replace('<head>', () => `<head>\n${head}`);
}

/** What a link on a page, or a report's link to a page, opens. */
export type LinkTarget = { page: string; place: string } | { file: string };

/**
 * The target of an `open-link` message (from a page, relative to it) or an `open-page`
 * message (from a report, relative to `hrw/`), or `undefined` when the message is neither,
 * or leads out of the repository or to a file that is not there.
 */
export function linkTarget(
    message: unknown,
    from: string,
    repoRoot: string,
    exists: (file: string) => boolean,
): LinkTarget | undefined {
    const m = message as { kind?: unknown; to?: unknown } | null;
    if (!m || typeof m.to !== 'string' || !m.to) { return undefined; }
    const hrwDir = path.join(path.resolve(repoRoot), 'hrw');
    const base = m.kind === 'open-link' ? path.dirname(from) : m.kind === 'open-page' ? hrwDir : undefined;
    if (!base) { return undefined; }
    const at = m.to.indexOf('#');
    const file = path.resolve(base, at < 0 ? m.to : m.to.slice(0, at));
    if (!file.startsWith(path.resolve(repoRoot) + path.sep) || !exists(file)) { return undefined; }
    if (isPage(file, hrwDir)) { return { page: file, place: at < 0 ? '' : m.to.slice(at + 1) }; }
    return m.kind === 'open-link' ? { file } : undefined;
}

/** The page and place a restored tab showed, from the state the page recorded. */
export function restoredPlace(state: unknown): { page: string; place: string } | undefined {
    const s = state as { page?: unknown; place?: unknown } | null;
    if (!s || typeof s.page !== 'string' || !s.page) { return undefined; }
    return { page: s.page, place: typeof s.place === 'string' ? s.place : '' };
}
