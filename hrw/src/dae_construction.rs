//! **What DAE construction did to Flatten's equations** — the DAE stage's transformation
//! (charter Decision 22), as an explanatory layer over Rumoca's own record of it
//! (Decision 21).
//!
//! The record is `rumoca_phase_dae::trace`, captured during the compile (added for this
//! view, 2026-12-04): for each input DAE construction lowered — a flat equation row, a
//! structured family, a variable's binding — the equation counts before and after it, and
//! why set-aside rows produced nothing of their own. This module turns those measured
//! ranges into the two relations a reader needs:
//!
//! - **each DAE equation's input**: the flat equation it was made from, or the binding
//!   DAE construction wrote out ([`DaeConstruction::sources`], by the sheet's index);
//! - **each flat equation's fate**: the DAE equations it became, or where it went
//!   instead ([`DaeConstruction::rows`]).
//!
//! **Nothing is inferred.** The ranges are Rumoca's; the only translation is from the
//! DAE's owner numbering (residuals and structured families, as the trace counts them) to
//! its residual numbering (as the equation sheet lists them), read from the DAE's own
//! owner view. A DAE equation no recorded input accounts for is reported as unrecorded,
//! never assigned a source.

use rumoca_ir_dae as dae;
use rumoca_phase_dae::trace::{ConstructionInput, ConstructionStep, RowExclusion, RowRoute};

/// What one DAE continuous equation (a residual, by the sheet's index) was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquationSource {
    /// A flat equation, by its index in the flat model's `equations`.
    FlatEquation { row: usize },
    /// A variable's binding, which DAE construction writes out as an equation.
    Binding { variable: String },
    /// No recorded input accounts for it.
    Unrecorded,
}

/// What became of one flat equation in DAE construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowFate {
    /// It became these continuous equations (residual indices; usually one).
    Continuous { equations: Vec<usize> },
    /// It added no continuous equation, and took this route instead (the route
    /// construction's analysis chose, as Rumoca recorded it). A discrete-value
    /// assignment is staged and installed when construction finishes, so its row's own
    /// counts do not change; the route is what says where it went.
    Routed { route: Option<RowRoute> },
    /// It was set aside before row-by-row lowering, for this reason.
    SetAside(RowExclusion),
    /// The trace has no step for it.
    Unrecorded,
}

/// The flat model's variables by their declared variability, as Flatten gives them to
/// DAE construction. `none` is a variable with no variability prefix: Flatten does not say
/// whether it is a state, an algebraic or discrete-valued; DAE construction decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FlatVariables {
    pub none: usize,
    pub continuous: usize,
    pub discrete: usize,
    pub parameters: usize,
    pub constants: usize,
}

impl FlatVariables {
    fn of(flat: &rumoca_ir_flat::Model) -> Self {
        use rumoca_core::Variability as V;
        let mut out = Self::default();
        for variable in flat.variables.values() {
            match variable.variability {
                V::Empty => out.none += 1,
                V::Continuous(_) => out.continuous += 1,
                V::Discrete(_) => out.discrete += 1,
                V::Parameter(_) => out.parameters += 1,
                V::Constant(_) => out.constants += 1,
            }
        }
        out
    }

    fn total(self) -> usize {
        self.none + self.continuous + self.discrete + self.parameters + self.constants
    }
}

/// DAE construction's transformation of one model, as recorded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DaeConstruction {
    /// How many equations Flatten gave DAE construction.
    pub flat_count: usize,
    /// Each DAE continuous equation's input, by residual index (the sheet's index).
    pub sources: Vec<EquationSource>,
    /// Each flat equation's fate, by flat row.
    pub rows: Vec<RowFate>,
    /// Structured families: the flat rows each stands for (`None` when Rumoca could not
    /// say), and how many continuous owners it became.
    pub families: Vec<(Option<std::ops::Range<usize>>, usize)>,
    /// The variables Flatten gave, by declared variability.
    pub flat_variables: FlatVariables,
    /// What the DAE holds: its variables by role and its event structure.
    pub dae: crate::dae_counts::DaeCounts,
}

