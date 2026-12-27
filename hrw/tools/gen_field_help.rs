//! Regenerate `src/field_help.json` — the generic (build-time) field-help table.
//!
//! Run after a Rumoca rebase (see `docs/updating-rumoca.md`), or when
//! `field_help_harvest::tests::the_committed_field_help_is_current` fails:
//!
//! ```text
//! cargo run -p hrw --example gen_field_help
//! ```
//!
//! The harvesting is `hrw::field_help_harvest`, in the library so a test can compare
//! the committed file with what the crates' docs make; this only writes the file.

use hrw::field_help_harvest::{FIELD_HELP_PATH, generate};

fn main() {
    let made = generate();
    std::fs::write(FIELD_HELP_PATH, &made.json).expect("write field_help.json");
    eprintln!(
        "wrote {} field names, {} (crate, doc) pairs, {} (type, field) docs → {FIELD_HELP_PATH}",
        made.field_names, made.pairs, made.typed,
    );
}
