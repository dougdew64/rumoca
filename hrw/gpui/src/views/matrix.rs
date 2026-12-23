//! Spy-plot and Incidence, painted: which equation uses which unknown, and what was matched
//! with what (`hrw::report_matrix`). The same picture, with a frame's marks over it, is the
//! canvas of Matching ▶.
//!
//! **Painted, not built of elements.** A model of 5,000 equations has 25 million cells. An
//! element for each is out of the question, so the picture is one `canvas` that paints the
//! cells on screen, and the pointer's position is turned back into a cell by arithmetic
//! (`Camera::units`).
//!
//! **The painting calls**, met here first:
//! - `window.paint_quad(fill(bounds, colour))` paints a rectangle; `outline(…)` paints only
//!   its border, and `.corner_radii(r)` rounds it (a square with radius half its side is a
//!   circle).
//! - `window.text_system().shape_line(text, size, runs, None)` lays out one line of text
//!   and says how wide it is; `.paint(at, …)` then draws it. Shaping is how a width is
//!   measured before anything is drawn.
//! - `window.with_content_mask(Some(ContentMask { bounds }), |window| …)` clips: whatever
//!   the closure paints outside `bounds` is not shown, so a picture never spills over the
//!   pane around it.

use gpui::{
    Bounds, ContentMask, MouseButton, Pixels, Point, Rgba, ShapedLine, Size, TextAlign, TextRun,
    Window, canvas, div, fill, font, outline, point, px, rgb, size,
};
use hrw::bridge::Seg;
use hrw::colors;

use super::camera::{Camera, pan_and_zoom};
use super::*;

/// The least height a picture is drawn in, at the normal text size.
pub(crate) const LEAST_PICTURE: f32 = 200.0;
/// Cells get grid lines from this many screen pixels across, and names from this many
/// (times the text size). They are Rust's, so the report's matrices change at the same
/// sizes.
const GRID_FROM: f32 = hrw::report_matrix::GRID_FROM;
const NAMES_FROM: f32 = hrw::report_matrix::NAMES_FROM;
/// The names' text size, in pixels at the normal text size.
const NAME_SIZE: f32 = 11.0;
/// The height of one line of column names.
const LEVEL: f32 = 14.0;
/// Column names stand in at most this many lines; past that, neighbours may touch.
const MOST_LEVELS: usize = 12;
/// The least room between two column names on one line, in pixels.
const NAME_SPACING: f32 = 10.0;
/// The room left beside the names, in pixels; and the margin when no names are drawn.
const NAME_GAP: f32 = 16.0;
const NO_NAMES_MARGIN: f32 = 12.0;
/// A filled cell is drawn this far in from each side, in cells, so neighbours stay apart.
const CELL_INSET: f32 = 0.08;
/// The dot on a matched cell: its radius, in cells.
const MATCH_DOT: f32 = 0.2;
/// The spy-plot's diagonal cells are drawn this far in from each side, in cells.
const DIAGONAL_INSET: f32 = 0.12;
/// Outline widths, in pixels: a scalar block, and a coupled, hovered or followed one.
const THIN: f32 = 1.5;
const THICK: f32 = 2.5;
/// A hovered or followed spy-plot block is outlined this far outside it, in cells.
const RING: f32 = 0.04;
/// How strong the replay's pattern is under a frame's marks, and the bands of Incidence.
const REPLAY_PATTERN: f32 = 0.4;
const UNMATCHED_BAND: f32 = 0.15;
const HOVER_BAND: f32 = 0.12;
/// A link to an equation shows its cell at least this many pixels across.
const AIM_SCALE: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Spy,
    Incidence,
    /// A replay's canvas: the pattern faint, under each frame's marks.
    Replay,
}

struct Block {
    start: usize,
    size: usize,
    coupled: bool,
    /// Its place in the stage's report, which is what pointing at it names.
    index: usize,
    /// What the pointer shows, as `(kind, text)` lines.
    tip: Vec<(String, String)>,
}

/// One mark of a replay's frame, as `hrw::matrix_marks::Mark::to_json` writes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    Row(usize, Rgba),
    Cell(usize, usize, f32, Rgba),
    Dot(usize, usize, f32, Rgba),
    Stroke(usize, usize, f32, Rgba),
}

impl Mark {
    pub(crate) fn new(v: &Value) -> Option<Self> {
        let (r, c) = (number(&v["r"]), number(&v["col"]));
        let colour = theme::css(v["c"].as_str()?);
        let real = |key: &str| v[key].as_f64().unwrap_or(0.0) as f32;
        Some(match v["k"].as_str()? {
            "row" => Self::Row(r, colour),
            "cell" => Self::Cell(r, c, real("inset"), colour),
            "marker" => Self::Dot(r, c, real("radius"), colour),
            "stroke" => Self::Stroke(r, c, real("w"), colour),
            _ => return None,
        })
    }

    /// The same mark in another cell.
    pub(crate) fn moved(&self, row: usize, column: usize) -> Self {
        match self.clone() {
            Self::Row(_, c) => Self::Row(row, c),
            Self::Cell(_, _, inset, c) => Self::Cell(row, column, inset, c),
            Self::Dot(_, _, radius, c) => Self::Dot(row, column, radius, c),
            Self::Stroke(_, _, width, c) => Self::Stroke(row, column, width, c),
        }
    }
}

