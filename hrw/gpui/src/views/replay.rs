//! The ▶ views: an algorithm's recorded steps, played, or stepped one at a time. The steps
//! are the ones Rumoca took during the compile on screen, and every sentence was written
//! when the page data was made (`hrw::report_replay` lists the views). This file owns the
//! cursor and draws one step.
//!
//! **How it plays.** `cx.spawn` starts a task on the window's own thread, which waits on a
//! timer between steps and moves the cursor through [`Entity`]'s handle. Dropping the
//! [`gpui::Task`] stops it, so pausing is `self.playing = None`.

use std::time::Duration;

use gpui::{
    ContentMask, PathBuilder, Pixels, Point, Rgba, Size, Task, TextAlign, TextRun, Window, canvas,
    div, fill, font, point, px, rgb, size,
};

use super::camera::{Camera, pan_and_zoom};
use super::matrix::{LEAST_PICTURE, Mark, Picture, Shows, element, pointed_out};
use super::*;
use crate::widgets::{SliderState, button, slider, tip};

/// The time between steps can be set from 50 ms to 2 s.
const INTERVAL: (f64, f64) = (50.0, 2000.0);
/// The most room a step's headline takes above a picture, five lines, and its progress, three.
/// Up to that, the room is what the replay's longest one needs ([`Replay::steady`]).
const HEADLINE_MOST: f32 = 131.0;
const PROGRESS_MOST: f32 = 69.0;
/// Tearing's solve sequence: the width of its step column and of each name column.
const STEP_COLUMN: f32 = 90.0;
const NAME_COLUMN: f32 = 160.0;

// The graph of BLT ▶, in its own units: one grid cell per equation.
/// A circle's radius, and how near its middle the pointer must be to name it.
const NODE_RADIUS: f32 = 0.3;
const NODE_REACH: f32 = 0.35;
/// The least radius of a circle on screen, in pixels, however far out the view is.
const LEAST_NODE: f32 = 2.0;
/// A circle is numbered once its radius is this many pixels.
const NUMBERED_FROM: f32 = 9.0;
/// The ring around a followed or aimed circle: how far out, and how wide, in pixels.
const RING_GAP: f32 = 4.0;
const RING_WIDTH: f32 = 2.5;
/// A link to an equation shows its circle at least this many pixels per unit.
const AIM_SCALE: f32 = 60.0;
/// A fill brighter than this (0 to 1, alpha counted) takes dark numbers, not light ones.
const LIGHT_FILL: f32 = 0.45;

/// Which algorithm, and what its steps are drawn with.
enum Scene {
    Matching {
        picture: Box<Picture>,
        /// How a matched pair is marked, whatever its cell.
        pair: Vec<Mark>,
    },
    Graph(Box<Graph>),
    Tearing,
    Connections,
    PreLowering,
    Reduction,
}

impl Scene {
    fn new(slug: &str, data: &Value) -> Option<Self> {
        Some(match slug {
            "MatchingAnim" => Self::Matching {
                picture: Box::new(Picture::replay(data)),
                pair: items(&data["pair_marks"])
                    .iter()
                    .filter_map(Mark::new)
                    .collect(),
            },
            "TarjanAnim" => Self::Graph(Box::new(Graph::new(data))),
            "TearingAnim" => Self::Tearing,
            "Connections" => Self::Connections,
            "PreLowering" => Self::PreLowering,
            "Animate" => Self::Reduction,
            _ => return None,
        })
    }

    /// The algorithm's name, as a question to Claude gives it.
    fn name(&self) -> &'static str {
        match self {
            Self::Matching { .. } => "matching",
            Self::Graph(_) => "tarjan",
            Self::Tearing => "tearing",
            Self::Connections => "connection_expansion",
            Self::PreLowering => "pre_lowering",
            Self::Reduction => "reduction",
        }
    }
}

pub struct Replay {
    data: Value,
    scene: Scene,
    cursor: usize,
    /// The steps whose headline and whose progress are the longest.
    longest: (usize, usize),
    /// Milliseconds between steps.
    interval: f64,
    speed: SliderState,
    playing: Option<Task<()>>,
    followed: Vec<String>,
}

impl Replay {
    /// `slug` names the view; `data` is its replay in the page data.
    pub fn new(slug: &str, data: &Value) -> Option<Self> {
        data.as_object()?;
        let seconds = data["interval"].as_f64().unwrap_or(0.5);
        let mut this = Self {
            scene: Scene::new(slug, data)?,
            cursor: 0,
            longest: longest(items(&data["frames"])),
            interval: (seconds * 1000.0).clamp(INTERVAL.0, INTERVAL.1),
            speed: SliderState::default(),
            playing: None,
            followed: Vec::new(),
            data: data.clone(),
        };
        this.settle();
        Some(this)
    }

