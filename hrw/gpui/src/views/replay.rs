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
    ContentMask, MouseButton, MouseDownEvent, MouseMoveEvent, PathBuilder, Pixels, Point, Rgba,
    ScrollEvent, Task, TextAlign, TextRun, Window, canvas, div, fill, font, point, px, rgb, size,
};

use super::camera::Camera;
use super::matrix::{LEAST_PICTURE, Mark, Picture, Shows, element, pointed_out};
use super::*;
use crate::widgets::{SliderState, button, slider, tip};
use hrw::LiveState;

/// The time between steps can be set from 50 ms to 2 s.
const INTERVAL: (f64, f64) = (50.0, 2000.0);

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
    slug: String,
    data: Value,
    scene: Scene,
    live: LiveState,
    cursor: usize,
    /// Milliseconds between steps.
    interval: f64,
    speed: SliderState,
    playing: Option<Task<()>>,
    followed: Option<String>,
}

impl Replay {
    /// `slug` names the view; `data` is its replay in the page data.
    pub fn new(slug: &str, data: &Value) -> Option<Self> {
        data.as_object()?;
        let seconds = data["interval"].as_f64().unwrap_or(0.5);
        let mut this = Self {
            scene: Scene::new(slug, data)?,
            slug: slug.to_owned(),
            live: LiveState::Idle,
            cursor: 0,
            interval: (seconds * 1000.0).clamp(INTERVAL.0, INTERVAL.1),
            speed: SliderState::default(),
            playing: None,
            followed: None,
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
            Scene::Matching { picture, pair } => {
                let matched = items(&frame["match_eq"]).iter().enumerate();
                let pairs = matched.filter_map(|(row, c)| Some((row, c.as_u64()? as usize)));
                let marks = pairs
                    .flat_map(|(row, column)| pair.iter().map(move |m| m.moved(row, column)))
                    .chain(items(&frame["marks"]).iter().filter_map(Mark::new))
                    .collect();
                picture.set_marks(marks);
            }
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
        // While a live run goes, the debugger decides the step.
        let free = !self.live.is_busy();
        let (playing, last) = (self.is_playing(), self.cursor + 1 >= self.len());
        let can_back = free && !playing && self.cursor > 0;
        let can_step = free && !playing && !last;
        let play = if playing {
            button("play", "\u{23f8} Pause", true)
                .on_click(cx.listener(|this, _, _, cx| this.pause(cx)))
        } else {
            button("play", "\u{25b6} Play", free).when(free, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.play(cx)))
            })
        };
        let reset = button("reset", "\u{23ee} Reset", free).when(free, |b| {
            b.on_click(cx.listener(|this, _, _, cx| {
                this.pause(cx);
                this.seek(0, cx);
            }))
        });
        let back = button("back", "\u{25c0} Back", can_back)
            .when(can_back, |b| {
                b.on_click(cx.listener(|this, _, _, cx| {
                    this.seek(this.cursor.saturating_sub(1), cx);
                }))
            })
            .when(free && !playing && !can_back, |b| {
                b.tooltip(tip("Already at the first frame"))
            });
        let step = button("step", "Step \u{25b6}", can_step)
            .when(can_step, |b| {
                b.on_click(cx.listener(|this, _, _, cx| {
                    this.seek(this.cursor + 1, cx);
                }))
            })
            .when(free && !playing && last, |b| {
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
            .children(self.debug(cx))
            .children(self.live.badge().map(|(words, colour)| {
                div()
                    .debug_selector(|| "live-badge".into())
                    .text_color(rgb(hrw::colors::rgb24(colour)))
                    .child(words)
            }))
    }

    /// The steps of a live run are counted as they come, so its label has no total yet.
    /// Until it starts, the recorded steps are still on screen, and are labelled as such.
    fn label(&self) -> String {
        let of = match self.live {
            LiveState::Arming => LiveState::Idle,
            live => live,
        };
        hrw::frame_label(self.cursor, self.len(), of)
    }

    /// *Debug*, on a replay whose phase can be run again under the debugger.
    fn debug(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let kind = LiveKind::of_view(&self.slug)?;
        let free = !self.live.is_busy();
        Some(
            button("debug", "Debug", free)
                .tooltip(tip(if free {
                    "Run this phase again, stopping in VS Code at every step: Continue (F5) \
                     goes to the next. HRW must have been started by VS Code\u{2019}s debugger."
                } else {
                    "This phase is being run live"
                }))
                .when(free, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        this.pause(cx);
                        cx.emit(ViewEvent::Debug(kind));
                    }))
                }),
        )
    }

    /// The step's headline: its sign, and what happened, in the step's colour if it has one.
    fn headline(&self) -> gpui::Div {
        let frame = self.frame();
        let colour = frame["color"].as_str().map(theme::css);
        div()
            .debug_selector(|| "headline".into())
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

    /// Matching's and the graph's words: the step, the goal, and how far it has got.
    fn picture_words(&self) -> gpui::Div {
        let frame = self.frame();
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
        // Fixed heights, so that the picture below does not jump from step to step.
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.headline().h(theme::size(44.0)).overflow_hidden())
            .child(dim(format!("Goal: {}", text(&self.data["goal"]))))
            .child(
                div()
                    .h(theme::size(44.0))
                    .overflow_hidden()
                    .flex()
                    .flex_wrap()
                    .gap_x_2()
                    .child(progress)
                    .children(notes.into_iter().map(|note| dim(note).min_w_0())),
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
                                .min_w(theme::size(if i == 0 { 90.0 } else { 160.0 }))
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
        lines()
            .child(self.headline())
            .children(
                strings(&frame["details"])
                    .into_iter()
                    .map(|t| if weak { dim(t) } else { div().child(t) }),
            )
            .child(dim(text(&frame["running"])))
    }
}