/// How wide the widest names are on screen, in pixels, at one text size.
#[derive(Default)]
struct NameWidths {
    /// The text size they were measured at; `None` before the first measurement.
    text: Option<f32>,
    rows: f32,
    columns: f32,
}

/// One painted matrix.
pub struct Picture {
    kind: Kind,
    rows: usize,
    columns: usize,
    caption: Option<String>,
    problems: Vec<String>,
    /// For each row, the columns it uses, and the one it is matched with.
    cells: Vec<(Vec<usize>, Option<usize>)>,
    unmatched_columns: Vec<usize>,
    blocks: Vec<Block>,
    /// Outlines of the incidence matrix's blocks, in cells.
    outlines: Vec<(Bounds<f32>, bool)>,
    row_names: Vec<SharedString>,
    column_names: Vec<SharedString>,
    /// Measured before the margin is made, and used again to draw the names in it.
    name_widths: NameWidths,
    /// The equation and the unknown in full, for the pointer.
    equations: Vec<(String, String)>,
    unknowns: Vec<String>,
    says: Value,
    /// What to light for each variable: a column, or a spy-plot's blocks.
    follow: Value,
    /// Where in the stage's report this matrix is.
    path: Vec<Seg>,
    marks: Vec<Mark>,
    followed: Vec<String>,
    camera: Camera,
    pointer: Option<Point<Pixels>>,
    /// The equation a link led to; its row is marked.
    aimed: Option<usize>,
    /// How much larger than normal the names are.
    text: f32,
}

impl Picture {
    fn new(kind: Kind, m: &Value, path: Vec<Seg>) -> Self {
        let spy = kind == Kind::Spy;
        let equations = items(&m["equations"]);
        let indices = |v: &Value| items(v).iter().map(number).collect::<Vec<_>>();
        let cells: Vec<(Vec<usize>, Option<usize>)> = equations
            .iter()
            .map(|e| {
                let matched = e["matched_column"].as_u64().map(|c| c as usize);
                (indices(&e["unknown_columns"]), matched)
            })
            .collect();
        // Each row is painted from its entry in `equations`, so there are never more rows
        // than entries. A spy-plot has none: it is painted from its blocks.
        let rows = if spy {
            number(&m["n"])
        } else {
            number(&m["n_equations"]).min(cells.len())
        };
        let columns = number(if spy { &m["n"] } else { &m["n_unknowns"] });
        let outlines = items(&m["blt_blocks"]).iter().filter_map(|b| {
            let (r, c) = (indices(&b["equations"]), indices(&b["unknowns"]));
            let (r0, r1) = (*r.iter().min()? as f32, *r.iter().max()? as f32 + 1.0);
            let (c0, c1) = (*c.iter().min()? as f32, *c.iter().max()? as f32 + 1.0);
            let area = Bounds::new(point(c0, r0), size(c1 - c0, r1 - r0));
            Some((area, b["coupled"] == true))
        });
        let blocks = items(&m["blocks"]).iter().map(|b| Block {
            start: number(&b["start"]),
            size: number(&b["size"]),
            coupled: b["coupled"] == true,
            index: number(&b["report_index"]),
            tip: items(&b["tooltip"])
                .iter()
                .map(|l| (text(&l["kind"]), text(&l["text"])))
                .collect(),
        });
        let names = |key: &str| strings(&m[key]).into_iter().map(Into::into).collect();
        let replay = kind == Kind::Replay;
        Self {
            kind,
            rows,
            columns,
            caption: m["caption"].as_str().map(str::to_owned),
            problems: strings(&m["problems"]),
            unmatched_columns: unmatched_columns(kind, columns, &cells),
            blocks: blocks.collect(),
            outlines: outlines.collect(),
            row_names: names("rows"),
            column_names: names("cols"),
            name_widths: NameWidths::default(),
            equations: if replay {
                let names = strings(&m["equation_names"]).into_iter();
                names.map(|name| (name, String::new())).collect()
            } else {
                let said = |e: &Value| (text(&e["text"]), text(&e["label"]));
                equations.iter().map(said).collect()
            },
            unknowns: strings(&m[if replay { "unknown_names" } else { "unknowns" }]),
            says: m["tip"].clone(),
            follow: m["follow"].clone(),
            cells,
            path,
            marks: Vec::new(),
            followed: Vec::new(),
            camera: Camera::default(),
            pointer: None,
            aimed: None,
            text: 1.0,
        }
    }

    /// The canvas of a matrix replay.
    pub(crate) fn replay(replay: &Value) -> Self {
        Self::new(Kind::Replay, replay, Vec::new())
    }

    pub(crate) fn follow(&mut self, names: &[String]) {
        self.followed = names.to_vec();
    }

    pub(crate) fn set_marks(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
    }

    /// The columns lit for the followed variables: Incidence's and a replay's `follow` give
    /// each name its column. Empty when nothing is followed, or no name has a column.
    fn followed_columns(&self) -> Vec<usize> {
        self.followed
            .iter()
            .filter_map(|name| self.follow[name.as_str()].as_u64().map(|c| c as usize))
            .collect()
    }

    /// The spy-plot blocks lit for the followed variables, by their place in `blocks`.
    fn followed_blocks(&self) -> Vec<usize> {
        let mut blocks: Vec<usize> = self
            .followed
            .iter()
            .flat_map(|name| {
                items(&self.follow[name.as_str()])
                    .iter()
                    .map(number)
                    .collect::<Vec<_>>()
            })
            .collect();
        blocks.sort_unstable();
        blocks.dedup();
        blocks
    }

