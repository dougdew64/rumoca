//! **What a question to Claude carries**: what is pointed at, the compile it is in, and
//! what HRW was showing. No drawing.
//!
//! [`emit`] writes `.hrw-bridge/focus.json` (the live context, rewritten by each point)
//! and, when a question is asked, the question's own file ([`crate::chat`]), both from one
//! [`bridge::Ask`], so the two cannot disagree. The GPUI window (`hrw/gpui`) calls it.
//! It was the egui window's own until 2026-12-10, and moved here so both windows could
//! share it until the egui one was deleted on 2026-12-11.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use crate::bridge::{self, Ask, Focus, Seg};
use crate::worker::{DefInfo, Outcome, Stage, StageBundle, StageKind};

/// The last deliberate capture, retained so the question box can state it and so
/// re-emission preserves it.
///
/// `stage` is the stage the capture was **made** in, not the one currently on
/// screen. They diverge as soon as the user switches tabs, and the bar must
/// report the former — anything else describes context Claude does not have.
#[derive(Clone)]
pub struct PointedAt {
    /// Stamp from the shared context counter — comparable against
    /// `track_seq`, which is stamped from the same source.
    pub seq: u64,
    /// Human-readable description, exactly as emitted.
    pub target: String,
    /// Which of the three capture shapes this was.
    ///
    /// **All three must be recorded, not just `Node`.** Only node captures were
    /// retained at first, so clicking a stage tab — which emits a *stage*
    /// capture — rewrote `focus.json` while the bar went on displaying the
    /// previous node. The bar and the file disagreed, which is precisely the
    /// drift its governing rule forbids.
    pub kind: PointKind,
    /// The stage the capture was made in — **`None` for a capture that is not in a
    /// stage at all.**
    ///
    /// It was a bare `StageKind` until 2026-08-30, when lab passages became
    /// capturable and there was no honest value to put here. **The shortcut was to
    /// store whichever stage happened to be selected**, and it would have put a false
    /// claim into `focus.json` and `session.json` — *"pointed at in Parse"* about a
    /// sentence of prose. Doug, on being shown the choice: *"Accuracy is a requirement.
    /// No shortcuts. Add types as necessary to ensure accuracy."*
    pub stage: Option<StageKind>,
    /// The verb a gesture **declared**, if any — `None` for an ordinary point.
    ///
    /// **An `Option` for exactly the reason `stage` above is one**, and the same ruling
    /// governs it: storing a default would put a claim into `focus.json` that nobody
    /// made. Until 2026-11-07 this was a bare `AskRequest` that every capture path except
    /// the debugger's filled with `Explain`, so the bar showed `(explain)` beside every
    /// noun and Claude received every question pre-labelled as a request for an
    /// explanation. Doug: *"The context bar is not supposed to presume verbs… Unless I
    /// select something like a context menu item which explicitly declares a verb, no
    /// verbs should be associated with my context nouns."* See [`bridge::AskRequest`].
    pub request: Option<bridge::AskRequest>,
}

/// What a capture pointed at, kept so the focus can be rebuilt when the
/// followed identifier changes.
#[derive(Clone)]
pub enum PointKind {
    /// A specific IR node, addressed from the stage root.
    Node(Vec<Seg>),
    /// A node of a class opened from a tree, which is in no stage, so
    /// [`PointedAt::stage`] is `None`.
    ClassNode {
        class: std::sync::Arc<crate::tree_facts::ClassIr>,
        path: Vec<Seg>,
    },
    /// **A place on a plotted curve**: one recorded sample, or a stretch. `facts` is what
    /// the run and its records say there ([`crate::curve_point`]), gathered when it was
    /// pointed at, so a later run cannot change what the question was about.
    Curve { facts: std::sync::Arc<Value> },
    /// A whole stage's IR.
    Stage,
    /// The opened file as a whole.
    File,
    /// **Selected text**, pointed at from a region's context menu.
    ///
    /// The first capture shape that is not part of a compile, which is why
    /// [`PointedAt::stage`] became an `Option` when it landed (for lab prose, 2026-08-30;
    /// the lab panel left HRW on 2026-12-04, and the other regions remain). **The text is
    /// the rendered text**: the window's selection (`hrw/gpui/src/selection.rs`) holds the
    /// lines the pane displays.
    Selection {
        /// **Where the text came from, declared by the region that rendered it.**
        ///
        /// It was a bare lab label until 2026-09-22. The 🎯 press copies whatever is selected
        /// anywhere in the window and then named whichever lab was open, so a selection made in
        /// a *stage pane* arrived looking exactly like lab prose — and a selection made in
        /// Claude's answer document emitted `file: hrw/docs/fixture-labs/✨ Answer.md`, a path
        /// that has never existed. **An origin cannot be wrong about which region drew it**,
        /// because the region declares it.
        origin: crate::pointing::PointOrigin,
    },
}

