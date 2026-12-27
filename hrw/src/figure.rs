//! **Figures and films a walk shows, drawn from the run** (Doug, 2026-12-27).
//!
//! `crate::diagram` draws the compile's trees; this draws what a **run** did: how the solver
//! spent its steps, what one event did to it, where the reactivity came from. The rule is the
//! same. **A walk names a figure and the variables it is about; it never places a shape.**
//! Every point is read from the run's own record (its samples, its accepted steps, its
//! events), so a figure cannot show something the run did not do.
//!
//! **A film is a figure with more than one frame.** [`Figure`] holds what never moves
//! (`base`), layers that are uncovered from left to right as the film plays (`layers`, each
//! with its own edge in each frame), and what is drawn fresh in each frame. Both surfaces
//! play the same list: the report as SVG ([`Figure::to_json`]), the window by painting it
//! (`gpui/src/views/film.rs`). Neither computes anything (charter Decision 24).
//!
//! **Nothing is interpolated.** A curve is straight between recorded samples, as the plots
//! draw it, and a film that moves through time stops only at recorded samples or at accepted
//! steps. Where a figure adds HRW's own arithmetic (a sum, a difference in time), its
//! caption says so.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::colors::{self, rgb24};
use crate::walk_marks::{Run, evaluate, numbers};

/// Every figure's width, in the units its shapes are placed in. Both surfaces scale a figure
/// to the room it has, so this fixes proportions, not pixels.
pub const WIDTH: f32 = 560.0;

/// The most frames a film has: enough to look smooth, few enough to keep in a page.
const MAX_FRAMES: usize = 150;

/// How many words a second a reader is given for a caption, before the film goes on
/// (HCF's films use the same idea: `pages/src/scram.js`, `read`).
const WORDS_PER_SECOND: f32 = 3.2;

// ---- What a walk asks for ----

/// A caption: words shown from a time in the run on, with the film held while they are read.
/// `at` is an expression over the run and `text` may carry number marks (`crate::walk_marks`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caption {
    pub at: String,
    pub text: String,
}

/// A horizontal line across a plot, at a value: `{ "at": "530", "label": "530 MW" }`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub at: String,
    pub label: String,
}

/// One part of a balance: a variable of the run, and what to call it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub var: String,
    pub label: String,
    pub colour: Hue,
}

/// The colours a walk may give a balance's parts. Names, not values, so both surfaces and
/// every walk use the same ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hue {
    Blue,
    Orange,
    Red,
    Green,
    Violet,
    Grey,
}

impl Hue {
    fn ink(self) -> Ink {
        Ink::Rgb(match self {
            Self::Blue => 0x4d9de0,
            Self::Orange => 0xf28c28,
            Self::Red => 0xe5605a,
            Self::Green => 0x5fb865,
            Self::Violet => 0xa57de0,
            Self::Grey => 0x9a9a9a,
        })
    }
}

/// **The figure a stop asks for.** Each kind names variables of the run and nothing else
/// about the picture.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FigureSpec {
    /// **The run as the solver lived it**, a film: curves against the clock, and below them
    /// the solver's steps one after another, so the reader sees where the work went.
    Solver {
        show: Vec<String>,
        #[serde(default)]
        level: Option<Level>,
        #[serde(default)]
        captions: Vec<Caption>,
    },
    /// **One event under a microscope**, a film: the steps up to it, the crossing, what was
    /// kept, and the climb back. `event` counts from 1, as `event(N)` does.
    Event {
        event: usize,
        /// The variable drawn above the steps. For a state event, its root's own left side
        /// when this is absent.
        #[serde(default)]
        show: Option<String>,
    },
    /// **A sum and its parts, through time**, a film: each term added to the last, ending at
    /// the total. Refused if the terms do not add up to `total` at every sample shown.
    Balance {
        terms: Vec<Term>,
        total: String,
        /// What to divide by, as an expression (`param(soviet.beta)`), and its symbol.
        unit: String,
        symbol: String,
        /// A value of the total worth a line across the figure, in `symbol`s.
        #[serde(default)]
        level: Option<Level>,
        /// A variable drawn beneath, on a logarithmic axis.
        beside: String,
        from: String,
        to: String,
        #[serde(default)]
        captions: Vec<Caption>,
    },
    /// **Whose event it was, and who paid**: a row for each component that owns a relation,
    /// and the solver's one order below them all.
    Lanes { from: String, to: String },
    /// **When each variable passed a value, against a recorded time.**
    Crossings {
        of: Vec<String>,
        above: String,
        record: Level,
        symbol: String,
    },
}

// ---- What a surface draws ----

/// A colour by what it is for, so a figure reads on a light page and a dark one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// The surface's text colour.
    Text,
    /// The surface's background.
    Ground,
    Rgb(u32),
}

/// An ink, and how solid it is (1 is solid).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub ink: Ink,
    pub alpha: f32,
}

const fn solid(ink: Ink) -> Paint {
    Paint { ink, alpha: 1.0 }
}

const fn faint(ink: Ink, alpha: f32) -> Paint {
    Paint { ink, alpha }
}

const TEXT: Paint = solid(Ink::Text);
const WEAK: Paint = faint(Ink::Text, 0.62);
const RULE: Paint = faint(Ink::Text, 0.22);

/// Where a word sits against its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// One thing to draw. Places are in the figure's own units ([`WIDTH`] across, y down).
#[derive(Debug, Clone, PartialEq)]
pub enum FigureShape {
    Line {
        points: Vec<(f32, f32)>,
        width: f32,
        paint: Paint,
        dashed: bool,
    },
    Bar {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        paint: Paint,
    },
    Dot {
        x: f32,
        y: f32,
        r: f32,
        paint: Paint,
        /// Only the ring, for something no longer there.
        hollow: bool,
    },
    /// `y` is the middle of the word's height.
    Words {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        anchor: Anchor,
        paint: Paint,
        bold: bool,
    },
}

/// One moment of a film.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The time in the run, for finding the frame a caption belongs to.
    t: f64,
    /// A line of facts read from the run.
    pub heading: String,
    /// The sentence under it.
    pub words: String,
    /// How long this frame stays when the film plays.
    pub hold_ms: u32,
    /// How far each layer is uncovered, from the left edge.
    pub edges: Vec<f32>,
    pub shapes: Vec<FigureShape>,
}

/// **A figure as both surfaces draw it.**
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    pub height: f32,
    pub base: Vec<FigureShape>,
    pub layers: Vec<Vec<FigureShape>>,
    /// At least one. A film stands still on its last frame until it is played.
    pub frames: Vec<Frame>,
    /// What the figure was drawn from, and what it leaves out.
    pub note: String,
}

impl Figure {
    pub fn is_film(&self) -> bool {
        self.frames.len() > 1
    }

    /// The form the report's page plays: each layer and frame already SVG.
    pub fn to_json(&self) -> Value {
        json!({
            "width": WIDTH,
            "height": self.height,
            "base": svg(&self.base),
            "layers": self.layers.iter().map(|l| svg(l)).collect::<Vec<_>>(),
            "frames": self.frames.iter().map(|f| json!({
                "heading": f.heading,
                "words": f.words,
                "ms": f.hold_ms,
                "edges": f.edges,
                "svg": svg(&f.shapes),
            })).collect::<Vec<_>>(),
            "note": self.note,
        })
    }
}

fn svg_paint(paint: Paint) -> (String, f32) {
    let colour = match paint.ink {
        Ink::Text => "currentColor".to_owned(),
        Ink::Ground => "var(--vscode-editor-background, #1e1e1e)".to_owned(),
        Ink::Rgb(rgb) => format!("#{rgb:06x}"),
    };
    (colour, paint.alpha)
}

/// Shapes as SVG elements, without the `<svg>` around them.
fn svg(shapes: &[FigureShape]) -> String {
    let mut out = String::new();
    for shape in shapes {
        match shape {
            FigureShape::Line {
                points,
                width,
                paint,
                dashed,
            } => {
                let (colour, alpha) = svg_paint(*paint);
                let points: Vec<String> = points
                    .iter()
                    .map(|(x, y)| format!("{x:.1},{y:.1}"))
                    .collect();
                let dash = if *dashed {
                    " stroke-dasharray=\"4 3\""
                } else {
                    ""
                };
                out.push_str(&format!(
                    "<polyline points=\"{}\" fill=\"none\" stroke=\"{colour}\" \
                     stroke-opacity=\"{alpha}\" stroke-width=\"{width}\"{dash}/>",
                    points.join(" ")
                ));
            }
            FigureShape::Bar { x, y, w, h, paint } => {
                let (colour, alpha) = svg_paint(*paint);
                out.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" \
                     fill=\"{colour}\" fill-opacity=\"{alpha}\"/>"
                ));
            }
            FigureShape::Dot {
                x,
                y,
                r,
                paint,
                hollow,
            } => {
                let (colour, alpha) = svg_paint(*paint);
                let style = if *hollow {
                    format!("fill=\"none\" stroke=\"{colour}\" stroke-opacity=\"{alpha}\"")
                } else {
                    format!("fill=\"{colour}\" fill-opacity=\"{alpha}\"")
                };
                out.push_str(&format!(
                    "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r}\" {style}/>"
                ));
            }
            FigureShape::Words {
                x,
                y,
                text,
                size,
                anchor,
                paint,
                bold,
            } => {
                let (colour, alpha) = svg_paint(*paint);
                let anchor = match anchor {
                    Anchor::Start => "start",
                    Anchor::Middle => "middle",
                    Anchor::End => "end",
                };
                let weight = if *bold { " font-weight=\"600\"" } else { "" };
                out.push_str(&format!(
                    "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" \
                     text-anchor=\"{anchor}\" dominant-baseline=\"central\" \
                     fill=\"{colour}\" fill-opacity=\"{alpha}\"{weight}>{}</text>",
                    crate::compile_report::escape_html(text)
                ));
            }
        }
    }
    out
}

