//! **The window, driven as a reader drives it**: resized, dragged, clicked, typed at. The
//! compiles are real ones; the tests pass HRW's own answers to the window.
//!
//! Text is measured with real fonts. GPUI's test default gives every letter one width,
//! which would make the layout tests about nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::VisualContext as _;
use gpui::{
    Bounds, Decorations, Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, TestDispatcher, Tiling, VisualTestContext, point, px, size,
};
use gpui_renderer_wgpu::CosmicTextSystem;
use hrw::compile_report::CheckedStop;
use hrw::compiled::Compiled;
use hrw::links::FloatingWindow;
use hrw::worker::{
    Answer, DEFAULT_SIM_T_END, FromWorker, LogEntry, LogLevel, RunEnd, SimData, StageKind,
};
use hrw_gpui::frame::MARGIN;
use hrw_gpui::plots::BrowseRow;
use hrw_gpui::selection::Selection;
use hrw_gpui::session::{Asked, Run, Session};
use hrw_gpui::settings::Recent;
use hrw_gpui::tree_view::TreeView;
use hrw_gpui::window::{
    DIVIDER, HrwWindow, MIN_PANEL, OPENING_SPLIT, StopTimeFrom, Tab, WalkState, bind_keys,
    column_widths, left_width,
};
use serde_json::Value;

// ---- Helpers ----

fn app(seed: u64) -> TestAppContext {
    let text = Arc::new(CosmicTextSystem::new("DejaVu Sans"));
    let cx = TestAppContext::build_with_text_system(TestDispatcher::new(seed), None, text);
    cx.update(bind_keys);
    cx
}

/// A window to drive, **with the Explanations column hidden**: most tests are about the source
/// and the stages, and were laid out with those two columns. A walk a test opens shows the
/// column, as it does for Doug; [`show_walk_column`] shows it for a test about the three.
fn window(cx: &mut TestAppContext) -> (Entity<HrwWindow>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        HrwWindow::with_session(Session::without_worker(), window, cx)
    });
    view.update(cx, |w, cx| {
        let mut layout = w.settings().layout;
        layout.show_walk = false;
        w.set_layout(layout, cx);
        w.use_chat_folder(chat_folder());
    });
    (view, cx)
}

/// An empty folder for one test's conversation.
fn chat_folder() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("hrw-gpui-chat-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// The file of a question asked in this window, by its number.
fn asked_file(view: &Entity<HrwWindow>, number: u64, cx: &mut VisualTestContext) -> Value {
    let folder = view.read_with(cx, |w, _| w.chat().folder.clone());
    let text = std::fs::read_to_string(folder.join(format!("{number:04}.json")));
    serde_json::from_str(&text.expect("the question was written")).expect("JSON")
}

/// Answer a question as Claude does, and let the window take the answer in.
fn answer(view: &Entity<HrwWindow>, number: u64, text: &str, cx: &mut VisualTestContext) {
    let folder = view.read_with(cx, |w, _| w.chat().folder.clone());
    std::fs::write(folder.join(format!("{number:04}.md")), text).expect("written");
    for _ in 0..2 {
        view.update(cx, |w, cx| w.look_at_chat(cx));
    }
    cx.run_until_parked();
}

/// Type a question and press Enter.
fn ask(cx: &mut VisualTestContext, question: &str) {
    click(cx, "field:question");
    cx.simulate_input(question);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

/// Go to the source's text, as a click on its tab and sub-tab does.
fn modelica(cx: &mut VisualTestContext) {
    click(cx, "tab:Source");
    click(cx, "tab:view:Modelica");
}

fn said(view: &Entity<HrwWindow>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
}

/// Show the Explanations column, as the window does by default.
fn show_walk_column(view: &Entity<HrwWindow>, cx: &mut VisualTestContext) {
    view.update(cx, |w, cx| {
        let mut layout = w.settings().layout;
        layout.show_walk = true;
        w.set_layout(layout, cx);
    });
    cx.run_until_parked();
}

fn test_model(model: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../test-models/{model}.mo"))
}

/// Rumoca needs a deep stack, as HRW's worker gives it.
fn deep<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the work did not panic")
}

/// The answer HRW's worker gives for a model that needs no library.
fn compile(model: &str) -> FromWorker {
    let file = test_model(model);
    deep(move || hrw::worker::compile_file(&file, Vec::new())).expect("no library to load")
}

/// Open a model and hear its compile.
fn open(view: &Entity<HrwWindow>, model: &str, cx: &mut VisualTestContext) {
    let answer = compile(model);
    let file = test_model(model);
    view.update(cx, |w, cx| w.open(Asked::File(file), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
}

/// Press *Start simulation*, on the Simulation tab.
fn start_simulation(cx: &mut VisualTestContext) {
    click(cx, "tab:Simulation");
    click(cx, "button:run");
}

/// Press *Start simulation* and hear the run.
fn run(view: &Entity<HrwWindow>, model: &'static str, cx: &mut VisualTestContext) {
    start_simulation(cx);
    assert!(view.read_with(cx, |w, _| w.session.run == Run::Going));
    inside(cx, "right", "simulating", "a run in progress is announced");
    let file = test_model(model);
    let path = file.clone();
    let result = deep(move || compiled_then_simulated(&file, model, DEFAULT_SIM_T_END, Vec::new()));
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
}

/// **A run as HRW's worker makes one**: the model compiled, then simulated, on one thread
/// (call it inside `deep`). The run then knows it prepared the text its stage tabs were
/// compiled from, and names the roots its events crossed (`SimData::unit_sources`); a run
/// with no compile before it on its thread names none.
fn compiled_then_simulated(
    file: &Path,
    model: &str,
    t_end: f64,
    libraries: Vec<PathBuf>,
) -> Result<hrw::worker::SimData, String> {
    let _ = hrw::worker::compile_file(file, libraries.clone());
    hrw::worker::simulate_file(file, model, t_end, libraries)
}

/// Where a named element was drawn. The name lives as long as the program: GPUI wants a
/// `'static` one, and a test's few names cost nothing.
fn find(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(name.to_owned().into_boxed_str()))
}

fn bounds(cx: &mut VisualTestContext, name: &str) -> Bounds<Pixels> {
    find(cx, name).unwrap_or_else(|| panic!("`{name}` was not drawn"))
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let at = bounds(cx, name).center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn f(p: Pixels) -> f32 {
    f32::from(p)
}

fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
    cx.simulate_resize(size(px(width), px(height)));
    cx.run_until_parked();
}

fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn drag_divider_to(cx: &mut VisualTestContext, x: f32) {
    let from = bounds(cx, "chat-divider").center();
    drag(cx, from, point(px(x), from.y));
}

fn gnome(cx: &mut VisualTestContext, tiling: Tiling) {
    let handle = cx.window_handle();
    cx.simulate_window_decorations_change(handle, Decorations::Client { tiling });
    cx.run_until_parked();
}

// ---- Layout ----

fn inside(cx: &mut VisualTestContext, outer: &str, inner: &str, when: &str) {
    let (o, i) = (bounds(cx, outer), bounds(cx, inner));
    assert!(
        f(i.left()) >= f(o.left()) - 0.5 && f(i.right()) <= f(o.right()) + 0.5,
        "{when}: `{inner}` spans {}..{}, outside `{outer}` {}..{}",
        f(i.left()),
        f(i.right()),
        f(o.left()),
        f(o.right()),
    );
}

/// The left panel is as wide as the divider says, the divider touches it, the right side
/// takes the rest, and what is in each stays in it.
fn check_panels(cx: &mut VisualTestContext, expected: f32, when: &str) {
    let (left, divider, right) = (
        bounds(cx, "chat-column"),
        bounds(cx, "chat-divider"),
        bounds(cx, "right"),
    );
    assert!(
        (f(left.size.width) - expected).abs() <= 1.0,
        "{when}: the panel is {} wide and the divider asked for {expected}",
        f(left.size.width),
    );
    assert!(
        (f(left.right()) - f(divider.left())).abs() <= 1.0
            && (f(divider.right()) - f(right.left())).abs() <= 1.0,
        "{when}: a gap beside the divider",
    );
    inside(cx, "chat-column", "chat-heading", when);
    inside(cx, "chat-column", "question-box", when);
    inside(cx, "right", "tabs", when);
    let mut lowest: f32 = 0.0;
    let names = ["Source", "Log"]
        .into_iter()
        .chain(StageKind::COMPILATION.iter().map(|k| k.name()))
        .chain(["Simulation"])
        .map(|name| format!("tab:{name}"));
    for name in names {
        inside(cx, "right", &name, when);
        lowest = lowest.max(f(bounds(cx, &name).bottom()));
    }
    assert!(
        lowest <= f(bounds(cx, "tabs").bottom()) + 0.5,
        "{when}: the tab row grows to hold every line of tabs",
    );
}

/// **The August 2026 defect, asked of this window.** In the egui window (deleted
/// 2026-12-11) the left panel's contents pushed it away from the divider. Here no window width and no divider position may.
#[test]
fn panels_follow_the_divider_at_every_width() {
    let mut app = app(0);
    let (view, cx) = window(&mut app);
    open(&view, "CartesianPendulum", cx);
    for total in [420.0, 640.0, 800.0, 1280.0, 1920.0, 3440.0] {
        resize(cx, total, 800.0);
        for x in [0.0, 120.0, 300.0, 700.0, total * 0.5, total - 10.0] {
            let x = x.min(total - 1.0);
            drag_divider_to(cx, x);
            check_panels(
                cx,
                left_width(x / total, total),
                &format!("window {total}, divider dragged to {x}"),
            );
        }
    }
}

/// The reader's split survives a trip through a tiny window (the egui window's defect
/// of 2026-08-16).
#[test]
fn a_tiny_window_does_not_teach_the_divider_a_new_split() {
    let mut app = app(1);
    let (_, cx) = window(&mut app);
    resize(cx, 1152.0, 800.0);
    check_panels(cx, left_width(OPENING_SPLIT, 1152.0), "as it opens");
    drag_divider_to(cx, 461.0);
    resize(cx, 267.0, 800.0);
    resize(cx, 1920.0, 800.0);
    check_panels(cx, left_width(461.0 / 1152.0, 1920.0), "back from 267 wide");
}

/// **Three columns, each as wide as its divider says** (Doug, 2026-12-24): the chat, the
/// walk, the stages; each divider touches the columns either side, a drag moves only the
/// column before it, and what is in each stays in it.
#[test]
fn three_columns_follow_their_dividers() {
    let mut app = app(75);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 900.0);
    open(&view, "BouncingBall", cx);
    show_walk_column(&view, cx);
    let check = |cx: &mut VisualTestContext, when: &str| {
        let layout = view.read_with(cx, |w, _| w.settings().layout);
        let (chat, walk) = column_widths(&layout, 1600.0);
        let (chat, walk) = (chat.expect("shown"), walk.expect("shown"));
        let order = [
            "chat-column",
            "chat-divider",
            "walk-column",
            "walk-divider",
            "right",
        ];
        let at: Vec<_> = order.iter().map(|n| bounds(cx, n)).collect();
        assert!(
            (f(at[0].size.width) - chat).abs() <= 1.0,
            "{when}: chat {}",
            f(at[0].size.width)
        );
        assert!(
            (f(at[2].size.width) - walk).abs() <= 1.0,
            "{when}: walk {}",
            f(at[2].size.width)
        );
        for pair in at.windows(2) {
            assert!(
                (f(pair[0].right()) - f(pair[1].left())).abs() <= 1.0,
                "{when}: a gap"
            );
        }
        inside(cx, "walk-column", "contents", when);
        inside(cx, "chat-column", "chat", when);
        inside(cx, "right", "tabs", when);
    };
    check(cx, "as it opens");
    let from = bounds(cx, "chat-divider").center();
    drag(cx, from, point(px(500.0), from.y));
    check(cx, "the chat's divider dragged");
    let chat_now = f(bounds(cx, "chat-column").size.width);
    assert!((chat_now - 500.0).abs() <= 1.0, "{chat_now}");
    let from = bounds(cx, "walk-divider").center();
    drag(cx, from, point(px(1000.0), from.y));
    check(cx, "the walk's divider dragged");
    assert!(
        (f(bounds(cx, "chat-column").size.width) - chat_now).abs() <= 1.0,
        "the chat column kept its width"
    );
    assert!((f(bounds(cx, "walk-divider").left()) - 1000.0).abs() <= 2.0);
}

/// Every shown column and the stages keep their narrowest while the window can hold them;
/// a hidden column takes no room.
#[test]
fn the_columns_keep_their_minimums() {
    let mut layout = hrw_gpui::settings::Layout::default();
    let (chat, walk) = column_widths(&layout, 1600.0);
    assert_eq!(chat, Some(0.30 * 1600.0));
    assert_eq!(walk, Some(0.28 * 1600.0));
    // Both dragged wide: the walk and the stages still get their narrowest.
    layout.walk_split = 0.95;
    layout.chat_split = 0.95;
    let (chat, walk) = column_widths(&layout, 1600.0);
    let (chat, walk) = (chat.unwrap(), walk.unwrap());
    assert_eq!(chat, 1600.0 - 2.0 * (DIVIDER + MIN_PANEL));
    assert_eq!(walk, MIN_PANEL);
    // Hidden, a column is no width at all, and the walk is measured from the left.
    layout.show_chat = false;
    assert_eq!(
        column_widths(&layout, 1000.0),
        (None, Some(left_width(0.95, 1000.0)))
    );
    layout.show_walk = false;
    assert_eq!(column_widths(&layout, 1000.0), (None, None));
}

#[test]
fn both_sides_keep_their_minimum_until_the_window_cannot_fit_them() {
    assert_eq!(left_width(0.0, 1000.0), MIN_PANEL);
    assert_eq!(left_width(1.0, 1000.0), 1000.0 - DIVIDER - MIN_PANEL);
    assert_eq!(left_width(0.5, 100.0), 0.0);
}

/// On a desktop that leaves the frame to the app, the window has a title bar, its three
/// buttons and eight edges to drag; maximized, no edges.
#[test]
fn the_window_draws_its_own_frame_where_the_desktop_does_not() {
    let mut app = app(2);
    let (_, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    assert!(find(cx, "title-bar").is_none(), "no second frame");
    gnome(cx, Tiling::default());
    for name in ["control:minimize", "control:maximize", "control:close"] {
        inside(cx, "title-bar", name, "framed");
    }
    let edges = [
        "edge:top",
        "edge:bottom",
        "edge:left",
        "edge:right",
        "edge:top-left",
        "edge:top-right",
        "edge:bottom-left",
        "edge:bottom-right",
    ];
    for name in edges {
        bounds(cx, name);
    }
    let inner = 1280.0 - 2.0 * MARGIN - 2.0;
    for x in [200.0, 420.0, 700.0] {
        drag_divider_to(cx, x);
        let split = (x - MARGIN - 1.0) / inner;
        check_panels(cx, left_width(split, inner), &format!("framed, to {x}"));
    }
    gnome(cx, Tiling::tiled());
    for name in edges {
        assert!(find(cx, name).is_none(), "maximized, yet `{name}`");
    }
}

#[test]
fn the_close_button_closes_the_window() {
    let mut app = app(3);
    let (_, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    gnome(cx, Tiling::default());
    assert_eq!(cx.windows().len(), 1);
    let close = bounds(cx, "control:close").center();
    cx.simulate_click(close, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0);
}

/// The fonts are real: with GPUI's stand-in, width would be the letter count times one
/// number.
#[test]
fn text_is_measured_with_real_fonts() {
    let mut app = app(4);
    let (_, cx) = window(&mut app);
    resize(cx, 1920.0, 800.0);
    let padding = 16.0;
    let per_letter = |cx: &mut VisualTestContext, name: &str| {
        (f(bounds(cx, &format!("tab:{name}")).size.width) - padding) / name.len() as f32
    };
    let (wide, narrow) = (per_letter(cx, "DAE"), per_letter(cx, "Initialization"));
    assert!(wide > narrow * 1.2, "DAE {wide}, Initialization {narrow}");
}

// ---- A compile ----

/// Each stage's tab opens, its sub-tabs are the report's, and each is clickable and
/// becomes the one shown. Nothing is drawn outside the right side.
#[test]
fn every_stage_opens_with_the_reports_sub_tabs() {
    let mut app = app(5);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    open(&view, "CartesianPendulum", cx);
    assert_eq!(
        view.read_with(cx, |w, _| w.tab()),
        Tab::Stage(StageKind::SolveLowering),
        "a finished compile opens on the furthest stage",
    );
    let page = view
        .read_with(cx, |w, _| w.session.page.clone())
        .expect("the page was built");
    let mut clicked = 0;
    for kind in StageKind::COMPILATION {
        click(cx, &format!("tab:{}", kind.name()));
        assert_eq!(view.read_with(cx, |w, _| w.tab()), Tab::Stage(*kind));
        let offered: Vec<String> = page["tabs"][kind.notebook_key()]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| t["view"].as_str().expect("a slug").to_owned())
            .collect();
        assert_eq!(
            offered.first().map(String::as_str),
            Some("Summary"),
            "{} has a Summary, and it comes first",
            kind.name(),
        );
        assert_eq!(view.read_with(cx, |w, _| w.view(*kind)), "Summary");
        for slug in offered {
            let name = format!("tab:view:{slug}");
            inside(cx, "right", &name, kind.name());
            click(cx, &name);
            assert_eq!(view.read_with(cx, |w, _| w.view(*kind)), slug);
            assert!(
                find(cx, "not-yet").is_none(),
                "{} {slug} is drawn",
                kind.name(),
            );
            if slug == "Tree" {
                inside(cx, "right", "tree", kind.name());
                bounds(cx, "tree-row:1");
            }
            clicked += 1;
        }
    }
    assert!(clicked > 20, "the stages offered {clicked} sub-tabs");
}

/// The Structural summary speaks of *"the ones below"*, so they must be below it.
#[test]
fn the_summary_lists_what_it_speaks_of() {
    let mut app = app(17);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    open(&view, "CartesianPendulum", cx);
    let lines = view.read_with(cx, |w, _| w.summary(StageKind::Structural));
    assert!(lines.iter().any(|l| l.contains("the ones below")));
    click(cx, "tab:Structural");
    inside(cx, "right", "below-summary", "the equations left over");
    // One leads back to the DAE equation it was.
    click(cx, "link:dae-equation:0");
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
        assert_eq!(w.view(StageKind::Dae), "EquationSheet");
        assert_eq!(
            w.lit_lines(),
            [16],
            "the rod's equation, where it is written"
        );
    });
    click(cx, "tab:Parse");
    assert!(find(cx, "below-summary").is_none());
}

/// Parse's Summary without its `update_document` timings: the column in its table and in
/// its Markdown (`hrw::parse_view`). Must-fire: a view with no such column is a failure,
/// so a renamed column cannot make this set aside nothing.
fn set_aside_parse_timings(view: &mut Value) {
    const TIMING: &str = "update_document";
    let stats = view["stats"]
        .as_array_mut()
        .expect("Parse's Summary has its table");
    let before = stats.len();
    stats.retain(|s| s["label"] != TIMING);
    assert_eq!(
        stats.len() + 1,
        before,
        "the timing column is there to set aside"
    );
    let markdown = view["markdown"].as_str().expect("its Markdown").to_owned();
    let mut lines = markdown.lines();
    let head: Vec<&str> = lines.next().unwrap_or_default().split('|').collect();
    let column = head
        .iter()
        .position(|c| c.trim() == TIMING)
        .expect("the column");
    let kept: Vec<String> = markdown
        .lines()
        .map(|line| {
            let cells: Vec<&str> = line.split('|').collect();
            if line.starts_with('|') && cells.len() == head.len() {
                let rest = cells.iter().enumerate().filter(|(i, _)| *i != column);
                rest.map(|(_, c)| *c).collect::<Vec<_>>().join("|")
            } else {
                line.to_owned()
            }
        })
        .collect();
    view["markdown"] = kept.join("\n").into();
}

/// **What the window shows is what the report shows.** The report's own data file, for
/// the same model, against the page the window draws from.
#[test]
fn the_window_and_the_report_show_the_same_compile() {
    for (seed, model) in [(6, "CartesianPendulum"), (7, "BouncingBall")] {
        let mut app = app(seed);
        let (view, cx) = window(&mut app);
        open(&view, model, cx);
        let out =
            std::env::temp_dir().join(format!("hrw-gpui-{}-{model}.html", std::process::id()));
        let Ok(compiled) = Compiled::from_message(compile(model)) else {
            panic!("a compile");
        };
        hrw::compile_report::export_report(
            &compiled.name(),
            &compiled.path.to_string_lossy(),
            None,
            &compiled.stages,
            compiled.sheet.as_ref(),
            &compiled.captures(),
            compiled.construction.as_ref(),
            &compiled.references,
            None,
            Some(out.clone()),
        )
        .expect("the report is written");
        let data = hrw::compile_report::data_path(&out);
        let mut report: Value =
            serde_json::from_str(&std::fs::read_to_string(&data).expect("its data")).expect("JSON");
        let _ = (std::fs::remove_file(&out), std::fs::remove_file(&data));
        let mut page = view.read_with(cx, |w, _| {
            Value::clone(w.session.page.as_ref().expect("a page"))
        });
        // Each writing gets its own identity. And a written page names its file, not its
        // path, so it can be shared (2026-12-23): the JSON beside it keeps the window's
        // `source` as `source_path`.
        assert_eq!(report["source_path"], page["source"], "{model}");
        let file = page["source"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()
            .to_owned();
        assert_eq!(report["source"], file.as_str(), "{model}");
        for data in [&mut report, &mut page] {
            let fields = data.as_object_mut().expect("an object");
            for key in ["report_id", "source", "source_path"] {
                fields.remove(key);
            }
            // The two sides are two compiles of the model, and Parse's Summary times each
            // `update_document` call: a clock reading, which differs between any two runs.
            // Every other fact in it must agree.
            set_aside_parse_timings(&mut fields["parse_view"]);
        }
        let keys = |v: &Value| -> Vec<String> {
            v.as_object().expect("an object").keys().cloned().collect()
        };
        assert_eq!(keys(&page), keys(&report), "{model}");
        for key in keys(&page) {
            assert!(page[&key] == report[&key], "{model}: `{key}` differs");
        }
        for kind in StageKind::COMPILATION {
            let offers_summary = view.read_with(cx, |w, _| {
                w.sub_views(*kind)
                    .iter()
                    .any(|(slug, ..)| slug == "Summary")
            });
            let lines = view.read_with(cx, |w, _| w.summary(*kind));
            assert_eq!(
                offers_summary,
                !lines.is_empty(),
                "{model} {}: a Summary tab has lines to show",
                kind.name(),
            );
        }
    }
}

/// A model that does not compile opens on the last stage that worked, says why the next
/// one did not, and cannot be run.
#[test]
fn a_failed_compile_says_where_and_why() {
    let mut app = app(8);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    open(&view, "MissingComponentClass", cx);
    let failed: Vec<(StageKind, Option<String>)> = view.read_with(cx, |w, _| {
        w.session
            .stages
            .iter()
            .filter(|s| s.outcome == hrw::worker::Outcome::Failed)
            .map(|s| (s.kind, s.note.clone()))
            .collect()
    });
    let [(kind, Some(note))] = failed.as_slice() else {
        panic!("one stage stopped the pipeline, and says why: {failed:?}");
    };
    assert!(!note.is_empty());
    let status = view.read_with(cx, |w, _| w.status());
    assert!(status.contains("stopped at Resolve"), "{status}");
    click(cx, &format!("tab:{}", kind.name()));
    inside(cx, "right", "stage-note", "the reason is on screen");
    // The compiler's own error is under the Summary and beside the tree, and it folds.
    inside(cx, "right", "errors-body", "the error is laid out");
    click(cx, "errors-title");
    assert!(find(cx, "errors-body").is_none());
    click(cx, "errors-title");
    start_simulation(cx);
    assert!(view.read_with(cx, |w, _| w.session.run == Run::None));
}

/// A reader who chose the Log during a compile is left there when it ends.
#[test]
fn the_end_of_a_compile_does_not_take_a_reader_off_the_log() {
    let mut app = app(9);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    let answer = compile("BouncingBall");
    view.update(cx, |w, cx| {
        w.open(Asked::File(test_model("BouncingBall")), cx)
    });
    cx.run_until_parked();
    click(cx, "tab:Log");
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.tab()), Tab::Log);
    inside(cx, "right", "log-body", "the log");
}

/// Every log entry has its rows, in order, and the last is on screen as the log grows.
#[test]
fn every_log_entry_is_in_the_log() {
    let mut app = app(16);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 400.0);
    view.update(cx, |w, cx| {
        w.open(Asked::File(test_model("BouncingBall")), cx);
        for i in 0..200 {
            let entry = LogEntry {
                elapsed_secs: f64::from(i),
                level: LogLevel::Info,
                message: if i == 7 {
                    "two\nlines".to_owned()
                } else {
                    format!("entry {i}")
                },
                depth: 1,
                model: None,
            };
            w.hear_last(FromWorker::Log(entry), cx);
        }
    });
    cx.run_until_parked();
    let rows = view.read_with(cx, |w, _| w.log_text());
    assert_eq!(
        rows.len(),
        201,
        "one row each, and two for the message of two lines"
    );
    assert!(rows[0].ends_with("entry 0") && rows[200].ends_with("entry 199"));
    assert!(rows[7].ends_with("two") && rows[8].trim() == "lines");
    assert_eq!(
        rows[7].find("two"),
        rows[8].find("lines"),
        "the second line sits under the first",
    );
    bounds(cx, "log-row:200");
    assert!(find(cx, "log-row:0").is_none(), "scrolled out of view");
}

/// **One model's results are never shown beside another's.** Opening a second model
/// clears the first at once, and the first's late answer is dropped.
#[test]
fn a_late_answer_for_the_last_model_is_dropped() {
    let mut app = app(10);
    let (view, cx) = window(&mut app);
    open(&view, "BouncingBall", cx);
    let late = compile("BouncingBall");
    view.update(cx, |w, cx| {
        w.open(Asked::File(test_model("CartesianPendulum")), cx);
        assert!(w.session.stages.is_empty() && w.session.page.is_none());
        w.hear_last(late, cx);
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(w.session.compiling, "still waiting for the second model");
        assert!(w.session.page.is_none() && w.session.compiled.is_none());
    });
}

/// **The same model opened again while it compiles is not shown the first compile's
/// result.** The path cannot tell the two compiles apart; the request number does.
#[test]
fn a_model_opened_again_waits_for_its_own_compile() {
    let mut app = app(10);
    let (view, cx) = window(&mut app);
    let answer = compile("BouncingBall");
    let file = test_model("BouncingBall");
    view.update(cx, |w, cx| {
        w.open(Asked::File(file.clone()), cx);
        let first = w.session.sent();
        w.open(Asked::File(file), cx);
        let message = answer.clone();
        w.hear(
            Answer {
                request: first,
                message,
            },
            cx,
        );
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(w.session.compiling, "still waiting for the second compile");
        assert!(w.session.compiled.is_none());
    });
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(!w.session.compiling && w.session.compiled.is_some());
    });
}

/// **A file with several models offers them, and compiles the one chosen** (2026-12-25).
/// Rumoca cannot infer which of `Practice.mo`'s two models is meant (neither is named
/// after the file), so nothing compiles and the chooser asks; choosing `Second` compiles
/// it, and the choice is kept for the file. A file with one model shows no chooser.
#[test]
fn a_file_with_several_models_lets_the_reader_choose() {
    let folder = std::env::temp_dir().join(format!("hrw-gpui-models-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Practice.mo");
    std::fs::write(
        &file,
        "model First\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -x;\nend First;\n\
         model Second\n  Real z(start = 3, fixed = true);\nequation\n  der(z) = -z;\nend Second;\n",
    )
    .unwrap();
    let compile_as = |model: Option<&'static str>| {
        let file = file.clone();
        deep(move || hrw::worker::compile_file_as(&file, model, Vec::new()))
            .expect("no library to load")
    };

    let mut app = app(10);
    let (view, cx) = window(&mut app);
    // One model: nothing to choose.
    open(&view, "BouncingBall", cx);
    assert!(find(cx, "model-chooser").is_none(), "one model, no chooser");

    let answer = compile_as(None);
    view.update(cx, |w, cx| w.open(Asked::File(file.clone()), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(
            w.session.compiled.as_ref().unwrap().model,
            None,
            "ambiguous"
        );
    });
    inside(
        cx,
        "source-name",
        "model-chooser",
        "the chooser sits beside the file's name",
    );
    assert_eq!(
        view.read_with(cx, |w, _| w.model_chooser_label())
            .as_deref(),
        Some("Choose a model"),
        "the chooser asks"
    );
    click(cx, "model-chooser");
    let labels = view.read_with(cx, |w, _| w.model_choice_labels());
    assert_eq!(labels, Some(vec!["First".to_owned(), "Second".to_owned()]));

    click(cx, "model-choice:1");
    view.read_with(cx, |w, _| {
        assert_eq!(
            w.session.chosen_model,
            Some((file.clone(), "Second".to_owned()))
        );
        assert!(w.session.compiling, "the chosen model is compiled");
        assert_eq!(w.model_choice_labels(), None, "the list closed");
    });
    let answer = compile_as(Some("Second"));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(
            w.session.compiled.as_ref().unwrap().model.as_deref(),
            Some("Second")
        );
    });
    assert_eq!(
        view.read_with(cx, |w, _| w.model_chooser_label())
            .as_deref(),
        Some("Second"),
        "the chooser names the model compiled"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

// ---- The tree ----

/// The tree on screen.
fn tree_of(
    view: &Entity<HrwWindow>,
    kind: StageKind,
    cx: &mut VisualTestContext,
) -> Entity<TreeView> {
    view.update(cx, |w, cx| w.tree(kind, cx)).expect("a tree")
}

fn keys_of(tree: &Entity<TreeView>, cx: &mut VisualTestContext) -> Vec<String> {
    tree.read_with(cx, |t, _| t.rows().iter().map(|r| r.key.clone()).collect())
}

/// The first row whose key is `key`.
fn row_of(tree: &Entity<TreeView>, key: &str, cx: &mut VisualTestContext) -> usize {
    keys_of(tree, cx)
        .iter()
        .position(|k| k == key)
        .unwrap_or_else(|| panic!("no row `{key}`"))
}

/// A click opens a branch and closes it again; the arrow keys walk the rows, open, close
/// and step out; and the tree is as it was after a visit to another tab.
#[test]
fn a_tree_opens_by_click_and_by_key() {
    let mut app = app(20);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:Tree");
    let tree = tree_of(&view, StageKind::Dae, cx);
    let shut = keys_of(&tree, cx);
    assert_eq!(shut[0], "DAE", "the root is open: {shut:?}");
    assert!(shut.len() > 2);

    let storage = row_of(&tree, "storage", cx);
    click(cx, &format!("tree-row:{storage}"));
    let opened = keys_of(&tree, cx);
    assert!(opened.len() > shut.len());
    click(cx, &format!("tree-row:{storage}"));
    assert_eq!(keys_of(&tree, cx), shut, "a second click closes it");

    cx.simulate_keystrokes("right");
    assert_eq!(keys_of(&tree, cx), opened, "→ opens the selected row");
    cx.simulate_keystrokes("right down left");
    assert_eq!(keys_of(&tree, cx), opened, "→ ↓ ← end back on the branch");
    cx.simulate_keystrokes("left");
    assert_eq!(keys_of(&tree, cx), shut, "and ← closes it");

    cx.simulate_keystrokes("right");
    click(cx, "tab:Log");
    cx.simulate_keystrokes("ctrl-b");
    cx.run_until_parked();
    assert!(
        find(cx, "chat-column").is_none(),
        "the window's keys still work when the tree that had the focus is gone",
    );
    click(cx, "tab:DAE");
    assert_eq!(keys_of(&tree, cx), opened, "as it was left");
}

/// A row's menu copies it, and leads to the line of the source it came from.
#[test]
fn a_rows_menu_copies_and_leads_to_the_source() {
    let mut app = app(21);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:Tree");
    let tree = tree_of(&view, StageKind::Dae, cx);
    for branch in ["storage", "continuous_equation_operations"] {
        let row = row_of(&tree, branch, cx);
        click(cx, &format!("tree-row:{row}"));
    }
    // The first equation, `der(h) = v`, is on line 8.
    let equation = row_of(&tree, "continuous_equation_operations", cx) + 1;
    let menu_on = |cx: &mut VisualTestContext, row: usize| {
        let at = bounds(cx, &format!("tree-row:{row}")).center();
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        bounds(cx, "row-menu");
    };
    menu_on(cx, equation);
    click(cx, "menu-item:show-source");
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(8));
    inside(cx, "right", "source-body", "the source is shown");
    bounds(cx, "source-line:8");
    assert!(find(cx, "row-menu").is_none(), "the menu closed");
    click(cx, "tab:DAE"); // the tree, as it was left

    menu_on(cx, equation);
    click(cx, "menu-item:copy");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("0 {1}"));

    // A press elsewhere closes it and does nothing else.
    menu_on(cx, equation);
    cx.simulate_click(point(px(1200.0), px(850.0)), Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "row-menu").is_none());
}

