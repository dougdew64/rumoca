//! **Diagrams a walk shows, drawn from Rumoca's data** (Doug, 2026-12-24).
//!
//! A walk's plots are trustworthy because the walk only names *what* to show and HRW draws
//! the run's own curves. Diagrams work the same way: a stop names a diagram's kind and a
//! place (`compile_report::DiagramSpec`), and this module lays out what Rumoca's data holds
//! there. The walk never places a box or draws a line, so a diagram cannot show a structure
//! the compile did not make.
//!
//! The layout is a list of primitives, boxes and lines, in pixels at the window's normal
//! text size. The report draws it as SVG ([`Diagram::to_svg`]) and the window paints the
//! same list (`gpui/src/views/diagram.rs`), so the two cannot draw different diagrams.
//!
//! **One kind so far, `tree`**: a subtree of a stage's IR (or of one file of Parse's
//! compile unit), top-down, a box per node. What a box shows is the node's key and, for a
//! leaf, its value. Three things are left out, because the Tree view beside it shows them
//! in full and a diagram of them would be unreadable: source positions (`location`,
//! `span`), fields that are empty, `null` or `false`, and a token's bookkeeping (a token is
//! drawn as its text). [`TREE_RULES`] says so under every tree diagram.

use serde_json::{Value, json};

/// What a tree diagram leaves out, said under it on both surfaces.
pub const TREE_RULES: &str = "Drawn from the stage's tree. Left out: source positions, and \
     fields that are empty, null or false; a token is shown as its text. The Tree view shows \
     everything.";

/// The most boxes a diagram may have. More cannot be read in a walk's panel, so a walk
/// asking for more is refused, with how to ask for less.
pub const MAX_BOXES: usize = 60;

/// How deep a tree diagram goes below its root when the walk does not say.
pub const DEFAULT_DEPTH: usize = 3;

/// The deepest a walk may ask for.
pub const MAX_DEPTH: usize = 8;

// Geometry, in pixels at the normal text size (14 px), the same in both surfaces.
/// The width allowed for one character: a little over the average for the face, so text
/// fits its box.
pub const CHAR_WIDTH: f32 = 8.0;
/// One line of text in a box.
pub const LINE_HEIGHT: f32 = 18.0;
/// Space inside a box, around its text.
pub const PAD: f32 = 6.0;
/// Space between two boxes side by side.
pub const GAP_X: f32 = 14.0;
/// Space between a box and the row of its children.
pub const GAP_Y: f32 = 30.0;

/// What a box stands for, which decides how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// A node with children drawn below it.
    Branch,
    /// A value: a number, a string, `true`, or a token's text.
    Leaf,
    /// A node whose children were not drawn, because the diagram stops at its depth.
    Cut,
    /// A token the parser skips: whitespace or a comment.
    Skipped,
}

impl BoxKind {
    fn name(self) -> &'static str {
        match self {
            BoxKind::Branch => "branch",
            BoxKind::Leaf => "leaf",
            BoxKind::Cut => "cut",
            BoxKind::Skipped => "skipped",
        }
    }
}

/// One box: where it is, and its lines of text (the key, then the value or what was cut).
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub lines: Vec<String>,
    pub kind: BoxKind,
}

/// A line from a parent's bottom edge to a child's top edge.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramLine {
    pub from: (f32, f32),
    pub to: (f32, f32),
}

/// **A laid-out diagram**: its size, its boxes and lines, and the sentence under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub width: f32,
    pub height: f32,
    pub boxes: Vec<DiagramBox>,
    pub lines: Vec<DiagramLine>,
    pub caption: String,
}

/// A node of the tree before layout.
struct Node {
    lines: Vec<String>,
    kind: BoxKind,
    children: Vec<Node>,
}

/// Fields that only say where something was written; the Tree view shows them.
fn is_position(key: &str) -> bool {
    matches!(key, "location" | "span")
}

/// A value a diagram leaves out: nothing to see.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// **A token, as Rumoca's IR writes one**: `{text, location, token_number, token_type}`.
/// Drawn as its text.
fn token_text(value: &Value) -> Option<&str> {
    let object = value.as_object()?;
    let text = object.get("text")?.as_str()?;
    let is_token = object.contains_key("token_type") && object.contains_key("location");
    is_token.then_some(text)
}

