//! The `[hrw-context]` hook: report HRW's assembled context on every prompt.
//!
//! Run by Claude Code's `UserPromptSubmit` hook (`.claude/settings.json`) through the
//! thin binary `src/bin/hrw-context.rs`. Prints a few lines describing what HRW
//! currently has assembled, so a question arrives with the context it is about.
//!
//! # The problem it solves
//!
//! HRW writes the capture to `.hrw-bridge/focus.json`, but nothing pushes that at
//! Claude — he has to think to read it. That makes an unprefaced question a coin-flip:
//! usually he looks, sometimes he answers about the wrong subject, and the failure is
//! silent. This turns "Claude must remember" into "Claude is always told".
//!
//! # Why it is Rust (2026-11-26)
//!
//! It was a PowerShell script in `hrw/scripts/` until the Fedora XPS joined the Windows
//! machine (deleted 2026-11-26; git has it):
//! Windows PowerShell exists on neither Linux nor macOS, and `pwsh` is installed on
//! neither of Doug's machines. Doug chose a Rust rewrite over a bash port, which would
//! have been a second copy of this logic to keep in step. Being Rust bought two further
//! things: the string contracts with `record_action` are now checked by the compiler's
//! neighbours rather than by parsing a script, and the behavioural tests below run
//! in-process on every OS — they were `#[cfg(windows)]` and spawned `powershell`.
//!
//! # It always prints something
//!
//! Every line carries the `[hrw-context]` tag, so its ABSENCE is evidence the hook is
//! not running — on a machine where it was never built, say. Silence would be
//! indistinguishable from "nothing is captured", which is the wrong-negative shape
//! this repository treats as the error nobody catches. Same reasoning as
//! `debug-state.json`'s `variables: null` meaning NOT FETCHED rather than none.
//!
//! # It reads `session.json`, not `focus.json`
//!
//! The capture file is ~740 KB and parsing it on every prompt would tax every message
//! Doug sends. `session.json` is ~7 KB and already carries the same summary —
//! `context.pointing_at`.
//!
//! **The two files are written by different mechanisms, and keeping them in step is
//! the whole correctness of this hook.** `focus.json` is written by `bridge::write`
//! whenever the context changes; `session.json` only at the end of a frame in which an
//! action was RECORDED or (since 2026-12-24) the window's snapshot changed. Since 2026-11-07 `bridge::write` records a `context-emitted`
//! action itself, so every context change moves both files in the same frame. Before
//! that, the Question Bar's × buttons recorded nothing, and this hook went on
//! reporting a point Doug had cleared.
//!
//! So: the point's AGE comes from the last point gesture in the trail; whether a point
//! EXISTS comes from the snapshot; and `focus.json`'s mtime is a CROSS-CHECK against
//! the `context-emitted` action that wrote it. (Until 2026-11-06 the age came from that
//! mtime, which any writer could move.)

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::diagnostics::{format_utc_millis, parse_utc_millis};

/// The tag on every line. Its absence means the hook did not run.
pub const TAG: &str = "[hrw-context]";

/// **The action kinds that mark a point gesture — the actual recorded kinds.**
///
/// The PowerShell draft of this filter matched `'capture'`, which exists nowhere in
/// the trail: the word appeared only inside a doc comment, and a grep hit in prose was
/// read as a code fact. The bug would have been silent in the worst way — *"NO
/// capture"* forever, a false absence replacing a merely-unreliable age.
/// `doc_citations::the_hook_matches_real_action_kinds` fails by name if any name here
/// stops being a `record_action` literal in `src/`.
pub const POINT_KINDS: &[&str] = &[
    "point-at",
    "point-at-selection",
    "point-at-curve",
    "point-dropped",
];

/// The action `bridge::write` records whenever it writes `focus.json` — the
/// cross-check's reference. Checked by the same test as [`POINT_KINDS`].
pub const EMIT_KINDS: &[&str] = &["context-emitted"];

/// Everything the report depends on that is not a file under `root`.
///
/// Passed in rather than read inside [`report`] so the tests can fix each one: the
/// clock, the prompt, and the process probe are exactly the inputs the behavioural
/// tests need to hold still.
pub struct Inputs {
    /// The project root — `$CLAUDE_PROJECT_DIR`, the directory holding `hrw/`.
    pub root: PathBuf,
    /// The prompt text from the hook's stdin JSON, if any.
    pub prompt: Option<String>,
    /// The time the message was sent.
    pub now: SystemTime,
    /// Whether HRW's window (`hrw-gpui`) was running at `now`; `None` when this OS has no
    /// probe (see [`hrw_is_running`]).
    pub hrw_running: Option<bool>,
}

/// Build the report. Never panics on bad input: every unreadable file becomes a
/// tagged line saying so, because a crash here would be the silence this exists to
/// prevent.
pub fn report(inputs: &Inputs) -> Vec<String> {
    let mut out = Vec::new();
    let bridge = inputs.root.join("hrw").join(".hrw-bridge");
    let now_ms = millis(inputs.now);

    // The question block runs first, before anything that can exit early, so an
    // unreadable session.json cannot hide a waiting question.
    report_question(&mut out, inputs, &bridge, now_ms);
    report_items(&mut out, &bridge, now_ms);
    report_context(&mut out, &bridge, now_ms, inputs.hrw_running);
    // Last, and outside `report_context`, whose early returns must not hide a stop.
    report_debug_stop(&mut out, &bridge, &inputs.root, now_ms, inputs.hrw_running);
    report_breakpoints(&mut out, &bridge, &inputs.root, now_ms);
    report_report_view(&mut out, &bridge, now_ms);
    out
}

/// Push one tagged line.
fn say(out: &mut Vec<String>, line: impl AsRef<str>) {
    out.push(format!("{TAG} {}", line.as_ref()));
}

/// `"42s ago"`, `"8m ago"`, `"3h ago"` — the hook's one age format.
///
/// Rounds half to even, which is what PowerShell's `[int]` cast did, so an age reads
/// the same as it did from the script.
fn format_age(seconds: i64) -> String {
    if seconds < 90 {
        return format!("{seconds}s ago");
    }
    if seconds < 5400 {
        return format!("{}m ago", (seconds as f64 / 60.0).round_ties_even() as i64);
    }
    format!(
        "{}h ago",
        (seconds as f64 / 3600.0).round_ties_even() as i64
    )
}

/// Unix milliseconds of a `SystemTime`; 0 for a time before 1970.
fn millis(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Seconds from `then_ms` to `now_ms`, negative if `then` is in the future.
fn seconds_between(then_ms: u128, now_ms: u128) -> i64 {
    let (then, now) = (then_ms as i128, now_ms as i128);
    ((now - then) / 1000) as i64
}

/// A file's mtime in Unix milliseconds, or `None` if it cannot be read.
fn mtime_ms(path: &Path) -> Option<u128> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(millis)
}

/// Read and parse a JSON file, with the error as text for the line that reports it.
fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// A JSON value as PowerShell interpolated it: a string bare, null as nothing, and
/// anything else in its JSON form.
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// PowerShell truthiness, for the `if ($app.tour)` shape: null, `false`, `""` and 0
/// are absent.
fn present(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    }
}

/// Remove the editor's `<ide_…>…</ide_…>` notes from a prompt.
///
/// **The VS Code extension puts its own notes in front of what Doug typed.** Found on
/// the FIRST REAL USE, 2026-11-07: Doug opened a file, typed `?`, and the message
/// arrived as `<ide_opened_file>The user opened the file …</ide_opened_file>` followed
/// by `?` — so the whole prompt was not `?`, and the hook announced "Doug has not
/// typed ? yet" to the `?` itself. Every test had sent a bare `?`, which is not what
/// the editor sends. The tags have a fixed, documented form, so removing them is
/// stripping the harness's markup, not interpreting Doug's words; what remains is
/// still compared exactly.
///
/// Matches what the script's regex `(?s)<ide_[a-z_]+>.*?</ide_[a-z_]+>` matched: an
/// opening tag, then the NEAREST closing tag of the same form.
fn strip_ide_notes(prompt: &str) -> String {
    /// The length of `<ide_name>` or `</ide_name>` at the start of `s`, if it is one.
    fn tag_len(s: &str, opener: &str) -> Option<usize> {
        let rest = s.strip_prefix(opener)?;
        let name = rest
            .bytes()
            .take_while(|b| b.is_ascii_lowercase() || *b == b'_')
            .count();
        (name > 0 && rest.as_bytes().get(name) == Some(&b'>')).then_some(opener.len() + name + 1)
    }

    let mut kept = String::with_capacity(prompt.len());
    let mut rest = prompt;
    while let Some(at) = rest.find("<ide_") {
        let candidate = &rest[at..];
        let closing = tag_len(candidate, "<ide_").and_then(|open| {
            let body = &candidate[open..];
            body.match_indices("</ide_")
                .find_map(|(i, _)| tag_len(&body[i..], "</ide_").map(|n| open + i + n))
        });
        match closing {
            Some(end) => {
                kept.push_str(&rest[..at]);
                rest = &candidate[end..];
            }
            None => {
                // Not a note: keep the `<` and look again after it.
                kept.push_str(&rest[..at + 1]);
                rest = &rest[at + 1..];
            }
        }
    }
    kept.push_str(rest);
    kept
}

// ===========================================================================
// THE QUESTION DOUG ASKED IN HRW (2026-11-07)
// ===========================================================================

