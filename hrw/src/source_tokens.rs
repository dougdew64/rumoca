//! **Modelica colouring by grammar, from Rumoca's own language server.**
//!
//! One function, [`classify`], used by every source view: the source panel's colours
//! (`colour_lines`, which the window and the report both draw) and the report's
//! side-by-side Flatten view. It takes **the compile's own tree of the text** (the Parse
//! stage's, the session's parse) and asks Rumoca's language server for its semantic tokens
//! (`rumoca_tool_lsp::handle_semantic_tokens`, the code the Rumoca VS Code extension
//! colours Modelica with), so HRW colours Modelica exactly as Rumoca's editor does
//! (Doug, 2026-12-03: one computation, every view).
//!
//! # What it knows, and what it does not
//!
//! Rumoca's classifier walks the **parsed syntax tree**, so it colours by grammar
//! position: a type name in a declaration is a type, a declared component is a
//! parameter or a variable by its own prefix, a call head is a function. **It does not
//! resolve names**: a name *used* in an equation is a variable even when it names a
//! parameter. Colouring by what a reference refers to needs name resolution, which
//! the compile does not record per reference (`docs/ideas.md` #93).
//!
//! # The wire format
//!
//! The handler returns Language Server Protocol semantic tokens. They are read in
//! the protocol's documented encoding (five integers per token: line delta, start
//! delta, length, type, modifiers, columns in UTF-16 code units) through serde, so
//! HRW needs no dependency on the `lsp-types` crate. The kinds come from Rumoca's own
//! legend (`get_semantic_token_legend`), by name.
//!
//! **HRW never parses to colour** (Doug, 2026-12-24). Until then `classify` parsed the
//! text itself, a second parse beside the compile's, and a breakpoint in Rumoca's parser
//! stopped in HRW's colouring before the compile's parse. A text with no tree of its own
//! from the compile (before the compile lands, an equation snippet) gets HRW's lexer
//! colouring (`modelica_lex`), which needs no parse.

use serde_json::{Value, json};

/// What Rumoca's language server says a run of source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticKind {
    Namespace,
    Type,
    Class,
    Parameter,
    Variable,
    /// Rumoca's legend uses the protocol's `property` slot for constants
    /// (`semantic_tokens.rs`: "5: constant").
    Constant,
    Function,
    Keyword,
    Comment,
    String,
    Number,
    Operator,
}

impl SemanticKind {
    /// Every kind, for tests and for the pages' stylesheet.
    pub const ALL: &'static [SemanticKind] = &[
        SemanticKind::Namespace,
        SemanticKind::Type,
        SemanticKind::Class,
        SemanticKind::Parameter,
        SemanticKind::Variable,
        SemanticKind::Constant,
        SemanticKind::Function,
        SemanticKind::Keyword,
        SemanticKind::Comment,
        SemanticKind::String,
        SemanticKind::Number,
        SemanticKind::Operator,
    ];

    /// The kind a legend entry names, or `None` for one HRW does not colour.
    fn from_legend(name: &str) -> Option<Self> {
        Some(match name {
            "namespace" => Self::Namespace,
            "type" => Self::Type,
            "class" => Self::Class,
            "parameter" => Self::Parameter,
            "variable" => Self::Variable,
            "property" => Self::Constant,
            "function" => Self::Function,
            "keyword" => Self::Keyword,
            "comment" => Self::Comment,
            "string" => Self::String,
            "number" => Self::Number,
            "operator" => Self::Operator,
            _ => return None,
        })
    }

    /// The pages' CSS class for this kind.
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Namespace => "tk-namespace",
            Self::Type => "tk-type",
            Self::Class => "tk-class",
            Self::Parameter => "tk-parameter",
            Self::Variable => "tk-variable",
            Self::Constant => "tk-constant",
            Self::Function => "tk-function",
            Self::Keyword => "tk-keyword",
            Self::Comment => "tk-comment",
            Self::String => "tk-string",
            Self::Number => "tk-number",
            Self::Operator => "tk-operator",
        }
    }
}

