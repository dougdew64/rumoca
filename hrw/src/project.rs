//! **A model's project: the narrative a model belongs to, read from the project's own
//! manifest** (Doug, 2026-12-23; `docs/ideas.md` #101).
//!
//! Some models are written for a project that explains them, as HCF's (*How Chernobyl
//! Failed*, `~/dev/hcf`) are written for its chapters and films. Such a project describes
//! itself in one file at its root, [`MANIFEST`]: its chapters, and for each model the
//! chapters that use it, the films and figures its runs draw, and the curves a reader might
//! take for the model's and are not. HRW shows that beside the model (the window's Purpose
//! tab, the page data's `project`) and hands it to the walk writer.
//!
//! **How HRW tells a project's model from a plain one: by the manifest alone.** On opening
//! a model file, [`find`] looks in the file's folder and each folder above it for
//! [`MANIFEST`], the way git finds `.git`. Three cases, and [`Membership`] names each:
//!
//! - **found, and an entry lists this file**: a project model ([`Membership::Listed`]);
//! - **found, and no entry lists it**: in the project with no place in its narrative
//!   ([`Membership::Unlisted`]), said so, since it may be a gap in the manifest;
//! - **none found**: a plain model ([`Membership::Plain`]), handled as before.
//!
//! A manifest that cannot be read is a fourth case ([`Membership::Unreadable`]) and is
//! said, never treated as absent: silence would show a project model as a plain one.
//!
//! **Nothing is decided by name** (`docs/identity-and-provenance.md`): an entry lists a
//! file by its path, compared after both are made canonical, so a model is never a
//! project's for its name or its folder's. A copy elsewhere loses the link on purpose,
//! since a copied model may have drifted from the one the chapters describe.
//!
//! **What HRW shows is the project's own words.** Each figure's `what` is the label of its
//! row in the page's sources table, which the project checks (HCF's `tools/manifest.py`);
//! HRW adds layout and nothing else.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The manifest's file name, at the project's root.
pub const MANIFEST: &str = "hrw-project.toml";

/// The manifest, as the project writes it. Fields HRW does not use are ignored, so a
/// project may say more than HRW reads.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub project: ProjectInfo,
    #[serde(default)]
    pub chapter: Vec<Chapter>,
    #[serde(default)]
    pub model: Vec<ModelEntry>,
    #[serde(default)]
    pub not_from_model: Vec<NotFromModel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub short: Option<String>,
    /// What the project has (`"narrative"` for HCF). A project generating cases in
    /// quantity (HCSF) would declare something else, and HRW shows what is declared.
    #[serde(default)]
    pub has: Vec<String>,
}

/// One chapter: `id` is its file name, without extension, in `chapters/` (the narration)
/// and `pages/` (the web page, when there is one).
#[derive(Debug, Clone, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub number: Option<u32>,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelEntry {
    /// The model's file, relative to the project's root.
    pub file: String,
    /// `"library"` for a file of components with no chapter of its own.
    pub role: Option<String>,
    pub about: Option<String>,
    #[serde(default)]
    pub chapters: Vec<String>,
    /// Pages where the reader's browser runs the model again.
    #[serde(default)]
    pub live: Vec<String>,
    #[serde(default)]
    pub drives: Vec<Drive>,
}

/// A film or figure drawn from the model's runs.
#[derive(Debug, Clone, Deserialize)]
pub struct Drive {
    pub page: String,
    /// The figure's label in the page's sources table.
    pub what: String,
    pub data: Option<String>,
    pub written_by: Option<String>,
    pub note: Option<String>,
}

/// A curve a reader might take for a model's, and is not.
#[derive(Debug, Clone, Deserialize)]
pub struct NotFromModel {
    #[serde(default)]
    pub pages: Vec<String>,
    pub what: String,
    pub source: String,
    pub file: Option<String>,
}

/// Which project, if any, a model file belongs to. See the module doc.
#[derive(Debug, Clone)]
pub enum Membership {
    Plain,
    Listed {
        root: PathBuf,
        manifest: Box<Manifest>,
        entry: usize,
    },
    Unlisted {
        root: PathBuf,
        manifest: Box<Manifest>,
    },
    Unreadable {
        root: PathBuf,
        error: String,
    },
}

