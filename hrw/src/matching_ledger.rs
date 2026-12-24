//! Generated reference for stepping the matching search under a debugger.
//!
//! ## Why this module exists
//!
//! `docs/ideas.md` #73's live-trace labs quote three things from
//! `crates/rumoca-phase-structural/src/matching.rs`: **which line emits which
//! `MatchingStep`**, **the frame-by-frame ledger for a specimen**, and **the
//! recursion depth at each frame**. `CLAUDE.md` already warns that labs quoting
//! line numbers "go stale silently, and a learner following one with wrong line
//! numbers is simply confused" — nothing compiles a Markdown table.
//!
//! Two of those three were established by Doug running a debugger for an hour
//! per specimen. **All three are derivable without one**, and this module
//! derives them:
//!
//! - [`emit_sites`] reads the emit line for each step variant **out of the
//!   source**, so the table cannot disagree with the code it describes.
//! - [`derive_depths`] recovers the call depth from the step sequence alone —
//!   `TryDisplace` descends, `DisplaceOk`/`DisplaceFail` return.
//! - `ledger` runs the real traced algorithm over a specimen's recorded
//!   incidence and renders the whole run.
//!
//! ## What it does NOT replace
//!
//! Everything the runs discovered about the **instrument** rather than the
//! algorithm: that an anchor stop exposes only `frame_index`, that `Option`
//! payloads are invisible one level down, that `var`/`iter` reading unavailable
//! means the loop *ended*, and the frame-delay paint race. None of that is in
//! the source, and none of it is derivable here. Neither is the check that
//! matters most — **whether a lab's promised rhythm survives contact with a
//! human**, which `#73` requires before Station 5 ships.
//!
//! **The error this would have caught**: `EquationFailed` was stated as
//! `matching.rs:137` for a day. 137 is where the variant is *named*; 133 is the
//! `emit_matching_frame(` call the stack reports. Read by hand from the wrong
//! line of the same call, in the one row never observed.

use std::collections::BTreeMap;

use rumoca_phase_structural::MatchingStep;

/// The traced algorithm's source, read at build time from the sibling crate.
///
/// `include_str!` rather than a runtime read: the table then describes the
/// source this binary was **compiled against**, so a stale checkout cannot
/// produce a table that looks current.
const MATCHING_SOURCE: &str = include_str!("../../crates/rumoca-phase-structural/src/matching.rs");

/// The anchor's source, for the three lines a live lab tells the reader to
/// stop at.
///
/// A sibling file since the v0.10.0 rebase, rather than one in the structural
/// crate — see `live_trace.rs`'s header for why it moved. Still `include_str!`
/// for the same reason as `MATCHING_SOURCE`: the table describes the source
/// this binary was compiled against.
const LIVE_TRACE_SOURCE: &str = include_str!("live_trace.rs");

/// A line a live-trace lab points the reader at, found by what the line
/// *says* rather than by where it currently sits.
///
/// **Doug, 2026-08-08: "Rotting is bad. If line numbers will help, add line
/// numbers."** So the lab carries them — and
/// `every_line_the_live_lab_cites_is_a_real_anchor` fails when they move,
/// which is what makes carrying them safe rather than reckless.
pub struct Anchor {
    /// Stable name used in prose and in the generated reference.
    pub name: &'static str,
    /// File the line lives in, as a lab would write it.
    pub file: &'static str,
    /// 1-based line.
    pub line: usize,
    /// What the reader is looking at, and why they were sent there.
    pub what: &'static str,
}

/// Look an anchor up by the name a lab uses in `hrw://breakpoint/<name>`.
///
/// Returns the file, the line **derived from the current source**, and what the
/// reader is being sent to look at.
///
/// **The link names the anchor; it never carries the line.** Same decision, and
/// the same reason, as `HrwLink::OpenLab` addressing stops by slug rather than
/// ordinal: a number embedded in prose rots silently when the code moves, while
/// a name fails loudly. Here it cannot even fail loudly — the line is resolved
/// at click time, so the link is simply always right.
#[must_use]
pub fn anchor_by_name(name: &str) -> Option<(&'static str, usize, &'static str)> {
    anchors()
        .into_iter()
        .find(|a| a.name == name)
        .map(|a| (a.file, a.line, a.what))
}

