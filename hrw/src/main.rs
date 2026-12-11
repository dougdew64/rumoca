//! `hrw`: HRW's pages, from the command line. `--report` writes a model's compilation
//! report (`hrw::compile_report`) and `--guide` the guide (`hrw::guide`); VS Code's bridge
//! extension runs the first. **The window is another program**, `hrw/gpui`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = hrw::guide::run_from_args(&args)
        .or_else(|| hrw::compile_report::run_from_args(&args))
        .unwrap_or_else(|| {
            eprintln!(
                "hrw --report --file <Model.mo> [--open]\n\
                 hrw --guide [chapter] [--open]\n\n\
                 To open HRW's window, run `cargo run` in the folder hrw/gpui."
            );
            2
        });
    std::process::exit(code);
}
