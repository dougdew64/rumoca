//! **The tree Instantiate hands to Flatten, drawn as a tree** — the first kind of
//! visualisation HRW proves on Flatten: a *result*, rearranged into the shape of the
//! idea, with nothing invented (Doug, 2026-12-03; the second kind, an animation of a
//! *process*, must play back steps Rumoca recorded).
//!
//! # Where the tree comes from
//!
//! Instantiate's output (`rumoca_ir_ast::InstanceOverlay`) does not nest. It keeps two
//! flat tables keyed by instance id, `components` and `classes`, and the tree is in
//! their links:
//!
//! - a component's `owner_class_id` names the class instance it is a member of;
//! - a class instance's `owner_component_id` names the component it is the type of;
//! - the root class instance (the model) has no owner.
//!
//! [`build`] follows exactly those links, so every edge drawn is one Rumoca recorded.
//! Disabled conditional components (MLS §4.8) are not in `components` at all; the
//! overlay lists them by path in `disabled_components`, and they are shown under the
//! node whose path is theirs minus its last segment, marked as disabled.
//!
//! # What each node says about Flatten
//!
//! Beside each node, what Flatten made of that part of the tree, read from the flat
//! model: the equations whose origin (`ComponentEquation { component }`) lies in the
//! node's subtree, the asserts likewise, and the flat variables under its path. The
//! class's own equation count is Instantiate's, so the two can be compared: Drivetrain's
//! `R` brings 8, which Flatten turns into 7 equations and 1 assert.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

/// One component instance, and what lies under it.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeNode {
    /// Its own name, the last segment of its path (`p` for `R.p`).
    pub name: String,
    /// Its instance path (`R.p`); empty for the root.
    pub path: String,
    /// The declared type (`Modelica.Electrical.Analog.Basic.Resistor`, `SI.Voltage`).
    pub type_name: String,
    /// Equations in its class instance, as Instantiate holds them; `None` for a
    /// component with no class instance (a variable of a built-in type).
    pub class_equations: Option<usize>,
    /// `connect` statements in its class instance.
    pub class_connections: usize,
    /// Indices into the flat model's `equations` whose origin lies in this subtree.
    pub flat_equations: Vec<usize>,
    /// Flat asserts whose origin lies in this subtree.
    pub flat_asserts: usize,
    /// Flat variables at or under this path.
    pub flat_variables: usize,
    /// A conditional component whose condition was false, so it does not exist.
    pub disabled: bool,
    pub children: Vec<TreeNode>,
}

/// A node's sentence in three parts: the text before the link, the link's own text (the
/// count of flat equations, which lights them; `None` when there is nothing to light),
/// and the text after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeFacts {
    pub before: String,
    pub link: Option<String>,
    pub after: String,
}

impl NodeFacts {
    fn to_json(&self) -> Value {
        json!({ "before": self.before, "link": self.link, "after": self.after })
    }
}

