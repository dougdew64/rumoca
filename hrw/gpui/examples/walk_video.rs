//! Draw a video of a co-simulation walk without a screen:
//!
//! `cargo run --example walk_video -- <rumoca-scenario.toml> <walk.json> <out.mp4> [<chat folder> <question>]`
//!
//! The chat folder is a **copy** of the conversation's (this writes to it that Claude is
//! listening, as a session does), and `<question>` is the number of the one to show.
//!
//! The model's source first, then the run the walk kept, growing pass by pass, then each
//! stop. Every frame is HRW's own window, drawn as `shot` draws it, and `ffmpeg` joins
//! them. **Two things here are not what HRW does on a screen**: the time axis glides from
//! one stop's stretch to the next, where HRW jumps, and the walk stays open while its run
//! is replayed, where starting a co-simulation closes it.
//!
//! `STILLS=<folder>` saves one picture of each scene and makes no video. `PACE=1.5` holds
//! every scene half as long again. `CHAT_SPLIT` and `WALK_SPLIT` are the columns' shares
//! of the width. `SIZE=1920x1080` is the window; a frame has twice as many pixels each
//! way, and the video is made 2560 wide.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;

use gpui::{AppContext as _, HeadlessAppContext, WindowHandle, px, size};
use hrw::worker::{FromWorker, StageKind};
use hrw_gpui::session::Session;
use hrw_gpui::window::{HrwWindow, SourceView, Tab, WalkState};

const FPS: usize = 30;
/// Seconds: the source, the run growing, the whole run, and a glide between two stops.
const SOURCE: f64 = 10.0;
const GROWING: f64 = 14.0;
const WHOLE: f64 = 4.0;
const GLIDE: f64 = 2.5;
/// A stop as it opens, its text scrolling to the end if it is long, and its end.
const STOP: f64 = 10.0;
const SCROLL: f64 = 4.0;
const STOP_END: f64 = 3.0;

fn main() {
    // Rumoca needs a deep stack, and this draws on the thread that compiles.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(video)
        .expect("a thread")
        .join()
        .expect("the video was drawn");
}

/// An environment variable read as a number.
fn number(name: &str, otherwise: f64) -> f64 {
    std::env::var(name).map_or(otherwise, |v| v.parse().expect("a number"))
}

/// Where the frames go: to `ffmpeg`, or one picture a scene to a folder.
struct Film {
    cx: HeadlessAppContext,
    window: WindowHandle<HrwWindow>,
    out: PathBuf,
    stills: Option<PathBuf>,
    ffmpeg: Option<(Child, ChildStdin)>,
    frames: usize,
    pace: f64,
}

impl Film {
    fn update<R>(
        &mut self,
        f: impl FnOnce(&mut HrwWindow, &mut gpui::Context<HrwWindow>) -> R,
    ) -> R {
        let done = self
            .window
            .update(&mut self.cx, |w, _, cx| f(w, cx))
            .expect("the window is open");
        self.cx.run_until_parked();
        done
    }

    /// Draw the window as it is now, and show it for `count` frames.
    fn frame(&mut self, count: usize) {
        if self.stills.is_some() {
            return;
        }
        let picture = self
            .cx
            .capture_screenshot(self.window.into())
            .expect("a picture");
        let (_, pipe) = self.ffmpeg.get_or_insert_with(|| {
            let mut child = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo"])
                .args(["-pixel_format", "rgba", "-video_size"])
                .arg(format!("{}x{}", picture.width(), picture.height()))
                .args(["-framerate", &FPS.to_string(), "-i", "-"])
                // A silent sound track: GNOME's Video Player freezes on a video without one.
                .args([
                    "-f",
                    "lavfi",
                    "-i",
                    "anullsrc=r=48000:cl=stereo",
                    "-shortest",
                ])
                .args(["-c:a", "aac", "-b:a", "64k"])
                // Rounded with care, or every grey comes out faintly purple. In bt709, which
                // players take a video of this size to be in.
                .args([
                    "-vf",
                    "scale=2560:-2:flags=lanczos+accurate_rnd+full_chroma_int:\
                     out_color_matrix=bt709:out_range=tv,format=yuv420p",
                ])
                .args(["-c:v", "libopenh264", "-b:v", "12M", "-maxrate", "16M"])
                .args(["-g", "60", "-movflags", "+faststart"])
                .arg(&self.out)
                .stdin(Stdio::piped())
                .spawn()
                .expect("ffmpeg starts");
            let pipe = child.stdin.take().expect("its input");
            (child, pipe)
        });
        for _ in 0..count {
            pipe.write_all(picture.as_raw()).expect("ffmpeg takes it");
        }
        self.frames += count;
    }

