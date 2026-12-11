//! **What Structural found in the system Simplify left** — the Structural stage's
//! transformation (charter Decision 22), as aggregates over Rumoca's record of its first
//! analysis (Decision 21): what the unknowns are, how far a maximum matching got, and, when
//! it got all the way, how the equations sort into blocks.
//!
//! Read from the Structural stage's value (`worker::preparation`), which is the analysis
//! solve lowering ran first on the simplified system. Unmatched equations link back to the
//! DAE equation each descends from, through Simplify's recorded owner maps
//! (`crate::simplify_view::SimplifyView::dae_owner`), never by position.

use serde_json::{Value, json};

/// An equation a maximum matching left without an unknown of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmatched {
    /// Rumoca's `f_x[i]` reference in the analysed system.
    pub id: String,
    /// The equation, printed (the incidence row's text), or Rumoca's label.
    pub text: String,
    /// The DAE stage's owner it descends from, through Simplify's maps.
    pub dae_owner: Option<usize>,
}

/// What the Structural stage records about its analysis, read for the summary.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StructuralView {
    pub equations: usize,
    pub unknowns: usize,
    /// The unknowns that are derivatives of states (`der(x)`), by name.
    pub derivatives: Vec<String>,
    /// How many equations the maximum matching paired with an unknown.
    pub matched: usize,
    /// When the matching fell short: the equations and unknowns it left over.
    pub unmatched_equations: Vec<Unmatched>,
    pub unmatched_unknowns: Vec<String>,
    /// When it did not: the size of each block of the block-lower-triangular sort.
    pub block_sizes: Vec<usize>,
    /// Each block's kind, in Rumoca's word (`scalar`, `coupled`, `structured_scalar`),
    /// aligned with `block_sizes`.
    pub block_kinds: Vec<String>,
    pub coupled_blocks: usize,
    /// The kind and message of an error other than a singular system, if Structural
    /// reported one: the matching sentences do not apply then.
    pub other_error: Option<(String, String)>,
}

fn usize_of(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}

/// A link back from an equation to the DAE equation it descends from.
pub const DAE_LINK: &str = "\u{2190} in DAE";

/// The heading over a singular system's unmatched equations, on both surfaces.
pub const EQUATIONS_LEFT_OVER: &str = "The equations left over";
/// The heading over a singular system's unmatched unknowns, on both surfaces.
pub const UNKNOWNS_LEFT_OVER: &str = "The unknowns left over";

