//! **The compilation report: one model's compile, written as a single HTML page.**
//!
//! `hrw --report --file <Model.mo>` (or `--msl <Qualified.Name>`) compiles the model
//! on the same path the app's worker runs ([`crate::worker::compile_specimen`],
//! [`crate::worker::WorkerState::compile_model_by_name`]) and writes what every
//! compilation stage produced into one self-contained page: each stage's outcome,
//! note and provenance, and its value as an expandable tree. No window opens.
//!
//! # Why a report, and why it is shaped like Rumoca's
//!
//! Doug, 2026-12-02: a browser page in a VS Code tab gives far better text selection
//! than egui, and keeps the question and its context in one window. Rumoca already
//! writes its simulation results the same way (`rumoca sim --output`, built by
//! `rumoca_sim::web::build_results_html_document`): the data is embedded in the page,
//! so the file needs no server and can be kept, attached or compared. The VS Code
//! command *HRW: Compilation Report for This File* (`hrw/vscode-extension`) runs this
//! mode on the open `.mo` file and shows the result in a tab.
//!
//! # What it shows, and what it must not claim
//!
//! The values are the stages' own [`crate::worker::Stage::value`]s, the same JSON the
//! app's tree inspector and the bridge's stage files show, so this page adds no fact
//! of its own. The outcome and provenance are copied from the stage, never inferred,
//! and a stage that was not reached says so in its note
//! ([`crate::worker::Stage::says_not_reached`]) rather than looking empty.
//!
//! # Asking about a selection
//!
//! In a VS Code tab, selecting text shows a *Send to Claude* button. It posts the
//! text, its stage, and its position in that stage's tree (every row carries a
//! `data-path`) to the extension, which writes `.hrw-bridge/report-selection.json`;
//! the prompt hook prints it on Doug's next message, once
//! (`context_hook::report_selection`). Opened outside VS Code the button never
//! appears, since nothing would receive it.

use std::path::{Path, PathBuf};

use crate::worker::{FromWorker, Outcome, Provenance, Stage, StageBundle, StageKind, WorkerState};

/// Which model to compile: a file, or a class in the loaded libraries.
///
/// Two explicit forms, never guessed from the string's shape (`docs/identity-and-provenance.md`
/// forbids deciding identity from what a name looks like).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A `.mo` file; the worker compiles the model it declares.
    File(PathBuf),
    /// A fully qualified class name in the libraries, such as an MSL example.
    Msl(String),
}

/// A parsed `--report` command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportArgs {
    pub target: Target,
    /// Where to write the page. Defaults to `.hrw-bridge/reports/<model>.html`.
    pub out: Option<PathBuf>,
}

const USAGE: &str =
    "usage: hrw --report (--file <Model.mo> | --msl <Qualified.Name>) [--out <page.html>]";

/// Parse the arguments after the program name.
///
/// `Ok(None)` when `--report` is absent, so the app starts as usual; `Err` carries
/// the usage message when `--report` is present but its target is missing or doubled.
pub fn parse_args(args: &[String]) -> Result<Option<ReportArgs>, String> {
    if !args.iter().any(|a| a == "--report") {
        return Ok(None);
    }
    let value = |flag: &str| -> Result<Option<String>, String> {
        match args.iter().position(|a| a == flag) {
            None => Ok(None),
            Some(i) => args
                .get(i + 1)
                .filter(|v| !v.starts_with("--"))
                .cloned()
                .map(Some)
                .ok_or_else(|| format!("{flag} needs a value\n{USAGE}")),
        }
    };
    let target = match (value("--file")?, value("--msl")?) {
        (Some(file), None) => Target::File(PathBuf::from(file)),
        (None, Some(name)) => Target::Msl(name),
        (Some(_), Some(_)) => return Err(format!("give --file or --msl, not both\n{USAGE}")),
        (None, None) => return Err(format!("--report needs --file or --msl\n{USAGE}")),
    };
    Ok(Some(ReportArgs {
        target,
        out: value("--out")?.map(PathBuf::from),
    }))
}

