//! **Finding a variable through a whole compile** (or every instance of one declaration,
//! followed together since 2026-12-23): where the source and every stage
//! mention it, how many times, and the order the arrows visit them in. No drawing.
//!
//! Both windows use it. The rules it follows, and why it is navigation and never part of
//! a question, are in `crate::find_bar`'s module doc, where it lived until 2026-12-10.

use std::collections::HashMap;

use crate::bridge::Seg;
use crate::identifier_index::IdentifierIndex;
use crate::source_mentions::{SourceMention, SourceReferences};
use crate::worker::{StageBundle, StageKind};

/// One stop of the arrows: an occurrence in the source, or a place in a stage's IR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindHit {
    Source(SourceMention),
    Stage(StageKind, Vec<Seg>),
}

/// What the find bar holds. Lives on `App` as `find`.
#[derive(Default)]
pub struct FindState {
    /// The variable being found, as a flat name, or `None`. When several are followed
    /// together (`members`), the first of them.
    pub name: Option<String>,
    /// **Every variable followed together**: the instances of one declaration, followed from
    /// the source (Doug, 2026-12-23: *"following just one of six seems arbitrary"*). Empty
    /// when one variable is followed, which `name` holds alone.
    pub members: Vec<String>,
    /// The text box's contents.
    pub draft: String,
    /// The model's variables, sorted: the names the box accepts and suggests.
    /// Set from the equation sheet, the same list the report offers.
    pub names: Vec<String>,
    /// Every match: the source's first, in source order, then each stage's in
    /// pipeline order, tree order within a stage.
    pub hits: Vec<FindHit>,
    /// The source's matches alone, for the source pane to paint.
    pub source: Vec<SourceMention>,
    /// Name resolution's records for the source on screen (the specimen's file, or a
    /// library model's declaring file), set from each compile: where a variable is
    /// found in the source ([`crate::source_mentions`]).
    pub references: SourceReferences,
    /// Whether the compile reported any resolution for the source at all; without
    /// it, "none in the source" would be a claim nobody checked.
    pub source_known: bool,
    /// Per compilation stage: `None` when it has no IR, else its count.
    pub counts: Vec<(StageKind, Option<usize>)>,
    /// The match last jumped to.
    pub index: Option<usize>,
    /// The names `hits` and `counts` were computed for; `None` forces a recompute.
    pub(crate) computed_for: Option<Vec<String>>,
    /// A refusal to show beside the box, such as an unknown name.
    pub message: Option<String>,
    /// Whether the drop-down of variable names is open under the box.
    pub list_open: bool,
}

impl FindState {
    /// Forget the matches, because the stages they were found in have changed.
    pub fn invalidate(&mut self) {
        self.computed_for = None;
        self.hits.clear();
        self.source.clear();
        self.counts.clear();
        self.index = None;
    }

    /// **The names followed**: every member when several are followed together, else the
    /// one name, else none.
    pub fn followed_names(&self) -> Vec<String> {
        if self.members.is_empty() {
            self.name.iter().cloned().collect()
        } else {
            self.members.clone()
        }
    }

    /// What the box says while following: the name, or for several followed together,
    /// their shared last part and how many (`P_MW (6 instances)`).
    pub fn label(&self) -> Option<String> {
        let name = self.name.as_ref()?;
        if self.members.len() <= 1 {
            return Some(name.clone());
        }
        let leaf = crate::variable_browser::name_parts(name)
            .last()
            .cloned()
            .unwrap_or_else(|| name.clone());
        Some(format!("{leaf} ({} instances)", self.members.len()))
    }

