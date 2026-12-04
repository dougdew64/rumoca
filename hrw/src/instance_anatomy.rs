//! **Live HRW's Instantiate view** — the instance tree beside the anatomy of the chosen
//! part, the same view the compilation report draws (Doug, 2026-12-04: bring the egui
//! Instantiate and Flatten views "into functional parity with the static reports").
//!
//! **Drawn twice, computed once** (charter Decision 20). Everything shown here comes from
//! [`crate::instance_view::build`], the very JSON the report embeds: the quoted equations,
//! where each binding is written, the sentences saying why a value is what it is, and the
//! fixed hints. This file only lays that out in egui; it decides nothing. A fact that
//! appears here and not in the report, or the other way round, is a defect.
//!
//! # Reading this file (written for Doug's Scenario 2: he may edit it)
//!
//! It is a straight sequence of egui calls, in the order things appear on screen:
//! [`anatomy_ui`] splits the pane, [`tree_ui`] draws the left column, [`card_ui`] the
//! right. The view's data is a `serde_json::Value`; the small `str_of` / `u64_of`
//! helpers read a field or give a default, so no draw call can panic on a missing one.
//! One egui idiom recurs: `egui::CollapsingHeader` remembers whether it is open by its
//! `id_salt`, so each tree node salts with its instance id and keeps its own state.

use eframe::egui;
use serde_json::Value;

/// Width share of the tree column, as the report's grid gives it (2fr of 5fr).
const TREE_FRACTION: f32 = 0.4;

/// What the reader has chosen: a component instance by id, or the root (`None`).
pub(crate) type Chosen = Option<u64>;

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn u64_of(v: &Value) -> Option<u64> {
    v.as_u64()
}

/// "OnePort.mo, line 7", or "file not known": where a quoted span came from.
fn where_text(p: &Value) -> String {
    match (p["file"].as_str(), p["line"].as_u64()) {
        (Some(file), Some(line)) => format!("{file}, line {line}"),
        (Some(file), None) => file.to_owned(),
        _ => "file not known".to_owned(),
    }
}

/// A quoted span's text, or the honest placeholder when the file was not readable.
fn quoted(p: &Value) -> &str {
    p["text"].as_str().unwrap_or("(source not readable)")
}

/// The whole view: the tree on the left, the card on the right. `chosen` lives in the
/// viewport, so returning to the stage finds the same part chosen.
pub(crate) fn anatomy_ui(ui: &mut egui::Ui, view: &Value, model: &str, chosen: &mut Chosen) {
    let full = ui.available_rect_before_wrap();
    let left_width = (full.width() * TREE_FRACTION).max(220.0);
    let left_rect = egui::Rect::from_min_size(full.min, egui::vec2(left_width, full.height()));
    let right_rect =
        egui::Rect::from_min_max(egui::pos2(left_rect.max.x + 8.0, full.min.y), full.max);

    // Clicks are collected and applied after both columns are drawn, so one frame
    // never shows a tree and a card that disagree about what is chosen.
    let mut clicked: Option<Chosen> = None;

    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(left_rect));
    left.label(egui::RichText::new("The instance tree").strong());
    left.weak(crate::instance_view::hint("tree"));
    egui::ScrollArea::vertical()
        .id_salt("instance_anatomy_tree")
        .auto_shrink(false)
        .show(&mut left, |ui| {
            tree_ui(ui, view, model, *chosen, &mut clicked)
        });

    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
    egui::ScrollArea::vertical()
        .id_salt("instance_anatomy_card")
        .auto_shrink(false)
        .show(&mut right, |ui| {
            card_ui(ui, view, model, *chosen, &mut clicked)
        });

    ui.allocate_rect(full, egui::Sense::hover());
    if let Some(choice) = clicked {
        *chosen = choice;
        // Open the tree down to the new choice, once.
        open_path_to(ui.ctx(), view, choice);
    }
}

/// The salt each tree branch remembers its open state under.
fn branch_id(id: u64) -> egui::Id {
    egui::Id::new(("instance_anatomy_branch", id))
}

/// Open every branch from the root down to `choice`'s parent, so the chosen part shows.
fn open_path_to(ctx: &egui::Context, view: &Value, choice: Chosen) {
    let Some(mut id) = choice else { return };
    loop {
        let owner_class = &view["classes"][u64_of(&view["components"][id.to_string()]["owner"])
            .unwrap_or(0)
            .to_string()];
        let Some(parent) = u64_of(&owner_class["owner"]) else {
            return;
        };
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ctx,
            branch_id(parent),
            false,
        );
        state.set_open(true);
        state.store(ctx);
        id = parent;
    }
}

