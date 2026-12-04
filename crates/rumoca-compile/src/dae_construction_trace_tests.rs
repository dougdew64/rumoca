//! The DAE construction trace (`rumoca_phase_dae::trace`) on a real compile.

use crate::{Session, SessionConfig};
use rumoca_phase_dae::trace::{self, ConstructionInput, ConstructionStep};

const SOURCE: &str = r#"
model ConstructionTrace
  Real x(start = 1.0, fixed = true);
  Real y = 2 * x;
  Real a[3];
  discrete Real k(start = 0, fixed = true);
equation
  der(x) = -x;
  for i in 1:3 loop
    a[i] = i * x;
  end for;
  when x < 0.5 then
    k = pre(k) + 1;
  end when;
end ConstructionTrace;
"#;

fn compile(
    capture: bool,
) -> (
    std::sync::Arc<rumoca_ir_dae::Dae>,
    usize,
    Vec<ConstructionStep>,
) {
    let mut session = Session::new(SessionConfig::default());
    session
        .add_document("ConstructionTrace.mo", SOURCE)
        .expect("fixture parses");
    if capture {
        trace::start_capture();
    }
    let compiled = session
        .compile_model("ConstructionTrace")
        .expect("fixture compiles");
    let flat_rows = compiled.flat.equations.len();
    (compiled.dae, flat_rows, trace::take_capture())
}

/// The continuous operations each lowered input added, for the model system.
fn continuous_ranges(
    steps: &[ConstructionStep],
) -> Vec<(ConstructionInput, std::ops::Range<usize>)> {
    steps
        .iter()
        .filter_map(|step| match step {
            ConstructionStep::Lowered {
                input,
                initialization: false,
                before,
                after,
            } => Some((input.clone(), before.continuous..after.continuous)),
            _ => None,
        })
        .collect()
}

/// **Capturing observes the construction without changing it**, and what it records
/// accounts for every continuous equation — each one is owned by exactly one lowered
/// input, with no gaps and no overlaps — and for every flat row, which is either routed
/// or set aside with a reason. So a tool can relate each DAE equation to the flat
/// equation, family or binding it was made from, and each flat equation to what became
/// of it, without inferring anything.
#[test]
fn the_trace_accounts_for_every_continuous_equation_and_changes_nothing() {
    let (unobserved, _, none) = compile(false);
    assert!(none.is_empty(), "nothing is recorded without a scope");
    let (observed, flat_rows, steps) = compile(true);
    assert_eq!(
        serde_json::to_value(&*observed).expect("serializes"),
        serde_json::to_value(&*unobserved).expect("serializes"),
        "capturing changed the DAE it observed",
    );

    let total = observed.inspect(|view| view.continuous_owners().len());
    let mut owned = vec![0usize; total];
    for (_, range) in continuous_ranges(&steps) {
        for index in range {
            owned[index] += 1;
        }
    }
    assert!(total > 0);
    assert!(
        owned.iter().all(|count| *count == 1),
        "every continuous equation must be owned by exactly one input: {owned:?}",
    );

    let accounted = |row: usize| {
        steps.iter().any(|step| match step {
            ConstructionStep::RowRouted {
                row: r,
                initialization: false,
                ..
            }
            | ConstructionStep::RowExcluded {
                row: r,
                initialization: false,
                ..
            } => *r == row,
            _ => false,
        })
    };
    assert!(flat_rows > 0);
    assert!(
        (0..flat_rows).all(accounted),
        "every flat row must be routed or set aside with a reason",
    );

    // The binding `y = 2 * x` becomes one equation, as does `der(x) = -x`.
    let produced = |wanted: &dyn Fn(&ConstructionInput) -> bool| {
        continuous_ranges(&steps)
            .into_iter()
            .filter(|(input, _)| wanted(input))
            .map(|(_, range)| range.len())
            .sum::<usize>()
    };
    assert_eq!(
        produced(
            &|input| matches!(input, ConstructionInput::Binding { variable } if variable == "y")
        ),
        1,
        "the binding of y is one continuous equation",
    );
    assert!(
        produced(&|input| matches!(input, ConstructionInput::FlatEquation { .. })) >= 1,
        "flat rows produce continuous equations",
    );
}
