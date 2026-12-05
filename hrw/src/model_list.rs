//! **The models HRW can open**, and the two ways of choosing one: File → Open… (a native
//! file dialog) and File → Open library model… (a window over the MSL corpus).
//!
//! Three sources: curated `specimens/`, scratch `.hrw-bridge/specimens/`, and the MSL
//! corpus. **Until 2026-12-04 this was the left panel's model list**, holding a fixed
//! third of the panel's height; Doug replaced it with "a regular file dialog" and the
//! library window. The scanned files stay, because `hrw://load/<name>` resolves names
//! through them (`App::find_specimen`).
//!
//! The corpus is however many rows `docs/reports/msl-survey.csv` holds, and that number
//! moves: it was 2,626 until 2026-11-06 and is 2,791 after the MSL root list was
//! consolidated. Nothing here should spell it.
//!
//! # The pane reports; `App` acts
//!
//! Loading a model resets stages, the log, the Question Bar and the source view, none of
//! which this module owns, so [`ModelListState::library_window_ui`] and
//! [`ModelListState::poll_open_dialog`] return what was chosen and `App` opens it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui;

use crate::app::{DEFAULT_SPECIMEN_DIR, SCRATCH_POLL_INTERVAL};
use crate::{bridge, survey};

/// Everything HRW knows about the models it can open, and the state of choosing one.
///
/// # Why a struct rather than fields on `App`
///
/// The pane holds its own world and reports what the reader chose (`docs/ui-pause-plan.md`),
/// which is also why the file dialog's channel and the library window's flag live here:
/// both are part of choosing a model, and `App`'s field count is ratcheted.
pub(crate) struct ModelListState {
    /// Directory scanned for curated `.mo` specimens.
    pub(crate) dir: String,
    /// Every specimen found, scratch first, then curated.
    pub(crate) files: Vec<PathBuf>,
    /// Which entries of [`Self::files`] came from the gitignored scratch
    /// directory (ideas #42). A set rather than a flag on the path, so `files`
    /// stays a plain `Vec<PathBuf>` everything else can use.
    pub(crate) scratch: HashSet<PathBuf>,
    /// Scratch specimens skipped because a curated specimen owns the name.
    /// Reported rather than silently resolved: loading a different model than
    /// the name says would have Claude reason confidently about source Doug is
    /// not looking at.
    pub(crate) shadowed: Vec<String>,
    /// The scratch files the last poll found, accepted or shadowed: a poll rescans only
    /// when this set changes.
    pub(crate) scratch_seen: HashSet<PathBuf>,
    /// Why the scan failed, if it did.
    pub(crate) scan_error: Option<String>,
    /// The MSL corpus, read from the survey on first use.
    ///
    /// **The survey is the corpus definition** — the same rule `fidelity_msl`
    /// follows. Re-enumerating models from the session would be a second
    /// definition of "which models exist", and the two would drift the moment
    /// MSL moved.
    pub(crate) corpus: Option<Vec<survey::SurveyRow>>,
    /// The library window's filter text.
    pub(crate) filter: String,
    /// When the scratch directory was last polled.
    pub(crate) polled_at: Option<std::time::Instant>,
    /// Whether File → Open library model…'s window is open (egui's
    /// `Window::open(&mut bool)` pattern).
    pub(crate) library_open: bool,
    /// The file dialog in flight, if any: it runs on its own thread, because a native
    /// dialog blocks and the egui loop must not, and sends the chosen path (or `None`
    /// for a cancel) here.
    pub(crate) open_dialog: Option<mpsc::Receiver<Option<PathBuf>>>,
}

