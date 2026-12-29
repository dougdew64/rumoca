//! **Run the pre-commit sequence in the one order that works.**
//!
//! ```text
//! cargo run -p hrw --example gate            # decides DOCS, CONTENT, FAST or FULL
//! cargo run -p hrw --example gate -- --full  # force the full suite
//! cargo run -p hrw --example gate -- --fast  # force the cheap suite
//! ```
//!
//! # DOCS runs no tests — Doug's ruling, 2026-11-08
//!
//! A diff that cannot change the Rust build runs only what is left in its lane and stops,
//! in about a second (it regenerated the lab catalogue until the labs went, 2026-12-23). It used to run the whole `--lib` suite (968 tests, 68–132 s on
//! 11-08), because the document checkers live there — so a one-line markdown fix cost
//! more than many code changes, which Doug ruled out. The doc checkers still run, **with the
//! next code change's gate**,
//! and anything they find is fixed then, in a batch. `--full` still forces everything.
//!
//! # CONTENT runs the content's own checks (Doug, 2026-12-28)
//!
//! Committed walks and the list of verified readings are read while HRW runs, never compiled
//! in, so a diff of those (documents beside them or not) runs `gate_policy::CONTENT_CHECKS`
//! and stops.
//!
//! # Why this exists, measured rather than assumed
//!
//! `CLAUDE.md` states the order — **fmt, then generate, then lint, then test** — and
//! explains what each mis-ordering costs. On 2026-08-23 Claude got it wrong **six
//! times in one session**, most of them by running `clippy` and the gate straight
//! after `cargo fmt`: formatting rewraps lines, `docs/architecture.md` carries module
//! line counts derived from the source, and `architecture_regions_are_current` then
//! fails **at the end of a 230-second run**.
//!
//! Before that session the same mistake had cost the gate four times. Ten instances
//! of one ordering error is not a memory problem, and the repository's own rule for
//! this case is that **a rule which keeps being got wrong wants a mechanism**, the way
//! `no_function_has_two_test_attributes` replaced remembering where to put a test.
//!
//! **It automates an order, not a judgement.** Every command here is one `CLAUDE.md`
//! already prescribes; none is new, and none is skipped on this tool's own opinion.
//!
//! # The two-gate rule for `crates/`, which is the other thing it enforces
//!
//! Touching a `crates/rumoca-*` file requires **both** `cargo fmt` and `cargo clippy`
//! for that crate. `fmt` was missing from the written rule until 2026-08-05 and cost
//! **82 unformatted hunks across four crates**, accumulated over a week in which
//! clippy was run every single time — *a rule that names one of two gates reads as
//! complete*. So the changed crates are detected from the diff and both are run,
//! rather than left to be remembered.
//!
//! They interact, which is why the order matters here too: formatting rewrapped
//! `reduce_constrained_dummy_derivatives_with_trace` from 99 lines to 102, over
//! `too_many_lines`'s threshold — so fmt-then-clippy is the only sequence that lints
//! the code in the shape it will ship in.
//!
//! # What it does not do
//!
//! It does not commit, and it does not push. It does not run the notebook content
//! check (`--features notebook-check`), which is deliberately outside both gates and
//! has its own triggers. And a green run here is not a claim that the change is
//! *right* — only that it is formatted, generated, linted and tested in the order
//! that makes those answers trustworthy.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn hrw_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_root() -> PathBuf {
    hrw_dir()
        .parent()
        .expect("hrw/ lives inside the workspace")
        .to_path_buf()
}

/// One step of the sequence.
struct Step {
    label: &'static str,
    args: Vec<String>,
    /// Printed when it fails, so the reader learns what the step was protecting.
    why: &'static str,
    /// Run in `hrw/gpui`, the native window's own workspace and toolchain.
    in_window: bool,
    /// Environment variables the step's `cargo` runs with.
    env: Vec<(&'static str, &'static str)>,
}

fn step(label: &'static str, args: &[&str], why: &'static str) -> Step {
    Step {
        label,
        args: args.iter().map(|s| (*s).to_owned()).collect(),
        why,
        in_window: false,
        env: Vec::new(),
    }
}

/// A step of the native window's workspace (`hrw/gpui`, charter v1.24).
fn window_step(label: &'static str, args: &[&str], why: &'static str) -> Step {
    Step {
        in_window: true,
        ..step(label, args, why)
    }
}

