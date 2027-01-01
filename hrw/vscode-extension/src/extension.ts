/**
 * HRW Debugger Bridge — VS Code extension that arms/removes breakpoints on
 * a running debug session in response to file-based requests from the HRW
 * native app.
 *
 * Protocol:
 *   HRW writes `.hrw-bridge/breakpoint-request.json` →
 *   this extension reads it, calls `vscode.debug.addBreakpoints()` or
 *   `removeBreakpoints()`, deletes the request, and writes
 *   `.hrw-bridge/breakpoint-ack.json` so HRW knows the breakpoint is
 *   registered before spawning algorithm threads.
 *
 * Breakpoints accumulate per model. Changing the `model` field clears
 * all previously armed breakpoints. Duplicates (same file + line + condition)
 * are silently skipped. All armed breakpoints are auto-cleared when the
 * debug session ends.
 */
import * as vscode from 'vscode';
import * as fs from 'fs';
import * as path from 'path';
import {
    CHILD_LIMIT,
    DEBUG_STATE_FILE,
    DEFAULT_FRAME_LIMIT,
    DebugState,
    RawFrame,
    RawVariable,
    buildDebugState,
    describeStop,
} from './debug_state';
import {
    ArmVerdict,
    ExistingBreakpoint,
    describeVerdict,
    planAdd,
    summarize,
} from './arm_verdict';
import { execFile } from 'child_process';
import {
    BREAKPOINTS_FILE,
    REPORT_VIEW_FILE,
    RawBreakpoint,
    ReportPosition,
    buildBreakpointsState,
    buildReportView,
    reportPosition,
} from './editor_state';
import {
    ITEMS_FILE,
    ITEMS_SEEN_FILE,
    OPEN_ACK_FILE,
    OPEN_REQUEST_FILE,
    cargoReportArgs,
    findRepoRoot,
    isModelicaFile,
    itemsRecord,
    openAck,
    breakpointTarget,
    modelFolderOf,
    openFileTarget,
    parseOpenRequest,
    repoRootFromExtension,
    bridgeDirOf,
    reportOutPath,
    restoredPage,
    wasDelivered,
    withPageMarker,
} from './report_command';
import {
    assemblePage,
    isPage,
    linkTarget,
    pageTitle,
    parsePageRequest,
    restoredPlace,
} from './page_tab';

const BRIDGE_DIR_NAME = '.hrw-bridge';
/** HRW writes requests here; this extension watches for changes. */
const REQUEST_FILE = 'breakpoint-request.json';
/** Written by this extension after processing a request, consumed by HRW. */
const ACK_FILE = 'breakpoint-ack.json';

interface BreakpointEntry {
    path: string;
    line: number;
    condition?: string;
}

interface BreakpointRequest {
    version: number;
    action?: 'add' | 'remove';
    model?: string;
    breakpoints: BreakpointEntry[];
}

let armedBreakpoints: vscode.Breakpoint[] = [];
let currentModel: string | undefined;
let statusItem: vscode.StatusBarItem;
/**
 * Where `breakpoints.json` is published (`editor_state.ts`): the bridge directory
 * once `activate` has found one. Undefined until then, and nothing is written.
 */
let stateBridgeDir: string | undefined;
/** The report tab that wrote `report-view.json` last, so only it marks it closed. */
let lastViewPanel: vscode.WebviewPanel | undefined;
/** The output channel `publishBreakpoints` reports a failed write to. */
let stateOutput: vscode.OutputChannel | undefined;

