//! The class tree a strict compile hands out, without exposing the planning enum.

use super::ResolutionPlanningTree;
use rumoca_ir_ast as ast;

/// The class tree a strict compile will use, however it was produced.
///
/// A thin owner around the session's internal planning tree, so
/// [`Session::strict_compile_resolved`](super::Session::strict_compile_resolved)
/// can hand out the tree without either deep-cloning the largest artifact the
/// session holds or exposing the planning enum. The tree is borrowed from the
/// `Arc` inside, so holding this keeps that one resolution alive and costs
/// nothing more.
pub struct StrictCompileTree(pub(in crate::session) ResolutionPlanningTree);

impl StrictCompileTree {
    /// The resolved class tree.
    #[must_use]
    pub fn tree(&self) -> &ast::ClassTree {
        self.0.tree()
    }

    /// Whether Resolve **completed**, as opposed to recovery producing a
    /// usable tree past errors `Standard` treats as fatal.
    ///
    /// This is the structural form of the question a caller would otherwise
    /// answer by scanning the diagnostics for an error severity, and it cannot
    /// drift if the severity taxonomy changes.
    ///
    /// **Both are about the SESSION, not about one model.** One unresolvable
    /// class anywhere in a loaded library makes this `false` for every model
    /// compiled against it, and scanning the diagnostics for any error has the
    /// same reach. A caller asking *did the model I named resolve* must filter
    /// the diagnostics by the source each one's primary label points at;
    /// `Session::strict_compile_resolved` says so at more length.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        matches!(self.0, ResolutionPlanningTree::Complete(_))
    }
}
