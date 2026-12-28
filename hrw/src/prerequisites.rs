//! **What a walk builds on, and where to read it first** (Doug, 2026-12-24).
//!
//! After the first stage walk Doug found he needed parsing's fundamentals before he could
//! ask about Rumoca's, and proposed that the writer decide them first: *"It might be a
//! useful first step during walk generation to consider the prerequisite knowledge that
//! you want to build upon and to identify a resource for that prerequisite knowledge which
//! you can link in the walk."* Deciding them also fixes the walk's floor: what is below it
//! is assumed and linked, what is above it the walk explains or leaves to his questions.
//! And: *"There is no harm in assuming that I know nothing … If you add something to a
//! walk's 'Before you start' section which I already know, then I will just skip that
//! item."*
//!
//! A walk lists its prerequisites (`prerequisites` in `walk.json`): each a concept, why
//! the walk needs it, and the reading for it, named by its id in **HRW's list of verified
//! readings**, `src/prerequisites.json`. Only that list may be cited: a chapter number or a
//! URL invented by a writer would teach Doug something false, and the writer cannot
//! reliably check a web page. Each entry was fetched and checked when it joined the list
//! (`verified`). A concept with no reading on the list says so, which tells Claude to find
//! one and add it.
//!
//! **The list is read from the repository each time a walk is checked or drawn, not compiled
//! in** (Doug, 2026-12-28, on finding that a corrected link needed a rebuild: *"Why is that
//! link built into HRW? That is surprising."*). A link is content, as a walk is. The rule is
//! no weaker for it: a list that is missing or malformed refuses every walk that cites it,
//! and says what is wrong with the file.
//!
//! The block is drawn here, once, as HTML for the report and as Markdown for the window
//! (charter Decision 24): both surfaces only show it.

use std::path::Path;

use crate::compile_report::escape_html;

/// HRW's list of verified readings, in the repository. Read when it is needed, so a corrected
/// link shows the next time a walk is opened.
const LIST: &str = crate::manifest_path!("src", "prerequisites.json");

/// One verified reading: a book's part, a chapter, a page.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Reading {
    pub id: String,
    pub title: String,
    pub author: String,
    /// The part to read: `"Chapter 4, Scanning"`.
    pub part: String,
    pub url: String,
    /// When the page was fetched and found to say this, `YYYY-MM-DD`.
    pub verified: String,
}

/// A prerequisite as a walk lists it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Prerequisite {
    /// What to know: `"Context-free grammars and derivations"`.
    pub concept: String,
    /// Why the walk needs it, in a sentence.
    pub why: String,
    /// The reading's id on the list, or none when the list has none for it yet.
    #[serde(default)]
    pub read: Option<String>,
}

/// A prerequisite with its reading looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub concept: String,
    pub why: String,
    pub reading: Option<Reading>,
}

/// The heading the block is drawn under, on both surfaces.
pub const HEADING: &str = "Before you start";

/// What a prerequisite with no reading says: Claude has yet to find one.
pub const NO_READING: &str = "no reading on HRW's list yet";

/// Every verified reading, or what is wrong with the list.
pub fn readings() -> Result<Vec<Reading>, String> {
    readings_in(Path::new(LIST))
}

/// Read a list, and hold it to its rules: it parses, ids are unique, no field is empty,
/// every link is a web page and every reading says when it was verified. Checked here, not
/// only by a test, because the file can change while HRW runs.
fn readings_in(file: &Path) -> Result<Vec<Reading>, String> {
    let problem = |what: String| {
        format!(
            "HRW's list of verified readings ({}): {what}",
            file.display()
        )
    };
    let text = std::fs::read_to_string(file).map_err(|e| problem(e.to_string()))?;
    let list: Vec<Reading> = serde_json::from_str(&text).map_err(|e| problem(e.to_string()))?;
    let mut ids = std::collections::HashSet::new();
    for r in &list {
        if !ids.insert(&r.id) {
            return Err(problem(format!("`{}` is listed twice", r.id)));
        }
        let fields = [&r.id, &r.title, &r.author, &r.part];
        if fields.iter().any(|field| field.trim().is_empty()) {
            return Err(problem(format!("`{}` has an empty field", r.id)));
        }
        if !r.url.starts_with("https://") {
            return Err(problem(format!(
                "`{}`: `{}` is not a web page",
                r.id, r.url
            )));
        }
        if r.verified.len() != "YYYY-MM-DD".len() {
            return Err(problem(format!(
                "`{}`: `verified` is a date, YYYY-MM-DD",
                r.id
            )));
        }
    }
    Ok(list)
}