export function activate(context: vscode.ExtensionContext): void {
    const output = vscode.window.createOutputChannel('HRW Bridge');
    output.appendLine('HRW Debugger Bridge activated');

    statusItem = vscode.window.createStatusBarItem(
        vscode.StatusBarAlignment.Left, 0
    );
    statusItem.command = 'hrw.clearArmedBreakpoints';
    context.subscriptions.push(statusItem);

    // Registered before the bridge-directory check below, which returns early:
    // the report needs no bridge directory to exist yet, since HRW creates it.
    registerReportCommand(context, output);
    registerReportSerializer(context, output);
    registerPageSerializer(context, output);

    context.subscriptions.push(
        vscode.debug.onDidTerminateDebugSession(() => {
            if (armedBreakpoints.length > 0) {
                clearArmed(output);
                output.appendLine('Debug session ended — cleared armed breakpoints');
            }
        })
    );

    const bridgeDir = findBridgeDir();
    if (!bridgeDir) {
        output.appendLine(
            'No .hrw-bridge directory found — will retry when workspace changes'
        );
        return;
    }

    output.appendLine(`Watching ${bridgeDir} for breakpoint requests`);

    // Doug's breakpoints, for Claude (`editor_state.ts`): published now and on every
    // change, by hand or by HRW, so the hook can say what is set.
    stateBridgeDir = bridgeDir;
    stateOutput = output;
    publishBreakpoints(output);
    context.subscriptions.push(
        vscode.debug.onDidChangeBreakpoints(() => publishBreakpoints(output))
    );

    const requestPath = path.join(bridgeDir, REQUEST_FILE);

    const watcher = vscode.workspace.createFileSystemWatcher(
        new vscode.RelativePattern(vscode.Uri.file(bridgeDir), REQUEST_FILE)
    );

    const handleRequest = (): void => {
        try {
            if (!fs.existsSync(requestPath)) { return; }
            const content = fs.readFileSync(requestPath, 'utf-8');
            const request: BreakpointRequest = JSON.parse(content);

            if (request.version !== 1) {
                output.appendLine(`Unknown request version: ${request.version}`);
                fs.unlinkSync(requestPath);
                return;
            }

            const action = request.action ?? 'add';

            // **The ack reports what is in place, not that the file was read.**
            // It used to be an unconditional `{"acked": true}` written here
            // regardless of outcome, which HRW consumed as `armed = acked`.
            // See `arm_verdict.ts` for the failure that made reachable.
            let verdict: ArmVerdict;
            if (action === 'remove') {
                handleRemove(request, output);
                verdict = summarize('remove', []);
            } else {
                verdict = handleAdd(request, output);
            }

            fs.unlinkSync(requestPath);

            output.appendLine(describeVerdict(verdict));

            // HRW polls for this file via `bridge::check_breakpoint_ack()`.
            const ackPath = path.join(bridgeDir, ACK_FILE);
            fs.writeFileSync(ackPath, JSON.stringify(verdict) + '\n');
        } catch (err) {
            output.appendLine(`Error: ${err}`);
        }
    };

    watcher.onDidCreate(handleRequest);
    watcher.onDidChange(handleRequest);
    context.subscriptions.push(watcher);

    if (fs.existsSync(requestPath)) {
        handleRequest();
    }

    watchReportOpenRequests(context, bridgeDir, output);

    // ---- Debug-state publishing (`docs/ideas.md` #72) ----
    //
    // Claude cannot see a debug session. #70 measured it: a stop produces no
    // location, no stack and no values, and nothing in Claude's tool surface
    // exposes them. What Claude *can* do is read a file — so the bridge
    // publishes what the Debug Adapter Protocol already reports.
    //
    // **A tracker is the only documented way to observe a stop.** There is no
    // `vscode.debug.onDidStop`; `onDidSendMessage` sees adapter→VS Code traffic,
    // which is where `stopped` and `continued` events live.
    let debugSeq = 0;
    const publish = (state: DebugState): void => {
        writeDebugState(bridgeDir, state, output);
    };
    const publishRunning = (session: vscode.DebugSession): void => {
        debugSeq += 1;
        publish(buildDebugState({
            seq: debugSeq,
            writtenAtMs: Date.now(),
            sessionId: session.id,
            sessionName: session.name,
            stopped: false,
        }));
    };

    context.subscriptions.push(
        vscode.debug.registerDebugAdapterTrackerFactory('*', {
            createDebugAdapterTracker(session: vscode.DebugSession) {
                return {
                    onDidSendMessage: async (message: any): Promise<void> => {
                        if (message?.type !== 'event') { return; }
                        if (message.event === 'stopped') {
                            debugSeq += 1;
                            await publishStop(
                                session, message.body, debugSeq, publish, output
                            );
                        } else if (message.event === 'continued') {
                            // Publishing the *running* state matters as much as
                            // publishing the stop: without it the last stop
                            // stays on disk looking current, and Claude would
                            // describe a position the program has left.
                            publishRunning(session);
                        }
                    },
                    onWillStopSession: (): void => publishRunning(session),
                };
            },
        })
    );

    context.subscriptions.push(
        vscode.commands.registerCommand('hrw.clearArmedBreakpoints', () => {
            clearArmed(output);
            vscode.window.showInformationMessage(
                'HRW: Cleared armed breakpoints'
            );
        })
    );

    context.subscriptions.push(output);
}

/**
 * Fetch the stack and locals for a stop, then publish.
 *
 * Three DAP round-trips: `stackTrace` → `scopes` for the innermost frame →
 * `variables` for its most local scope. **Each failure is recorded rather than
 * swallowed**, because `variables: null` with a reason is a usable answer while
 * `variables: []` on a failed fetch is a lie about the program.
 */