    pub fn len(&self) -> usize {
        items(&self.data["frames"]).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The step on screen, from 0.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    fn frame(&self) -> &Value {
        &self.data["frames"][self.cursor]
    }

    /// Bring the canvas to the step under the cursor.
    fn settle(&mut self) {
        let frame = &self.data["frames"][self.cursor];
        match &mut self.scene {
            Scene::Matching { picture, pair } => picture.set_marks(frame_marks(pair, frame)),
            Scene::Graph(graph) => graph.set_frame(frame),
            _ => {}
        }
    }

    /// Go to a step, if there is one of that number.
    pub fn seek(&mut self, to: usize, cx: &mut Context<Self>) -> bool {
        if to >= self.len() {
            return false;
        }
        self.cursor = to;
        self.settle();
        cx.notify();
        true
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        // At the end, ▶ starts again from the beginning.
        if self.cursor + 1 >= self.len() {
            self.seek(0, cx);
        }
        self.playing = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.read_with(cx, |this, _| this.interval) else {
                    return; // the view is gone
                };
                let wait = Duration::from_millis(wait as u64);
                cx.background_executor().timer(wait).await;
                let more = this.update(cx, |this, cx| {
                    let more = this.seek(this.cursor + 1, cx);
                    if !more {
                        this.playing = None;
                        cx.notify();
                    }
                    more
                });
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn pause(&mut self, cx: &mut Context<Self>) {
        self.playing = None;
        cx.notify();
    }

    // ---- Drawing ----

    fn controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (playing, last) = (self.is_playing(), self.cursor + 1 >= self.len());
        let can_back = !playing && self.cursor > 0;
        let can_step = !playing && !last;
        let play = if playing {
            button("play", "\u{23f8} Pause", true)
                .on_click(cx.listener(|this, _, _, cx| this.pause(cx)))
        } else {
            button("play", "\u{25b6} Play", true)
                .on_click(cx.listener(|this, _, _, cx| this.play(cx)))
        };
        let reset =
            button("reset", "\u{23ee} Reset", true).on_click(cx.listener(|this, _, _, cx| {
                this.pause(cx);
                this.seek(0, cx);
            }));
        let back = button("back", "\u{25c0} Back", can_back)
            .when(can_back, |b| {
                b.on_click(cx.listener(|this, _, _, cx| {
                    this.seek(this.cursor.saturating_sub(1), cx);
                }))
            })
            .when(!playing && !can_back, |b| {
                b.tooltip(tip("Already at the first frame"))
            });
        let step = button("step", "Step \u{25b6}", can_step)
            .when(can_step, |b| {
                b.on_click(cx.listener(|this, _, _, cx| {
                    this.seek(this.cursor + 1, cx);
                }))
            })
            .when(!playing && last, |b| {
                b.tooltip(tip("Already at the last frame"))
            });
        let speed = slider(
            "speed",
            self.interval,
            INTERVAL,
            10.0,
            |this: &mut Self| &mut this.speed,
            |this: &mut Self, ms| this.interval = ms,
            &self.speed,
            cx,
        );
        let together = || div().flex().flex_none().items_center().gap_2();
        div()
            .debug_selector(|| "replay-controls".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(play)
            .child(reset)
            .child(back)
            .child(step)
            .child(div().px_2().child(self.label()))
            .child(
                together()
                    .child("Speed")
                    .child(speed)
                    .child(format!("{:.0} ms", self.interval)),
            )
    }

    fn label(&self) -> String {
        hrw::frame_label(self.cursor, self.len())
    }

    /// The step's headline: its sign, and what happened, in the step's colour if it has one.
    fn headline(&self) -> gpui::Div {
        Self::headline_of(self.frame()).debug_selector(|| "headline".into())
    }

    fn headline_of(frame: &Value) -> gpui::Div {
        let colour = frame["color"].as_str().map(theme::css);
        div()
            .flex()
            .gap_2()
            .text_size(theme::size(16.0))
            .when_some(colour, |d, colour| d.text_color(colour))
            .children(
                frame["icon"]
                    .as_str()
                    .filter(|icon| !icon.is_empty())
                    .map(|icon| div().flex_none().child(icon.to_owned())),
            )
            .child(div().min_w_0().child(text(&frame["heading"])))
    }

    fn in_colour(&self, t: &Value, colour: &str) -> gpui::Div {
        let colour = self.data[colour].as_str().map(theme::css);
        div()
            .when_some(colour, |d, colour| d.text_color(colour))
            .child(text(t))
    }

    /// How far matching or the graph has got at `frame`.
    fn progress_of(&self, frame: &Value) -> gpui::Div {
        let matching = matches!(self.scene, Scene::Matching { .. });
        let progress = if matching {
            let colour = if frame["complete"] == true {
                "complete_color"
            } else {
                "progress_color"
            };
            self.in_colour(&frame["matched"], colour)
        } else {
            self.in_colour(&frame["closed"], "closed_color")
        };
        let notes = if matching {
            frame["unmatched"]
                .as_str()
                .map(str::to_owned)
                .into_iter()
                .collect()
        } else {
            strings(&frame["notes"])
        };
        div()
            .flex()
            .flex_wrap()
            .gap_x_2()
            .child(progress)
            .children(notes.into_iter().map(|note| dim(note).min_w_0()))
    }

    /// Matching's and the graph's words: the step, the goal, and how far it has got.
    fn picture_words(&self) -> gpui::Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.steady(
                "headline-room",
                HEADLINE_MOST,
                Self::headline_of(&self.data["frames"][self.longest.0]),
                self.headline(),
            ))
            .child(dim(format!("Goal: {}", text(&self.data["goal"]))))
            .child(
                self.steady(
                    "progress-room",
                    PROGRESS_MOST,
                    self.progress_of(&self.data["frames"][self.longest.1]),
                    self.progress_of(self.frame())
                        .debug_selector(|| "progress".into()),
                ),
            )
    }