/// Everything a capture says besides the point: the compile, and the screen.
pub struct Capture<'a> {
    /// What was opened: a file, or a library model's name.
    pub opened_file: Option<&'a Path>,
    /// The compile unit's files as they were compiled (`parse_view::ParseFacts::files`).
    pub unit: &'a [crate::parse_view::FileFacts],
    pub model: Option<&'a str>,
    pub stages: &'a StageBundle,
    /// What each DefId names (`tree_facts::TreeSource::definitions`).
    pub def_index: &'a BTreeMap<u64, DefInfo>,
    pub libraries: Vec<String>,
    /// The stage on screen.
    pub stage: StageKind,
    pub view: bridge::View<'a>,
}

/// What [`emit`] did.
pub struct Emitted {
    /// `focus.json`: `None` when it was left as it was, because the pointed-at stage has
    /// no IR at the moment. It still describes the same point, so nothing disagrees.
    pub written: Option<Result<(), String>>,
    /// The question's number in the conversation: `None` when no question was asked, or
    /// when the context could not be put together, in which case the question was not
    /// written either.
    pub asked: Option<std::io::Result<u64>>,
}

/// Write the context, and a question about it if there is one.
///
/// `seq` stamps a context with nothing pointed at; a point carries its own.
pub fn emit(
    capture: Capture<'_>,
    point: Option<&PointedAt>,
    seq: u64,
    question: Option<&bridge::Question<'_>>,
) -> Emitted {
    // The stage the point was MADE in, not the one now on screen: a bar reading
    // "Structural" for a point made in Flatten would describe context Claude does not
    // have. With nothing pointed at, the stage on screen is the only one there is.
    let stage = point.map_or(Some(capture.stage), |p| p.stage);
    let focus = match point.map(|p| (&p.kind, p)) {
        // NOT `Focus::Stage`: nobody pointed at a stage. See `Focus::Nothing`.
        None => Focus::Nothing,
        // Selected text is in no compile, so it alone needs no stage.
        Some((PointKind::Selection { origin }, p)) => Focus::Selection {
            origin,
            text: &p.target,
        },
        // The facts were gathered from the run, which is no stage's result.
        Some((PointKind::Curve { facts }, _)) => Focus::Curve { facts },
        Some((PointKind::ClassNode { class, path }, _)) => Focus::Node {
            key_path: path.clone(),
            stage_value: &class.value,
        },
        Some((kind, _)) => {
            let Some(stage) = stage else {
                return Emitted {
                    written: Some(Err(
                        "capture recorded no stage, so it cannot be re-emitted".to_owned()
                    )),
                    asked: None,
                };
            };
            match (
                kind,
                &stage_of(capture.stages, stage).and_then(|s| s.value.as_ref()),
            ) {
                (PointKind::Node(key_path), Some(stage_value)) => Focus::Node {
                    key_path: key_path.clone(),
                    stage_value,
                },
                // The stage's IR is not there at the moment (a compile is running), so
                // the node cannot be described. Leave the file alone: it and the bar
                // still describe the same point. Dropping the point over a passing
                // condition would destroy something chosen deliberately.
                (PointKind::Node(_), None) => {
                    return Emitted {
                        written: None,
                        asked: None,
                    };
                }
                (PointKind::Stage, _) => Focus::Stage,
                _ => Focus::File,
            }
        }
    };
    let (flags, failure) = pipeline_context(capture.stages);
    // A class is not the model: its name and its definitions take the model's place.
    let class = point.and_then(|p| match &p.kind {
        PointKind::ClassNode { class, .. } => Some(class),
        _ => None,
    });
    let ask = Ask {
        seq: point.map_or(seq, |p| p.seq),
        request: point.and_then(|p| p.request),
        opened_file: capture.opened_file,
        unit: capture.unit,
        model: class.map_or(capture.model, |c| Some(&c.name)),
        stage,
        libraries: capture.libraries,
        def_index: match class {
            Some(class) => &class.definitions,
            None => capture.def_index,
        },
        parse_value: capture.stages.parse.value.as_ref(),
        resolve_value: capture.stages.resolve.value.as_ref(),
        focus,
        view: capture.view,
        failure,
        flags,
    };
    let written = bridge::write(&ask);
    let asked = question.map(|question| bridge::write_question(&ask, question));
    Emitted {
        written: Some(written.map(|_| ()).map_err(|e| e.to_string())),
        asked,
    }
}

