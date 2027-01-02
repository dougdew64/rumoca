//! **Make a run walk's job folder afresh, without the window** (2026-12-27).
//!
//! ```text
//! cargo run -p hrw --example prepare_walk -- <Model.mo> [<stop time>]
//! cargo run -p hrw --example prepare_walk -- <scenario.toml> <pacing> <passes>
//! cargo run -p hrw --example prepare_walk -- <scenario.toml> <run.json>
//! ```
//!
//! Compiles the model, runs it to the stop time it declares (or the one given), and saves
//! what a walk about that run is written from and checked against: `report.json`,
//! `source.mo` and `job.json` in `.hrw-bridge/walks/written/<walk>/`, as the window's
//! *Write a walk for the run* does before it starts a writer. The answering session then
//! writes or revises `walk.json` there and publishes it with `revise_walk`
//! (`docs/walk-writing.md`, *Improving a walk from the conversation*).
//!
//! **A scenario is co-simulated** (2026-12-30): `<pacing>` is `lockstep`, `realtime` or
//! `as_fast_as_possible`, and the run is stopped after about `<passes>` passes. The controller
//! is a program of its own, started beside this one. The job keeps the run (`run.json`), as
//! the window's does, and what the Summary says of it is printed.
//!
//! **Or the run a published walk keeps is read back** (2027-01-01): `<run.json>`, from the
//! walk's folder in `hrw/walks/`. Nothing is run, and the job folder, kept on one machine
//! only, is made again for the same walk.
//!
//! A walk already in the folder, or published for this run, is put back as `walk.json`, and
//! kept as `walk.previous.json`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hrw::compiled::Compiled;
use hrw::cosim::{Recording, read_recording, recording_json};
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
    let file = args.next().ok_or(
        "usage: prepare_walk <Model.mo> [<stop time>] | <scenario.toml> <pacing> <passes> \
         | <scenario.toml> <run.json>",
    )?;
    let file = std::path::absolute(&file).map_err(|e| format!("{file}: {e}"))?;
    if file.extension().is_some_and(|e| e == "toml") {
        let pacing = args.next().unwrap_or_default();
        let run = if pacing.ends_with(".json") {
            kept_run(Path::new(&pacing))?
        } else {
            make_run(&file, &pacing, &args.next().unwrap_or_default())?
        };
        return prepare_cosimulation(&file, &run);
    }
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

/// The run that a published walk keeps, as it was made.
fn kept_run(file: &Path) -> Result<Recording, String> {
    let text =
        std::fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let kept = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    read_recording(&kept)
}

/// A co-simulation of `scenario`, run here for about `passes` passes.
fn make_run(scenario: &Path, pacing: &str, passes: &str) -> Result<Recording, String> {
    let pacing = hrw::cosim::PACINGS
        .into_iter()
        .find(|p| p.label().split_whitespace().next() == Some(pacing))
        .ok_or_else(|| format!("`{pacing}` is not a pacing"))?;
    let wanted: usize = passes.parse().map_err(|e| format!("{passes}: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let mut made = Vec::new();
    let ended = hrw::cosim::run(scenario, Some(pacing), stop.clone(), |batch| {
        made.extend(batch);
        if made.len() >= wanted {
            stop.store(true, Ordering::Relaxed);
        }
    });
    let name = scenario
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let text = std::fs::read_to_string(scenario).map_err(|e| format!("{name}: {e}"))?;
    Ok(Recording {
        scenario: name,
        scenario_text: Some(text),
        pacing,
        passes: made,
        ended,
    })
}

/// The job for a walk about a co-simulation of `scenario`: `run`, made here or read back.
fn prepare_cosimulation(scenario: &Path, run: &Recording) -> Result<String, String> {
    let message = hrw::worker::compile_scenario(scenario, hrw::msl_roots())?;
    let compiled =
        Compiled::from_message(message).map_err(|_| "the compile gave no result".to_owned())?;
    let source = std::fs::read_to_string(&compiled.path)
        .map_err(|e| format!("read {}: {e}", compiled.path.display()))?;
    let text = run.scenario_text.as_deref();
    let recording = recording_json(&run.scenario, text, run.pacing, &run.passes, &run.ended);
    let job = compiled.cosim_walk_job(
        Path::new(hrw::bridge::BRIDGE_DIR),
        Some(&source),
        &recording,
        scenario,
    );
    let shown = hrw::compiled::CoSimRun {
        scenario,
        scenario_name: &run.scenario,
        scenario_text: text,
        pacing: run.pacing,
        passes: &run.passes,
        ended: &run.ended,
    };
    let data = compiled.cosim_page_data(Some(&source), &shown);
    let t_end = run.passes.last().map_or(0.0, |pass| pass.time);
    job.prepare(&data, Some(&source), t_end)?;
    job.keep_recording(&recording)?;
    let said: Vec<&str> = data["simulation"]["summary"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|line| line.as_str())
        .collect();
    Ok(format!(
        "{}\nprepared {}",
        said.join("\n"),
        job.dir.display()
    ))
}
