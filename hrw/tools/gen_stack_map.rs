//! **Write `docs/stack-map.md` and its grid, `docs/stack-map.svg`, from `docs/stack-map.json`.**
//!
//! ```text
//! cargo run -p hrw --example gen_stack_map
//! ```
//!
//! The work is `hrw::stack_map`'s, so its test checks the same code that writes the file. A
//! map with a mistake in it is refused, and each mistake is named.

fn main() {
    let map = match hrw::stack_map::load() {
        Ok(map) => map,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let problems = map.problems();
    if !problems.is_empty() {
        eprintln!("{}", problems.join("\n"));
        std::process::exit(1);
    }
    let written = [
        (hrw::stack_map::document_path(), map.to_markdown()),
        (hrw::stack_map::grid_path(), map.to_svg()),
    ];
    for (path, text) in written {
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("cannot write {}: {e}", path.display());
            std::process::exit(1);
        }
        println!("wrote {}", path.display());
    }
}