/// Only the rows on screen are drawn, however many there are.
#[test]
fn a_large_tree_draws_only_what_is_on_screen() {
    let mut app = app(22);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 700.0);
    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Parse");
    click(cx, "tab:view:Tree");
    let tree = tree_of(&view, StageKind::Parse, cx);
    tree.update(cx, |t, cx| t.open_all(cx));
    cx.run_until_parked();
    let rows = keys_of(&tree, cx).len();
    assert!(rows > 1000, "{rows} rows");
    bounds(cx, "tree-row:0");
    assert!(find(cx, "tree-row:200").is_none(), "drawn below the window");
}

// ---- Asking Claude ----

/// The bridge files of these tests, which are not the ones Claude reads.
fn bridge_file(name: &str) -> Value {
    let path = Path::new(hrw::bridge::BRIDGE_DIR).join(name);
    assert!(
        path.components().any(|c| c.as_os_str() == "test-run"),
        "a test may not write the live {name}",
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect("it was written")).expect("JSON")
}

/// Open a model's DAE tree, with `storage` open.
fn open_dae_tree(view: &Entity<HrwWindow>, cx: &mut VisualTestContext) -> Entity<TreeView> {
    open(view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:Tree");
    tree_of(view, StageKind::Dae, cx)
}

/// **The whole path of a question**: point at a row, type, press Enter. The file Claude
/// reads carries the words, the node pointed at with its value, and the stage; the bar
/// says the same; and the field is empty for the next question.
#[test]
fn a_question_carries_what_is_pointed_at() {
    let mut app = app(23);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let tree = open_dae_tree(&view, cx);
    let row = row_of(&tree, "storage", cx);
    click(cx, &format!("tree-row:{row}"));
    inside(cx, "question-box", "pointing-at", "the bar names the point");
    let target = view.read_with(cx, |w, _| w.pointed_at().map(|p| p.target.clone()));
    assert_eq!(target.as_deref(), Some("storage"));
    assert_eq!(bridge_file("focus.json")["stage"], "Dae");

    click(cx, "field:question");
    cx.simulate_input("why are there two?");
    let field = view.read_with(cx, |w, _| w.question_field());
    let typed = field.read_with(cx, |f, _| f.text().to_owned());
    assert_eq!(typed, "why are there two?");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let asked = asked_file(&view, 1, cx);
    assert_eq!(asked["question"], "why are there two?");
    let context = &asked["context"];
    assert_eq!(context["stage"], "Dae");
    assert_eq!(context["model"], "BouncingBall");
    assert_eq!(context["view"]["stage_view"], "Tree");
    let text = context.to_string();
    assert!(
        text.contains("continuous_equation_operations"),
        "the node's value is there"
    );
    assert_eq!(field.read_with(cx, |f, _| f.text().to_owned()), "");
    // What was pointed at has gone with the question, and Claude's live file says so.
    assert!(view.read_with(cx, |w, _| w.pointed_at().is_none()));
    assert_eq!(bridge_file("focus.json")["kind"], "none");
    assert!(find(cx, "pointing-at").is_none());
    inside(cx, "chat", "turn:1", "the question is in the conversation");
}

/// An empty field asks nothing.
#[test]
fn an_empty_question_is_not_sent() {
    let mut app = app(24);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "field:question");
    cx.simulate_input("   ");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.update(cx, |w, cx| w.look_at_chat(cx));
    assert!(view.read_with(cx, |w, _| w.chat().turns.is_empty() && w.notice().is_none()));
}

/// A stage tab, the whole model, and the debugger's entry each point; × stops pointing,
/// and the file says so.
#[test]
fn each_way_of_pointing_reaches_the_file() {
    let mut app = app(25);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let tree = open_dae_tree(&view, cx);
    assert_eq!(bridge_file("focus.json")["kind"], "stage");

    click(cx, "menu:File");
    click(cx, "menu-item:point-at-model");
    assert_eq!(bridge_file("focus.json")["kind"], "file");

    let row = row_of(&tree, "storage", cx);
    let at = bounds(cx, &format!("tree-row:{row}")).center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:debug");
    assert_eq!(bridge_file("focus.json")["request"], "debug-where-set");
    view.read_with(cx, |w, _| {
        assert!(
            w.notice()
                .is_some_and(|n| n.contains("say \u{201c}debug\u{201d}"))
        );
    });

    click(cx, "button:clear-point");
    assert!(view.read_with(cx, |w, _| w.pointed_at().is_none()));
    assert_eq!(bridge_file("focus.json")["kind"], "none");
    assert!(find(cx, "pointing-at").is_none());
}

/// A point made in one stage is still that stage's after the reader moves on, and
/// survives a recompile; another model drops it.
#[test]
fn a_point_keeps_its_stage_until_another_model_is_opened() {
    let mut app = app(26);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let tree = open_dae_tree(&view, cx);
    let row = row_of(&tree, "storage", cx);
    click(cx, &format!("tree-row:{row}"));
    click(cx, "tab:Log");
    assert_eq!(bridge_file("focus.json")["stage"], "Dae");
    cx.simulate_keystrokes("ctrl-r");
    let again = compile("BouncingBall");
    view.update(cx, |w, cx| w.hear_last(again, cx));
    cx.run_until_parked();
    let target = |w: &HrwWindow| w.pointed_at().map(|p| p.target.clone());
    assert_eq!(
        view.read_with(cx, |w, _| target(w)).as_deref(),
        Some("storage")
    );
    open(&view, "CartesianPendulum", cx);
    assert_eq!(view.read_with(cx, |w, _| target(w)), None);
    // And the file Claude's prompt hook reads says so, or it would go on naming the
    // last model's point.
    assert_eq!(bridge_file("focus.json")["kind"], "none");
}

/// Typing, moving, selecting, cutting and pasting, with letters of several bytes.
#[test]
fn the_text_field_edits_whole_letters() {
    let mut app = app(27);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let field = view.read_with(cx, |w, _| w.question_field());
    let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_owned());
    click(cx, "field:question");
    cx.simulate_input("né λ👍🏽");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(cx), "né λ", "one letter, though it is eight bytes");
    cx.simulate_keystrokes("home right right backspace");
    assert_eq!(text(cx), "n λ");
    cx.simulate_keystrokes("shift-right shift-right ctrl-x");
    assert_eq!(text(cx), "n");
    cx.simulate_keystrokes("ctrl-v ctrl-v");
    assert_eq!(text(cx), "n λ λ");
    cx.simulate_keystrokes("ctrl-a delete");
    assert_eq!(text(cx), "");
    // Text wider than a one-line field scrolls inside it, and the field keeps its size.
    let before = bounds(cx, "field:find");
    click(cx, "field:find");
    cx.simulate_input(&"wide ".repeat(80));
    cx.run_until_parked();
    assert_eq!(bounds(cx, "field:find"), before);
}

/// **The question box grows with its text**, up to a height, and then scrolls to the cursor;
/// ↑ and ↓ go by the lines as drawn, and Shift+Enter starts one without sending.
#[test]
fn the_question_box_wraps_and_grows() {
    let mut app = app(301);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let field = view.read_with(cx, |w, _| w.question_field());
    let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_owned());
    let height = |cx: &mut VisualTestContext| f(bounds(cx, "field:question").size.height);
    click(cx, "field:question");
    let one = height(cx);
    cx.simulate_input("first");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("second");
    cx.run_until_parked();
    assert_eq!(text(cx), "first\nsecond");
    assert!(height(cx) > one + 10.0, "two lines are taller than one");
    cx.simulate_keystrokes("home");
    cx.simulate_keystrokes("down");
    cx.simulate_input("X");
    assert_eq!(text(cx), "first\nXsecond", "down is the line below");
    cx.simulate_keystrokes("up");
    cx.simulate_input("Y");
    assert_eq!(
        text(cx),
        "fYirst\nXsecond",
        "up is the line above, as far along"
    );
    // A click lands on the letter under it, on the line under it.
    let at = bounds(cx, "field:question");
    cx.simulate_click(
        point(at.left() + px(9.0), at.bottom() - px(14.0)),
        Modifiers::default(),
    );
    cx.simulate_input("Z");
    assert_eq!(text(cx), "fYirst\nZXsecond");
    cx.simulate_keystrokes("end");
    cx.simulate_input(&"many words that wrap ".repeat(60));
    cx.run_until_parked();
    let tall = height(cx);
    assert!((100.0..260.0).contains(&tall), "it stops growing: {tall}");
    inside(
        cx,
        "chat-column",
        "field:question",
        "and stays in its column",
    );
}

// ---- Find variable ----

/// A click in the empty box lists every variable: a name need not be known to be found.
/// Typing narrows the list, emptying the box widens it again, and Escape, a choice, a
/// click elsewhere and the x each close it.
#[test]
fn the_box_lists_every_variable_before_anything_is_typed() {
    let mut app = app(46);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    click(cx, "field:find");
    bounds(cx, "name-list"); // with no model, it says that there is nothing to find
    open(&view, "CartesianPendulum", cx);
    cx.simulate_keystrokes("escape");
    assert!(find(cx, "name-list").is_none(), "Escape closes it");

    click(cx, "field:find");
    for name in ["lambda", "x", "y", "vx", "vy"] {
        bounds(cx, &format!("name:{name}"));
    }
    cx.simulate_input("l");
    cx.run_until_parked();
    assert!(find(cx, "name:vx").is_none(), "typing narrows the list");
    cx.simulate_keystrokes("backspace");
    bounds(cx, "name:vx");

    let followed =
        |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.followed().map(str::to_owned));
    click(cx, "name:vx");
    assert_eq!(followed(cx).as_deref(), Some("vx"));
    assert!(find(cx, "name-list").is_none(), "a choice closes it");
    // The box holds the followed name, and still offers the others.
    click(cx, "field:find");
    bounds(cx, "name:lambda");
    click(cx, "tab:DAE");
    assert!(find(cx, "name-list").is_none(), "so does a click elsewhere");
    cx.simulate_keystrokes("ctrl-f");
    bounds(cx, "name:lambda");
    click(cx, "button:find-clear");
    assert_eq!(followed(cx), None);
    assert!(find(cx, "name-list").is_none(), "and clearing the box");
}

/// Typing part of a name lists the names that have it; choosing one follows it, and each
/// tab then counts exactly what the report counts.
#[test]
fn a_followed_variable_is_counted_on_every_tab() {
    let mut app = app(28);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("lam");
    cx.run_until_parked();
    bounds(cx, "name-list");
    assert!(
        find(cx, "name:vx").is_none(),
        "only names with `lam` in them"
    );
    click(cx, "name:lambda");
    assert!(find(cx, "name-list").is_none());
    assert_eq!(
        view.read_with(cx, |w, _| w.followed().map(str::to_owned))
            .as_deref(),
        Some("lambda"),
    );
    let page = view
        .read_with(cx, |w, _| w.session.page.clone())
        .expect("a page");
    let mut counted = 0;
    for kind in StageKind::COMPILATION {
        let in_report = &page["follow"]["mentions"][kind.notebook_key()];
        assert_eq!(
            find(cx, &format!("found:{}", kind.name())).is_some(),
            !in_report.is_null(),
            "{}",
            kind.name(),
        );
        let n = in_report["lambda"].as_array().map_or(0, Vec::len);
        let shown = view.read_with(cx, |w, _| w.session.stage(*kind).is_some());
        assert!(shown);
        counted += n;
    }
    let status = view.read_with(cx, |w, _| w.find_status());
    assert!(
        status.contains(&format!("{counted} in ")),
        "{status}, the report: {counted}"
    );
    bounds(cx, "found:Source");
    modelica(cx);
    inside(
        cx,
        "right",
        "found-in-source",
        "the source says how many it has",
    );
}

/// The arrows visit the source first and then each stage's tree, opening the branches
/// around each mention, and come round to the start.
#[test]
fn the_arrows_visit_every_mention_and_wrap() {
    let mut app = app(29);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    view.update(cx, |w, cx| w.follow(Some("der(h)"), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("f3");
    assert_eq!(
        view.read_with(cx, |w, _| w.source_mark()),
        Some(5),
        "`Real h`, line 5"
    );
    let mut stages = Vec::new();
    for _ in 0..2000 {
        click(cx, "button:find-next");
        let (tab, status) = view.read_with(cx, |w, _| (w.tab(), w.find_status()));
        if status.starts_with("match 1 of") {
            break;
        }
        if let Tab::Stage(kind) = tab
            && stages.last() != Some(&kind)
            && view.read_with(cx, |w, _| w.view(kind)) == "Tree"
        {
            let found = tree_of(&view, kind, cx).read_with(cx, |t, _| t.found_row());
            let row = found.expect("the mention's row is in the tree");
            bounds(cx, &format!("tree-row:{row}"));
            stages.push(kind);
        }
    }
    let in_order = stages.windows(2).all(|pair| {
        let place = |k: StageKind| StageKind::COMPILATION.iter().position(|x| *x == k);
        place(pair[0]) < place(pair[1])
    });
    assert!(in_order && stages.len() > 4, "{stages:?}");
}

/// A name the model does not have is refused in words, and nothing is followed.
#[test]
fn an_unknown_name_is_refused() {
    let mut app = app(30);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "field:find");
    cx.simulate_input("height");
    cx.simulate_keystrokes("enter");
    view.read_with(cx, |w, _| {
        assert!(w.followed().is_none());
        assert!(w.find_status().contains("not a variable of this model"));
    });
}

/// A click on a variable's name in the source follows it, a second click stops; a tree
/// row's menu does the same.
#[test]
fn names_can_be_clicked_to_follow_them() {
    let mut app = app(31);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let tree = open_dae_tree(&view, cx);
    let followed = |view: &Entity<HrwWindow>, cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.followed().map(str::to_owned))
    };
    modelica(cx);
    // `Real h(start…`: the name starts 7 letters in, after the line numbers.
    let line = bounds(cx, "source-line:5");
    let letter = 8.4;
    let at = point(
        line.left() + px(8.0 + 40.0 + 12.0 + 7.5 * letter),
        line.center().y,
    );
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(followed(&view, cx).as_deref(), Some("h"));
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(followed(&view, cx), None);

    click(cx, "tab:DAE");
    tree.update(cx, |t, cx| t.open_all(cx));
    cx.run_until_parked();
    let row = tree.read_with(cx, |t, _| {
        t.rows()
            .iter()
            .position(|r| r.followable)
            .expect("a variable's name")
    });
    tree.update(cx, |t, cx| {
        let path = t.rows()[row].path.clone();
        t.reveal(&path, cx);
    });
    cx.run_until_parked();
    let at = bounds(cx, &format!("tree-row:{row}")).center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:follow");
    assert!(followed(&view, cx).is_some());
}

// ---- The stage views ----

/// A model with connections between its parts, which the compiler needs the library for.
fn compile_with_library(model: &str) -> FromWorker {
    let file = test_model(model);
    deep(move || hrw::worker::compile_file(&file, hrw::msl_roots())).expect("the library")
}

fn open_with_library(view: &Entity<HrwWindow>, model: &str, cx: &mut VisualTestContext) {
    let answer = compile_with_library(model);
    view.update(cx, |w, cx| w.open(Asked::File(test_model(model)), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
}

/// An equation of the DAE shows what it was made from and lights the source line it was
/// written on; the line's number leads back to it; and its flat equation is a click away.
#[test]
fn the_equation_sheet_goes_both_ways() {
    let mut app = app(32);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:EquationSheet");
    inside(cx, "right", "sheet", "the sheet");
    click(cx, "equation:0");
    bounds(cx, "made-from");
    assert_eq!(
        view.read_with(cx, |w, _| w.lit_lines().to_vec()),
        [8],
        "`der(h) = v;`"
    );
    click(cx, "link:flat-equation");
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Flatten));
        assert_eq!(w.view(StageKind::Flatten), "FlatEquations");
    });
    bounds(cx, "flat:0");

    // Its line is named on the Source tab, which opens there; and a line's number leads back.
    click(cx, "tab:DAE");
    inside(
        cx,
        "tab:Source",
        "lit-in-source",
        "the line it was written on",
    );
    click(cx, "tab:Source");
    bounds(cx, "source-line:8");
    assert_eq!(view.read_with(cx, |w, _| w.lit_lines().to_vec()), [8]);
    click(cx, "line-number:9");
    assert_eq!(
        view.read_with(cx, |w, _| w.tab()),
        Tab::Stage(StageKind::Dae)
    );
    assert_eq!(view.read_with(cx, |w, _| w.lit_lines().to_vec()), [9]);
    assert!(find(cx, "made-from").is_none(), "the old selection is gone");

    // A variable's name in the table follows it.
    click(cx, "variable:v");
    let followed = view.read_with(cx, |w, _| w.followed().map(str::to_owned));
    assert_eq!(followed.as_deref(), Some("v"));
}

/// Each group of flat equations is complete: the rows the report lists are the rows here,
/// a part of the tree lights the equations it became, and a `connect` line its sets.
#[test]
fn flattens_equations_light_from_the_tree_and_from_the_source() {
    let mut app = app(33);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 1000.0);
    open_with_library(&view, "RcCircuit", cx);
    click(cx, "tab:Flatten");
    click(cx, "tab:view:FlatEquations");
    inside(cx, "right", "flat-equations", "the view");
    inside(cx, "flat-equations", "parts", "its tree");
    let page = view
        .read_with(cx, |w, _| w.session.page.clone())
        .expect("a page");
    let flatten = &page["flatten_view"];
    let connect = &flatten["connects"][0];
    let line = connect["line"].as_u64().expect("a line");
    modelica(cx);
    click(cx, &format!("line-number:{line}"));
    assert_eq!(
        view.read_with(cx, |w, _| w.lit_lines().to_vec()),
        [line as u32],
    );
    // Clicking one equation of a set lights every `connect` of the set.
    let of_set = flatten["equations"]
        .as_array()
        .and_then(|all| all.iter().find(|e| e["set"] == connect["sets"][0]))
        .expect("an equation of that set");
    click(cx, &format!("flat:{}", of_set["index"]));
    let lit = view.read_with(cx, |w, _| w.lit_lines().to_vec());
    let lines: Vec<u32> = flatten["connects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| {
            let sets = c["sets"].as_array().cloned().unwrap_or_default();
            sets.contains(&of_set["set"])
        })
        .map(|c| c["line"].as_u64().unwrap_or(0) as u32)
        .collect();
    assert_eq!(lit, lines);
    let part = flatten["tree"]["children"][0]["path"]
        .as_str()
        .expect("a part");
    click(cx, &format!("count:{part}"));
    assert!(view.read_with(cx, |w, _| w.lit_lines().is_empty()));
}

/// The instance tree opens, a click shows that instance's card, and Simplify's and Index
/// reduction's sections fold.
#[test]
fn instances_transforms_and_the_search_open() {
    let mut app = app(34);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 1000.0);
    open_with_library(&view, "RcCircuit", cx);
    click(cx, "tab:Instantiate");
    click(cx, "tab:view:Anatomy");
    inside(cx, "right", "instances", "the view");
    let page = view
        .read_with(cx, |w, _| w.session.page.clone())
        .expect("a page");
    assert!(find(cx, "instance:R.p").is_none(), "closed at first");
    click(cx, "open-instance:R");
    click(cx, "instance:R.p");
    inside(cx, "instances", "card", "the card");

    click(cx, "tab:Simplify");
    click(cx, "tab:view:Transforms");
    let heading = page["simplify_view"]["classes"][0]["heading"].as_str();
    let heading = heading.expect("RcCircuit has aliases").to_owned();
    let before = bounds(cx, "transforms");
    click(cx, &format!("fold:{heading}"));
    assert_eq!(bounds(cx, "transforms"), before);

    // A rewritten equation leads back to the DAE equation it was.
    let rewrote = page["simplify_view"]["transforms"]
        .as_array()
        .expect("transforms");
    let one = rewrote
        .iter()
        .find(|t| t["changed"] == true && t["rewritten"].as_array().is_some_and(|r| !r.is_empty()));
    let one = one.expect("Simplify rewrote something in RcCircuit");
    let heading = one["heading"].as_str().expect("a heading");
    resize(cx, 1600.0, 2000.0);
    click(cx, &format!("fold:{heading}"));
    assert!(
        one["rewritten"][0]["dae_owner"].is_u64(),
        "{}",
        one["rewritten"][0]
    );
    click(cx, "link:in-dae:0");
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
        assert_eq!(w.view(StageKind::Dae), "EquationSheet");
    });
    resize(cx, 1600.0, 1000.0);

    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Index reduction");
    assert!(
        find(cx, "search").is_some(),
        "the search is under the Summary"
    );
    bounds(cx, "round:0");
}

/// The matrices: the pointer names the cell it is on, the wheel zooms about it, a double
/// click shows the whole again, and a click points at that equation's row.
#[test]
fn a_matrix_is_explored_with_the_pointer() {
    let mut app = app(35);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Structural");
    click(cx, "tab:view:Incidence");
    let pane = bounds(cx, "picture:incidence");
    inside(cx, "right", "picture:incidence", "the matrix");
    // Five equations: somewhere in the middle of the pane is a cell.
    cx.simulate_mouse_move(pane.center(), None, Modifiers::default());
    cx.run_until_parked();
    assert!(
        find(cx, "pointed-out").is_some(),
        "the pointer says what it is on"
    );
    cx.simulate_click(pane.center(), Modifiers::default());
    cx.run_until_parked();
    let target = view.read_with(cx, |w, _| w.pointed_at().map(|p| p.target.clone()));
    let target = target.expect("something is pointed at");
    assert!(target.starts_with("incidence.rows["), "{target}");
    let page = view
        .read_with(cx, |w, _| w.session.compiled.clone())
        .expect("a compile");
    let row = page.stages.structural.value.as_ref().expect("a report");
    assert!(
        row["incidence"]["rows"][4].is_object(),
        "the address is the report's own"
    );

    click(cx, "tab:Index reduction");
    for slug in ["SpyPlot", "Incidence"] {
        click(cx, &format!("tab:view:{slug}"));
        inside(cx, "right", "matrix", slug);
    }
}

/// ▶ plays to the end and stops there; the buttons step; and what cannot be done is
/// disabled.
#[test]
fn a_replay_plays_and_steps() {
    let mut app = app(36);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Structural");
    click(cx, "tab:view:MatchingAnim");
    let page = view
        .read_with(cx, |w, _| w.session.page.clone())
        .expect("a page");
    let steps = page["replays"]["structural"]["MatchingAnim"]["frames"]
        .as_array()
        .map_or(0, Vec::len);
    assert!(steps > 5);
    let at = |cx: &mut VisualTestContext| {
        view.update(cx, |w, cx| w.replay_position(cx))
            .expect("a replay is on screen")
    };
    assert_eq!(at(cx), (0, steps, false));
    click(cx, "button:back");
    assert_eq!(at(cx).0, 0, "there is nothing before the first step");
    click(cx, "button:step");
    click(cx, "button:step");
    assert_eq!(at(cx).0, 2);
    click(cx, "button:back");
    assert_eq!(at(cx).0, 1);
    click(cx, "button:play");
    assert!(at(cx).2);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let on_the_way = at(cx).0;
    assert!(
        on_the_way > 1 && on_the_way < steps - 1,
        "{on_the_way} of {steps}"
    );
    click(cx, "button:play");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    assert_eq!(at(cx), (on_the_way, steps, false), "paused");
    click(cx, "button:play");
    for _ in 0..steps {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
    }
    assert_eq!(
        at(cx),
        (steps - 1, steps, false),
        "it stops at the last step"
    );
    // Another tab and back: the same step.
    click(cx, "button:back");
    click(cx, "tab:DAE");
    click(cx, "tab:Structural");
    assert_eq!(at(cx).0, steps - 2);
    click(cx, "button:reset");
    assert_eq!(at(cx).0, 0);
}

/// A step's words are drawn whole, and the picture below them stays where it is (Doug,
/// 2026-12-30: a headline of two lines was cut off). In a narrow pane, so that they wrap.
#[test]
fn a_steps_words_are_whole_and_the_picture_stays_put() {
    let mut app = app(38);
    let (view, cx) = window(&mut app);
    resize(cx, 900.0, 900.0);
    let mut heights = Vec::new();
    for (model, slug) in [
        ("CartesianPendulum", "MatchingAnim"),
        ("NonlinearLoop", "TarjanAnim"),
    ] {
        open(&view, model, cx);
        click(cx, "tab:Structural");
        click(cx, &format!("tab:view:{slug}"));
        click(cx, "button:reset");
        let mut place = None;
        for _ in 0..25 {
            for (words, room) in [("headline", "headline-room"), ("progress", "progress-room")] {
                let words = cx.debug_bounds(words).expect("the words");
                let room = cx.debug_bounds(room).expect("their room");
                assert!(
                    words.top() >= room.top() - px(0.5)
                        && words.bottom() <= room.bottom() + px(0.5)
                        && (words.left() - room.left()).abs() < px(0.5),
                    "{slug}: {words:?} in {room:?}"
                );
                heights.push(f32::from(words.size.height) as i32);
            }
            let under = cx.debug_bounds("progress-room").unwrap().bottom();
            assert_eq!(*place.get_or_insert(under), under, "{slug} jumped");
            click(cx, "button:step");
        }
    }
    heights.sort();
    heights.dedup();
    assert!(heights.len() > 2, "some words must wrap: {heights:?}");
}

/// Every kind of replay there is draws each of its steps inside the pane.
#[test]
fn every_replay_draws_every_step() {
    let mut app = app(37);
    let (view, cx) = window(&mut app);
    resize(cx, 1000.0, 800.0);
    let mut drawn = std::collections::BTreeSet::new();
    for model in [
        "RcCircuit",
        "NonlinearLoop",
        "ThresholdCounter",
        "CartesianPendulum",
    ] {
        open_with_library(&view, model, cx);
        let page = view
            .read_with(cx, |w, _| w.session.page.clone())
            .expect("a page");
        for kind in StageKind::COMPILATION {
            let replays = page["replays"][kind.notebook_key()].as_object();
            for (slug, replay) in replays.into_iter().flatten() {
                click(cx, &format!("tab:{}", kind.name()));
                click(cx, &format!("tab:view:{slug}"));
                let steps = replay["frames"].as_array().map_or(0, Vec::len);
                for _ in 1..steps.min(40) {
                    click(cx, "button:step");
                }
                inside(cx, "right", "replay", slug);
                drawn.insert(slug.clone());
            }
        }
    }
    let all = [
        "Animate",
        "Connections",
        "MatchingAnim",
        "PreLowering",
        "TarjanAnim",
        "TearingAnim",
    ];
    assert!(drawn.iter().eq(all), "{drawn:?}");
}

/// Let the window's timers run while something goes on another thread.
fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let started = std::time::Instant::now();
    while !done(cx) {
        assert!(started.elapsed().as_secs() < 120, "still waiting: {what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(25));
        cx.run_until_parked();
    }
}

/// A question asked at a step carries the step and what it says.
#[test]
fn a_question_at_a_step_carries_the_step() {
    let mut app = app(53);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Structural");
    click(cx, "tab:view:MatchingAnim");
    click(cx, "button:step");
    click(cx, "button:step");
    let field = view.read_with(cx, |w, _| w.question_field());
    field.update(cx, |field, cx| field.set_text("why this one?", cx));
    view.update(cx, |w, cx| w.ask(cx));
    let shown = view.read_with(cx, |w, cx| w.shown(cx)).expect("a replay");
    let animation = asked_file(&view, 1, cx)["context"]["view"]["animation"].clone();
    assert_eq!(animation["which"], "matching", "{animation}");
    assert_eq!(animation["frame"], 2);
    assert_eq!(animation["frame_count"], shown.steps);
    let text = animation.to_string();
    let heading = shown.says.expect("a step")["heading"].to_string();
    assert!(text.contains(&heading), "{text}");
    assert!(
        !text.contains("color"),
        "how it is drawn is no part of it: {text}"
    );
}

// ---- Dialogs and settings ----

fn height(cx: &mut VisualTestContext, name: &str) -> f32 {
    f(bounds(cx, name).size.height)
}

/// Every dialog opens from its menu and by its link, fits a window of any size, and is
/// closed by Esc, by its × and by a click beside it.
#[test]
fn every_dialog_opens_fits_and_closes() {
    let mut app = app(60);
    let (view, cx) = window(&mut app);
    for dialog in FloatingWindow::ALL {
        let name = format!("dialog:{}", dialog.slug());
        let menu = match dialog {
            FloatingWindow::Settings | FloatingWindow::OpenLibrary => "menu:File",
            FloatingWindow::UsingHrw | FloatingWindow::About => "menu:Help",
        };
        for (width, height) in [(1280.0, 900.0), (480.0, 360.0)] {
            resize(cx, width, height);
            click(cx, menu);
            click(cx, &format!("menu-item:{}", dialog.slug()));
            assert_eq!(view.read_with(cx, |w, _| w.dialog()), Some(dialog));
            inside(cx, "behind-dialog", &name, "across");
            let (outer, inner) = (bounds(cx, "behind-dialog"), bounds(cx, &name));
            assert!(
                inner.top() >= outer.top() && inner.bottom() <= outer.bottom(),
                "{name}"
            );
            inside(cx, &name, "button:close-dialog", "its close button");
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            assert!(find(cx, &name).is_none(), "{name} is closed by Esc");
        }
        resize(cx, 1280.0, 900.0);
        let link = format!("hrw://window/{}", dialog.slug());
        assert!(view.update(cx, |w, cx| w.follow_link(&link, cx)), "{link}");
        cx.run_until_parked();
        click(cx, "button:close-dialog");
        assert_eq!(view.read_with(cx, |w, _| w.dialog()), None);
        view.update(cx, |w, cx| w.follow_link(&link, cx));
        cx.run_until_parked();
        let corner = bounds(cx, "behind-dialog").origin + point(px(3.0), px(3.0));
        cx.simulate_click(corner, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |w, _| w.dialog()), None, "{name}");
    }
}