/// Say which of HRW's questions are waiting, or deliver them on `?`.
///
/// Doug asks questions in HRW's chat, and each waits there until it has an answer file
/// ([`crate::chat`]). Usually the listener wakes Claude with it. When nobody was listening,
/// this is the other way it arrives: on `?` this prints it; on any other prompt it says, in
/// one line, that a question is waiting. **Waiting is read from the files and never
/// remembered here**, so a question stops being announced when it is answered and not
/// before.
///
/// **The question's context is not the live context, and the output says so.** The
/// lines printed after this describe what HRW holds NOW; the question was asked about
/// the context frozen in its own file. If Doug clicked after asking, they differ — and
/// reading the live `pointing at:` line as the question's referent would be the exact
/// join-by-time defect this design removes.
fn report_question(out: &mut Vec<String>, inputs: &Inputs, bridge: &Path, now_ms: u128) {
    let folder = bridge.join("chat");
    let waiting = crate::chat::waiting(&folder);

    // `?` on its own is a PROTOCOL TOKEN, matched exactly. It is never a substring
    // search over Doug's words, which docs/identity-and-provenance.md forbids.
    let prompt = inputs.prompt.as_deref();
    let asks_for_question = prompt.is_some_and(|p| strip_ide_notes(p).trim() == "?");

    // A new session listens only once it starts to, and nothing else would tell it.
    if inputs.hrw_running == Some(true)
        && !crate::chat::is_listening(&folder, inputs.now)
        && !waiting.iter().any(|(_, _, heard)| *heard)
    {
        say(
            out,
            "NOBODY IS LISTENING FOR QUESTIONS ASKED IN HRW'S CHAT - run `sh hrw/scripts/hear-question.sh` in the background (its ending is a question; answer it, then start it again)",
        );
    }

    if waiting.is_empty() {
        if asks_for_question {
            say(out, "no HRW question is waiting - every one has an answer");
        }
        return;
    }
    for (number, file, heard) in &waiting {
        let age = mtime_ms(file).map_or_else(
            || "at an unknown time".to_owned(),
            |asked| format_age(seconds_between(asked, now_ms)),
        );
        if !asks_for_question {
            let heard = if *heard {
                "it was heard, and has no answer file yet"
            } else {
                "nobody has heard it"
            };
            say(
                out,
                format!(
                    "HRW QUESTION {number} IS WAITING (asked {age}; {heard}) - if this message is not about it, say so"
                ),
            );
            continue;
        }
        let q = match read_json(file) {
            Ok(q) => q,
            Err(e) => {
                say(out, format!("HRW question {number} is unreadable: {e}"));
                continue;
            }
        };
        say(
            out,
            format!(
                "HRW QUESTION {number}, asked {age} - answer it in this conversation, and with the same words as Markdown in {}, where HRW shows it:",
                file.with_extension("md").display()
            ),
        );
        say(out, format!("  question: {}", text(&q["question"])));
        say(out, format!("  asked at: {}", text(&q["place"]["says"])));
        // Doug, 2026-11-07: "for me, 'this' often means the entire assembled context. ...
        // If ever I use 'this' in a question and you need clarification, then you should ask."
        say(
            out,
            "  if the question says 'this' and its referent is unclear, ASK Doug - HRW does not resolve it, and for him it often means the whole assembled context",
        );
        say(
            out,
            format!(
                "  the context it was asked about is \"context\" in {} - the SAME document focus.json held at that moment; open it for node detail",
                file.display()
            ),
        );
    }
    if asks_for_question {
        say(
            out,
            "  the lines below are the LIVE context NOW; if Doug clicked after asking they differ, and a question is about its own",
        );
    }
}

/// The most of one item's text or value the hook prints; the rest stays in the files.
const ITEM_TEXT_LIMIT: usize = 4000;

/// `text` cut to [`ITEM_TEXT_LIMIT`] characters, saying where the rest is.
fn capped(text: &str, rest_in: &str) -> String {
    let shown: String = text.chars().take(ITEM_TEXT_LIMIT).collect();
    if shown.len() < text.len() {
        format!("{shown} [cut at {ITEM_TEXT_LIMIT} characters; the rest is in {rest_in}]")
    } else {
        shown
    }
}

/// Deliver the items gathered in a report, with the next message, once.
///
/// Doug adds rows and text selections to the tray of a report's tab
/// (`compile_report.rs`); the VS Code extension writes `report-items.json` on every
/// change; he then types his question here, and the message is the question about
/// those items (his choice, 2026-12-03: the page gathers, the chat asks). **The set
/// is frozen by its last change**, the same binding the Question Bar gives a
/// question (`DECISIONS.md`, 2026-11-07: a question joined to a live file only by
/// time was the defect), so it is printed with the first message after it changed
/// and never again. "Shown" is keyed to the file's mtime, and the extension watches
/// `report-items-seen.json` to tell the page its items were delivered.
///
/// A row item carries only a stage key and a path. Its value is looked up here, in
/// the JSON the report wrote beside its page ([`crate::compile_report::value_at`]),
/// and only if that JSON still has the `report_id` the items were gathered from: a
/// regenerated report may hold a different node at the same path.
fn report_items(out: &mut Vec<String>, bridge: &Path, now_ms: u128) {
    let items_path = bridge.join("report-items.json");
    let seen_path = bridge.join("report-items-seen.json");
    let Some(mtime) = mtime_ms(&items_path) else {
        return;
    };
    let seen = read_json(&seen_path)
        .ok()
        .and_then(|v| v.get("items_mtime_ms").and_then(Value::as_u64));
    if seen.is_some_and(|s| u128::from(s) == mtime) {
        return;
    }
    let r = match read_json(&items_path) {
        Ok(r) => r,
        Err(e) => {
            say(
                out,
                format!("report-items.json exists but is unreadable: {e}"),
            );
            return;
        }
    };
    let items = r["items"].as_array().cloned().unwrap_or_default();
    if !items.is_empty() {
        print_items(out, &r, &items, seconds_between(mtime, now_ms));
    }
    let seen = serde_json::json!({ "items_mtime_ms": mtime as u64 });
    if let Err(e) = std::fs::write(&seen_path, seen.to_string()) {
        say(
            out,
            format!(
                "could not record the report items as shown ({e}) - they will be printed again"
            ),
        );
    }
}

/// The lines for one delivered set of report items.
fn print_items(out: &mut Vec<String>, r: &Value, items: &[Value], age_s: i64) {
    use crate::compile_report::{data_path, stage_in, value_at};
    // Where they were gathered: a report. (A guide chapter set `from` until
    // the guide was deleted on 2026-12-23.)
    // A page of recorded runs, in a tab of its own (2026-12-31), names itself.
    let page = r["page"].as_str();
    let place = page.map_or_else(
        || format!("the report of {}", text(&r["model"])),
        |page| format!("the page {page}"),
    );
    say(
        out,
        format!(
            "REPORT ITEMS, gathered {} in {place} - Doug gathered these; this message is his question about them:",
            format_age(age_s),
        ),
    );
    let following = text(&r["following"]);
    if !following.is_empty() {
        say(
            out,
            format!("  while finding variable: {following} (highlighted in the report)"),
        );
    }
    let report = text(&r["report"]);
    let data_file = data_path(Path::new(&report));
    // Only a tree row has a value to look up; selected text carries its own words, so
    // no report data is read or missed.
    let wants_values = items.iter().any(|i| i["kind"] == "node");
    let data = match read_json(&data_file) {
        _ if !wants_values => None,
        Ok(d) if d["report_id"] == r["report_id"] => Some(d),
        Ok(d) => {
            say(
                out,
                format!(
                    "  values not shown: the report was regenerated after these items were gathered (report_id {} then, {} now), so a path may now name a different node",
                    text(&r["report_id"]),
                    text(&d["report_id"])
                ),
            );
            None
        }
        Err(e) => {
            say(
                out,
                format!(
                    "  values not shown: {} is unreadable ({e})",
                    data_file.display()
                ),
            );
            None
        }
    };
    let data_name = data_file.display().to_string();
    for (i, item) in items.iter().enumerate() {
        let key = text(&item["stage_key"]);
        let path: Vec<String> = item["path"]
            .as_array()
            .map(|p| p.iter().map(text).collect())
            .unwrap_or_default();
        let at = if path.is_empty() {
            "(whole stage)".to_owned()
        } else {
            path.join(" > ")
        };
        let stage = data.as_ref().and_then(|d| stage_in(d, &key));
        let outcome = stage
            .map(|s| format!(" ({})", text(&s["outcome"])))
            .unwrap_or_default();
        // An item with no stage path names only where it was taken from. On a page of
        // recorded runs that is a moment, spelled as the page's links spell it.
        let line = if key.is_empty() && page.is_some() && !path.is_empty() {
            format!(
                "  {}. in {}, at {}",
                i + 1,
                text(&item["stage_name"]),
                path.join("/")
            )
        } else if key.is_empty() {
            format!("  {}. in {}", i + 1, text(&item["stage_name"]))
        } else {
            format!("  {}. {}{outcome}: {at}", i + 1, text(&item["stage_name"]))
        };
        say(out, line);
        if item["kind"] == "text" || item["kind"] == "moment" {
            let what = match item["kind"].as_str() {
                Some("moment") => "the whole moment, as the page tells it",
                _ => "selected text",
            };
            say(
                out,
                format!(
                    "     {what}: {}",
                    capped(&text(&item["text"]), "report-items.json")
                ),
            );
            continue;
        }
        let Some(d) = data.as_ref() else { continue };
        if path.is_empty() {
            let note = stage.map(|s| text(&s["note"])).unwrap_or_default();
            if !note.is_empty() {
                say(out, format!("     note: {}", capped(&note, &data_name)));
            }
        }
        match value_at(d, &key, &path) {
            Some(v) => say(
                out,
                format!("     value: {}", capped(&v.to_string(), &data_name)),
            ),
            None => say(out, "     value: this path does not resolve in the report"),
        }
    }
    if page.is_some() {
        say(out, format!("  page: {report}"));
        return;
    }
    // The page names the file only, so it can be shared; the JSON beside it, on this
    // machine, keeps the path (`compile_report::source_file_name`).
    let full = match &data {
        Some(d) => d["source_path"].as_str().map(str::to_owned),
        None => read_json(&data_file)
            .ok()
            .and_then(|d| d["source_path"].as_str().map(str::to_owned)),
    };
    say(
        out,
        format!(
            "  model source: {}   report: {report}   data: {data_name}",
            full.unwrap_or_else(|| text(&r["source"]))
        ),
    );
}

// ===========================================================================
// THE LIVE CONTEXT
// ===========================================================================

/// The last action in the trail whose kind is one of `kinds`, with its time parsed.
fn last_action<'a>(actions: &'a [Value], kinds: &[&str]) -> Option<(&'a Value, Option<u128>)> {
    actions
        .iter()
        .rev()
        .find(|a| a["kind"].as_str().is_some_and(|k| kinds.contains(&k)))
        .map(|a| (a, a["at"].as_str().and_then(parse_utc_millis)))
}

