//! The simulation's plots: the trajectories, and the solver's step size and order below
//! them, on one shared time axis.
//!
//! Drawn from the page data's `simulation` object (`hrw::simulation_view::to_json`), which
//! the report draws too: the curves, where each breaks at a jump, their
//! colours, the solver's steps with their labels, and a marker for each event Rumoca
//! entered Event Mode for. An open walk adds its moments in the system (`set_moments`).
//!
//! **How a canvas works in GPUI.** `canvas(prepaint, paint)` is a box you draw yourself.
//! `prepaint` runs once its size is known, and `paint` gets a window to draw rectangles,
//! paths and text on, in window coordinates (y grows downward).

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, ContentMask, Context, Entity, EventEmitter, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Render, Rgba, ScrollEvent,
    SharedString, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, rgb,
    size,
};
use hrw::plot_labels::{log_step_tick, trajectory_label};
use serde_json::Value;

use crate::selection::Area;
use crate::text_field::{FieldEvent, TextField};
use crate::theme;
use crate::views::text;
use crate::widgets::{checkbox, menu_box, menu_item, tip};

mod showing;
pub use showing::Showing;

/// **A branch or a variable of the browser's tree** (`hrw::variable_browser::tree`): its
/// last name part, its whole path, the run's variable at that path if there is one, and
/// what is under it.
#[derive(Debug, Clone)]
struct BrowseNode {
    label: String,
    path: String,
    series: Option<usize>,
    children: Vec<BrowseNode>,
}

impl BrowseNode {
    fn list(value: &Value) -> Vec<Self> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| Self {
                label: text(&n["label"]),
                path: text(&n["path"]),
                series: n["series"].as_u64().map(|i| i as usize),
                children: Self::list(&n["children"]),
            })
            .collect()
    }
}

/// **One row of the browser as drawn**: a heading, a branch to open or close, or a variable
/// to add or take off. `depth` is how far it is indented.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowseRow {
    Heading(String),
    Branch {
        path: String,
        label: String,
        count: usize,
        depth: usize,
        open: bool,
    },
    Variable {
        series: usize,
        label: String,
        depth: usize,
    },
    /// Matches past the ones listed, counted.
    More(String),
}

/// The words the browser shows, all from `hrw::variable_browser`.
#[derive(Debug, Clone, Default)]
struct BrowserWords {
    heading: String,
    start_here: String,
    hide_constant: String,
    matches_listed: usize,
}

/// Room for the y labels (the same in every plot, so their time axes line up) and the
/// x labels.
const LEFT: f32 = 64.0;
const BOTTOM: f32 = 22.0;
/// The trajectories' least height.
const MIN_TRAJECTORIES: f32 = 180.0;
/// How near a curve the pointer must be to name it, in pixels.
const REACH: f64 = 24.0;

type Span = (f64, f64);

/// One drawn line: its points, and whether it is the dashed, discarded part of a step.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    points: Vec<[f64; 2]>,
    dashed: bool,
}

/// One named curve, in as many unbroken lines as it has pieces.
#[derive(Debug, Clone)]
struct Curve {
    name: SharedString,
    colour: Rgba,
    lines: Vec<Line>,
    /// The samples as recorded, for the readout: never an interpolated value.
    values: Vec<Option<f64>>,
    /// The same curve for a logarithmic axis: each sample's base-10 logarithm, broken
    /// wherever a sample is zero or negative (`hrw::simulation_view::log_values`).
    log_lines: Vec<Line>,
    log_values: Vec<Option<f64>>,
}

/// A curve as it goes to the screen.
struct Drawn {
    lines: Vec<Line>,
    colour: Rgba,
    width: Pixels,
}

/// Which of the plots. Its position here is its index in `Plots`' arrays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panel {
    Trajectories,
    StepSize,
    Order,
    /// How far a realtime plant is behind the clock (`hrw::plant_clock`).
    Clock,
}

impl Panel {
    fn name(self) -> &'static str {
        match self {
            Self::Trajectories => "plot:trajectories",
            Self::StepSize => "plot:step-size",
            Self::Order => "plot:order",
            Self::Clock => "plot:clock",
        }
    }
}

struct SolverStep {
    start: f64,
    end: f64,
    label: String,
}

/// **A vertical line at one time**: an event Rumoca entered Event Mode for
/// (`hrw::simulation_view` words it), or a walk's moment in the modelled system
/// (`hrw::compile_report::CheckedMoment`). `detail` is what the pointer shows on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub t: f64,
    pub label: String,
    pub detail: String,
}

/// How near a marker's line the pointer must be to show its detail, in pixels.
const MARKER_REACH: f32 = 4.0;

/// A marker as it goes to the screen: where, in what colour, dashed (Rumoca's) or solid
/// (the system's), and the label drawn beside it, if any.
#[derive(Clone)]
struct Mark {
    t: f64,
    colour: Rgba,
    dashed: bool,
    label: Option<String>,
}

/// **A place on a curve**: its samples `from` to `to` in the run's order, the same one for a
/// single moment. Always recorded samples, never a point between two.
#[derive(Debug, Clone, PartialEq)]
pub struct CurvePlace {
    pub name: String,
    pub from: usize,
    pub to: usize,
}

/// The reader pointed at a place on a curve.
pub struct PointAtCurve(pub CurvePlace);

impl EventEmitter<PointAtCurve> for Plots {}

/// The plots, and what the reader has done to them: zoom, hidden curves, the pointer.
pub struct Plots {
    times: Arc<Vec<f64>>,
    /// The curves of each [`Panel`].
    curves: [Vec<Curve>; 4],
    shown: Vec<bool>,
    steps: Vec<SolverStep>,
    /// Whether the trajectories' axis is logarithmic. The solver plots never change.
    log: bool,
    /// The run's events, from the page data (`markers`), drawn dashed in every plot.
    events: Vec<Marker>,
    /// Whether the events are drawn: the *Events* check box, off until the reader checks it
    /// (Doug, 2026-12-30).
    show_events: bool,
    /// The open walk's moments in the system (`set_moments`), drawn solid and labelled.
    moments: Vec<Marker>,
    event_colour: Rgba,
    moment_colour: Rgba,
    events_toggle: String,
    events_tip: String,
    /// The browser the curves are added from (`hrw::variable_browser`): its tree, the
    /// variables it suggests first, and each variable's marks, aligned with the curves.
    tree: Vec<BrowseNode>,
    start_here: Vec<usize>,
    marks: Vec<Vec<String>>,
    /// What each mark means, for its tooltip.
    meanings: Value,
    /// The branches the reader has opened, by path.
    expanded: HashSet<String>,
    /// Whether constant variables are left out of the browser.
    hide_constant: bool,
    /// The browser's filter field, once the plots are on screen (`attach_filter`).
    filter: Option<Entity<TextField>>,
    words: BrowserWords,
    axis_names: [String; 4],
    /// What the pointer says on the clock plot, one for each pass; empty when the run has no
    /// clock, and then there is no such plot.
    clock_labels: Vec<String>,
    legend: String,
    warning: Option<String>,
    /// Why the curves stop before the stop time, when the model called `terminate()`.
    termination: Option<String>,
    diagnostics_heading: String,
    no_diagnostics: Option<String>,
    full_x: Span,
    /// The time span on screen, shared by all of them.
    x: Span,
    /// Each panel's vertical span, when the reader chose one.
    y: [Option<Span>; 4],
    /// The time window a walk's stop set (`show_stop`): adding or hiding a curve fits the
    /// height to the curves inside it, as the page does (`fitTo`). `None`: the whole run.
    /// A double click, back to the view chosen, forgets it.
    fit_to: Option<Span>,
    /// Whether the whole run is shown or only its end, and the field its length is typed in.
    showing: Rc<Cell<Showing>>,
    showing_field: Option<Entity<TextField>>,
    pointer: Option<(Panel, Point<Pixels>)>,
    /// The curve drawn over the others, in gold: the followed variable's.
    followed: Vec<String>,
    grabbed: Option<(Panel, Point<Pixels>, Span, Span)>,
    /// The place marked: what a question is about.
    marked: Option<CurvePlace>,
    /// A right click's menu: where it is, and the place it offers.
    menu: Option<(Point<Pixels>, CurvePlace)>,
    /// A stretch being marked by a drag with Shift held.
    stretching: Option<CurvePlace>,
    areas: [Rc<Cell<Bounds<Pixels>>>; 4],
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect()
}

fn points(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .collect()
}

/// A trajectory's lines: one per segment (a jump separates two), broken again wherever a
/// value is not a number, so no line is ever drawn across a gap.
fn trajectory_lines(times: &[f64], values: &[Option<f64>], segments: &Value) -> Vec<Line> {
    let mut lines = Vec::new();
    for segment in segments.as_array().into_iter().flatten() {
        let bound = |i: usize| {
            segment[i]
                .as_u64()
                .map_or(0, |n| (n as usize).min(values.len()).min(times.len()))
        };
        let mut points = Vec::new();
        for i in bound(0)..bound(1) {
            match values[i] {
                Some(value) => points.push([times[i], value]),
                None if !points.is_empty() => lines.push(std::mem::take(&mut points)),
                None => {}
            }
        }
        if !points.is_empty() {
            lines.push(points);
        }
    }
    lines
        .into_iter()
        .map(|points| Line {
            points,
            dashed: false,
        })
        .collect()
}

/// A solver curve's lines: each run solid, and the part of a step thrown away at an event
/// dashed.
fn solver_lines(runs: &Value) -> Vec<Line> {
    runs.as_array()
        .into_iter()
        .flatten()
        .flat_map(|run| {
            [(&run["kept"], false), (&run["discarded"], true)]
                .into_iter()
                .map(|(v, dashed)| Line {
                    points: points(v),
                    dashed,
                })
                .filter(|line| !line.points.is_empty())
        })
        .collect()
}

