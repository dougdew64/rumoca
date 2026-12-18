//! HRW's native window. From `hrw/gpui`: `cargo run`, or `cargo run -- <Model.mo>` to
//! open a model at once, and `cargo run -- <Model.mo> --walk <walk.json>` to open a
//! walk-through of it too. `--check-walk <job folder>` opens no window: it checks the walk
//! Claude is writing there (`hrw::walk_writer`) and says what failed.

use std::path::PathBuf;

use gpui::{
    App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use hrw_gpui::window::{HrwWindow, bind_keys};

const USAGE: &str =
    "usage: hrw-gpui [<Model.mo>] [--walk <walk.json>]\n       hrw-gpui --check-walk <job folder>";

fn main() {
    // The checker the walk writer's Claude runs, with no window: this program is the one
    // whose window will open the walk, so its check is the window's.
    let all: Vec<_> = std::env::args_os().skip(1).collect();
    if all.first().is_some_and(|a| a == "--check-walk") {
        let [_, dir] = all.as_slice() else {
            eprintln!("hrw-gpui: --check-walk needs one job folder\n{USAGE}");
            std::process::exit(2);
        };
        match hrw::walk_writer::check_dir(std::path::Path::new(dir)) {
            Ok(stops) => {
                println!("The walk checks: {stops} stops, every place, number and link resolved.");
                std::process::exit(0);
            }
            Err(problem) => {
                println!("{problem}");
                std::process::exit(1);
            }
        }
    }
    // The model is the one argument that is not `--walk` or its file.
    let mut first = None;
    let mut walk = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--walk" {
            let Some(file) = args.next() else {
                eprintln!("hrw-gpui: --walk needs a file\n{USAGE}");
                std::process::exit(2);
            };
            walk = Some(PathBuf::from(file));
        } else if first.is_none() {
            first = Some(PathBuf::from(arg));
        } else {
            eprintln!("hrw-gpui: one model at a time\n{USAGE}");
            std::process::exit(2);
        }
    }
    if let Some(file) = first.iter().chain(&walk).find(|f| !f.is_file()) {
        eprintln!("hrw-gpui: {} is not a file", file.display());
        std::process::exit(2);
    }
    // An absolute path with no `..`, as the file chooser and HRW's links give: the
    // compiler's records name the file by the path it was opened under, and a link to the
    // model on screen must find it the same.
    let first = first.map(|f| hrw_gpui::session::tidy_path(&f));
    // A crash writes a file that says what was on screen, and `session.json` tells Claude's
    // prompt hook what this window is showing.
    hrw::diagnostics::init();
    hrw::diagnostics::record_action("session", "HRW started (GPUI window)");
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1400.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("HRW".into()),
                    ..Default::default()
                }),
                // The margin around the frame is see-through; see `frame`.
                window_background: gpui::WindowBackgroundAppearance::Transparent,
                window_min_size: Some(size(px(420.0), px(300.0))),
                app_id: Some("hrw-gpui".into()),
                ..Default::default()
            };
            let opened = cx.open_window(options, |window, cx| {
                cx.new(|cx| {
                    let mut hrw = HrwWindow::new(first, window, cx);
                    if let Some(walk) = walk {
                        hrw.open_walk(walk, cx);
                    }
                    hrw
                })
            });
            // Opening is asynchronous: the task resolves once the window exists.
            cx.spawn(async move |_| {
                if let Err(problem) = opened.await {
                    eprintln!("hrw-gpui: no window: {problem:#}");
                    std::process::exit(1);
                }
            })
            .detach();
            cx.activate(true);
        });
}