/// Report what HRW holds now: freshness, whether HRW runs, and the point and follow.
fn report_context(out: &mut Vec<String>, bridge: &Path, now_ms: u128, hrw_running: Option<bool>) {
    let session_path = bridge.join("diagnostics").join("session.json");
    let focus_path = bridge.join("focus.json");

    let Some(session_mtime) = mtime_ms(&session_path) else {
        say(
            out,
            "HRW has not run in this clone (no session.json), so there is no assembled context.",
        );
        return;
    };
    let session = match read_json(&session_path) {
        Ok(s) => s,
        Err(e) => {
            say(out, format!("session.json is unreadable: {e}"));
            return;
        }
    };
    let app = &session["app"];
    let ctx = &app["context"];
    let actions: &[Value] = session["actions"].as_array().map_or(&[], Vec::as_slice);

    // **BOTH freshnesses, because they are different and the first version conflated
    // them.** It took the age from focus.json (written on capture) and the CONTENT from
    // session.json — and session.json is written only when HRW records an *action*, so
    // after a launch with no clicking it still describes the app at startup. The line
    // read "captured 8m ago" over state that was minutes stale. Found 2026-08-30 while
    // diagnosing why the 🎯 button did nothing: session.json's mtime never moved.
    // (Since 2026-12-24 a change on screen writes it too, `diagnostics::flush_session`,
    // so an old age now means the window has not changed, or has not drawn.)
    say(
        out,
        format!(
            "state as of {} - session.json is rewritten when HRW records an action or what its window shows changes (a plot's zoom does not count)",
            format_age(seconds_between(session_mtime, now_ms))
        ),
    );

    report_process(out, now_ms, hrw_running);

    // **No "mode:" since 2026-12-04**: HRW has one layout, so there is no mode to name.
    let mut place: Vec<String> = Vec::new();
    for (label, key) in [("model", "model"), ("stage", "stage_tab")] {
        if present(&app[key]) {
            place.push(format!("{label}: {}", text(&app[key])));
        }
    }
    // The Source tab is no stage, so the stage above is the one looked at before it.
    if present(&app["source_view"]) {
        place.push(format!(
            "on screen: the Source tab, {}, not that stage",
            text(&app["source_view"])
        ));
    }
    say(
        out,
        if place.is_empty() {
            format!("context #{}", text(&ctx["seq"]))
        } else {
            format!("context #{} - {}", text(&ctx["seq"]), place.join(" - "))
        },
    );

    // **A capture older than the session is not this session's.** `seq` restarts at 0
    // on launch, so a leftover focus.json from a previous run would otherwise read as a
    // recent capture. The session's own start is the first thing in the action trail.
    let started = actions
        .iter()
        .find(|a| a["kind"] == "session")
        .and_then(|a| a["at"].as_str())
        .and_then(parse_utc_millis);

    report_walk_and_plots(out, app);
    report_point_age(out, ctx, actions, now_ms);
    report_focus_file(out, &focus_path, actions, started, now_ms);
    report_point_and_follow(out, ctx);
}

