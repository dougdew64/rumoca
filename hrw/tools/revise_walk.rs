//! **Review and publish a walk revised from the conversation** (Doug, 2026-12-24).
//!
//! ```text
//! cargo run -p hrw --example revise_walk -- <job folder>
//! ```
//!
//! When Doug asks for his questions and their answers to improve a walk, the answering
//! session edits the walk in its job folder (`.hrw-bridge/walks/written/<walk>/walk.json`),
//! following `docs/walk-writing.md`, *Improving a walk from the conversation*. This runs what
//! a written walk gets: the check, then the review pass (a separate Claude rereading every
//! sentence against `report.json`), then publishes the walk to `hrw/walks/`, where the
//! window lists it (`walk_writer::review_and_publish`).
//!
//! It needs the window built (`cargo build` in `hrw/gpui`), whose `--check-walk` the review
//! pass runs, and finds Claude as the window does (`walk_writer::find_writer`). Takes minutes.

use std::path::{Path, PathBuf};

use hrw::walk_writer::{Job, find_writer, review_and_publish};

fn main() {
    let Some(dir) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: revise_walk <job folder>");
        std::process::exit(2);
    };
    let bridge = Path::new(hrw::bridge::BRIDGE_DIR);
    let checker = Path::new(env!("CARGO_MANIFEST_DIR")).join("gpui/target/debug/hrw-gpui");
    let result = (|| {
        if !checker.is_file() {
            return Err(format!(
                "{} is not built: run `cargo build` in hrw/gpui first",
                checker.display()
            ));
        }
        let job = Job::from_dir(bridge, &dir)?;
        let writer = find_writer()?;
        review_and_publish(&job, &writer, &checker)
    })();
    match result {
        Ok(published) => println!("published {}", published.display()),
        Err(problem) => {
            eprintln!("revise_walk: {problem}");
            std::process::exit(1);
        }
    }
}
