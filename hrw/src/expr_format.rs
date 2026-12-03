//! Modelica-like expression pretty-printer for `rumoca_core::Expression`.
//!
//! Renders DAE expressions as readable Modelica text (e.g. `der(w) - tau/J`)
//! instead of opaque labels like `f_x[0]`. The printer is precedence-aware:
//! it inserts parentheses only when needed, producing clean output for typical
//! equations.
//!
//! Entry points:
//! - `format_expr` — render a single `Expression`
//! - `format_equation` — render a DAE `Equation` as `lhs = rhs` or `0 = rhs`

use std::fmt::Write as _;

use rumoca_core::{ArrayConstructor, Expression, OpBinary, StringConversionFormat, Subscript};

fn precedence(op: &OpBinary) -> u8 {
    match op {
        OpBinary::Or => 1,
        OpBinary::And => 2,
        OpBinary::Eq
        | OpBinary::Neq
        | OpBinary::Lt
        | OpBinary::Le
        | OpBinary::Gt
        | OpBinary::Ge => 3,
        OpBinary::Add | OpBinary::Sub | OpBinary::AddElem | OpBinary::SubElem => 4,
        OpBinary::Mul | OpBinary::Div | OpBinary::MulElem | OpBinary::DivElem => 5,
        OpBinary::Exp | OpBinary::ExpElem => 6,
        OpBinary::Assign | OpBinary::Empty => 0,
    }
}

fn is_right_associative(op: &OpBinary) -> bool {
    matches!(op, OpBinary::Exp | OpBinary::ExpElem)
}

fn needs_left_parens(child: &Expression, parent_op: &OpBinary) -> bool {
    if let Expression::Binary { op: child_op, .. } = child {
        precedence(child_op) < precedence(parent_op)
    } else {
        false
    }
}

fn needs_right_parens(child: &Expression, parent_op: &OpBinary) -> bool {
    if let Expression::Binary { op: child_op, .. } = child {
        let cp = precedence(child_op);
        let pp = precedence(parent_op);
        if cp < pp {
            return true;
        }
        // Same precedence: parenthesize the right child for left-associative ops
        // (e.g. `a - (b - c)` needs parens, but `a ^ (b ^ c)` doesn't).
        if cp == pp && !is_right_associative(parent_op) {
            return matches!(
                parent_op,
                OpBinary::Sub | OpBinary::SubElem | OpBinary::Div | OpBinary::DivElem
            );
        }
        false
    } else {
        false
    }
}

fn format_subscript(sub: &Subscript, out: &mut String, refs: &mut Vec<PrintedRef>) {
    match sub {
        Subscript::Index { value, .. } => {
            out.push_str(&value.to_string());
        }
        Subscript::Colon { .. } => {
            out.push(':');
        }
        Subscript::Expr { expr, .. } => {
            format_expr_into(expr, out, refs);
        }
    }
}