    /// The words of this step, `now`, in the room the replay's `longest` needs, so that the
    /// picture below does not jump from step to step. The two lie side by side, each as wide
    /// as the pane: the longest is laid out but not drawn, and a margin of minus one width
    /// brings `now` back over it. Past `most`, the room stops growing and `now` scrolls.
    fn steady(
        &self,
        name: &'static str,
        most: f32,
        longest: gpui::Div,
        now: gpui::Div,
    ) -> gpui::Div {
        let most = theme::size(most);
        div()
            .debug_selector(move || name.into())
            .w_full()
            .flex()
            .items_start()
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .max_h(most)
                    .overflow_hidden()
                    .invisible()
                    .child(longest),
            )
            .child(
                div()
                    // Named by the step too, so that each step starts at its first line.
                    .id((name, self.cursor))
                    .w_full()
                    .flex_none()
                    .ml(gpui::relative(-1.0))
                    .max_h(most)
                    .overflow_y_scroll()
                    .child(now),
            )
    }

    fn tearing(&self) -> gpui::Div {
        let frame = self.frame();
        let rows = items(&frame["sequence"]);
        lines()
            .child(self.headline())
            .child(self.in_colour(&self.data["goal"], "goal_color"))
            .child(text(&frame["torn"]))
            .child(text(&frame["causal"]))
            .when(!rows.is_empty(), |d| {
                d.child(
                    div()
                        .pt_2()
                        .text_size(theme::size(16.0))
                        .child(text(&self.data["sequence_heading"])),
                )
                .children(rows.iter().map(|row| {
                    div()
                        .flex()
                        .gap_4()
                        .children(strings(row).into_iter().enumerate().map(|(i, cell)| {
                            div()
                                .when(i > 0, |d| d.font_family(theme::MONO))
                                .min_w(theme::size(if i == 0 { STEP_COLUMN } else { NAME_COLUMN }))
                                .child(cell)
                        }))
                }))
            })
            .children(frame["run_plan"].as_str().map(|plan| {
                div()
                    .pt_2()
                    .text_color(theme::outcome(hrw::worker::Outcome::Flagged, true))
                    .child(plan.to_owned())
            }))
    }

    fn connections(&self) -> gpui::Div {
        let frame = self.frame();
        let lanes = items(&frame["lanes"]);
        let made = |equations: &Value| -> Vec<gpui::Div> {
            items(equations)
                .iter()
                .map(|e| self.in_colour(e, "equation_color").font_family(theme::MONO))
                .collect()
        };
        lines()
            .child(self.headline())
            .children(strings(&frame["variables"]).into_iter().map(mono))
            .children(made(&frame["equations"]))
            .child(self.in_colour(&self.data["goal"], "explore_color"))
            .child(text(&frame["progress"]))
            .when(!lanes.is_empty(), |d| {
                d.child(div().h(px(1.0)).my_2().bg(rgb(theme::LINE)))
                    .child(self.in_colour(&self.data["lanes_intro"], "explore_color"))
                    .child(div().flex().gap_4().children(lanes.iter().map(|lane| {
                        div()
                            .flex_1()
                            .flex_basis(px(0.0))
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(theme::size(16.0))
                                    .text_color(theme::css(&text(&lane["color"])))
                                    .child(text(&lane["heading"])),
                            )
                            .children(items(&lane["sets"]).iter().map(|set| {
                                let equations = made(&set["equations"]);
                                div()
                                    .pt_1()
                                    .child(text(&set["heading"]))
                                    .children(strings(&set["variables"]).into_iter().map(mono))
                                    .when(equations.is_empty(), |d| {
                                        d.child(dim(text(&self.data["not_yet"])))
                                    })
                                    .children(equations)
                            }))
                    })))
            })
    }

    fn pre_lowering(&self) -> gpui::Div {
        let frame = self.frame();
        // `[line, is this the current one]`
        let marked = |pairs: &Value, colour: Rgba| -> Vec<gpui::Div> {
            items(pairs)
                .iter()
                .map(|pair| {
                    let current = pair[1] == true;
                    let shown = if current { colour } else { rgb(theme::WEAK) };
                    mono(text(&pair[0])).text_color(shown)
                })
                .collect()
        };
        let here = theme::css(&text(&frame["color"]));
        let current = theme::css(&text(&self.data["current_color"]));
        lines()
            .when(!frame["heading"].is_null(), |d| {
                d.child(self.headline())
                    .children(strings(&frame["details"]).into_iter().map(dim))
                    .children(marked(&frame["terms"], here))
            })
            .child(
                div()
                    .pt_2()
                    .text_size(theme::size(16.0))
                    .child(text(&frame["sites_heading"])),
            )
            .children(marked(&frame["sites"], current))
    }

    fn reduction(&self) -> gpui::Div {
        let frame = self.frame();
        let weak = frame["details_weak"] == true;
        // A record the writer marks `strong` is bold, as in the report.
        let strong = frame["strong"] == true;
        lines()
            .child(
                self.headline()
                    .when(strong, |d| d.font_weight(FontWeight::BOLD)),
            )
            .children(
                strings(&frame["details"])
                    .into_iter()
                    .map(|t| if weak { dim(t) } else { div().child(t) }),
            )
            .child(dim(text(&frame["running"])))
    }
}