/// First line at or after `from` satisfying `pred`, 1-based. `None` is a
/// *finding*, never a fallback: a missing anchor must fail loudly rather than
/// resolve to a plausible number.
fn line_where(source: &str, from: usize, pred: impl Fn(&str) -> bool) -> Option<usize> {
    source
        .lines()
        .enumerate()
        .skip(from)
        .find(|(_, l)| pred(strip_comment(l)))
        .map(|(i, _)| i + 1)
}

/// The lines a live lab cites, derived from source.
///
/// Each is located by a distinctive fragment of the line itself, so moving code
/// changes the number here and in the lab together — the whole point.
#[must_use]
pub fn anchors() -> Vec<Anchor> {
    let mut out = Vec::new();

    // **The search is iterative on v0.10.0, and the anchors moved with it.**
    // `augment_traced` is gone; `augment` sets up an explicit stack and
    // `run_augment_search` drives it, with `next_augment_step` scanning one
    // equation's candidates.
    let fn_start =
        line_where(MATCHING_SOURCE, 0, |l| l.contains("fn next_augment_step(")).unwrap_or(0);

    // The free-versus-displace branch, now a `let ... else` inside
    // `next_augment_step` rather than a `match` on the matching.
    if let Some(line) = line_where(MATCHING_SOURCE, fn_start, |l| {
        l.contains("let Some(owner) = matching.match_var[variable]")
    }) {
        out.push(Anchor {
            name: "decision",
            file: "matching.rs",
            line,
            what: "the free-versus-displace branch \u{2014} the whole decision, in one expression",
        });
    }

    // **`recurse` is replaced by `descend`, and the difference is the lesson.**
    //
    // On 0.9.20 this anchored the recursive `augment_traced(` call, and a
    // reader walked *up the debugger stack* to see how deep a displacement
    // chain had gone: one `augment_traced` frame per displaced equation.
    //
    // 0.10.0 recurses nowhere. It pushes onto an explicit `Vec<AugmentFrame>`,
    // because the recursive form overflowed the thread stack on array-shaped
    // models with chains hundreds of thousands long — `matching.rs` says so at
    // the top. So the chain is **data, not stack**: a reader inspects `stack`
    // rather than counting frames, and a breakpoint here fires once per
    // displacement with the whole chain visible in one local.
    //
    // `derive_depths` is unaffected: it reads depth from the step sequence, not
    // from the debugger, which is what makes the ledger a generated artifact.
    // The live lab's *prose* is affected and must say stack-the-vector rather
    // than stack-the-frames.
    let push_start = line_where(MATCHING_SOURCE, 0, |l| l.contains("fn run_augment_search("))
        .unwrap_or(fn_start);
    if let Some(line) = line_where(MATCHING_SOURCE, push_start, |l| {
        l.contains("stack.push(AugmentFrame::new(owner))")
    }) {
        out.push(Anchor {
            name: "descend",
            file: "matching.rs",
            line,
            what: "the displacement being pushed \u{2014} the stack below the top is the chain of equations asked to move",
        });
    }

    // The bare `false` closing the search: a give-up that emits no frame.
    if let Some(line) = line_where(MATCHING_SOURCE, push_start, |l| l.trim_end() == "    false") {
        out.push(Anchor {
            name: "give_up",
            file: "matching.rs",
            line,
            what: "the search giving up \u{2014} reached only by falling out of the loop",
        });
    }

    if let Some(line) = line_where(LIVE_TRACE_SOURCE, 0, |l| {
        l.contains("live_trace_breakpoint(usize::MAX)")
    }) {
        out.push(Anchor {
            name: "gate",
            file: "live_trace.rs",
            line,
            what: "the startup gate, called before any algorithm work",
        });
    }
    if let Some(line) = line_where(LIVE_TRACE_SOURCE, 0, |l| {
        l.contains("live_trace_breakpoint(index)")
    }) {
        out.push(Anchor {
            name: "push",
            file: "live_trace.rs",
            line,
            what: "the per-frame anchor call, after the frame is sent and the delay slept",
        });
    }
    // The anchor body — the line the bridge arms and the debugger reports.
    // Structural, matching `bridge::find_live_trace_line`: signature, the line
    // opening the body, then the first line that is neither blank nor comment.
    if let Some(sig) = line_where(LIVE_TRACE_SOURCE, 0, |l| {
        l.contains("pub fn live_trace_breakpoint(")
    }) && let Some(open) = line_where(LIVE_TRACE_SOURCE, sig - 1, |l| l.contains('{'))
        && let Some(line) = line_where(LIVE_TRACE_SOURCE, open, |l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//")
        })
    {
        out.push(Anchor {
            name: "anchor",
            file: "live_trace.rs",
            line,
            what: "the breakpoint the Debug button arms — every live stop lands here",
        });
    }

    out
}

