//! The decisions of the fidelity sweep's watchdog, kept apart from its process
//! loop so they can be tested.
//!
//! `examples/measure_fidelity.rs` runs `fidelity_msl` **one model per process**
//! and samples memory while each runs. It is the portable form of
//! `scripts/measure-fidelity.ps1` (added 2026-11-28, so the sweep no longer needs
//! the Windows machine); `docs/long-runs.md` is the runbook for both. Everything
//! here is a pure function of text or numbers, and the example only gathers the
//! inputs and acts on the answers.
//!
//! **Every verdict is a measurement**, and each one below was learned from a
//! sweep that reported `ok` for a model it never measured. The script's comments
//! carry that history; [`Verdict`] carries the rule.

use std::collections::{HashMap, HashSet};

/// The guards one model runs under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guards {
    /// Kill the model when the machine's available RAM falls below this.
    /// **Free RAM, not process size, is what keeps the machine usable**: a
    /// 10 GB process is fine with 20 GB free, a 6 GB one is fatal with 1 GB free.
    pub min_free_gb: f64,
    /// A secondary sanity net on the process itself. Calibrated 2026-07-31: the
    /// heaviest models that finish need about 5.4 GB, and three that do not
    /// peaked between 5.2 and 7.7 GB.
    pub max_proc_gb: f64,
    /// Wall-clock limit for one model.
    pub timeout_secs: f64,
}

impl Default for Guards {
    fn default() -> Self {
        Guards {
            min_free_gb: 3.0,
            max_proc_gb: 10.0,
            timeout_secs: 900.0,
        }
    }
}

/// How one model's run ended, as written in the profile's `verdict` column.
///
/// The spellings are the profile format shared with `measure-fidelity.ps1`, so
/// either driver resumes the other's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The process exited 0 **and** its row is in the report.
    Ok,
    /// The machine ran short of RAM. Says the environment was tight, not that
    /// the model is too big, so it is retried by default.
    AbortedFreeRam,
    /// The process passed the ceiling. A property of the model; not retried.
    AbortedProcCeiling,
    /// The model passed the time limit. Partly environmental (one model took
    /// 529 s alone and 902 s under contention), so retried only when asked.
    AbortedTimeout,
    /// The runner exited non-zero. Deterministic, a finding rather than a retry.
    CrashedExit(i32),
    /// The runner was killed by a signal it did not get from this watchdog
    /// (Unix only), such as the kernel's out-of-memory killer.
    CrashedSignal(i32),
    /// The runner exited 0 and wrote no row: it was not measured, whatever the
    /// reason. Three causes have produced this (a panic, a non-`Compiled` event,
    /// an unmatched name), so the check asks the one question that generalises.
    NoRow,
}

impl Verdict {
    /// The profile spelling.
    pub fn as_str(&self) -> String {
        match self {
            Verdict::Ok => "ok".to_owned(),
            Verdict::AbortedFreeRam => "aborted:free-ram".to_owned(),
            Verdict::AbortedProcCeiling => "aborted:proc-ceiling".to_owned(),
            Verdict::AbortedTimeout => "aborted:timeout".to_owned(),
            Verdict::CrashedExit(code) => format!("crashed:exit-{code}"),
            Verdict::CrashedSignal(signal) => format!("crashed:signal-{signal}"),
            Verdict::NoRow => "no-row".to_owned(),
        }
    }
}

/// Should a running model be killed, given one sample? `None` means keep going.
///
/// The order is the script's: free RAM first, because it protects the machine.
pub fn abort_verdict(
    guards: &Guards,
    free_gb: f64,
    proc_gb: f64,
    elapsed_secs: f64,
) -> Option<Verdict> {
    if free_gb < guards.min_free_gb {
        Some(Verdict::AbortedFreeRam)
    } else if proc_gb > guards.max_proc_gb {
        Some(Verdict::AbortedProcCeiling)
    } else if elapsed_secs > guards.timeout_secs {
        Some(Verdict::AbortedTimeout)
    } else {
        None
    }
}

