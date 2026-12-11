//! **No test of the egui window is forgotten.** `docs/gpui-port.md` lists each one, with
//! its counterpart here or the reason it no longer applies. egui may not be deleted
//! while a line is unchecked; this test makes sure the list has every line it should.

use std::path::Path;

fn read(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The names of a file's tests: the first `fn` after each `#[test]`.
fn tests_in(source: &str) -> Vec<String> {
    source
        .split("#[test]")
        .skip(1)
        .filter_map(|after| {
            let name = after
                .split_once("\nfn ")
                .or_else(|| after.split_once("    fn "))?
                .1;
            Some(name[..name.find('(')?].to_owned())
        })
        .collect()
}

/// The files that draw the egui window and have tests of their own.
const DRAWING: [&str; 33] = [
    "artifact_pane",
    "canvas",
    "connection_anim",
    "equation_sheet_view",
    "error_summary",
    "find_bar",
    "flatten_readable",
    "incidence_view",
    "instance_anatomy",
    "log_view",
    "matching_anim",
    "matrix_marks",
    "matrix_panes",
    "model_list",
    "nav_view",
    "pointing",
    "pre_lowering_anim",
    "question_bar",
    "reduction_anim",
    "reduction_view",
    "report_sub_view",
    "screenshot",
    "simplify_readable",
    "source_view",
    "specimen_purpose",
    "specimen_source",
    "spyplot",
    "stage_tabs",
    "structural_readable",
    "sub_view_rows",
    "tarjan_anim",
    "tearing_anim",
    "tree",
];

#[test]
fn every_test_of_the_egui_window_is_on_the_list() {
    let list = read("docs/gpui-port.md");
    let mut found = 0;
    for file in ["src/ui_tests.rs", "src/app/tests.rs"] {
        let names = tests_in(&read(file));
        assert!(names.len() > 30, "{file}: found {} tests", names.len());
        for name in names {
            assert!(
                list.contains(&format!("] `{name}`")),
                "`{name}` ({file}) is not in docs/gpui-port.md",
            );
            found += 1;
        }
    }
    for file in DRAWING {
        for name in tests_in(&read(&format!("src/{file}.rs"))) {
            assert!(
                list.contains(&format!("] `{file}::{name}`")),
                "`{file}::{name}` is not in docs/gpui-port.md",
            );
            found += 1;
        }
    }
    // Fewer as logic moves out of egui's files, and its tests with it.
    assert!(found > 200, "found {found} tests");
}

/// A counterpart the list names is a test that exists.
#[test]
fn every_counterpart_on_the_list_exists() {
    let list = read("docs/gpui-port.md");
    let mut checked = 0;
    for line in list.lines().filter(|l| l.starts_with("- [x] `")) {
        // As the list writes each file, and where it is.
        for (file, at) in [
            ("tests/window.rs", "gpui/tests/window.rs"),
            ("src/session.rs", "gpui/src/session.rs"),
            ("error_blocks.rs", "src/error_blocks.rs"),
            ("finding.rs", "src/finding.rs"),
            ("live_debug.rs", "src/live_debug.rs"),
            ("models.rs", "src/models.rs"),
        ] {
            let Some((_, rest)) = line.split_once(&format!("`{file}`: ")) else {
                continue;
            };
            let name = rest.split([' ', '(', ',', ';']).next().unwrap_or_default();
            if name == "NO_LIBRARY" || name == "LiveKind::refusal" {
                continue; // a sentence or a rule, not a test
            }
            assert!(
                read(at).contains(&format!("fn {name}()")),
                "{line}: no such test in {at}",
            );
            checked += 1;
        }
    }
    assert!(checked > 20, "checked {checked}");
}
