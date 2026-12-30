//! **The map of the full stack HRW teaches**: layers, the ideas in each, and the links
//! between them (Doug, 2026-12-30).
//!
//! The map is one data file, `docs/stack-map.json`. The readable document,
//! `docs/stack-map.md`, is written from it by `cargo run -p hrw --example gen_stack_map`,
//! and a test fails when the two disagree, so nobody edits the document by hand.
//!
//! Every idea and link has a permanent ID that other projects refer to: its wording may
//! change, its ID never does.
//!
//! Each idea and link also names what HRW does for it ([`Support`]), judged from what is
//! there today. An empty cell is an honest answer, not a task.
//!
//! The map describes a subject and HRW. It never describes its reader.

use std::fmt::Write as _;
use std::path::PathBuf;

/// A source, and the part of it that was read.
type Citation = (String, String);

/// One thing in HRW that serves an idea or a link. Each is checked to exist, and a walk, a
/// file or a document carries the words that make it the right one, so that a rewrite which
/// drops the idea fails the test.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Support {
    /// A stage's view, as an `hrw://stage/` link names it: `Structural/MatchingAnim`.
    View(String),
    /// A committed walk's folder, a stop counted from 1, and words in that stop.
    Walk(String, usize, String),
    /// Real code in this repository, by path from `hrw/`, and words in it.
    Code(String, String),
    /// A document in this repository that names a source for the idea, and words in it.
    Document(String, String),
}

/// How far HRW passes one part of the test for green.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Yes,
    Partly,
    No,
}

/// **What Claude and Doug agreed about one idea or link**: the three-part test (charter
/// Decision 25). It judges HRW, never its user.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    /// The day Doug agreed.
    pub agreed: String,
    /// It can be seen happening in a real run; a verdict, and where or why not.
    pub see: (Verdict, String),
    /// HRW explains it there.
    pub explained: (Verdict, String),
    /// Something can be changed, and the result seen to change.
    pub change: (Verdict, String),
}

impl Review {
    fn passes(&self) -> bool {
        [&self.see, &self.explained, &self.change]
            .iter()
            .all(|part| part.0 == Verdict::Yes)
    }
}

/// What HRW does for an idea or a link: the colour of its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Doug agreed that HRW really teaches it, from a real run or real code.
    Shows,
    /// Claude named something that might, and the two have not reviewed it yet.
    Proposed,
    /// Names a source to read.
    PointsTo,
    Nothing,
}

impl Level {
    pub const ALL: [Level; 4] = [
        Level::Shows,
        Level::Proposed,
        Level::PointsTo,
        Level::Nothing,
    ];

