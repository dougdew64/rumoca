//! **Promoting a finished run into the repository** — the logic half of what
//! was `scripts/promote-run.ps1`.
//!
//! Split from the script on 2026-08-01 (`docs/verification-plan.md` item 3) so
//! the parts that can be wrong can be tested. The driver is
//! `tools/promote_run.rs`; everything here is pure and takes its inputs as
//! values.
//!
//! # Why this one moved to Rust and the watchdog did not
//!
//! `scripts/measure-fidelity.ps1` earns its counter-argument: it needs process
//! memory sampling (a crate), and being editable while a sweep holds the binary
//! mattered on 2026-08-01. **Neither applies here.** This runs for seconds after
//! the sweep, samples nothing, and does the one thing in the whole pipeline that
//! **writes a published claim**: the sidecar's `not_checked` sentence, which
//! travels to a maintainer with the table and is read as fact.
//!
//! The project's rule is *speed on actions, care on records* — and this is the
//! record.

use std::collections::BTreeMap;

/// One row of the memory profile: what a model cost and how it ended.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileRow {
    pub name: String,
    pub peak_ws_mb: u64,
    pub verdict: String,
}

/// Parse the profile CSV written by the watchdog: `name,peak_ws_mb,secs,verdict`.
///
/// Unparseable rows are **skipped, not guessed at** — a partial line at the tail
/// of a killed run is normal, and inventing a verdict for it would put a fiction
/// into the sidecar.
pub fn parse_profile(text: &str) -> Vec<ProfileRow> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() < 4 || f[0].is_empty() {
                return None;
            }
            Some(ProfileRow {
                name: f[0].to_owned(),
                peak_ws_mb: f[1].trim().parse().ok()?,
                verdict: f[3].trim().to_owned(),
            })
        })
        .collect()
}

/// Why a promotion was refused, or that it may proceed.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Proceed,
    /// Far too few rows to be a corpus run — most likely a test model or partial run.
    TooFew {
        rows: usize,
    },
    /// Smaller than what is already committed.
    Shrinks {
        existing: usize,
        incoming: usize,
    },
}

/// **The two guards, and the reason each exists.**
///
/// `TooFew` catches promoting a test-model-sized or half-finished run over the
/// corpus artifact. `Shrinks` catches the likelier accident: promoting a partial
/// **re-run** over a complete sweep — the retry pass on 2026-08-01 wrote to the
/// same path and would have replaced 2,610 rows with 16 had it been promoted
/// mid-flight.
///
/// Both are overridable with `--force`, because both are heuristics about intent
/// and the operator can know better.
pub fn guard(incoming: usize, existing: Option<usize>, force: bool) -> Verdict {
    if force {
        return Verdict::Proceed;
    }
    if incoming < 100 {
        return Verdict::TooFew { rows: incoming };
    }
    match existing {
        Some(e) if incoming < e => Verdict::Shrinks {
            existing: e,
            incoming,
        },
        _ => Verdict::Proceed,
    }
}