/// Find the project of the model in `model_file`: see the module doc.
pub fn find(model_file: &Path) -> Membership {
    let Ok(file) = model_file.canonicalize() else {
        return Membership::Plain;
    };
    let Some(root) = file
        .parent()
        .and_then(|folder| folder.ancestors().find(|dir| dir.join(MANIFEST).is_file()))
        .map(Path::to_path_buf)
    else {
        return Membership::Plain;
    };
    let path = root.join(MANIFEST);
    let manifest = match std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| toml::from_str::<Manifest>(&text).map_err(|e| e.to_string()))
    {
        Ok(manifest) => Box::new(manifest),
        Err(error) => return Membership::Unreadable { root, error },
    };
    // By path, both made canonical: never by name (the module doc).
    let entry = manifest
        .model
        .iter()
        .position(|m| root.join(&m.file).canonicalize().ok().as_ref() == Some(&file));
    match entry {
        Some(entry) => Membership::Listed {
            root,
            manifest,
            entry,
        },
        None => Membership::Unlisted { root, manifest },
    }
}

impl Membership {
    /// The project's root, where its manifest is; `None` for a plain model.
    pub fn root(&self) -> Option<&Path> {
        match self {
            Self::Plain => None,
            Self::Listed { root, .. }
            | Self::Unlisted { root, .. }
            | Self::Unreadable { root, .. } => Some(root),
        }
    }

    /// The project's name with its short name, as a heading says it.
    fn name(manifest: &Manifest) -> String {
        match &manifest.project.short {
            Some(short) => format!("{} ({short})", manifest.project.name),
            None => manifest.project.name.clone(),
        }
    }

    /// The model's entry, for a listed model.
    fn entry(&self) -> Option<(&Manifest, &ModelEntry)> {
        match self {
            Self::Listed {
                manifest, entry, ..
            } => manifest.model.get(*entry).map(|e| (manifest.as_ref(), e)),
            _ => None,
        }
    }

    /// A chapter's name as a reader says it: "chapter 12, The last minute".
    fn chapter_name(manifest: &Manifest, id: &str) -> String {
        match manifest.chapter.iter().find(|c| c.id == id) {
            Some(Chapter {
                number: Some(n),
                title,
                ..
            }) => format!("chapter {n}, {title}"),
            Some(c) => c.title.clone(),
            // A chapter the manifest names without declaring: shown by its id, as written.
            None => id.to_owned(),
        }
    }