fn format_expr_into(expr: &Expression, out: &mut String, refs: &mut Vec<PrintedRef>) {
    match expr {
        Expression::Binary { op, lhs, rhs, .. } => {
            let left_parens = needs_left_parens(lhs, op);
            let right_parens = needs_right_parens(rhs, op);

            if left_parens {
                out.push('(');
            }
            format_expr_into(lhs, out, refs);
            if left_parens {
                out.push(')');
            }

            // Write the operator directly into the output buffer to avoid
            // an intermediate String allocation on this hot path.
            let before = out.len();
            let _ = write!(out, "{op}");
            if out.len() > before {
                out.insert(before, ' ');
                out.push(' ');
            }

            if right_parens {
                out.push('(');
            }
            format_expr_into(rhs, out, refs);
            if right_parens {
                out.push(')');
            }
        }
        Expression::Unary { op, rhs, .. } => {
            let need_parens = matches!(rhs.as_ref(), Expression::Binary { .. });
            let _ = write!(out, "{op}");
            if need_parens {
                out.push('(');
            }
            format_expr_into(rhs, out, refs);
            if need_parens {
                out.push(')');
            }
        }
        Expression::VarRef {
            name, subscripts, ..
        } => {
            // Recorded as printed, so a reader of the text can tell which runs are
            // variable references without matching the text (`format_expr_with_refs`).
            let start = out.len();
            out.push_str(&name.to_string());
            refs.push(PrintedRef {
                start,
                end: out.len(),
                name: name.to_string(),
            });
            if !subscripts.is_empty() {
                out.push('[');
                for (i, sub) in subscripts.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    format_subscript(sub, out, refs);
                }
                out.push(']');
            }
        }
        Expression::BuiltinCall { function, args, .. } => {
            out.push_str(function.name());
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr_into(arg, out, refs);
            }
            out.push(')');
        }
        Expression::FunctionCall { name, args, .. } => {
            out.push_str(&name.to_string());
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr_into(arg, out, refs);
            }
            out.push(')');
        }
        // **New in 0.10.0, and deliberately not folded into `FunctionCall`.**
        // `String(x, …)` is the predefined conversion operator of MLS §3.7.1, and
        // 0.10.0 gives it its own variant so the resolved overload stays explicit
        // rather than hiding behind a function name. It renders as the operator
        // the modeller wrote, with its named arguments in MLS order — anything
        // shorter (say, just the value) would show a conversion that discards the
        // formatting it was given.
        Expression::StringConversion { value, format, .. } => {
            out.push_str("String(");
            format_expr_into(value, out, refs);
            match format {
                StringConversionFormat::Options {
                    minimum_length,
                    left_justified,
                    significant_digits,
                } => {
                    for (name, argument) in [
                        ("minimumLength", minimum_length),
                        ("leftJustified", left_justified),
                        ("significantDigits", significant_digits),
                    ] {
                        if let Some(argument) = argument {
                            out.push_str(", ");
                            out.push_str(name);
                            out.push_str(" = ");
                            format_expr_into(argument, out, refs);
                        }
                    }
                }
                StringConversionFormat::Format { value } => {
                    out.push_str(", format = ");
                    format_expr_into(value, out, refs);
                }
            }
            out.push(')');
        }
        Expression::Literal { value, .. } => {
            out.push_str(&value.to_string());
        }
        Expression::If {
            branches,
            else_branch,
            ..
        } => {
            for (i, (cond, then_expr)) in branches.iter().enumerate() {
                if i == 0 {
                    out.push_str("if ");
                } else {
                    out.push_str(" elseif ");
                }
                format_expr_into(cond, out, refs);
                out.push_str(" then ");
                format_expr_into(then_expr, out, refs);
            }
            out.push_str(" else ");
            format_expr_into(else_branch, out, refs);
        }
        // **Three different Modelica constructors, and HRW used to render all of
        // them as one.** Before the v0.10.0 rebase this arm ignored the variant's
        // `is_matrix: bool` and always emitted `{…}`, so `[1, 2; 3, 4]` came out as
        // `{1, 2, 3, 4}` — a different expression, silently. 0.10.0 replaces the
        // bool with [`ArrayConstructor`], which names all three cases (MLS §10.4),
        // so each one can be rendered as what it is.
        Expression::Array { elements, kind, .. } => {
            let (open, separator, close) = match kind {
                // `{a, b}` adds an outer element dimension.
                ArrayConstructor::Array => ('{', ", ", '}'),
                // `[a, b]` concatenates along dimension 2.
                ArrayConstructor::Horizontal => ('[', ", ", ']'),
                // `[a; b]` concatenates along dimension 1.
                ArrayConstructor::Vertical => ('[', "; ", ']'),
            };
            out.push(open);
            for (i, e) in elements.iter().enumerate() {
                if i > 0 {
                    out.push_str(separator);
                }
                format_expr_into(e, out, refs);
            }
            out.push(close);
        }
        Expression::Tuple { elements, .. } => {
            out.push('(');
            for (i, e) in elements.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr_into(e, out, refs);
            }
            out.push(')');
        }
        Expression::Range {
            start, step, end, ..
        } => {
            format_expr_into(start, out, refs);
            out.push(':');
            if let Some(s) = step {
                format_expr_into(s, out, refs);
                out.push(':');
            }
            format_expr_into(end, out, refs);
        }
        Expression::ArrayComprehension {
            expr,
            indices,
            filter,
            ..
        } => {
            out.push('{');
            format_expr_into(expr, out, refs);
            out.push_str(" for ");
            for (i, idx) in indices.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&idx.name);
                out.push_str(" in ");
                format_expr_into(&idx.range, out, refs);
            }
            if let Some(f) = filter {
                out.push_str(" if ");
                format_expr_into(f, out, refs);
            }
            out.push('}');
        }
        Expression::Index {
            base, subscripts, ..
        } => {
            format_expr_into(base, out, refs);
            out.push('[');
            for (i, sub) in subscripts.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_subscript(sub, out, refs);
            }
            out.push(']');
        }
        Expression::FieldAccess { base, field, .. } => {
            format_expr_into(base, out, refs);
            out.push('.');
            out.push_str(field);
        }
        Expression::Empty { .. } => {}
    }
}