impl DaeConstruction {
    /// Build from the DAE, the steps captured while constructing it, and the flat model it
    /// was given.
    pub fn build(dae: &dae::Dae, steps: &[ConstructionStep], flat: &rumoca_ir_flat::Model) -> Self {
        let flat_count = flat.equations.len();
        // Owner index → residual index, from the DAE's own owner view.
        let owner_residual: Vec<Option<usize>> = dae.inspect(|view| {
            view.continuous_owners()
                .map(|owner| match owner {
                    dae::ContinuousOwnerView::Residual { id, .. } => Some(id.index() as usize),
                    dae::ContinuousOwnerView::Structured { .. } => None,
                })
                .collect()
        });
        let residual_count = dae.inspect(|view| view.continuous_equation_count());
        let mut sources = vec![EquationSource::Unrecorded; residual_count];
        let mut rows = vec![RowFate::Unrecorded; flat_count];
        let mut families = Vec::new();
        let mut routes = std::collections::HashMap::new();
        for step in steps {
            if let ConstructionStep::RowRouted {
                row,
                initialization: false,
                route,
            } = step
            {
                routes.insert(*row, *route);
            }
        }
        for step in steps {
            match step {
                ConstructionStep::RowExcluded {
                    row,
                    initialization: false,
                    reason,
                } => {
                    if let Some(fate) = rows.get_mut(*row) {
                        *fate = RowFate::SetAside(*reason);
                    }
                }
                ConstructionStep::Lowered {
                    input,
                    initialization: false,
                    before,
                    after,
                } => {
                    let residuals: Vec<usize> = (before.continuous..after.continuous)
                        .filter_map(|owner| owner_residual.get(owner).copied().flatten())
                        .collect();
                    match input {
                        ConstructionInput::FlatEquation { row } => {
                            for &r in &residuals {
                                if let Some(slot) = sources.get_mut(r) {
                                    *slot = EquationSource::FlatEquation { row: *row };
                                }
                            }
                            let fate = if after.continuous > before.continuous {
                                RowFate::Continuous {
                                    equations: residuals,
                                }
                            } else {
                                RowFate::Routed {
                                    route: routes.get(row).copied(),
                                }
                            };
                            if let Some(slot) = rows.get_mut(*row) {
                                *slot = fate;
                            }
                        }
                        ConstructionInput::Binding { variable } => {
                            for &r in &residuals {
                                if let Some(slot) = sources.get_mut(r) {
                                    *slot = EquationSource::Binding {
                                        variable: variable.clone(),
                                    };
                                }
                            }
                        }
                        ConstructionInput::StructuredFamily { rows: family_rows } => {
                            families
                                .push((family_rows.clone(), after.continuous - before.continuous));
                        }
                    }
                }
                // Initialization's own lowering is not this view's subject.
                _ => {}
            }
        }
        DaeConstruction {
            flat_count,
            sources,
            rows,
            families,
            flat_variables: FlatVariables::of(flat),
            dae: crate::dae_counts::DaeCounts::of(dae),
        }
    }

    /// From what a compile produced, when it reached DAE construction with its trace
    /// captured: `None` otherwise, so no caller draws a construction it does not have.
    pub fn from_compile(
        dae: Option<&dae::Dae>,
        flat: Option<&rumoca_ir_flat::Model>,
        steps: &[ConstructionStep],
    ) -> Option<Self> {
        let (dae, flat) = (dae?, flat?);
        if steps.is_empty() {
            return None;
        }
        Some(Self::build(dae, steps, flat))
    }

