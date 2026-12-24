//! **The Instantiate walk's breakpoints still stop where they say.**
//!
//! The two "Step through Instantiate" configs in the workspace's
//! `.vscode/launch.json` set eight breakpoints for `examples/instantiate_walk.rs`.
//! Three are by function name and survive edits; five stop in the middle of a
//! function and must be by line. A line breakpoint goes stale silently: when its
//! file changes, the walk still stops, on a different statement, and the narration
//! of that stop is about a moment the debugger is not at. This check makes that
//! loud: each line must still hold the statement it is meant to stop on, and each
//! function name must still name a function, or the gate fails by name and says
//! which breakpoint to update (in both configs).

/// The five line breakpoints: file (workspace-relative), line, and the statement
/// that line must hold.
const LINE_STOPS: &[(&str, usize, &str)] = &[
    // (2) the snapshot is saved, and the shift is about to run.
    (
        "crates/rumoca-phase-instantiate/src/lib.rs",
        1899,
        "shift_modifications_down(ctx, &comp.name);",
    ),
    // (4) populate is done: the declaration's modifiers are in the map.
    (
        "crates/rumoca-phase-instantiate/src/lib.rs",
        1915,
        "let record_projected_keys = if let Some(binding) = record_binding {",
    ),
    // (5) about to build the class body.
    (
        "crates/rumoca-phase-instantiate/src/lib.rs",
        1961,
        "let result = instantiate_class(tree, nested_class, Some(instance_id), None, ctx, overlay);",
    ),
    // (6) about to restore the snapshot.
    (
        "crates/rumoca-phase-instantiate/src/lib.rs",
        1971,
        "ctx.mod_env_mut().active = mod_env_snapshot;",
    ),
    // (8) what `extract_binding` returned.
    (
        "crates/rumoca-phase-instantiate/src/attributes.rs",
        29,
        "let binding_path = ast::QualifiedName::from_ident(&comp.name);",
    ),
];

/// The three function breakpoints: the lldb name and the crate source directory
/// that must define its last segment.
const FUNCTION_STOPS: &[(&str, &str)] = &[
    (
        "rumoca_phase_instantiate::instantiate_class",
        "crates/rumoca-phase-instantiate/src",
    ),
    (
        "rumoca_phase_instantiate::mod_env::populate_modification_environment",
        "crates/rumoca-phase-instantiate/src",
    ),
    (
        "rumoca_eval_ast::eval_instantiate::component_params::extract_binding",
        "crates/rumoca-eval-ast/src",
    ),
];

/// Does any `.rs` file under `dir` define `fn <name>(`?
fn defines_fn(dir: &std::path::Path, name: &str) -> bool {
    let needle = format!("fn {name}(");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            defines_fn(&path, name)
        } else {
            path.extension().is_some_and(|e| e == "rs")
                && std::fs::read_to_string(&path).is_ok_and(|text| text.contains(&needle))
        }
    })
}

#[test]
fn the_instantiate_walk_stops_where_it_says() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("hrw/ sits in the workspace");
    let launch = std::fs::read_to_string(root.join(".vscode").join("launch.json"))
        .expect("the workspace's .vscode/launch.json");
    // Every `"breakpoint set …"` string in the file, in order.
    let commands: Vec<&str> = launch
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("\"breakpoint set "))
        .map(|rest| rest.trim_end_matches(',').trim_end_matches('"'))
        .collect();

    let (mut lines_seen, mut functions_seen) = (0, 0);
    for command in &commands {
        let words: Vec<&str> = command.split_whitespace().collect();
        match words.as_slice() {
            ["-f", file, "-l", line] => {
                let line: usize = line.parse().expect("a line number");
                let Some((_, _, statement)) =
                    LINE_STOPS.iter().find(|(f, l, _)| f == file && *l == line)
                else {
                    panic!(
                        "launch.json sets a breakpoint at {file}:{line} that this check does \
                         not know: add it to LINE_STOPS with the statement it stops on, or \
                         put the old line back"
                    );
                };
                let source = std::fs::read_to_string(root.join(file)).expect("source file");
                let actual = source.lines().nth(line - 1).unwrap_or_default();
                assert!(
                    actual.contains(statement),
                    "the walk's breakpoint at {file}:{line} no longer stops on \
                     `{statement}` (the line now reads `{}`): find the statement's new line \
                     and update it in BOTH \"Step through Instantiate\" configs and in \
                     LINE_STOPS",
                    actual.trim(),
                );
                lines_seen += 1;
            }
            ["-n", name] => {
                let Some((_, dir)) = FUNCTION_STOPS.iter().find(|(n, _)| n == name) else {
                    panic!(
                        "launch.json sets a breakpoint on `{name}` that this check does not know"
                    );
                };
                let last = name.rsplit("::").next().unwrap_or(name);
                assert!(
                    defines_fn(&root.join(dir), last),
                    "the walk breaks on `{name}`, and no `fn {last}(` is defined under {dir}: \
                     it was renamed or removed, so lldb would bind that breakpoint nowhere",
                );
                functions_seen += 1;
            }
            other => {
                panic!("launch.json has a breakpoint command this check cannot read: {other:?}")
            }
        }
    }
    // Non-vacuity: both configs carry all eight, so a parse that found nothing (a
    // reformatted file, a removed config) fails rather than passing on silence.
    assert_eq!(
        (lines_seen, functions_seen),
        (2 * LINE_STOPS.len(), 2 * FUNCTION_STOPS.len()),
        "expected both walk configs to set every breakpoint: {commands:?}",
    );
}
