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
        assert_eq!(
            here.get("opt-level").cloned(),
            of(&rumocas, "opt-level"),
            "{name}: opt-level"
        );
        // **The window may carry more debug info than Rumoca's own build, never less**
        // (2026-12-24): the debugger runs this window, and where a walk offers a
        // breakpoint Doug inspects the variables there, while Rumoca's own test binaries
        // keep their line tables, under a size budget of their own.
        let (mine, theirs) = (here.get("debug").cloned(), of(&rumocas, "debug"));
        assert!(
            debug_level(mine.as_ref()) >= debug_level(theirs.as_ref()),
            "{name}: debug {mine:?} is less than Rumoca's {theirs:?}"
        );
        // **And every Rumoca crate has full debug info here** (`hrw/CLAUDE.md`: "keep full
        // debug info on all Rumoca crates"), so a breakpoint shows its variables.
        if name.starts_with("rumoca") {
            assert_eq!(
                debug_level(mine.as_ref()),
                3,
                "{name}: debug {mine:?}, not full"
            );
        }
    }
    assert!(checked > 25, "HRW and Rumoca's crates, not {checked}");
}

/// How much debug info a Cargo `debug` setting asks for, as a rank: none, line tables,
/// limited, full. Absent is Cargo's default for `dev`, full.
fn debug_level(value: Option<&toml::Value>) -> u8 {
    match value {
        None => 3,
        Some(toml::Value::Boolean(on)) => {
            if *on {
                3
            } else {
                0
            }
        }
        Some(toml::Value::Integer(n)) => match n {
            0 => 0,
            1 => 2,
            _ => 3,
        },
        Some(toml::Value::String(s)) => match s.as_str() {
            "none" => 0,
            "line-directives-only" | "line-tables-only" => 1,
            "limited" => 2,
            _ => 3,
        },
        Some(_) => 0,
    }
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
///
/// **The second group arrived on 2026-12-26**, when HRW began building rumoca-sim's
/// scheduled simulation (`docs/cosimulation-plan.md`): its transports (Zenoh, the
/// WebSocket) bring an async runtime and URL handling, and GPUI needs newer ones than
/// Rumoca pins (`tokio ^1.53.3` through `zbus`, `futures ^0.3.34`, the `icu` 2.4 crates
/// through `url`'s `idna`), so `cargo update --precise` to Rumoca's versions fails. The
/// async runtime, sockets, URL parsing, a UUID hash, a `cfg` helper and Windows time-zone
/// bindings carry packets and names, never a number the compiler or solver computes.
const PLUMBING: [&str; 28] = [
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
    // The scheduled simulation's transports (2026-12-26).
    "cfg_aliases",
    "futures",
    "futures-executor",
    "iana-time-zone",
    "idna",
    "sha1_smol",
    "socket2",
    "tokio",
    "url",
    "windows-link",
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
        let specimen = here(&format!("../test-models/{model}.mo"));
        let trace = here(&format!(
            "../docs/test-model-notebook/{model}/trace/simulation.json"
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
