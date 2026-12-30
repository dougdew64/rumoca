//! **How far a realtime co-simulation's plant is behind the clock, and which of its passes
//! got no command** (Doug, 2026-12-30: map ideas `linux.timers`, `linux.scheduling`,
//! `rumoca.pacing` and `link.late-command`).
//!
//! **This is HRW's measurement, not Rumoca's.** Rumoca has no notion of lateness, and Doug
//! ruled that it is not to be given one. HRW reads its own monotonic clock when Rumoca's loop
//! reports a pass (`cosim::Pass::wall`), and Rumoca's record of the pass already says which
//! commands it took up (`PassRecord::received`, empty when none).
//!
//! *Behind* is the real time since the end of the first pass, less the plant's time since
//! then. In realtime pacing Rumoca sleeps out what is left of each pass, measured from when
//! that pass began (`run_one_frame` in `scheduled_sim/executor.rs`), so a late wake-up is
//! never made up and the number grows.
//!
//! Only a realtime run has one: in lockstep the plant waits for the controller by design, and
//! as fast as possible it does not follow the clock.

use serde_json::{Value, json};

use crate::cosim::{Pass, SimPacingMode};

/// The plot's heading, on both surfaces.
pub const HEADING: &str = "Plant behind the clock (ms), measured by HRW; a red dot: no command";

/// What the clock says about a run.
struct PlantClock {
    /// Milliseconds behind at the end of each pass.
    behind: Vec<f64>,
    /// The passes, by position, that got no command although commands came before and after.
    missed: Vec<usize>,
    /// The first and the last pass that got a command.
    commanded: Option<(usize, usize)>,
}

fn read(passes: &[Pass], pacing: SimPacingMode) -> Option<PlantClock> {
    if pacing != SimPacingMode::Realtime {
        return None;
    }
    let first = passes.first()?;
    let start = first.wall?;
    // A recording made before HRW kept the clock has none: then nothing is said.
    let behind = passes
        .iter()
        .map(|p| Some(((p.wall? - start) - (p.time - first.time)) * 1000.0))
        .collect::<Option<Vec<f64>>>()?;
    let got_one = |p: &Pass| !p.received.is_empty();
    let commanded = passes
        .iter()
        .position(got_one)
        .zip(passes.iter().rposition(got_one));
    let missed = commanded.map_or_else(Vec::new, |(from, to)| {
        (from..to).filter(|i| !got_one(&passes[*i])).collect()
    });
    Some(PlantClock {
        behind,
        missed,
        commanded,
    })
}

/// **The page data's `clock`**, which the window and the report draw as a plot and a walk's
/// marks read (`clock.behind`, `clock.missed`): `null` when the run has none.
pub fn to_json(passes: &[Pass], pacing: SimPacingMode) -> Value {
    let Some(clock) = read(passes, pacing) else {
        return Value::Null;
    };
    let point = |i: usize| json!([passes[i].time, clock.behind[i]]);
    let labels: Vec<String> = passes
        .iter()
        .zip(&clock.behind)
        .map(|(pass, behind)| {
            let command = if pass.received.is_empty() {
                "no command arrived for this pass"
            } else {
                "a command arrived for this pass"
            };
            format!(
                "pass {}, to t = {:.3}\n{behind:.1} ms behind the clock\n{command}",
                pass.pass, pass.time
            )
        })
        .collect();
    json!({
        "heading": HEADING,
        "color": crate::colors::PLANT_CLOCK.hex(),
        "missed_color": crate::colors::MISSED_COMMAND.hex(),
        "line": (0..passes.len()).map(point).collect::<Vec<_>>(),
        "missed": clock.missed.iter().map(|i| point(*i)).collect::<Vec<_>>(),
        "labels": labels,
    })
}