/// What Matching ▶ marks at one frame, in the order they are painted: each pair matched so
/// far (`match_eq`, row to column) with the pair's marks, then the step's own marks over
/// them. The report's `matrixFrame` (`hrw::report_replay`) does the same.
fn frame_marks(pair: &[Mark], frame: &Value) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (row, column) in items(&frame["match_eq"]).iter().enumerate() {
        // An equation not matched yet has `null` here.
        if let Some(column) = column.as_u64() {
            marks.extend(pair.iter().map(|m| m.moved(row, column as usize)));
        }
    }
    marks.extend(items(&frame["marks"]).iter().filter_map(Mark::new));
    marks
}

fn lines() -> gpui::Div {
    div().flex().flex_col().gap_1()
}

/// Which steps say the most, in their headline and in their progress, by letters.
fn longest(frames: &[Value]) -> (usize, usize) {
    let most = |size: fn(&Value) -> usize| {
        let steps = frames.iter().enumerate();
        steps.max_by_key(|(_, f)| size(f)).map_or(0, |(i, _)| i)
    };
    (
        most(|f| text(&f["heading"]).len()),
        most(|f| {
            let notes = strings(&f["notes"]);
            text(&f["unmatched"]).len() + notes.iter().map(String::len).sum::<usize>()
        }),
    )
}

fn dim(text: String) -> gpui::Div {
    div().text_color(rgb(theme::WEAK)).child(text)
}

fn mono(text: String) -> gpui::Div {
    div().font_family(theme::MONO).child(text)
}

impl EventEmitter<ViewEvent> for Replay {}

impl Shows for Replay {
    fn picture(&mut self, _: usize) -> Option<&mut Picture> {
        match &mut self.scene {
            Scene::Matching { picture, .. } => Some(picture),
            _ => None,
        }
    }
}

impl StageView for Replay {
    fn follow(&mut self, names: &[String], cx: &mut Context<Self>) {
        self.followed = names.to_vec();
        match &mut self.scene {
            Scene::Matching { picture, .. } => picture.follow(names),
            Scene::Graph(graph) => graph.follow(names),
            _ => {}
        }
        cx.notify();
    }

    fn position(&self) -> Option<(usize, usize, bool)> {
        Some((self.cursor, self.len(), self.is_playing()))
    }

    fn shown(&self) -> Option<Shown> {
        Some(Shown {
            which: self.scene.name(),
            step: self.cursor,
            steps: self.len(),
            says: (!self.is_empty()).then(|| hrw::report_replay::frame_context(self.frame())),
        })
    }

    fn aim(&mut self, equation: usize, cx: &mut Context<Self>) -> bool {
        cx.notify();
        match &mut self.scene {
            Scene::Matching { picture, .. } => picture.aim_at_row(equation),
            Scene::Graph(graph) => graph.aim(equation),
            _ => false,
        }
    }

