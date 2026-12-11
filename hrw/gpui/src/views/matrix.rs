//! Spy-plot and Incidence, painted: which equation uses which unknown, and what was matched
//! with what (`hrw::report_matrix`). The same picture, with a frame's marks over it, is the
//! canvas of Matching ▶.
//!
//! **Painted, not built of elements.** A model of 5,000 equations has 25 million cells. An
//! element for each is out of the question, so the picture is one `canvas` that paints the
//! cells on screen, and the pointer's position is turned back into a cell by arithmetic
//! (`Camera::units`).

use gpui::{
    Bounds, ContentMask, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Rgba,
    ScrollEvent, Size, TextAlign, TextRun, Window, canvas, div, fill, font, outline, point, px,
    rgb, size,
};
use hrw::bridge::Seg;
use hrw::colors;

use super::camera::Camera;
use super::*;

/// Cells get a grid from this many pixels across, and names from this many.
/// The least height a picture is drawn in, at the normal text size.
pub(crate) const LEAST_PICTURE: f32 = 200.0;
const GRID_FROM: f32 = 6.0;
const NAMES_FROM: f32 = 16.0;
const NAME_SIZE: f32 = 11.0;
/// The height of one line of column names.
const LEVEL: f32 = 14.0;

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

/// One mark of a replay's frame.
#[derive(Debug, Clone)]
pub(crate) enum Mark {
    Row(usize, Rgba),
    Column(usize, Rgba),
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
            "col" => Self::Column(c, colour),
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
            Self::Column(_, c) => Self::Column(column, c),
            Self::Cell(_, _, inset, c) => Self::Cell(row, column, inset, c),
            Self::Dot(_, _, radius, c) => Self::Dot(row, column, radius, c),
            Self::Stroke(_, _, width, c) => Self::Stroke(row, column, width, c),
        }
    }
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
    /// The equation and the unknown in full, for the pointer.
    equations: Vec<(String, String)>,
    unknowns: Vec<String>,
    says: Value,
    /// What to light for each variable: a column, or a spy-plot's blocks.
    follow: Value,
    /// Where in the stage's report this matrix is.
    path: Vec<Seg>,
    marks: Vec<Mark>,
    followed: Option<String>,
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
        let rows = number(if spy { &m["n"] } else { &m["n_equations"] });
        let columns = number(if spy { &m["n"] } else { &m["n_unknowns"] });
        let equations = items(&m["equations"]);
        let indices = |v: &Value| items(v).iter().map(number).collect::<Vec<_>>();
        let cells: Vec<(Vec<usize>, Option<usize>)> = equations
            .iter()
            .map(|e| {
                let matched = e["matched_column"].as_u64().map(|c| c as usize);
                (indices(&e["unknown_columns"]), matched)
            })
            .collect();
        let mut unmatched = vec![kind == Kind::Incidence; columns];
        for column in cells.iter().filter_map(|(_, matched)| *matched) {
            if let Some(unmatched) = unmatched.get_mut(column) {
                *unmatched = false;
            }
        }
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
            unmatched_columns: (0..columns).filter(|c| unmatched[*c]).collect(),
            blocks: blocks.collect(),
            outlines: outlines.collect(),
            row_names: names("rows"),
            column_names: names("cols"),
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
            followed: None,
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

    pub(crate) fn follow(&mut self, name: Option<&str>) {
        self.followed = name.map(str::to_owned);
    }

    pub(crate) fn set_marks(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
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

    /// What the pointer shows for a cell, as `(kind, text)` lines.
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
            let filled = of.cells[row].0.contains(&column);
            out.push(line(
                "strong",
                &said(if filled { "filled" } else { "empty" }),
            ));
        }
        out.push(line("weak", &said("row")));
        out.push(line("mono", shown));
        if !label.is_empty() && label != *shown {
            out.push(line("weak", &label));
        }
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
        self.camera.aim(column + 0.5, row as f32 + 0.5, 24.0);
        true
    }

    // ---- Painting ----

    /// The room the names need: rows' to the left, columns' in lines above.
    fn margin(&self, scale: f32) -> Size<f32> {
        if scale < NAMES_FROM * self.text {
            return size(12.0, 12.0);
        }
        let longest = |names: &[SharedString]| {
            let letters = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
            letters as f32 * NAME_SIZE * self.text * 0.56
        };
        let levels = levels(longest(&self.column_names), scale);
        size(
            longest(&self.row_names) + 16.0,
            levels as f32 * LEVEL * self.text + 16.0,
        )
    }

    fn paint(&mut self, pane: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let whole = size(self.columns as f32, self.rows as f32);
        self.text = theme::scale(window);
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

        window.paint_quad(fill(camera.area(0.0, 0.0, wide, high), rgb(0x161616)));
        let unmatched = band(theme::tint(colors::UNMATCHED_BAND), 0.15);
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
        let followed = self.followed.as_ref().map(|name| &self.follow[name]);
        let followed_column = followed.and_then(Value::as_u64).map(|c| c as usize);
        // On a replay the followed column goes over the frame's marks; here, under them.
        if self.kind == Kind::Incidence
            && let Some(c) = followed_column
        {
            window.paint_quad(fill(column_band(c), theme::tracked_fill()));
        }
        if self.kind == Kind::Incidence
            && let Some((r, c)) = hovered
        {
            let cross = band(theme::tint(colors::INCIDENCE_HOVER), 0.12);
            window.paint_quad(fill(row_band(r), cross));
            window.paint_quad(fill(column_band(c), cross));
        }
        if camera.scale >= GRID_FROM {
            let line = rgb(0x2c2c2c);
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
            self.paint_blocks(hovered, followed, &rows, window);
            return;
        }
        let plain = band(
            theme::tint(colors::INCIDENCE_CELL),
            if self.kind == Kind::Replay { 0.4 } else { 1.0 },
        );
        let lit = theme::tint(colors::INCIDENCE_HOVER);
        for r in rows.clone() {
            for c in self.cells[r].0.iter().filter(|c| columns.contains(c)) {
                let colour = if hovered == Some((r, *c)) && self.kind == Kind::Incidence {
                    lit
                } else {
                    plain
                };
                window.paint_quad(fill(cell(r, *c, 0.08), colour));
            }
        }
        if self.kind == Kind::Incidence {
            let marker = theme::tint(colors::MATCHED_MARKER);
            for r in rows.clone() {
                if let Some(c) = self.cells[r].1 {
                    let (area, radius) = dot(r, c, 0.2);
                    window.paint_quad(fill(area, marker).corner_radii(radius));
                }
            }
        }
        for (area, coupled) in &self.outlines {
            let (at, of) = (area.origin, area.size);
            let area = camera.area(at.x, at.y, of.width, of.height);
            let colour = theme::tint(colors::BLT_BOUNDARY);
            window.paint_quad(
                outline(area, colour, gpui::BorderStyle::Solid).border_widths(px(if *coupled {
                    2.5
                } else {
                    1.5
                })),
            );
        }
        for mark in &self.marks {
            match mark {
                Mark::Row(r, c) => window.paint_quad(fill(row_band(*r), *c)),
                Mark::Column(column, c) => window.paint_quad(fill(column_band(*column), *c)),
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
        if self.kind == Kind::Replay
            && let Some(c) = followed_column
        {
            window.paint_quad(fill(column_band(c), theme::tracked_fill()));
        }
    }

    /// The spy-plot: the blocks down the diagonal, the coupled ones boxed.
    fn paint_blocks(
        &self,
        hovered: Option<(usize, usize)>,
        followed: Option<&Value>,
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
                window.paint_quad(outline(area, coupled, solid).border_widths(px(1.5)));
            }
            for i in block.start..block.start + block.size {
                let mut area = camera.area(i as f32 + 0.12, i as f32 + 0.12, 0.76, 0.76);
                area.size.width = area.size.width.max(px(1.0));
                area.size.height = area.size.height.max(px(1.0));
                window.paint_quad(fill(area, matched));
            }
        }
        if let Some(block) = hovered.and_then(|(r, c)| self.block_at(r, c)) {
            let colour = if block.coupled { coupled } else { matched };
            window.paint_quad(outline(boxed(block, 0.04), colour, solid).border_widths(px(2.5)));
        }
        for i in followed.map(items).unwrap_or_default() {
            if let Some(block) = self.blocks.get(number(i)) {
                let area = boxed(block, 0.04);
                window.paint_quad(outline(area, theme::followed(), solid).border_widths(px(2.5)));
            }
        }
    }

    /// Row names to the left of the matrix. Column names above it, level, in as many lines
    /// as keep neighbours apart, each with a thin line down to its column.
    fn paint_names(&self, window: &mut Window, cx: &mut App) {
        let camera = &self.camera;
        let shape = |name: &SharedString, followed: bool, window: &Window| {
            let colour = if followed {
                theme::followed()
            } else {
                rgb(theme::WEAK)
            };
            let run = TextRun {
                len: name.len(),
                font: font(theme::SANS),
                color: colour.into(),
                ..Default::default()
            };
            window
                .text_system()
                .shape_line(name.clone(), px(NAME_SIZE * self.text), &[run], None)
        };
        let line_height = px(LEVEL * self.text);
        for r in camera.visible(self.rows, true) {
            let Some(name) = self.row_names.get(r) else {
                continue;
            };
            let line = shape(name, false, window);
            let edge = camera.at(0.0, r as f32 + 0.5);
            let at = point(edge.x - line.width - px(6.0), edge.y - line_height / 2.0);
            // A name that cannot be drawn leaves the matrix itself intact.
            let _ = line.paint(at, line_height, TextAlign::Left, None, window, cx);
        }
        let columns = camera.visible(self.columns, false);
        let names = self.column_names.get(columns.clone()).unwrap_or_default();
        let followed = self.followed.as_ref().map(|name| &self.follow[name]);
        let followed = followed.and_then(Value::as_u64).map(|c| c as usize);
        let lines: Vec<_> = names
            .iter()
            .zip(columns.clone())
            .map(|(name, c)| shape(name, followed == Some(c), window))
            .collect();
        let widest = lines.iter().map(|l| f32::from(l.width)).fold(0.0, f32::max);
        let levels = levels(widest, camera.scale);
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

/// How many lines column names need so that two on one line never touch: a name is
/// `widest` pixels at most, and neighbours on one line are `levels` columns apart.
fn levels(widest: f32, scale: f32) -> usize {
    (((widest + 10.0) / scale).ceil() as usize).clamp(1, 12)
}

/// Something that shows a [`Picture`]: the pointer moves it, and asks it what it is over.
pub(crate) trait Shows: Sized + 'static {
    fn picture(&mut self, which: usize) -> Option<&mut Picture>;
    /// A cell was clicked, and this is what it names.
    fn clicked(&mut self, _subject: Vec<Seg>, _cx: &mut Context<Self>) {}
}