/// **The walk-through on screen and the curves plotted** (2026-12-18), so a question about
/// "this stop" or "this variable" arrives with them. Doug asks about a walk in the chat,
/// and the plot's names were the one thing on screen he could not point at.
///
/// Both are as of the last recorded action, like everything in `session.json`: stepping a
/// stop and showing or hiding a curve are actions, but zooming the plot is not, so the
/// time window can be older than the screen.
fn report_walk_and_plots(out: &mut Vec<String>, app: &Value) {
    let walk = &app["walk"];
    if present(walk) {
        let at = match (walk["stop"].as_u64(), walk["stops"].as_u64()) {
            (Some(stop), Some(stops)) => format!("stop {stop} of {stops}"),
            (None, Some(stops)) if walk["state"] == "ready" => {
                format!("at its question, before stop 1 of {stops}")
            }
            _ => format!("not ready ({})", text(&walk["state"])),
        };
        let place = if present(&walk["place"]) {
            format!(": {}", text(&walk["place"]))
        } else {
            String::new()
        };
        say(
            out,
            format!(
                "walk open: \"{}\" - {at}{place} - {}",
                text(&walk["title"]),
                text(&walk["file"])
            ),
        );
        let draft = &walk["draft"];
        if present(&draft["file"]) {
            say(
                out,
                format!(
                    "that walk is shown from its DRAFT, not published: {}",
                    text(&draft["file"])
                ),
            );
        }
        if present(&draft["problem"]) {
            say(
                out,
                format!(
                    "the walk's last edit is NOT on screen: {}",
                    text(&draft["problem"])
                ),
            );
        }
    }
    let sim = &app["simulation"];
    let shown: Vec<String> = sim["shown"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    if app["stage_tab"] == "Simulation" && !shown.is_empty() {
        const MOST: usize = 12;
        let mut names = shown
            .iter()
            .take(MOST)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if shown.len() > MOST {
            names.push_str(&format!(" and {} more", shown.len() - MOST));
        }
        let window = match (sim["window"][0].as_f64(), sim["window"][1].as_f64()) {
            (Some(from), Some(to)) => format!(", t = {from:.6} to {to:.6}"),
            _ => String::new(),
        };
        say(out, format!("plots show: {names}{window}"));
    }
}

/// Whether HRW is running — a snapshot, said in the past tense.
///
/// **No file age can tell you this, and Claude kept inferring it from one.** A bridge
/// file outlives the process that wrote it, so a focus.json written 54s ago is equally
/// consistent with an app that exited 53s ago. On 2026-11-05 Claude asserted "HRW is
/// open" twice from exactly that.
///
/// **And it is a snapshot, which is why it does not say "is" (2026-11-07).** The probe
/// runs once, when Doug presses Enter, and a turn can last minutes. On 2026-11-07
/// Claude reported the line as a present fact three minutes later and POSTPONED A
/// COMMIT on it, after Doug had closed the app. So the line carries the time it was
/// taken and says plainly that it is not a reason to skip the gate: **the gate is what
/// decides whether the gate can run.** The time is UTC since the Rust rewrite, which
/// takes no time-zone dependency; it says so.
fn report_process(out: &mut Vec<String>, now_ms: u128, hrw_running: Option<bool>) {
    // `format_utc_millis` gives `YYYY-MM-DD HH:MM:SS.mmm UTC`; keep `HH:MM:SS`.
    let stamp = format_utc_millis(now_ms);
    let probed_at = stamp.get(11..19).unwrap_or(&stamp);
    match hrw_running {
        Some(true) => say(
            out,
            format!(
                "HRW WAS RUNNING at {probed_at} UTC, when this message was sent - a snapshot, not a fact about later: never report it as current, and never skip or postpone the gate on it (run the gate; it checks for itself)"
            ),
        ),
        Some(false) => say(
            out,
            format!(
                "HRW was NOT running at {probed_at} UTC, when this message was sent - every age below is a file's, not a live session's"
            ),
        ),
        None => say(
            out,
            "whether HRW is running is UNKNOWN - this OS has no process probe; every age below is a file's, not a live session's",
        ),
    }
}

/// The point's age, from the action trail — and agreeing with the snapshot.
///
/// **One source per claim.** The age comes from the action trail, the SAME file as the
/// context, because the version before 2026-11-06 took the age from focus.json's mtime
/// and the content from session.json, so the two lines were never about the same
/// event — and that mtime had once been moved 28 minutes earlier by `cargo test`
/// writing the live bridge.
///
/// **The line agrees with the snapshot, not merely with the last gesture**
/// (2026-11-07). The previous version reported the age of the latest point-kind action
/// whether or not that point still existed — so after the Question Bar's ×, which then
/// recorded nothing, it went on saying "pointed at 26m ago" over a point Doug had
/// cleared. `pointing_at` is the current state; the trail only supplies its age.
///
/// **No claim about "this" on these lines** (2026-11-07). What "this" means is Doug's,
/// and Claude asks when it is unclear. The lines state the fact only.
fn report_point_age(out: &mut Vec<String>, ctx: &Value, actions: &[Value], now_ms: u128) {
    let last_point = last_action(actions, POINT_KINDS);
    let dropped = last_point.is_some_and(|(a, _)| a["kind"] == "point-dropped");
    let point_time = last_point.and_then(|(_, t)| t);

    if ctx["pointing_at"].is_null() {
        match point_time {
            Some(t) if dropped => say(
                out,
                format!(
                    "the point was CLEARED {} - nothing is pointed at",
                    format_age(seconds_between(t, now_ms))
                ),
            ),
            _ => say(out, "nothing is pointed at"),
        }
        return;
    }
    match (last_point, point_time) {
        (Some((a, _)), Some(t)) if !dropped => say(
            out,
            format!(
                "pointed at {} via {} - from the action trail, the same file as the context below",
                format_age(seconds_between(t, now_ms)),
                text(&a["kind"])
            ),
        ),
        // **The trail is capped at 200 actions, so say that rather than claim an age.**
        // A long session can push the gesture out; the point itself is real (it is in
        // the snapshot), only its age is unknown.
        _ => say(
            out,
            "a point is set but its gesture is not in the trail (capped at 200 actions) - its age is unknown",
        ),
    }
}

/// Cross-check `focus.json`'s mtime against the emission that should have written it.
///
/// **focus.json is the DETAIL file, and its mtime is a CROSS-CHECK against the
/// EMISSION that wrote it** (2026-11-07). Every write of focus.json records a
/// `context-emitted` action in the same frame, at the one choke point
/// (`bridge::write`). So the two must agree to within that frame; a disagreement means
/// something OTHER than HRW's emitter touched the file, and reading it would describe
/// that writer.
///
/// The check before that compared against the last POINT gesture — and focus.json is
/// also rewritten by a follow, by either ×, and by a recompile that keeps the point.
/// So it warned "do NOT read it as Doug's context" after every edit-and-recompile,
/// about a file that was correct: an instruction to distrust the right file.
fn report_focus_file(
    out: &mut Vec<String>,
    focus_path: &Path,
    actions: &[Value],
    started: Option<u128>,
    now_ms: u128,
) {
    let Some(focus_time) = mtime_ms(focus_path) else {
        say(
            out,
            "no focus.json - nothing has ever been captured in this clone",
        );
        return;
    };
    let focus_age = format_age(seconds_between(focus_time, now_ms));
    let last_emit = last_action(actions, EMIT_KINDS);

    match last_emit {
        Some((emit, Some(_))) if text(&emit["detail"]).contains("NOT WRITTEN") => say(
            out,
            format!(
                "WARNING HRW's last emission FAILED ({}) - focus.json holds an OLDER context than the one below",
                text(&emit["detail"])
            ),
        ),
        Some((_, Some(emit_time))) => {
            // Same frame, so seconds of slack is generous.
            let skew = seconds_between(emit_time, focus_time).unsigned_abs();
            if skew > 5 {
                say(
                    out,
                    format!(
                        "WARNING focus.json ({focus_age}) was NOT written by HRW's last emission - something else touched it; do NOT read it as Doug's context"
                    ),
                );
            } else {
                say(
                    out,
                    format!(
                        "focus.json is HRW's latest emission ({focus_age}) - safe to open for node detail"
                    ),
                );
            }
        }
        _ if started.is_some_and(|s| focus_time < s) => say(
            out,
            format!(
                "focus.json ({focus_age}) PREDATES this HRW session - leftover from a previous run, not context"
            ),
        ),
        // No emission in the trail: either an HRW build from before 2026-11-07, which
        // did not record them, or a trail that scrolled. Say which cannot be told,
        // rather than guess — and do not warn, since there is nothing to compare.
        _ => say(
            out,
            format!(
                "focus.json written {focus_age} - cannot cross-check: no context-emitted in the trail (an HRW build from before 2026-11-07 does not record them; rebuild)"
            ),
        ),
    }
}

/// The point and the follow, each said even when absent.
fn report_point_and_follow(out: &mut Vec<String>, ctx: &Value) {
    let p = &ctx["pointing_at"];
    if present(p) {
        // **A null field is SAID, not left blank.** A lab passage has no stage, and the
        // first version interpolated the null straight in — "(tour passage in
        // connect-expansion, , Explain)". Two commas with nothing between them read as a
        // value that failed to render, not as a deliberate absence.
        let stage = if p["stage"].is_null() {
            "no stage - prose, not a phase".to_owned()
        } else {
            text(&p["stage"])
        };
        // **The verb is the user's message unless a gesture DECLARED one** — Doug's
        // ruling, 2026-11-07: "Unless I select something like a context menu item which
        // explicitly declares a verb, no verbs should be associated with my context
        // nouns." Every point once arrived tagged `Explain`, a verb nobody chose. Now
        // `request` is null unless the 🐞 debugger menu item declared it; an `Explain`
        // comes from an HRW build from before the fix and is named as presumed.
        let verb = match p["request"].as_str() {
            None => "no verb declared - the verb is the message".to_owned(),
            Some("Explain" | "explain") => {
                "no verb declared - \"Explain\" was PRESUMED by a pre-2026-11-07 HRW build; rebuild"
                    .to_owned()
            }
            Some(other) => format!("verb declared: {other}"),
        };
        say(
            out,
            format!(
                "pointing at: {}   ({}, {stage}, {verb})",
                text(&p["target"]),
                text(&p["kind"])
            ),
        );
    } else {
        say(out, "pointing at: nothing");
    }

    // (A "following:" line was printed here until 2026-12-03, when finding a
    // variable stopped being context: `session.json` no longer carries it.)

    // A refusal to emit is context too: it means the bar is showing a point Claude does
    // not have, which is the one disagreement the Question Bar exists to make impossible.
    if present(&ctx["last_emission_error"]) {
        say(
            out,
            format!("NOT EMITTED - {}", text(&ctx["last_emission_error"])),
        );
    }
}

// ===========================================================================
// THE DEBUGGER STOP
// ===========================================================================

/// Frames printed, innermost first. The rest are counted, and the file has them.
const STOP_FRAMES: usize = 8;
/// Locals printed. The rest are counted, and the file has them.
const STOP_VARIABLES: usize = 20;
/// Characters of one rendered value. A `&str` local can hold a whole model's source.
const STOP_VALUE_CHARS: usize = 300;
/// Expanded elements printed beside one aggregate.
const STOP_CHILDREN: usize = 8;

/// **Where Doug is stopped in the debugger, on every prompt** (Doug, 2026-12-24:
/// *"Any reduction of friction in this area will be beneficial."*)
///
/// Claude cannot see a debug session; the bridge extension publishes each stop to
/// `debug-state.json` (`vscode-extension/src/debug_state.ts`). Until this, Claude read
/// that 45 KB file with a command on every step, most of it the byte-by-byte
/// expansion of a `&str`. Now a stop arrives with the message: the location, the
/// innermost frames, and the locals, each value cut short and said to be.
///
/// The file's own rules carry over (`docs/running-things.md`, *Reading a debugger
/// stop*): the age and `seq` come first; `variables: null` is NOT FETCHED, never
/// "no locals"; a capped list says so. **The file stays the detail**: this prints a
/// summary and names it.
///
/// Says nothing when the file does not exist (no debug session has ever run in this
/// clone), one line when the program is running, and a block when it is stopped.
/// The extension rewrites the file on `continued` and when a session ends, so a
/// `stopped: true` left behind means VS Code itself stopped without writing; the line
/// says so when HRW's window was not running.
fn report_debug_stop(
    out: &mut Vec<String>,
    bridge: &Path,
    root: &Path,
    now_ms: u128,
    hrw_running: Option<bool>,
) {
    let path = bridge.join("debug-state.json");
    if !path.exists() {
        return;
    }
    let state = match read_json(&path) {
        Ok(s) => s,
        Err(e) => {
            say(
                out,
                format!("debugger: debug-state.json is unreadable: {e}"),
            );
            return;
        }
    };
    let age = state["writtenAtMs"]
        .as_u64()
        .map(|ms| format_age(seconds_between(u128::from(ms), now_ms)))
        .unwrap_or_else(|| "at an unknown time (no writtenAtMs)".to_owned());
    let seq = text(&state["seq"]);

    if state["stopped"] != Value::Bool(true) {
        say(
            out,
            format!("debugger: not stopped (#{seq}, written {age})"),
        );
        return;
    }

    // The location line, with the reason, and the exception text when there is one:
    // `reason` alone cannot tell a routine first-chance exception from a crash.
    let loc = &state["location"];
    let place = if loc.is_null() {
        "no frame reported".to_owned()
    } else {
        format!(
            "{}:{} in {}",
            shown_path(&text(&loc["path"]), root),
            text(&loc["line"]),
            text(&loc["frame"])
        )
    };
    say(
        out,
        format!(
            "debugger STOPPED (#{seq}, written {age}, reason: {}) at {place}",
            text(&state["reason"])
        ),
    );
    for key in ["description", "text"] {
        if present(&state[key]) {
            say(out, format!("  {key}: {}", cut(&text(&state[key]))));
        }
    }
    if hrw_running == Some(false) {
        say(
            out,
            "  HRW's window was NOT running when this message was sent: this stop is left over, or the program being debugged is not HRW",
        );
    }

    // The stack, innermost first. `frameCount` is the truth; `frames` may be capped.
    let frames: &[Value] = state["frames"].as_array().map_or(&[], Vec::as_slice);
    let total = state["frameCount"].as_u64().unwrap_or(frames.len() as u64);
    say(
        out,
        format!(
            "  stack, innermost first ({} of {total}{}):",
            frames.len().min(STOP_FRAMES),
            if state["framesTruncated"] == Value::Bool(true) {
                ", the file's list itself capped"
            } else {
                ""
            }
        ),
    );
    for (i, f) in frames.iter().take(STOP_FRAMES).enumerate() {
        say(
            out,
            format!(
                "    #{i} {} ({}:{})",
                cut(&text(&f["name"])),
                shown_path(&text(&f["path"]), root),
                text(&f["line"])
            ),
        );
    }

    // The locals. Null is not fetched, which is not the same as none.
    let scope = text(&state["variablesScope"]);
    let Some(vars) = state["variables"].as_array() else {
        say(
            out,
            format!("  locals NOT FETCHED: {}", text(&state["variablesError"])),
        );
        return;
    };
    if vars.is_empty() {
        say(out, format!("  locals ({scope}): none in scope"));
        return;
    }
    let unavailable = state["variablesUnavailable"].as_u64().unwrap_or(0);
    say(
        out,
        format!(
            "  locals ({scope}, {} of {}{}{}):",
            vars.len().min(STOP_VARIABLES),
            text(&state["variableCount"]),
            if unavailable > 0 {
                format!(", {unavailable} not live at this line")
            } else {
                String::new()
            },
            if state["variablesTruncated"] == Value::Bool(true) {
                ", the file's list itself capped"
            } else {
                ""
            }
        ),
    );
    for v in vars.iter().take(STOP_VARIABLES) {
        say(out, format!("    {}", variable_line(v)));
    }
    say(
        out,
        format!(
            "  (values cut at {STOP_VALUE_CHARS} characters; the whole stop is in hrw/.hrw-bridge/debug-state.json)"
        ),
    );
}

/// One local: `name: type = value`, its expanded elements beside it.
///
/// **A string's bytes are not shown.** The adapter expands a `&str` into its bytes
/// (`[0] = 47`, `[1] = 47`, …), which repeat the value already printed as text.
/// Elements are skipped only when every one is an indexed `unsigned char` or `u8`,
/// which is that shape and no other.
fn variable_line(v: &Value) -> String {
    let name = text(&v["name"]);
    let ty = text(&v["type"]);
    let head = if ty.is_empty() {
        name
    } else {
        format!("{name}: {ty}")
    };
    if v["available"] == Value::Bool(false) {
        return format!("{head} = (not live at this line: {})", text(&v["value"]));
    }
    let mut line = format!("{head} = {}", cut(&text(&v["value"])));
    let children: &[Value] = v["children"].as_array().map_or(&[], Vec::as_slice);
    // `[raw]` is the adapter's view of the `&str` itself, beside its bytes.
    let bytes = children.iter().all(|c| {
        let name = text(&c["name"]);
        (name.starts_with('[') && matches!(text(&c["type"]).as_str(), "unsigned char" | "u8"))
            || name == "[raw]"
    });
    if !children.is_empty() && !bytes {
        let shown: Vec<String> = children
            .iter()
            .take(STOP_CHILDREN)
            .map(|c| format!("{}={}", text(&c["name"]), cut_to(&text(&c["value"]), 60)))
            .collect();
        let more = children.len().saturating_sub(STOP_CHILDREN);
        let truncated = more > 0 || v["childrenTruncated"] == Value::Bool(true);
        line.push_str(&format!(
            "   {{ {}{} }}",
            shown.join(", "),
            if truncated { ", …" } else { "" }
        ));
    }
    line
}

/// A value on one line, cut at [`STOP_VALUE_CHARS`] with the full length said.
fn cut(s: &str) -> String {
    cut_to(s, STOP_VALUE_CHARS)
}

/// A value on one line, cut at `max` characters with the full length said.
/// Newlines are written `\n`, so a multi-line value cannot break the tagged lines.
/// The length said is the value's own, as the debugger rendered it, not the escaped
/// line's (which the escapes would inflate).
fn cut_to(s: &str, max: usize) -> String {
    let count = s.chars().count();
    let one_line = s.replace('\r', "").replace('\n', "\\n");
    if one_line.chars().count() <= max {
        return one_line;
    }
    let head: String = one_line.chars().take(max).collect();
    format!("{head}… ({count} characters in all)")
}

/// A path relative to the project root when it is inside it, so a frame reads
/// `crates/rumoca-phase-parse/src/lib.rs` rather than the machine's home folder.
fn shown_path(path: &str, root: &Path) -> String {
    Path::new(path)
        .strip_prefix(root)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_owned())
}