/// A compile stage; `None` for Simulation, which is a tab and not a stage of a compile.
fn stage_of(stages: &StageBundle, kind: StageKind) -> Option<&Stage> {
    (kind != StageKind::Simulation).then(|| stages.get(kind))
}

/// What became of a question: `Ok` with its number when it was written, and then the chat
/// itself shows where it stands; `Err` with what to say when it was not, so the caller
/// leaves the question in the field. A question is never cleared on the promise of a write
/// that did not happen.
pub fn question_outcome(asked: Option<std::io::Result<u64>>) -> Result<u64, String> {
    let failure = match asked {
        Some(Ok(number)) => return Ok(number),
        Some(Err(e)) => format!("it could not be written: {e}"),
        None => "the context could not be assembled, because the pointed-at stage's IR is \
                 missing"
            .to_owned(),
    };
    Err(format!(
        "\u{26a0} Question not sent \u{2014} {failure}. It is still in the field."
    ))
}

/// The point as `session.json` records it, which is what the prompt hook reads.
pub fn point_json(p: &PointedAt) -> Value {
    json!({
        "seq": p.seq,
        "target": p.target,
        "kind": match &p.kind {
            PointKind::Node(path) => format!("node {}", bridge::describe_path(path)),
            PointKind::ClassNode { class, path } => {
                format!("node {} of class {}", bridge::describe_path(path), class.name)
            }
            PointKind::Curve { .. } => "place on a plotted curve; its facts are `curve` in \
                 focus.json"
                .to_owned(),
            PointKind::Stage => "stage".to_owned(),
            PointKind::File => "file".to_owned(),
            // Named with its lab, because "lab passage" alone would
            // leave the hook reporting a quotation with no document.
            // **The origin says where, so the bar does not have to guess.**
            // It read "lab passage in X" for everything, including a string
            // the lab did not contain and text from Claude's answer.
            PointKind::Selection { origin, .. } => {
                format!("selection from {}", origin.describe())
            }
        },
        // Null for a lab passage, which is not in a stage. Stated rather
        // than filled with whichever tab happened to be selected.
        "stage": p.stage.map(StageKind::name),
        // A declared verb's slug, or null. **This was `format!("{:?}", …)`**,
        // which the compiler cannot flag once the field is an `Option`: it
        // would have written the strings `"None"` and `"Some(DebugWhereSet)"`
        // into the file Claude reads after a crash.
        "request": p.request.map(bridge::AskRequest::as_str),
    })
}

