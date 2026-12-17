//! **What each stage tab says it is**, on hover: one text per stage, read by every
//! window that has a tab row.
//!
//! The texts lived in the egui window's tab row drawing code until 2026-12-10, where the
//! GPUI window (charter v1.24) could not read them; they were moved here unchanged, and
//! the egui window was deleted on 2026-12-11.

use crate::worker::StageKind;

/// The explanation of a stage's tab, or `None` for a stage whose name says it.
pub fn stage_hover(kind: StageKind) -> Option<&'static str> {
    Some(match kind {
        StageKind::Typecheck => {
            "The model-scoped instanced typecheck: it types the instantiated \
                     overlay (fills in type_ids, evaluates dimensions), so it runs AFTER \
                     Instantiate — not in Rumoca's nominal phase-3 slot. HRW can't use the \
                     pre-instantiation whole-tree typecheck; it fails on the full MSL."
        }
        StageKind::Dae => {
            "DAE construction (Rumoca phase 6): the flat equation list becomes a \
                     mathematical system. Variables are partitioned into states (x), \
                     algebraics (y), inputs (u), parameters (p) and discretes (z, m); \
                     equations into the MLS Appendix B partitions — f_x (continuous), \
                     f_z / f_m (discrete updates), f_c (conditions). The note reports the \
                     counts, and it is the count that decides everything downstream: \
                     matching cannot assign one equation per unknown unless they agree."
        }
        StageKind::Simplify => {
            "The first thing solve lowering does, before any structural work: four \
                     source transforms, in order — fold evaluable parameters, inline \
                     annotated calls, merge aliases (a = b, a = -b), fold constants. Each \
                     reads the previous one's output. Every tab to the right describes the \
                     system these produce, not the DAE as built."
        }
        StageKind::Structural => {
            "The first structural analysis solve lowering ran, on the simplified \
                     system: maximum matching (equation↔unknown), BLT blocks (size>1 = \
                     algebraic loop), and tearing. A high-index system (rigid constraints) \
                     reports SINGULAR here — the reducer starts from this analysis. \
                     `analyses` lists every analysis preparation ran, and why. BLT spy-plot \
                     (drag to pan, scroll to zoom, click a cell to point at it) or the report tree."
        }
        StageKind::IndexReduction => {
            "The reducer's search as solve lowering ran it: rounds alternate a Direct \
                     and a Holonomic lane, each attempt rebuilding and re-sorting the system. \
                     Then state selection decides (`route`) whether to retain the reduced \
                     system or reduce to a formal-derivative basis, and `integrated` names \
                     what the solver integrates. Before is the Structural report; after is \
                     the prepared system lowering consumed."
        }
        StageKind::Initialization => {
            "The initialization plan solve lowering lowered (MLS §8.6), row by row, \
                     in Rumoca's own roles: a Solved row determines an unknown; a \
                     SurplusCheck row reads only values something else fixed, so it is a \
                     consistency check the run evaluates and can fail. given_states are \
                     states whose start values are fixed. The values themselves are \
                     computed when simulation starts."
        }
        StageKind::Events => {
            "Not a separate step. The DAE's condition algebra as DAE construction \
                     recorded it — relations, conditions, roots watched for a sign change, \
                     event actions — and, under `lowered`, the event partition solve \
                     lowering built from it. A smooth model shows none."
        }
        StageKind::SolveLowering => {
            "The executable SolveProblem solve lowering produced — variable layout, \
                     residual and derivative programs, initialization, events. It is the \
                     problem the simulator integrates: Run integrates this preparation's \
                     runtime, not a second lowering."
        }
        StageKind::Simulation => {
            "Run the model (phase 9): compile → lower to a SolveModel → integrate \
                     (Auto: BDF for stiff, RK45 otherwise), then plot the state trajectories. Runs \
                     on the worker thread, so the UI stays live."
        }
        StageKind::Parse | StageKind::Resolve | StageKind::Instantiate | StageKind::Flatten => {
            return None;
        }
    })
}