    fn block_at(&self, row: usize, column: usize) -> Option<&Block> {
        let inside = |b: &&Block, i: usize| (b.start..b.start + b.size).contains(&i);
        self.blocks
            .iter()
            .find(|b| inside(b, row) && inside(b, column))
    }

    /// The cell under the pointer: its row and column.
    fn under(&self, at: Point<Pixels>) -> Option<(usize, usize)> {
        let (x, y) = self.camera.units(at);
        let inside = x >= 0.0 && y >= 0.0 && self.camera.pane.get().contains(&at);
        let (row, column) = (y as usize, x as usize);
        let cell = inside && row < self.rows && column < self.columns;
        let there = cell && (self.kind != Kind::Spy || self.block_at(row, column).is_some());
        there.then_some((row, column))
    }

    /// What pointing at a cell names: its block, or its equation's row.
    fn subject(&self, (row, column): (usize, usize)) -> Option<Vec<Seg>> {
        let key = |k: &str| Seg::Key(k.to_owned());
        let mut path = self.path.clone();
        match self.kind {
            Kind::Spy => {
                path.extend([key("blocks"), Seg::Index(self.block_at(row, column)?.index)])
            }
            Kind::Incidence => path.extend([key("incidence"), key("rows"), Seg::Index(row)]),
            Kind::Replay => return None,
        }
        Some(path)
    }

    /// What the pointer shows for a cell, as `(kind, text)` lines: the lines the report's
    /// matrix shows (`hrw::report_matrix`'s `tipFor`).
    pub fn says((row, column): (usize, usize), of: &Self) -> Vec<(String, String)> {
        if of.kind == Kind::Spy {
            return of
                .block_at(row, column)
                .map(|b| b.tip.clone())
                .unwrap_or_default();
        }
        let line = |kind: &str, text: &str| (kind.to_owned(), text.to_owned());
        let said = |key: &str| of.says[key].as_str().unwrap_or_default().to_owned();
        let (equation, label) = of.equations.get(row).cloned().unwrap_or_default();
        let shown = if equation.is_empty() {
            &label
        } else {
            &equation
        };
        let unknown = of.unknowns.get(column).map_or("?", String::as_str);
        let mut out = Vec::new();
        if of.kind == Kind::Incidence {
            let filled = of.cells.get(row).is_some_and(|(c, _)| c.contains(&column));
            out.push(line(
                "strong",
                &said(if filled { "filled" } else { "empty" }),
            ));
            out.push(line("separator", ""));
        }
        out.push(line("weak", &said("row")));
        out.push(line("mono", shown));
        if !label.is_empty() && label != *shown {
            out.push(line("weak", &label));
        }
        out.push(line("space", ""));
        out.push(line("weak", &said("col")));
        out.push(line("mono", unknown));
        out
    }

    /// Bring an equation's row to the middle, and mark it. `false` when there is none.
    pub(crate) fn aim_at_row(&mut self, row: usize) -> bool {
        let Some((_, matched)) = self.cells.get(row) else {
            return false; // no such equation: stay where the reader is
        };
        self.aimed = Some(row);
        let column = matched.unwrap_or(0) as f32;
        self.camera.aim(column + 0.5, row as f32 + 0.5, AIM_SCALE);
        true
    }

    // ---- Painting ----

    /// Measure the widest row name and column name, once for each text size. The margin
    /// is made from these widths, and the names are then drawn in it, so the two agree.
    fn measure_names(&mut self, window: &Window) {
        if self.name_widths.text == Some(self.text) {
            return;
        }
        let text = self.text;
        let widest = |names: &[SharedString]| {
            let width = |name: &SharedString| {
                f32::from(shape_name(name, rgb(theme::WEAK), text, window).width)
            };
            names.iter().map(width).fold(0.0, f32::max)
        };
        self.name_widths = NameWidths {
            text: Some(text),
            rows: widest(&self.row_names),
            columns: widest(&self.column_names),
        };
    }

    /// The room the names need: rows' to the left, columns' in lines above.
    fn margin(&self, scale: f32) -> Size<f32> {
        if scale < NAMES_FROM * self.text {
            return size(NO_NAMES_MARGIN, NO_NAMES_MARGIN);
        }
        let levels = levels(self.name_widths.columns, scale);
        size(
            self.name_widths.rows + NAME_GAP,
            levels as f32 * LEVEL * self.text + NAME_GAP,
        )
    }

    fn paint(&mut self, pane: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let whole = size(self.columns as f32, self.rows as f32);
        self.text = theme::scale(window);
        self.measure_names(window);
        let mut camera = self.camera.clone();
        camera.settle(pane, whole, |scale| self.margin(scale));
        self.camera = camera;
        let hovered = self.pointer.and_then(|at| self.under(at));
        window.with_content_mask(Some(ContentMask { bounds: pane }), |window| {
            self.paint_cells(hovered, window);
            if self.camera.scale >= NAMES_FROM * self.text {
                self.paint_names(window, cx);
            }
        });
    }