impl Plots {
    /// `None` when the object holds no successful run.
    pub fn new(simulation: &Value) -> Option<Self> {
        if simulation["simulated"] != true {
            return None;
        }
        let times = numbers(&simulation["times"]);
        let trajectories: Vec<Curve> = simulation["series"]
            .as_array()?
            .iter()
            .map(|s| {
                let values: Vec<Option<f64>> = s["values"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(Value::as_f64)
                    .collect();
                let log_values = hrw::simulation_view::log_values(&values);
                Curve {
                    name: text(&s["name"]).into(),
                    colour: theme::from_hex(&text(&s["color"])),
                    lines: trajectory_lines(&times, &values, &s["segments"]),
                    log_lines: trajectory_lines(&times, &log_values, &s["segments"]),
                    values,
                    log_values,
                }
            })
            .collect();
        // The page's heading says a click on a name takes a curve off; here the dot does.
        let legend = hrw::simulation_view::WINDOW_LEGEND_HEADING.to_owned();
        let browser = &simulation["browser"];
        let marks: Vec<Vec<String>> = browser["marks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| m.as_array().into_iter().flatten().map(text).collect())
            .collect();
        let d = &simulation["diagnostics"];
        let solver = |runs: &str, axis: &str, colour: &str| -> Vec<Curve> {
            if d.is_null() {
                return Vec::new();
            }
            vec![Curve {
                name: text(&d[axis]).into(),
                colour: theme::from_hex(&text(&d[colour])),
                lines: solver_lines(&d[runs]),
                values: Vec::new(),
                log_lines: Vec::new(),
                log_values: Vec::new(),
            }]
        };
        let clock = &simulation["clock"];
        // The line, and each pass without a command as a line of one point, drawn as a dot.
        let clock_curves = if clock.is_null() {
            Vec::new()
        } else {
            let curve = |name: &str, colour: &str, lines: Vec<Vec<[f64; 2]>>| Curve {
                name: name.to_owned().into(),
                colour: theme::from_hex(&text(&clock[colour])),
                lines: lines
                    .into_iter()
                    .map(|points| Line {
                        points,
                        dashed: false,
                    })
                    .collect(),
                values: Vec::new(),
                log_lines: Vec::new(),
                log_values: Vec::new(),
            };
            let missed = points(&clock["missed"]);
            vec![
                curve("behind", "color", vec![points(&clock["line"])]),
                curve(
                    "missed",
                    "missed_color",
                    missed.into_iter().map(|p| vec![p]).collect(),
                ),
            ]
        };
        let full_x = match numbers(&simulation["x_span"])[..] {
            [lo, hi] => (lo, hi),
            _ => (0.0, 1.0),
        };
        // A large run starts with nothing plotted: its curves on one axis would hide one
        // another (`hrw::simulation_view::shown_at_first`).
        let at_first = hrw::simulation_view::shown_at_first(trajectories.len());
        let events = simulation["markers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                Some(Marker {
                    t: m["t"].as_f64()?,
                    label: text(&m["label"]),
                    detail: text(&m["detail"]),
                })
            })
            .collect();
        Some(Self {
            shown: vec![at_first; trajectories.len()],
            log: false,
            events,
            show_events: false,
            moments: Vec::new(),
            event_colour: theme::from_hex(&text(&simulation["event_color"])),
            moment_colour: theme::from_hex(&text(&simulation["moment_color"])),
            events_toggle: text(&simulation["events_toggle"]),
            events_tip: text(&simulation["events_toggle_tip"]),
            tree: BrowseNode::list(&browser["tree"]),
            start_here: browser["start_here"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i.as_u64().map(|i| i as usize))
                .collect(),
            marks,
            meanings: browser["meanings"].clone(),
            expanded: HashSet::new(),
            hide_constant: true,
            filter: None,
            words: BrowserWords {
                heading: text(&browser["heading"]),
                start_here: text(&browser["start_here_heading"]),
                hide_constant: text(&browser["hide_constant"]),
                matches_listed: browser["matches_listed"].as_u64().unwrap_or(200) as usize,
            },
            curves: [
                trajectories,
                solver("step_size", "step_axis", "step_color"),
                solver("order", "order_axis", "order_color"),
                clock_curves,
            ],
            clock_labels: clock["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .collect(),
            steps: d["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| {
                    Some(SolverStep {
                        start: s["start"].as_f64()?,
                        end: s["t"].as_f64()?,
                        label: text(&s["label"]),
                    })
                })
                .collect(),
            axis_names: [
                hrw::simulation_view::trajectory_axis(false).to_owned(),
                text(&d["step_axis"]),
                text(&d["order_axis"]),
                text(&clock["heading"]),
            ],
            legend,
            warning: simulation["non_finite"].as_str().map(str::to_owned),
            termination: simulation["termination"].as_str().map(str::to_owned),
            diagnostics_heading: text(&simulation["diagnostics_heading"]),
            no_diagnostics: d.is_null().then(|| text(&simulation["no_diagnostics"])),
            times: Arc::new(times),
            full_x,
            x: full_x,
            y: [None; 4],
            fit_to: None,
            showing: Default::default(),
            showing_field: None,
            pointer: None,
            followed: Vec::new(),
            grabbed: None,
            marked: None,
            menu: None,
            stretching: None,
            areas: Default::default(),
        })
    }

    /// **A run still going has more samples**: a co-simulation's passes arrive in
    /// batches (`hrw::cosim`), a batch run's samples as `SimulatedSoFar`. Take the newer run's samples, keeping what the reader chose
    /// (the curves shown, the browser, its filter, a zoom), and follow the run's growing
    /// end, whole or only its last seconds (`showing`), unless the reader zoomed in. `false` when the newer run's variables differ,
    /// so the caller makes new plots instead.
    pub fn grow(&mut self, simulation: &Value, cx: &mut Context<Self>) -> bool {
        let Some(newer) = Plots::new(simulation) else {
            return false;
        };
        let same_variables = newer.curves[0].len() == self.curves[0].len()
            && newer.curves[0]
                .iter()
                .zip(&self.curves[0])
                .all(|(new, old)| new.name == old.name);
        if !same_variables {
            return false;
        }
        let following_the_run = self.following();
        self.times = newer.times;
        self.curves = newer.curves;
        // The solver's steps and the run's events grow with it too: the step-size and
        // order plots, their hover labels, and the note shown while there are none.
        self.steps = newer.steps;
        self.clock_labels = newer.clock_labels;
        self.axis_names = newer.axis_names;
        self.name_trajectory_axis();
        self.no_diagnostics = newer.no_diagnostics;
        self.events = newer.events;
        // What is said about the run, and which variables have changed in it so far.
        self.warning = newer.warning;
        self.termination = newer.termination;
        self.marks = newer.marks;
        self.start_here = newer.start_here;
        self.full_x = newer.full_x;
        if following_the_run {
            self.x = self.followed_span();
        }
        cx.notify();
        true
    }

    /// Draw the followed variables' curves in gold, over the rest: one, or every instance of
    /// a declaration. Each is shown even if it was hidden.
    pub fn follow(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        for (i, curve) in self.curves[0].iter().enumerate() {
            if names.iter().any(|n| n.as_str() == curve.name.as_ref()) {
                self.shown[i] = true;
            }
        }
        self.followed = names;
        // A followed curve shown at a stop is fitted in, not left off the plot; elsewhere
        // the reader's own zoom stands.
        if self.fit_to.is_some() {
            self.refit();
        }
        cx.notify();
    }

    /// **Set the plots up for a walk's stop**: only the curves named, over the window
    /// `from` to `to`, with the height fitted to those curves inside it
    /// (`hrw::simulation_view::fitted_span`). The reader can still zoom and pan from there.
    /// A name the run does not have is ignored: the walk was checked against this run.
    pub fn show_stop(&mut self, names: &[String], from: f64, to: f64, cx: &mut Context<Self>) {
        for (i, curve) in self.curves[Panel::Trajectories as usize].iter().enumerate() {
            self.shown[i] = names
                .iter()
                .any(|name| name.as_str() == curve.name.as_ref());
        }
        self.x = (from, to);
        let shown: Vec<&[Option<f64>]> = self
            .visible(Panel::Trajectories)
            .into_iter()
            .map(|curve| self.values_of(curve))
            .collect();
        let fitted = hrw::simulation_view::fitted_span(&self.times, shown, from, to);
        self.y = [Some(fitted), None, None, None];
        self.fit_to = Some((from, to));
        cx.notify();
    }

    /// **Fit the trajectories' height to the curves shown**: inside the walk stop's window
    /// when one is set, as the page fits (sweep, 2026-12-23: the window fitted the whole
    /// run, so a curve added at a stop could flatten the stop's curves), else over the
    /// whole run.
    fn refit(&mut self) {
        self.y[0] = match self.fit_to {
            Some((from, to)) => {
                let shown: Vec<&[Option<f64>]> = self
                    .visible(Panel::Trajectories)
                    .into_iter()
                    .map(|curve| self.values_of(curve))
                    .collect();
                Some(hrw::simulation_view::fitted_span(
                    &self.times,
                    shown,
                    from,
                    to,
                ))
            }
            None => None,
        };
    }

    /// **Mark a walk's moments in the system** (`hrw::compile_report::check_moments`), or
    /// with an empty list, mark none. They stay until replaced: a walk's moments hold for
    /// every stop.
    pub fn set_moments(&mut self, moments: Vec<Marker>, cx: &mut Context<Self>) {
        self.moments = moments;
        cx.notify();
    }

    /// Show or hide the run's event markers, as the *Events* check box does.
    pub fn set_show_events(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_events = show;
        cx.notify();
    }

    /// **Give the browser its filter field.** A field is an entity of its own, made in a
    /// `Context`, which `new` does not have; the window calls this as it puts the plots on
    /// screen. Each edit draws the browser again (`cx.subscribe`: GPUI calls the closure
    /// whenever the field emits an event).
    pub fn attach_filter(&mut self, cx: &mut Context<Self>) {
        let hint = hrw::variable_browser::FILTER_HINT;
        let field = cx.new(|cx| TextField::new("plot-filter", hint, cx));
        cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify())
            .detach();
        self.filter = Some(field);
    }

    /// The filter's text, or nothing before the field exists.
    pub fn filter_text(&self, cx: &App) -> String {
        self.filter
            .as_ref()
            .map(|f| f.read(cx).text().to_owned())
            .unwrap_or_default()
    }

    /// Whether a variable is marked constant and constants are folded away.
    fn folded(&self, series: usize) -> bool {
        self.hide_constant
            && self
                .marks
                .get(series)
                .is_some_and(|m| m.iter().any(|m| m == hrw::variable_browser::CONSTANT))
    }

    /// **The browser's rows for a filter.** With none: *Start here*, then the tree, with
    /// only the opened branches' contents. With one: every variable whose name holds it,
    /// sorted, up to `matches_listed`, then a count of the rest
    /// (`hrw::variable_browser::filtered`, which the page filters with too). Constants are
    /// left out while the box says so, and a branch with nothing left under it goes too.
    pub fn browser_rows(&self, filter: &str) -> Vec<BrowseRow> {
        let names: Vec<String> = self.curves[0].iter().map(|c| c.name.to_string()).collect();
        let variable = |series: usize, depth: usize| BrowseRow::Variable {
            series,
            label: names[series].clone(),
            depth,
        };
        let mut rows = Vec::new();
        if !filter.trim().is_empty() {
            let marks: Vec<Vec<&str>> = self
                .marks
                .iter()
                .map(|m| m.iter().map(String::as_str).collect())
                .collect();
            let found = hrw::variable_browser::filtered(&names, &marks, filter, self.hide_constant);
            let listed = self.words.matches_listed;
            rows.extend(found.iter().take(listed).map(|i| variable(*i, 0)));
            if found.len() > listed {
                rows.push(BrowseRow::More(hrw::variable_browser::more_matches(
                    found.len() - listed,
                )));
            }
            return rows;
        }
        if !self.start_here.is_empty() {
            rows.push(BrowseRow::Heading(self.words.start_here.clone()));
            // The box folds constants here too: a flat line starts nothing.
            rows.extend(
                self.start_here
                    .iter()
                    .filter(|i| !self.folded(**i))
                    .map(|i| variable(*i, 0)),
            );
            rows.push(BrowseRow::Heading(
                hrw::variable_browser::EVERYTHING.to_owned(),
            ));
        }
        self.tree_rows(&self.tree, 0, &mut rows);
        rows
    }

    /// The rows of `nodes` and of every opened branch under them.
    fn tree_rows(&self, nodes: &[BrowseNode], depth: usize, rows: &mut Vec<BrowseRow>) {
        for node in nodes {
            let under = self.shown_under(node);
            if node.children.is_empty() {
                if let Some(series) = node.series
                    && under > 0
                {
                    rows.push(BrowseRow::Variable {
                        series,
                        label: node.label.clone(),
                        depth,
                    });
                }
                continue;
            }
            if under == 0 {
                continue;
            }
            let open = self.expanded.contains(&node.path);
            rows.push(BrowseRow::Branch {
                path: node.path.clone(),
                label: node.label.clone(),
                count: under,
                depth,
                open,
            });
            if open {
                // A component that is itself a variable (rare) is listed first inside it.
                if let Some(series) = node.series.filter(|s| !self.folded(*s)) {
                    rows.push(BrowseRow::Variable {
                        series,
                        label: node.label.clone(),
                        depth: depth + 1,
                    });
                }
                self.tree_rows(&node.children, depth + 1, rows);
            }
        }
    }

    /// How many variables under a node the browser lists.
    fn shown_under(&self, node: &BrowseNode) -> usize {
        let own = node.series.is_some_and(|s| !self.folded(s)) as usize;
        own + node
            .children
            .iter()
            .map(|c| self.shown_under(c))
            .sum::<usize>()
    }

    /// The browser's rows as text, for tests: `▸ soviet (40)`, `  P_MW [state]`, …
    pub fn browser_lines(&self, filter: &str) -> Vec<String> {
        self.browser_rows(filter)
            .into_iter()
            .map(|row| match row {
                BrowseRow::Heading(h) => format!("# {h}"),
                BrowseRow::Branch {
                    label,
                    count,
                    depth,
                    open,
                    ..
                } => format!(
                    "{}{} {label} ({count})",
                    "  ".repeat(depth),
                    if open { "\u{25be}" } else { "\u{25b8}" }
                ),
                BrowseRow::Variable {
                    series,
                    label,
                    depth,
                } => {
                    let marks = &self.marks.get(series).cloned().unwrap_or_default();
                    let marks = if marks.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", marks.join(", "))
                    };
                    format!("{}{label}{marks}", "  ".repeat(depth))
                }
                BrowseRow::More(more) => more,
            })
            .collect()
    }

    /// Open or close a branch of the browser.
    pub fn toggle_branch(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_owned());
        }
        cx.notify();
    }

    /// Put a curve on the plot or take it off, and fit the height to what is shown.
    pub fn toggle_curve(&mut self, series: usize, cx: &mut Context<Self>) {
        let Some(on) = self.shown.get_mut(series) else {
            return;
        };
        *on = !*on;
        let now = if *on { "shown" } else { "hidden" };
        self.refit();
        // An action, so `session.json` says which curves are shown.
        let name = self.curves[0][series].name.to_string();
        hrw::diagnostics::record_action("plot-curve", format!("{name} {now}"));
        cx.notify();
    }

    /// Fold constants away, or list them.
    pub fn set_hide_constant(&mut self, hide: bool, cx: &mut Context<Self>) {
        self.hide_constant = hide;
        cx.notify();
    }

    /// The markers that would be drawn now, for tests: the events' times (none while the
    /// check box is off) and the moments' labels.
    pub fn markers_on_screen(&self) -> (Vec<f64>, Vec<String>) {
        let events = if self.show_events {
            self.events.iter().map(|m| m.t).collect()
        } else {
            Vec::new()
        };
        (
            events,
            self.moments.iter().map(|m| m.label.clone()).collect(),
        )
    }

    /// What the pointer would show at `t` on the trajectories, for tests: the readout a
    /// marker adds, if one is there.
    pub fn marker_detail_at(&self, t: f64) -> Option<String> {
        let area = self.areas[Panel::Trajectories as usize].get();
        let x = area.left()
            + px(((t - self.x.0) / (self.x.1 - self.x.0)) as f32 * f32::from(area.size.width));
        self.marker_near(Panel::Trajectories, x)
            .map(|m| m.detail.clone())
    }

    /// The marker whose line is within [`MARKER_REACH`] of window x `at_x` in `panel`: a
    /// moment before an event, since the system's are fewer and drawn over Rumoca's.
    fn marker_near(&self, panel: Panel, at_x: Pixels) -> Option<&Marker> {
        let area = self.areas[panel as usize].get();
        let width = f64::from(f32::from(area.size.width));
        let near = |m: &&Marker| {
            let x = (m.t - self.x.0) / (self.x.1 - self.x.0) * width;
            (x - f64::from(f32::from(at_x - area.left()))).abs() <= f64::from(MARKER_REACH)
        };
        let events: &[Marker] = if self.show_events { &self.events } else { &[] };
        self.moments
            .iter()
            .find(near)
            .or_else(|| events.iter().find(near))
    }

    /// The markers inside the time span on screen, as `panel` draws them: events dashed,
    /// moments solid, and only the trajectories' moments labelled.
    fn marks(&self, panel: Panel) -> Vec<Mark> {
        let inside = |m: &&Marker| m.t >= self.x.0 && m.t <= self.x.1;
        let events: &[Marker] = if self.show_events { &self.events } else { &[] };
        let mut marks: Vec<Mark> = events
            .iter()
            .filter(inside)
            .map(|m| Mark {
                t: m.t,
                colour: self.event_colour,
                dashed: true,
                label: None,
            })
            .collect();
        marks.extend(self.moments.iter().filter(inside).map(|m| Mark {
            t: m.t,
            colour: self.moment_colour,
            dashed: false,
            label: (panel == Panel::Trajectories).then(|| m.label.clone()),
        }));
        marks
    }

    /// **Put curves on the plot**, keeping those already there, and fit the height again.
    /// A name that is not a curve of this run is passed over (the menu offering it greys
    /// it out first).
    pub fn add_curves(&mut self, names: &[String], cx: &mut Context<Self>) {
        for (i, curve) in self.curves[0].iter().enumerate() {
            if names.iter().any(|n| n.as_str() == curve.name.as_ref()) && !self.shown[i] {
                self.shown[i] = true;
                let name = curve.name.to_string();
                hrw::diagnostics::record_action("plot-curve", format!("{name} shown"));
            }
        }
        self.refit();
        cx.notify();
    }

    /// The curves drawn in gold, for tests.
    pub fn followed_for_test(&self) -> Vec<String> {
        self.followed.clone()
    }

    /// The names of `names` that are not curves of this run, in the order given.
    pub fn missing(&self, names: &[String]) -> Vec<String> {
        names
            .iter()
            .filter(|name| {
                !self.curves[0]
                    .iter()
                    .any(|c| c.name.as_ref() == name.as_str())
            })
            .cloned()
            .collect()
    }

    /// The whole run's time span.
    pub fn full_span(&self) -> Span {
        self.full_x
    }

    /// How many solver steps the step-size and order plots draw.
    pub fn solver_step_count(&self) -> usize {
        self.steps.len()
    }

    /// How many passes the clock plot draws, and how many of them got no command, for tests.
    pub fn clock_counts(&self) -> (usize, usize) {
        let missed = self.curves[Panel::Clock as usize].get(1);
        (self.clock_labels.len(), missed.map_or(0, |c| c.lines.len()))
    }

    /// What is on screen, for tests: the shown curves' names, the time span, and the
    /// trajectories' vertical span.
    pub fn on_screen(&self) -> (Vec<String>, Span, Span) {
        let names = self
            .visible(Panel::Trajectories)
            .into_iter()
            .map(|curve| curve.name.to_string())
            .collect();
        (names, self.x, self.y_span(Panel::Trajectories))
    }

    fn is_followed(&self, curve: &Curve) -> bool {
        self.followed
            .iter()
            .any(|f| f.as_str() == curve.name.as_ref())
    }

    /// What to say while no curve is shown (`hrw::simulation_view::none_shown_note`).
    fn none_shown(&self) -> Option<String> {
        let shown = self.shown.iter().filter(|on| **on).count();
        hrw::simulation_view::none_shown_note(self.shown.len(), shown)
    }

    /// The heading above the trajectories, for tests.
    pub fn trajectory_axis(&self) -> &str {
        &self.axis_names[0]
    }

    /// Whether the trajectories' axis is logarithmic, for tests.
    pub fn log_scale(&self) -> bool {
        self.log
    }

    /// Whether `panel` is drawn on a logarithmic axis: only the trajectories can be.
    fn is_log(&self, panel: Panel) -> bool {
        self.log && panel == Panel::Trajectories
    }

    /// A curve's lines as `panel` draws them: as recorded, or their logarithms.
    fn lines_of<'a>(&self, panel: Panel, curve: &'a Curve) -> &'a [Line] {
        if self.is_log(panel) {
            &curve.log_lines
        } else {
            &curve.lines
        }
    }

    /// A curve's samples on the trajectories' axis: as recorded, or their logarithms.
    fn values_of<'a>(&self, curve: &'a Curve) -> &'a [Option<f64>] {
        if self.log {
            &curve.log_values
        } else {
            &curve.values
        }
    }

    /// A height on the trajectories' axis as a value: on a log axis, ten to that power.
    fn value_at_height(&self, y: f64) -> f64 {
        if self.log { 10f64.powf(y) } else { y }
    }

    /// Switch the trajectories between a linear and a logarithmic axis. The height is
    /// fitted again, since a span in one means nothing in the other.
    pub fn set_log(&mut self, log: bool, cx: &mut Context<Self>) {
        self.log = log;
        self.name_trajectory_axis();
        self.y[Panel::Trajectories as usize] = None;
        cx.notify();
    }

    /// The trajectories' axis says whether it is logarithmic.
    fn name_trajectory_axis(&mut self) {
        self.axis_names[0] = hrw::simulation_view::trajectory_axis(self.log).to_owned();
    }

    fn visible(&self, panel: Panel) -> Vec<&Curve> {
        self.curves[panel as usize]
            .iter()
            .enumerate()
            .filter(|(i, _)| panel != Panel::Trajectories || self.shown[*i])
            .map(|(_, curve)| curve)
            .collect()
    }

    /// The vertical span on screen: the reader's, or one that fits what is shown.
    fn y_span(&self, panel: Panel) -> Span {
        if let Some(chosen) = self.y[panel as usize] {
            return chosen;
        }
        // A sliding view fits what is in it; otherwise the height is the whole run's.
        let (from, to) = if self.showing.get().on && self.following() {
            self.x
        } else {
            (f64::NEG_INFINITY, f64::INFINITY)
        };
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for curve in self.visible(panel) {
            for line in self.lines_of(panel, curve) {
                let (low, high) = hrw::simulation_view::heights_within(&line.points, from, to);
                lo = lo.min(low);
                hi = hi.max(high);
            }
        }
        if lo > hi {
            return (0.0, 1.0);
        }
        // A constant curve still needs a span to be drawn in.
        let pad = if hi > lo {
            (hi - lo) * 0.05
        } else {
            lo.abs().max(1.0) * 0.1
        };
        (lo - pad, hi + pad)
    }

    /// A window position as a panel's data coordinates.
    fn data_at(&self, panel: Panel, at: Point<Pixels>) -> (f64, f64) {
        let area = self.areas[panel as usize].get();
        let share = |d: Pixels, whole: Pixels| {
            f64::from(f32::from(d)) / f64::from(f32::from(whole).max(1.0))
        };
        let y = self.y_span(panel);
        (
            self.x.0 + share(at.x - area.left(), area.size.width) * (self.x.1 - self.x.0),
            y.1 - share(at.y - area.top(), area.size.height) * (y.1 - y.0),
        )
    }

    /// Zoom by the wheel about the pointer: time in every plot, and, unless `time_only`
    /// (Ctrl held), height in this one.
    fn zoom(&mut self, panel: Panel, at: Point<Pixels>, factor: f64, time_only: bool) {
        let (cx, cy) = self.data_at(panel, at);
        let about = |s: Span, c: f64| (c - (c - s.0) * factor, c + (s.1 - c) * factor);
        let y = about(self.y_span(panel), cy);
        let x = about(self.x, cx);
        // Past this the arithmetic of the axis itself runs out of digits.
        if x.1 - x.0 > 1e-12 * self.full_x.1.abs().max(1.0) {
            self.hold();
            self.x = x;
            if !time_only {
                self.y[panel as usize] = Some(y);
            }
        }
    }

    /// Move every plot through time by `by` pixels of this panel's width: positive shows
    /// later times, as a scroll bar moved right would. The width of the span stays the same.
    fn move_in_time(&mut self, panel: Panel, by: f32) {
        let width = f64::from(f32::from(self.areas[panel as usize].get().size.width).max(1.0));
        let shift = f64::from(by) / width * (self.x.1 - self.x.0);
        self.hold();
        self.x = (self.x.0 + shift, self.x.1 + shift);
    }

    /// What the pointer is on, in HRW's words.
    fn readout(&self) -> Option<(Panel, Point<Pixels>, String)> {
        let (panel, at) = self.pointer?;
        let area = self.areas[panel as usize].get();
        if !area.contains(&at) {
            return None;
        }
        let (t, y) = self.data_at(panel, at);
        let label = match panel {
            Panel::Trajectories => {
                // The recorded sample's value, or the height under the pointer as a value.
                let nearest = self.nearest(at, REACH);
                let value = nearest.map_or(self.value_at_height(y), |(_, _, value)| value);
                let name = nearest.map_or("", |(curve, _, _)| curve.name.as_ref());
                trajectory_label(name, &self.times, nearest.map(|(_, i, _)| i), (t, value))
            }
            Panel::StepSize | Panel::Order => solver_label(&self.steps, panel, t, y),
            // The pass whose end is nearest the pointer in time.
            Panel::Clock => {
                let after = self.times.partition_point(|at| *at < t);
                let nearest = [after.saturating_sub(1), after]
                    .into_iter()
                    .filter(|i| *i < self.clock_labels.len())
                    .min_by(|a, b| {
                        (self.times[*a] - t)
                            .abs()
                            .total_cmp(&(self.times[*b] - t).abs())
                    });
                nearest.map_or_else(String::new, |i| self.clock_labels[i].clone())
            }
        };
        // A marker under the pointer says what it is, above the usual reading.
        let label = match self.marker_near(panel, at.x) {
            Some(marker) => format!("{}\n\n{label}", marker.detail),
            None => label,
        };
        Some((panel, at, label))
    }

    /// The shown curve whose line passes nearest the pointer, within `reach` pixels, and the
    /// recorded sample at the nearer end of that piece of the line.
    ///
    /// The distance is to the line, not to the samples: on a steep rise two samples can be a
    /// hundred pixels apart, and a pointer on the line between them is near neither. The
    /// two sides of a jump count as joined, so a pointer beside the jump finds it.
    fn nearest(&self, at: Point<Pixels>, reach: f64) -> Option<(&Curve, usize, f64)> {
        let area = self.areas[0].get();
        let y = self.y_span(Panel::Trajectories);
        let per_x = f64::from(f32::from(area.size.width)) / (self.x.1 - self.x.0);
        let per_y = f64::from(f32::from(area.size.height)) / (y.1 - y.0);
        let pointer = [
            f64::from(f32::from(at.x - area.left())),
            f64::from(f32::from(at.y - area.top())),
        ];
        // Only the samples on screen and within reach, and one more at each end, whose line
        // comes in from outside.
        let t = self.x.0 + pointer[0] / per_x;
        let (early, late) = (
            (t - reach / per_x).max(self.x.0),
            (t + reach / per_x).min(self.x.1),
        );
        let first = self.times.partition_point(|x| *x < early).saturating_sub(1);
        let end = (self.times.partition_point(|x| *x <= late) + 1).min(self.times.len());
        let mut best: Option<(f64, &Curve, usize, f64)> = None;
        for curve in self.visible(Panel::Trajectories) {
            // Heights are measured on the axis (a logarithm, on a log axis); the value
            // reported is the sample as recorded.
            let heights = self.values_of(curve);
            let place = |i: usize| -> Option<[f64; 2]> {
                let height = (*heights.get(i)?)?;
                Some([(self.times[i] - self.x.0) * per_x, (y.1 - height) * per_y])
            };
            for i in first..end {
                let Some(from) = place(i) else {
                    continue;
                };
                let next = (i + 1 < end).then(|| place(i + 1)).flatten();
                let (distance, along) = to_line(pointer, from, next.unwrap_or(from));
                let sample = if along > 0.5 { i + 1 } else { i };
                if distance <= reach
                    && best.is_none_or(|b| distance < b.0)
                    && let Some(Some(value)) = curve.values.get(sample)
                {
                    best = Some((distance, curve, sample, *value));
                }
            }
        }
        best.map(|(_, curve, i, value)| (curve, i, value))
    }

    /// The recorded sample of a shown curve nearest a window position, if one is close.
    fn place_near(&self, at: Point<Pixels>) -> Option<CurvePlace> {
        self.nearest(at, REACH).map(|(curve, i, _)| CurvePlace {
            name: curve.name.to_string(),
            from: i,
            to: i,
        })
    }

    /// Where a stretch begins: on the nearest shown curve, however far, at the pointer's
    /// time. A drag that marked nothing would look broken; the band shows what it took.
    fn stretch_from(&self, at: Point<Pixels>) -> Option<CurvePlace> {
        let name = self.nearest(at, f64::INFINITY)?.0.name.to_string();
        let i = self.sample_near(&name, at)?;
        Some(CurvePlace {
            name,
            from: i,
            to: i,
        })
    }

    /// The sample of `name` nearest in time to a window position.
    fn sample_near(&self, name: &str, at: Point<Pixels>) -> Option<usize> {
        let (t, _) = self.data_at(Panel::Trajectories, at);
        let curve = self.curves[0].iter().find(|c| c.name.as_ref() == name)?;
        let far = |i: &usize| (self.times[*i] - t).abs();
        (0..self.times.len())
            .filter(|&i| curve.values.get(i).is_some_and(Option::is_some))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Point at a place: mark it, and tell the window, which makes it the next question's
    /// subject.
    fn point_at(&mut self, place: CurvePlace, cx: &mut Context<Self>) {
        self.menu = None;
        self.marked = Some(place.clone());
        cx.emit(PointAtCurve(place));
        cx.notify();
    }

    /// The stretch being marked ends at the pointer. A click without a drag is one moment.
    fn end_stretch(&mut self, cx: &mut Context<Self>) {
        if let Some(place) = self.stretching.take() {
            let (from, to) = (place.from.min(place.to), place.from.max(place.to));
            self.point_at(CurvePlace { from, to, ..place }, cx);
        }
    }

    /// Mark a place, or nothing.
    pub fn mark(&mut self, place: Option<CurvePlace>, cx: &mut Context<Self>) {
        if self.marked != place {
            self.marked = place;
            cx.notify();
        }
    }

    pub fn marked(&self) -> Option<&CurvePlace> {
        self.marked.as_ref()
    }

    /// The place with these times, if the run has those very samples.
    pub fn place_at(&self, name: &str, from: f64, to: f64) -> Option<CurvePlace> {
        self.curves[0].iter().find(|c| c.name.as_ref() == name)?;
        let first = self.times.iter().position(|t| *t == from)?;
        let last = self.times.iter().rposition(|t| *t == to)?;
        Some(CurvePlace {
            name: name.to_owned(),
            from: first,
            to: if from == to { first } else { last },
        })
    }

    /// The recorded sample of `name` nearest to time `t`, for pictures.
    pub fn place_nearest(&self, name: &str, t: f64) -> Option<CurvePlace> {
        self.curves[0].iter().find(|c| c.name.as_ref() == name)?;
        let far = |i: &usize| (self.times[*i] - t).abs();
        let i = (0..self.times.len()).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        Some(CurvePlace {
            name: name.to_owned(),
            from: i,
            to: i,
        })
    }

    /// The samples of a place: times, and values as recorded.
    pub fn samples(&self, place: &CurvePlace) -> Vec<(f64, Option<f64>)> {
        let curve = self.curves[0]
            .iter()
            .find(|c| c.name.as_ref() == place.name.as_str());
        curve
            .into_iter()
            .flat_map(|c| (place.from..=place.to).map(|i| (i, c.values.get(i).copied().flatten())))
            .filter_map(|(i, value)| Some((*self.times.get(i)?, value)))
            .collect()
    }

    /// How much time the mark on one sample covers to each side, at this zoom.
    pub fn mark_reach(&self) -> f64 {
        let width = f64::from(f32::from(self.areas[0].get().size.width).max(1.0));
        f64::from(MARK_SIZE) / width * (self.x.1 - self.x.0)
    }

    /// Where a sample of a shown curve is in the window, for tests.
    pub fn where_is(&self, name: &str, i: usize) -> Option<Point<Pixels>> {
        let curve = self.curves[0].iter().find(|c| c.name.as_ref() == name)?;
        let (t, v) = (*self.times.get(i)?, (*self.values_of(curve).get(i)?)?);
        let (area, y) = (self.areas[0].get(), self.y_span(Panel::Trajectories));
        let share = |v: f64, s: Span| ((v - s.0) / (s.1 - s.0)) as f32;
        Some(point(
            area.left() + area.size.width * share(t, self.x),
            area.bottom() - area.size.height * share(v, y),
        ))
    }

    /// What is drawn of the marked place: its samples on the axis, and its curve's colour.
    fn mark_drawn(&self, panel: Panel) -> Option<MarkDrawn> {
        let place = self.stretching.as_ref().or(self.marked.as_ref())?;
        if panel != Panel::Trajectories {
            return None;
        }
        let curve = self
            .visible(panel)
            .into_iter()
            .find(|c| c.name.as_ref() == place.name.as_str())?;
        let at = |i: usize| Some([*self.times.get(i)?, (*self.values_of(curve).get(i)?)?]);
        Some(MarkDrawn {
            from: at(place.from)?,
            to: at(place.to)?,
        })
    }

    /// The right click's menu.
    fn point_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (at, place) = self.menu.clone()?;
        let t = *self.times.get(place.from)?;
        let says = hrw::curve_point::describe(&place.name, t, t);
        Some(gpui::deferred(
            gpui::anchored()
                .position(at + point(px(2.0), px(2.0)))
                .snap_to_window()
                .child(
                    menu_box("plot-menu")
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            cx.notify();
                        }))
                        .child(
                            menu_item("point-at-curve", format!("Point at {says}"), None, true)
                                .tooltip(tip(
                                    "Make this the subject of your next question. To point at \
                                     a stretch of time, hold Shift and drag along the curve.",
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.point_at(place.clone(), cx)
                                })),
                        ),
                ),
        ))
    }

    fn panel(&self, panel: Panel, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let area = self.areas[panel as usize].clone();
        let (x, y) = (self.x, self.y_span(panel));
        let mut curves = self.visible(panel);
        curves.sort_by_key(|c| self.is_followed(c)); // last is on top
        let log = self.is_log(panel);
        let lines: Vec<Drawn> = curves
            .into_iter()
            .map(|c| Drawn {
                lines: self.lines_of(panel, c).to_vec(),
                colour: if self.is_followed(c) {
                    theme::followed()
                } else {
                    c.colour
                },
                width: px(if self.is_followed(c) { 3.0 } else { 1.6 }),
            })
            .collect();
        let marks = self.marks(panel);
        let marked = self.mark_drawn(panel);
        div()
            .id(panel.name())
            .debug_selector(move || panel.name().into())
            .size_full()
            .cursor_crosshair()
            .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                let delta = e.delta.pixel_delta(px(20.0));
                let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                match scroll_meaning(dx, dy, e.modifiers.shift, e.modifiers.control) {
                    Scroll::Zoom(dy) => {
                        this.zoom(panel, e.position, f64::from(-dy * 0.004).exp(), false);
                    }
                    Scroll::ZoomTime(dy) => {
                        this.zoom(panel, e.position, f64::from(-dy * 0.004).exp(), true);
                    }
                    Scroll::Move(by) => this.move_in_time(panel, by),
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    // Shift marks a stretch of the curve nearest the pointer; it never moves
                    // the plot, even where no curve is shown.
                    if e.modifiers.shift {
                        if panel == Panel::Trajectories {
                            this.stretching = this.stretch_from(e.position);
                        }
                    } else if e.click_count == 2 {
                        this.follow_the_run();
                    } else {
                        this.grabbed = Some((panel, e.position, this.x, this.y_span(panel)));
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let place = (panel == Panel::Trajectories)
                        .then(|| this.place_near(e.position))
                        .flatten();
                    this.menu = place.map(|place| (e.position, place));
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_stretch(cx)),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                this.pointer = Some((panel, e.position));
                if e.pressed_button != Some(MouseButton::Left) {
                    // Released where the plot did not hear it.
                    this.end_stretch(cx);
                } else if let Some(name) = this.stretching.as_ref().map(|s| s.name.clone())
                    && let Some(i) = this.sample_near(&name, e.position)
                    && let Some(stretch) = &mut this.stretching
                {
                    stretch.to = i;
                }
                if e.pressed_button != Some(MouseButton::Left) {
                    this.grabbed = None;
                }
                if let Some((of, from, x, y)) = this.grabbed
                    && e.position != from
                {
                    this.hold();
                    let size = this.areas[of as usize].get().size;
                    let share = |d: Pixels, whole: Pixels| {
                        f64::from(f32::from(d)) / f64::from(f32::from(whole).max(1.0))
                    };
                    let dx = share(e.position.x - from.x, size.width) * (x.1 - x.0);
                    let dy = share(e.position.y - from.y, size.height) * (y.1 - y.0);
                    this.x = (x.0 - dx, x.1 - dx);
                    this.y[of as usize] = Some((y.0 + dy, y.1 + dy));
                }
                cx.notify();
            }))
            .child(
                canvas(
                    move |bounds, window, _| {
                        let s = theme::scale(window);
                        let inner = Bounds::new(
                            bounds.origin + point(px(LEFT * s), px(4.0)),
                            size(
                                (bounds.size.width - px(LEFT * s + 8.0)).max(px(1.0)),
                                (bounds.size.height - px(BOTTOM * s + 4.0)).max(px(1.0)),
                            ),
                        );
                        area.set(inner);
                        inner
                    },
                    move |_, inner, window, cx| {
                        paint(panel, log, inner, x, y, &lines, &marks, marked, window, cx);
                    },
                )
                .size_full(),
            )
    }

    /// **The curves on the plot**, each with a dot that takes it off. Since 2026-12-23 the
    /// legend holds only these (the browser below adds the rest). The names are text that
    /// can be selected and copied (`selection::Area`; a double click takes a dotted name
    /// whole), so a name can be pasted into a question. Only the dot acts, so selecting a
    /// name does not take its curve off.
    fn legend(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let area = Area::new(LEGEND_AREA);
        let mut chips = Vec::new();
        // Only the curves shown, one chip each; `i` is the curve's place in the run.
        for (i, curve) in self.curves[0].iter().enumerate() {
            if !self.shown[i] {
                continue;
            }
            let selector = format!("legend:{}", curve.name);
            let name_selector = format!("legend-name:{}", curve.name);
            let followed = self.is_followed(curve);
            let dot = div()
                .id(("legend", i))
                .debug_selector(move || selector)
                .flex_none()
                .p_1()
                .cursor_pointer()
                .tooltip(tip("Take this curve off the plot"))
                .child(div().size(theme::size(9.0)).rounded_full().bg(curve.colour))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_curve(i, cx)));
            let chip = div()
                .flex()
                .items_center()
                .rounded_md()
                .border_1()
                .border_color(if followed {
                    theme::followed()
                } else {
                    rgb(theme::LINE)
                })
                .text_color(rgb(theme::TEXT))
                .child(dot)
                .child(
                    // The padding is the name's, so a drag that ends just past the
                    // last letter still takes it.
                    area.words(curve.name.clone(), cx)
                        .pr_2()
                        .debug_selector(move || name_selector),
                );
            chips.push(chip);
        }
        div().flex().flex_wrap().gap_1().text_sm().children(chips)
    }

    /// **The browser the curves are added from** (`hrw::variable_browser`): its heading, the
    /// filter and the *Hide constants* box, then its rows ([`Self::browser_rows`]). A
    /// variable's dot is its colour while it is on the plot; a click on the row puts it on
    /// or takes it off. A branch's row opens or closes it.
    fn browser(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filter = self.filter_text(cx);
        let rows: Vec<gpui::AnyElement> = self
            .browser_rows(&filter)
            .into_iter()
            .enumerate()
            .map(|(i, row)| self.browse_row(i, row, cx))
            .collect();
        let controls = div()
            .flex()
            .items_center()
            .gap_3()
            .children(
                self.filter
                    .clone()
                    .map(|field| div().w(theme::size(260.0)).child(field)),
            )
            .child(
                div()
                    .id("plot-hide-constant")
                    .debug_selector(|| "plot-hide-constant".into())
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(rgb(theme::WEAK))
                    .tooltip(tip(hrw::variable_browser::mark_meaning(
                        hrw::variable_browser::CONSTANT,
                    )))
                    .child(checkbox(self.hide_constant))
                    .child(self.words.hide_constant.clone())
                    .on_click(cx.listener(|this, _, _, cx| {
                        let hide = !this.hide_constant;
                        this.set_hide_constant(hide, cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::WEAK))
                    .child(self.words.heading.clone()),
            )
            .child(controls)
            .child(
                div()
                    .id("plot-browser")
                    .debug_selector(|| "plot-browser".into())
                    .max_h(theme::size(260.0))
                    .overflow_y_scroll()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .py_1()
                    .text_sm()
                    .children(rows),
            )
    }

    /// One row of the browser, drawn. `at` is its place in the list, which makes its
    /// element id unique: a variable can be listed twice, under *Start here* and in the
    /// tree, at the same depth (sweep, 2026-12-23).
    fn browse_row(&self, at: usize, row: BrowseRow, cx: &mut Context<Self>) -> gpui::AnyElement {
        let indent = |depth: usize| theme::size(8.0 + 16.0 * depth as f32);
        match row {
            BrowseRow::Heading(words) => div()
                .pl(indent(0))
                .pt_1()
                .text_color(rgb(theme::WEAK))
                .child(words)
                .into_any_element(),
            BrowseRow::More(words) => div()
                .pl(indent(0))
                .text_color(rgb(theme::WEAK))
                .child(words)
                .into_any_element(),
            BrowseRow::Branch {
                path,
                label,
                count,
                depth,
                open,
            } => {
                let selector = format!("branch:{path}");
                let id = SharedString::from(selector.clone());
                div()
                    .id(id)
                    .debug_selector(move || selector)
                    .pl(indent(depth))
                    .cursor_pointer()
                    .hover(|row| row.bg(rgb(theme::SELECTED)))
                    .child(format!(
                        "{} {label}  ({count})",
                        if open { "\u{25be}" } else { "\u{25b8}" }
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_branch(&path, cx)))
                    .into_any_element()
            }
            BrowseRow::Variable {
                series,
                label,
                depth,
            } => {
                let curve = &self.curves[0][series];
                let on = self.shown[series];
                let selector = format!("browse:{}", curve.name);
                let id = SharedString::from(format!("{selector}@{at}"));
                let marks: Vec<gpui::AnyElement> = self
                    .marks
                    .get(series)
                    .into_iter()
                    .flatten()
                    .map(|mark| {
                        let meaning = text(&self.meanings[mark.as_str()]);
                        div()
                            .id(SharedString::from(format!(
                                "mark:{}:{mark}@{at}",
                                curve.name
                            )))
                            .px_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .text_color(rgb(theme::WEAK))
                            .text_size(theme::size(11.0))
                            .tooltip(tip(meaning))
                            .child(mark.clone())
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id(id)
                    .debug_selector(move || selector)
                    .pl(indent(depth))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|row| row.bg(rgb(theme::SELECTED)))
                    .tooltip(tip(if on {
                        "On the plot: click to take it off"
                    } else {
                        "Click to put it on the plot"
                    }))
                    .child(div().size(theme::size(9.0)).rounded_full().bg(if on {
                        curve.colour
                    } else {
                        rgb(theme::LINE)
                    }))
                    .child(
                        div()
                            .text_color(rgb(if on { theme::TEXT } else { theme::MUTED }))
                            .child(label),
                    )
                    .children(marks)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_curve(series, cx)))
                    .into_any_element()
            }
        }
    }
}

