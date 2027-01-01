//! *File → Export report*: the compile on screen, as the page VS Code shows
//! (`hrw::compile_report`). Nothing is compiled again. A report carries the model's run, so
//! one is made first where there is none, and every walk that describes the page: the one
//! open in the window, opening at the stop on screen, and each written for this model that
//! fits (`walks_for_export`), chosen on the page (2026-12-23). A scenario's report carries
//! its co-simulation instead, once it has stopped, and that run's walk (2026-12-27).

use std::time::{Duration, Instant};

use super::*;
use hrw::compile_report::{OpenAck, read_open_ack, request_open, request_open_page};

/// How long VS Code has to say it opened the page.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);

impl HrwWindow {
    pub fn export_report(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(compiled) = self
            .session
            .compiled
            .clone()
            .filter(|c| !self.session.compiling && c.model.is_some())
        else {
            self.notice =
                Some("Nothing to export: load a model and let it finish compiling".to_owned());
            return;
        };
        let name = compiled.name();
        // A scenario's run is a co-simulation, which the report shows once it has stopped.
        if self.session.cosim_running() {
            self.notice = Some(
                "Stop the co-simulation first: its report is of a run that has ended".to_owned(),
            );
            return;
        }
        let cosim = self
            .session
            .scenario
            .is_some()
            .then(|| self.session.finished_cosim().map(|run| run.kept()));
        if cosim.is_none() && self.session.run == Run::Going
            || self.session.ran.is_none() && self.session.can_simulate()
        {
            let mut unwritten = None;
            if self.session.run != Run::Going {
                self.session.simulate();
                self.plots = None;
                unwritten = self.write_run(None);
            }
            self.export_after_run = true;
            let waiting = format!(
                "Simulating {name} for its report; the report is written when the run ends"
            );
            self.notice = Some(match unwritten {
                Some(problem) => both(problem, Some(waiting)),
                None => waiting,
            });
            return;
        }
        hrw::diagnostics::record_action("export-report", name.clone());
        let ran = self.session.ran.clone();
        let source = self.session.source_text().map(str::to_owned);
        // Every walk that describes this page, the one open here first to open at.
        let (walks, start) = self.walks_for_export();
        let folder = PathBuf::from(bridge::BRIDGE_DIR);
        let out = folder.join("reports").join(format!("{name}.html"));
        let model_file = compiled.path.to_string_lossy().into_owned();
        self.notice = Some(format!("Writing {name}\u{2019}s report\u{2026}"));
        // A large model's page takes a while to write, so it is written off this thread.
        let writing = cx.background_spawn(async move {
            let walks: Vec<_> = walks
                .iter()
                .map(|(walk, label)| (walk, label.clone()))
                .collect();
            match cosim {
                // The co-simulation on screen is the report's run.
                Some(Some(run)) => compiled.export_cosimulation(
                    source.as_deref(),
                    &run.as_run(),
                    &walks,
                    start,
                    out,
                ),
                // A scenario with no co-simulation yet: the page says why it has no run.
                Some(None) => compiled.export_without_run(
                    source.as_deref(),
                    hrw::compile_report::SCENARIO_RUN_NOT_SHOWN,
                    &walks,
                    start,
                    out,
                ),
                None => compiled.export(source.as_deref(), ran.as_ref(), &walks, start, out),
            }
        });
        cx.spawn(async move |this, cx| {
            let say = |notice: String, cx: &mut gpui::AsyncApp| {
                let _ = this.update(cx, |this, cx| {
                    this.notice = Some(notice);
                    cx.notify();
                });
            };
            let page = match writing.await {
                Ok(page) => page,
                Err(e) => return say(format!("Export failed: {e}"), cx),
            };
            let at = page.display();
            let seq = next_request();
            if let Err(e) = request_open(&folder, &page, &name, &model_file, seq) {
                let why = format!("but VS Code could not be asked to open it: {e}");
                return say(format!("{name}\u{2019}s report is at {at}, {why}"), cx);
            }
            say(
                format!("Exported {name}\u{2019}s report; waiting for VS Code to open it"),
                cx,
            );
            let notice = match vscode_answer(&folder, seq, cx).await {
                OpenAck::Opened => format!("{name}\u{2019}s report is open in VS Code ({at})"),
                OpenAck::Failed(why) => format!(
                    "VS Code could not open {name}\u{2019}s report ({why}); the page is at {at}"
                ),
                OpenAck::Pending => format!(
                    "VS Code did not answer within {} s, so {name}\u{2019}s report did not \
                     open: is the HRW Bridge extension running, and rebuilt since this \
                     feature? The page is at {at}",
                    ANSWER_WITHIN.as_secs()
                ),
            };
            say(notice, cx);
        })
        .detach();
    }

    /// Ask VS Code to show a page of recorded runs in a tab, at the place a link names, where
    /// what Doug selects can go with his next question in the chat.
    pub(super) fn open_page(&mut self, target: &str, cx: &mut Context<Self>) {
        let folder = self.bridge_folder();
        let seq = next_request();
        let asked = bridge::resolve_page(target).and_then(|(page, place)| {
            request_open_page(&folder, &page, &place, seq)?;
            Ok(page)
        });
        let page = match asked {
            Ok(page) => page,
            Err(why) => {
                self.notice = Some(why);
                return;
            }
        };
        let name = target.split('#').next().unwrap_or_default().to_owned();
        let name = name.rsplit('/').next().unwrap_or_default().to_owned();
        self.notice = Some(format!("Opening {name} in VS Code\u{2026}"));
        cx.spawn(async move |this, cx| {
            let notice = match vscode_answer(&folder, seq, cx).await {
                OpenAck::Opened => format!("{name} is open in a VS Code tab"),
                OpenAck::Failed(why) => format!("VS Code could not open {name}: {why}"),
                OpenAck::Pending => format!(
                    "VS Code did not answer within {} s, so {name} did not open. Is VS Code \
                     running, and reloaded since pages began to open there (Developer: Reload \
                     Window)? A browser can show the page too: {}",
                    ANSWER_WITHIN.as_secs(),
                    page.display()
                ),
            };
            let _ = this.update(cx, |this, cx| {
                this.notice = Some(notice);
                cx.notify();
            });
        })
        .detach();
    }

    /// A run has ended; the report, or a walk, may have been waiting for it.
    pub(super) fn run_ended(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.export_after_run) {
            self.export_report(cx);
        }
        self.walk_run_ended(cx);
    }
}

/// A number for a request to VS Code that no earlier request had: the time, in milliseconds.
fn next_request() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_millis() as u64)
}

/// Wait for VS Code's answer to request `seq`. `Pending` when none came within
/// [`ANSWER_WITHIN`], which the caller says too: nothing would have opened.
async fn vscode_answer(folder: &std::path::Path, seq: u64, cx: &mut gpui::AsyncApp) -> OpenAck {
    let asked = Instant::now();
    loop {
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        let answer = read_open_ack(folder, seq);
        if answer != OpenAck::Pending || asked.elapsed() >= ANSWER_WITHIN {
            return answer;
        }
    }
}
