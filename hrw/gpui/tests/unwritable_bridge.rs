//! What the window says when it cannot write to the bridge folder, where Claude reads.
//!
//! **A test binary of its own, on purpose.** The test puts a file where the test bridge
//! folder (`hrw::bridge::BRIDGE_DIR`, `.hrw-bridge/test-run`) should be, so that every
//! write there fails as it would on a full or read-only disk. Other tests write to that
//! folder, and tests in one binary run at the same time; cargo runs test binaries one
//! after another, so here nothing else is writing while the folder is gone. The folder
//! is put back when the test ends, even if it fails.
//!
//! Each message below is the only sign of its failure: the window goes on working, and
//! without the message Claude would read files that are missing or left from before.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    Bounds, Entity, Modifiers, Pixels, TestAppContext, TestDispatcher, VisualTestContext, px, size,
};
use gpui_renderer_wgpu::CosmicTextSystem;
use hrw::worker::{DEFAULT_SIM_T_END, FromWorker};
use hrw_gpui::session::{Asked, Session};
use hrw_gpui::settings::Settings;
use hrw_gpui::window::{HrwWindow, bind_keys};

/// The test bridge folder, moved aside and replaced by a file for as long as this lives.
struct Unwritable {
    folder: PathBuf,
    aside: PathBuf,
}

impl Unwritable {
    fn new() -> Self {
        let folder = PathBuf::from(hrw::bridge::BRIDGE_DIR);
        assert!(
            folder.ends_with("test-run"),
            "only the test bridge folder may be taken away: {}",
            folder.display()
        );
        let aside = folder.with_file_name(format!("test-run-aside-{}", std::process::id()));
        if folder.exists() {
            std::fs::rename(&folder, &aside).expect("the test bridge folder moved aside");
        }
        std::fs::write(&folder, "a file where the bridge folder should be").expect("a file");
        Self { folder, aside }
    }
}

impl Drop for Unwritable {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.folder);
        if self.aside.exists() {
            let _ = std::fs::rename(&self.aside, &self.folder);
        }
    }
}

fn app() -> TestAppContext {
    let text = Arc::new(CosmicTextSystem::new("DejaVu Sans"));
    let cx = TestAppContext::build_with_text_system(TestDispatcher::new(80), None, text);
    cx.update(bind_keys);
    cx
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

fn find(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(name.to_owned().into_boxed_str()))
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let at = find(cx, name)
        .unwrap_or_else(|| panic!("`{name}` was not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn notice(view: &Entity<HrwWindow>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |w, _| w.notice().unwrap_or_default().to_owned())
}

#[test]
fn every_write_to_the_bridge_that_fails_is_said() {
    let model = "BouncingBall";
    let file = test_model(model);
    let compiled = {
        let file = file.clone();
        deep(move || hrw::worker::compile_file(&file, Vec::new())).expect("a compile")
    };
    let ran = {
        let file = file.clone();
        deep(move || hrw::worker::simulate_file(&file, model, DEFAULT_SIM_T_END, Vec::new()))
    };

    let _unwritable = Unwritable::new();
    let mut app = app();
    let (view, cx) = app.add_window_view(|window, cx| {
        HrwWindow::with_session(Session::without_worker(), window, cx)
    });
    cx.simulate_resize(size(px(1280.0), px(900.0)));
    cx.run_until_parked();

    // Opening a model takes the last one's run away from Claude.
    view.update(cx, |w, cx| w.open(Asked::File(file.clone()), cx));
    let said = notice(&view, cx);
    assert!(
        said.contains("The run was not written for Claude"),
        "{said}"
    );

    // Its stages are written once its page is built.
    view.update(cx, |w, cx| w.hear_last(compiled, cx));
    cx.run_until_parked();
    let said = notice(&view, cx);
    assert!(said.contains("The stages were not written"), "{said}");

    // A finished run is written for Claude too.
    click(cx, "tab:Simulation");
    click(cx, "button:run");
    let path = file.clone();
    view.update(cx, |w, cx| {
        w.hear_last(FromWorker::Simulated { path, result: ran }, cx)
    });
    cx.run_until_parked();
    let said = notice(&view, cx);
    assert!(
        said.contains("The run was not written for Claude"),
        "{said}"
    );

    // The context Claude reads is written whenever it changes (the compile changed it),
    // and the question bar says when it could not be. A question asked now is not sent,
    // and stays in the field to be asked again.
    assert!(
        find(cx, "context-error").is_some(),
        "the bar says the context is missing"
    );
    click(cx, "field:question");
    cx.simulate_input("why?");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(find(cx, "context-error").is_some(), "and still says so");
    let field = view.read_with(cx, |w, _| w.question_field());
    assert_eq!(field.read_with(cx, |f, _| f.text().to_owned()), "why?");

    // A changed setting is written down.
    view.update(cx, |w, _| w.keep_settings_in(Settings::file()));
    cx.simulate_keystrokes("ctrl-=");
    cx.run_until_parked();
    let said = notice(&view, cx);
    assert!(said.contains("The settings were not saved"), "{said}");

    // The report is written into the bridge folder.
    view.update(cx, |w, cx| w.export_report(cx));
    let started = std::time::Instant::now();
    while !notice(&view, cx).contains("Export failed") {
        assert!(
            started.elapsed().as_secs() < 60,
            "the export says nothing about failing: {}",
            notice(&view, cx)
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.run_until_parked();
    }
}