    fn paint_cells(&self, hovered: Option<(usize, usize)>, window: &mut Window) {
        let camera = &self.camera;
        let (rows, columns) = (
            camera.visible(self.rows, true),
            camera.visible(self.columns, false),
        );
        let (high, wide) = (self.rows as f32, self.columns as f32);
        let band = |colour: Rgba, alpha: f32| Rgba {
            a: colour.a * alpha,
            ..colour
        };
        let row_band = |r: usize| camera.area(0.0, r as f32, wide, 1.0);
        let column_band = |c: usize| camera.area(c as f32, 0.0, 1.0, high);
        // Never thinner than a pixel, or a large matrix seen whole would show nothing.
        let cell = |r: usize, c: usize, inset: f32| {
            let side = 1.0 - 2.0 * inset;
            let mut area = camera.area(c as f32 + inset, r as f32 + inset, side, side);
            area.size.width = area.size.width.max(px(1.0));
            area.size.height = area.size.height.max(px(1.0));
            area
        };
        let dot = |r: usize, c: usize, radius: f32| {
            let side = 2.0 * radius;
            let corner = 0.5 - radius;
            let area = camera.area(c as f32 + corner, r as f32 + corner, side, side);
            (area, area.size.width / 2.0)
        };

        window.paint_quad(fill(camera.area(0.0, 0.0, wide, high), rgb(theme::CANVAS)));
        let unmatched = band(theme::tint(colors::UNMATCHED_BAND), UNMATCHED_BAND);
        if self.kind == Kind::Incidence {
            for r in rows.clone().filter(|r| self.cells[*r].1.is_none()) {
                window.paint_quad(fill(row_band(r), unmatched));
            }
            for c in self
                .unmatched_columns
                .iter()
                .filter(|c| columns.contains(c))
            {
                window.paint_quad(fill(column_band(*c), unmatched));
            }
        }
        if let Some(row) = self.aimed {
            window.paint_quad(fill(row_band(row), theme::jump_fill()));
        }
        let followed_columns = self.followed_columns();
        // On a replay the followed columns go over the frame's marks; here, under them.
        if self.kind == Kind::Incidence {
            for c in &followed_columns {
                window.paint_quad(fill(column_band(*c), theme::tracked_fill()));
            }
        }
        if self.kind == Kind::Incidence
            && let Some((r, c)) = hovered
        {
            let cross = band(theme::tint(colors::INCIDENCE_HOVER), HOVER_BAND);
            window.paint_quad(fill(row_band(r), cross));
            window.paint_quad(fill(column_band(c), cross));
        }
        if camera.scale >= GRID_FROM {
            let line = rgb(theme::GRID);
            let one = px(1.0);
            for c in columns.start..=columns.end {
                let mut area = camera.area(c as f32, 0.0, 0.0, high);
                area.size.width = one;
                window.paint_quad(fill(area, line));
            }
            for r in rows.start..=rows.end {
                let mut area = camera.area(0.0, r as f32, wide, 0.0);
                area.size.height = one;
                window.paint_quad(fill(area, line));
            }
        }

        if self.kind == Kind::Spy {
            self.paint_blocks(hovered, &rows, window);
            return;
        }
        let plain = band(
            theme::tint(colors::INCIDENCE_CELL),
            if self.kind == Kind::Replay {
                REPLAY_PATTERN
            } else {
                1.0
            },
        );
        let lit = theme::tint(colors::INCIDENCE_HOVER);
        for r in rows.clone() {
            for c in self.cells[r].0.iter().filter(|c| columns.contains(c)) {
                let colour = if hovered == Some((r, *c)) && self.kind == Kind::Incidence {
                    lit
                } else {
                    plain
                };
                window.paint_quad(fill(cell(r, *c, CELL_INSET), colour));
            }
        }
        if self.kind == Kind::Incidence {
            let marker = theme::tint(colors::MATCHED_MARKER);
            for r in rows.clone() {
                if let Some(c) = self.cells[r].1 {
                    let (area, radius) = dot(r, c, MATCH_DOT);
                    window.paint_quad(fill(area, marker).corner_radii(radius));
                }
            }
        }
        for (area, coupled) in &self.outlines {
            let (at, of) = (area.origin, area.size);
            let area = camera.area(at.x, at.y, of.width, of.height);
            let colour = theme::tint(colors::BLT_BOUNDARY);
            let width = if *coupled { THICK } else { THIN };
            window.paint_quad(
                outline(area, colour, gpui::BorderStyle::Solid).border_widths(px(width)),
            );
        }
        for mark in &self.marks {
            match mark {
                Mark::Row(r, c) => window.paint_quad(fill(row_band(*r), *c)),
                Mark::Cell(r, column, inset, c) => {
                    window.paint_quad(fill(cell(*r, *column, *inset), *c));
                }
                Mark::Dot(r, column, radius, c) => {
                    let (area, radius) = dot(*r, *column, *radius);
                    window.paint_quad(fill(area, *c).corner_radii(radius));
                }
                Mark::Stroke(r, column, width, c) => window.paint_quad(
                    outline(cell(*r, *column, 0.0), *c, gpui::BorderStyle::Solid)
                        .border_widths(px(*width)),
                ),
            }
        }
        if self.kind == Kind::Replay {
            for c in &followed_columns {
                window.paint_quad(fill(column_band(*c), theme::tracked_fill()));
            }
        }
    }