/// Build the tree from Instantiate's value, with Flatten's alongside when there is one.
/// `None` when the value has no single root class instance.
pub fn build(instantiate: &Value, flatten: Option<&Value>, model: &str) -> Option<TreeNode> {
    let classes = instantiate["classes"].as_object()?;
    let components = instantiate["components"].as_object()?;
    let roots: Vec<&String> = classes
        .iter()
        .filter(|(_, c)| c["owner_component_id"].is_null())
        .map(|(id, _)| id)
        .collect();
    let [root] = roots.as_slice() else {
        return None;
    };
    // component id -> its class instance id; class id -> its member component ids.
    let mut class_of: HashMap<u64, u64> = HashMap::new();
    for (id, class) in classes {
        if let (Some(owner), Ok(id)) = (class["owner_component_id"].as_u64(), id.parse()) {
            class_of.insert(owner, id);
        }
    }
    let mut members: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (id, component) in components {
        if let (Some(owner), Ok(id)) = (component["owner_class_id"].as_u64(), id.parse()) {
            members.entry(owner).or_default().push(id);
        }
    }
    for list in members.values_mut() {
        list.sort_unstable();
    }
    let disabled: Vec<String> = instantiate["disabled_components"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let flat = FlatIndex::new(flatten);
    let ctx = Ctx {
        classes,
        components,
        class_of: &class_of,
        members: &members,
        disabled: &disabled,
        flat: &flat,
    };
    let root_id: u64 = root.parse().ok()?;
    let root_class = &classes[root.as_str()];
    let mut node = TreeNode {
        name: model.to_owned(),
        path: String::new(),
        type_name: model.to_owned(),
        class_equations: root_class["equations"].as_array().map(Vec::len),
        class_connections: root_class["connections"].as_array().map_or(0, Vec::len),
        flat_equations: Vec::new(),
        flat_asserts: 0,
        flat_variables: 0,
        disabled: false,
        children: ctx.children_of_class(root_id, ""),
    };
    flat.fill(&mut node);
    Some(node)
}

struct Ctx<'a> {
    classes: &'a serde_json::Map<String, Value>,
    components: &'a serde_json::Map<String, Value>,
    class_of: &'a HashMap<u64, u64>,
    members: &'a BTreeMap<u64, Vec<u64>>,
    disabled: &'a [String],
    flat: &'a FlatIndex,
}

impl Ctx<'_> {
    /// The members of class instance `class`, in instance-id order (the order
    /// Instantiate made them), then the disabled components whose parent is `path`.
    fn children_of_class(&self, class: u64, path: &str) -> Vec<TreeNode> {
        let mut out: Vec<TreeNode> = self
            .members
            .get(&class)
            .into_iter()
            .flatten()
            .filter_map(|id| self.component_node(*id))
            .collect();
        for gone in self.disabled {
            if parent_path(gone) == path {
                out.push(TreeNode {
                    name: last_segment(gone).to_owned(),
                    path: gone.clone(),
                    type_name: String::new(),
                    class_equations: None,
                    class_connections: 0,
                    flat_equations: Vec::new(),
                    flat_asserts: 0,
                    flat_variables: 0,
                    disabled: true,
                    children: Vec::new(),
                });
            }
        }
        out
    }

    fn component_node(&self, id: u64) -> Option<TreeNode> {
        let component = self.components.get(&id.to_string())?;
        let path = qualified_name(&component["qualified_name"])?;
        let class = self.class_of.get(&id).copied();
        let class_value = class.and_then(|c| self.classes.get(&c.to_string()));
        let mut node = TreeNode {
            name: last_segment(&path).to_owned(),
            type_name: component["type_name"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            class_equations: class_value.and_then(|c| c["equations"].as_array().map(Vec::len)),
            class_connections: class_value
                .and_then(|c| c["connections"].as_array().map(Vec::len))
                .unwrap_or(0),
            flat_equations: Vec::new(),
            flat_asserts: 0,
            flat_variables: 0,
            disabled: false,
            children: class
                .map(|c| self.children_of_class(c, &path))
                .unwrap_or_default(),
            path,
        };
        self.flat.fill(&mut node);
        Some(node)
    }
}

/// What the flat model attributes to each path.
#[derive(Default)]
struct FlatIndex {
    /// (equation index, origin component path).
    equations: Vec<(usize, String)>,
    asserts: Vec<String>,
    variables: Vec<String>,
}

