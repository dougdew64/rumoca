//! `hrw`: HRW's pages, from the command line. `--report` writes a model's compilation
//! report (`hrw::compile_report`); VS Code's bridge extension runs it. **The window is
//! another program**, `hrw/gpui`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = hrw::compile_report::run_from_args(&args).unwrap_or_else(|| {
        eprintln!(
            "hrw --report --file <Model.mo> [--model <Name>] [--open]\n\
             hrw --report --scenario <rumoca-scenario.toml> [--open]\n\n\
             To open HRW's window, run `cargo run` in the folder hrw/gpui."
        );
        2
    });
    std::process::exit(code);
}
