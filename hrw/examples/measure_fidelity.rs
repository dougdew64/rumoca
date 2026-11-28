//! **Run the fidelity sweep one model per process, with a live memory watchdog.**
//!
//! The portable form of `scripts/measure-fidelity.ps1`, added 2026-11-28 so the
//! MSL sweep (`docs/updating-rumoca.md` step 10) no longer waits for the Windows
//! machine. **Linux only for now**: the memory sampler reads `/proc`, and on any
//! other OS this exits and points at the script. The verdicts, the profile
//! format and the resume rules are the script's, so either driver resumes the
//! other's profile; the decisions are `hrw::sweep_watchdog`, where they are tested.
//! The runbook is `docs/long-runs.md`, *The fidelity sweep*.
//!
//! ```text
//! cargo build -p hrw --release --example fidelity_msl --example measure_fidelity
//! target/release/examples/measure_fidelity --models-file all-models.txt \
//!     --out fid-full.csv --profile fid-full-memory.csv
//! ```
//!
//! **Why one model per process, and why the watchdog samples DURING the run**:
//! on 2026-07-31 an unbounded run made the machine unusable. Chunking bounded
//! growth across chunks but not within one, and its free-RAM check ran between
//! chunks, the one moment it cannot help. Only process exit releases everything.
//!
//! **One guard the script does not have**: it refuses to start when the
//! `fidelity_msl` binary is older than the source it is built from. A stale
//! release binary swept with code predating a day's accuracy fixes once, and
//! `cargo test` never touches that binary.

use hrw::sweep_watchdog::{self as wd, Guards, Verdict};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// Everything the command line can set.
struct Options {
    models: Vec<String>,
    out: PathBuf,
    profile: PathBuf,
    phase_log: PathBuf,
    guards: Guards,
    sample: Duration,
    slow_narrate_secs: f64,
    retry: Vec<String>,
    only_checks: Option<String>,
    allow_stale: bool,
}

fn main() {
    if !cfg!(target_os = "linux") {
        eprintln!(
            "measure_fidelity samples memory through /proc and runs on Linux only. \
             On Windows use scripts/measure-fidelity.ps1."
        );
        std::process::exit(2);
    }
    if cfg!(debug_assertions) {
        eprintln!(
            "build the RELEASE examples: cargo build -p hrw --release --example fidelity_msl \
             --example measure_fidelity. This driver runs the fidelity_msl beside it, and \
             the sweep is the release binary's."
        );
        std::process::exit(2);
    }
    let options = match parse_options() {
        Ok(o) => o,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let exe = runner_path();
    if let Err(message) = check_runner(&exe, options.allow_stale) {
        eprintln!("{message}");
        std::process::exit(2);
    }
    run(&options, &exe);
}

/// Parse `--flag value` pairs.
fn parse_options() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let number = |flag: &str, default: f64| -> Result<f64, String> {
        value(flag).map_or(Ok(default), |v| {
            v.parse()
                .map_err(|_| format!("{flag}: `{v}` is not a number"))
        })
    };
    let models = if let Some(file) = value("--models-file") {
        let text =
            std::fs::read_to_string(&file).map_err(|e| format!("--models-file {file}: {e}"))?;
        wd::parse_model_list(&text)
    } else {
        wd::parse_model_list(&value("--models").unwrap_or_default())
    };
    if models.is_empty() {
        return Err(
            "give --models 'a,b,c' or --models-file <path>, and --out, --profile".to_owned(),
        );
    }
    let out = PathBuf::from(value("--out").ok_or("--out <fidelity report csv> is required")?);
    let profile =
        PathBuf::from(value("--profile").ok_or("--profile <memory profile csv> is required")?);
    let phase_log = value("--phase-log")
        .map(PathBuf::from)
        .unwrap_or_else(|| profile.with_extension("phases.txt"));
    let defaults = Guards::default();
    let guards = Guards {
        min_free_gb: number("--min-free-gb", defaults.min_free_gb)?,
        max_proc_gb: number("--max-proc-gb", defaults.max_proc_gb)?,
        timeout_secs: number("--timeout-sec", defaults.timeout_secs)?,
    };
    // 500 ms, not 2 s: one model grew 1.4 GB inside a 2 s interval (2026-08-01).
    let sample = Duration::from_millis(number("--sample-ms", 500.0)? as u64);
    let retry = value("--retry-verdicts")
        .map(|v| wd::parse_model_list(&v))
        .unwrap_or_else(|| vec![Verdict::AbortedFreeRam.as_str()]);
    Ok(Options {
        models,
        out,
        profile,
        phase_log,
        guards,
        sample,
        slow_narrate_secs: number("--slow-narrate-sec", 60.0)?,
        retry,
        only_checks: value("--only-checks"),
        allow_stale: args.iter().any(|a| a == "--allow-stale"),
    })
}