/// **A name, as Rumoca's IR writes one**: `{name: [token, …]}` and nothing else shown.
/// Drawn as its tokens' texts joined by `.`, as Rumoca's own `Display` for `Name` does.
fn name_text(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    let shown: Vec<(&String, &Value)> = object.iter().filter(|(_, v)| !is_empty(v)).collect();
    let [(key, Value::Array(parts))] = shown.as_slice() else {
        return None;
    };
    if key.as_str() != "name" {
        return None;
    }
    let texts: Option<Vec<&str>> = parts.iter().map(token_text).collect();
    texts.map(|t| t.join("."))
}

/// A leaf's value as one line: a string quoted, as the Tree view shows it.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(s) => format!("\"{s}\""),
        other => other.to_string(),
    }
}

/// The children a value shows: its fields or items, minus what a diagram leaves out.
fn shown_children(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Object(o) => o
            .iter()
            .filter(|(k, v)| !is_position(k) && !is_empty(v))
            .map(|(k, v)| (k.clone(), v))
            .collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .filter(|(_, v)| !is_empty(v))
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Vec::new(),
    }
}

/// Build the node for `value`, labelled `key`, with `depth` levels still to draw below it.
fn build(key: &str, value: &Value, depth: usize, count: &mut usize) -> Node {
    *count += 1;
    if let Some(text) = token_text(value) {
        return Node {
            lines: vec![key.to_owned(), format!("\"{text}\"")],
            kind: BoxKind::Leaf,
            children: Vec::new(),
        };
    }
    if let Some(text) = name_text(value) {
        return Node {
            lines: vec![key.to_owned(), text],
            kind: BoxKind::Leaf,
            children: Vec::new(),
        };
    }
    let children = shown_children(value);
    if !value.is_object() && !value.is_array() {
        return Node {
            lines: vec![key.to_owned(), scalar(value)],
            kind: BoxKind::Leaf,
            children: Vec::new(),
        };
    }
    let label = match value {
        Value::Array(a) => format!("{key} [{}]", a.len()),
        _ => key.to_owned(),
    };
    if depth == 0 && !children.is_empty() {
        let more = if children.len() == 1 {
            "1 more field".to_owned()
        } else {
            format!("{} more fields", children.len())
        };
        return Node {
            lines: vec![label, format!("\u{25b8} {more}")],
            kind: BoxKind::Cut,
            children: Vec::new(),
        };
    }
    Node {
        lines: vec![label],
        kind: BoxKind::Branch,
        children: children
            .into_iter()
            .map(|(k, v)| build(&k, v, depth.saturating_sub(1), count))
            .collect(),
    }
}

fn box_size(node: &Node) -> (f32, f32) {
    let widest = node
        .lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1);
    (
        widest as f32 * CHAR_WIDTH + 2.0 * PAD,
        node.lines.len() as f32 * LINE_HEIGHT + 2.0 * PAD,
    )
}

/// The width a node's subtree needs: its own box, or its children side by side.
fn subtree_width(node: &Node) -> f32 {
    let own = box_size(node).0;
    if node.children.is_empty() {
        return own;
    }
    let children: f32 = node.children.iter().map(subtree_width).sum::<f32>()
        + GAP_X * (node.children.len() - 1) as f32;
    own.max(children)
}

/// The tallest box in each row, so rows line up.
fn row_heights(node: &Node, depth: usize, rows: &mut Vec<f32>) {
    if rows.len() <= depth {
        rows.push(0.0);
    }
    rows[depth] = rows[depth].max(box_size(node).1);
    for child in &node.children {
        row_heights(child, depth + 1, rows);
    }
}

