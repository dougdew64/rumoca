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

/** The file the prompt hook reads (`hrw/src/context_hook.rs`, `report_selection`). */
export const SELECTION_FILE = 'report-selection.json';

/** What the report page posts when Doug presses *Send to Claude*. */
export interface SelectionMessage {
    kind: 'selection';
    model: string;
    source: string;
    text: string;
    stage_key: string | null;
    stage_name: string | null;
    path: string[];
}

/**
 * The record written for the hook, or `undefined` when the message is not a
 * well-formed selection (an empty one is refused, since there is nothing to ask about).
 */
export function selectionRecord(
    message: unknown,
    reportPath: string,
    nowMs: number,
): Record<string, unknown> | undefined {
    const m = message as Partial<SelectionMessage> | null;
    if (!m || m.kind !== 'selection' || typeof m.text !== 'string' || !m.text.trim()) {
        return undefined;
    }
    return {
        version: 1,
        sent_at_ms: nowMs,
        model: m.model ?? null,
        source: m.source ?? null,
        report: reportPath,
        stage_key: m.stage_key ?? null,
        stage_name: m.stage_name ?? null,
        path: Array.isArray(m.path) ? m.path.map(String) : [],
        text: m.text,
    };
}

/** Only Modelica files have a model to report on. */
export function isModelicaFile(file: string): boolean {
    return path.extname(file).toLowerCase() === '.mo';
}
