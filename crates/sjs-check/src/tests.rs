//! What a test file says of its tests (SPEC.md §10), in a `.test.js` file only:
//!
//! - E301: an `it` whose body reaches no `expect(…)`: neither in the body itself or
//!   in a callback it passes, nor through a function of the file that it calls by
//!   name. A body the file does not hold (an imported function) is not judged.
//! - E302, under `--ci`: `it.only` and `describe.only`, which narrow a local run.
//! - E304, under `--ci`: `it.skip` and `describe.skip` with no `//` comment on the
//!   same line or the one before to say why.

use crate::{is_punct, nodes, within};
use sjs_bind::Bindings;
use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind, TriviaKind};
use std::collections::{BTreeMap, BTreeSet};

const NO_ASSERT: &str = "this test asserts nothing: no `expect(…)` is reached from its body, in it or through a function of the file it calls (SPEC.md §8.1)";

/// Whether a node is a function, or a class: what is in it runs when it is called.
fn is_function(node: NodeRef<'_>) -> bool {
    matches!(
        node.kind(),
        NodeKind::ArrowFunction
            | NodeKind::FunctionDecl
            | NodeKind::FunctionExpr
            | NodeKind::ClassDecl
            | NodeKind::ClassExpr
    )
}

/// Where an element starts.
fn element_start(element: &Element<'_>) -> usize {
    match element {
        Element::Node(node) => node.span().byte_start,
        Element::Token(token) => token.token().span.byte_start,
    }
}