/// Place `node`'s subtree with its left edge at `left`, its row at `depth`; returns the
/// centre of its box's bottom edge, for its parent's line.
fn place(node: &Node, left: f32, depth: usize, tops: &[f32], out: &mut Diagram) -> (f32, f32) {
    let width = subtree_width(node);
    let (w, h) = box_size(node);
    let x = left + (width - w) / 2.0;
    let y = tops[depth];
    out.boxes.push(DiagramBox {
        x,
        y,
        w,
        h,
        lines: node.lines.clone(),
        kind: node.kind,
    });
    let bottom = (x + w / 2.0, y + h);
    let children: f32 = node.children.iter().map(subtree_width).sum::<f32>()
        + GAP_X * node.children.len().saturating_sub(1) as f32;
    let mut at = left + (width - children) / 2.0;
    for child in &node.children {
        let child_width = subtree_width(child);
        let (cw, _) = box_size(child);
        let child_x = at + (child_width - cw) / 2.0;
        out.lines.push(DiagramLine {
            from: bottom,
            to: (child_x + cw / 2.0, tops[depth + 1]),
        });
        place(child, at, depth + 1, tops, out);
        at += child_width + GAP_X;
    }
    bottom
}

impl Diagram {
    /// **A tree diagram of `value`**, its root labelled `label`, drawn `depth` levels deep.
    /// Refused when it would need more than [`MAX_BOXES`] boxes, or `depth` is past
    /// [`MAX_DEPTH`].
    pub fn tree(label: &str, value: &Value, depth: usize) -> Result<Self, String> {
        if depth > MAX_DEPTH {
            return Err(format!(
                "a tree diagram goes at most {MAX_DEPTH} levels deep, and this asks for {depth}"
            ));
        }
        let mut count = 0;
        let root = build(label, value, depth, &mut count);
        if count > MAX_BOXES {
            return Err(format!(
                "this tree diagram would draw {count} boxes, more than the {MAX_BOXES} a walk's \
                 panel can show: start it deeper in the tree, or give it a smaller `depth`"
            ));
        }
        Ok(Self::laid_out(&root, TREE_RULES))
    }

    /// Lay out a built tree of nodes, top-down, with `caption` under it.
    fn laid_out(root: &Node, caption: &str) -> Self {
        let mut rows = Vec::new();
        row_heights(root, 0, &mut rows);
        let mut tops = Vec::with_capacity(rows.len());
        let mut y = 0.0;
        for h in &rows {
            tops.push(y);
            y += h + GAP_Y;
        }
        let mut out = Diagram {
            width: subtree_width(root),
            height: y - GAP_Y,
            boxes: Vec::new(),
            lines: Vec::new(),
            caption: caption.to_owned(),
        };
        place(root, 0.0, 0, &tops, &mut out);
        out
    }

    /// **One line's tokens, as the scanner made them** (`kind: "tokens"`): every token
    /// on line `line` of a file's parse trace (`parse_view::traces_json`), in order, a box
    /// each with its text and the grammar's name for its kind. Whitespace and comments
    /// are drawn faint: the scanner made them and the parser skipped them.
    pub fn tokens(trace: &Value, line: u64) -> Result<Self, String> {
        let tokens = trace_tokens(trace)?;
        let on_line: Vec<&TraceToken> = tokens
            .iter()
            .filter(|t| t.line == line && t.kind != "Newline")
            .collect();
        if on_line.is_empty() {
            return Err(format!("no token starts on line {line}"));
        }
        if on_line.len() + 1 > MAX_BOXES {
            return Err(format!(
                "line {line} has {} tokens, more than a diagram can show",
                on_line.len()
            ));
        }
        let root = Node {
            lines: vec![format!("line {line}")],
            kind: BoxKind::Branch,
            children: on_line
                .iter()
                .map(|t| Node {
                    lines: vec![shown_text(&t.text), t.kind_label()],
                    kind: if t.skipped {
                        BoxKind::Skipped
                    } else {
                        BoxKind::Leaf
                    },
                    children: Vec::new(),
                })
                .collect(),
        };
        Ok(Self::laid_out(&root, TOKENS_RULES))
    }