impl FlatIndex {
    fn new(flatten: Option<&Value>) -> Self {
        let Some(flatten) = flatten else {
            return Self::default();
        };
        let origin_of = |e: &Value| {
            e["origin"]["ComponentEquation"]["component"]
                .as_str()
                .map(str::to_owned)
        };
        Self {
            equations: flatten["equations"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(i, e)| origin_of(e).map(|c| (i, c)))
                .collect(),
            asserts: flatten["assert_equations"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(origin_of)
                .collect(),
            variables: flatten["variables"]
                .as_object()
                .map(|v| v.keys().cloned().collect())
                .unwrap_or_default(),
        }
    }

    fn fill(&self, node: &mut TreeNode) {
        let p = node.path.as_str();
        node.flat_equations = self
            .equations
            .iter()
            .filter(|(_, c)| within(c, p))
            .map(|(i, _)| *i)
            .collect();
        node.flat_asserts = self.asserts.iter().filter(|c| within(c, p)).count();
        node.flat_variables = self.variables.iter().filter(|v| within(v, p)).count();
    }
}

/// Whether instance path `path` is `ancestor` or lies under it, at a segment boundary
/// (`R.p` is under `R`; `Rx` is not). The empty path is the root, above everything.
fn within(path: &str, ancestor: &str) -> bool {
    ancestor.is_empty()
        || path == ancestor
        || path
            .strip_prefix(ancestor)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
}

/// A `QualifiedName` as Rumoca serializes it (`{"parts": [["R", []], ["p", []]]}`),
/// spelled as a flat name (`R.p`, `x[2].y`).
pub(crate) fn qualified_name(value: &Value) -> Option<String> {
    let parts = value["parts"].as_array()?;
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        out.push_str(part[0].as_str()?);
        if let Some(subs) = part[1].as_array().filter(|s| !s.is_empty()) {
            let subs: Vec<String> = subs.iter().map(|s| s.to_string()).collect();
            out.push('[');
            out.push_str(&subs.join(","));
            out.push(']');
        }
    }
    Some(out)
}

fn last_segment(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

fn parent_path(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(parent, _)| parent)
}

