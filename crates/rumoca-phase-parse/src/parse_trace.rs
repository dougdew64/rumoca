//! Observation of the parser's own work: every token it consumed and every
//! grammar rule it applied, for tools that show how a file was parsed.
//!
//! The parser normally runs with parol's parse tree *trimmed*: it builds the
//! AST through the grammar's semantic actions and tells no tree builder
//! anything, which is what makes it fast. Trimming changes only what a tree
//! builder is told; the parse itself (the lookahead, the productions chosen,
//! the semantic actions, the AST) is the same either way.
//!
//! A capture scope ([`capture`]) asks the parser, on this thread and only while
//! the scope is open, to run untrimmed into a builder that records what it is
//! told ([`ParseTrace`]). Every parse the scope encloses is recorded, so a
//! caller that opens it around its real work (a session updating a document,
//! say) observes the parse that work made, not a second one. Outside a scope
//! nothing changes and nothing is recorded.
//!
//! # Cost
//!
//! A trace holds every token and every rule node of the file: for a file of a
//! few hundred lines, some thousands of tokens and tens of thousands of nodes.
//! Open a scope only around the parses you want to show.

use std::cell::RefCell;

use parol_runtime::parser::parse_tree_type::TreeConstruct;
use parol_runtime::{ParolError, Token};

/// One token the scanner produced, in order. Whitespace, newlines and comments
/// are tokens too: the scanner makes them and the parser passes them over
/// (`skipped`), so the grammar's rules never match them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracedToken {
    /// The token's text, as written.
    pub text: String,
    /// The grammar's name for the token's kind (`TERMINAL_NAMES`), such as
    /// `"Ident"` or `"Semicolon"`.
    pub kind: &'static str,
    /// The kind's index in the scanner's terminal list.
    pub kind_index: u16,
    /// Where the token starts: 1-based line and column.
    pub line: u32,
    pub column: u32,
    /// Its byte range in the parsed text, end exclusive.
    pub start: u32,
    pub end: u32,
    /// Whitespace, a newline or a comment: a token the parser skips
    /// (`Token::is_skip_token`).
    pub skipped: bool,
}

/// One application of a grammar rule: a node of the concrete parse tree.
///
/// Nodes are stored flat, in the order the parser opened them (a pre-order walk
/// of the tree), each naming its parent, so even a deeply nested expression is
/// a plain list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracedRule {
    /// The grammar's name for the rule (its non-terminal), such as
    /// `"component_clause"`, including the helper rules parol derives from the
    /// grammar's optional and repeated parts (`..Opt`, `..List`). The first
    /// node is parol's own root, named `""`: it holds the start rule
    /// (`stored_definition`) and any skipped tokens after it.
    pub rule: &'static str,
    /// The enclosing rule's index in [`ParseTrace::rules`]; `None` for the root.
    pub parent: Option<usize>,
    /// The first and last token the rule covered, as indices into
    /// [`ParseTrace::tokens`]; `None` for a rule that matched nothing (an
    /// optional part that was absent).
    pub tokens: Option<(usize, usize)>,
}

/// **What the parser did with one text**: the file it was told it parsed, the
/// tokens it consumed and the rules it applied, and whether the parse succeeded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseTrace {
    /// The file name the parse was given.
    pub file_name: String,
    pub tokens: Vec<TracedToken>,
    pub rules: Vec<TracedRule>,
    /// `false` when the parse stopped at an error; the trace then holds what
    /// the parser did up to it.
    pub succeeded: bool,
}

thread_local! {
    /// Ambient capture buffer: `Some` while a capture scope is open.
    static CAPTURE: RefCell<Option<Vec<ParseTrace>>> = const { RefCell::new(None) };
}

/// **Run `run` inside a parse-capture scope** and return its result with a
/// trace of every parse it made on this thread, in order. A scope already open
/// is set aside for the duration and restored after, so scopes nest.
pub fn capture<R>(run: impl FnOnce() -> R) -> (R, Vec<ParseTrace>) {
    let outer = CAPTURE.with(|capture| capture.borrow_mut().replace(Vec::new()));
    let result = run();
    let traces = CAPTURE.with(|capture| {
        let mut slot = capture.borrow_mut();
        let traces = slot.take().unwrap_or_default();
        *slot = outer;
        traces
    });
    (result, traces)
}

/// Whether a capture scope is open on this thread.
pub(crate) fn capturing() -> bool {
    CAPTURE.with(|capture| capture.borrow().is_some())
}

/// Hand a finished trace to the open scope, if one is still open.
pub(crate) fn record(trace: ParseTrace) {
    CAPTURE.with(|capture| {
        if let Some(traces) = capture.borrow_mut().as_mut() {
            traces.push(trace);
        }
    });
}

/// The tree builder that records: parol tells it of each rule it opens and
/// closes and each token it consumes.
pub(crate) struct Recorder {
    pub(crate) trace: ParseTrace,
    /// The rules open now, innermost last.
    open: Vec<usize>,
}

impl Recorder {
    pub(crate) fn new(file_name: &str) -> Self {
        Self {
            trace: ParseTrace {
                file_name: file_name.to_owned(),
                ..ParseTrace::default()
            },
            open: Vec::new(),
        }
    }
}

impl<'t> TreeConstruct<'t> for Recorder {
    type Error = ParolError;
    type Tree = ();