// ===========================================================================
// WHAT DOUG HAS SET UP IN VS CODE
// ===========================================================================

/// Breakpoints printed. The rest are counted, and the file has them.
const BREAKPOINTS_SHOWN: usize = 12;

/// The age of a bridge file's `writtenAtMs`, or a phrase saying it has none.
fn written_age(state: &Value, now_ms: u128) -> String {
    state["writtenAtMs"]
        .as_u64()
        .map(|ms| format_age(seconds_between(u128::from(ms), now_ms)))
        .unwrap_or_else(|| "at an unknown time".to_owned())
}

/// **Doug's breakpoints, as VS Code holds them** (Doug, 2026-12-24). The bridge
/// extension writes `breakpoints.json` at start and on every change
/// (`vscode-extension/src/editor_state.ts`). That day Claude said a breakpoint was
/// armed, then guessed why it was not; Doug had cleared it himself.
///
/// **Always one line at least**: "none" when VS Code holds none, and UNKNOWN when the
/// file is missing, since then nothing was published (an extension not yet rebuilt and
/// reloaded) and the breakpoints may be anything. Each says whether it is enabled
/// and whether HRW armed it. A line breakpoint is where VS Code put it; whether the
/// debugger bound it there is not something VS Code tells extensions.
fn report_breakpoints(out: &mut Vec<String>, bridge: &Path, root: &Path, now_ms: u128) {
    let path = bridge.join("breakpoints.json");
    if !path.exists() {
        say(
            out,
            "breakpoints: UNKNOWN - the bridge extension has not published breakpoints.json (it needs npm run build and Developer: Reload Window)",
        );
        return;
    }
    let state = match read_json(&path) {
        Ok(s) => s,
        Err(e) => {
            say(
                out,
                format!("breakpoints: breakpoints.json is unreadable: {e}"),
            );
            return;
        }
    };
    let age = written_age(&state, now_ms);
    let list: &[Value] = state["breakpoints"].as_array().map_or(&[], Vec::as_slice);
    if list.is_empty() {
        say(out, format!("breakpoints: none (VS Code, written {age})"));
        return;
    }
    let shown: Vec<String> = list
        .iter()
        .take(BREAKPOINTS_SHOWN)
        .map(|bp| {
            let place = if bp["kind"] == "function" {
                format!("function {}", text(&bp["name"]))
            } else {
                format!(
                    "{}:{}",
                    shown_path(&text(&bp["path"]), root),
                    text(&bp["line"])
                )
            };
            let mut notes = vec![
                if bp["enabled"] == Value::Bool(false) {
                    "DISABLED"
                } else {
                    "enabled"
                }
                .to_owned(),
            ];
            if bp["armedByHrw"] == Value::Bool(true) {
                notes.push("armed by HRW".to_owned());
            }
            if present(&bp["condition"]) {
                notes.push(format!("if {}", text(&bp["condition"])));
            }
            format!("{place} ({})", notes.join(", "))
        })
        .collect();
    let more = list.len().saturating_sub(BREAKPOINTS_SHOWN);
    say(
        out,
        format!(
            "breakpoints ({} in VS Code, written {age}): {}{}",
            list.len(),
            shown.join("; "),
            if more > 0 {
                format!("; and {more} more in breakpoints.json")
            } else {
                String::new()
            }
        ),
    );
}

/// **Where the report tab is** (Doug, 2026-12-24): the page, whether it is on screen,
/// its stage and sub-view, and the walk's stop. The page tells the extension
/// (`hrwReportPosition` in `compile_report.rs`), which writes `report-view.json`.
///
/// Nothing when no report tab has ever written it; one line when the tab was closed,
/// so a closed tab never reads as the one on screen.
fn report_report_view(out: &mut Vec<String>, bridge: &Path, now_ms: u128) {
    let path = bridge.join("report-view.json");
    if !path.exists() {
        return;
    }
    let state = match read_json(&path) {
        Ok(s) => s,
        Err(e) => {
            say(
                out,
                format!("report tab: report-view.json is unreadable: {e}"),
            );
            return;
        }
    };
    let age = written_age(&state, now_ms);
    let page = Path::new(&text(&state["page"])).file_name().map_or_else(
        || text(&state["page"]),
        |n| n.to_string_lossy().into_owned(),
    );
    if state["closed"] == Value::Bool(true) {
        say(out, format!("report tab: closed ({page}, {age})"));
        return;
    }
    let screen = match (state["visible"].as_bool(), state["active"].as_bool()) {
        (Some(true), Some(true)) => "on screen, focused",
        (Some(true), _) => "on screen",
        _ => "hidden behind another tab",
    };
    let p = &state["position"];
    let mut place = Vec::new();
    if present(&p["stageName"]) {
        place.push(format!("stage: {}", text(&p["stageName"])));
    }
    if present(&p["view"]) {
        place.push(format!("view: {}", text(&p["view"])));
    }
    // A page of recorded runs has no stages: only a moment, "scenario/moment".
    if present(&p["where"]) && !present(&p["walk"]) {
        place.push(format!("at {}", text(&p["where"])));
    }
    if present(&p["walk"]) {
        let at = match (p["stop"].as_u64(), p["stops"].as_u64()) {
            (Some(stop), Some(stops)) => format!("stop {stop} of {stops}: {}", text(&p["where"])),
            (None, Some(stops)) => format!("at its question, before stop 1 of {stops}"),
            _ => "position unknown".to_owned(),
        };
        place.push(format!("walk \"{}\" - {at}", text(&p["walk"])));
    }
    say(
        out,
        format!(
            "report tab ({page}, {screen}, written {age}): {}",
            if place.is_empty() {
                "no position reported yet".to_owned()
            } else {
                place.join(" - ")
            }
        ),
    );
}

// ===========================================================================
// THE PROCESS PROBE
// ===========================================================================

/// The name of HRW's window, as a process: the GPUI window (`hrw/gpui`).
#[cfg(any(target_os = "linux", windows))]
const WINDOW_PROCESSES: [&str; 1] = ["hrw-gpui"];