/// The element that paints a picture and takes the pointer for it.
pub(crate) fn element<V: Shows>(
    name: &'static str,
    which: usize,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let this = cx.entity();
    div()
        .id((name, which))
        .debug_selector(move || format!("picture:{name}"))
        .size_full()
        .cursor_grab()
        .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
            if let Some(picture) = this.picture(which) {
                let wheel = event.delta.pixel_delta(px(20.0)).y;
                picture.camera.zoom(event.position, wheel);
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if let Some(picture) = this.picture(which) {
                    if event.click_count == 2 {
                        picture.camera.fit();
                    } else {
                        picture.camera.grab(event.position);
                    }
                    cx.notify();
                }
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if let Some(picture) = this.picture(which) {
                picture.pointer = Some(event.position);
                if event.pressed_button != Some(MouseButton::Left) {
                    picture.camera.release();
                } else {
                    picture.camera.drag(event.position);
                }
                cx.notify();
            }
        }))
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
        .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
            if !*inside && let Some(picture) = this.picture(which) {
                picture.pointer = None;
                cx.notify();
            }
        }))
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

    /// How large a cell of the first picture is on screen, and what the pointer is over.
    pub fn looking_at(&self) -> Option<(f32, Option<(usize, usize)>)> {
        let (_, picture) = self.pictures.first()?;
        let under = picture.pointer.and_then(|at| picture.under(at));
        Some((picture.camera.scale, under))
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
    fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        for (_, picture) in &mut self.pictures {
            picture.follow(name);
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
