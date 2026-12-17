//! **Where a variable is mentioned in the Modelica source, decided by name
//! resolution** (`docs/ideas.md` #93).
//!
//! The flat model names a variable by its instance path (`R.p.v`); the source
//! names it relative to a class (`v` inside `OnePort`, `R.p` in a `connect`).
//! Which written occurrence means which instance path is name resolution's
//! answer, and Rumoca now reports it during the compile
//! (`rumoca_core::reference_trace`, captured in `worker.rs` beside the
//! connection frames). This module only reads those records. **Nothing here
//! matches source text**: a mention is an occurrence the compiler resolved to
//! the variable, or to a component that holds it.
//!
//! # Two kinds of mention
//!
//! - **Exact**: the occurrence resolved to the variable itself: `x` in
//!   `der(x) = v`, or `R.p` in a connect when the name found is the connector.
//! - **Via a component** (Doug's choice, 2026-12-03): the occurrence resolved to
//!   a component the variable belongs to. `R.v` is never written in
//!   `Drivetrain.mo`, but `Resistor R(...)` declares the `R` it belongs to, and
//!   `connect(src.p, R.p)` names that `R` again. Labelled "via component R".
//!
//! "Belongs to" is the instance tree's own containment: the variable's path
//! continues the component's path at a segment boundary (`R` → `R.v`,
//! `R.p` → `R.p.v`, the array `x` → its element `x[2]`). That is how Flatten
//! names an instance, so it is a structural fact about two compiler-produced
//! paths, not a guess about text.
//!
//! # One computation, two drawings
//!
//! HRW's source pane (`find_bar`, `specimen_source`) and the report's source
//! column (`compile_report::follow_data`) both call [`SourceReferences::mentions_of`].

use std::collections::{BTreeMap, HashMap};

use rumoca_core::SourceId;
use rumoca_core::reference_trace::{ReferenceRole, ResolvedReference};

/// The hover on every source count, in HRW and on the pages: what is counted, and
/// what name resolution does not report yet, so a count is never silently short.
pub const SOURCE_COUNT_HOVER: &str = "Occurrences Rumoca\u{2019}s name resolution tied to this \
     variable during the compile, or to a component it belongs to (marked lighter). Not counted \
     yet: range connects such as connect(a[1:3], b[1:3]), a modifier nested inside another \
     (the b in a(b(c = 1))), and modifiers in an extends clause.";

/// One occurrence in the source that mentions the variable being found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMention {
    /// Byte offsets into the source file.
    pub start: usize,
    pub end: usize,
    /// What the occurrence is: a declaration, a connect endpoint, a reference
    /// in an equation, or a component a dotted name passes through.
    pub role: ReferenceRole,
    /// `None` when the occurrence names the variable itself; otherwise the
    /// component it names, which holds the variable.
    pub via: Option<String>,
}

/// The resolved references of one source file, indexed by the path each
/// resolved to. Build once per compile; [`Self::mentions_of`] per name.
#[derive(Debug, Default, Clone)]
pub struct SourceReferences {
    by_path: HashMap<String, Vec<(usize, usize, ReferenceRole)>>,
}

impl SourceReferences {
    /// Keep the records whose occurrence lies in `source`, de-duplicated: a
    /// class instantiated twice reports the same occurrence twice.
    pub fn new(records: &[ResolvedReference], source: SourceId) -> Self {
        let mut by_path: HashMap<String, Vec<(usize, usize, ReferenceRole)>> = HashMap::new();
        for r in records.iter().filter(|r| r.span.source == source) {
            let entry = (r.span.start.0, r.span.end.0, r.role);
            let list = by_path.entry(r.resolved.clone()).or_default();
            if !list.contains(&entry) {
                list.push(entry);
            }
        }
        Self { by_path }
    }

    pub fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }

    /// Every mention of `name`, in source order: exact ones, then the
    /// occurrences of each component holding it. Where two mentions start at the
    /// same place and one contains the other (`R` inside `R.p` in a connect), only
    /// the longer is kept: it is the more specific statement about that text.
    pub fn mentions_of(&self, name: &str) -> Vec<SourceMention> {
        let mut found = Vec::new();
        let mut paths: Vec<&str> = enclosing_paths(name);
        paths.push(name);
        for path in paths {
            let via = (path != name).then(|| path.to_owned());
            for &(start, end, role) in self.by_path.get(path).into_iter().flatten() {
                found.push(SourceMention {
                    start,
                    end,
                    role,
                    via: via.clone(),
                });
            }
        }
        // Longest first at each start, so a contained mention meets its container.
        found.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
        let mut kept: Vec<SourceMention> = Vec::new();
        for m in found {
            let contained = kept.iter().any(|k| {
                k.start <= m.start && m.end <= k.end && (k.start, k.end) != (m.start, m.end)
            });
            let duplicate = kept.iter().any(|k| (k.start, k.end) == (m.start, m.end));
            if !contained && !duplicate {
                kept.push(m);
            }
        }
        kept
    }
}

