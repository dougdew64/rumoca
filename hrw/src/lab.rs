//! **The fixture labs, as files** — what survives of the lab feature now that HRW no
//! longer shows labs (Doug, 2026-12-04: the egui labs feature "never really worked all
//! that well"; useful content folds into the guide's chapters, and the rest is deleted).
//!
//! Until the lab files go, two things still read them: the generated catalogue
//! ([`catalogue`], `CATALOGUE.md`, checked by `lab_catalogue_is_current`) and the doc
//! checks that pin a lab's blurb. The lab panel, its state, its file poll and its waker
//! went with the UI modes on 2026-12-04.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::bridge;

/// The specimens a lab points at, in first-appearance order.
///
/// **Doug went looking for a "DimensionMismatch lab" and it is called
/// `failure-typecheck`** (2026-08-05). The labs are named by *phase* — which is
/// what he asked for, because a per-phase name sets a per-phase expectation — but
/// he was thinking about the *model* in front of him. Neither name is wrong; the
/// row was just showing one axis and he was searching on the other.
///
/// Derived from the `hrw://load/<Specimen>` links rather than declared, so it
/// cannot disagree with where the lab actually sends him. Same extraction the
/// catalogue uses; shared rather than written twice.
pub(crate) fn specimens_in(md: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for raw in md.split("hrw://load/").skip(1) {
        let name: String = raw
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

/// **A lab's catalogue blurb: its first bolded line.**
///
/// Extracted from the catalogue builder on 2026-09-01 so the pin and the catalogue
/// share one derivation — this file already records that duplicating an extraction
/// produced a false claim in a comment.
///
/// **The trap this exists to make checkable.** The blurb is derived from POSITION, so
/// **inserting any bolded paragraph above a lab's opening line silently replaces its
/// catalogue summary** — once with a mid-sentence fragment. Nothing about headings is
/// involved, and nothing reports it; the reflex became regenerating the catalogue
/// after every prose edit, ~10 s each in the mode where Doug feels every second. It
/// bit three times on 2026-08-31. `every_pinned_lab_claim_holds` now pins the result
/// through the `blurb` verb in `pinned-claims.txt`.
///
/// **A new intro section goes BELOW the opening bold line**, or the pin fails by name.
pub(crate) fn blurb_of(md: &str) -> String {
    md.lines()
        .find(|l| l.trim_start().starts_with("**") && l.len() > 12)
        .map(|l| l.trim().trim_start_matches("**").replace("**", ""))
        .unwrap_or_default()
}

/// Build the lab catalogue text — the `CATALOGUE.md` written for Claude.
///
/// **In the library rather than in `examples/gen_lab_catalogue.rs`** so that
/// `lab_catalogue_is_current` calls the same code that writes the file. A checker
/// that reimplements what it checks is the drift `docs/fidelity-plan.md` warns
/// about, and a `#[path]` include of an example does not compile inside the lib.
pub fn catalogue() -> String {
    // **The one function that decides what a lab file is** (it once had a second
    // `read_dir` with its own exclusions, which is how the catalogue came to exclude
    // itself while the lab picker did not).
    let labs: Vec<PathBuf> = bridge::fixture_labs();

    let mut s = String::new();
    s.push_str("# Lab catalogue\n\n");
    s.push_str(
        "**Generated — do not edit.** `cargo run -p hrw --example gen_lab_catalogue`.\n\n\
         **Audience: Claude.** This exists so a question can be answered by citing a lab that \
         already demonstrates the thing, rather than by writing a new one that retells it \
         without its checked expectations (`docs/ideas.md` #63). Cite a stop with \
         `hrw://lab/<name>/station/<slug>`.\n\n\
         **Re-read a lab before citing it.** Everything below is derived and current; whether \
         a lab's *claims* still hold is not something a catalogue can know, and a lab \
         promised a tree the pane did not show for its whole existence.\n\n",
    );

    for path in &labs {
        let md = std::fs::read_to_string(path).unwrap_or_default();
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");

        let title = md
            .lines()
            .find_map(|l| l.strip_prefix("# "))
            .unwrap_or("(untitled)");
        let lead = blurb_of(&md);

        // **The one extraction**, not a second copy of it: an earlier duplicate of this
        // loop once made a comment claim they were shared when they were not.
        let specimens = specimens_in(&md);
        let mut stages: BTreeSet<&str> = BTreeSet::new();
        for raw in md.split("hrw://load/").skip(1) {
            let cite: &str = raw
                .split(|c: char| c.is_whitespace() || c == ')' || c == '`')
                .next()
                .unwrap_or_default();
            if let Some(st) = cite.split('/').nth(1).filter(|s| !s.is_empty()) {
                stages.insert(st);
            }
        }

        let stops: Vec<String> = crate::autoplay::parse_stations(&md)
            .iter()
            .map(|st| {
                format!(
                    "  - `{}` — {}",
                    crate::autoplay::station_slug(&st.heading),
                    st.heading.trim_start_matches('#').trim(),
                )
            })
            .collect();

        let _ = writeln!(s, "## `{name}`\n");
        let _ = writeln!(s, "**{title}**\n");
        if !lead.is_empty() {
            let lead = lead.chars().take(220).collect::<String>();
            let _ = writeln!(s, "{lead}\n");
        }
        if !specimens.is_empty() {
            let _ = writeln!(
                s,
                "- **Specimens:** {}",
                specimens
                    .iter()
                    .map(|x| format!("`{x}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if !stages.is_empty() {
            let _ = writeln!(
                s,
                "- **Stages:** {}",
                stages
                    .iter()
                    .map(|x| format!("`{x}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if !stops.is_empty() {
            let _ = writeln!(s, "- **Stations:**");
            for line in &stops {
                let _ = writeln!(s, "{line}");
            }
        }
        s.push('\n');
    }
    s
}
