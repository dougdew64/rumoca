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

pub(crate) use crate::finding::{
    COUNT_HOVER, Declaration, FindHit, FindState, count_label, listed_names, mention_hover,
    source_count_label,
};
use crate::identifier_index::IdentifierIndex;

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
    let declaration = Declaration::of(name, identifier_index.as_ref(), declaring_classes);
    let label = ui.weak(declaration.label());
    if let Declaration::Class(class) = &declaration {
        return ui
            .link(class)
            .on_hover_text(declaration.hover().unwrap_or_default())
            .clicked()
            .then(|| FindPress::GoToClass(class.clone()));
    }
    if let Some(hover) = declaration.hover() {
        label.on_hover_text(hover);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