    /// The report's form: the summary, and each DAE equation's input.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "summary": self.summary(),
            "sources": self.sources.iter().enumerate().map(|(index, source)| match source {
                EquationSource::FlatEquation { row } => serde_json::json!({
                    "equation": index, "flat_equation": row,
                }),
                EquationSource::Binding { variable } => serde_json::json!({
                    "equation": index, "binding": variable,
                }),
                EquationSource::Unrecorded => serde_json::json!({ "equation": index }),
            }).collect::<Vec<_>>(),
        })
    }

    /// The DAE equations that came from one flat equation each.
    fn made_from_flat_equations(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| matches!(s, EquationSource::FlatEquation { .. }))
            .count()
    }

    /// The variables whose bindings became equations, in order, without repeats.
    pub fn bindings(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for s in &self.sources {
            if let EquationSource::Binding { variable } = s
                && !out.contains(&variable.as_str())
            {
                out.push(variable);
            }
        }
        out
    }

    /// **The transformation in a few sentences**, for the top of the DAE view: what
    /// Flatten gave, what DAE construction made of it, and where each part came from.
    /// Every count is read from the record; a part the record does not account for is
    /// said to be unrecorded.
    pub fn summary(&self) -> Vec<String> {
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let made = if self.families.is_empty() {
            plural(
                self.sources.len(),
                "continuous equation",
                "continuous equations",
            )
        } else {
            // A family is one owner standing for many scalar rows: give the rows too, so
            // "0 continuous equations" does not read as an empty system.
            format!(
                "{} and {} ({} in all)",
                plural(
                    self.sources.len(),
                    "continuous equation",
                    "continuous equations"
                ),
                plural(
                    self.families.len(),
                    "structured family",
                    "structured families"
                ),
                plural(self.dae.continuous_scalar_rows, "scalar row", "scalar rows"),
            )
        };
        let mut out = vec![format!(
            "Flatten gave DAE construction {}; it made {made} from them.",
            plural(self.flat_count, "equation", "equations"),
        )];
        let from_flat = self.made_from_flat_equations();
        if from_flat > 0 {
            // Both counts, rather than "one each": a flat row that lowered to several
            // equations would make that false.
            let rows: std::collections::BTreeSet<usize> = self
                .sources
                .iter()
                .filter_map(|s| match s {
                    EquationSource::FlatEquation { row } => Some(*row),
                    _ => None,
                })
                .collect();
            out.push(if rows.len() == from_flat {
                format!(
                    "{} came from flat equations, one each.",
                    plural(from_flat, "equation", "equations")
                )
            } else {
                format!(
                    "{} came from {}.",
                    plural(from_flat, "equation", "equations"),
                    plural(rows.len(), "flat equation", "flat equations")
                )
            });
        }
        let bindings = self.bindings();
        let from_bindings = self
            .sources
            .iter()
            .filter(|s| matches!(s, EquationSource::Binding { .. }))
            .count();
        if from_bindings > 0 {
            out.push(format!(
                "{} {} added from variable bindings ({}): Flatten keeps a binding such as \
                 `Real y = 2*x` on its variable, and DAE construction writes it out as an \
                 equation.",
                plural(from_bindings, "equation", "equations"),
                if from_bindings == 1 { "was" } else { "were" },
                bindings.join(", "),
            ));
        }
        for (rows, owners) in &self.families {
            // One place for the wording, and an empty range treated as uncounted rather
            // than underflowing `end - 1`.
            let stands_for = match rows {
                Some(r) if r.len() == 1 => format!("Flat equation {}", r.start),
                Some(r) if !r.is_empty() => {
                    format!("Flat equations {}\u{2013}{}", r.start, r.end - 1)
                }
                _ => "Flat equations Rumoca could not count".to_owned(),
            };
            out.push(format!(
                "{stands_for} became one structured family ({}), kept compact rather than as \
                 one equation per element.",
                plural(*owners, "continuous owner", "continuous owners"),
            ));
        }
        let elsewhere: Vec<String> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(row, fate)| match fate {
                RowFate::Continuous { .. } => None,
                RowFate::SetAside(RowExclusion::StructuredFamily) => None,
                other => Some(format!("{row} {}", fate_phrase(other))),
            })
            .collect();
        if !elsewhere.is_empty() {
            out.push(format!(
                "Flat equations that did not become continuous equations: {}.",
                elsewhere.join("; ")
            ));
        }
        out.push(self.variables_sentence());
        out.push(self.events_sentence());
        let unrecorded = self
            .sources
            .iter()
            .filter(|s| matches!(s, EquationSource::Unrecorded))
            .count();
        if unrecorded > 0 {
            out.push(format!(
                "{} {} no recorded input: DAE construction made {} outside the steps its \
                 trace records.",
                plural(unrecorded, "equation", "equations"),
                if unrecorded == 1 { "has" } else { "have" },
                if unrecorded == 1 { "it" } else { "them" },
            ));
        }
        out
    }

    /// **What DAE construction decided about the variables** — the step that makes the
    /// model a DAE. Flatten gives each variable only its declared variability; most carry
    /// none, so whether one is a state, an algebraic or discrete-valued is decided here.
    fn variables_sentence(&self) -> String {
        let f = self.flat_variables;
        let d = &self.dae;
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut given = vec![format!(
            "{} with no variability prefix",
            plural(f.none, "variable", "variables")
        )];
        for (n, one, many) in [
            (f.continuous, "declared continuous", "declared continuous"),
            (f.discrete, "declared discrete", "declared discrete"),
            (f.parameters, "parameter", "parameters"),
            (f.constants, "constant", "constants"),
        ] {
            if n > 0 {
                given.push(plural(n, one, many));
            }
        }
        let mut roles = Vec::new();
        if d.states > 0 {
            roles.push(format!(
                "{} (an equation takes {} derivative)",
                plural(d.states, "state", "states"),
                if d.states == 1 { "its" } else { "their" }
            ));
        }
        for (n, one, many) in [
            (d.algebraics, "algebraic", "algebraics"),
            (d.discrete_reals, "discrete Real", "discrete Reals"),
            (
                d.discrete_values,
                "discrete-valued variable",
                "discrete-valued variables",
            ),
            (d.parameters, "parameter", "parameters"),
            (d.constants, "constant", "constants"),
            (d.inputs, "input", "inputs"),
            (d.outputs, "output", "outputs"),
        ] {
            if n > 0 {
                roles.push(plural(n, one, many));
            }
        }
        format!(
            "Flatten gave {}: {}. DAE construction gave each a role: {}.",
            plural(f.total(), "variable", "variables"),
            given.join(", "),
            roles.join(", "),
        )
    }

    /// **The event structure DAE construction built** — what the solver will watch
    /// during integration and what it does when something happens. Rumoca's own names.
    fn events_sentence(&self) -> String {
        let d = &self.dae;
        let mut parts = Vec::new();
        for (n, one, many) in [
            (
                d.relations,
                "relation that can trigger a state event",
                "relations that can trigger a state event",
            ),
            (d.conditions, "condition", "conditions"),
            (
                d.roots,
                "root surface the solver monitors",
                "root surfaces the solver monitors",
            ),
            (d.time_events, "time event", "time events"),
            (d.event_actions, "event action", "event actions"),
        ] {
            if n > 0 {
                parts.push(format!("{n} {}", if n == 1 { one } else { many }));
            }
        }
        if parts.is_empty() {
            // Only what was counted: relations, conditions, roots, time events and event
            // actions. (Clocks and the rest are the Events tab's, which counts them.)
            "It built no relation, condition, root surface, time event or event action.".to_owned()
        } else {
            let reinit = if d.reinitializations > 0 {
                format!(
                    " ({} of the actions reinitialize a state)",
                    d.reinitializations
                )
            } else {
                String::new()
            };
            format!(
                "It built the event structure: {}{reinit}.",
                parts.join(", ")
            )
        }
    }

    /// One DAE equation's input, as a sentence (the flat equation's text is shown
    /// beside it by the view).
    pub fn origin_sentence(&self, equation: usize) -> String {
        match self.sources.get(equation) {
            Some(EquationSource::FlatEquation { row }) => {
                format!("Made from flat equation {row}:")
            }
            Some(EquationSource::Binding { variable }) => format!(
                "Added by DAE construction from the binding of `{variable}` (Flatten keeps \
                 a binding on its variable; it has no flat equation)."
            ),
            Some(EquationSource::Unrecorded) | None => {
                "No recorded input: DAE construction's trace does not say what this was made \
                 from."
                    .to_owned()
            }
        }
    }
}

