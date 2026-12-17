//! Harvest `src/field_help.json` — the generic (build-time) field-help table — from the
//! Rumoca crates' `///` docs.
//!
//! `examples/gen_field_help.rs` writes the file with [`generate`]; the test below
//! regenerates it in memory and compares it with the committed copy, so a doc comment
//! changed in a `crates/rumoca-*` file cannot leave a stale tooltip behind unnoticed.
//! (Until 2026-12-17 the harvesting lived in the example, and nothing checked the file.)
//!
//! It locates each harvested crate's source via `cargo metadata` (no hard-coded path),
//! extracts every `///` doc comment that sits on a struct field, and writes two tables
//! the app embeds:
//!
//! - **`fields`** — `field -> crate -> doc`, longest doc winning when a name recurs
//!   within one crate. What a stage keyed by crate reads.
//! - **`types`** — `crate -> type -> field -> doc`, the doc on **that type's** field.
//!   Added 2026-11-08 because the first table cannot tell two same-named fields of one
//!   crate apart: `rumoca-phase-structural` documents `scalar` on both
//!   `InitialValuePin` ("zero for scalar pins") and `PinTerm` ("zero for scalar terms"),
//!   and `PinTerm`'s is one character longer, so a pin's tooltip described a term.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

// The single list of harvested IR crates — see `field_help::IR_CRATES` for why it
// fell a stage behind.
use crate::field_help::IR_CRATES;

/// Where the committed table lives.
pub const FIELD_HELP_PATH: &str = crate::manifest_path!("src", "field_help.json");

/// `crate -> type -> field -> doc`.
type TypeDocs = BTreeMap<String, BTreeMap<String, BTreeMap<String, String>>>;

/// `field -> crate -> doc`.
type FieldDocs = BTreeMap<String, BTreeMap<String, String>>;

/// What [`generate`] made, with the counts the example prints.
pub struct Generated {
    /// The file's text, exactly as it is to be written.
    pub json: String,
    /// How many field names the `fields` table carries.
    pub field_names: usize,
    /// How many (crate, doc) pairs the `fields` table carries.
    pub pairs: usize,
    /// How many (type, field) docs the `types` table carries.
    pub typed: usize,
}

/// Harvest every crate in [`IR_CRATES`] and return the table's text.
///
/// Panics when `cargo metadata` fails or a crate is not a workspace member: this is a
/// tool, and a partial table would be a silent one.
pub fn generate() -> Generated {
    // `--no-deps` lists exactly the workspace members, which is where every harvested
    // crate lives; it also needs no network.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run `cargo metadata`");
    assert!(out.status.success(), "cargo metadata failed");
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("parse cargo metadata");

    // **field -> crate -> doc**, so a tooltip can say which crate's type it describes.
    // Flat `field -> doc` was the defect: one global namespace meant `names`, documented
    // in rumoca-ir-ast as an import clause, supplied the tooltip for Solve lowering's
    // `solver_maps.names`.
    let mut docs: FieldDocs = BTreeMap::new();
    // **crate -> type -> field -> doc** — the owning type, so a stage whose value is a
    // known type can ask for that type's field rather than for the crate's longest doc.
    let mut types: TypeDocs = BTreeMap::new();
    for crate_name in IR_CRATES {
        let src_dir = src_dir_of(&meta, crate_name);
        let mut files = Vec::new();
        collect_rs(&src_dir, &mut files);
        // Sorted, so which of two equal-length docs wins never depends on the order
        // the file system lists a directory in.
        files.sort();
        for f in &files {
            extract(
                &std::fs::read_to_string(f).expect("read source"),
                crate_name,
                &mut docs,
                &mut types,
            );
        }
    }

    // Pretty and sorted, for stable diffs.
    let json = serde_json::to_string_pretty(&serde_json::json!({
        "fields": docs,
        "types": types,
    }))
    .expect("serialize");
    Generated {
        json: json + "\n",
        field_names: docs.len(),
        pairs: docs.values().map(BTreeMap::len).sum(),
        typed: types
            .values()
            .flat_map(BTreeMap::values)
            .map(BTreeMap::len)
            .sum(),
    }
}