async function publishStop(
    session: vscode.DebugSession,
    body: any,
    seq: number,
    publish: (state: DebugState) => void,
    output: vscode.OutputChannel,
): Promise<void> {
    const threadId: number | undefined = body?.threadId;
    const reason: string | undefined = body?.reason;
    // **`reason` alone cannot tell a benign stop from a fatal one.** On 2026-09-04 a stop
    // arrived as `reason: "exception"` with 24 frames, every one of them inside
    // `nvoglv64.dll` down to `BaseThreadInitThunk` — a graphics-driver worker thread with
    // no HRW frame on it at all. Whether that was a first-chance exception the driver
    // handles routinely or an access violation is the whole question, and DAP puts the
    // answer in these two fields, which were being dropped.
    const description: string | undefined = body?.description;
    const text: string | undefined = body?.text;

    let frames: RawFrame[] = [];
    let variables: RawVariable[] | null = null;
    let variablesError: string | undefined;
    let variablesScope: string | undefined;
    // Declared out here so a throw inside the loop still publishes the tally —
    // the tally is the diagnostic, and losing it is how the first attempt at
    // this feature ended up unable to explain itself.
    const stackAttempts: string[] = [];
    let stackShape: string | undefined;
    let totalFrames: number | undefined;

    try {
        if (threadId === undefined) {
            variablesError = 'the stopped event carried no threadId';
        } else {
            // **Ask more than one way, and record what each way returned.**
            //
            // The first version sent `levels: 0`, which DAP defines as "all
            // frames" — and `cppvsdbg` answered with an empty array (measured
            // 2026-08-08, on a real breakpoint stop with a valid threadId). The
            // payload then said "the adapter reported no stack frames", which
            // was true, useless, and indistinguishable from a thread that had
            // none. Depth is the whole point here: for `augment_traced` the
            // stack IS the augmenting path (`docs/ideas.md` #72).
            //
            // So try an explicit depth first, then the adapter's own default
            // shape, and publish the tally either way. The cap lives in
            // `buildDebugState`, which declares truncation rather than hiding it.
            const shapes: Array<{ shape: string; args: Record<string, unknown> }> = [
                {
                    // **One MORE than we will publish, so saturation is visible.**
                    // Asking for exactly the limit and receiving exactly the limit
                    // is indistinguishable from a stack that happens to be that
                    // deep, and `buildDebugState` then computed `40 > 40 === false`
                    // and declared a capped stack complete. Over-requesting by one
                    // makes the cap detectable even from an adapter that omits
                    // DAP's `totalFrames`, which `cppvsdbg` does.
                    shape: `levels=${DEFAULT_FRAME_LIMIT + 1}`,
                    args: { threadId, startFrame: 0, levels: DEFAULT_FRAME_LIMIT + 1 },
                },
                { shape: 'threadId only', args: { threadId } },
                { shape: 'levels=0 (DAP "all")', args: { threadId, startFrame: 0, levels: 0 } },
            ];

            let rawFrames: any[] = [];
            for (const attempt of shapes) {
                // One failing shape must not abort the others — an adapter that
                // rejects a shape outright is a result, not an error.
                let got: any[] = [];
                try {
                    const reply = await session.customRequest('stackTrace', attempt.args);
                    got = reply?.stackFrames ?? [];
                    // DAP's own count of what EXISTS, which the array is not.
                    const total = reply?.totalFrames;
                    if (typeof total === 'number') {
                        totalFrames = total;
                    }
                    stackAttempts.push(
                        `${attempt.shape} -> ${got.length}` +
                        (typeof total === 'number' ? ` of ${total}` : ' (no totalFrames)'),
                    );
                } catch (err) {
                    stackAttempts.push(`${attempt.shape} -> threw ${err}`);
                }
                if (got.length > 0) {
                    rawFrames = got;
                    stackShape = attempt.shape;
                    break;
                }
            }

            frames = rawFrames.map((f: any): RawFrame => ({
                name: f?.name,
                path: f?.source?.path,
                line: f?.line,
                column: f?.column,
            }));

            const top = rawFrames[0];
            if (!top) {
                variablesError =
                    `no stack frames from any request shape: ${stackAttempts.join('; ')}`;
            } else {
                const scopeReply = await session.customRequest('scopes', {
                    frameId: top.id,
                });
                const scopes: any[] = scopeReply?.scopes ?? [];
                // Prefer a locals scope by name. Adapters disagree here —
                // cppvsdbg leads with "Locals", others put registers or globals
                // first — so falling back to the first scope is a guess and the
                // scope name is published so the guess is visible.
                const scope = scopes.find(
                    (s: any) => /local/i.test(s?.name ?? '')
                ) ?? scopes[0];

                if (!scope?.variablesReference) {
                    variablesError = 'no scope with a variablesReference';
                } else {
                    const varReply = await session.customRequest('variables', {
                        variablesReference: scope.variablesReference,
                    });
                    const topLevel: RawVariable[] = (varReply?.variables ?? []).map(
                        (v: any): RawVariable => ({
                            name: v?.name,
                            value: v?.value,
                            type: v?.type,
                            variablesReference: v?.variablesReference,
                        })
                    );

                    // **Expand one level.** `cppvsdbg` renders an aggregate as a
                    // summary — a slice comes back as `{ len=2 }` — so without
                    // this the payload can say `match_eq` has two slots and not
                    // what is in them. Those contents are the partial
                    // permutation (`docs/ideas.md` #72, and matching.md Act 4),
                    // which is the single most valuable thing here.
                    //
                    // One level only, and bounded. The graph is arbitrarily deep
                    // — a `Vec<Option<usize>>` nests element → enum → payload —
                    // and following it unbounded would turn one stop into
                    // hundreds of round trips. Depth beyond this is a later
                    // decision, driven by a question it fails to answer.
                    variables = await Promise.all(
                        topLevel.map(async (v) => {
                            if (!v.variablesReference) {
                                return v;
                            }
                            try {
                                const kidReply = await session.customRequest('variables', {
                                    variablesReference: v.variablesReference,
                                });
                                const all: RawVariable[] = (kidReply?.variables ?? []).map(
                                    (k: any): RawVariable => ({
                                        name: k?.name,
                                        value: k?.value,
                                        type: k?.type,
                                        variablesReference: k?.variablesReference,
                                    })
                                );
                                const kept = all.slice(0, CHILD_LIMIT);
                                return {
                                    ...v,
                                    children: kept,
                                    childrenTruncated: all.length > kept.length,
                                };
                            } catch (err) {
                                // An aggregate that refused to expand keeps its
                                // summary. `children` stays absent, which means
                                // "not fetched" — never an empty array, which
                                // would claim it had no elements.
                                output.appendLine(
                                    `expand ${v.name} failed: ${err}`
                                );
                                return v;
                            }
                        })
                    );
                    variablesScope = scope.name;
                }
            }
        }
    } catch (err) {
        // Stays null. An adapter that refused the request must not be
        // indistinguishable from a frame that genuinely has no locals.
        variablesError = `${err}`;
    }

    const state = buildDebugState({
        seq,
        writtenAtMs: Date.now(),
        sessionId: session.id,
        sessionName: session.name,
        stopped: true,
        reason,
        description,
        text,
        threadId,
        frames,
        variables,
        variablesError,
        variablesScope,
        stackAttempts,
        stackShape,
        totalFrames,
    });
    publish(state);
    // Must-fire: the channel says what was published, so a silent failure to
    // capture cannot look like a session with nothing to report.
    output.appendLine(describeStop(state));
}

/**
 * Write the payload via temp file + rename.
 *
 * **Atomic deliberately.** Claude may read at any instant, and a torn read
 * either fails to parse or — worse — parses into something wrong. `rename`
 * within a directory is atomic on Windows and POSIX alike.
 *
 * Nothing deletes this file on shutdown, which is intentional: a reader is
 * required to check `writtenAtMs` (`isStale`) before trusting it, and that check
 * has to work anyway for the case where VS Code exits without warning.
 */
