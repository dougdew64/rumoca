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
    assert!(found > 200, "found {found} tests");
}

/// A counterpart the list names is a test that exists.
#[test]
fn every_counterpart_on_the_list_exists() {
    let list = read("docs/gpui-port.md");
    let mut checked = 0;
    for line in list.lines().filter(|l| l.starts_with("- [x] `")) {
        for file in ["tests/window.rs", "src/session.rs"] {
            let Some((_, rest)) = line.split_once(&format!("`{file}`: ")) else {
                continue;
            };
            let name = rest.split([' ', '(']).next().unwrap_or_default();
            assert!(
                read(&format!("gpui/{file}")).contains(&format!("fn {name}()")),
                "{line}: no such test in gpui/{file}",
            );
            checked += 1;
        }
    }
    assert!(checked > 20, "checked {checked}");
}
