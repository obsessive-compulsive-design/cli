//! The limits of size and complexity (SPEC.md §8.2), each a measure and a fixed limit:
//!
//! - E140: the lines of a function between its braces that hold code, 60 at most;
//! - E141: the cyclomatic complexity of a function, 12 at most;
//! - E142: the depth of the blocks in a function, 4 at most;
//! - E143: the parameters of a function, 4 at most;
//! - E144: the lines of a file, 600 at most;
//! - E145: the members of a class, 20 at most.
//!
//! A function inside a function is measured for itself: its branches and its blocks
//! are its own, but its lines are lines of the function around it too.

use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_syntax::{Element, Keyword, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind};
use std::collections::BTreeSet;

/// The most lines of code between the braces of a function.
pub const FUNCTION_LINES: usize = 60;
/// The most a function's cyclomatic complexity is.
pub const COMPLEXITY: usize = 12;
/// The most blocks one in another in a function, its body not counted.
pub const NESTING: usize = 4;
/// The most parameters of a function.
pub const PARAMETERS: usize = 4;
/// The most lines of a file.
pub const FILE_LINES: usize = 600;
/// The most members of a class.
pub const CLASS_MEMBERS: usize = 20;

fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

/// Whether a node is a function: what has parameters and a body of its own.
fn is_function(node: NodeRef<'_>) -> bool {
    matches!(
        node.kind(),
        NodeKind::FunctionDecl
            | NodeKind::FunctionExpr
            | NodeKind::ArrowFunction
            | NodeKind::ClassMethod
            | NodeKind::ClassAccessor
    )
}

/// A function and what is in it, down to the functions in it and no further.
fn own(function: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    let mut found = vec![function];
    let mut pending: Vec<NodeRef<'_>> = nodes(function).collect();
    while let Some(node) = pending.pop() {
        if !is_function(node) {
            pending.extend(nodes(node));
            found.push(node);
        }
    }
    found
}

/// The lines of a function that hold code: those between the braces of its body, or
/// those of the expression an arrow gives. A blank line and a line that is only a
/// comment hold none; the lines of a function inside it are lines of it.
#[must_use]
pub fn function_lines(function: NodeRef<'_>) -> usize {
    let body = function.children().last();
    let spans = body.iter().flat_map(|body| match body {
        Element::Node(body) => body.tokens().iter().map(|token| token.span).collect(),
        Element::Token(only) => vec![only.token().span],
    });
    let spans: Vec<Span> = spans.collect();
    // The braces are not between the braces.
    let block = matches!(body, Some(Element::Node(body)) if body.kind() == NodeKind::Block);
    let inside = usize::from(block);
    let between = &spans[inside..spans.len() - inside];
    let lines = between
        .iter()
        .flat_map(|span| span.start.line..=span.end.line);
    lines.collect::<BTreeSet<u32>>().len()
}

/// The cyclomatic complexity of a function: 1, and one for each `if`, `for`, `while`,
/// `case`, `catch`, `&&`, `||`, `??`, `??=`, `?:` and `?.` in it that is in no
/// function inside it.
#[must_use]
pub fn complexity(function: NodeRef<'_>) -> usize {
    let branches = |node: &NodeRef<'_>| {
        let tokens = node.children().filter_map(|child| match child {
            Element::Token(token) => Some(token.token().kind.clone()),
            Element::Node(_) => None,
        });
        tokens
            .filter(|kind| {
                matches!(
                    kind,
                    TokenKind::Keyword(
                        Keyword::If
                            | Keyword::For
                            | Keyword::While
                            | Keyword::Case
                            | Keyword::Catch
                    ) | TokenKind::Punct(
                        Punct::AmpAmp
                            | Punct::PipePipe
                            | Punct::QuestionQuestion
                            | Punct::QuestionQuestionEq
                            | Punct::Question
                            | Punct::QuestionDot
                    )
                )
            })
            .count()
    };
    1 + own(function).iter().map(branches).sum::<usize>()
}

/// How deep the blocks of a function are one in another: its body is 0, and a function
/// inside it starts again.
#[must_use]
pub fn nesting_depth(function: NodeRef<'_>) -> usize {
    let depth = |block: &NodeRef<'_>| {
        let around = std::iter::successors(block.parent(), |node| node.parent());
        let within = around.take_while(|node| !is_function(*node));
        within.filter(|node| node.kind() == NodeKind::Block).count()
    };
    let blocks = own(function);
    let blocks = blocks.iter().filter(|node| node.kind() == NodeKind::Block);
    // The body is around every other block, and is not counted.
    blocks.map(depth).max().unwrap_or(0)
}