impl ModelListState {
    /// Re-read the specimen directory and the scratch directory, rebuilding the file
    /// list. Called at startup and when the user changes the directory in Settings.
    pub(crate) fn rescan(&mut self) {
        self.files.clear();
        self.scratch.clear();
        self.shadowed.clear();
        self.scan_error = None;
        match std::fs::read_dir(&self.dir) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("mo") {
                        self.files.push(path);
                    }
                }
                self.files.sort();
            }
            Err(e) => self.scan_error = Some(format!("{}: {e}", self.dir)),
        }

        // Scratch specimens Claude wrote to answer a question (ideas #42). Appended
        // after the curated corpus and **never allowed to shadow it**: a name
        // collision would silently load a different model than the one Doug named,
        // and Claude would then reason confidently about source Doug is not looking
        // at. That is the "makes Claude guess" failure, so the collision is reported
        // and the scratch file is skipped rather than winning or losing quietly.
        let curated: HashSet<String> = self
            .files
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
            .collect();
        let mut scratch = Vec::new();
        for path in bridge::scratch_specimens() {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if curated.contains(name) {
                self.shadowed.push(name.to_owned());
                continue;
            }
            self.scratch.insert(path.clone());
            scratch.push(path);
        }
        // **Scratch first** (Doug, 2026-07-29), when this was a list on screen: the
        // just-written probe is the one most likely to be wanted next.
        //
        // Safe to reorder because a scratch name colliding with a curated one is
        // skipped above, so `files` never holds two entries with the same file name and
        // `find_specimen`'s first-match cannot become ambiguous.
        scratch.extend(std::mem::take(&mut self.files));
        self.files = scratch;
    }

    /// Re-scan when the set of scratch specimens changes.
    ///
    /// Cheaper than it looks: a `read_dir` of a directory that is usually empty, at
    /// most once per [`SCRATCH_POLL_INTERVAL`]. A full `rescan()` only runs when the
    /// *set of paths* actually differs, so the per-file `// purpose:` reads are not
    /// repeated for an unchanged directory.
    ///
    /// Returns whether it rescanned, so the caller can report a scan problem
    /// (a failed read, a scratch name shadowing a curated one) that the list used to
    /// print. Called every frame by `App` since the list went (2026-12-04), because
    /// `hrw://load/<name>` resolves scratch specimens through [`Self::files`].
    pub(crate) fn poll_scratch_specimens(&mut self) -> bool {
        let due = self
            .polled_at
            .is_none_or(|last| last.elapsed() >= SCRATCH_POLL_INTERVAL);
        if !due {
            return false;
        }
        self.polled_at = Some(std::time::Instant::now());

        let found: HashSet<PathBuf> = bridge::scratch_specimens().into_iter().collect();
        // Compare against the set the last poll found, accepted or shadowed, so a scratch
        // file appearing under a curated name triggers one rescan (and is reported)
        // rather than none — or one per poll, which comparing against the accepted set
        // alone did: a shadowed file is never accepted, so every poll rescanned and,
        // since the list went, posted its notice again.
        if found != self.scratch_seen {
            self.scratch_seen = found;
            self.rescan();
            return true;
        }
        false
    }

    /// The corpus rows, read from the survey on first use.
    ///
    /// Returns an empty slice when the survey has not been generated — a fresh
    /// clone has no `docs/reports/msl-survey.csv` until someone runs the survey,
    /// and the list should degrade to curated specimens rather than error.
    pub(crate) fn corpus_rows(&mut self) -> &[survey::SurveyRow] {
        self.corpus.get_or_insert_with(|| {
            let path = crate::manifest_path!("docs", "reports", "msl-survey.csv");
            std::fs::read_to_string(path)
                .map(|t| survey::parse_csv(&t))
                .unwrap_or_default()
        })
    }

    /// **File → Open…**: show the native file dialog for a `.mo` file, starting in the
    /// specimen directory, on a thread of its own. A second request while one is open
    /// does nothing.
    pub(crate) fn start_open_dialog(&mut self, ctx: &egui::Context) {
        if self.open_dialog.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let start = std::fs::canonicalize(&self.dir).unwrap_or_else(|_| PathBuf::from(&self.dir));
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("hrw-open-dialog".to_owned())
            .spawn(move || {
                let chosen = rfd::FileDialog::new()
                    .set_title("Open a Modelica model")
                    .add_filter("Modelica", &["mo"])
                    .set_directory(start)
                    .pick_file();
                let _ = tx.send(chosen);
                // Wake the UI, which may be idle behind the dialog.
                ctx.request_repaint();
            });
        if spawned.is_ok() {
            self.open_dialog = Some(rx);
        }
    }

    /// The file the dialog returned, once it has: `Some(path)` to open, `None` while it
    /// is still open or after a cancel.
    pub(crate) fn poll_open_dialog(&mut self) -> Option<PathBuf> {
        let rx = self.open_dialog.as_ref()?;
        match rx.try_recv() {
            Ok(chosen) => {
                self.open_dialog = None;
                chosen
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.open_dialog = None;
                None
            }
        }
    }

    /// **File → Open library model…**: a window over the MSL corpus, filtered by name or
    /// survey outcome. Returns the qualified name the reader chose, and closes itself.
    ///
    /// `selected` is the model loaded now, which a library model holds as its qualified
    /// name, so its row is marked.
    pub(crate) fn library_window_ui(
        &mut self,
        ctx: &egui::Context,
        selected: Option<&Path>,
    ) -> Option<String> {
        if !self.library_open {
            return None;
        }
        let mut open = self.library_open;
        let mut chosen: Option<String> = None;
        egui::Window::new(crate::app::FloatingWindow::OpenLibrary.title())
            .open(&mut open)
            .default_size([520.0, 560.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("\u{1f50d}");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("filter by name or outcome")
                            .desired_width(f32::INFINITY),
                    );
                });
                let filter = self.filter.trim().to_owned();
                let rows = self.corpus_rows();
                let total = rows.len();
                if total == 0 {
                    // A fresh clone has no survey until someone runs it; say so rather
                    // than show an empty window.
                    ui.weak(
                        "No MSL survey found (docs/reports/msl-survey.csv), so there is \
                         no corpus to list. Run examples/survey_msl to make one.",
                    );
                    return;
                }
                let hits: Vec<(String, String)> = rows
                    .iter()
                    .filter(|r| survey::matches_filter(r, &filter))
                    .map(|r| (r.name.clone(), r.outcome.clone()))
                    .collect();
                ui.weak(if filter.is_empty() {
                    format!("{total} models in the MSL corpus")
                } else {
                    format!("{} of {total} models", hits.len())
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("library_models")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        if hits.is_empty() {
                            ui.weak("no match");
                        }
                        for (name, outcome) in hits.iter().take(survey::MAX_LISTED) {
                            let is_sel = selected.is_some_and(|p| p.as_os_str() == name.as_str());
                            // The qualified name in full: in a window there is room, and
                            // the package path is what tells two `Example`s apart.
                            if ui
                                .selectable_label(is_sel, name)
                                .on_hover_text(format!("survey outcome: {outcome}"))
                                .clicked()
                            {
                                chosen = Some(name.clone());
                            }
                        }
                        // **No silent caps.** A truncated list that does not say so
                        // reads as "that is all there is".
                        if hits.len() > survey::MAX_LISTED {
                            ui.weak(format!(
                                "\u{2026} and {} more \u{2014} narrow the filter",
                                hits.len() - survey::MAX_LISTED,
                            ));
                        }
                    });
            });
        self.library_open = open && chosen.is_none();
        chosen
    }
}