/// The legend's names, selected as one area.
pub const LEGEND_AREA: &str = "plot-legend";

impl Render for Plots {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let readout = self.readout();
        let has_solver = self.no_diagnostics.is_none();
        let heading = |text: &str| {
            div()
                .flex_none()
                .text_sm()
                .text_color(rgb(theme::WEAK))
                .child(text.to_owned())
        };
        // The legend of a large model can be long, so it scrolls within a fixed share.
        let legend_height = window.viewport_size().height * 0.18;
        let page = div()
            .w_full()
            .min_h_full()
            .flex()
            .flex_col()
            .gap_1()
            .children(self.warning.clone().map(|w| {
                div()
                    .debug_selector(|| "plot-warning".into())
                    .flex_none()
                    .text_color(rgb(theme::ERROR))
                    .child(w)
            }))
            .children(self.termination.clone().map(|stop| {
                div()
                    .debug_selector(|| "plot-termination".into())
                    .flex_none()
                    .text_color(rgb(theme::TEXT))
                    .child(stop)
            }))
            .when(self.shown.iter().any(|on| *on), |page| {
                page.child(heading(&self.legend)).child(
                    div()
                        .id("legend")
                        .flex_none()
                        .max_h(legend_height)
                        .overflow_y_scroll()
                        .child(self.legend(cx)),
                )
            })
            .child(
                // The axis heading, and beside it a check box for a logarithmic axis: one
                // row, which takes the click, as the Log tab's tracing box does.
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(heading(&self.axis_names[0]))
                    .child(
                        div()
                            .id("plot-log")
                            .debug_selector(|| "plot-log".into())
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .text_sm()
                            .text_color(rgb(theme::WEAK))
                            .tooltip(tip(
                                "Draw the curves on a logarithmic axis, so values of very \
                                 different sizes can be seen together",
                            ))
                            .child(checkbox(self.log))
                            .child("Log scale")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let log = !this.log;
                                this.set_log(log, cx);
                            })),
                    )
                    // Only a run with events has markers to show or hide.
                    .when(!self.events.is_empty(), |row| {
                        row.child(
                            div()
                                .id("plot-events")
                                .debug_selector(|| "plot-events".into())
                                .flex()
                                .items_center()
                                .gap_1()
                                .cursor_pointer()
                                .text_sm()
                                .text_color(rgb(theme::WEAK))
                                .tooltip(tip(self.events_tip.clone()))
                                .child(checkbox(self.show_events))
                                .child(self.events_toggle.clone())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let show = !this.show_events;
                                    this.set_show_events(show, cx);
                                })),
                        )
                    }),
            )
            .child(self.showing_row(cx))
            .children(self.none_shown().map(|note| {
                div()
                    .debug_selector(|| "plot-none-shown".into())
                    .flex_none()
                    .text_color(rgb(theme::TEXT))
                    .child(note)
            }))
            .child(
                // Takes the room the rest leaves, and never less than is readable: then
                // the page scrolls. The panel fills it by position, because a percentage
                // height has no meaning inside a box that is still growing.
                div()
                    .relative()
                    .flex_1()
                    .flex_basis(px(MIN_TRAJECTORIES))
                    .flex_shrink_0()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(self.panel(Panel::Trajectories, cx)),
                    ),
            )
            .when(!self.clock_labels.is_empty(), |page| {
                page.child(heading(&self.axis_names[3])).child(
                    div()
                        .h(theme::size(110.0))
                        .flex_none()
                        .child(self.panel(Panel::Clock, cx)),
                )
            })
            .children(self.no_diagnostics.clone().map(|note| {
                div()
                    .flex_none()
                    .child(div().child(self.diagnostics_heading.clone()))
                    .child(div().text_color(rgb(theme::WEAK)).child(note))
            }))
            .when(has_solver, |page| {
                page.child(heading(&format!(
                    "{}: {}",
                    self.diagnostics_heading, self.axis_names[1]
                )))
                .child(
                    div()
                        .h(theme::size(110.0))
                        .flex_none()
                        .child(self.panel(Panel::StepSize, cx)),
                )
                .child(heading(&self.axis_names[2]))
                .child(
                    div()
                        .h(theme::size(90.0))
                        .flex_none()
                        .child(self.panel(Panel::Order, cx)),
                )
            })
            // Beneath the plots, so the plot follows its legend directly and the three
            // plots stay together (Doug, 2026-12-23: the list above the plot took its
            // room). The page scrolls to it.
            .child(div().flex_none().pt_2().child(self.browser(cx)));
        div()
            .id("plots-page")
            .debug_selector(|| "plots-page".into())
            .size_full()
            .overflow_y_scroll()
            .child(page)
            .children(self.point_menu(cx))
            .children(
                readout
                    .filter(|_| self.menu.is_none())
                    .map(|(_, at, label)| {
                        // Drawn last and over everything, beside the pointer, and kept inside
                        // the window (`anchored` moves it when it would not fit).
                        gpui::deferred(
                            gpui::anchored()
                                .position(at + point(px(14.0), px(14.0)))
                                .snap_to_window()
                                .child(
                                    div()
                                        .debug_selector(|| "plot-readout".into())
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(rgb(theme::HOVER))
                                        .bg(rgb(theme::RAISED))
                                        .font_family(theme::MONO)
                                        .text_sm()
                                        .children(label.lines().map(|l| div().child(l.to_owned()))),
                                ),
                        )
                    }),
            )
    }
}

