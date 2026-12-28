//! **Make a run walk's job folder afresh, without the window** (2026-12-27).
//!
//! ```text
//! cargo run -p hrw --example prepare_walk -- <Model.mo> [<stop time>]
//! ```
//!
//! Compiles the model, runs it to the stop time it declares (or the one given), and saves
//! what a walk about that run is written from and checked against: `report.json`,
//! `source.mo` and `job.json` in `.hrw-bridge/walks/written/<walk>/`, as the window's
//! *Write a walk for the run* does before it starts a writer. The answering session then
//! writes or revises `walk.json` there and publishes it with `revise_walk`
//! (`docs/walk-writing.md`, *Improving a walk from the conversation*).
//!
//! A walk already in the folder, or published for this run, is put back as `walk.json`, and
//! kept as `walk.previous.json`.

use std::path::Path;

use hrw::compiled::Compiled;
use hrw::simulation_view::ReportSimulation;

fn main() {
    // Rumoca needs a deep stack.
    let done = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(prepare)
        .expect("a thread")
        .join()
        .expect("the job was prepared without a panic");
    match done {
        Ok(said) => println!("{said}"),
        Err(problem) => {
            eprintln!("prepare_walk: {problem}");
            std::process::exit(1);
        }
    }
}

fn prepare() -> Result<String, String> {
    let mut args = std::env::args().skip(1);
    let file = args
        .next()
        .ok_or("usage: prepare_walk <Model.mo> [<stop time>]")?;
    let file = std::path::absolute(&file).map_err(|e| format!("{file}: {e}"))?;
    let source =
        std::fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let message = hrw::worker::compile_file(&file, hrw::msl_roots())?;
    let compiled =
        Compiled::from_message(message).map_err(|_| "the compile gave no result".to_owned())?;
    let t_end = match args.next() {
        Some(text) => text.parse().map_err(|e| format!("{text}: {e}"))?,
        None => compiled
            .experiment_stop_time
            .unwrap_or(hrw::worker::DEFAULT_SIM_T_END),
    };
    let model = compiled.name();
    let run = ReportSimulation {
        result: hrw::worker::simulate_file(&file, &model, t_end, hrw::msl_roots()),
        settings: None,
    };
    if let Err(problem) = &run.result {
        return Err(format!("{model} did not run: {problem}"));
    }
    let job = compiled.walk_job(Path::new(hrw::bridge::BRIDGE_DIR), Some(&source), &run);
    let earlier = std::fs::read(job.work_walk())
        .or_else(|_| std::fs::read(job.walk_file()))
        .ok();
    // Preparing clears the folder, and a draft is work not kept anywhere else.
    let draft = job.dir.join(hrw::walk_writer::DRAFT);
    let drafted = std::fs::read(&draft).ok();
    let data = compiled.walk_job_data(Some(&source), &run);
    job.prepare(&data, Some(&source), t_end)?;
    if let Some(walk) = earlier {
        for name in ["walk.json", "walk.previous.json"] {
            std::fs::write(job.dir.join(name), &walk).map_err(|e| format!("keep {name}: {e}"))?;
        }
    }
    if let Some(walk) = drafted {
        std::fs::write(&draft, walk).map_err(|e| format!("keep the draft: {e}"))?;
    }
    Ok(format!("prepared {}", job.dir.display()))
}