/// The paths of the components that hold `name`, outermost first: every prefix
/// ending at a segment boundary (`.` or `[`) outside quotes and subscripts.
/// `a.b[2].c` → `a`, `a.b`, `a.b[2]`.
fn enclosing_paths(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quoted = false;
    for (i, c) in name.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            _ if quoted => {}
            '[' => {
                if depth == 0 && i > 0 {
                    out.push(&name[..i]);
                }
                depth += 1;
            }
            ']' => depth = depth.saturating_sub(1),
            '.' if depth == 0 && i > 0 => out.push(&name[..i]),
            _ => {}
        }
    }
    out.dedup();
    out
}

/// A mention placed on its line, for drawing: 1-based line, and the offsets
/// within that line in bytes (the GPUI window's source panel) and UTF-16 units (the
/// pages' JavaScript).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedMention {
    /// Byte offset of the mention in the file, as in [`SourceMention::start`].
    pub abs_start: usize,
    pub line: u32,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start16: usize,
    pub end16: usize,
    pub via: Option<String>,
}

/// Place `mentions` on the lines of `text` ([`str::lines`] numbering). A
/// mention running past its line's end is cut at the end; one whose offsets do
/// not fit `text` (an edited file) is dropped rather than drawn somewhere else.
pub fn place(text: &str, mentions: &[SourceMention]) -> Vec<PlacedMention> {
    let mut starts = Vec::new();
    let mut at = 0usize;
    for line in text.split_inclusive('\n') {
        starts.push(at);
        at += line.len();
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for m in mentions {
        if m.end > text.len() || !text.is_char_boundary(m.start) || !text.is_char_boundary(m.end) {
            continue;
        }
        let index = starts.partition_point(|&s| s <= m.start).saturating_sub(1);
        let Some(line) = lines.get(index) else {
            continue;
        };
        let start_byte = m.start - starts[index];
        let end_byte = (m.end - starts[index]).min(line.len());
        if start_byte >= end_byte {
            continue;
        }
        let u16_len = |s: &str| s.encode_utf16().count();
        out.push(PlacedMention {
            abs_start: m.start,
            line: (index + 1) as u32,
            start_byte,
            end_byte,
            start16: u16_len(&line[..start_byte]),
            end16: u16_len(&line[..end_byte]),
            via: m.via.clone(),
        });
    }
    out
}

/// The pages' form: for each name with at least one mention, its placed
/// mentions as `[line, start16, end16, via-or-null]`, in source order.
pub fn mentions_json(
    refs: &SourceReferences,
    text: &str,
    names: &[String],
) -> BTreeMap<String, serde_json::Value> {
    names
        .iter()
        .filter_map(|name| {
            let placed = place(text, &refs.mentions_of(name));
            (!placed.is_empty()).then(|| {
                let rows: Vec<serde_json::Value> = placed
                    .iter()
                    .map(|p| serde_json::json!([p.line, p.start16, p.end16, p.via]))
                    .collect();
                (name.clone(), serde_json::Value::Array(rows))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumoca_core::{BytePos, Span};

    const SRC: SourceId = SourceId(7);

    fn rec(role: ReferenceRole, start: usize, end: usize, resolved: &str) -> ResolvedReference {
        ResolvedReference {
            role,
            span: Span {
                source: SRC,
                start: BytePos(start),
                end: BytePos(end),
            },
            resolved: resolved.to_owned(),
        }
    }

    /// `  Resistor R(R = 0.5);\n  connect(src.p, R.p);\n` with the records
    /// Rumoca reports for it, plus one in another file.
    const TEXT: &str = "  Resistor R(R = 0.5);\n  connect(src.p, R.p);\n";

    fn records() -> Vec<ResolvedReference> {
        use ReferenceRole::*;
        vec![
            rec(Declaration, 11, 12, "R"),
            rec(EnclosingComponent, 33, 36, "src"),
            rec(ConnectEndpoint, 33, 38, "src.p"),
            rec(EnclosingComponent, 40, 41, "R"),
            rec(ConnectEndpoint, 40, 43, "R.p"),
            // The same declaration reported twice (two instances): one mention.
            rec(Declaration, 11, 12, "R"),
            // Another file: never a mention in this one.
            ResolvedReference {
                span: Span {
                    source: SourceId(8),
                    start: BytePos(0),
                    end: BytePos(1),
                },
                ..rec(Declaration, 0, 1, "R.v")
            },
        ]
    }

    #[test]
    fn a_member_is_found_through_the_component_that_holds_it() {
        let refs = SourceReferences::new(&records(), SRC);
        let got = refs.mentions_of("R.v");
        assert_eq!(
            got.iter()
                .map(|m| (m.start, m.via.as_deref()))
                .collect::<Vec<_>>(),
            vec![(11, Some("R")), (40, Some("R"))],
            "the declaration of R and the R in R.p; R.p itself does not hold R.v"
        );
        assert_eq!(
            refs.mentions_of("src.v")
                .iter()
                .map(|m| (m.start, m.end))
                .collect::<Vec<_>>(),
            vec![(33, 36)],
            "src is not declared in this fixture, but the connect names it"
        );
        assert!(refs.mentions_of("gnd.v").is_empty(), "nothing names gnd");
    }

    #[test]
    fn the_most_specific_mention_wins_where_two_overlap() {
        let refs = SourceReferences::new(&records(), SRC);
        let got = refs.mentions_of("R.p.v");
        assert_eq!(
            got.iter()
                .map(|m| (m.start, m.end, m.via.as_deref()))
                .collect::<Vec<_>>(),
            vec![(11, 12, Some("R")), (40, 43, Some("R.p"))],
            "`R.p` in the connect, not its `R` as well"
        );
        let exact = refs.mentions_of("R.p");
        assert_eq!(
            exact.last().map(|m| m.via.clone()),
            Some(None),
            "R.p is exact"
        );
    }

    /// The pages' rows, placed on `TEXT`'s lines; a name with no mention has no row.
    #[test]
    fn the_pages_get_each_mention_on_its_line() {
        assert_eq!(
            (&TEXT[11..12], &TEXT[40..43]),
            ("R", "R.p"),
            "the fixture's offsets"
        );
        let refs = SourceReferences::new(&records(), SRC);
        let json = mentions_json(&refs, TEXT, &["R.v".to_owned(), "gnd.v".to_owned()]);
        assert_eq!(
            serde_json::Value::Object(json.into_iter().collect()),
            serde_json::json!({ "R.v": [[1, 11, 12, "R"], [2, 17, 18, "R"]] })
        );
    }

    #[test]
    fn enclosing_paths_stop_at_segment_boundaries_only() {
        assert_eq!(enclosing_paths("a.b[2].c"), vec!["a", "a.b", "a.b[2]"]);
        assert_eq!(enclosing_paths("x"), Vec::<&str>::new());
        assert_eq!(
            enclosing_paths("'a.b'.c"),
            vec!["'a.b'"],
            "a quoted dot is not a boundary"
        );
        assert_eq!(
            enclosing_paths("v[a.b]"),
            vec!["v"],
            "nor is a dot in a subscript"
        );
    }

    #[test]
    fn placing_counts_utf16_for_the_pages_and_bytes_for_the_window() {
        let text = "a \u{2192} R\nR.p\n";
        let mentions = vec![
            SourceMention {
                start: 6,
                end: 7,
                role: ReferenceRole::Declaration,
                via: None,
            },
            SourceMention {
                start: 8,
                end: 11,
                role: ReferenceRole::ConnectEndpoint,
                via: Some("R".into()),
            },
            // Past the end of the text: dropped, never drawn elsewhere.
            SourceMention {
                start: 40,
                end: 41,
                role: ReferenceRole::Declaration,
                via: None,
            },
        ];
        let placed = place(text, &mentions);
        assert_eq!(placed.len(), 2);
        assert_eq!(
            (placed[0].line, placed[0].start_byte, placed[0].start16),
            (1, 6, 4),
            "the arrow is three bytes and one UTF-16 unit"
        );
        assert_eq!(
            (placed[1].line, placed[1].start_byte, placed[1].end_byte),
            (2, 0, 3)
        );
    }
}