/// What the pointer says on a solver plot at time `t` and height `y`: the label of the
/// latest step covering `t` (after a restart, the one the trajectory was finally computed
/// from), or else where the pointer is. The step-size plot's axis is the logarithm of the
/// step (`hrw::plot_labels::log_step`), so its `y` is turned back into a step size.
fn solver_label(steps: &[SolverStep], panel: Panel, t: f64, y: f64) -> String {
    use hrw::plot_labels::{off_step_label, step_at};
    match step_at(steps, t, |s| (s.start, s.end)) {
        Some(i) => steps[i].label.clone(),
        None if panel == Panel::StepSize => off_step_label(t, 10f64.powf(y)),
        None => off_step_label(t, y),
    }
}

/// What one scroll does to the plots.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scroll {
    /// Zoom time and height by this vertical scroll, in pixels.
    Zoom(f32),
    /// Zoom time alone, keeping the height (Doug, 2026-12-23).
    ZoomTime(f32),
    /// Move through time by this many pixels; positive shows later times.
    Move(f32),
}

/// A scroll's meaning, from its sideways and up/down parts in pixels (GPUI's signs: a
/// negative part shows what is right of or below the view, as in a scrolling page).
///
/// Up/down zooms. A mostly sideways scroll moves through time, as a touchpad swipe does
/// on a page. With Shift held, any scroll moves through time, so a plain mouse wheel can
/// too; some systems turn Shift and the wheel into a sideways scroll themselves, so either
/// part is taken. With Ctrl held, any scroll zooms time alone, the larger part deciding
/// which way.
fn scroll_meaning(dx: f32, dy: f32, shift: bool, ctrl: bool) -> Scroll {
    if ctrl {
        Scroll::ZoomTime(if dx.abs() > dy.abs() { dx } else { dy })
    } else if shift {
        Scroll::Move(-if dx.abs() > dy.abs() { dx } else { dy })
    } else if dx.abs() > dy.abs() {
        Scroll::Move(-dx)
    } else {
        Scroll::Zoom(dy)
    }
}