/// Strip a trailing `//` line comment so commented-out parens cannot unbalance
/// the scan. `matching.rs` has no string literal containing `//`.
fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
}

/// Every `MatchingStep::Variant` named in `seg`, in order.
fn variants_in(seg: &str) -> Vec<String> {
    const MARKER: &str = "MatchingStep::";
    let mut out = Vec::new();
    let mut rest = seg;
    while let Some(i) = rest.find(MARKER) {
        let tail = &rest[i + MARKER.len()..];
        let end = tail
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(tail.len());
        if end > 0 {
            out.push(tail[..end].to_owned());
        }
        rest = &tail[end..];
    }
    out
}

/// Map each `MatchingStep` variant to the 1-based line of the `emit(` call
/// that emits it.
///
/// **The helper is `emit` on v0.10.0, not `emit_matching_frame`.** The
/// observation seam gave every algorithm a module-local `emit` taking the
/// observer, the step and the running state, so the old name is gone. The
/// scanner skips the `fn emit(` definition line, because `emit(` alone would
/// otherwise open a call region at the helper itself and attribute the first
/// variant it then saw to the wrong line.
///
/// **The call line, not the line naming the variant.** A stack frame reports
/// where the call was made, so that is the number a debugger shows and the only
/// one worth quoting in a lab.
///
/// A variant can map to more than one line, and one does:
/// `DisplaceOk`/`DisplaceFail` share a single emit whose `step:` is an `if`
/// expression. That is why the value is a `Vec` — collapsing it to one line
/// would hide that **the emit site does not determine the outcome**.
///
/// Scanning stops at `#[cfg(test)]`, so test fixtures cannot contribute rows.
#[must_use]
pub fn emit_sites(source: &str) -> BTreeMap<String, Vec<usize>> {
    let mut sites: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut call_line: Option<usize> = None;
    let mut balance: i32 = 0;

    for (idx, raw) in source.lines().enumerate() {
        if raw.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let line = strip_comment(raw);

        // Start of a call: begin counting from its opening paren.
        let mut from = 0;
        if call_line.is_none()
            && !line.contains("fn emit(")
            && let Some(pos) = line.find("emit(")
        {
            call_line = Some(idx + 1);
            balance = 0;
            from = pos + "emit".len();
        }

        let Some(line_of_call) = call_line else {
            continue;
        };
        let seg = &line[from.min(line.len())..];

        for v in variants_in(seg) {
            let lines = sites.entry(v).or_default();
            if !lines.contains(&line_of_call) {
                lines.push(line_of_call);
            }
        }

        balance += i32::try_from(seg.matches('(').count()).unwrap_or(0);
        balance -= i32::try_from(seg.matches(')').count()).unwrap_or(0);
        if balance <= 0 {
            call_line = None;
        }
    }
    sites
}