/// Run `--report` if the command line asks for it: `None` when it does not, so the
/// caller starts the app; otherwise the process exit code (0 written, 1 failed, 2 usage).
pub fn run_from_args(args: &[String]) -> Option<i32> {
    let parsed = match parse_args(args) {
        Ok(None) => return None,
        Ok(Some(parsed)) => parsed,
        Err(usage) => {
            eprintln!("{usage}");
            return Some(2);
        }
    };
    match write_report(&parsed) {
        Ok(path) => {
            // The last stdout line is the page's path, for the VS Code command to open.
            println!("{}", path.display());
            Some(0)
        }
        Err(error) => {
            eprintln!("compilation report failed: {error}");
            Some(1)
        }
    }
}

/// Compile the target and write its page; returns where the page was written.
///
/// A compile that stops at some stage still produces a page: the stopping stage
/// shows `failed` with Rumoca's error, which is the point of looking. Only a failure
/// to load the libraries or to write the file is an `Err`.
pub fn write_report(args: &ReportArgs) -> Result<PathBuf, String> {
    let (result, source) = match &args.target {
        // `compile_specimen` is the app worker's compile minus the thread, as
        // `examples/gen_trace` uses it.
        Target::File(file) => (
            crate::worker::compile_specimen(file, crate::msl_roots())?,
            file.display().to_string(),
        ),
        Target::Msl(name) => {
            let mut state = WorkerState::new();
            state.load_libraries(crate::msl_roots())?;
            (
                state.compile_model_by_name(name, &|_: FromWorker| {}),
                name.clone(),
            )
        }
    };
    let FromWorker::Compiled { model, stages, .. } = result else {
        return Err("the worker returned no compilation result".into());
    };
    let model = model.unwrap_or_else(|| source.clone());
    let page = render_html(&report_data(&model, &source, &stages));
    let out = args.out.clone().unwrap_or_else(|| {
        Path::new(crate::bridge::BRIDGE_DIR)
            .join("reports")
            .join(format!("{model}.html"))
    });
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    std::fs::write(&out, page).map_err(|e| format!("write {}: {e}", out.display()))?;
    Ok(out)
}

/// Rumoca's own word for each outcome, as the page shows it.
fn outcome_word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Ok => "ok",
        Outcome::Flagged => "flagged",
        Outcome::Failed => "failed",
    }
}

fn provenance_word(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Empty => "empty",
        Provenance::Compiler => "compiler",
        Provenance::Hrw => "hrw",
    }
}

/// The page's data: the model, and every compilation stage in pipeline order.
///
/// The roster is [`StageKind::COMPILATION`], so a stage added to the pipeline appears
/// here without an edit, and `every_compilation_stage_is_in_the_report` holds that.
pub fn report_data(model: &str, source: &str, stages: &StageBundle) -> serde_json::Value {
    let stage_json = |kind: StageKind, stage: &Stage| {
        serde_json::json!({
            "key": kind.notebook_key(),
            "name": kind.name(),
            "outcome": outcome_word(stage.outcome),
            "provenance": provenance_word(stage.provenance),
            "not_reached": stage.says_not_reached(),
            "note": stage.note,
            "value": stage.value,
        })
    };
    serde_json::json!({
        "model": model,
        "source": source,
        "rumoca_version": option_env!("HRW_RUMOCA_VERSION").unwrap_or("unknown"),
        "rumoca_rev": option_env!("HRW_RUMOCA_REV").unwrap_or("unknown"),
        "stages": StageKind::COMPILATION
            .iter()
            .map(|&kind| stage_json(kind, stages.get(kind)))
            .collect::<Vec<_>>(),
    })
}

/// The data as JSON safe to embed in a `<script>` element.
///
/// Every `<` is written as the JSON escape `<`, so no value can contain
/// `</script>` and end the element early. The JSON means the same either way.
fn embeddable_json(data: &serde_json::Value) -> String {
    data.to_string().replace('<', "\\u003c")
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The whole page: styles, the embedded data, and the script that draws it.
pub fn render_html(data: &serde_json::Value) -> String {
    let title = data["model"].as_str().unwrap_or("model");
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Compilation: {title}</title>\n<style>{CSS}</style>\n</head>\n<body>\n\
         <main id=\"report\"></main>\n\
         <script type=\"application/json\" id=\"report-data\">{data}</script>\n\
         <script>{JS}</script>\n</body>\n</html>\n",
        title = escape_html(title),
        data = embeddable_json(data),
    )
}

