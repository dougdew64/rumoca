//! **The contents of a plant's walks, films and pages** (Doug, 2027-01-01): what the walk
//! column lists in place of a drop-down of titles, which could not say where to start, what
//! belongs together, or what is out of date.
//!
//! One file beside a model's walks, `walks/<project>/<Model>/contents.json`, names the groups
//! in the order suggested for taking them, and in each group its entries: **an entry is one
//! idea**, with its film, its walk and its pages together. The file holds no titles of walks,
//! which are read from the walks themselves, and nothing about what has been read.
//!
//! **A topic** (Doug, 2027-01-01) is a subject that many plants share, such as how a plant and
//! its controller talk and wait. It has the same file, in `walks/topics/<topic>/`, and a plant's
//! file names the topics it builds on, so a plant links to what they explain and does not repeat it.
//! **A topic's walk is a walk of one plant's run**, kept with that plant's walks like any other. The
//! topic names it by its path, and the model or scenario it is about, which opening it opens first
//! ([`Example`]); the plant's own contents leave it to the topic.
//!
//! [`list`] never hides a walk: one the file does not name is listed after the rest, and a
//! model with no such file lists its walks as they are found. The committed files are held to
//! more by this module's tests: every walk, film and page is in one.

use std::path::{Path, PathBuf};

use crate::compile_report::read_walk;
use crate::walk_writer::{WrittenWalk, walk_kind, walks_store};

/// The file's name, in a model's folder of walks.
pub const FILE: &str = "contents.json";

/// The folder of the topics, beside the projects' folders.
pub const TOPICS: &str = "topics";

/// What the walks that the file does not name are listed under.
pub const NOT_PLACED: &str = "Not placed yet";

/// The file as written.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    title: String,
    /// A topic's question.
    asks: Option<String>,
    /// The topics a plant builds on, by their folders' names.
    #[serde(default)]
    builds_on: Vec<String>,
    groups: Vec<WrittenGroup>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenGroup {
    title: String,
    entries: Vec<WrittenEntry>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenEntry {
    /// For an entry with no walk, whose title would otherwise be the entry's.
    title: Option<String>,
    /// The one question the entry answers.
    asks: String,
    /// The walk's folder name; in a topic, its path from the walks' root (`plain/Tank/…`).
    walk: Option<String>,
    /// In a topic, the file to open for the walk, by its path from `hrw/`.
    example: Option<String>,
    film: Option<Page>,
    #[serde(default)]
    pages: Vec<Page>,
    /// Kept for its subject, until a newer walk covers it.
    #[serde(default)]
    early: bool,
}

/// A page the entry opens: what it is called there, and its path from `hrw/`, with a place on
/// it after `#` if one is wanted (`bridge::resolve_page`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub text: String,
    pub page: String,
}

impl Page {
    pub fn link(&self) -> String {
        format!("hrw://page/{}", self.page)
    }
}

/// A model's contents, ready to draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    /// What the plant is called; `None` for a model with no file.
    pub title: Option<String>,
    /// The question a topic answers.
    pub asks: Option<String>,
    /// The topics to take first, by [`Topic::name`].
    pub builds_on: Vec<String>,
    pub groups: Vec<Group>,
    /// What is wrong with the file, shown above the list rather than hiding it.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// `None` when the model has no file, and so no groups.
    pub title: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub title: String,
    pub asks: Option<String>,
    pub walk: Option<WrittenWalk>,
    pub film: Option<Page>,
    pub pages: Vec<Page>,
    pub early: bool,
    /// For a topic's walk, what it is about.
    pub example: Option<Example>,
}

/// The model or scenario that a topic's walk is a walk of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub file: PathBuf,
}

impl Example {
    /// A scenario is opened as one; anything else is a model.
    pub fn is_scenario(&self) -> bool {
        self.file.extension().is_some_and(|e| e == "toml")
    }
}

impl Entry {
    fn of_walk(walk: WrittenWalk) -> Self {
        Self {
            title: walk.title.clone(),
            asks: None,
            walk: Some(walk),
            film: None,
            pages: Vec::new(),
            early: false,
            example: None,
        }
    }
}

impl Contents {
    /// Every entry, in the order drawn.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.groups.iter().flat_map(|group| &group.entries)
    }
}

fn folder(walk: &WrittenWalk) -> Option<&str> {
    walk.file.parent()?.file_name()?.to_str()
}

