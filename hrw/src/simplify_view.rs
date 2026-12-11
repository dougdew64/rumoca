//! **What Simplify did to DAE construction's system** — the Simplify stage's
//! transformation (charter Decision 22), as an explanatory layer over Rumoca's record of it
//! (Decision 21).
//!
//! The record is the Simplify stage's own value (`worker::preparation::simplify_stage`),
//! read from the real solve preparation: the four source transforms solve lowering runs
//! before any structural analysis, each with the shapes it was given and returned, the
//! **input equation each output equation was rebuilt from** (recorded by the rebuild,
//! `rumoca_phase_structural::preparation_trace::start_owner_maps`, added 2026-12-04), and
//! each rewritten equation before and after; plus the alias quotient's classes. This module
//! turns that into sentences, readable alias classes and before/after pairs, computed once
//! for the window and the report alike (charter Decision 20).
//!
//! **Nothing is inferred.** A rewritten equation is paired with the one it rewrote by the
//! recorded map, never by position; when a transform recorded no map, its equations are
//! listed without a way back, and the view says so.

use serde_json::{Value, json};

/// One equation a transform rewrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    /// Its owner ordinal in the transform's output.
    pub owner: usize,
    /// Its first scalar row in that output, the `k` every other pane spells `f_x[k]`.
    /// Rumoca recorded it during the run (`RewrittenEquation::row`); the owner
    /// ordinal is not a row once a family or array residual owns several rows.
    /// `None` when Rumoca could not count it, or the record predates the field.
    pub row: Option<usize>,
    /// The owner of the DAE stage's system it descends from, through every earlier
    /// transform's recorded map; `None` when some map is missing.
    pub dae_owner: Option<usize>,
    pub before: String,
    pub after: String,
}

impl Rewritten {
    /// Its name on both surfaces: `f_x[k]` for its first scalar row, as the other
    /// panes spell an equation. Without a recorded row it is named by owner ordinal,
    /// in words, because `f_x[owner]` would claim a row it may not be.
    pub fn label(&self) -> String {
        match self.row {
            Some(row) => format!("f_x[{row}]"),
            None => format!("owner {}", self.owner),
        }
    }
}

/// One of the four source transforms, as it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transform {
    /// Rumoca's name (`quotient_aliases`).
    pub name: String,
    /// What it does, in a phrase.
    pub meaning: String,
    pub changed: bool,
    /// Whether its rebuild recorded where each equation came from.
    pub recorded: bool,
    /// Its continuous equation count before and after.
    pub equations: (u64, Option<u64>),
    pub rewritten: Vec<Rewritten>,
}

/// One alias class the quotient merged: the representative, and each eliminated member
/// with its sign (`member = ±representative`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasClass {
    pub representative: String,
    pub members: Vec<(String, bool)>,
    /// States of the class that keep their role and their defining equation.
    pub retained_states: Vec<String>,
}

impl Transform {
    /// Its section heading in the Transforms view, on both surfaces.
    pub fn heading(&self) -> String {
        format!(
            "{}: the {} equations it rewrote",
            self.name,
            self.rewritten.len()
        )
    }
}

impl AliasClass {
    /// Its section heading in the Transforms view, on both surfaces.
    pub fn heading(&self) -> String {
        format!(
            "{} stands for {} other variable{}",
            self.representative,
            self.members.len(),
            if self.members.len() == 1 { "" } else { "s" }
        )
    }

    /// The states that keep their role, as the Transforms view words them; `None` when
    /// the class has none.
    pub fn retained_line(&self) -> Option<String> {
        (!self.retained_states.is_empty()).then(|| {
            format!(
                "States that keep their role and their defining equation: {}",
                self.retained_states.join(", ")
            )
        })
    }

    /// Each member as the equation that makes it an alias: `src.i = −L.i`.
    pub fn member_equations(&self) -> Vec<String> {
        self.members
            .iter()
            .map(|(name, negated)| {
                format!(
                    "{name} = {}{}",
                    if *negated { "\u{2212}" } else { "" },
                    self.representative
                )
            })
            .collect()
    }
}

/// Simplify's transformation of one model, as recorded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SimplifyView {
    pub transforms: Vec<Transform>,
    pub classes: Vec<AliasClass>,
    /// Classes the quotient found and left unchanged, with Rumoca's reason.
    pub unchanged: Vec<(Vec<String>, String)>,
    /// For each equation owner of the system Simplify hands on, the DAE stage's owner it
    /// descends from, through every transform's recorded map; `None` when some map is
    /// missing. What a later stage's backward link to the DAE reads.
    pub to_dae: Option<Vec<usize>>,
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// What an alias class is, under the merged classes' heading, on both surfaces.
pub const CLASSES_NOTE: &str = "Each class is a set of variables Rumoca found equal or opposite, \
     through equations of the form a = b or a = \u{2212}b. One representative stays; each other \
     member is read through it.";