/// The verdict of a process that exited by itself.
///
/// `exit_code` is `None` when there is no code, which on Unix means a signal
/// (`signal`). **Exiting cleanly is not enough**: the row must be in the report.
pub fn exit_verdict(exit_code: Option<i32>, signal: Option<i32>, row_present: bool) -> Verdict {
    match (exit_code, signal) {
        (Some(0), _) if row_present => Verdict::Ok,
        (Some(0), _) => Verdict::NoRow,
        (Some(code), _) => Verdict::CrashedExit(code),
        (None, Some(signal)) => Verdict::CrashedSignal(signal),
        // Neither a code nor a signal: nothing says it finished, so it was not measured.
        (None, None) => Verdict::NoRow,
    }
}

/// What a profile already holds, split the way a resume needs it.
#[derive(Debug, Default, PartialEq)]
pub struct ProfileState {
    /// Models with a settled verdict: skipped.
    pub settled: HashSet<String>,
    /// Models whose verdict is one of the retry verdicts: their rows are
    /// dropped so the retry writes a fresh one rather than a duplicate.
    pub retryable: Vec<String>,
    /// The profile's lines with the retryable rows removed, header first.
    pub kept_lines: Vec<String>,
}

/// The profile's header line.
pub const PROFILE_HEADER: &str = "name,peak_ws_mb,secs,verdict";

/// Read a profile (`name,peak_ws_mb,secs,verdict`).
///
/// **Only a settled verdict counts as done.** A model whose verdict is in
/// `retry` is pending again. A model absent from the profile is pending too,
/// which is why the driver announces the count of models to process rather than
/// the count of rows it cleared: after one retry pass the cleared rows are gone,
/// and a correct run looked exactly like one with nothing to do.
pub fn read_profile(text: &str, retry: &[String]) -> ProfileState {
    let mut state = ProfileState::default();
    state.kept_lines.push(PROFILE_HEADER.to_owned());
    // The script writes UTF-8 with a byte-order mark; tolerate it on the header.
    for line in text.lines().skip(1) {
        let parts: Vec<&str> = line.split(',').collect();
        let name = parts.first().copied().unwrap_or_default().trim();
        if name.is_empty() {
            continue;
        }
        if parts.len() >= 4 && retry.iter().any(|r| r == parts[3].trim()) {
            state.retryable.push(name.to_owned());
        } else {
            state.settled.insert(name.to_owned());
            state.kept_lines.push(line.to_owned());
        }
    }
    state
}

/// Is `model`'s row in the fidelity report?
///
/// Matched by name rather than by the report growing, because `--resume`
/// rightly writes nothing for a model already recorded. The name may be quoted.
/// **A missing report is the strongest evidence of a missing row**, so the
/// caller passes `None` for it and gets `false`; the script's first version
/// stayed silent in exactly that case.
pub fn report_has_row(report: Option<&str>, model: &str) -> bool {
    let Some(report) = report else {
        return false;
    };
    let plain = format!("{model},");
    let quoted = format!("\"{model}\",");
    report
        .lines()
        .any(|line| line.starts_with(&plain) || line.starts_with(&quoted))
}