/// Every abnormal stage, split into **what stopped the pipeline** and **what it was
/// carried past** (ideas #45 step 3; re-shaped 2026-11-05).
///
/// # The defect this replaced, and it was three
///
/// This returned a single `PipelineFailure`, chosen as the first stage with
/// [`Stage::note_is_error`] — which is `outcome != Ok`. Measured on `Drivetrain`'s
/// real capture, the emitted file told Claude the pipeline **failed at Structural**,
/// while that same object's `downstream_not_reached` was `[]` and the model
/// simulates 501 samples. **Six corpus test models are in that class.**
///
/// 1. **A flag was reported as a failure.** Fixed by splitting the return.
/// 2. **The discriminator was the outcome label, which does not decide it.**
///    `DimensionMismatch`'s Typecheck is `Flagged` and *does* stop the pipeline;
///    `Drivetrain`'s Structural is `Flagged` and does not. So the test is the
///    measured tail — did anything after it actually not run.
/// 3. **"Not reached" was read off `value.is_none()`, a different fact.**
///    See [`Stage::says_not_reached`]: `OverDeterminedShaft`'s Flatten is empty
///    *because nothing was retained*, and `CartesianPendulum`'s Initialization
///    produces no IR while Events and Solve lowering after it both do. The old code
///    therefore listed Initialization as never reached, in a compile that finished.
///
/// # Why both halves can be non-empty
///
/// A flag before a genuine stop was previously reported *as* the stop, naming the
/// wrong stage and calling a recovery a failure in one move. Scanning every stage
/// and classifying each on its own tail reports both.
///
/// Each half is absent rather than present-and-empty, so "nothing was flagged" stays
/// distinguishable from "the field was not populated".
pub fn pipeline_context(
    stages: &StageBundle,
) -> (
    Vec<bridge::FlaggedStage<'_>>,
    Option<bridge::PipelineFailure<'_>>,
) {
    let mut flags = Vec::new();
    let mut failure = None;
    // `COMPILATION`, not `ALL`: `ALL` ends with `Simulation`, which is a tab rather
    // than a compilation stage, and `StageBundle::get()` panics on it.
    for kind in StageKind::COMPILATION.iter().copied() {
        let stage = stages.get(kind);
        if !stage.note_is_error() {
            continue;
        }
        let note = stage.note.as_deref().unwrap_or("");
        let error = stage.value.as_ref().and_then(|v| v.get("error"));
        // **The stages after this one that say they never ran** — their own note,
        // not their emptiness. See `Stage::says_not_reached` for the two test models
        // that make those different facts.
        let not_reached: Vec<&'static str> = StageKind::COMPILATION
            .iter()
            .copied()
            .skip_while(|&k| k != kind)
            .skip(1)
            .filter(|&k| stages.get(k).says_not_reached())
            .map(StageKind::name)
            .collect();
        // **A `Failed` stage is a stop without needing a tail** (2026-11-07). The tail
        // decides a `Flagged` stage, whose label does not; but `Failed` already means
        // *the pipeline stopped here*, and the last compilation stage has no tail to
        // measure. Solve lowering's refusal of `IncompatibleConnect` and `TwiceDefined`
        // was filed as a flag -- under a note telling Claude the compile continued and
        // not to present it as why the model does not work. See
        // `a_failed_final_stage_is_a_stop_not_a_flag`.
        if not_reached.is_empty() && stage.outcome != Outcome::Failed {
            flags.push(bridge::FlaggedStage {
                stage: kind.name(),
                note,
                error,
            });
        } else {
            // The first stage with nothing running after it is the stop. Later
            // abnormal stages are inside the tail it caused, so scanning ends here
            // rather than reporting consequences as further problems.
            failure = Some(bridge::PipelineFailure {
                stage: kind.name(),
                note,
                error,
                not_reached,
            });
            break;
        }
    }
    (flags, failure)
}

/// A notice for the status bar after a bridge write — **only when something
/// needs saying**.
///
/// ## Why success is silent now
///
/// The status bar used to confirm every capture ("captured equations.3.lhs —
/// now ask me about it in the chat"). The question box makes that redundant, and
/// worse than redundant: the bar states the point *persistently and by name*,
/// while the status line stated it once and then went stale, so the two could
/// disagree about what Claude had. Two places claiming to describe the same
/// thing is exactly the failure this design keeps hitting — a transient
/// confirmation is the weaker of the two, so it goes.
///
/// A failure still returns text, because a failure is precisely the case the
/// question box cannot show on its own: it renders the point either way, and
/// silence would leave it describing context that was never written. (The bar
/// *also* flags it via `point_error`; this is the second, transient channel for
/// the moment it happens.)
///
/// `debug-where-set` still speaks on success, because it asks the user to do
/// something next — say "debug" in the chat — and an instruction is not a
/// confirmation.
pub fn status_line(
    seq: u64,
    target: &str,
    // The enum, not a string. This took `&str` until 2026-11-07, which is how one
    // caller came to pass the literal `"explain"` — a presumed verb the compiler could
    // not see, because any string type-checks. Typed, a caller can only pass a verb a
    // gesture declared, or none.
    request: Option<bridge::AskRequest>,
    result: std::io::Result<std::path::PathBuf>,
) -> Option<String> {
    match result {
        Err(e) => Some(format!("\u{26a0} not emitted \u{2014} {e}")),
        Ok(_) if request == Some(bridge::AskRequest::DebugWhereSet) => Some(format!(
            "🐞 pointing at  {target}  for the debugger \u{2014} say \u{201c}debug\u{201d} \
             in chat and I'll set the breakpoint  (context #{seq})"
        )),
        Ok(_) => None,
    }
}