/// Round tick positions inside a span: steps of 1, 2 or 5 times a power of ten.
pub fn ticks(span: Span, about: usize) -> Vec<f64> {
    let raw = (span.1 - span.0) / about.max(1) as f64;
    if !raw.is_finite() || raw <= 0.0 {
        return Vec::new();
    }
    let power = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * power);
    let first = (span.0 / step).ceil() as i64;
    (first..)
        .map(|k| k as f64 * step)
        .take_while(|t| *t <= span.1)
        .take(100)
        .collect()
}

/// A tick's label, with as many decimals as the spacing between ticks needs.
fn tick_label(panel: Panel, value: f64, spacing: f64) -> String {
    if panel == Panel::StepSize {
        return log_step_tick(value);
    }
    let decimals = (-spacing.abs().log10().floor()).clamp(0.0, 12.0) as usize;
    if value.abs() >= 1e6 {
        return format!("{value:.2e}");
    }
    let text = format!("{value:.decimals$}");
    if text.trim_start_matches(['-', '0', '.']).is_empty() {
        "0".to_owned()
    } else {
        text
    }
}

/// The points worth drawing. Where many share one pixel column, only the column's first,
/// lowest, highest and last are kept: drawn, they cover the same pixels as all of them,
/// so a spike one sample wide still shows. Points outside the view are dropped, except
/// the nearest on each side, which the line needs to reach the edge.
pub fn thinned(points: &[[f64; 2]], x: Span, width: f32) -> Vec<[f64; 2]> {
    let from = points.partition_point(|p| p[0] < x.0).saturating_sub(1);
    let to = (points.partition_point(|p| p[0] <= x.1) + 1).min(points.len());
    let column = |t: f64| ((t - x.0) / (x.1 - x.0) * f64::from(width)).floor() as i64;
    let mut out = Vec::new();
    let mut i = from;
    while i < to {
        let here = column(points[i][0]);
        let mut end = i + 1;
        while end < to && column(points[end][0]) == here {
            end += 1;
        }
        if end - i <= 4 {
            out.extend_from_slice(&points[i..end]);
        } else {
            let by_value = |a: &usize, b: &usize| points[*a][1].total_cmp(&points[*b][1]);
            let low = (i..end).min_by(by_value).unwrap_or(i);
            let high = (i..end).max_by(by_value).unwrap_or(i);
            out.extend([i, low.min(high), low.max(high), end - 1].map(|k| points[k]));
        }
        i = end;
    }
    out
}