/// The text grows and shrinks with its setting, in the window and in its pictures' names,
/// and nothing leaves its panel at either end.
#[test]
fn the_text_size_changes_everywhere() {
    let mut app = app(61);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let normal = height(cx, "tab:DAE");
    cx.simulate_keystrokes("ctrl-= ctrl-= ctrl-= ctrl-= ctrl-=");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.settings().scale), 1.25);
    let larger = height(cx, "tab:DAE");
    assert!(
        (larger / normal - 1.25).abs() < 0.06,
        "{normal} then {larger}"
    );
    check_panels(cx, left_width(OPENING_SPLIT, 1280.0), "larger text");
    cx.simulate_keystrokes("ctrl-0");
    cx.run_until_parked();
    assert_eq!(height(cx, "tab:DAE"), normal);
    for _ in 0..60 {
        cx.simulate_keystrokes("ctrl--");
    }
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.settings().scale), 0.75);
    check_panels(cx, left_width(OPENING_SPLIT, 1280.0), "the smallest text");
    click(cx, "menu:File");
    click(cx, "menu-item:settings");
    click(cx, "button:larger");
    click(cx, "button:normal-size");
    assert_eq!(view.read_with(cx, |w, _| w.settings().scale), 1.0);
}

/// **A page of recorded runs opens in VS Code, not the browser** (Doug, 2026-12-31): a link asks
/// for it at its moment, and the status line says what VS Code answered. A moment the page does
/// not have asks for nothing.
#[test]
fn a_link_to_a_page_asks_vscode_for_it() {
    let bridge = std::env::temp_dir().join(format!("hrw-page-link-{}", std::process::id()));
    std::fs::create_dir_all(&bridge).unwrap();
    let request = bridge.join(hrw::compile_report::OPEN_REQUEST_FILE);
    let mut app = app(62);
    let (view, cx) = window(&mut app);
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };
    view.update(cx, |w, cx| {
        let stand = hrw::walk_writer::Writer::Stand(PathBuf::from("/bin/true"));
        w.use_walk_writer(stand, bridge.clone());
        w.follow_link("hrw://page/examples/cosim/lateness.html#delay/nowhere", cx);
    });
    assert!(notice(cx).contains("no moment"), "{}", notice(cx));
    assert!(!request.exists());
    for (answer, said) in [
        (
            serde_json::json!({ "opened": true }),
            "is open in a VS Code tab",
        ),
        (
            serde_json::json!({ "opened": false, "error": "no such page" }),
            "could not open lateness.html: no such page",
        ),
    ] {
        view.update(cx, |w, cx| {
            w.follow_link("hrw://page/examples/cosim/lateness.html#delay/1300-ms", cx);
        });
        let asked: Value =
            serde_json::from_str(&std::fs::read_to_string(&request).unwrap()).unwrap();
        assert_eq!(asked["version"], 2);
        assert_eq!(asked["place"], "delay/1300-ms");
        let page = asked["page"].as_str().unwrap();
        assert!(page.ends_with("lateness.html"), "{page}");
        let mut ack = answer;
        ack["seq"] = asked["seq"].clone();
        let file = bridge.join(hrw::compile_report::OPEN_ACK_FILE);
        std::fs::write(file, ack.to_string()).unwrap();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
        assert!(notice(cx).contains(said), "{}", notice(cx));
    }
    let _ = std::fs::remove_dir_all(&bridge);
}

/// Libraries are added, left out and loaded; a link closes the dialog, which would cover
/// where it leads.
#[test]
fn libraries_are_added_and_left_out() {
    let mut app = app(62);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    view.update(cx, |w, cx| w.follow_link("hrw://window/settings", cx));
    cx.run_until_parked();
    view.update(cx, |w, cx| {
        assert!(w.dialog().is_some());
        w.follow_link("hrw://load/NoSuchModel", cx);
        assert_eq!(w.session.asked, None);
        assert_eq!(w.dialog(), None);
        w.follow_link("hrw://window/settings", cx);
    });
    cx.run_until_parked();
    click(cx, "field:library");
    cx.simulate_input("/a/library");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let libraries =
        |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.settings().libraries.clone());
    assert_eq!(libraries(cx).last(), Some(&PathBuf::from("/a/library")));
    click(cx, "button:remove-root:0");
    assert_eq!(libraries(cx), [PathBuf::from("/a/library")]);
    click(cx, "button:load-libraries");
    assert!(view.read_with(cx, |w, _| w.session.loading_libraries));
}

/// The library's models are filtered as one types, every match can be scrolled to, and a
/// click compiles one.
#[test]
fn a_library_model_is_found_and_opened() {
    let mut app = app(63);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    click(cx, "menu:File");
    click(cx, "menu-item:open-library");
    bounds(cx, "library-row:0");
    // The filter has the keyboard from the start.
    cx.simulate_input("rotational examples first");
    cx.run_until_parked();
    let (hits, _) = hrw::models::library_matching("rotational examples first");
    assert!(!hits.is_empty() && hits.len() < 20, "{}", hits.len());
    bounds(cx, &format!("library-row:{}", hits.len() - 1));
    assert!(find(cx, &format!("library-row:{}", hits.len())).is_none());
    click(cx, "library-row:0");
    let wanted = Asked::Library(hits[0].name.clone());
    view.read_with(cx, |w, _| {
        assert_eq!(w.session.asked.as_ref(), Some(&wanted));
        assert!(w.session.compiling && w.dialog().is_none());
    });
}

// ---- Links ----

/// A scratch model with the name of one of HRW's own is not what a link opens, and the
/// status line says so.
#[test]
fn a_link_says_when_two_models_have_its_name() {
    let mut app = app(47);
    let (view, cx) = window(&mut app);
    let folder = Path::new(hrw::bridge::SCRATCH_MODEL_DIR);
    assert!(folder.components().any(|c| c.as_os_str() == "test-run"));
    std::fs::create_dir_all(folder).expect("a folder");
    let scratch = folder.join("RcCircuit.mo");
    std::fs::write(&scratch, "model RcCircuit end RcCircuit;").expect("written");
    let said: Vec<_> = ["RcCircuit", "RcCircuit/Dae/Tree", "BouncingBall"]
        .iter()
        .map(|link| {
            let said = follow(&view, &format!("hrw://load/{link}"), cx);
            (said, view.read_with(cx, |w, _| w.session.asked.clone()))
        })
        .collect();
    std::fs::remove_file(&scratch).expect("removed");
    for (notice, asked) in &said[..2] {
        let notice = notice.as_deref().unwrap_or_default();
        assert!(notice.contains("RcCircuit.mo"), "{notice}");
        let Some(Asked::File(file)) = asked else {
            panic!("{asked:?}");
        };
        assert!(file.starts_with(hrw::models::TEST_MODEL_DIR), "{file:?}");
    }
    assert_eq!(said[2].0, None, "only for the name there are two of");
}

/// Follow a link and say what the status line says about it.
fn follow(view: &Entity<HrwWindow>, link: &str, cx: &mut VisualTestContext) -> Option<String> {
    view.update(cx, |w, cx| assert!(w.follow_link(link, cx), "{link}"));
    cx.run_until_parked();
    view.read_with(cx, |w, _| w.notice().map(str::to_owned))
}

/// A link that needs a model says so when there is none; one that is no link is refused.
#[test]
fn a_link_that_cannot_be_followed_says_why() {
    let mut app = app(64);
    let (view, cx) = window(&mut app);
    let notice = follow(&view, "hrw://stage/Dae", cx).expect("a notice");
    assert!(notice.contains("no model loaded"), "{notice}");
    for link in [
        "hrw://nonsense",
        "http://example.org",
        "hrw://stage/Dae/Spy",
        // A lab link said "no longer shown" until the labs were deleted (2026-12-23);
        // now it is no link at all.
        "hrw://lab/matching",
    ] {
        assert!(!view.update(cx, |w, cx| w.follow_link(link, cx)), "{link}");
        assert!(view.read_with(cx, |w, _| w.notice().is_some()), "{link}");
    }
    for (link, says) in [
        ("hrw://notebook/NoSuchNotebook", "no notebook"),
        ("hrw://doc/no/such.md", "no document"),
        ("hrw://src/no/such.rs", "cannot resolve"),
        ("hrw://systemmodeler/NoSuchModel", "model not found"),
        ("hrw://load/NoSuchModel", "not found"),
    ] {
        let notice = follow(&view, link, cx).expect("a notice");
        assert!(notice.contains(says), "{link}: {notice}");
    }
    assert_eq!(view.read_with(cx, |w, _| w.session.asked.clone()), None);
}

/// A link into a model that is not open opens it, and goes to the place when the compile
/// has come; one into the model on screen does not compile it again.
#[test]
fn a_link_waits_for_the_compile_it_needs() {
    let mut app = app(65);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    assert_eq!(follow(&view, "hrw://load/BouncingBall/Dae/Tree", cx), None);
    assert!(view.read_with(cx, |w, _| w.session.compiling));
    let answer = compile("BouncingBall");
    // The compile names the file as the link found it.
    view.update(cx, |w, cx| {
        let asked = w.session.asked.as_ref().expect("a model").id();
        let FromWorker::Compiled { stages, .. } = &answer else {
            panic!("a compile")
        };
        assert!(stages.dae.value.is_some());
        let mut answer = answer;
        if let FromWorker::Compiled { path, .. } = &mut answer {
            *path = asked;
        }
        w.hear_last(answer, cx);
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
        assert_eq!(w.view(StageKind::Dae), "Tree");
    });
    assert_eq!(follow(&view, "hrw://load/BouncingBall/Events", cx), None);
    view.read_with(cx, |w, _| {
        assert!(!w.session.compiling, "it is the model on screen");
        assert_eq!(w.tab(), Tab::Stage(StageKind::Events));
    });
    // A qualified name is a model of the library, and opens as one.
    let model = "Modelica.Blocks.Continuous.PI";
    assert_eq!(follow(&view, &format!("hrw://load/{model}"), cx), None);
    let asked = view.read_with(cx, |w, _| w.session.asked.clone());
    assert_eq!(asked, Some(Asked::Library(model.to_owned())));
}

/// A matrix and a graph keep enough room to be seen in a short window: the pane scrolls.
#[test]
fn a_picture_keeps_its_room_in_a_short_window() {
    let mut app = app(67);
    let (view, cx) = window(&mut app);
    open(&view, "NonlinearLoop", cx);
    click(cx, "tab:Structural");
    for (slug, picture) in [
        ("Incidence", "picture:incidence"),
        ("MatchingAnim", "picture:matching"),
        ("TarjanAnim", "picture:graph"),
    ] {
        resize(cx, 760.0, 520.0);
        click(cx, &format!("tab:view:{slug}"));
        assert!(
            height(cx, picture) >= 175.0,
            "{slug}: {}",
            height(cx, picture)
        );
        resize(cx, 1280.0, 1000.0);
        assert!(
            height(cx, picture) >= 400.0,
            "{slug}: {}",
            height(cx, picture)
        );
    }
}

/// Every kind of place in a model is reached, and one that is not there is said.
#[test]
fn links_reach_places_in_the_model() {
    let mut app = app(66);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    // A node, whichever sub-tab it is written on.
    assert_eq!(follow(&view, "hrw://stage/Dae/node/storage", cx), None);
    let tree = tree_of(&view, StageKind::Dae, cx);
    assert!(tree.read_with(cx, |t, _| t.found_row().is_some()));
    let gone = follow(&view, "hrw://stage/Dae/node/no.such", cx).expect("a notice");
    assert!(gone.contains("no node at"), "{gone}");
    // A step of a replay, counted from 1.
    let step = "hrw://stage/Structural/MatchingAnim/frame/";
    assert_eq!(follow(&view, &format!("{step}4"), cx), None);
    let at = view
        .update(cx, |w, cx| w.replay_position(cx))
        .expect("a replay");
    assert_eq!(at.0, 3);
    let gone = follow(&view, &format!("{step}9999"), cx).expect("a notice");
    assert!(
        gone.contains("no frame 9999") && gone.contains(&at.1.to_string()),
        "{gone}"
    );
    // An equation, on each picture that has them.
    for slug in ["Incidence", "MatchingAnim"] {
        let link = format!("hrw://stage/Structural/{slug}/equation/");
        assert_eq!(follow(&view, &format!("{link}1"), cx), None, "{slug}");
        let gone = follow(&view, &format!("{link}999"), cx).expect("a notice");
        assert!(gone.contains("no equation 999"), "{gone}");
    }
    // A sub-tab this model does not have.
    let gone = follow(&view, "hrw://stage/Structural/TearingAnim", cx).expect("a notice");
    assert!(gone.contains("TearingAnim"), "{gone}");
    // The source, a variable, and a run.
    assert_eq!(follow(&view, "hrw://source/7", cx), None);
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(7));
    assert_eq!(follow(&view, "hrw://follow/vx", cx), None);
    assert_eq!(follow(&view, "hrw://follow/vx", cx), None);
    let followed = view.read_with(cx, |w, _| w.followed().map(str::to_owned));
    assert_eq!(
        followed.as_deref(),
        Some("vx"),
        "a link never stops following"
    );
    let t_end = view.read_with(cx, |w, _| w.session.t_end);
    let refused = follow(&view, "hrw://simulate/500", cx).expect("a notice");
    assert!(refused.contains("between"), "{refused}");
    assert_eq!(view.read_with(cx, |w, _| w.session.t_end), t_end);
    assert_eq!(follow(&view, "hrw://simulate/2.5", cx), None);
    view.read_with(cx, |w, _| {
        assert!(w.session.run == Run::Going && w.session.t_end == 2.5);
        assert_eq!(w.tab(), Tab::Stage(StageKind::Simulation));
    });
}

// ---- The Source tab ----

/// **The Source tab opens on its Summary**, which holds the model's description, links to
/// its line, and ends with a test model's purpose note; *Modelica* holds the text. A stage
/// left for it is as it was.
#[test]
fn the_source_tab_has_a_summary_and_the_text() {
    let mut app = app(70);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    click(cx, "tab:Source");
    inside(cx, "right", "no-summary", "no model is open");
    open(&view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:Tree");
    click(cx, "tab:Source");
    assert!(
        view.read_with(cx, |w, _| w.pointed_at().is_none()),
        "the stage is no longer the subject"
    );
    inside(cx, "right", "note", "the Summary");
    inside(
        cx,
        "right",
        "button:model-walk",
        "asked for where the model is read",
    );
    let text = view.read_with(cx, |w, _| w.source_summary_text().map(str::to_owned));
    let text = text.expect("a Summary");
    assert!(text.starts_with("## BouncingBall"), "{text}");
    let own = std::fs::read_to_string(hrw::models::purpose_file("BouncingBall")).expect("a note");
    assert!(text.ends_with(&own), "{text}");
    let place = view.read_with(cx, |w, cx| w.question_place(cx));
    assert_eq!(place.says, "Source \u{2192} Summary");
    assert_eq!(bridge_file("focus.json")["view"]["source_view"], "Summary");

    let notice = |cx: &mut VisualTestContext, target: &str| {
        view.update(cx, |w, cx| w.follow_note_link(target, cx));
        cx.run_until_parked();
        view.read_with(cx, |w, _| w.notice().map(str::to_owned))
    };
    let gone = notice(cx, "../NoSuchModel/purpose.md").expect("a notice");
    assert!(gone.contains("is not there"), "{gone}");
    assert_eq!(notice(cx, "hrw://source/3"), None);
    inside(
        cx,
        "right",
        "source-line:3",
        "a link to a line shows the text",
    );
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(3));
    // The tab opens on the sub-tab last used, and the stage as it was left.
    click(cx, "tab:DAE");
    assert_eq!(view.read_with(cx, |w, _| w.view(StageKind::Dae)), "Tree");
    click(cx, "tab:Source");
    bounds(cx, "source-line:3");
    // Another model starts at its Summary again, and it is that model's.
    open(&view, "SingleInertia", cx);
    click(cx, "tab:Source");
    let text = view.read_with(cx, |w, _| w.source_summary_text().map(str::to_owned));
    assert!(text.expect("a Summary").starts_with("## SingleInertia"));
}

