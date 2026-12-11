//! **What a matrix replay draws over its matrix in one frame**, as data (charter Decision
//! 20): the matching replay turns each frame into [`Mark`]s (BLT ▶ is a node graph and
//! Tearing ▶ is text, so neither uses them), which live
//! HRW paints on its canvas ([`Mark::paint`]) and the compilation report draws from
//! [`Mark::to_json`] (`report_matrix`'s replay mode). Composed once, so the two surfaces
//! cannot highlight different cells for the same frame.

use crate::colors::Colour;
use serde_json::{Value, json};

/// One mark, in matrix coordinates (row = equation, column = unknown). `alpha` multiplies
/// the colour's opacity (as egui's `gamma_multiply` did in the window deleted 2026-12-11).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// A band across a whole row.
    Row {
        row: usize,
        color: Colour,
        alpha: f32,
    },
    /// A filled cell, shrunk by `inset` cells on each side.
    Cell {
        row: usize,
        col: usize,
        color: Colour,
        alpha: f32,
        inset: f32,
    },
    /// A cell's outline, drawn inside it, `width` pixels wide.
    Stroke {
        row: usize,
        col: usize,
        color: Colour,
        width: f32,
    },
    /// A filled circle at a cell's centre, `radius` cells across from the centre.
    Marker {
        row: usize,
        col: usize,
        color: Colour,
        radius: f32,
    },
}

impl Mark {
    /// The page's form: a kind, coordinates, and the colour as CSS `rgba`.
    pub(crate) fn to_json(&self) -> Value {
        let rgba = |c: Colour, alpha: f32| {
            let [r, g, b, a] = c.parts();
            format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0 * alpha)
        };
        match *self {
            Mark::Row { row, color, alpha } => {
                json!({ "k": "row", "r": row, "c": rgba(color, alpha) })
            }
            Mark::Cell {
                row,
                col,
                color,
                alpha,
                inset,
            } => {
                json!({ "k": "cell", "r": row, "col": col, "c": rgba(color, alpha), "inset": inset })
            }
            Mark::Stroke {
                row,
                col,
                color,
                width,
            } => {
                json!({ "k": "stroke", "r": row, "col": col, "c": rgba(color, 1.0), "w": width })
            }
            Mark::Marker {
                row,
                col,
                color,
                radius,
            } => {
                json!({ "k": "marker", "r": row, "col": col, "c": rgba(color, 1.0), "radius": radius })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `alpha` multiplies the colour's own opacity, so a translucent colour stays so.
    #[test]
    fn a_mark_keeps_its_colours_opacity() {
        let solid = Mark::Row {
            row: 0,
            color: Colour::from_rgb(255, 0, 0),
            alpha: 0.5,
        };
        assert_eq!(solid.to_json()["c"], "rgba(255,0,0,0.500)");
        let fill = crate::colors::TRACKED_FILL;
        let [r, g, b, a] = fill.parts();
        let mark = Mark::Row {
            row: 3,
            color: fill,
            alpha: 1.0,
        };
        assert_eq!(
            mark.to_json()["c"],
            format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0)
        );
        assert!(
            a < 255,
            "the fixture is translucent, or this proves nothing"
        );
    }
}