/// The model's file under any project, read. `None` when there is none.
fn read(root: &Path, model: &str) -> Option<Result<Written, String>> {
    let projects = std::fs::read_dir(root).ok()?;
    let file = projects
        .flatten()
        .map(|project| project.path().join(model).join(FILE))
        .find(|file| file.is_file())?;
    Some(
        std::fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
            .map_err(|e| format!("{}: {e}", file.display())),
    )
}

/// **The contents of `model`**, from its file and the walks found for it
/// (`walk_writer::written_walks`).
pub fn list(bridge: &Path, model: &str, walks: Vec<WrittenWalk>) -> Contents {
    list_in(&walks_store(bridge), model, walks)
}

fn list_in(root: &Path, model: &str, mut walks: Vec<WrittenWalk>) -> Contents {
    let mut contents = Contents::default();
    let elsewhere = walks_of_topics(root);
    walks.retain(|w| !folder(w).is_some_and(|name| elsewhere.iter().any(|e| e.ends_with(name))));
    match read(root, model) {
        None => {}
        Some(Err(problem)) => contents.problem = Some(problem),
        Some(Ok(written)) => {
            contents.title = Some(written.title);
            contents.asks = written.asks;
            let mut missing = Vec::new();
            for group in written.groups {
                let mut entries = Vec::new();
                for entry in group.entries {
                    let walk = match &entry.walk {
                        None => None,
                        // A topic's: found by its path, whatever model is on screen.
                        Some(path) if entry.example.is_some() => {
                            let found = topic_walk(&root.join(path));
                            if found.is_none() {
                                missing.push(path.clone());
                            }
                            found
                        }
                        Some(name) => {
                            let at = walks.iter().position(|w| folder(w) == Some(name));
                            if at.is_none() {
                                missing.push(name.clone());
                            }
                            at.map(|at| walks.remove(at))
                        }
                    };
                    let title = entry
                        .title
                        .or_else(|| walk.as_ref().map(|w| w.title.clone()));
                    // With its walk gone and no title of its own, the line above says so.
                    let Some(title) = title else { continue };
                    entries.push(Entry {
                        title,
                        asks: Some(entry.asks),
                        walk,
                        film: entry.film,
                        pages: entry.pages,
                        early: entry.early,
                        example: entry.example.map(|file| Example {
                            file: Path::new(env!("CARGO_MANIFEST_DIR")).join(file),
                        }),
                    });
                }
                contents.groups.push(Group {
                    title: Some(group.title),
                    entries,
                });
            }
            if !missing.is_empty() {
                contents.problem =
                    Some(format!("{FILE} names no walk here: {}", missing.join(", ")));
            }
            let (found, lost): (Vec<_>, Vec<_>) = written
                .builds_on
                .into_iter()
                .partition(|topic| root.join(TOPICS).join(topic).join(FILE).is_file());
            contents.builds_on = found;
            if !lost.is_empty() {
                contents.problem = Some(format!("{FILE} names no topic: {}", lost.join(", ")));
            }
        }
    }
    if !walks.is_empty() {
        contents.groups.push(Group {
            title: contents.title.is_some().then(|| NOT_PLACED.to_owned()),
            entries: walks.into_iter().map(Entry::of_walk).collect(),
        });
    }
    contents
}

/// The walks that topics name, by their paths from the walks' root.
fn walks_of_topics(root: &Path) -> Vec<PathBuf> {
    let folders = std::fs::read_dir(root.join(TOPICS));
    let texts = folders.into_iter().flatten().flatten();
    texts
        .filter_map(|topic| std::fs::read_to_string(topic.path().join(FILE)).ok())
        .filter_map(|text| serde_json::from_str::<Written>(&text).ok())
        .flat_map(|written| written.groups)
        .flat_map(|group| group.entries)
        .filter(|entry| entry.example.is_some())
        .filter_map(|entry| entry.walk.map(PathBuf::from))
        .collect()
}

/// A published walk in its folder. Whether it still fits its model is said once it is open.
fn topic_walk(dir: &Path) -> Option<WrittenWalk> {
    let file = dir.join("walk.json");
    let walk = read_walk(&file).ok()?;
    Some(WrittenWalk {
        kind: walk_kind(&file)?,
        file,
        title: walk.title,
        t_end: None,
        stops: walk.stops.len(),
        current: true,
        draft: false,
    })
}

/// A subject that many plants share, with its films, walks and pages.
#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    /// Its folder's name, by which a plant's file names it.
    pub name: String,
    pub contents: Contents,
}

