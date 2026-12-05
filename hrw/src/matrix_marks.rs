//! **What a matrix replay draws over its matrix in one frame**, as data (charter Decision
//! 20): the matching replay turns each frame into [`Mark`]s (BLT ▶ is a node graph and
//! Tearing ▶ is text, so neither uses them), which live
//! HRW paints on its canvas ([`Mark::paint`]) and the compilation report draws from
//! [`Mark::to_json`] (`report_matrix`'s replay mode). Composed once, so the two surfaces
//! cannot highlight different cells for the same frame.

use eframe::egui::{self, Color32};
use serde_json::{Value, json};

/// One mark, in matrix coordinates (row = equation, column = unknown). `alpha` multiplies
/// the colour, as egui's `gamma_multiply` does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// A band across a whole row.
    Row {
        row: usize,
        color: Color32,
        alpha: f32,
    },
    /// A band down a whole column.
    Col {
        col: usize,
        color: Color32,
        alpha: f32,
    },
    /// A filled cell, shrunk by `inset` cells on each side.
    Cell {
        row: usize,
        col: usize,
        color: Color32,
        alpha: f32,
        inset: f32,
    },
    /// A cell's outline, drawn inside it, `width` pixels wide.
    Stroke {
        row: usize,
        col: usize,
        color: Color32,
        width: f32,
    },
    /// A filled circle at a cell's centre, `radius` cells across from the centre.
    Marker {
        row: usize,
        col: usize,
        color: Color32,
        radius: f32,
    },
}

impl Mark {
    /// Paint on egui's canvas, through its view transform.
    pub(crate) fn paint(
        &self,
        painter: &egui::Painter,
        view: crate::canvas::View,
        n: (usize, usize),
    ) {
        let (n_rows, n_cols) = n;
        let band = |x: f32, y: f32, w: f32, h: f32| {
            view.to_screen_rect(egui::Rect::from_min_size(
                egui::pos2(x, y),
                egui::vec2(w, h),
            ))
        };
        match *self {
            Mark::Row { row, color, alpha } => {
                painter.rect_filled(
                    band(0.0, row as f32, n_cols as f32, 1.0),
                    egui::CornerRadius::ZERO,
                    color.gamma_multiply(alpha),
                );
            }
            Mark::Col { col, color, alpha } => {
                painter.rect_filled(
                    band(col as f32, 0.0, 1.0, n_rows as f32),
                    egui::CornerRadius::ZERO,
                    color.gamma_multiply(alpha),
                );
            }
            Mark::Cell {
                row,
                col,
                color,
                alpha,
                inset,
            } => {
                painter.rect_filled(
                    view.cell_rect(col, row).shrink(view.zoom() * inset),
                    egui::CornerRadius::ZERO,
                    color.gamma_multiply(alpha),
                );
            }
            Mark::Stroke {
                row,
                col,
                color,
                width,
            } => {
                painter.rect_stroke(
                    view.cell_rect(col, row),
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(width, color),
                    egui::StrokeKind::Inside,
                );
            }
            Mark::Marker {
                row,
                col,
                color,
                radius,
            } => {
                painter.circle_filled(
                    view.cell_rect(col, row).center(),
                    view.zoom() * radius,
                    color,
                );
            }
        }
    }

    /// The page's form: a kind, coordinates, and the colour as CSS `rgba`.
    pub(crate) fn to_json(&self) -> Value {
        let rgba = |c: Color32, alpha: f32| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0 * alpha)
        };
        match *self {
            Mark::Row { row, color, alpha } => {
                json!({ "k": "row", "r": row, "c": rgba(color, alpha) })
            }
            Mark::Col { col, color, alpha } => {
                json!({ "k": "col", "col": col, "c": rgba(color, alpha) })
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

    /// **The page's colour is the one egui paints**: `alpha` multiplies the colour's own
    /// alpha (egui's `gamma_multiply`), so a translucent colour stays translucent, and the
    /// rgba is unmultiplied as CSS wants it.
    #[test]
    fn a_marks_colour_is_egui_s() {
        let solid = Mark::Row {
            row: 0,
            color: Color32::from_rgb(255, 0, 0),
            alpha: 0.5,
        };
        assert_eq!(solid.to_json()["c"], "rgba(255,0,0,0.500)");
        let fill = crate::colors::TRACKED_FILL;
        let [r, g, b, a] = fill.to_srgba_unmultiplied();
        let mark = Mark::Col {
            col: 3,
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
        assert_eq!(mark.to_json()["col"], 3);
    }
}