/// Is this binary (`hrw.exe`, `hrw-gpui.exe`) held open, so cargo cannot replace it?
///
/// The same question `check_machine` asks, and asked again here because it is the
/// difference between a 230-second run and a 230-second run that could never have
/// passed. Opening the file for write without truncating tests the real failure —
/// whether cargo can replace the binary — rather than a proxy for it.
fn binary_is_locked(exe: &Path) -> bool {
    if !exe.exists() {
        return false;
    }
    std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

/// Whether Windows lists a process with this image name (`hrw.exe`) — asked of
/// `tasklist`, not inferred.
///
/// `false` when `tasklist` is unavailable, so off Windows the message names the other
/// causes rather than claiming a process it could not look for.
fn process_running(image: &str) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {image}"), "/NH"])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains(image)
        })
}

/// Stop the gate before a step that must relink `exe` while something holds it.
///
/// **Windows only, by construction**: the paths end in `.exe`, so off Windows the file
/// never exists and nothing is refused. That is correct and not an accident — on Linux
/// the linker replaces a running binary without complaint, and opening one for write
/// fails with `ETXTBSY`, which would refuse the gate for no reason.
fn refuse_if_locked(exe: &Path, image: &str, what: &str) {
    if !binary_is_locked(exe) {
        return;
    }
    // **Say what was measured, then what was looked for** (2026-11-08). This
    // printed "HRW is running" from the lock alone, and on 11-08 the claim was
    // false: no hrw.exe process existed, Claude relayed the message to Doug as
    // fact — "you have it open" — and Doug corrected it. A locked file has more
    // than one cause, and the process list is cheap to ask.
    let cause = if process_running(image) {
        format!("An {image} process is running ({what}): close it and re-run.")
    } else {
        format!(
            "No {image} process was found, so something else holds the file \u{2014} \
             a process still exiting, or a scanner reading the new binary. Re-run \
             in a moment; if it persists, find the holder before closing anything."
        )
    };
    eprintln!(
        "{} cannot be opened for writing, so the gate cannot relink it.\n{cause}\n\
         (After a clippy --all-targets that failure is permanent, not transient.)",
        exe.display()
    );
    std::process::exit(1);
}

/// Repository-relative paths of everything the working tree has changed.
///
/// `git status --porcelain` rather than `git diff --cached`: the two-gate rule is
/// about the code about to be committed, and the working tree is what a session
/// actually edits. Column 3 onward is the path in git's own spelling, which uses
/// forward slashes on every platform.
fn changed_paths(repo: &Path) -> Vec<String> {
    let Ok(out) = Command::new("git")
        .current_dir(repo)
        .args(["status", "--porcelain"])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.get(3..))
        .map(|p| p.trim_matches('"').to_owned())
        .collect()
}