    /// **The rules the parser applied to one construct** (`kind: "derivation"`): the first
    /// application of `rule` whose first token is on line `line`, and every rule beneath it
    /// down to the tokens, `depth` levels deep. A chain of rules each with a single part is
    /// one box naming the chain; rules that matched nothing, whitespace and comments are
    /// left out ([`DERIVATION_RULES`]).
    pub fn derivation(trace: &Value, line: u64, rule: &str, depth: usize) -> Result<Self, String> {
        if depth > MAX_DERIVATION_DEPTH {
            return Err(format!(
                "a derivation goes at most {MAX_DERIVATION_DEPTH} levels deep, and this asks \
                 for {depth}"
            ));
        }
        let tokens = trace_tokens(trace)?;
        let rules = trace_rules(trace)?;
        let first_word = |r: &TraceRule| {
            let (a, b) = r.span?;
            (a..=b).find(|i| tokens.get(*i).is_some_and(|t| !t.skipped))
        };
        let start = rules
            .iter()
            .position(|r| r.name == rule && first_word(r).is_some_and(|i| tokens[i].line == line))
            .ok_or_else(|| format!("no `{rule}` begins on line {line} in the parser's trace"))?;
        let mut children = vec![Vec::new(); rules.len()];
        for (i, r) in rules.iter().enumerate() {
            if let Some(parent) = r.parent.filter(|p| *p < rules.len()) {
                children[parent].push(i);
            }
        }
        let tree = Derivation {
            tokens: &tokens,
            rules: &rules,
            children: &children,
        };
        let mut count = 0;
        let root = tree.node(start, depth, &mut count);
        if count > MAX_BOXES {
            return Err(format!(
                "this derivation would draw {count} boxes, more than the {MAX_BOXES} a walk's \
                 panel can show: choose a smaller rule, or a smaller `depth`"
            ));
        }
        Ok(Self::laid_out(&root, DERIVATION_RULES))
    }

    /// The form the window reads back.
    pub fn to_json(&self) -> Value {
        json!({
            "width": self.width,
            "height": self.height,
            "caption": self.caption,
            "boxes": self.boxes.iter().map(|b| json!({
                "x": b.x, "y": b.y, "w": b.w, "h": b.h,
                "lines": b.lines, "kind": b.kind.name(),
            })).collect::<Vec<_>>(),
            "lines": self.lines.iter().map(|l| json!({
                "from": [l.from.0, l.from.1], "to": [l.to.0, l.to.1],
            })).collect::<Vec<_>>(),
        })
    }

    /// **The diagram as SVG**, for the report page: the same boxes and lines, styled by
    /// the page's CSS (`.diagram`), so it follows VS Code's colours.
    pub fn to_svg(&self) -> String {
        let escape = crate::compile_report::escape_html;
        let mut svg = format!(
            "<svg class=\"diagram\" viewBox=\"-2 -2 {} {}\" width=\"{}\" height=\"{}\" \
             role=\"img\">",
            self.width + 4.0,
            self.height + 4.0,
            self.width + 4.0,
            self.height + 4.0
        );
        for line in &self.lines {
            svg.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                line.from.0, line.from.1, line.to.0, line.to.1
            ));
        }
        for b in &self.boxes {
            svg.push_str(&format!(
                "<g class=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\"/>",
                b.kind.name(),
                b.x,
                b.y,
                b.w,
                b.h
            ));
            for (i, line) in b.lines.iter().enumerate() {
                svg.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\"{}>{}</text>",
                    b.x + b.w / 2.0,
                    b.y + PAD + (i as f32 + 0.75) * LINE_HEIGHT,
                    if i == 0 { " class=\"key\"" } else { "" },
                    escape(line)
                ));
            }
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
        svg
    }
}

/// What a token diagram shows, said under it.
pub const TOKENS_RULES: &str = "Every token the scanner made on this line, in order, from the \
     parser's own record of this compile. Faint boxes are whitespace and comments: tokens the \
     parser skips. A kind parol named after its regular expression is cut short, with its \
     number in the grammar's terminal list.";

/// What a derivation leaves out, said under it.
pub const DERIVATION_RULES: &str = "The grammar rules Rumoca's parser applied, from its own \
     record of this compile: each box a rule, each leaf a token it matched. A box naming several \
     rules is a chain of rules each with a single part. Rules that matched nothing (absent \
     optional parts), whitespace and comments are left out.";

/// How deep a derivation goes when the walk does not say.
pub const DEFAULT_DERIVATION_DEPTH: usize = 12;

/// The deepest a walk may ask a derivation to go.
pub const MAX_DERIVATION_DEPTH: usize = 24;