// ---- Small makers, so the figures below read as pictures ----

fn line(points: Vec<(f32, f32)>, width: f32, paint: Paint) -> FigureShape {
    FigureShape::Line {
        points,
        width,
        paint,
        dashed: false,
    }
}

fn dashes(points: Vec<(f32, f32)>, width: f32, paint: Paint) -> FigureShape {
    FigureShape::Line {
        points,
        width,
        paint,
        dashed: true,
    }
}

fn dot(x: f32, y: f32, r: f32, paint: Paint) -> FigureShape {
    FigureShape::Dot {
        x,
        y,
        r,
        paint,
        hollow: false,
    }
}

fn words(x: f32, y: f32, text: impl Into<String>, anchor: Anchor, paint: Paint) -> FigureShape {
    FigureShape::Words {
        x,
        y,
        text: text.into(),
        size: 11.0,
        anchor,
        paint,
        bold: false,
    }
}

fn title(x: f32, y: f32, text: impl Into<String>) -> FigureShape {
    FigureShape::Words {
        x,
        y,
        text: text.into(),
        size: 11.5,
        anchor: Anchor::Start,
        paint: TEXT,
        bold: true,
    }
}

/// **A straight scale**: values from `low` to `high` onto places from `start` to `end`.
#[derive(Debug, Clone, Copy)]
struct Scale {
    low: f64,
    high: f64,
    start: f32,
    end: f32,
}

impl Scale {
    fn at(self, value: f64) -> f32 {
        let share = (value - self.low) / (self.high - self.low);
        self.start + (self.end - self.start) * share as f32
    }

    fn holds(self, value: f64) -> bool {
        value >= self.low && value <= self.high
    }
}

/// Round values across a span, about `count` of them.
fn ticks(low: f64, high: f64, count: usize) -> Vec<f64> {
    let rough = (high - low) / count.max(1) as f64;
    if rough <= 0.0 || !rough.is_finite() {
        return Vec::new();
    }
    let power = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|s| *s >= rough * 0.999)
        .unwrap_or(rough);
    let first = (low / step - 1e-9).ceil() as i64;
    let last = (high / step + 1e-9).floor() as i64;
    (first..=last).map(|i| i as f64 * step).collect()
}