/// **A model in a project shows its place there, from the project's manifest**
/// (`hrw::project`): the chapters that use it and the figures its runs draw, above
/// the purpose note on the Source tab's Summary. A model the manifest does not list says so, rather
/// than looking like a plain one.
#[test]
fn a_project_model_shows_its_place_in_the_project() {
    let root = std::env::temp_dir().join(format!("hrw-window-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("models")).unwrap();
    for name in ["BouncingBall", "SingleInertia"] {
        std::fs::copy(test_model(name), root.join(format!("models/{name}.mo"))).unwrap();
    }
    std::fs::write(
        root.join(hrw::project::MANIFEST),
        r#"
[project]
name = "A Test Project"
short = "ATP"

[[chapter]]
id = "ch01-the-ball"
number = 1
title = "The ball"

[[model]]
file = "models/BouncingBall.mo"
about = "A ball dropped on a floor"
chapters = ["ch01-the-ball"]

  [[model.drives]]
  page = "ch01-the-ball"
  what = "The opening film"
  data = "pages/data/ball.json"
  written_by = "tools/ball.py"
"#,
    )
    .unwrap();

    let mut app = app(72);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let hear = |view: &Entity<HrwWindow>, file: PathBuf, cx: &mut VisualTestContext| {
        let path = file.clone();
        let answer =
            deep(move || hrw::worker::compile_file(&path, Vec::new())).expect("no library to load");
        view.update(cx, |w, cx| w.open(Asked::File(file), cx));
        view.update(cx, |w, cx| w.hear_last(answer, cx));
        cx.run_until_parked();
    };
    hear(&view, root.join("models/BouncingBall.mo"), cx);
    click(cx, "tab:Source");
    inside(cx, "right", "note", "the project's section is drawn");
    let text = view.read_with(cx, |w, _| w.source_summary_text().map(str::to_owned));
    let text = text.expect("a Summary");
    assert!(text.contains("## In A Test Project (ATP)"), "{text}");
    assert!(text.contains("Chapter 1, The ball"), "{text}");
    assert!(text.contains("\u{201c}The opening film\u{201d}"), "{text}");
    assert!(
        text.contains("hrw-project.toml"),
        "it names where it came from: {text}"
    );
    // The test model's own note follows, since a model named BouncingBall has one.
    let own = std::fs::read_to_string(hrw::models::purpose_file("BouncingBall")).expect("a note");
    assert!(text.ends_with(&own), "{text}");

    hear(&view, root.join("models/SingleInertia.mo"), cx);
    click(cx, "tab:Source");
    let text = view.read_with(cx, |w, _| w.source_summary_text().map(str::to_owned));
    let text = text.expect("an unlisted model still says where it is");
    assert!(
        text.contains("No entry in the project's manifest lists this file"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// **Parse's Summary is a table of every file Parse covered, then the stage's account**
/// (`hrw::parse_view`), drawn from the page's Markdown, with the source links in it.
/// A test model's compile unit is its folder, so the table holds a row for each test model
/// beside it, the opened one first.
#[test]
fn parse_summary_draws_the_table_and_the_account() {
    use hrw_gpui::markdown::Block;
    let mut app = app(73);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:Parse");
    assert_eq!(
        view.read_with(cx, |w, _| w.view(StageKind::Parse)),
        "Summary"
    );
    inside(
        cx,
        "right",
        "note",
        "the Summary's note is drawn in the stage pane",
    );
    let note = view
        .read_with(cx, |w, _| w.parse_summary())
        .expect("Parse's Summary is a note");
    let blocks = note.read_with(cx, |n, _| n.blocks().to_vec());
    let Some(Block::Table(rows)) = blocks.first() else {
        panic!("the Summary opens with the table: {blocks:?}");
    };
    let test_models = std::fs::read_dir(test_model("BouncingBall").parent().unwrap())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "mo")
        })
        .count();
    assert_eq!(rows.len(), 1 + test_models, "a heading and a row per file");
    assert!(
        rows[1][0].text.starts_with("BouncingBall.mo"),
        "the opened file first"
    );
    assert!(!rows[1][0].links.is_empty(), "a file's name opens it");
    let said: String = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Paragraph(r) => Some(r.text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(said.contains("Rumoca's Parse, file by file."), "{said}");
    assert!(said.contains("What Parse did not do."), "{said}");
    // Every source link reads back to a file the window can open.
    let links: Vec<String> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Paragraph(r) => Some(r.links.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(links.len() >= 5, "{links:?}");
    for target in &links {
        let found = view.read_with(cx, |w, _| w.source_link_file(target));
        let (path, _) = found.expect("a file link");
        assert!(path.is_file(), "{target} names no file");
    }
}

/// **Parse's Summary writes a walk of Parse** (Doug, 2026-12-24): its button starts the
/// writer with no run, the walk opens when it has passed the check (a code link included),
/// and the button then opens it and offers to write it again.
#[test]
fn parse_summary_writes_a_walk_of_parse() {
    use hrw::walk_writer::Writer;
    use std::os::unix::fs::PermissionsExt;
    let mut app = app(74);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let scratch = std::env::temp_dir().join(format!("hrw-gpui-stage-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let walk = serde_json::json!({
        "title": "How BouncingBall was parsed",
        "stops": [
            { "stage": "parse", "path": ["classes", "BouncingBall"],
              "text": "One class, made by [[hrw://src/crates/rumoca-phase-parse/src/modelica.par#stored_definition | the grammar's start rule]].",
              "diagram": { "kind": "tree", "path": ["classes", "BouncingBall"], "depth": 1 } },
            { "stage": "parse", "path": [], "text": "The whole tree." },
            { "stage": "parse", "file": "SingleInertia.mo", "path": ["classes", "SingleInertia"],
              "text": "A neighbour, parsed in the same compile." },
        ],
    });
    std::fs::write(scratch.join("walk.json"), walk.to_string()).unwrap();
    let stand = scratch.join("writer.sh");
    std::fs::write(
        &stand,
        format!(
            "#!/bin/sh\ncp \"{}/walk.json\" \"$2/walk.json\"\n",
            scratch.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
    let jobs = scratch.join("bridge");
    view.update(cx, |w, _| {
        w.use_walk_writer(Writer::Stand(stand.clone()), jobs.clone())
    });
    click(cx, "tab:Parse");
    inside(
        cx,
        "right",
        "button:stage-walk",
        "the walk's button on Parse's Summary",
    );
    assert!(
        find(cx, "button:stage-walk-again").is_none(),
        "nothing written yet"
    );
    click(cx, "button:stage-walk");
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };
    assert!(notice(cx).contains("a walk of Parse"), "{}", notice(cx));
    assert_eq!(
        view.read_with(cx, |w, _| w.session.run.clone()),
        Run::None,
        "no run"
    );
    until(cx, "the walk", |cx| {
        view.read_with(cx, |w, _| {
            matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    assert_eq!(walk_stops(&view, cx).len(), 3);
    assert!(notice(cx).contains("not proven"), "{}", notice(cx));
    // The first stop draws its diagram under its text, from the Parse tree.
    click(cx, "button:walk-next");
    inside(
        cx,
        "walk",
        "walk-diagram",
        "the stop's diagram in the walk panel",
    );
    // The third is on a neighbour's tree: Parse's *Compile unit* view opens there.
    click(cx, "button:walk-next");
    click(cx, "button:walk-next");
    assert_eq!(view.read_with(cx, |w, _| w.view(StageKind::Parse)), "Unit");
    assert!(
        find(cx, "walk-diagram").is_none(),
        "no diagram on a stop without one"
    );
    // Written now: the button opens it, and it can be written again.
    click(cx, "tab:Parse");
    click(cx, "tab:view:Summary");
    bounds(cx, "button:stage-walk-again");
    let _ = std::fs::remove_dir_all(&scratch);
}

// ---- Classes ----

/// A row that names a class leads to it and on to the next; a click there is a question
/// about that class; Back goes up, and the stages are one click away.
#[test]
fn a_class_is_gone_to_and_come_back_from() {
    let mut app = app(71);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open_with_library(&view, "RcCircuit", cx);
    click(cx, "tab:Flatten");
    click(cx, "tab:view:Tree");
    let definitions = view.read_with(cx, |w, _| {
        let compiled = w.session.compiled.as_ref().expect("a compile");
        compiled.trees.definitions().clone()
    });
    let arrive = |name: &str, cx: &mut VisualTestContext| {
        let answer = FromWorker::DefTree {
            name: name.to_owned(),
            result: Ok((
                serde_json::json!({ "name": name, "inner": [1, 2] }),
                definitions.clone(),
            )),
        };
        view.update(cx, |w, cx| w.hear_last(answer, cx));
        cx.run_until_parked();
    };
    let trail = |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.class_trail());
    // One nobody asked for, such as the last model's, is not shown.
    arrive("A.B", cx);
    assert!(trail(cx).is_empty());
    for name in ["A.B", "A.C"] {
        view.update(cx, |w, cx| w.go_to_class(name, cx));
        arrive(name, cx);
    }
    assert_eq!(trail(cx), ["A.B", "A.C"]);
    inside(cx, "right", "class-trail", "the trail");
    click(cx, "tree-row:1");
    let target = view.read_with(cx, |w, _| w.pointed_at().map(|p| p.target.clone()));
    assert!(target.is_some_and(|t| t.ends_with("in A.C")));
    let focus = bridge_file("focus.json");
    assert_eq!(focus["model"], "A.C", "{focus}");
    assert_eq!(focus["stage"], "(navigated definition)");
    click(cx, "button:class-back");
    assert_eq!(trail(cx), ["A.B"]);
    view.update(cx, |w, cx| w.go_to_class("No.Such", cx));
    view.update(cx, |w, cx| {
        let result = Err("not found".to_owned());
        w.hear_last(
            FromWorker::DefTree {
                name: "No.Such".to_owned(),
                result,
            },
            cx,
        );
    });
    cx.run_until_parked();
    bounds(cx, "class-error");
    click(cx, "tab:DAE");
    assert!(trail(cx).is_empty() && find(cx, "class-trail").is_none());
}

// ---- What Claude reads and asks ----

/// `view.json` holds what the view on screen is drawn from, and is gone when that view is.
#[test]
fn the_view_on_screen_is_published() {
    let mut app = app(72);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "CartesianPendulum", cx);
    let file = Path::new(hrw::bridge::BRIDGE_DIR).join("view.json");
    for (tab, slug, holds) in [
        ("DAE", "Summary", "summary"),
        ("DAE", "EquationSheet", "groups"),
        ("Structural", "Incidence", "incidence"),
        ("Structural", "MatchingAnim", "frames"),
    ] {
        click(cx, &format!("tab:{tab}"));
        click(cx, &format!("tab:view:{slug}"));
        let published = bridge_file("view.json");
        assert!(
            published["view"]
                .as_str()
                .is_some_and(|v| v.ends_with(slug))
        );
        assert!(
            !published["content"][holds].is_null(),
            "{slug}: {published:.300}"
        );
    }
    click(cx, "tab:view:Tree");
    assert!(!file.exists(), "a tree's stage has a file of its own");
    click(cx, "tab:view:Incidence");
    assert!(file.exists());
    click(cx, "tab:Log");
    assert!(!file.exists());
}

/// Claude asks for a view by its links, once; the window goes there, and the reply says
/// what it followed and what it refused.
#[test]
fn claude_can_show_a_view() {
    let mut app = app(73);
    app.executor().allow_parking();
    let folder = Path::new(hrw::bridge::BRIDGE_DIR).to_owned();
    std::fs::create_dir_all(&folder).expect("a folder");
    let _ = std::fs::remove_file(folder.join("screenshot-result.json"));
    let _ = std::fs::remove_file(folder.join("screenshot-request.json"));
    let (view, cx) = app.add_window_view(|window, cx| HrwWindow::new(None, window, cx));
    resize(cx, 1280.0, 900.0);
    let ask = |seq: u64, follow: Value, cx: &mut VisualTestContext| -> Value {
        // The window tells requests apart by when they were written.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let request = serde_json::json!({ "seq": seq, "why": "a test", "follow": follow });
        std::fs::write(folder.join("screenshot-request.json"), request.to_string())
            .expect("a request");
        until(cx, "the reply", |_| {
            std::fs::read_to_string(folder.join("screenshot-result.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .is_some_and(|reply| reply["seq"] == seq)
        });
        bridge_file("screenshot-result.json")
    };
    let follow = serde_json::json!([
        "hrw://load/BouncingBall/Dae/EquationSheet",
        "hrw://follow/h",
        "hrw://stage/Dae/node/no.such",
    ]);
    let reply = ask(1, follow, cx);
    assert_eq!(
        reply["followed"].as_array().map(Vec::len),
        Some(3),
        "{reply}"
    );
    assert!(
        reply["notice"].to_string().contains("no node at"),
        "{reply}"
    );
    assert!(
        reply["error"].to_string().contains("--example shot"),
        "{reply}"
    );
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
        assert_eq!(w.followed(), Some("h"));
    });
    let reply = ask(2, serde_json::json!(["hrw://window/about", "nonsense"]), cx);
    assert!(reply["error"].to_string().contains("nonsense"), "{reply}");
    assert_eq!(
        view.read_with(cx, |w, _| w.dialog()),
        Some(FloatingWindow::About)
    );

    // The same window opens a class from a tree row, through the compiler's thread.
    view.update(cx, |w, cx| {
        w.follow_link("hrw://load/RcCircuit/Instantiate/Tree", cx);
    });
    until(cx, "the page", |cx| {
        view.read_with(cx, |w, _| w.session.page.is_some())
    });
    let tree = tree_of(&view, StageKind::Instantiate, cx);
    tree.update(cx, |t, cx| t.open_all(cx));
    cx.run_until_parked();
    let class = "Modelica.Electrical.Analog.Basic.Resistor";
    view.update(cx, |w, cx| w.go_to_class(class, cx));
    until(cx, "the class", |cx| {
        view.read_with(cx, |w, _| !w.class_trail().is_empty())
    });
    let rows = view
        .read_with(cx, |w, _| w.class_tree())
        .expect("a tree")
        .read_with(cx, |t, _| t.rows().len());
    assert!(rows > 5, "the class has an inside: {rows} rows");
}

/// The report of the compile on screen is written with its run, and silence from VS Code
/// is said.
#[test]
fn a_report_is_exported_with_its_run() {
    let mut app = app(74);
    app.executor().allow_parking();
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let page = Path::new(hrw::bridge::BRIDGE_DIR).join("reports/BouncingBall.html");
    let _ = std::fs::remove_file(&page);
    click(cx, "menu:File");
    click(cx, "menu-item:export-report");
    view.read_with(cx, |w, _| {
        assert!(w.session.run == Run::Going, "a report carries a run");
        assert!(w.notice().is_some_and(|n| n.contains("when the run ends")));
    });
    assert!(!page.exists());
    let file = test_model("BouncingBall");
    let path = file.clone();
    let result =
        deep(move || compiled_then_simulated(&file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new()));
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };
    until(cx, "the page", |cx| {
        notice(cx).contains("waiting for VS Code")
    });
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(page.with_extension("json")).expect("the page's data"),
    )
    .expect("JSON");
    assert_eq!(data["simulation"]["simulated"], true);
    assert_eq!(
        data["source_panel"]["lines"].as_array().map(Vec::len),
        Some(14)
    );
    until(cx, "no answer", |cx| notice(cx).contains("did not answer"));
    // Asked again, it answers.
    click(cx, "menu:File");
    click(cx, "menu-item:export-report");
    until(cx, "the page", |cx| {
        notice(cx).contains("waiting for VS Code")
    });
    let seq = bridge_file("report-open-request.json")["seq"].clone();
    let reply = serde_json::json!({ "seq": seq, "opened": true });
    std::fs::write(
        Path::new(hrw::bridge::BRIDGE_DIR).join("report-open-ack.json"),
        reply.to_string(),
    )
    .expect("a reply");
    until(cx, "the answer", |cx| {
        notice(cx).contains("is open in VS Code")
    });
}

// ---- Selecting text ----

fn selected(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| Selection::text(cx))
}

fn clipboard(cx: &mut VisualTestContext) -> String {
    let item = cx.read_from_clipboard().and_then(|c| c.text());
    item.unwrap_or_default()
}

/// Text is selected by dragging over it, in the source, the log, a note and a stage's page;
/// Ctrl+C copies exactly that; and a new selection or a click ends the last.
#[test]
fn text_is_selected_and_copied() {
    let mut app = app(80);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let text = std::fs::read_to_string(test_model("BouncingBall")).expect("the source");
    let lines: Vec<&str> = text.lines().collect();
    modelica(cx);
    // From the start of line 2 to the end of line 4, dragged upwards.
    let number = |cx: &mut VisualTestContext, n: u32| bounds(cx, &format!("line-number:{n}"));
    let (second, fourth) = (number(cx, 2), number(cx, 4));
    let end = point(bounds(cx, "right").right() - px(2.0), fourth.center().y);
    let start = point(second.right() + px(13.0), second.center().y);
    drag(cx, end, start);
    let got = selected(cx);
    let mut parts = got.split('\n');
    assert_eq!(parts.next(), Some(lines[1]));
    assert_eq!(parts.next(), Some(lines[2]));
    let last = parts.next().expect("a third line");
    assert!(!last.is_empty() && lines[3].starts_with(last), "{last}");
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    assert_eq!(clipboard(cx), got);
    // A click selects nothing and copies nothing.
    cx.simulate_click(start, Modifiers::default());
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!((selected(cx), clipboard(cx)), (String::new(), got));

    // The other places, each ending the one before.
    click(cx, "tab:DAE");
    let note = bounds(cx, "stage-note");
    let middle = note.center().y;
    drag(
        cx,
        point(note.left() + px(1.0), middle),
        point(note.right() - px(1.0), middle),
    );
    let shown = view.read_with(cx, |w, _| {
        let stage = w.session.stage(StageKind::Dae).expect("a stage");
        stage.note.clone().expect("a note")
    });
    assert!(
        !selected(cx).is_empty() && shown.contains(&selected(cx)),
        "{}",
        selected(cx)
    );
    click(cx, "tab:Log");
    assert_eq!(selected(cx), "", "another tab ends it");
    view.update(cx, |w, cx| {
        let entry = LogEntry {
            level: LogLevel::Info,
            message: "a message of the compiler".to_owned(),
            elapsed_secs: 1.0,
            depth: 0,
            model: None,
        };
        w.hear_last(FromWorker::Log(entry), cx);
    });
    cx.run_until_parked();
    let logged = view.read_with(cx, |w, _| w.log_text());
    let last = logged.len() - 1; // the log opens at its end
    let row = bounds(cx, &format!("log-row:{last}"));
    drag(cx, row.origin + point(px(13.0), px(5.0)), row.center());
    let logged = &logged[last];
    assert!(!selected(cx).is_empty() && logged.contains(&selected(cx)));
    click(cx, "tab:Source");
    click(cx, "tab:view:Summary");
    let note = bounds(cx, "note").origin;
    drag(
        cx,
        note + point(px(14.0), px(30.0)),
        note + point(px(150.0), px(30.0)),
    );
    let words = selected(cx);
    let summary = view.read_with(cx, |w, _| w.source_summary_text().map(str::to_owned));
    let summary = summary.expect("the Summary");
    assert!(!words.is_empty() && summary.contains(&words), "{words}");
    view.update(cx, |w, cx| w.point_at_selection(cx));
    let from = bridge_file("focus.json")["selection"]["from"].to_string();
    assert!(from.contains("Source tab's Summary"), "{from}");
}

/// Dragging over a variable does not follow it; clicking it does.
#[test]
fn the_end_of_a_drag_is_not_a_click() {
    let mut app = app(81);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "NonlinearLoop", cx);
    modelica(cx);
    let number = bounds(cx, "line-number:15"); // `  Real error "…`
    let word = point(number.right() + px(12.0 + 8.4 * 9.0), number.center().y);
    drag(
        cx,
        word - point(px(8.0), px(0.0)),
        word + point(px(8.0), px(0.0)),
    );
    assert!(
        !selected(cx).is_empty() && "error".contains(&selected(cx)),
        "{}",
        selected(cx)
    );
    assert_eq!(
        view.read_with(cx, |w, _| w.followed().map(str::to_owned)),
        None
    );
    cx.simulate_click(word, Modifiers::default());
    cx.run_until_parked();
    let followed = view.read_with(cx, |w, _| w.followed().map(str::to_owned));
    assert_eq!(followed.as_deref(), Some("error"));
}

/// Selected text can be the subject of a question: the file says where it is from, in full,
/// and claims no stage.
#[test]
fn selected_text_is_pointed_at() {
    let mut app = app(82);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    modelica(cx);
    let (from, to) = (bounds(cx, "line-number:1"), bounds(cx, "line-number:5"));
    let start = point(from.right() + px(13.0), from.center().y);
    let end = point(to.right() + px(60.0), to.center().y);
    // With nothing selected there is no menu.
    cx.simulate_mouse_down(start, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "selection-menu").is_none());
    drag(cx, start, end);
    let text = selected(cx);
    cx.simulate_mouse_down(start, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:copy-selection");
    assert_eq!(clipboard(cx), text);
    cx.simulate_mouse_down(start, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:point-at-selection");
    assert!(find(cx, "selection-menu").is_none());
    let focus = bridge_file("focus.json");
    assert_eq!(focus["kind"], "selection", "{focus}");
    assert_eq!(
        focus["selection"]["text"],
        text.as_str(),
        "{}",
        focus["selection"]
    );
    inside(cx, "question-box", "pointing-at", "a long selection");
    view.read_with(cx, |w, _| {
        let point = w.pointed_at().expect("a point");
        assert!(point.stage.is_none() && point.request.is_none());
    });
}

/// `simulation.json` is there exactly while the model on screen has a finished run.
#[test]
fn the_run_is_published_while_it_is_current() {
    let mut app = app(83);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let file = Path::new(hrw::bridge::STAGES_DIR).join("simulation.json");
    assert!(!file.exists());
    run(&view, "BouncingBall", cx);
    let run = bridge_file("stages/simulation.json");
    assert!(run.to_string().contains("\"h\""), "{run:.300}");
    start_simulation(cx);
    assert!(!file.exists(), "a new run is going");
    view.update(cx, |w, cx| {
        let result = Err("stopped".to_owned());
        w.hear_last(
            FromWorker::Simulated {
                path: test_model("BouncingBall"),
                result,
            },
            cx,
        );
    });
    assert!(!file.exists(), "a failed run has no data");
}

// ---- What the window says of a model ----

/// A library model's source is the file that declares it, named, and opened at its line;
/// until it comes, the panel does not say that nothing is open.
#[test]
fn a_library_models_source_is_its_declaring_file() {
    let mut app = app(90);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let model = "Modelica.Blocks.Continuous.FirstOrder";
    view.update(cx, |w, cx| w.open_library_model(model, cx));
    cx.run_until_parked();
    modelica(cx);
    inside(cx, "right", "no-source", "while it compiles");
    assert!(find(cx, "source-line:1").is_none());
    let answer = deep(move || {
        let mut worker = hrw::worker::WorkerState::new();
        worker
            .load_libraries(hrw::msl_roots())
            .expect("the libraries");
        worker.compile_model_by_name(model, &|_| {})
    });
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    let (panel, mark) = view.read_with(cx, |w, _| {
        let Some(Ok(panel)) = w.session.source.clone() else {
            panic!("a source");
        };
        (panel, w.source_mark())
    });
    assert!(
        panel["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("Continuous.mo"))
    );
    let line = mark.expect("the line it is declared on");
    let text = panel["lines"][line as usize - 1].as_str().expect("a line");
    assert!(text.contains("FirstOrder"), "{text}");
    inside(
        cx,
        "right",
        &format!("line-number:{line}"),
        "the declaration is in view",
    );
}

/// Going to a line far down does not move the source sideways, or its numbers would be out
/// of sight.
#[test]
fn going_to_a_line_keeps_the_left_edge() {
    let mut app = app(91);
    let (view, cx) = window(&mut app);
    resize(cx, 900.0, 420.0);
    open(&view, "RcCircuit", cx);
    modelica(cx);
    let before = bounds(cx, "line-number:1").left();
    let last = view.read_with(cx, |w, _| {
        w.session.source_text().expect("text").lines().count()
    });
    view.update(cx, |w, cx| w.show_source_line(last as u32, cx));
    cx.run_until_parked();
    assert!(find(cx, "line-number:1").is_none(), "it scrolled down");
    assert_eq!(bounds(cx, &format!("line-number:{last}")).left(), before);
}

/// **A batch run is started and stopped where a co-simulation is** (Doug, 2026-12-29): by
/// buttons in the Simulation tab's row, not by one beside the tab. *Stop* is offered only
/// while a run goes. A stopped run keeps what it had and says it was stopped, a report that
/// waited for it is not written, and the model can be run again.
#[test]
fn a_batch_run_is_started_and_stopped_on_its_tab() {
    let mut app = app(92);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 900.0);
    open(&view, "BouncingBall", cx);
    assert!(find(cx, "button:run").is_none(), "not in the tab row");
    click(cx, "tab:Simulation");
    inside(
        cx,
        "run-controls",
        "button:run",
        "beside the run's settings",
    );
    inside(cx, "run-controls", "button:run-stop", "beside the start");
    view.read_with(cx, |w, _| assert!(!w.session.can_stop_simulation()));

    click(cx, "button:run");
    view.read_with(cx, |w, _| {
        assert_eq!(w.session.run, Run::Going);
        assert!(w.session.can_stop_simulation());
    });
    view.update(cx, |w, cx| w.export_report(cx));
    click(cx, "button:run-stop");
    view.read_with(cx, |w, _| {
        assert_eq!(w.session.run, Run::Going, "until Rumoca answers");
        assert!(!w.session.can_stop_simulation(), "asked once");
    });
    let whole = deep(|| {
        let file = test_model("BouncingBall");
        compiled_then_simulated(&file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new())
    })
    .expect("it runs");
    let stopped = FromWorker::Simulated {
        path: test_model("BouncingBall"),
        result: Ok(up_to(&whole, 100, RunEnd::Stopped { at: 0.5 })),
    };
    view.update(cx, |w, cx| w.hear_last(stopped, cx));
    cx.run_until_parked();
    click(cx, "tab:view:Plots");
    inside(
        cx,
        "right",
        "plot-termination",
        "it says the run was stopped",
    );
    view.read_with(cx, |w, _| {
        assert!(!w.session.ran_with_current_settings(), "not the whole run");
        assert!(w.session.can_simulate(), "and can be run again");
        assert_ne!(
            w.session.run,
            Run::Going,
            "the waiting report started no run"
        );
    });

    // Stopped before Rumoca began: told as stopped, not as a failure.
    click(cx, "button:run");
    click(cx, "button:run-stop");
    let nothing = FromWorker::Simulated {
        path: test_model("BouncingBall"),
        result: Err(hrw::worker::RUN_STOPPED.to_owned()),
    };
    view.update(cx, |w, cx| w.hear_last(nothing, cx));
    cx.run_until_parked();
    inside(cx, "right", "run-not-yet", "it says the run was stopped");
    assert!(find(cx, "run-error").is_none(), "not a failure");
}

/// The first `rows` samples of a run, ending as `end` says.
fn up_to(whole: &SimData, rows: usize, end: RunEnd) -> SimData {
    let mut part = whole.clone();
    part.times.truncate(rows);
    for values in &mut part.data {
        values.truncate(rows);
    }
    if let Some(roles) = &mut part.trace_roles {
        roles.truncate(rows);
    }
    let last = part.times.last().copied().unwrap_or_default();
    part.solver_steps.retain(|step| step.t <= last);
    if let Some(events) = &mut part.events {
        events.retain(|event| event.time <= last);
    }
    part.end = end;
    part
}

/// **A batch run's plots grow while it goes** (Doug, 2026-12-29), as a co-simulation's do:
/// the run is still going to everything that waits for it, a zoom made meanwhile stays,
/// and its end completes the same plots.
#[test]
fn a_batch_runs_plots_grow_while_it_goes() {
    let mut app = app(95);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 900.0);
    open(&view, "BouncingBall", cx);
    start_simulation(cx);
    let whole = deep(|| {
        let file = test_model("BouncingBall");
        compiled_then_simulated(&file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new())
    })
    .expect("it runs");
    let so_far = |rows: usize| FromWorker::SimulatedSoFar {
        path: test_model("BouncingBall"),
        data: Box::new(up_to(&whole, rows, RunEnd::Going { steps: 0 })),
        held: Default::default(),
    };
    view.update(cx, |w, cx| w.hear_last(so_far(50), cx));
    cx.run_until_parked();
    click(cx, "tab:view:Plots");
    inside(cx, "run-controls", "run-reached", "how far it has got");
    let plots = view.read_with(cx, |w, _| {
        assert_eq!(w.session.run, Run::Going, "until all of it is here");
        assert!(w.session.ran.is_none() && w.session.can_stop_simulation());
        w.plots().expect("plots of the run so far")
    });
    let window = |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.on_screen().1);
    let first = window(cx);
    view.update(cx, |w, cx| w.hear_last(so_far(100), cx));
    cx.run_until_parked();
    assert!(window(cx).1 > first.1, "the plot follows the run's end");

    let end = FromWorker::Simulated {
        path: test_model("BouncingBall"),
        result: Ok(whole.clone()),
    };
    view.update(cx, |w, cx| w.hear_last(end, cx));
    cx.run_until_parked();
    assert_eq!(window(cx).0, first.0);
    assert!(window(cx).1 >= DEFAULT_SIM_T_END, "to the end");
    assert!(find(cx, "run-reached").is_none());
    view.read_with(cx, |w, _| {
        assert_eq!(w.plots(), Some(plots.clone()), "the same plots, grown");
        assert!(w.session.so_far.is_none() && w.session.ran.is_some());
    });
}

/// **The plots can show only a run's last seconds, sliding along with it** (Doug,
/// 2026-12-29). A zoom pauses it, a click resumes it, and the next run starts with the choice.
#[test]
fn the_plots_can_slide_along_with_a_run() {
    let mut app = app(331);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 900.0);
    open(&view, "BouncingBall", cx);
    start_simulation(cx);
    let whole = deep(|| {
        let file = test_model("BouncingBall");
        compiled_then_simulated(&file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new())
    })
    .expect("it runs");
    let so_far = |rows: usize| FromWorker::SimulatedSoFar {
        path: test_model("BouncingBall"),
        data: Box::new(up_to(&whole, rows, RunEnd::Going { steps: 0 })),
        held: Default::default(),
    };
    let grow = |rows: usize, cx: &mut VisualTestContext| {
        view.update(cx, |w, cx| w.hear_last(so_far(rows), cx));
        cx.run_until_parked();
    };
    grow(100, cx);
    click(cx, "tab:view:Plots");
    inside(cx, "plots-page", "plot-show", "whole run, or its end");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let spans = |cx: &mut VisualTestContext| {
        plots.read_with(cx, |p, _| (p.on_screen().1, p.full_span(), p.following()))
    };
    click(cx, "field:plot-showing");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("0.1");
    cx.run_until_parked();
    let slid = |cx: &mut VisualTestContext| {
        let (x, full, following) = spans(cx);
        assert_eq!(x, (full.1 - 0.1, full.1), "the run's last 0.1 s");
        assert!(following);
        x
    };
    let first = slid(cx);
    grow(150, cx);
    assert!(slid(cx).0 > first.0, "it slides");

    let at = find(cx, "plot:trajectories").expect("the plot").center();
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(40.0))),
        ..Default::default()
    });
    cx.run_until_parked();
    let (held, _, following) = spans(cx);
    assert!(!following);
    inside(cx, "plots-page", "plot-show-note", "it says it is paused");
    grow(200, cx);
    assert_eq!(spans(cx).0, held, "it stays where the reader put it");
    click(cx, "plot-last");
    slid(cx);
    click(cx, "plot-whole");
    let (x, full, _) = spans(cx);
    assert_eq!(x, full, "nothing was thrown away");
    click(cx, "plot-last");

    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::Simulated {
                path: test_model("BouncingBall"),
                result: Ok(whole.clone()),
            },
            cx,
        )
    });
    cx.run_until_parked();
    slid(cx);
}

/// A stage that reported a problem the compiler went on from is not the one it stopped at,
/// and a compile that stopped at a flagged stage opens there.
#[test]
fn a_flag_is_not_a_stop() {
    let mut app = app(93);
    let (view, cx) = window(&mut app);
    open(&view, "CartesianPendulum", cx);
    view.read_with(cx, |w, _| {
        use hrw::worker::Outcome;
        let structural = w.session.stage(StageKind::Structural).expect("a stage");
        assert_eq!(structural.outcome, Outcome::Flagged);
        assert_eq!(w.session.stopped_at(), None);
        assert!(w.status().contains("compiled"), "{}", w.status());
    });
    open(&view, "DimensionMismatch", cx);
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Typecheck), "{}", w.status());
    });
}

/// A point at something the edited model no longer has is dropped, and said; one whose
/// stage is being compiled again stays, and a question about it is kept in the field.
#[test]
fn a_point_that_is_gone_is_dropped_out_loud() {
    let mut app = app(94);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    assert_eq!(follow(&view, "hrw://stage/Parse/node/classes", cx), None);
    let tree = tree_of(&view, StageKind::Parse, cx);
    let path = hrw::bridge::parse_path("classes.BouncingBall").expect("a path");
    tree.update(cx, |t, cx| t.reveal(&path, cx));
    cx.run_until_parked();
    let row = tree.read_with(cx, |t, _| t.found_row()).expect("the class");
    click(cx, &format!("tree-row:{row}"));
    let target = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.pointed_at().map(|p| p.target.clone()))
    };
    assert_eq!(target(cx).as_deref(), Some("classes.BouncingBall"));
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    assert_eq!(target(cx).as_deref(), Some("classes.BouncingBall"));
    let field = view.read_with(cx, |w, _| w.question_field());
    field.update(cx, |field, cx| field.set_text("what is it?", cx));
    view.update(cx, |w, cx| w.ask(cx));
    assert_eq!(
        field.read_with(cx, |f, _| f.text().to_owned()),
        "what is it?"
    );
    let notice = view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned());
    assert!(notice.contains("Question not sent"), "{notice}");
    // The file now holds another model.
    let mut answer = compile("NonlinearLoop");
    if let FromWorker::Compiled { path, .. } = &mut answer {
        *path = test_model("BouncingBall");
    }
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    assert_eq!(target(cx), None);
    let notice = view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned());
    assert!(notice.contains("point dropped"), "{notice}");
    assert_eq!(
        bridge_file("focus.json")["kind"],
        "none",
        "the file drops it too"
    );
}

/// A class's rows are not given what is known of the model: no variable to follow, and no
/// line of the model's source.
#[test]
fn a_classs_rows_claim_nothing_of_the_model() {
    let mut app = app(95);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    view.update(cx, |w, cx| {
        w.go_to_class("A.B", cx);
        // `h` is a variable of the model.
        let result = Ok((serde_json::json!({ "name": "h" }), Default::default()));
        w.hear_last(
            FromWorker::DefTree {
                name: "A.B".to_owned(),
                result,
            },
            cx,
        );
    });
    cx.run_until_parked();
    let row = bounds(cx, "tree-row:1").center();
    cx.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    bounds(cx, "menu-item:point-at");
    for entry in ["follow", "show-source", "go-to"] {
        assert!(find(cx, &format!("menu-item:{entry}")).is_none(), "{entry}");
    }
}

/// The file the desktop's chooser answers with is opened; cancelling opens nothing.
#[test]
fn the_chosen_file_is_opened() {
    let mut app = app(96);
    let (view, cx) = window(&mut app);
    cx.simulate_keystrokes("ctrl-o");
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|asked| {
        assert!(asked.files && !asked.multiple);
        None
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.session.asked.clone()), None);
    cx.simulate_keystrokes("ctrl-o");
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec![test_model("BouncingBall")]));
    cx.run_until_parked();
    let asked = view.read_with(cx, |w, _| w.session.asked.clone());
    assert_eq!(asked, Some(Asked::File(test_model("BouncingBall"))));
}

/// A question waits in its file until it is read: a click after it changes what is pointed
/// at, and not the question. The sub-tab on screen is in the files that describe it.
#[test]
fn a_later_click_does_not_change_the_question() {
    let mut app = app(97);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let field = view.read_with(cx, |w, _| w.question_field());
    field.update(cx, |field, cx| field.set_text("why two?", cx));
    view.update(cx, |w, cx| w.ask(cx));
    let asked = asked_file(&view, 1, cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:EquationSheet");
    assert_eq!(asked_file(&view, 1, cx), asked);
    assert_eq!(bridge_file("focus.json")["stage"], "Dae");
    let shown = view.read_with(cx, |w, _| w.snapshot());
    assert_eq!(shown["stage_tab"], "DAE");
    assert_eq!(shown["sub_view"], "EquationSheet");
    assert_eq!(shown["view_published"], "Dae/EquationSheet");
}

/// A followed variable that belongs to a component says the component's class, which leads
/// to it.
#[test]
fn a_variables_class_is_one_click_away() {
    let mut app = app(98);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open_with_library(&view, "RcCircuit", cx);
    let (name, class) = view.read_with(cx, |w, _| {
        let compiled = w.session.compiled.as_ref().expect("a compile");
        let names = compiled.followable();
        let classes = compiled.trees.declaring_classes();
        let of = |n: &String| classes.get(n).map(|c| (n.clone(), c.clone()));
        names.iter().find_map(of).expect("a component's variable")
    });
    view.update(cx, |w, cx| w.follow(Some(&name), cx));
    cx.run_until_parked();
    click(cx, "link:declaring-class");
    view.update(cx, |w, cx| {
        let result = Ok((serde_json::json!({ "name": class }), Default::default()));
        w.hear_last(
            FromWorker::DefTree {
                name: class.clone(),
                result,
            },
            cx,
        );
        assert_eq!(w.class_trail(), [class]);
    });
}

// ---- A run ----

/// ▶ runs the model and opens on the run's Summary, as every stage does; Plots is one
/// tab away, and every plot has room.
#[test]
fn a_run_shows_its_plots() {
    let mut app = app(11);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Simulation));
        assert_eq!(w.view(StageKind::Simulation), "Summary");
    });
    assert!(find(cx, "plot:trajectories").is_none());
    click(cx, "tab:view:Plots");
    for plot in ["plot:trajectories", "plot:step-size", "plot:order"] {
        let drawn = bounds(cx, plot);
        assert!(f(drawn.size.height) > 60.0, "{plot} has room: {drawn:?}");
        inside(cx, "right", plot, "the run");
        assert!(
            f(drawn.bottom()) <= f(bounds(cx, "status").top()) + 0.5,
            "{plot} ends above the status line",
        );
    }
    // The readout appears beside the pointer, and not before it arrives.
    assert!(find(cx, "plot-readout").is_none());
    let middle = bounds(cx, "plot:step-size").center();
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "plot-readout").is_some(), "a step is named");
    assert!(
        find(cx, "plot-termination").is_none(),
        "a run that went to its stop time says nothing of a terminate"
    );
}

/// **A run the model ended with `terminate()` says so above the plots**, so curves that
/// stop short of the stop time are not read as missing data (Doug, 2026-12-17: a 300 s
/// run scrolled to an empty plot). The record is Rumoca's; that it reaches `SimData` from
/// a real run is `hrw`'s `a_terminate_in_the_model_is_carried_from_the_run`. Here it is
/// set on a real BouncingBall run, because no curated test model terminates.
#[test]
fn a_terminated_run_says_so_above_its_plots() {
    let mut app = app(11);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    start_simulation(cx);
    let file = test_model("BouncingBall");
    let path = file.clone();
    let result =
        deep(move || compiled_then_simulated(&file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new()))
            .map(|mut data| {
                data.termination = Some(hrw::worker::SimTermination {
                    time: 0.75,
                    message: "the ball came to rest".to_owned(),
                });
                data
            });
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
    click(cx, "tab:view:Plots");
    inside(cx, "right", "plot-termination", "the run's end is said");
    assert!(
        f(bounds(cx, "plot-termination").bottom()) <= f(bounds(cx, "plot:trajectories").top()),
        "above the plots"
    );
}

/// In a window too short for all three plots they keep a readable height, and the wheel
/// scrolls the page to the last of them. Over a plot the wheel zooms instead.
#[test]
fn a_short_window_scrolls_to_the_last_plot() {
    let mut app = app(18);
    let (view, cx) = window(&mut app);
    resize(cx, 760.0, 500.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    click(cx, "tab:view:Plots");
    let page = bounds(cx, "plots-page");
    let before = bounds(cx, "plot:order");
    assert!(before.bottom() > page.bottom(), "this window is too short");
    assert!(f(bounds(cx, "plot:trajectories").size.height) >= 175.0);
    let wheel = |cx: &mut VisualTestContext, at| {
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-2000.0))),
            ..Default::default()
        });
        cx.run_until_parked();
    };
    // The left edge of the page is heading and margin, not plot.
    wheel(cx, point(page.left() + px(4.0), page.top() + px(4.0)));
    let after = bounds(cx, "plot:order");
    assert!(
        f(after.bottom()) <= f(page.bottom()) + 0.5,
        "scrolled to {after:?} in {page:?}",
    );
    wheel(cx, after.center());
    assert_eq!(
        bounds(cx, "plot:order"),
        after,
        "over a plot it does not scroll"
    );
}

/// A run that fails says why, where the plots would be.
#[test]
fn a_failed_run_says_why() {
    let mut app = app(12);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    start_simulation(cx);
    let path = test_model("BouncingBall");
    view.update(cx, |w, cx| {
        let result = Err("the solver gave up".to_owned());
        w.hear_last(FromWorker::Simulated { path, result }, cx);
    });
    cx.run_until_parked();
    inside(cx, "right", "run-error", "the reason");
    click(cx, "tab:view:Plots");
    inside(cx, "right", "run-error", "in place of the plots too");
}

/// **The Simulation tab has its sub-tabs before a run, as the other tabs have theirs**
/// (Doug, 2026-12-29), so nothing moves when a run starts, and a view chosen before the run
/// is the one it is watched in.
#[test]
fn the_simulation_tab_keeps_its_shape_when_a_run_starts() {
    let mut app = app(332);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:Simulation");
    let chosen =
        |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.view(StageKind::Simulation));
    assert_eq!(chosen(cx), "Summary");
    inside(cx, "right", "tab:view:Summary", "before any run");
    let before = bounds(cx, "run-controls");
    click(cx, "tab:view:Plots");
    assert_eq!(bounds(cx, "run-controls"), before, "under both sub-tabs");
    run(&view, "BouncingBall", cx);
    assert_eq!(chosen(cx), "Plots");
    inside(
        cx,
        "right",
        "plots-page",
        "the run is drawn where it was awaited",
    );
    assert_eq!(bounds(cx, "run-controls").origin, before.origin);
}

// ---- A walk-through ----

/// A walk's file, written where a test can open it.
fn walk_file(name: &str, walk: Value) -> PathBuf {
    let file = std::env::temp_dir().join(format!("hrw-gpui-{}-{name}.json", std::process::id()));
    std::fs::write(&file, walk.to_string()).expect("the walk is written");
    file
}

fn walk_stops(view: &Entity<HrwWindow>, cx: &mut VisualTestContext) -> Vec<CheckedStop> {
    view.read_with(cx, |w, _| match w.walk_state() {
        Some((WalkState::Ready(stops), _)) => stops.clone(),
        other => panic!("the walk is not ready: {other:?}"),
    })
}

/// **A stop's film plays in the window**: it stands on its last frame, starts again from the
/// first when played, goes on by itself to the end and stops there; a drag on its slider
/// moves it; and the next stop drops it. Must-fire: before ▶ there is no film, and each
/// check finds the film at another frame.
#[test]
fn a_walks_film_plays_and_scrubs() {
    let mut app = app(43);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 2000.0);
    open(&view, "BouncingBall", cx);
    let file = walk_file(
        "film",
        serde_json::json!({
            "title": "A bounce, close up",
            "stops": [
                { "stage": "simulation", "plot": { "show": ["h"] }, "text": "One event.",
                  "figure": { "kind": "event", "event": 1 } },
                { "stage": "dae", "text": "No figure here." }
            ]
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file.clone(), cx));
    cx.run_until_parked();
    let path = test_model("BouncingBall");
    let run_file = path.clone();
    let result = deep(move || {
        compiled_then_simulated(&run_file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new())
    });
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
    show_walk_column(&view, cx);
    assert!(
        find(cx, "walk-figure").is_none(),
        "no stop is on screen yet"
    );
    click(cx, "button:walk-next");
    find(cx, "walk-figure").expect("the stop's film");
    let film = view
        .read_with(cx, |w, _| w.walk_film())
        .expect("the stop has a film");
    let at = |cx: &mut VisualTestContext| film.read_with(cx, |f, _| f.cursor());
    let last = at(cx);
    assert!(last > 10, "a film, not a picture: {last}");
    click(cx, "button:film-play");
    assert_eq!(at(cx), 0, "from the end it starts again");
    // Far longer than the film: every frame's own wait passes.
    for _ in 0..=last {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(30));
        cx.run_until_parked();
    }
    assert_eq!(at(cx), last, "it played to the end");
    assert!(!film.read_with(cx, |f, _| f.is_playing()), "and stopped");
    let track = bounds(cx, "slider:film-scrub");
    cx.simulate_click(track.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    let middle = at(cx);
    assert!(middle > 0 && middle < last, "{middle} of {last}");
    click(cx, "button:walk-next");
    assert!(find(cx, "walk-figure").is_none(), "this stop has no figure");
    let _ = std::fs::remove_file(file);
}

