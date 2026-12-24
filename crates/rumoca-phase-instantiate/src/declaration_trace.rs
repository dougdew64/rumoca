//! Observation only: a declaration's name, written once in its class, is this
//! instance (`rumoca_core::reference_trace`). Emits nothing unless a reference
//! trace is being captured.

use rumoca_core::reference_trace::{self, ReferenceRole, ResolvedReference};
use rumoca_ir_ast as ast;

/// Report that `component`'s declared name is the instance `qualified_name`.
pub(crate) fn emit_declaration(component: &ast::Component, qualified_name: &ast::QualifiedName) {
    reference_trace::emit(|| ResolvedReference {
        role: ReferenceRole::Declaration,
        span: reference_trace::written_span(
            &component.name_token.location,
            &component.name_token.location,
        ),
        resolved: qualified_name.to_flat_string(),
    });
}