/// What became of a flat equation, as a phrase completing "flat equation N …".
fn fate_phrase(fate: &RowFate) -> String {
    match fate {
        RowFate::Continuous { equations } => format!("became equation(s) {equations:?}"),
        RowFate::Routed { route } => match route {
            Some(RowRoute::DiscreteValue) => "is a discrete-value assignment, installed with \
                the model's discrete values when construction finishes"
                .to_owned(),
            Some(RowRoute::DiscreteElements) => "is an array equation over discrete-valued \
                elements, installed as one assignment per element when construction finishes"
                .to_owned(),
            Some(RowRoute::DiscreteReal) => "became a discrete Real equation".to_owned(),
            Some(RowRoute::ConsumedByDiscreteConnection) => {
                "is part of an aggregate discrete connection, lowered with its group".to_owned()
            }
            Some(RowRoute::MultiOutput) => {
                "is a multi-result equation, lowered per receiver into other systems".to_owned()
            }
            Some(RowRoute::Record) => {
                "is a record equation, lowered field by field into other systems".to_owned()
            }
            Some(RowRoute::Continuous) => {
                "was routed as continuous yet added no continuous equation".to_owned()
            }
            Some(RowRoute::Initialization) => "went to initialization".to_owned(),
            None => "added no continuous equation, and no route was recorded".to_owned(),
        },
        RowFate::SetAside(reason) => match reason {
            RowExclusion::StructuredFamily => "is part of a structured family".to_owned(),
            RowExclusion::ClockEquation => "defines a clock".to_owned(),
            RowExclusion::DerivedParameter => "defines a derived parameter".to_owned(),
            RowExclusion::InitializationSetAside => "was set aside for initialization".to_owned(),
        },
        RowFate::Unrecorded => "has no recorded step".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read the steps the real compile of a small model records, and check the view's
    /// two relations against what that model is known to contain. A real compile, not a
    /// fixture: the subject is Rumoca's record.
    #[test]
    fn the_view_relates_each_dae_equation_to_its_input() {
        let source = r#"
model ConstructionView
  Real x(start = 1.0, fixed = true);
  Real y = 2 * x;
  Boolean above;
equation
  der(x) = -x;
  above = x > 0.5;
end ConstructionView;
"#;
        let mut session = rumoca_compile::Session::new(rumoca_compile::SessionConfig::default());
        session
            .add_document("ConstructionView.mo", source)
            .expect("parses");
        rumoca_phase_dae::trace::start_capture();
        let compiled = session.compile_model("ConstructionView").expect("compiles");
        let steps = rumoca_phase_dae::trace::take_capture();
        let view = DaeConstruction::build(&compiled.dae, &steps, &compiled.flat);

        assert!(
            view.sources
                .iter()
                .all(|s| !matches!(s, EquationSource::Unrecorded)),
            "every DAE equation has a recorded input: {:?}",
            view.sources,
        );
        assert_eq!(view.bindings(), vec!["y"], "y's binding became an equation");
        assert!(
            view.rows
                .iter()
                .any(|fate| matches!(fate, RowFate::Continuous { .. })),
            "der(x) = -x became a continuous equation",
        );
        assert!(
            view.rows.iter().any(|fate| matches!(
                fate,
                RowFate::Routed {
                    route: Some(RowRoute::DiscreteValue)
                }
            )),
            "`above = x > 0.5` is a discrete-value assignment: {:?}",
            view.rows,
        );
        let summary = view.summary().join("\n");
        assert!(summary.contains("from variable bindings (y)"), "{summary}");
        assert!(summary.contains("discrete-value assignment"), "{summary}");
        assert!(
            summary.contains("1 state (an equation takes its derivative)"),
            "x is the one state: {summary}"
        );
        assert!(
            summary.contains("relation"),
            "x > 0.5 is a relation: {summary}"
        );
    }
}