    fn seek_step(&mut self, step: usize, cx: &mut Context<Self>) -> bool {
        self.pause(cx);
        self.seek(step, cx)
    }
}

impl Render for Replay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("replay")
            .debug_selector(|| "replay".into())
            .size_full()
            // A short pane scrolls, rather than leave the picture no room.
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(theme::size(14.0));
        if self.is_empty() {
            return page.child(dim(self.label()));
        }
        let page = page.child(self.controls(cx));
        let canvas_under =
            |page: gpui::Stateful<gpui::Div>, words: gpui::Div, canvas: gpui::AnyElement| {
                page.child(words).child(
                    div()
                        .flex_1()
                        .min_h(theme::size(LEAST_PICTURE))
                        .w_full()
                        .relative()
                        .child(div().absolute().inset_0().child(canvas)),
                )
            };
        let words = match &self.scene {
            Scene::Matching { picture, .. } => {
                let canvas = element("matching", 0, cx).into_any_element();
                return canvas_under(page, self.picture_words(), canvas)
                    .children(pointed_out(picture));
            }
            Scene::Graph(graph) => {
                let canvas = Graph::element(cx).into_any_element();
                return canvas_under(page, self.picture_words(), canvas)
                    .children(graph.pointed_out());
            }
            Scene::Tearing => self.tearing(),
            Scene::Connections => self.connections(),
            Scene::PreLowering => self.pre_lowering(),
            Scene::Reduction => self.reduction(),
        };
        page.child(
            div()
                .id("step")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .child(words),
        )
    }
}

// ---- BLT ▶'s graph ----

/// One equation of the graph, where it stands, and what it is called.
struct Node {
    x: f32,
    y: f32,
    label: SharedString,
    name: String,
}

impl Node {
    /// Where it stands in the picture: on the grid, one border in from the corner. Painting,
    /// the pointer and a link's aim all place it by this.
    fn spot(&self) -> (f32, f32) {
        (self.x + BORDER, self.y + BORDER)
    }
}

/// The equations as circles and their dependencies as lines, coloured as Tarjan's
/// algorithm has them at one step.
struct Graph {
    nodes: Vec<Node>,
    edges: Vec<(usize, usize)>,
    grid: (f32, f32),
    /// The size of a unit from which the circles are named.
    names_from: f32,
    /// In letters.
    longest_name: usize,
    palette: Vec<Rgba>,
    on_stack: Rgba,
    visiting: Rgba,
    follow: Value,
    followed: Vec<usize>,
    frame: Value,
    camera: Camera,
    pointer: Option<Point<Pixels>>,
    /// The equation a link led to.
    aimed: Option<usize>,
}

impl Graph {
    fn new(data: &Value) -> Self {
        let real = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let colour = |key: &str| theme::css(&text(&data[key]));
        let nodes: Vec<Node> = items(&data["nodes"])
            .iter()
            .map(|n| Node {
                x: real(&n["x"]),
                y: real(&n["y"]),
                label: text(&n["label"]).into(),
                name: text(&n["name"]),
            })
            .collect();
        let letters = |n: &Node| n.label.chars().count();
        Self {
            longest_name: nodes.iter().map(letters).max().unwrap_or(0),
            nodes,
            edges: items(&data["edges"])
                .iter()
                .map(|e| (number(&e[0]), number(&e[1])))
                .collect(),
            grid: (real(&data["grid"][0]), real(&data["grid"][1])),
            names_from: real(&data["label_zoom"]),
            palette: strings(&data["palette"])
                .iter()
                .map(|c| theme::css(c))
                .collect(),
            on_stack: colour("stack_fill"),
            visiting: colour("visit_stroke"),
            follow: data["follow"].clone(),
            followed: Vec::new(),
            frame: Value::Null,
            camera: Camera::default(),
            pointer: None,
            aimed: None,
        }
    }

    /// The picture's size, in units: the grid, with a border all round for the circles
    /// and the names under them.
    fn whole(&self) -> Size<f32> {
        size(self.grid.0 + 2.0 * BORDER, self.grid.1 + 2.0 * BORDER)
    }

    fn set_frame(&mut self, frame: &Value) {
        self.frame = frame.clone();
    }

    fn follow(&mut self, names: &[String]) {
        let mut hits: Vec<usize> = names
            .iter()
            .flat_map(|name| {
                items(&self.follow[name.as_str()])
                    .iter()
                    .map(number)
                    .collect::<Vec<_>>()
            })
            .collect();
        hits.sort_unstable();
        hits.dedup();
        self.followed = hits;
    }