function writeDebugState(
    bridgeDir: string,
    state: DebugState,
    output: vscode.OutputChannel,
): void {
    const dest = path.join(bridgeDir, DEBUG_STATE_FILE);
    const tmp = `${dest}.tmp`;
    try {
        fs.writeFileSync(tmp, JSON.stringify(state, null, 2) + '\n');
        fs.renameSync(tmp, dest);
    } catch (err) {
        output.appendLine(`Failed to write ${DEBUG_STATE_FILE}: ${err}`);
    }
}

/**
 * Write a JSON file into the bridge directory atomically, as `writeDebugState`
 * does: a reader never sees half a file.
 */
function writeBridgeJson(
    bridgeDir: string,
    name: string,
    value: unknown,
    output: vscode.OutputChannel,
): void {
    const dest = path.join(bridgeDir, name);
    const tmp = `${dest}.tmp`;
    try {
        fs.writeFileSync(tmp, JSON.stringify(value, null, 2) + '\n');
        fs.renameSync(tmp, dest);
    } catch (err) {
        output.appendLine(`Failed to write ${name}: ${err}`);
    }
}

/**
 * Publish every breakpoint VS Code holds to `breakpoints.json`
 * (`editor_state.ts`), each marked enabled or not and armed by HRW or not.
 */
function publishBreakpoints(output: vscode.OutputChannel): void {
    if (!stateBridgeDir) { return; }
    const armed = new Set(armedBreakpoints.map(bp => bp.id));
    const list: RawBreakpoint[] = [];
    for (const bp of vscode.debug.breakpoints) {
        const common = {
            enabled: bp.enabled,
            condition: bp.condition ?? null,
            armedByHrw: armed.has(bp.id),
        };
        if (bp instanceof vscode.SourceBreakpoint) {
            list.push({
                kind: 'source',
                path: bp.location.uri.fsPath,
                // VS Code's lines are 0-based; everything HRW names is 1-based.
                line: bp.location.range.start.line + 1,
                ...common,
            });
        } else if (bp instanceof vscode.FunctionBreakpoint) {
            list.push({ kind: 'function', name: bp.functionName, ...common });
        }
    }
    writeBridgeJson(stateBridgeDir, BREAKPOINTS_FILE, buildBreakpointsState(list, Date.now()), output);
}

/**
 * Publish where a report tab is to `report-view.json` (`editor_state.ts`).
 */
function publishReportView(
    bridgeDir: string,
    panel: vscode.WebviewPanel,
    page: string,
    position: ReportPosition | null,
    closed: boolean,
    output: vscode.OutputChannel,
): void {
    lastViewPanel = closed ? undefined : panel;
    const tab = closed
        ? { visible: false, active: false, closed: true }
        : { visible: panel.visible, active: panel.active, closed: false };
    writeBridgeJson(bridgeDir, REPORT_VIEW_FILE, buildReportView(page, position, tab, Date.now()), output);
}

/**
 * Snapshot `vscode.debug.breakpoints` as plain data for `arm_verdict`.
 *
 * **`enabled` is carried, and that is the point.** A disabled breakpoint stays
 * in this list, so a lookup that ignored the flag would report a line as covered
 * when nothing will stop there — one click of *Disable All Breakpoints* away.
 */
function existingBreakpoints(): ExistingBreakpoint[] {
    const out: ExistingBreakpoint[] = [];
    for (const bp of vscode.debug.breakpoints) {
        if (!(bp instanceof vscode.SourceBreakpoint)) { continue; }
        out.push({
            path: bp.location.uri.fsPath,
            // Requests are 1-based; VS Code positions are 0-based. Converted
            // here so `arm_verdict` never has to know which side it is on.
            line: bp.location.range.start.line + 1,
            condition: bp.condition ?? undefined,
            enabled: bp.enabled,
        });
    }
    return out;
}

/**
 * Add breakpoints from the request. Accumulates per model; clears on model change.
 *
 * Returns the verdict that becomes the ack — **what is now in place**, not what
 * this call happened to do. See `arm_verdict.ts` for why those differ.
 */
function handleAdd(request: BreakpointRequest, output: vscode.OutputChannel): ArmVerdict {
    if (request.model && request.model !== currentModel) {
        clearArmed(output);
        currentModel = request.model;
        output.appendLine(`Model changed to: ${request.model}`);
    }

    // Planned against a snapshot taken BEFORE anything is added, so each entry
    // is judged against the state HRW's request arrived in.
    const plan = planAdd(
        request.breakpoints,
        existingBreakpoints(),
        p => fs.existsSync(p)
    );

    const added: vscode.Breakpoint[] = [];
    for (let i = 0; i < plan.length; i += 1) {
        const entry = request.breakpoints[i];
        const verdict = plan[i];
        const label = `${path.basename(entry.path)}:${entry.line}`;

        switch (verdict.outcome) {
            case 'fileMissing':
                output.appendLine(`File not found: ${entry.path}`);
                break;
            case 'alreadyEnabled':
                output.appendLine(`Already armed: ${label} — skipped`);
                break;
            case 'disabled':
                // Loud, because this is the case that used to pass for success.
                output.appendLine(
                    `DISABLED breakpoint at ${label} — nothing will stop; not arming a duplicate`
                );
                break;
            case 'armed': {
                const location = new vscode.Location(
                    vscode.Uri.file(entry.path),
                    new vscode.Position(entry.line - 1, 0)
                );
                added.push(
                    new vscode.SourceBreakpoint(location, true, entry.condition ?? undefined)
                );
                const cond = entry.condition ? ` [${entry.condition}]` : '';
                output.appendLine(`Armed: ${label}${cond}`);
                break;
            }
        }
    }

    if (added.length > 0) {
        vscode.debug.addBreakpoints(added);
        armedBreakpoints.push(...added);
        updateStatus();
        vscode.window.showInformationMessage(
            `HRW: Armed ${added.length} breakpoint(s) (${armedBreakpoints.length} total)`
        );
    }

    return summarize('add', plan);
}

