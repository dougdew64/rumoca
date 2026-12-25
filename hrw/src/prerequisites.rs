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
//! The block is drawn here, once, as HTML for the report and as Markdown for the window
//! (charter Decision 24): both surfaces only show it.

use crate::compile_report::escape_html;

/// HRW's list of verified readings. Compiled in, so a reading the list lacks is refused at
/// once, and a change to the list is a change to code.
const LIST: &str = include_str!("prerequisites.json");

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

/// Every verified reading.
pub fn readings() -> Vec<Reading> {
    serde_json::from_str(LIST).unwrap_or_default()
}

/// Look up each prerequisite's reading. Every id not on the list is named, and one
/// refuses the walk, as an unresolved stop does.
pub fn resolve(list: &[Prerequisite]) -> Result<Vec<Resolved>, Vec<String>> {
    let readings = readings();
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

    /// The list reads, every entry is whole, ids are unique, and every link is a web page:
    /// a list that failed to parse would refuse every walk that cites it, silently empty.
    #[test]
    fn the_list_of_readings_is_whole() {
        let list = readings();
        assert!(list.len() >= 7, "the list parsed: {}", list.len());
        let mut ids = std::collections::HashSet::new();
        for r in &list {
            assert!(ids.insert(r.id.clone()), "duplicate id {}", r.id);
            for field in [&r.title, &r.author, &r.part, &r.verified] {
                assert!(!field.trim().is_empty(), "{}: an empty field", r.id);
            }
            assert!(r.url.starts_with("https://"), "{}: {}", r.id, r.url);
            assert_eq!(r.verified.len(), 10, "{}: verified as YYYY-MM-DD", r.id);
        }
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
