//! **Is the compiler in this window Rumoca's own?** This workspace is built apart from
//! Rumoca's, with its own lock file, so it could quietly link other versions of what
//! Rumoca computes with. It did once: without Rumoca's `diffsol` patch, models that
//! simulate in HRW failed here (2026-12-10). These tests fail when the two differ.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use hrw::worker::{DEFAULT_SIM_T_END, FromWorker};

fn here(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(file)
}

fn read(file: &Path) -> toml::Table {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    text.parse()
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// This window states exactly the patches Rumoca's workspace states: none since 0.11.1,
/// when Rumoca's `diffsol` fork became a direct dependency rather than a `[patch]` (which
/// applies only where it is stated). Which `diffsol` is linked is checked with every
/// other package by `the_compiler_is_built_from_rumocas_versions`.
#[test]
fn the_patches_are_rumocas() {
    let ours = read(&here("Cargo.toml"));
    let rumocas = read(&here("../../Cargo.toml"));
    assert_eq!(
        ours.get("patch"),
        rumocas.get("patch"),
        "copy `[patch]` from the root Cargo.toml: a patch applies only where it is stated",
    );
}

/// A debugger can stop in HRW and in every Rumoca crate, as it can in Rumoca's own
/// build. Without line numbers VS Code still shows the breakpoint, and it never stops
/// (found 2026-12-10, before anyone had pressed Debug here).
#[test]
fn a_debugger_can_stop_in_every_rumoca_crate() {
    let dev = |file: &str| read(&here(file))["profile"]["dev"].clone();
    let (ours, rumocas) = (dev("Cargo.toml"), dev("../../Cargo.toml"));
    let mut checked = 0;
    for (name, _, source) in packages(&here("Cargo.lock")).into_keys() {
        if !source.is_empty() || name == "hrw-gpui" {
            continue;
        }
        checked += 1;
        let of = |dev: &toml::Value, key: &str| {
            let own = dev["package"].get(&name).and_then(|p| p.get(key));
            own.or_else(|| dev.get(key)).cloned()
        };
        let here = ours["package"]
            .get(&name)
            .unwrap_or_else(|| panic!("Cargo.toml has no [profile.dev.package.{name}]"));
        for key in ["debug", "opt-level"] {
            assert_eq!(here.get(key).cloned(), of(&rumocas, key), "{name}: {key}");
        }
    }
    assert!(checked > 25, "HRW and Rumoca's crates, not {checked}");
}

/// VS Code builds this window with this folder's Rust. rustup chooses the toolchain by the
/// folder cargo runs in, and from the repository root that is Rumoca's nightly, which is
/// too old to build GPUI (2026-12-10: the first press of Debug stopped there).
#[test]
fn vs_code_builds_this_window_from_its_own_folder() {
    for (file, folder) in [
        ("../../.vscode/launch.json", "${workspaceFolder}/hrw/gpui"),
        ("../.vscode/launch.json", "${workspaceFolder}/gpui"),
    ] {
        let text = std::fs::read_to_string(here(file)).expect(file);
        let (_, entry) = text
            .split_once("\"name\": \"Debug HRW (GPUI window)\"")
            .unwrap_or_else(|| panic!("{file} has no entry for this window"));
        // The `cargo` part of the entry, which ends where its filter begins.
        let (cargo, _) = entry.split_once("\"filter\"").expect("a filter");
        assert!(
            cargo.contains(&format!("\"cwd\": \"{folder}\"")),
            "{file}: cargo must run in {folder}",
        );
    }
}

type Package = (String, String, String);

/// The packages a lock file pins, as (name, version, source), with their dependencies.
fn packages(file: &Path) -> BTreeMap<Package, Vec<String>> {
    let text = |p: &toml::Value, key: &str| {
        p.get(key)
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    read(file)["package"]
        .as_array()
        .expect("a lock file lists packages")
        .iter()
        .map(|p| {
            let needs = p
                .get("dependencies")
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|d| d.as_str().map(str::to_owned))
                .collect();
            (
                (text(p, "name"), text(p, "version"), text(p, "source")),
                needs,
            )
        })
        .collect()
}

/// The packages GPUI needs newer than Rumoca pins them, or that only a newer one brings
/// in. None computes anything: bit flags, async plumbing, system calls, time zones, the
/// search for a C compiler, and bindings for a browser neither program runs in.
const PLUMBING: [&str; 18] = [
    "bitflags",
    "find-msvc-tools",
    "futures-channel",
    "futures-core",
    "futures-io",
    "futures-macro",
    "futures-sink",
    "futures-task",
    "futures-util",
    "jiff-tzdb",
    "jiff-tzdb-platform",
    "js-sys",
    "rustix",
    "wasm-bindgen",
    "wasm-bindgen-macro",
    "wasm-bindgen-macro-support",
    "wasm-bindgen-shared",
    "web-sys",
];

/// Everything that compiling and simulating is built from here has the version Rumoca
/// pins, the plumbing above aside.
#[test]
fn the_compiler_is_built_from_rumocas_versions() {
    let ours = packages(&here("Cargo.lock"));
    let rumocas = packages(&here("../../Cargo.lock"));
    // Follow dependencies from the crates that compile and that simulate. An entry is
    // "name", or "name version" when the lock holds several versions of it.
    let mut waiting = vec!["rumoca-compile".to_owned(), "rumoca-sim".to_owned()];
    let mut reached = BTreeSet::new();
    while let Some(wanted) = waiting.pop() {
        let mut parts = wanted.split(' ');
        let (name, version) = (parts.next().unwrap_or_default(), parts.next());
        for (package, needs) in &ours {
            // Plumbing is not followed: what it brings in is plumbing too. (`syn` 3 reaches
            // the walk only through a newer `futures-macro`; until 2026-12-11 the egui window
            // put `syn` 3 in Rumoca's lock file as well, which hid this.)
            if package.0 == name
                && version.is_none_or(|v| v == package.1)
                && reached.insert(package.clone())
                && !PLUMBING.contains(&name)
            {
                waiting.extend(needs.iter().cloned());
            }
        }
    }
    for part in [
        "rumoca-phase-structural",
        "rumoca-phase-solve",
        "diffsol",
        "faer",
        "nalgebra",
    ] {
        assert!(
            reached.iter().any(|p| p.0 == part),
            "the walk reached `{part}`",
        );
    }
    let different: Vec<&Package> = reached
        .iter()
        .filter(|p| !rumocas.contains_key(p) && !PLUMBING.contains(&p.0.as_str()))
        .collect();
    assert!(
        different.is_empty(),
        "pinned differently from Rumoca's Cargo.lock: {different:#?}",
    );
}

/// And the numbers are the same: each model's run ends where the specimen notebook,
/// written by HRW's own build, says it ends. One model with events, one with a
/// constraint, one stiff.
#[test]
fn a_run_ends_where_hrws_own_run_ends() {
    for model in ["BouncingBall", "CartesianPendulum", "StiffDecay"] {
        let specimen = here(&format!("../specimens/{model}.mo"));
        let trace = here(&format!(
            "../docs/specimen-notebook/{model}/trace/simulation.json"
        ));
        let expected: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(trace).expect("a trace"))
                .expect("the trace is JSON");
        let run = deep(move || {
            let compiled = hrw::worker::compile_specimen(&specimen, Vec::new()).expect("compiles");
            assert!(matches!(compiled, FromWorker::Compiled { .. }));
            hrw::worker::simulate_specimen(&specimen, model, DEFAULT_SIM_T_END, Vec::new())
        })
        .unwrap_or_else(|e| panic!("{model} did not simulate: {e}"));
        let variables = expected["variables"].as_array().expect("variables");
        assert_eq!(run.names.len(), variables.len(), "{model}: variables");
        for (v, (name, values)) in variables.iter().zip(run.names.iter().zip(&run.data)) {
            assert_eq!(v["name"], name.as_str(), "{model}");
            let (want, got) = (
                v["final"].as_f64().expect("a number"),
                *values.last().expect("samples"),
            );
            assert!(
                (want - got).abs() <= 1e-9 * want.abs().max(1.0),
                "{model}: `{name}` ends at {got}, and in HRW at {want}",
            );
        }
    }
}

/// Rumoca needs a deep stack, as HRW's worker gives it.
fn deep<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the work did not panic")
}
