//! **The conversation, as HRW shows it** (charter Decision 26): the files that carry it, and
//! where each question was asked. No drawing.
//!
//! There is one conversation, the one in VS Code; HRW is a second view of it. So HRW never
//! starts a Claude: it writes a question where that Claude is listening, and draws the
//! answer that Claude writes. Everything is in one folder, `.hrw-bridge/chat/`:
//!
//! | file | written by | what it is |
//! |---|---|---|
//! | `0007.json` | HRW ([`crate::bridge::write_question`]) | question 7, its context, and its [`Place`] |
//! | `0007.md` | Claude | the answer, as Markdown |
//! | `0007.heard` | the listener | question 7 has reached Claude |
//! | `listening` | the listener | touched twice a second while Claude can be reached |
//!
//! The listener is `scripts/hear-question.sh`. **Each file has one writer**, so nothing is
//! ever merged, and **a question is waiting exactly while it has no answer file**: no other
//! record says so, so none can disagree. An answer that is corrected is written again, and
//! the window shows the new one.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The file the listener touches while it listens.
const LISTENING: &str = "listening";
/// How old that file may be before nobody is listening. The listener touches it twice a
/// second; the rest is for a busy machine.
const LISTENING_FOR: Duration = Duration::from_secs(5);
/// How long after a question was heard "Claude is answering" is still believable. A session
/// that ended in the middle of an answer leaves nothing else to tell.
const ANSWERING_FOR: Duration = Duration::from_secs(10 * 60);

// ---- Where a question was asked ----

/// **Where a question was asked**, kept with it so that a click can go back there. It holds
/// what is needed to find the place again and to notice that it is no longer the same place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The place in a few words: `Stop 5 · Plots, t = 39.5 to 47`.
    pub says: String,
    pub model: Option<ModelAt>,
    /// The stage tab's slug (`StageKind::slug`); `None` is the Log.
    pub stage: Option<String>,
    /// The sub-tab's slug.
    pub view: Option<String>,
    /// A replay's step, from 0.
    pub step: Option<usize>,
    pub walk: Option<WalkAt>,
    pub plots: Option<PlotsAt>,
    pub point: Option<Pointed>,
}

/// The model a question was asked about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelAt {
    /// The file it was opened from; `None` for a library model.
    pub file: Option<PathBuf>,
    pub library: Option<String>,
    pub scenario: Option<PathBuf>,
    /// The model compiled, which matters when a file has several.
    pub name: Option<String>,
    /// [`text_key`] of its text then. With another text, the same path or line can hold
    /// something else.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WalkAt {
    pub file: PathBuf,
    /// From 1; `None` at the walk's question.
    pub stop: Option<usize>,
    /// Where that stop was (`CheckedStop::place`): a walk is edited, and its stop 5 may
    /// become another stop.
    pub place: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotsAt {
    pub curves: Vec<String>,
    pub from: f64,
    pub to: f64,
    /// Where the run ended: a run to another time is another run.
    pub run_end: f64,
}

/// What was pointed at, and what the chip calls it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pointed {
    pub says: String,
    pub at: PointAt,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PointAt {
    /// A node of a stage's result, as `bridge::describe_path` writes it.
    Node { stage: String, path: String },
    /// Something in a class opened from a tree.
    Class { name: String },
    /// Text in the model's source: the line it starts on, from 1, and what was selected of
    /// that line.
    Source { line: u32, text: String },
    /// A place on a plotted curve, by its times (equal for one moment).
    Curve { name: String, from: f64, to: f64 },
    /// Text in the chat itself.
    Chat { number: u64 },
    /// What the rest of the place already leads to: a whole stage, the model, or text in a
    /// pane.
    Here,
}

/// What [`Place::stage`] says of the Source tab, which is no stage.
pub const SOURCE_TAB: &str = "source";

impl Place {
    /// The words for a place: the walk's stop if one is open, then the tab, then what the
    /// plots show.
    pub fn describe(
        stop: Option<usize>,
        tab: &str,
        view: Option<&str>,
        plots: Option<(f64, f64)>,
    ) -> String {
        let tab = match (view, plots) {
            (Some(view), Some((from, to))) => {
                let six = crate::compile_report::six_figures;
                format!("{view}, t = {} to {}", six(from), six(to))
            }
            (Some(view), None) => format!("{tab} \u{2192} {view}"),
            (None, _) => tab.to_owned(),
        };
        match stop {
            Some(stop) => format!("Stop {stop} \u{b7} {tab}"),
            None => tab,
        }
    }
}