/** Remove breakpoints matching the request entries (by file URI + line). */
function handleRemove(request: BreakpointRequest, output: vscode.OutputChannel): void {
    const toRemove: vscode.Breakpoint[] = [];
    const toKeep: vscode.Breakpoint[] = [];

    for (const bp of armedBreakpoints) {
        if (matchesAnyEntry(bp, request.breakpoints)) {
            toRemove.push(bp);
        } else {
            toKeep.push(bp);
        }
    }

    if (toRemove.length > 0) {
        vscode.debug.removeBreakpoints(toRemove);
        armedBreakpoints = toKeep;
        updateStatus();
        for (const entry of request.breakpoints) {
            const label = `${path.basename(entry.path)}:${entry.line}`;
            output.appendLine(`Removed: ${label}`);
        }
    }
}

/** Check whether a VS Code breakpoint matches any entry in the request (by file URI + line). */
function matchesAnyEntry(bp: vscode.Breakpoint, entries: BreakpointEntry[]): boolean {
    if (!(bp instanceof vscode.SourceBreakpoint)) { return false; }
    const bpUri = bp.location.uri.toString();
    const bpLine = bp.location.range.start.line;
    return entries.some(entry => {
        const entryUri = vscode.Uri.file(entry.path).toString();
        return bpUri === entryUri && bpLine === (entry.line - 1);
    });
}

/** Locate the `.hrw-bridge` directory — checks both `hrw/.hrw-bridge` and `.hrw-bridge` at root. */
function findBridgeDir(): string | undefined {
    const folders = vscode.workspace.workspaceFolders;
    if (!folders) { return undefined; }

    for (const folder of folders) {
        const root = folder.uri.fsPath;

        // hrw/.hrw-bridge (workspace root = Rumoca repo)
        const hrwBridge = path.join(root, 'hrw', BRIDGE_DIR_NAME);
        if (fs.existsSync(hrwBridge)) { return hrwBridge; }

        // .hrw-bridge at root (workspace root = hrw/)
        const rootBridge = path.join(root, BRIDGE_DIR_NAME);
        if (fs.existsSync(rootBridge)) { return rootBridge; }
    }

    return undefined;
}

/** Remove all armed breakpoints and reset model tracking. */
function clearArmed(output: vscode.OutputChannel): void {
    if (armedBreakpoints.length > 0) {
        vscode.debug.removeBreakpoints(armedBreakpoints);
        output.appendLine(`Cleared ${armedBreakpoints.length} armed breakpoint(s)`);
        armedBreakpoints = [];
        currentModel = undefined;
        updateStatus();
    }
}

function updateStatus(): void {
    // *HRW: Clear Armed Breakpoints* is in the Command Palette only while something is
    // armed (Doug, 2026-12-03). Set here, beside the status bar item, because every
    // change to `armedBreakpoints` already comes here, so the two cannot disagree.
    void vscode.commands.executeCommand('setContext', 'hrw.hasArmedBreakpoints', armedBreakpoints.length > 0);
    if (armedBreakpoints.length > 0) {
        statusItem.text = `$(debug-breakpoint) HRW: ${armedBreakpoints.length} armed`;
        statusItem.tooltip = 'Click to clear HRW armed breakpoints';
        statusItem.show();
    } else {
        statusItem.hide();
    }
    // Which breakpoints HRW armed is part of what Claude is told, so it is
    // republished with every change to the armed list.
    if (stateOutput) { publishBreakpoints(stateOutput); }
}

export function deactivate(): void {
    armedBreakpoints = [];
    currentModel = undefined;
}

// ---- Report (`hrw/src/compile_report.rs`) ----
//
// *HRW: Open Report* compiles the open `.mo` file with HRW's
// own compile path and shows every stage in a tab. One panel per model file, so
// re-running the command on the same file refreshes its tab instead of adding one.

/** Open report tabs, keyed by model file, with the page each one shows. */
const reportPanels = new Map<string, { panel: vscode.WebviewPanel; outPath: string }>();
/** The bridge directory whose seen file is being watched, once a report has opened. */
let watchedBridgeDir: string | undefined;

function registerReportCommand(
    context: vscode.ExtensionContext,
    output: vscode.OutputChannel,
): void {
    context.subscriptions.push(
        vscode.commands.registerCommand('hrw.compilationReport', async (resource?: vscode.Uri) => {
            const file = resource?.fsPath ?? vscode.window.activeTextEditor?.document.uri.fsPath;
            if (!file || !isModelicaFile(file)) {
                vscode.window.showWarningMessage('HRW: open a Modelica (.mo) file to report on.');
                return;
            }
            // Report on what is on disk, which is what HRW reads.
            const open = vscode.workspace.textDocuments.find(d => d.uri.fsPath === file);
            if (open?.isDirty) { await open.save(); }

            const repoRoot = repoRootFor(context);
            if (!repoRoot) { return; }
            const outPath = reportOutPath(repoRoot, file);
            const args = cargoReportArgs(file, outPath);
            output.appendLine(`Report: cargo ${args.join(' ')}`);

            const result = await vscode.window.withProgress(
                {
                    location: vscode.ProgressLocation.Notification,
                    title: `HRW: compiling ${path.basename(file)}…`,
                },
                () => runCargo(args, repoRoot),
            );
            if (result.error) {
                // Failing loudly: a report that silently did not appear would read as
                // "nothing to show", the silence the must-fire rule forbids.
                output.appendLine(result.stderr);
                output.show(true);
                vscode.window.showErrorMessage(
                    `HRW: the report failed (${result.error}). See the HRW Bridge output.`
                );
                return;
            }
            const bridgeDir = path.join(repoRoot, 'hrw', '.hrw-bridge');
            watchDeliveries(context, bridgeDir, output);
            showReport(file, outPath, bridgeDir, output, path.basename(file, path.extname(file)));
        })
    );
}