/// **Every topic**, by its folder's name.
pub fn topics(bridge: &Path) -> Vec<Topic> {
    topics_in(&walks_store(bridge))
}

fn topics_in(root: &Path) -> Vec<Topic> {
    let folders = std::fs::read_dir(root.join(TOPICS));
    let mut topics: Vec<Topic> = folders
        .into_iter()
        .flatten()
        .flatten()
        .filter(|folder| folder.path().join(FILE).is_file())
        .filter_map(|folder| folder.file_name().into_string().ok())
        .map(|name| Topic {
            contents: list_in(root, &name, Vec::new()),
            name,
        })
        .collect();
    topics.sort_by(|a, b| a.name.cmp(&b.name));
    topics
}

/// **What the contents are read from**: the topics, and with a model on screen its folders of
/// walks and the files in them, and the folder of drafts. One that changes means the contents
/// may have.
pub fn sources(bridge: &Path, model: Option<&str>) -> Vec<PathBuf> {
    let inside = |dir: PathBuf| {
        let found = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        let mut paths: Vec<PathBuf> = found.map(|entry| entry.path()).collect();
        paths.push(dir);
        paths.sort();
        paths
    };
    let root = walks_store(bridge);
    let topics = inside(root.join(TOPICS));
    let topics: Vec<PathBuf> = topics.into_iter().flat_map(inside).collect();
    let Some(model) = model else {
        return topics;
    };
    let projects = std::fs::read_dir(&root);
    let mut paths: Vec<PathBuf> = projects
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|project| inside(project.path().join(model)))
        .collect();
    paths.extend(topics);
    paths.extend(inside(
        bridge.join("walks").join(crate::walk_writer::WRITTEN),
    ));
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk_writer::WalkKind;
    use std::collections::BTreeSet;

    fn walk(folder: &str, title: &str) -> WrittenWalk {
        WrittenWalk {
            file: Path::new("x").join(folder).join("walk.json"),
            kind: WalkKind::CoSimulation,
            title: title.to_owned(),
            t_end: None,
            stops: 2,
            current: true,
            draft: false,
        }
    }

    fn titles(contents: &Contents) -> Vec<&str> {
        contents.entries().map(|e| e.title.as_str()).collect()
    }

    /// **No walk is hidden**: with no file they are listed as found; one the file does not
    /// name comes after the rest; a file that does not read, or names a walk that is gone,
    /// says so and hides nothing.
    #[test]
    fn a_walk_the_contents_do_not_name_is_still_listed() {
        let bridge = std::env::temp_dir().join(format!("hrw-contents-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bridge);
        let dir = walks_store(&bridge).join("plain").join("Tank");
        std::fs::create_dir_all(&dir).unwrap();
        let walks = || vec![walk("a", "A"), walk("b", "B")];

        let none = list(&bridge, "Tank", walks());
        assert_eq!(
            (none.title.as_deref(), titles(&none)),
            (None, vec!["A", "B"])
        );
        assert_eq!(none.groups[0].title, None);

        let text = r#"{ "title": "The tank", "groups": [{ "title": "First", "entries": [
            { "walk": "b", "asks": "Why?", "film": { "text": "Film", "page": "f.html" } },
            { "walk": "gone", "asks": "Where?" },
            { "title": "A page", "asks": "What?", "pages": [{ "text": "it", "page": "p.html" }] } ] }] }"#;
        std::fs::write(dir.join(FILE), text).unwrap();
        let some = list(&bridge, "Tank", walks());
        assert_eq!(titles(&some), ["B", "A page", "A"]);
        assert_eq!(some.groups[1].title.as_deref(), Some(NOT_PLACED));
        assert!(some.problem.unwrap().contains("gone"));

        std::fs::write(dir.join(FILE), "{").unwrap();
        let broken = list(&bridge, "Tank", walks());
        assert!(broken.problem.is_some());
        assert_eq!(titles(&broken), ["A", "B"]);
        std::fs::remove_dir_all(&bridge).unwrap();
    }

    /// **A plant names the topics it builds on**, each of which is there; one that is not is
    /// said, and the rest are kept.
    #[test]
    fn a_plant_builds_on_topics() {
        let root = std::env::temp_dir().join(format!("hrw-topics-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |at: &str, text: &str| {
            let dir = root.join(at);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(FILE), text).unwrap();
        };
        write(
            "topics/waiting",
            r#"{ "title": "Waiting", "asks": "For what?", "groups": [{ "title": "G", "entries": [
            { "title": "T", "asks": "Q?", "film": { "text": "Film", "page": "f.html" } }] }] }"#,
        );
        let plant = |on: &str| format!(r#"{{ "title": "P", "builds_on": {on}, "groups": [] }}"#);
        write("plain/Tank", &plant(r#"["waiting"]"#));
        let topics = topics_in(&root);
        assert_eq!(topics.len(), 1);
        assert_eq!(topics[0].name, "waiting");
        assert_eq!(topics[0].contents.asks.as_deref(), Some("For what?"));
        assert_eq!(titles(&topics[0].contents), ["T"]);
        let tank = list_in(&root, "Tank", Vec::new());
        assert_eq!((tank.builds_on.len(), &tank.problem), (1, &None));
        write("plain/Tank", &plant(r#"["waiting", "gone"]"#));
        let tank = list_in(&root, "Tank", Vec::new());
        assert_eq!(tank.builds_on, ["waiting"]);
        assert!(tank.problem.unwrap().contains("gone"));
        // A topic's walk is kept with its plant's, and only the topic lists it.
        write(
            "topics/waiting",
            r#"{ "title": "Waiting", "groups": [{ "title": "G", "entries": [
            { "walk": "plain/Tank/w", "example": "x/scenario.toml", "asks": "Q?" }] }] }"#,
        );
        let gone = topics_in(&root)[0].contents.problem.clone();
        assert!(gone.unwrap().contains("plain/Tank/w"));
        let dir = root.join("plain/Tank/w");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), r#"{ "kind": "cosimulation" }"#).unwrap();
        let text = r#"{ "title": "W", "question": "Q", "stops": [] }"#;
        std::fs::write(dir.join("walk.json"), text).unwrap();
        let topic = &topics_in(&root)[0].contents;
        let entry = topic.entries().next().unwrap();
        assert_eq!((entry.title.as_str(), &topic.problem), ("W", &None));
        assert!(entry.example.as_ref().unwrap().is_scenario());
        let tank = list_in(&root, "Tank", vec![walk("w", "W"), walk("own", "Own")]);
        assert_eq!(titles(&tank), ["Own"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// **The committed contents leave nothing out** (Doug, 2027-01-01): each names every walk
    /// of its model, once; every page it opens is there; and every page under
    /// `examples/cosim`, films included, is in one of them.
    #[test]
    fn the_committed_contents_name_every_walk_film_and_page() {
        // The repository's own: under test `walks_store` is a folder of the tests'.
        let root = Path::new(crate::manifest_path!("walks"));
        let mut opened = BTreeSet::new();
        let mut files = 0;
        for project in std::fs::read_dir(root).unwrap().flatten() {
            for model in std::fs::read_dir(project.path()).unwrap().flatten() {
                if !model.path().join(FILE).is_file() {
                    continue;
                }
                files += 1;
                let name = model.file_name().into_string().unwrap();
                let walks = std::fs::read_dir(model.path()).unwrap().flatten();
                let walks = walks.filter(|w| w.path().is_dir()).map(|w| {
                    let file = w.path().join("walk.json");
                    let title = read_walk(&file).unwrap().title;
                    let folder = w.file_name().into_string().unwrap();
                    walk(&folder, &title)
                });
                let walks = walks.collect();
                let contents = list_in(root, &name, walks);
                assert_eq!(contents.problem, None, "{name}");
                for group in &contents.groups {
                    assert_ne!(
                        group.title.as_deref(),
                        Some(NOT_PLACED),
                        "{name}: {group:?}"
                    );
                }
                for entry in contents.entries() {
                    let pages: Vec<&Page> = entry.film.iter().chain(&entry.pages).collect();
                    assert!(entry.walk.is_some() || !pages.is_empty(), "{entry:?}");
                    assert!(entry.example.iter().all(|e| e.file.is_file()), "{entry:?}");
                    for page in pages {
                        crate::bridge::resolve_page(&page.page).unwrap();
                        let file = page.page.split('#').next().unwrap();
                        opened.insert(file.to_owned());
                    }
                }
            }
        }
        assert!(files > 0, "no committed contents were found");
        for page in std::fs::read_dir(crate::manifest_path!("examples", "cosim")).unwrap() {
            let name = page.unwrap().file_name().into_string().unwrap();
            if name.ends_with(".html") {
                let page = format!("examples/cosim/{name}");
                assert!(opened.contains(&page), "{page} is in no contents");
            }
        }
    }
}
