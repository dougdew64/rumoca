//! The source lines a debugger stops at while the matching search runs: the
//! anchors behind `hrw://breakpoint/<anchor>` (`links.rs`).
//!
//! An anchor is found by what its line **says**, read out of the traced source
//! as this binary was compiled against it, never by a stored line number, so a
//! rebase that moves the code moves the anchor with it and a renamed call fails
//! [`anchor_by_name`] loudly rather than arming the wrong line.
//!
//! *(Until 2026-12-23 this module also generated a reference document of the
//! matching search, its emit sites, step ledger and recursion depths, for the
//! live-trace labs. The labs and that document were deleted that day; git
//! history has both.)*

/// The traced algorithm's source, read at build time from the sibling crate.
///
/// `include_str!` rather than a runtime read: the anchors then name lines of the
/// source this binary was **compiled against**, so a stale checkout cannot
/// produce an anchor that looks current.
const MATCHING_SOURCE: &str = include_str!("../../crates/rumoca-phase-structural/src/matching.rs");

/// The anchor's source, for the lines a reader is sent to stop at.
///
/// A sibling file since the v0.10.0 rebase, rather than one in the structural
/// crate — see `live_trace.rs`'s header for why it moved. Still `include_str!`
/// for the same reason as `MATCHING_SOURCE`: the anchors name lines of the
/// source this binary was compiled against.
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

/// Strip a trailing `//` line comment so commented-out parens cannot unbalance
/// the scan. `matching.rs` has no string literal containing `//`.
fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
