//! **Verify this machine is ready to work on HRW.** Run it after switching machines.
//!
//! ```text
//! cargo run -p hrw --example check_machine
//! ```
//!
//! # Why this is Rust and not a PowerShell script
//!
//! It was `hrw/scripts/check-machine.ps1` for about two hours. Doug switched
//! machines, ran it, and got *"the script is not digitally signed"* — the other
//! machine's execution policy is stricter than this one's. **The script written to
//! catch per-machine differences was blocked by a per-machine difference**, on the
//! first switch it was written for.
//!
//! `cargo run --example` has no execution policy, so the whole class is gone rather
//! than the instance. It is also the move this repository already made once:
//! `promote-run.ps1` became `examples/promote_run.rs`, and `docs/tech-debt.md`
//! carries the standing *"move it where the toolchain can check it"* trigger.
//!
//! **The build cost is a feature.** On a machine that has just been switched to, this
//! compiles `hrw` first — which proves the toolchain works, and *that* is one more
//! thing a `git pull` does not bring.
//!
//! # What it checks, and why these
//!
//! Only things that do **not** travel with a `git pull`. Everything here has cost a
//! real failure:
//!
//! - **The project settings and the context hook** — `.claude/settings.json` carries
//!   the permission allowlist *and* the `UserPromptSubmit` hook that reports HRW's
//!   assembled context on every prompt. **It used to be the archetype of this file's
//!   purpose**: `.claude/` is gitignored by upstream, so it was per machine, and
//!   without it every Bash call prompts — indistinguishable from a hang during an
//!   unattended run. Since 2026-08-30 `.gitignore` re-includes it, so it travels, and
//!   what is checked here is that its *contents* are intact rather than that it exists.
//! - **A locked `hrw-gpui.exe` or `hrw.exe`** — HRW's window (`hrw/gpui`) and its page
//!   writer. The gate cannot relink a binary that is running, and after a
//!   `clippy --all-targets` that failure is permanent rather than transient. Windows
//!   only: off Windows neither file exists, and Linux replaces a running binary.
//! - **The parsed-artifact cache** — per machine and keyed on a fingerprint of
//!   `crates/`, so a first compile re-parses the whole MSL. Advisory: it predicts a
//!   slow gate, which should not be diagnosed as a hang.
//! - **The VS Code bridge extension** — built and junctioned per machine. It shows the
//!   compilation report and carries the report's gathered items and the debug state.
//! - **Stable's `rust-src`** — `.vscode/settings.json` runs rust-analyzer under the
//!   *stable* toolchain (the pinned nightly's cargo rejects the analyzer's
//!   `--lockfile-path`, and the fallback loses the dependency graph, so Go to
//!   Definition across crates does nothing). The settings travel; the toolchain
//!   component does not. Without it the analyzer works but cannot open `std`.
//!   Advisory: it costs reading, not building. Found 2026-09-21.
//!
//! Blocking problems exit non-zero and name their fix. Advisory ones report and do
//! not, because a check that fails for things that are merely worth knowing trains
//! the reader to ignore it.

use hrw::machine_policy::{SleepRuling, fix_for, rule};
use std::path::{Path, PathBuf};
use std::process::Command;

/// `hrw/`, from which the repository root is the parent.
fn hrw_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_root() -> PathBuf {
    hrw_dir()
        .parent()
        .expect("hrw/ lives inside the workspace")
        .to_path_buf()
}

#[derive(PartialEq)]
enum Verdict {
    Pass,
    Fail,
    Warn,
}

struct Report {
    blocking: usize,
    advisory: usize,
}

impl Report {
    fn line(&mut self, verdict: Verdict, name: &str, detail: &str, fix: &str) {
        let tag = match verdict {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::Warn => "WARN",
        };
        println!("  {tag:<5} {name}");
        if !detail.is_empty() {
            println!("        {detail}");
        }
        if verdict != Verdict::Pass && !fix.is_empty() {
            println!("        fix: {fix}");
        }
        match verdict {
            Verdict::Fail => self.blocking += 1,
            Verdict::Warn => self.advisory += 1,
            Verdict::Pass => {}
        }
    }
}

/// Is this binary (`hrw-gpui.exe`, `hrw.exe`) held open by a running HRW?
///
/// **Tests the actual failure rather than a proxy for it.** Asking whether a process
/// named `hrw` exists would need `tasklist` parsing and would still not answer the
/// question that matters, which is whether cargo can replace the binary. Opening it
/// for write without truncating does answer that: Windows refuses while it is
/// mapped. An absent binary is not a failure — there is nothing to lock.
fn binary_is_locked(exe: &Path) -> bool {
    if !exe.exists() {
        return false;
    }
    std::fs::OpenOptions::new().write(true).open(exe).is_err()
}