fn lines() -> gpui::Div {
    div().flex().flex_col().gap_1()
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
    fn follow(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        self.followed = name.map(str::to_owned);
        match &mut self.scene {
            Scene::Matching { picture, .. } => picture.follow(name),
            Scene::Graph(graph) => graph.follow(name),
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
            live: self.live,
            says: (!self.is_empty()).then(|| hrw::report_replay::frame_context(self.frame())),
        })
    }

    fn live(&mut self, news: LiveNews, cx: &mut Context<Self>) {
        match news {
            LiveNews::Arming => {
                self.playing = None;
                self.live = LiveState::Arming;
            }
            LiveNews::NotStarted => self.live = LiveState::Idle,
            LiveNews::Started(opening) => {
                if let Some(scene) = Scene::new(&self.slug, &opening) {
                    self.scene = scene;
                }
                self.data = opening;
                self.cursor = 0;
                self.live = LiveState::Running;
                let followed = self.followed.take();
                self.follow(followed.as_deref(), cx);
            }
            LiveNews::Steps(steps) => {
                if let Some(frames) = self.data["frames"].as_array_mut() {
                    frames.extend(steps);
                }
                self.cursor = self.len().saturating_sub(1);
                self.settle();
            }
            LiveNews::Finished(steps) => {
                self.data["frames"] = Value::Array(steps);
                self.cursor = self.len().saturating_sub(1);
                self.live = LiveState::Finished;
                self.settle();
            }
        }
        cx.notify();
    }

    fn aim(&mut self, equation: usize, cx: &mut Context<Self>) -> bool {
        cx.notify();
        match &mut self.scene {
            Scene::Matching { picture, .. } => picture.aim_at_row(equation),
            Scene::Graph(graph) => graph.aim(equation),
            _ => false,
        }
    }

    /// A step, counted from 1 as the label counts.
    fn show_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.pause(cx);
        self.seek(row.saturating_sub(1), cx);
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
        if self.is_empty() && self.live == LiveState::Idle {
            return page.child(dim(self.label()));
        }
        let page = page.child(self.controls(cx));
        if self.is_empty() {
            return page;
        }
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

    fn set_frame(&mut self, frame: &Value) {
        self.frame = frame.clone();
    }

    fn follow(&mut self, name: Option<&str>) {
        let hits = name.map(|name| items(&self.follow[name]));
        self.followed = hits.unwrap_or_default().iter().map(number).collect();
    }

    fn aim(&mut self, equation: usize) -> bool {
        let Some(node) = self.nodes.get(equation) else {
            return false;
        };
        self.camera.aim(node.x + 1.0, node.y + 1.0, 60.0);
        self.aimed = Some(equation);
        true
    }

    fn of(replay: &mut Replay) -> Option<&mut Self> {
        match &mut replay.scene {
            Scene::Graph(graph) => Some(graph),
            _ => None,
        }
    }

    fn under(&self, at: Point<Pixels>) -> Option<&Node> {
        // The picture is drawn one unit in from its corner.
        let (x, y) = self.camera.units(at);
        let near = |n: &&Node| (n.x + 1.0 - x).hypot(n.y + 1.0 - y) <= 0.35;
        self.nodes.iter().find(near)
    }

    fn pointed_out(&self) -> Option<gpui::AnyElement> {
        let at = self.pointer?;
        let node = self.under(at)?;
        let said = div().font_family(theme::MONO).child(node.name.clone());
        Some(crate::widgets::beside(at, said).into_any_element())
    }

    fn element(cx: &mut Context<Replay>) -> impl IntoElement + use<> {
        let this = cx.entity();
        div()
            .id("graph")
            .debug_selector(|| "picture:graph".into())
            .size_full()
            .cursor_grab()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                if let Some(graph) = Self::of(this) {
                    let wheel = event.delta.pixel_delta(px(20.0)).y;
                    graph.camera.zoom(event.position, wheel);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if let Some(graph) = Self::of(this) {
                        if event.click_count == 2 {
                            graph.camera.fit();
                        } else {
                            graph.camera.grab(event.position);
                        }
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some(graph) = Self::of(this) {
                    graph.pointer = Some(event.position);
                    if event.pressed_button != Some(MouseButton::Left) {
                        graph.camera.release();
                    } else {
                        graph.camera.drag(event.position);
                    }
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !*inside && let Some(graph) = Self::of(this) {
                    graph.pointer = None;
                    cx.notify();
                }
            }))
            .child(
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
        let whole = size(self.grid.0 + 1.0, self.grid.1 + 1.0);
        self.camera.settle(pane, whole, |_| size(12.0, 12.0));
        let camera = &self.camera;
        let at = |n: &Node| camera.at(n.x + 1.0, n.y + 1.0);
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
                let radius = px((camera.scale * 0.3).max(2.0));
                let circle = |radius: Pixels| {
                    let corner = middle - point(radius, radius);
                    gpui::Bounds::new(corner, size(radius * 2.0, radius * 2.0))
                };
                // -1 is on the stack; any other number is the block it was closed into.
                let state = self.frame["state"][i].as_i64();
                let inside = match state {
                    None => rgb(theme::RAISED),
                    Some(-1) => self.on_stack,
                    Some(block) => {
                        let n = self.palette.len().max(1);
                        let colour = self.palette.get(block as usize % n);
                        colour.copied().unwrap_or(rgb(theme::HOVER))
                    }
                };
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
                    let ring = radius + px(4.0);
                    let ringed = match self.followed.contains(&i) {
                        true => theme::followed(),
                        false => rgb(theme::TEXT),
                    };
                    let solid = gpui::BorderStyle::Solid;
                    window.paint_quad(
                        gpui::outline(circle(ring), ringed, solid)
                            .corner_radii(ring)
                            .border_widths(px(2.5)),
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
                if radius >= px(9.0) {
                    let size = (radius * 0.8).min(px(16.0 * larger));
                    let light = inside.r * 0.3 + inside.g * 0.6 + inside.b * 0.1;
                    let dark = light * inside.a > 0.45;
                    let colour = rgb(if dark { 0x101010 } else { theme::TEXT });
                    let shaped = write(i.to_string().into(), size, colour, window);
                    let height = size * 1.3;
                    let at = point(middle.x - shaped.width / 2.0, middle.y - height / 2.0);
                    // Words that cannot be drawn leave the graph itself intact.
                    let _ = shaped.paint(at, height, TextAlign::Left, None, window, cx);
                }
                let name_size = px((camera.scale * 0.2).clamp(9.0, 14.0) * larger);
                let room = camera.scale / f32::from(name_size);
                let all_fit = self.longest_name as f32 * 0.5 < room;
                if camera.scale >= self.names_from && (all_fit || followed) {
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