/// A token of a trace, read back from `parse_view::traces_json`.
struct TraceToken {
    text: String,
    kind: String,
    kind_index: u64,
    line: u64,
    skipped: bool,
}

/// The longest kind name a box shows whole.
const KIND_NAME: usize = 16;

impl TraceToken {
    /// **The token's kind, as a box shows it.** parol names a terminal the grammar
    /// defines only by a regular expression after the expression itself (the identifier
    /// is `LBracketUnderscoreAMinusZa…`), so a long name is cut short and the kind's
    /// number added, which the grammar's terminal list gives (`TERMINAL_NAMES`). Nothing
    /// is renamed.
    fn kind_label(&self) -> String {
        if self.kind.chars().count() <= KIND_NAME {
            return self.kind.clone();
        }
        let short: String = self.kind.chars().take(KIND_NAME - 2).collect();
        format!("{short}\u{2026} #{}", self.kind_index)
    }
}

/// A rule node of a trace, read back from `parse_view::traces_json`.
struct TraceRule {
    name: String,
    parent: Option<usize>,
    span: Option<(usize, usize)>,
}

fn trace_tokens(trace: &Value) -> Result<Vec<TraceToken>, String> {
    let tokens = trace["tokens"]
        .as_array()
        .ok_or("the parser's trace has no tokens")?;
    Ok(tokens
        .iter()
        .map(|t| TraceToken {
            text: t[0].as_str().unwrap_or_default().to_owned(),
            kind: t[1].as_str().unwrap_or_default().to_owned(),
            kind_index: t[5].as_u64().unwrap_or_default(),
            line: t[2].as_u64().unwrap_or_default(),
            skipped: t[4].as_bool().unwrap_or_default(),
        })
        .collect())
}

fn trace_rules(trace: &Value) -> Result<Vec<TraceRule>, String> {
    let rules = trace["rules"]
        .as_array()
        .ok_or("the parser's trace has no rules")?;
    let index = |v: &Value| v.as_u64().and_then(|n| usize::try_from(n).ok());
    Ok(rules
        .iter()
        .map(|r| TraceRule {
            name: r[0].as_str().unwrap_or_default().to_owned(),
            parent: index(&r[1]),
            span: index(&r[2]).zip(index(&r[3])),
        })
        .collect())
}

/// A token's text for its box: whitespace as `␣`, a long comment cut short with `…`.
fn shown_text(text: &str) -> String {
    if !text.is_empty() && text.chars().all(char::is_whitespace) {
        return "\u{2423}".repeat(text.chars().count().min(8));
    }
    let short: String = text.chars().take(30).collect();
    if short.len() < text.len() {
        format!("{short}\u{2026}")
    } else {
        text.to_owned()
    }
}

/// A trace's rules and tokens, with each rule's children, for building a derivation.
struct Derivation<'a> {
    tokens: &'a [TraceToken],
    rules: &'a [TraceRule],
    children: &'a [Vec<usize>],
}

/// One part of a rule as drawn: a rule beneath it, or a token it matched itself.
enum Part {
    Rule(usize),
    Token(usize),
}

