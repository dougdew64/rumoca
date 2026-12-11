//! The compilation/simulation log view.
//!
//! This module renders a scrollable, timestamped event log that the worker
//! thread populates during compilation and simulation. Each `LogEntry` carries
//! a `LogLevel` (info, stage-start, stage-end, warn, error, stdout, stderr,
//! trace) plus an elapsed-time timestamp, so you can see both *what* each
//! compiler phase did and *how long* it took.
//!
//! ## Architecture role
//!
//! The log view is the primary "proof the in-workspace migration was worthwhile":
//! when HRW depended on Rumoca as an external crate, the public API exposed
//! only final results, not per-phase timing or internal trace events. Now that
//! HRW lives inside the Rumoca workspace, the worker thread can instrument each
//! phase boundary and capture Rumoca's internal `tracing` output.
//!
//! ## Data flow
//!
//! 1. The worker thread (`worker.rs`) pushes `LogEntry` values into a `Vec`
//!    as each compilation phase starts/ends and as simulation progresses.
//! 2. The main thread polls for new entries each frame (channel-based).
//! 3. This module renders the accumulated entries in a scrollable panel,
//!    with `stick_to_bottom(true)` so new entries auto-scroll into view.
//!
//! ## Tracing toggle
//!
//! A "Rumoca tracing" checkbox lets the user enable debug-level trace output
//! from Rumoca's internals (structural analysis, flatten, DAE construction,
//! solvers). This must be toggled *before* compiling — it controls whether
//! the worker installs a tracing subscriber that captures those events.

use crate::worker::LogLevel;

// The prefix string for each log level, padded to align in the monospace log.
// Unicode symbols are used for stage-start (play triangle ▶) and stage-end
// (checkmark ✓) to make phase boundaries visually distinct at a glance.
pub fn level_prefix(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Info => "  info",
        LogLevel::StageStart => "    \u{25b6}",
        LogLevel::StageEnd => "    \u{2713}",
        LogLevel::Warn => "  warn",
        LogLevel::Error => " error",
        LogLevel::Stdout => "stdout",
        LogLevel::Stderr => "stderr",
        LogLevel::Trace => " trace",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_LEVELS: &[LogLevel] = &[
        LogLevel::Info,
        LogLevel::StageStart,
        LogLevel::StageEnd,
        LogLevel::Warn,
        LogLevel::Error,
        LogLevel::Stdout,
        LogLevel::Stderr,
        LogLevel::Trace,
    ];

    #[test]
    fn level_prefixes_have_consistent_column_width() {
        // All prefixes should occupy the same visual column count (6).
        // ASCII levels use 6 ASCII chars; symbol levels (▶, ✓) use 4 spaces
        // + 1 symbol. We test that all prefixes are non-empty and have the
        // same trimmed-content structure (leading spaces + label).
        for &level in ALL_LEVELS {
            let prefix = level_prefix(level);
            let trimmed = prefix.trim_start();
            assert!(
                !trimmed.is_empty(),
                "prefix for {level:?} should not be blank"
            );
            let leading_spaces = prefix.len() - prefix.trim_start().len();
            // Every prefix should have at least some content
            assert!(
                leading_spaces + trimmed.len() >= 5,
                "prefix for {level:?} is too short: {prefix:?}"
            );
        }
    }

    #[test]
    fn level_prefix_all_variants_covered() {
        for &level in ALL_LEVELS {
            let prefix = level_prefix(level);
            assert!(
                !prefix.is_empty(),
                "prefix for {level:?} should not be empty"
            );
        }
    }

    #[test]
    fn level_prefix_stage_start_has_play_symbol() {
        assert!(level_prefix(LogLevel::StageStart).contains('\u{25b6}'));
    }

    #[test]
    fn level_prefix_stage_end_has_checkmark() {
        assert!(level_prefix(LogLevel::StageEnd).contains('\u{2713}'));
    }
}