    pub fn of(support: &[Support], review: Option<&Review>) -> Level {
        let points = |s: &Support| matches!(s, Support::Document(..));
        if review.is_some_and(Review::passes) {
            Level::Shows
        } else if support.is_empty() {
            Level::Nothing
        } else if support.iter().all(points) {
            Level::PointsTo
        } else if review.is_some() {
            Level::Nothing
        } else {
            Level::Proposed
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::Shows => "shows it",
            Level::Proposed => "not reviewed",
            Level::PointsTo => "points to it",
            Level::Nothing => "none",
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StackMap {
    /// Where the map stands, printed at the top of the document.
    pub status: String,
    /// The day the citations were checked against their sources.
    pub checked: String,
    pub sources: Vec<Source>,
    /// Top to bottom.
    pub layers: Vec<Layer>,
    pub ideas: Vec<Idea>,
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    pub title: String,
    pub about: String,
}

/// One idea. Its layer is the first part of its ID: `linux.timers` is in `linux`.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Idea {
    pub id: String,
    pub name: String,
    pub text: String,
    /// What the text was checked against.
    pub from: Vec<Citation>,
    /// What has not been checked, when something has not.
    pub unchecked: Option<String>,
    /// Why the charter puts this off, when it does.
    pub deferred: Option<String>,
    /// The models, runs or code that can show it.
    pub examples: Vec<String>,
    /// What HRW has for it today; empty when it has nothing.
    pub support: Vec<Support>,
    /// The review, once there has been one. Nothing is green without it.
    pub review: Option<Review>,
}

/// How ideas in different layers depend on one another, as a path through them.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub id: String,
    pub name: String,
    pub path: Vec<String>,
    pub text: String,
    /// When the link holds, and when it does not.
    pub applies: String,
    pub from: Vec<Citation>,
    pub unchecked: Option<String>,
    pub examples: Vec<String>,
    /// What HRW has for it today; empty when it has nothing.
    pub support: Vec<Support>,
    /// The review, once there has been one. Nothing is green without it.
    pub review: Option<Review>,
}

pub fn json_path() -> PathBuf {
    crate::manifest_path!("docs", "stack-map.json").into()
}

pub fn grid_path() -> PathBuf {
    crate::manifest_path!("docs", "stack-map.svg").into()
}

/// The record of what has been demonstrated, by the map's IDs.
pub fn record_path() -> PathBuf {
    crate::manifest_path!("docs", "learned.md").into()
}

/// The entries of the record that name no idea or link: an entry is a `###` heading, and
/// carries the ID in backticks.
pub fn record_problems(record: &str, map: &StackMap) -> Vec<String> {
    record
        .lines()
        .filter_map(|line| line.strip_prefix("### "))
        .filter(|heading| {
            let id = heading.split('`').nth(1).unwrap_or_default();
            !map.ideas.iter().any(|i| i.id == id) && !map.links.iter().any(|l| l.id == id)
        })
        .map(|heading| format!("no idea or link in the map: {heading}"))
        .collect()
}

pub fn document_path() -> PathBuf {
    crate::manifest_path!("docs", "stack-map.md").into()
}

/// Read the map from the repository.
pub fn load() -> Result<StackMap, String> {
    let path = json_path();
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Where committed walks are, by folder name.
fn walk_file(folder: &str) -> Option<PathBuf> {
    fn find(dir: &std::path::Path, folder: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if entry.file_name() == *folder {
                return Some(path.join("walk.json"));
            }
            if let Some(found) = find(&path, folder) {
                return Some(found);
            }
        }
        None
    }
    find(crate::manifest_path!("walks").as_ref(), folder)
}

/// What is wrong with one support, if anything: its target is missing, or no longer says
/// the words it was chosen for.
fn support_problem(support: &Support) -> Option<String> {
    match support {
        Support::View(view) => crate::links::parse_hrw_link(&format!("hrw://stage/{view}"))
            .is_none()
            .then(|| format!("no view {view}")),
        Support::Walk(folder, stop, words) => {
            let walk = walk_file(folder)
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
            let Some(walk) = walk else {
                return Some(format!("no committed walk {folder}"));
            };
            let at = &walk["stops"][stop.wrapping_sub(1)];
            let says = |field: &str| at[field].as_str().is_some_and(|t| t.contains(words));
            (!says("text") && !says("why"))
                .then(|| format!("stop {stop} of {folder} does not say {words:?}"))
        }
        Support::Code(path, words) | Support::Document(path, words) => {
            let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
            let says = std::fs::read_to_string(file).is_ok_and(|t| t.contains(words));
            (!says).then(|| format!("{path} does not say {words:?}"))
        }
    }
}

/// The layer an ID belongs to: what comes before its first dot.
fn layer_of(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

/// `layer.some-name`, in lower case.
fn well_formed(id: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    match id.split_once('.') {
        Some((layer, name)) => part(layer) && part(name),
        None => false,
    }
}

impl Idea {
    pub fn level(&self) -> Level {
        Level::of(&self.support, self.review.as_ref())
    }
}

impl Link {
    pub fn level(&self) -> Level {
        Level::of(&self.support, self.review.as_ref())
    }
}

impl StackMap {
    /// Everything wrong with the map, in words. Empty when it is sound.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for id in self
            .ideas
            .iter()
            .map(|i| &i.id)
            .chain(self.links.iter().map(|l| &l.id))
        {
            if !well_formed(id) {
                out.push(format!("{id}: an ID is `layer.name`, in lower case"));
            }
            if !seen.insert(id) {
                out.push(format!("{id}: used twice"));
            }
        }
        let reviewed = self.ideas.iter().map(|i| (&i.id, &i.review, &i.support));
        let reviewed = reviewed.chain(self.links.iter().map(|l| (&l.id, &l.review, &l.support)));
        for (id, review, support) in reviewed {
            let shows = support.iter().any(|s| !matches!(s, Support::Document(..)));
            if review.as_ref().is_some_and(Review::passes) && !shows {
                out.push(format!("{id}: green, but names nothing that shows it"));
            }
        }
        for idea in &self.ideas {
            if !self.layers.iter().any(|l| l.id == layer_of(&idea.id)) {
                out.push(format!("{}: no such layer", idea.id));
            }
            self.check_support(
                &idea.id,
                &idea.from,
                idea.unchecked.as_ref(),
                &idea.examples,
                &mut out,
            );
            for problem in idea.support.iter().filter_map(support_problem) {
                out.push(format!("{}: {problem}", idea.id));
            }
        }
        for link in &self.links {
            if layer_of(&link.id) != "link" {
                out.push(format!("{}: a link's ID starts with `link.`", link.id));
            }
            for step in &link.path {
                if !self.ideas.iter().any(|i| &i.id == step) {
                    out.push(format!("{}: no idea {step}", link.id));
                }
            }
            let layers: std::collections::BTreeSet<_> =
                link.path.iter().map(|s| layer_of(s)).collect();
            if layers.len() < 2 {
                out.push(format!("{}: a link joins at least two layers", link.id));
            }
            self.check_support(
                &link.id,
                &link.from,
                link.unchecked.as_ref(),
                &link.examples,
                &mut out,
            );
            for problem in link.support.iter().filter_map(support_problem) {
                out.push(format!("{}: {problem}", link.id));
            }
            // HRW cannot show how ideas depend on one another while one of them is not shown.
            if link.level() == Level::Shows {
                for idea in self.ideas.iter().filter(|i| link.path.contains(&i.id)) {
                    if idea.level() != Level::Shows {
                        out.push(format!("{}: shown, but {} is not", link.id, idea.id));
                    }
                }
            }
        }
        out
    }

    /// Something either cites a source on the list or says what is unchecked, and says what
    /// can show it, even when that is "none yet".
    fn check_support(
        &self,
        id: &str,
        from: &[Citation],
        unchecked: Option<&String>,
        examples: &[String],
        out: &mut Vec<String>,
    ) {
        for (source, _) in from {
            if !self.sources.iter().any(|s| &s.id == source) {
                out.push(format!("{id}: no source {source}"));
            }
        }
        if from.is_empty() && unchecked.is_none() {
            out.push(format!(
                "{id}: cites nothing and does not say it is unchecked"
            ));
        }
        if examples.is_empty() {
            out.push(format!("{id}: names no example, not even \"none yet\""));
        }
    }

    /// The readable document.
    pub fn to_markdown(&self) -> String {
        let mut out = String::from(
            "# The map of the stack\n\n\
             **Purpose:** the ideas HRW helps teach, from evidence down to hardware, and how they depend on one another.\n",
        );
        let _ = writeln!(out, "**Status:** {}.", self.status);
        out.push_str(
            "**Read when:** choosing what a feature or a walk should teach, or looking up an ID.\n\n\
             *Generated from [`stack-map.json`](stack-map.json) by `cargo run -p hrw --example gen_stack_map`. \
             Edit that file, not this one.*\n\n",
        );
        let _ = writeln!(
            out,
            "{} ideas in {} layers, and {} links. Sources were checked on {}; whatever was not \
             checked says so.\n",
            self.ideas.len(),
            self.layers.len(),
            self.links.len(),
            self.checked
        );
        out.push_str(
            "## The grid\n\n\
             ![The grid: layers as rows, ideas as cells, links as lines](stack-map.svg)\n\n\
             **The colors describe HRW, never its user.** *Shows it*: Doug has agreed that HRW \
             really teaches the idea: it can be seen happening in a real run, HRW explains it there, and changing \
             something changes the result. *Not reviewed*: Claude has named a view, a \
             walk or code that might, and the two have not reviewed it yet. *Points to it*: a document here \
             names a source for it. *None*: nothing, or a review found that a part \
             of that test is missing; each layer's table says which part. The sources this map was checked against do not \
             count, or no cell would be empty. An empty cell is not a task. Numbers in a cell are its links.\n\n",
        );
        self.write_counts(&mut out);
        out.push_str("## Links\n\n");
        for (number, link) in self.links.iter().enumerate() {
            let _ = writeln!(
                out,
                "### {}. {}\n\n`{}`: {}\n",
                number + 1,
                link.name,
                link.id,
                arrows(&link.path)
            );
            let _ = writeln!(
                out,
                "{}\n\n- **Where it applies:** {}",
                link.text, link.applies
            );
            self.write_support(
                &mut out,
                &link.from,
                link.unchecked.as_ref(),
                &link.examples,
                &link.support,
                link.level(),
            );
            out.push('\n');
        }
        for layer in &self.layers {
            let _ = writeln!(out, "## {}\n\n{}\n", layer.title, layer.about);
            self.write_reviews(layer, &mut out);
            for idea in self.ideas.iter().filter(|i| layer_of(&i.id) == layer.id) {
                let _ = writeln!(out, "**{}** (`{}`). {}\n", idea.name, idea.id, idea.text);
                self.write_support(
                    &mut out,
                    &idea.from,
                    idea.unchecked.as_ref(),
                    &idea.examples,
                    &idea.support,
                    idea.level(),
                );
                if let Some(why) = &idea.deferred {
                    let _ = writeln!(out, "- **Deferred:** {why}");
                }
                out.push('\n');
            }
        }
        out.push_str("## Sources\n\n");
        for source in &self.sources {
            let _ = writeln!(out, "- [{}]({})", source.title, source.url);
        }
        out
    }

    /// How many ideas in each layer HRW shows, points to, or has nothing for.
    fn write_counts(&self, out: &mut String) {
        out.push_str(
            "| Layer | shows it | not reviewed | points to it | none |\n|---|---|---|---|---|\n",
        );
        let count = |levels: &[Level]| {
            Level::ALL
                .map(|l| levels.iter().filter(|x| **x == l).count().to_string())
                .join(" | ")
        };
        for layer in &self.layers {
            let ideas: Vec<_> = self
                .ideas
                .iter()
                .filter(|i| layer_of(&i.id) == layer.id)
                .map(Idea::level)
                .collect();
            let _ = writeln!(out, "| {} | {} |", layer.title, count(&ideas));
        }
        let links: Vec<_> = self.links.iter().map(Link::level).collect();
        let _ = writeln!(out, "| *Links* | {} |\n", count(&links));
    }

    /// The reviews of a layer's ideas, as the table they were agreed in.
    fn write_reviews(&self, layer: &Layer, out: &mut String) {
        let reviewed: Vec<(&Idea, &Review)> = self
            .ideas
            .iter()
            .filter(|i| layer_of(&i.id) == layer.id)
            .filter_map(|i| Some((i, i.review.as_ref()?)))
            .collect();
        if reviewed.is_empty() {
            return;
        }
        out.push_str(
            "| Idea | See it in a run | HRW explains it | Change it, see the result | Agreed |\n\
             |---|---|---|---|---|\n",
        );
        for (idea, review) in reviewed {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                idea.name,
                part(&review.see),
                part(&review.explained),
                part(&review.change),
                review.agreed
            );
        }
        out.push('\n');
    }