/// The `not_checked` sentence — **the published claim this whole module exists
/// to get right.**
///
/// A table handed to a maintainer travels without its conversation, so whatever
/// it does *not* cover has to be readable from the artifact itself. Two failure
/// modes are distinguished because they mean different things:
///
/// - **memory** — the model's process wanted more than the run allowed it.
/// - **time** — the model exceeded the run's budget.
///
/// **An unchecked model is neither a pass nor a correctness finding**, and the
/// sentence says so. **It does not say whose memory it was.** Until 2026-11-29
/// it called every stop "a limit of the machine, not a finding about HRW or
/// Rumoca", and the 0.11.0 sweep made that false: the process is HRW's whole
/// pipeline, and HRW's own step capture (the Structural tab's `Source` steps)
/// took `PlanarLoops_analytic` from 2.2 GB to 9.9 GB. The sweep cannot tell
/// those causes apart, so the sentence names the pipeline and claims no cause.
///
/// Returns an empty string when nothing was skipped — silence is correct there,
/// and a "0 models were not checked" sentence would be noise.
pub fn not_checked_sentence(profile: &[ProfileRow]) -> String {
    let ceiling: Vec<&ProfileRow> = profile
        .iter()
        .filter(|r| r.verdict == "aborted:proc-ceiling")
        .collect();
    let timeout: Vec<&ProfileRow> = profile
        .iter()
        .filter(|r| r.verdict == "aborted:timeout")
        .collect();

    // **`free-ram` was omitted until 2026-08-03, and that made the sidecar lie.**
    //
    // It never showed because every earlier sweep's retries cleared its free-RAM
    // aborts, so the count happened to be zero. The 2026-08-02 run had three that
    // survived a retry, and the sentence reported 9 models unchecked out of 12 —
    // in the one file whose entire job is to say what was *not* checked.
    //
    // Distinct from `proc-ceiling` and worth saying separately: a ceiling abort
    // means the model wanted more than the run allows, which is a property of the
    // model. A free-RAM abort means the machine had no room *at that moment*,
    // which is a property of the machine — and is why re-running recovers some.
    let free_ram: Vec<&ProfileRow> = profile
        .iter()
        .filter(|r| r.verdict == "aborted:free-ram")
        .collect();

    let mut parts: Vec<String> = Vec::new();
    if !free_ram.is_empty() {
        let worst = free_ram.iter().map(|r| r.peak_ws_mb).max().unwrap_or(0);
        parts.push(format!(
            "{} model(s) were stopped because free memory ran out while they ran \
             (reaching {:.1} GB) and were NOT checked",
            free_ram.len(),
            worst as f64 / 1024.0,
        ));
    }
    if !ceiling.is_empty() {
        let worst = ceiling.iter().map(|r| r.peak_ws_mb).max().unwrap_or(0);
        parts.push(format!(
            "{} model(s) exceeded the run's per-process memory ceiling \
             (observed above {:.1} GB and still growing when stopped) and were NOT checked",
            ceiling.len(),
            worst as f64 / 1024.0,
        ));
    }
    if !timeout.is_empty() {
        parts.push(format!(
            "{} model(s) exceeded the time limit and were NOT checked",
            timeout.len(),
        ));
    }
    // **Every other verdict that is not `ok`, whatever it is called.**
    //
    // Until 2026-12-23 only the three `aborted:*` kinds above were counted, so the 0.11.1
    // sweep's 17 `crashed:signal-9` models (the run's memory cap killed them before the
    // watchdog's own ceiling fired) produced an EMPTY sentence: the sidecar said, by its
    // silence, that every model was checked. Grouped by verdict so the reader sees which
    // kind of stop it was; the known three keep their plainer wording above.
    let known = [
        "ok",
        "aborted:proc-ceiling",
        "aborted:timeout",
        "aborted:free-ram",
    ];
    let mut others: BTreeMap<&str, Vec<&ProfileRow>> = BTreeMap::new();
    for r in profile {
        if !known.contains(&r.verdict.as_str()) {
            others.entry(r.verdict.as_str()).or_default().push(r);
        }
    }
    for (verdict, rows) in others {
        let worst = rows.iter().map(|r| r.peak_ws_mb).max().unwrap_or(0);
        parts.push(format!(
            "{} model(s) ended as `{verdict}` (reaching {:.1} GB) and were NOT checked",
            rows.len(),
            worst as f64 / 1024.0,
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "{}. An unchecked model is neither a pass nor a correctness finding. The memory \
         is the whole pipeline the sweep runs, HRW's own trace capture included.",
        parts.join("; "),
    )
}

/// Count each verdict, for the sidecar's `run_verdicts`.
pub fn verdict_tally(profile: &[ProfileRow]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for r in profile {
        *out.entry(r.verdict.clone()).or_insert(0) += 1;
    }
    out
}

/// **What the run examined, summed over its rows** — the sidecar's denominator.
///
/// Built from each row's `subjects` and `engaged` columns (`fidelity::Engagement`,
/// 2026-11-07). The sidecar's note had said for months that *"a green row means the check
/// found nothing, which is not the same as the check having had something to look at"*,
/// and nothing in the artifact let a reader tell the two apart. This is what does.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EngagementTally {
    /// Rows that carry an `engaged` entry: models some check examined.
    pub rows_examined: usize,
    /// Rows with no `engaged` entry — no DAE, a panic, a model that did not compile.
    /// **Their `ok` means nothing was found because nothing was looked at.**
    pub rows_not_examined: usize,
    /// Check → summed count of what it could act on (units per `fidelity::Engagement`).
    pub by_check: BTreeMap<String, usize>,
    /// Subject label → check → how many rows' subject of that label the check engaged.
    /// `by_subject["IndexReduction"]["F2"]` is the number of systems the Index reduction
    /// stage admitted that F2 compared against an oracle, read off the rows rather than
    /// inferred from a difference. **Admitted, not high-index**: an index-1 system passes
    /// through that stage unchanged and is counted here too.
    pub by_subject: BTreeMap<String, BTreeMap<String, usize>>,
    /// Subject label → how many rows carried that subject at all.
    pub subjects: BTreeMap<String, usize>,
    /// Subject label → the compacted equation families F4 met there, summed over the
    /// rows' `families` columns (2026-12-17). **`None` for a report from before that
    /// column**, for the same reason the whole tally is `None` without `engaged`: zeros
    /// would claim F4 met no family, which that report never measured.
    pub families: Option<BTreeMap<String, FamilyTally>>,
}

/// Compacted equation families on one subject label, summed over a run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FamilyTally {
    /// Subjects of this label F4 checked (a row's `Label=0/0` counts here).
    pub subjects: usize,
    /// `StructuredScalar` blocks among them.
    pub blocks: usize,
    /// The rows those blocks cover.
    pub rows: usize,
}

