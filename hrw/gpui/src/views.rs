//! **The stage views**: one file each, drawing one part of the page data
//! (`hrw::compile_report::page_data`), which the compilation report draws too. A view
//! holds what the reader has done to it (what is selected, what is open) and nothing the
//! compiler said that is not in that data.
//!
//! **How the window holds views of different types.** Each view is its own struct, and the
//! window keeps them in one map, so it needs one type for all of them. In C++ that is a
//! base class with virtual functions; in Rust, a trait: every view implements
//! [`StageView`], and the window holds `Box<dyn ViewHandle>`.

use std::ops::Range;

use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FontWeight, HighlightStyle, Render, SharedString,
    StyledText, combine_highlights, prelude::*,
};
use hrw::live_debug::LiveKind;
use hrw::worker::StageKind;
use serde_json::Value;

use crate::theme;

mod camera;
pub mod diagram;
pub mod flatten;
pub mod instance;
pub mod matrix;
pub mod replay;
pub mod search;
pub mod sheet;
pub mod transforms;

/// What a view asks of the window it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewEvent {
    /// Follow this variable, or stop following it.
    Follow(String),
    /// Light these lines of the source, counted from 1; none puts the lights out.
    LightSource(Vec<u32>),
    /// Go back to Flatten, to the flat equation of this row.
    ShowFlatEquation(usize),
    /// Go back to the DAE's equations, to this one.
    ShowDaeEquation(usize),
    /// Make this node of the stage's result the subject of the next question.
    PointAt(Vec<hrw::bridge::Seg>),
    /// Run this view's phase again, live, under the debugger.
    Debug(LiveKind),
}

/// What a live run tells the replay that shows it.
#[derive(Debug)]
pub enum LiveNews {
    /// The breakpoint was asked for.
    Arming,
    /// It runs. The replay, with no steps yet.
    Started(Value),
    /// Nothing to run, or nothing to run it on.
    NotStarted,
    /// More steps.
    Steps(Vec<Value>),
    /// It is over; every step it took.
    Finished(Vec<Value>),
}

/// What a replay is showing, for a question asked while it is on screen.
pub struct Shown {
    /// The algorithm's name.
    pub which: &'static str,
    /// The step, from 0, and how many there are.
    pub step: usize,
    pub steps: usize,
    pub live: hrw::LiveState,
    /// What the step says; `None` before a live run's first.
    pub says: Option<Value>,
}

/// A view of one stage.
pub trait StageView: Render + EventEmitter<ViewEvent> {
    /// Mark the followed variables (one, or every instance of a declaration), or none.
    fn follow(&mut self, _names: &[String], _cx: &mut Context<Self>) {}

    /// The source lines whose numbers lead into this view, and what each does.
    fn source_links(&self) -> Vec<(u32, String)> {
        Vec::new()
    }

    /// One of those numbers was clicked.
    fn open_source_line(&mut self, _line: u32, _cx: &mut Context<Self>) {}

    /// Bring a row into view and mark it, where another view leads here.
    fn show_row(&mut self, _row: usize, _cx: &mut Context<Self>) {}

    /// For a replay: go to a step, counted from 0. `false` when there is no such step.
    fn seek_step(&mut self, _step: usize, _cx: &mut Context<Self>) -> bool {
        false
    }

    /// Bring an equation to the middle and mark it. `false`: this view has no such place.
    fn aim(&mut self, _equation: usize, _cx: &mut Context<Self>) -> bool {
        false
    }

    /// For a replay: its step from 0, how many there are, and whether it is playing.
    fn position(&self) -> Option<(usize, usize, bool)> {
        None
    }

    /// Open a tree of the model's parts down to the part at `path` (an instance path,
    /// `"R.p"`), and choose it. `false`: this view has no such part.
    fn reveal_part(&mut self, _path: &str, _cx: &mut Context<Self>) -> bool {
        false
    }

    /// For a replay: what it is showing.
    fn shown(&self) -> Option<Shown> {
        None
    }