    fn write_support(
        &self,
        out: &mut String,
        from: &[Citation],
        unchecked: Option<&String>,
        examples: &[String],
        support: &[Support],
        level: Level,
    ) {
        if support.is_empty() {
            let _ = writeln!(out, "- **HRW today:** {}", level.label());
        } else {
            let by: Vec<String> = support.iter().map(describe).collect();
            let how = match level {
                Level::Shows | Level::PointsTo => ":",
                Level::Proposed | Level::Nothing => "; the closest is",
            };
            let _ = writeln!(
                out,
                "- **HRW today:** {}{how} {}",
                level.label(),
                by.join("; ")
            );
        }
        let _ = writeln!(out, "- **Could be shown with:** {}", examples.join("; "));
        if !from.is_empty() {
            let cited: Vec<String> = from
                .iter()
                .map(|(id, part)| {
                    let title = self
                        .sources
                        .iter()
                        .find(|s| &s.id == id)
                        .map_or(id, |s| &s.title);
                    format!("{title}: {part}")
                })
                .collect();
            let _ = writeln!(out, "- **Checked against:** {}", cited.join("; "));
        }
        if let Some(what) = unchecked {
            let _ = writeln!(out, "- **Unchecked:** {what}");
        }
    }
}

/// One part of a review, for its table.
fn part((verdict, note): &(Verdict, String)) -> String {
    let word = match verdict {
        Verdict::Yes => "**yes**",
        Verdict::Partly => "**partly**",
        Verdict::No => "no",
    };
    if note.is_empty() {
        word.to_owned()
    } else {
        format!("{word}: {note}")
    }
}

