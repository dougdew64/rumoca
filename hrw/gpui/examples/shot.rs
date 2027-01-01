//! Draw the window without a screen and save pictures, so a view can be looked at without
//! opening it:
//!
//! `cargo run --example shot -- <Model.mo> <folder> <width>x<height> <Tab[/View]>…`
//!
//! A scenario (`rumoca-scenario.toml`) in place of the model draws a co-simulation's walk,
//! whose run it kept.
//!
//! One compile, then one picture per tab named: `Log`, a stage's name (`Structural`,
//! `"Index reduction"`), or `Simulation`, which runs the model first. `/View` picks a
//! sub-tab by its slug, as in `DAE/Tree`. An `hrw://` link is followed, as a click on it
//! would be: `hrw://window/settings`, `hrw://stage/Dae/node/storage`. `SCALE=1.5` draws with
//! larger text. `all` in place of the tabs draws every
//! sub-tab the model has. `WALK=<walk.json>` draws a walk-through's question and each of
//! its stops (`walk-0.png`, `walk-1.png`, …), after the model's contents (`contents.png`), running the model first if the walk reads a run.
//! `DRAFT=<draft.json>` beside it takes in that draft of the walk, as the open window does,
//! with what the draft changed marked. `FILM=6` beside it also draws six frames of each
//! stop's film (`walk-1-frame-88.png`). `CHAT=<folder>` draws with the conversation in that
//! folder, in the Chat tab, and `ASK=<text>` with that text in the question box.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{AppContext as _, HeadlessAppContext, px, size};
use hrw::worker::{FromWorker, StageKind};
use hrw_gpui::selection::Selection;
use hrw_gpui::session::{Asked, Session};
use hrw_gpui::window::{HrwWindow, SourceView, Tab};

fn main() {
    // Rumoca needs a deep stack, and this draws on the thread that compiles.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(pictures)
        .expect("a thread")
        .join()
        .expect("the pictures were drawn");
}

