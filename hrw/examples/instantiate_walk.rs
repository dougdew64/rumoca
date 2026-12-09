//! Runs Rumoca's parse → resolve → instantiate on one small model, so a debugger can
//! stop inside Instantiate and show how a modifier travels to the member it names.
//!
//! It calls the phases directly, as Rumoca's own phase tests do (e.g.
//! `crates/rumoca-phase-flatten/tests/effective_type_identity.rs`), so no compile
//! cache can skip the phase and a breakpoint in it always fires.
//!
//! `cargo run -p hrw --example instantiate_walk` uses the model below; pass a `.mo`
//! path and a model name to walk another.

use rumoca_ir_ast as ast;

/// `Circuit` is the first walk: one modifier written on a declaration (`R1(R = 0.5)`)
/// and one component left at its default (`R2`). `Top` is the second: a modifier
/// written two levels up (`c(R1.R = 2)`) that must be shifted down to reach `R1.R`.
const MODEL: &str = "\
model Resistor
  parameter Real R = 1;
  Real v;
equation
  v = R;
end Resistor;

model Circuit
  Resistor R1(R = 0.5);
  Resistor R2;
end Circuit;

model Top
  Circuit c(R1.R = 2);
end Top;
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (file_name, source, model) = match args.as_slice() {
        [path, model] => (
            path.clone(),
            std::fs::read_to_string(path).expect("read the .mo file"),
            model.clone(),
        ),
        [model] => ("walk.mo".to_string(), MODEL.to_string(), model.clone()),
        _ => (
            "walk.mo".to_string(),
            MODEL.to_string(),
            "Circuit".to_string(),
        ),
    };
    let stored = rumoca_phase_parse::parse_to_ast(&source, &file_name).expect("source parses");
    let mut tree = ast::ClassTree::from_parsed(stored);
    tree.source_map.add(&file_name, &source);
    let resolved =
        rumoca_phase_resolve::resolve(ast::ParsedTree::new(tree)).expect("source resolves");
    let instanced =
        rumoca_phase_instantiate::instantiate(resolved, &model).expect("model instantiates");
    let ast::InstancedTree { overlay, .. } = instanced;
    let mut components: Vec<_> = overlay.components.values().collect();
    components.sort_by_key(|c| c.instance_id.0);
    for c in components {
        println!(
            "{:>3}  {:<8} binding={:<6} from_modification={}",
            c.instance_id.0,
            c.qualified_name.to_string(),
            c.binding
                .as_ref()
                .map(|b| b.to_string())
                .unwrap_or_else(|| "none".into()),
            c.binding_from_modification
        );
    }
}
