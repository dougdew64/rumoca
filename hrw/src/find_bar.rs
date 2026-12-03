//! **Find variable** — HRW's way of finding one variable through every stage, the
//! same model as the compilation report's *Find variable* bar.
//!
//! Choose a variable (type it, or click a name in the source, a tree or the
//! equation sheet); every stage tab then says how many places its IR names it,
//! the tree highlights them, and ← → step through every match **in pipeline
//! order**, switching stage tabs as they go. (The report draws ◀ ▶; here those
//! would sit beside the tab row's ▶, which starts a simulation.)
//!
//! # One computation, two drawings
//!
//! Doug, 2026-12-03: live HRW stays his tool after ramp-up, and finding a variable
//! must work the same here as in the report. So the matches come from
//! [`crate::compile_report::mentions_by_stage`], the function the report's page is
//! built from, called with the one name being found. The drawing is HRW's own; the
//! counting is shared, so the two cannot disagree about where a variable is.
//!
//! # Navigation, not context
//!
//! This was *Following* until 2026-12-03, a row of the Question Bar and a
//! `tracking` section of `focus.json`. Doug ruled that finding a variable is
//! navigation, so nothing here is written for Claude: a question about a variable
//! is asked by pointing at it, or from an exported report, whose gathered items
//! record what was being found (`DECISIONS.md`, *live HRW stays egui*).
//!
//! # What a count counts
//!
//! Places a stage's IR refers to the variable: by name, and in the DAE by its number
//! in the variables table (`bridge::mention_index_numbered`). Other numbered
//! references are not counted (`docs/tech-debt.md` item 16), and every count's
//! hover says so, as the report's does.
//!
//! # The source is the first stop
//!
//! Before any stage, the arrows visit the Modelica source: every occurrence name
//! resolution tied to the variable, or to a component holding it
//! ([`crate::source_mentions`], read from what Rumoca reported during the compile).
//! The report's source column is visited first in the same way.

use std::collections::HashMap;

use eframe::egui;

use crate::bridge::Seg;
use crate::identifier_index::IdentifierIndex;
use crate::source_mentions::{SourceMention, SourceReferences};
use crate::worker::{StageBundle, StageKind};

/// One stop of the arrows: an occurrence in the source, or a place in a stage's IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FindHit {
    Source(SourceMention),
    Stage(StageKind, Vec<Seg>),
}

/// What the find bar holds. Lives on `App` as `find`.
#[derive(Default)]
pub(crate) struct FindState {
    /// The variable being found, as a flat name, or `None`.
    pub(crate) name: Option<String>,
    /// The text box's contents.
    pub(crate) draft: String,
    /// The model's variables, sorted: the names the box accepts and suggests.
    /// Set from the equation sheet, the same list the report offers.
    pub(crate) names: Vec<String>,
    /// Every match: the source's first, in source order, then each stage's in
    /// pipeline order, tree order within a stage.
    pub(crate) hits: Vec<FindHit>,
    /// The source's matches alone, for the source pane to paint.
    pub(crate) source: Vec<SourceMention>,
    /// Name resolution's records for the source on screen (the specimen's file, or a
    /// library model's declaring file), set from each compile: where a variable is
    /// found in the source ([`crate::source_mentions`]).
    pub(crate) references: SourceReferences,
    /// Whether the compile reported any resolution for the source at all; without
    /// it, "none in the source" would be a claim nobody checked.
    pub(crate) source_known: bool,
    /// Per compilation stage: `None` when it has no IR, else its count.
    pub(crate) counts: Vec<(StageKind, Option<usize>)>,
    /// The match last jumped to.
    pub(crate) index: Option<usize>,
    /// The name `hits` and `counts` were computed for; `None` forces a recompute.
    computed_for: Option<String>,
    /// A refusal to show beside the box, such as an unknown name.
    pub(crate) message: Option<String>,
    /// Whether the drop-down of variable names is open under the box.
    pub(crate) list_open: bool,
}

impl FindState {
    /// Forget the matches, because the stages they were found in have changed.
    pub(crate) fn invalidate(&mut self) {
        self.computed_for = None;
        self.hits.clear();
        self.source.clear();
        self.counts.clear();
        self.index = None;
    }