/// A number in a figure: `figures` significant figures, trailing zeros dropped, and powers
/// of ten only for the very small.
fn short(value: f64, figures: i64) -> String {
    if value == 0.0 || !value.is_finite() {
        return value.to_string();
    }
    let power = value.abs().log10().floor() as i64;
    if power < -4 {
        return format!("{value:.*e}", (figures - 1).max(0) as usize);
    }
    let places = (figures - 1 - power).max(0) as usize;
    let text = format!("{value:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// A decade's label: `1,000`, or `0.001`.
fn decade(power: i32) -> String {
    if power < 0 {
        return format!("{:.*}", power.unsigned_abs() as usize, 10f64.powi(power));
    }
    let digits = 10u64.pow(power as u32).to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// How long a caption is held.
fn reading_ms(text: &str) -> u32 {
    let count = text.split_whitespace().count() as f32;
    (count / WORDS_PER_SECOND * 1000.0) as u32 + 900
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// ---- The run, as the figures read it ----

/// An accepted step of the solver.
#[derive(Debug, Clone, Copy)]
struct Step {
    start: f64,
    h: f64,
    order: u32,
}

impl Step {
    fn end(self) -> f64 {
        self.start + self.h
    }
}

/// A time Rumoca entered Event Mode for.
#[derive(Debug, Clone)]
struct Event {
    t: f64,
    /// The full name of each relation that changed (`soviet.P_MW > 530`), from the Events
    /// stage; empty for a time event.
    relations: Vec<String>,
    /// The same, as written in the model (`P_MW > 530`), from the run's own record.
    written: Vec<String>,
}

impl Event {
    /// What to call it: its relations, or that it was scheduled.
    fn name(&self) -> String {
        if self.relations.is_empty() {
            "a scheduled time".to_owned()
        } else {
            self.relations.join(" and ")
        }
    }
}

struct Data<'a> {
    run: &'a Run,
    simulation: &'a Value,
    times: Vec<f64>,
    steps: Vec<Step>,
    events: Vec<Event>,
}

/// `soviet.fuel.h >= soviet.fuel.h_breaking` as the model wrote it: `h >= h_breaking`.
fn unqualified(relation: &str) -> String {
    relation
        .split(' ')
        .map(|part| match part.rsplit_once('.') {
            // A number's point is not a component's.
            Some((before, name)) if !before.chars().all(|c| c.is_ascii_digit()) => name,
            _ => part,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl<'a> Data<'a> {
    /// Read the run's record. `events_stage` is the Events stage's value, which knows each
    /// root's relation with its whole name; the run's record knows its index and its text.
    /// **The two must agree**, or no figure is drawn: naming the wrong copy's relation is the
    /// kind of error a reader could not see.
    fn new(
        run: &'a Run,
        simulation: &'a Value,
        events_stage: Option<&Value>,
    ) -> Result<Self, String> {
        if !run.simulated() {
            return Err("a figure needs a successful run".to_owned());
        }
        let times = list(&simulation["times"])
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        let steps = list(&simulation["diagnostics"]["steps"])
            .iter()
            .filter_map(|s| {
                Some(Step {
                    start: s["start"].as_f64()?,
                    h: s["h"].as_f64()?,
                    order: u32::try_from(s["order"].as_u64()?).ok()?,
                })
            })
            .collect();
        let mut events = Vec::new();
        for event in list(&simulation["events"]) {
            let mut relations = Vec::new();
            let mut written = Vec::new();
            for root in list(&event["roots"]) {
                let index = root["index"].as_u64().unwrap_or(u64::MAX) as usize;
                let text = root["text"].as_str().unwrap_or_default();
                let full = events_stage
                    .and_then(|v| v["roots"][index]["expression"].as_str())
                    .ok_or_else(|| format!("the Events stage has no root {index}"))?;
                if !text.is_empty() && unqualified(full) != text {
                    return Err(format!(
                        "root {index} is `{full}` in the Events stage and `{text}` in the run"
                    ));
                }
                relations.push(full.to_owned());
                written.push(unqualified(full));
            }
            events.push(Event {
                t: event["time"].as_f64().ok_or("an event with no time")?,
                relations,
                written,
            });
        }
        Ok(Self {
            run,
            simulation,
            times,
            steps,
            events,
        })
    }

    fn span(&self) -> Result<(f64, f64), String> {
        self.run
            .span()
            .ok_or_else(|| "the run has no samples".to_owned())
    }

    fn need_steps(&self) -> Result<(), String> {
        if self.steps.is_empty() {
            return Err("this run's solver reported no steps".to_owned());
        }
        Ok(())
    }

    fn values(&self, name: &str) -> Result<&[Option<f64>], String> {
        self.run.values(name)
    }

    /// A variable's colour in the plots, so a figure and the plots beside it agree.
    fn colour(&self, name: &str) -> Ink {
        list(&self.simulation["series"])
            .iter()
            .find(|s| s["name"] == name)
            .and_then(|s| s["color"].as_str()?.strip_prefix('#'))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map_or(Ink::Text, Ink::Rgb)
    }

    /// The value at the last sample at or before `t`: after an event at `t`, its new value.
    fn value_at(&self, name: &str, t: f64) -> Result<f64, String> {
        let values = self.values(name)?;
        let at = self.times.partition_point(|s| *s <= t).saturating_sub(1);
        values
            .get(at)
            .copied()
            .flatten()
            .ok_or_else(|| format!("`{name}` has no value at t = {t}"))
    }

    /// The first step that begins at or after `t`: the one after an event there.
    fn step_after(&self, t: f64) -> usize {
        self.steps.partition_point(|s| s.start < t - 1e-9)
    }

    /// A variable's curve in a plot, broken where it has no value, with `map` applied to
    /// each value first (a logarithm, a division).
    fn curve(
        &self,
        name: &str,
        x: Scale,
        y: Scale,
        map: impl Fn(f64) -> Option<f64>,
        width: f32,
        paint: Paint,
    ) -> Result<Vec<FigureShape>, String> {
        let mut shapes = Vec::new();
        let mut points: Vec<(f32, f32)> = Vec::new();
        for (t, value) in self.times.iter().zip(self.values(name)?) {
            match value.and_then(&map).filter(|_| x.holds(*t)) {
                Some(v) => points.push((x.at(*t), y.at(v))),
                None if points.len() > 1 => {
                    shapes.push(line(std::mem::take(&mut points), width, paint));
                }
                None => points.clear(),
            }
        }
        if points.len() > 1 {
            shapes.push(line(points, width, paint));
        }
        Ok(shapes)
    }

    /// The least and greatest value of some variables over a time span.
    fn range(&self, names: &[&str], from: f64, to: f64) -> Result<(f64, f64), String> {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for name in names {
            for (t, value) in self.times.iter().zip(self.values(name)?) {
                if let Some(v) = value.filter(|_| *t >= from && *t <= to) {
                    low = low.min(v);
                    high = high.max(v);
                }
            }
        }
        if low > high {
            return Err(format!("{names:?} have no values from {from} to {to}"));
        }
        Ok((low, high))
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn log10(value: f64) -> Option<f64> {
    (value > 0.0).then(|| value.log10())
}

fn order_paint(order: u32) -> Paint {
    // Red at order 1, where the solver has no history, to blue at 5: warm is "starting
    // again", cool is "running".
    const ORDERS: [u32; 5] = [0xe5605a, 0xf28c28, 0xd9b62f, 0x5fb865, 0x4d9de0];
    let index = (order.max(1) as usize - 1).min(ORDERS.len() - 1);
    solid(Ink::Rgb(ORDERS[index]))
}

fn event_paint(alpha: f32) -> Paint {
    faint(Ink::Rgb(rgb24(colors::EVENT_MARKER)), alpha)
}

fn record_paint() -> Paint {
    solid(Ink::Rgb(rgb24(colors::MOMENT_MARKER)))
}

/// A key to the orders' colours, on one line from `x`.
fn order_key(x: f32, y: f32, most: u32) -> Vec<FigureShape> {
    let mut shapes = vec![words(x, y, "order", Anchor::Start, WEAK)];
    for order in 1..=most {
        let at = x + 38.0 + (order - 1) as f32 * 30.0;
        shapes.push(FigureShape::Bar {
            x: at,
            y: y - 4.0,
            w: 12.0,
            h: 8.0,
            paint: order_paint(order),
        });
        shapes.push(words(at + 16.0, y, order.to_string(), Anchor::Start, WEAK));
    }
    shapes
}

// ---- Captions ----

/// Put each caption on the first frame at or after its time, and keep it on the frames after
/// that until the next words. A frame that already had words of its own (an event) keeps
/// them unless a caption lands on it.
fn caption(frames: &mut [Frame], captions: &[Caption], run: &Run) -> Result<(), String> {
    for (i, caption) in captions.iter().enumerate() {
        let n = i + 1;
        let t = evaluate(&caption.at, run)
            .map_err(|e| format!("caption {n}: `{}`: {e}", caption.at))?;
        let text =
            numbers(&caption.text, run).map_err(|e| format!("caption {n}: {}", e.join("; ")))?;
        let frame = frames
            .iter_mut()
            .find(|f| f.t >= t - 1e-9)
            .ok_or_else(|| format!("caption {n}: t = {t} is after the film's last frame"))?;
        frame.hold_ms = reading_ms(&text);
        frame.words = text;
    }
    let mut last = String::new();
    for frame in frames {
        if frame.words.is_empty() {
            frame.words.clone_from(&last);
        } else {
            last.clone_from(&frame.words);
        }
    }
    Ok(())
}

// ---- The figures ----

/// **Draw the figure a stop asks for.** Every way it can fail is a refusal saying why.
pub fn draw(
    spec: &FigureSpec,
    run: &Run,
    simulation: &Value,
    events_stage: Option<&Value>,
) -> Result<Figure, String> {
    let data = Data::new(run, simulation, events_stage)?;
    let at = |expression: &str| {
        evaluate(expression, run).map_err(|error| format!("`{expression}`: {error}"))
    };
    let window = |from: &str, to: &str| {
        let (from, to) = (at(from)?, at(to)?);
        let (start, end) = data.span()?;
        if from >= to || from < start || to > end {
            return Err(format!(
                "the figure's window {from} to {to} is empty or outside the run"
            ));
        }
        Ok((from, to))
    };
    match spec {
        FigureSpec::Solver {
            show,
            level,
            captions,
        } => {
            let level = match level {
                Some(l) => Some((at(&l.at)?, l.label.clone())),
                None => None,
            };
            let mut figure = solver(&data, show, level.as_ref())?;
            caption(&mut figure.frames, captions, run)?;
            Ok(figure)
        }
        FigureSpec::Event { event, show } => microscope(&data, *event, show.as_deref()),
        FigureSpec::Balance {
            terms,
            total,
            unit,
            symbol,
            level,
            beside,
            from,
            to,
            captions,
        } => {
            let level = match level {
                Some(l) => Some((at(&l.at)?, l.label.clone())),
                None => None,
            };
            let mut figure = balance(
                &data,
                &Sum {
                    terms,
                    total,
                    unit: at(unit)?,
                    symbol,
                    level,
                    beside,
                },
                window(from, to)?,
            )?;
            caption(&mut figure.frames, captions, run)?;
            Ok(figure)
        }
        FigureSpec::Lanes { from, to } => lanes(&data, window(from, to)?),
        FigureSpec::Crossings {
            of,
            above,
            record,
            symbol,
        } => crossings(
            &data,
            of,
            at(above)?,
            (at(&record.at)?, &record.label),
            symbol,
        ),
    }
}

/// Where the solver film's slanted lines start and end, down the picture.
const FAN: (f32, f32) = (214.0, 282.0);

/// **The run as the solver lived it.** Three bands share one film: the curves against the
/// clock; a fan joining each second of the clock to the step the solver was on; and every
/// step's size against its number. A second the solver crossed in one step is a sliver at the
/// bottom, and one it fought through is wide.
fn solver(
    data: &Data<'_>,
    show: &[String],
    level: Option<&(f64, String)>,
) -> Result<Figure, String> {
    data.need_steps()?;
    let (start, end) = data.span()?;
    let names: Vec<&str> = show.iter().map(String::as_str).collect();
    if names.is_empty() {
        return Err("a solver figure shows at least one variable".to_owned());
    }
    let count = data.steps.len();
    let clock = Scale {
        low: start,
        high: end,
        start: 58.0,
        end: WIDTH - 12.0,
    };
    let number = Scale {
        low: 0.0,
        high: count as f64,
        ..clock
    };
    let (low, high) = data.range(&names, start, end)?;
    let (low, high) = (
        log10(low).ok_or("a solver figure's variables must stay above zero")?,
        log10(high).ok_or("a solver figure's variables must stay above zero")?,
    );
    // The curves, 44 to 190; the fan, 214 to 282; the steps, 306 to 436.
    let power = Scale {
        low: low.floor(),
        high: high.ceil().max(low.floor() + 1.0),
        start: 190.0,
        end: 44.0,
    };
    let sizes = data.steps.iter().filter_map(|s| log10(s.h));
    let least = sizes.clone().fold(f64::INFINITY, f64::min).floor();
    let most = sizes.fold(f64::NEG_INFINITY, f64::max).ceil();
    let size = Scale {
        low: least,
        high: most,
        start: 436.0,
        end: 306.0,
    };

    let mut base = vec![title(4.0, 8.0, "Against the clock")];
    // Which colour is which, two rows when there are many.
    let per_row = names.len().min(6);
    let room = (clock.end - clock.start) / per_row as f32;
    for (i, name) in names.iter().enumerate() {
        let x = clock.start + (i % per_row) as f32 * room;
        let y = 26.0 + (i / per_row) as f32 * 12.0;
        base.push(FigureShape::Bar {
            x,
            y: y - 1.5,
            w: 12.0,
            h: 3.0,
            paint: solid(data.colour(name)),
        });
        base.push(words(
            x + 16.0,
            y,
            shared_names(&names)[i].clone(),
            Anchor::Start,
            WEAK,
        ));
    }
    for p in power.low as i32..=power.high as i32 {
        let y = power.at(f64::from(p));
        base.push(line(vec![(clock.start, y), (clock.end, y)], 0.7, RULE));
        base.push(words(clock.start - 6.0, y, decade(p), Anchor::End, WEAK));
    }
    if let Some((value, label)) = level
        && let Some(v) = log10(*value)
    {
        let y = power.at(v);
        base.push(dashes(
            vec![(clock.start, y), (clock.end, y)],
            1.0,
            record_paint(),
        ));
        base.push(words(
            clock.start + 4.0,
            y - 7.0,
            label.clone(),
            Anchor::Start,
            record_paint(),
        ));
    }
    // The fan: a line for every second (or a round step of a longer run).
    let fan = |t: f64| {
        let step = data.steps.partition_point(|s| s.end() <= t).min(count);
        vec![(clock.at(t), FAN.0), (number.at(step as f64), FAN.1)]
    };
    let coarse = ticks(start, end, 6);
    let fine = ticks(start, end, 50);
    for t in &fine {
        base.push(line(fan(*t), 0.7, RULE));
    }
    for t in &coarse {
        base.push(line(fan(*t), 1.1, faint(Ink::Text, 0.5)));
        base.push(words(
            clock.at(*t),
            204.0,
            short(*t, 4),
            Anchor::Middle,
            WEAK,
        ));
    }
    base.push(words(4.0, 204.0, "seconds", Anchor::Start, WEAK));
    for event in &data.events {
        base.push(line(fan(event.t), 0.9, event_paint(0.65)));
    }
    base.push(words(4.0, 248.0, "events", Anchor::Start, event_paint(1.0)));
    for p in size.low as i32..=size.high as i32 {
        let y = size.at(f64::from(p));
        base.push(line(vec![(number.start, y), (number.end, y)], 0.7, RULE));
        base.push(words(number.start - 6.0, y, decade(p), Anchor::End, WEAK));
    }
    base.push(title(4.0, 292.0, "Step size in seconds, step by step"));
    for n in ticks(0.0, count as f64, 6) {
        base.push(words(
            number.at(n),
            448.0,
            format!("{n:.0}"),
            Anchor::Middle,
            WEAK,
        ));
    }
    base.push(words(4.0, 448.0, "step no.", Anchor::Start, WEAK));
    let top_order = data.steps.iter().map(|s| s.order).max().unwrap_or(1);
    base.extend(order_key(clock.start, 468.0, top_order));

    let mut curves = Vec::new();
    for name in &names {
        curves.extend(data.curve(name, clock, power, log10, 1.6, solid(data.colour(name)))?);
    }
    let mut marks = Vec::new();
    for (i, step) in data.steps.iter().enumerate() {
        let Some(h) = log10(step.h) else { continue };
        // A column from the axis up to its size, so a climb back from an event is a slope.
        let (x, y) = (number.at(i as f64), size.at(h));
        marks.push(FigureShape::Bar {
            x,
            y,
            w: number.at(i as f64 + 1.0) - x + 0.05,
            h: size.start - y,
            paint: order_paint(step.order),
        });
    }

    // A frame every few steps, and one on the first step after each event.
    let every = count.div_ceil(MAX_FRAMES);
    let after: Vec<usize> = data
        .events
        .iter()
        .map(|e| data.step_after(e.t).min(count - 1))
        .collect();
    let mut picks: Vec<usize> = (0..count).step_by(every).chain(after.clone()).collect();
    picks.push(count - 1);
    picks.sort_unstable();
    picks.dedup();
    let frames = picks
        .into_iter()
        .map(|i| {
            let step = data.steps[i];
            let (t, step_x) = (step.end().min(end), number.at(i as f64 + 1.0));
            let here: Vec<&Event> = data
                .events
                .iter()
                .zip(&after)
                .filter(|(_, at)| **at == i)
                .map(|(e, _)| e)
                .collect();
            let said = here
                .iter()
                .map(|e| {
                    let before = data.steps[..i].last();
                    let change = before.map_or(String::new(), |b| {
                        format!(
                            " Order {} and {} s before it; order {} and {} s after.",
                            b.order,
                            short(b.h, 3),
                            step.order,
                            short(step.h, 3)
                        )
                    });
                    format!("Event at t = {}: {}.{change}", short(e.t, 6), e.name())
                })
                .collect::<Vec<_>>()
                .join(" ");
            let playhead = faint(Ink::Text, 0.75);
            Frame {
                t,
                heading: format!(
                    "t = {t:.2} s     step {} of {count}     h = {} s     order {}",
                    i + 1,
                    short(step.h, 3),
                    step.order
                ),
                hold_ms: if said.is_empty() { 75 } else { 650 },
                words: said,
                edges: vec![clock.at(t), step_x],
                shapes: vec![
                    line(
                        vec![(clock.at(t), 44.0), (clock.at(t), 190.0)],
                        1.2,
                        playhead,
                    ),
                    line(vec![(clock.at(t), FAN.0), (step_x, FAN.1)], 1.6, playhead),
                    line(vec![(step_x, 306.0), (step_x, 436.0)], 1.2, playhead),
                ],
            }
        })
        .collect();
    Ok(Figure {
        height: 480.0,
        base,
        layers: vec![curves, marks],
        frames,
        note: format!(
            "Drawn from the run's samples and Rumoca's record of the solver's {count} accepted \
             steps. Each slanted line joins a moment on the clock to the step that reached it. \
             Both scales of size are logarithmic."
        ),
    })
}

/// Names with what they share removed: `soviet.P_MW` and `doe.P_MW` are `soviet` and `doe`.
fn shared_names(names: &[&str]) -> Vec<String> {
    let last = |n: &str| n.rsplit_once('.').map(|(_, l)| l.to_owned());
    let common = names.first().and_then(|n| last(n));
    let shared = names.len() > 1 && common.is_some() && names.iter().all(|n| last(n) == common);
    names
        .iter()
        .map(|n| match n.rsplit_once('.') {
            Some((before, _)) if shared => before.to_owned(),
            _ => (*n).to_owned(),
        })
        .collect()
}

/// A relation's left side and the value it is compared with, when that is a number or a
/// parameter: `soviet.P_MW > 530`.
fn sides(relation: &str, run: &Run) -> Option<(String, f64)> {
    let parts: Vec<&str> = relation.split(' ').collect();
    let [left, ">" | ">=" | "<" | "<=", right] = parts[..] else {
        return None;
    };
    let value = right
        .parse()
        .ok()
        .or_else(|| evaluate(&format!("param({right})"), run).ok())?;
    run.has(left).then(|| (left.to_owned(), value))
}

/// What the microscope draws at one moment: the time window in view, the steps drawn so far,
/// and which of them the film is talking about.
struct View<'a> {
    from: f64,
    to: f64,
    steps: &'a [Step],
    /// Whether the last step of `steps` is still whole, or has been cut at the event.
    cut: bool,
    /// The step whose history is drawn beneath, if any.
    history: Option<Step>,
}

/// **One event, close up.** Each accepted step is an arc along the time axis, coloured by its
/// order, with the values its formula is built from as dots beneath. The camera follows the
/// steps: a step after a restart can be a hundredth of the one before it, and no single
/// window shows both.
fn microscope(data: &Data<'_>, number: usize, show: Option<&str>) -> Result<Figure, String> {
    data.need_steps()?;
    let event = number
        .checked_sub(1)
        .and_then(|i| data.events.get(i))
        .ok_or_else(|| {
            format!(
                "there is no event {number}: Rumoca entered Event Mode {}",
                plural(data.events.len(), "time", "times")
            )
        })?;
    let first_after = data.step_after(event.t);
    if first_after == 0 || first_after >= data.steps.len() {
        return Err(format!("event {number} has no step on one side of it"));
    }
    let last_before = data.steps[first_after - 1];
    let overshot = last_before.end() > event.t + 1e-9;
    let compared = event.relations.first().and_then(|r| sides(r, data.run));
    let variable = match (show, &compared) {
        (Some(name), _) => name.to_owned(),
        (None, Some((name, _))) => name.clone(),
        (None, None) => return Err(format!("event {number} needs a variable to `show`")),
    };
    data.values(&variable)?;
    let level = compared
        .filter(|(name, _)| *name == variable)
        .map(|(_, level)| level);

    let before: Vec<Step> = data.steps[first_after.saturating_sub(6)..first_after].to_vec();
    // The usual step before the event: the last one that was not itself cut short for it.
    let usual = before.iter().map(|s| s.h).fold(0.0, f64::max);
    // On to where the step is back to half of that, or a few dozen steps, or the next event.
    // The next event is looked for past the first step's own start: a bounce's condition
    // turns back at once, as a second event with no step between the two.
    let restart_at = data.steps[first_after].start;
    let next_event = data
        .events
        .iter()
        .map(|e| e.t)
        .find(|t| *t > restart_at + 1e-9)
        .unwrap_or(f64::INFINITY);
    let mut after = Vec::new();
    for step in &data.steps[first_after..] {
        if after.len() == 30 || step.start >= next_event - 1e-9 {
            break;
        }
        after.push(*step);
        if step.h >= usual * 0.5 {
            break;
        }
    }
    let recovered = after.last().is_some_and(|s| s.h >= usual * 0.5);

    let wide = (
        before[0].start - f64::from(before[0].order) * before[0].h,
        event.t.max(last_before.end()) + usual * 0.9,
    );
    let mut frames = Vec::new();
    let mut push = |view: &View<'_>, heading: String, said: &str, hold_ms: u32| {
        frames.push(Frame {
            t: event.t,
            heading,
            words: said.to_owned(),
            hold_ms,
            edges: Vec::new(),
            shapes: look(data, &variable, level, event.t, view),
        });
    };
    let facts = |s: &Step| {
        format!(
            "t = {:.6} s     h = {} s     order {}",
            s.start,
            short(s.h, 3),
            s.order
        )
    };

    // The steps up to the event.
    let intro = "Each arc is one accepted step. The dots beneath are the values its formula is \
                 built from: as many as its order, one step apart.";
    for i in 0..before.len() {
        let whole = View {
            from: wide.0,
            to: wide.1,
            steps: &before[..=i],
            cut: false,
            history: Some(before[i]),
        };
        let hold = if i == 0 { reading_ms(intro) } else { 380 };
        push(&whole, facts(&before[i]), intro, hold);
    }
    let all_before = |from, to, cut, history| View {
        from,
        to,
        steps: &before,
        cut,
        history,
    };
    let share = (event.t - last_before.start) / last_before.h * 100.0;
    if overshot {
        let said = format!(
            "This step ran from {:.6} to {:.6} s. When the solver had taken it, Rumoca looked \
             along it at every relation and found that {} had changed on the way.",
            last_before.start,
            last_before.end(),
            event.name()
        );
        push(
            &all_before(wide.0, wide.1, false, Some(last_before)),
            "The step has gone past a change".to_owned(),
            &said,
            reading_ms(&said),
        );
    } else {
        let said = format!(
            "This event was {}, known before the step was taken, so the step was made to end \
             on it: {} s long, after steps of {} s. Nothing is thrown away.",
            event.name(),
            short(last_before.h, 3),
            short(usual, 3)
        );
        push(
            &all_before(wide.0, wide.1, true, Some(last_before)),
            "The step ends exactly on the event".to_owned(),
            &said,
            reading_ms(&said),
        );
    }

    // In, to where the first steps after the event can be seen.
    let near = after.iter().take(4).map(|s| s.h).sum::<f64>();
    let close = (event.t - near * 0.9, event.t + near * 1.4);
    let located = if overshot {
        format!(
            "Rumoca narrowed the time down to t = {:.6} s, {} % of the way along the step, and \
             kept the solution only up to there. The rest of the step is discarded.",
            event.t,
            short(share, 2)
        )
    } else {
        format!(
            "Closer: the event is at t = {} s, and no step crosses it.",
            short(event.t, 6)
        )
    };
    const ZOOM: usize = 14;
    for i in 0..=ZOOM {
        // Equal ratios, so the zoom looks steady however far it goes.
        let share = i as f64 / ZOOM as f64;
        let mix =
            |a: f64, b: f64| event.t + (a - event.t) * ((b - event.t) / (a - event.t)).powf(share);
        let view = all_before(mix(wide.0, close.0), mix(wide.1, close.1), true, None);
        let hold = if i == ZOOM { reading_ms(&located) } else { 70 };
        push(&view, "The event is located".to_owned(), &located, hold);
    }
    let restart = format!(
        "Then the solver starts again. Its history is gone: the first step after the event is at \
         order {}, built from {}, and is {} s long, where the usual step had been {} s.",
        after[0].order,
        if after[0].order == 1 {
            "the one value at the event".to_owned()
        } else {
            format!("{} values", after[0].order)
        },
        short(after[0].h, 3),
        short(usual, 3)
    );
    let mut drawn = before.clone();
    for (i, step) in after.iter().enumerate() {
        drawn.push(*step);
        // Keep the event a third of the way in, and the newest step inside.
        let reach = (step.end() - event.t).max(near) * 1.25;
        let view = View {
            from: event.t - reach * 0.45,
            to: event.t + reach,
            steps: &drawn,
            cut: true,
            history: Some(*step),
        };
        let (said, hold) = if i == 0 {
            (restart.clone(), reading_ms(&restart))
        } else {
            (
                format!(
                    "Step {} after the event. As values gather again, the solver can raise the \
                     order and lengthen the step.",
                    i + 1
                ),
                420,
            )
        };
        push(&view, facts(step), &said, hold);
    }
    let last = after.last().copied().unwrap_or(last_before);
    let gone = last.end() - event.t;
    let price = format!(
        "It took {} to cover the {} s after the event{}. At the usual size before it, that \
         stretch is {} steps' worth.",
        plural(after.len(), "step", "steps"),
        short(gone, 3),
        if recovered {
            " and get back to at least half the usual size"
        } else {
            " shown here, and the step is still less than half its usual size"
        },
        short(gone / usual, 2)
    );
    let view = View {
        from: wide.0,
        to: last.end().max(wide.1) + usual * 0.2,
        steps: &drawn,
        cut: true,
        history: None,
    };
    push(&view, "The price of one event".to_owned(), &price, 1500);

    Ok(Figure {
        height: 300.0,
        base: Vec::new(),
        layers: Vec::new(),
        frames,
        note: "Drawn from Rumoca's record of the solver's accepted steps. The curve is straight \
               between recorded samples, and the scales follow the zoom. The dots stand one \
               present step apart because this solver keeps its history rescaled to the step it \
               is taking."
            .to_owned(),
    })
}

/// The microscope's picture through one [`View`].
fn look(
    data: &Data<'_>,
    variable: &str,
    level: Option<f64>,
    event: f64,
    view: &View<'_>,
) -> Vec<FigureShape> {
    let x = Scale {
        low: view.from,
        high: view.to,
        start: 58.0,
        end: WIDTH - 12.0,
    };
    let mut shapes = vec![title(4.0, 8.0, variable)];

    // Above: the curve through the window, on a scale fitted to it.
    let values = data.values(variable).unwrap_or_default();
    let samples: Vec<(f64, f64)> = data
        .times
        .iter()
        .zip(values)
        .filter_map(|(t, v)| Some((*t, (*v)?)))
        .collect();
    // The curve at a time between two samples: on the straight line drawn between them.
    let on_line = |t: f64| {
        let i = samples
            .partition_point(|(s, _)| *s <= t)
            .clamp(1, samples.len() - 1);
        let ((t0, v0), (t1, v1)) = (samples[i - 1], samples[i]);
        if t1 > t0 {
            v0 + (v1 - v0) * (t - t0) / (t1 - t0)
        } else {
            v1
        }
    };
    let mut points = vec![(view.from, on_line(view.from))];
    points.extend(
        samples
            .iter()
            .filter(|(t, _)| *t > view.from && *t < view.to),
    );
    points.push((view.to, on_line(view.to)));
    let mut low = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let mut high = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    if let Some(level) = level {
        low = low.min(level);
        high = high.max(level);
    }
    let pad = ((high - low) * 0.12).max(high.abs() * 1e-9).max(1e-12);
    let y = Scale {
        low: low - pad,
        high: high + pad,
        start: 104.0,
        end: 20.0,
    };
    for value in ticks(y.low, y.high, 3) {
        let at = y.at(value);
        shapes.push(line(vec![(x.start, at), (x.end, at)], 0.7, RULE));
        shapes.push(words(x.start - 6.0, at, short(value, 6), Anchor::End, WEAK));
    }
    if let Some(level) = level {
        let at = y.at(level);
        shapes.push(dashes(
            vec![(x.start, at), (x.end, at)],
            1.2,
            record_paint(),
        ));
        shapes.push(words(
            x.end,
            at - 8.0,
            short(level, 6),
            Anchor::End,
            record_paint(),
        ));
    }
    shapes.push(line(
        points.iter().map(|(t, v)| (x.at(*t), y.at(*v))).collect(),
        1.8,
        solid(data.colour(variable)),
    ));

    // Below: the steps as arcs on a time line.
    const GROUND: f32 = 232.0;
    let ground = line(vec![(x.start, GROUND), (x.end, GROUND)], 1.0, WEAK);
    shapes.push(ground);
    shapes.push(title(4.0, 126.0, "Accepted steps"));
    for (i, step) in view.steps.iter().enumerate() {
        // The step that went past the event ends there, once it has been cut.
        let past = step.start < event - 1e-9 && step.end() > event + 1e-9;
        let kept = if past && view.cut { event } else { step.end() };
        if let Some(points) = arc(x, step.start, step.end(), step.start, kept, GROUND) {
            shapes.push(line(points, 2.2, order_paint(step.order)));
        }
        if past
            && view.cut
            && let Some(points) = arc(x, step.start, step.end(), event, step.end(), GROUND)
        {
            shapes.push(dashes(points, 1.2, faint(Ink::Text, 0.4)));
        }
        for t in [step.start, kept] {
            if x.holds(t) {
                shapes.push(dot(x.at(t), GROUND, 2.4, TEXT));
            }
        }
        // The newest step's order, over it.
        let middle = f64::midpoint(step.start, kept);
        if i + 1 == view.steps.len() && x.holds(middle) {
            let width = x.at(kept) - x.at(step.start);
            shapes.push(FigureShape::Words {
                x: x.at(middle),
                y: GROUND - arc_height(x.at(step.end()) - x.at(step.start)).min(94.0) - 9.0,
                text: if width > 60.0 {
                    format!("order {}", step.order)
                } else {
                    step.order.to_string()
                },
                size: 11.0,
                anchor: Anchor::Middle,
                paint: order_paint(step.order),
                bold: true,
            });
        }
    }
    if x.holds(event) {
        let at = x.at(event);
        shapes.push(dashes(
            vec![(at, 20.0), (at, GROUND + 6.0)],
            1.1,
            event_paint(0.95),
        ));
        shapes.push(words(
            at + 5.0,
            124.0,
            "event",
            Anchor::Start,
            event_paint(1.0),
        ));
    }

    // The values the newest step's formula is built from.
    shapes.push(words(4.0, 252.0, "history", Anchor::Start, WEAK));
    if let Some(step) = view.history {
        for back in 0..step.order {
            let t = step.start - f64::from(back) * step.h;
            if x.holds(t) {
                shapes.push(dot(x.at(t), 252.0, 4.2, order_paint(step.order)));
            }
        }
    }
    for t in ticks(view.from, view.to, 4) {
        shapes.push(words(
            x.at(t),
            272.0,
            clock_label(t, view.to - view.from),
            Anchor::Middle,
            WEAK,
        ));
        shapes.push(line(
            vec![(x.at(t), GROUND), (x.at(t), GROUND + 4.0)],
            1.0,
            WEAK,
        ));
    }
    shapes.push(words(4.0, 272.0, "t, s", Anchor::Start, WEAK));
    // How wide the window is, so a zoom is felt as a number too.
    shapes.push(words(
        x.end,
        290.0,
        format!("this view is {} s wide", short(view.to - view.from, 2)),
        Anchor::End,
        WEAK,
    ));
    shapes
}

/// A time with just enough decimals for the window it is read in.
fn clock_label(t: f64, width: f64) -> String {
    let places = (1 - width.log10().floor() as i64).clamp(0, 9) as usize;
    let text = format!("{t:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// How high an arc of this width stands.
fn arc_height(width: f32) -> f32 {
    (width * 0.42).clamp(3.0, 84.0)
}

/// Part of a step's arc, from `from` to `to`, clipped to the window: an ellipse standing on
/// the time line, from the step's start to its end. `None` when none of it is in view.
fn arc(x: Scale, start: f64, end: f64, from: f64, to: f64, ground: f32) -> Option<Vec<(f32, f32)>> {
    let (from, to) = (from.max(x.low), to.min(x.high));
    if from >= to {
        return None;
    }
    let (left, right) = (f64::from(x.at(start)), f64::from(x.at(end)));
    let (middle, half) = (f64::midpoint(left, right), (right - left) / 2.0);
    let height = f64::from(arc_height((right - left) as f32));
    const PIECES: usize = 28;
    Some(
        (0..=PIECES)
            .map(|i| {
                let t = from + (to - from) * i as f64 / PIECES as f64;
                let at = f64::from(x.at(t));
                let out = if half > 0.0 {
                    (at - middle) / half
                } else {
                    0.0
                };
                let up = (1.0 - out * out).max(0.0).sqrt() * height;
                (at as f32, ground - up as f32)
            })
            .collect(),
    )
}

/// What a [`balance`] adds up.
struct Sum<'a> {
    terms: &'a [Term],
    total: &'a str,
    unit: f64,
    symbol: &'a str,
    level: Option<(f64, String)>,
    beside: &'a str,
}

/// **A sum and its parts, through time.** Each row's bar begins where the last one ended, so
/// two large terms of opposite sign are seen to cancel, and the last row is what is left.
fn balance(data: &Data<'_>, sum: &Sum<'_>, (from, to): (f64, f64)) -> Result<Figure, String> {
    if sum.terms.is_empty() || sum.unit == 0.0 {
        return Err("a balance needs terms, and a unit that is not zero".to_owned());
    }
    // Every sample in the window: the terms, and the total Rumoca computed.
    let mut rows: Vec<(f64, Vec<f64>, f64)> = Vec::new();
    for (i, t) in data.times.iter().enumerate() {
        if *t < from || *t > to {
            continue;
        }
        let read = |name: &str| {
            data.values(name)?[i].ok_or_else(|| format!("`{name}` has no value at t = {t}"))
        };
        let parts = sum
            .terms
            .iter()
            .map(|term| read(&term.var))
            .collect::<Result<Vec<_>, _>>()?;
        let total = read(sum.total)?;
        let added: f64 = parts.iter().sum();
        let size = parts.iter().fold(total.abs(), |m, p| m.max(p.abs()));
        if (added - total).abs() > size * 1e-6 + 1e-12 {
            return Err(format!(
                "at t = {t} the terms add up to {added}, and `{}` is {total}",
                sum.total
            ));
        }
        rows.push((
            *t,
            parts.iter().map(|p| p / sum.unit).collect(),
            total / sum.unit,
        ));
    }
    if rows.len() < 2 {
        return Err("a balance's window holds fewer than two samples".to_owned());
    }

    // The widest the running sum gets, over the whole film, so its scale never moves.
    let (mut low, mut high) = (0.0f64, sum.level.as_ref().map_or(0.0, |(l, _)| *l));
    for (_, parts, total) in &rows {
        let mut at = 0.0;
        for part in parts {
            at += part;
            low = low.min(at);
            high = high.max(at);
        }
        low = low.min(*total);
        high = high.max(*total);
    }
    let pad = (high - low) * 0.04;
    let across = Scale {
        low: low - pad,
        high: high + pad,
        start: 96.0,
        end: WIDTH - 66.0,
    };
    const ROW: f32 = 27.0;
    let top = 24.0;
    let floor = top + ROW * (sum.terms.len() + 1) as f32;

    let mut base = vec![title(4.0, 8.0, format!("Added up, in {}", sum.symbol))];
    for value in ticks(across.low, across.high, 8) {
        let x = across.at(value);
        let strong = value == 0.0;
        base.push(line(
            vec![(x, top - 4.0), (x, floor)],
            if strong { 1.2 } else { 0.7 },
            if strong { WEAK } else { RULE },
        ));
        base.push(words(
            x,
            floor + 10.0,
            short(value, 3),
            Anchor::Middle,
            WEAK,
        ));
    }
    for (i, term) in sum.terms.iter().enumerate() {
        base.push(words(
            4.0,
            top + ROW * (i as f32 + 0.5),
            term.label.clone(),
            Anchor::Start,
            TEXT,
        ));
    }
    base.push(title(
        4.0,
        top + ROW * (sum.terms.len() as f32 + 0.5),
        "what is left",
    ));

    // Beneath: the total, and the variable it drives, against time.
    let clock = Scale {
        low: from,
        high: to,
        start: 58.0,
        end: WIDTH - 12.0,
    };
    let upper = floor + 42.0;
    let (total_low, total_high) = data.range(&[sum.total], from, to)?;
    let left = Scale {
        low: (total_low / sum.unit).min(0.0) - 0.08,
        high: (total_high / sum.unit).max(sum.level.as_ref().map_or(0.0, |(l, _)| *l)) + 0.1,
        start: upper + 74.0,
        end: upper,
    };
    base.push(title(
        4.0,
        upper - 13.0,
        format!("What is left, in {}", sum.symbol),
    ));
    for value in ticks(left.low, left.high, 3) {
        let y = left.at(value);
        base.push(line(vec![(clock.start, y), (clock.end, y)], 0.7, RULE));
        base.push(words(
            clock.start - 6.0,
            y,
            short(value, 3),
            Anchor::End,
            WEAK,
        ));
    }
    let lower = upper + 104.0;
    let (least, most) = data.range(&[sum.beside], from, to)?;
    let beside = Scale {
        low: log10(least)
            .ok_or("the variable beside must stay above zero")?
            .floor(),
        high: log10(most)
            .ok_or("the variable beside must stay above zero")?
            .ceil(),
        start: lower + 80.0,
        end: lower,
    };
    base.push(title(4.0, lower - 13.0, sum.beside));
    for p in beside.low as i32..=beside.high as i32 {
        let y = beside.at(f64::from(p));
        base.push(line(vec![(clock.start, y), (clock.end, y)], 0.7, RULE));
        base.push(words(clock.start - 6.0, y, decade(p), Anchor::End, WEAK));
    }
    for t in ticks(from, to, 8) {
        base.push(words(
            clock.at(t),
            lower + 92.0,
            short(t, 4),
            Anchor::Middle,
            WEAK,
        ));
    }
    base.push(words(4.0, lower + 92.0, "t, s", Anchor::Start, WEAK));
    if let Some((level, label)) = &sum.level {
        let x = across.at(*level);
        base.push(dashes(
            vec![(x, top - 4.0), (x, floor)],
            1.3,
            record_paint(),
        ));
        base.push(words(
            x + 4.0,
            top - 6.0,
            label.clone(),
            Anchor::Start,
            record_paint(),
        ));
        let y = left.at(*level);
        base.push(dashes(
            vec![(clock.start, y), (clock.end, y)],
            1.2,
            record_paint(),
        ));
    }
    let unit = sum.unit;
    let mut traces = data.curve(sum.total, clock, left, |v| Some(v / unit), 1.8, TEXT)?;
    traces.extend(data.curve(
        sum.beside,
        clock,
        beside,
        log10,
        1.8,
        solid(data.colour(sum.beside)),
    )?);

    let over = |total: f64| sum.level.as_ref().is_some_and(|(l, _)| total >= *l);
    let every = rows.len().div_ceil(MAX_FRAMES);
    let last = rows.len() - 1;
    let mut frames = Vec::new();
    for (i, (t, parts, total)) in rows.iter().enumerate() {
        // An event's two samples, before and after, stand at one time: show the second.
        let twin = rows.get(i + 1).is_some_and(|next| next.0 == *t);
        if twin || (i % every != 0 && i != last) {
            continue;
        }
        let mut shapes = Vec::new();
        let mut at = 0.0;
        for (k, (part, term)) in parts.iter().zip(sum.terms).enumerate() {
            let y = top + ROW * k as f32;
            let (a, b) = (across.at(at), across.at(at + part));
            shapes.push(FigureShape::Bar {
                x: a.min(b),
                y: y + 5.0,
                w: (a - b).abs().max(1.0),
                h: ROW - 10.0,
                paint: solid(term.colour.ink()),
            });
            // Down to where the next row begins.
            shapes.push(line(
                vec![(b, y + ROW - 5.0), (b, y + ROW + 5.0)],
                1.0,
                WEAK,
            ));
            shapes.push(words(
                WIDTH - 4.0,
                y + ROW * 0.5,
                format!("{part:+.2}"),
                Anchor::End,
                solid(term.colour.ink()),
            ));
            at += part;
        }
        let y = top + ROW * sum.terms.len() as f32;
        let (a, b) = (across.at(0.0), across.at(*total));
        let paint = if over(*total) { record_paint() } else { TEXT };
        shapes.push(FigureShape::Bar {
            x: a.min(b),
            y: y + 4.0,
            w: (a - b).abs().max(1.5),
            h: ROW - 8.0,
            paint,
        });
        shapes.push(FigureShape::Words {
            x: WIDTH - 4.0,
            y: y + ROW * 0.5,
            text: format!("{total:+.2}"),
            size: 12.0,
            anchor: Anchor::End,
            paint,
            bold: true,
        });
        let x = clock.at(*t);
        shapes.push(line(
            vec![(x, upper), (x, lower + 80.0)],
            1.2,
            faint(Ink::Text, 0.75),
        ));
        shapes.push(dot(x, left.at(*total), 3.4, paint));
        let value = data.value_at(sum.beside, *t)?;
        if let Some(v) = log10(value) {
            shapes.push(dot(x, beside.at(v), 3.4, solid(data.colour(sum.beside))));
        }
        frames.push(Frame {
            t: *t,
            heading: format!(
                "t = {t:.2} s     {} = {}     {} = {total:.2} {}",
                sum.beside,
                short(value, 3),
                sum.total,
                sum.symbol
            ),
            words: String::new(),
            hold_ms: 110,
            edges: vec![x],
            shapes,
        });
    }
    Ok(Figure {
        height: lower + 102.0,
        base,
        layers: vec![traces],
        frames,
        note: format!(
            "Drawn from the run's samples, one frame for each. HRW checked that the parts add up \
             to {} at every one of them. The lowest scale is logarithmic.",
            sum.total
        ),
    })
}

/// **Whose event it was, and who paid.** A row for each component that owns a relation, a dot
/// for each time one of its relations changed, and below them the one order all of them share.
fn lanes(data: &Data<'_>, (from, to): (f64, f64)) -> Result<Figure, String> {
    data.need_steps()?;
    let inside: Vec<&Event> = data
        .events
        .iter()
        .filter(|e| e.t >= from && e.t <= to)
        .collect();
    if inside.is_empty() {
        return Err(format!("no events from t = {from} to {to}"));
    }
    // The component a relation belongs to: the first part of its left side's name.
    let owner = |relation: &str| {
        let left = relation.split(' ').next().unwrap_or_default();
        left.split_once('.')
            .map_or("the model", |(component, _)| component)
            .to_owned()
    };
    // Rows in the order the components first appear in the run's variables; a copy whose
    // relations never changed still has its row, empty.
    let mut owners: Vec<String> = Vec::new();
    for series in list(&data.simulation["series"]) {
        if let Some((o, _)) = series["name"].as_str().and_then(|n| n.split_once('.'))
            && !owners.iter().any(|known| known == o)
        {
            owners.push(o.to_owned());
        }
    }
    // A relation of the model itself has a row too, or its events would pass for the clock's.
    for relation in inside.iter().flat_map(|e| &e.relations) {
        let o = owner(relation);
        if !owners.contains(&o) {
            owners.push(o);
        }
    }
    let mut kinds: Vec<&str> = Vec::new();
    for text in inside.iter().flat_map(|e| &e.written) {
        if !kinds.contains(&text.as_str()) {
            kinds.push(text);
        }
    }
    const HUES: [Hue; 6] = [
        Hue::Orange,
        Hue::Violet,
        Hue::Blue,
        Hue::Red,
        Hue::Green,
        Hue::Grey,
    ];
    let hue = |text: &str| {
        let i = kinds.iter().position(|k| *k == text).unwrap_or(0);
        solid(HUES[i % HUES.len()].ink())
    };
    let clock = Scale {
        low: from,
        high: to,
        start: 96.0,
        end: WIDTH - 12.0,
    };
    const ROW: f32 = 21.0;
    let top = 20.0;
    let middle = |row: usize| top + ROW * (row as f32 + 0.5);
    let floor = top + ROW * (owners.len() + 1) as f32;
    let order_top = floor + 28.0;
    let order = Scale {
        low: 1.0,
        high: 5.0,
        start: order_top + 66.0,
        end: order_top,
    };
    let mut shapes = vec![title(4.0, 8.0, "Whose event")];
    for (row, name) in owners
        .iter()
        .map(String::as_str)
        .chain(["the clock"])
        .enumerate()
    {
        let y = middle(row);
        shapes.push(line(vec![(clock.start, y), (clock.end, y)], 0.7, RULE));
        shapes.push(words(4.0, y, name, Anchor::Start, TEXT));
    }
    shapes.push(title(4.0, order_top - 14.0, "Everyone's order"));
    for o in 1..=5 {
        let y = order.at(f64::from(o));
        shapes.push(line(vec![(clock.start, y), (clock.end, y)], 0.7, RULE));
        shapes.push(words(
            clock.start - 8.0,
            y,
            o.to_string(),
            Anchor::End,
            WEAK,
        ));
    }
    // Each event's line, from its owner down into the order all share.
    for event in &inside {
        let x = clock.at(event.t);
        let mut rows: Vec<(usize, Paint)> = event
            .relations
            .iter()
            .zip(&event.written)
            .filter_map(|(full, text)| {
                let o = owner(full);
                Some((owners.iter().position(|k| *k == o)?, hue(text)))
            })
            .collect();
        if rows.is_empty() {
            rows.push((owners.len(), WEAK));
        }
        let first = rows.iter().map(|(r, _)| *r).min().unwrap_or(0);
        shapes.push(line(
            vec![(x, middle(first)), (x, order.start)],
            0.8,
            event_paint(0.45),
        ));
        for (row, paint) in rows {
            shapes.push(dot(x, middle(row), 4.6, paint));
        }
    }
    // The order, as a staircase: each step at its own order from its start to its end.
    let mut stairs = Vec::new();
    for step in data
        .steps
        .iter()
        .filter(|s| s.start >= from && s.end() <= to)
    {
        let y = order.at(f64::from(step.order));
        stairs.push((clock.at(step.start), y));
        stairs.push((clock.at(step.end()), y));
    }
    shapes.push(line(
        stairs,
        1.5,
        solid(Ink::Rgb(rgb24(colors::SOLVER_BDF_ORDER))),
    ));
    let under = order.start + 14.0;
    for t in ticks(from, to, 10) {
        shapes.push(words(clock.at(t), under, short(t, 4), Anchor::Middle, WEAK));
    }
    shapes.push(words(4.0, under, "t, s", Anchor::Start, WEAK));
    // Which colour is which relation.
    let mut x = 4.0;
    for text in &kinds {
        shapes.push(dot(x + 4.0, under + 20.0, 4.0, hue(text)));
        shapes.push(words(x + 12.0, under + 20.0, *text, Anchor::Start, WEAK));
        x += 28.0 + text.chars().count() as f32 * 6.4;
    }
    let mut counts = vec![0usize; owners.len()];
    for relation in inside.iter().flat_map(|e| &e.relations) {
        if let Some(i) = owners.iter().position(|o| *o == owner(relation)) {
            counts[i] += 1;
        }
    }
    let scheduled = inside.iter().filter(|e| e.relations.is_empty()).count();
    let tally: Vec<String> = owners
        .iter()
        .zip(&counts)
        .map(|(o, n)| format!("{o} {n}"))
        .collect();
    Ok(Figure {
        height: under + 32.0,
        base: shapes,
        layers: Vec::new(),
        frames: vec![Frame {
            t: to,
            heading: format!(
                "{} in this window: {}, scheduled {scheduled}",
                plural(inside.len(), "event", "events"),
                tally.join(", ")
            ),
            words: String::new(),
            hold_ms: 0,
            edges: Vec::new(),
            shapes: Vec::new(),
        }],
        note: "Drawn from Rumoca's record of the run's events and the solver's accepted steps. \
               Each dot in a component's row is one of its relations changing, up or down; the clock's row holds the scheduled times."
            .to_owned(),
    })
}

/// **When each variable passed a value, against a recorded time.**
fn crossings(
    data: &Data<'_>,
    of: &[String],
    above: f64,
    (record, label): (f64, &str),
    symbol: &str,
) -> Result<Figure, String> {
    let names: Vec<&str> = of.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for name in &names {
        let first = data
            .times
            .iter()
            .zip(data.values(name)?)
            .find(|(_, v)| v.is_some_and(|v| v > above))
            .map(|(t, _)| *t);
        found.push(first);
    }
    let known = found.iter().flatten().copied().chain([record]);
    let low = known.clone().fold(f64::INFINITY, f64::min);
    let high = known.fold(f64::NEG_INFINITY, f64::max);
    let pad = ((high - low) * 0.12).max(0.05);
    let x = Scale {
        low: low - pad,
        high: high + pad,
        start: 96.0,
        end: WIDTH - 104.0,
    };
    const ROW: f32 = 27.0;
    let top = 26.0;
    let floor = top + ROW * names.len() as f32;
    let at = x.at(record);
    let mut shapes = Vec::new();
    for t in ticks(x.low, x.high, 6) {
        shapes.push(line(vec![(x.at(t), top), (x.at(t), floor)], 0.7, RULE));
        shapes.push(words(
            x.at(t),
            floor + 10.0,
            short(t, 4),
            Anchor::Middle,
            WEAK,
        ));
    }
    shapes.push(words(4.0, floor + 10.0, "t, s", Anchor::Start, WEAK));
    for ((name, first), row) in shared_names(&names).into_iter().zip(&found).zip(0..) {
        let y = top + ROW * (row as f32 + 0.5);
        let paint = solid(data.colour(names[row]));
        shapes.push(words(4.0, y, name, Anchor::Start, TEXT));
        let said = match first {
            Some(t) => {
                shapes.push(FigureShape::Bar {
                    x: at.min(x.at(*t)),
                    y: y - 3.0,
                    w: (at - x.at(*t)).abs(),
                    h: 6.0,
                    paint: Paint {
                        alpha: 0.55,
                        ..paint
                    },
                });
                shapes.push(dot(x.at(*t), y, 5.0, paint));
                let away = t - record;
                format!(
                    "{:.2} s {}",
                    away.abs(),
                    if away < 0.0 { "early" } else { "late" }
                )
            }
            None => {
                let (_, peak) = data.range(&[names[row]], x.low.min(0.0), f64::INFINITY)?;
                shapes.push(line(vec![(x.start, y), (x.end, y)], 0.7, RULE));
                format!("peaks at {peak:.0} {symbol}")
            }
        };
        shapes.push(words(WIDTH - 4.0, y, said, Anchor::End, TEXT));
    }
    shapes.push(line(
        vec![(at, top - 6.0), (at, floor + 2.0)],
        1.8,
        record_paint(),
    ));
    shapes.push(words(at, 10.0, label, Anchor::Middle, record_paint()));
    Ok(Figure {
        height: floor + 22.0,
        base: shapes,
        layers: Vec::new(),
        frames: vec![Frame {
            t: record,
            heading: format!("First time above {} {symbol}", short(above, 6)),
            words: String::new(),
            hold_ms: 0,
            edges: Vec::new(),
            shapes: Vec::new(),
        }],
        note: "Each dot is the first sample above the value, which for a relation in the model \
               is the event Rumoca located. The distance to the record is HRW's subtraction."
            .to_owned(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::simulation_view::ReportSimulation;

    /// A small model with everything the figures draw: two copies of a part that owns a
    /// relation, a relation of the model's own, an input that turns at a known time, and a
    /// sum of parts.
    pub(crate) const PAIR: &str = "model Pair\n  model Part\n    parameter Real rate = 1;\n    \
        Real x(start = 1, fixed = true);\n    Boolean low = x < 0.5;\n  equation\n    \
        der(x) = -rate * x;\n  end Part;\n  Part slow(rate = 1);\n  Part fast(rate = 2);\n  \
        Real push = if time < 1 then 0 else time - 1;\n  Real level(start = 0.1, fixed = true);\n  \
        Real total;\n  Boolean full = level > 0.4;\nequation\n  der(level) = push;\n  \
        total = slow.x + fast.x + push;\nend Pair;\n";

    /// PAIR compiled and run for two seconds, as the page's data.
    pub(crate) fn pair_page(name: &str) -> Value {
        let dir = std::env::temp_dir().join(format!("hrw-figure-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Pair.mo");
        std::fs::write(&file, PAIR).unwrap();
        let message = crate::worker::compile_file(&file, Vec::new()).expect("a compile");
        let compiled = crate::compiled::Compiled::from_message(message)
            .unwrap_or_else(|_| panic!("compile_file answers with a compile"));
        let run = ReportSimulation {
            result: crate::worker::simulate_file(&file, "Pair", 2.0, Vec::new()),
            settings: None,
        };
        let page = compiled.page_data(Some(PAIR), Some(&run));
        let _ = std::fs::remove_dir_all(&dir);
        page
    }

    fn drawn(page: &Value, spec: &Value) -> Result<Figure, String> {
        let spec: FigureSpec = serde_json::from_value(spec.clone()).map_err(|e| e.to_string())?;
        let run = Run::from_report(&page["simulation"]).expect("a run");
        let events = list(&page["stages"])
            .iter()
            .find(|s| s["key"] == "events")
            .map(|s| &s["value"]);
        draw(&spec, &run, &page["simulation"], events)
    }

    /// The event numbers, from 1, whose relation is `relation`; the scheduled one is `""`.
    fn event_of(page: &Value, relation: &str) -> usize {
        let run = Run::from_report(&page["simulation"]).unwrap();
        let events = list(&page["stages"])
            .iter()
            .find(|s| s["key"] == "events")
            .map(|s| &s["value"]);
        let data = Data::new(&run, &page["simulation"], events).unwrap();
        1 + data
            .events
            .iter()
            .position(|e| e.relations.first().map_or("", String::as_str) == relation)
            .unwrap_or_else(|| panic!("no event `{relation}` in {:?}", data.events))
    }

    /// Every word a figure shows, in its shapes and its frames.
    fn said(figure: &Figure) -> String {
        let shapes = figure
            .base
            .iter()
            .chain(figure.frames.iter().flat_map(|f| &f.shapes));
        let mut out: Vec<String> = shapes
            .filter_map(|s| match s {
                FigureShape::Words { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        for frame in &figure.frames {
            out.push(frame.heading.clone());
            out.push(frame.words.clone());
        }
        out.join("\n")
    }

    /// **Each figure, from a real compile and run**, shows what the run did: the solver film
    /// ends with every step uncovered and stops at every event; the microscope tells a step
    /// that went past a crossing from one that ended on a scheduled time; each dot of the
    /// lanes is in its owner's row; a crossing is measured from the record.
    #[test]
    fn the_figures_show_what_a_real_run_did() {
        let page = pair_page("kinds");
        let steps = list(&page["simulation"]["diagnostics"]["steps"]).len();
        let events = list(&page["simulation"]["events"]).len();
        assert_eq!(events, 4, "{}", page["simulation"]["events"]);

        let film = drawn(
            &page,
            &json!({ "kind": "solver", "show": ["slow.x", "fast.x"], "captions": [
                { "at": "start", "text": "There are {{count(solver.h)}} steps." },
            ] }),
        )
        .unwrap();
        assert_eq!(film.layers[1].len(), steps, "a column for every step");
        assert_eq!(film.frames.last().unwrap().edges, vec![WIDTH - 12.0; 2]);
        assert_eq!(film.frames[0].words, format!("There are {steps} steps."));
        let words = said(&film);
        for name in [
            "slow.x < 0.5",
            "fast.x < 0.5",
            "level > 0.4",
            "a scheduled time",
        ] {
            assert!(
                words.contains(name),
                "no event `{name}` in the film: {words}"
            );
        }

        let crossing = drawn(
            &page,
            &json!({ "kind": "event", "event": event_of(&page, "fast.x < 0.5") }),
        )
        .unwrap();
        let words = said(&crossing);
        assert!(words.contains("The step has gone past a change"), "{words}");
        assert!(words.contains("is discarded"), "{words}");
        let scheduled = event_of(&page, "");
        let landed = drawn(
            &page,
            &json!({ "kind": "event", "event": scheduled, "show": "push" }),
        )
        .unwrap();
        let words = said(&landed);
        assert!(
            words.contains("The step ends exactly on the event"),
            "{words}"
        );
        assert!(!words.contains("discarded"), "nothing was: {words}");

        let lanes = drawn(&page, &json!({ "kind": "lanes", "from": "0", "to": "2" })).unwrap();
        assert_eq!(
            lanes.frames[0].heading,
            "4 events in this window: slow 1, fast 1, the model 1, scheduled 1"
        );

        // x = exp(-rate t) falls below a half; the crossing is about rising through a value.
        let rises = drawn(
            &page,
            &json!({ "kind": "crossings", "of": ["level", "slow.x"], "above": "0.4",
                     "record": { "at": "2", "label": "the end" }, "symbol": "" }),
        )
        .unwrap();
        // level = 0.1 + (t - 1)^2 / 2 passes 0.4 at t = 1 + sqrt(0.6), 0.225 s before 2.
        assert!(said(&rises).contains("0.23 s early"), "{}", said(&rises));
    }

    /// **A balance is drawn only if its parts make its total.** The true sum plays, one frame
    /// for each moment sampled; one with a part missing is refused, with the first time it
    /// fails.
    #[test]
    fn a_balance_that_does_not_add_up_is_refused() {
        let page = pair_page("balance");
        let term = |var: &str| json!({ "var": var, "label": var, "colour": "blue" });
        let spec = |terms: Vec<Value>| {
            json!({ "kind": "balance", "terms": terms, "total": "total", "unit": "1",
                    "symbol": "units", "beside": "slow.x", "from": "0", "to": "2" })
        };
        let film = drawn(
            &page,
            &spec(vec![term("slow.x"), term("fast.x"), term("push")]),
        )
        .unwrap();
        assert!(film.is_film());
        let wrong = drawn(&page, &spec(vec![term("slow.x"), term("push")])).unwrap_err();
        assert!(wrong.contains("at t = 0 the terms add up to 1"), "{wrong}");
    }

    /// What a walk asks for wrongly is refused with the reason, never drawn as something else.
    #[test]
    fn a_figure_that_cannot_be_true_is_refused() {
        let page = pair_page("refused");
        for (spec, why) in [
            (
                json!({ "kind": "event", "event": 9 }),
                "there is no event 9",
            ),
            (
                json!({ "kind": "event", "event": event_of(&page, "") }),
                "needs a variable to `show`",
            ),
            (
                json!({ "kind": "solver", "show": ["nobody"] }),
                "no variable `nobody`",
            ),
            (json!({ "kind": "solver", "show": ["push"] }), "above zero"),
            (
                json!({ "kind": "lanes", "from": "0", "to": "9" }),
                "outside the run",
            ),
            (json!({ "kind": "picture" }), "unknown variant"),
            (
                json!({ "kind": "lanes", "from": "0", "to": "2", "look": 1 }),
                "unknown field",
            ),
            (
                json!({ "kind": "solver", "show": ["slow.x"], "captions": [
                    { "at": "start", "text": "[[src: der(x)]]" } ] }),
                "no links",
            ),
            (
                json!({ "kind": "solver", "show": ["slow.x"], "captions": [
                    { "at": "3", "text": "late" } ] }),
                "after the film's last frame",
            ),
        ] {
            let error = drawn(&page, &spec).unwrap_err();
            assert!(error.contains(why), "{spec}: {error}");
        }
        // A root whose text in the run is not the Events stage's relation names the wrong
        // thing, so nothing is drawn.
        let mut mixed = page;
        for event in mixed["simulation"]["events"].as_array_mut().unwrap() {
            if let Some(root) = event["roots"].get_mut(0) {
                root["text"] = "y < 0.5".into();
            }
        }
        let error = drawn(&mixed, &json!({ "kind": "lanes", "from": "0", "to": "2" })).unwrap_err();
        assert!(
            error.contains("in the Events stage and `y < 0.5`"),
            "{error}"
        );
    }

    #[test]
    fn a_relation_is_unqualified_but_a_number_is_not() {
        assert_eq!(unqualified("a.fuel.h >= a.fuel.h_fail"), "h >= h_fail");
        assert_eq!(unqualified("a.x < 0.5"), "x < 0.5");
    }
}