/// Styles. VS Code's theme variables where the page sits in a VS Code tab, plain
/// colours elsewhere.
const CSS: &str = r#"
:root { color-scheme: light dark; }
body { font: 14px/1.5 var(--vscode-font-family, system-ui, sans-serif);
  color: var(--vscode-foreground, CanvasText); background: var(--vscode-editor-background, Canvas);
  margin: 0; }
main { max-width: 1100px; margin: 0 auto; padding: 1rem 1.5rem 3rem; }
h1 { font-size: 1.4rem; margin: 0.5rem 0 0.2rem; }
.meta { opacity: 0.75; font-size: 0.9em; margin-bottom: 1rem; }
.stage { border: 1px solid var(--vscode-panel-border, #8884); border-radius: 6px; margin: 0.5rem 0; }
.stage > summary { cursor: pointer; padding: 0.5rem 0.75rem; display: flex; gap: 0.75rem; align-items: baseline; }
.stage > summary .name { font-weight: 600; min-width: 9rem; }
.badge { font-size: 0.8em; padding: 0.05rem 0.5rem; border-radius: 999px; border: 1px solid currentColor; }
.ok { color: #2e9d57; } .flagged { color: #c98a00; } .failed { color: #d14343; }
.provenance { font-size: 0.8em; opacity: 0.7; }
.note { padding: 0 0.75rem 0.5rem; white-space: pre-wrap; }
.body { padding: 0 0.75rem 0.75rem; }
.tree { font: 12.5px/1.45 var(--vscode-editor-font-family, ui-monospace, monospace); }
.tree details { margin-left: 1rem; }
.tree summary { cursor: pointer; }
.tree .leaf { margin-left: 2rem; }
.tree .key { color: var(--vscode-symbolIcon-propertyForeground, #3b7ccf); }
.tree .count { opacity: 0.6; }
.tree .str { color: var(--vscode-debugTokenExpression-string, #b35c00); }
.tree .num { color: var(--vscode-debugTokenExpression-number, #2b8a3e); }
.empty { opacity: 0.6; font-style: italic; }
button.more { margin: 0.2rem 0 0.2rem 2rem; }
button.send { position: fixed; display: none; z-index: 10; padding: 3px 10px; border: 0; border-radius: 4px;
  font: 13px/1.4 system-ui, sans-serif; color: #fff; background: #c96442; cursor: pointer;
  box-shadow: 0 2px 6px rgba(0,0,0,.3); }
.toast { position: fixed; display: none; right: 16px; bottom: 16px; z-index: 11; padding: 8px 14px;
  border-radius: 4px; font: 13px/1.4 system-ui, sans-serif; color: #fff; background: #333; }
"#;

/// The script: reads the embedded data and draws the stage list. A stage's tree is
/// built only when it is opened, and a node's children only when that node is
/// opened, so a large DAE costs nothing until someone looks at it.
const JS: &str = r#"
(function () {
  'use strict';
  const data = JSON.parse(document.getElementById('report-data').textContent);
  const root = document.getElementById('report');
  const CHUNK = 200;

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }

  // Every row carries its position in the stage's value as `data-path` (a JSON
  // array of keys), so a selection can say exactly which node it came from.
  function leaf(key, value, path) {
    const row = el('div', 'leaf');
    row.dataset.path = JSON.stringify(path);
    if (key !== null) { row.append(el('span', 'key', key), ': '); }
    const cls = typeof value === 'string' ? 'str' : typeof value === 'number' ? 'num' : '';
    row.append(el('span', cls, JSON.stringify(value)));
    return row;
  }

  function node(key, value, path) {
    if (value === null || typeof value !== 'object') return leaf(key, value, path);
    const entries = Array.isArray(value) ? value.map((v, i) => [String(i), v]) : Object.entries(value);
    const d = el('details');
    d.dataset.path = JSON.stringify(path);
    const s = el('summary');
    if (key !== null) s.append(el('span', 'key', key), ' ');
    s.append(el('span', 'count', Array.isArray(value) ? `[${entries.length}]` : `{${entries.length}}`));
    d.append(s);
    let shown = 0;
    function more(button) {
      const next = entries.slice(shown, shown + CHUNK);
      for (const [k, v] of next) d.insertBefore(node(k, v, path.concat([k])), button || null);
      shown += next.length;
      if (button && shown >= entries.length) button.remove();
    }
    d.addEventListener('toggle', function once() {
      if (!d.open) return;
      d.removeEventListener('toggle', once);
      if (entries.length > CHUNK) {
        const button = el('button', 'more', 'show more');
        button.addEventListener('click', () => more(button));
        d.append(button);
        more(button);
      } else {
        more(null);
      }
    });
    return d;
  }

  root.append(el('h1', null, data.model));
  root.append(el('div', 'meta', `${data.source} · Rumoca ${data.rumoca_version} (${data.rumoca_rev})`));

  for (const stage of data.stages) {
    const d = el('details', 'stage');
    d.id = 'stage-' + stage.key;
    d.dataset.stage = stage.key;
    d.dataset.stageName = stage.name;
    const s = el('summary');
    s.append(el('span', 'name', stage.name), el('span', 'badge ' + stage.outcome, stage.outcome),
      el('span', 'provenance', stage.provenance));
    d.append(s);
    if (stage.note) d.append(el('div', 'note', stage.note));
    const body = el('div', 'body tree');
    d.append(body);
    d.addEventListener('toggle', function once() {
      if (!d.open) return;
      d.removeEventListener('toggle', once);
      if (stage.value === null || stage.value === undefined) {
        body.append(el('div', 'empty', stage.not_reached ? 'not reached' : 'no value'));
      } else {
        const tree = node(null, stage.value, []);
        body.append(tree);
        tree.open = true;
      }
    });
    root.append(d);
  }

  // ---- Send to Claude ----
  //
  // Select text, press the button, then ask in the Claude chat. Inside a VS Code
  // tab the page posts the selection to the HRW extension, which writes
  // hrw/.hrw-bridge/report-selection.json; the prompt hook prints it on Doug's
  // next message, once. Opened outside VS Code there is no extension to receive
  // it, so the button is never shown rather than shown and silently ignored.
  const vscode = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : null;
  if (!vscode) return;

  const send = el('button', 'send', 'Send to Claude');
  const toast = el('div', 'toast');
  document.body.append(send, toast);
  let pending = null;

  function showToast(message) {
    toast.textContent = message;
    toast.style.display = 'block';
    clearTimeout(showToast.timer);
    showToast.timer = setTimeout(() => { toast.style.display = 'none'; }, 3500);
  }

  // What the selection is about: its stage, and the innermost tree row holding it.
  function describe(range) {
    let e = range.commonAncestorContainer;
    if (e.nodeType !== 1) e = e.parentElement;
    const row = e.closest('[data-path]');
    const stage = e.closest('[data-stage]');
    return {
      text: range.toString(),
      stage_key: stage ? stage.dataset.stage : null,
      stage_name: stage ? stage.dataset.stageName : null,
      path: row ? JSON.parse(row.dataset.path) : [],
    };
  }

  send.addEventListener('mousedown', (e) => e.preventDefault()); // keep the selection
  send.addEventListener('click', () => {
    if (!pending) return;
    vscode.postMessage(Object.assign({ kind: 'selection', model: data.model, source: data.source }, pending));
    send.style.display = 'none';
  });

  document.addEventListener('mouseup', (e) => {
    if (e.target === send) return;
    setTimeout(() => {
      const sel = window.getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed || !sel.toString().trim()) {
        send.style.display = 'none';
        pending = null;
        return;
      }
      const range = sel.getRangeAt(0);
      pending = describe(range);
      const rects = range.getClientRects();
      const last = rects.length ? rects[rects.length - 1] : range.getBoundingClientRect();
      send.style.left = Math.max(4, Math.min(last.right + 6, window.innerWidth - 130)) + 'px';
      send.style.top = Math.max(4, Math.min(last.bottom + 4, window.innerHeight - 34)) + 'px';
      send.style.display = 'block';
    }, 0);
  });
  document.addEventListener('scroll', () => { send.style.display = 'none'; }, true);

  // The extension answers every send, so a failed write is never silent.
  window.addEventListener('message', (event) => {
    const reply = event.data || {};
    if (reply.kind === 'selection-sent') showToast('Sent. Now ask your question in the Claude chat.');
    if (reply.kind === 'selection-failed') showToast('Not sent: ' + reply.error);
  });
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn without_report_the_app_starts() {
        assert_eq!(parse_args(&args(&["--half"])), Ok(None));
    }

    #[test]
    fn report_takes_exactly_one_target() {
        assert_eq!(
            parse_args(&args(&["--report", "--file", "Rover.mo"])),
            Ok(Some(ReportArgs {
                target: Target::File("Rover.mo".into()),
                out: None
            }))
        );
        assert_eq!(
            parse_args(&args(&[
                "--report",
                "--msl",
                "Modelica.Blocks.Examples.PID_Controller",
                "--out",
                "p.html"
            ])),
            Ok(Some(ReportArgs {
                target: Target::Msl("Modelica.Blocks.Examples.PID_Controller".into()),
                out: Some("p.html".into()),
            }))
        );
        for bad in [
            &["--report"][..],
            &["--report", "--file"],
            &["--report", "--file", "--out", "p.html"],
            &["--report", "--file", "A.mo", "--msl", "B"],
        ] {
            assert!(
                parse_args(&args(bad)).is_err(),
                "{bad:?} must be refused with the usage"
            );
        }
    }

    /// The roster is `StageKind::COMPILATION`; a stage missing from the page would be
    /// a stage silently absent from the report.
    #[test]
    fn every_compilation_stage_is_in_the_report() {
        let data = report_data("M", "M.mo", &StageBundle::default());
        let keys: Vec<String> = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["key"].as_str().unwrap().to_owned())
            .collect();
        let expected: Vec<String> = StageKind::COMPILATION
            .iter()
            .map(|k| k.notebook_key())
            .collect();
        assert_eq!(keys, expected);
    }

    /// The outcome and provenance are the stage's own, not a default.
    #[test]
    fn a_stage_reports_its_own_outcome_and_value() {
        let stages = StageBundle {
            dae: Stage::ok(serde_json::json!({ "x": 1 })),
            ..Default::default()
        };
        let data = report_data("M", "M.mo", &stages);
        let dae = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "dae")
            .unwrap();
        assert_eq!(dae["outcome"], "ok");
        assert_eq!(dae["provenance"], "compiler");
        assert_eq!(dae["value"]["x"], 1);
        let parse = data["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "parse")
            .unwrap();
        assert_eq!(
            parse["provenance"], "empty",
            "an unset stage must not claim the compiler's content"
        );
    }

    /// A value containing `</script>` must not end the data element early, or the
    /// rest of the page would be read as markup and the report would show nothing.
    #[test]
    fn a_value_cannot_close_the_data_element() {
        let stages = StageBundle {
            parse: Stage::ok(serde_json::json!({ "text": "</script><b>x</b>" })),
            ..Default::default()
        };
        let page = render_html(&report_data("M", "M.mo", &stages));
        let data_start = page.find("id=\"report-data\">").unwrap();
        let data_end = page[data_start..].find("</script>").unwrap() + data_start;
        let embedded = &page[data_start + "id=\"report-data\">".len()..data_end];
        let parsed: serde_json::Value =
            serde_json::from_str(embedded).expect("embedded data parses");
        assert_eq!(parsed["stages"][0]["value"]["text"], "</script><b>x</b>");
    }

    /// End to end on a curated specimen: the real compile, every stage present, and
    /// the page written where asked.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    fn a_specimen_report_holds_the_real_compile() {
        let specimen = PathBuf::from(crate::manifest_path!("specimens", "RcCircuit.mo"));
        let out = std::env::temp_dir().join(format!("hrw-report-{}.html", std::process::id()));
        let written = write_report(&ReportArgs {
            target: Target::File(specimen),
            out: Some(out.clone()),
        })
        .expect("report written");
        assert_eq!(written, out);
        let page = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(page.contains("<title>Compilation: RcCircuit</title>"));
        let start = page.find("id=\"report-data\">").unwrap() + "id=\"report-data\">".len();
        let end = page[start..].find("</script>").unwrap() + start;
        let data: serde_json::Value = serde_json::from_str(&page[start..end]).unwrap();
        let stages = data["stages"].as_array().unwrap();
        assert_eq!(stages.len(), StageKind::COMPILATION.len());
        let dae = stages.iter().find(|s| s["key"] == "dae").unwrap();
        assert_eq!(
            dae["provenance"], "compiler",
            "RcCircuit compiles through DAE construction"
        );
        assert!(dae["value"].is_object());
    }
}