    /// Recompute the matches if the name or the stages changed since last time.
    /// Walks every stage's IR, so it runs on a change, never every frame.
    pub(crate) fn refresh(&mut self, stages: &StageBundle) {
        if self.computed_for == self.name && (self.name.is_none() || !self.counts.is_empty()) {
            return;
        }
        self.hits.clear();
        self.source.clear();
        self.counts.clear();
        self.index = None;
        self.computed_for = self.name.clone();
        self.source_known = !self.references.is_empty();
        let Some(name) = self.name.clone() else {
            return;
        };
        self.source = self.references.mentions_of(&name);
        self.hits
            .extend(self.source.iter().cloned().map(FindHit::Source));
        let names = [name.clone()];
        for (kind, found) in crate::compile_report::mentions_by_stage(stages, &names) {
            match found {
                None => self.counts.push((kind, None)),
                Some(mut by_name) => {
                    let paths = by_name.remove(&name).unwrap_or_default();
                    self.counts.push((kind, Some(paths.len())));
                    self.hits
                        .extend(paths.into_iter().map(|p| FindHit::Stage(kind, p)));
                }
            }
        }
    }

    /// The next (or previous) match, wrapping around, or `None` with no matches.
    pub(crate) fn step(&mut self, forward: bool) -> Option<FindHit> {
        let n = self.hits.len();
        if n == 0 {
            return None;
        }
        let i = match (self.index, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.index = Some(i);
        Some(self.hits[i].clone())
    }

    /// This stage's count, for its tab: `None` when nothing is being found.
    pub(crate) fn count_for(&self, kind: StageKind) -> Option<Option<usize>> {
        self.name.as_ref()?;
        self.counts
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, c)| *c)
    }

    /// The line beside the arrows.
    pub(crate) fn status(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        if self.name.is_none() {
            return String::new();
        }
        let n = self.hits.len();
        match self.index {
            Some(i) => format!("match {} of {n}", i + 1),
            None => {
                let stages = self
                    .counts
                    .iter()
                    .filter(|(_, c)| c.is_some_and(|c| c > 0))
                    .count();
                let in_stages = n - self.source.len();
                if self.source_known {
                    format!(
                        "{} in the source, {in_stages} in {stages} stage(s)",
                        self.source.len()
                    )
                } else {
                    format!("{in_stages} found in {stages} stage(s)")
                }
            }
        }
    }
}

/// The source pane's line about the variable being found: how many occurrences
/// the source has, and how many of those name a component holding it.
pub(crate) fn source_count_label(name: &str, mentions: &[SourceMention]) -> String {
    let via = mentions.iter().filter(|m| m.via.is_some()).count();
    match (mentions.len(), via) {
        (0, _) => format!("{name}: none found in this source"),
        (n, 0) => format!("{name}: {n} found in this source"),
        (n, v) => format!("{name}: {n} found in this source, {v} via a component"),
    }
}

/// The hover on a mention in the source.
pub(crate) fn mention_hover(name: &str, via: Option<&str>) -> String {
    match via {
        None => format!("{name}: Rumoca resolved this name to the variable itself"),
        Some(component) => format!(
            "via component {component}: Rumoca resolved this name to {component}, \
             and {name} belongs to it"
        ),
    }
}

/// A stage's count as the report words it: "3 found", "none found", "no IR".
pub(crate) fn count_label(count: Option<usize>) -> String {
    match count {
        None => "no IR".to_owned(),
        Some(0) => "none found".to_owned(),
        Some(n) => format!("{n} found"),
    }
}

/// The hover on every count, the same caveat the report's chips carry.
pub(crate) const COUNT_HOVER: &str = "Places this stage\u{2019}s IR refers to the variable: by name, or, in the DAE, by \
     its number in the variables table. Other numbered references (such as the DAE\u{2019}s \
     discrete-equation targets, and later stages\u{2019} registers) are not counted.";

/// What the bar reports; `App` performs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FindPress {
    /// Find this name (typed and entered, or a suggestion clicked).
    Find(String),
    /// The ×: stop finding.
    Clear,
    /// An arrow: the next match in pipeline order, or the previous.
    Step { forward: bool },
    /// The declaring class was clicked: open it.
    GoToClass(String),
}

