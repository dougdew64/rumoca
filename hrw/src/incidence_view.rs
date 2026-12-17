//! Incidence-matrix custom-painter view.
//!
//! ## What is an incidence matrix?
//!
//! An **incidence matrix** (also called a bipartite adjacency matrix) represents
//! which equations reference which unknowns. It is the fundamental input to
//! structural analysis: before the compiler can determine a solve order (the BLT
//! form), it must know which variables appear in which equations.
//!
//! In this matrix:
//! - **Rows** = equations (e.g., `der(x) = v`, `der(v) = F/m`)
//! - **Columns** = unknowns (e.g., `x`, `v`, `F`)
//! - A **filled cell** at (row, col) means that equation references that unknown
//! - An **empty cell** means no reference
//!
//! The matrix is typically very **sparse** (most equations reference only a few
//! of the system's unknowns), which is why we store it in sparse row format
//! rather than a dense 2D array.
//!
//! The incidence matrix is the input to the **maximum matching** algorithm
//! (Hopcroft-Karp), which pairs each equation with one unknown it can determine.
//! The matching result feeds into the BLT decomposition shown in the spy-plot.
//!
//! ## History
//!
//! This view was deferred during pass one because `build_incidence` was
//! `pub(crate)` in Rumoca — inaccessible from outside the crate. Now that HRW
//! lives inside the Rumoca workspace, the function was widened to `pub`. Since
//! 2026-11-26 the Structural tab's incidence is the one solve lowering's real
//! preparation built, captured there (`worker::preparation`); HRW builds none.
//!
//! ## Interaction
//!
//! - **Hover** a cell to see the equation name (row) and unknown name (column),
//!   plus whether the cell is filled or empty.
//! - **Click** a cell to capture that equation's incidence row for Claude.
//! - Crosshair bands highlight the hovered row and column.
//! - Axis labels appear when zoomed in enough (zoom >= 16).

use serde_json::Value;

use crate::str_vec_checked;

/// A parsed incidence matrix ready for rendering, with matching and BLT overlays.
///
/// Constructed from the structural report JSON. Like `spyplot::Plot`, this
/// struct owns all its data (no lifetime dependency on the JSON), so the
/// borrow on the app state is released after construction.
pub struct IncidenceMatrix {
    /// **What the report contained that this parser could not resolve.**
    ///
    /// Added by the 2026-08-04 sweep, which found three silent-loss sites here — the
    /// most consequential in HRW, because this matrix is the object the matching and
    /// BLT labs teach on:
    ///
    /// 1. A non-numeric entry in a row's `unknowns` **dropped a column**, so the
    ///    matrix would show an equation not depending on a variable it depends on.
    /// 2. A BLT block whose member names did not resolve **lost those members and was
    ///    still displayed**, so a four-equation coupled block could render as a
    ///    one-equation block — a decomposition that is simply wrong.
    /// 3. An unresolved matching pair was skipped, and `n_matched` **is the
    ///    structural rank** (`caption` reports rank deficiency from it). A dropped
    ///    pair makes a fully-matched system look singular, which is the single
    ///    conclusion the matching curriculum turns on.
    ///
    /// None of these could have been caught downstream: every one produces a
    /// well-formed matrix that is quietly a different matrix.
    problems: Vec<String>,
    // Dimensions: n_eq equations (rows) x n_var unknowns (columns).
    n_eq: usize,
    n_var: usize,
    // Equation identifiers for matching/BLT overlay lookups (e.g. `f_x[0]`).
    /// The bare cross-pane identity per row (`f_x[4]`), from the report's `id`.
    equation_ids: Vec<String>,
    equation_names: Vec<String>,
    // Pretty-printed equation text for display (e.g. `der(w) - tau / J`).
    // Falls back to equation_names when unavailable.
    equation_texts: Vec<String>,
    unknown_names: Vec<String>,
    // Sparse row storage (CSR-like): `rows[i]` is a sorted list of column
    // indices where equation i has a non-zero entry. Sorted so we can use
    // binary search for O(log n) hit-testing in `cell_at`.
    rows: Vec<Vec<usize>>,
    // --- Matching overlay ---
    // For each equation row, the column index of the matched unknown (the
    // transversal). `None` if the equation is unmatched (rank deficiency).
    matched_col: Vec<Option<usize>>,
    // Total number of matched pairs (= structural rank).
    n_matched: usize,
    // --- BLT block boundaries ---
    // Each entry is (start_row, start_col, size) in the matched ordering.
    // These outline the diagonal blocks on the incidence matrix.
    blt_blocks: Vec<BltOverlay>,
}

/// The hover text's headings, shared by the window's hover text and the report's.
const TIP_FILLED: &str = "incidence entry (equation references this unknown)";
const TIP_EMPTY: &str = "empty (no reference)";
pub(crate) const TIP_ROW: &str = "equation (row)";
pub(crate) const TIP_COL: &str = "unknown (col)";