    /// The spy-plot: the blocks down the diagonal, the coupled ones boxed.
    fn paint_blocks(
        &self,
        hovered: Option<(usize, usize)>,
        rows: &Range<usize>,
        window: &mut Window,
    ) {
        let camera = &self.camera;
        let boxed = |b: &Block, by: f32| {
            let (start, side) = (b.start as f32 - by, b.size as f32 + 2.0 * by);
            camera.area(start, start, side, side)
        };
        let solid = gpui::BorderStyle::Solid;
        let coupled = theme::tint(colors::COUPLED_STROKE);
        let matched = theme::tint(colors::OK_GREEN);
        let visible = |b: &&Block| b.start < rows.end && b.start + b.size > rows.start;
        for block in self.blocks.iter().filter(visible) {
            if block.coupled {
                let area = boxed(block, 0.0);
                window.paint_quad(fill(area, theme::tint(colors::coupled_fill())));
                window.paint_quad(outline(area, coupled, solid).border_widths(px(THIN)));
            }
            for i in block.start..block.start + block.size {
                let (at, side) = (i as f32 + DIAGONAL_INSET, 1.0 - 2.0 * DIAGONAL_INSET);
                let mut area = camera.area(at, at, side, side);
                area.size.width = area.size.width.max(px(1.0));
                area.size.height = area.size.height.max(px(1.0));
                window.paint_quad(fill(area, matched));
            }
        }
        if let Some(block) = hovered.and_then(|(r, c)| self.block_at(r, c)) {
            let colour = if block.coupled { coupled } else { matched };
            window.paint_quad(outline(boxed(block, RING), colour, solid).border_widths(px(THICK)));
        }
        for i in self.followed_blocks() {
            if let Some(block) = self.blocks.get(i) {
                let area = boxed(block, RING);
                window.paint_quad(outline(area, theme::followed(), solid).border_widths(px(THICK)));
            }
        }
    }

    /// Row names to the left of the matrix. Column names above it, level, in as many lines
    /// as keep neighbours apart, each with a thin line down to its column.
    fn paint_names(&self, window: &mut Window, cx: &mut App) {
        let camera = &self.camera;
        let line_height = px(LEVEL * self.text);
        for r in camera.visible(self.rows, true) {
            let Some(name) = self.row_names.get(r) else {
                continue;
            };
            let line = shape_name(name, rgb(theme::WEAK), self.text, window);
            let edge = camera.at(0.0, r as f32 + 0.5);
            let at = point(edge.x - line.width - px(6.0), edge.y - line_height / 2.0);
            // A name that cannot be drawn leaves the matrix itself intact.
            let _ = line.paint(at, line_height, TextAlign::Left, None, window, cx);
        }
        let columns = camera.visible(self.columns, false);
        let names = self.column_names.get(columns.clone()).unwrap_or_default();
        let followed = self.followed_columns();
        let lines: Vec<_> = names
            .iter()
            .zip(columns.clone())
            .map(|(name, c)| {
                let colour = if followed.contains(&c) {
                    theme::followed()
                } else {
                    rgb(theme::WEAK)
                };
                shape_name(name, colour, self.text, window)
            })
            .collect();
        // The same count of lines the margin made room for.
        let levels = levels(self.name_widths.columns, camera.scale);
        // From left to right the names step down, so a name runs over columns whose own
        // names and lines are below it. Where a new flight of steps begins, a line does pass
        // a name; the lines are drawn first, and each name on its own ground over them.
        let place = |c: usize| {
            let foot = camera.at(c as f32 + 0.5, 0.0);
            let step = (levels - c % levels) as f32;
            (foot, foot.y - px(8.0 + step * LEVEL * self.text))
        };
        for c in columns.clone() {
            let (foot, top) = place(c);
            let leader = Bounds::from_corners(
                point(foot.x, top + line_height - px(2.0)),
                point(foot.x + px(1.0), foot.y),
            );
            window.paint_quad(fill(leader, rgb(theme::LINE)));
        }
        for (line, c) in lines.into_iter().zip(columns) {
            let (foot, top) = place(c);
            let at = point(foot.x - px(2.0), top);
            let ground = Bounds::new(at, size(line.width + px(3.0), line_height));
            window.paint_quad(fill(ground, rgb(theme::BACKGROUND)));
            let _ = line.paint(at, line_height, TextAlign::Left, None, window, cx);
        }
    }
}

/// The columns no equation is matched with. Only Incidence shows them; for the other
/// kinds there are none.
fn unmatched_columns(
    kind: Kind,
    columns: usize,
    cells: &[(Vec<usize>, Option<usize>)],
) -> Vec<usize> {
    if kind != Kind::Incidence {
        return Vec::new();
    }
    let mut matched = vec![false; columns];
    for column in cells.iter().filter_map(|(_, matched)| *matched) {
        if let Some(matched) = matched.get_mut(column) {
            *matched = true;
        }
    }
    (0..columns).filter(|c| !matched[*c]).collect()
}

/// A row or column name, laid out at the names' size and ready to paint.
fn shape_name(name: &SharedString, colour: Rgba, text: f32, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: name.len(),
        font: font(theme::SANS),
        color: colour.into(),
        ..Default::default()
    };
    window
        .text_system()
        .shape_line(name.clone(), px(NAME_SIZE * text), &[run], None)
}

/// How many lines column names need so that two on one line never touch: a name is
/// `widest` pixels at most, and neighbours on one line are `levels` columns apart.
fn levels(widest: f32, scale: f32) -> usize {
    (((widest + NAME_SPACING) / scale).ceil() as usize).clamp(1, MOST_LEVELS)
}