/// The drop-down's height: about twelve rows, scrolling for the rest.
const LIST_HEIGHT: f32 = 260.0;

/// The names the drop-down lists for what is in the box: every name when the box
/// is empty or holds the name already being found, otherwise the names containing
/// the text. Only a list of choices; which variable is found is the exact name
/// chosen, never a match on part of one.
pub(crate) fn listed_names(state: &FindState) -> Vec<&String> {
    let typed = state.draft.trim();
    let everything = typed.is_empty() || state.name.as_deref() == Some(typed);
    state
        .names
        .iter()
        .filter(|n| everything || n.contains(typed))
        .collect()
}

/// The bar: the box, the arrows, the ×, the status, and what is known about the
/// variable's declaration. Suggestions appear under the box while it has focus.
pub(crate) fn find_bar_ui(
    ui: &mut egui::Ui,
    state: &mut FindState,
    identifier_index: &Option<IdentifierIndex>,
    declaring_classes: &HashMap<String, String>,
) -> Option<FindPress> {
    let mut press = None;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Find variable").strong());
        let edit = ui.add(
            egui::TextEdit::singleline(&mut state.draft)
                .hint_text(if state.names.is_empty() {
                    "no variables to find"
                } else {
                    "variable name"
                })
                .desired_width(220.0),
        );
        // The drop-down opens as the browser's does: when the box takes focus, and
        // again when its text changes after a choice closed it.
        if edit.gained_focus() || edit.changed() {
            state.list_open = true;
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            state.list_open = false;
            let typed = state.draft.trim().to_owned();
            if !typed.is_empty() {
                press = Some(FindPress::Find(typed));
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.list_open = false;
        }
        if state.list_open
            && !state.names.is_empty()
            && let Some(name) = names_list_ui(&edit, state)
        {
            state.list_open = false;
            edit.surrender_focus();
            press = Some(FindPress::Find(name));
        }
        let any = !state.hits.is_empty();
        if ui
            .add_enabled(any, egui::Button::new("\u{2190}").small())
            .on_hover_text("Previous match")
            .clicked()
        {
            press = Some(FindPress::Step { forward: false });
        }
        if ui
            .add_enabled(any, egui::Button::new("\u{2192}").small())
            .on_hover_text("Next match, in pipeline order")
            .clicked()
        {
            press = Some(FindPress::Step { forward: true });
        }
        if ui
            .add_enabled(
                state.name.is_some() || !state.draft.is_empty(),
                egui::Button::new("\u{00d7}").small(),
            )
            .on_hover_text("Clear")
            .clicked()
        {
            press = Some(FindPress::Clear);
        }
        ui.weak(state.status());
        if let Some(name) = state.name.clone()
            && let Some(class_press) =
                declaration_ui(ui, &name, identifier_index, declaring_classes)
        {
            press = Some(class_press);
        }
    });
    press
}

/// The drop-down under the box: the [`listed_names`], scrolling, the name being
/// found shown selected. Returns the name clicked, if one was.
///
/// **Its open state is the bar's own** (`list_open`), not egui's popup memory, so
/// a test can drive it and nothing here depends on a hidden id. A click outside
/// both the box and the list closes it; a click inside reaches the row, because
/// the list does not vanish when the box loses focus to that click. Rows are
/// built only as they scroll into view (`show_rows`), so a model with thousands
/// of variables costs a dozen rows a frame.
fn names_list_ui(edit: &egui::Response, state: &mut FindState) -> Option<String> {
    let listed: Vec<String> = listed_names(state).into_iter().cloned().collect();
    let current = state.name.clone();
    let mut chosen = None;
    let shown = egui::Popup::from_response(edit)
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .width(edit.rect.width().max(260.0))
        .show(|ui| {
            if listed.is_empty() {
                ui.weak("no variable contains that");
                return;
            }
            let row = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            egui::ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .show_rows(ui, row, listed.len(), |ui, rows| {
                    for name in &listed[rows] {
                        let selected = current.as_deref() == Some(name.as_str());
                        if ui.selectable_label(selected, name).clicked() {
                            chosen = Some(name.clone());
                        }
                    }
                });
        });
    // Closed by a click anywhere but the box or the list.
    let list_rect = shown.map(|r| r.response.rect);
    let clicked_elsewhere = edit.ctx.input(|i| {
        i.pointer.any_click()
            && i.pointer.interact_pos().is_some_and(|pos| {
                !edit.rect.contains(pos) && !list_rect.is_some_and(|r| r.contains(pos))
            })
    });
    if clicked_elsewhere && chosen.is_none() {
        state.list_open = false;
    }
    chosen
}