impl Default for ModelListState {
    fn default() -> Self {
        Self {
            // The only field with a meaningful default; the rest are empty.
            dir: DEFAULT_SPECIMEN_DIR.to_owned(),
            files: Vec::new(),
            scratch: HashSet::new(),
            shadowed: Vec::new(),
            scratch_seen: HashSet::new(),
            scan_error: None,
            corpus: None,
            filter: String::new(),
            polled_at: None,
            library_open: false,
            open_dialog: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn row(name: &str, outcome: &str) -> survey::SurveyRow {
        survey::SurveyRow {
            name: name.to_owned(),
            outcome: outcome.to_owned(),
            ..Default::default()
        }
    }

    /// **The library window lists the corpus, filters it, and reports the model
    /// clicked**, closing itself; the caller opens it.
    #[test]
    fn the_library_window_reports_the_model_chosen() {
        let state = ModelListState {
            corpus: Some(vec![
                row(
                    "Modelica.Electrical.Analog.Examples.ChuaCircuit",
                    "simulated",
                ),
                row("Modelica.Mechanics.Rotational.Examples.First", "simulated"),
            ]),
            library_open: true,
            ..Default::default()
        };
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(900.0, 800.0))
            .build_ui_state(
                |ui, (s, chosen): &mut (ModelListState, Option<String>)| {
                    if let Some(name) = s.library_window_ui(ui.ctx(), None) {
                        *chosen = Some(name);
                    }
                },
                (state, None),
            );
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("2 models in the MSL corpus")
                .is_some()
        );
        h.get_by_label("Modelica.Mechanics.Rotational.Examples.First")
            .click();
        h.run_steps(2);
        assert_eq!(
            h.state().1.as_deref(),
            Some("Modelica.Mechanics.Rotational.Examples.First"),
        );
        assert!(
            !h.state().0.library_open,
            "choosing a model closes the window"
        );
    }

    /// **With no survey the window says why it is empty**, rather than drawing a blank
    /// list that reads as "the MSL has no models".
    #[test]
    fn the_library_window_says_when_there_is_no_survey() {
        let state = ModelListState {
            corpus: Some(Vec::new()),
            library_open: true,
            ..Default::default()
        };
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(900.0, 800.0))
            .build_ui_state(
                |ui, s: &mut ModelListState| {
                    s.library_window_ui(ui.ctx(), None);
                },
                state,
            );
        h.run_steps(2);
        assert!(h.query_by_label_contains("No MSL survey found").is_some());
    }

    /// **File → Open…'s answer is taken once, and every way the dialog ends closes it**:
    /// nothing while it is open, the path when one is chosen, nothing after a cancel or
    /// a dialog thread that died — and in each finished case the channel is dropped, so
    /// a later poll cannot open a stale answer.
    #[test]
    fn the_open_dialog_is_polled_once_and_closed_however_it_ends() {
        let mut state = ModelListState::default();
        assert_eq!(state.poll_open_dialog(), None, "no dialog, nothing to open");

        let (tx, rx) = mpsc::channel();
        state.open_dialog = Some(rx);
        assert_eq!(state.poll_open_dialog(), None, "still open");
        assert!(state.open_dialog.is_some());
        tx.send(Some(PathBuf::from("M.mo"))).unwrap();
        assert_eq!(state.poll_open_dialog(), Some(PathBuf::from("M.mo")));
        assert!(state.open_dialog.is_none(), "taken once");

        let (tx, rx) = mpsc::channel();
        state.open_dialog = Some(rx);
        tx.send(None).unwrap();
        assert_eq!(state.poll_open_dialog(), None, "cancelled");
        assert!(state.open_dialog.is_none());

        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        state.open_dialog = Some(rx);
        drop(tx);
        assert_eq!(state.poll_open_dialog(), None, "the dialog thread died");
        assert!(state.open_dialog.is_none());
    }
}