/// The left column: the model, its parts, and theirs, opened as the reader goes.
fn tree_ui(
    ui: &mut egui::Ui,
    view: &Value,
    model: &str,
    chosen: Chosen,
    clicked: &mut Option<Chosen>,
) {
    let root_class = &view["classes"][view["root"].to_string()];
    let label = egui::RichText::new(format!("{model}  (the model)")).strong();
    if ui.selectable_label(chosen.is_none(), label).clicked() {
        *clicked = Some(None);
    }
    ui.indent("instance_anatomy_root", |ui| {
        members_ui(ui, view, root_class, chosen, clicked)
    });
}

/// The members of one class instance, then its disabled parts, greyed.
fn members_ui(
    ui: &mut egui::Ui,
    view: &Value,
    class: &Value,
    chosen: Chosen,
    clicked: &mut Option<Chosen>,
) {
    for member in class["members"].as_array().into_iter().flatten() {
        if let Some(id) = u64_of(member) {
            node_ui(ui, view, id, chosen, clicked);
        }
    }
    for path in class["disabled"].as_array().into_iter().flatten() {
        let name = str_of(path).rsplit('.').next().unwrap_or("");
        ui.label(
            egui::RichText::new(format!("{name}  disabled"))
                .italics()
                .weak(),
        );
    }
}

/// One part: a leaf if its class instance has nothing under it, else a branch.
fn node_ui(ui: &mut egui::Ui, view: &Value, id: u64, chosen: Chosen, clicked: &mut Option<Chosen>) {
    let c = &view["components"][id.to_string()];
    let class = u64_of(&c["class"]).map(|k| &view["classes"][k.to_string()]);
    let mut text = format!("{}  {}", str_of(&c["name"]), str_of(&c["type"]));
    if let Some(class) = class {
        let n = class["equations"].as_array().map_or(0, Vec::len);
        if n > 0 {
            text.push_str(&format!(
                " \u{b7} {n} equation{}",
                if n == 1 { "" } else { "s" }
            ));
        }
    }
    let has_children = class.is_some_and(|k| {
        k["members"].as_array().is_some_and(|m| !m.is_empty())
            || k["disabled"].as_array().is_some_and(|d| !d.is_empty())
    });
    let is_chosen = chosen == Some(id);
    if has_children {
        let class = class.unwrap_or(&Value::Null);
        egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            branch_id(id),
            false,
        )
        .show_header(ui, |ui| {
            if ui.selectable_label(is_chosen, text).clicked() {
                *clicked = Some(Some(id));
            }
        })
        .body(|ui| members_ui(ui, view, class, chosen, clicked));
    } else if ui.selectable_label(is_chosen, text).clicked() {
        *clicked = Some(Some(id));
    }
}

/// The breadcrumbs: the model, then each part from the top down to the chosen one.
fn crumbs_ui(
    ui: &mut egui::Ui,
    view: &Value,
    model: &str,
    chosen: Chosen,
    clicked: &mut Option<Chosen>,
) {
    let mut chain = Vec::new();
    let mut at = chosen;
    while let Some(id) = at {
        chain.push(id);
        let owner_class = &view["classes"][u64_of(&view["components"][id.to_string()]["owner"])
            .unwrap_or(0)
            .to_string()];
        at = u64_of(&owner_class["owner"]);
    }
    chain.reverse();
    ui.horizontal_wrapped(|ui| {
        if ui.link(model).clicked() {
            *clicked = Some(None);
        }
        for id in chain {
            ui.label("\u{203a}");
            if ui
                .link(str_of(&view["components"][id.to_string()]["name"]))
                .clicked()
            {
                *clicked = Some(Some(id));
            }
        }
    });
}

/// A two-column grid of `field: value` rows, skipping empty values.
fn facts_ui(ui: &mut egui::Ui, salt: &str, rows: &[(&str, String)]) {
    egui::Grid::new(salt)
        .num_columns(2)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            for (key, value) in rows {
                if value.is_empty() {
                    continue;
                }
                ui.label(egui::RichText::new(*key).monospace().weak());
                ui.add(egui::Label::new(value.as_str()).wrap());
                ui.end_row();
            }
        });
}

