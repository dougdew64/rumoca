//! **The grid of the stack map**, drawn as an SVG from `docs/stack-map.json`: layers as rows,
//! ideas as cells coloured by what HRW does for them, links as lines between cells.
//!
//! The colour is repeated in the cell's border and in the legend's words, so the grid can be
//! read without telling the colours apart. It describes HRW, never its user.

use std::fmt::Write as _;

use crate::stack_map::{Level, StackMap};

const LEFT: usize = 150;
const CELL_W: usize = 112;
const CELL_H: usize = 58;
const GAP_X: usize = 8;
/// Between rows: the room the links' lines are seen in.
const GAP_Y: usize = 44;
const TOP: usize = 50;
/// Characters that fit on one line of a cell.
const CELL_CHARS: usize = 17;

/// Fill, border and dash for a level.
fn paint(level: Level) -> (&'static str, &'static str, &'static str) {
    match level {
        Level::Shows => ("#b7e1c1", "#1f7a3a", ""),
        Level::Proposed => ("#e4e6ea", "#7a828c", ""),
        Level::PointsTo => ("#fde7a9", "#a87400", ""),
        Level::Nothing => ("#ffffff", "#9aa0a6", " stroke-dasharray=\"4 3\""),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Break a name into lines at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("never empty");
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

impl StackMap {
    /// Each idea's cell, as its top left corner, in the order of `ideas`.
    fn cells(&self) -> Vec<(usize, usize)> {
        let mut used = vec![0; self.layers.len()];
        self.ideas
            .iter()
            .map(|idea| {
                let layer = idea.id.split('.').next().unwrap_or_default();
                let row = self.layers.iter().position(|l| l.id == layer).unwrap_or(0);
                let column = used[row];
                used[row] += 1;
                (
                    LEFT + column * (CELL_W + GAP_X),
                    TOP + row * (CELL_H + GAP_Y),
                )
            })
            .collect()
    }

    pub fn to_svg(&self) -> String {
        let cells = self.cells();
        let width = cells.iter().map(|c| c.0).max().unwrap_or(0) + CELL_W + 12;
        let links_top = TOP + self.layers.len() * (CELL_H + GAP_Y) + 10;
        let link_rows = self.links.len().div_ceil(2);
        let height = links_top + link_rows * 18 + 8;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" \
             font-family=\"sans-serif\" font-size=\"11\">\n\
             <rect width=\"{width}\" height=\"{height}\" fill=\"#ffffff\"/>\n"
        );
        self.draw_legend(&mut out);
        self.draw_links(&cells, &mut out);
        for (row, layer) in self.layers.iter().enumerate() {
            let y = TOP + row * (CELL_H + GAP_Y) + CELL_H / 2;
            for (n, line) in wrap(&layer.title, 18).iter().enumerate() {
                let _ = writeln!(
                    out,
                    "<text x=\"8\" y=\"{}\" font-size=\"13\" font-weight=\"bold\">{}</text>",
                    y + n * 16,
                    escape(line)
                );
            }
        }
        for (idea, &(x, y)) in self.ideas.iter().zip(&cells) {
            let level = idea.level();
            let (fill, border, dash) = paint(level);
            let _ = writeln!(
                out,
                "<g><title>{}: {}</title><rect x=\"{x}\" y=\"{y}\" width=\"{CELL_W}\" height=\"{CELL_H}\" \
                 rx=\"5\" fill=\"{fill}\" stroke=\"{border}\"{dash}/>",
                idea.id,
                level.label()
            );
            for (n, line) in wrap(&idea.name, CELL_CHARS).iter().enumerate() {
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\">{}</text>",
                    x + 6,
                    y + 14 + n * 12,
                    escape(line)
                );
            }
            let numbers: Vec<String> = self
                .links
                .iter()
                .enumerate()
                .filter(|(_, l)| l.path.contains(&idea.id))
                .map(|(n, _)| (n + 1).to_string())
                .collect();
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" font-size=\"9\" fill=\"#3b4a9f\" text-anchor=\"end\">{}</text></g>",
                x + CELL_W - 5,
                y + CELL_H - 5,
                numbers.join(" ")
            );
        }
        for (n, link) in self.links.iter().enumerate() {
            let x = 8 + (n / link_rows) * (width / 2);
            let _ = writeln!(
                out,
                "<text x=\"{x}\" y=\"{}\"><tspan font-weight=\"bold\" fill=\"#3b4a9f\">{}</tspan> {} \
                 <tspan fill=\"#5f6368\">({})</tspan></text>",
                links_top + (n % link_rows) * 18 + 8,
                n + 1,
                escape(&link.name),
                link.level().label()
            );
        }
        out.push_str("</svg>\n");
        out
    }

    fn draw_legend(&self, out: &mut String) {
        let mut x = LEFT;
        for level in Level::ALL {
            let (fill, border, dash) = paint(level);
            let _ = writeln!(
                out,
                "<rect x=\"{x}\" y=\"12\" width=\"22\" height=\"16\" rx=\"3\" fill=\"{fill}\" \
                 stroke=\"{border}\"{dash}/><text x=\"{}\" y=\"24\" font-size=\"12\">HRW: {}</text>",
                x + 28,
                level.label()
            );
            x += 150;
        }
        let _ = writeln!(
            out,
            "<text x=\"{x}\" y=\"24\" font-size=\"12\" fill=\"#3b4a9f\">Lines and numbers: links \
             (dashed when HRW does not show the link)</text>"
        );
    }

    /// Lines behind the cells, from one step of a link's path to the next.
    fn draw_links(&self, cells: &[(usize, usize)], out: &mut String) {
        for link in &self.links {
            let dash = match link.level() {
                Level::Shows => "",
                _ => " stroke-dasharray=\"5 4\"",
            };
            let at = |id: &String| {
                let n = self.ideas.iter().position(|i| &i.id == id)?;
                Some((cells[n].0 + CELL_W / 2, cells[n].1))
            };
            for pair in link.path.windows(2) {
                let (Some(a), Some(b)) = (at(&pair[0]), at(&pair[1])) else {
                    continue;
                };
                let (upper, lower) = if a.1 <= b.1 { (a, b) } else { (b, a) };
                let path = if upper.1 == lower.1 {
                    // Two cells in one row: an arc in the gap below them.
                    let y = upper.1 + CELL_H;
                    let low = y + GAP_Y - 8;
                    format!(
                        "M{} {y}C{} {low} {} {low} {} {y}",
                        upper.0, upper.0, lower.0, lower.0
                    )
                } else {
                    let (y1, y2) = (upper.1 + CELL_H, lower.1);
                    let bend = GAP_Y / 2;
                    format!(
                        "M{} {y1}C{} {} {} {} {} {y2}",
                        upper.0,
                        upper.0,
                        y1 + bend,
                        lower.0,
                        y2 - bend,
                        lower.0
                    )
                };
                let _ = writeln!(
                    out,
                    "<path d=\"{path}\" fill=\"none\" stroke=\"#3b4a9f\" stroke-opacity=\"0.55\" \
                     stroke-width=\"1.5\"{dash}><title>{}</title></path>",
                    escape(&link.name)
                );
            }
        }
    }
}