/**
 * Open the reports live HRW exports. *File → Export report* writes
 * the compile on screen to a page and then `report-open-request.json`; this
 * shows the page in the same kind of tab the right-click command uses, and
 * always replies in `report-open-ack.json`, because HRW reports a request
 * nobody answered (`App::tick_report_open`).
 */
function watchReportOpenRequests(
    context: vscode.ExtensionContext,
    bridgeDir: string,
    output: vscode.OutputChannel,
): void {
    const requestPath = path.join(bridgeDir, OPEN_REQUEST_FILE);
    const reply = (ack: Record<string, unknown>): void => {
        fs.writeFileSync(path.join(bridgeDir, OPEN_ACK_FILE), JSON.stringify(ack) + '\n');
    };
    const handle = (): void => {
        if (!fs.existsSync(requestPath)) { return; }
        let raw: unknown;
        try {
            raw = JSON.parse(fs.readFileSync(requestPath, 'utf-8'));
        } catch {
            return; // half-written; the change event for the finished write follows
        }
        fs.rmSync(requestPath, { force: true });
        const wanted = parsePageRequest(raw);
        if (wanted) {
            try {
                watchDeliveries(context, bridgeDir, output);
                showPage(wanted.page, wanted.place, bridgeDir, output);
                output.appendLine(`Opened page ${wanted.page}#${wanted.place}`);
                reply(openAck(wanted.seq));
            } catch (err) {
                output.appendLine(`Page NOT opened: ${err}`);
                reply(openAck(wanted.seq, err instanceof Error ? err.message : String(err)));
            }
            return;
        }
        const request = parseOpenRequest(raw);
        if (!request) {
            output.appendLine(`Report open request ignored: not a version this extension knows`);
            return;
        }
        try {
            if (!fs.existsSync(request.page)) {
                throw new Error(`no page at ${request.page}`);
            }
            watchDeliveries(context, bridgeDir, output);
            showReport(request.source, request.page, bridgeDir, output, request.model);
            output.appendLine(`Opened exported report ${request.page}`);
            reply(openAck(request.seq));
        } catch (err) {
            output.appendLine(`Exported report NOT opened: ${err}`);
            reply(openAck(request.seq, err instanceof Error ? err.message : String(err)));
        }
    };
    const watcher = vscode.workspace.createFileSystemWatcher(
        new vscode.RelativePattern(vscode.Uri.file(bridgeDir), OPEN_REQUEST_FILE)
    );
    watcher.onDidCreate(handle);
    watcher.onDidChange(handle);
    context.subscriptions.push(watcher);
}

/**
 * Tell a report page when the prompt hook has delivered its items. The hook
 * writes `report-items-seen.json` naming the items file's mtime once it has
 * printed the set; when that matches the current items file, the page that
 * wrote it hears `items-delivered` and its next `+` starts a new set. Polled
 * once a second, which is far faster than Doug types a question.
 */
function watchDeliveries(
    context: vscode.ExtensionContext,
    bridgeDir: string,
    output: vscode.OutputChannel,
): void {
    if (watchedBridgeDir === bridgeDir) { return; }
    watchedBridgeDir = bridgeDir;
    const seenPath = path.join(bridgeDir, ITEMS_SEEN_FILE);
    const itemsPath = path.join(bridgeDir, ITEMS_FILE);
    fs.watchFile(seenPath, { interval: 1000 }, () => {
        try {
            const seen: unknown = JSON.parse(fs.readFileSync(seenPath, 'utf-8'));
            const mtime = fs.statSync(itemsPath).mtimeMs;
            if (!wasDelivered(seen, mtime)) { return; }
            const record = JSON.parse(fs.readFileSync(itemsPath, 'utf-8')) as { report?: string };
            for (const { panel, outPath } of reportPanels.values()) {
                if (outPath === record.report) {
                    void panel.webview.postMessage({ kind: 'items-delivered' });
                }
            }
        } catch (err) {
            // The items file may be gone (a cleared set); nothing to tell a page then.
            output.appendLine(`Report items: delivery check skipped (${err})`);
        }
    });
    context.subscriptions.push({ dispose: () => fs.unwatchFile(seenPath) });
}

/**
 * The Rumoca repository to run cargo in, or `undefined` after saying why not. See
 * `findRepoRoot` for why the extension's own path is resolved first.
 */
function repoRootFor(context: vscode.ExtensionContext): string | undefined {
    const repoRoot = findRepoRoot(
        [
            repoRootFromExtension(fs.realpathSync(context.extensionPath)),
            ...(vscode.workspace.workspaceFolders ?? []).map(f => f.uri.fsPath),
        ],
        fs.existsSync,
    );
    if (!repoRoot) {
        vscode.window.showErrorMessage(
            'HRW: could not find the Rumoca repository (no hrw/Cargo.toml beside the ' +
            'extension or in an open workspace folder).'
        );
    }
    return repoRoot;
}

interface CargoResult { error?: string; stderr: string }

function runCargo(args: string[], cwd: string): Promise<CargoResult> {
    return new Promise(resolve => {
        execFile('cargo', args, { cwd, maxBuffer: 64 * 1024 * 1024 }, (error, _stdout, stderr) => {
            resolve({ error: error ? error.message.split('\n')[0] : undefined, stderr });
        });
    });
}

/**
 * Show a report page in its tab. `file` keys the tab (the model file, or for an
 * export the source HRW compiled), so the right-click command and an export of
 * the same model refresh one tab rather than opening two.
 */