/// **An open walk redraws from its draft** (Doug, 2026-12-27): the stop on screen changes where
/// it is being read, the paragraph the edit wrote is marked and the others are not; an edit
/// that does not check leaves the last good version up and says why; a stop put before the
/// one on screen does not move the reader off it; and with the draft gone the published walk
/// is back. Must-fire: before the draft there is no draft line and nothing is marked.
#[test]
fn an_open_walk_redraws_from_its_draft() {
    let mut app = app(44);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let bridge = std::env::temp_dir().join(format!("hrw-gpui-draft-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bridge);
    let (store, job) = (
        bridge.join("store/Ball-1"),
        bridge.join("walks/written/Ball-1"),
    );
    for folder in [&store, &job] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let stop = |name: &str, text: &str| serde_json::json!({ "stage": "flatten", "path": ["variables", name], "text": text });
    let walk = |stops: Vec<Value>| serde_json::json!({ "title": "Ball", "stops": stops });
    let published = store.join("walk.json");
    let write = |file: &std::path::Path, walk: Value| std::fs::write(file, walk.to_string());
    write(
        &published,
        walk(vec![
            stop("h", "The height.\n\nIt falls."),
            stop("v", "The speed."),
        ]),
    )
    .unwrap();
    let stand = hrw::walk_writer::Writer::Stand(PathBuf::from("/bin/true"));
    view.update(cx, |w, cx| {
        w.use_walk_writer(stand, bridge.clone());
        w.watch_walk_file(cx);
        w.open_walk(published.clone(), cx);
    });
    cx.run_until_parked();
    show_walk_column(&view, cx);
    click(cx, "button:walk-next");
    // Two looks agree before an edit is taken in; a third is to spare.
    let look = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(300));
            cx.run_until_parked();
        }
    };
    let at = |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.walk_state().unwrap().1);
    let marked = |cx: &mut VisualTestContext| {
        let note = view.read_with(cx, |w, _| w.walk_prose_note().expect("the stop's prose"));
        note.read_with(cx, |n, _| n.changed().to_vec())
    };
    look(cx);
    assert!(find(cx, "walk-draft").is_none(), "no draft yet");
    assert!(marked(cx).is_empty() && find(cx, "changed").is_none());

    // The second paragraph edited: the stop on screen has it, marked, and stays the stop.
    let draft = job.join(hrw::walk_writer::DRAFT);
    let edited = stop("h", "The height.\n\nIt falls, and faster.");
    write(&draft, walk(vec![edited.clone(), stop("v", "The speed.")])).unwrap();
    look(cx);
    assert!(walk_stops(&view, cx)[0].prose().contains("and faster"));
    assert_eq!((at(cx), marked(cx)), (Some(0), vec![1]));
    inside(cx, "walk", "walk-draft", "it says it is a draft");
    // Inside what scrolls, which cuts off anything drawn outside it.
    inside(
        cx,
        "walk-prose",
        "changed",
        "the bar beside the new paragraph",
    );

    // An edit that does not check: said, and the last good version stays.
    write(&draft, walk(vec![stop("nowhere", "Wrong.")])).unwrap();
    look(cx);
    inside(cx, "walk", "walk-edit-refused", "why it is not shown");
    assert!(walk_stops(&view, cx)[0].prose().contains("and faster"));

    // A stop put before it: the reader stays at the same stop, now the second.
    let first = stop("e", "The bounce.");
    write(&draft, walk(vec![first, edited, stop("v", "The speed.")])).unwrap();
    look(cx);
    assert!(find(cx, "walk-edit-refused").is_none(), "it checks again");
    assert_eq!((at(cx), walk_stops(&view, cx).len()), (Some(1), 3));
    assert!(marked(cx).is_empty(), "this edit did not touch it");

    // The draft gone, the published walk is what is open.
    std::fs::remove_file(&draft).unwrap();
    look(cx);
    assert_eq!(walk_stops(&view, cx).len(), 2);
    assert!(!walk_stops(&view, cx)[0].prose().contains("and faster"));
    let _ = std::fs::remove_dir_all(&bridge);
}

/// **A walk-through in the window** (Doug, 2026-12-17: the report's narration, in GPUI).
/// A walk that reads the run starts one; once it ends the walk is checked against it; ▶
/// opens a plot stop with only its curves over its window, then a stop in a stage's tree;
/// a source link in the prose lights its line. Must-fire: before ▶ nothing is set up, and
/// each stop changes what is on screen.
#[test]
fn a_walk_steps_through_its_stops() {
    let mut app = app(41);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let file = walk_file(
        "bounce",
        serde_json::json!({
            "title": "One bounce",
            "question": "What happens at the floor?",
            "stops": [
                { "stage": "simulation",
                  "plot": { "show": ["v"], "from": "first(h <= 0) - 0.1", "to": "first(h <= 0) + 0.1" },
                  "text": "**The bounce** at t = {{event(1):.3}} s, at BDF order {{at(solver.order, event(1))}}.",
                  "why": "It is [[src: reinit(v, -e * pre(v))]], for [[hrw://stage/Flatten/node/variables.h | the height]]." },
                { "stage": "flatten", "path": ["variables", "h"], "text": "The height." },
            ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |w, _| w.session.run == Run::Going),
        "a walk that reads the run starts one"
    );
    inside(cx, "walk-column", "walk", "the walk, in its own column");
    // With the chat hidden, it stays there (Doug, 2026-12-24: three columns).
    cx.simulate_keystrokes("ctrl-b");
    inside(cx, "walk-column", "walk", "the walk, with the chat hidden");
    cx.simulate_keystrokes("ctrl-b");
    let path = test_model("BouncingBall");
    let run_file = path.clone();
    let result = deep(move || {
        compiled_then_simulated(&run_file, "BouncingBall", DEFAULT_SIM_T_END, Vec::new())
    });
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
    let stops = walk_stops(&view, cx);
    assert_eq!(stops.len(), 2);
    assert!(find(cx, "walk-place").is_none(), "the question comes first");
    // The window's run names the root each event crossed, as the report's does.
    let run = view.read_with(cx, |w, _| match &w.session.run {
        Run::Done(run) => run.clone(),
        other => panic!("no run: {other:?}"),
    });
    assert_eq!(run["events"][0]["cause"], "StateEvent");
    assert_eq!(run["events"][0]["roots"][0]["text"], "h <= 0");
    assert!(
        stops[0].prose().contains("BDF order 1."),
        "{}",
        stops[0].prose()
    );

    click(cx, "button:walk-next");
    let plot = stops[0].plot.clone().expect("a plot stop");
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Simulation));
        assert_eq!(w.view(StageKind::Simulation), "Plots");
        assert_eq!(w.walk_state().map(|s| s.1), Some(Some(0)));
    });
    inside(cx, "right", "plot:trajectories", "the stop's plots");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let (shown, x, _) = plots.read_with(cx, |p, _| p.on_screen());
    assert_eq!(shown, ["v"]);
    assert_eq!(x, (plot.from, plot.to));
    // Where the stop is, under its own heading (Doug, 2026-12-23).
    inside(cx, "walk", "walk-place", "where the stop is");
    assert!(
        f(bounds(cx, "walk-layer-place").bottom()) <= f(bounds(cx, "walk-place").top()) + 0.5,
        "the place sits under its heading"
    );
    // The Why continues Rumoca's account: inside its section, under its text, level with
    // it, with no heading of its own (Doug, 2026-12-23).
    inside(
        cx,
        "walk-rumoca",
        "walk-why",
        "the Why, within Rumoca's account",
    );
    assert_eq!(
        f(bounds(cx, "walk-why").left()),
        f(bounds(cx, "walk-layer-rumoca").left()),
        "the Why is not indented: it is more of the same text"
    );
    // The source link in the Why lights the `reinit` line.
    let why = stops[0].why.clone().unwrap_or_default();
    let link = why
        .split("](")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("a link in the Why")
        .to_owned();
    assert!(link.starts_with("hrw://source/"), "{link}");
    view.update(cx, |w, cx| w.follow_note_link(&link, cx));
    let line: u32 = link.trim_start_matches("hrw://source/").parse().unwrap();
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(line));
    // The link into the compile opens Flatten's tree at `h`; then back to the stop.
    assert!(
        why.contains("[the height](hrw://stage/Flatten/node/variables.h)"),
        "{why}"
    );
    view.update(cx, |w, cx| {
        w.follow_note_link("hrw://stage/Flatten/node/variables.h", cx);
    });
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Flatten));
        assert_eq!(w.notice(), None, "the node was found");
    });
    view.update(cx, |w, cx| w.show_walk_stop(Some(0), cx));

    click(cx, "button:walk-next");
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Flatten));
        assert_eq!(w.view(StageKind::Flatten), "Tree");
        assert_eq!(w.notice(), None, "the node was found");
    });
    // Past the last stop comes the question, with the stage left as it was; then the first.
    click(cx, "button:walk-next");
    view.read_with(cx, |w, _| {
        assert_eq!(w.walk_state().and_then(|(_, at)| at), None);
        assert_eq!(w.tab(), Tab::Stage(StageKind::Flatten));
    });
    click(cx, "button:walk-next");
    assert_eq!(
        view.read_with(cx, |w, _| w.tab()),
        Tab::Stage(StageKind::Simulation)
    );
    click(cx, "button:walk-close");
    assert!(find(cx, "walk").is_none(), "put away");
}

/// **A stop's story comes first, in its own band with its sources, then Rumoca's account
/// under its own heading** (Doug, 2026-12-22: "stacked, story first"). A stop with no story
/// keeps both headings and says it has none (2026-12-23); the question has neither.
#[test]
fn a_stops_story_is_drawn_above_rumocas_account() {
    let mut app = app(107);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let file = walk_file(
        "story",
        serde_json::json!({
            "title": "Two layers",
            "stops": [
                { "stage": "flatten", "path": ["variables", "h"],
                  "story": { "text": "The ball is a **height** above a floor.",
                             "from": ["test-models/BouncingBall.mo", "a textbook, p. 1"] },
                  "text": "Rumoca keeps h as a variable." },
                { "stage": "flatten", "path": ["variables", "v"], "text": "And v." },
            ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    assert_eq!(walk_stops(&view, cx).len(), 2);

    // The panel's height is the same at the question and at every stop, however long its
    // text, so the source below it does not move (Doug, 2026-12-23).
    let at_question = bounds(cx, "walk").size.height;
    click(cx, "button:walk-next");
    assert_eq!(
        bounds(cx, "walk").size.height,
        at_question,
        "stop 1, with a story"
    );
    inside(cx, "walk-prose", "walk-story", "the story band");
    inside(cx, "walk-story", "walk-layer-system", "its heading");
    inside(cx, "walk-story", "walk-story-from", "its sources");
    let (band, rumoca) = (bounds(cx, "walk-story"), bounds(cx, "walk-layer-rumoca"));
    assert!(
        f(band.bottom()) <= f(rumoca.top()) + 0.5,
        "the story is above Rumoca's heading: {} and {}",
        f(band.bottom()),
        f(rumoca.top())
    );

    click(cx, "button:walk-next");
    assert_eq!(
        bounds(cx, "walk").size.height,
        at_question,
        "stop 2, one line"
    );
    // A stop with no story keeps both headings, and says there is no story (Doug,
    // 2026-12-23: "informational to be made aware that nothing was available").
    inside(
        cx,
        "walk-story",
        "walk-layer-system",
        "the heading, with no story",
    );
    inside(cx, "walk-story", "walk-no-story", "the sentence saying so");
    assert!(
        find(cx, "walk-story-from").is_none(),
        "no sources without a story"
    );
    inside(
        cx,
        "walk-prose",
        "walk-layer-rumoca",
        "Rumoca's heading still",
    );
    // The question, before the first stop, has neither heading.
    view.update(cx, |w, cx| w.show_walk_stop(None, cx));
    cx.run_until_parked();
    assert!(find(cx, "walk-story").is_none() && find(cx, "walk-layer-rumoca").is_none());
}

/// **A walk may say where each part of its text happens** (Doug, 2026-12-31;
/// `hrw::walk_sections`): each part is under its own heading, in the walk's order, the *Why*
/// continues the last, and a heading the stop does not use is not shown. A heading nobody
/// has defined refuses the walk.
#[test]
fn a_stops_text_stands_under_the_places_it_names() {
    let mut app = app(131);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let walk = |name: &str, text: &str| {
        let stop = serde_json::json!({
            "stage": "flatten", "path": ["variables", "h"], "text": text, "why": "It adds up.",
        });
        walk_file(
            name,
            serde_json::json!({ "title": "Places", "stops": [stop] }),
        )
    };
    let file = walk(
        "places",
        "## In the controller\n\nIt holds the command.\n\n## In the loop\n\nIt swings.",
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    click(cx, "button:walk-next");
    inside(
        cx,
        "walk-controller",
        "walk-layer-controller",
        "its heading",
    );
    inside(cx, "walk-loop", "walk-layer-loop", "its heading");
    inside(
        cx,
        "walk-loop",
        "walk-why",
        "the Why continues the last part",
    );
    let (first, second) = (bounds(cx, "walk-controller"), bounds(cx, "walk-loop"));
    assert!(f(first.bottom()) <= f(second.top()) + 0.5, "in order");
    for absent in ["walk-story", "walk-layer-system", "walk-layer-rumoca"] {
        assert!(find(cx, absent).is_none(), "{absent} is not used here");
    }
    use hrw_gpui::window::walk_section;
    assert_eq!(walk_section("walk-controller"), Some("In the controller"));
    assert_eq!(walk_section("walk-why-loop"), Some("In the loop"));

    let file = walk("no-such-place", "## In Windows\n\nIt sleeps.");
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| match w.walk_state() {
        Some((WalkState::Refused(why), _)) => assert!(why.contains("In Windows"), "{why}"),
        other => panic!("not refused: {other:?}"),
    });
}

/// **A written walk opens only on its own model, and says so when the model has changed
/// since** (Doug, 2026-12-23). The walk here is one stop on a whole stage, which resolves
/// on any model, so only its folder's record can tell which model it was written for.
#[test]
fn a_walk_opens_only_on_its_model_and_warns_when_the_model_changed() {
    let mut app = app(110);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let job = std::env::temp_dir().join(format!("hrw-gpui-fit-{}", std::process::id()));
    std::fs::create_dir_all(&job).unwrap();
    let walk = job.join("walk.json");
    std::fs::write(
        &walk,
        serde_json::json!({
            "title": "Any model",
            "stops": [ { "stage": "flatten", "text": "The flat model." } ],
        })
        .to_string(),
    )
    .unwrap();
    let source = std::fs::read_to_string(test_model("BouncingBall")).unwrap();
    let record = |cx: &mut VisualTestContext, model: &str, text: &str| {
        std::fs::write(job.join("job.json"), format!(r#"{{"model": "{model}"}}"#)).unwrap();
        std::fs::write(job.join("source.mo"), text).unwrap();
        view.update(cx, |w, cx| w.open_walk(walk.clone(), cx));
        cx.run_until_parked();
        view.read_with(cx, |w, _| w.walk_state().map(|s| s.0.clone()))
    };

    // Written for another model: refused, though its one stop would resolve here.
    match record(
        cx,
        "HarmonicOscillator",
        "model HarmonicOscillator end HarmonicOscillator;",
    ) {
        Some(WalkState::Refused(why)) => assert!(why.contains("`HarmonicOscillator`"), "{why}"),
        other => panic!("another model's walk opened: {other:?}"),
    }
    // Written for this model's earlier text: it opens, and says so.
    assert!(matches!(
        record(cx, "BouncingBall", "model BouncingBall end BouncingBall;"),
        Some(WalkState::Ready(_))
    ));
    inside(cx, "walk", "walk-warning", "the warning");
    // Written for the text on screen: it opens, and says nothing.
    assert!(matches!(
        record(cx, "BouncingBall", &source),
        Some(WalkState::Ready(_))
    ));
    assert!(
        find(cx, "walk-warning").is_none(),
        "a current walk carries no warning"
    );
    let _ = std::fs::remove_dir_all(&job);
}

/// **A drag in one section of a walk selects in that section alone, and pointing at it
/// names the section** (Doug, 2026-12-23: a drag in one section also lit lines in the
/// others). The three sections shared one selection area, so line 1 of one was line 1 of
/// all; and a walk's text was reported as coming from the test model's purpose note.
#[test]
fn a_drag_in_one_walk_section_selects_in_no_other() {
    let mut app = app(109);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let file = walk_file(
        "sections",
        serde_json::json!({
            "title": "Sections",
            "stops": [
                { "stage": "flatten", "path": ["variables", "h"],
                  "story": { "text": "Storyword storyword storyword.", "from": ["x"] },
                  "text": "Rumocaword rumocaword rumocaword.",
                  "why": "Whyword whyword whyword." },
            ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    click(cx, "button:walk-next");

    // Across the line beneath a heading: the section's first line of text.
    // Returns where the drag began, on the selected text, for the right click.
    let across = |cx: &mut VisualTestContext, heading: &str| {
        let h = bounds(cx, heading);
        let y = h.bottom() + px(12.0);
        let start = point(h.left() + px(1.0), y);
        drag(cx, start, point(h.left() + px(200.0), y));
        start
    };
    let point_at = |cx: &mut VisualTestContext, at| {
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        click(cx, "menu-item:point-at-selection");
        bridge_file("focus.json")["selection"]["from"].clone()
    };

    let at = across(cx, "walk-layer-system");
    let text = selected(cx);
    assert!(text.to_lowercase().contains("storyword"), "{text:?}");
    assert!(!text.to_lowercase().contains("rumocaword"), "{text:?}");
    assert_eq!(point_at(cx, at), "the walk-through: In the system");

    let at = across(cx, "walk-layer-rumoca");
    let text = selected(cx);
    assert!(text.to_lowercase().contains("rumocaword"), "{text:?}");
    assert!(!text.to_lowercase().contains("storyword"), "{text:?}");
    assert_eq!(point_at(cx, at), "the walk-through: In Rumoca");
}

/// **A run with many curves starts with none plotted, and says so; a curve chosen from the
/// browser shows; the axis can be logarithmic** (Doug, 2026-12-22: `Night`'s 276 curves on one
/// axis). `CartesianPendulum` has 13 curves, one past `MOST_SHOWN_AT_FIRST`, and `y` is
/// never positive, so a log axis has nothing of it to draw.
#[test]
fn many_curves_start_hidden_and_the_axis_can_be_logarithmic() {
    let mut app = app(108);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1600.0); // tall enough that the browser, beneath the plots, is on screen
    open(&view, "CartesianPendulum", cx);
    run(&view, "CartesianPendulum", cx);
    click(cx, "tab:view:Plots");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let on_screen = |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.on_screen());
    assert!(on_screen(cx).0.is_empty(), "nothing is plotted at first");
    inside(cx, "plots-page", "plot-none-shown", "the note says why");
    assert!(
        find(cx, "legend:x").is_none(),
        "the legend lists only what is plotted"
    );

    click(cx, "browse:x");
    assert_eq!(on_screen(cx).0, ["x"]);
    inside(cx, "plots-page", "legend:x", "now it is in the legend");
    assert!(
        find(cx, "plot-none-shown").is_none(),
        "a curve is shown, so no note"
    );
    let linear = on_screen(cx).2;

    click(cx, "plot-log");
    assert!(plots.read_with(cx, |p, _| p.log_scale()));
    let logarithmic = on_screen(cx).2;
    // x is at most 1, so its logarithm is at most 0 (plus the fit's 5 % margin), and the
    // axis now reaches down through small positive values a linear one squashes at 0.
    assert!(
        logarithmic.1 < 0.5 && logarithmic.0 < -1.0,
        "{logarithmic:?} (linear {linear:?})"
    );
    click(cx, "plot-log");
    assert!(!plots.read_with(cx, |p, _| p.log_scale()));
    assert_eq!(on_screen(cx).2, linear, "back to the linear fit");
}

/// **The curves are chosen from a browser in the model's structure** (Doug, 2026-12-23:
/// the flat list took the room, was unsorted, and gave no clue what to look for). Drivetrain's
/// variables are grouped by component, sorted; a branch opens to its variables; *Start here*
/// lists the moving states first, each marked; the filter narrows to names holding its text;
/// constants fold away until the box is cleared. Must-fire: each action changes the rows.
#[test]
fn curves_are_chosen_from_a_browser_in_the_models_structure() {
    let mut app = app(111);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1100.0);
    // A model with components of its own, since a test's window loads no library: two
    // tanks draining into each other, each with a constant parameter-like level `cap`.
    let dir = std::env::temp_dir().join(format!("hrw-gpui-browser-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Tanks.mo");
    std::fs::write(
        &file,
        "model Tanks\n  model Tank\n    Real h(start = 1);\n    Real q;\n    Real cap = 2;\n  \
         equation\n    der(h) = -q;\n  end Tank;\n  Tank upper;\n  Tank lower(h(start = 0));\n\
         equation\n  upper.q = upper.h;\n  lower.q = lower.h - upper.h;\nend Tanks;\n",
    )
    .unwrap();
    let path = file.clone();
    let answer = {
        let file = path.clone();
        deep(move || hrw::worker::compile_file(&file, Vec::new())).expect("a compile")
    };
    view.update(cx, |w, cx| w.open(Asked::File(path.clone()), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    start_simulation(cx);
    let result = {
        let file = path.clone();
        deep(move || compiled_then_simulated(&file, "Tanks", 1.0, Vec::new()))
    };
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::Simulated {
                path: path.clone(),
                result,
            },
            cx,
        )
    });
    cx.run_until_parked();
    click(cx, "tab:view:Plots");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let lines = |cx: &mut VisualTestContext, filter: &str| {
        let filter = filter.to_owned();
        plots.read_with(cx, move |p, _| p.browser_lines(&filter))
    };
    let all = lines(cx, "");
    assert!(
        all[0].starts_with("# Start here"),
        "Start here comes first: {all:#?}"
    );
    assert!(
        all.iter().any(|l| l.contains("[state")),
        "a state is marked: {all:#?}"
    );
    // The first branch of the tree, closed, with its count.
    let rows = plots.read_with(cx, |p, _| p.browser_rows(""));
    let (path, count) = rows
        .iter()
        .find_map(|r| match r {
            BrowseRow::Branch { path, count, .. } => Some((path.clone(), *count)),
            _ => None,
        })
        .expect("Drivetrain has components");
    click(cx, &format!("branch:{path}"));
    let opened = lines(cx, "");
    assert!(
        opened.len() > all.len(),
        "the branch opened to show its {count} variables:\n{opened:#?}"
    );
    click(cx, &format!("branch:{path}"));
    assert_eq!(lines(cx, ""), all, "and closed again");

    // The filter: typed into its field, the rows are the names holding the text.
    click(cx, "field:plot-filter");
    cx.simulate_input(&path);
    cx.run_until_parked();
    let filter_rows = plots.read_with(cx, |p, cx| p.browser_rows(&p.filter_text(cx)));
    assert!(
        !filter_rows.is_empty(),
        "the filter finds the component's variables"
    );
    for row in &filter_rows {
        match row {
            BrowseRow::Variable { label, .. } => {
                assert!(
                    label.to_lowercase().contains(&path.to_lowercase()),
                    "{label}"
                )
            }
            other => panic!("a filtered row is a variable: {other:?}"),
        }
    }
    // A click on a found variable plots it, and the legend lists it.
    let BrowseRow::Variable { label, .. } = &filter_rows[0] else {
        unreachable!()
    };
    let shown_before = plots.read_with(cx, |p, _| p.on_screen().0);
    click(cx, &format!("browse:{label}"));
    let shown_after = plots.read_with(cx, |p, _| p.on_screen().0);
    assert_ne!(
        shown_before, shown_after,
        "the click changed what is plotted"
    );

    // Constants: folded at first; clearing the box lists more.
    let folded = lines(cx, "").len();
    click(cx, "plot-hide-constant");
    let unfolded = plots.read_with(cx, |p, _| p.browser_lines(""));
    assert!(unfolded.len() >= folded, "{folded} then {}", unfolded.len());
}

/// **A right click on a variable's name in the source offers Follow and Add to plot, with
/// every instance of its declaration** (Doug, 2026-12-23). `h` is declared once in `Tank`
/// and the model has two tanks, so the submenu lists `lower.h` and `upper.h` and *All*;
/// choosing one plots it, and *All* plots both. Must-fire: the name is selected by the
/// click, and the curves on the plot change with each choice.
#[test]
fn a_right_click_on_a_name_offers_follow_and_add_to_plot() {
    let mut app = app(113);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    let dir = std::env::temp_dir().join(format!("hrw-gpui-names-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Tanks.mo");
    std::fs::write(
        &file,
        "model Tanks\n  model Tank\n    Real h(start = 1);\n    Real q;\n    \
         parameter Real k = 1;\n  equation\n    der(h) = -k * q;\n  end Tank;\n  Tank upper;\n  \
         Tank lower(h(start = 0));\nequation\n  upper.q = upper.h;\n  \
         lower.q = lower.h - upper.h;\nend Tanks;\n",
    )
    .unwrap();
    let answer = {
        let file = file.clone();
        deep(move || hrw::worker::compile_file(&file, Vec::new())).expect("a compile")
    };
    view.update(cx, |w, cx| w.open(Asked::File(file.clone()), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    start_simulation(cx);
    let result = {
        let file = file.clone();
        deep(move || compiled_then_simulated(&file, "Tanks", 1.0, Vec::new()))
    };
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::Simulated {
                path: file.clone(),
                result,
            },
            cx,
        )
    });
    cx.run_until_parked();
    // A few curves all start on the plot; leave one, so each choice below shows.
    view.update(cx, |w, cx| w.follow_link("hrw://plot/upper.q", cx));
    cx.run_until_parked();

    // Walk the pointer along line 3 until a right click lands on `h`.
    modelica(cx);
    let line = bounds(cx, "source-line:3");
    let mut found = false;
    let mut x = line.left() + px(2.0);
    while x < line.right() {
        let at = point(x, line.center().y);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        if find(cx, "menu-item:plot-identifier").is_some() {
            found = true;
            break;
        }
        x += px(3.0);
    }
    assert!(found, "a right click on h opens its menu");
    assert_eq!(selected(cx), "h", "the click selected the name");
    inside(
        cx,
        "selection-menu",
        "menu-item:follow-identifier",
        "Follow",
    );
    click(cx, "menu-item:plot-identifier");
    for name in ["lower.h", "upper.h"] {
        assert!(
            find(cx, &format!("menu-item:plot-instance:{name}")).is_some(),
            "{name} is offered"
        );
    }
    assert!(find(cx, "menu-item:plot-all").is_some(), "and All");
    click(cx, "menu-item:plot-instance:upper.h");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let shown = |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.on_screen().0);
    assert!(shown(cx).contains(&"upper.h".to_owned()), "{:?}", shown(cx));
    assert!(find(cx, "selection-menu").is_none(), "the menu closed");
    view.read_with(cx, |w, _| {
        assert_eq!(w.view(StageKind::Simulation), "Plots")
    });
    assert!(!shown(cx).contains(&"lower.h".to_owned()));

    // Again, and All: both instances are on the plot.
    click(cx, "tab:Source");
    let at = point(x, line.center().y);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:plot-identifier");
    click(cx, "menu-item:plot-all");
    for name in ["lower.h", "upper.h"] {
        assert!(
            shown(cx).contains(&name.to_owned()),
            "{name}: {:?}",
            shown(cx)
        );
    }

    click(cx, "tab:Source");
    // A parameter has no curve: its Add to plot says so and opens nothing (Doug,
    // 2026-12-23: every entry greyed read as a defect).
    let line = bounds(cx, "source-line:5");
    let mut x = line.left() + px(2.0);
    let mut found = false;
    while x < line.right() {
        let at = point(x, line.center().y);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        if find(cx, "menu-item:plot-identifier").is_some() {
            found = true;
            break;
        }
        x += px(3.0);
    }
    assert!(found, "a right click on k opens its menu");
    assert_eq!(selected(cx), "k");
    click(cx, "menu-item:plot-identifier");
    assert!(
        find(cx, "plot-submenu").is_none(),
        "nothing to choose, so no submenu"
    );
    let said = view.update(cx, |w, cx| {
        w.why_not_plottable_for_test(&["upper.k".to_owned()], cx)
    });
    assert_eq!(
        said,
        Some("the run has no curve for it: the DAE makes it a parameter or constant")
    );
    // A name the DAE does not make a parameter is not said to be one.
    let unknown = view.update(cx, |w, cx| {
        w.why_not_plottable_for_test(&["upper.nothing".to_owned()], cx)
    });
    assert_eq!(unknown, Some("the run has no curve for it"));
}

/// **A click on a name in the source follows every instance of its declaration** (Doug,
/// 2026-12-23: *"following just one of six seems arbitrary"*). `h` is declared once in
/// `Tank` and the model has two tanks: the click follows `lower.h` and `upper.h`, the box
/// holds `lower.h` and its status says 2 instances, both curves are gold, and each stage
/// counts the mentions of either. Must-fire: following one tank alone counts fewer, and a second click stops.
#[test]
fn a_click_in_the_source_follows_every_instance() {
    let mut app = app(114);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    let dir = std::env::temp_dir().join(format!("hrw-gpui-all-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Tanks.mo");
    std::fs::write(
        &file,
        "model Tanks\n  model Tank\n    Real h(start = 1);\n    Real q;\n  equation\n    \
         der(h) = -q;\n  end Tank;\n  Tank upper;\n  Tank lower(h(start = 0));\nequation\n  \
         upper.q = upper.h;\n  lower.q = lower.h - upper.h;\nend Tanks;\n",
    )
    .unwrap();
    let answer = {
        let file = file.clone();
        deep(move || hrw::worker::compile_file(&file, Vec::new())).expect("a compile")
    };
    view.update(cx, |w, cx| w.open(Asked::File(file.clone()), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    start_simulation(cx);
    let result = {
        let file = file.clone();
        deep(move || compiled_then_simulated(&file, "Tanks", 1.0, Vec::new()))
    };
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::Simulated {
                path: file.clone(),
                result,
            },
            cx,
        )
    });
    cx.run_until_parked();

    // One tank alone first, from Find variable, for the counts to compare with.
    view.update(cx, |w, cx| w.follow(Some("upper.h"), cx));
    let one = view.read_with(cx, |w, _| w.find_count(StageKind::Flatten));
    view.update(cx, |w, cx| w.follow(None, cx));

    // Walk the pointer along line 3 until a click lands on `h`.
    modelica(cx);
    let line = bounds(cx, "source-line:3");
    let mut x = line.left() + px(2.0);
    while x < line.right() && view.read_with(cx, |w, _| w.followed().is_none()) {
        cx.simulate_click(point(x, line.center().y), Modifiers::default());
        cx.run_until_parked();
        x += px(3.0);
    }
    let names = view.read_with(cx, |w, _| w.followed_names());
    assert_eq!(names, ["lower.h", "upper.h"], "both tanks");
    // The box holds a name it can find again; the status says how many are followed.
    let field = view.read_with(cx, |w, cx| w.find_field_text(cx));
    assert_eq!(field, "lower.h");
    let status = view.read_with(cx, |w, _| w.find_status());
    assert!(status.starts_with("2 instances: "), "{status}");
    let both = view.read_with(cx, |w, _| w.find_count(StageKind::Flatten));
    assert!(both > one, "both tanks' mentions: {both:?} against {one:?}");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let gold = plots.read_with(cx, |p, _| p.followed_for_test());
    assert_eq!(gold, ["lower.h", "upper.h"], "both curves gold");

    // The same click again stops following.
    cx.simulate_click(point(x - px(3.0), line.center().y), Modifiers::default());
    cx.run_until_parked();
    assert!(view.read_with(cx, |w, _| w.followed_names().is_empty()));
}

/// **`hrw://plot` sets up the plot an answer describes** (Doug, 2026-12-23): only the named
/// curves, over the window, on the Plots tab. Refused whole, with the reason said, before a
/// run, for a name the run lacks, and for an empty window. Must-fire: each refusal leaves
/// the plots as they were.
#[test]
fn a_plot_link_shows_exactly_its_curves() {
    let mut app = app(112);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    view.update(cx, |w, cx| w.follow_link("hrw://plot/v", cx));
    let notice = view.read_with(cx, |w, _| w.notice().map(str::to_owned));
    assert!(
        notice
            .as_deref()
            .is_some_and(|n| n.contains("no run on screen")),
        "{notice:?}"
    );
    run(&view, "BouncingBall", cx);
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let before = plots.read_with(cx, |p, _| p.on_screen());
    for (link, says) in [
        ("hrw://plot/v,nope", "no variable nope"),
        ("hrw://plot/v?from=5&to=1", "is empty or outside the run"),
    ] {
        view.update(cx, |w, cx| w.follow_link(link, cx));
        let notice = view.read_with(cx, |w, _| w.notice().map(str::to_owned));
        assert!(
            notice.as_deref().is_some_and(|n| n.contains(says)),
            "{link}: {notice:?}"
        );
        assert_eq!(
            plots.read_with(cx, |p, _| p.on_screen()),
            before,
            "{link} changed nothing"
        );
    }
    view.update(cx, |w, cx| {
        w.follow_link("hrw://plot/v?from=0.2&to=0.8", cx)
    });
    cx.run_until_parked();
    let (shown, x, _) = plots.read_with(cx, |p, _| p.on_screen());
    assert_eq!(shown, ["v"]);
    assert_eq!(x, (0.2, 0.8));
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Simulation));
        assert_eq!(w.view(StageKind::Simulation), "Plots");
    });
}

/// **A walk that does not resolve against the run on screen shows why, and no stop**, as
/// the report refuses to be written: here a condition the run never meets.
#[test]
fn a_walk_that_does_not_resolve_is_refused() {
    let mut app = app(42);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    let file = walk_file(
        "never",
        serde_json::json!({
            "title": "Never",
            "stops": [ { "stage": "simulation", "plot": { "show": ["h"] },
                         "text": "It reaches {{first(h > 100)}}." } ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |w, _| w.session.run != Run::Going),
        "the run on screen suits a walk with no stop time"
    );
    let refused = view.read_with(cx, |w, _| match w.walk_state() {
        Some((WalkState::Refused(why), None)) => why.clone(),
        other => panic!("not refused: {other:?}"),
    });
    assert!(refused.contains("never > 100"), "{refused}");
    inside(cx, "walk", "walk-refused", "the reason is shown");
    click(cx, "button:walk-next");
    assert!(find(cx, "walk-place").is_none(), "and no stop opens");
}

/// **File → Open Recent ▸ is a submenu of the models opened lately, newest first, which
/// opens one again** (Doug, 2026-12-23: the desktop convention). The pointer on the item
/// opens the submenu beside the File menu, level with the item; the pointer on another
/// entry closes it. Must-fire: before anything is opened it lists none, and the entry
/// clicked is the model that opens.
#[test]
fn open_recent_lists_the_last_models_and_opens_one() {
    let mut app = app(110);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    click(cx, "menu:File");
    assert!(
        find(cx, "menu-recent").is_none(),
        "the submenu waits for its item"
    );
    let item = bounds(cx, "menu-item:open-recent");
    cx.simulate_mouse_move(item.center(), None, Modifiers::default());
    cx.run_until_parked();
    let submenu = bounds(cx, "menu-recent");
    let menu = bounds(cx, "menu");
    assert!(
        f(submenu.left()) >= f(menu.right()) - 1.0,
        "beside the File menu: {submenu:?} {menu:?}"
    );
    assert!(
        (f(submenu.top()) - f(item.top())).abs() <= 8.0,
        "level with its item: {submenu:?} {item:?}"
    );
    assert!(find(cx, "menu-item:recent-none").is_some(), "nothing yet");
    // A click on the item the pointer opened keeps it open (sweep, 2026-12-23: the click
    // closed what the pointer had just opened).
    click(cx, "menu-item:open-recent");
    assert!(
        find(cx, "menu-recent").is_some(),
        "still open after a click"
    );
    assert!(find(cx, "menu-item:recent-0").is_none());
    let reload = bounds(cx, "menu-item:reload").center();
    cx.simulate_mouse_move(reload, None, Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "menu-recent").is_none(), "another entry closes it");
    click(cx, "menu:File");
    open(&view, "BouncingBall", cx);
    open(&view, "Drivetrain", cx);
    let recent = view.read_with(cx, |w, _| w.settings().recent.clone());
    assert_eq!(
        recent,
        [
            Recent::Model(Asked::File(test_model("Drivetrain"))),
            Recent::Model(Asked::File(test_model("BouncingBall")))
        ]
    );
    click(cx, "menu:File");
    // A click on the item opens it too.
    click(cx, "menu-item:open-recent");
    assert!(find(cx, "menu-item:recent-none").is_none());
    assert!(
        find(cx, "menu-item:recent-2").is_none(),
        "two models, two entries"
    );
    click(cx, "menu-item:recent-1");
    assert_eq!(
        view.read_with(cx, |w, _| w.session.asked.clone()),
        Some(Asked::File(test_model("BouncingBall"))),
        "the second entry opens the first model"
    );
    assert!(find(cx, "menu").is_none(), "and the menu closes");
    let top = view.read_with(cx, |w, _| w.settings().recent[0].clone());
    assert_eq!(
        top,
        Recent::Model(Asked::File(test_model("BouncingBall"))),
        "now the latest"
    );
}

/// **A scenario is listed in Open Recent, and opens again as a scenario** (Doug, 2026-12-28:
/// the tank's was missing). Must-fire: after a model is opened over it, its entry brings
/// back the scenario, not only the model it names.
#[test]
fn open_recent_lists_a_scenario_and_opens_it_again() {
    let scenario = tank_scenario("recent");
    let mut app = app(118);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    view.update(cx, |w, cx| w.open_scenario(scenario.clone(), cx));
    cx.run_until_parked();
    open(&view, "BouncingBall", cx);
    let opened = view.read_with(cx, |w, _| w.session.scenario.clone());
    assert_eq!(opened, None, "a model on its own");
    let recent = view.read_with(cx, |w, _| w.settings().recent.clone());
    assert_eq!(
        recent,
        [
            Recent::Model(Asked::File(test_model("BouncingBall"))),
            Recent::Scenario(scenario.clone())
        ]
    );
    click(cx, "menu:File");
    click(cx, "menu-item:open-recent");
    click(cx, "menu-item:recent-1");
    let opened = view.read_with(cx, |w, _| w.session.scenario.clone());
    assert_eq!(opened, Some(scenario.clone()), "the scenario again");
    let top = view.read_with(cx, |w, _| w.settings().recent[0].clone());
    assert_eq!(top, Recent::Scenario(scenario), "now the latest");
}

/// **A settings file that could not be read is left alone until the reader changes a
/// setting** (sweep, 2026-12-23): opening a model remembers it for Open Recent, and that
/// once wrote the defaults over the file before the notice saying it could not be read was
/// shown. Must-fire: the file is unchanged after a model opens, and replaced once a setting
/// is changed.
#[test]
fn an_unreadable_settings_file_is_not_replaced_by_opening_a_model() {
    let mut app = app(117);
    let (view, cx) = window(&mut app);
    let file =
        std::env::temp_dir().join(format!("hrw-gpui-bad-settings-{}.json", std::process::id()));
    std::fs::write(&file, "{ not json").unwrap();
    let said = view.update(cx, |w, _| w.read_settings_from(file.clone()));
    assert!(said.is_some_and(|s| s.contains("could not be read")));
    open(&view, "BouncingBall", cx);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{ not json",
        "left alone"
    );
    view.update(cx, |w, cx| w.change_scale_for_test(0.1, cx));
    assert!(
        std::fs::read_to_string(&file).unwrap().contains("scale"),
        "replaced by the reader's own change"
    );
    let _ = std::fs::remove_file(&file);
}

/// **The plots mark each event Rumoca entered Event Mode for, and a walk's moments in the
/// system** (Doug, 2026-12-23). Every event of the run is a marker, the *Events* box hides
/// and shows them, and the pointer on one names its cause and the condition that crossed.
/// A walk's moment is marked while the walk is open and goes with it. Must-fire: the
/// markers are the run's own events, counted against the run, and the moment's detail is
/// its own.
#[test]
fn the_plots_mark_rumocas_events_and_the_walks_moments() {
    let mut app = app(109);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    click(cx, "tab:view:Plots");
    let run = view.read_with(cx, |w, _| match &w.session.run {
        Run::Done(run) => run.clone(),
        other => panic!("no run: {other:?}"),
    });
    let event_times: Vec<f64> = run["events"]
        .as_array()
        .expect("the run's events")
        .iter()
        .map(|e| e["time"].as_f64().unwrap())
        .collect();
    assert!(!event_times.is_empty(), "the ball bounces");
    let plots = view.read_with(cx, |w, _| w.plots().expect("plots"));
    let markers = |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.markers_on_screen());
    assert!(markers(cx).0.is_empty(), "none until the box is checked");
    click(cx, "plot-events");
    assert_eq!(markers(cx).0, event_times, "one marker per event");
    assert!(markers(cx).1.is_empty(), "no walk, no moments");
    let first = event_times[0];
    let detail = plots
        .read_with(cx, |p, _| p.marker_detail_at(first))
        .expect("the pointer on the first event's line names it");
    assert!(
        detail.starts_with("Rumoca event, t = ") && detail.contains("\u{201c}h <= 0\u{201d}"),
        "{detail}"
    );

    click(cx, "plot-events");
    assert!(markers(cx).0.is_empty(), "the box hides them");
    click(cx, "plot-events");
    assert_eq!(markers(cx).0, event_times, "and shows them again");

    let file = walk_file(
        "moments",
        serde_json::json!({
            "title": "The floor",
            "stops": [ { "stage": "simulation", "plot": { "show": ["h"] }, "text": "a" } ],
            "moments": [ { "at": "first(h <= 0) + 0.05", "label": "the ball leaves the floor",
                           "from": ["a test's own claim"] } ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    walk_stops(&view, cx);
    assert_eq!(markers(cx).1, ["the ball leaves the floor"]);
    let moment = plots
        .read_with(cx, |p, _| p.marker_detail_at(first + 0.05))
        .expect("the pointer on the moment's line names it");
    assert!(
        moment.starts_with("In the system: the ball leaves the floor")
            && moment.contains("from a test's own claim"),
        "{moment}"
    );
    view.update(cx, |w, cx| w.close_walk(cx));
    cx.run_until_parked();
    assert!(markers(cx).1.is_empty(), "the moments go with the walk");
}

/// **The tracked walks through Drivetrain open every stop in the window**: tree stops in
/// Flatten's view of the model's parts, and nodes of a stage's tree, each found (no notice).
/// They were the guide's example walks until the guide was deleted on 2026-12-23, and now
/// live in `docs/walk-examples/` so this coverage of tree stops stays.
#[test]
fn the_tracked_walks_open_every_stop_in_the_window() {
    let mut app = app(43);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open_with_library(&view, "Drivetrain", cx);
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/walk-examples");
    for name in ["drivetrain-instance-tree", "drivetrain-r-v"] {
        let file = examples.join(format!("{name}.json"));
        view.update(cx, |w, cx| w.open_walk(file, cx));
        cx.run_until_parked();
        let stops = walk_stops(&view, cx);
        assert!(!stops.is_empty(), "{name}");
        for (i, stop) in stops.iter().enumerate() {
            click(cx, "button:walk-next");
            view.read_with(cx, |w, _| {
                assert_eq!(w.notice(), None, "{name} stop {}: {}", i + 1, stop.place());
                assert_eq!(w.walk_state().map(|s| s.1), Some(Some(i)));
                if stop.tree.is_some() {
                    assert_eq!(w.view(StageKind::Flatten), "FlatEquations");
                }
            });
            if let Some(part) = &stop.tree {
                // In sight up and down; a row may be wider than its column, which
                // scrolls sideways.
                let (row, column) = (bounds(cx, &format!("part:{part}")), bounds(cx, "parts"));
                assert!(
                    row.top() >= column.top() && row.bottom() <= column.bottom(),
                    "{name} stop {}: `{part}` at {row:?}, outside {column:?}",
                    i + 1
                );
            }
        }
    }
}

/// The run's settings: the slider is dragged, a tolerance chosen, and *from model*
/// chosen again.
#[test]
fn the_runs_settings_can_be_changed() {
    let mut app = app(13);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:Simulation");
    let track = bounds(cx, "slider:t-end");
    drag(
        cx,
        track.center(),
        point(track.right() + px(50.0), track.center().y),
    );
    assert_eq!(view.read_with(cx, |w, _| w.session.t_end), 300.0);
    click(cx, "button:tolerance");
    click(cx, "tolerance:1e-8");
    assert_eq!(view.read_with(cx, |w, _| w.session.tolerance), Some(1e-8));
    assert!(find(cx, "menu").is_none(), "choosing closes the list");
    click(cx, "button:tolerance");
    click(cx, "menu-item:tolerance-model");
    assert_eq!(view.read_with(cx, |w, _| w.session.tolerance), None);
    inside(cx, "right", "run-controls", "the controls");
}

/// The stop time starts at the model's `experiment(StopTime)` (BouncingBall declares 3),
/// says so beside the slider, and names itself in the walk menu. The reader's choice
/// survives a reload; another model's annotation, or the lack of one, takes over.
#[test]
fn the_stop_time_starts_at_the_models_declared_one() {
    use hrw::worker::DEFAULT_SIM_T_END;
    let mut app = app(93);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let at = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| (w.session.t_end, w.stop_time_from()))
    };
    open(&view, "BouncingBall", cx);
    assert_eq!(at(cx), (3.0, StopTimeFrom::Model));
    // A model declaring a stop time HRW cannot run is refused by name, and the last
    // model's stop time is not left labelled as this one's (sweep, 2026-12-23).
    view.update(cx, |w, _| w.take_model_stop_time(Some(1e12)));
    assert_eq!(at(cx), (DEFAULT_SIM_T_END, StopTimeFrom::Default));
    assert!(
        view.read_with(cx, |w, _| w
            .notice()
            .unwrap_or_default()
            .contains("outside")),
        "the refusal is said"
    );
    view.update(cx, |w, _| w.take_model_stop_time(Some(3.0)));
    click(cx, "tab:Simulation");
    inside(
        cx,
        "run-controls",
        "t-end-from",
        "where the stop time came from",
    );
    click(cx, "tab:Simulation");
    bounds(cx, "button:run-walk");

    // The reader's choice stands through a reload of the same model.
    let track = bounds(cx, "slider:t-end");
    drag(
        cx,
        track.center(),
        point(track.right() + px(50.0), track.center().y),
    );
    assert_eq!(at(cx), (300.0, StopTimeFrom::Reader));
    assert!(find(cx, "t-end-from").is_none(), "no longer the model's");
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    view.update(cx, |w, cx| w.hear_last(compile("BouncingBall"), cx));
    cx.run_until_parked();
    assert_eq!(at(cx), (300.0, StopTimeFrom::Reader));

    // Another model that declares none keeps the value; the model's own comes back
    // with it, and does not carry over to a model without one.
    open(&view, "HarmonicOscillator", cx);
    assert_eq!(at(cx), (300.0, StopTimeFrom::Default));
    open(&view, "BouncingBall", cx);
    assert_eq!(at(cx), (3.0, StopTimeFrom::Model));
    open(&view, "HarmonicOscillator", cx);
    assert_eq!(at(cx), (DEFAULT_SIM_T_END, StopTimeFrom::Default));
}

// ---- Menus and keys ----

#[test]
fn menus_open_act_and_close() {
    let mut app = app(14);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    // A second press on an open menu's title closes it (sweep, 2026-12-23: the press
    // closed it as outside the drop-down, and the click opened it again).
    click(cx, "menu:File");
    click(cx, "menu:File");
    assert!(find(cx, "menu").is_none(), "closed by its title");
    click(cx, "menu:File");
    for item in [
        "open",
        "reload",
        "point-at-model",
        "open-library",
        "export-report",
        "settings",
        "quit",
    ] {
        bounds(cx, &format!("menu-item:{item}"));
    }
    // With no model open there is nothing to reload.
    click(cx, "menu-item:reload");
    assert!(view.read_with(cx, |w, _| w.session.asked.is_none()));
    // A press elsewhere closes it.
    cx.simulate_click(point(px(900.0), px(500.0)), Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "menu").is_none());

    // View → Explanations and View → Chat hide their columns, and the stages take it all.
    show_walk_column(&view, cx);
    click(cx, "menu:View");
    click(cx, "menu-item:walk-column");
    assert!(find(cx, "walk-column").is_none() && find(cx, "menu").is_none());
    click(cx, "menu:View");
    click(cx, "menu-item:chat-column");
    assert!(find(cx, "chat-column").is_none() && find(cx, "menu").is_none());
    let right = bounds(cx, "right");
    assert_eq!(f(right.size.width), 1280.0, "the right side takes it all");
    cx.simulate_keystrokes("ctrl-b");
    cx.simulate_keystrokes("ctrl-j");
    cx.run_until_parked();
    bounds(cx, "chat-column");
    bounds(cx, "walk-column");
}

/// Reload compiles the file again and leaves the reader on the same stage and sub-tab.
#[test]
fn reload_keeps_the_readers_place() {
    let mut app = app(15);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 800.0);
    open(&view, "CartesianPendulum", cx);
    click(cx, "tab:Structural");
    click(cx, "tab:view:Tree");
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    assert!(view.read_with(cx, |w, _| w.session.compiling));
    let again = compile("CartesianPendulum");
    view.update(cx, |w, cx| w.hear_last(again, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(!w.session.compiling);
        assert_eq!(w.tab(), Tab::Stage(StageKind::Structural));
        assert_eq!(w.view(StageKind::Structural), "Tree");
    });
}

/// **A finished reload says so on every tab, and says what changed** (Doug, 2026-12-29: he
/// watched the source and saw nothing happen): of a scenario, its model, then neither.
#[test]
fn a_reload_says_what_changed() {
    let scenario = tank_scenario("reload");
    let compiled = || {
        let scenario = scenario.clone();
        deep(move || hrw::worker::compile_scenario(&scenario, Vec::new())).expect("no library")
    };
    let mut app = app(12);
    let (view, cx) = window(&mut app);
    view.update(cx, |w, cx| w.open_scenario(scenario.clone(), cx));
    view.update(cx, |w, cx| w.hear_last(compiled(), cx));
    cx.run_until_parked();
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };
    assert!(!notice(cx).contains("Reloaded"), "opened, not reloaded");
    let reload = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("ctrl-r");
        cx.run_until_parked();
        assert!(!notice(cx).contains("Reloaded"), "not before it is done");
        view.update(cx, |w, cx| w.hear_last(compiled(), cx));
        cx.run_until_parked();
        notice(cx)
    };
    let add = |file: &Path, line: &str| {
        let text = std::fs::read_to_string(file).unwrap();
        std::fs::write(file, format!("{text}\n{line}\n")).unwrap();
    };
    let said = reload(cx);
    assert!(
        said.contains("Reloaded") && said.contains("compiled"),
        "{said}"
    );
    assert!(said.contains("has not changed"), "{said}");
    let model = hrw::cosim::model_file(&scenario).expect("its model");
    add(&model, "// a comment");
    let said = reload(cx);
    assert!(said.contains("text has changed"), "{said}");
    add(&scenario, "# a comment");
    let said = reload(cx);
    assert!(said.contains("the scenario has changed"), "{said}");
    let _ = std::fs::remove_dir_all(scenario.parent().unwrap());
}