/// Look up each prerequisite's reading. Every id not on the list is named, and one
/// refuses the walk, as an unresolved stop does.
pub fn resolve(list: &[Prerequisite]) -> Result<Vec<Resolved>, Vec<String>> {
    resolve_from(Path::new(LIST), list)
}

/// [`resolve`], against the list in `file`. A list that cannot be read refuses a walk that
/// cites a reading; a walk that cites none does not need it.
fn resolve_from(file: &Path, list: &[Prerequisite]) -> Result<Vec<Resolved>, Vec<String>> {
    let readings = if list.iter().any(|p| p.read.is_some()) {
        readings_in(file).map_err(|problem| vec![problem])?
    } else {
        Vec::new()
    };
    let mut problems = Vec::new();
    let mut out = Vec::new();
    for (i, p) in list.iter().enumerate() {
        if p.concept.trim().is_empty() || p.why.trim().is_empty() {
            problems.push(format!(
                "prerequisite {}: give both its `concept` and its `why`",
                i + 1
            ));
        }
        let reading = match &p.read {
            None => None,
            Some(id) => match readings.iter().find(|r| &r.id == id) {
                Some(r) => Some(r.clone()),
                None => {
                    problems.push(format!(
                        "prerequisite {} (`{}`): `{id}` is not on HRW's list of verified \
                         readings (src/prerequisites.json); cite one that is, or leave `read` \
                         out to say the list has none yet",
                        i + 1,
                        p.concept
                    ));
                    None
                }
            },
        };
        out.push(Resolved {
            concept: p.concept.clone(),
            why: p.why.clone(),
            reading,
        });
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

/// The block as HTML, for the report's page. `None` when there is nothing to list.
pub fn to_html(list: &[Resolved]) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let mut html =
        format!("<div class=\"walk-before\"><div class=\"walk-layer\">{HEADING}</div><ul>");
    for p in list {
        let reading = match &p.reading {
            Some(r) => format!(
                "<a href=\"{}\">{}</a>, {} ({})",
                escape_html(&r.url),
                escape_html(&r.title),
                escape_html(&r.part),
                escape_html(&r.author)
            ),
            None => format!("<em>{NO_READING}</em>"),
        };
        html.push_str(&format!(
            "<li><strong>{}</strong>: {} Read: {reading}.</li>",
            escape_html(&p.concept),
            escape_html(&p.why)
        ));
    }
    html.push_str("</ul></div>");
    Some(html)
}

/// The block as Markdown, for the window's notes. `None` when there is nothing to list.
pub fn to_markdown(list: &[Resolved]) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let mut md = format!("**{HEADING}**\n");
    for p in list {
        let reading = match &p.reading {
            Some(r) => format!("[{}]({}), {} ({})", r.title, r.url, r.part, r.author),
            None => format!("*{NO_READING}*"),
        };
        md.push_str(&format!(
            "\n- **{}**: {} Read: {reading}.",
            p.concept, p.why
        ));
    }
    Some(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repository's list keeps the rules [`readings_in`] holds it to.
    #[test]
    fn the_list_of_readings_is_whole() {
        let list = readings().unwrap_or_else(|problem| panic!("{problem}"));
        assert!(list.len() >= 7, "the list parsed: {}", list.len());
    }

    /// **The list is read each time, and a bad one is refused by name** (Doug, 2026-12-28).
    /// A corrected link is seen by the next look, with nothing rebuilt; a missing file, one
    /// that does not parse and an entry that breaks a rule each refuse a walk that cites a
    /// reading, saying why, and leave alone a walk that cites none.
    #[test]
    fn a_change_to_the_list_is_seen_at_once_and_a_bad_list_is_refused() {
        let file = std::env::temp_dir().join(format!("hrw-readings-{}.json", std::process::id()));
        let entry = |id: &str, url: &str| {
            serde_json::json!({
                "id": id, "title": "Feedback Systems", "author": "A", "part": "Chapter 11",
                "url": url, "verified": "2026-12-28",
            })
        };
        let write = |entries: serde_json::Value| {
            std::fs::write(&file, entries.to_string()).unwrap();
        };
        let cites: Vec<Prerequisite> = serde_json::from_value(serde_json::json!([
            { "concept": "PID control", "why": "The controller is one.", "read": "pid" },
        ]))
        .unwrap();
        let url = || {
            let resolved = resolve_from(&file, &cites).unwrap();
            resolved[0].reading.clone().unwrap().url
        };
        let refusal = || resolve_from(&file, &cites).unwrap_err().join("\n");

        write(serde_json::json!([entry(
            "pid",
            "https://example.org/first"
        )]));
        assert_eq!(url(), "https://example.org/first");
        write(serde_json::json!([entry(
            "pid",
            "https://example.org/second"
        )]));
        assert_eq!(url(), "https://example.org/second");

        write(serde_json::json!([entry("pid", "example.org")]));
        assert!(refusal().contains("is not a web page"), "{}", refusal());
        let twice = entry("pid", "https://example.org");
        write(serde_json::json!([twice, twice]));
        assert!(refusal().contains("listed twice"), "{}", refusal());
        std::fs::write(&file, "[ not json").unwrap();
        assert!(
            refusal().contains("list of verified readings"),
            "{}",
            refusal()
        );
        std::fs::remove_file(&file).unwrap();
        assert!(
            refusal().contains("list of verified readings"),
            "{}",
            refusal()
        );

        let cites_none: Vec<Prerequisite> = serde_json::from_value(serde_json::json!([
            { "concept": "Parol", "why": "Rumoca's parser is generated." },
        ]))
        .unwrap();
        assert!(resolve_from(&file, &cites_none).is_ok());
    }

    /// A prerequisite resolves to its reading, one with none says so, and an id not on the
    /// list refuses the walk by name: a writer cannot cite a reading nobody checked.
    #[test]
    fn a_prerequisite_cites_only_a_verified_reading() {
        let walk: Vec<Prerequisite> = serde_json::from_value(serde_json::json!([
            { "concept": "Scanning", "why": "Stop 4 shows tokens.", "read": "crafting-interpreters-4" },
            { "concept": "Parol", "why": "Rumoca's parser is generated." },
        ]))
        .unwrap();
        let resolved = resolve(&walk).unwrap();
        assert_eq!(
            resolved[0].reading.as_ref().map(|r| r.part.as_str()),
            Some("Chapter 4, Scanning")
        );
        assert_eq!(resolved[1].reading, None);

        let html = to_html(&resolved).unwrap();
        assert!(html.contains(HEADING), "{html}");
        assert!(
            html.contains("<a href=\"https://craftinginterpreters.com/scanning.html\">Crafting Interpreters</a>, Chapter 4, Scanning"),
            "{html}"
        );
        assert!(html.contains(NO_READING), "{html}");
        let md = to_markdown(&resolved).unwrap();
        assert!(
            md.contains("[Crafting Interpreters](https://craftinginterpreters.com/scanning.html)"),
            "{md}"
        );
        assert!(md.contains(NO_READING), "{md}");

        let invented: Vec<Prerequisite> = serde_json::from_value(serde_json::json!([
            { "concept": "Parsing", "why": "x", "read": "dragon-book-ch4" },
            { "concept": "", "why": "" },
        ]))
        .unwrap();
        let problems = resolve(&invented).unwrap_err();
        assert!(
            problems[0].contains("`dragon-book-ch4` is not on HRW's list"),
            "{problems:?}"
        );
        assert!(problems[1].contains("give both"), "{problems:?}");
        // Nothing to list draws nothing.
        assert_eq!(to_html(&[]), None);
        assert_eq!(to_markdown(&[]), None);
    }
}