/// The Summary's sentences about it; none when the run has no clock.
pub fn summary_lines(passes: &[Pass], pacing: SimPacingMode) -> Vec<String> {
    let (Some(clock), Some(last)) = (read(passes, pacing), passes.last()) else {
        return Vec::new();
    };
    let behind = clock.behind.last().copied().unwrap_or_default();
    let mut out = vec![format!(
        "At t = {:.3} the plant was {behind:.0} ms behind the clock, counted from the end of its \
         first pass. HRW measured this; Rumoca does not.",
        last.time
    )];
    let Some((from, to)) = clock.commanded else {
        out.push("No command arrived during the run.".to_owned());
        return out;
    };
    let between = to - from + 1;
    let (first, last) = (passes[from].time, passes[to].time);
    out.push(if clock.missed.is_empty() {
        format!(
            "Every pass from the first command (the pass to t = {first:.3}) to the last (to \
             t = {last:.3}) got one. That a command arrived does not say which reading it answers."
        )
    } else {
        format!(
            "{} of the {between} passes from the first command (the pass to t = {first:.3}) to \
             the last (to t = {last:.3}) got none, and the plant went on with the one before.",
            clock.missed.len()
        )
    });
    let after = passes.len() - 1 - to;
    if after > 0 {
        out.push(format!(
            "{after} pass{} ran after the last command, holding it.",
            if after == 1 { "" } else { "es" }
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four passes of 0.1 s, each `late` ms longer than it should be, the third with no command.
    fn passes(late: f64) -> Vec<Pass> {
        (1..=4_u64)
            .map(|n| Pass {
                pass: n,
                time: 0.1 * n as f64,
                received: if n == 3 {
                    Vec::new()
                } else {
                    vec![("local:inflow".to_owned(), 0.5)]
                },
                wall: Some((n - 1) as f64 * (0.1 + late / 1000.0)),
                ..Pass::default()
            })
            .collect()
    }

    /// What is late is added up, and the pass without a command is found and said.
    #[test]
    fn lateness_adds_up_and_a_missed_pass_is_found() {
        let clock = to_json(&passes(2.0), SimPacingMode::Realtime);
        let behind = |i: usize| clock["line"][i][1].as_f64().unwrap();
        assert!(behind(0).abs() < 1e-9);
        assert!((behind(3) - 6.0).abs() < 1e-6, "{}", behind(3));
        assert_eq!(clock["missed"].as_array().unwrap().len(), 1);
        assert!((clock["missed"][0][0].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert!(clock["labels"][2].as_str().unwrap().contains("no command"));
        let said = summary_lines(&passes(2.0), SimPacingMode::Realtime).join(" ");
        assert!(said.contains("6 ms behind"), "{said}");
        assert!(said.contains("1 of the 4 passes"), "{said}");
    }

    /// Before the first command and after the last, a pass without one was not missed.
    #[test]
    fn a_silent_start_or_end_is_not_a_missed_command() {
        let mut run = passes(0.0);
        run[0].received.clear();
        run[1].received.clear();
        run[2].received = run[3].received.clone();
        run[3].received.clear();
        assert_eq!(to_json(&run, SimPacingMode::Realtime)["missed"], json!([]));
        let said = summary_lines(&run, SimPacingMode::Realtime).join(" ");
        assert!(said.contains("1 pass ran after the last command"), "{said}");
        for pass in &mut run {
            pass.received.clear();
        }
        let said = summary_lines(&run, SimPacingMode::Realtime).join(" ");
        assert!(said.contains("No command arrived"), "{said}");
    }

    /// Lateness means nothing in lockstep, and an old recording has no clock: neither
    /// invents one.
    #[test]
    fn only_a_realtime_run_that_kept_the_clock_has_one() {
        let mut run = passes(2.0);
        assert!(to_json(&run, SimPacingMode::Lockstep).is_null());
        assert!(summary_lines(&run, SimPacingMode::Lockstep).is_empty());
        run[1].wall = None;
        assert!(to_json(&run, SimPacingMode::Realtime).is_null());
        assert!(to_json(&[], SimPacingMode::Realtime).is_null());
    }
}