/// The right column: what the chosen part is, and what Instantiate made of it.
fn card_ui(
    ui: &mut egui::Ui,
    view: &Value,
    model: &str,
    chosen: Chosen,
    clicked: &mut Option<Chosen>,
) {
    crumbs_ui(ui, view, model, chosen, clicked);
    ui.add_space(4.0);
    let Some(id) = chosen else {
        let root = &view["classes"][view["root"].to_string()];
        class_box_ui(ui, view, model, root, true, clicked);
        return;
    };
    let c = &view["components"][id.to_string()];
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("component instance {id}: {}", str_of(&c["path"])))
                    .strong(),
            );
            ui.label(
                egui::RichText::new("InstanceData")
                    .monospace()
                    .weak()
                    .small(),
            );
        });
        ui.weak(str_of(&view["hints"]["component"]));

        let owner = u64_of(&c["owner"]);
        let owner_class = owner.map(|k| &view["classes"][k.to_string()]);
        let mut rows = vec![
            ("type_name", str_of(&c["type"]).to_owned()),
            ("declared", where_text(&c["declared"])),
        ];
        rows.push(("variability", str_of(&c["variability"]).to_owned()));
        rows.push(("causality", str_of(&c["causality"]).to_owned()));
        if c["flow"] == true {
            rows.push(("flow", "true".to_owned()));
        }
        if c["connector"] == true {
            rows.push(("is_connector_type", "true".to_owned()));
        }
        if c["protected"] == true {
            rows.push(("is_protected", "true".to_owned()));
        }
        facts_ui(ui, &format!("instance_anatomy_component_{id}"), &rows);

        // The owner, as a link back up the tree.
        if let (Some(owner), Some(owner_class)) = (owner, owner_class) {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("owner_class_id").monospace().weak());
                let parent = u64_of(&owner_class["owner"]);
                let text = match parent {
                    None => format!("{owner} ({model}\u{2019}s body)"),
                    Some(_) => format!(
                        "{owner} (the body made for {})",
                        str_of(&owner_class["path"])
                    ),
                };
                if ui.link(text).clicked() {
                    *clicked = Some(parent);
                }
            });
        }
        if !c["binding"].is_null() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("binding").monospace().weak());
                ui.label(egui::RichText::new(quoted(&c["binding"])).monospace());
                ui.weak(where_text(&c["binding"]));
                if c["binding"]["from_modification"] == true {
                    modification_badge(ui, view);
                }
            });
        }
        for why in c["reasons"].as_array().into_iter().flatten() {
            ui.add(egui::Label::new(egui::RichText::new(str_of(why)).weak()).wrap());
        }
        match u64_of(&c["class"]) {
            Some(k) => {
                let class = &view["classes"][k.to_string()];
                ui.indent(("instance_anatomy_class", k), |ui| {
                    class_box_ui(ui, view, model, class, false, clicked);
                });
            }
            None => {
                let key = if c["primitive"] == true {
                    "primitive"
                } else {
                    "no_class"
                };
                ui.weak(str_of(&view["hints"][key]));
            }
        }
    });
}

/// Rumoca's flag, by its own name, with what it means as the hover.
fn modification_badge(ui: &mut egui::Ui, view: &Value) {
    ui.label(
        egui::RichText::new("binding_from_modification")
            .small()
            .background_color(crate::colors::FOUND_FILL),
    )
    .on_hover_text(str_of(&view["hints"]["modification_flag"]));
}