/// A text's fingerprint, to notice that a model's file has changed.
pub fn text_key(text: &str) -> String {
    crate::walk_writer::fnv(&[text.as_bytes()])
}

// ---- The files ----

/// One question and its answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub number: u64,
    pub question: String,
    /// `None` when the file has none that can be read: there is nowhere to go back to.
    pub place: Option<Place>,
    pub answer: Option<String>,
    /// When the listener took the question to Claude.
    pub heard: Option<SystemTime>,
    /// The answer file's state last taken in, and the state at the last look.
    taken: Option<Stamp>,
    seen: Option<Stamp>,
}

type Stamp = (SystemTime, u64);

/// Whether a question asked now would reach Claude.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claude {
    Listening,
    /// A question has reached it and has no answer yet.
    Answering,
    /// Nobody is listening: a question waits until Doug types `?` in VS Code.
    Away,
}

impl Claude {
    pub fn says(self) -> &'static str {
        match self {
            Self::Listening => "Claude is listening",
            Self::Answering => "Claude is answering\u{2026}",
            Self::Away => "Claude is not listening",
        }
    }
}

/// The conversation's folder, as last looked at.
pub struct Chat {
    pub folder: PathBuf,
    /// In the order they were asked.
    pub turns: Vec<Turn>,
    pub claude: Claude,
}

/// The name of a question's file, or of what belongs to it.
fn file_of(folder: &Path, number: u64, extension: &str) -> PathBuf {
    folder.join(format!("{number:04}.{extension}"))
}

/// The numbers of the questions in `folder`, in order.
fn numbers(folder: &Path) -> Vec<u64> {
    let mut found: Vec<u64> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let question = path.extension()?.to_str()? == "json";
            question.then(|| path.file_stem()?.to_str()?.parse().ok())?
        })
        .collect();
    found.sort_unstable();
    found
}

/// Write a question as the next of the conversation; returns its number. The document is
/// written beside its place and renamed into it, so a reader never meets half of one.
pub fn write_question(folder: &Path, document: &Value) -> std::io::Result<u64> {
    std::fs::create_dir_all(folder)?;
    let number = numbers(folder).last().map_or(1, |last| last + 1);
    let file = file_of(folder, number, "json");
    let partial = file.with_extension("json.tmp");
    std::fs::write(
        &partial,
        serde_json::to_string_pretty(document).unwrap_or_default(),
    )?;
    std::fs::rename(&partial, &file)?;
    Ok(number)
}

/// The questions in `folder` that have no answer yet: number, file, and whether one has
/// reached Claude.
pub fn waiting(folder: &Path) -> Vec<(u64, PathBuf, bool)> {
    numbers(folder)
        .into_iter()
        .filter(|&n| read_answer(&file_of(folder, n, "md")).is_none())
        .map(|n| {
            let heard = file_of(folder, n, "heard").exists();
            (n, file_of(folder, n, "json"), heard)
        })
        .collect()
}

/// Whether a listener is running, by the file it touches.
pub fn is_listening(folder: &Path, now: SystemTime) -> bool {
    written(&folder.join(LISTENING)).is_some_and(|at| within(at, now, LISTENING_FOR))
}

fn read_answer(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    (!text.trim().is_empty()).then_some(text)
}

fn written(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).ok()?.modified().ok()
}

/// Whether `then` is no more than `limit` before `now`. A time a little in the future, from
/// a clock that was set back, counts as now.
fn within(then: SystemTime, now: SystemTime, limit: Duration) -> bool {
    now.duration_since(then).map_or(true, |age| age <= limit)
}

fn read_turn(folder: &Path, number: u64) -> Turn {
    let read = std::fs::read_to_string(file_of(folder, number, "json"))
        .map_err(|e| e.to_string())
        .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()));
    let (question, place) = match read {
        Ok(document) => (
            document["question"].as_str().unwrap_or_default().to_owned(),
            Place::deserialize(&document["place"]).ok(),
        ),
        Err(problem) => (
            format!("(this question could not be read: {problem})"),
            None,
        ),
    };
    Turn {
        number,
        question,
        place,
        answer: None,
        heard: None,
        taken: None,
        seen: None,
    }
}

