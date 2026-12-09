//! The boundary (SPEC.md §6.3). What may be anything (`JSON.parse`'s result, a JSON
//! module, what a `catch` binds, an `any` of the platform) is `unknown`, and is told
//! apart before it is used: `typeof x === "object" && x !== null` leaves a dictionary
//! of `unknown`, `Object.hasOwn(x, "k")` a shape with that key, `Array.isArray(x)` an
//! `unknown[]`.
//!
//! Until then an `unknown` is only told apart (`typeof`, `instanceof`, a predicate),
//! compared (`===`, a `switch`), stored, or passed where anything is taken. Any other
//! use is E138, and is the one finding of that use: what the operator, the read or the
//! call would say of an `unknown` says less.

use crate::expressions::{element_span_of, nodes, punct, Typer};
use sjs_diag::{Code, Diagnostic};
use sjs_syntax::{Element, Keyword, NodeKind, NodeRef, Punct, TokenKind};
use sjs_types::{Type, TypeId};

/// The functions of the ambient library that take whatever they are passed, by
/// what is called.
const TAKES_ANYTHING: [&str; 14] = [
    "Array.isArray",
    "Array.of",
    "JSON.isRawJSON",
    "JSON.stringify",
    "Number.isFinite",
    "Number.isInteger",
    "Number.isNaN",
    "Number.isSafeInteger",
    "Object.freeze",
    "Object.hasOwn",
    "Object.is",
    "Promise.resolve",
    "expect",
    "structuredClone",
];

/// A use of an `unknown` refused: the finding, the bytes of the expression that
/// uses it, and the bytes of what else that expression holds.
pub(crate) struct Opened {
    pub(crate) found: Diagnostic,
    pub(crate) around: (usize, usize),
    pub(crate) beside: Vec<(usize, usize)>,
}

/// Whether the child at `at` of a node is used there, for what it is: not stored,
/// compared or asked its kind. What a call is passed is told by what is called.
fn used(node: NodeRef<'_>, children: &[Element<'_>], at: usize) -> bool {
    let sign = punct(children.get(1));
    match node.kind() {
        NodeKind::MemberExpr
        | NodeKind::IndexExpr
        | NodeKind::TaggedTemplate
        | NodeKind::TemplateLit
        | NodeKind::SpreadElement
        | NodeKind::AwaitExpr
        | NodeKind::UpdateExpr
        | NodeKind::ClassHeritage
        | NodeKind::IfStmt
        | NodeKind::WhileStmt
        | NodeKind::DoWhileStmt
        | NodeKind::ForStmt
        | NodeKind::ForOfStmt => true,
        NodeKind::CallExpr | NodeKind::CondExpr => at == 0,
        NodeKind::NewExpr => at == 1,
        NodeKind::UnaryExpr => {
            let asked = matches!(children[0], Element::Token(sign) if sign.token().kind == TokenKind::Keyword(Keyword::Typeof));
            !asked
        }
        NodeKind::BinaryExpr => match sign {
            Some(Punct::EqEqEq | Punct::BangEqEq) => false,
            Some(Punct::QuestionQuestion) => at == 0,
            // `instanceof` asks what its left is.
            None => at > 0,
            Some(_) => true,
        },
        NodeKind::AssignExpr => sign != Some(Punct::Eq),
        // `yield*` takes each value of what it is given.
        NodeKind::YieldExpr => sign == Some(Punct::Star),
        // What a pattern takes apart is read from.
        NodeKind::Initializer => node.parent().is_some_and(|holder| {
            nodes(holder).any(|part| {
                matches!(
                    part.kind(),
                    NodeKind::ObjectPattern | NodeKind::ArrayPattern
                )
            })
        }),
        // A computed key: the value is last.
        NodeKind::Property => at + 1 < children.len(),
        _ => false,
    }
}

impl Typer<'_> {
    /// Whether what is called takes anything at all for the argument at `at`.
    fn takes_anything(&mut self, children: &[Element<'_>], callee: usize, at: usize) -> bool {
        let before = &children[callee + 1..at];
        let place = before
            .iter()
            .filter(|child| punct(Some(child)).is_none())
            .count();
        let target = children[callee];
        // What it starts with: a name the file declares, or one of the library.
        let start = element_span_of(&target).byte_start;
        let reference = self.references.get(&start);
        let global =
            reference.is_some_and(|&at| self.bindings.references[at].declaration.is_none());
        let function = self
            .called_type(&target)
            .and_then(|ty| match self.types().get(ty) {
                Type::Function(function) => Some(function.clone()),
                _ => None,
            });
        // A class of the ambient library that is made of whatever it is passed says
        // nothing of what it takes.
        let unsaid = global && callee == 1;
        let taken = function.and_then(|function| {
            let taken = function.params.get(place).map(|param| param.ty);
            taken.or(function.rest.filter(|_| !unsaid))
        });
        if let Some(taken) = taken {
            return self.is_open(taken);
        }
        // What does not say what it takes there is told by its name: a method of a
        // text takes none, a function of the ambient library only when it is one
        // that does.
        let text = match target {
            Element::Node(member) if member.kind() == NodeKind::MemberExpr => {
                let receiver = self.receiver(member, false);
                receiver.is_some_and(|(receiver, _)| self.typeof_names(receiver) == ["string"])
            }
            _ => false,
        };
        let name = self.source.slice(&element_span_of(&target));
        let name = name.unwrap_or_default();
        let listed = TAKES_ANYTHING.contains(&name) || name.starts_with("console.");
        !text && (!global || listed)
    }

    /// E138 for each `unknown` a node uses before anything says what it is.
    pub(crate) fn boundary_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let callee = match node.kind() {
            NodeKind::CallExpr => Some(0),
            NodeKind::NewExpr => Some(1),
            _ => None,
        };
        for (at, child) in children.iter().enumerate() {
            let passed = callee.filter(|&callee| at > callee);
            if !used(node, children, at) && passed.is_none() {
                continue;
            }
            if self.type_of(*child) != Some(TypeId::UNKNOWN) {
                continue;
            }
            if passed.is_some_and(|callee| self.takes_anything(children, callee, at)) {
                continue;
            }
            let span = element_span_of(child);
            let text = self.source.slice(&span).unwrap_or_default();
            let message = format!(
                "`{text}` is `unknown`, and is used before anything says what it is: tell it apart first, with `typeof`, `Array.isArray`, `Object.hasOwn`, `instanceof` or `===`; until then it is only stored, compared, or passed where anything is taken (SPEC.md §6.3)"
            );
            let found = Diagnostic::new(Code::E138, self.source.path(), span, message);
            // What else the expression holds keeps its own findings; a read is one
            // finding whatever its key is.
            let whole = matches!(node.kind(), NodeKind::MemberExpr | NodeKind::IndexExpr);
            let others = children.iter().filter(|part| punct(Some(part)).is_none());
            let beside = others
                .map(element_span_of)
                .filter(|part| !whole && *part != span)
                .map(|part| (part.byte_start, part.byte_end))
                .collect();
            let around = (node.span().byte_start, node.span().byte_end);
            self.open.push(Opened {
                found,
                around,
                beside,
            });
        }
    }
}