/// A class instance: what it copies, its equations quoted from source, branch choices,
/// connects and members.
fn class_box_ui(
    ui: &mut egui::Ui,
    view: &Value,
    model: &str,
    class: &Value,
    is_root: bool,
    clicked: &mut Option<Chosen>,
) {
    let id = u64_of(&class["id"]).unwrap_or(0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        let head = if is_root {
            format!("class instance {id}: {model}\u{2019}s own body")
        } else {
            format!(
                "class instance {id}: the class body made for {}",
                str_of(&class["path"])
            )
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(head).strong());
            ui.label(
                egui::RichText::new("ClassInstanceData")
                    .monospace()
                    .weak()
                    .small(),
            );
        });
        ui.weak(str_of(
            &view["hints"][if is_root { "root" } else { "class" }],
        ));

        let imports: Vec<String> = class["imports"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| match p.as_array() {
                Some(pair) if pair.len() == 2 => {
                    format!("{} = {}", str_of(&pair[0]), str_of(&pair[1]))
                }
                _ => p.to_string(),
            })
            .collect();
        let owner = match u64_of(&class["owner"]) {
            Some(o) => o.to_string(),
            None => "none".to_owned(),
        };
        facts_ui(
            ui,
            &format!("instance_anatomy_class_{id}"),
            &[
                ("owner_component_id", owner),
                ("class_def_id", str_of(&class["def_note"]).to_owned()),
                ("source_scope", str_of(&class["scope"]).to_owned()),
                ("resolved_imports", imports.join(", ")),
            ],
        );

        let equations = class["equations"].as_array().cloned().unwrap_or_default();
        section_title(ui, "equations", equations.len());
        for q in &equations {
            quoted_row(
                ui,
                quoted(q),
                &format!("{} \u{b7} {}", str_of(&q["written_in"]), where_text(q)),
            );
        }
        if !class["no_equations"].is_null() {
            ui.add(
                egui::Label::new(egui::RichText::new(str_of(&class["no_equations"])).weak()).wrap(),
            );
        }
        let initial = class["initial_equations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !initial.is_empty() {
            section_title(ui, "initial_equations", initial.len());
            for q in &initial {
                quoted_row(
                    ui,
                    quoted(q),
                    &format!("{} \u{b7} {}", str_of(&q["written_in"]), where_text(q)),
                );
            }
        }
        let connections = class["connections"].as_array().cloned().unwrap_or_default();
        if !connections.is_empty() {
            section_title(ui, "connections", connections.len());
            for c in &connections {
                quoted_row(
                    ui,
                    &format!("a: {}   b: {}", str_of(&c["a"]), str_of(&c["b"])),
                    &where_text(c),
                );
            }
        }
        let branches = class["branches"].as_array().cloned().unwrap_or_default();
        if !branches.is_empty() {
            section_title(ui, "parameter_branch_selections", branches.len());
            for b in &branches {
                quoted_row(
                    ui,
                    &format!("a branch chosen on {}", quoted(b)),
                    &where_text(b),
                );
            }
        }

        let members = class["members"].as_array().cloned().unwrap_or_default();
        section_title(ui, "members", members.len());
        for m in &members {
            if let Some(mid) = u64_of(m) {
                member_row(ui, view, mid, clicked);
            }
        }
        for path in class["disabled"].as_array().into_iter().flatten() {
            let name = str_of(path).rsplit('.').next().unwrap_or("");
            ui.label(
                egui::RichText::new(format!(
                    "{name}: disabled, its condition is false (disabled_components)"
                ))
                .italics()
                .weak(),
            );
        }
    });
}

fn section_title(ui: &mut egui::Ui, title: &str, count: usize) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!("{title} ({count})"))
            .strong()
            .small(),
    );
}

/// One quoted line: the source text in monospace, where it came from beside it.
fn quoted_row(ui: &mut egui::Ui, text: &str, place: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(text).monospace());
        ui.weak(place);
    });
}

