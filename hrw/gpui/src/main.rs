//! HRW's native window. From `hrw/gpui`: `cargo run`, or `cargo run -- <Model.mo>` to
//! open a model at once.

use std::path::PathBuf;

use gpui::{
    App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use hrw_gpui::window::{HrwWindow, bind_keys};

fn main() {
    let first = std::env::args_os().nth(1).map(PathBuf::from);
    if let Some(file) = first.as_ref().filter(|f| !f.is_file()) {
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
                cx.new(|cx| HrwWindow::new(first, window, cx))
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