/// The `fidelity_msl` binary beside this one, in `target/release/examples/`.
fn runner_path() -> PathBuf {
    let here = std::env::current_exe().expect("current_exe");
    here.with_file_name(format!("fidelity_msl{}", std::env::consts::EXE_SUFFIX))
}

/// Refuse a missing runner, or one older than any source it is built from.
fn check_runner(exe: &Path, allow_stale: bool) -> Result<(), String> {
    let built = std::fs::metadata(exe)
        .and_then(|m| m.modified())
        .map_err(|_| {
            format!(
                "no runner at {}: cargo build -p hrw --release --example fidelity_msl",
                exe.display()
            )
        })?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = root.parent().expect("workspace root").to_path_buf();
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for dir in [
        root.join("src"),
        root.join("examples"),
        workspace.join("crates"),
    ] {
        newest_rs(&dir, &mut newest);
    }
    match newest {
        Some((time, path)) if time > built && !allow_stale => Err(format!(
            "the runner is older than {}: rebuild with cargo build -p hrw --release \
             --example fidelity_msl (or pass --allow-stale to sweep the old code on purpose)",
            path.display()
        )),
        _ => Ok(()),
    }
}

/// The newest `.rs` file under `dir`, skipping build output.
fn newest_rs(dir: &Path, newest: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !matches!(name, "target" | "node_modules" | ".git") {
                newest_rs(&path, newest);
            }
        } else if path.extension().is_some_and(|x| x == "rs")
            && let Ok(time) = entry.metadata().and_then(|m| m.modified())
            && newest.as_ref().is_none_or(|(t, _)| time > *t)
        {
            *newest = Some((time, path));
        }
    }
}

/// Available RAM now, in GB. Reading `/proc/meminfo` cannot fail on Linux, so
/// a failure reads as zero and stops the sweep rather than running blind.
fn free_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| wd::mem_available_gb(&t))
        .unwrap_or(0.0)
}

/// A process's resident memory, in GB; `None` once it has gone.
fn proc_gb(pid: u32) -> Option<f64> {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|t| wd::process_rss_gb(&t))
}

/// Resident GB of any running rust-analyzer, which can hold several GB.
fn rust_analyzer_gb() -> f64 {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return 0.0;
    };
    entries
        .flatten()
        .filter(|e| {
            std::fs::read_to_string(e.path().join("comm"))
                .is_ok_and(|c| c.trim() == "rust-analyzer")
        })
        .filter_map(|e| e.file_name().to_str().and_then(|p| p.parse().ok()))
        .filter_map(proc_gb)
        .sum()
}

/// The sweep.
fn run(options: &Options, exe: &Path) {
    let free_now = free_gb();
    println!("free RAM {free_now:.2} GB");
    let ra_gb = rust_analyzer_gb();
    if ra_gb > 1.0 && free_now < 8.0 {
        // Killing it is useless: VS Code restarts it and re-indexes. Stopping it
        // through the command palette is the durable stop.
        println!(
            "\n  rust-analyzer holds {ra_gb:.1} GB and free RAM is {free_now:.2} GB.\n  \
             For a clean sweep of the heaviest models, stop it first through the command \
             palette: 'rust-analyzer: Stop server'. Do not kill the process.\n"
        );
    }
    println!(
        "corpus: {} model(s); one process each",
        options.models.len()
    );
    println!(
        "guards: free RAM >= {}GB, process <= {}GB, timeout {}s, sampled every {}ms",
        options.guards.min_free_gb,
        options.guards.max_proc_gb,
        options.guards.timeout_secs,
        options.sample.as_millis()
    );

    let profile_text = std::fs::read_to_string(&options.profile).unwrap_or_default();
    let state = wd::read_profile(&profile_text, &options.retry);
    if !state.retryable.is_empty() {
        // Says what it MEASURES: rows cleared, not models to run.
        println!(
            "cleared {} stale row(s) with verdict(s): {}",
            state.retryable.len(),
            options.retry.join(", ")
        );
    }
    // Rewrite the profile without the retried rows, so a retry writes a fresh
    // verdict rather than a duplicate. This also creates it with its header.
    std::fs::write(&options.profile, state.kept_lines.join("\n") + "\n")
        .unwrap_or_else(|e| panic!("cannot write {}: {e}", options.profile.display()));

    // Announce what is actually left, by absence as well as by verdict.
    let todo = wd::pending(&options.models, &state);
    if todo.is_empty() {
        println!(
            "nothing to do: all {} model(s) already have a settled verdict",
            options.models.len()
        );
        return;
    }
    println!(
        "{} model(s) to process, {} already done:",
        todo.len(),
        state.settled.len()
    );
    for model in todo.iter().take(20) {
        println!("    {model}");
    }
    if todo.len() > 20 {
        println!("    ... and {} more", todo.len() - 20);
    }

    let total = options.models.len();
    for (index, model) in options.models.iter().enumerate() {
        if state.settled.contains(model) {
            continue;
        }
        let free = free_gb();
        if free < options.guards.min_free_gb {
            println!("STOPPING before '{model}': only {free:.2}GB free");
            break;
        }
        // The name first, so a stalled model shows which one it is.
        print!("{:5}/{total}  {model:<72} ", index + 1);
        let _ = std::io::stdout().flush();
        let (peak_mb, secs, verdict) = run_one(options, exe, model, index + 1, total);
        let row = format!("{model},{peak_mb},{secs:.1},{}", verdict.as_str());
        append_line(&options.profile, &row);
        println!("{peak_mb:6} MB {secs:7.1}s  {}", verdict.as_str());
    }

    let profile = std::fs::read_to_string(&options.profile).unwrap_or_default();
    let mut counts: Vec<(String, usize)> = wd::verdict_counts(&profile).into_iter().collect();
    counts.sort();
    println!("\nverdicts in the profile:");
    for (verdict, count) in counts {
        println!("  {verdict:<24} {count}");
    }
    println!("memory profile: {}", options.profile.display());
    println!("fidelity report: {}", options.out.display());
}