    /// Hold what is on screen, or save it when only stills are wanted.
    fn hold(&mut self, name: &str, seconds: f64) {
        if let Some(folder) = &self.stills {
            let picture = self
                .cx
                .capture_screenshot(self.window.into())
                .expect("a picture");
            let file = folder.join(format!("{name}.png"));
            picture.save(&file).expect("the picture is written");
            println!("{}", file.display());
            return;
        }
        self.frame((seconds * self.pace * FPS as f64) as usize);
        println!("{name}: to {:.1} s", self.frames as f64 / FPS as f64);
    }
}

/// From 0 to 1, starting and stopping gently.
fn eased(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

/// The stretch a part of the way from one to another. Its length changes by equal ratios,
/// so a zoom from 60 s to 0.3 s does not spend itself in the first instant, and the place
/// that stays still on screen is the one both stretches share.
fn between(from: (f64, f64), to: (f64, f64), x: f64) -> (f64, f64) {
    let (a, b) = (from.1 - from.0, to.1 - to.0);
    let width = a * (b / a).powf(x);
    let moved = if (a - b).abs() < 1e-9 {
        x
    } else {
        (a - width) / (a - b)
    };
    let start = from.0 + (to.0 - from.0) * moved;
    (start, start + width)
}

fn video() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [scenario, walk, out, chat @ ..] = args.as_slice() else {
        panic!("usage: walk_video <rumoca-scenario.toml> <walk.json> <out.mp4> [<chat folder>]");
    };
    let scenario = std::fs::canonicalize(scenario).expect("the file");
    let walk = std::fs::canonicalize(walk).expect("the file");
    let shape = std::env::var("SIZE").unwrap_or_else(|_| "1920x1080".to_owned());
    let (width, height) = shape.split_once('x').expect("<width>x<height>");
    let side = |s: &str| px(s.parse::<f32>().expect("a number"));

    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    let window = cx
        .open_window(size(side(width), side(height)), |window, cx| {
            cx.new(|cx| HrwWindow::with_session(Session::without_worker(), window, cx).framed())
        })
        .expect("a headless window");
    let mut film = Film {
        cx,
        window,
        out: PathBuf::from(out),
        stills: std::env::var_os("STILLS").map(PathBuf::from),
        ffmpeg: None,
        frames: 0,
        pace: number("PACE", 1.0),
    };

    let compiled =
        hrw::worker::compile_scenario(&scenario, hrw::msl_roots()).expect("the libraries");
    film.update(|w, cx| {
        let mut layout = hrw_gpui::settings::Layout::default();
        layout.chat_split = number("CHAT_SPLIT", layout.chat_split.into()) as f32;
        layout.walk_split = number("WALK_SPLIT", layout.walk_split.into()) as f32;
        w.set_layout(layout, cx);
        w.open_scenario(scenario.clone(), cx);
        w.hear_last(compiled, cx);
    });
    if let Some(folder) = chat.first() {
        film.update(|w, cx| {
            let folder = PathBuf::from(folder);
            std::fs::write(folder.join("listening"), "").expect("the copy is written to");
            w.use_chat_folder(folder);
            // An answer is taken in once two looks agree.
            w.look_at_chat(cx);
            w.look_at_chat(cx);
        });
        if let Some(question) = chat.get(1) {
            let question = question.parse().expect("a question's number");
            // Drawn once first: a place to scroll to is known only from what was drawn.
            let _ = film.cx.capture_screenshot(film.window.into());
            film.update(|w, cx| w.show_question(question, cx));
        }
    }
    film.update(|w, cx| w.open_walk(walk.clone(), cx));
    let stops = film.update(|w, _| match w.walk_state() {
        Some((WalkState::Ready(stops), _)) => stops.clone(),
        other => panic!("the walk is not ready: {other:?}"),
    });

    film.update(|w, cx| w.show_source(SourceView::Modelica, cx));
    film.hold("0-source", SOURCE);
    grow(&mut film, &scenario, &walk);
    film.hold("1-whole-run", WHOLE);

    let mut last: Option<(f64, f64)> = None;
    for (i, stop) in stops.iter().enumerate() {
        film.update(|w, cx| w.show_walk_stop(Some(i), cx));
        if let Some(plot) = &stop.plot {
            let to = (plot.from, plot.to);
            if let Some(from) = last.filter(|from| *from != to) {
                glide(&mut film, &plot.show, from, to);
            }
            last = Some(to);
        }
        // Long enough to look and read the first lines; a viewer pauses to read it all.
        let name = format!("stop-{}", i + 1);
        film.hold(&name, STOP);
        scroll_walk(&mut film);
        film.hold(&format!("{name}-end"), STOP_END);
    }

    if let Some((mut child, pipe)) = film.ffmpeg.take() {
        drop(pipe);
        assert!(child.wait().expect("ffmpeg ends").success());
        println!("{}", film.out.display());
    }
}