/// How far `p` is from the line between `a` and `b`, and how far along the line the nearest
/// place is, from 0 at `a` to 1 at `b`.
fn to_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let along = if length > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = [p[0] - a[0] - along * dx, p[1] - a[1] - along * dy];
    (off[0].hypot(off[1]), along)
}

/// Draw one panel. `log` says its height axis holds base-10 logarithms, so its ticks are
/// labelled as powers of ten.
#[allow(clippy::too_many_arguments)]
fn paint(
    panel: Panel,
    log: bool,
    area: Bounds<Pixels>,
    x: Span,
    y: Span,
    curves: &[Drawn],
    marks: &[Mark],
    marked: Option<MarkDrawn>,
    window: &mut Window,
    cx: &mut App,
) {
    let s = theme::scale(window);
    let (w, h) = (f32::from(area.size.width), f32::from(area.size.height));
    let at_x = |t: f64| area.left() + px(((t - x.0) / (x.1 - x.0)) as f32 * w);
    let at_y = |v: f64| area.bottom() - px(((v - y.0) / (y.1 - y.0)) as f32 * h);
    window.paint_quad(fill(area, rgb(theme::CANVAS)));

    let x_ticks = ticks(x, (w / (110.0 * s)) as usize);
    let y_ticks = ticks(y, ((h / (26.0 * s)) as usize).max(4));
    let spacing = |ticks: &[f64]| match ticks {
        [a, b, ..] => b - a,
        _ => 1.0,
    };
    let mut label = |text: String, at: Point<Pixels>, align: TextAlign, width: f32| {
        let run = TextRun {
            len: text.len(),
            font: font(theme::SANS),
            color: rgb(theme::WEAK).into(),
            ..Default::default()
        };
        let line = window
            .text_system()
            .shape_line(text.into(), px(12.0 * s), &[run], None);
        // A label that cannot be drawn leaves the plot itself intact.
        let _ = line.paint(at, px(16.0 * s), align, Some(px(width)), window, cx);
    };
    for t in &x_ticks {
        let text = tick_label(Panel::Trajectories, *t, spacing(&x_ticks));
        let at = point(at_x(*t) - px(40.0 * s), area.bottom() + px(3.0));
        label(text, at, TextAlign::Center, 80.0 * s);
    }
    for v in &y_ticks {
        let text = if log {
            log_step_tick(*v)
        } else {
            tick_label(panel, *v, spacing(&y_ticks))
        };
        let at = point(area.left() - px(LEFT * s), at_y(*v) - px(8.0 * s));
        label(text, at, TextAlign::Right, LEFT * s - 6.0);
    }
    let grid = rgb(theme::GRID);
    for t in &x_ticks {
        let line = Bounds::new(point(at_x(*t), area.top()), size(px(1.0), area.size.height));
        window.paint_quad(fill(line, grid));
    }
    for v in &y_ticks {
        let line = Bounds::new(point(area.left(), at_y(*v)), size(area.size.width, px(1.0)));
        window.paint_quad(fill(line, grid));
    }
    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
        // The stretch pointed at, a band behind everything.
        if let Some(mark) = &marked {
            let (left, right) = (at_x(mark.from[0]), at_x(mark.to[0]));
            let band = Bounds::new(
                point(left.min(right), area.top()),
                size((right - left).abs(), area.size.height),
            );
            window.paint_quad(fill(band, rgb(theme::ASKED)));
        }
        // The markers first, so every curve is drawn over them.
        paint_marks(marks, area, at_x, s, window, cx);
        for Drawn {
            lines,
            colour,
            width,
        } in curves
        {
            for dashed in [false, true] {
                let mut path = PathBuilder::stroke(*width);
                if dashed {
                    path = path.dash_array(&[px(3.0), px(3.0)]);
                }
                let mut any = false;
                for line in lines.iter().filter(|l| l.dashed == dashed) {
                    for (i, p) in thinned(&line.points, x, w).iter().enumerate() {
                        let p = point(at_x(p[0]), at_y(p[1]));
                        if i == 0 {
                            path.move_to(p);
                        } else {
                            path.line_to(p);
                            any = true;
                        }
                    }
                }
                if any && let Ok(path) = path.build() {
                    window.paint_path(path, *colour);
                }
            }
            // A sample alone between two gaps is no line at all, so it is drawn as a dot.
            let radius = *width * LONE_DOT;
            for p in lone_points(lines) {
                let middle = point(at_x(p[0]), at_y(p[1]));
                let corner = middle - point(radius, radius);
                let dot = Bounds::new(corner, size(radius * 2.0, radius * 2.0));
                window.paint_quad(fill(dot, *colour).corner_radii(radius));
            }
        }
        // Over the curves: an outlined square on each end's sample.
        for end in marked.iter().flat_map(|m| [m.from, m.to]) {
            let half = px(MARK_SIZE * s / 2.0);
            let at = point(at_x(end[0]) - half, at_y(end[1]) - half);
            let mut ring = PathBuilder::stroke(px(2.0));
            ring.move_to(at);
            ring.line_to(at + point(half * 2.0, px(0.0)));
            ring.line_to(at + point(half * 2.0, half * 2.0));
            ring.line_to(at + point(px(0.0), half * 2.0));
            ring.close();
            if let Ok(ring) = ring.build() {
                window.paint_path(ring, rgb(theme::TEXT));
            }
        }
    });
}