struct BltOverlay {
    // Block position in equation/unknown index space. These are indices into
    // the matched ordering — the block covers equations [eq_start..eq_start+size)
    // and unknowns [var_start..var_start+size). For the overlay to align with
    // the incidence matrix, we map equation/unknown *names* from the blocks
    // array back to their row/column indices in the incidence matrix.
    eq_indices: Vec<usize>,
    var_indices: Vec<usize>,
    coupled: bool,
}

impl IncidenceMatrix {
    /// Parse the incidence data from a structural report JSON.
    ///
    /// The report contains an `incidence` object with `n_eq`, `n_var`,
    /// `unknown_names`, and `rows` (each row has an `equation` name and
    /// a list of `unknowns` column indices). Returns `None` if the data
    /// is missing or malformed (defensive parsing throughout).
    pub fn from_report(report: &Value) -> Option<IncidenceMatrix> {
        let inc = report.get("incidence")?;
        let n_eq = inc.get("n_eq")?.as_u64()? as usize;
        let n_var = inc.get("n_var")?.as_u64()? as usize;
        if n_eq == 0 || n_var == 0 {
            return None;
        }

        // A name that is not a string makes the matrix unreadable: no matrix, rather
        // than one whose columns are misnamed.
        let (unknown_names, unreadable) =
            str_vec_checked(inc.get("unknown_names"), "unknown_names");
        if unreadable.is_some() || unknown_names.len() != n_var {
            return None;
        }

        let rows_json = inc.get("rows")?.as_array()?;
        if rows_json.len() != n_eq {
            return None;
        }

        let mut problems: Vec<String> = Vec::new();
        let mut equation_ids = Vec::with_capacity(n_eq);
        let mut equation_names = Vec::with_capacity(n_eq);
        let mut equation_texts = Vec::with_capacity(n_eq);
        let mut rows = Vec::with_capacity(n_eq);
        for (row_i, r) in rows_json.iter().enumerate() {
            // **A nameless row gets a name unique to it, not the empty string.**
            //
            // `eq_index` below is a `name -> row` map. Two rows both named `""`
            // collide, so the second silently overwrites the first — and then a
            // matching entry whose own equation name is missing (also `""`) resolves
            // to whichever row won, **attaching a matched pair to the wrong
            // equation**. The picture stays well-formed and is about a different
            // system. Found by the 2026-08-04 sweep.
            let eq_name = match r.get("equation").and_then(Value::as_str) {
                Some(n) => n.to_owned(),
                None => {
                    problems.push(format!(
                        "row {row_i} has no equation name \u{2014} it cannot be matched \
                         or placed in a BLT block by name"
                    ));
                    format!("(row {row_i}: unnamed)")
                }
            };
            let eq_text = r
                .get("equation_text")
                .and_then(Value::as_str)
                .unwrap_or(eq_name.as_str())
                .to_owned();
            // **The report's own `id` when it has one.** The bare reference is the
            // cross-pane identity, and taking it from the writer is exact where
            // splitting its label was merely reliable. Falls back to the split for a
            // trace written before `id` existed, so committed notebooks stay readable.
            let eq_id = r.get("id").and_then(Value::as_str).map_or_else(
                || crate::equation_id_from_label(&eq_name).to_owned(),
                str::to_owned,
            );
            equation_ids.push(eq_id);
            equation_names.push(eq_name);
            equation_texts.push(eq_text);
            // **A dropped column is a different sparsity pattern.** This was
            // `filter_map(|v| v.as_u64())`, so a non-numeric entry silently removed a
            // dependency — the equation would appear not to involve a variable it
            // does, and every structural conclusion drawn from the picture would be
            // drawn from the wrong matrix.
            let mut cols: Vec<usize> = Vec::new();
            if let Some(a) = r.get("unknowns").and_then(Value::as_array) {
                let mut bad = 0usize;
                for v in a {
                    match v.as_u64() {
                        Some(x) => cols.push(x as usize),
                        None => bad += 1,
                    }
                }
                if bad > 0 {
                    problems.push(format!(
                        "row {row_i}: {bad} of {} column index(es) were not numbers \u{2014} \
                         those dependencies are missing from the matrix",
                        a.len(),
                    ));
                }
            }
            cols.sort_unstable();
            rows.push(cols);
        }

        // Build name → index lookups (used by both matching + BLT parsing).
        let eq_index: std::collections::HashMap<&str, usize> = equation_names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), i))
            .collect();
        let var_index: std::collections::HashMap<&str, usize> = unknown_names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), i))
            .collect();

        // --- Parse matching overlay ---
        let mut matched_col = vec![None; n_eq];
        let mut n_matched = 0;
        if let Some(matching) = report.get("matching").and_then(Value::as_array) {
            for m in matching {
                // The other half of the `""` collision above: a matching entry with
                // no equation name used to look up `""` and find whichever unnamed
                // row had last written that key. A name that cannot collide with a
                // real one resolves to nothing instead, and the `else` below reports
                // the pair as unapplied rather than applying it to a guess.
                let eq_name = m
                    .get("equation")
                    .and_then(Value::as_str)
                    .unwrap_or("(unnamed)");
                let var_name = m
                    .get("unknown")
                    .and_then(Value::as_str)
                    .unwrap_or("(unnamed)");
                if let (Some(&r), Some(&c)) = (eq_index.get(eq_name), var_index.get(var_name)) {
                    matched_col[r] = Some(c);
                    n_matched += 1;
                } else {
                    // **`n_matched` IS the structural rank** — `caption` reports rank
                    // deficiency by comparing it against `min(n_eq, n_var)`. A pair
                    // skipped here therefore makes a fully-matched system read as
                    // singular, which is the one conclusion the matching curriculum
                    // turns on. Silently skipping was the behaviour until 2026-08-04.
                    problems.push(format!(
                        "the matching pairs `{eq_name}` with `{var_name}`, and \
                         {} is not in this matrix \u{2014} the pair is missing, so the \
                         structural rank shown below is too low",
                        if eq_index.contains_key(eq_name) {
                            "the unknown"
                        } else {
                            "the equation"
                        },
                    ));
                }
            }
        }

        // --- Parse BLT block boundaries ---
        let mut blt_blocks = Vec::new();
        if let Some(blocks) = report.get("blocks").and_then(Value::as_array) {
            for b in blocks {
                // **A structured family is several blocks in one report entry.**
                //
                // Rumoca reports a regular equation family compactly — "whose rows
                // are each their own scalar block" (`BlockReport::StructuredScalar`)
                // — naming no equation and no unknown, only the incidence rows it
                // covers (`first_row`, `row_count`). This reader knew `coupled` and
                // the `equation`/`unknown` pair of a scalar block, so a family read as
                // a block naming `""` and `""`: dropped, and reported as a matrix
                // INCOMPLETE through HRW's fault. Found 2026-12-09 on
                // CartesianPendulum's prepared system, whose rows 9–10 are one.
                //
                // Each covered row is drawn as its own single block with the unknown
                // the matching gave it, which is what Rumoca says the family is.
                if b.get("kind").and_then(Value::as_str) == Some("structured_scalar") {
                    let range = b
                        .get("first_row")
                        .and_then(Value::as_u64)
                        .zip(b.get("row_count").and_then(Value::as_u64));
                    let Some((first, count)) = range else {
                        problems.push(
                            "a structured family's BLT block carries no row range \
                             (`first_row`/`row_count`), so its rows cannot be placed \u{2014} \
                             it is not drawn"
                                .to_owned(),
                        );
                        continue;
                    };
                    for row in first as usize..(first + count) as usize {
                        match matched_col.get(row).copied().flatten() {
                            Some(col) => blt_blocks.push(BltOverlay {
                                eq_indices: vec![row],
                                var_indices: vec![col],
                                coupled: false,
                            }),
                            None => problems.push(format!(
                                "a structured family's BLT block covers row {row}, which \
                                 has no matched unknown in this matrix \u{2014} that row's \
                                 block is not drawn"
                            )),
                        }
                    }
                    continue;
                }
                let coupled = b.get("kind").and_then(Value::as_str) == Some("coupled");
                let (eq_names, var_names) = if coupled {
                    // Checked: a member that is not a name would otherwise vanish before
                    // the size check below could see it was ever there.
                    let (eqs, p1) = str_vec_checked(b.get("equations"), "equations");
                    let (uns, p2) = str_vec_checked(b.get("unknowns"), "unknowns");
                    for p in [p1, p2].into_iter().flatten() {
                        problems.push(format!(
                            "a coupled BLT block: {p} \u{2014} it is drawn without them, \
                             so its size is understated"
                        ));
                    }
                    (eqs, uns)
                } else {
                    let eq = b
                        .get("equation")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let un = b
                        .get("unknown")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    (vec![eq], vec![un])
                };
                let eq_indices: Vec<usize> = eq_names
                    .iter()
                    .filter_map(|n| eq_index.get(n.as_str()).copied())
                    .collect();
                let var_indices: Vec<usize> = var_names
                    .iter()
                    .filter_map(|n| var_index.get(n.as_str()).copied())
                    .collect();
                // **A block that lost members is a wrong block, not a smaller one.**
                //
                // The `filter_map`s above drop any member whose name is not in this
                // matrix, and the push below only required *one* survivor — so a
                // four-equation coupled block could be drawn as a one-equation block,
                // which is a decomposition the compiler never produced. Same family
                // as the fabricated BLT tabs Doug found on 2026-08-04, arriving by a
                // different route.
                //
                // Still drawn rather than suppressed: a block with real members
                // carries real information, and hiding it would trade one silent loss
                // for another. What changes is that the loss is now stated.
                if eq_indices.len() != eq_names.len() || var_indices.len() != var_names.len() {
                    problems.push(format!(
                        "a {} BLT block names {} equation(s) and {} unknown(s), of which \
                         {} and {} are in this matrix \u{2014} it is drawn below with the \
                         members that resolved, so its size is understated",
                        if coupled { "coupled" } else { "single" },
                        eq_names.len(),
                        var_names.len(),
                        eq_indices.len(),
                        var_indices.len(),
                    ));
                }
                if !eq_indices.is_empty() && !var_indices.is_empty() {
                    blt_blocks.push(BltOverlay {
                        eq_indices,
                        var_indices,
                        coupled,
                    });
                }
            }
        }

        Some(IncidenceMatrix {
            problems,
            n_eq,
            n_var,
            equation_ids,
            equation_names,
            equation_texts,
            unknown_names,
            rows,
            matched_col,
            n_matched,
            blt_blocks,
        })
    }

    /// The matrix as the bridge publishes it — **the painter's input, serialized.**
    ///
    /// # Why this one, second
    ///
    /// The equation sheet was first because Doug was standing in front of it. This is
    /// second because it is **the pane nothing else can reach**: a custom `Painter` view
    /// was invisible to `egui_kittest`'s accessibility tree (in the egui window, deleted
    /// 2026-12-11; the GPUI window's tests find elements by name and cannot read a
    /// painted cell either), so before this the only way to know what the incidence
    /// matrix showed was for Doug to describe it. It is also
    /// the object `matching.md`, `blt-ordering.md` and `tearing.md` all teach on.
    ///
    /// # Rows, not cells
    ///
    /// The sparse row storage is published as-is — `rows[i]` is the sorted column indices
    /// where equation *i* has an entry. That is exactly what `draw_matrix` runs, so it is
    /// the pane's content rather than a rendering of it. A dense grid would be a
    /// *different* representation and would need its own correctness argument.
    ///
    /// # Identity
    ///
    /// Equations carry `f_x[N]` and unknowns their flat names, the same keys the equation
    /// sheet and the structural report use — so *"this equation"* means one object across
    /// all three panes.
    ///
    /// **`problems` is published too, and deliberately first.** It is what the parser
    /// could not resolve, and a matrix with unresolved entries is *quietly a different
    /// matrix* — publishing the content without it would hand Claude a well-formed lie.
    #[must_use]
    pub fn to_bridge_json(&self) -> serde_json::Value {
        let equations: Vec<serde_json::Value> = (0..self.n_eq)
            .map(|i| {
                let label = self.equation_names.get(i).map(String::as_str).unwrap_or("");
                serde_json::json!({
                    // **The bare `f_x[N]`, not the full label.** The structural report
                    // names equations `"f_x[0] (equation from src)"` while the equation
                    // sheet publishes `"f_x[0]"`, so publishing the label raw meant the
                    // two panes gave the *same* equation *different* ids — and every
                    // cross-pane "this equation" resolved to nothing. Found by the
                    // 2026-08-15 sweep, by the test written for exactly this promise.
                    "id": self.equation_ids.get(i).map(String::as_str).unwrap_or(label),
                    // The report's own wording, kept because it carries the origin and
                    // is what a lab quoting the structural report will have copied.
                    "label": label,
                    "text": self.equation_texts.get(i),
                    "unknown_columns": self.rows.get(i),
                    "matched_column": self.matched_col.get(i).copied().flatten(),
                })
            })
            .collect();

        serde_json::json!({
            "problems": self.problems,
            "n_equations": self.n_eq,
            "n_unknowns": self.n_var,
            "n_matched": self.n_matched,
            "structurally_singular": self.n_matched < self.n_eq,
            "caption": self.caption(),
            "unknowns": self.unknown_names,
            "equations": equations,
            "blt_blocks": self
                .blt_blocks
                .iter()
                .map(|b| serde_json::json!({
                    "equations": b.eq_indices,
                    "unknowns": b.var_indices,
                    "coupled": b.coupled,
                }))
                .collect::<Vec<_>>(),
        })
    }

    /// **The report's form** (Decision 20): the matrix as [`Self::to_bridge_json`]
    /// publishes it, plus what the page draws that the bridge does not need — the axis
    /// labels truncated, the caption without the hover-and-click hint, the hover text's
    /// headings, and for each followable name the column highlighted when it is followed
    /// (`Self::column_index`'s rule). The GPUI window draws the matrix from this too
    /// (`hrw/gpui/src/views/matrix.rs`).
    pub fn to_report_json(&self, followable: &[String]) -> serde_json::Value {
        let mut out = self.to_bridge_json();
        out["caption"] = serde_json::json!(self.caption_text());
        out["cols"] = serde_json::json!(
            self.unknown_names
                .iter()
                .map(|u| crate::truncate_label(u, 20))
                .collect::<Vec<_>>()
        );
        out["rows"] = serde_json::json!(
            self.equation_texts
                .iter()
                .map(|e| crate::truncate_label(e, 30))
                .collect::<Vec<_>>()
        );
        out["tip"] = serde_json::json!({
            "filled": TIP_FILLED, "empty": TIP_EMPTY, "row": TIP_ROW, "col": TIP_COL,
        });
        out["follow"] = serde_json::Value::Object(
            followable
                .iter()
                .filter_map(|name| {
                    self.column_index(name)
                        .map(|c| (name.clone(), serde_json::json!(c)))
                })
                .collect(),
        );
        out
    }

    /// What the parser could not resolve — empty when the report read cleanly.
    ///
    /// **Rendered by the caller, above the matrix**, because every entry here means
    /// the picture below is not the compiler's picture. See the field's docs for the
    /// three ways that used to happen silently.
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// One-line summary shown above the canvas.
    ///
    /// **Leads with a warning when anything failed to resolve.** The rank it reports
    /// is computed from `n_matched`, which a dropped matching pair understates — so
    /// on a report this parser could not fully read, the deficiency shown here may be
    /// HRW's and not the model's, and saying "rank deficient" without that caveat is
    /// the exact false conclusion the sweep was looking for.
    pub fn caption(&self) -> String {
        format!(
            "{} \u{2014} hover a cell to inspect, click to capture",
            self.caption_text()
        )
    }

    /// The caption without [`Self::caption`]'s hover-and-click hint, which the report
    /// words for its own click.
    pub fn caption_text(&self) -> String {
        let nnz: usize = self.rows.iter().map(|r| r.len()).sum();
        let total = self.n_eq * self.n_var;
        let density = if total > 0 {
            (nnz as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let rank_info = if self.n_matched < self.n_eq.min(self.n_var) {
            let deficiency = self.n_eq.min(self.n_var) - self.n_matched;
            format!(
                " · {}/{} matched (rank deficiency {})",
                self.n_matched,
                self.n_eq.min(self.n_var),
                deficiency
            )
        } else {
            format!(
                " · {}/{} matched (full rank)",
                self.n_matched,
                self.n_eq.min(self.n_var)
            )
        };
        let caveat = if self.problems.is_empty() {
            String::new()
        } else {
            format!(
                " \u{26a0} {} part(s) of the report could not be read, so this matrix \
                 is INCOMPLETE and the rank above may be HRW's fault rather than the \
                 model's \u{2014}",
                self.problems.len(),
            )
        };
        format!(
            "{}\u{00d7}{} incidence \u{00b7} {} non-zeros ({:.1}% dense){}{}",
            self.n_eq, self.n_var, nnz, density, rank_info, caveat,
        )
    }

    pub fn n_eq(&self) -> usize {
        self.n_eq
    }
    pub fn n_var(&self) -> usize {
        self.n_var
    }
    pub fn equation_names(&self) -> &[String] {
        &self.equation_names
    }
    pub fn equation_texts(&self) -> &[String] {
        &self.equation_texts
    }
    pub fn unknown_names(&self) -> &[String] {
        &self.unknown_names
    }
    pub fn rows(&self) -> &[Vec<usize>] {
        &self.rows
    }

    /// Draw the incidence matrix and handle hover/click interaction.
    ///
    /// Uses the shared `Canvas` for pan/zoom. The rendering has several
    /// level-of-detail tiers:
    /// - Always: filled cells (the actual incidence entries)
    /// - zoom >= 6: grid lines between cells
    /// - zoom >= 16: axis labels (equation names on left, unknown names on top)
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.unknown_names
            .iter()
            .position(|n| crate::identifier_index::same_variable(n, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_report() -> Value {
        json!({
            "blocks": [],
            "incidence": {
                "n_eq": 3,
                "n_var": 3,
                "unknown_names": ["der(x)", "y", "z"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [1, 2] },
                    { "equation": "f_x[2]", "unknowns": [0, 2] },
                ],
            }
        })
    }

    #[test]
    fn each_row_holds_the_unknowns_it_mentions() {
        let mat = IncidenceMatrix::from_report(&sample_report()).expect("matrix");
        assert_eq!(mat.n_eq, 3);
        assert_eq!(mat.n_var, 3);

        assert!(mat.rows[0].contains(&0));
        assert!(mat.rows[0].contains(&1));
        assert!(!mat.rows[0].contains(&2));

        assert!(!mat.rows[1].contains(&0));
        assert!(mat.rows[1].contains(&1));
        assert!(mat.rows[1].contains(&2));

        assert!(mat.rows[2].contains(&0));
        assert!(!mat.rows[2].contains(&1));
        assert!(mat.rows[2].contains(&2));
    }

    #[test]
    fn empty_incidence_returns_none() {
        assert!(IncidenceMatrix::from_report(&json!({})).is_none());
        assert!(
            IncidenceMatrix::from_report(
                &json!({ "incidence": { "n_eq": 0, "n_var": 0, "unknown_names": [], "rows": [] } })
            )
            .is_none()
        );
    }

    fn report_with_matching() -> Value {
        json!({
            "matching": [
                { "equation": "f_x[0]", "unknown": "der(x)" },
                { "equation": "f_x[1]", "unknown": "y" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 3,
                "n_var": 3,
                "unknown_names": ["der(x)", "y", "z"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [1, 2] },
                    { "equation": "f_x[2]", "unknowns": [0, 2] },
                ],
            }
        })
    }

    #[test]
    fn matching_overlay_resolves_names_to_indices() {
        let mat = IncidenceMatrix::from_report(&report_with_matching()).unwrap();
        assert_eq!(mat.n_matched, 2);
        assert_eq!(mat.matched_col[0], Some(0)); // f_x[0] -> der(x) = col 0
        assert_eq!(mat.matched_col[1], Some(1)); // f_x[1] -> y = col 1
        assert_eq!(mat.matched_col[2], None); // f_x[2] unmatched
    }

    /// **A structured family's BLT block is read, not dropped.** Rumoca reports a
    /// regular family compactly, by the rows it covers and with no names; this reader
    /// used to treat it as a scalar block named `""`, drop it, and call the matrix
    /// INCOMPLETE (CartesianPendulum's prepared system, 2026-12-09). Each covered row
    /// is its own single block, with the unknown the matching gave it.
    #[test]
    fn a_structured_family_block_is_one_single_block_per_row() {
        let mut report = report_with_matching();
        report["matching"] = json!([
            { "equation": "f_x[0]", "unknown": "der(x)" },
            { "equation": "f_x[1]", "unknown": "y" },
            { "equation": "f_x[2]", "unknown": "z" },
        ]);
        report["blocks"] = json!([
            { "kind": "structured_scalar", "size": 2, "origin": "f_x[0] (der(x[i]) = -x[i])",
              "point_count": 2, "equations_per_point": 1, "first_row": 0, "row_count": 2 },
            { "kind": "scalar", "size": 1, "equation": "f_x[2]", "id": "f_x[2]", "unknown": "z" },
        ]);
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert!(mat.problems.is_empty(), "read cleanly: {:?}", mat.problems);
        let blocks: Vec<(Vec<usize>, Vec<usize>, bool)> = mat
            .blt_blocks
            .iter()
            .map(|b| (b.eq_indices.clone(), b.var_indices.clone(), b.coupled))
            .collect();
        assert_eq!(
            blocks,
            vec![
                (vec![0], vec![0], false),
                (vec![1], vec![1], false),
                (vec![2], vec![2], false),
            ],
        );

        // The must-fire halves: a family with no row range, and a covered row the
        // matching left unmatched, are each reported rather than silently drawn short.
        report["blocks"] = json!([{ "kind": "structured_scalar", "origin": "f_x[0] (…)" }]);
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.problems.len(), 1, "{:?}", mat.problems);
        assert!(
            mat.problems[0].contains("no row range"),
            "{:?}",
            mat.problems
        );

        report["matching"] = json!([{ "equation": "f_x[0]", "unknown": "der(x)" }]);
        report["blocks"] = json!([
            { "kind": "structured_scalar", "first_row": 0, "row_count": 2 },
        ]);
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.blt_blocks.len(), 1);
        assert!(
            mat.problems.iter().any(|p| p.contains("covers row 1")),
            "{:?}",
            mat.problems
        );
    }

    #[test]
    fn no_matching_field_yields_all_unmatched() {
        let mat = IncidenceMatrix::from_report(&sample_report()).unwrap();
        assert_eq!(mat.n_matched, 0);
        assert!(mat.matched_col.iter().all(|m| m.is_none()));
    }

    #[test]
    fn caption_shows_rank_deficiency() {
        let mat = IncidenceMatrix::from_report(&report_with_matching()).unwrap();
        let cap = mat.caption();
        assert!(cap.contains("2/3 matched"), "caption: {cap}");
        assert!(cap.contains("rank deficiency 1"), "caption: {cap}");
    }

    #[test]
    fn caption_shows_full_rank() {
        let report = json!({
            "matching": [
                { "equation": "f_x[0]", "unknown": "der(x)" },
                { "equation": "f_x[1]", "unknown": "y" },
                { "equation": "f_x[2]", "unknown": "z" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 3,
                "n_var": 3,
                "unknown_names": ["der(x)", "y", "z"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [1, 2] },
                    { "equation": "f_x[2]", "unknowns": [0, 2] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        let cap = mat.caption();
        assert!(cap.contains("3/3 matched"), "caption: {cap}");
        assert!(cap.contains("full rank"), "caption: {cap}");
    }

    #[test]
    fn blt_scalar_block_parsed() {
        let report = json!({
            "matching": [
                { "equation": "f_x[0]", "unknown": "der(x)" },
            ],
            "blocks": [
                { "kind": "scalar", "equation": "f_x[0]", "unknown": "der(x)" },
            ],
            "incidence": {
                "n_eq": 2,
                "n_var": 2,
                "unknown_names": ["der(x)", "y"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0] },
                    { "equation": "f_x[1]", "unknowns": [1] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.blt_blocks.len(), 1);
        assert!(!mat.blt_blocks[0].coupled);
        assert_eq!(mat.blt_blocks[0].eq_indices, vec![0]);
        assert_eq!(mat.blt_blocks[0].var_indices, vec![0]);
    }

    #[test]
    fn blt_coupled_block_parsed() {
        let report = json!({
            "matching": [],
            "blocks": [
                {
                    "kind": "coupled",
                    "equations": ["f_x[0]", "f_x[1]"],
                    "unknowns": ["der(x)", "y"],
                },
            ],
            "incidence": {
                "n_eq": 2,
                "n_var": 2,
                "unknown_names": ["der(x)", "y"],
                "rows": [
                    { "equation": "f_x[0]", "unknowns": [0, 1] },
                    { "equation": "f_x[1]", "unknowns": [0, 1] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.blt_blocks.len(), 1);
        assert!(mat.blt_blocks[0].coupled);
        assert_eq!(mat.blt_blocks[0].eq_indices, vec![0, 1]);
        assert_eq!(mat.blt_blocks[0].var_indices, vec![0, 1]);
    }

    #[test]
    fn equation_texts_parsed_from_json() {
        let report = json!({
            "blocks": [],
            "incidence": {
                "n_eq": 2,
                "n_var": 2,
                "unknown_names": ["x", "y"],
                "rows": [
                    { "equation": "f_x[0]", "equation_text": "der(w) - tau / J", "unknowns": [0] },
                    { "equation": "f_x[1]", "equation_text": "der(phi) - w", "unknowns": [1] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.equation_names(), &["f_x[0]", "f_x[1]"]);
        assert_eq!(mat.equation_texts(), &["der(w) - tau / J", "der(phi) - w"]);
    }

    #[test]
    fn equation_texts_fallback_to_names_when_missing() {
        let mat = IncidenceMatrix::from_report(&sample_report()).unwrap();
        assert_eq!(mat.equation_texts(), mat.equation_names());
    }

    #[test]
    fn unresolvable_matching_names_silently_skipped() {
        let report = json!({
            "matching": [
                { "equation": "BOGUS", "unknown": "ALSO_BOGUS" },
            ],
            "blocks": [],
            "incidence": {
                "n_eq": 1,
                "n_var": 1,
                "unknown_names": ["x"],
                "rows": [
                    { "equation": "eq1", "unknowns": [0] },
                ],
            }
        });
        let mat = IncidenceMatrix::from_report(&report).unwrap();
        assert_eq!(mat.n_matched, 0);
        assert_eq!(mat.matched_col[0], None);
    }

    /// A 2x2 report that reads cleanly, for the three tests below to perturb.
    pub(super) fn clean_report() -> Value {
        serde_json::json!({
            "incidence": {
                "n_eq": 2, "n_var": 2,
                "unknown_names": ["x", "y"],
                "rows": [
                    { "equation": "e0", "unknowns": [0, 1] },
                    { "equation": "e1", "unknowns": [1] },
                ],
            },
            "matching": [
                { "equation": "e0", "unknown": "x" },
                { "equation": "e1", "unknown": "y" },
            ],
        })
    }

    /// **A clean report reports no problems**, or the warning means nothing.
    #[test]
    fn a_report_that_reads_cleanly_has_no_problems() {
        let mat = IncidenceMatrix::from_report(&clean_report()).expect("parses");
        assert!(mat.problems().is_empty(), "{:?}", mat.problems());
        assert_eq!(mat.n_matched, 2);
        assert!(
            !mat.caption().contains("INCOMPLETE"),
            "a clean matrix must not carry the caveat: {}",
            mat.caption(),
        );
    }

    /// **A dropped column is reported.** It was silently removed until 2026-08-04,
    /// which makes the equation appear not to involve a variable that it does — every
    /// structural conclusion below then comes from the wrong matrix.
    #[test]
    fn a_non_numeric_column_index_is_reported_not_dropped() {
        let mut report = clean_report();
        report["incidence"]["rows"][0]["unknowns"] = serde_json::json!([0, "oops"]);
        let mat = IncidenceMatrix::from_report(&report).expect("parses");

        assert_eq!(
            mat.rows()[0],
            vec![0],
            "the unreadable index has nothing to draw"
        );
        assert_eq!(mat.problems().len(), 1, "{:?}", mat.problems());
        assert!(
            mat.problems()[0].contains("row 0"),
            "{:?}",
            mat.problems()[0]
        );
        assert!(
            mat.caption().contains("INCOMPLETE"),
            "the caption above the matrix must say the picture is partial: {}",
            mat.caption(),
        );
    }

    /// **An unresolved matching pair is reported**, because `n_matched` *is* the
    /// structural rank and `caption` reports deficiency from it. Skipping the pair
    /// silently makes a fully-matched system read as singular — the single conclusion
    /// the matching curriculum turns on.
    #[test]
    fn an_unresolvable_matching_pair_is_reported() {
        let mut report = clean_report();
        report["matching"][1]["unknown"] = serde_json::json!("not_a_variable");
        let mat = IncidenceMatrix::from_report(&report).expect("parses");

        assert_eq!(mat.n_matched, 1, "the pair genuinely could not be applied");
        assert_eq!(mat.problems().len(), 1, "{:?}", mat.problems());
        assert!(
            mat.problems()[0].contains("structural rank"),
            "the notice must name the consequence, not just the parse failure: {:?}",
            mat.problems()[0],
        );
        // Without the caveat this caption reads "1/2 matched (rank deficiency 1)" —
        // a false claim that this model is structurally singular.
        assert!(mat.caption().contains("INCOMPLETE"), "{}", mat.caption());
    }

    /// **A BLT block that lost members is reported.** It was still drawn, at its
    /// reduced size, so a coupled block could appear as a single-equation block —
    /// a decomposition the compiler never produced.
    #[test]
    fn a_blt_block_with_unresolvable_members_is_reported() {
        let mut report = clean_report();
        report["blocks"] = serde_json::json!([{
            "kind": "coupled",
            "equations": ["e0", "e1", "e_ghost"],
            "unknowns": ["x", "y"],
        }]);
        let mat = IncidenceMatrix::from_report(&report).expect("parses");

        assert_eq!(mat.problems().len(), 1, "{:?}", mat.problems());
        assert!(
            mat.problems()[0].contains("3 equation(s)") && mat.problems()[0].contains("2 and 2"),
            "the notice must give both sizes so the gap is visible: {:?}",
            mat.problems()[0],
        );
    }

    /// **A BLT block member that is not a name is reported.** Until 2026-12-17 it was
    /// dropped while the names were read, before the size check above could see it,
    /// so a three-equation block was drawn as two with nothing said.
    #[test]
    fn a_blt_block_member_that_is_not_a_name_is_reported() {
        let mut report = clean_report();
        report["blocks"] = serde_json::json!([{
            "kind": "coupled",
            "equations": ["e0", "e1", 7],
            "unknowns": ["x", "y"],
        }]);
        let mat = IncidenceMatrix::from_report(&report).expect("parses");

        assert_eq!(mat.problems().len(), 1, "{:?}", mat.problems());
        assert!(
            mat.problems()[0].contains("1 of 3 `equations`"),
            "{:?}",
            mat.problems()[0],
        );
        assert!(mat.caption().contains("INCOMPLETE"), "{}", mat.caption());
    }
}

#[cfg(test)]
mod bridge_json_tests {
    use super::tests::clean_report;
    use super::*;

    /// **The published matrix is THIS matrix**, not an empty well-formed one.
    ///
    /// Added by the 2026-08-15 sweep, which found `to_bridge_json` had **no test at
    /// all** — one grep hit, its own definition. That is a reporter with nothing
    /// proving it reports, and it is the publisher for the pane *nothing else can
    /// reach*: a custom-painted view was invisible to `egui_kittest` and is to the GPUI
    /// window's tests, which find elements by name, so if this
    /// silently emitted an empty matrix Claude would read it as "this model has no
    /// incidence" and say so with confidence.
    ///
    /// Every assertion here is one a plausible bug would break: dimensions, the
    /// per-equation sparsity that is the pane's whole content, the matching that makes
    /// it a *decomposition* rather than a picture, and ids without which "this
    /// equation" resolves to nothing.
    #[test]
    fn the_published_matrix_carries_this_matrix() {
        let mat = IncidenceMatrix::from_report(&clean_report()).expect("parses");
        let published = mat.to_bridge_json();

        assert_eq!(published["n_equations"], 2);
        assert_eq!(published["n_unknowns"], 2);
        assert_eq!(published["n_matched"], 2);
        assert_eq!(
            published["structurally_singular"], false,
            "a fully matched 2x2 is not singular, and this flag is what a lab quotes",
        );
        assert_eq!(
            published["unknowns"],
            serde_json::json!(["x", "y"]),
            "the columns are named, or a cell reference means nothing",
        );

        let eqs = published["equations"].as_array().expect("equations array");
        assert_eq!(eqs.len(), 2, "one row per equation");
        assert_eq!(eqs[0]["id"], "e0", "the row carries its identity");
        assert_eq!(
            eqs[0]["unknown_columns"],
            serde_json::json!([0, 1]),
            "the sparsity IS the pane's content \u{2014} an empty row would render as \
             an equation depending on nothing",
        );
        assert_eq!(eqs[1]["unknown_columns"], serde_json::json!([1]));
        assert_eq!(
            eqs[0]["matched_column"], 0,
            "the matching overlay must survive publication",
        );
    }

    /// **`problems` is published, and published even when the content looks fine.**
    ///
    /// A matrix that dropped a column is *quietly a different matrix*; content without
    /// the parser's complaints is a well-formed lie. This is the 2026-08-04 sweep's
    /// finding carried into the bridge — that sweep put `problems` on the struct, and
    /// publishing the struct without it would have thrown the guarantee away at the
    /// last step.
    #[test]
    fn the_parsers_complaints_are_published() {
        let mut report = clean_report();
        // A non-numeric entry: the exact silent-loss case that sweep found.
        report["incidence"]["rows"][0]["unknowns"] = serde_json::json!(["not a column"]);
        let mat = IncidenceMatrix::from_report(&report).expect("parses");

        assert!(
            !mat.problems().is_empty(),
            "precondition: this report is lossy",
        );
        let problems = mat.to_bridge_json();
        let problems = problems["problems"].as_array().expect("problems array");
        assert!(
            !problems.is_empty(),
            "a lossy parse must reach the reader; publishing the content alone would \
             hand over a matrix that is confidently wrong",
        );
    }
}