/// Render a `rumoca_core::Expression` as Modelica-like text.
pub fn format_expr(expr: &Expression) -> String {
    format_expr_with_refs(expr).0
}

/// One variable reference the printer wrote: its byte range in the text, and the
/// name it printed there, which is the reference's own name in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedRef {
    pub start: usize,
    pub end: usize,
    pub name: String,
}

/// [`format_expr`], and where in the text each variable reference was printed.
///
/// For colouring by meaning: the printer knows which runs it wrote from a
/// `VarRef` node, so a view can classify those runs from the model's variables
/// table without searching the text for names.
pub fn format_expr_with_refs(expr: &Expression) -> (String, Vec<PrintedRef>) {
    let mut s = String::new();
    let mut refs = Vec::new();
    format_expr_into(expr, &mut s, &mut refs);
    (s, refs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumoca_core::{BuiltinFunction, Literal, OpBinary, OpUnary, Reference, Span};

    fn span() -> Span {
        Span::DUMMY
    }

    fn var(name: &str) -> Expression {
        Expression::VarRef {
            name: Reference::new(name),
            subscripts: vec![],
            span: span(),
        }
    }

    fn lit_real(v: f64) -> Expression {
        Expression::Literal {
            value: Literal::Real(v),
            span: span(),
        }
    }

    fn lit_int(v: i64) -> Expression {
        Expression::Literal {
            value: Literal::Integer(v),
            span: span(),
        }
    }

    fn binary(op: OpBinary, lhs: Expression, rhs: Expression) -> Expression {
        Expression::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span: span(),
        }
    }

    fn unary(op: OpUnary, rhs: Expression) -> Expression {
        Expression::Unary {
            op,
            rhs: Box::new(rhs),
            span: span(),
        }
    }

    fn builtin(f: BuiltinFunction, args: Vec<Expression>) -> Expression {
        Expression::BuiltinCall {
            function: f,
            args,
            span: span(),
        }
    }

    fn der(inner: Expression) -> Expression {
        builtin(BuiltinFunction::Der, vec![inner])
    }

    // --- basic expressions ---

    #[test]
    fn simple_variable() {
        assert_eq!(format_expr(&var("x")), "x");
    }

    #[test]
    fn simple_literal() {
        // Not 3.14: clippy reads that as an approximation of `PI` and denies it,
        // which failed `cargo clippy -p hrw --all-targets`. The value is
        // arbitrary — what is under test is decimal formatting.
        assert_eq!(format_expr(&lit_real(2.75)), "2.75");
        assert_eq!(format_expr(&lit_int(42)), "42");
    }

    #[test]
    fn simple_addition() {
        let e = binary(OpBinary::Add, var("x"), var("y"));
        assert_eq!(format_expr(&e), "x + y");
    }

    #[test]
    fn precedence_mul_over_add() {
        // x + y * z  →  no parens needed
        let e = binary(
            OpBinary::Add,
            var("x"),
            binary(OpBinary::Mul, var("y"), var("z")),
        );
        assert_eq!(format_expr(&e), "x + y * z");
    }

    #[test]
    fn precedence_add_in_mul_needs_parens() {
        // (x + y) * z
        let e = binary(
            OpBinary::Mul,
            binary(OpBinary::Add, var("x"), var("y")),
            var("z"),
        );
        assert_eq!(format_expr(&e), "(x + y) * z");
    }

    #[test]
    fn subtraction_right_associativity_parens() {
        // a - (b - c) needs parens on the right
        let e = binary(
            OpBinary::Sub,
            var("a"),
            binary(OpBinary::Sub, var("b"), var("c")),
        );
        assert_eq!(format_expr(&e), "a - (b - c)");
    }

    #[test]
    fn subtraction_left_no_parens() {
        // (a - b) - c  →  a - b - c  (left-associative, no parens needed)
        let e = binary(
            OpBinary::Sub,
            binary(OpBinary::Sub, var("a"), var("b")),
            var("c"),
        );
        assert_eq!(format_expr(&e), "a - b - c");
    }

    #[test]
    fn division_right_needs_parens() {
        // a / (b / c)
        let e = binary(
            OpBinary::Div,
            var("a"),
            binary(OpBinary::Div, var("b"), var("c")),
        );
        assert_eq!(format_expr(&e), "a / (b / c)");
    }

    #[test]
    fn exponentiation_right_associative() {
        // a ^ b ^ c  →  a ^ b ^ c (right-associative, no parens)
        let e = binary(
            OpBinary::Exp,
            var("a"),
            binary(OpBinary::Exp, var("b"), var("c")),
        );
        assert_eq!(format_expr(&e), "a ^ b ^ c");
    }

    #[test]
    fn unary_minus() {
        assert_eq!(format_expr(&unary(OpUnary::Minus, var("x"))), "-x");
    }

    #[test]
    fn unary_minus_of_binop_gets_parens() {
        let e = unary(OpUnary::Minus, binary(OpBinary::Add, var("x"), var("y")));
        assert_eq!(format_expr(&e), "-(x + y)");
    }

    #[test]
    fn der_call() {
        assert_eq!(format_expr(&der(var("w"))), "der(w)");
    }

    #[test]
    fn nested_builtin_calls() {
        let e = builtin(
            BuiltinFunction::Sin,
            vec![binary(OpBinary::Mul, var("omega"), var("t"))],
        );
        assert_eq!(format_expr(&e), "sin(omega * t)");
    }

    // --- edge cases ---

    #[test]
    fn if_expression() {
        let e = Expression::If {
            branches: vec![(binary(OpBinary::Gt, var("x"), lit_int(0)), var("a"))],
            else_branch: Box::new(var("b")),
            span: span(),
        };
        assert_eq!(format_expr(&e), "if x > 0 then a else b");
    }

    #[test]
    fn array_expression() {
        let e = Expression::Array {
            elements: vec![lit_int(1), lit_int(2), lit_int(3)],
            kind: ArrayConstructor::Array,
            span: span(),
        };
        assert_eq!(format_expr(&e), "{1, 2, 3}");
    }

    /// The three array constructors render as three different expressions.
    ///
    /// This is a regression guard for a defect the v0.10.0 rebase exposed: the
    /// arm used to ignore the old `is_matrix` flag and emit `{…}` for everything,
    /// so a matrix constructor was displayed as an array constructor. Nothing
    /// caught it because the output was still well-formed Modelica — just a
    /// different expression from the one in the model.
    #[test]
    fn each_array_constructor_renders_as_itself() {
        let elements = || vec![lit_int(1), lit_int(2)];
        let rendered = |kind| {
            format_expr(&Expression::Array {
                elements: elements(),
                kind,
                span: span(),
            })
        };
        assert_eq!(rendered(ArrayConstructor::Array), "{1, 2}");
        assert_eq!(rendered(ArrayConstructor::Horizontal), "[1, 2]");
        assert_eq!(rendered(ArrayConstructor::Vertical), "[1; 2]");
    }

    /// `String(…)` keeps the formatting arguments it was given.
    ///
    /// Both MLS §3.7.1 forms are covered, and only the arguments actually
    /// present are emitted — a `None` must not become `minimumLength = `.
    #[test]
    fn string_conversion_renders_its_format_arguments() {
        use rumoca_core::DefId;

        let with_options = Expression::StringConversion {
            declaration: DefId::new(0),
            value: Box::new(var("x")),
            format: StringConversionFormat::Options {
                minimum_length: Some(Box::new(lit_int(8))),
                left_justified: None,
                significant_digits: Some(Box::new(lit_int(3))),
            },
            span: span(),
        };
        assert_eq!(
            format_expr(&with_options),
            "String(x, minimumLength = 8, significantDigits = 3)"
        );

        let bare = Expression::StringConversion {
            declaration: DefId::new(0),
            value: Box::new(var("x")),
            format: StringConversionFormat::Options {
                minimum_length: None,
                left_justified: None,
                significant_digits: None,
            },
            span: span(),
        };
        assert_eq!(format_expr(&bare), "String(x)");

        let formatted = Expression::StringConversion {
            declaration: DefId::new(0),
            value: Box::new(var("x")),
            format: StringConversionFormat::Format {
                value: Box::new(var("fmt")),
            },
            span: span(),
        };
        assert_eq!(format_expr(&formatted), "String(x, format = fmt)");
    }

    #[test]
    fn field_access() {
        let e = Expression::FieldAccess {
            base: Box::new(var("motor")),
            field: "torque".to_string(),
            // New in 0.10.0: the field's resolved declaration travels with the
            // access. The renderer does not use it — it prints `base.field` —
            // but the variant now requires it, and a placeholder here is honest
            // because nothing in this test depends on the identity resolving.
            field_def_id: rumoca_core::DefId::new(0),
            span: span(),
        };
        assert_eq!(format_expr(&e), "motor.torque");
    }

    #[test]
    fn empty_expression() {
        let e = Expression::Empty { span: span() };
        assert_eq!(format_expr(&e), "");
    }

    #[test]
    fn var_with_subscripts() {
        let e = Expression::VarRef {
            name: Reference::new("x"),
            subscripts: vec![Subscript::index(1, span()), Subscript::index(2, span())],
            span: span(),
        };
        assert_eq!(format_expr(&e), "x[1, 2]");
    }

    #[test]
    fn range_expression() {
        let e = Expression::Range {
            start: Box::new(lit_int(1)),
            step: None,
            end: Box::new(lit_int(10)),
            span: span(),
        };
        assert_eq!(format_expr(&e), "1:10");
    }

    #[test]
    fn range_with_step() {
        let e = Expression::Range {
            start: Box::new(lit_int(1)),
            step: Some(Box::new(lit_int(2))),
            end: Box::new(lit_int(10)),
            span: span(),
        };
        assert_eq!(format_expr(&e), "1:2:10");
    }

    #[test]
    fn not_operator() {
        let e = unary(OpUnary::Not, var("b"));
        assert_eq!(format_expr(&e), "not b");
    }

    #[test]
    fn logical_operators() {
        // x > 0 and y < 10
        let e = binary(
            OpBinary::And,
            binary(OpBinary::Gt, var("x"), lit_int(0)),
            binary(OpBinary::Lt, var("y"), lit_int(10)),
        );
        assert_eq!(format_expr(&e), "x > 0 and y < 10");
    }
}