/// Ask `powercfg` whether this machine will suspend, and rule on the answer.
///
/// **The full path is deliberate.** Under MSYS a bare `powercfg /q …` had `/q`
/// rewritten into a Windows path and came back `Invalid Parameters`; invoking the
/// executable directly from Rust avoids that shell entirely. A failure to run at
/// all lands on the same `Unreadable` arm as unrecognised output, because both mean
/// the same thing here: this machine's settings are unknown, not confirmed safe.
fn sleep_ruling() -> SleepRuling {
    let out = Command::new("powercfg")
        .args(["/q", "SCHEME_CURRENT", "SUB_SLEEP"])
        .output();
    match out {
        Ok(o) => rule(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => SleepRuling::Unreadable,
    }
}

fn main() {
    let repo = repo_root();
    let mut r = Report {
        blocking: 0,
        advisory: 0,
    };

    println!("\nHRW machine check  --  {}\n", repo.display());

    // ------------------------------------------------------------- blocking --

    // **This checked a file that no longer travels per machine** — `.gitignore` now
    // re-includes `.claude/settings.json` (2026-08-30), so a `git pull` brings the
    // permission allowlist AND the UserPromptSubmit hook with it. What was the most
    // frequent blocking failure here is now a `git checkout` away from impossible.
    //
    // **It is kept, and it checks CONTENT rather than existence.** A present file that
    // has lost its hook is the case that matters now, and it is exactly the silent one:
    // the hook reports HRW's assembled context on every prompt, so without it Claude
    // answers "what is this?" about whatever he last read instead of what Doug just
    // captured — confidently, and with nothing on screen to say the channel is dead.
    let settings = repo.join(".claude").join("settings.json");
    match std::fs::read_to_string(&settings) {
        Err(_) => r.line(
            Verdict::Fail,
            "project settings",
            "missing, so every Bash call prompts and the context hook cannot run",
            "it is checked in now: `git checkout .claude/settings.json`",
        ),
        Ok(text) if !text.contains("target/debug/hrw-context") => r.line(
            Verdict::Fail,
            "project settings",
            "present, but the UserPromptSubmit context hook is gone",
            "restore it: `git checkout .claude/settings.json` (hrw/docs/setup-windows.md \u{00a7}8)",
        ),
        Ok(_) => r.line(
            Verdict::Pass,
            "project settings",
            "allowlist and context hook both present",
            "",
        ),
    }

    // The hook's own binary, which the settings file points at. Checked separately
    // because the two rot independently — and since 2026-11-26 the hook is a BUILT
    // artifact (`src/bin/hrw-context.rs`), not a checked-in script, so a fresh clone
    // has none until `cargo build -p hrw` runs. Without it the settings command prints
    // its own "THE HOOK DID NOT RUN" line, so the failure is loud, but this says so
    // before the first prompt rather than on it.
    let hook_name = if cfg!(windows) {
        "hrw-context.exe"
    } else {
        "hrw-context"
    };
    let hook = repo.join("target").join("debug").join(hook_name);
    if hook.exists() {
        r.line(Verdict::Pass, "context hook binary", "built", "");
    } else {
        r.line(
            Verdict::Fail,
            "context hook binary",
            "target/debug/hrw-context is not built; every prompt loses HRW's context",
            "`cargo build -p hrw` (it builds the app and the hook together)",
        );
    }

    // HRW's window is its own workspace's binary; `hrw.exe` only writes pages now, but
    // the gate still relinks it, and a report being written holds it.
    let binaries = [
        (
            repo.join("hrw")
                .join("gpui")
                .join("target")
                .join("debug")
                .join("hrw-gpui.exe"),
            "hrw-gpui.exe not locked",
            "HRW's window is running and holds its binary; the gate cannot relink it",
            "close HRW's window before a code gate (docs/running-things.md)",
        ),
        (
            repo.join("target").join("debug").join("hrw.exe"),
            "hrw.exe not locked",
            "something holds hrw.exe (HRW writing a report?); the gate cannot relink it",
            "wait for the report to finish, or find the holder",
        ),
    ];
    for (exe, label, problem, fix) in &binaries {
        if binary_is_locked(exe) {
            r.line(Verdict::Fail, label, problem, fix);
        } else {
            r.line(Verdict::Pass, label, "the gate can build the binary", "");
        }
    }

    match sleep_ruling() {
        SleepRuling::Never => r.line(
            Verdict::Pass,
            "stays awake",
            "neither sleep nor hibernate will suspend this machine",
            "",
        ),
        ruling @ SleepRuling::SuspendsOnAc { what, after_secs } => r.line(
            Verdict::Fail,
            "stays awake",
            &format!(
                "{what} after {}s while plugged in; a long run suspends mid-step and every \
                 timing it reports is wall-clock, so it will read as a hang",
                after_secs
            ),
            &fix_for(ruling).unwrap_or_default(),
        ),
        ruling @ SleepRuling::SuspendsOnBatteryOnly { after_secs } => r.line(
            Verdict::Warn,
            "stays awake",
            &format!("safe plugged in; on battery it sleeps after {after_secs}s"),
            &fix_for(ruling).unwrap_or_default(),
        ),
        SleepRuling::Unreadable => r.line(
            Verdict::Warn,
            "stays awake",
            "powercfg did not answer, so this machine's sleep settings are UNKNOWN -- \
             not confirmed safe",
            "run: powercfg /q SCHEME_CURRENT SUB_SLEEP",
        ),
    }

    // ------------------------------------------------------------- advisory --

    let cache = std::env::var("LOCALAPPDATA").map(|p| {
        PathBuf::from(p)
            .join("Rumoca")
            .join("source-roots")
            .join("parsed-files")
    });
    match cache {
        Ok(p) if p.exists() => r.line(
            Verdict::Pass,
            "parsed-artifact cache",
            "MSL parses are cached for this compiler fingerprint",
            "",
        ),
        _ => r.line(
            Verdict::Warn,
            "parsed-artifact cache",
            "absent, so the first compile re-parses the whole MSL",
            "nothing to do -- expect a slow first gate, and do not diagnose it as a hang",
        ),
    }

    let ext = std::env::var("USERPROFILE").map(|p| {
        PathBuf::from(p)
            .join(".vscode")
            .join("extensions")
            .join("dougdew64.hrw-debugger-bridge-0.1.0")
    });
    match ext {
        Ok(p) if p.exists() => r.line(
            Verdict::Pass,
            "VS Code bridge extension",
            "junction present",
            "",
        ),
        _ => r.line(
            Verdict::Warn,
            "VS Code bridge extension",
            "the compilation report, its gathered items and the debug state need it; the window runs without it",
            "hrw/docs/setup-windows.md section 6 -- npm install, npm run build, then the junction",
        ),
    }

    // rust-analyzer runs under stable (see .vscode/settings.json for the full
    // account), so it is STABLE's sysroot that must carry the std source, not the
    // pinned nightly's -- `rust-toolchain.toml` installs rust-src for nightly only.
    // Asking rustc for its sysroot rather than guessing the rustup path means a
    // relocated toolchain still answers correctly. `+stable` fails outright when
    // no stable toolchain is installed, which lands on the same Warn.
    let std_src = Command::new("rustc")
        .args(["+stable", "--print", "sysroot"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())
                .join("lib")
                .join("rustlib")
                .join("src")
                .join("rust")
                .join("library")
                .join("core")
                .join("src")
                .join("lib.rs")
        });
    match std_src {
        Some(p) if p.exists() => r.line(
            Verdict::Pass,
            "rust-src for stable",
            "rust-analyzer can navigate into std",
            "",
        ),
        _ => r.line(
            Verdict::Warn,
            "rust-src for stable",
            "rust-analyzer runs under stable and cannot open std without it",
            "rustup component add rust-src --toolchain stable",
        ),
    }

    let dirty = Command::new("git")
        .args([
            "-C",
            &repo.to_string_lossy(),
            "status",
            "--porcelain",
            "--untracked-files=all",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().count());
    match dirty {
        Some(0) => r.line(Verdict::Pass, "working tree clean", "", ""),
        Some(n) => r.line(
            Verdict::Warn,
            "working tree clean",
            &format!("{n} uncommitted change(s)"),
            "commit or stash before an unattended run",
        ),
        None => r.line(
            Verdict::Warn,
            "working tree clean",
            "git could not answer -- not a checkout, or git is not on PATH",
            "",
        ),
    }

    // **The VS Code CLI, resolved the way HRW resolves it — not the way a shell does.**
    //
    // `hrw://doc/<name>` spawns `hrw::links::VSCODE_CLI` to put a document in front of
    // Doug. On 2026-08-31 that spawn failed with "program not found" on a machine where
    // typing `code` in any shell worked, because Rust's `Command` does not consult
    // `PATHEXT` and the CLI on `PATH` is `code.cmd`. The check that had "verified" it ran
    // `code --version` in git-bash, which answers a question about the *shell*.
    //
    // So this walks `PATH` for the exact file name spawned, which is the only test that
    // predicts what `CreateProcess` will do. **Advisory, not blocking** — a machine with
    // no VS Code can still run every gate; only doc links stop working, and the notice
    // HRW shows points back here.
    let cli = hrw::links::VSCODE_CLI;
    let found = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|dir| dir.join(cli))
            .find(|c| c.is_file())
    });
    match found {
        Some(path) => r.line(
            Verdict::Pass,
            "VS Code CLI on PATH",
            &format!("{cli} -> {}", path.display()),
            "",
        ),
        None => r.line(
            Verdict::Warn,
            "VS Code CLI on PATH",
            &format!("no {cli} on PATH -- hrw://doc/ links will report that they failed"),
            "install VS Code, or re-run its \"install 'code' command in PATH\" action",
        ),
    }

    // -------------------------------------------------------------- verdict --

    println!();
    if r.blocking > 0 {
        println!(
            "{} blocking problem(s). Fix before working, and before any unattended run.",
            r.blocking
        );
        std::process::exit(1);
    }
    if r.advisory > 0 {
        println!("Ready. {} advisory note(s) above.", r.advisory);
    } else {
        println!("Ready.");
    }
}