// ---- The source ----

/// The page data counts in UTF-16 units; a letter outside ASCII must not shift the
/// colours after it.
#[test]
fn colours_land_on_the_right_letters() {
    let line = "é 𝛼 Real x";
    // In UTF-16: é is 1 unit, 𝛼 is 2, so `Real` starts at 5.
    let (text, colours) =
        hrw_gpui::window::coloured(line, &serde_json::json!([[5, 9, "tk-keyword"]]));
    let covered: Vec<&str> = colours.iter().map(|(r, _)| &text[r.clone()]).collect();
    assert_eq!(covered, ["Real"]);
    // And HRW's own colouring of a real line agrees about the units.
    let panel = hrw::compile_report::source_panel_json("m.mo", "model é𝛼 end;", None);
    let (text, colours) = hrw_gpui::window::coloured(line_of(&panel), &panel["colours"][0]);
    for (range, _) in colours {
        assert!(text.get(range).is_some(), "a range between letters");
    }
}

fn line_of(panel: &Value) -> &str {
    panel["lines"][0].as_str().expect("a line")
}

// ---- The real worker ----

/// Every other test hands the window its answers. This one starts HRW's own compiler
/// thread, and checks that its answers wake the window: a model opened at the start
/// compiles, its log arrives, and ▶ runs it.
#[test]
fn the_compiler_thread_answers_the_window() {
    let mut app = app(19);
    // The answers come from a thread GPUI's test clock does not control.
    app.executor().allow_parking();
    let file = test_model("BouncingBall");
    let (view, cx) = app.add_window_view(|window, cx| HrwWindow::new(Some(file), window, cx));
    resize(cx, 1280.0, 900.0);
    let wait = |cx: &mut VisualTestContext, what: &str, done: fn(&HrwWindow) -> bool| {
        let started = std::time::Instant::now();
        while !view.read_with(cx, |w, _| done(w)) {
            assert!(started.elapsed().as_secs() < 300, "still waiting: {what}");
            std::thread::sleep(std::time::Duration::from_millis(20));
            cx.run_until_parked();
        }
    };
    wait(cx, "the compile and its page", |w| w.session.page.is_some());
    view.read_with(cx, |w, _| {
        assert_eq!(
            w.session.compiled.as_ref().expect("compiled").name(),
            "BouncingBall"
        );
        assert!(
            w.log_text().iter().any(|l| l.contains("Flatten")),
            "{:?}",
            w.log_text()
        );
        assert!(
            w.status().contains("library documents loaded"),
            "{}",
            w.status()
        );
    });
    start_simulation(cx);
    wait(cx, "the run", |w| matches!(w.session.run, Run::Done(_)));
    view.read_with(cx, |w, _| {
        let Run::Done(run) = &w.session.run else {
            panic!("it finished");
        };
        assert_eq!(run["simulated"], true, "{}", run["error"]);
    });
    click(cx, "tab:view:Plots");
    bounds(cx, "plot:trajectories");
}

// ---- Nothing of the last compile outlives it ----

/// A class's IR belongs to the compile it was read for. Opening a model, or compiling the
/// same one again, leaves the class view, and a class asked for before is not shown after.
#[test]
fn a_new_compile_leaves_the_class_view() {
    let mut app = app(99);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let arrive = |name: &str, cx: &mut VisualTestContext| {
        let answer = FromWorker::DefTree {
            name: name.to_owned(),
            result: Ok((serde_json::json!({ "name": name }), Default::default())),
        };
        view.update(cx, |w, cx| w.hear_last(answer, cx));
        cx.run_until_parked();
    };
    let trail = |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.class_trail());
    view.update(cx, |w, cx| w.go_to_class("A.B", cx));
    arrive("A.B", cx);
    assert_eq!(trail(cx), ["A.B"]);
    bounds(cx, "class-trail");
    // Compiled again: the class view goes.
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    assert!(trail(cx).is_empty());
    assert!(find(cx, "class-trail").is_none());
    // Asked for, and another model opened before it came.
    view.update(cx, |w, cx| w.go_to_class("A.C", cx));
    open(&view, "CartesianPendulum", cx);
    arrive("A.C", cx);
    assert!(trail(cx).is_empty(), "the last model's class is not shown");
}

/// A run started before the model was compiled again belongs to the compile before. Its
/// answer, arriving after Ctrl+R, is not shown as the new compile's run.
#[test]
fn a_run_of_the_compile_before_is_dropped() {
    let mut app = app(100);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    start_simulation(cx);
    assert!(view.read_with(cx, |w, _| w.session.run == Run::Going));
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    view.update(cx, |w, cx| {
        let answer = FromWorker::Simulated {
            path: test_model("BouncingBall"),
            result: Err("the run of the compile before".to_owned()),
        };
        w.hear_last(answer, cx);
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(w.session.run, Run::None);
        assert!(w.session.ran.is_none(), "an export would carry it");
    });
    click(cx, "tab:Simulation");
    assert!(find(cx, "run-error").is_none());
}

/// A page built for the last model arrives after a link has asked for the next. It is
/// dropped, and the link's goal waits for the page it is for: no false "has no view".
#[test]
fn a_late_page_does_not_take_a_links_goal() {
    let mut app = app(101);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let first = compile("BouncingBall");
    view.update(cx, |w, cx| {
        w.open(Asked::File(test_model("BouncingBall")), cx);
        // The page is now being built, away from the window's thread.
        w.hear_last(first, cx);
        assert!(w.follow_link("hrw://load/CartesianPendulum/Dae/Tree", cx));
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(w.notice(), None, "the link was not refused");
        assert!(w.session.page.is_none(), "the page was the last model's");
        // Nor did it write its stages, which would pass for the new model's.
        assert_eq!(w.stages_written(), None);
    });
    let mut answer = compile("CartesianPendulum");
    let asked = view.read_with(cx, |w, _| w.session.asked.as_ref().expect("a model").id());
    if let FromWorker::Compiled { path, .. } = &mut answer {
        *path = asked;
    }
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
        assert_eq!(w.view(StageKind::Dae), "Tree", "the goal was reached");
        assert_eq!(w.stages_written(), Some("CartesianPendulum"));
    });
}

/// Selected text holds the lines it was selected in. Another model ends the selection, so
/// a copy, or a point at it, cannot carry the last model's source.
#[test]
fn a_new_model_ends_the_selection() {
    let mut app = app(102);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    let area = view
        .read_with(cx, |w, _| w.source_area())
        .expect("a source");
    cx.update(|_, cx| Selection::select(&area, (1, 0), (1, 5), cx));
    assert!(!selected(cx).is_empty(), "something is selected");
    open(&view, "CartesianPendulum", cx);
    assert_eq!(selected(cx), "");
}

/// While a model compiles again, nothing claims where the followed name is: the counts
/// were the last compile's, and its offsets would mark the wrong letters of the new text.
#[test]
fn a_recompile_forgets_where_a_name_was_found() {
    let mut app = app(103);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    view.update(cx, |w, cx| w.follow(Some("h"), cx));
    cx.run_until_parked();
    modelica(cx);
    bounds(cx, "found-in-source");
    bounds(cx, "found:DAE");
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |w, _| w.followed().map(str::to_owned))
            .as_deref(),
        Some("h"),
        "the same model keeps what is followed"
    );
    assert!(find(cx, "found-in-source").is_none());
    assert!(find(cx, "found:DAE").is_none() && find(cx, "found:Source").is_none());
    // Counted again when the compile comes.
    let again = compile("BouncingBall");
    view.update(cx, |w, cx| w.hear_last(again, cx));
    cx.run_until_parked();
    bounds(cx, "found-in-source");
}

/// A followed name that the edited model no longer has stops being followed, and the
/// finder says why.
#[test]
fn a_name_the_edited_model_lacks_is_let_go_out_loud() {
    let mut app = app(104);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    view.update(cx, |w, cx| w.follow(Some("h"), cx));
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    // The file now holds another model, which has no `h`.
    let mut answer = compile("NonlinearLoop");
    if let FromWorker::Compiled { path, .. } = &mut answer {
        *path = test_model("BouncingBall");
    }
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert_eq!(w.followed(), None);
        let status = w.find_status();
        assert!(status.contains("any more"), "{status}");
    });
}

/// A link to a view the stage does not have for this model says so.
#[test]
fn a_link_to_a_view_the_model_lacks_says_so() {
    let mut app = app(105);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    // A model with no `pre()`, so Events has no replay of its lowering.
    open(&view, "NonlinearLoop", cx);
    let notice = follow(&view, "hrw://stage/Events/PreLowering", cx).expect("a notice");
    assert!(notice.contains("has no PreLowering view"), "{notice}");
}

// ---- What the window says when something it relies on fails ----

/// **A compiler thread that has stopped is said in the status line**, where the reader
/// would otherwise see a compile that never ends.
#[test]
fn a_stopped_compiler_thread_is_said() {
    let mut app = app(70);
    let session = Session::with_worker(hrw::worker::Worker::disconnected());
    let (view, cx) = app.add_window_view(|window, cx| HrwWindow::with_session(session, window, cx));
    view.read_with(cx, |w, _| {
        assert!(!w.status().contains("stopped"), "nothing was sent yet");
    });
    view.update(cx, |w, cx| {
        w.open(Asked::File(test_model("BouncingBall")), cx)
    });
    let status = view.read_with(cx, |w, _| w.status());
    assert!(status.contains("compiler thread has stopped"), "{status}");
}