fn pictures() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, folder, shape, tabs @ ..] = args.as_slice() else {
        panic!("usage: shot <Model.mo> <folder> <width>x<height> <Tab[/View]>...");
    };
    let file = std::path::absolute(model).expect("a path");
    let (width, height) = shape.split_once('x').expect("<width>x<height>");
    let number = |s: &str| s.parse::<f32>().expect("a number");

    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans"));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    let window = cx
        .open_window(size(px(number(width)), px(number(height))), |window, cx| {
            cx.new(|cx| HrwWindow::with_session(Session::without_worker(), window, cx).framed())
        })
        .expect("a headless window");

    let scenario = file.extension().is_some_and(|e| e == "toml");
    let compiled = if scenario {
        hrw::worker::compile_scenario(&file, hrw::msl_roots())
    } else {
        hrw::worker::compile_file(&file, hrw::msl_roots())
    }
    .expect("the libraries");
    let name = match &compiled {
        FromWorker::Compiled { model, .. } => model.clone(),
        _ => None,
    };
    window
        .update(&mut cx, |w, _, cx| {
            if scenario {
                w.open_scenario(file.clone(), cx);
            } else {
                w.open(Asked::File(file.clone()), cx);
            }
            w.hear_last(compiled, cx);
        })
        .expect("the window is open");
    cx.run_until_parked();

    if let Some(folder) = std::env::var_os("CHAT") {
        let _ = window.update(&mut cx, |w, _, cx| {
            w.use_chat_folder(folder.into());
            // An answer is taken in once two looks agree.
            w.look_at_chat(cx);
            w.look_at_chat(cx);
        });
        cx.run_until_parked();
    }
    if let Ok(text) = std::env::var("ASK") {
        let _ = window.update(&mut cx, |w, _, cx| {
            w.question_field()
                .update(cx, |field, cx| field.set_text(text, cx));
        });
    }

    // `FOLLOW=x` draws with a variable followed, and its first mention found.
    if let Ok(name) = std::env::var("FOLLOW") {
        let _ = window.update(&mut cx, |w, _, cx| {
            w.follow(Some(&name), cx);
            w.step_find(true, cx);
        });
        cx.run_until_parked();
    }

    if let Some(scale) = std::env::var("SCALE").ok().and_then(|s| s.parse().ok()) {
        let _ = window.update(&mut cx, |w, _, cx| w.set_scale(scale, cx));
    }

    // `WALK=<walk.json>` opens a walk-through, runs the model if the walk asks for a run,
    // and draws its question (`walk-0`) and then each stop (`walk-1`, …).
    if let Ok(walk) = std::env::var("WALK") {
        let _ = window.update(&mut cx, |w, _, cx| w.open_walk(PathBuf::from(&walk), cx));
        cx.run_until_parked();
        let t_end = window
            .update(&mut cx, |w, _, _| {
                (w.session.run == hrw_gpui::session::Run::Going).then_some(w.session.t_end)
            })
            .expect("the window is open");
        if let Some(t_end) = t_end {
            let result = hrw::worker::simulate_file(
                &file,
                name.as_deref().expect("a model to run"),
                t_end,
                hrw::msl_roots(),
            );
            let path = file.clone();
            let _ = window.update(&mut cx, |w, _, cx| {
                w.hear_last(FromWorker::Simulated { path, result }, cx);
            });
            cx.run_until_parked();
        }
        // The draft is copied to where this window looks for it: its bridge folder is not
        // the live window's.
        if let Some(draft) = std::env::var_os("DRAFT") {
            let bridge = std::path::Path::new(hrw::bridge::BRIDGE_DIR);
            let to = hrw::walk_writer::draft_file(bridge, std::path::Path::new(&walk))
                .expect("the walk is in a folder");
            std::fs::create_dir_all(to.parent().expect("a folder")).expect("the folder");
            std::fs::copy(&draft, &to).expect("the draft is copied");
            let _ = window.update(&mut cx, |w, _, cx| w.watch_walk_file(cx));
            // An edit is taken in once two looks at the file agree.
            for _ in 0..3 {
                cx.advance_clock(std::time::Duration::from_millis(300));
                cx.run_until_parked();
            }
            std::fs::remove_file(&to).expect("the copy is removed");
        }
        let stops = window
            .update(&mut cx, |w, _, _| match w.walk_state() {
                Some((hrw_gpui::window::WalkState::Ready(stops), _)) => stops.len(),
                other => {
                    println!("the walk is not ready: {other:?}");
                    0
                }
            })
            .expect("the window is open");
        // The contents first, as they cover the open walk; then a topic, over them.
        let topic = Some("talking-and-waiting".to_owned());
        for (open, topic, name) in [
            (true, None, "contents"),
            (true, topic, "topic"),
            (false, None, "walk-0"),
        ] {
            let _ = window.update(&mut cx, |w, _, cx| {
                w.turn_to_contents(open, cx);
                w.turn_to_topic(topic, cx);
            });
            cx.run_until_parked();
            save(&mut cx, window, folder, name);
        }
        for i in 0..stops {
            let _ = window.update(&mut cx, |w, _, cx| {
                w.show_walk_stop(Some(i), cx);
                if let Some(notice) = w.notice() {
                    println!("stop {}: {notice}", i + 1);
                }
            });
            cx.run_until_parked();
            save(&mut cx, window, folder, &format!("walk-{}", i + 1));
            // `FILM=<n>` also draws n frames of the stop's film, spread from first to last.
            let count = std::env::var("FILM")
                .ok()
                .and_then(|n| n.parse::<usize>().ok());
            let film = window
                .update(&mut cx, |w, _, _| w.walk_film())
                .expect("the window is open");
            if let (Some(count), Some(film)) = (count, film) {
                let last = cx.update(|cx| film.read(cx).cursor());
                for k in 0..count.min(last + 1) {
                    let at = last * k / count.saturating_sub(1).max(1);
                    cx.update(|cx| film.update(cx, |film, cx| film.seek(at, cx)));
                    cx.run_until_parked();
                    save(
                        &mut cx,
                        window,
                        folder,
                        &format!("walk-{}-frame-{at}", i + 1),
                    );
                }
            }
        }
    }

    // `all`: every sub-tab this model has.
    let all = window
        .update(&mut cx, |w, _, _| {
            let of = |stage: &StageKind| {
                let views = w.sub_views(*stage).into_iter();
                let links = views.map(|(slug, ..)| format!("{}/{slug}", stage.name()));
                links.collect::<Vec<_>>()
            };
            StageKind::COMPILATION
                .iter()
                .flat_map(of)
                .collect::<Vec<_>>()
        })
        .expect("the window is open");
    let tabs = if tabs == ["all"] { &all[..] } else { tabs };

    for wanted in tabs {
        // A link is followed as a click on it would be, and the picture is named after it.
        if wanted.starts_with("hrw://") {
            window
                .update(&mut cx, |w, _, cx| {
                    assert!(w.follow_link(wanted, cx), "{wanted} is not a link");
                    if let Some(notice) = w.notice() {
                        println!("{wanted}: {notice}");
                    }
                })
                .expect("the window is open");
            cx.run_until_parked();
            point_at_plot(&mut cx, window);
            let name = wanted.trim_start_matches("hrw://").replace(['/', '.'], "-");
            save(&mut cx, window, folder, &name);
            continue;
        }
        let (stage, view) = wanted
            .split_once('/')
            .map_or((wanted.as_str(), None), |(s, v)| (s, Some(v)));
        if stage == "Source" {
            let view = SourceView::named(view.unwrap_or("Summary")).expect("Summary or Modelica");
            let _ = window.update(&mut cx, |w, _, cx| w.show_source(view, cx));
            cx.run_until_parked();
            save(&mut cx, window, folder, &wanted.replace('/', "-"));
            continue;
        }
        let tab = if stage == "Log" {
            Tab::Log
        } else {
            let kind = StageKind::ALL
                .iter()
                .find(|k| k.name() == stage)
                .unwrap_or_else(|| panic!("no tab is called {stage}"));
            Tab::Stage(*kind)
        };
        if tab == Tab::Stage(StageKind::Simulation) {
            let result = hrw::worker::simulate_file(
                &file,
                name.as_deref().expect("a model to run"),
                hrw::worker::DEFAULT_SIM_T_END,
                hrw::msl_roots(),
            );
            let path = file.clone();
            window
                .update(&mut cx, |w, _, cx| {
                    w.simulate(cx);
                    w.hear_last(FromWorker::Simulated { path, result }, cx);
                })
                .expect("the window is open");
        }
        window
            .update(&mut cx, |w, _, cx| {
                w.show(tab, view, cx);
                if let (Tab::Stage(kind), Some(view)) = (tab, view) {
                    let offered: Vec<_> = w.sub_views(kind).into_iter().map(|v| v.0).collect();
                    assert_eq!(w.view(kind), view, "{stage} offers {offered:?}");
                }
            })
            .expect("the window is open");
        cx.run_until_parked();
        // `STEP=12` draws a replay at its 12th step.
        if let Some(step) = std::env::var("STEP").ok().and_then(|s| s.parse().ok()) {
            let _ = window.update(&mut cx, |w, _, cx| {
                if let (Tab::Stage(kind), Some(view)) = (tab, view)
                    && let Some(view) = w.stage_view(kind, view, cx)
                {
                    view.show_row(step, cx);
                }
            });
            cx.run_until_parked();
        }
        // A tree is drawn with something pointed at, as it usually is.
        if view == Some("Tree")
            && let Tab::Stage(kind) = tab
        {
            let _ = window.update(&mut cx, |w, _, cx| {
                let tree = w.tree(kind, cx)?;
                let path = tree.read(cx).rows().get(2)?.path.clone();
                w.point_at(hrw::asking::PointKind::Node(path), None, cx);
                Some(())
            });
            cx.run_until_parked();
        }
        point_at_plot(&mut cx, window);
        // `SELECT=1` draws with some of the source selected, and the menu of a right click on it.
        if std::env::var_os("SELECT").is_some() {
            let _ = window.update(&mut cx, |w, _, cx| {
                if let Some(source) = w.source_area() {
                    Selection::select(&source, (1, 4), (4, 12), cx);
                    cx.default_global::<Selection>().menu = Some(gpui::point(px(200.0), px(230.0)));
                }
            });
            cx.run_until_parked();
        }
        // `FIND=1` draws with the list of *Find variable* open.
        if std::env::var_os("FIND").is_some() {
            let _ = window.update(&mut cx, |w, _, cx| w.open_names(cx));
            cx.run_until_parked();
        }
        // `CLASS=A.B` goes on to a class. Its tree here is the model's, for the layout.
        if let Ok(name) = std::env::var("CLASS") {
            let _ = window.update(&mut cx, |w, _, cx| {
                let compiled = w.session.compiled.clone();
                let value = compiled.and_then(|c| c.stages.resolve.value.clone());
                w.go_to_class(&name, cx);
                let result = Ok((value.unwrap_or_default(), Default::default()));
                w.hear_last(FromWorker::DefTree { name, result }, cx);
            });
            cx.run_until_parked();
        }
        save(&mut cx, window, folder, &wanted.replace(['/', ' '], "-"));
    }
}

fn save(
    cx: &mut HeadlessAppContext,
    window: gpui::WindowHandle<HrwWindow>,
    folder: &str,
    name: &str,
) {
    let picture = cx.capture_screenshot(window.into()).expect("a picture");
    let out = PathBuf::from(folder).join(format!("{name}.png"));
    picture.save(&out).expect("the picture is written");
    println!("{}", out.display());
}

/// `POINT=<variable>@<t>` draws with that place on its curve pointed at, if the plots are up.
fn point_at_plot(cx: &mut HeadlessAppContext, window: gpui::WindowHandle<HrwWindow>) {
    let Ok(place) = std::env::var("POINT") else {
        return;
    };
    let (name, t) = place.split_once('@').expect("POINT=<variable>@<t>");
    let t: f64 = t.parse().expect("POINT=<variable>@<t>");
    let _ = window.update(cx, |w, _, cx| {
        let plots = w.plots()?;
        let place = plots.read(cx).place_nearest(name, t)?;
        plots.update(cx, |plots, cx| plots.mark(Some(place.clone()), cx));
        w.point_at_curve(place, cx);
        Some(())
    });
    cx.run_until_parked();
}