/// Recursion depth at each frame — the number of `augment_traced` frames on the
/// stack when it was emitted.
///
/// **Derivable from the step sequence alone**, which is what makes the ledger a
/// generated artifact rather than a debugging session:
///
/// - `TryEquation` is emitted by the driver, *outside* `augment_traced` — depth
///   0 — and the call it precedes runs at depth 1.
/// - `TryDisplace` is emitted *before* the recursive call, so it sits at the
///   current depth and the frames after it are one deeper.
/// - `DisplaceOk`/`DisplaceFail` are emitted *after* that call returned, so the
///   depth has already come back up.
/// - `EquationFailed` is the driver again — depth 0.
///
/// Pinned against both debugger runs by
/// `the_derived_depths_match_what_the_debugger_showed`.
#[must_use]
pub fn derive_depths(steps: &[MatchingStep]) -> Vec<usize> {
    let mut out = Vec::with_capacity(steps.len());
    let mut depth = 0usize;
    for step in steps {
        match step {
            MatchingStep::TryEquation(_) => {
                out.push(0);
                depth = 1;
            }
            MatchingStep::EquationFailed(_) => {
                depth = 0;
                out.push(0);
            }
            MatchingStep::TryDisplace { .. } => {
                out.push(depth);
                depth += 1;
            }
            MatchingStep::DisplaceOk { .. } | MatchingStep::DisplaceFail { .. } => {
                depth = depth.saturating_sub(1);
                out.push(depth);
            }
            _ => out.push(depth),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every step variant has an emit site, and `EquationFailed`'s is 133.**
    ///
    /// 133 is the `emit_matching_frame(` call; **137** is where the variant is
    /// named, inside the struct-literal argument. It was published as 137 for a
    /// day — read by hand from the wrong line of the same call, in the one row
    /// no run had ever observed. This test is the mechanism that makes reading
    /// it by hand unnecessary.
    #[test]
    fn every_step_has_an_emit_site() {
        let sites = emit_sites(MATCHING_SOURCE);
        for variant in [
            "TryEquation",
            "Explore",
            "FoundFree",
            "TryDisplace",
            "DisplaceOk",
            "DisplaceFail",
            "Assign",
            "EquationFailed",
        ] {
            assert!(
                sites.contains_key(variant),
                "no emit site found for {variant} \u{2014} the scanner missed it, \
                 and a missing row is how a lab ends up quoting a guess: {sites:?}"
            );
        }

        // The call line, never the line naming the variant.
        let failed = &sites["EquationFailed"];
        let src_line = MATCHING_SOURCE
            .lines()
            .nth(failed[0] - 1)
            .expect("the recorded line must exist in the source");
        // `emit(` since the v0.10.0 observation seam renamed the helper; see
        // `emit_sites`.
        assert!(
            src_line.contains("emit(") && !src_line.contains("fn emit("),
            "EquationFailed's site must be the emit CALL line, got line {} = {src_line:?}",
            failed[0]
        );
    }

    /// **The two displacement outcomes now have their own emit sites, and that
    /// is a change a lab reader can feel.**
    ///
    /// On 0.9.20 one `emit` carried an `if` choosing between `DisplaceOk` and
    /// `DisplaceFail`, so both reported the same line. This test asserted that
    /// equality, and its reason was sound: collapsing the list to one entry
    /// would have hidden that **the emit site did not determine the outcome** —
    /// a lab assuming a line number names a step would have been wrong.
    ///
    /// 0.10.0's iterative augmenting search reaches them at genuinely different
    /// points. `DisplaceFail` fires when a frame is popped as exhausted, which
    /// the recursive form signalled by a `false` return; `DisplaceOk` fires
    /// during `commit_augment`, for every frame below the innermost. So the
    /// line *does* determine the outcome now.
    ///
    /// **Which makes the lab's job easier, not harder**, and is why this test
    /// inverts rather than retires: a reader stopped at either line knows which
    /// branch they are in without inspecting a local. The assertion keeps the
    /// property checkable in the new direction, so a future change that merged
    /// them back would have to say so here.
    #[test]
    fn the_two_displacement_outcomes_have_distinct_emit_sites() {
        let sites = emit_sites(MATCHING_SOURCE);
        let ok = &sites["DisplaceOk"];
        let fail = &sites["DisplaceFail"];
        assert_eq!(ok.len(), 1, "DisplaceOk is emitted once: {ok:?}");
        assert_eq!(fail.len(), 1, "DisplaceFail is emitted once: {fail:?}");
        assert_ne!(
            ok, fail,
            "the iterative search reaches these at different points \u{2014} \
             `DisplaceFail` on an exhausted pop, `DisplaceOk` during the commit \
             \u{2014} so each line determines its outcome. If they share a line \
             again, a lab citing either must stop claiming the line names the \
             step."
        );
    }

    /// **The derived depths match what the debugger actually showed.**
    ///
    /// Both sequences were read off live stacks on 2026-08-08 by counting
    /// `augment_traced` frames (`docs/ideas.md` #73). They are the oracle: a
    /// derivation checked only against itself would be the vacuous-test trap
    /// this project hit the same day.
    #[test]
    fn the_derived_depths_match_what_the_debugger_showed() {
        use MatchingStep::{
            Assign, DisplaceFail, DisplaceOk, Explore, FoundFree, TryDisplace, TryEquation,
        };

        // ProportionalLoop, observed depths 0,1,1,1,0,1,1,2,2,2,1,1.
        let proportional = [
            TryEquation(0),
            Explore { eq: 0, var: 0 },
            FoundFree { eq: 0, var: 0 },
            Assign { eq: 0, var: 0 },
            TryEquation(1),
            Explore { eq: 1, var: 0 },
            TryDisplace {
                eq: 1,
                var: 0,
                holder: 0,
            },
            Explore { eq: 0, var: 2 },
            FoundFree { eq: 0, var: 2 },
            Assign { eq: 0, var: 2 },
            DisplaceOk { eq: 1, var: 0 },
            Assign { eq: 1, var: 0 },
        ];
        assert_eq!(
            derive_depths(&proportional),
            vec![0, 1, 1, 1, 0, 1, 1, 2, 2, 2, 1, 1],
            "ProportionalLoop's depths must match the run stack"
        );

        // A failing displacement: observed on TwiceDefined until 2026-11-26 (on the
        // unsimplified DAE), depths 0,1,1,1,0,1,1,1,0. Kept as a synthetic case
        // because derive_depths must still handle the shape — CapacitorLoop takes it
        // on the real path.
        let twice = [
            TryEquation(0),
            Explore { eq: 0, var: 0 },
            FoundFree { eq: 0, var: 0 },
            Assign { eq: 0, var: 0 },
            TryEquation(1),
            Explore { eq: 1, var: 0 },
            TryDisplace {
                eq: 1,
                var: 0,
                holder: 0,
            },
            DisplaceFail { eq: 1, var: 0 },
            MatchingStep::EquationFailed(1),
        ];
        assert_eq!(
            derive_depths(&twice),
            vec![0, 1, 1, 1, 0, 1, 1, 1, 0],
            "a failing displacement's depths must match the run stack"
        );
    }

    /// **Every anchor is found.** A `None` from the scan would silently drop a
    /// row, and a lab citing a line the reference does not list is exactly the
    /// rot this module exists to stop.
    #[test]
    fn every_anchor_resolves() {
        let found: Vec<&str> = anchors().iter().map(|a| a.name).collect();
        // `descend` replaced `recurse` when the search became iterative; see
        // `anchors`. Named here rather than discovered, so a renamed anchor
        // fails loudly instead of a lab citation quietly resolving to nothing.
        for name in ["decision", "descend", "give_up", "gate", "push", "anchor"] {
            assert!(
                found.contains(&name),
                "anchor `{name}` was not located in the source \u{2014} its \
                 locating fragment must have changed: found {found:?}"
            );
        }
    }

    /// **The anchor agrees with what the bridge actually arms.**
    ///
    /// Two independent derivations of the same line: this module scans the
    /// source compiled into the binary, `bridge::find_live_trace_line` scans the
    /// file on disk at runtime and is what the Debug button sends to VS Code. If
    /// they disagree, the lab tells the reader to look somewhere the debugger
    /// will not stop.
    #[test]
    fn the_documented_anchor_is_the_one_the_bridge_arms() {
        let documented = anchors()
            .into_iter()
            .find(|a| a.name == "anchor")
            .expect("the anchor must resolve");
        let (_, armed) = crate::bridge::find_live_trace_line().expect("bridge must locate it");
        assert_eq!(
            documented.line, armed,
            "the lab would send the reader to live_trace.rs:{} while the Debug \
             button arms :{armed}",
            documented.line
        );
    }
}