/// A library model's source is a whole package file, so the window marks the line that
/// declares the model and scrolls to it.
#[test]
fn a_library_model_opens_at_its_declaration() {
    let mut app = app(71);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    let name = "Lib.BouncingBall";
    let text = std::fs::read_to_string(test_model("BouncingBall")).expect("the test model");
    let declared = 250u32;
    let package = format!("{}{text}", "\n".repeat(declared as usize - 1));
    let mut answer = compile("BouncingBall");
    let FromWorker::Compiled {
        path,
        library_source,
        ..
    } = &mut answer
    else {
        panic!("a compile");
    };
    *path = PathBuf::from(name);
    *library_source = Some(hrw::worker::LibrarySource {
        uri: "Lib.mo".to_owned(),
        text: Ok(package),
        decl_line: Some(declared),
    });
    view.update(cx, |w, cx| {
        w.open(Asked::Library(name.to_owned()), cx);
        w.hear_last(answer, cx);
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(declared));
    modelica(cx);
    bounds(cx, &format!("source-line:{declared}"));
    assert!(
        find(cx, "source-line:1").is_none(),
        "scrolled to the declaration"
    );
}

/// `session.json` names as published only a view whose `view.json` was written: a tree
/// has nothing to publish, so after a switch to one the file is gone and no view is named.
#[test]
fn a_view_with_nothing_to_publish_is_not_named_as_published() {
    let mut app = app(106);
    let (view, cx) = window(&mut app);
    resize(cx, 1280.0, 900.0);
    open(&view, "BouncingBall", cx);
    click(cx, "tab:DAE");
    click(cx, "tab:view:EquationSheet");
    let shown = view.read_with(cx, |w, _| w.snapshot());
    assert_eq!(shown["view_published"], "Dae/EquationSheet");
    click(cx, "tab:view:Tree");
    let shown = view.read_with(cx, |w, _| w.snapshot());
    assert_eq!(shown["sub_view"], "Tree");
    assert_eq!(shown["view_published"], Value::Null, "{shown}");
}

/// *Write a walk for the run*, from the walk chooser, with a stand-in for Claude: with no run, the run
/// comes first; then the walk is written in the background, opens when ready, and is said
/// to be checked but not proven. Asked again, the one written opens rather than another
/// being written. Export carries the open walk and the stop on screen. Must-fire: a writer
/// that leaves a walk which does not check is reported, and nothing opens.
#[cfg(unix)]
#[test]
fn a_walk_is_written_for_the_run_and_opens_when_ready() {
    use hrw::walk_writer::Writer;
    use std::os::unix::fs::PermissionsExt;
    let mut app = app(91);
    app.executor().allow_parking();
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    // The stand-in copies one of two walks into the job folder, whichever this test says.
    let scratch = std::env::temp_dir().join(format!("hrw-gpui-writer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let good = serde_json::json!({
        "title": "Written",
        "stops": [
            { "stage": "flatten", "path": ["variables", "h"], "text": "h starts at {{at(h, start)}}." },
            { "stage": "simulation", "plot": { "show": ["v"], "from": "start", "to": "event(1)" },
              "text": "v until the first event." },
        ],
    });
    let bad = serde_json::json!({
        "title": "Wrong", "stops": [{ "stage": "flatten", "path": ["nowhere"], "text": "x" }],
    });
    std::fs::write(scratch.join("good.json"), good.to_string()).unwrap();
    std::fs::write(scratch.join("bad.json"), bad.to_string()).unwrap();
    let chosen = scratch.join("chosen");
    let stand = scratch.join("writer.sh");
    std::fs::write(
        &stand,
        format!(
            "#!/bin/sh\ncp \"{}/$(cat {})\" \"$2/walk.json\"\n",
            scratch.display(),
            chosen.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&chosen, "good.json").unwrap();
    let jobs = scratch.join("bridge");
    view.update(cx, |w, _| {
        w.use_walk_writer(Writer::Stand(stand.clone()), jobs.clone())
    });
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };

    show_walk_column(&view, cx);
    click(cx, "tab:Simulation");
    click(cx, "button:run-walk");
    assert!(
        view.read_with(cx, |w, _| w.session.run == Run::Going),
        "the run first"
    );
    assert!(notice(cx).contains("when it ends"), "{}", notice(cx));
    let file = test_model("BouncingBall");
    let path = file.clone();
    // The run reaches the stop time it was asked for, as a real one does.
    let t_end = view.read_with(cx, |w, _| w.session.t_end);
    let result = deep(move || compiled_then_simulated(&file, "BouncingBall", t_end, Vec::new()));
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |w, _| w.writing_walk()),
        "{}",
        notice(cx)
    );
    assert!(notice(cx).contains("in the background"), "{}", notice(cx));
    until(cx, "the walk", |cx| {
        view.read_with(cx, |w, _| {
            matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    assert!(!view.read_with(cx, |w, _| w.writing_walk()));
    assert!(notice(cx).contains("not proven"), "{}", notice(cx));
    assert_eq!(walk_stops(&view, cx).len(), 2);
    inside(cx, "walk-column", "walk", "the written walk's panel");
    // Export carries it, at the stop on screen.
    click(cx, "button:walk-next");
    click(cx, "button:walk-next");
    assert_eq!(
        view.read_with(cx, |w, _| w.exported_walk()),
        Some(("Written".to_owned(), Some(1)))
    );

    // Asked again (not *written again*, which the chooser now offers): the walk written is
    // opened, and nothing is written.
    std::fs::write(&chosen, "bad.json").unwrap();
    view.update(cx, |w, cx| w.close_walk(cx));
    view.update(cx, |w, cx| w.write_walk(cx));
    cx.run_until_parked();
    assert!(notice(cx).contains("written earlier"), "{}", notice(cx));
    assert!(!view.read_with(cx, |w, _| w.writing_walk()));
    assert_eq!(walk_stops(&view, cx).len(), 2);
    assert!(
        view.read_with(cx, |w, _| w.exported_walk_warning())
            .is_none()
    );

    // Checked against a run to another stop time, it says so, and so does its export
    // (sweep, 2026-12-23: it read the other run's numbers under its own sentences, and
    // the page presented it as current).
    let written_for = t_end;
    let other = written_for - 1.0;
    view.update(cx, |w, cx| {
        w.follow_link(&format!("hrw://simulate/{other}"), cx)
    });
    let file = test_model("BouncingBall");
    let path = file.clone();
    let result = deep(move || compiled_then_simulated(&file, "BouncingBall", other, Vec::new()));
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result }, cx)
    });
    cx.run_until_parked();
    let warned = view
        .read_with(cx, |w, _| w.exported_walk_warning())
        .unwrap_or_default();
    assert!(
        warned.contains(&format!("Written about the run to t = {written_for} s")),
        "{warned}"
    );

    // Its job folder removed, it is written again, and this writer's walk does not check.
    std::fs::remove_dir_all(jobs.join("walks")).unwrap();
    view.update(cx, |w, cx| w.close_walk(cx));
    click(cx, "tab:Simulation");
    click(cx, "button:run-walk");
    until(cx, "the refusal", |cx| {
        notice(cx).contains("was not written")
    });
    assert!(notice(cx).contains("does not resolve"), "{}", notice(cx));
    assert!(
        view.read_with(cx, |w, _| w.walk_state().is_none()),
        "nothing opened"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// **The walk chooser is the one place for walks** (Doug, 2026-12-23). With a model and no
/// walk, the panel is the chooser alone; its list ends with the walks that can be written.
/// *Write a model walk* starts the writer without simulating; the walk reads a parameter
/// from the compile (`param`) and quotes a source line; it opens, and the chooser lists it
/// and the model's other walks, a click opening one. Opening the model again opens its
/// model walk by itself. Must-fire: before, the list holds none, and the File menu has no
/// walk entries.
#[cfg(unix)]
#[test]
fn the_walk_chooser_writes_lists_and_opens_walks() {
    use hrw::walk_writer::Writer;
    use std::os::unix::fs::PermissionsExt;
    let mut app = app(115);
    app.executor().allow_parking();
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let scratch = std::env::temp_dir().join(format!("hrw-gpui-model-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let walk = serde_json::json!({
        "title": "What the ball is",
        "stops": [
            { "stage": "flatten", "path": ["variables", "e"],
              "text": "The restitution is {{param(e)}}: [[src: reinit(v, -e * pre(v))]]." },
        ],
    });
    std::fs::write(scratch.join("walk.json"), walk.to_string()).unwrap();
    let stand = scratch.join("writer.sh");
    std::fs::write(
        &stand,
        format!(
            "#!/bin/sh\ncp \"{}/walk.json\" \"$2/walk.json\"\n",
            scratch.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
    let jobs = scratch.join("bridge");
    view.update(cx, |w, _| {
        w.use_walk_writer(Writer::Stand(stand.clone()), jobs.clone())
    });

    show_walk_column(&view, cx);
    inside(
        cx,
        "walk-column",
        "contents",
        "the contents, with no walk open",
    );
    // With no run, Add to plot says to run the model first.
    let said = view.update(cx, |w, cx| {
        w.why_not_plottable_for_test(&["h".to_owned()], cx)
    });
    assert_eq!(said, Some("run the model first"));
    click(cx, "menu:File");
    assert!(find(cx, "menu-item:write-walk").is_none());
    assert!(find(cx, "menu-item:open-walk").is_none());
    click(cx, "menu:File");
    assert!(
        view.read_with(cx, |w, _| w.listed_walks().is_empty()),
        "none yet"
    );
    // The contents only list (Doug, 2026-12-25): writing is beside the source.
    assert!(
        find(cx, "walk-action:model").is_none(),
        "no write entry in the contents"
    );
    click(cx, "tab:Source");
    click(cx, "button:model-walk");
    assert!(
        view.read_with(cx, |w, _| w.session.run != Run::Going),
        "a model walk needs no run"
    );
    until(cx, "the model walk", |cx| {
        view.read_with(cx, |w, _| {
            matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    let stops = walk_stops(&view, cx);
    assert!(
        stops[0].prose().starts_with("The restitution is 0.8"),
        "{}",
        stops[0].prose()
    );
    click(cx, "button:walk-contents");
    assert_eq!(
        view.read_with(cx, |w, _| w.listed_walks()),
        ["Model: What the ball is"]
    );
    click(cx, "button:walk-back");
    // Opened again, the model shows its model walk, at its question.
    open(&view, "HarmonicOscillator", cx);
    assert!(
        view.read_with(cx, |w, _| w.walk_title().is_none()),
        "not this model's"
    );
    open(&view, "BouncingBall", cx);
    until(cx, "the model walk, by itself", |cx| {
        view.read_with(cx, |w, _| w.walk_title() == Some("What the ball is"))
    });
    assert!(matches!(
        view.read_with(cx, |w, _| w.walk_state().map(|(_, at)| at)),
        Some(None)
    ));
    // **The walk panel's chooser lists the model's walks and opens another** (Doug,
    // 2026-12-23: only the walk opened last could be seen). A second walk, a run's, is
    // published beside the first, among the committed walks (`walk_writer::walks_store`).
    let other = jobs
        .join("walks-store")
        .join("plain")
        .join("BouncingBall")
        .join("BouncingBall-hand");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(
        other.join("job.json"),
        r#"{"model": "BouncingBall", "kind": "simulation"}"#,
    )
    .unwrap();
    let hand = serde_json::json!({
        "title": "The second walk",
        "stops": [{ "stage": "flatten", "path": ["variables", "h"], "text": "The height." }],
    });
    std::fs::write(other.join("walk.json"), hand.to_string()).unwrap();
    std::fs::write(other.join("done.json"), "{}").unwrap();
    click(cx, "button:walk-contents");
    assert_eq!(
        view.read_with(cx, |w, _| w.listed_walks()),
        ["Model: What the ball is", "Run: The second walk"]
    );
    click(cx, "contents-walk:1");
    until(cx, "the second walk", |cx| {
        view.read_with(cx, |w, _| w.walk_title() == Some("The second walk"))
    });
    assert!(
        view.read_with(cx, |w, _| w.listed_walks().is_empty()),
        "the list closes on a choice"
    );
    click(cx, "button:walk-contents");
    click(cx, "contents-walk:0");
    until(cx, "the model walk again", |cx| {
        view.read_with(cx, |w, _| w.walk_title() == Some("What the ball is"))
    });
    // An export carries it, labelled; with it closed, still, being written for this text.
    assert_eq!(
        view.read_with(cx, |w, _| w.exported_walks()),
        (vec!["Model: What the ball is".to_owned()], 0)
    );
    view.update(cx, |w, cx| w.close_walk(cx));
    assert_eq!(
        view.read_with(cx, |w, _| w.exported_walks().0),
        ["Model: What the ball is"]
    );
    // **A draft never published is listed too, and opens** (Doug, 2026-12-30); an export
    // does not take it up by itself.
    let draft = jobs.join("walks").join("written").join("BouncingBall-new");
    std::fs::create_dir_all(&draft).unwrap();
    std::fs::write(
        draft.join("job.json"),
        r#"{"model": "BouncingBall", "kind": "simulation"}"#,
    )
    .unwrap();
    let text = hand.to_string().replace("The second walk", "A new walk");
    std::fs::write(draft.join("draft.json"), text).unwrap();
    // The contents on screen are read again when a walk appears.
    view.update(cx, |w, cx| w.watch_walk_file(cx));
    until(cx, "the draft in the contents", |cx| {
        view.read_with(cx, |w, _| w.listed_walks().len() == 3)
    });
    let labels = view.read_with(cx, |w, _| w.listed_walks());
    let at = labels.iter().position(|l| l == "Run: A new walk");
    let choice = match at.expect("the draft is listed") {
        1 => "contents-walk:1",
        2 => "contents-walk:2",
        other => panic!("listed at {other}: {labels:?}"),
    };
    click(cx, choice);
    until(cx, "the draft", |cx| {
        view.read_with(cx, |w, _| {
            w.walk_title() == Some("A new walk")
                && matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    view.update(cx, |w, cx| w.close_walk(cx));
    assert_eq!(
        view.read_with(cx, |w, _| w.exported_walks().0),
        ["Model: What the ball is"]
    );
    std::fs::remove_dir_all(&draft).unwrap();
    // **Written again** (Doug, 2026-12-23), the model walk is replaced only by a walk that
    // passes: one that does not resolve leaves the old one listed, and one that does takes
    // its place.
    let rewrite = |title: &str, path: &str| {
        let walk = serde_json::json!({
            "title": title,
            "stops": [{ "stage": "flatten", "path": ["variables", path], "text": "Again." }],
        });
        std::fs::write(scratch.join("walk.json"), walk.to_string()).unwrap();
    };
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };
    rewrite("A walk that does not resolve", "nothing_here");
    click(cx, "tab:Source");
    click(cx, "button:model-walk-again");
    until(cx, "the failed rewrite", |cx| {
        notice(cx).contains("was not written")
    });
    assert_eq!(
        view.read_with(cx, |w, _| w.listed_walks()),
        ["Model: What the ball is", "Run: The second walk"],
        "the old walk stays"
    );
    // Written again, it revises the walk it replaces, which is published in its place.
    let model_walk = view.read_with(cx, |w, _| w.listed_walk_files()[0].clone());
    rewrite("The ball, again", "e");
    click(cx, "tab:Source");
    click(cx, "button:model-walk-again");
    until(cx, "the new model walk", |cx| {
        view.read_with(cx, |w, _| w.walk_title() == Some("The ball, again"))
    });
    click(cx, "button:walk-contents");
    assert_eq!(
        view.read_with(cx, |w, _| w.listed_walks()),
        ["Model: The ball, again", "Run: The second walk"]
    );
    // Published to the committed walks of that bridge.
    assert!(
        model_walk.starts_with(jobs.join("walks-store")),
        "{}",
        model_walk.display()
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// **The contents group a model's walks, films and pages** (Doug, 2027-01-01): its file's
/// titles and questions are shown, a walk opens from them, **Contents** covers the open walk
/// and **Resume walk** returns to the stop it was at, and a page is asked of VS Code.
#[test]
fn the_contents_lead_to_walks_and_pages_and_back() {
    let mut app = app(93);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    let bridge = std::env::temp_dir().join(format!("hrw-contents-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bridge);
    let model = bridge
        .join("walks-store")
        .join("plain")
        .join("BouncingBall");
    for (folder, title) in [("one", "First walk"), ("two", "Second walk")] {
        let dir = model.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let stop =
            serde_json::json!({ "stage": "flatten", "path": ["variables", "h"], "text": "x" });
        let walk = serde_json::json!({ "title": title, "stops": [stop.clone(), stop] });
        std::fs::write(dir.join("walk.json"), walk.to_string()).unwrap();
        let job = r#"{"model": "BouncingBall", "kind": "cosimulation"}"#;
        std::fs::write(
            dir.join("job.json"),
            job.replace("cosimulation", "simulation"),
        )
        .unwrap();
        std::fs::write(dir.join("done.json"), "{}").unwrap();
    }
    let page = "examples/cosim/lateness_film.html";
    let contents = serde_json::json!({ "title": "The ball", "groups": [{ "title": "Start here", "entries": [
        { "walk": "two", "asks": "Why?", "film": { "text": "Film", "page": page } },
        { "walk": "one", "asks": "How?", "early": true } ] }] });
    std::fs::write(model.join("contents.json"), contents.to_string()).unwrap();
    view.update(cx, |w, _| {
        w.use_walk_writer(
            hrw::walk_writer::Writer::Stand(bridge.join("none")),
            bridge.clone(),
        )
    });
    open(&view, "BouncingBall", cx);
    show_walk_column(&view, cx);
    until(cx, "the contents", |cx| {
        view.read_with(cx, |w, _| w.listed_walks().len() == 2)
    });
    assert_eq!(
        view.read_with(cx, |w, _| w.listed_walks()),
        ["Run: Second walk", "Run: First walk"],
        "in the file's order"
    );
    inside(cx, "walk-column", "contents", "the contents");
    inside(cx, "contents", "contents-page:0", "the film's link");
    click(cx, "contents-walk:0");
    until(cx, "the walk", |cx| {
        view.read_with(cx, |w, _| {
            w.walk_title() == Some("Second walk")
                && matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    assert!(find(cx, "contents").is_none(), "the walk takes the column");
    click(cx, "button:walk-next");
    click(cx, "button:walk-next");
    let stop = |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.walk_state().unwrap().1);
    assert_eq!(stop(cx), Some(1));
    // Over the walk, and back to its stop: by the button, and by its own entry.
    for back in ["button:walk-back", "contents-walk:0"] {
        click(cx, "button:walk-contents");
        inside(cx, "walk-column", "contents", "over the walk");
        click(cx, back);
        assert!(find(cx, "contents").is_none(), "{back}");
        assert_eq!(stop(cx), Some(1), "{back}");
    }
    click(cx, "button:walk-contents");
    click(cx, "contents-page:0");
    let said = view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned());
    assert!(said.contains("lateness_film.html"), "{said}");
    let _ = std::fs::remove_dir_all(&bridge);
}

/// **Topics are there with no model open, and a plant's contents begin with those it builds
/// on** (Doug, 2027-01-01). A topic opens over the contents, and there is a way back.
#[test]
fn topics_come_before_a_plant_and_without_one() {
    let mut app = app(94);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    let bridge = std::env::temp_dir().join(format!("hrw-topics-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bridge);
    let store = bridge.join("walks-store");
    let write = |at: &str, contents: serde_json::Value| {
        let dir = store.join(at);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("contents.json"), contents.to_string()).unwrap();
    };
    let page = "examples/cosim/lateness_film.html";
    for name in ["other", "waiting"] {
        let entry = serde_json::json!({ "title": "E", "asks": "Why?", "film": { "text": "Film", "page": page } });
        write(
            &format!("topics/{name}"),
            serde_json::json!({ "title": name, "asks": "What?", "groups": [{ "title": "Start here", "entries": [entry] }] }),
        );
    }
    write(
        "plain/BouncingBall",
        serde_json::json!({ "title": "The ball", "builds_on": ["waiting"], "groups": [] }),
    );
    view.update(cx, |w, cx| {
        w.use_walk_writer(
            hrw::walk_writer::Writer::Stand(bridge.join("none")),
            bridge.clone(),
        );
        w.turn_to_contents(true, cx);
    });
    show_walk_column(&view, cx);
    let way_through = |cx: &mut VisualTestContext| {
        inside(cx, "contents", "contents-topic:other", "a topic");
        click(cx, "contents-topic:waiting");
        assert!(find(cx, "contents-topic:other").is_none(), "one topic");
        inside(cx, "contents", "contents-page:0", "its film");
        click(cx, "contents-page:0");
        let said = view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned());
        assert!(said.contains("lateness_film.html"), "{said}");
        click(cx, "button:topic-back");
        assert!(find(cx, "contents-page:0").is_none(), "back");
    };
    way_through(cx);
    open(&view, "BouncingBall", cx);
    let top = |cx: &mut VisualTestContext, name: &str| find(cx, name).unwrap().top();
    assert!(
        top(cx, "contents-topic:waiting") < top(cx, "contents-topic:other"),
        "what it builds on comes first"
    );
    way_through(cx);
    let _ = std::fs::remove_dir_all(&bridge);
}

/// **A topic's walk opens what it is about**, with no model open or with another, and the way
/// back from the walk is to the topic (Doug, 2027-01-01).
#[test]
fn a_topics_walk_opens_its_example() {
    let mut app = app(95);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    let bridge = std::env::temp_dir().join(format!("hrw-topic-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bridge);
    let store = bridge.join("walks-store");
    let write = |at: &str, what: serde_json::Value| {
        let file = store.join(at);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, what.to_string()).unwrap();
    };
    let entry = serde_json::json!({ "walk": "plain/BouncingBall/w", "example": "test-models/BouncingBall.mo", "asks": "Why?" });
    write(
        "topics/waiting/contents.json",
        serde_json::json!({ "title": "Waiting", "groups": [{ "title": "One", "entries": [entry] }] }),
    );
    write(
        "plain/BouncingBall/w/job.json",
        serde_json::json!({ "model": "BouncingBall", "kind": "model" }),
    );
    write(
        "plain/BouncingBall/w/walk.json",
        serde_json::json!({ "title": "The ball's walk", "question": "Why?", "stops": [{ "stage": "dae", "path": [], "text": "T", "why": "W" }] }),
    );
    view.update(cx, |w, cx| {
        let none = hrw::walk_writer::Writer::Stand(bridge.join("none"));
        w.use_walk_writer(none, bridge.clone());
        w.turn_to_contents(true, cx);
    });
    show_walk_column(&view, cx);
    click(cx, "contents-topic:waiting");
    click(cx, "contents-walk:0");
    let asked = view.read_with(cx, |w, _| w.session.asked.as_ref().map(Asked::id));
    let asked = asked.expect("the example is opened");
    assert!(asked.ends_with("test-models/BouncingBall.mo"), "{asked:?}");
    inside(cx, "walk", "walk-title", "its walk is open");
    click(cx, "button:walk-contents");
    inside(
        cx,
        "contents",
        "button:topic-back",
        "the way back is to the topic",
    );
    let _ = std::fs::remove_dir_all(&bridge);
}

/// The plot legend's names are text that can be selected (to paste into a question), and
/// selecting one does not hide its curve; its dot does. What `session.json` records says
/// which curves are shown, and which walk stop is on screen.
#[test]
fn legend_names_select_and_the_session_names_the_curves_and_the_walk_stop() {
    let mut app = app(92);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    click(cx, "tab:view:Plots");
    let name = bounds(cx, "legend-name:v");
    let left = point(name.origin.x + px(1.0), name.center().y);
    // Just past the last letter, as a hand would end it.
    let right = point(name.origin.x + name.size.width - px(1.0), name.center().y);
    drag(cx, left, right);
    assert_eq!(selected(cx), "v");
    let shown = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, cx| w.snapshot_with_plots(cx))["simulation"]["shown"].clone()
    };
    assert_eq!(
        shown(cx),
        serde_json::json!(["h", "v"]),
        "selecting hid nothing"
    );
    click(cx, "legend:v");
    assert_eq!(
        shown(cx),
        serde_json::json!(["h"]),
        "the dot hides its curve"
    );
    assert_eq!(
        view.read_with(cx, |w, cx| w.snapshot_with_plots(cx))["walk"],
        Value::Null
    );

    let file = walk_file(
        "session",
        serde_json::json!({
            "title": "Recorded",
            "stops": [
                { "stage": "flatten", "path": ["variables", "h"], "text": "The height." },
                { "stage": "simulation", "plot": { "show": ["v"], "from": "start", "to": "end" },
                  "text": "The speed." },
            ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file.clone(), cx));
    cx.run_until_parked();
    let walk = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, cx| w.snapshot_with_plots(cx))["walk"].clone()
    };
    assert_eq!(walk(cx)["stop"], Value::Null, "at the question");
    assert_eq!(walk(cx)["stops"], 2);
    // The opening page is one of the places the arrows visit, between the last stop and the
    // first (Doug, 2026-12-28: they went round the stops and never came back to it).
    for (arrow, place, says) in [
        ("button:walk-next", Value::from(1), "on to the first stop"),
        ("button:walk-prev", Value::Null, "back to the question"),
        (
            "button:walk-prev",
            Value::from(2),
            "back again, the last stop",
        ),
        (
            "button:walk-next",
            Value::Null,
            "on from the last, the question",
        ),
    ] {
        click(cx, arrow);
        assert_eq!(walk(cx)["stop"], place, "{says}");
        let status = bounds(cx, "walk-status");
        assert!(f(status.size.width) > 0.0, "{says}");
    }
    click(cx, "button:walk-next");
    click(cx, "button:walk-next");
    let now = walk(cx);
    assert_eq!(now["title"], "Recorded");
    assert_eq!(now["stop"], 2);
    assert!(
        now["place"]
            .as_str()
            .unwrap_or_default()
            .starts_with("Simulation: v"),
        "{now}"
    );
    assert_eq!(shown(cx), serde_json::json!(["v"]), "the stop's curves");
}

/// **A walk opens with what to read first** (Doug, 2026-12-24): before stop 1, the
/// question and then *Before you start*, each prerequisite with its verified reading as a
/// link, and one with no reading on the list saying so. Must-fire: a walk whose block was
/// lost would open on its question alone, and this reads the note itself.
#[test]
fn a_walk_opens_with_what_to_read_first() {
    let mut app = app(41);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    open(&view, "BouncingBall", cx);
    let file = walk_file(
        "before",
        serde_json::json!({
            "title": "Before you start",
            "question": "Where does the height come from?",
            "prerequisites": [
                { "concept": "Scanning", "why": "The walk shows tokens.", "read": "crafting-interpreters-4" },
                { "concept": "Parol", "why": "The parser is generated." },
            ],
            "stops": [
                { "stage": "flatten", "path": ["variables", "h"], "text": "The height." },
            ],
        }),
    );
    view.update(cx, |w, cx| w.open_walk(file, cx));
    cx.run_until_parked();
    let note = view
        .read_with(cx, |w, _| w.walk_prose_note())
        .expect("the question is drawn as a note");
    let text = format!("{:?}", note.read_with(cx, |n, _| n.blocks().to_vec()));
    assert!(text.contains("Where does the height come from?"), "{text}");
    assert!(text.contains(hrw::prerequisites::HEADING), "{text}");
    assert!(
        text.contains("https://craftinginterpreters.com/scanning.html"),
        "the reading is a link: {text}"
    );
    assert!(text.contains(hrw::prerequisites::NO_READING), "{text}");
}

/// The tank-level plant and a scenario that couples it in lockstep, as
/// `examples/cosim/tank-level` does, in a fresh folder.
fn tank_scenario(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("hrw-gpui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("TankLevel.mo"),
        "model TankLevel\n  parameter Real A = 2.0;\n  parameter Real k = 0.4;\n  input Real q_in;\n  \
         Real h(start = 0.5, fixed = true);\n  Real q_out;\nequation\n  q_out = k * sqrt(max(h, 0));\n  \
         A * der(h) = q_in - q_out;\nend TankLevel;\n",
    )
    .unwrap();
    let scenario = folder.join("rumoca-scenario.toml");
    std::fs::write(
        &scenario,
        "[rumoca]\nversion = \"1\"\n[model]\nfile = \"TankLevel.mo\"\nname = \"TankLevel\"\n\
         [sim]\ndt = 0.1\nmode = \"lockstep\"\n[locals.inflow]\ntype = \"float\"\ndefault = 0.0\n\
         [signals.model_inputs]\nq_in = \"local:inflow\"\n[input]\nmode = \"keyboard\"\n",
    )
    .unwrap();
    scenario
}

/// **A scenario opens with a co-simulation's controls, and its plot grows as passes
/// arrive** (`docs/cosimulation-plan.md`, step 3). The Simulation tab offers Rumoca's
/// pacings and *Start co-simulation* instead of a stop time and ▶; starting one asks the
/// worker for it; each batch of passes extends the plot without replacing it, so what
/// the reader chose in it stays; Stop and the run's end leave the passes on screen. (The
/// passes here are the worker's messages as a test supplies them; the loop itself, over
/// UDP with a controller, is `hrw::cosim`'s test.)
#[test]
fn a_scenario_is_co_simulated_with_a_growing_plot() {
    use hrw::cosim::{Pass, SimPacingMode, StepRow};
    let scenario = tank_scenario("cosim");
    let answer = {
        let scenario = scenario.clone();
        deep(move || hrw::worker::compile_scenario(&scenario, Vec::new())).expect("no library")
    };
    let mut app = app(11);
    let (view, cx) = window(&mut app);
    view.update(cx, |w, cx| w.open_scenario(scenario.clone(), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.update(cx, |w, cx| {
        w.show(Tab::Stage(StageKind::Simulation), None, cx)
    });
    cx.run_until_parked();

    inside(
        cx,
        "right",
        "cosim-controls",
        "a scenario's run is a co-simulation",
    );
    assert!(
        find(cx, "t-end").is_none(),
        "a co-simulation has no stop time"
    );
    view.read_with(cx, |w, _| {
        assert!(!w.session.can_simulate(), "no batch run of a scenario");
        assert!(w.session.can_cosimulate());
    });

    modelica(cx);
    inside(
        cx,
        "source-name",
        "source-scenario",
        "the source says which scenario the model came from",
    );
    click(cx, "tab:Simulation");
    // This scenario has no controller connection, which the tab says before a run is
    // started, and says what that means for the pacing chosen (Doug, 2026-12-29).
    inside(cx, "right", "no-controller", "no controller can connect");
    let note = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.session.no_controller_note())
            .expect("a warning")
    };
    assert!(note(cx).contains("cannot advance"), "lockstep waits");
    click(cx, "button:pacing");
    click(cx, "pacing:as_fast_as_possible");
    assert!(!note(cx).contains("cannot advance"), "this pacing runs");
    view.read_with(cx, |w, _| {
        assert_eq!(w.session.pacing, SimPacingMode::AsFastAsPossible)
    });
    // F5 starts a scenario's co-simulation, as it starts a model's run.
    cx.simulate_keystrokes("f5");
    view.read_with(cx, |w, _| assert!(w.session.cosim_running()));
    inside(
        cx,
        "right",
        "run-not-yet",
        "before a pass, it says what it waits for",
    );

    // Each pass carries one solver step covering it, so the step-size and order plots
    // grow with the run.
    let pass = |n: u64| Pass {
        pass: n,
        time: 0.1 * n as f64,
        values: vec![
            ("h".to_owned(), 0.5 - 0.001 * n as f64),
            ("q_in".to_owned(), 0.0),
        ],
        steps: vec![StepRow {
            start: 0.1 * (n - 1) as f64,
            t: 0.1 * n as f64,
            h: 0.1,
            order: 1,
        }],
        ..Pass::default()
    };
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::CoSimPasses {
                scenario: scenario.clone(),
                passes: (1..=10).map(pass).collect(),
            },
            cx,
        )
    });
    cx.run_until_parked();
    let plots = view
        .read_with(cx, |w, _| w.plots())
        .expect("the first passes make the plot");
    assert_eq!(plots.read_with(cx, |p, _| p.full_span()).1, 1.0);
    assert_eq!(plots.read_with(cx, |p, _| p.solver_step_count()), 10);
    let axis =
        |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.trajectory_axis().to_owned());
    let linear = axis(cx);
    plots.update(cx, |p, cx| p.set_log(true, cx));
    let logarithmic = axis(cx);
    assert_ne!(logarithmic, linear);

    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::CoSimPasses {
                scenario: scenario.clone(),
                passes: (11..=20).map(pass).collect(),
            },
            cx,
        )
    });
    cx.run_until_parked();
    let grown = view.read_with(cx, |w, _| w.plots()).expect("still plotted");
    assert_eq!(grown.entity_id(), plots.entity_id(), "grown, not replaced");
    assert_eq!(grown.read_with(cx, |p, _| p.full_span()).1, 2.0);
    assert_eq!(
        grown.read_with(cx, |p, _| p.solver_step_count()),
        20,
        "the solver's steps grow with the run"
    );
    assert_eq!(axis(cx), logarithmic, "a logarithmic axis still says so");
    inside(cx, "right", "cosim-passes", "how far the run has got");

    // When drawing takes long, passes that follow at once are counted and drawn later,
    // with no answer to prompt it: a run stopped at a breakpoint sends none.
    view.update(cx, |w, cx| {
        w.session.drawing_takes(std::time::Duration::from_secs(1));
        w.hear_last(
            FromWorker::CoSimPasses {
                scenario: scenario.clone(),
                passes: (21..=22).map(pass).collect(),
            },
            cx,
        );
        assert_eq!(w.session.cosim_passes(), 22);
    });
    cx.run_until_parked();
    let drawn = |cx: &mut VisualTestContext| grown.read_with(cx, |p, _| p.solver_step_count());
    assert_eq!(drawn(cx), 20, "not drawn at once");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    assert_eq!(drawn(cx), 22, "and never left out");

    // A lockstep run whose controller has finished waits for ever, and says what to do. This
    // run is `as_fast_as_possible`, which waits for nobody, so it says nothing.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    assert!(find(cx, "cosim-quiet").is_none());

    click(cx, "button:cosim-stop");
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::CoSimEnded {
                scenario: scenario.clone(),
                result: Ok(22),
            },
            cx,
        )
    });
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(!w.session.cosim_running());
        assert!(w.session.can_cosimulate(), "it can be run again");
        assert_eq!(w.session.cosim_passes(), 22, "the passes stay on screen");
    });
    let _ = std::fs::remove_dir_all(scenario.parent().unwrap());
}

/// **A realtime co-simulation draws how far its plant is behind the clock**, with the pass that
/// got no command marked, and says both on hover; a lockstep run has no such plot (Doug,
/// 2026-12-30).
#[test]
fn a_realtime_co_simulation_shows_the_plant_behind_the_clock() {
    use hrw::cosim::{Pass, SimPacingMode, simulation_json};
    let passes: Vec<Pass> = (1..=10_u64)
        .map(|n| Pass {
            pass: n,
            time: 0.1 * n as f64,
            values: vec![("h".to_owned(), 0.5)],
            received: if n == 4 {
                Vec::new()
            } else {
                vec![("local:inflow".to_owned(), 0.5)]
            },
            wall: Some(0.102 * (n - 1) as f64),
            ..Pass::default()
        })
        .collect();
    let counts = |pacing| {
        let data = simulation_json(&passes, Some(&Ok(10)), pacing);
        hrw_gpui::plots::Plots::new(&data)
            .expect("plots")
            .clock_counts()
    };
    assert_eq!(counts(SimPacingMode::Realtime), (10, 1));
    assert_eq!(counts(SimPacingMode::Lockstep), (0, 0));
}

/// **A lockstep run whose controller has finished says that it is waiting, and what to do**
/// (Doug, 2026-12-29: his controller had finished, and *Stop* stayed enabled with nothing to
/// say why). Not before two seconds without a pass; a new pass takes the note away, and so
/// does *Stop*.
#[test]
fn a_co_simulation_that_makes_no_more_passes_says_so() {
    use hrw::cosim::Pass;
    let scenario = tank_scenario("cosim-quiet");
    let answer = {
        let scenario = scenario.clone();
        deep(move || hrw::worker::compile_scenario(&scenario, Vec::new())).expect("no library")
    };
    let mut app = app(182);
    let (view, cx) = window(&mut app);
    resize(cx, 1600.0, 900.0);
    view.update(cx, |w, cx| {
        w.open_scenario(scenario.clone(), cx);
        w.hear_last(answer, cx);
    });
    cx.run_until_parked();
    click(cx, "tab:Simulation");
    click(cx, "button:cosimulate");

    let pass = |n: u64| Pass {
        pass: n,
        time: 0.1 * n as f64,
        values: vec![("h".to_owned(), 0.5)],
        ..Pass::default()
    };
    let hear = |cx: &mut VisualTestContext, message: FromWorker| {
        view.update(cx, |w, cx| w.hear_last(message, cx));
        cx.run_until_parked();
    };
    let passes = |passes: Vec<Pass>| FromWorker::CoSimPasses {
        scenario: scenario.clone(),
        passes,
    };
    // One second at a time, because the window counts them.
    let wait = |cx: &mut VisualTestContext, seconds: u64| {
        for _ in 0..seconds {
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            cx.run_until_parked();
        }
    };
    let says = |cx: &mut VisualTestContext| find(cx, "cosim-quiet").is_some();

    wait(cx, 5);
    assert!(
        !says(cx),
        "before the first pass the tab says something else"
    );
    hear(cx, passes(vec![pass(1)]));
    wait(cx, 1);
    assert!(!says(cx), "one second is not long");
    wait(cx, 1);
    assert!(says(cx), "two seconds without a pass");
    inside(cx, "right", "cosim-quiet", "why the run has not ended");

    hear(cx, passes(vec![pass(2)]));
    assert!(!says(cx), "a pass came");
    wait(cx, 3);
    assert!(says(cx), "and none after it");

    click(cx, "button:cosim-stop");
    assert!(!says(cx), "it has been asked to stop");
    let _ = std::fs::remove_dir_all(scenario.parent().unwrap());
}

/// Run a co-simulation in the window `view` to its end: `passes` arrive, then the end.
fn co_simulate(
    view: &Entity<HrwWindow>,
    scenario: &Path,
    passes: Vec<hrw::cosim::Pass>,
    cx: &mut VisualTestContext,
) {
    let made = passes.len() as u64;
    click(cx, "button:cosimulate");
    view.update(cx, |w, cx| {
        let scenario = scenario.to_path_buf();
        w.hear_last(FromWorker::CoSimPasses { scenario, passes }, cx);
    });
    view.update(cx, |w, cx| {
        let scenario = scenario.to_path_buf();
        w.hear_last(
            FromWorker::CoSimEnded {
                scenario,
                result: Ok(made),
            },
            cx,
        );
    });
    cx.run_until_parked();
}

/// **A co-simulation walk is written about the run that ended, and keeps it**
/// (2026-12-27). With a stand-in for Claude, *Write a walk for the co-simulation* writes a
/// walk whose numbers are read from that run, the solver's order among them; the walk's
/// folder keeps the run (`run.json`). After another co-simulation, opening the walk puts
/// its own run back on the Simulation tab and checks against that. Must-fire: a walk whose
/// kept run is missing is refused, and so is opening one while a co-simulation runs.
#[cfg(unix)]
#[test]
fn a_co_simulation_walk_is_written_and_keeps_its_run() {
    use hrw::cosim::{Pass, StepRow};
    use hrw::walk_writer::Writer;
    use std::os::unix::fs::PermissionsExt;
    let scenario = tank_scenario("cosim-walk");
    let answer = {
        let scenario = scenario.clone();
        deep(move || hrw::worker::compile_scenario(&scenario, Vec::new())).expect("no library")
    };
    let mut app = app(12);
    app.executor().allow_parking();
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 1000.0);
    view.update(cx, |w, cx| w.open_scenario(scenario.clone(), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();

    let scratch =
        std::env::temp_dir().join(format!("hrw-gpui-cosim-walk-writer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let walk = serde_json::json!({
        "title": "The tank, pass by pass",
        "stops": [
            { "stage": "simulation", "plot": { "show": ["h"], "from": "start", "to": "end" },
              "text": "h is {{at(h, start)}} after the first pass; the solver's order at 0.55 s \
                       is {{at(solver.order, 0.55)}}." },
        ],
    });
    std::fs::write(scratch.join("walk.json"), walk.to_string()).unwrap();
    let stand = scratch.join("writer.sh");
    std::fs::write(
        &stand,
        format!(
            "#!/bin/sh\ncp \"{}/walk.json\" \"$2/walk.json\"\n",
            scratch.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).unwrap();
    let jobs = scratch.join("bridge");
    view.update(cx, |w, _| {
        w.use_walk_writer(Writer::Stand(stand.clone()), jobs.clone())
    });
    let notice = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
    };

    // Each pass one step of order 1 at first, then 2: what the walk's mark reads.
    let run = |level: f64| -> Vec<Pass> {
        (1..=10_u64)
            .map(|n| Pass {
                pass: n,
                time: 0.1 * n as f64,
                values: vec![
                    ("h".to_owned(), level - 0.001 * n as f64),
                    ("q_in".to_owned(), 0.0),
                ],
                steps: vec![StepRow {
                    start: 0.1 * (n - 1) as f64,
                    t: 0.1 * n as f64,
                    h: 0.1,
                    order: if n <= 5 { 1 } else { 2 },
                }],
                ..Pass::default()
            })
            .collect()
    };
    // Before any co-simulation, its report says it has no run: not run, never failed.
    let page = Path::new(hrw::bridge::BRIDGE_DIR).join("reports/TankLevel.html");
    let _ = std::fs::remove_file(page.with_extension("json"));
    click(cx, "menu:File");
    click(cx, "menu-item:export-report");
    until(cx, "the page", |cx| {
        notice(cx).contains("waiting for VS Code")
    });
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(page.with_extension("json")).expect("the page's data"),
    )
    .expect("JSON");
    let simulation = &data["simulation"];
    assert!(simulation["error"].is_null(), "not a failure: {simulation}");
    assert!(
        simulation["not_run"]
            .as_str()
            .is_some_and(|why| why.contains("scenario")),
        "{simulation}"
    );

    click(cx, "tab:Simulation");
    co_simulate(&view, &scenario, run(0.5), cx);
    show_walk_column(&view, cx);
    click(cx, "button:cosim-walk");
    assert!(notice(cx).contains("in the background"), "{}", notice(cx));
    until(cx, "the walk", |cx| {
        view.read_with(cx, |w, _| {
            matches!(w.walk_state(), Some((WalkState::Ready(_), _)))
        })
    });
    assert!(notice(cx).contains("not proven"), "{}", notice(cx));
    let prose = |cx: &mut VisualTestContext| {
        view.read_with(cx, |w, _| match w.walk_state() {
            Some((WalkState::Ready(stops), _)) => stops[0].prose(),
            other => panic!("not ready: {other:?}"),
        })
    };
    assert!(
        prose(cx).contains("0.499"),
        "read from the run: {}",
        prose(cx)
    );
    assert!(prose(cx).contains("order at 0.55 s is 2"), "{}", prose(cx));

    // The walk's folder keeps the run.
    let store = jobs.join("walks-store").join("plain").join("TankLevel");
    let folder = std::fs::read_dir(&store)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.to_string_lossy().contains("-cosim-"))
        .expect("the walk's folder");
    assert!(folder.join("run.json").is_file(), "the run is kept");
    let walk_file = folder.join("walk.json");

    // Its report (2026-12-27): the co-simulation is the Simulation tab, each pass's
    // exchange is in the data beside the page, and the run's walk goes with it.
    let page = Path::new(hrw::bridge::BRIDGE_DIR).join("reports/TankLevel.html");
    let _ = std::fs::remove_file(&page);
    click(cx, "menu:File");
    click(cx, "menu-item:export-report");
    until(cx, "the page", |cx| {
        notice(cx).contains("waiting for VS Code")
    });
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(page.with_extension("json")).expect("the page's data"),
    )
    .expect("JSON");
    let settings = data["simulation"]["settings"].as_str().unwrap_or_default();
    assert!(
        settings.contains("Co-simulation (lockstep), stopped: 10 passes"),
        "{settings}"
    );
    assert_eq!(
        data["simulation"]["diagnostics"]["steps"]
            .as_array()
            .map(Vec::len),
        Some(10)
    );
    assert_eq!(
        data["cosimulation"]["passes"].as_array().map(Vec::len),
        Some(10)
    );
    assert_eq!(data["cosimulation"]["pacing"], "lockstep");
    let scenario_text = data["cosimulation"]["scenario_text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        scenario_text.contains("[signals.model_inputs]"),
        "{scenario_text}"
    );
    assert_eq!(data["walk"]["title"], "The tank, pass by pass");

    // Another co-simulation, with other levels; opening the walk puts its own run back.
    view.update(cx, |w, cx| w.close_walk(cx));
    co_simulate(&view, &scenario, run(0.8), cx);
    view.update(cx, |w, cx| w.open_walk(walk_file.clone(), cx));
    cx.run_until_parked();
    assert!(
        matches!(
            view.read_with(cx, |w, _| w.walk_state().map(|(s, _)| s.clone())),
            Some(WalkState::Ready(_))
        ),
        "checked against its own run"
    );
    assert!(prose(cx).contains("0.499"), "{}", prose(cx));
    view.read_with(cx, |w, _| {
        let shown = w.session.finished_cosim().expect("the kept run on screen");
        assert_eq!(shown.passes[0].values[0].1, 0.499);
    });

    // A new co-simulation puts another run on screen, so the walk closes and says why,
    // rather than be read against it.
    click(cx, "button:cosimulate");
    assert!(
        view.read_with(cx, |w, _| w.walk_state().is_none()),
        "the walk closed"
    );
    assert!(
        notice(cx).contains("co-simulation walk closed"),
        "{}",
        notice(cx)
    );

    // Must-fire: opened while a co-simulation runs, it is refused rather than checked
    // against that run; and with its kept run gone, it is refused.
    // No report of a run still going.
    click(cx, "menu:File");
    click(cx, "menu-item:export-report");
    assert!(
        notice(cx).contains("Stop the co-simulation first"),
        "{}",
        notice(cx)
    );
    view.update(cx, |w, cx| w.open_walk(walk_file.clone(), cx));
    cx.run_until_parked();
    let state = view.read_with(cx, |w, _| w.walk_state().map(|(s, _)| s.clone()));
    assert!(
        matches!(&state, Some(WalkState::Refused(why)) if why.contains("stop it")),
        "{state:?}"
    );
    click(cx, "button:cosim-stop");
    view.update(cx, |w, cx| {
        w.hear_last(
            FromWorker::CoSimEnded {
                scenario: scenario.clone(),
                result: Ok(0),
            },
            cx,
        )
    });
    // Another model's walk is refused, and its run does not reach this model's Simulation
    // tab on the way, though both scenarios have the same file name.
    view.update(cx, |w, cx| w.close_walk(cx));
    let job_file = folder.join("job.json");
    let job_text = std::fs::read_to_string(&job_file).unwrap();
    let mut job: Value = serde_json::from_str(&job_text).unwrap();
    job["model"] = "Heater".into();
    std::fs::write(&job_file, job.to_string()).unwrap();
    let passes = view.read_with(cx, |w, _| w.session.cosim_passes());
    view.update(cx, |w, cx| w.open_walk(walk_file.clone(), cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |w, _| w.session.cosim_passes()), passes);
    let state = view.read_with(cx, |w, _| w.walk_state().map(|(s, _)| s.clone()));
    assert!(!matches!(&state, Some(WalkState::Ready(_))), "{state:?}");
    std::fs::write(&job_file, job_text).unwrap();
    // A run kept from a scenario of another name is refused: the stage tabs would show
    // another preparation than the run's.
    view.update(cx, |w, cx| w.close_walk(cx));
    let kept = std::fs::read_to_string(folder.join("run.json")).unwrap();
    let mut other: Value = serde_json::from_str(&kept).unwrap();
    other["scenario"] = "other.toml".into();
    std::fs::write(folder.join("run.json"), other.to_string()).unwrap();
    view.update(cx, |w, cx| w.open_walk(walk_file.clone(), cx));
    cx.run_until_parked();
    let state = view.read_with(cx, |w, _| w.walk_state().map(|(s, _)| s.clone()));
    assert!(
        matches!(&state, Some(WalkState::Refused(why)) if why.contains("other.toml")),
        "{state:?}"
    );
    view.update(cx, |w, cx| w.close_walk(cx));
    std::fs::remove_file(folder.join("run.json")).unwrap();
    view.update(cx, |w, cx| w.open_walk(walk_file.clone(), cx));
    cx.run_until_parked();
    let state = view.read_with(cx, |w, _| w.walk_state().map(|(s, _)| s.clone()));
    assert!(
        matches!(&state, Some(WalkState::Refused(why)) if why.contains("run.json")),
        "{state:?}"
    );

    // A scenario edited since its compile is not run: the run would not be the one the
    // stage tabs show.
    let text = std::fs::read_to_string(&scenario).unwrap();
    std::fs::write(&scenario, format!("{text}\n# edited\n")).unwrap();
    click(cx, "button:cosimulate");
    assert!(!view.read_with(cx, |w, _| w.session.cosim_running()));
    assert!(
        notice(cx).contains("has changed since it was compiled"),
        "{}",
        notice(cx)
    );
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::fs::remove_dir_all(scenario.parent().unwrap());
}

/// **A scenario names its model, so the Model chooser is not offered** (sweep,
/// 2026-12-27), even when the model's file declares several: choosing another opened a
/// plain model in the scenario's place. The compile does offer a choice here, so the
/// test is not passing for want of one.
#[test]
fn a_scenarios_model_is_not_offered_a_chooser() {
    let scenario = tank_scenario("chooser");
    let model = scenario.with_file_name("TankLevel.mo");
    let text = std::fs::read_to_string(&model).unwrap();
    std::fs::write(
        &model,
        format!("{text}\nmodel Other\n  Real y = 1;\nend Other;\n"),
    )
    .unwrap();
    let answer = {
        let scenario = scenario.clone();
        deep(move || hrw::worker::compile_scenario(&scenario, Vec::new())).expect("no library")
    };
    let mut app = app(13);
    let (view, cx) = window(&mut app);
    view.update(cx, |w, cx| w.open_scenario(scenario.clone(), cx));
    view.update(cx, |w, cx| w.hear_last(answer, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        let offered = w
            .session
            .compiled
            .as_ref()
            .and_then(|c| c.model_choice.as_ref())
            .map_or(0, |choice| choice.candidates.len());
        assert_eq!(offered, 2, "the file declares two models");
        assert!(
            w.session.model_choice().is_none(),
            "but the scenario named one"
        );
    });
    let _ = std::fs::remove_dir_all(scenario.parent().unwrap());
}

// ---- The chat (charter Decision 26) ----

/// **A question and its answer, as the reader sees them**, beside whatever is on the
/// right: a question says what it waits for; an answer that comes while the chat is hidden
/// is announced; and a corrected answer replaces the first.
#[test]
fn the_chat_shows_a_question_and_its_answer() {
    let mut app = app(302);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 900.0);
    open(&view, "BouncingBall", cx);
    // In a narrow window the status is still whole, on a line of its own.
    let whole = bounds(cx, "chat-status").size.width;
    resize(cx, 760.0, 900.0);
    inside(cx, "chat-column", "chat-status", "a narrow window");
    assert_eq!(bounds(cx, "chat-status").size.width, whole);
    resize(cx, 1400.0, 900.0);
    modelica(cx);
    ask(cx, "Why does it bounce?");
    inside(cx, "chat", "turn-waits:1", "what it waits for");
    bounds(cx, "source-line:1"); // the source is still beside it
    let waits = view.read_with(cx, |w, _| w.chat().waits(&w.chat().turns[0]));
    assert!(waits.contains("Type ? in the VS Code chat"), "{waits}");

    cx.simulate_keystrokes("ctrl-b");
    assert!(find(cx, "chat").is_none());
    answer(&view, 1, "Because of `reinit`.", cx);
    let notice = said(&view, cx);
    assert!(notice.contains("answered question 1"), "{notice}");
    assert!(find(cx, "chat").is_none(), "and the layout is left alone");
    cx.simulate_keystrokes("ctrl-b");
    inside(cx, "chat", "turn-answer:1", "the answer");
    assert!(find(cx, "turn-waits:1").is_none());

    answer(&view, 1, "Because of `reinit(v, -e*pre(v))`.", cx);
    let note = view.read_with(cx, |w, _| w.answer_note(1).expect("drawn"));
    let words = note.read_with(cx, |n, _| format!("{:?}", n.blocks()));
    assert!(words.contains("-e*pre(v)"), "{words}");
    // A second window on the same folder has the whole conversation, and calls none of it
    // new, even with the chat hidden.
    let folder = view.read_with(cx, |w, _| w.chat().folder.clone());
    view.update(cx, |w, cx| {
        w.follow_link("hrw://source/1", cx); // clears the status line
        w.toggle_chat_column(cx);
        w.use_chat_folder(folder);
        for _ in 0..3 {
            w.look_at_chat(cx);
        }
    });
    cx.run_until_parked();
    assert_eq!(said(&view, cx), "", "history is not news");
    assert!(view.read_with(cx, |w, _| w.answer_note(1).is_some()));
}