/// Sum the denominator columns, or `None` for a report that has none.
///
/// **`None` is a distinct answer, not an empty tally**: a report written before the
/// columns existed has no denominator, and zeros in the sidecar would claim the run
/// examined nothing — the opposite of the truth, in the file a maintainer trusts.
pub fn engagement_tally(report: &crate::report::Report) -> Option<EngagementTally> {
    if !report.columns.iter().any(|c| c.trim() == "engaged") {
        return None;
    }
    let mut t = EngagementTally::default();
    let has_families = report.columns.iter().any(|c| c.trim() == "families");
    if has_families {
        t.families = Some(BTreeMap::new());
    }
    for row in &report.rows {
        if let Some(families) = t.families.as_mut() {
            for (label, blocks, rows) in
                crate::fidelity::parse_families(row.get("families").unwrap_or_default())
            {
                let f = families.entry(label).or_default();
                f.subjects += 1;
                f.blocks += blocks;
                f.rows += rows;
            }
        }
        let engaged = crate::fidelity::parse_engaged(row.get("engaged").unwrap_or_default());
        if engaged.is_empty() {
            t.rows_not_examined += 1;
            continue;
        }
        t.rows_examined += 1;
        for (check, n) in engaged {
            *t.by_check.entry(check).or_default() += n;
        }
        for (label, checks) in
            crate::fidelity::parse_subjects(row.get("subjects").unwrap_or_default())
        {
            *t.subjects.entry(label.clone()).or_default() += 1;
            let per = t.by_subject.entry(label).or_default();
            for c in checks {
                *per.entry(c).or_default() += 1;
            }
        }
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guards_refuse_what_they_are_for_and_allow_what_they_are_not() {
        assert_eq!(
            guard(2614, Some(2610), false),
            Verdict::Proceed,
            "a bigger run promotes"
        );
        assert_eq!(
            guard(2614, None, false),
            Verdict::Proceed,
            "so does a first run"
        );
        assert_eq!(
            guard(16, Some(2610), false),
            Verdict::TooFew { rows: 16 },
            "a partial retry pass must not replace the corpus",
        );
        assert_eq!(
            guard(2000, Some(2610), false),
            Verdict::Shrinks {
                existing: 2610,
                incoming: 2000
            },
            "nor a smaller full-looking run",
        );
        // --force is the operator saying they know better, and must beat both.
        assert_eq!(guard(16, Some(2610), true), Verdict::Proceed);
    }

    /// **Every abort verdict is accounted for in the sentence.**
    ///
    /// The sidecar's whole job is to say what was *not* checked, so a verdict it
    /// silently drops is the worst defect this file can have. `aborted:free-ram`
    /// was dropped until 2026-08-03: it never showed because earlier sweeps'
    /// retries cleared those aborts, and then a run had three that survived. The
    /// sidecar reported **9 unchecked out of 12**.
    ///
    /// **Checks the property, not the three known kinds** — a verdict added to
    /// the watchdog tomorrow fails this test rather than quietly vanishing.
    #[test]
    fn the_not_checked_sentence_accounts_for_every_abort() {
        let rows: Vec<ProfileRow> = [
            ("a", 11000, "aborted:proc-ceiling"),
            ("b", 9000, "aborted:free-ram"),
            ("c", 900, "aborted:timeout"),
            ("d", 800, "ok"),
            // Verdicts the three kinds above do not name: the scope's memory cap
            // killing a model first, and a model that produced no row. Missing until
            // 2026-12-23, when 17 `crashed:signal-9` models went unreported.
            ("e", 10_000, "crashed:signal-9"),
            ("f", 9_500, "crashed:signal-9"),
            ("g", 700, "no-row"),
        ]
        .iter()
        .map(|(n, m, v)| ProfileRow {
            name: (*n).to_owned(),
            peak_ws_mb: *m,
            verdict: (*v).to_owned(),
        })
        .collect();

        let sentence = not_checked_sentence(&rows);
        let aborted = rows.iter().filter(|r| r.verdict != "ok").count();

        // Summing the leading counts is crude and deliberate: it cannot be
        // satisfied by *mentioning* a verdict without counting it.
        let counted: usize = sentence
            .split(" model(s)")
            .filter_map(|s| s.rsplit(|c: char| !c.is_ascii_digit()).next())
            .filter_map(|d| d.parse::<usize>().ok())
            .sum();
        assert_eq!(
            counted, aborted,
            "the sidecar accounts for {counted} of {aborted} aborted models. A verdict it \
             does not count is a model silently reported as checked: {sentence:?}",
        );

        // And an all-clean run says nothing, rather than something empty.
        let clean = vec![ProfileRow {
            name: "a".to_owned(),
            peak_ws_mb: 10,
            verdict: "ok".to_owned(),
        }];
        assert!(
            not_checked_sentence(&clean).is_empty(),
            "a run with nothing unchecked must produce no sentence at all",
        );
    }

    /// **The published sentence, checked in both directions.**
    ///
    /// Silence when nothing was skipped is as important as the sentence when
    /// something was: a sidecar that always claims a bound teaches a reader to
    /// ignore it.
    #[test]
    fn the_not_checked_sentence_reports_both_causes_and_stays_silent_otherwise() {
        let clean = vec![ProfileRow {
            name: "a".into(),
            peak_ws_mb: 100,
            verdict: "ok".into(),
        }];
        assert_eq!(
            not_checked_sentence(&clean),
            "",
            "nothing skipped, nothing claimed"
        );

        let mixed = vec![
            ProfileRow {
                name: "a".into(),
                peak_ws_mb: 100,
                verdict: "ok".into(),
            },
            ProfileRow {
                name: "b".into(),
                peak_ws_mb: 11671,
                verdict: "aborted:proc-ceiling".into(),
            },
            ProfileRow {
                name: "c".into(),
                peak_ws_mb: 10614,
                verdict: "aborted:proc-ceiling".into(),
            },
            ProfileRow {
                name: "d".into(),
                peak_ws_mb: 2445,
                verdict: "aborted:timeout".into(),
            },
        ];
        let s = not_checked_sentence(&mixed);
        assert!(
            s.contains("2 model(s) exceeded the run's per-process memory ceiling"),
            "counts the memory aborts: {s}"
        );
        assert!(
            s.contains("11.4 GB"),
            "and reports the WORST observed peak, not the last: {s}"
        );
        assert!(
            s.contains("1 model(s) exceeded the time limit"),
            "counts timeouts separately: {s}"
        );
        assert!(
            s.contains("neither a pass nor a correctness finding"),
            "and disclaims the reading a maintainer would otherwise make: {s}",
        );
        // The claim it made until 2026-11-29, false once HRW's own capture was
        // measured as the cause of some stops (see `not_checked_sentence`).
        assert!(
            !s.contains("limits of the machine") && !s.contains("not findings about HRW"),
            "the sentence must not attribute the memory to the machine: {s}",
        );
    }

    /// A truncated tail is skipped rather than guessed at.
    #[test]
    fn a_partial_profile_row_is_skipped_not_invented() {
        let text = "name,peak_ws_mb,secs,verdict\n\
                    good,100,1.0,ok\n\
                    truncated,200\n\
                    ,,,\n\
                    also_good,300,2.0,aborted:timeout\n";
        let rows = parse_profile(text);
        assert_eq!(rows.len(), 2, "two complete rows: {rows:?}");
        assert_eq!(rows[0].name, "good");
        assert_eq!(rows[1].verdict, "aborted:timeout");
        assert_eq!(verdict_tally(&rows).get("aborted:timeout"), Some(&1));
    }

    /// **The sidecar's denominator is read off the rows, and an old report has none.**
    ///
    /// Three rows in the shapes a real run writes: a model with both subjects but no
    /// reduced oracle above the cap, a model with an oracle, and a panic row with empty
    /// columns. The totals must say exactly how many reduced systems F2 compared — the
    /// question the 2026-11-07 run could not answer from its own report.
    #[test]
    fn the_engagement_tally_counts_what_was_examined_and_refuses_an_old_report() {
        let text = "name,kind,outcome,message,checks_failed,n_violations,subjects,engaged\n\
                    A,Examples,ok,,,0,Structural=F2/F3/F4/F5 IndexReduction=F3/F4/F5,F2=1 F3=2 F4=2 F5=2 F9=0\n\
                    B,Examples,ok,,,0,Structural=F2/F3/F5 IndexReduction=F2/F3/F5,F2=2 F3=2 F4=0 F5=2 F9=0\n\
                    C,Examples,panicked,boom,,0,,\n";
        let t = engagement_tally(&crate::report::parse(text)).expect("the report has the columns");
        assert_eq!(t.rows_examined, 2);
        assert_eq!(t.rows_not_examined, 1, "the panic row examined nothing");
        assert_eq!(t.subjects.get("IndexReduction"), Some(&2));
        assert_eq!(
            t.by_subject["IndexReduction"].get("F2"),
            Some(&1),
            "one reduced system had an oracle; the other was above the cap"
        );
        assert_eq!(t.by_subject["Structural"].get("F4"), Some(&1));
        assert_eq!(t.by_check.get("F2"), Some(&3));
        assert_eq!(
            t.by_check.get("F4"),
            Some(&2),
            "B's F4=0 is a zero, and must sum as one"
        );
        assert_eq!(
            t.by_check.get("F9"),
            Some(&0),
            "a check that ran on nothing is 0, not absent"
        );
        assert!(
            !t.by_check.contains_key("F7"),
            "a check no row ran is absent, not 0"
        );

        // A report from before the columns existed has no denominator. Zeros would
        // say the run examined nothing, which is false.
        let old = "name,kind,outcome,message,checks_failed,n_violations\nA,Examples,ok,,,0\n";
        assert_eq!(engagement_tally(&crate::report::parse(old)), None);
        assert_eq!(
            t.families, None,
            "a report without the families column measured none, and must not read as zero"
        );
    }

    /// **The family tally sums F4's `families` column per subject**, keeps a `0/0` as a
    /// subject F4 checked with no family, and skips a malformed token rather than
    /// inventing counts for it.
    #[test]
    fn the_family_tally_counts_what_f4_met_per_subject() {
        let text = format!(
            "{}\n\
             A,Examples,ok,,,0,Structural=F2/F3/F4/F5,F2=1 F3=1 F4=1 F5=1,Structural=2/16\n\
             B,Examples,ok,,,0,Structural=F2/F3/F4/F5 IndexReduction=F2/F3/F4/F5,F4=2,Structural=0/0 IndexReduction=1/8\n\
             C,Examples,ok,,,0,Structural=F3,F3=1 F4=0,junk=x/1\n\
             D,Examples,panicked,boom,,0,,,\n",
            crate::fidelity::REPORT_HEADER
        );
        let t = engagement_tally(&crate::report::parse(&text)).expect("columns present");
        let families = t.families.expect("the report has the families column");
        assert_eq!(
            families.get("Structural"),
            Some(&FamilyTally {
                subjects: 2,
                blocks: 2,
                rows: 16
            }),
            "B's 0/0 is a subject F4 checked, and counts as one with nothing in it"
        );
        assert_eq!(
            families.get("IndexReduction"),
            Some(&FamilyTally {
                subjects: 1,
                blocks: 1,
                rows: 8
            })
        );
        assert!(
            !families.contains_key("junk"),
            "a malformed token is skipped"
        );
        assert_eq!(t.rows_not_examined, 1);
    }
}