/// What a call is passed: what follows its `(`, the commas left out.
fn passed(call: NodeRef<'_>) -> Vec<Element<'_>> {
    let after = call
        .children()
        .skip_while(|child| !is_punct(Some(child), Punct::LParen));
    after
        .filter(|child| !matches!(child, Element::Token(token) if matches!(token.token().kind, TokenKind::Punct(_))))
        .collect()
}

struct Suite<'a, 't> {
    source: &'a SourceFile,
    /// What each name read in the file is: by where it is written, the declaration,
    /// or none for a global.
    named: BTreeMap<usize, Option<usize>>,
    /// The function each declaration is, when it is one.
    functions: BTreeMap<usize, NodeRef<'t>>,
    /// The declarations that are imports from another test file: what such a
    /// function does is not in this file, and it may assert.
    shared: BTreeSet<usize>,
}

impl<'t> Suite<'_, 't> {
    fn text(&self, span: &Span) -> &str {
        self.source.slice(span).unwrap_or_default()
    }

    /// Whether an element is the global `name`.
    fn is_global(&self, element: &Element<'_>, name: &str) -> bool {
        let Element::Token(token) = element else {
            return false;
        };
        let span = token.token().span;
        self.named.get(&span.byte_start) == Some(&None) && self.text(&span) == name
    }

    /// The function an element is: one written there, or one of the file by name.
    fn function_of(&self, element: &Element<'t>) -> Option<NodeRef<'t>> {
        match element {
            Element::Node(node) => Some(*node).filter(|node| is_function(*node)),
            Element::Token(token) => {
                let declared = self.named.get(&token.token().span.byte_start);
                let declared = declared.copied().flatten();
                declared.and_then(|declared| self.functions.get(&declared).copied())
            }
        }
    }

    /// Whether running a function reaches an `expect(…)`: `seen` are the functions
    /// already asked, each by where it starts.
    fn asserts(&self, function: NodeRef<'t>, seen: &mut BTreeSet<usize>) -> bool {
        if !seen.insert(function.span().byte_start) {
            return false;
        }
        let mut pending: Vec<NodeRef<'t>> = nodes(function).collect();
        while let Some(node) = pending.pop() {
            // A function runs where it is passed on, not where it is written.
            let is_call = node.kind() == NodeKind::CallExpr;
            pending.extend(nodes(node).filter(|inner| is_call || !is_function(*inner)));
            let callee = node.children().next().filter(|_| is_call);
            let Some(callee) = callee else {
                continue;
            };
            let helper = self
                .function_of(&callee)
                .filter(|_| matches!(callee, Element::Token(_)));
            let start = element_start(&callee);
            let declared = self.named.get(&start).copied().flatten();
            if self.is_global(&callee, "expect")
                || declared.is_some_and(|declared| self.shared.contains(&declared))
                || helper.is_some_and(|helper| self.asserts(helper, seen))
            {
                return true;
            }
        }
        false
    }
}

/// E301 for each test that asserts nothing and, under `--ci`, E302 for each `.only`
/// and E304 for each `.skip` that does not say why: of a `.test.js` file.
#[must_use]
pub fn check_tests(
    source: &SourceFile,
    tree: &SyntaxTree,
    bindings: &Bindings,
    ci: bool,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if !source.path().ends_with(".test.js") {
        return found;
    }
    let references = bindings.references.iter();
    let resolved = references.map(|reference| (reference.span.byte_start, reference.declaration));
    let mut suite = Suite {
        source,
        named: resolved.collect(),
        functions: BTreeMap::new(),
        shared: BTreeSet::new(),
    };
    let all = within(tree.root());
    for node in &all {
        // `function name() {}`, and `const name = () => {}`.
        let value = nodes(*node)
            .filter(|part| part.kind() == NodeKind::Initializer)
            .flat_map(nodes)
            .find(|value| value.kind() == NodeKind::ArrowFunction);
        let function = match node.kind() {
            NodeKind::FunctionDecl => Some(*node),
            _ => value,
        };
        let names = node
            .tokens()
            .iter()
            .filter(|token| token.kind == TokenKind::Ident);
        let name = names.map(|name| name.span.byte_start).next();
        let declarations = bindings.declarations.iter();
        let declared = name.and_then(|name| {
            declarations
                .clone()
                .position(|declared| declared.span.byte_start == name)
        });
        suite.functions.extend(declared.zip(function));
        // `import { helper } from "./shared.test.js"`.
        let from_test = node.kind() == NodeKind::ImportDecl
            && node.tokens().iter().any(|token| {
                let text = suite.text(&token.span);
                let path = text.trim_end_matches(['"', '\'']);
                matches!(token.kind, TokenKind::String(_)) && path.ends_with(".test.js")
            });
        let (from, to) = (node.span().byte_start, node.span().byte_end);
        let imported = declarations.enumerate().filter(|(_, declared)| {
            from <= declared.span.byte_start && declared.span.byte_end <= to
        });
        suite
            .shared
            .extend(imported.filter(|_| from_test).map(|(at, _)| at));
    }
    // The lines that hold a `//` comment.
    let trivia = tree.tokens().iter().flat_map(|token| &token.leading);
    let comments = trivia.filter(|trivia| trivia.kind == TriviaKind::LineComment);
    let explained: BTreeSet<u32> = comments.map(|comment| comment.span.start.line).collect();
    for node in all {
        let parts: Vec<Element<'_>> = node.children().collect();
        let callee = parts.first().copied();
        let is = |name: &str| callee.is_some_and(|callee| suite.is_global(&callee, name));
        let group = ["describe", "it"].into_iter().find(|name| is(name));
        if let (NodeKind::MemberExpr, Some(group), Some(Element::Token(key))) =
            (node.kind(), group, parts.last())
        {
            let at = key.token().span;
            let line = node.span().start.line;
            let why = explained.contains(&line) || explained.contains(&(line - 1));
            match suite.text(&at) {
                "only" if ci => {
                    let message = format!("`{group}.only` narrows the run to what it names: that is for a local run, and is not committed (SPEC.md §10.4)");
                    found.push(Diagnostic::new(Code::E302, source.path(), at, message));
                }
                "skip" if ci && !why => {
                    let message = format!("`{group}.skip` does not say why: write the reason in a `//` comment on this line or the one before (SPEC.md §10.4)");
                    found.push(Diagnostic::new(Code::E304, source.path(), at, message));
                }
                _ => {}
            }
        }
        // `it(…)`, `it.skip(…)` and `it.only(…)`: what is called starts with `it`.
        let start = match callee {
            Some(Element::Node(member)) if member.kind() == NodeKind::MemberExpr => {
                member.children().next()
            }
            other => other,
        };
        let tests = start.is_some_and(|start| suite.is_global(&start, "it"));
        if node.kind() != NodeKind::CallExpr || !tests {
            continue;
        }
        let body = passed(node).get(1).and_then(|body| suite.function_of(body));
        let idle = body.is_some_and(|body| !suite.asserts(body, &mut BTreeSet::new()));
        let at = callee.map(|callee| match callee {
            Element::Node(member) => member.span(),
            Element::Token(name) => name.token().span,
        });
        if let Some(at) = at.filter(|_| idle) {
            found.push(Diagnostic::new(Code::E301, source.path(), at, NO_ASSERT));
        }
    }
    found
}
