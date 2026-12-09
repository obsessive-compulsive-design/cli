//! What a statement and a comment say of themselves (SPEC.md §8.1).
//!
//! - E116: an expression statement that does nothing. A call, a `new`, an
//!   assignment, an `await`, a `yield` and `i++` may do something; a name, a literal,
//!   a read, a comparison, an arithmetic expression, an arrow, a literal of an object
//!   or an array and a template do not. A pattern that names nothing takes nothing
//!   from its value, and is the same finding.
//! - E132: a comment that is no doc comment and whose text is code: consecutive `//`
//!   lines joined, a leading `*` stripped from each line of a block comment. It is
//!   code when it holds one of `(`, `{`, `[`, `=` and parses as statements or
//!   declarations, at the top of a module or in a function, of which one at least
//!   is no statement E116 would refuse: `// (see above)` is prose.

use crate::{nodes, within};
use sjs_diag::{Code, Diagnostic, Severity, SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree, TokenKind, TriviaKind};

const IDLE: &str = "this statement does nothing: only a call, a `new`, an assignment, an `await` or a `yield` has an effect; remove it, or use its value (SPEC.md §8.1)";
const DIRECTIVE: &str = "a string on a line of its own does nothing: a module is strict without `\"use strict\"`; remove it (SPEC.md §8.1)";
const EMPTY: &str = "an empty pattern takes nothing from the value: remove the declaration, or name what it takes (SPEC.md §8.1)";
const COMMENTED: &str = "this comment is code: remove it, for version control keeps what was written; a comment says why, in prose (SPEC.md §8.1)";

/// The characters of which code has one at least (SPEC.md §8.1).
const MARKS: [char; 4] = ['(', '{', '[', '='];

/// Whether running an expression may do something.
fn acts(expression: &Element<'_>) -> bool {
    let Element::Node(node) = expression else {
        return false;
    };
    match node.kind() {
        NodeKind::CallExpr
        | NodeKind::NewExpr
        | NodeKind::AssignExpr
        | NodeKind::AwaitExpr
        | NodeKind::YieldExpr
        | NodeKind::UpdateExpr
        | NodeKind::ImportCall
        | NodeKind::TaggedTemplate => true,
        // What is in parentheses, or after a `?.`, is what it is.
        NodeKind::ParenExpr | NodeKind::OptionalChain => node.children().any(|inner| acts(&inner)),
        _ => false,
    }
}

/// Whether a statement is an expression that does nothing.
fn is_idle(statement: NodeRef<'_>) -> bool {
    let expression = statement.children().next();
    statement.kind() == NodeKind::ExprStmt && !expression.is_some_and(|inner| acts(&inner))
}

/// Whether `text` parses, whole, as statements or declarations of which one at least
/// does something: in a function when `wrapped`, where `return` is a statement.
fn parses(text: &str, wrapped: bool) -> bool {
    let text = if wrapped {
        format!("async function* f() {{\n{text}\n}}")
    } else {
        text.to_owned()
    };
    let source = SourceFile::new("comment.js", text.into_bytes()).ok();
    source.is_some_and(|source| {
        let (tree, found) = sjs_syntax::parse(&source);
        let clean = found.iter().all(|d| d.code.severity() == Severity::Style);
        let top: Vec<NodeRef<'_>> = nodes(tree.root()).collect();
        // The statements of the function, when there is one around them.
        let blocks = top.iter().flat_map(|function| nodes(*function));
        let inside = blocks.filter(|block| block.kind() == NodeKind::Block);
        let inside: Vec<NodeRef<'_>> = inside.flat_map(nodes).collect();
        let statements = if wrapped { inside } else { top };
        clean && statements.iter().any(|statement| !is_idle(*statement))
    })
}

/// Whether the text of a comment is code.
fn is_code(text: &str) -> bool {
    text.contains(MARKS) && (parses(text, false) || parses(text, true))
}

/// The text of a block comment: without its ends, and without the `*` that leads
/// each line.
fn block_text(comment: &str) -> String {
    let inner = comment.strip_prefix("/*").unwrap_or(comment);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    let lines = inner.lines().map(|line| {
        let line = line.trim_start();
        line.strip_prefix('*').unwrap_or(line)
    });
    lines.collect::<Vec<&str>>().join("\n")
}

/// From the start of one span to the end of another.
fn across(first: &Span, last: &Span) -> Span {
    Span::new(first.start, last.end, first.byte_start, last.byte_end)
}

struct Judge<'a> {
    source: &'a SourceFile,
    found: Vec<Diagnostic>,
    /// The `//` lines read so far that follow one another: their text, the first
    /// and the last.
    lines: Option<(String, Span, Span)>,
}

impl Judge<'_> {
    fn report(&mut self, code: Code, span: Span, message: &str) {
        let path = self.source.path();
        self.found.push(Diagnostic::new(code, path, span, message));
    }

    /// E132 for the `//` lines read so far, when their text is code.
    fn flush(&mut self) {
        if let Some((text, first, last)) = self.lines.take() {
            if is_code(&text) {
                self.report(Code::E132, across(&first, &last), COMMENTED);
            }
        }
    }

    /// Reads the comments before a token: `code` is the line the code before them
    /// ends on, whose comment stands alone.
    fn comments(&mut self, leading: &[sjs_syntax::Trivia], code: u32) {
        for trivia in leading {
            let text = self.source.slice(&trivia.span).unwrap_or_default();
            match trivia.kind {
                TriviaKind::LineComment => {
                    let line = trivia.span.start.line;
                    let text = text.strip_prefix("//").unwrap_or(text);
                    let follows = self.lines.as_ref().is_some_and(|(_, first, last)| {
                        last.end.line + 1 == line && first.start.line != code
                    });
                    if !follows {
                        self.flush();
                    }
                    let (before, first) = match self.lines.take() {
                        Some((before, first, _)) => (format!("{before}\n"), first),
                        None => (String::new(), trivia.span),
                    };
                    self.lines = Some((format!("{before}{text}"), first, trivia.span));
                }
                TriviaKind::BlockComment { .. } => {
                    self.flush();
                    if is_code(&block_text(text)) {
                        self.report(Code::E132, trivia.span, COMMENTED);
                    }
                }
                TriviaKind::DocComment { .. } => self.flush(),
                TriviaKind::Whitespace | TriviaKind::LineTerminator(_) => {}
            }
        }
        self.flush();
    }
}

/// E116 for each statement that does nothing, and E132 for each comment that is code.
#[must_use]
pub fn check_statements(source: &SourceFile, tree: &SyntaxTree) -> Vec<Diagnostic> {
    let mut judge = Judge {
        source,
        found: Vec::new(),
        lines: None,
    };
    for node in within(tree.root()) {
        // A pattern of its brackets alone.
        let names_nothing = node.children().count() == 2;
        match node.kind() {
            NodeKind::ExprStmt if is_idle(node) => {
                let directive =
                    matches!(node.tokens(), [only] if matches!(only.kind, TokenKind::String(_)));
                let message = if directive { DIRECTIVE } else { IDLE };
                judge.report(Code::E116, node.span(), message);
            }
            NodeKind::ObjectPattern | NodeKind::ArrayPattern if names_nothing => {
                judge.report(Code::E116, node.span(), EMPTY);
            }
            _ => {}
        }
    }
    let mut code = 0;
    for token in tree.tokens() {
        judge.comments(&token.leading, code);
        code = token.span.end.line;
    }
    judge.found
}
