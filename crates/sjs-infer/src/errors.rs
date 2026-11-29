//! Errors (SPEC.md §3.6). What is thrown is an `Error`: an instance of it or of a
//! class under it, or what may be anything, which is how what was caught is thrown
//! on; anything else is E130. What a `catch` binds may be anything: a read from it
//! or a call of it is E131 until a test tells what it is (`e instanceof Error`).

use crate::expressions::{element_span_of, Typer};
use crate::typed_arrays::ambient_class;
use sjs_bind::DeclKind;
use sjs_diag::Code;
use sjs_syntax::{Element, NodeKind, NodeRef};
use sjs_types::{Type, TypeId};

impl Typer<'_> {
    /// E130 for a `throw` of what is known to be no `Error`.
    pub(crate) fn throw_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        // `throw`, then what is thrown.
        let thrown = children
            .get(1)
            .filter(|_| node.kind() == NodeKind::ThrowStmt);
        let Some((thrown, ty)) = thrown.and_then(|thrown| Some((thrown, self.type_of(*thrown)?)))
        else {
            return;
        };
        let error = ambient_class("Error");
        let wrong = self.members_of(ty).into_iter().find(|&member| {
            let is_error = match self.types.get(member) {
                Type::Class(class, _) => error.is_some_and(|error| self.extends(*class, error)),
                // What may be anything is thrown on as it was caught.
                Type::Unknown | Type::Var(_) | Type::Never => true,
                _ => false,
            };
            !is_error
        });
        if let Some(wrong) = wrong {
            let message = format!(
                "a `{}` is thrown: only an `Error`, or an instance of a class that extends it, is (SPEC.md §3.6)",
                self.print_type(wrong)
            );
            self.report(true, Code::E130, element_span_of(thrown), message);
        }
    }

    /// E131 for a read from, or a call of, what a `catch` binds while it may still
    /// be anything.
    pub(crate) fn caught_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let reads = matches!(
            node.kind(),
            NodeKind::MemberExpr | NodeKind::IndexExpr | NodeKind::CallExpr
        );
        let Some(Element::Token(name)) = children.first().filter(|_| reads) else {
            return;
        };
        let span = name.token().span;
        let reference = self.references.get(&span.byte_start);
        let declared = reference.and_then(|&at| self.bindings.references[at].declaration);
        let caught = declared
            .is_some_and(|declared| self.bindings.declarations[declared].kind == DeclKind::Catch);
        if caught && self.type_of(children[0]) == Some(TypeId::UNKNOWN) {
            let text = self.source.slice(&span).unwrap_or_default();
            let what = if node.kind() == NodeKind::CallExpr {
                "called"
            } else {
                "read from"
            };
            let message = format!(
                "`{text}` is {what} before anything says what was caught: test it first, `{text} instanceof Error` (SPEC.md §3.6)"
            );
            self.report(true, Code::E131, span, message);
            // The read itself: of a call, the callee and no argument.
            let end = match node.kind() {
                NodeKind::CallExpr => span.byte_end,
                _ => node.span().byte_end,
            };
            self.narrowing.caught.push((span.byte_start, end));
        }
    }
}