    fn open_non_terminal(
        &mut self,
        name: &'static str,
        _size_hint: Option<usize>,
    ) -> Result<(), Self::Error> {
        self.trace.rules.push(TracedRule {
            rule: name,
            parent: self.open.last().copied(),
            tokens: None,
        });
        self.open.push(self.trace.rules.len() - 1);
        Ok(())
    }

    fn close_non_terminal(&mut self) -> Result<(), Self::Error> {
        self.open.pop();
        Ok(())
    }

    fn add_token(&mut self, token: &Token<'t>) -> Result<(), Self::Error> {
        let index = self.trace.tokens.len();
        let kind = crate::generated::modelica_parser::TERMINAL_NAMES
            .get(usize::from(token.token_type))
            .copied()
            .unwrap_or("?");
        self.trace.tokens.push(TracedToken {
            text: token.text().to_owned(),
            kind,
            kind_index: token.token_type,
            line: token.location.start_line,
            column: token.location.start_column,
            start: token.location.start,
            end: token.location.end,
            skipped: token.is_skip_token(),
        });
        // Every open rule covers this token.
        for &rule in &self.open {
            let span = &mut self.trace.rules[rule].tokens;
            *span = Some(span.map_or((index, index), |(first, _)| (first, index)));
        }
        Ok(())
    }

    fn build(self) -> Result<Self::Tree, Self::Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A trace records the parse the scope enclosed, and changes nothing about
    /// it**: the AST is the one an unobserved parse makes, every token is there
    /// (punctuation too), rules nest inside their parents, and outside the scope
    /// nothing is recorded.
    #[test]
    fn a_captured_parse_is_the_same_parse_with_its_tokens_and_rules() {
        let source = "model M\n  Real x(start = 1);\nend M;\n";
        let plain = crate::parse_to_ast(source, "M.mo").expect("parses");
        let (observed, traces) = capture(|| crate::parse_to_ast(source, "M.mo"));
        assert_eq!(
            observed.expect("parses"),
            plain,
            "observing changed the AST"
        );
        assert_eq!(traces.len(), 1);
        let trace = &traces[0];
        assert!(trace.succeeded);
        assert_eq!(trace.file_name, "M.mo");
        // Every token the scanner made, whitespace too; the parser skipped those.
        let text = |i: usize| trace.tokens[i].text.as_str();
        let all: String = (0..trace.tokens.len()).map(text).collect();
        assert_eq!(all, source, "the tokens are the whole text");
        let grammar: Vec<&str> = (0..trace.tokens.len())
            .filter(|i| !trace.tokens[*i].skipped)
            .map(text)
            .collect();
        assert_eq!(
            grammar,
            [
                "model", "M", "Real", "x", "(", "start", "=", "1", ")", ";", "end", "M", ";"
            ]
        );
        let at = |t: &str| trace.tokens.iter().position(|k| k.text == t).unwrap();
        assert_eq!(trace.tokens[at("(")].kind, "LParen");
        assert_eq!(trace.tokens[at(" ")].kind, "Whitespace");
        assert_eq!(
            (
                trace.tokens[at("Real")].line,
                trace.tokens[at("Real")].column
            ),
            (2, 3)
        );
        // parol's own root, unnamed, holds the start rule and the skipped tokens after it.
        assert_eq!(trace.rules[0].rule, "");
        assert_eq!(trace.rules[0].parent, None);
        assert_eq!(trace.rules[1].rule, "stored_definition");
        assert_eq!(trace.rules[1].parent, Some(0));
        let clause = trace
            .rules
            .iter()
            .find(|r| r.rule == "component_clause")
            .expect("the declaration's rule");
        // A skipped token is told to the builder with the next real one, inside the
        // rules open then; the grammar's own tokens of the clause are its words.
        let (first, last) = clause.tokens.expect("it covered tokens");
        let words: Vec<&str> = (first..=last)
            .filter(|i| !trace.tokens[*i].skipped)
            .map(text)
            .collect();
        assert_eq!(
            words,
            ["Real", "x", "(", "start", "=", "1", ")"],
            "not the `;`"
        );
        for (i, rule) in trace.rules.iter().enumerate() {
            let Some(parent) = rule.parent else { continue };
            assert!(parent < i, "a parent is opened before its child");
            let (Some((a, b)), Some((pa, pb))) = (rule.tokens, trace.rules[parent].tokens) else {
                continue;
            };
            assert!(pa <= a && b <= pb, "a rule lies inside its parent");
        }
        let (_, none) = capture(|| ());
        assert!(none.is_empty());
        assert!(!capturing(), "the scope is closed after");
    }

    /// A failed parse is recorded as far as it went, and says it failed.
    #[test]
    fn a_failed_parse_is_recorded_as_failed() {
        let (_, traces) = capture(|| crate::parse_to_ast("model M\n  Real x\nend M;\n", "M.mo"));
        assert!(!traces.is_empty());
        assert!(!traces[0].succeeded);
        assert!(!traces[0].tokens.is_empty());
    }

    /// The observing parse copies the generated one but for the trim, so the
    /// lookahead it is given must be the generated parser's.
    #[test]
    fn the_observing_parse_uses_the_generated_lookahead() {
        let generated = include_str!("generated/modelica_parser.rs");
        assert!(
            generated.contains(&format!("const MAX_K: usize = {};", crate::OBSERVED_MAX_K)),
            "the generated parser's MAX_K changed: update OBSERVED_MAX_K in lib.rs"
        );
        assert!(
            generated.contains("llk_parser.trim_parse_tree();"),
            "the generated parse_into changed: re-copy it into parse_into_observed"
        );
    }
}