impl StructuralView {
    /// Build from the Structural stage's value; `simplify` supplies the maps back to the
    /// DAE. `None` when the stage carries no incidence (it did not run).
    pub fn build(
        structural: &Value,
        simplify: Option<&crate::simplify_view::SimplifyView>,
    ) -> Option<Self> {
        let incidence = structural.get("incidence")?;
        let names: Vec<String> = incidence["unknown_names"]
            .as_array()?
            .iter()
            .filter_map(|n| n.as_str().map(str::to_owned))
            .collect();
        let rows: Vec<&Value> = incidence["rows"].as_array()?.iter().collect();
        let text_of = |id: &str, label: &str| {
            rows.iter()
                .find(|r| r["id"] == id)
                .and_then(|r| r["equation_text"].as_str())
                .unwrap_or(label)
                .to_owned()
        };
        // **The owner Rumoca recorded for the row, not the row's number.** This parsed
        // `k` out of `f_x[k]` and used it as an owner ordinal, which a row is not once
        // a structured family or array residual owns several rows: the back-link would
        // have selected a different DAE equation. Since 2026-12-09 each captured row
        // carries `owner`, from Rumoca's own row → owner mapping during the run.
        let owner_of = |id: &str| -> Option<usize> {
            rows.iter()
                .find(|r| r["id"] == id)?
                .get("owner")?
                .as_u64()
                .map(|n| n as usize)
        };
        let mut view = StructuralView {
            equations: rows.len(),
            unknowns: names.len(),
            derivatives: names
                .iter()
                .filter(|n| n.starts_with("der("))
                .cloned()
                .collect(),
            ..Default::default()
        };
        if let Some(error) = structural.get("error").filter(|e| e["kind"] == "singular") {
            view.matched = usize_of(&error["n_matched"]);
            let labels = error["unmatched_equations"].as_array();
            for (k, id) in error["unmatched_equation_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let id = id.as_str().unwrap_or_default().to_owned();
                let label = labels
                    .and_then(|l| l.get(k))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                view.unmatched_equations.push(Unmatched {
                    text: text_of(&id, label),
                    dae_owner: owner_of(&id).and_then(|o| simplify?.dae_owner(o)),
                    id,
                });
            }
            view.unmatched_unknowns = error["unmatched_unknowns"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n.as_str().map(str::to_owned))
                .collect();
        } else if let Some(error) = structural.get("error").filter(|e| !e.is_null()) {
            view.other_error = Some((
                error["kind"].as_str().unwrap_or("?").to_owned(),
                error["message"].as_str().unwrap_or_default().to_owned(),
            ));
        } else {
            view.matched = structural["matching"].as_array().map_or(0, Vec::len);
            view.block_kinds = structural["blocks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|b| b["kind"].as_str().unwrap_or("?").to_owned())
                .collect();
            view.block_sizes = structural["blocks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|b| usize_of(&b["size"]))
                .collect();
            view.coupled_blocks = usize_of(&structural["coupled_block_count"]);
        }
        Some(view)
    }

    /// The block-lower-triangular order, by block kind: single equations solved one after
    /// another, coupled blocks (algebraic loops), and structured families Rumoca keeps
    /// compact.
    fn blocks_sentence(&self, plural: impl Fn(usize, &str, &str) -> String) -> String {
        let of_kind = |kind: &str| -> Vec<usize> {
            self.block_kinds
                .iter()
                .zip(&self.block_sizes)
                .filter(|(k, _)| k.as_str() == kind)
                .map(|(_, n)| *n)
                .collect()
        };
        let scalar = of_kind("scalar");
        let coupled = of_kind("coupled");
        let structured = of_kind("structured_scalar");
        let known = scalar.len() + coupled.len() + structured.len();
        let mut parts = Vec::new();
        if !scalar.is_empty() {
            parts.push(format!(
                "{} solved for its own unknown, one after another",
                plural(scalar.len(), "single equation", "single equations")
            ));
        }
        if !coupled.is_empty() {
            parts.push(format!(
                "{} (equations that must be solved together, an algebraic loop), the largest \
                 of {}",
                plural(coupled.len(), "coupled block", "coupled blocks"),
                plural(
                    coupled.iter().copied().max().unwrap_or(0),
                    "equation",
                    "equations"
                ),
            ));
        }
        if !structured.is_empty() {
            parts.push(format!(
                "{} that Rumoca keeps compact as one family ({})",
                plural(structured.len(), "structured block", "structured blocks"),
                structured
                    .iter()
                    .map(|n| plural(*n, "equation", "equations"))
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }
        if known < self.block_sizes.len() {
            parts.push(format!(
                "{} of a kind this summary does not know",
                plural(self.block_sizes.len() - known, "block", "blocks")
            ));
        }
        format!(
            "Sorting it into block-lower-triangular order gave {}: {}.",
            plural(self.block_sizes.len(), "block", "blocks"),
            parts.join("; ")
        )
    }

    /// **What Structural found, in a few sentences**, every count read from the record.
    pub fn summary(&self) -> Vec<String> {
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut out = Vec::new();
        let k = self.derivatives.len();
        let mut first = format!(
            "Structural analysed the system Simplify left: {} in {}.",
            plural(self.equations, "equation", "equations"),
            plural(self.unknowns, "unknown", "unknowns"),
        );
        if k > 0 {
            let others = self.unknowns.saturating_sub(k);
            first.push_str(&format!(
                " The unknowns are {}the derivatives of {} ({}): during integration a \
                 state's value is known at each instant, and the equations must determine \
                 its derivative.",
                if others == 0 {
                    String::new()
                } else {
                    format!(
                        "{} and ",
                        plural(others, "other variable", "other variables")
                    )
                },
                plural(k, "state", "states"),
                self.derivatives.join(", "),
            ));
        }
        out.push(first);
        if let Some((kind, message)) = &self.other_error {
            out.push(format!(
                "Structural stopped with an error ({kind}){}: no matching or block order is \
                 recorded.",
                if message.is_empty() {
                    String::new()
                } else {
                    format!(": {message}")
                }
            ));
        } else if self.unmatched_equations.is_empty() && self.matched == self.equations {
            out.push(format!(
                "A maximum matching paired every equation with an unknown of its own ({} of \
                 {}), so the system can be sorted.",
                self.matched, self.equations
            ));
            if !self.block_sizes.is_empty() {
                out.push(self.blocks_sentence(plural));
            }
        } else if self.unmatched_equations.is_empty() {
            out.push(format!(
                "A maximum matching paired {} of the {} equations with an unknown of its own.",
                self.matched, self.equations
            ));
        } else {
            let d = self.unmatched_equations.len();
            out.push(format!(
                "A maximum matching paired {} of the {} equations with an unknown of its \
                 own; {} and {} were left over. So the system is structurally singular: no \
                 way exists to give every equation its own unknown.",
                self.matched,
                self.equations,
                plural(d, "equation", "equations"),
                plural(self.unmatched_unknowns.len(), "unknown", "unknowns"),
            ));
            out.push(format!(
                "The number left over ({d}) is fixed by the system's structure; which \
                 equations are left over depends on the order the matching tried, so the \
                 ones below are where this search stopped, not a unique set of culprits."
            ));
        }
        out
    }

    /// The report's form.
    pub fn to_json(&self) -> Value {
        json!({
            "summary": self.summary(),
            "equations_heading": EQUATIONS_LEFT_OVER,
            "unknowns_heading": UNKNOWNS_LEFT_OVER,
            "unmatched_equations": self.unmatched_equations.iter().map(|u| json!({
                "id": u.id, "text": u.text, "dae_owner": u.dae_owner,
            })).collect::<Vec<_>>(),
            "unmatched_unknowns": self.unmatched_unknowns,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn singular() -> Value {
        json!({
            "incidence": {
                "unknown_names": ["der(x)", "y", "z"],
                // Rows 0 and 1 are one two-row owner (an array residual), so row 2
                // is owner 1: its number is not its owner, which is what the
                // back-link must not confuse.
                "rows": [
                    { "id": "f_x[0]", "unknowns": [0], "equation_text": "0 = der(x) + x", "owner": 0 },
                    { "id": "f_x[1]", "unknowns": [1], "equation_text": "0 = y - x", "owner": 0 },
                    { "id": "f_x[2]", "unknowns": [1], "equation_text": "0 = y - 2*x", "owner": 1 },
                ],
            },
            "error": {
                "kind": "singular", "n_matched": 2,
                "unmatched_equations": ["f_x[2] (y = 2*x)"],
                "unmatched_equation_ids": ["f_x[2]"],
                "unmatched_unknowns": ["z"],
            },
        })
    }

    /// **A singular system says how far the matching got, what was left over, and that
    /// which equations are left over is not unique**; an unmatched equation leads back to
    /// its DAE equation through Simplify's recorded map.
    #[test]
    fn a_singular_system_says_what_was_left_over() {
        // Simplify's owner 1 descends from the DAE's owner 2.
        let simplify = crate::simplify_view::SimplifyView {
            to_dae: Some(vec![0, 2]),
            ..Default::default()
        };
        let view = StructuralView::build(&singular(), Some(&simplify)).unwrap();
        assert_eq!(view.derivatives, vec!["der(x)".to_owned()]);
        assert_eq!(view.unmatched_equations[0].text, "0 = y - 2*x");
        assert_eq!(
            view.unmatched_equations[0].dae_owner,
            Some(2),
            "row f_x[2] is owner 1, which leads to the DAE's owner 2; reading the row \
             number as an owner would find no owner 2 at all",
        );
        let summary = view.summary().join("\n");
        assert!(summary.contains("3 equations in 3 unknowns"), "{summary}");
        assert!(
            summary.contains("the derivatives of 1 state (der(x))"),
            "{summary}"
        );
        assert!(summary.contains("paired 2 of the 3 equations"), "{summary}");
        assert!(
            summary.contains("not a unique set of culprits"),
            "{summary}"
        );

        let without = StructuralView::build(&singular(), None).unwrap();
        assert_eq!(
            without.unmatched_equations[0].dae_owner, None,
            "no Simplify record, no way back"
        );
    }

    /// **A sortable system says how it sorts**: every equation matched, and the blocks.
    #[test]
    fn a_sortable_system_says_how_it_sorts() {
        let value = json!({
            "incidence": { "unknown_names": ["a", "b", "c"], "rows": [{"id": "f_x[0]"}, {"id": "f_x[1]"}, {"id": "f_x[2]"}] },
            "matching": [{}, {}, {}],
            "blocks": [{ "kind": "scalar", "size": 1 }, { "kind": "coupled", "size": 2 }],
            "coupled_block_count": 1,
        });
        let summary = StructuralView::build(&value, None)
            .unwrap()
            .summary()
            .join("\n");
        assert!(
            summary.contains("every equation with an unknown of its own (3 of 3)"),
            "{summary}"
        );
        assert!(
            summary.contains("gave 2 blocks: 1 single equation solved for its own unknown, one after another; 1 coupled block"),
            "{summary}"
        );
        assert!(summary.contains("the largest of 2 equations"), "{summary}");
    }
}