/// **The run the walk kept, arriving again**: its recorded passes reach the window as the
/// worker's messages do, a few a frame.
fn grow(film: &mut Film, scenario: &Path, walk: &Path) {
    let run = hrw::walk_writer::written_recording(walk)
        .expect("a co-simulation walk keeps its run")
        .and_then(|value| hrw::cosim::read_recording(&value))
        .expect("the recording reads");
    film.update(|w, cx| {
        w.session.pacing = run.pacing;
        w.session.cosimulate(None).expect("it starts");
        w.show(Tab::Stage(StageKind::Simulation), Some("Plots"), cx);
    });
    let frames = (GROWING * film.pace * FPS as f64) as usize;
    let count = run.passes.len();
    for i in 0..frames {
        let passes = run.passes[count * i / frames..count * (i + 1) / frames].to_vec();
        let scenario = scenario.to_path_buf();
        if !passes.is_empty() {
            film.update(|w, cx| w.hear_last(FromWorker::CoSimPasses { scenario, passes }, cx));
        }
        film.frame(1);
        if i == frames / 2 && film.stills.is_some() {
            film.hold("0-growing", 0.0);
        }
    }
    let (scenario, result) = (scenario.to_path_buf(), run.ended);
    film.update(|w, cx| w.hear_last(FromWorker::CoSimEnded { scenario, result }, cx));
}

/// Move the plots from one stretch of time to another.
fn glide(film: &mut Film, show: &[String], from: (f64, f64), to: (f64, f64)) {
    let frames = (GLIDE * FPS as f64) as usize;
    for i in 0..=frames {
        let (start, end) = between(from, to, eased(i as f64 / frames as f64));
        film.update(|w, cx| {
            if let Some(plots) = w.plots() {
                plots.update(cx, |plots, cx| plots.show_stop(show, start, end, cx));
            }
        });
        film.frame(1);
    }
}

/// Turn the mouse wheel over the walk, slowly, by a few lines: enough for this walk at the
/// size drawn. A stop whose
/// text fits stays still.
fn scroll_walk(film: &mut Film) {
    let frames = (SCROLL * FPS as f64) as usize;
    let farthest = 120.0;
    let mut done = 0.0;
    for i in 1..=frames {
        let next = farthest * eased(i as f64 / frames as f64) as f32;
        let by = next - done;
        done = next;
        film.window
            .update(&mut film.cx, |w, window, cx| {
                let layout = w.settings().layout;
                let shape = window.viewport_size();
                let x = shape.width * (layout.chat_split + layout.walk_split / 2.0);
                let wheel = gpui::ScrollEvent {
                    position: gpui::point(x, shape.height / 2.0),
                    delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-by))),
                    ..Default::default()
                };
                // Handled once this update is over: the window is borrowed until then.
                window.defer(cx, move |window, cx| {
                    window.dispatch_event(gpui::PlatformInput::Scroll(wheel), cx);
                });
            })
            .expect("the window is open");
        film.cx.run_until_parked();
        film.frame(1);
    }
}