function showReport(
    file: string,
    outPath: string,
    bridgeDir: string,
    output: vscode.OutputChannel,
    model: string,
): void {
    const title = `Report: ${model}`;
    let entry = reportPanels.get(file);
    if (!entry) {
        const created = vscode.window.createWebviewPanel(
            'hrwCompilationReport',
            title,
            vscode.ViewColumn.Beside,
            // The page draws itself from its embedded data with an inline script.
            { enableScripts: true, retainContextWhenHidden: true },
        );
        entry = adoptPanel(created, file, outPath, bridgeDir, output);
    }
    entry.outPath = outPath;
    setPage(entry.panel, outPath, title);
    entry.panel.reveal(undefined, true);
}

/**
 * Bring report tabs back after a reload. VS Code restores a webview tab
 * only for a view type with a serializer, and hands it the state the page recorded;
 * the page records its own path (`withPageMarker`, then `GATHER_JS`), so the tab is
 * reopened on the same file. A page whose file has gone says so rather than showing
 * nothing. Registered before `activate`'s early return, and the extension activates
 * for it (`onWebviewPanel:hrwCompilationReport` in package.json).
 */
function registerReportSerializer(
    context: vscode.ExtensionContext,
    output: vscode.OutputChannel,
): void {
    context.subscriptions.push(
        vscode.window.registerWebviewPanelSerializer('hrwCompilationReport', {
            async deserializeWebviewPanel(panel: vscode.WebviewPanel, state: unknown) {
                const page = restoredPage(state);
                const bridgeDir = page ? bridgeDirOf(page) : undefined;
                if (!page || !bridgeDir || !fs.existsSync(page)) {
                    output.appendLine(`Report tab not restored: ${page ?? 'it recorded no page'}`);
                    panel.webview.html =
                        '<p style="font-family: sans-serif">This HRW page no longer exists. ' +
                        'Generate it again (right-click a .mo file).</p>';
                    return;
                }
                panel.webview.options = { enableScripts: true };
                watchDeliveries(context, bridgeDir, output);
                adoptPanel(panel, page, page, bridgeDir, output);
                setPage(panel, page, panel.title);
                output.appendLine(`Report tab restored: ${page}`);
            },
        })
    );
}

/** What each page's tab was last given, so a page recorded again is drawn again. */
const shownPages = new Map<string, string>();

/**
 * Show a page of recorded runs in its tab, at a place on it (`page_tab.ts`). A page
 * already open goes to the place; one whose files have changed is drawn afresh.
 */
function showPage(file: string, place: string, bridgeDir: string, output: vscode.OutputChannel): void {
    const page = path.resolve(file);
    if (!isPage(page, path.dirname(bridgeDir))) { throw new Error(`${file} is not a page under hrw/`); }
    const html = assembledPage(page, bridgeDir);
    const open = reportPanels.get(page);
    if (open && shownPages.get(page) === html) {
        void open.panel.webview.postMessage({ kind: 'go', place });
        open.panel.reveal(undefined, true);
        return;
    }
    // Beside the editor Doug is in, or where HRW's tabs already are.
    const title = pageTitle(html, page);
    const asleep = open ? [] : sleepingTabs(title);
    const column = asleep[0]?.group.viewColumn
        ?? [...reportPanels.values()][0]?.panel.viewColumn ?? vscode.ViewColumn.Beside;
    const panel = open?.panel ?? vscode.window.createWebviewPanel(
        'hrwPage', title, { viewColumn: column, preserveFocus: true },
        { enableScripts: true, retainContextWhenHidden: true },
    );
    drawPage(panel, page, place, bridgeDir, output);
    panel.reveal(undefined, true);
    if (asleep.length > 0) { void vscode.window.tabGroups.close(asleep, true); }
}

/**
 * The tabs of a page that a reload brought back and nobody has looked at since. VS Code
 * hands such a tab to its serializer only when it is first shown, so until then it is in
 * no list of ours, and opening its page again would leave two tabs. Called only when the
 * page has no tab that is awake, so a tab with the page's title is one of these.
 */
function sleepingTabs(title: string): vscode.Tab[] {
    return vscode.window.tabGroups.all.flatMap(group => group.tabs).filter(tab =>
        tab.label === title && tab.input instanceof vscode.TabInputWebview
        // VS Code puts a prefix of its own before the type we gave.
        && tab.input.viewType.endsWith('hrwPage'));
}

/** A page's text for a tab, at no place in particular. */
function assembledPage(page: string, bridgeDir: string, place = ''): string {
    return assemblePage(page, path.dirname(bridgeDir), f => fs.readFileSync(f, 'utf-8'), place);
}

/** Put a page in a tab, and answer it as a report is answered. */
function drawPage(
    panel: vscode.WebviewPanel,
    page: string,
    place: string,
    bridgeDir: string,
    output: vscode.OutputChannel,
): void {
    if (!reportPanels.has(page)) {
        adoptPanel(panel, page, page, bridgeDir, output);
        panel.onDidDispose(() => shownPages.delete(page));
    }
    panel.webview.html = assembledPage(page, bridgeDir, place);
    shownPages.set(page, assembledPage(page, bridgeDir));
}

/** Bring a page's tab back after a reload, where it was (`registerReportSerializer`). */
function registerPageSerializer(context: vscode.ExtensionContext, output: vscode.OutputChannel): void {
    context.subscriptions.push(
        vscode.window.registerWebviewPanelSerializer('hrwPage', {
            async deserializeWebviewPanel(panel: vscode.WebviewPanel, state: unknown) {
                const was = restoredPlace(state);
                const bridgeDir = findBridgeDir();
                panel.webview.options = { enableScripts: true };
                try {
                    if (!was || !bridgeDir || !isPage(was.page, path.dirname(bridgeDir))) {
                        throw new Error(was?.page ?? 'it recorded no page');
                    }
                    drawPage(panel, was.page, was.place, bridgeDir, output);
                    watchDeliveries(context, bridgeDir, output);
                } catch (err) {
                    output.appendLine(`Page tab not restored: ${err}`);
                    panel.webview.html = '<p style="font-family: sans-serif">This page could not be ' +
                        'brought back. Open it again from its link in HRW.</p>';
                }
            },
        })
    );
}

