//! **An open walk redraws when its file changes** (Doug, 2026-12-27), so a walk is improved
//! the way a document is: he reads a stop, asks in the chat for a change, and the stop
//! changes where he is reading, with no build.
//!
//! Claude edits a *draft* beside the walk's job (`hrw::walk_writer::DRAFT`); the published
//! walk is untouched until Doug asks for it. The window looks at the file a few times a
//! second ([`HrwWindow::watch_walk_file`]). An edit is checked as any walk is before it is
//! shown: **one that does not check is not shown**, the last good version stays, and the
//! panel says why.
//!
//! What an edit changed is marked with a bar beside it, until the next edit.

use std::time::{Duration, SystemTime};

use super::*;
use crate::markdown::{Block, parse};

/// How often the open walk's file is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// One state of a file: which, when it was written, and its length.
pub(super) type Stamp = (PathBuf, SystemTime, u64);

/// Where an open walk stands with its file.
#[derive(Default)]
pub(super) struct Draft {
    /// The state of the file last taken in, whether it was shown or refused.
    taken: Option<Stamp>,
    /// The state seen at the last look. An edit is taken in once two looks agree, so a
    /// file still being written is not read half done.
    seen: Option<Stamp>,
    /// The draft on screen, when it is a draft and not the published walk.
    file: Option<PathBuf>,
    /// Why the last edit is not on screen.
    problem: Option<String>,
    /// The stops the last edit changed, from 0.
    changed: Vec<usize>,
    /// What the walk said before the last edit; `None` before any.
    before: Option<Before>,
}

/// What a walk said: its paragraphs, whatever stop they were in, and its pictures. A
/// paragraph moved to another stop is therefore not marked as new, nor are the stops after
/// one that was inserted.
struct Before {
    blocks: Vec<Block>,
    stops: Vec<CheckedStop>,
}

impl Before {
    fn of(walk: &Walk, stops: &[CheckedStop]) -> Self {
        let opening = walk.opening_markdown();
        let mut blocks: Vec<Block> = opening.iter().flat_map(|text| parse(text)).collect();
        for stop in stops {
            blocks.extend(parse(&stop.prose()));
            blocks.extend(stop.why.iter().flat_map(|text| parse(text)));
            blocks.extend(stop.story.iter().flat_map(|story| parse(&story.prose)));
        }
        Self {
            blocks,
            stops: stops.to_vec(),
        }
    }
}

impl Draft {
    pub(super) fn opened(file: &std::path::Path) -> Self {
        Self {
            taken: stamp(file),
            ..Self::default()
        }
    }

    /// Take the file in again at the next look, if its last edit was refused.
    pub(super) fn try_again(&mut self) {
        if self.problem.is_some() {
            self.taken = None;
        }
    }

    /// Mark the paragraphs of `note` that the last edit wrote.
    pub(super) fn mark(&self, note: Note) -> Note {
        match &self.before {
            Some(before) => note.marked_against(&before.blocks),
            None => note,
        }
    }

    /// Whether the last edit put this stop's figure or diagram there, or changed it.
    pub(super) fn picture_changed(&self, stop: &CheckedStop) -> bool {
        self.before.as_ref().is_some_and(|before| {
            !before
                .stops
                .iter()
                .any(|b| b.figure == stop.figure && b.diagram == stop.diagram)
        })
    }

    /// The panel's line about the draft: that it is one, and what the last edit changed.
    /// `None` for a published walk nothing has changed.
    pub(super) fn line(&self) -> Option<String> {
        let state = match (&self.file, &self.before) {
            (Some(_), _) => "Draft, not published.",
            (None, Some(_)) => "The published walk.",
            (None, None) => return None,
        };
        let numbers: Vec<String> = self.changed.iter().map(|i| (i + 1).to_string()).collect();
        Some(match numbers.len() {
            0 => state.to_owned(),
            1 => format!("{state} Last edit: stop {}", numbers[0]),
            _ => format!("{state} Last edit: stops {}", numbers.join(", ")),
        })
    }

    pub(super) fn problem(&self) -> Option<String> {
        let problem = self.problem.as_ref()?;
        Some(format!(
            "The last edit is not shown, because it does not check: {problem}"
        ))
    }

    /// For `session.json`, where Claude reads whether an edit reached the screen.
    pub(super) fn snapshot(&self) -> Value {
        serde_json::json!({
            "file": self.file.as_ref().map(|f| f.display().to_string()),
            "problem": self.problem,
            "changed": self.changed.iter().map(|i| i + 1).collect::<Vec<_>>(),
        })
    }
}

fn stamp(file: &std::path::Path) -> Option<Stamp> {
    let about = std::fs::metadata(file).ok()?;
    Some((file.to_path_buf(), about.modified().ok()?, about.len()))
}

