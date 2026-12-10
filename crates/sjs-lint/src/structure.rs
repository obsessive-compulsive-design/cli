//! How a module is built (SPEC.md §8.4):
//!
//! - E160: a module that exports a class exports nothing else, and no second class.
//! - E162: an exported declaration has a `/** */` block on the lines right above it;
//!   a blank line between them leaves the block a comment of nothing. A name
//!   exported in a list is documented where it is declared; what is exported from
//!   another module is documented there.
//! - E163: a comment that says `TODO` names an issue (`#12`) or holds a link.
//!
//! E161, `export *`, is the parser's.

use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree, Token, TokenKind, TriviaKind};
use std::collections::BTreeSet;

fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

/// Whether a comment that says `TODO` says where the work is kept: an issue by its
/// number, `#12`, or a link.
#[must_use]
pub fn names_an_issue(comment: &str) -> bool {
    let numbered = comment.match_indices('#').any(|(at, _)| {
        let after = comment[at + 1..].chars().next();
        after.is_some_and(|digit| digit.is_ascii_digit())
    });
    numbered || comment.contains("http://") || comment.contains("https://")
}

/// Whether a doc comment is on the lines right above a token: nothing between them
/// but the end of the comment's line and the indentation.
#[must_use]
pub fn is_documented(first: &Token) -> bool {
    let mut lines = 0;
    for trivia in first.leading.iter().rev() {
        match trivia.kind {
            TriviaKind::Whitespace => {}
            TriviaKind::LineTerminator(_) => lines += 1,
            TriviaKind::DocComment { .. } => return lines <= 1,
            TriviaKind::LineComment | TriviaKind::BlockComment { .. } => return false,
        }
    }
    false
}

/// A declaration of the module: a `const`, a `let`, a function or a class.
struct Declared<'t> {
    /// The statement: with its `export`, when it has one.
    statement: NodeRef<'t>,
    /// Where it is named, or where it starts when a pattern names several.
    at: Span,
    is_class: bool,
}

/// The declarations at the top of a module, each with whether it is exported where
/// it is declared.
fn declarations(tree: &SyntaxTree) -> Vec<(Declared<'_>, bool)> {
    let mut found = Vec::new();
    for statement in nodes(tree.root()) {
        let exported = statement.kind() == NodeKind::ExportDecl;
        let inner = nodes(statement).next().filter(|_| exported);
        let declaration = inner.unwrap_or(statement);
        let is_declaration = matches!(
            declaration.kind(),
            NodeKind::ConstDecl | NodeKind::LetDecl | NodeKind::FunctionDecl | NodeKind::ClassDecl
        );
        let names = declaration.children().filter_map(|child| match child {
            Element::Token(token) if token.token().kind == TokenKind::Ident => {
                Some(token.token().span)
            }
            _ => None,
        });
        let at = names.last().unwrap_or(declaration.span());
        let declared = Declared {
            statement,
            at,
            is_class: declaration.kind() == NodeKind::ClassDecl,
        };
        found.extend(is_declaration.then_some((declared, exported)));
    }
    found
}

/// E160 for what a module exports beside its class, E162 for an exported declaration
/// with no doc comment right above it, and E163 for a `TODO` that names no issue.
#[must_use]
pub fn check_structure(source: &SourceFile, tree: &SyntaxTree) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut report = |code: Code, span: Span, message: String| {
        found.push(Diagnostic::new(code, source.path(), span, message));
    };
    let text = |span: &Span| source.slice(span).unwrap_or_default();
    let declared = declarations(tree);
    // What the module exports, in order: where each is named, and whether it is a
    // class.
    let mut exports: Vec<(Span, bool)> = Vec::new();
    let mut undocumented: Vec<Span> = Vec::new();
    let mut asked = BTreeSet::new();
    let mut document = |declared: &Declared<'_>| {
        let first = declared.statement.tokens().first();
        let documented = first.is_some_and(is_documented);
        let anew = asked.insert(declared.at.byte_start);
        undocumented.extend((anew && !documented).then_some(declared.at));
    };
    for statement in nodes(tree.root()).filter(|node| node.kind() == NodeKind::ExportDecl) {
        let own = declared.iter().find(|(declared, exported)| {
            *exported && declared.statement.span().byte_start == statement.span().byte_start
        });
        if let Some((declared, _)) = own {
            exports.push((declared.at, declared.is_class));
            document(declared);
        }
        // The words of the export itself, not of what it declares.
        let mut words = statement.children().filter_map(|child| match child {
            Element::Token(word) => Some(word.token().span),
            Element::Node(_) => None,
        });
        let elsewhere = words.any(|word| text(&word) == "from");
        let specifiers = nodes(statement)
            .flat_map(nodes)
            .filter(|specifier| specifier.kind() == NodeKind::ExportSpecifier);
        for specifier in specifiers {
            let at = specifier
                .tokens()
                .first()
                .map_or(specifier.span(), |name| name.span);
            // A name of the module that is declared in it: an import is declared,
            // and documented, where it comes from.
            let local = declared
                .iter()
                .find(|(declared, _)| !elsewhere && text(&declared.at) == text(&at));
            exports.push((at, local.is_some_and(|(declared, _)| declared.is_class)));
            if let Some((declared, _)) = local {
                document(declared);
            }
        }
    }
    for at in undocumented {
        let message = format!(
            "`{}` is exported without a doc comment: write a `/** … */` block on the lines right above its declaration, with no blank line between (SPEC.md §8.4)",
            text(&at)
        );
        report(Code::E162, at, message);
    }
    let class = exports.iter().position(|(_, is_class)| *is_class);
    for (place, (at, is_class)) in exports.iter().enumerate() {
        if class.is_some_and(|class| class != place) {
            let why = if *is_class {
                "a module exports at most one class"
            } else {
                "a module that exports a class exports nothing else"
            };
            let message = format!(
                "`{}` is exported beside a class: {why}; give it a module of its own (SPEC.md §8.4)",
                text(at)
            );
            report(Code::E160, *at, message);
        }
    }
    let comments = tree.tokens().iter().flat_map(|token| &token.leading);
    for comment in comments.filter(|trivia| {
        !matches!(
            trivia.kind,
            TriviaKind::Whitespace | TriviaKind::LineTerminator(_)
        )
    }) {
        let words = text(&comment.span);
        if let Some(at) = words.find("TODO").filter(|_| !names_an_issue(words)) {
            let start = comment.span.byte_start + at;
            let span = source.span(start, start + "TODO".len());
            let message = "this `TODO` names no issue: write the number of one, `#12`, or a link to where the work is kept (SPEC.md §8.4)";
            report(Code::E163, span.unwrap_or(comment.span), message.to_owned());
        }
    }
    found
}