/// The `src/` dir of a workspace member, from `cargo metadata`.
fn src_dir_of(meta: &serde_json::Value, crate_name: &str) -> PathBuf {
    let manifest = meta["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .find(|p| p["name"] == crate_name)
        .unwrap_or_else(|| panic!("{crate_name} is not a workspace member"))["manifest_path"]
        .as_str()
        .expect("manifest_path")
        .to_owned();
    PathBuf::from(&manifest)
        .parent()
        .expect("crate dir")
        .join("src")
}

/// Recursively gather `*.rs` files under `dir`.
fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Associate each `///` comment block with the struct field it precedes.
/// `#[...]` attribute lines between the doc and the field are skipped so the
/// doc still attaches. Longest doc wins when a field name appears on many types.
///
/// Each field doc is also filed under the **type it sits in** — the most recent
/// `struct`/`enum` line above it (see [`type_name`]). Structs do not nest, so the most
/// recent one is the enclosing one for every field line a struct body can contain. A
/// field doc that sits in an enum's struct-like variant is filed under the enum.
fn extract(src: &str, crate_name: &str, docs: &mut FieldDocs, types: &mut TypeDocs) {
    let mut buf: Vec<String> = Vec::new();
    let mut owner: Option<String> = None;
    for line in src.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("///") {
            buf.push(rest.trim().to_owned());
        } else if t.starts_with("#[") {
            // attribute between the doc and the field — keep the buffer
        } else {
            if let Some(name) = type_name(line) {
                owner = Some(name);
            }
            if !buf.is_empty()
                && let Some(name) = field_name(line)
            {
                let doc = buf
                    .iter()
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !doc.is_empty() {
                    if let Some(ty) = &owner {
                        // Longest wins only within ONE type, which happens only across
                        // an enum's variants.
                        let per_type = types
                            .entry(crate_name.to_owned())
                            .or_default()
                            .entry(ty.clone())
                            .or_default();
                        if per_type.get(&name).is_none_or(|d| doc.len() > d.len()) {
                            per_type.insert(name.clone(), doc.clone());
                        }
                    }
                    // Longest wins WITHIN a crate — a field name can appear on several
                    // types there. Across crates nothing is discarded any more, which is
                    // the whole point: the reader is told which crate they are reading.
                    let per_crate = docs.entry(name).or_default();
                    if per_crate
                        .get(crate_name)
                        .is_none_or(|d| doc.len() > d.len())
                    {
                        per_crate.insert(crate_name.to_owned(), doc);
                    }
                }
            }
            buf.clear();
        }
    }
}

/// The type a line declares, from `pub struct Foo<'a> {` / `pub(crate) enum Bar {` /
/// `struct Baz;` — the identifier after `struct` or `enum`, without generics.
fn type_name(line: &str) -> Option<String> {
    let mut t = line.trim();
    if let Some(r) = t.strip_prefix("pub") {
        t = r.trim_start();
        if let Some(r) = t.strip_prefix('(') {
            t = r.split_once(')')?.1.trim_start();
        }
    }
    let rest = t
        .strip_prefix("struct ")
        .or_else(|| t.strip_prefix("enum "))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase())
        .then_some(name)
}

/// The field name from a line like `pub foo: Bar,` / `foo: Bar,` — a snake_case
/// identifier before the first `:`. Returns `None` for non-field items (fns,
/// consts, enum variants) so their doc comments are ignored.
fn field_name(line: &str) -> Option<String> {
    let mut t = line.trim();
    for pfx in ["pub(crate) ", "pub(crate)", "pub "] {
        if let Some(r) = t.strip_prefix(pfx) {
            t = r.trim_start();
            break;
        }
    }
    let colon = t.find(':')?;
    let name = t[..colon].trim();
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_lowercase() || first == '_') {
        return None;
    }
    if chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        Some(name.to_owned())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The committed `field_help.json` is what the crates' docs make today.**
    ///
    /// A `///` doc edited in a `crates/rumoca-*` file (a rebase does this wholesale)
    /// changes what the tooltip should say, and the embedded file went on saying the
    /// old thing with nothing to notice: a stale tooltip looks exactly like a current
    /// one. Fix by running `cargo run -p hrw --example gen_field_help`.
    #[test]
    fn the_committed_field_help_is_current() {
        let made = generate().json;
        let committed = std::fs::read_to_string(FIELD_HELP_PATH).expect("read field_help.json");
        if made == committed {
            return;
        }
        let made_lines: Vec<&str> = made.lines().collect();
        let committed_lines: Vec<&str> = committed.lines().collect();
        let first = made_lines
            .iter()
            .zip(&committed_lines)
            .position(|(a, b)| a != b)
            .unwrap_or(made_lines.len().min(committed_lines.len()));
        panic!(
            "src/field_help.json is stale: regenerated {} lines, committed {}; first \
             difference at line {}:\n  made:      {:?}\n  committed: {:?}\nRun `cargo run \
             -p hrw --example gen_field_help`.",
            made_lines.len(),
            committed_lines.len(),
            first + 1,
            made_lines.get(first),
            committed_lines.get(first),
        );
    }

    /// The extractor files a doc under its field and its type, and skips what is not a
    /// field — so a broken extractor cannot pass the comparison above by making both
    /// sides empty (the generated file is only ever compared to its own output).
    #[test]
    fn a_field_doc_is_filed_under_its_field_and_its_type() {
        let src = "pub struct Pin {\n    /// The pin's value.\n    #[serde(default)]\n    \
                   pub value: f64,\n    /// Not a field.\n    pub fn f() {}\n}\n";
        let (mut docs, mut types) = (FieldDocs::new(), TypeDocs::new());
        extract(src, "k", &mut docs, &mut types);
        assert_eq!(docs["value"]["k"], "The pin's value.");
        assert_eq!(types["k"]["Pin"]["value"], "The pin's value.");
        assert_eq!(docs.len(), 1, "{docs:?}");
    }
}