    /// Recompute the matches if the names or the stages changed since last time.
    /// Walks every stage's IR, so it runs on a change, never every frame.
    ///
    /// With several names, every name's matches: the source's in source order, then each
    /// stage's, a place mentioning two of them counted once.
    pub fn refresh(&mut self, stages: &StageBundle) {
        let names = self.followed_names();
        let computed = self.computed_for.as_ref() == Some(&names);
        if computed && (names.is_empty() || !self.counts.is_empty()) {
            return;
        }
        self.hits.clear();
        self.source.clear();
        self.counts.clear();
        self.index = None;
        self.computed_for = Some(names.clone());
        self.source_known = !self.references.is_empty();
        if names.is_empty() {
            return;
        }
        for name in &names {
            for mention in self.references.mentions_of(name) {
                if !self.source.contains(&mention) {
                    self.source.push(mention);
                }
            }
        }
        self.source.sort_by_key(|m| (m.start, m.end));
        self.hits
            .extend(self.source.iter().cloned().map(FindHit::Source));
        for (kind, found) in crate::compile_report::mentions_by_stage(stages, &names) {
            match found {
                None => self.counts.push((kind, None)),
                Some(mut by_name) => {
                    let mut paths: Vec<Vec<Seg>> = Vec::new();
                    for name in &names {
                        for path in by_name.remove(name).unwrap_or_default() {
                            if !paths.contains(&path) {
                                paths.push(path);
                            }
                        }
                    }
                    self.counts.push((kind, Some(paths.len())));
                    self.hits
                        .extend(paths.into_iter().map(|p| FindHit::Stage(kind, p)));
                }
            }
        }
    }

    /// The next (or previous) match, wrapping around, or `None` with no matches.
    pub fn step(&mut self, forward: bool) -> Option<FindHit> {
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
    pub fn count_for(&self, kind: StageKind) -> Option<Option<usize>> {
        self.name.as_ref()?;
        self.counts
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, c)| *c)
    }

    /// The line beside the arrows.
    pub fn status(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        if self.name.is_none() {
            return String::new();
        }
        // With several instances followed, the box holds the first; the status says all.
        let instances = match self.members.len() {
            0 | 1 => String::new(),
            n => format!("{n} instances: "),
        };
        instances + &self.places_status()
    }

    /// Where the followed name was found, or which match is shown.
    fn places_status(&self) -> String {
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
pub fn source_count_label(name: &str, mentions: &[SourceMention]) -> String {
    let via = mentions.iter().filter(|m| m.via.is_some()).count();
    match (mentions.len(), via) {
        (0, _) => format!("{name}: none found in this source"),
        (n, 0) => format!("{name}: {n} found in this source"),
        (n, v) => format!("{name}: {n} found in this source, {v} via a component"),
    }
}

/// The hover on a mention in the source.
pub fn mention_hover(name: &str, via: Option<&str>) -> String {
    match via {
        None => format!("{name}: Rumoca resolved this name to the variable itself"),
        Some(component) => format!(
            "via component {component}: Rumoca resolved this name to {component}, \
             and {name} belongs to it"
        ),
    }
}

/// The hover on every count, the same caveat the report's chips carry.
pub const COUNT_HOVER: &str = "Places this stage\u{2019}s IR refers to the variable: by name, or, in the DAE, by \
     its number in the variables table. Other numbered references (such as the DAE\u{2019}s \
     discrete-equation targets, and later stages\u{2019} registers) are not counted.";

/// The names the drop-down lists for what is in the box: every name when the box
/// is empty or holds the name already being found, otherwise the names containing
/// the text. Only a list of choices; which variable is found is the exact name
/// chosen, never a match on part of one.
pub fn listed_names(state: &FindState) -> Vec<&String> {
    let typed = state.draft.trim();
    let everything = typed.is_empty() || state.name.as_deref() == Some(typed);
    state
        .names
        .iter()
        .filter(|n| everything || n.contains(typed))
        .collect()
}

/// Where a variable comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declaration {
    /// Made by the compiler as `pre(base)`.
    Generated(String),
    /// Declared on this line of the model's source, from 1.
    Line(u32),
    /// Declared in this class, the type of the component it belongs to.
    Class(String),
    Nowhere,
}

impl Declaration {
    /// A synthesized name is checked first, because it also carries a source line,
    /// inherited from the variable it shadows, and reporting that as "declared at
    /// line 41" would send the reader to a declaration of a different variable.
    /// Recognition uses Rumoca's own inverse (`pre_slot_base`), never a string match.
    pub fn of(
        name: &str,
        identifiers: Option<&IdentifierIndex>,
        declaring_classes: &HashMap<String, String>,
    ) -> Self {
        if let Some(base) = rumoca_core::pre_slot_base(name) {
            return Self::Generated(base.to_string());
        }
        let line = identifiers.and_then(|i| i.variables.get(name));
        match (line, declaring_classes.get(name)) {
            (Some(variable), _) => Self::Line(variable.source_line),
            (None, Some(class)) => Self::Class(class.clone()),
            (None, None) => Self::Nowhere,
        }
    }