/// One coloured run, within one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticSpan {
    /// 0-based line, as [`str::lines`] counts them.
    pub line: usize,
    /// Byte offsets within the line, for Rust.
    pub start_byte: usize,
    pub end_byte: usize,
    /// UTF-16 offsets within the line, for the pages' script (JavaScript strings
    /// index in UTF-16 units, as the protocol does).
    pub start16: usize,
    pub end16: usize,
    pub kind: SemanticKind,
}

/// Rumoca's colouring of `text`, line by line, from `tree`, the compile's tree of exactly
/// that text.
pub fn classify(tree: &rumoca_ir_ast::StoredDefinition, text: &str) -> Vec<SemanticSpan> {
    let Some(result) = rumoca_tool_lsp::handle_semantic_tokens(tree, text) else {
        return Vec::new();
    };
    let legend: Vec<Option<SemanticKind>> =
        serde_json::to_value(rumoca_tool_lsp::get_semantic_token_legend())
            .ok()
            .and_then(|v| v["tokenTypes"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|t| t.as_str().and_then(SemanticKind::from_legend))
            .collect();
    let data: Vec<u64> = serde_json::to_value(result)
        .ok()
        .and_then(|v| v["data"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    let lines: Vec<&str> = text.lines().collect();
    decode(&data, &legend, &lines)
}

/// Decode the protocol's five-integer tokens into spans on `lines`.
fn decode(data: &[u64], legend: &[Option<SemanticKind>], lines: &[&str]) -> Vec<SemanticSpan> {
    let mut spans = Vec::new();
    let (mut line, mut start) = (0usize, 0usize);
    for token in data.chunks_exact(5) {
        let (delta_line, delta_start, length, kind) = (
            token[0] as usize,
            token[1] as usize,
            token[2] as usize,
            token[3] as usize,
        );
        if delta_line > 0 {
            line += delta_line;
            start = delta_start;
        } else {
            start += delta_start;
        }
        let (Some(Some(kind)), Some(text)) = (legend.get(kind), lines.get(line)) else {
            continue;
        };
        let (Some(start_byte), Some(end_byte)) =
            (byte_at(text, start), byte_at(text, start + length))
        else {
            continue;
        };
        spans.push(SemanticSpan {
            line,
            start_byte,
            end_byte,
            start16: start,
            end16: start + length,
            kind: *kind,
        });
    }
    spans
}

/// The byte offset of a UTF-16 column in `line`, or `None` past its end or mid-character.
fn byte_at(line: &str, col16: usize) -> Option<usize> {
    let mut units = 0usize;
    for (byte, ch) in line.char_indices() {
        if units == col16 {
            return Some(byte);
        }
        units += ch.len_utf16();
    }
    (units == col16).then_some(line.len())
}

/// One coloured run of a line, as every view paints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourSpan {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start16: usize,
    pub end16: usize,
    pub kind: SemanticKind,
}

/// **The colouring of `text`, line by line: Rumoca's kinds wherever Rumoca gives one,
/// HRW's lexer elsewhere.** Rumoca's classifier walks the syntax tree, which holds no
/// comments, no description strings and not every keyword (`parameter`, `equation`,
/// `end` are absent; checked 2026-12-03), so the lexer is the base and Rumoca is laid
/// over it. Where both speak, Rumoca wins: it is the authority, and it knows what the
/// lexer cannot (a type from a component, `der` as an operator keyword). One list per
/// [`str::lines`] line; runs the lexer leaves uncoloured (identifiers, operators,
/// whitespace) are absent and take the default colour.
///
/// `tree` is the compile's tree of exactly `text`; without one, the lexer alone colours.
pub fn colour_lines(
    text: &str,
    tree: Option<&rumoca_ir_ast::StoredDefinition>,
) -> Vec<Vec<ColourSpan>> {
    let semantic = tree.map(|tree| classify(tree, text)).unwrap_or_default();
    let lexed = crate::source_view::SourceHighlight::lexed(text);
    text.lines()
        .enumerate()
        .map(|(i, line)| {
            let rumoca: Vec<&SemanticSpan> = semantic.iter().filter(|s| s.line == i).collect();
            let lexer: Vec<(usize, usize, SemanticKind)> = lexed
                .line(i)
                .iter()
                .filter_map(|t| lexer_kind(t.kind).map(|k| (t.start, t.end, k)))
                .collect();
            merge_line(line, &rumoca, &lexer)
        })
        .collect()
}

/// **The colouring of one line of Modelica that HRW printed from Rumoca's IR**, such
/// as a flat equation. Rumoca's classifier needs a parsed file, which `0 = R.v - …`
/// is not, so the base is HRW's lexer, and the meaning layer is `names`: the runs
/// the printer wrote from a variable reference (`expr_format::format_expr_with_refs`),
/// each with the kind the model's variables table gives it. Where both speak, the
/// names win, as Rumoca's kinds win in [`colour_lines`].
pub fn colour_printed(line: &str, names: &[(usize, usize, SemanticKind)]) -> Vec<ColourSpan> {
    let utf16 = |byte: usize| line[..byte].encode_utf16().count();
    let meaning: Vec<SemanticSpan> = names
        .iter()
        .filter(|(a, b, _)| {
            a < b && *b <= line.len() && line.is_char_boundary(*a) && line.is_char_boundary(*b)
        })
        .map(|&(a, b, kind)| SemanticSpan {
            line: 0,
            start_byte: a,
            end_byte: b,
            start16: utf16(a),
            end16: utf16(b),
            kind,
        })
        .collect();
    let meaning: Vec<&SemanticSpan> = meaning.iter().collect();
    let lexed = crate::source_view::SourceHighlight::lexed(line);
    let lexer: Vec<(usize, usize, SemanticKind)> = lexed
        .line(0)
        .iter()
        .filter_map(|t| lexer_kind(t.kind).map(|k| (t.start, t.end, k)))
        .collect();
    merge_line(line, &meaning, &lexer)
}

/// The lexer's kinds that carry colour, as semantic kinds.
fn lexer_kind(kind: crate::modelica_lex::TokenKind) -> Option<SemanticKind> {
    use crate::modelica_lex::TokenKind as T;
    match kind {
        T::Keyword => Some(SemanticKind::Keyword),
        T::Type => Some(SemanticKind::Type),
        T::Number => Some(SemanticKind::Number),
        T::String => Some(SemanticKind::String),
        T::Comment => Some(SemanticKind::Comment),
        T::Identifier | T::Operator | T::Whitespace => None,
    }
}

/// Cut a line at every boundary of both layers; each piece takes Rumoca's kind if a
/// Rumoca span covers it, else the lexer's; adjacent pieces of one kind are joined.
fn merge_line(
    line: &str,
    rumoca: &[&SemanticSpan],
    lexer: &[(usize, usize, SemanticKind)],
) -> Vec<ColourSpan> {
    let mut cuts = vec![0, line.len()];
    for s in rumoca {
        cuts.extend([s.start_byte, s.end_byte]);
    }
    for (a, b, _) in lexer {
        cuts.extend([*a, *b]);
    }
    cuts.retain(|&p| p <= line.len() && line.is_char_boundary(p));
    cuts.sort_unstable();
    cuts.dedup();
    let utf16 = |byte: usize| line[..byte].encode_utf16().count();
    let mut out: Vec<ColourSpan> = Vec::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let kind = rumoca
            .iter()
            .find(|s| s.start_byte <= a && b <= s.end_byte)
            .map(|s| s.kind)
            .or_else(|| {
                lexer
                    .iter()
                    .find(|(s, e, _)| *s <= a && b <= *e)
                    .map(|(_, _, k)| *k)
            });
        let Some(kind) = kind else { continue };
        match out.last_mut() {
            Some(last) if last.kind == kind && last.end_byte == a => {
                last.end_byte = b;
                last.end16 = utf16(b);
            }
            _ => out.push(ColourSpan {
                start_byte: a,
                end_byte: b,
                start16: utf16(a),
                end16: utf16(b),
                kind,
            }),
        }
    }
    out
}

/// The colouring as the pages carry it: one list per line of `[start16, end16, class]`.
pub fn colours_json(lines: &[Vec<ColourSpan>]) -> Value {
    json!(
        lines
            .iter()
            .map(|line| line
                .iter()
                .map(|s| json!([s.start16, s.end16, s.kind.css_class()]))
                .collect::<Vec<_>>())
            .collect::<Vec<_>>()
    )
}

/// The pages' colours for each kind, generated from HRW's one palette
/// ([`crate::colors::semantic_color`]) so the window's source pane and the pages cannot differ:
/// dark by default, as the pages are in any browser, and light only in a light VS Code theme
/// (`body.vscode-light`).
pub fn page_css() -> String {
    let mut light = String::new();
    let mut dark = String::new();
    for &kind in SemanticKind::ALL {
        if let Some(c) = crate::colors::semantic_color(kind, false) {
            light.push_str(&format!(
                ".{} {{ color: {}; }}\n",
                kind.css_class(),
                c.hex()
            ));
        }
        if let Some(c) = crate::colors::semantic_color(kind, true) {
            dark.push_str(&format!(
                " .{} {{ color: {}; }}\n",
                kind.css_class(),
                c.hex()
            ));
        }
    }
    // The dark colours unscoped, then the light ones under the more specific selector.
    let mut css = String::new();
    for line in dark.lines() {
        css.push_str(line.trim_start());
        css.push('\n');
    }
    for line in light.lines() {
        css.push_str("body.vscode-light ");
        css.push_str(line);
        css.push('\n');
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree of `text`, as the compile would have made it (a test may parse).
    fn tree(text: &str) -> rumoca_ir_ast::StoredDefinition {
        rumoca_phase_parse::parse_to_ast(text, "t.mo").expect("parses")
    }

    /// **Rumoca's classifier, by grammar**: in a declaration the type name is a type
    /// (or class) and the component is a variable, a parameter by its prefix; keywords,
    /// comments, strings and numbers are theirs. A name used in an equation is a
    /// variable even when it names a parameter: grammar, not resolution.
    #[test]
    fn rumoca_colours_by_grammar() {
        let text = "model M \"doc\"\n  // a comment\n  parameter Real k = 2;\n  Real x;\nequation\n  der(x) = -k*x;\nend M;\n";
        let spans = classify(&tree(text), text);
        let lines: Vec<&str> = text.lines().collect();
        let kind_of = |line: usize, word: &str| -> Option<SemanticKind> {
            let at = lines[line].find(word)?;
            spans
                .iter()
                .find(|s| s.line == line && s.start_byte <= at && at < s.end_byte)
                .map(|s| s.kind)
        };
        assert_eq!(
            kind_of(0, "model"),
            Some(SemanticKind::Keyword),
            "{spans:?}"
        );
        assert_eq!(kind_of(0, "M"), Some(SemanticKind::Class));
        assert_eq!(kind_of(2, "Real"), Some(SemanticKind::Type));
        assert_eq!(
            kind_of(1, "comment"),
            None,
            "the syntax tree holds no comments, so Rumoca colours none (the lexer does)"
        );
        assert_eq!(
            kind_of(2, "k"),
            Some(SemanticKind::Parameter),
            "declared with `parameter`"
        );
        assert_eq!(kind_of(3, "x"), Some(SemanticKind::Variable));
        assert_eq!(kind_of(2, "2"), Some(SemanticKind::Number));
        assert_eq!(
            kind_of(5, "k"),
            Some(SemanticKind::Variable),
            "a USE of the parameter is a variable: Rumoca's classifier does not resolve names"
        );
    }

    /// **The merged colouring: Rumoca over the lexer.** The comment and the description
    /// string come from the lexer, which alone sees them; `parameter` too; the class
    /// name, the parameter and `der` come from Rumoca. Adjacent runs of one kind join.
    #[test]
    fn colour_lines_lays_rumoca_over_the_lexer() {
        let text = "model M \"doc\"\n  // a comment\n  parameter Real k = 2;\nequation\n  der(k) = 0;\nend M;\n";
        let lines: Vec<&str> = text.lines().collect();
        let colours = colour_lines(text, Some(&tree(text)));
        assert_eq!(colours.len(), lines.len());
        let at = |line: usize, word: &str| -> Option<SemanticKind> {
            let byte = lines[line].find(word)?;
            colours[line]
                .iter()
                .find(|s| s.start_byte <= byte && byte < s.end_byte)
                .map(|s| s.kind)
        };
        assert_eq!(at(0, "M"), Some(SemanticKind::Class), "Rumoca");
        assert_eq!(
            at(0, "\"doc\""),
            Some(SemanticKind::String),
            "the lexer, where Rumoca is silent"
        );
        assert_eq!(
            at(1, "// a comment"),
            Some(SemanticKind::Comment),
            "the lexer"
        );
        assert_eq!(at(2, "parameter"), Some(SemanticKind::Keyword), "the lexer");
        assert_eq!(at(2, "k"), Some(SemanticKind::Parameter), "Rumoca");
        assert_eq!(
            at(4, "der"),
            Some(SemanticKind::Keyword),
            "Rumoca calls `der` a keyword"
        );
        assert_eq!(at(3, "equation"), Some(SemanticKind::Keyword));
        let comment = colours[1]
            .iter()
            .find(|s| s.kind == SemanticKind::Comment)
            .unwrap();
        assert_eq!(
            &lines[1][comment.start_byte..comment.end_byte],
            "// a comment",
            "one joined run"
        );
        // Without the compile's tree, the lexer alone colours, and parses nothing.
        let broken = colour_lines("model broken ( // note", None);
        assert!(broken[0].iter().any(|s| s.kind == SemanticKind::Comment));
    }

    /// UTF-16 columns map to byte offsets across multi-byte characters, and a column
    /// past the line or inside a character is refused.
    #[test]
    fn columns_are_utf16() {
        let line = "a\u{2192}b"; // the arrow is 3 bytes, 1 UTF-16 unit
        assert_eq!(byte_at(line, 0), Some(0));
        assert_eq!(byte_at(line, 1), Some(1));
        assert_eq!(byte_at(line, 2), Some(4));
        assert_eq!(byte_at(line, 3), Some(5));
        assert_eq!(byte_at(line, 4), None);
        let legend = [Some(SemanticKind::Keyword)];
        // One token on line 1, columns 2..3 (the "b").
        let spans = decode(&[1, 2, 1, 0, 0], &legend, &["x", line]);
        assert_eq!(
            spans,
            [SemanticSpan {
                line: 1,
                start_byte: 4,
                end_byte: 5,
                start16: 2,
                end16: 3,
                kind: SemanticKind::Keyword
            }]
        );
    }

    /// Every kind HRW colours has a page class, and the stylesheet carries both themes
    /// from the one palette.
    #[test]
    fn the_pages_stylesheet_comes_from_the_palette() {
        let css = page_css();
        let light = crate::colors::semantic_color(SemanticKind::Keyword, false).unwrap();
        let dark = crate::colors::semantic_color(SemanticKind::Keyword, true).unwrap();
        let dark_rule = format!(".tk-keyword {{ color: {}; }}", dark.hex());
        assert!(css.lines().any(|line| line == dark_rule));
        assert!(css.contains(&format!(
            "body.vscode-light .tk-keyword {{ color: {}; }}",
            light.hex()
        )));
        // Dark does not wait on the system's setting: a browser on a light desktop shows it.
        assert!(!css.contains("prefers-color-scheme"));
    }
}