/// **Draw the markers**: each a vertical line the plot's height, dashed for Rumoca's events
/// and solid for the system's moments. A labelled one has its words beside its top, in
/// its colour; a label that would run into the one before it in its row drops to the next
/// row, so labels never overlap. `at_x` turns a time into a window x.
fn paint_marks(
    marks: &[Mark],
    area: Bounds<Pixels>,
    at_x: impl Fn(f64) -> Pixels,
    s: f32,
    window: &mut Window,
    cx: &mut App,
) {
    // Where each row's last label ends.
    let mut row_ends: Vec<Pixels> = Vec::new();
    for mark in marks {
        let x = at_x(mark.t);
        let mut path = PathBuilder::stroke(px(if mark.dashed { 1.0 } else { 1.5 }));
        if mark.dashed {
            path = path.dash_array(&[px(4.0), px(3.0)]);
        }
        path.move_to(point(x, area.top()));
        path.line_to(point(x, area.bottom()));
        if let Ok(path) = path.build() {
            window.paint_path(path, mark.colour);
        }
        let Some(words) = &mark.label else { continue };
        let run = TextRun {
            len: words.len(),
            font: font(theme::SANS),
            color: mark.colour.into(),
            ..Default::default()
        };
        let line =
            window
                .text_system()
                .shape_line(words.clone().into(), px(11.0 * s), &[run], None);
        // Right of its line, or left of it where the plot ends too soon.
        let start = if x + px(3.0) + line.width > area.right() {
            x - px(3.0) - line.width
        } else {
            x + px(3.0)
        };
        let row = match row_ends.iter().position(|end| *end < start) {
            Some(row) => row,
            None => {
                row_ends.push(px(0.0));
                row_ends.len() - 1
            }
        };
        row_ends[row] = start + line.width + px(6.0);
        let at = point(start, area.top() + px(2.0 + row as f32 * 14.0 * s));
        // On the plot's own background, so the lines behind it do not cross the words. A
        // filled path, not a quad: GPUI draws a layer's paths over its quads, so a quad
        // would sit under the dashed lines however late it was painted.
        let (left, top) = (at.x - px(2.0), at.y);
        let (right, bottom) = (start + line.width + px(2.0), at.y + px(14.0 * s));
        let mut backing = PathBuilder::fill();
        backing.move_to(point(left, top));
        backing.line_to(point(right, top));
        backing.line_to(point(right, bottom));
        backing.line_to(point(left, bottom));
        backing.close();
        if let Ok(backing) = backing.build() {
            window.paint_path(backing, rgb(theme::CANVAS));
        }
        // A label that cannot be drawn leaves the line itself.
        let _ = line.paint(at, px(14.0 * s), TextAlign::Left, None, window, cx);
    }
}