/// The Transforms view when Simplify recorded its transforms and none of them rewrote an
/// equation or merged a class: said, so the view is never blank.
pub const NOTHING_REWRITTEN: &str = "No transform rewrote an equation, and quotient_aliases \
     merged no alias class: Simplify handed on the system DAE construction made.";

impl SimplifyView {
    /// Whether the Transforms view has anything to list.
    pub fn has_rewrites(&self) -> bool {
        self.transforms
            .iter()
            .any(|t| t.changed && !t.rewritten.is_empty())
            || !self.classes.is_empty()
            || !self.unchanged.is_empty()
    }

    /// The merged classes' heading.
    pub fn classes_heading(&self) -> String {
        format!(
            "The alias classes quotient_aliases merged ({})",
            self.classes.len()
        )
    }

    /// The unchanged classes' heading.
    pub fn unchanged_heading(&self) -> String {
        format!("Alias classes left unchanged ({})", self.unchanged.len())
    }

    /// One unchanged class, with Rumoca's reason.
    pub fn unchanged_line(members: &[String], reason: &str) -> String {
        format!("{} \u{2014} {reason}", members.join(", "))
    }

    /// Build from the Simplify stage's value. `None` when it records no transform (the
    /// preparation did not reach them).
    pub fn build(simplify: &Value) -> Option<Self> {
        let transforms = simplify["transforms"].as_array()?;
        if transforms.is_empty() {
            return None;
        }
        // Each system's owner → the DAE stage's owner; `None` once a map is missing.
        // The first transform's input is the DAE stage's system itself, whose owners
        // are its residual equations AND its structured families: seeding from the
        // residuals alone (as until 2026-12-09) cut the map short by one entry per
        // family, so an owner after a family lost its back-link.
        let before = &transforms[0]["before"];
        let mut to_dae: Option<Vec<usize>> = before["continuous_equations"]
            .as_u64()
            .zip(before["continuous_families"].as_u64())
            .map(|(equations, families)| (0..(equations + families) as usize).collect());
        let mut out = Vec::new();
        for t in transforms {
            let changed = t["changed"].as_bool().unwrap_or(false);
            let sources: Option<Vec<usize>> = t["sources"].as_array().map(|s| {
                s.iter()
                    .filter_map(|v| v.as_u64().map(|n| n as usize))
                    .collect()
            });
            let input_to_dae = to_dae.clone();
            let rewritten = t["rewritten"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| {
                    let source_owner = r["source_owner"].as_u64().map(|n| n as usize);
                    Rewritten {
                        owner: r["owner"].as_u64().unwrap_or_default() as usize,
                        row: r["row"].as_u64().map(|n| n as usize),
                        dae_owner: source_owner
                            .and_then(|s| input_to_dae.as_ref()?.get(s).copied()),
                        before: str_of(&r["before_equation"]),
                        after: str_of(&r["after_equation"]),
                    }
                })
                .collect();
            if changed {
                to_dae = match (&sources, &to_dae) {
                    (Some(sources), Some(map)) => sources
                        .iter()
                        .map(|s| map.get(*s).copied())
                        .collect::<Option<Vec<_>>>(),
                    _ => None,
                };
            }
            out.push(Transform {
                name: str_of(&t["transform"]),
                meaning: str_of(&t["what_it_does"]),
                changed,
                recorded: sources.is_some(),
                equations: (
                    t["before"]["continuous_equations"]
                        .as_u64()
                        .unwrap_or_default(),
                    t["after"]["continuous_equations"].as_u64(),
                ),
                rewritten,
            });
        }
        let mut classes = Vec::new();
        let mut unchanged = Vec::new();
        for quotient in simplify["alias_quotients"].as_array().into_iter().flatten() {
            for class in quotient["classes"].as_array().into_iter().flatten() {
                if let Some(q) = class.get("quotiented") {
                    classes.push(AliasClass {
                        representative: str_of(&q["representative"]),
                        members: q["eliminated"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|m| (str_of(&m["name"]), m["negated"].as_bool().unwrap_or(false)))
                            .collect(),
                        retained_states: q["retained_states"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(str_of)
                            .collect(),
                    });
                } else if let Some(u) = class.get("unchanged") {
                    unchanged.push((
                        u["members"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(str_of)
                            .collect(),
                        str_of(&u["reason"]),
                    ));
                }
            }
        }
        Some(SimplifyView {
            transforms: out,
            classes,
            unchanged,
            to_dae,
        })
    }

    /// **The transformation in a few sentences**: what Simplify ran, what each part did,
    /// and what it left the same. Every count is read from the record.
    pub fn summary(&self) -> Vec<String> {
        let changed = self.transforms.iter().filter(|t| t.changed).count();
        let mut out = vec![format!(
            "Simplify ran Rumoca's {} source transforms on DAE construction's system, in this \
             order, each reading the previous one's output; {changed} of them changed it.",
            self.transforms.len()
        )];
        for t in &self.transforms {
            let what = if !t.changed {
                "changed nothing".to_owned()
            } else if !t.recorded {
                "changed the system; its rebuild recorded no map, so its equations cannot be \
                 traced back"
                    .to_owned()
            } else {
                let mut what = format!(
                    "rewrote {} of its {} equations",
                    t.rewritten.len(),
                    t.equations.0
                );
                if t.name == "quotient_aliases" && !self.classes.is_empty() {
                    let merged: usize = self.classes.iter().map(|c| c.members.len()).sum();
                    what.push_str(&format!(
                        ", after merging {} onto {}",
                        if merged == 1 {
                            "1 variable".to_owned()
                        } else {
                            format!("{merged} variables")
                        },
                        if self.classes.len() == 1 {
                            "1 representative".to_owned()
                        } else {
                            format!("{} representatives", self.classes.len())
                        }
                    ));
                }
                what
            };
            out.push(format!("{} ({}): {what}.", t.name, t.meaning));
        }
        let first = self.transforms.first().map(|t| t.equations.0);
        let last = self
            .transforms
            .iter()
            .rev()
            .find_map(|t| t.equations.1)
            .or(first);
        if changed > 0 && first == last {
            // The alias reason only where aliases were merged: another transform keeping the
            // count is a different fact.
            let merged_aliases = !self.classes.is_empty()
                && self
                    .transforms
                    .iter()
                    .any(|t| t.name == "quotient_aliases" && t.changed);
            out.push(if merged_aliases {
                format!(
                    "The system kept its {} equations: a merged variable stays a computed \
                     variable, read through \u{00b1} its representative, so what changed is the \
                     equations' text.",
                    first.unwrap_or_default()
                )
            } else {
                format!(
                    "The system kept its {} equations; what changed is their text.",
                    first.unwrap_or_default()
                )
            });
        }
        out
    }

    /// The DAE stage's owner that owner `owner` of Simplify's output descends from.
    pub fn dae_owner(&self, owner: usize) -> Option<usize> {
        self.to_dae.as_ref()?.get(owner).copied()
    }

    /// The report's form.
    pub fn to_json(&self) -> Value {
        // Every heading and sentence is composed here, so the page and the window draw
        // the same words.
        json!({
            "nothing": (!self.has_rewrites()).then_some(NOTHING_REWRITTEN),
            "classes_heading": self.classes_heading(),
            "classes_note": CLASSES_NOTE,
            "unchanged_heading": self.unchanged_heading(),
            "transforms": self.transforms.iter().map(|t| json!({
                "name": t.name,
                "heading": t.heading(),
                "changed": t.changed,
                "rewritten": t.rewritten.iter().map(|r| json!({
                    "owner": r.owner, "label": r.label(), "dae_owner": r.dae_owner,
                    "before": r.before, "after": r.after,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "classes": self.classes.iter().map(|c| json!({
                "representative": c.representative,
                "heading": c.heading(),
                "equations": c.member_equations(),
                "retained": c.retained_line(),
            })).collect::<Vec<_>>(),
            "unchanged": self.unchanged.iter()
                .map(|(members, reason)| Self::unchanged_line(members, reason))
                .collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stage value shaped as `simplify_stage` writes it: the quotient merges `R.i` and
    /// `src.i` onto `L.i` and rewrites equation 1, and constant folding then rewrites the
    /// equation the quotient's output owner 1 became — which came from the DAE's owner 1.
    fn stage() -> Value {
        let shape = |n: u64| json!({ "continuous_equations": n, "continuous_families": 0 });
        json!({
            "transforms": [
                { "transform": "fold_evaluable_parameters", "what_it_does": "folds",
                  "changed": false, "before": shape(3), "after": null, "sources": null, "rewritten": [] },
                { "transform": "quotient_aliases", "what_it_does": "merges aliases",
                  "changed": true, "before": shape(3), "after": shape(3), "sources": [0, 1, 2],
                  "rewritten": [{ "owner": 1, "source_owner": 1,
                                  "before_equation": "0 = R.i - src.i", "after_equation": "0 = L.i - L.i" }] },
                { "transform": "fold_constant_values", "what_it_does": "folds constants",
                  "changed": true, "before": shape(3), "after": shape(3), "sources": [0, 2, 1],
                  "rewritten": [{ "owner": 2, "source_owner": 1,
                                  "before_equation": "0 = L.i - L.i", "after_equation": "0 = 0" }] },
            ],
            "alias_quotients": [{ "classes": [
                { "quotiented": { "representative": "L.i",
                  "eliminated": [{ "name": "R.i", "negated": false }, { "name": "src.i", "negated": true }],
                  "retained_states": [] } },
                { "unchanged": { "members": ["a", "b"], "reason": "BothStates" } },
            ]}],
        })
    }

    /// **A rewritten equation leads back to the DAE equation it descends from through the
    /// recorded maps, never by position**: constant folding's output owner 2 came from the
    /// quotient's owner 1, which came from the DAE's owner 1.
    #[test]
    fn a_rewritten_equation_leads_back_through_the_recorded_maps() {
        let view = SimplifyView::build(&stage()).unwrap();
        let folded = &view.transforms[2].rewritten[0];
        assert_eq!(folded.owner, 2);
        assert_eq!(folded.dae_owner, Some(1), "2 → quotient's 1 → DAE's 1");
        assert_eq!(view.transforms[1].rewritten[0].dae_owner, Some(1));
        assert_eq!(
            view.classes[0].member_equations(),
            vec!["R.i = L.i".to_owned(), "src.i = \u{2212}L.i".to_owned()]
        );
        assert_eq!(view.unchanged.len(), 1);
        let summary = view.summary().join("\n");
        assert!(summary.contains("2 of them changed it"), "{summary}");
        assert!(
            summary.contains("merging 2 variables onto 1 representative"),
            "{summary}"
        );
        assert!(summary.contains("kept its 3 equations"), "{summary}");
    }

    /// **A family in the DAE stage's system is an owner too, and a rewrite is named by
    /// its row.** The map from Simplify's owners to the DAE's was seeded from the residual
    /// count alone, so with one family among three owners an owner past it had no entry;
    /// and a rewrite was labelled `f_x[owner]`, a row it was not (2026-12-09).
    #[test]
    fn a_family_is_an_owner_and_a_rewrite_is_named_by_its_row() {
        let mut stage = stage();
        // The first transform's input: 2 residuals and 1 family, still 3 owners.
        stage["transforms"][0]["before"] =
            json!({ "continuous_equations": 2, "continuous_families": 1 });
        stage["transforms"][2]["rewritten"][0]["row"] = json!(9);
        let view = SimplifyView::build(&stage).unwrap();
        let folded = &view.transforms[2].rewritten[0];
        assert_eq!(
            folded.dae_owner,
            Some(1),
            "the owner past the family keeps its link"
        );
        assert_eq!(folded.label(), "f_x[9]");
        assert_eq!(
            view.transforms[1].rewritten[0].label(),
            "owner 1",
            "without a recorded row it is named by ordinal, in words, not as a row",
        );
        assert_eq!(
            view.to_json()["transforms"][2]["rewritten"][0]["label"],
            "f_x[9]"
        );
    }

    /// **A transform whose rebuild recorded no map breaks the way back, and says so** —
    /// rather than falling back to position.
    #[test]
    fn a_missing_map_is_stated_not_assumed() {
        let mut stage = stage();
        stage["transforms"][1]["sources"] = Value::Null;
        let view = SimplifyView::build(&stage).unwrap();
        assert_eq!(view.transforms[2].rewritten[0].dae_owner, None);
        assert!(view.summary().join("\n").contains("recorded no map"));
    }

    /// **A Simplify that rewrote nothing says so** rather than leaving the view blank, and
    /// one that rewrote something does not.
    #[test]
    fn a_simplify_that_rewrote_nothing_says_so() {
        let view = SimplifyView {
            transforms: vec![Transform {
                name: "quotient_aliases".to_owned(),
                meaning: "merges aliases".to_owned(),
                changed: true,
                recorded: true,
                equations: (2, Some(2)),
                rewritten: vec![Rewritten {
                    owner: 1,
                    // A row that is not the owner ordinal, as after a family: the
                    // label must name the row (`f_x[3]`), never `f_x[1]`.
                    row: Some(3),
                    dae_owner: Some(1),
                    before: "0 = R.i - src.i".to_owned(),
                    after: "0 = L.i + L.i".to_owned(),
                }],
            }],
            classes: vec![AliasClass {
                representative: "L.i".to_owned(),
                members: vec![("src.i".to_owned(), true)],
                retained_states: Vec::new(),
            }],
            unchanged: Vec::new(),
            to_dae: Some(vec![0, 1]),
        };
        let mut idle = view.clone();
        idle.transforms[0].changed = false;
        idle.transforms[0].rewritten.clear();
        idle.classes.clear();
        assert_eq!(idle.to_json()["nothing"], NOTHING_REWRITTEN);

        let busy = view.to_json();
        assert!(busy["nothing"].is_null());
        assert_eq!(
            busy["transforms"][0]["heading"],
            "quotient_aliases: the 1 equations it rewrote"
        );
        assert_eq!(
            busy["classes"][0]["heading"],
            "L.i stands for 1 other variable"
        );
        assert_eq!(busy["classes_note"], CLASSES_NOTE);
    }
}