/** The model's folder, from the JSON beside a report page, or `undefined`. */
function modelFolder(page: string): string | undefined {
    try {
        const json = page.replace(/\.html$/, '.json');
        return modelFolderOf(JSON.parse(fs.readFileSync(json, 'utf-8')));
    } catch {
        return undefined;
    }
}

/** Show a file in an editor tab beside the report, at a line when one is given. */
async function openFileInEditor(
    target: { path: string; line?: number },
    output: vscode.OutputChannel,
): Promise<void> {
    try {
        const doc = await vscode.workspace.openTextDocument(target.path);
        const at = new vscode.Position(Math.max(0, (target.line ?? 1) - 1), 0);
        await vscode.window.showTextDocument(doc, {
            viewColumn: vscode.ViewColumn.Beside,
            selection: new vscode.Range(at, at),
            preview: true,
        });
    } catch (err) {
        output.appendLine(`Could not open ${target.path}: ${err}`);
    }
}

/**
 * Put a page in a tab, marked with its own path (`withPageMarker`) so the page records
 * it and a reload can bring the tab back (`registerReportSerializer`).
 */
function setPage(panel: vscode.WebviewPanel, outPath: string, title: string): void {
    panel.title = title;
    panel.webview.html = withPageMarker(fs.readFileSync(outPath, 'utf-8'), outPath);
}

/**
 * Register a report tab, new or restored after a reload, and answer its page by
 * writing the gathered items for the prompt hook.
 */
function adoptPanel(
    created: vscode.WebviewPanel,
    file: string,
    outPath: string,
    bridgeDir: string,
    output: vscode.OutputChannel,
): { panel: vscode.WebviewPanel; outPath: string } {
    const own = { panel: created, outPath };
    reportPanels.set(file, own);
    // Where this tab's page is (`position` messages), for `report-view.json`.
    let position: ReportPosition | null = null;
    created.onDidDispose(() => {
        reportPanels.delete(file);
        // Only the tab that last described itself may say the tab is gone.
        if (lastViewPanel === created) {
            publishReportView(bridgeDir, created, own.outPath, null, true, output);
        }
    });
    // Shown, hidden behind another tab, focused: rewritten when it is this tab's to say.
    created.onDidChangeViewState(() => {
        if (created.active || lastViewPanel === created) {
            publishReportView(bridgeDir, created, own.outPath, position, false, output);
        }
    });
    // The tray changed: write the whole set for the prompt hook (or remove the
    // file when it is empty), and always answer the page, so a failed write
    // shows there instead of vanishing. There is one items file, so any other
    // report tab's set has just been replaced, and that page is told.
    created.webview.onDidReceiveMessage(message => {
        // Where the page is: a stage, a sub-view, a walk's stop.
        const moved = reportPosition(message);
        if (moved) {
            position = moved;
            publishReportView(bridgeDir, created, own.outPath, position, false, output);
            return;
        }
        // A link to source (Parse's Summary): open the file beside the report, at its
        // line. The bridge directory is `<repo>/hrw/.hrw-bridge`.
        const repoRoot = path.resolve(bridgeDir, '..', '..');
        const target = openFileTarget(
            message,
            { repo: repoRoot, model: modelFolder(own.outPath) },
            fs.existsSync,
        );
        if (target) {
            void openFileInEditor(target, output);
            return;
        }
        // A link on a page of recorded runs, or a report's link to one.
        const linked = linkTarget(message, own.outPath, repoRoot, fs.existsSync);
        if (linked) {
            if ('file' in linked) {
                void openFileInEditor({ path: linked.file }, output);
                return;
            }
            try {
                showPage(linked.page, linked.place, bridgeDir, output);
            } catch (err) {
                output.appendLine(`Page NOT opened: ${err}`);
            }
            return;
        }
        // A breakpoint a walk's stop offers (`docs/ideas.md` #103): armed as HRW's own
        // requests are, add-only; it stops when that code next runs under the debugger.
        const breakpoint = breakpointTarget(message, repoRoot, fs.existsSync);
        if (breakpoint) {
            handleAdd({ version: 1, breakpoints: [breakpoint] }, output);
            return;
        }
        // `own.outPath`, not the first call's: the tab may since show a page
        // written elsewhere (an export of the same model).
        const record = itemsRecord(message, own.outPath, Date.now());
        if (!record) { return; }
        const items = record.items as unknown[];
        try {
            fs.mkdirSync(bridgeDir, { recursive: true });
            const itemsPath = path.join(bridgeDir, ITEMS_FILE);
            if (items.length === 0) {
                fs.rmSync(itemsPath, { force: true });
            } else {
                fs.writeFileSync(itemsPath, JSON.stringify(record, null, 2) + '\n');
            }
            output.appendLine(`Report items saved: ${items.length} from ${path.basename(own.outPath)}`);
            void created.webview.postMessage({ kind: 'items-saved', count: items.length });
            for (const other of reportPanels.values()) {
                if (other.panel !== created) {
                    void other.panel.webview.postMessage({ kind: 'items-replaced' });
                }
            }
        } catch (err) {
            output.appendLine(`Report items NOT written: ${err}`);
            void created.webview.postMessage({ kind: 'items-failed', error: String(err) });
        }
    });
    return own;
}