impl Chat {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            turns: Vec::new(),
            claude: Claude::Away,
        }
    }

    pub fn turn(&self, number: u64) -> Option<&Turn> {
        self.turns.iter().find(|turn| turn.number == number)
    }

    /// Look at the folder again. Returns whether anything a reader sees is different, and
    /// the questions whose answers are new or were changed.
    ///
    /// An answer is taken in once two looks find it the same, so one still being written is
    /// not shown half done.
    pub fn look(&mut self, now: SystemTime) -> (bool, Vec<u64>) {
        let numbers = numbers(&self.folder);
        let mut changed = numbers.len() != self.turns.len();
        self.turns.retain(|turn| numbers.contains(&turn.number));
        for &number in &numbers {
            if self.turn(number).is_none() {
                self.turns.push(read_turn(&self.folder, number));
                changed = true;
            }
        }
        self.turns.sort_by_key(|turn| turn.number);

        let mut answered = Vec::new();
        for turn in &mut self.turns {
            let file = file_of(&self.folder, turn.number, "md");
            let stamp = std::fs::metadata(&file)
                .ok()
                .and_then(|about| Some((about.modified().ok()?, about.len())));
            let settled = turn.seen == stamp;
            turn.seen = stamp;
            if settled && turn.taken != stamp {
                turn.taken = stamp;
                let answer = read_answer(&file);
                if turn.answer != answer {
                    turn.answer = answer;
                    answered.push(turn.number);
                }
            }
            // Read at every look: a question whose listener ended is heard again by the next.
            if turn.answer.is_none() {
                let heard = written(&file_of(&self.folder, turn.number, "heard"));
                changed |= heard != turn.heard;
                turn.heard = heard;
            }
        }
        let claude = self.claude_now(now);
        changed |= claude != self.claude || !answered.is_empty();
        self.claude = claude;
        (changed, answered)
    }

    fn claude_now(&self, now: SystemTime) -> Claude {
        let answering = self.turns.iter().any(|turn| {
            turn.answer.is_none()
                && turn
                    .heard
                    .is_some_and(|heard| within(heard, now, ANSWERING_FOR))
        });
        if answering {
            Claude::Answering
        } else if is_listening(&self.folder, now) {
            Claude::Listening
        } else {
            Claude::Away
        }
    }

    /// What stands where a question's answer will be.
    pub fn waits(&self, turn: &Turn) -> &'static str {
        match (turn.heard.is_some(), self.claude) {
            (true, Claude::Answering) => "Claude is answering\u{2026}",
            (true, _) => {
                "Claude heard this and has not answered. Type ? in the VS Code chat to ask again."
            }
            (false, Claude::Away) => {
                "Claude is not listening. Type ? in the VS Code chat to have this answered."
            }
            (false, _) => "Sent.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("hrw-chat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn place() -> Place {
        Place {
            says: "Stop 5 \u{b7} Plots, t = 39.5 to 47".to_owned(),
            model: Some(ModelAt {
                file: Some("/m/Night.mo".into()),
                name: Some("Night".to_owned()),
                text: Some(text_key("model Night end Night;")),
                ..Default::default()
            }),
            stage: Some("Simulation".to_owned()),
            view: Some("Plots".to_owned()),
            step: None,
            walk: Some(WalkAt {
                file: "/w/walk.json".into(),
                stop: Some(5),
                place: Some("Simulation: x".to_owned()),
            }),
            plots: Some(PlotsAt {
                curves: vec!["x".to_owned()],
                from: 39.5,
                to: 47.0,
                run_end: 50.0,
            }),
            point: Some(Pointed {
                says: "line 20".to_owned(),
                at: PointAt::Source {
                    line: 20,
                    text: "der(n)".to_owned(),
                },
            }),
        }
    }

    /// **A question's whole life, through the files**: asked, heard, half an answer not
    /// shown, the answer shown, and the answer corrected. At each step the window's words
    /// say what is true.
    #[test]
    fn a_question_is_asked_heard_answered_and_corrected() {
        let folder = folder("life");
        let mut chat = Chat::new(folder.clone());
        let now = SystemTime::now();
        assert_eq!(chat.look(now), (false, vec![]), "no folder is no questions");
        assert_eq!(chat.claude, Claude::Away);

        let asked = json!({ "question": "Why two?", "place": place() });
        assert_eq!(write_question(&folder, &asked).expect("written"), 1);
        assert!(chat.look(now).0);
        let turn = chat.turns[0].clone();
        assert_eq!((turn.number, turn.question.as_str()), (1, "Why two?"));
        assert_eq!(turn.place, Some(place()), "the place survives the file");
        assert!(chat.waits(&turn).contains("not listening"));
        assert_eq!(waiting(&folder), [(1, folder.join("0001.json"), false)]);

        std::fs::write(folder.join(LISTENING), "").unwrap();
        let soon = SystemTime::now();
        assert!(chat.look(soon).0);
        assert_eq!(chat.claude, Claude::Listening);
        assert_eq!(chat.waits(&chat.turns[0]), "Sent.");
        assert!(!is_listening(&folder, soon + LISTENING_FOR * 2));

        std::fs::write(folder.join("0001.heard"), "").unwrap();
        assert!(chat.look(soon).0);
        assert_eq!(chat.claude, Claude::Answering);
        assert!(chat.waits(&chat.turns[0]).contains("answering"));
        // A session that died in the middle does not answer for ever.
        chat.look(soon + ANSWERING_FOR * 2);
        assert_eq!(chat.claude, Claude::Away);
        assert!(chat.waits(&chat.turns[0]).contains("ask again"));
        // Another session hears it again.
        let heard = std::fs::File::options()
            .write(true)
            .open(folder.join("0001.heard"))
            .unwrap();
        heard.set_modified(soon + ANSWERING_FOR * 2).unwrap();
        chat.look(soon + ANSWERING_FOR * 2);
        assert_eq!(chat.claude, Claude::Answering);

        let answer = folder.join("0001.md");
        std::fs::write(&answer, "Because").unwrap();
        assert_eq!(chat.look(soon).1, Vec::<u64>::new(), "seen once");
        std::fs::write(&answer, "Because there are two.").unwrap();
        assert_eq!(chat.look(soon).1, Vec::<u64>::new(), "still being written");
        assert_eq!(chat.look(soon), (true, vec![1]));
        assert_eq!(
            chat.turns[0].answer.as_deref(),
            Some("Because there are two.")
        );
        assert!(waiting(&folder).is_empty());
        assert_eq!(
            chat.look(soon),
            (false, vec![]),
            "nothing new, nothing drawn"
        );

        std::fs::write(&answer, "Because there are three.").unwrap();
        chat.look(soon);
        assert_eq!(chat.look(soon).1, [1], "a corrected answer replaces it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Numbers go on from the last one, in another session too; an empty answer file is no
    /// answer; and a question file that does not read is shown as that, not dropped.
    #[test]
    fn questions_are_numbered_and_none_is_lost() {
        let folder = folder("numbers");
        let ask = |text: &str| write_question(&folder, &json!({ "question": text })).unwrap();
        assert_eq!((ask("a"), ask("b")), (1, 2));
        std::fs::write(folder.join("0002.md"), "  \n").unwrap();
        std::fs::write(folder.join("0011.json"), "{ half").unwrap();
        assert_eq!(ask("c"), 12);
        let mut chat = Chat::new(folder.clone());
        chat.look(SystemTime::now());
        chat.look(SystemTime::now());
        let numbers: Vec<u64> = chat.turns.iter().map(|t| t.number).collect();
        assert_eq!(numbers, [1, 2, 11, 12]);
        assert!(chat.turns[2].question.contains("could not be read"));
        assert!(chat.turns.iter().all(|t| t.answer.is_none()));
        assert_eq!(waiting(&folder).len(), 4);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// **The listener script and this module agree about the files**, run for real: it says
    /// it is listening, hears a question, says which and where to answer, and ends.
    #[cfg(unix)]
    #[test]
    fn the_listener_hears_a_question() {
        let folder = folder("listener");
        std::fs::create_dir_all(&folder).unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/hear-question.sh");
        let listener = std::process::Command::new("sh")
            .arg(script)
            .arg(&folder)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("sh runs");
        let started = std::time::Instant::now();
        while !is_listening(&folder, SystemTime::now()) {
            assert!(started.elapsed().as_secs() < 20, "it never listened");
            std::thread::sleep(Duration::from_millis(20));
        }
        let asked = json!({ "question": "Why `two` $HOME?", "place": place() });
        write_question(&folder, &asked).unwrap();
        let said = listener.wait_with_output().expect("it ends");
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        assert!(said.contains("Why `two` $HOME?"), "{said}");
        assert!(said.contains("0001.md"), "where to answer: {said}");
        assert_eq!(waiting(&folder)[0].0, 1);
        assert!(waiting(&folder)[0].2, "marked as heard");
        assert!(
            !is_listening(&folder, SystemTime::now()),
            "and it no longer listens"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_place_says_where_it_is() {
        let plots = Place::describe(Some(5), "Simulation", Some("Plots"), Some((39.5, 47.0)));
        assert_eq!(plots, "Stop 5 \u{b7} Plots, t = 39.5 to 47");
        let sheet = Place::describe(None, "DAE", Some("Equations"), None);
        assert_eq!(sheet, "DAE \u{2192} Equations");
        assert_eq!(Place::describe(None, "Log", None, None), "Log");
    }
}