/// `report` without `model`'s rows, or `None` when it has none.
///
/// **What a retry needs before it runs a model again.** A stopped model keeps
/// a row saying why (`SurveyRow::unmeasured`), and both runners' `--resume`
/// skip any model that has a row. Without this, a retried model would be
/// skipped, exit 0 with its old row present, and score `ok`: the false `ok`
/// this driver exists to prevent, arriving through the retry path.
pub fn without_rows(report: &str, model: &str) -> Option<String> {
    let plain = format!("{model},");
    let quoted = format!("\"{model}\",");
    let mut removed = false;
    let mut kept = String::with_capacity(report.len());
    for line in report.lines() {
        if line.starts_with(&plain) || line.starts_with(&quoted) {
            removed = true;
        } else {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    removed.then_some(kept)
}

/// Split a model list given one per line or comma-separated, dropping blanks.
pub fn parse_model_list(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(|s| s.trim().trim_start_matches('\u{feff}').trim())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The machine's available memory in GB, from `/proc/meminfo`'s `MemAvailable`.
///
/// `MemAvailable`, not `MemFree`: Linux keeps free memory in the page cache,
/// so `MemFree` reads low on a healthy machine. `MemAvailable` is the kernel's
/// own estimate of what can be allocated without swapping, which is the
/// "machine stays usable" question the guard asks.
pub fn mem_available_gb(meminfo: &str) -> Option<f64> {
    kib_field(meminfo, "MemAvailable:").map(kib_to_gb)
}

/// A process's resident memory in GB, from `/proc/<pid>/status`'s `VmRSS`.
pub fn process_rss_gb(status: &str) -> Option<f64> {
    kib_field(status, "VmRSS:").map(kib_to_gb)
}

/// A `Name:   1234 kB` field of a `/proc` file, in KiB.
fn kib_field(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

/// KiB to GB in the script's unit (GiB, printed as "GB").
fn kib_to_gb(kib: u64) -> f64 {
    kib as f64 / (1024.0 * 1024.0)
}

/// The phase a slow model is in, and how long it has been there.
///
/// The runner writes `<phase> (running, <N>s in)` when a phase **begins**, with
/// N counted from compile start. So the time in the phase is the elapsed time
/// minus N — rendering N itself read as a frozen clock. Returns the phase name
/// without the suffix, and the time in it when the marker carries one.
pub fn phase_and_time_in(marker: &str, elapsed_secs: f64) -> (String, Option<f64>) {
    let marker = marker.trim();
    let Some(open) = marker.find("(running,") else {
        return (marker.to_owned(), None);
    };
    let name = marker[..open].trim().to_owned();
    let started = marker[open + "(running,".len()..]
        .trim()
        .split('s')
        .next()
        .and_then(|n| n.trim().parse::<f64>().ok());
    (name, started.map(|s| (elapsed_secs - s).max(0.0)))
}

/// Count the models a resume will process: those with no settled verdict.
pub fn pending<'a>(models: &'a [String], state: &ProfileState) -> Vec<&'a String> {
    models
        .iter()
        .filter(|m| !state.settled.contains(*m))
        .collect()
}

/// Tally the verdicts in a profile, for the closing summary.
pub fn verdict_counts(profile: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for line in profile.lines().skip(1) {
        if let Some(verdict) = line.split(',').nth(3) {
            *counts.entry(verdict.trim().to_owned()).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retry() -> Vec<String> {
        vec!["aborted:free-ram".to_owned()]
    }

    /// Each guard fires on its own, and the free-RAM guard wins a tie, because
    /// it is the one protecting the machine.
    #[test]
    fn each_guard_aborts_on_its_own() {
        let g = Guards::default();
        assert_eq!(abort_verdict(&g, 20.0, 1.0, 1.0), None);
        assert_eq!(
            abort_verdict(&g, 2.9, 1.0, 1.0),
            Some(Verdict::AbortedFreeRam)
        );
        assert_eq!(
            abort_verdict(&g, 20.0, 10.1, 1.0),
            Some(Verdict::AbortedProcCeiling)
        );
        assert_eq!(
            abort_verdict(&g, 20.0, 1.0, 901.0),
            Some(Verdict::AbortedTimeout)
        );
        assert_eq!(
            abort_verdict(&g, 2.0, 11.0, 901.0),
            Some(Verdict::AbortedFreeRam)
        );
    }

    /// **The must-fire case for the whole driver: a clean exit with no row is
    /// not `ok`.** Two `ModelicaReference` names were lost that way on
    /// 2026-11-06, scored `ok` by the script, and invisible in the report.
    #[test]
    fn a_clean_exit_without_a_row_is_not_ok() {
        assert_eq!(exit_verdict(Some(0), None, true), Verdict::Ok);
        assert_eq!(exit_verdict(Some(0), None, false), Verdict::NoRow);
        assert_eq!(
            exit_verdict(Some(101), None, true),
            Verdict::CrashedExit(101)
        );
        assert_eq!(
            exit_verdict(None, Some(9), false),
            Verdict::CrashedSignal(9)
        );
        assert_eq!(exit_verdict(None, None, true), Verdict::NoRow);
    }

    /// A missing report is evidence of a missing row, not a reason to pass.
    #[test]
    fn a_missing_report_has_no_row() {
        assert!(!report_has_row(None, "A.B"));
        let report = "name,F2\nA.B,0\n\"Classes.'pure function'\",0\n";
        assert!(report_has_row(Some(report), "A.B"));
        assert!(report_has_row(Some(report), "Classes.'pure function'"));
        // A prefix of another name is not that name's row.
        assert!(!report_has_row(Some(report), "A"));
    }

    /// Settled verdicts are skipped, retry verdicts are dropped and re-run,
    /// and the spellings match `measure-fidelity.ps1`'s so either resumes the other.
    #[test]
    fn a_resume_reruns_only_retry_verdicts() {
        let profile = "\u{feff}name,peak_ws_mb,secs,verdict\n\
                       A,100,1.0,ok\n\
                       B,5000,30.0,aborted:free-ram\n\
                       C,11000,40.0,aborted:proc-ceiling\n\
                       D,0,900.0,aborted:timeout\n\
                       E,100,1.0,crashed:exit-101\n";
        let state = read_profile(profile, &retry());
        assert_eq!(state.retryable, vec!["B".to_owned()]);
        for settled in ["A", "C", "D", "E"] {
            assert!(
                state.settled.contains(settled),
                "{settled} should be settled"
            );
        }
        assert!(!state.kept_lines.iter().any(|l| l.starts_with("B,")));
        assert_eq!(state.kept_lines[0], PROFILE_HEADER);

        let models: Vec<String> = ["A", "B", "F"].iter().map(|s| (*s).to_owned()).collect();
        // B by its cleared verdict, F by absence: both are pending.
        assert_eq!(pending(&models, &state), vec!["B", "F"]);

        let spellings: Vec<String> = [
            Verdict::Ok,
            Verdict::AbortedFreeRam,
            Verdict::AbortedProcCeiling,
            Verdict::AbortedTimeout,
            Verdict::CrashedExit(101),
            Verdict::NoRow,
        ]
        .iter()
        .map(Verdict::as_str)
        .collect();
        assert_eq!(
            spellings,
            [
                "ok",
                "aborted:free-ram",
                "aborted:proc-ceiling",
                "aborted:timeout",
                "crashed:exit-101",
                "no-row"
            ]
        );
    }

    /// The `/proc` readers take the fields the guards need, in GB.
    #[test]
    fn proc_fields_read_in_gb() {
        // `/proc/meminfo` pads its columns with runs of spaces, built here so the
        // lost-continuation checker does not read them as a broken literal.
        let pad = " ".repeat(6);
        let meminfo = format!(
            "MemTotal:{pad}32000000 kB\nMemFree:{pad}500000 kB\nMemAvailable:{pad}8388608 kB\n"
        );
        let meminfo = meminfo.as_str();
        assert_eq!(mem_available_gb(meminfo), Some(8.0));
        let status = "Name:\tfidelity_msl\nVmPeak:\t 9999999 kB\nVmRSS:\t 1048576 kB\n";
        assert_eq!(process_rss_gb(status), Some(1.0));
        assert_eq!(process_rss_gb("Name:\tzombie\n"), None);
    }

    /// The marker's number is when the phase began, so the time in the phase
    /// is elapsed minus it.
    #[test]
    fn the_phase_marker_gives_time_in_phase() {
        let (name, inside) = phase_and_time_in("structural (running, 14.2s in)\n", 100.0);
        assert_eq!(name, "structural");
        assert!((inside.unwrap() - 85.8).abs() < 1e-9);
        assert_eq!(phase_and_time_in("parse", 5.0), ("parse".to_owned(), None));
    }

    /// A retry removes exactly the model's own rows, so `--resume` runs it again.
    #[test]
    fn a_retry_drops_only_the_models_own_rows() {
        let report = "name,x\nA.B,1\nA.BC,2\n\"A.B\",3\n";
        assert_eq!(
            without_rows(report, "A.B").as_deref(),
            Some("name,x\nA.BC,2\n")
        );
        assert_eq!(without_rows(report, "Z"), None);
    }

    /// One per line or comma-separated, the forms `--models-file` accepts.
    #[test]
    fn a_model_list_accepts_lines_or_commas() {
        assert_eq!(parse_model_list("\u{feff}A\nB, C\n\n"), vec!["A", "B", "C"]);
    }
}