/// Where the found variable comes from: a source line, a generated slot, or a
/// component type's class (a link). Moved here from the Question Bar's
/// *Following* row on 2026-12-03, unchanged.
///
/// A synthesized name is checked first, because it also carries a source line,
/// inherited from the variable it shadows, and reporting that as "declared at
/// line 41" would send the reader to a declaration of a different variable.
/// Recognition uses Rumoca's own inverse (`pre_slot_base`), never a string match.
fn declaration_ui(
    ui: &mut egui::Ui,
    name: &str,
    identifier_index: &Option<IdentifierIndex>,
    declaring_classes: &HashMap<String, String>,
) -> Option<FindPress> {
    if let Some(base) = rumoca_core::pre_slot_base(name) {
        ui.weak(format!("\u{2014} generated: pre({base})"))
            .on_hover_text(
                "Synthesized by DAE pre-lowering, not declared anywhere. A `when` equation \
             needs a value to hold when no branch fires, and a DAE has no way to say \
             \u{201c}unchanged\u{201d} \u{2014} so the previous value gets a variable of its own.",
            );
        return None;
    }
    if let Some(line) = identifier_index
        .as_ref()
        .and_then(|idx| idx.variables.get(name))
        .map(|v| v.source_line)
    {
        ui.weak(format!("\u{2014} declared at line {line}"));
        return None;
    }
    match declaring_classes.get(name) {
        Some(class) => {
            ui.weak("\u{2014} in");
            ui.link(class)
                .on_hover_text(format!(
                    "Open {class} \u{2014} the type of the component this variable \
                     belongs to. Use Back to return here.",
                ))
                .clicked()
                .then(|| FindPress::GoToClass(class.clone()))
        }
        None => {
            ui.weak("\u{2014} not declared in this specimen")
                .on_hover_text(
                    "Neither the specimen nor a component type declares this name, so a \
                 compiler phase created it.",
                );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::Stage;

    fn stages() -> StageBundle {
        StageBundle {
            flatten: Stage::ok(serde_json::json!({
                "variables": { "x": {} },
                "equations": [{ "text": "der(x) = -y" }]
            })),
            structural: Stage::ok(serde_json::json!({ "matching": [{ "unknown": "x" }] })),
            ..Default::default()
        }
    }

    /// **The find bar counts exactly what the report counts**, because both come
    /// from `mentions_by_stage`; and it keeps "no IR" apart from "none".
    #[test]
    fn the_counts_are_the_reports_counts() {
        let bundle = stages();
        let mut find = FindState {
            name: Some("x".to_owned()),
            ..Default::default()
        };
        find.refresh(&bundle);
        let report = crate::compile_report::follow_data(&bundle, &["x".to_owned()]);
        for &kind in StageKind::COMPILATION {
            let from_report = report["mentions"]
                .get(kind.notebook_key())
                .map(|m| m.get("x").and_then(|p| p.as_array()).map_or(0, Vec::len));
            assert_eq!(find.count_for(kind), Some(from_report), "{}", kind.name());
        }
        assert_eq!(find.count_for(StageKind::Flatten), Some(Some(2)));
        assert_eq!(find.count_for(StageKind::Dae), Some(None), "no IR");
        assert_eq!(find.status(), "3 found in 2 stage(s)");
        assert_eq!(count_label(Some(0)), "none found");
        assert_eq!(count_label(None), "no IR");
    }

    /// **The arrows walk every match in pipeline order and wrap**, crossing from
    /// one stage to the next; back from the start goes to the last.
    #[test]
    fn stepping_crosses_stages_in_pipeline_order() {
        let mut find = FindState {
            name: Some("x".to_owned()),
            ..Default::default()
        };
        find.refresh(&stages());
        let k = |s: Option<FindHit>| match s {
            Some(FindHit::Stage(k, _)) => Some(k),
            _ => None,
        };
        assert_eq!(
            k(find.step(false)),
            Some(StageKind::Structural),
            "back from nothing: the last"
        );
        assert_eq!(
            k(find.step(true)),
            Some(StageKind::Flatten),
            "then wraps to the first"
        );
        assert_eq!(k(find.step(true)), Some(StageKind::Flatten));
        assert_eq!(k(find.step(true)), Some(StageKind::Structural));
        assert_eq!(find.status(), "match 3 of 3");
        find.name = None;
        find.refresh(&stages());
        assert_eq!(find.step(true), None, "nothing found, nothing to step to");
        assert_eq!(
            find.count_for(StageKind::Flatten),
            None,
            "no counts when not finding"
        );
    }

    /// **The source is the first stop**: its mentions come before every stage's,
    /// in source order, and the status counts them apart from the stages'.
    #[test]
    fn the_source_comes_first() {
        use rumoca_core::reference_trace::{ReferenceRole, ResolvedReference};
        let rec = |start: usize, resolved: &str| ResolvedReference {
            role: ReferenceRole::Expression,
            span: rumoca_core::Span {
                source: rumoca_core::SourceId(3),
                start: rumoca_core::BytePos(start),
                end: rumoca_core::BytePos(start + 1),
            },
            resolved: resolved.to_owned(),
        };
        let refs = SourceReferences::new(
            &[rec(20, "x"), rec(5, "x"), rec(9, "y")],
            rumoca_core::SourceId(3),
        );
        let mut find = FindState {
            name: Some("x".to_owned()),
            references: refs,
            ..Default::default()
        };
        find.refresh(&stages());
        assert_eq!(find.status(), "2 in the source, 3 in 2 stage(s)");
        let order: Vec<String> = (0..5)
            .filter_map(|_| find.step(true))
            .map(|h| match h {
                FindHit::Source(m) => format!("source@{}", m.start),
                FindHit::Stage(k, _) => k.name().to_owned(),
            })
            .collect();
        assert_eq!(
            order,
            ["source@5", "source@20", "Flatten", "Flatten", "Structural"]
        );
        assert_eq!(
            source_count_label("x", &find.source),
            "x: 2 found in this source"
        );
    }

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// What the bar reads, plus what it reported.
    #[derive(Default)]
    struct Bar {
        find: FindState,
        index: Option<IdentifierIndex>,
        declaring: HashMap<String, String>,
        reported: Option<FindPress>,
    }

    fn harness(bar: Bar) -> Harness<'static, Bar> {
        Harness::builder()
            .with_size(egui::Vec2::new(1600.0, 200.0))
            .build_ui_state(
                |ui, b: &mut Bar| {
                    let press = find_bar_ui(ui, &mut b.find, &b.index, &b.declaring);
                    if press.is_some() {
                        b.reported = press;
                    }
                },
                bar,
            )
    }

    fn finding(name: &str) -> FindState {
        FindState {
            name: Some(name.to_owned()),
            draft: name.to_owned(),
            ..Default::default()
        }
    }

    /// **A synthesized `pre` slot is named as generated, even when the index carries
    /// a line for it.** A pre-slot inherits the source line of the variable it
    /// shadows, so consulting the index first would say "declared at line 41" and
    /// send the reader to a different variable's declaration. (Moved from the
    /// Question Bar's *Following* row with the display, 2026-12-03.)
    #[test]
    fn a_generated_pre_slot_is_named_generated_rather_than_declared() {
        let mut index = IdentifierIndex::default();
        index.variables.insert(
            "__pre__.h".to_owned(),
            crate::identifier_index::IndexedVariable {
                name: "__pre__.h".to_owned(),
                kind: "algebraic",
                source_byte_range: (0, 0),
                source_line: 41,
                def_id: None,
                description: None,
            },
        );
        let mut h = harness(Bar {
            find: finding("__pre__.h"),
            index: Some(index),
            ..Bar::default()
        });
        h.run_steps(2);
        assert!(h.query_by_label_contains("generated: pre(h)").is_some());
        assert!(
            h.query_by_label_contains("declared at line").is_none(),
            "the inherited line is not this variable's declaration",
        );
    }

    /// A name a component type declares is a **link**, and the class it reports is
    /// the one `App` opens.
    #[test]
    fn the_declaring_class_is_reported_by_name() {
        let mut declaring = HashMap::new();
        declaring.insert("motor.w".to_owned(), "Modelica.Electrical.DC".to_owned());
        let mut h = harness(Bar {
            find: finding("motor.w"),
            declaring,
            ..Bar::default()
        });
        h.run_steps(2);
        h.get_all_by_label_contains("Modelica.Electrical.DC")
            .next()
            .expect("the declaring class is a link")
            .click();
        h.run_steps(2);
        assert_eq!(
            h.state().reported,
            Some(FindPress::GoToClass("Modelica.Electrical.DC".to_owned()))
        );
    }

    /// **A typed name is reported on Enter, and a suggestion on click.** Driven
    /// through the real widgets. Drawing without input reports nothing, so the
    /// first two cannot pass on a bar that reports every frame.
    #[test]
    fn typing_and_choosing_a_suggestion_are_reported() {
        let names = vec![
            "wheel_rpm".to_owned(),
            "wheelbase".to_owned(),
            "x".to_owned(),
        ];
        let mut h = harness(Bar {
            find: FindState {
                names: names.clone(),
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(3);
        assert_eq!(h.state().reported, None, "drawing alone reports nothing");
        assert!(
            h.query_by_label("x").is_none(),
            "no list before the box is used"
        );

        // Focus alone opens the list, with every variable in it, as the report's does.
        h.get_by_role(egui::accesskit::Role::TextInput).focus();
        h.run_steps(2);
        assert!(h.state().find.list_open, "focusing the box opens the list");
        for name in ["wheel_rpm", "wheelbase", "x"] {
            assert!(
                h.query_by_label(name).is_some(),
                "{name} is listed before typing"
            );
        }

        // Typing narrows it.
        h.get_by_role(egui::accesskit::Role::TextInput)
            .type_text("wheel");
        h.run_steps(2);
        assert!(
            h.query_by_label("wheelbase").is_some(),
            "listed while typing"
        );
        assert!(
            h.query_by_label("x").is_none(),
            "only names containing what was typed"
        );

        // Escape closes it.
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(!h.state().find.list_open, "Escape closes the list");
        assert!(h.query_by_label("wheelbase").is_none());

        // Typing again reopens it, and a click on a name reports that name.
        h.get_by_role(egui::accesskit::Role::TextInput).focus();
        h.run_steps(1);
        h.get_by_role(egui::accesskit::Role::TextInput)
            .type_text("b");
        h.run_steps(2);
        h.get_by_label("wheelbase").click();
        h.run_steps(2);
        assert_eq!(
            h.state().reported,
            Some(FindPress::Find("wheelbase".to_owned()))
        );
        assert!(!h.state().find.list_open, "a choice closes the list");

        let mut h = harness(Bar {
            find: FindState {
                names,
                ..Default::default()
            },
            ..Bar::default()
        });
        h.run_steps(2);
        h.get_by_role(egui::accesskit::Role::TextInput).focus();
        h.run_steps(1);
        h.get_by_role(egui::accesskit::Role::TextInput)
            .type_text("x");
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().reported, Some(FindPress::Find("x".to_owned())));
    }

    /// New stages invalidate the matches; an unchanged name over unchanged stages
    /// is not recomputed.
    #[test]
    fn new_stages_recompute_the_matches() {
        let mut find = FindState {
            name: Some("x".to_owned()),
            ..Default::default()
        };
        find.refresh(&stages());
        assert_eq!(find.hits.len(), 3);
        find.invalidate();
        find.refresh(&StageBundle::default());
        assert!(find.hits.is_empty(), "the old stages' matches are gone");
        assert_eq!(find.count_for(StageKind::Flatten), Some(None));
    }
}