    fn aim(&mut self, equation: usize) -> bool {
        let Some(node) = self.nodes.get(equation) else {
            return false;
        };
        let (x, y) = node.spot();
        self.camera.aim(x, y, AIM_SCALE);
        self.aimed = Some(equation);
        true
    }

    fn of(replay: &mut Replay) -> Option<&mut Self> {
        match &mut replay.scene {
            Scene::Graph(graph) => Some(graph),
            _ => None,
        }
    }

    /// Where the graph's camera and pointer are, for [`pan_and_zoom`].
    fn lens(replay: &mut Replay, _: usize) -> Option<(&mut Camera, &mut Option<Point<Pixels>>)> {
        let graph = Self::of(replay)?;
        Some((&mut graph.camera, &mut graph.pointer))
    }

    fn under(&self, at: Point<Pixels>) -> Option<&Node> {
        let (x, y) = self.camera.units(at);
        let near = |n: &&Node| {
            let (nx, ny) = n.spot();
            (nx - x).hypot(ny - y) <= NODE_REACH
        };
        self.nodes.iter().find(near)
    }

    /// A circle's fill at the frame on screen.
    fn fill_of(&self, node: usize) -> Rgba {
        node_fill(
            self.frame["state"][node].as_i64(),
            &self.palette,
            self.on_stack,
        )
    }

    fn pointed_out(&self) -> Option<gpui::AnyElement> {
        let at = self.pointer?;
        let node = self.under(at)?;
        let said = div().font_family(theme::MONO).child(node.name.clone());
        Some(crate::widgets::beside(at, said).into_any_element())
    }

    fn element(cx: &mut Context<Replay>) -> impl IntoElement + use<> {
        let this = cx.entity();
        let graph = div()
            .id("graph")
            .debug_selector(|| "picture:graph".into())
            .size_full()
            .cursor_grab();
        pan_and_zoom(graph, 0, Self::lens, cx).child(
            canvas(
                |_, _, _| {},
                move |pane, (), window, cx| {
                    this.update(cx, |this, cx| {
                        if let Some(graph) = Self::of(this) {
                            graph.paint(pane, window, cx);
                        }
                    });
                },
            )
            .size_full(),
        )
    }

    fn paint(&mut self, pane: gpui::Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let larger = theme::scale(window);
        self.camera.settle(pane, self.whole(), |_| size(0.0, 0.0));
        let camera = &self.camera;
        let at = |n: &Node| {
            let (x, y) = n.spot();
            camera.at(x, y)
        };
        window.with_content_mask(Some(ContentMask { bounds: pane }), |window| {
            let line = |from: usize, to: usize, path: &mut PathBuilder| {
                if let (Some(a), Some(b)) = (self.nodes.get(from), self.nodes.get(to)) {
                    path.move_to(at(a));
                    path.line_to(at(b));
                }
            };
            // All the dependencies are one path, so ten thousand cost one drawing.
            let mut all = PathBuilder::stroke(px(1.0));
            for (from, to) in &self.edges {
                line(*from, *to, &mut all);
            }
            if let Ok(path) = all.build() {
                window.paint_path(path, rgb(theme::HOVER));
            }
            let edge = &self.frame["edge"];
            if edge.is_object() {
                let mut followed = PathBuilder::stroke(px(2.5));
                line(number(&edge["from"]), number(&edge["to"]), &mut followed);
                if let Ok(path) = followed.build() {
                    window.paint_path(path, theme::css(&text(&edge["color"])));
                }
            }
            let visiting = self.frame["visit"].as_u64().map(|n| n as usize);
            for (i, node) in self.nodes.iter().enumerate() {
                let middle = at(node);
                let radius = px((camera.scale * NODE_RADIUS).max(LEAST_NODE));
                let circle = |radius: Pixels| {
                    let corner = middle - point(radius, radius);
                    gpui::Bounds::new(corner, size(radius * 2.0, radius * 2.0))
                };
                let inside = self.fill_of(i);
                let (edge, width) = match visiting == Some(i) {
                    true => (self.visiting, 3.0),
                    false => (rgb(theme::WEAK), 1.0),
                };
                // Opaque first: some fills are not, and the lines end under the circles.
                let ground = fill(circle(radius), rgb(theme::BACKGROUND));
                window.paint_quad(ground.corner_radii(radius));
                window.paint_quad(
                    fill(circle(radius), inside)
                        .corner_radii(radius)
                        .border_widths(px(width))
                        .border_color(edge),
                );
                if self.followed.contains(&i) || self.aimed == Some(i) {
                    let ring = radius + px(RING_GAP);
                    let ringed = match self.followed.contains(&i) {
                        true => theme::followed(),
                        false => rgb(theme::TEXT),
                    };
                    let solid = gpui::BorderStyle::Solid;
                    window.paint_quad(
                        gpui::outline(circle(ring), ringed, solid)
                            .corner_radii(ring)
                            .border_widths(px(RING_WIDTH)),
                    );
                }
                // The number the sentences call it by, inside; its name under it, when
                // every name fits. The pointer says any name in full.
                let write = |words: SharedString, size: Pixels, colour: Rgba, window: &Window| {
                    let run = TextRun {
                        len: words.len(),
                        font: font(theme::SANS),
                        color: colour.into(),
                        ..Default::default()
                    };
                    window.text_system().shape_line(words, size, &[run], None)
                };
                let followed = self.followed.contains(&i);
                if radius >= px(NUMBERED_FROM) {
                    let size = (radius * 0.8).min(px(16.0 * larger));
                    let colour = number_colour(inside);
                    let shaped = write(i.to_string().into(), size, colour, window);
                    let height = size * 1.3;
                    let at = point(middle.x - shaped.width / 2.0, middle.y - height / 2.0);
                    // Words that cannot be drawn leave the graph itself intact.
                    let _ = shaped.paint(at, height, TextAlign::Left, None, window, cx);
                }
                let name_size = px((camera.scale * 0.2).clamp(9.0, 14.0) * larger);
                let named = names_shown(
                    camera.scale,
                    self.names_from,
                    self.longest_name,
                    f32::from(name_size),
                );
                if named || (followed && camera.scale >= self.names_from) {
                    let colour = if followed {
                        theme::followed()
                    } else {
                        rgb(theme::TEXT)
                    };
                    let shaped = write(node.label.clone(), name_size, colour, window);
                    let left = middle.x - shaped.width / 2.0;
                    let under = point(left, middle.y + radius + px(2.0));
                    let height = name_size * 1.3;
                    let _ = shaped.paint(under, height, TextAlign::Left, None, window, cx);
                }
            }
        });
    }
}