/// Something that shows a [`Picture`]: the pointer moves it, and asks it what it is over.
pub(crate) trait Shows: Sized + 'static {
    fn picture(&mut self, which: usize) -> Option<&mut Picture>;
    /// A cell was clicked, and this is what it names.
    fn clicked(&mut self, _subject: Vec<Seg>, _cx: &mut Context<Self>) {}
}

/// Where a picture's camera and pointer are, for [`pan_and_zoom`].
fn lens<V: Shows>(this: &mut V, which: usize) -> Option<(&mut Camera, &mut Option<Point<Pixels>>)> {
    let picture = this.picture(which)?;
    Some((&mut picture.camera, &mut picture.pointer))
}

/// The element that paints a picture and takes the pointer for it.
pub(crate) fn element<V: Shows>(
    name: &'static str,
    which: usize,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let this = cx.entity();
    let picture = div()
        .id((name, which))
        .debug_selector(move || format!("picture:{name}"))
        .size_full()
        .cursor_grab();
    pan_and_zoom(picture, which, lens::<V>, cx)
        // A press and release in one place is a click on the cell there.
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseUpEvent, _, cx| {
                let Some(picture) = this.picture(which) else {
                    return;
                };
                let clicked = !picture.camera.dragged(event.position);
                picture.camera.release();
                let cell = picture.under(event.position).filter(|_| clicked);
                if let Some(subject) = cell.and_then(|cell| picture.subject(cell)) {
                    this.clicked(subject, cx);
                }
            }),
        )
        .child(
            canvas(
                |_, _, _| {},
                move |pane, (), window, cx| {
                    this.update(cx, |this, cx| {
                        if let Some(picture) = this.picture(which) {
                            picture.paint(pane, window, cx);
                        }
                    });
                },
            )
            .size_full(),
        )
}

/// What the pointer is over, beside it.
pub(crate) fn pointed_out(picture: &Picture) -> Option<gpui::AnyElement> {
    let at = picture.pointer?;
    let cell = picture.under(at)?;
    let lines = Picture::says(cell, picture);
    (!lines.is_empty()).then(|| {
        let lines = lines.into_iter().map(|(kind, text)| {
            div()
                .when(kind.contains("strong"), |d| d.font_weight(FontWeight::BOLD))
                .when(kind.contains("weak"), |d| d.text_color(rgb(theme::WEAK)))
                .when(kind.contains("mono"), |d| d.font_family(theme::MONO))
                .when(kind.contains("space"), |d| d.h(theme::size(4.0)))
                .when(kind.contains("separator"), |d| {
                    d.h(px(1.0)).my_1().bg(rgb(theme::HOVER))
                })
                .child(text)
        });
        crate::widgets::beside(at, div().children(lines))
            .debug_selector(|| "pointed-out".into())
            .into_any_element()
    })
}

/// Spy-plot or Incidence: one matrix, or on Index reduction the systems before and after.
pub struct Matrix {
    name: &'static str,
    /// Each picture, with the heading over it when there are two.
    pictures: Vec<(Option<String>, Picture)>,
    /// Said instead of a picture, or above one.
    notes: Vec<String>,
}

impl Matrix {
    /// `matrices` is the page data's object for one stage.
    pub fn new(matrices: &Value, spy: bool) -> Option<Self> {
        let (key, kind) = if spy {
            ("spy", Kind::Spy)
        } else {
            ("incidence", Kind::Incidence)
        };
        let path = |v: &Value| strings(v).into_iter().map(Seg::Key).collect::<Vec<_>>();
        let split = &matrices["split"];
        let heading = |key: &str| split[key].as_str().map(str::to_owned);
        let mut this = Self {
            name: key,
            pictures: Vec::new(),
            notes: Vec::new(),
        };
        let mut add = |m: &Value, at: &Value, heading: Option<String>| {
            match m["absent"].as_str() {
                Some(why) => this.notes.push(why.to_owned()),
                None => this
                    .pictures
                    .push((heading, Picture::new(kind, m, path(at)))),
            }
            m.is_object()
        };
        if split.is_object() && !spy {
            let before = &matrices["before_incidence"];
            add(before, &split["before_path"], heading("before_heading"));
        }
        let shown = add(&matrices[key], &matrices["path"], heading("after_heading"));
        if split.is_object() && spy {
            let note = format!(
                "{}: {}",
                text(&split["before_heading"]),
                text(&split["spy_before_note"])
            );
            this.notes.push(note);
        }
        shown.then_some(this)
    }
}

impl EventEmitter<ViewEvent> for Matrix {}

impl Shows for Matrix {
    fn picture(&mut self, which: usize) -> Option<&mut Picture> {
        self.pictures.get_mut(which).map(|(_, picture)| picture)
    }

    fn clicked(&mut self, subject: Vec<Seg>, cx: &mut Context<Self>) {
        cx.emit(ViewEvent::PointAt(subject));
    }
}

impl StageView for Matrix {
    fn follow(&mut self, names: &[String], cx: &mut Context<Self>) {
        for (_, picture) in &mut self.pictures {
            picture.follow(names);
        }
        cx.notify();
    }

    fn aim(&mut self, equation: usize, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let picture = self.pictures.last_mut();
        picture.is_some_and(|(_, picture)| picture.aim_at_row(equation))
    }
}

