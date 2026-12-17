//! Reporting what each `connect()` endpoint resolved to, for an observer
//! (`rumoca_core::reference_trace`). Observation only: nothing here changes how
//! connections are extracted.

use rumoca_ir_ast as ast;

/// Report one scalar `connect()` endpoint and the connector it resolved to
/// (`rumoca_core::reference_trace`), and each leading part of it as the
/// component it names (`R` in `R.p`). Observation only.
///
/// The leading parts are exact because of how `resolved` is built
/// ([`super::component_ref_to_qualified_name`]): the scope prefix, then one segment
/// per written part. So written part `i` names the first
/// `resolved.len() - (n - 1 - i)` segments.
///
/// Range connects (`connect(a[1:3], b[1:3])`) are not reported: they become one
/// structured family whose `a`/`b` name only the first member, and reporting
/// that member as what the endpoint denotes would be false.
pub(super) fn trace_connect_endpoint(
    written: &ast::ComponentReference,
    resolved: &ast::QualifiedName,
) {
    use rumoca_core::reference_trace::{ReferenceRole, ResolvedReference, emit, written_span};
    let Some(first) = written.parts.first() else {
        return;
    };
    let n = written.parts.len();
    let Some(prefix_len) = resolved.parts.len().checked_sub(n) else {
        return;
    };
    for (i, part) in written.parts.iter().enumerate() {
        emit(|| ResolvedReference {
            role: if i + 1 == n {
                ReferenceRole::ConnectEndpoint
            } else {
                ReferenceRole::EnclosingComponent
            },
            span: written_span(&first.ident.location, &part.ident.location),
            resolved: ast::QualifiedName {
                parts: resolved.parts[..prefix_len + i + 1].to_vec(),
            }
            .to_flat_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{make_comp_ref, test_source_map};
    use super::super::{ConnectionParams, extract_connections};
    use rumoca_ir_ast as ast;

    /// Each endpoint is reported with the connector it resolved to, and each of
    /// its leading parts with the component that part names, under the scope
    /// the connect was written in.
    #[test]
    fn connect_endpoints_report_what_each_written_part_names() {
        use rumoca_core::reference_trace::{self, ReferenceRole};

        // `connect(a.p, b.n);`: a 8..9, p 10..11, b 13..14, n 15..16.
        let placed = |names: &[&str], starts: [u32; 2]| {
            let mut cr = make_comp_ref(names);
            for (part, start) in cr.parts.iter_mut().zip(starts) {
                part.ident.location.start = start;
                part.ident.location.end = start + 1;
            }
            cr
        };
        let eq = ast::Equation::Connect {
            lhs: placed(&["a", "p"], [8, 10]),
            rhs: placed(&["b", "n"], [13, 15]),
        };
        let prefix = ast::QualifiedName::from_dotted("seg");
        reference_trace::start_capture();
        extract_connections(&[eq], &prefix, &ConnectionParams::new(), &test_source_map()).unwrap();
        let got: Vec<(ReferenceRole, usize, usize, String)> = reference_trace::take_capture()
            .into_iter()
            .map(|r| (r.role, r.span.start.0, r.span.end.0, r.resolved))
            .collect();

        assert_eq!(
            got,
            vec![
                (ReferenceRole::EnclosingComponent, 8, 9, "seg.a".to_string()),
                (ReferenceRole::ConnectEndpoint, 8, 11, "seg.a.p".to_string()),
                (
                    ReferenceRole::EnclosingComponent,
                    13,
                    14,
                    "seg.b".to_string()
                ),
                (
                    ReferenceRole::ConnectEndpoint,
                    13,
                    16,
                    "seg.b.n".to_string()
                ),
            ]
        );
    }
}