/// How many parameters a function has: a rest and a pattern are one each.
#[must_use]
pub fn parameter_count(function: NodeRef<'_>) -> usize {
    let lists = nodes(function).filter(|part| part.kind() == NodeKind::Params);
    lists.flat_map(nodes).count()
}

/// How many lines a file has, blank and comment lines among them: what follows the
/// last line terminator is a line only when something is there.
#[must_use]
pub fn file_lines(source: &SourceFile) -> usize {
    let count = source.line_count();
    let last = u32::try_from(count).ok().and_then(|last| source.line(last));
    let open = last.is_some_and(|last| last.text.is_empty());
    count - usize::from(open)
}

/// How many members a class has: fields, methods, accessors and static blocks, the
/// static and the `#private` among them.
#[must_use]
pub fn class_members(class: NodeRef<'_>) -> usize {
    let bodies = nodes(class).filter(|part| part.kind() == NodeKind::ClassBody);
    bodies.flat_map(nodes).count()
}

/// The name a function or a class goes by, and where: its own, or that of the
/// `const` it is the value of; else its first token.
fn named<'a>(source: &'a SourceFile, node: NodeRef<'_>) -> (&'a str, Span) {
    let ident = |node: NodeRef<'_>| {
        let names = node.children().filter_map(|child| match child {
            Element::Token(token) if token.token().kind == TokenKind::Ident => {
                Some(token.token().span)
            }
            _ => None,
        });
        names.last()
    };
    let value = node
        .parent()
        .filter(|value| value.kind() == NodeKind::Initializer);
    let holder = value.and_then(NodeRef::parent);
    // An arrow has no name of its own: a name in it is what it gives.
    let own = ident(node).filter(|_| node.kind() != NodeKind::ArrowFunction);
    let name = own.or_else(|| holder.and_then(ident));
    let first = node
        .tokens()
        .first()
        .map_or(node.span(), |token| token.span);
    match name {
        Some(name) => (source.slice(&name).unwrap_or_default(), name),
        None => ("this function", first),
    }
}

/// E140 to E145 for each function, each class and the file that is over a limit, with
/// what was measured and the limit.
#[must_use]
pub fn check_limits(source: &SourceFile, tree: &SyntaxTree) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut report = |code: Code, span: Span, message: String| {
        found.push(Diagnostic::new(code, source.path(), span, message));
    };
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let inner: Vec<NodeRef<'_>> = nodes(node).collect();
        pending.extend(inner.into_iter().rev());
        let (name, at) = named(source, node);
        if is_function(node) {
            let measured = [
                (Code::E140, function_lines(node), FUNCTION_LINES, "lines of code between its braces: split it into functions that each do one thing"),
                (Code::E141, complexity(node), COMPLEXITY, "for its cyclomatic complexity (1, and one for each branch): give a branch a function of its own"),
                (Code::E142, nesting_depth(node), NESTING, "blocks one in another: return early, or give the inner block a function of its own"),
                (Code::E143, parameter_count(node), PARAMETERS, "parameters: pass an object of options for the rest"),
            ];
            for (code, value, limit, what) in measured {
                if value > limit {
                    let message = format!(
                        "`{name}` has {value}, and the limit is {limit}, {what} (SPEC.md §8.2)"
                    );
                    report(code, at, message);
                }
            }
        }
        let members = class_members(node);
        if node.kind() == NodeKind::ClassDecl && members > CLASS_MEMBERS {
            let message = format!(
                "`{name}` has {members}, and the limit is {CLASS_MEMBERS}, members: split what it does between classes (SPEC.md §8.2)"
            );
            report(Code::E145, at, message);
        }
    }
    let lines = file_lines(source);
    // Where the file goes past the limit: the first token after it, the end of the
    // file when nothing but comments is there.
    let spans = tree.tokens().iter().map(|token| token.span);
    let mut past = spans.filter(|span| span.start.line as usize > FILE_LINES);
    if let Some(at) = past.next().filter(|_| lines > FILE_LINES) {
        let message = format!(
            "this file has {lines}, and the limit is {FILE_LINES}, lines: split the module (SPEC.md §8.2)"
        );
        report(Code::E144, at, message);
    }
    found
}