impl Render for Matrix {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        let weak = |text: String| div().flex_none().text_color(rgb(theme::WEAK)).child(text);
        let panes: Vec<_> = self
            .pictures
            .iter()
            .enumerate()
            .map(|(which, (heading, picture))| {
                let problems = picture.problems.iter().map(|p| {
                    div()
                        .text_color(rgb(theme::ERROR))
                        .child(format!("\u{26a0} {p}"))
                });
                div()
                    .flex_1()
                    .flex_basis(px(0.0))
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(
                        heading
                            .clone()
                            .map(|h| div().text_size(theme::size(16.0)).child(h)),
                    )
                    .children(picture.caption.clone().map(weak))
                    .children(problems)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .relative()
                            .child(div().absolute().inset_0().child(element(name, which, cx))),
                    )
            })
            .collect();
        let pointed = self.pictures.iter().find_map(|(_, p)| pointed_out(p));
        div()
            .id("matrix")
            .debug_selector(|| "matrix".into())
            .size_full()
            // A short pane scrolls, rather than leave the picture no room.
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(theme::size(14.0))
            .children(self.notes.clone().into_iter().map(weak))
            .child(
                div()
                    .flex_1()
                    .min_h(theme::size(LEAST_PICTURE + 30.0))
                    .w_full()
                    .flex()
                    .gap_4()
                    .children(panes),
            )
            .child(weak(
                "Drag to move, scroll to zoom, double-click to see it whole. Click a cell to \
                 point at it."
                    .to_owned(),
            ))
            .children(pointed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::fixture;

    /// A model whose Structural tab has a spy-plot with three blocks, an incidence matrix
    /// and Matching ▶: every kind of picture.
    const MODEL: &str = "MixedLoop";

    fn incidence(page: &Value) -> Picture {
        let m = &page["matrices"]["structural"]["incidence"];
        assert!(
            m["equations"].is_array(),
            "Structural has an incidence matrix"
        );
        Picture::new(Kind::Incidence, m, Vec::new())
    }

    fn spy(page: &Value) -> Picture {
        let m = &page["matrices"]["structural"]["spy"];
        assert!(m["blocks"].is_array(), "Structural has a spy-plot");
        Picture::new(Kind::Spy, m, Vec::new())
    }

    /// A picture painted into a pane: the camera knows where it is.
    fn shown(mut picture: Picture) -> Picture {
        let pane = Bounds::new(point(px(0.0), px(0.0)), size(px(600.0), px(600.0)));
        let whole = size(picture.columns as f32, picture.rows as f32);
        picture
            .camera
            .settle(pane, whole, |_| size(NO_NAMES_MARGIN, NO_NAMES_MARGIN));
        picture
    }

    /// The middle of a cell, on the screen.
    fn middle(picture: &Picture, row: usize, column: usize) -> Point<Pixels> {
        picture.camera.at(column as f32 + 0.5, row as f32 + 0.5)
    }

    /// Every mark HRW writes for Matching ▶ (`matrix_marks::Mark::to_json`, in the pair
    /// marks and in each frame) is read, none dropped for a kind this file does not know.
    #[test]
    fn every_mark_the_writer_draws_is_read() {
        let page = fixture::page(MODEL);
        let replay = &page["replays"]["structural"]["MatchingAnim"];
        let mut written: Vec<&Value> = items(&replay["pair_marks"]).iter().collect();
        for frame in items(&replay["frames"]) {
            written.extend(items(&frame["marks"]));
        }
        assert!(written.len() > 2, "the replay has marks to read");
        for mark in &written {
            let read = Mark::new(mark).unwrap_or_else(|| panic!("unread mark {mark}"));
            let (r, col) = (number(&mark["r"]), number(&mark["col"]));
            let at = match read {
                Mark::Row(r, _) => (r, col),
                Mark::Cell(r, c, ..) | Mark::Dot(r, c, ..) | Mark::Stroke(r, c, ..) => (r, c),
            };
            assert_eq!(at, (r, col), "{mark} lands in its own cell");
        }
        let moved = Mark::new(written[0]).expect("a pair mark").moved(3, 4);
        assert!(matches!(moved, Mark::Cell(3, 4, ..) | Mark::Dot(3, 4, ..)));
    }

    /// A picture never has more rows than it has equations to paint them from.
    #[test]
    fn rows_are_never_more_than_their_equations() {
        let m = serde_json::json!({
            "n_equations": 3, "n_unknowns": 2,
            "equations": [{ "unknown_columns": [0] }],
        });
        assert_eq!(Picture::new(Kind::Incidence, &m, Vec::new()).rows, 1);
    }

    /// The pointer's cell is the cell painted under it, and its words are the cell's.
    #[test]
    fn the_pointer_names_the_cell_under_it() {
        let page = fixture::page(MODEL);
        let picture = shown(incidence(&page));
        assert_eq!(
            picture.rows,
            number(&page["matrices"]["structural"]["incidence"]["n_equations"])
        );
        let (row, column) = (picture.rows - 1, picture.columns - 1);
        assert_eq!(
            picture.under(middle(&picture, row, column)),
            Some((row, column))
        );
        assert_eq!(
            picture.under(point(px(-5.0), px(-5.0))),
            None,
            "off the pane"
        );
        let row = (0..picture.rows)
            .rfind(|r| !picture.cells[*r].0.is_empty())
            .expect("a row uses an unknown");
        let filled = picture.cells[row].0[0];
        let said = Picture::says((row, filled), &picture);
        assert_eq!(said[0].1, text(&picture.says["filled"]));
        let unknown = picture.unknowns[filled].clone();
        assert_eq!(said.last().map(|(_, t)| t.clone()), Some(unknown));
        let path = picture.subject((row, filled)).expect("a row is pointed at");
        assert_eq!(path.last(), Some(&Seg::Index(row)));
    }

    /// The columns shown unmatched are exactly those no equation is matched with.
    #[test]
    fn unmatched_columns_are_the_ones_no_row_took() {
        let page = fixture::page(MODEL);
        let picture = incidence(&page);
        let taken: Vec<usize> = picture.cells.iter().filter_map(|(_, m)| *m).collect();
        for c in 0..picture.columns {
            assert_eq!(
                picture.unmatched_columns.contains(&c),
                !taken.contains(&c),
                "{c}"
            );
        }
        let cells = vec![(vec![0, 1], Some(1))];
        assert_eq!(unmatched_columns(Kind::Incidence, 3, &cells), vec![0, 2]);
        assert!(unmatched_columns(Kind::Replay, 3, &cells).is_empty());
    }

    /// The spy-plot answers only inside a block, and pointing names that block.
    #[test]
    fn a_spy_plot_points_at_its_blocks() {
        let page = fixture::page(MODEL);
        let picture = shown(spy(&page));
        let block = &picture.blocks[0];
        let (start, index) = (block.start, block.index);
        assert_eq!(
            picture.under(middle(&picture, start, start)),
            Some((start, start))
        );
        let path = picture.subject((start, start)).expect("a block");
        assert_eq!(
            path[path.len() - 2..],
            [Seg::Key("blocks".into()), Seg::Index(index)]
        );
        if picture.rows > 1 && picture.blocks.iter().all(|b| b.size == 1) {
            assert_eq!(
                picture.under(middle(&picture, 0, 1)),
                None,
                "between blocks"
            );
        }
    }

    /// A followed name lights the column, or the blocks, the page data gives it.
    #[test]
    fn a_followed_name_lights_what_the_writer_said() {
        let page = fixture::page(MODEL);
        let mut picture = incidence(&page);
        let follow = picture.follow.as_object().expect("a follow map").clone();
        let (name, column) = follow.iter().next().expect("a followable name");
        picture.follow(std::slice::from_ref(name));
        assert_eq!(
            picture.followed_columns(),
            column
                .as_u64()
                .map(|c| c as usize)
                .into_iter()
                .collect::<Vec<_>>()
        );
        picture.follow(&[]);
        assert!(picture.followed_columns().is_empty());
        // Two names followed together light both their columns.
        let two: Vec<String> = follow.keys().take(2).cloned().collect();
        picture.follow(&two);
        assert_eq!(picture.followed_columns().len(), two.len());

        let mut picture = spy(&page);
        let follow = picture.follow.as_object().expect("a follow map").clone();
        let (name, blocks) = follow.iter().next().expect("a followable name");
        picture.follow(std::slice::from_ref(name));
        let expected: Vec<usize> = items(blocks).iter().map(number).collect();
        assert_eq!(picture.followed_blocks(), expected);
    }

    /// Column names take as many lines as keep neighbours apart, within the limit.
    #[test]
    fn column_names_take_enough_lines() {
        assert_eq!(levels(0.0, 100.0), 1);
        assert_eq!(levels(50.0, 20.0), 3, "60 px of name over 20 px columns");
        assert_eq!(levels(10_000.0, 16.0), MOST_LEVELS);
    }

    /// **Every name fits in the margin made for it**, measured with real text shaping:
    /// row names in the margin's width, column names in the lines above. A larger text
    /// size is measured again rather than read from the last measurement, and a camera
    /// too far out for names leaves only the narrow margin.
    #[test]
    fn every_name_fits_in_its_margin() {
        let shaping = std::sync::Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans"));
        let dispatcher = gpui::TestDispatcher::new(1);
        let mut app = gpui::TestAppContext::build_with_text_system(dispatcher, None, shaping);
        let page = fixture::page(MODEL);
        let mut picture = incidence(&page);
        let cx = app.add_empty_window();
        let mut widths = Vec::new();
        cx.update(|window, _| {
            for text in [1.0, 2.0] {
                picture.text = text;
                picture.measure_names(window);
                let width = |name: &SharedString| {
                    f32::from(shape_name(name, rgb(theme::WEAK), text, window).width)
                };
                let scale = NAMES_FROM * text;
                let margin = picture.margin(scale);
                for name in &picture.row_names {
                    assert!(
                        width(name) + NAME_GAP <= margin.width + 1e-3,
                        "row name {name} is wider than its margin {}",
                        margin.width
                    );
                }
                let lines = levels(picture.name_widths.columns, scale);
                assert!(lines < MOST_LEVELS, "this model's names need no clamp");
                for name in &picture.column_names {
                    assert!(
                        width(name) + NAME_SPACING <= lines as f32 * scale + 1e-3,
                        "column name {name} overlaps the next one on its line"
                    );
                }
                assert_eq!(margin.height, lines as f32 * LEVEL * text + NAME_GAP);
                let too_far = picture.margin(scale * 0.5);
                assert_eq!(too_far, size(NO_NAMES_MARGIN, NO_NAMES_MARGIN));
                widths.push(margin.width);
            }
        });
        assert!(
            widths[1] > widths[0] * 1.5,
            "twice the text is measured again: {widths:?}"
        );
    }
}