/// One member of a class instance: a link to it, its type, and its binding.
fn member_row(ui: &mut egui::Ui, view: &Value, id: u64, clicked: &mut Option<Chosen>) {
    let c = &view["components"][id.to_string()];
    ui.horizontal_wrapped(|ui| {
        if ui.link(str_of(&c["name"])).clicked() {
            *clicked = Some(Some(id));
        }
        ui.weak(str_of(&c["type"]));
        if !c["variability"].is_null() {
            ui.weak(str_of(&c["variability"]));
        }
        let binding = &c["binding"];
        if !binding.is_null() {
            ui.label("=");
            ui.label(egui::RichText::new(quoted(binding)).monospace());
            if binding["from_modification"] == true {
                modification_badge(ui, view);
            } else if binding["in_declaration"] == false {
                ui.weak("set outside its declaration");
            }
            ui.weak(where_text(binding));
        } else if let Some(k) = u64_of(&c["class"]) {
            ui.weak(format!("has class instance {k}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance_view::{SourceFiles, build};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;

    fn qn(path: &str) -> Value {
        json!({ "parts": path.split('.').map(|p| json!([p, []])).collect::<Vec<_>>() })
    }

    const MODEL: &str = "model M\n  Resistor R(R = 0.5);\nend M;\n";
    const LIB: &str =
        "model Resistor\n  parameter Real R = 1;\n  Real v;\nequation\n  v = R*2;\nend Resistor;\n";

    /// The view `instance_view::build` makes of a model `M` holding `R`, whose body has
    /// one equation, a member `R.R` set by a modification, and `R.v`.
    fn view() -> Value {
        let eq_at = LIB.find("v = R*2").unwrap();
        let mod_at = MODEL.find("0.5").unwrap();
        let instantiate = json!({
            "classes": {
                "1": { "owner_component_id": null, "qualified_name": { "parts": [] },
                       "equations": [], "connections": [] },
                "16": {
                    "owner_component_id": 15, "qualified_name": qn("R"), "class_def_id": 149,
                    "source_scope": qn("Lib.Resistor"), "resolved_imports": [],
                    "equations": [{ "source_scope": qn("Lib.Resistor"),
                                    "span": { "source": 2, "start": eq_at, "end": eq_at + 7 } }],
                    "connections": [], "parameter_branch_selections": []
                }
            },
            "components": {
                "15": { "owner_class_id": 1, "qualified_name": qn("R"), "type_name": "Resistor",
                        "variability": "Empty", "causality": "Empty", "is_primitive": false,
                        "source_location": { "source": 1, "start": 10, "end": 18 } },
                "17": { "owner_class_id": 16, "qualified_name": qn("R.R"), "type_name": "Real",
                        "variability": { "Parameter": {} }, "causality": "Empty", "is_primitive": true,
                        "binding_from_modification": true,
                        "binding": { "Terminal": { "span": { "source": 1, "start": mod_at, "end": mod_at + 3 } } },
                        "source_location": { "source": 2, "start": 17, "end": 33 } },
                "18": { "owner_class_id": 16, "qualified_name": qn("R.v"), "type_name": "Real",
                        "variability": "Empty", "causality": "Empty", "is_primitive": true,
                        "source_location": { "source": 2, "start": 40, "end": 47 } }
            },
            "disabled_components": []
        });
        let files = SourceFiles::from_texts(&[(1, "M.mo", MODEL), (2, "Resistor.mo", LIB)]);
        build(&instantiate, &files).expect("one root")
    }

    fn harness(view: Value) -> Harness<'static, (Value, Chosen)> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(
                |ui, (view, chosen): &mut (Value, Chosen)| anatomy_ui(ui, view, "M", chosen),
                (view, None),
            );
        h.run_steps(2);
        h
    }

    /// **Live HRW's Instantiate view shows what the report's card shows**, from the same
    /// data: it opens on the root's body; choosing `R` in the tree shows its component
    /// instance, the class instance it owns with the equation quoted from source and
    /// the class that wrote it, and `R.R`'s binding marked `binding_from_modification`;
    /// following the member link to `R.R` shows the sentences `instance_view` computed
    /// for it, the same strings the report prints. Must-fire: a card that drew nothing
    /// leaves every query empty.
    #[test]
    fn choosing_a_part_shows_its_anatomy() {
        let view = view();
        let rr_reasons: Vec<String> = view["components"]["17"]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(rr_reasons.len(), 2, "the view computed R.R's sentences");
        let mut h = harness(view);
        assert!(
            h.query_by_label("class instance 1: M\u{2019}s own body")
                .is_some()
        );

        h.get_by_label("R  Resistor \u{b7} 1 equation").click();
        h.run_steps(3);
        assert_eq!(h.state().1, Some(15));
        assert!(h.query_by_label("component instance 15: R").is_some());
        assert!(
            h.query_by_label("class instance 16: the class body made for R")
                .is_some()
        );
        assert!(
            h.query_by_label("v = R*2").is_some(),
            "the equation, quoted"
        );
        assert!(
            h.query_by_label("Resistor \u{b7} Resistor.mo, line 5")
                .is_some()
        );
        assert!(h.query_by_label("binding_from_modification").is_some());

        // The member link in the card, not the breadcrumb (both say "R").
        let links: Vec<_> = h.query_all_by_label("R").collect();
        assert!(links.len() >= 2, "breadcrumb and member link");
        links.last().unwrap().click();
        h.run_steps(3);
        assert_eq!(h.state().1, Some(17));
        assert!(h.query_by_label("component instance 17: R.R").is_some());
        for why in &rr_reasons {
            assert!(
                h.query_by_label(why).is_some(),
                "the report's sentence {why:?}"
            );
        }
        assert!(
            h.query_by_label(crate::instance_view::hint("primitive"))
                .is_some()
        );
    }
}