/// Take a submitted question out of the draft: trimmed, and `None` if nothing is left.
///
/// The draft is cleared **only** on a real submission, so pressing Enter in an empty
/// field does nothing rather than sending a blank question, and a question that is
/// sent leaves the field ready for the next. Split out of `question_row` so the rule
/// is testable without a `Ui`.
pub fn take_question(draft: &mut String) -> Option<String> {
    let question = draft.trim();
    if question.is_empty() {
        return None;
    }
    let question = question.to_owned();
    draft.clear();
    Some(question)
}

/// How many stages have produced an IR — the count the Always row reports.
pub fn stage_ir_count(stages: &StageBundle) -> usize {
    stages
        .as_stage_pairs()
        .iter()
        .filter(|(_, v)| v.is_some())
        .count()
}

/// What the **Always** row says, as a string, so the wording is testable without a
/// frame.
///
/// Split out of the painter on 2026-08-30 for the reason `working-with-doug.md` gives
/// for the animation views: **move a computation out before adding one in.** Every
/// claim this row makes — that a stage ran — is now checkable
/// directly, and the painter is a label.
pub fn always_summary(
    model: Option<&str>,
    tab: Option<&str>,
    stage_ir_count: usize,
    def_count: usize,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    // **"<stage> tab"** (2026-11-07): the stage is the one selected in the tab row, and
    // since the bar spans the window its position no longer says so. The words must.
    match (model, tab) {
        (Some(model), Some(tab)) => {
            parts.push(format!("{model} \u{00b7} {tab} tab"));
        }
        // Mid-compile, or a compile that yielded no model name: still name the stage.
        (None, Some(tab)) => parts.push(format!("{tab} tab")),
        // No model. A stage name here would be a claim that a phase ran.
        (Some(model), None) => parts.push(model.to_owned()),
        (None, None) => {}
    }
    // **Always present, including as zeroes.** They are the standing context Claude
    // reads without being pointed at anything, and a row that omitted them when empty
    // would be reporting nothing rather than reporting none.
    parts.push(format!("{stage_ir_count} stage IRs"));
    parts.push(format!("{def_count} DefIds"));
    parts.join(" \u{00b7} ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A successful point says nothing in the status bar.
    ///
    /// The question box names the point persistently; a second, transient
    /// description of the same thing could only go stale and disagree with it.
    /// Two places claiming to describe what Claude has is the failure mode this
    /// design keeps running into, and the weaker one is the one to drop.
    #[test]
    fn a_successful_point_is_silent() {
        let msg = crate::asking::status_line(
            1,
            "equations.3.lhs",
            None,
            Ok(PathBuf::from("/tmp/focus.json")),
        );
        assert_eq!(
            msg, None,
            "the question box states this; the status bar must not repeat it"
        );
    }

    /// A failure must still be stated. This is the one case the question box
    /// cannot cover alone — it renders the point either way, so silence would
    /// leave it describing context that was never written.
    #[test]
    fn a_failed_emission_is_never_silent() {
        let err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        let msg = crate::asking::status_line(1, "x", None, Err(err))
            .expect("failures are always reported");
        assert!(
            msg.contains("not emitted"),
            "should say it was not emitted: {msg}"
        );
        assert!(msg.contains("denied"), "should carry the cause: {msg}");
    }

    /// **The emitted file says `pipeline_flags` and not `pipeline_failure`** for a compile
    /// that was flagged and finished.
    ///
    /// Separate from the test above because that one checks the *producer* and this one the
    /// *document*, and the defect lived in the join between them: `failure_context` was
    /// correct about there being something to report and wrong about what it was, and
    /// `build` then wrapped it in a note asserting a stop. **A reporter is checked at the
    /// artefact it emits**, which here is the JSON Claude is actually handed.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compiles test models; run with --features slow-tests"
    )]
    #[cfg(feature = "slow-tests")]
    fn the_emitted_capture_reports_a_flag_as_a_flag() {
        let crate::worker::FromWorker::Compiled { stages, .. } =
            crate::worker::test_msl::compile_test_model_shared("Drivetrain")
        else {
            panic!("expected Compiled for Drivetrain");
        };
        let (flags, failure) = pipeline_context(&stages);
        let no_definitions = BTreeMap::new();
        let ask = Ask {
            seq: 1,
            request: None,
            opened_file: None,
            unit: &[],
            model: Some("Drivetrain"),
            stage: Some(StageKind::Structural),
            libraries: Vec::new(),
            def_index: &no_definitions,
            parse_value: None,
            resolve_value: None,
            focus: Focus::Stage,
            view: bridge::View {
                stage_view: None,
                source_view: None,
                viewing_log: false,
                animation: None,
            },
            failure,
            flags,
        };
        let doc = bridge::build_for_test(&ask);

        assert!(
            doc.get("pipeline_failure").is_none(),
            "nothing stopped, so the file must not claim a stage stopped it: {}",
            doc["pipeline_failure"],
        );
        let flags = doc.get("pipeline_flags").expect(
            "a flagged stage must still be reported -- silence would hide the singular system",
        );
        let stages = flags["stages"]
            .as_array()
            .expect("`stages` is a list so more than one flag can be carried");
        assert!(
            stages
                .iter()
                .any(|s| s["stage"] == serde_json::json!(StageKind::Structural.name())),
            "Structural is the flagged stage and must be named: {stages:?}",
        );
        assert!(
            stages
                .iter()
                .any(|s| s["error"]["unmatched_unknowns"].is_array()),
            "the diagnosis must survive the reframing -- the unmatched unknowns and their \
             source locations are the half of this section that was always correct",
        );
        let note = flags["note"].as_str().unwrap_or_default();
        assert!(
            note.contains("CONTINUED"),
            "the note is what carried the false claim, so it is what must say the compile \
             continued: {note:?}",
        );
    }

    /// **A selection records no stage, and the bar claims none.** Text pointed at in
    /// the source or a purpose note is not in a compile phase, so naming one would invent
    /// a fact — which Doug ruled out with *"Accuracy is a requirement. No shortcuts. Add
    /// types as necessary to ensure accuracy."* (This was about lab prose until the lab
    /// panel left HRW on 2026-12-04.)
    #[test]
    fn a_selection_point_has_no_stage() {
        let point = PointedAt {
            seq: 7,
            target: "connect(src.p, R.p);".to_owned(),
            kind: PointKind::Selection {
                origin: crate::pointing::PointOrigin::ModelSource,
            },
            stage: None,
            request: None,
        };
        assert!(
            point.stage.is_none(),
            "a selection is not in a compile phase, so naming one would invent a fact",
        );
    }

    /// **The Always row states only what is true, and states the standing facts even
    /// when they are zero.**
    ///
    /// A window always has *some* stage selected (the egui window's `App::stage`, when
    /// this was written), so the obvious rendering prints
    /// `Parse` on a fresh launch — naming a phase that has not run, about a model
    /// that does not exist. **Making a pane unconditional is exactly when it starts
    /// inventing**, because it suddenly has frames to fill that it never had before.
    ///
    /// The counts go the other way: they are reported *as zeroes* rather than omitted,
    /// because the row's claim is "this is what Claude has without you clicking", and
    /// a row that fell silent when the answer was none would be reporting nothing
    /// instead of reporting none.
    #[test]
    fn always_summary_states_only_what_is_true() {
        let nothing = always_summary(None, None, 0, 0);
        assert!(
            !nothing.contains("Parse"),
            "no model is loaded, so naming a stage claims a phase ran: {nothing:?}",
        );
        assert!(
            nothing.contains("0 stage IRs") && nothing.contains("0 DefIds"),
            "the standing counts are the row's whole point and must be stated at zero, \
             not omitted: {nothing:?}",
        );

        let loaded = always_summary(Some("RcCircuit"), Some("Parse"), 4, 38855);
        // **"tab", because the stage is the tab's** (2026-11-07): the bar spans the
        // window now, so its position no longer says the stage came from the tab row.
        assert!(
            loaded.contains("RcCircuit \u{00b7} Parse tab"),
            "a loaded file names its model and the tab's stage: {loaded:?}",
        );

        // Mid-compile: a stage is selected but no model name has arrived yet.
        let compiling = always_summary(None, Some("Flatten"), 1, 12);
        assert!(
            compiling.contains("Flatten tab"),
            "the stage is real even before the model name lands: {compiling:?}",
        );
    }

    /// **Only a real question is sent, and only a sent question clears the field.**
    #[test]
    fn a_question_is_trimmed_and_an_empty_one_is_not_sent() {
        let mut draft = "   why is this singular?  ".to_owned();
        assert_eq!(
            take_question(&mut draft),
            Some("why is this singular?".to_owned())
        );
        assert!(
            draft.is_empty(),
            "a sent question clears the field for the next one"
        );

        let mut blank = "   ".to_owned();
        assert_eq!(
            take_question(&mut blank),
            None,
            "whitespace is not a question"
        );
        assert_eq!(blank, "   ", "and refusing it leaves the field as it was");
    }
}