/// The room around the graph's grid, in units: the nodes stand at `x + BORDER`, and the
/// picture is the grid plus this much on every side.
const BORDER: f32 = 1.0;

/// A circle's fill, from its `state` at a frame (`tarjan_anim`'s `frame_json`): `None`
/// not closed and not on the stack, -1 on the stack, and any other number the block it was
/// closed into, coloured from the palette in turn.
fn node_fill(state: Option<i64>, palette: &[Rgba], on_stack: Rgba) -> Rgba {
    match state {
        None => rgb(theme::RAISED),
        Some(-1) => on_stack,
        Some(block) => {
            let n = palette.len().max(1);
            let colour = palette.get(block as usize % n);
            colour.copied().unwrap_or(rgb(theme::HOVER))
        }
    }
}

/// The colour of the number inside a circle: dark on a light fill, light on a dark one.
/// Brightness weighs green most, as the eye does.
fn number_colour(fill: Rgba) -> Rgba {
    let light = fill.r * 0.3 + fill.g * 0.6 + fill.b * 0.1;
    rgb(if light * fill.a > LIGHT_FILL {
        0x101010
    } else {
        theme::TEXT
    })
}

/// Whether every circle is named: from the graph's naming scale on, and only where the
/// longest name fits between two circles (a letter is about half the text size wide).
/// A followed circle is named from that scale whether or not the rest fit.
fn names_shown(scale: f32, names_from: f32, longest: usize, text_size: f32) -> bool {
    let room = scale / text_size;
    scale >= names_from && (longest as f32) * 0.5 < room
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::fixture;

    /// A model whose Structural tab has Matching ▶ and BLT ▶ (`TarjanAnim`).
    const MODEL: &str = "MixedLoop";

    fn replay(slug: &str) -> Value {
        let page = fixture::page(MODEL);
        let replay = page["replays"]["structural"][slug].clone();
        assert!(replay["frames"].is_array(), "{MODEL} has {slug}");
        replay
    }

    /// Each frame's marks are the pairs matched so far, then the step's own marks, in the
    /// cells the writer gave them.
    #[test]
    fn a_matching_frame_marks_its_pairs_then_its_step() {
        let data = replay("MatchingAnim");
        let pair: Vec<Mark> = items(&data["pair_marks"])
            .iter()
            .filter_map(Mark::new)
            .collect();
        assert!(!pair.is_empty());
        let frames = items(&data["frames"]);
        let last = frames.last().expect("frames");
        let matched: Vec<(usize, usize)> = items(&last["match_eq"])
            .iter()
            .enumerate()
            .filter_map(|(row, c)| Some((row, c.as_u64()? as usize)))
            .collect();
        assert!(!matched.is_empty(), "the search matched something");
        let marks = frame_marks(&pair, last);
        let step = items(&last["marks"]).len();
        assert_eq!(marks.len(), matched.len() * pair.len() + step);
        for (k, (row, column)) in matched.iter().enumerate() {
            for (j, mark) in pair.iter().enumerate() {
                assert_eq!(marks[k * pair.len() + j], mark.moved(*row, *column));
            }
        }
        let first = frame_marks(&pair, &frames[0]);
        let unmatched = items(&frames[0]["match_eq"]).iter().all(Value::is_null);
        if unmatched {
            assert_eq!(
                first.len(),
                items(&frames[0]["marks"]).len(),
                "no pairs yet"
            );
        }
    }

    /// A circle's colour says what Tarjan's algorithm has done with it.
    #[test]
    fn a_circle_is_coloured_by_its_state() {
        let palette = [rgb(0x112233), rgb(0x445566)];
        let stack = rgb(0x778899);
        assert_eq!(node_fill(None, &palette, stack), rgb(theme::RAISED));
        assert_eq!(node_fill(Some(-1), &palette, stack), stack);
        assert_eq!(node_fill(Some(0), &palette, stack), palette[0]);
        assert_eq!(
            node_fill(Some(3), &palette, stack),
            palette[1],
            "the palette repeats"
        );
        // The writer's own states read the same way.
        let data = replay("TarjanAnim");
        let graph = Graph::new(&data);
        let last = items(&data["frames"]).last().expect("frames").clone();
        let n = graph.palette.len();
        assert!(n > 0, "the writer sends a palette");
        for (i, state) in items(&last["state"]).iter().enumerate() {
            let fill = node_fill(state.as_i64(), &graph.palette, graph.on_stack);
            let expected = match state.as_i64() {
                None => rgb(theme::RAISED),
                Some(-1) => graph.on_stack,
                Some(k) => graph.palette[k as usize % n],
            };
            assert_eq!(fill, expected, "equation {i}");
        }
    }

    /// Numbers stay readable on every fill; names show only where they fit.
    #[test]
    fn the_graphs_words_are_readable() {
        assert_eq!(number_colour(rgb(0xffffff)), rgb(0x101010));
        assert_eq!(number_colour(rgb(0x000000)), rgb(theme::TEXT));
        assert!(names_shown(40.0, 10.0, 4, 10.0));
        assert!(!names_shown(9.0, 10.0, 1, 10.0), "below the naming scale");
        assert!(!names_shown(40.0, 10.0, 20, 10.0), "too long to fit");
    }

    /// A followed name rings the circles the writer gave it, and the picture leaves the
    /// same room on every side of the grid.
    #[test]
    fn a_followed_name_rings_its_equations() {
        let data = replay("TarjanAnim");
        let mut graph = Graph::new(&data);
        let follow = data["follow"].as_object().expect("a follow map");
        let (name, nodes) = follow.iter().next().expect("a followable name");
        graph.follow(std::slice::from_ref(name));
        let expected: Vec<usize> = items(nodes).iter().map(number).collect();
        assert_eq!(graph.followed, expected);
        graph.follow(&[]);
        assert!(graph.followed.is_empty());
        // The first column is as far from the left edge as the last is from the right, and
        // so for the rows: the picture is centred on the graph, as the report's is.
        let whole = graph.whole();
        let spots: Vec<(f32, f32)> = graph.nodes.iter().map(Node::spot).collect();
        let lowest = |pick: fn(&(f32, f32)) -> f32| spots.iter().map(pick).fold(f32::MAX, f32::min);
        let highest =
            |pick: fn(&(f32, f32)) -> f32| spots.iter().map(pick).fold(f32::MIN, f32::max);
        let (left, right) = (lowest(|s| s.0), whole.width - highest(|s| s.0));
        let (top, bottom) = (lowest(|s| s.1), whole.height - highest(|s| s.1));
        assert!((left - right).abs() < 1e-6, "{left} against {right}");
        assert!(
            top <= bottom + 1e-6,
            "{top} against {bottom}: the last row may be short"
        );
        assert!(bottom >= BORDER, "room under the last row for its names");
    }

    /// A link's step is checked, and a refused one moves nothing.
    #[gpui::test]
    fn the_cursor_stays_on_a_step(cx: &mut gpui::TestAppContext) {
        let data = replay("MatchingAnim");
        let frames = items(&data["frames"]).to_vec();
        let n = frames.len();
        let view = cx.new(|_| Replay::new("MatchingAnim", &data).expect("a replay"));
        view.update(cx, |r, cx| {
            assert!(r.seek_step(n - 1, cx));
            assert!(!r.seek_step(n, cx), "no step past the last");
            assert_eq!(r.cursor(), n - 1);
        });
    }
}