    /// **The page data's `project`**: the case, and for a listed model everything its
    /// entry says, with chapter names resolved and paths made absolute. `null` for a plain
    /// model, so a page with no project shows nothing.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        let manifest_path = |root: &Path| root.join(MANIFEST).display().to_string();
        match self {
            Self::Plain => serde_json::Value::Null,
            Self::Unreadable { root, error } => json!({
                "status": "unreadable",
                "manifest": manifest_path(root),
                "error": error,
            }),
            Self::Unlisted { root, manifest } => json!({
                "status": "unlisted",
                "project": Self::name(manifest),
                "manifest": manifest_path(root),
            }),
            Self::Listed { root, .. } => {
                let (manifest, entry) = self.entry().expect("a listed model has its entry");
                let chapter = |id: &String| {
                    json!({
                        "id": id,
                        "name": Self::chapter_name(manifest, id),
                        "narration": root.join("chapters").join(format!("{id}.txt")),
                        "page": root.join("pages").join(format!("{id}.html")),
                    })
                };
                let drives: Vec<_> = entry
                    .drives
                    .iter()
                    .map(|d| {
                        json!({
                            "page": Self::chapter_name(manifest, &d.page),
                            "what": d.what,
                            "data": d.data,
                            "written_by": d.written_by,
                            "note": d.note,
                        })
                    })
                    .collect();
                // The curves that are not the model's, on the pages this model's chapters have.
                let not_from: Vec<_> = manifest
                    .not_from_model
                    .iter()
                    .filter(|n| n.pages.iter().any(|p| entry.chapters.contains(p)))
                    .map(|n| {
                        json!({
                            "pages": n.pages.iter().map(|p| Self::chapter_name(manifest, p)).collect::<Vec<_>>(),
                            "what": n.what,
                            "source": n.source,
                            "file": n.file,
                        })
                    })
                    .collect();
                json!({
                    "status": "listed",
                    "project": Self::name(manifest),
                    "has": manifest.project.has,
                    "manifest": manifest_path(root),
                    "root": root,
                    "file": entry.file,
                    "role": entry.role,
                    "about": entry.about,
                    "chapters": entry.chapters.iter().map(chapter).collect::<Vec<_>>(),
                    "live": entry.live.iter().map(|p| Self::chapter_name(manifest, p)).collect::<Vec<_>>(),
                    "drives": drives,
                    "not_from_model": not_from,
                })
            }
        }
    }

    /// **The Source tab's Summary has this section**, in Markdown: what the project says about this model,
    /// or why it says nothing. `None` for a plain model. Links are absolute paths, which the
    /// window opens in VS Code.
    pub fn markdown(&self) -> Option<String> {
        let mut out = String::new();
        match self {
            Self::Plain => return None,
            Self::Unreadable { root, error } => {
                out.push_str(&format!(
                    "## In a project\n\nThis model is in a project, but its manifest, \
                     `{}`, could not be read, so HRW cannot show the model's place in it: \
                     {error}\n",
                    root.join(MANIFEST).display()
                ));
            }
            Self::Unlisted { root, manifest } => {
                out.push_str(&format!(
                    "## In {}\n\nNo entry in the project's manifest lists this file, so no \
                     chapter is known to use it. If one does, the manifest is missing it: \
                     [{MANIFEST}]({}).\n",
                    Self::name(manifest),
                    root.join(MANIFEST).display()
                ));
            }
            Self::Listed { root, .. } => {
                let (manifest, entry) = self.entry()?;
                out.push_str(&format!("## In {}\n\n", Self::name(manifest)));
                if let Some(about) = &entry.about {
                    out.push_str(&format!("{about}.\n\n"));
                }
                if entry.role.as_deref() == Some("library") {
                    out.push_str("A library: the other models are built from it.\n\n");
                }
                if !entry.chapters.is_empty() {
                    out.push_str("**Chapters that use it**\n\n");
                    for id in &entry.chapters {
                        let mut line =
                            format!("- {}", capitalised(&Self::chapter_name(manifest, id)));
                        let narration = root.join("chapters").join(format!("{id}.txt"));
                        if narration.is_file() {
                            line.push_str(&format!(
                                " \u{2014} [narration]({})",
                                narration.display()
                            ));
                        }
                        let page = root.join("pages").join(format!("{id}.html"));
                        if page.is_file() {
                            line.push_str(&format!(" \u{b7} [page]({})", page.display()));
                        }
                        out.push_str(&line);
                        out.push('\n');
                    }
                    out.push('\n');
                }
                if !entry.drives.is_empty() {
                    out.push_str("**Films and figures drawn from its runs**\n\n");
                    for d in &entry.drives {
                        let mut line = format!(
                            "- {}: \u{201c}{}\u{201d}",
                            capitalised(&Self::chapter_name(manifest, &d.page)),
                            d.what
                        );
                        match (&d.data, &d.written_by) {
                            (Some(data), Some(tool)) => {
                                line.push_str(&format!(", from `{data}`, written by `{tool}`"))
                            }
                            (Some(data), None) => line.push_str(&format!(", from `{data}`")),
                            _ => {}
                        }
                        if let Some(note) = &d.note {
                            line.push_str(&format!(". {note}"));
                        }
                        out.push_str(&line);
                        out.push('\n');
                    }
                    out.push('\n');
                }
                if !entry.live.is_empty() {
                    let pages: Vec<_> = entry
                        .live
                        .iter()
                        .map(|p| Self::chapter_name(manifest, p))
                        .collect();
                    out.push_str(&format!(
                        "**Run again in the reader's browser** on {}.\n\n",
                        pages.join(", ")
                    ));
                }
                let not_from: Vec<_> = manifest
                    .not_from_model
                    .iter()
                    .filter(|n| n.pages.iter().any(|p| entry.chapters.contains(p)))
                    .collect();
                if !not_from.is_empty() {
                    out.push_str("**On the same pages, and not from this model**\n\n");
                    for n in not_from {
                        let pages: Vec<_> = n
                            .pages
                            .iter()
                            .map(|p| Self::chapter_name(manifest, p))
                            .collect();
                        out.push_str(&format!(
                            "- {}: {}. Source: {}\n",
                            capitalised(&pages.join(", ")),
                            n.what,
                            n.source
                        ));
                    }
                    out.push('\n');
                }
                out.push_str(&format!(
                    "From the project's manifest, [{MANIFEST}]({}).\n",
                    root.join(MANIFEST).display()
                ));
            }
        }
        Some(out)
    }
}