/// **"Why did this suddenly increase?"** (Doug, 2026-12-27): a place on a curve is pointed
/// at by a right click, or a stretch by a drag with Shift; the question carries what the
/// run recorded there and the equation behind it; the mark goes when the question is sent,
/// and a click on the question brings it back.
#[test]
fn a_place_on_a_plot_is_pointed_at() {
    let mut app = app(330);
    let (view, cx) = window(&mut app);
    resize(cx, 1500.0, 950.0);
    open(&view, "BouncingBall", cx);
    let run = |cx: &mut VisualTestContext| {
        start_simulation(cx);
        let path = test_model("BouncingBall");
        let result = {
            let file = path.clone();
            deep(move || compiled_then_simulated(&file, "BouncingBall", 1.0, Vec::new()))
        };
        view.update(cx, |w, cx| {
            w.hear_last(FromWorker::Simulated { path, result }, cx);
        });
        cx.run_until_parked();
        view.update(cx, |w, cx| w.follow_link("hrw://plot/v", cx));
        cx.run_until_parked();
        view.read_with(cx, |w, _| w.plots().expect("plots"))
    };
    let plots = run(cx);
    let samples = plots.read_with(cx, |p, _| {
        let all = hrw_gpui::plots::CurvePlace {
            name: "v".into(),
            from: 0,
            to: 400,
        };
        p.samples(&all)
    });
    let after = samples
        .windows(2)
        .position(|w| w[1].1 > w[0].1.map(|v| v + 1.0))
        .expect("a bounce")
        + 1;
    let at = |cx: &mut VisualTestContext, i: usize| {
        plots
            .read_with(cx, |p, _| p.where_is("v", i))
            .expect("drawn")
    };

    let place = at(cx, after);
    cx.simulate_mouse_down(place, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:point-at-curve");
    assert!(find(cx, "plot-menu").is_none());
    let marked = |cx: &mut VisualTestContext| plots.read_with(cx, |p, _| p.marked().cloned());
    let mark = marked(cx).expect("marked");
    // Several samples share the jump's pixel; whichever was taken, the event is included.
    assert!(mark.name == "v" && mark.from == mark.to, "{mark:?}");
    assert!(mark.from.abs_diff(after) <= 3, "{mark:?}");
    let focus = bridge_file("focus.json");
    assert_eq!(focus["kind"], "curve");
    assert_eq!(
        focus["curve"]["set_at_events"][0]["reinit"],
        "v := -(e*pre(v))"
    );
    let events = focus["curve"]["events"].as_array().expect("events");
    assert!(!events.is_empty(), "{focus}");
    assert_eq!(events[0]["roots"][0]["text"], "h <= 0", "{focus}");

    ask(cx, "Why did this suddenly increase?");
    let question = asked_file(&view, 1, cx);
    assert_eq!(question["context"]["curve"]["variable"], "v");
    assert_eq!(question["place"]["point"]["at"]["kind"], "curve");
    assert_eq!(marked(cx), None, "sent, so no longer the subject");
    click(cx, "tab:DAE");
    click(cx, "turn-place:1");
    assert_eq!(said(&view, cx), "");
    assert_eq!(marked(cx), Some(mark), "marked again");

    // A stretch, dragged backwards; the plot does not move.
    let window = plots.read_with(cx, |p, _| p.on_screen().1);
    let (late, early) = (at(cx, after), at(cx, 5));
    let shift = Modifiers::shift();
    cx.simulate_mouse_down(late, MouseButton::Left, shift);
    cx.simulate_mouse_move(early, MouseButton::Left, shift);
    cx.simulate_mouse_up(early, MouseButton::Left, shift);
    cx.run_until_parked();
    let mark = marked(cx).expect("a stretch");
    assert!(mark.from <= 6 && mark.to + 1 >= after, "{mark:?}");
    assert_eq!(plots.read_with(cx, |p, _| p.on_screen().1), window);
    assert!(bridge_file("focus.json")["curve"]["samples_in_range"].as_u64() > Some(5));

    // **On a steep line** (Doug, 2026-12-28: a drag at a peak did nothing). The jump's two
    // samples are far apart on screen; halfway between them, the pointer is on the line.
    let middle = |a: Point<Pixels>, b: Point<Pixels>| point((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (before, end) = (at(cx, after - 1), at(cx, after));
    assert!((before.y - end.y).abs() > px(60.0), "steep");
    let halfway = middle(before, end);
    cx.simulate_mouse_down(halfway, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    click(cx, "menu-item:point-at-curve");
    let mark = marked(cx).expect("the line is near");
    assert!(mark.from.abs_diff(after) <= 3, "{mark:?}");

    // **Far from every curve**, a stretch takes the nearest one at the pointer's times, and
    // a right click, which says what it is on, offers nothing.
    let away = |p: Point<Pixels>| point(p.x, p.y + px(80.0));
    let (from, to) = (away(at(cx, 5)), away(at(cx, 20)));
    cx.simulate_mouse_down(from, MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    assert!(find(cx, "plot-menu").is_none());
    cx.simulate_mouse_down(from, MouseButton::Left, shift);
    cx.simulate_mouse_move(to, MouseButton::Left, shift);
    cx.simulate_mouse_up(to, MouseButton::Left, shift);
    cx.run_until_parked();
    let mark = marked(cx).expect("a stretch");
    assert!(
        mark.from.abs_diff(5) <= 1 && mark.to.abs_diff(20) <= 1,
        "{mark:?}"
    );

    // Another run is another run's samples: the point is dropped.
    run(cx);
    assert!(view.read_with(cx, |w, _| w.pointed_at().is_none()));
    assert_eq!(bridge_file("focus.json")["kind"], "none");
}

/// A long conversation shows its latest questions, and the earlier ones when asked.
#[test]
fn a_long_conversation_offers_its_earlier_questions() {
    let mut app = app(303);
    let (view, cx) = window(&mut app);
    resize(cx, 1400.0, 900.0);
    let folder = view.read_with(cx, |w, _| w.chat().folder.clone());
    for i in 0..35 {
        let question = serde_json::json!({ "question": format!("Question {i}?") });
        hrw::chat::write_question(&folder, &question).expect("written");
    }
    view.update(cx, |w, cx| {
        w.look_at_chat(cx);
        w.look_at_chat(cx);
    });
    cx.run_until_parked();
    let (chat, last) = (bounds(cx, "chat"), bounds(cx, "turn:35"));
    assert!(
        last.bottom() <= chat.bottom() && last.top() > chat.top(),
        "it opens at the end"
    );
    assert!(find(cx, "turn:5").is_none() && find(cx, "turn:6").is_some());
    view.update(cx, |w, cx| {
        let first = w.chat().turns[0].number;
        w.show_question(first, cx);
    });
    cx.run_until_parked();
    let (chat, first) = (bounds(cx, "chat"), bounds(cx, "turn:1"));
    assert!(
        first.top() >= chat.top() && first.bottom() <= chat.bottom(),
        "an earlier one is reached"
    );
}

/// **A click on what a question was asked about goes back there**: a line of the source, a
/// tree's row, and the same in a model that is no longer open. It says so when the place is
/// not as it was, and does not pretend.
#[test]
fn a_click_goes_back_to_where_a_question_was_asked() {
    let mut app = app(304);
    let (view, cx) = window(&mut app);
    resize(cx, 1500.0, 900.0);
    let tree = open_dae_tree(&view, cx);
    let row = row_of(&tree, "storage", cx);
    click(cx, &format!("tree-row:{row}"));
    // Opening a stage does not replace what was pointed at on purpose.
    click(cx, "tab:Flatten");
    assert_eq!(
        view.read_with(cx, |w, _| w.pointed_at().map(|p| p.target.clone())),
        Some("storage".to_owned())
    );
    ask(cx, "What is stored?");
    // Second: a line of the source, from another tab.
    modelica(cx);
    let line = bounds(cx, "line-number:3");
    let start = point(line.right() + px(13.0), line.center().y);
    drag(cx, start, start + point(px(90.0), px(0.0)));
    view.update(cx, |w, cx| w.point_at_selection(cx));
    cx.run_until_parked();
    inside(cx, "question-box", "pointing-at", "the line pointed at");
    ask(cx, "What is this line?");

    click(cx, "tab:Parse");
    click(cx, "turn-place:1");
    view.read_with(cx, |w, _| assert_eq!(w.tab(), Tab::Stage(StageKind::Dae)));
    let found = tree_of(&view, StageKind::Dae, cx).read_with(cx, |t, _| t.found_row());
    assert!(found.is_some(), "the row itself is marked");
    assert_eq!(said(&view, cx), "");
    click(cx, "turn-place:2");
    view.read_with(cx, |w, _| {
        assert_eq!(w.source_mark(), Some(3));
        assert_eq!(w.tab(), Tab::Source, "and its tab");
    });
    bounds(cx, "source-line:3");

    // From another model: it is opened, and the return ends once its compile is here.
    open(&view, "CartesianPendulum", cx);
    click(cx, "turn-place:1");
    assert!(view.read_with(cx, |w, _| w.is_returning()));
    let compiled = compile("BouncingBall");
    view.update(cx, |w, cx| w.hear_last(compiled, cx));
    cx.run_until_parked();
    view.read_with(cx, |w, _| {
        assert!(!w.is_returning());
        assert_eq!(w.tab(), Tab::Stage(StageKind::Dae));
    });
    assert_eq!(said(&view, cx), "");

    // Asked of another text: the tab is shown, the row is not, and it is said.
    let folder = view.read_with(cx, |w, _| w.chat().folder.clone());
    let mut old = asked_file(&view, 1, cx);
    old["place"]["model"]["text"] = "another".into();
    hrw::chat::write_question(&folder, &old).expect("written");
    let mut gone = asked_file(&view, 2, cx);
    gone["place"]["point"]["at"]["text"] = "nobody wrote this".into();
    hrw::chat::write_question(&folder, &gone).expect("written");
    view.update(cx, |w, cx| {
        w.look_at_chat(cx);
        w.go_back(3, cx);
    });
    let notice = said(&view, cx);
    assert!(notice.contains("text has changed"), "{notice}");
    view.update(cx, |w, cx| w.go_back(4, cx));
    let notice = said(&view, cx);
    assert!(notice.contains("Line 3 no longer says that"), "{notice}");
}

/// **A question asked at a walk's stop goes back to the stop**, with its run's curves and
/// their window; an edited walk, and a run that is not on screen, are said.
#[test]
fn a_click_goes_back_to_a_walks_stop_and_its_run() {
    let mut app = app(305);
    let (view, cx) = window(&mut app);
    resize(cx, 1500.0, 1000.0);
    open(&view, "BouncingBall", cx);
    run(&view, "BouncingBall", cx);
    let file = chat_folder().with_extension("walk.json");
    let walk = |name: &str| {
        serde_json::json!({ "title": "Ball", "stops": [
            { "stage": "flatten", "path": ["variables", "h"], "text": "The height." },
            { "stage": "simulation", "text": "It falls.",
              "plot": { "show": [name], "from": "0", "to": "0.5" } },
        ]})
    };
    std::fs::write(&file, walk("h").to_string()).expect("written");
    view.update(cx, |w, cx| {
        w.open_walk(file.clone(), cx);
        w.show_walk_stop(Some(1), cx);
    });
    cx.run_until_parked();
    let place = view.read_with(cx, |w, cx| w.question_place(cx));
    assert_eq!(place.says, "Stop 2 \u{b7} Plots, t = 0 to 0.5");
    ask(cx, "How fast?");

    view.update(cx, |w, cx| {
        w.close_walk(cx);
        w.follow_link("hrw://plot/v/0/1", cx);
    });
    cx.run_until_parked();
    click(cx, "turn-place:1");
    assert_eq!(said(&view, cx), "");
    view.read_with(cx, |w, cx| {
        assert_eq!(w.walk_state().expect("the walk is open").1, Some(1));
        let (curves, window, _) = w.plots().expect("plots").read(cx).on_screen();
        assert_eq!((curves, window), (vec!["h".to_owned()], (0.0, 0.5)));
    });

    // The walk edited since: its stop 2 is about something else, so it is not shown as the
    // place.
    std::fs::write(&file, walk("v").to_string()).expect("written");
    view.update(cx, |w, cx| {
        w.close_walk(cx);
        w.go_back(1, cx);
    });
    let notice = said(&view, cx);
    assert!(notice.contains("The walk was edited"), "{notice}");

    // No walk and no run: the tab, and what to do.
    let _ = std::fs::remove_file(&file);
    let compiled = compile("BouncingBall");
    view.update(cx, |w, cx| {
        w.close_walk(cx);
        w.open(Asked::File(test_model("BouncingBall")), cx);
        w.hear_last(compiled, cx);
    });
    cx.run_until_parked();
    view.update(cx, |w, cx| w.go_back(1, cx));
    let notice = said(&view, cx);
    assert!(
        notice.contains("walk it was asked in is no longer there"),
        "{notice}"
    );
    assert!(notice.contains("not on screen"), "{notice}");
}

/// An answer's link goes where it says, and one into a model is refused while another model
/// is on screen, where the same path would be something else. Text of an answer can be
/// pointed at, and says which answer it is from.
#[test]
fn an_answers_links_and_text_are_used_with_care() {
    let mut app = app(306);
    let (view, cx) = window(&mut app);
    resize(cx, 1500.0, 900.0);
    open(&view, "BouncingBall", cx);
    ask(cx, "Where?");
    answer(&view, 1, "On [line 3](hrw://source/3), I think.", cx);
    view.update(cx, |w, cx| w.follow_answer_link(1, "hrw://source/3", cx));
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), Some(3));
    open(&view, "CartesianPendulum", cx);
    view.update(cx, |w, cx| w.follow_answer_link(1, "hrw://source/3", cx));
    assert_eq!(view.read_with(cx, |w, _| w.source_mark()), None);
    let notice = said(&view, cx);
    assert!(notice.contains("about BouncingBall"), "{notice}");

    let words = bounds(cx, "turn-answer:1");
    let start = point(words.left() + px(4.0), words.top() + px(14.0));
    drag(cx, start, start + point(px(60.0), px(0.0)));
    assert!(!selected(cx).is_empty());
    view.update(cx, |w, cx| w.point_at_selection(cx));
    let from = bridge_file("focus.json").to_string();
    assert!(from.contains("answer to question 1"), "{from}");
}