    /// What to say beside the variable. A class is only introduced: its name is a link.
    pub fn label(&self) -> String {
        match self {
            Self::Generated(base) => format!("\u{2014} generated: pre({base})"),
            Self::Line(line) => format!("\u{2014} declared at line {line}"),
            Self::Class(_) => "\u{2014} in".to_owned(),
            Self::Nowhere => "\u{2014} not declared in this specimen".to_owned(),
        }
    }

    pub fn hover(&self) -> Option<String> {
        match self {
            Self::Generated(_) => Some(
                "Synthesized by DAE pre-lowering, not declared anywhere. A `when` equation \
                 needs a value to hold when no branch fires, and a DAE has no way to say \
                 \u{201c}unchanged\u{201d} \u{2014} so the previous value gets a variable of \
                 its own."
                    .to_owned(),
            ),
            Self::Class(class) => Some(format!(
                "Open {class} \u{2014} the type of the component this variable belongs to. Use \
                 Back to return here."
            )),
            Self::Nowhere => Some(
                "Neither the specimen nor a component type declares this name, so a compiler \
                 phase created it."
                    .to_owned(),
            ),
            Self::Line(_) => None,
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
    }

    /// **Several names followed together** (Doug, 2026-12-23: every instance of one
    /// declaration): each stage counts the places mentioning any of them, a place
    /// mentioning two counted once; the box's label says the shared name and how many.
    #[test]
    fn several_names_are_followed_together() {
        let bundle = StageBundle {
            flatten: Stage::ok(serde_json::json!({
                "variables": { "a.h": {}, "b.h": {} },
                "equations": [
                    { "text": "der(a.h) = -a.h" },
                    { "text": "der(b.h) = a.h - b.h" },
                ]
            })),
            ..Default::default()
        };
        let one = |name: &str| {
            let mut find = FindState {
                name: Some(name.to_owned()),
                ..Default::default()
            };
            find.refresh(&bundle);
            find.count_for(StageKind::Flatten).flatten().unwrap()
        };
        let mut both = FindState {
            name: Some("a.h".to_owned()),
            members: vec!["a.h".to_owned(), "b.h".to_owned()],
            ..Default::default()
        };
        assert_eq!(both.followed_names(), ["a.h", "b.h"]);
        assert_eq!(both.label().as_deref(), Some("h (2 instances)"));
        assert!(
            both.status().starts_with("2 instances: "),
            "{}",
            both.status()
        );
        both.refresh(&bundle);
        let together = both.count_for(StageKind::Flatten).flatten().unwrap();
        assert!(
            together > one("a.h").max(one("b.h")) && together <= one("a.h") + one("b.h"),
            "each place once: {together} from {} and {}",
            one("a.h"),
            one("b.h")
        );
        let single = FindState {
            name: Some("a.h".to_owned()),
            ..Default::default()
        };
        assert_eq!(single.followed_names(), ["a.h"]);
        assert_eq!(single.label().as_deref(), Some("a.h"));
    }

    /// Where a name comes from, said differently for each place: a `pre` value carries the
    /// line of the variable it is made from, which is not its own.
    #[test]
    fn a_name_is_said_to_come_from_where_it_does() {
        let mut index = IdentifierIndex::default();
        for name in ["h", "__pre__.h"] {
            let variable = crate::identifier_index::IndexedVariable {
                name: name.to_owned(),
                kind: "algebraic",
                source_byte_range: (0, 0),
                source_line: 41,
                def_id: None,
                description: None,
            };
            index.variables.insert(name.to_owned(), variable);
        }
        let classes = HashMap::from([("m.w".to_owned(), "Lib.DC".to_owned())]);
        let of = |name: &str| Declaration::of(name, Some(&index), &classes);
        assert!(of("__pre__.h").label().contains("generated: pre(h)"));
        assert!(of("h").label().contains("declared at line 41"));
        assert!(matches!(of("m.w"), Declaration::Class(class) if class == "Lib.DC"));
        assert!(of("m.v").label().contains("not declared"));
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