impl HrwWindow {
    /// Look at the open walk's file for as long as the window is open. The real window starts
    /// this (`HrwWindow::new`); a test that edits a walk starts it itself.
    pub fn watch_walk_file(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update(cx, Self::look_at_walk_file).is_err() {
                    return; // the window has closed
                }
            }
        })
        .detach();
    }

    /// Take in the open walk's file if it has changed and is done being written.
    fn look_at_walk_file(&mut self, cx: &mut Context<Self>) {
        self.look_at_contents(cx);
        let bridge = self.bridge_folder();
        let Some(walking) = &mut self.walking else {
            return;
        };
        // A walk still waiting for its compile or its run has nothing to fall back to:
        // the edit is taken in once the walk has been checked.
        if matches!(walking.state, WalkState::Waiting(_)) {
            return;
        }
        let file = hrw::walk_writer::live_file(&bridge, &walking.file);
        // `None` for a moment while a walk is being published.
        let Some(now) = stamp(&file) else {
            return;
        };
        let settled = walking.draft.seen.replace(now.clone()).as_ref() == Some(&now);
        if !settled || walking.draft.taken.as_ref() == Some(&now) {
            return;
        }
        walking.draft.taken = Some(now);
        let is_draft = file != walking.file;
        let edited = read_walk(&file).and_then(|walk| self.check_edited(walk));
        match edited {
            Ok(edited) => self.show_edited(edited, is_draft.then_some(file), cx),
            Err(problem) => {
                hrw::diagnostics::record_action("walk-edit-refused", problem.clone());
                if let Some(walking) = &mut self.walking {
                    walking.draft.problem = Some(problem);
                }
                cx.notify();
            }
        }
    }

    /// Check an edited walk against the compile and run on screen, as `check_walk` does.
    fn check_edited(&self, mut walk: Walk) -> Result<Edited, String> {
        // The run it is about is the open walk's: a written walk names none itself.
        if walk.t_end.is_none() {
            walk.t_end = self.walking.as_ref().and_then(|w| w.walk.t_end);
        }
        // A walk about something else is refused before its stops are checked, as it is when
        // it is opened: its places may happen to resolve here too.
        if let Some(walking) = &self.walking {
            if walking.recording.is_some() && !walking.recording_shown {
                return Err("the co-simulation it is about is not on screen".to_owned());
            }
            if let Some(open) = self.session.compiled.as_ref().map(|c| c.name())
                && let Some(refusal) =
                    hrw::walk_writer::fit(&walking.file, &open, None, None).refusal(&open)
            {
                return Err(refusal);
            }
        }
        let page = self.session.page.as_ref().ok_or("nothing is compiled")?;
        let null = Value::Null;
        let run = match &self.session.run {
            Run::Done(run) => run,
            _ => &null,
        };
        let stops = check_walk(page, run, &walk, ProseForm::Markdown)?;
        let moments = check_moments(run, &walk).map_err(|problems| problems.join("; "))?;
        Ok(Edited {
            walk,
            stops,
            moments,
        })
    }

    /// Put a checked edit on screen, leaving the reader where they are: at the same stop,
    /// scrolled to the same height, and with the stages and plots untouched unless the
    /// stop's own place was changed.
    fn show_edited(&mut self, edited: Edited, draft: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(walking) = &mut self.walking else {
            return;
        };
        let before = Before::of(&walking.walk, walking.stops());
        let was = walking.at.and_then(|i| before.stops.get(i)).cloned();
        let stops = edited.stops;
        // The same stop is the one that reads the same, wherever it is now; else the one
        // in its place. A walk that lost its last stops goes back to its question.
        let at = walking.at.and_then(|i| {
            let same = stops.iter().position(|stop| Some(stop) == was.as_ref());
            same.or((i < stops.len()).then_some(i))
        });
        walking.draft.changed = (0..stops.len())
            .filter(|&i| !before.stops.contains(&stops[i]))
            .collect();
        walking.draft.before = Some(before);
        walking.draft.file = draft;
        walking.draft.problem = None;
        walking.walk = edited.walk;
        walking.moments = edited.moments;
        let now = at.map(|i| stops[i].clone());
        walking.state = WalkState::Ready(stops);
        walking.at = at;
        let scrolled = walking.scroll.offset();
        let film = walking.film.clone();
        self.mark_moments(cx);
        if now != was {
            // It was selected in a text that is no longer there.
            Selection::clear(cx);
        }
        let moved = match (&was, &now) {
            (Some(was), Some(now)) => !was.same_place(now),
            (was, now) => was.is_some() != now.is_some(),
        };
        if moved {
            self.show_walk_stop(at, cx);
        } else {
            self.walk_notes(now.as_ref(), cx);
        }
        let same_film = now.as_ref().map(|s| &s.figure) == was.as_ref().map(|s| &s.figure);
        if let Some(walking) = &mut self.walking {
            walking.scroll.set_offset(scrolled);
            // A film the edit left alone goes on from where it is.
            if same_film {
                walking.film = film;
            }
        }
        // An action, so `session.json` says at once that the edit is on screen.
        hrw::diagnostics::record_action("walk-edited", "the open walk's file changed".to_owned());
        cx.notify();
    }
}

/// An edited walk that checked.
struct Edited {
    walk: Walk,
    stops: Vec<CheckedStop>,
    moments: Vec<CheckedMoment>,
}