/// Run one model under the guards. Returns peak resident MB, seconds, verdict.
fn run_one(
    options: &Options,
    exe: &Path,
    model: &str,
    index: usize,
    total: usize,
) -> (u64, f64, Verdict) {
    let temp = std::env::temp_dir();
    let err_file = temp.join("fid-one.err");
    let phase_file = temp.join("fid-phase.txt");
    // A stale marker from the previous model must not read as this one's phase.
    let _ = std::fs::remove_file(&phase_file);

    let mut command = Command::new(exe);
    // Passed as one argument, so names with spaces (ModelicaReference's quoted
    // identifiers) reach the runner whole. The script had to quote them by hand.
    command
        .args(["--models", model, "--out"])
        .arg(&options.out)
        .args(["--resume", "--max-models", "1", "--rebuild-every", "1"]);
    if let Some(checks) = &options.only_checks {
        command.args(["--only-checks", checks]);
    }
    let stdout = std::fs::File::create(temp.join("fid-one.out")).expect("stdout file");
    let stderr = std::fs::File::create(&err_file).expect("stderr file");
    let started = Instant::now();
    let mut child = match command
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            println!();
            println!("       cannot start {}: {e}", exe.display());
            return (0, 0.0, Verdict::CrashedExit(-1));
        }
    };

    let mut peak_gb: f64 = 0.0;
    let mut last_narrate = f64::NEG_INFINITY;
    let mut killed: Option<Verdict> = None;
    let status = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break Some(status);
        }
        std::thread::sleep(options.sample);
        if let Ok(Some(status)) = child.try_wait() {
            break Some(status);
        }
        let now_gb = proc_gb(child.id()).unwrap_or(0.0);
        peak_gb = peak_gb.max(now_gb);
        let free = free_gb();
        let elapsed = started.elapsed().as_secs_f64();

        // Narrate a slow model's phase, from the file the runner writes
        // directly (its stderr is captured during a compile).
        if elapsed >= options.slow_narrate_secs && elapsed - last_narrate >= 30.0 {
            last_narrate = elapsed;
            if let Ok(marker) = std::fs::read_to_string(&phase_file) {
                let (phase, inside) = wd::phase_and_time_in(&marker, elapsed);
                let inside = inside.map_or(String::new(), |s| format!("  ({s:.0}s in this phase)"));
                println!();
                println!("       {elapsed:5.0}s  in: {phase}{inside}");
                print!("{index:5}/{total}  {model:<72} ");
                let _ = std::io::stdout().flush();
            }
        }

        if let Some(verdict) = wd::abort_verdict(&options.guards, free, now_gb, elapsed) {
            println!();
            println!(
                "       KILL {}: peak {:.0} MB, free {free:.2} GB",
                verdict.as_str(),
                peak_gb * 1024.0
            );
            let _ = child.kill();
            let _ = child.wait();
            killed = Some(verdict);
            break None;
        }
    };

    // Keep the phase breakdown; the stderr file is replaced on every model.
    if let Ok(err) = std::fs::read_to_string(&err_file) {
        for line in err.lines().filter(|l| l.contains("[phases]")) {
            append_line(&options.phase_log, &format!("{model}  {}", line.trim()));
        }
    }

    let verdict = killed.unwrap_or_else(|| {
        let status = status.expect("an unkilled run has an exit status");
        let signal = {
            use std::os::unix::process::ExitStatusExt as _;
            status.signal()
        };
        let report = std::fs::read_to_string(&options.out).ok();
        wd::exit_verdict(
            status.code(),
            signal,
            wd::report_has_row(report.as_deref(), model),
        )
    });
    let peak_mb = (peak_gb * 1024.0).round() as u64;
    (peak_mb, started.elapsed().as_secs_f64(), verdict)
}

/// Append one line and flush, so an interrupted sweep loses at most one row.
fn append_line(path: &Path, line: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap_or_else(|e| panic!("cannot append to {}: {e}", path.display()));
    let _ = writeln!(file, "{line}");
}