/// The ends of the place pointed at, on the plot's axes.
#[derive(Clone, Copy)]
struct MarkDrawn {
    from: [f64; 2],
    to: [f64; 2],
}

/// The size of the square around a sample pointed at.
const MARK_SIZE: f32 = 11.0;

/// A lone sample's dot, as a multiple of its curve's line width (a radius).
const LONE_DOT: f32 = 1.5;

/// The samples that stand alone, each a line of one point: a path needs two points to
/// draw anything, so these would not be seen.
fn lone_points(lines: &[Line]) -> Vec<[f64; 2]> {
    lines
        .iter()
        .filter(|line| line.points.len() == 1)
        .map(|line| line.points[0])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ticks_are_round_and_inside() {
        assert_eq!(ticks((0.0, 2.0), 8), vec![0.0, 0.5, 1.0, 1.5, 2.0]);
        assert!(ticks((1.0, 1.0), 8).is_empty(), "no span, no ticks");
        let close = ticks((0.1234, 0.1236), 5);
        let labels: Vec<String> = close
            .iter()
            .map(|t| tick_label(Panel::Trajectories, *t, close[1] - close[0]))
            .collect();
        let mut distinct = labels.clone();
        distinct.dedup();
        assert_eq!(labels, distinct, "zoomed in, no two ticks read the same");
    }

    /// Thinning keeps a one-sample spike, and leaves sparse data alone.
    #[test]
    fn thinning_hides_nothing_a_reader_could_see() {
        let mut points: Vec<[f64; 2]> = (0..10_000).map(|i| [f64::from(i), 0.0]).collect();
        points[4_321][1] = 9.0;
        let drawn = thinned(&points, (0.0, 9_999.0), 100.0);
        assert!(drawn.contains(&[4_321.0, 9.0]), "the spike survives");
        assert!(drawn.len() <= 4 * 102, "and little else: {}", drawn.len());
        assert_eq!(thinned(&points[..50], (0.0, 49.0), 800.0).len(), 50);
    }

    /// Up/down zooms; sideways, or anything with Shift, moves through time; anything with
    /// Ctrl zooms time alone.
    #[test]
    fn a_sideways_scroll_moves_through_time() {
        assert_eq!(
            scroll_meaning(0.0, -30.0, false, false),
            Scroll::Zoom(-30.0)
        );
        assert_eq!(scroll_meaning(-30.0, 2.0, false, false), Scroll::Move(30.0));
        assert_eq!(scroll_meaning(0.0, -30.0, true, false), Scroll::Move(30.0));
        assert_eq!(scroll_meaning(-30.0, 0.0, true, false), Scroll::Move(30.0));
        assert_eq!(
            scroll_meaning(0.0, -30.0, false, true),
            Scroll::ZoomTime(-30.0)
        );
        assert_eq!(
            scroll_meaning(-30.0, 2.0, true, true),
            Scroll::ZoomTime(-30.0)
        );
    }

    /// **Ctrl with the wheel zooms time and leaves the height alone** (Doug, 2026-12-23);
    /// the wheel alone zooms both. Must-fire: the plain zoom does change the height.
    #[test]
    fn a_time_only_zoom_keeps_the_height() {
        let simulation = json!({
            "simulated": true,
            "times": [0.0, 10.0],
            "series": [{ "name": "n", "color": "#ffffff", "values": [0.0, 10.0],
                         "segments": [[0, 2]] }],
            "x_span": [0.0, 10.0],
        });
        let mut plots = Plots::new(&simulation).expect("a run");
        plots.areas[0].set(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(500.0), px(200.0)),
        ));
        let middle = point(px(250.0), px(100.0));
        let height = plots.y_span(Panel::Trajectories);
        plots.zoom(Panel::Trajectories, middle, 0.5, true);
        assert!(
            (plots.x.1 - plots.x.0 - 5.0).abs() < 1e-9,
            "time halved: {:?}",
            plots.x
        );
        assert_eq!(plots.y_span(Panel::Trajectories), height, "height kept");
        plots.zoom(Panel::Trajectories, middle, 0.5, false);
        assert_ne!(
            plots.y_span(Panel::Trajectories),
            height,
            "the plain zoom changes it"
        );
    }

    /// Moving through time keeps the span's width, shifts every plot alike, and can reach
    /// the end of a long run that is zoomed in on its start.
    #[test]
    fn moving_through_time_reaches_the_end_of_the_run() {
        let simulation = json!({
            "simulated": true,
            "times": [0.0, 300.0],
            "series": [{ "name": "n", "color": "#ffffff", "values": [1.0, 2.0],
                         "segments": [[0, 2]] }],
            "x_span": [0.0, 300.0],
        });
        let mut plots = Plots::new(&simulation).expect("a run");
        plots.areas[0].set(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(600.0), px(200.0)),
        ));
        plots.x = (0.0, 30.0);
        let near = |got: Span, want: Span| {
            assert!(
                (got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9,
                "{got:?} is not {want:?}"
            );
        };
        for _ in 0..45 {
            plots.move_in_time(Panel::Trajectories, 60.0); // 3 s a time
        }
        near(plots.x, (135.0, 165.0));
        for _ in 0..45 {
            plots.move_in_time(Panel::Trajectories, 60.0);
        }
        near(plots.x, (270.0, 300.0)); // the last 30 s are on screen
        plots.move_in_time(Panel::Trajectories, -600.0);
        near(plots.x, (240.0, 270.0)); // and back
    }

    /// A jump and a value that is not a number both break the line.
    #[test]
    fn a_line_is_never_drawn_across_a_gap() {
        let times = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let values = [Some(0.0), Some(1.0), None, Some(3.0), Some(4.0), Some(5.0)];
        let lines = trajectory_lines(&times, &values, &json!([[0, 4], [4, 6]]));
        let points: Vec<Vec<[f64; 2]>> = lines.into_iter().map(|l| l.points).collect();
        assert_eq!(
            points,
            vec![
                vec![[0.0, 0.0], [1.0, 1.0]],
                vec![[3.0, 3.0]],
                vec![[4.0, 4.0], [5.0, 5.0]],
            ]
        );
    }

    /// A step thrown away at an event is drawn apart from the steps that were kept.
    #[test]
    fn a_discarded_step_is_dashed() {
        let runs = json!([
            { "kept": [[0.0, 1.0], [0.5, 1.0]], "discarded": [[0.5, 1.0], [0.6, 1.0]] },
            { "kept": [[0.5, 2.0], [1.0, 2.0]], "discarded": null },
        ]);
        let dashed: Vec<bool> = solver_lines(&runs).iter().map(|l| l.dashed).collect();
        assert_eq!(dashed, vec![false, true, false]);
    }

    /// A sample with a gap on each side is drawn as a dot, not left out.
    #[test]
    fn a_lone_sample_is_still_drawn() {
        let times = [0.0, 1.0, 2.0, 3.0];
        let values = [Some(0.0), None, Some(2.0), None];
        let lines = trajectory_lines(&times, &values, &json!([[0, 4]]));
        assert_eq!(lone_points(&lines), vec![[0.0, 0.0], [2.0, 2.0]]);
        let joined = trajectory_lines(&times, &[Some(0.0); 4], &json!([[0, 4]]));
        assert!(lone_points(&joined).is_empty(), "a line is drawn as a line");
    }

    /// A solver plot names the latest step under the pointer, and off every step says
    /// where the pointer is, as a step size on the log axis.
    #[test]
    fn a_solver_plot_names_its_step() {
        let step = |start: f64, end: f64, label: &str| SolverStep {
            start,
            end,
            label: label.to_owned(),
        };
        // The second step restarted inside the first: it is the one kept.
        let steps = [step(0.0, 1.0, "first"), step(0.5, 1.5, "restarted")];
        assert_eq!(solver_label(&steps, Panel::Order, 0.25, 2.0), "first");
        assert_eq!(solver_label(&steps, Panel::Order, 0.75, 2.0), "restarted");
        let off = solver_label(&steps, Panel::StepSize, 2.0, -3.0);
        assert_eq!(off, hrw::plot_labels::off_step_label(2.0, 1e-3));
        let off = solver_label(&steps, Panel::Order, 2.0, 3.0);
        assert_eq!(off, hrw::plot_labels::off_step_label(2.0, 3.0));
    }

    #[test]
    fn a_failed_run_has_no_plots() {
        assert!(Plots::new(&json!({ "simulated": false, "error": "no" })).is_none());
    }
}