fn main() {
    let repo = repo_root();
    let flags: Vec<String> = std::env::args().skip(1).collect();
    let forced_fast = flags.iter().any(|f| f == "--fast");
    let forced_full = flags.iter().any(|f| f == "--full");

    let changed = changed_paths(&repo);
    let refs: Vec<&str> = changed.iter().map(String::as_str).collect();

    // **DOCS: a diff inert to the Rust build skips clippy, and therefore needs no
    // relink — added 2026-09-24.**
    //
    // The lock check used to sit ABOVE this line, before the diff had even been read,
    // so editing markdown demanded that HRW be closed. Doug had to close it twice in
    // one session to commit prose, and cited that cost as a reason to keep lectures
    // out of the repository altogether. `gate_policy::is_docs_only` carries the
    // measurement and the `include_str!` trap; the short version is that **`clippy
    // -p hrw --all-targets` is the only step here that builds `hrw.exe`**, and a
    // document cannot change what it lints. (The window steps, which build
    // `hrw-gpui.exe`, are skipped for DOCS too; see `light` below.)
    //
    // `--fast` does not imply this. FAST is about which *test suite* runs and still
    // lints; DOCS is about whether the Rust build is involved at all, which is a
    // property of the diff and never of a flag.
    let docs_only = hrw::gate_policy::is_docs_only(refs.iter().copied());

    let content_only = hrw::gate_policy::is_content_only(refs.iter().copied());

    // `hrw.exe` is the page writer now (`hrw --report`), which the bridge
    // extension runs for a moment per report; HRW's window is `hrw-gpui.exe`, checked
    // below, where the steps that relink it are chosen. Both stay checked: `clippy hrw`
    // relinks `hrw.exe`, and a report being written holds it while it runs.
    if !docs_only && (!content_only || forced_full) {
        let exe = repo.join("target").join("debug").join("hrw.exe");
        refuse_if_locked(&exe, "hrw.exe", "HRW writing a page");
    }

    let crates = hrw::gate_policy::touched_rumoca_crates(refs.iter().copied());
    let detected_full = hrw::gate_policy::needs_full_gate(refs.iter().copied());
    let full = if forced_fast {
        false
    } else {
        forced_full || detected_full
    };
    if forced_fast && detected_full {
        eprintln!(
            "note: --fast was given, but the working tree touches src/, tools/, \
             crates/ or a Cargo.toml. That is what the FULL gate is for."
        );
    }

    // **DOCS is light** (see the module doc; it regenerated the lab catalogue until the
    // labs were deleted on 2026-12-23). Every
    // step skipped here either reads only the Rust source, which a docs-only diff
    // cannot change, or is a test the next code gate runs anyway.
    //
    // CONTENT is light too, but for its own checks, which build the library's tests and
    // neither binary.
    let light = (docs_only || content_only) && !full;

    // **HRW's window is a binary of its own workspace** (`hrw/gpui`), and the window
    // steps below relink it: `clippy --all-targets` and `cargo test`, whose integration
    // tests build the bin. While the window runs on Windows, that relink fails.
    if !light {
        let window = repo
            .join("hrw")
            .join("gpui")
            .join("target")
            .join("debug")
            .join("hrw-gpui.exe");
        refuse_if_locked(&window, "hrw-gpui.exe", "HRW's window");
    }

    let mut steps = Vec::new();
    if !light {
        steps.push(step(
            "fmt hrw",
            &["fmt", "-p", "hrw"],
            "formatting rewraps lines, and the generated docs measure the source",
        ));
    }

    // The two-gate rule, for whichever Rumoca crates this change touched.
    for name in &crates {
        steps.push(step(
            Box::leak(format!("fmt {name}").into_boxed_str()),
            &["fmt", "-p", name.as_str()],
            "upstream CI gates on `cargo fmt --all -- --check`",
        ));
    }

    if !light {
        steps.push(step(
            "gen_architecture",
            &["run", "-q", "-p", "hrw", "--example", "gen_architecture"],
            "module sizes and App field groups are derived from the formatted source",
        ));
    }

    for name in &crates {
        steps.push(step(
            Box::leak(format!("clippy {name}").into_boxed_str()),
            &["clippy", "-p", name.as_str(), "--all-targets"],
            "the Rumoca crates are clippy-clean and [workspace.lints] denies",
        ));
    }

    // **Skipped for a docs-only diff, and it is the ONLY step that builds `hrw.exe`.**
    // Everything else here builds the lib or an example. Skipping it is what lets the
    // gate run with HRW open, which is the whole point of the DOCS verdict; the
    // document checkers that actually read the changed files live in `--lib` and still
    // run below.
    if !(docs_only || light) {
        steps.push(step(
            "clippy hrw",
            &["clippy", "-p", "hrw", "--all-targets"],
            "--all-targets covers the bin, which `cargo test` never builds",
        ));
    }

    // **The notebook check, when the change can move what HRW reports.**
    //
    // Placed BEFORE the gate deliberately. It is the slower of the two (~109 s against
    // ~250 s) and it answers a different question — *did this change what Rumoca
    // produces* — which the gate cannot, because the gate was green before the change
    // too. Running it first means a fidelity drift is reported in two minutes rather
    // than six, and a drift makes the gate's verdict uninteresting anyway.
    //
    // It has its own feature because it must give each test model a **fresh**
    // `WorkerState`: against the shared worker it is order-dependent, passing alone and
    // failing in company.
    if hrw::gate_policy::touches_the_compile_path(refs.iter().copied()) {
        steps.push(step(
            "notebook (fidelity)",
            &[
                "test",
                "-p",
                "hrw",
                "--lib",
                "--features",
                "notebook-check",
                "--",
                "--test-threads=1",
                "the_committed_notebook",
            ],
            "the gate cannot tell you the compiler's OUTPUT changed \u{2014} it was \
             green before the change too",
        ));
    }

    // There was a LAB verdict here until 2026-11-08: a lab edit ran the slow-gated
    // checks that verify its tables against a compile. Retired with the cost rules —
    // a lab edit is a DOCS edit, and those checks run with the next FULL gate.
    if light {
        // No test suite: the doc checkers run with the next code change's gate. Content has
        // its own checks.
        if content_only {
            let mut args = vec!["test", "-p", "hrw", "--lib", "--", "--test-threads=1"];
            args.extend(hrw::gate_policy::CONTENT_CHECKS);
            steps.push(step(
                "content checks",
                &args,
                "HRW refuses a walk or a list of readings that breaks its rules",
            ));
        }
    } else if full {
        steps.push(step(
            "gate (full)",
            &[
                "test",
                "-p",
                "hrw",
                "--lib",
                "--test",
                "msl_resolve",
                "--features",
                "slow-tests",
                "--",
                "--test-threads=1",
            ],
            "the slow-gated checks are the ones a src/ change can break",
        ));
        // **Rustdoc's links, which nothing else resolves** (2026-12-17). A `[name]` in
        // a doc comment that names nothing renders as plain brackets, and the reader
        // following it finds nothing; 31 had built up before this step existed.
        steps.push(Step {
            env: vec![("RUSTDOCFLAGS", "-D rustdoc::broken_intra_doc_links")],
            ..step(
                "doc links",
                &["doc", "-p", "hrw", "--no-deps", "--document-private-items"],
                "a doc link that resolves to nothing is a citation that points nowhere",
            )
        });
    } else {
        steps.push(step(
            "gate (fast)",
            &["test", "-p", "hrw", "--lib", "--", "--test-threads=1"],
            "the doc checkers are what a docs-only change can break",
        ));
    }

    // **The GPUI window**, on every diff that is not documents alone: it is built from
    // HRW and the compiler, so a change to either can break it, and nothing above
    // builds it. Last, because its first build on a machine takes several minutes.
    if !light {
        steps.push(window_step(
            "fmt window",
            &["fmt"],
            "hrw/gpui is a workspace of its own, which `fmt hrw` does not reach",
        ));
        steps.push(window_step(
            "clippy window",
            &["clippy", "--all-targets"],
            "HRW must build on stable Rust too, for the window",
        ));
        steps.push(window_step(
            "window tests",
            &["test"],
            "layout, what each view shows, and that it links Rumoca's own solver",
        ));
    }

    println!(
        "HRW gate  --  {} ({} selected{})",
        repo.display(),
        if full {
            "FULL"
        } else if docs_only {
            // Named separately from FAST because the difference is visible to the
            // reader: DOCS leaves `hrw.exe` and `hrw-gpui.exe` alone, so it is the one
            // verdict that runs with HRW open.
            "DOCS \u{2014} no tests; the doc checkers run with the next code change"
        } else if content_only && light {
            "CONTENT \u{2014} the walks' and readings' own checks"
        } else {
            "FAST"
        },
        if forced_fast || forced_full {
            ", forced"
        } else {
            " from the working tree"
        },
    );
    println!();

    let started = Instant::now();
    for s in &steps {
        let at = Instant::now();
        print!("  {:<24}", s.label);
        let _ = std::io::Write::flush(&mut std::io::stdout());

        let mut cargo = Command::new("cargo");
        // `cargo run` describes this gate's own package in the environment. `ring`'s build
        // script reruns when that changes, so each gate made the next build of the window
        // compile `ring` and everything above it again (Doug, 2026-12-29).
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if name == "OUT_DIR"
                || name.starts_with("CARGO_PKG_")
                || name.starts_with("CARGO_MANIFEST_")
            {
                cargo.env_remove(&*name);
            }
        }
        cargo
            .current_dir(&repo)
            .args(&s.args)
            .envs(s.env.iter().copied());
        if s.in_window {
            // The gate itself runs under Rumoca's pinned nightly, and rustup hands that
            // choice to child processes; without it, the window's own
            // `rust-toolchain.toml` decides.
            cargo
                .current_dir(repo.join("hrw").join("gpui"))
                .env_remove("RUSTUP_TOOLCHAIN");
        }
        let status = cargo.status();

        let secs = at.elapsed().as_secs_f32();
        match status {
            Ok(st) if st.success() => println!(" ok    {secs:>6.1}s"),
            Ok(_) => {
                println!(" FAIL  {secs:>6.1}s");
                eprintln!(
                    "\n`cargo {}` failed.\n  why this step is here: {}\n\n\
                     Nothing after it ran, so the tree is formatted and generated only \
                     as far as this point.",
                    s.args.join(" "),
                    s.why,
                );
                std::process::exit(1);
            }
            Err(e) => {
                println!(" ERROR {secs:>6.1}s");
                eprintln!("\ncould not run `cargo {}`: {e}", s.args.join(" "));
                std::process::exit(1);
            }
        }
    }

    println!();
    println!(
        "Green in {:.1}s. Ready to commit.",
        started.elapsed().as_secs_f32()
    );
}