/// The first letter in upper case, for a list item that begins with "chapter".
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project in a temporary folder: a manifest listing `models/Listed.mo`, and
    /// `models/Other.mo` beside it, which no entry lists.
    fn project(name: &str, manifest: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("hrw-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::write(root.join("models/Listed.mo"), "model Listed end Listed;").unwrap();
        std::fs::write(root.join("models/Other.mo"), "model Other end Other;").unwrap();
        std::fs::write(root.join("chapters/ch12-last-minute.txt"), "The narration.").unwrap();
        std::fs::write(root.join(MANIFEST), manifest).unwrap();
        root.canonicalize().unwrap()
    }

    const MANIFEST_TEXT: &str = r#"
[project]
name = "A Test Project"
short = "ATP"
has = ["narrative"]

[[chapter]]
id = "ch12-last-minute"
number = 12
title = "The last minute"

[[chapter]]
id = "ch13-why"
number = 13
title = "Why"

[[model]]
file = "models/Listed.mo"
about = "The last fifty seconds"
chapters = ["ch12-last-minute"]

  [[model.drives]]
  page = "ch12-last-minute"
  what = "One beta"
  data = "pages/data/night.json"
  written_by = "tools/night.py"

[[not_from_model]]
pages = ["ch12-last-minute"]
what = "Power after the button"
source = "INSAG-7, Annex II, Fig. II-11"

[[not_from_model]]
pages = ["ch13-why"]
what = "A curve on another page"
source = "Elsewhere"
"#;

    /// **All four cases, each told apart by the manifest alone.** A listed model shows
    /// its chapters, its figures by the project's own labels, and the curves on its pages
    /// that are not its own; an unlisted one says so; a copy outside the project is plain,
    /// whatever its name; and a manifest that does not parse is said, not ignored.
    #[test]
    fn a_model_is_a_projects_by_its_manifest_alone() {
        let root = project("cases", MANIFEST_TEXT);

        let listed = find(&root.join("models/Listed.mo"));
        assert!(matches!(listed, Membership::Listed { .. }), "{listed:?}");
        assert_eq!(listed.root(), Some(root.as_path()));
        let text = listed.markdown().expect("a listed model has a section");
        assert!(text.contains("## In A Test Project (ATP)"), "{text}");
        assert!(text.contains("Chapter 12, The last minute"), "{text}");
        assert!(
            text.contains("[narration]("),
            "the narration exists, so it is linked: {text}"
        );
        assert!(
            !text.contains("[page]("),
            "no page exists, so none is linked: {text}"
        );
        assert!(text.contains("\u{201c}One beta\u{201d}"), "{text}");
        assert!(text.contains("tools/night.py"), "{text}");
        assert!(text.contains("Power after the button"), "{text}");
        assert!(
            !text.contains("A curve on another page"),
            "a curve on a page this model is not used on is not its concern: {text}"
        );
        let json = listed.to_json();
        assert_eq!(json["status"], "listed");
        assert_eq!(json["chapters"][0]["name"], "chapter 12, The last minute");
        assert_eq!(json["drives"][0]["what"], "One beta");
        assert_eq!(json["not_from_model"].as_array().map(Vec::len), Some(1));

        let unlisted = find(&root.join("models/Other.mo"));
        assert!(
            matches!(unlisted, Membership::Unlisted { .. }),
            "{unlisted:?}"
        );
        let text = unlisted.markdown().unwrap();
        assert!(
            text.contains("No entry in the project's manifest lists this file"),
            "{text}"
        );
        assert_eq!(unlisted.to_json()["status"], "unlisted");

        // A copy of the listed model outside the project is plain: the same name and the
        // same text, and no link.
        let elsewhere =
            std::env::temp_dir().join(format!("hrw-project-copy-{}", std::process::id()));
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::copy(root.join("models/Listed.mo"), elsewhere.join("Listed.mo")).unwrap();
        let copy = find(&elsewhere.join("Listed.mo"));
        assert!(matches!(copy, Membership::Plain), "{copy:?}");
        assert_eq!(copy.markdown(), None);
        assert!(copy.to_json().is_null());

        let broken = project("broken", "[project\nname = ");
        let unreadable = find(&broken.join("models/Listed.mo"));
        assert!(
            matches!(unreadable, Membership::Unreadable { .. }),
            "{unreadable:?}"
        );
        let text = unreadable
            .markdown()
            .expect("an unreadable manifest is said");
        assert!(text.contains("could not be read"), "{text}");
        assert_eq!(unreadable.to_json()["status"], "unreadable");

        for dir in [root, broken, elsewhere] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// **HCF's own manifest reads**, when HCF is on this machine: every model it lists is
    /// found as listed, with its chapters. Skipped where `~/dev/hcf` is absent (a fresh
    /// clone, CI), since HCF is a separate repository.
    #[test]
    fn hcfs_manifest_reads_when_hcf_is_here() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let hcf = PathBuf::from(home).join("dev/hcf");
        let Ok(text) = std::fs::read_to_string(hcf.join(MANIFEST)) else {
            return;
        };
        let manifest: Manifest = toml::from_str(&text).expect("HCF's manifest parses");
        assert!(!manifest.model.is_empty());
        for m in &manifest.model {
            let membership = find(&hcf.join(&m.file));
            assert!(
                matches!(membership, Membership::Listed { .. }),
                "{}: {membership:?}",
                m.file
            );
            for id in &m.chapters {
                assert!(
                    manifest.chapter.iter().any(|c| &c.id == id),
                    "{} names chapter {id}, which the manifest does not declare",
                    m.file
                );
            }
        }
    }
}