    /// News of a live run of this view's phase.
    fn live(&mut self, _news: LiveNews, _cx: &mut Context<Self>) {}
}

/// A view whose type has been forgotten: what the window keeps.
pub trait ViewHandle {
    fn element(&self) -> AnyView;
    fn follow(&self, names: &[String], cx: &mut App);
    fn source_links(&self, cx: &App) -> Vec<(u32, String)>;
    fn open_source_line(&self, line: u32, cx: &mut App);
    fn show_row(&self, row: usize, cx: &mut App);
    fn seek_step(&self, step: usize, cx: &mut App) -> bool;
    fn aim(&self, equation: usize, cx: &mut App) -> bool;
    fn position(&self, cx: &App) -> Option<(usize, usize, bool)>;
    fn reveal_part(&self, path: &str, cx: &mut App) -> bool;
    fn shown(&self, cx: &App) -> Option<Shown>;
    fn live(&self, news: LiveNews, cx: &mut App);
}

impl<V: StageView> ViewHandle for Entity<V> {
    fn element(&self) -> AnyView {
        self.clone().into()
    }
    fn follow(&self, names: &[String], cx: &mut App) {
        self.update(cx, |view, cx| view.follow(names, cx));
    }
    fn source_links(&self, cx: &App) -> Vec<(u32, String)> {
        self.read(cx).source_links()
    }
    fn open_source_line(&self, line: u32, cx: &mut App) {
        self.update(cx, |view, cx| view.open_source_line(line, cx));
    }
    fn show_row(&self, row: usize, cx: &mut App) {
        self.update(cx, |view, cx| view.show_row(row, cx));
    }
    fn seek_step(&self, step: usize, cx: &mut App) -> bool {
        self.update(cx, |view, cx| view.seek_step(step, cx))
    }
    fn aim(&self, equation: usize, cx: &mut App) -> bool {
        self.update(cx, |view, cx| view.aim(equation, cx))
    }
    fn position(&self, cx: &App) -> Option<(usize, usize, bool)> {
        self.read(cx).position()
    }
    fn reveal_part(&self, path: &str, cx: &mut App) -> bool {
        self.update(cx, |view, cx| view.reveal_part(path, cx))
    }
    fn shown(&self, cx: &App) -> Option<Shown> {
        self.read(cx).shown()
    }
    fn live(&self, news: LiveNews, cx: &mut App) {
        self.update(cx, |view, cx| view.live(news, cx));
    }
}

/// The part of the page a sub-tab's view is drawn from.
fn drawn_from<'a>(stage: StageKind, slug: &str, page: &'a Value) -> &'a Value {
    match slug {
        "EquationSheet" => &page["sheet"],
        "Transforms" => &page["simplify_view"],
        "FlatEquations" => &page["flatten_view"],
        "Anatomy" => &page["instance_view"],
        "SpyPlot" | "Incidence" => &page["matrices"][stage.notebook_key()],
        _ => &page["replays"][stage.notebook_key()][slug],
    }
}

/// The same, for Claude to read: a replay's steps without how they are drawn.
pub fn published(stage: StageKind, slug: &str, page: &Value) -> Option<Value> {
    let mut data = drawn_from(stage, slug, page).clone();
    if let Some(frames) = data.get_mut("frames").and_then(Value::as_array_mut) {
        for frame in frames {
            *frame = hrw::report_replay::frame_context(frame);
        }
    }
    (!data.is_null()).then_some(data)
}