impl TreeNode {
    /// The pages' form, nested as the tree is.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "path": self.path,
            "type": self.type_name,
            "class_equations": self.class_equations,
            "class_connections": self.class_connections,
            "flat_equations": self.flat_equations,
            "flat_asserts": self.flat_asserts,
            "flat_variables": self.flat_variables,
            "disabled": self.disabled,
            "facts": self.facts().to_json(),
            "children": self.children.iter().map(TreeNode::to_json).collect::<Vec<_>>(),
        })
    }

    /// **What the node says about itself**, as both the report and live HRW print it:
    /// what its class holds, then what Flatten made of its subtree. Computed here once
    /// (charter Decision 20) so the two drawings cannot word it differently.
    pub fn facts(&self) -> NodeFacts {
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        if self.disabled {
            return NodeFacts {
                before: "disabled: its condition is false, so it does not exist".to_owned(),
                link: None,
                after: String::new(),
            };
        }
        let Some(class_equations) = self.class_equations else {
            return NodeFacts {
                before: if self.flat_variables > 0 {
                    "a flat variable"
                } else {
                    "no flat variable"
                }
                .to_owned(),
                link: None,
                after: String::new(),
            };
        };
        let mut before = format!(
            "{} in its class",
            plural(class_equations, "equation", "equations")
        );
        if self.class_connections > 0 {
            before.push_str(", ");
            before.push_str(&plural(self.class_connections, "connect", "connects"));
        }
        before.push_str(" \u{2192} ");
        let (link, mut after) = if self.flat_equations.is_empty() {
            (None, "no flat equations".to_owned())
        } else {
            (
                Some(plural(
                    self.flat_equations.len(),
                    "flat equation",
                    "flat equations",
                )),
                String::new(),
            )
        };
        if self.flat_asserts > 0 {
            after.push_str(", ");
            after.push_str(&plural(self.flat_asserts, "assert", "asserts"));
        }
        NodeFacts {
            before,
            link,
            after,
        }
    }

    /// The node at `path`, searching this subtree.
    pub fn find(&self, path: &str) -> Option<&TreeNode> {
        if self.path == path {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qn(path: &str) -> Value {
        json!({ "parts": path.split('.').map(|p| json!([p, []])).collect::<Vec<_>>() })
    }

    /// A model with a resistor `R` (class with two equations, one becoming an assert)
    /// and its pin `R.p`, plus a disabled `R.heatPort`; and a flat model for it.
    fn fixture() -> (Value, Value) {
        let instantiate = json!({
            "classes": {
                "1": { "owner_component_id": null, "equations": [], "connections": [1, 2] },
                "16": { "owner_component_id": 15, "equations": [1, 2], "connections": [] },
                "20": { "owner_component_id": 19, "equations": [], "connections": [] }
            },
            "components": {
                "19": { "owner_class_id": 16, "qualified_name": qn("R.p"), "type_name": "PositivePin" },
                "15": { "owner_class_id": 1, "qualified_name": qn("R"), "type_name": "Resistor" },
                "18": { "owner_class_id": 16, "qualified_name": qn("R.v"), "type_name": "SI.Voltage" },
                "21": { "owner_class_id": 20, "qualified_name": qn("R.p.v"), "type_name": "SI.ElectricPotential" }
            },
            "disabled_components": ["R.heatPort"]
        });
        let flatten = json!({
            "equations": [
                { "origin": { "ComponentEquation": { "component": "R" } } },
                { "origin": { "Connection": { "lhs": "a", "rhs": "b" } } },
                { "origin": { "ComponentEquation": { "component": "Rx" } } }
            ],
            "assert_equations": [{ "origin": { "ComponentEquation": { "component": "R" } } }],
            "variables": { "R.v": {}, "R.p.v": {}, "Rx.v": {} }
        });
        (instantiate, flatten)
    }

    /// **The tree is the owner links, followed**: R under the root, R.v and R.p under
    /// R in instance-id order, R.p.v under R.p, and the disabled R.heatPort last.
    #[test]
    fn the_tree_follows_the_owner_links() {
        let (i, f) = fixture();
        let root = build(&i, Some(&f), "M").expect("one root");
        assert_eq!(root.class_connections, 2);
        let r = &root.children[0];
        assert_eq!((r.name.as_str(), r.type_name.as_str()), ("R", "Resistor"));
        let names: Vec<&str> = r.children.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(names, ["R.v", "R.p", "R.heatPort"]);
        assert!(r.children[2].disabled);
        assert_eq!(r.children[1].children[0].path, "R.p.v");
        assert_eq!(
            r.children[0].class_equations, None,
            "R.v has no class instance"
        );
    }

    /// **Beside each node, what Flatten made of its subtree**, on whole path segments:
    /// `Rx`'s equation and variable are not `R`'s.
    #[test]
    fn each_node_counts_what_flatten_made_of_it() {
        let (i, f) = fixture();
        let root = build(&i, Some(&f), "M").unwrap();
        let r = root.find("R").unwrap();
        assert_eq!(r.class_equations, Some(2));
        assert_eq!(r.flat_equations, vec![0], "not Rx's equation 2");
        assert_eq!(r.flat_asserts, 1);
        assert_eq!(r.flat_variables, 2, "R.v and R.p.v, not Rx.v");
        assert_eq!(
            root.flat_equations,
            vec![0, 2],
            "the root holds every component's"
        );
        assert_eq!(root.find("R.p").unwrap().flat_variables, 1);
    }

    /// **Each node's sentence**, the one both drawings print: what its class holds, the
    /// count of flat equations as the link that lights them, then its asserts; a part
    /// with no class instance says whether it is a flat variable.
    #[test]
    fn each_node_says_what_its_class_holds_and_what_flatten_made() {
        let (i, f) = fixture();
        let root = build(&i, Some(&f), "M").unwrap();
        let r = root.find("R").unwrap().facts();
        assert_eq!(r.before, "2 equations in its class \u{2192} ");
        assert_eq!(r.link.as_deref(), Some("1 flat equation"));
        assert_eq!(r.after, ", 1 assert");
        let v = root.find("R.v").unwrap().facts();
        assert_eq!((v.before.as_str(), v.link), ("a flat variable", None));
        let mut off = root.find("R").unwrap().clone();
        off.disabled = true;
        assert!(off.facts().before.starts_with("disabled"));
    }

    #[test]
    fn no_single_root_is_no_tree() {
        let (mut i, _) = fixture();
        i["classes"]["16"]["owner_component_id"] = Value::Null;
        assert!(build(&i, None, "M").is_none());
    }
}