/// One support, for the document, linked where a file can be opened.
fn describe(support: &Support) -> String {
    match support {
        Support::View(view) => format!("the `{view}` view"),
        Support::Walk(folder, stop, _) => {
            let model = folder.rsplit_once('-').map_or(folder.as_str(), |(m, _)| m);
            let link = walk_file(folder)
                .and_then(|p| {
                    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                    Some(
                        p.strip_prefix(root)
                            .ok()?
                            .to_string_lossy()
                            .replace("\\", "/"),
                    )
                })
                .unwrap_or_default();
            format!("[walk {model}](../{link}), stop {stop}")
        }
        Support::Code(path, _) | Support::Document(path, _) => {
            let name = path.rsplit('/').next().unwrap_or(path);
            format!("[{name}](../{path})")
        }
    }
}

/// A link's path as IDs joined by arrows.
fn arrows(path: &[String]) -> String {
    path.iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(" → ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_is_sound() {
        assert_eq!(load().unwrap().problems(), Vec::<String>::new());
    }

    #[test]
    fn the_grid_is_current() {
        assert_eq!(
            std::fs::read_to_string(grid_path()).unwrap(),
            load().unwrap().to_svg(),
            "docs/stack-map.svg is stale: cargo run -p hrw --example gen_stack_map"
        );
    }

    /// Every entry in the record names something on the map, and a wrong one is reported.
    #[test]
    fn the_record_names_the_map() {
        let map = load().unwrap();
        let record = std::fs::read_to_string(record_path()).unwrap();
        assert_eq!(record_problems(&record, &map), Vec::<String>::new());
        let entries = "### 2027-01-01, `controls.feedback`\n### 2027-01-02, `controls.nothing`\n";
        assert_eq!(record_problems(entries, &map).len(), 1);
    }

    #[test]
    fn the_document_is_current() {
        let written = std::fs::read_to_string(document_path()).unwrap();
        assert_eq!(
            written,
            load().unwrap().to_markdown(),
            "docs/stack-map.md is stale: cargo run -p hrw --example gen_stack_map"
        );
    }

    fn passing() -> Review {
        let yes = || (Verdict::Yes, String::new());
        Review {
            agreed: "2026-12-30".into(),
            see: yes(),
            explained: yes(),
            change: yes(),
        }
    }

    /// Green needs all three parts, and a review that finds one missing takes the gray away.
    #[test]
    fn green_needs_every_part_of_the_test() {
        let code = [Support::Code("src/lib.rs".into(), "mod".into())];
        let mut review = passing();
        assert_eq!(Level::of(&code, None), Level::Proposed);
        assert_eq!(Level::of(&code, Some(&review)), Level::Shows);
        review.explained.0 = Verdict::Partly;
        assert_eq!(Level::of(&code, Some(&review)), Level::Nothing);
    }

    /// The checker reports: each kind of mistake is named.
    #[test]
    fn a_broken_map_is_refused() {
        let mut map = load().unwrap();
        map.ideas[1].id = map.ideas[0].id.clone();
        map.ideas[2].id = "nowhere.idea".into();
        map.ideas[3].from = vec![("no-such-book".into(), "1".into())];
        map.links[0].path = vec!["linux.timers".into(), "linux.no-such-idea".into()];
        map.ideas[0].review = Some(passing());
        map.ideas[4].support = vec![
            Support::View("Structural/NoSuchView".into()),
            Support::Walk("no-such-walk".into(), 1, "x".into()),
            Support::Code(
                "src/lib.rs".into(),
                "words that are \u{1F9ED} absent".into(),
            ),
        ];
        let shown = map
            .links
            .iter()
            .position(|l| l.level() == Level::Proposed)
            .unwrap();
        map.links[shown].review = Some(passing());
        let step = map.links[shown].path[0].clone();
        map.ideas.iter_mut().find(|i| i.id == step).unwrap().support = vec![];
        let said = map.problems().join("\n");
        for wanted in [
            "used twice",
            "nowhere.idea: no such layer",
            "no source no-such-book",
            "no idea linux.no-such-idea",
            "joins at least two layers",
            "no view Structural/NoSuchView",
            "no committed walk no-such-walk",
            "src/lib.rs does not say",
            "shown, but",
            "green, but names nothing that shows it",
        ] {
            assert!(said.contains(wanted), "missing {wanted:?} in:\n{said}");
        }
    }
}