impl Derivation<'_> {
    /// The tokens of a rule that are words of the language (not skipped).
    fn words(&self, rule: usize) -> Vec<usize> {
        let Some((a, b)) = self.rules[rule].span else {
            return Vec::new();
        };
        (a..=b)
            .filter(|i| self.tokens.get(*i).is_some_and(|t| !t.skipped))
            .collect()
    }

    /// A rule's visible parts, in the order of the text: its child rules that matched a
    /// word, and the words it matched itself (those in no child's span).
    fn parts(&self, rule: usize) -> Vec<Part> {
        let mut parts: Vec<(usize, Part)> = Vec::new();
        let mut covered = std::collections::HashSet::new();
        for &child in &self.children[rule] {
            let words = self.words(child);
            if let Some(first) = words.first() {
                parts.push((*first, Part::Rule(child)));
                covered.extend(words);
            }
        }
        for word in self.words(rule) {
            if !covered.contains(&word) {
                parts.push((word, Part::Token(word)));
            }
        }
        parts.sort_by_key(|(at, _)| *at);
        parts.into_iter().map(|(_, part)| part).collect()
    }

    /// The node for `rule`, `depth` levels still to draw: a chain of single-part rules
    /// folded into one box, then its parts.
    fn node(&self, rule: usize, depth: usize, count: &mut usize) -> Node {
        *count += 1;
        let mut chain = vec![rule];
        let mut parts = self.parts(rule);
        while let [Part::Rule(only)] = parts.as_slice() {
            let only = *only;
            chain.push(only);
            parts = self.parts(only);
        }
        let name = |r: usize| self.rules[r].name.clone();
        let lines = match chain.as_slice() {
            [one] => vec![name(*one)],
            [a, b] => vec![name(*a), name(*b)],
            [a, .., z] => vec![
                name(*a),
                match chain.len() - 2 {
                    1 => "\u{22ee} 1 more rule".to_owned(),
                    n => format!("\u{22ee} {n} more rules"),
                },
                name(*z),
            ],
            [] => Vec::new(),
        };
        if depth == 0 && !parts.is_empty() {
            let mut lines = lines;
            lines.push(format!("\u{25b8} {} parts not drawn", parts.len()));
            return Node {
                lines,
                kind: BoxKind::Cut,
                children: Vec::new(),
            };
        }
        let children = parts
            .into_iter()
            .map(|part| match part {
                Part::Rule(r) => self.node(r, depth - 1, count),
                Part::Token(t) => {
                    *count += 1;
                    Node {
                        lines: vec![
                            shown_text(&self.tokens[t].text),
                            self.tokens[t].kind_label(),
                        ],
                        kind: BoxKind::Leaf,
                        children: Vec::new(),
                    }
                }
            })
            .collect();
        Node {
            lines,
            kind: BoxKind::Branch,
            children,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A component as Rumoca's Parse tree writes one, cut down: tokens with positions, a
    /// name of one token, empty and false fields, and a modification.
    fn component() -> Value {
        let token = |text: &str| json!({ "text": text, "location": { "start_line": 1 }, "token_number": 3, "token_type": 64 });
        json!({
            "name": "soviet",
            "name_token": token("soviet"),
            "type_name": { "name": [token("RbmkNightCore")], "def_id": null },
            "def_id": null,
            "is_final": false,
            "description": [],
            "modifications": { "scram": { "Terminal": { "token": token("1"), "terminal_type": "UnsignedInteger" } } },
            "location": { "start_line": 1 },
        })
    }

    /// **The diagram shows what the node holds, and only that**: a box per shown field,
    /// a token as its text, a name as its dotted text, and nothing for positions, empty,
    /// null or false fields.
    #[test]
    fn a_tree_diagram_draws_what_the_node_holds() {
        let d = Diagram::tree("soviet", &component(), 4).expect("a diagram");
        let texts: Vec<String> = d.boxes.iter().map(|b| b.lines.join(" | ")).collect();
        assert_eq!(texts[0], "soviet", "the root first");
        for expected in [
            "name | \"soviet\"",
            "name_token | \"soviet\"",
            "type_name | RbmkNightCore",
            "token | \"1\"",
            "terminal_type | \"UnsignedInteger\"",
        ] {
            assert!(
                texts.iter().any(|t| t == expected),
                "no {expected:?} in {texts:?}"
            );
        }
        for absent in ["location", "def_id", "is_final", "description"] {
            assert!(
                !texts.iter().any(|t| t.starts_with(absent)),
                "{absent} drawn: {texts:?}"
            );
        }
        // Every box but the root has the line from its parent.
        assert_eq!(d.lines.len(), d.boxes.len() - 1);
        // No two boxes in one row overlap.
        for a in &d.boxes {
            for b in &d.boxes {
                if a != b && a.y == b.y {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x, "{a:?} overlaps {b:?}");
                }
            }
        }
        assert!(
            d.boxes
                .iter()
                .all(|b| b.x >= 0.0 && b.x + b.w <= d.width + 0.01)
        );
    }

    /// At its depth a branch says how much it did not draw, and a diagram too big to read
    /// is refused with how to ask for less.
    #[test]
    fn a_diagram_says_what_it_cut_and_refuses_what_cannot_be_read() {
        let d = Diagram::tree("soviet", &component(), 1).expect("a diagram");
        let cut = d
            .boxes
            .iter()
            .find(|b| b.lines[0] == "modifications")
            .expect("the modifications box");
        assert_eq!(cut.kind, BoxKind::Cut);
        assert_eq!(cut.lines[1], "\u{25b8} 1 more field");
        let wide = Value::Array((0..100).map(|i| json!(i)).collect());
        let refused = Diagram::tree("many", &wide, 2).unwrap_err();
        assert!(refused.contains("101 boxes"), "{refused}");
        assert!(Diagram::tree("x", &wide, MAX_DEPTH + 1).is_err());
    }

    /// A real trace of a small file, as the page carries it.
    fn traced(source: &str) -> Value {
        let (_, traces) = rumoca_phase_parse::parse_trace::capture(|| {
            rumoca_phase_parse::parse_to_ast(source, "M.mo")
        });
        let t = &traces[0];
        json!({
            "tokens": t.tokens.iter().map(|k| json!([k.text, k.kind, k.line, k.column, k.skipped, k.kind_index])).collect::<Vec<_>>(),
            "rules": t.rules.iter().map(|r| {
                let (a, b) = r.tokens.map_or((None, None), |(a, b)| (Some(a), Some(b)));
                json!([r.rule, r.parent, a, b])
            }).collect::<Vec<_>>(),
        })
    }

    /// **A token strip is every token on the line**, punctuation and whitespace too,
    /// each with the grammar's name for its kind; the skipped ones are marked.
    #[test]
    fn a_token_strip_shows_every_token_on_the_line() {
        let trace = traced("model M\n  Real x(start = 1);\nend M;\n");
        let d = Diagram::tokens(&trace, 2).expect("a strip");
        let texts: Vec<String> = d.boxes.iter().skip(1).map(|b| b.lines.join(" ")).collect();
        assert_eq!(texts[0], "\u{2423}\u{2423} Whitespace");
        assert!(texts.contains(&"( LParen".to_owned()), "{texts:?}");
        assert!(texts.contains(&"; Semicolon".to_owned()), "{texts:?}");
        assert_eq!(d.boxes[1].kind, BoxKind::Skipped);
        assert!(Diagram::tokens(&trace, 9).is_err(), "no line 9");
        // The identifier's kind, which parol named after its regular expression, is cut
        // short with its number.
        let real = texts.iter().find(|t| t.starts_with("Real ")).expect("Real");
        assert!(real.ends_with("#64"), "{real}");
    }

    /// **A derivation is the rules the parser applied**, down to the tokens: the clause's
    /// rule at the top, the declaration's words at the leaves, chains folded and absent
    /// optional parts left out.
    #[test]
    fn a_derivation_shows_the_rules_down_to_the_tokens() {
        let trace = traced("model M\n  Real x(start = 1);\nend M;\n");
        let d = Diagram::derivation(&trace, 2, "component_clause", 20).expect("a derivation");
        assert_eq!(d.boxes[0].lines[0], "component_clause");
        let leaves: Vec<String> = d
            .boxes
            .iter()
            .filter(|b| b.kind == BoxKind::Leaf)
            .map(|b| b.lines[0].clone())
            .collect();
        assert_eq!(leaves, ["Real", "x", "(", "start", "=", "1", ")"]);
        assert!(
            d.boxes
                .iter()
                .any(|b| b.lines.iter().any(|l| l.contains(" more rule"))),
            "a chain is folded"
        );
        assert!(Diagram::derivation(&trace, 1, "component_clause", 20).is_err());
        let shallow = Diagram::derivation(&trace, 2, "component_clause", 1).expect("cut");
        assert!(shallow.boxes.iter().any(|b| b.kind == BoxKind::Cut));
    }

    /// The SVG carries every box and line, its text escaped.
    #[test]
    fn the_svg_draws_every_box_and_line() {
        let d = Diagram::tree("<root>", &component(), 4).expect("a diagram");
        let svg = d.to_svg();
        assert_eq!(svg.matches("<rect").count(), d.boxes.len());
        assert_eq!(svg.matches("<line").count(), d.lines.len());
        assert!(svg.contains("&lt;root&gt;"), "{svg}");
    }
}