/// Whether a process named exactly `hrw-gpui` (HRW's window) is running, or `None`
/// where there is no probe for this OS. `hrw` itself is not looked for: since the egui
/// window was deleted on 2026-12-11 it only writes pages (`--report`) and
/// exits, so it running does not mean HRW's window is open.
///
/// Exact names on both, so neither this hook (`hrw-context`) nor a test binary
/// (`hrw-<hash>`) counts. On Linux `/proc/<pid>/comm` is the executable's name
/// (truncated at 15 bytes, which `hrw-gpui` is inside). On Windows `tasklist` is the
/// equivalent of `Get-Process -Name hrw-gpui`.
pub fn hrw_is_running() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let entries = std::fs::read_dir("/proc").ok()?;
        Some(entries.flatten().any(|e| {
            std::fs::read_to_string(e.path().join("comm"))
                .is_ok_and(|c| WINDOW_PROCESSES.contains(&c.trim_end()))
        }))
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("tasklist")
            .args(["/NH", "/FO", "CSV"])
            .output()
            .ok()?;
        let running = String::from_utf8_lossy(&out.stdout);
        Some(
            WINDOW_PROCESSES
                .iter()
                .any(|name| running.contains(&format!("\"{name}.exe\""))),
        )
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// One fixture project, removed even if an assertion panics.
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            drop(std::fs::remove_dir_all(&self.0));
        }
    }
    impl Fixture {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "hrw-hook-{}-{name}-{}",
                std::process::id(),
                millis(SystemTime::now())
            ));
            std::fs::create_dir_all(root.join("hrw/.hrw-bridge/diagnostics"))
                .expect("fixture dirs");
            Fixture(root)
        }
        fn bridge(&self) -> PathBuf {
            self.0.join("hrw").join(".hrw-bridge")
        }
        fn run(&self, prompt: Option<&str>, now: SystemTime) -> String {
            report(&Inputs {
                root: self.0.clone(),
                prompt: prompt.map(str::to_owned),
                now,
                hrw_running: Some(false),
            })
            .join("\n")
        }
    }

    #[test]
    fn ages_read_as_the_script_printed_them() {
        assert_eq!(format_age(42), "42s ago");
        assert_eq!(format_age(150), "2m ago", "2.5 rounds to even");
        assert_eq!(format_age(210), "4m ago", "3.5 rounds to even");
        assert_eq!(format_age(7200), "2h ago");
    }

    /// The editor's notes are stripped and nothing else is: an unclosed tag, a tag
    /// with no name, and ordinary angle brackets all survive.
    #[test]
    fn ide_notes_are_stripped_and_nothing_else_is() {
        assert_eq!(
            strip_ide_notes("<ide_opened_file>x</ide_opened_file>?"),
            "?"
        );
        assert_eq!(
            strip_ide_notes(
                "<ide_selection>a</ide_selection> <ide_opened_file>b</ide_opened_file>?"
            ),
            " ?"
        );
        assert_eq!(
            strip_ide_notes("a < b and <ide_x> unclosed"),
            "a < b and <ide_x> unclosed"
        );
        assert_eq!(
            strip_ide_notes("<ide_>no name</ide_>"),
            "<ide_>no name</ide_>"
        );
    }

    /// **The hook says something on an empty clone** — the must-fire floor: silence
    /// is what a hook that did not run looks like.
    #[test]
    fn an_empty_clone_still_gets_a_tagged_line() {
        let f = Fixture::new("empty");
        let out = f.run(None, SystemTime::now());
        assert!(out.starts_with(TAG), "{out}");
        assert!(out.contains("HRW has not run in this clone"), "{out}");
    }

    /// **With the Source tab in front, the hook says so**: the stage it also names is the
    /// one looked at before, and a question's "this" is not on it.
    #[test]
    fn the_source_tab_is_told_from_the_stage_behind_it() {
        let place = |name: &str, app: Value| {
            let f = Fixture::new(name);
            let session = serde_json::json!({ "app": app, "actions": [] });
            let file = f.bridge().join("diagnostics").join("session.json");
            std::fs::write(file, session.to_string()).expect("write fixture session.json");
            f.run(None, SystemTime::now())
        };
        let with = place(
            "source-tab",
            serde_json::json!({ "stage_tab": "Dae", "source_view": "Modelica" }),
        );
        assert!(
            with.contains("stage: Dae - on screen: the Source tab, Modelica, not that stage"),
            "{with}"
        );
        let without = place("stage-tab", serde_json::json!({ "stage_tab": "Dae" }));
        assert!(without.contains("stage: Dae"), "{without}");
        assert!(!without.contains("Source tab"), "{without}");
    }

    /// **The hook reports a cleared point as cleared, and never cries wolf over a
    /// correct `focus.json`** — against real-shaped states.
    ///
    /// # Why behaviour is tested, not lines
    ///
    /// The `[hrw-context]` hook is the reporter between HRW and every answer Claude
    /// gives. **It had three defects in two days** as a PowerShell script, and every one
    /// was a *behaviour* — which line it printed for which state:
    ///
    /// - 2026-11-06: it timed the capture by a different file's clock;
    /// - 2026-11-06, in the fix for that: it filtered on an action kind that is never
    ///   recorded (`doc_citations::the_hook_matches_real_action_kinds` covers that one);
    /// - 2026-11-07: its cross-check compared `focus.json` against the last POINT
    ///   gesture, so a follow or a recompile — both of which rewrite `focus.json` — drew
    ///   *"do NOT read it as Doug's context"* about a file that was correct. And after
    ///   the Question Bar's ×, it went on reporting the cleared point.
    ///
    /// This test ran the script through `powershell` and was `#[cfg(windows)]` until
    /// the 2026-11-26 Rust rewrite; it now calls [`report`] and runs on every OS.
    ///
    /// # The states, and what each must and must not print
    ///
    /// Each fixture is a `session.json` trail plus a `focus.json` with a set mtime,
    /// built with the trail's own timestamp formatter. **Three assert that a correct
    /// file draws no warning** — the false positive is the failure Doug hit, and a guard
    /// that only checked warnings fire would pass on a hook that warns always. **Two
    /// assert that a warning does fire**, so the hook cannot satisfy the first three by
    /// never warning.
    #[test]
    fn the_hook_reports_cleared_points_and_never_cries_wolf_on_a_correct_file() {
        let now = SystemTime::now();
        let now_ms = millis(now);
        let at = |secs_ago: u64| format_utc_millis(now_ms - u128::from(secs_ago) * 1000);
        let action = |secs_ago: u64, kind: &str, detail: &str| serde_json::json!({ "at": at(secs_ago), "kind": kind, "detail": detail });
        let a_point = serde_json::json!({
            "seq": 1, "target": "components.src.V", "kind": "a stage node",
            "stage": "Flatten", "request": null,
        });

        let run = |name: &str, actions: Vec<Value>, pointing_at: Value, focus_secs_ago: u64| {
            let f = Fixture::new(name);
            let session = serde_json::json!({
                "app": {
                    "ui_mode": "Lab",
                    "stage_tab": "Flatten",
                    "context": { "seq": 1, "pointing_at": pointing_at, "following": null },
                },
                "actions": actions,
            });
            std::fs::write(
                f.bridge().join("diagnostics").join("session.json"),
                session.to_string(),
            )
            .expect("write fixture session.json");
            let focus = f.bridge().join("focus.json");
            std::fs::write(&focus, "{}").expect("write fixture focus.json");
            std::fs::File::options()
                .write(true)
                .open(&focus)
                .and_then(|file| file.set_modified(now - Duration::from_secs(focus_secs_ago)))
                .expect("set fixture focus.json mtime");
            f.run(None, now)
        };

        // 1. The Question Bar's × cleared the point. Must say CLEARED, and must not
        //    report the age of the point that is gone.
        let out = run(
            "cleared",
            vec![
                action(600, "session", "HRW started"),
                action(500, "point-at-selection", "Answer"),
                action(500, "context-emitted", "focus.json seq 1"),
                action(100, "point-dropped", "components.src.V (cleared)"),
                action(100, "context-emitted", "focus.json seq 2"),
            ],
            Value::Null,
            100,
        );
        assert!(
            out.contains("the point was CLEARED"),
            "a cleared point is reported as cleared:\n{out}"
        );
        // The live-point line names its gesture ("pointed at 8m ago via …"). Checking
        // for that, not for "pointed at", which the CLEARED line correctly contains too
        // ("nothing is pointed at") — this assertion's first draft failed on exactly that.
        assert!(
            !out.contains("via point-at-selection"),
            "and not as a live point with an age:\n{out}",
        );
        assert!(
            !out.contains("WARNING"),
            "the file is correct, so no warning:\n{out}"
        );

        // 1b. The snapshot says no point, but the trail holds no drop — what an HRW build
        //     from before 2026-11-07 left after its ×, which recorded nothing. The point
        //     line must follow the SNAPSHOT.
        let out = run(
            "no-point-no-drop",
            vec![
                action(600, "session", "HRW started"),
                action(500, "point-at-selection", "Answer"),
                action(500, "context-emitted", "focus.json seq 1"),
            ],
            Value::Null,
            500,
        );
        assert!(
            out.contains("nothing is pointed at"),
            "no point in the snapshot is no point:\n{out}"
        );
        assert!(
            !out.contains("via point-at-selection"),
            "however recent the last point gesture in the trail:\n{out}",
        );

        // 2. A follow after the point rewrote focus.json — the false warning Doug hit.
        let out = run(
            "follow-after-point",
            vec![
                action(900, "session", "HRW started"),
                action(800, "point-at-selection", "Answer"),
                action(800, "context-emitted", "focus.json seq 1"),
                action(300, "follow", "follow h"),
                action(300, "context-emitted", "focus.json seq 2"),
            ],
            a_point.clone(),
            300,
        );
        assert!(
            out.contains("focus.json is HRW's latest emission"),
            "a follow's rewrite is HRW's own:\n{out}"
        );
        assert!(
            !out.contains("WARNING"),
            "and must not be called someone else's:\n{out}"
        );
        assert!(
            out.contains("pointed at 13m ago via point-at-selection"),
            "a live point reports its gesture and age:\n{out}"
        );

        // 3. A recompile kept the point and re-emitted it silently.
        let out = run(
            "recompile-keeps-point",
            vec![
                action(900, "session", "HRW started"),
                action(800, "point-at", "a node"),
                action(800, "context-emitted", "focus.json seq 1"),
                action(200, "compiled", "RcCircuit"),
                action(200, "context-emitted", "focus.json seq 1"),
            ],
            a_point.clone(),
            200,
        );
        assert!(
            !out.contains("WARNING"),
            "a recompile's re-emission is correct:\n{out}"
        );

        // 4. Must-fire: something other than HRW touched focus.json after its last emission.
        let out = run(
            "foreign-write",
            vec![
                action(900, "session", "HRW started"),
                action(800, "point-at", "a node"),
                action(800, "context-emitted", "focus.json seq 1"),
            ],
            a_point.clone(),
            10,
        );
        assert!(
            out.contains("NOT written by HRW's last emission"),
            "a write HRW did not make must be flagged:\n{out}",
        );

        // 5. Must-fire: HRW's last emission failed, so focus.json is older than the context.
        let out = run(
            "failed-emission",
            vec![
                action(900, "session", "HRW started"),
                action(800, "point-at", "a node"),
                action(
                    100,
                    "context-emitted",
                    "focus.json seq 2 NOT WRITTEN: denied",
                ),
            ],
            a_point,
            800,
        );
        assert!(
            out.contains("emission FAILED"),
            "a failed write must be said:\n{out}"
        );
    }

    /// **`?` delivers a question asked in HRW, and a waiting question is never silent.**
    ///
    /// One fixture is driven through a **sequence**, because "waiting" is read from the
    /// chat's own files:
    ///
    /// 1. an ordinary prompt → *a question is waiting*, not its text;
    /// 2. `?` → the question, where to write the answer, the instruction to ask when
    ///    "this" is unclear, and the warning that the live context may differ;
    /// 3. an ordinary prompt → still waiting: being shown is not being answered;
    /// 4. an answer file → no reminder, and `?` says that nothing waits.
    ///
    /// Steps 3 and 4 are the must-fire pair: a hook that always printed the reminder
    /// would fail 4, and one that never did would fail 3.
    #[test]
    fn the_hook_delivers_an_hrw_question_on_question_mark_and_never_lets_one_wait_silently() {
        let now = SystemTime::now();
        let make = |name: &str| -> Fixture {
            let f = Fixture::new(name);
            let session = serde_json::json!({
                "app": { "ui_mode": "Lab", "stage_tab": "Flatten",
                         "context": { "seq": 3, "pointing_at": null, "following": null } },
                "actions": [],
            });
            std::fs::write(
                f.bridge().join("diagnostics").join("session.json"),
                session.to_string(),
            )
            .expect("fixture session.json");
            let question = serde_json::json!({
                "seq": 12,
                "question": "why is this singular?",
                "place": { "says": "Structural" },
                "context": { "kind": "stage" },
            });
            crate::chat::write_question(&f.bridge().join("chat"), &question).expect("asked");
            f
        };

        let asked = make("asked");
        for _ in 0..2 {
            // 1 and 3: said, and not delivered without ?.
            let out = asked.run(Some("what does the matching do?"), now);
            assert!(out.contains("HRW QUESTION 1 IS WAITING"), "{out}");
            assert!(!out.contains("why is this singular?"), "{out}");
            // 2: delivered.
            let out = asked.run(Some("?"), now);
            assert!(out.contains("why is this singular?"), "{out}");
            assert!(out.contains("0001.md"), "where to answer: {out}");
            assert!(out.contains("asked at: Structural"), "{out}");
            assert!(out.contains("ASK Doug"), "{out}");
            assert!(out.contains("LIVE context NOW"), "{out}");
        }
        // 4. Answered.
        std::fs::write(asked.bridge().join("chat/0001.md"), "Because.").expect("answered");
        let out = asked.run(Some("what does the matching do?"), now);
        assert!(!out.contains("WAITING"), "{out}");
        let out = asked.run(Some(" ? "), now);
        assert!(out.contains("no HRW question is waiting"), "{out}");

        // 5. WHAT VS CODE ACTUALLY SENDS — found on the first real use, 2026-11-07. Doug
        //    had just opened a file, and the extension put its note in front of his `?`.
        //    Every step above sends a bare `?`, which the editor does not; this is the
        //    note copied from that real message.
        let note = "<ide_opened_file>The user opened the file \
                    c:\\Users\\dougd\\source\\repos\\rumoca\\hrw\\src\\doc_citations.rs in \
                    the IDE. This may or may not be related to the current \
                    task.</ide_opened_file>";
        let ide = make("ide-prefixed");
        let out = ide.run(Some(&format!("{note}?")), now);
        assert!(out.contains("why is this singular?"), "{out}");

        // 6. The must-not partner: a REAL question after the note is not the token.
        let out = ide.run(Some(&format!("{note}what is this?")), now);
        assert!(!out.contains("why is this singular?"), "{out}");
    }

    /// **A session that is not listening is told to**, while HRW is open; a listening one,
    /// and one in the middle of an answer, are not.
    #[test]
    fn the_hook_says_when_nobody_is_listening() {
        let f = Fixture::new("listening");
        let chat = f.bridge().join("chat");
        std::fs::create_dir_all(&chat).expect("the folder");
        let told = |running: Option<bool>| {
            let inputs = Inputs {
                root: f.0.clone(),
                prompt: Some("hello".to_owned()),
                now: SystemTime::now(),
                hrw_running: running,
            };
            report(&inputs).join("\n").contains("NOBODY IS LISTENING")
        };
        assert!(told(Some(true)));
        assert!(!told(Some(false)), "HRW is closed");
        std::fs::write(chat.join("listening"), "").expect("listening");
        assert!(!told(Some(true)));
        std::fs::remove_file(chat.join("listening")).expect("it ended");
        let question = serde_json::json!({ "question": "why?" });
        crate::chat::write_question(&chat, &question).expect("asked");
        std::fs::write(chat.join("0001.heard"), "").expect("heard");
        assert!(!told(Some(true)), "it is answering");
    }

    /// The process probe sees a process that is certainly running — this test's own,
    /// by the same mechanism — so a probe that silently always answers "not running"
    /// fails here rather than in a hook line nobody can check.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_linux_probe_reads_real_process_names() {
        let own = std::fs::read_to_string("/proc/self/comm").expect("own comm");
        assert!(!own.trim().is_empty(), "comm names the executable");
        assert!(hrw_is_running().is_some(), "Linux has a probe");
    }

    /// **Items gathered in a report reach the next message, once, with
    /// their values looked up in the report's own data.**
    ///
    /// Must-fire in both directions: a set that never printed would lose the
    /// question's subject silently, and one printed on every message would attach
    /// old items to an unrelated question, the time-join defect the Question Bar
    /// was built to end. And a value is shown only from the report the items were
    /// gathered in: after a regeneration the hook says so instead of resolving the
    /// old paths in the new data.
    #[test]
    fn report_items_are_delivered_on_the_next_message_once() {
        let f = Fixture::new("items");
        let now = SystemTime::now();
        assert!(
            !f.run(Some("hello"), now).contains("REPORT ITEMS"),
            "nothing gathered, nothing shown"
        );

        let reports = f.bridge().join("reports");
        std::fs::create_dir_all(&reports).unwrap();
        let page = reports.join("Rover.html");
        let data = |id: &str| {
            serde_json::json!({
                "model": "Rover",
                "report_id": id,
                "stages": [{
                    "key": "dae", "name": "DAE", "outcome": "ok", "note": "3 equations",
                    "value": { "equations": [{ "rhs": "a" }, { "rhs": "der(v) - tau" }] }
                }]
            })
        };
        let json = crate::compile_report::data_path(&page);
        std::fs::write(&json, data("Rover@1").to_string()).unwrap();

        let items = serde_json::json!({
            "version": 2,
            "model": "Rover",
            "source": "/m/Rover.mo",
            "report": page.display().to_string(),
            "report_id": "Rover@1",
            "following": "v",
            "items": [
                { "kind": "node", "stage_key": "dae", "stage_name": "DAE", "path": ["equations", "1", "rhs"] },
                { "kind": "text", "stage_key": "dae", "stage_name": "DAE", "path": ["equations", "0"], "text": "rhs" },
                { "kind": "node", "stage_key": "dae", "stage_name": "DAE", "path": [] },
                { "kind": "node", "stage_key": "dae", "stage_name": "DAE", "path": ["equations", "9"] },
            ],
        });
        let items_path = f.bridge().join("report-items.json");
        std::fs::write(&items_path, items.to_string()).unwrap();

        let first = f.run(Some("why is this term here?"), now);
        assert!(first.contains("REPORT ITEMS"), "{first}");
        assert!(first.contains("report of Rover"), "{first}");
        assert!(first.contains("while finding variable: v"), "{first}");
        assert!(
            first.contains("1. DAE (ok): equations > 1 > rhs"),
            "{first}"
        );
        assert!(first.contains(r#"value: "der(v) - tau""#), "{first}");
        assert!(first.contains("2. DAE (ok): equations > 0"), "{first}");
        assert!(first.contains("selected text: rhs"), "{first}");
        assert!(first.contains("3. DAE (ok): (whole stage)"), "{first}");
        assert!(first.contains("note: 3 equations"), "{first}");
        assert!(
            first.contains("value: this path does not resolve in the report"),
            "a missing path says so: {first}"
        );

        let second = f.run(Some("and another question"), now);
        assert!(
            !second.contains("REPORT ITEMS"),
            "shown once only: {second}"
        );

        // The report is regenerated, then the set changes: the items print again,
        // but their values do not, because the paths were gathered from older data.
        std::fs::write(&json, data("Rover@2").to_string()).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&items_path, items.to_string()).unwrap();
        let third = f.run(None, now);
        assert!(
            third.contains("REPORT ITEMS"),
            "a changed set is delivered: {third}"
        );
        assert!(
            third.contains("values not shown: the report was regenerated"),
            "{third}"
        );
        assert!(
            !third.contains("der(v) - tau"),
            "no value from the newer data: {third}"
        );
    }

    /// **What is gathered on a page of recorded runs arrives with its moment** (Doug,
    /// 2026-12-31): the page and the place, the words he selected, or the whole moment as the
    /// page tells it. It has no model and no data file, so none is looked for or missed.
    #[test]
    fn items_from_a_page_of_recorded_runs_name_their_moment() {
        let f = Fixture::new("page-items");
        let now = SystemTime::now();
        let items = serde_json::json!({
            "version": 2, "model": null, "source": null, "report_id": null, "following": null,
            "report": "/r/hrw/examples/cosim/lateness.html",
            "page": "lateness.html",
            "items": [
                { "kind": "text", "stage_key": null, "stage_name": "lateness.html",
                  "path": ["delay", "1300-ms"], "text": "settles" },
                { "kind": "moment", "stage_key": null, "stage_name": "deadline_wait.html",
                  "path": ["quiet", "timer-is-due"], "text": "The slack is used up." },
                { "kind": "text", "stage_key": null, "stage_name": "lateness.html",
                  "path": [], "text": "Late commands" },
            ],
        });
        std::fs::write(f.bridge().join("report-items.json"), items.to_string()).unwrap();
        let out = f.run(Some("why?"), now);
        for said in [
            "in the page lateness.html",
            "1. in lateness.html, at delay/1300-ms",
            "selected text: settles",
            "2. in deadline_wait.html, at quiet/timer-is-due",
            "the whole moment, as the page tells it: The slack is used up.",
            "3. in lateness.html",
            "page: /r/hrw/examples/cosim/lateness.html",
        ] {
            assert!(out.contains(said), "{said}: {out}");
        }
        assert!(
            !out.contains("values not shown") && !out.contains("model source"),
            "{out}"
        );
    }

    /// The walk on screen and the plotted curves reach the prompt, so "this stop" and
    /// "this variable" arrive with what they were. Must-fire: each line is there when the
    /// window recorded it, and the plot line only while the Simulation tab is shown.
    #[test]
    fn the_hook_names_the_walk_stop_and_the_plotted_curves() {
        let run = |name: &str, app: Value| {
            let f = Fixture::new(name);
            let session = serde_json::json!({ "app": app, "actions": [] });
            std::fs::write(
                f.bridge().join("diagnostics").join("session.json"),
                session.to_string(),
            )
            .expect("write fixture session.json");
            f.run(None, SystemTime::now())
        };
        let walk = serde_json::json!({
            "file": "/w/walk.json", "title": "Night", "state": "ready",
            "stops": 6, "stop": 4,
            "place": "Simulation: soviet_rise.P_MW, t = 40.1 to 40.3",
        });
        let shown = run(
            "walk",
            serde_json::json!({
                "model": "Night", "stage_tab": "Simulation", "context": { "seq": 0 },
                "walk": walk,
                "simulation": { "shown": ["soviet_rise.P_MW"], "window": [40.1, 40.3] },
            }),
        );
        assert!(
            shown.contains(
                "walk open: \"Night\" - stop 4 of 6: Simulation: soviet_rise.P_MW, \
                 t = 40.1 to 40.3 - /w/walk.json"
            ),
            "{shown}"
        );
        assert!(
            shown.contains("plots show: soviet_rise.P_MW, t = 40.100000 to 40.300000"),
            "{shown}"
        );
        assert!(!shown.contains("DRAFT") && !shown.contains("last edit"));
        // A walk shown from its draft, whose last edit did not check: both are said.
        let mut drafted = walk.clone();
        drafted["draft"] = serde_json::json!({
            "file": "/b/draft.json", "problem": "stop 2: no node", "changed": [],
        });
        let shown = run(
            "draft",
            serde_json::json!({ "model": "Night", "context": { "seq": 0 }, "walk": drafted }),
        );
        assert!(
            shown.contains("DRAFT, not published: /b/draft.json"),
            "{shown}"
        );
        assert!(shown.contains("NOT on screen: stop 2: no node"), "{shown}");
        // Before the first stop, and on another tab: no plot line.
        let mut before = walk.clone();
        before["stop"] = Value::Null;
        before["place"] = Value::Null;
        let shown = run(
            "question",
            serde_json::json!({
                "model": "Night", "stage_tab": "Events", "context": { "seq": 0 },
                "walk": before,
                "simulation": { "shown": ["a"], "window": [0.0, 1.0] },
            }),
        );
        assert!(
            shown.contains("at its question, before stop 1 of 6"),
            "{shown}"
        );
        assert!(!shown.contains("plots show"), "{shown}");
        // No walk: no walk line; many curves are cut short.
        let many: Vec<String> = (0..15).map(|i| format!("x{i}")).collect();
        let shown = run(
            "many",
            serde_json::json!({
                "model": "Night", "stage_tab": "Simulation", "context": { "seq": 0 },
                "simulation": { "shown": many },
            }),
        );
        assert!(!shown.contains("walk open"), "{shown}");
        assert!(shown.contains("x11 and 3 more"), "{shown}");
        // No line about recorded questions: walks are improved from the conversation, on
        // Doug's word, and nothing is recorded (Doug, 2026-12-24).
        assert!(!shown.contains("a question about this walk"), "{shown}");
    }

    /// A debugger stop reaches the prompt: location, frames, locals, each value cut
    /// short and said to be, a string's bytes left out, and the file's distinctions
    /// kept — not fetched is not "none", running is said, and no file means no line.
    /// Must-fire: every case prints what the file holds.
    #[test]
    fn the_hook_reports_where_the_debugger_is_stopped() {
        let now = SystemTime::now();
        let run = |name: &str, state: Option<Value>| {
            let f = Fixture::new(name);
            if let Some(state) = state {
                std::fs::write(f.bridge().join("debug-state.json"), state.to_string())
                    .expect("write fixture debug-state.json");
            }
            let root = f.0.to_string_lossy().into_owned();
            (f.run(None, now), root)
        };
        let written = millis(now) as u64 - 29_000;
        let long_source = format!("// How Chernobyl Failed\n{}", "x".repeat(1000));
        let bytes: Vec<Value> = (0..64)
            .map(|i| serde_json::json!({"name": format!("[{i}]"), "value": "47", "type": "unsigned char"}))
            .chain([serde_json::json!({"name": "[raw]", "value": "&str"})])
            .collect();
        let stop = |root: &str| {
            serde_json::json!({
                "seq": 73, "writtenAtMs": written, "stopped": true, "reason": "step",
                "location": {
                    "path": format!("{root}/crates/rumoca-phase-parse/src/lib.rs"),
                    "line": 454, "frame": "rumoca_phase_parse::parse_once_to_ast",
                },
                "frameCount": 34, "framesTruncated": false,
                "frames": (0..10).map(|i| serde_json::json!({
                    "name": format!("frame_{i}"),
                    "path": format!("{root}/crates/x/src/f{i}.rs"), "line": i,
                })).collect::<Vec<_>>(),
                "variables": [
                    {"name": "source", "type": "&str", "value": long_source,
                     "available": true, "children": bytes},
                    {"name": "items", "type": "Vec<i32>", "value": "size=2", "available": true,
                     "children": [{"name": "[0]", "value": "5", "type": "i32"},
                                  {"name": "[1]", "value": "6", "type": "i32"}]},
                    {"name": "later", "type": "u32", "value": "<optimized out>",
                     "available": false},
                ],
                "variableCount": 3, "variablesUnavailable": 1, "variablesTruncated": false,
                "variablesScope": "Local",
            })
        };

        // Stopped. The fixture root is known only once the fixture exists, so write twice.
        let f = Fixture::new("stopped");
        let root = f.0.to_string_lossy().into_owned();
        std::fs::write(f.bridge().join("debug-state.json"), stop(&root).to_string())
            .expect("write fixture debug-state.json");
        let shown = f.run(None, now);
        assert!(
            shown.contains(
                "debugger STOPPED (#73, written 29s ago, reason: step) at \
                 crates/rumoca-phase-parse/src/lib.rs:454 in rumoca_phase_parse::parse_once_to_ast"
            ),
            "{shown}"
        );
        assert!(
            shown.contains("stack, innermost first (8 of 34):"),
            "{shown}"
        );
        assert!(
            shown.contains("#0 frame_0 (crates/x/src/f0.rs:0)"),
            "{shown}"
        );
        assert!(shown.contains("#7 frame_7"), "{shown}");
        assert!(!shown.contains("frame_8"), "{shown}");
        assert!(
            shown.contains("locals (Local, 3 of 3, 1 not live at this line):"),
            "{shown}"
        );
        // A long value is cut and says so; its newline cannot break a tagged line.
        assert!(
            shown.contains("source: &str = // How Chernobyl Failed\\nxxx"),
            "{shown}"
        );
        assert!(shown.contains("(1024 characters in all)"), "{shown}");
        assert!(!shown.contains("[0]=47"), "a string's bytes: {shown}");
        assert!(
            shown.contains("items: Vec<i32> = size=2   { [0]=5, [1]=6 }"),
            "{shown}"
        );
        assert!(
            shown.contains("later: u32 = (not live at this line"),
            "{shown}"
        );
        assert!(shown.contains("HRW's window was NOT running"), "{shown}");
        assert!(
            shown.lines().all(|l| l.starts_with(TAG)),
            "every line tagged: {shown}"
        );

        // Not fetched is said as such, never as no locals.
        let mut unfetched = stop(&root);
        unfetched["variables"] = Value::Null;
        unfetched["variablesError"] = Value::from("the stopped event carried no threadId");
        std::fs::write(f.bridge().join("debug-state.json"), unfetched.to_string())
            .expect("write fixture debug-state.json");
        let shown = f.run(None, now);
        assert!(
            shown.contains("locals NOT FETCHED: the stopped event carried no threadId"),
            "{shown}"
        );

        // Running: one line. No file: no debugger line at all.
        let (shown, _) = run(
            "running",
            Some(serde_json::json!({"seq": 74, "writtenAtMs": written, "stopped": false})),
        );
        assert!(
            shown.contains("debugger: not stopped (#74, written 29s ago)"),
            "{shown}"
        );
        assert!(!shown.contains("STOPPED"), "{shown}");
        let (shown, _) = run("none", None);
        assert!(!shown.contains("debugger"), "{shown}");
    }

    /// Doug's breakpoints and the report tab's place reach the prompt (2026-12-24), as
    /// the extension wrote them. Must-fire: every case prints what the file holds, a
    /// missing breakpoints file says UNKNOWN rather than none, and a closed tab says so.
    #[test]
    fn the_hook_reports_breakpoints_and_the_report_tab() {
        let now = SystemTime::now();
        let written = millis(now) as u64 - 42_000;
        let f = Fixture::new("vscode");
        let root = f.0.to_string_lossy().into_owned();
        let write = |name: &str, value: Value| {
            std::fs::write(f.bridge().join(name), value.to_string()).expect("write fixture");
        };

        // Nothing published: unknown, never "none"; no report line.
        let shown = f.run(None, now);
        assert!(shown.contains("breakpoints: UNKNOWN"), "{shown}");
        assert!(!shown.contains("report tab"), "{shown}");

        write(
            "breakpoints.json",
            serde_json::json!({ "version": 1, "writtenAtMs": written, "breakpoints": [] }),
        );
        let shown = f.run(None, now);
        assert!(
            shown.contains("breakpoints: none (VS Code, written 42s ago)"),
            "{shown}"
        );

        write(
            "breakpoints.json",
            serde_json::json!({ "version": 1, "writtenAtMs": written, "breakpoints": [
                { "kind": "function", "name": "parse_to_syntax", "enabled": true,
                  "condition": null, "armedByHrw": false },
                { "kind": "source", "path": format!("{root}/crates/rumoca-phase-parse/src/lib.rs"),
                  "line": 417, "enabled": true, "condition": null, "armedByHrw": true },
                { "kind": "source", "path": "/elsewhere/x.rs", "line": 3, "enabled": false,
                  "condition": "i > 2", "armedByHrw": false },
            ]}),
        );
        let shown = f.run(None, now);
        assert!(
            shown.contains(
                "breakpoints (3 in VS Code, written 42s ago): function parse_to_syntax (enabled); \
                 crates/rumoca-phase-parse/src/lib.rs:417 (enabled, armed by HRW); \
                 /elsewhere/x.rs:3 (DISABLED, if i > 2)"
            ),
            "{shown}"
        );

        let position = serde_json::json!({
            "stage": "parse", "stageName": "Parse", "view": "Summary",
            "walk": "Parse: how Night.mo's text became a tree", "stop": 3, "stops": 9,
            "where": "Parse: classes",
        });
        write(
            "report-view.json",
            serde_json::json!({ "version": 1, "writtenAtMs": written,
                "page": "/b/.hrw-bridge/reports/Night.html", "closed": false,
                "visible": true, "active": false, "position": position }),
        );
        let shown = f.run(None, now);
        assert!(
            shown.contains(
                "report tab (Night.html, on screen, written 42s ago): stage: Parse - view: Summary - \
                 walk \"Parse: how Night.mo's text became a tree\" - stop 3 of 9: Parse: classes"
            ),
            "{shown}"
        );

        let mut question = position.clone();
        question["stop"] = Value::Null;
        write(
            "report-view.json",
            serde_json::json!({ "version": 1, "writtenAtMs": written,
                "page": "/b/Night.html", "closed": false,
                "visible": false, "active": false, "position": question }),
        );
        let shown = f.run(None, now);
        assert!(shown.contains("hidden behind another tab"), "{shown}");
        assert!(
            shown.contains("at its question, before stop 1 of 9"),
            "{shown}"
        );

        write(
            "report-view.json",
            serde_json::json!({ "version": 1, "writtenAtMs": written,
                "page": "/b/Night.html", "closed": true,
                "visible": false, "active": false, "position": null }),
        );
        let shown = f.run(None, now);
        assert!(
            shown.contains("report tab: closed (Night.html, 42s ago)"),
            "{shown}"
        );
        assert!(
            shown.lines().all(|l| l.starts_with(TAG)),
            "every line tagged: {shown}"
        );
    }
}