/// Make the view a sub-tab shows, or `None` for one that is not ported yet. `event` hears
/// what the view asks for.
pub fn make<T: 'static>(
    stage: StageKind,
    slug: &str,
    page: &Value,
    cx: &mut Context<T>,
    event: fn(&mut T, &ViewEvent, &mut Context<T>),
) -> Option<Box<dyn ViewHandle>> {
    fn handle<V: StageView, T: 'static>(
        view: V,
        cx: &mut Context<T>,
        hear: fn(&mut T, &ViewEvent, &mut Context<T>),
    ) -> Box<dyn ViewHandle> {
        let view = cx.new(|_| view);
        cx.subscribe(&view, move |this, _, event: &ViewEvent, cx| {
            hear(this, event, cx);
        })
        .detach();
        Box::new(view)
    }
    let data = drawn_from(stage, slug, page);
    let model = page["model"].as_str().unwrap_or_default();
    Some(match slug {
        "EquationSheet" => handle(sheet::Sheet::new(data)?, cx, event),
        "Transforms" => handle(transforms::Transforms::new(data), cx, event),
        "FlatEquations" => handle(flatten::FlatEquations::new(data), cx, event),
        "Anatomy" => handle(instance::Instances::new(data, model), cx, event),
        "SpyPlot" | "Incidence" => handle(matrix::Matrix::new(data, slug == "SpyPlot")?, cx, event),
        _ => handle(replay::Replay::new(slug, data)?, cx, event),
    })
}

// ---- Reading the page data ----

pub(crate) fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

pub(crate) fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn strings(v: &Value) -> Vec<String> {
    items(v).iter().map(text).collect()
}

pub(crate) fn number(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}

/// The last part of a class's name: `Resistor` of `Modelica.Electrical.Analog.Basic.Resistor`.
pub(crate) fn short(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

/// A class's name in a tree, where the whole of it would push everything after it out of
/// sight: the last part, with the whole on hover.
pub(crate) fn class_name(class: &str) -> gpui::AnyElement {
    let shown = short(class).to_owned();
    gpui::div()
        .id("class")
        .text_color(gpui::rgb(theme::QUOTED))
        .when(shown != class, |d| {
            d.tooltip(crate::widgets::tip(class.to_owned()))
        })
        .child(shown)
        .into_any_element()
}

/// A line of Modelica with its colours.
#[derive(Debug, Clone)]
pub(crate) struct Code {
    pub(crate) text: SharedString,
    colours: Vec<(Range<usize>, HighlightStyle)>,
}

impl Code {
    /// From page data that carries `text` and `colours`.
    pub(crate) fn new(line: &Value) -> Self {
        let text = line["text"].as_str().unwrap_or_default();
        let (text, colours) = crate::window::coloured(text, &line["colours"]);
        Self { text, colours }
    }

    /// Ready to draw, with the followed variables marked.
    pub(crate) fn styled(&self, followed: &[String]) -> StyledText {
        let mut marks: Vec<Range<usize>> = followed
            .iter()
            .flat_map(|name| hrw::source_view::name_ranges(&self.text, name))
            .collect();
        // Highlights must not overlap, and two names can mark the same text.
        marks.sort_by_key(|r| (r.start, r.end));
        marks.dedup_by(|b, a| b.start < a.end);
        let marks = marks.into_iter().map(|range| {
            let style = HighlightStyle {
                color: Some(theme::followed().into()),
                background_color: Some(theme::tracked_fill().into()),
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            };
            (range, style)
        });
        let styles: Vec<_> = combine_highlights(self.colours.clone(), marks).collect();
        StyledText::new(self.text.clone()).with_highlights(styles)
    }
}

/// Page data for the views' tests, from a real compile: what the views read is what HRW
/// writes, not a copy of its shape typed into a test.
#[cfg(test)]
pub(crate) mod fixture {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    use serde_json::Value;

    /// Each model's page, compiled once for all the tests that ask for it.
    static PAGES: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(Mutex::default);

    /// The page data of a specimen that needs no library, as the window builds it.
    pub(crate) fn page(model: &str) -> Value {
        let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
        pages
            .entry(model.to_owned())
            .or_insert_with(|| {
                let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../specimens/{model}.mo"));
                // Rumoca needs a deep stack, as HRW's worker gives it.
                let answer = std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn(move || hrw::worker::compile_specimen(&file, Vec::new()))
                    .expect("a thread")
                    .join()
                    .expect("the compile did not panic")
                    .expect("no library to load");
                let compiled = hrw::compiled::Compiled::from_message(answer)
                    .unwrap_or_else(|_| panic!("{model} compiles"));
                compiled.page_data(None, None)
            })
            .clone()
    }
}
