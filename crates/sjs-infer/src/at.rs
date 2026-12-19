//! What is at a place of a file, for an editor (STORIES.md US-163, SPEC.md §13.9):
//! the name there with its inferred type in the notation of §13.7, and the call
//! the place is inside of with what it takes.
//!
//! A name is typed where it is read: one that is narrowed there has its narrowed
//! type, and one that is called there is the function as that call has it, each
//! type parameter what the call passes for it.

use crate::expressions::{element_span_of, punct, Facts, Typer};
use crate::mutation::arguments;
use sjs_bind::Bindings;
use sjs_diag::{SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind, TokenRef};
use sjs_types::{ClassId, Function, Printer, Type, TypeId, Types};

/// A name with its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hovered {
    /// Where the name is written.
    pub span: Span,
    /// The name with its type: `greet(name: string): string`, `count: int32`.
    pub notation: String,
    /// The declaration the name is of, when it is of one of the file.
    pub declaration: Option<usize>,
}

/// A call, with what is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    /// What is called, with its type: `greet(name: string, loud?: boolean): string`.
    pub label: String,
    /// Each parameter as the label has it: `name: string`.
    pub parameters: Vec<String>,
    /// Which parameter the place is at, counted from 0: the commas before it.
    pub active: usize,
    /// The declaration that is called, when it is one of the file by its name.
    pub declaration: Option<usize>,
}

/// The identifier a place is in, or just after.
fn name_at(node: NodeRef<'_>, at: usize) -> Option<TokenRef<'_>> {
    let mut found = None;
    for child in node.children() {
        let span = element_span_of(&child);
        if !(span.byte_start..=span.byte_end).contains(&at) {
            continue;
        }
        let inner = match child {
            Element::Token(token) => {
                Some(token).filter(|token| token.token().kind == TokenKind::Ident)
            }
            Element::Node(inner) => name_at(inner, at),
        };
        // A name that begins at the place comes before one that ends there.
        found = inner.or(found);
    }
    found
}

/// The innermost call whose parentheses a place is between.
fn call_around(node: NodeRef<'_>, at: usize) -> Option<(NodeRef<'_>, Element<'_>)> {
    let mut found = None;
    let is_call = matches!(node.kind(), NodeKind::CallExpr | NodeKind::NewExpr);
    let children: Vec<Element<'_>> = node.children().collect();
    let open = children
        .iter()
        .find(|child| punct(Some(child)) == Some(Punct::LParen));
    let close = children
        .iter()
        .rfind(|child| punct(Some(child)) == Some(Punct::RParen));
    // What is called comes first, or after `new`.
    let callee = children.get(usize::from(node.kind() == NodeKind::NewExpr));
    if let Some((open, callee)) = open.zip(callee).filter(|_| is_call) {
        let from = element_span_of(open).byte_end;
        // A call that is not closed yet goes on to its end.
        let to = close.map_or(node.span().byte_end, |close| {
            element_span_of(close).byte_start
        });
        if (from..=to).contains(&at) {
            found = Some((node, *callee));
        }
    }
    for child in &children {
        if let Element::Node(inner) = child {
            let span = inner.span();
            if (span.byte_start..=span.byte_end).contains(&at) {
                found = call_around(*inner, at).or(found);
            }
        }
    }
    found
}

/// What a call calls: what comes first, or after `new`.
fn callee_of(call: NodeRef<'_>) -> Option<Element<'_>> {
    let made = call.kind() == NodeKind::NewExpr;
    call.children().nth(usize::from(made))
}

/// The declaration a name is a use of, or declares.
fn declared_by(bindings: &Bindings, start: usize) -> Option<usize> {
    let named = bindings.references.iter();
    let used = named.filter(|reference| reference.span.byte_start == start);
    let used = used.into_iter().find_map(|reference| reference.declaration);
    let declarations = bindings.declarations.iter();
    used.or_else(|| {
        declarations
            .into_iter()
            .position(|declared| declared.span.byte_start == start)
    })
}

impl Typer<'_> {
    /// The function a call calls, as the call has it: a generic function with
    /// each type parameter what this call passes for it. `None` for a call of
    /// what is no one function.
    fn applied_at(&mut self, call: NodeRef<'_>, callee: &Element<'_>) -> Option<TypeId> {
        let children: Vec<Element<'_>> = call.children().collect();
        let ty = self.called_type(callee)?;
        let function: Function = self.types.function(ty)?.clone();
        let passed = arguments(&children);
        let given: Vec<Option<TypeId>> = passed
            .iter()
            .map(|argument| self.type_of(*argument))
            .collect();
        let pairs = function.params.iter().zip(&given);
        let pairs: Vec<(TypeId, TypeId)> = pairs
            .filter_map(|(param, given)| given.map(|given| (param.ty, given)))
            .collect();
        let bound = self.bound(&pairs);
        let mut applied = function.clone();
        for param in &mut applied.params {
            param.ty = self.substituted(param.ty, &bound);
        }
        applied.rest = function.rest.map(|rest| self.substituted(rest, &bound));
        applied.returns = self.substituted(function.returns, &bound);
        applied
            .type_params
            .retain(|variable| !bound.contains_key(variable));
        Some(self.types.intern(Type::Function(applied)))
    }
}

/// The names of the parameters of a declaration of a file that is a function
/// declared elsewhere: an import, whose parameters are named where it is declared.
pub type Elsewhere<'a> = &'a dyn Fn(usize) -> Option<Vec<String>>;

/// How a type is written with a name, and the names of its parameters when it is
/// the type of a function: one of the file, or one `elsewhere` knows.
fn written(
    (bindings, facts, types): (&Bindings, &Facts, &Types),
    name: &str,
    (declaration, elsewhere): (Option<usize>, Elsewhere<'_>),
    ty: TypeId,
) -> (String, Vec<String>) {
    let parameters = declaration.and_then(|declaration| facts.parameters.get(&declaration));
    let declarations = &bindings.declarations;
    let here = parameters.map(|parameters| {
        let names = parameters.iter();
        names
            .map(|parameter| {
                parameter
                    .map_or("options", |at| declarations[at].name.as_str())
                    .to_owned()
            })
            .collect::<Vec<String>>()
    });
    let labels = here
        .or_else(|| declaration.and_then(elsewhere))
        .unwrap_or_default();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let class = |class: ClassId| {
        let name = facts.class_names.get(&class);
        name.map_or(format!("class #{}", class.0), Clone::clone)
    };
    let printer = Printer::new(types, &class);
    (
        printer.signature(name, &labels, ty),
        printer.parameters(&labels, ty),
    )
}

/// The name at the byte `at` of a file, or just before it, with its type there:
/// `None` where there is no name, or one that has no type.
#[must_use]
pub fn hover_at(
    (source, tree, bindings): (&SourceFile, &SyntaxTree, &Bindings),
    facts: &Facts,
    types: &mut Types,
    at: usize,
    elsewhere: Elsewhere<'_>,
) -> Option<Hovered> {
    let name = name_at(tree.root(), at)?;
    let span = name.token().span;
    let declaration = declared_by(bindings, span.byte_start);
    let parent = name.parent();
    // What the name is: a member, when it is the key of one, else itself.
    let key = parent.kind() == NodeKind::MemberExpr
        && parent.tokens().last().map(|last| last.span) == Some(span);
    let whole = if key {
        Element::Node(parent)
    } else {
        Element::Token(name)
    };
    let around = match whole {
        Element::Node(member) => member.parent(),
        Element::Token(_) => Some(parent),
    };
    let called = around.filter(|call| {
        let callee = callee_of(*call).map(|callee| element_span_of(&callee));
        let is_call = matches!(call.kind(), NodeKind::CallExpr | NodeKind::NewExpr);
        is_call && callee == Some(element_span_of(&whole))
    });
    let mut judge = Typer::new(source, tree, bindings, facts, types);
    let applied = called.and_then(|call| judge.applied_at(call, &whole));
    let read = applied.or_else(|| judge.type_of(whole));
    let declared = declaration.and_then(|declaration| facts.declarations.get(&declaration));
    let ty = read.or(declared.copied())?;
    drop(judge);
    let text = source.slice(&span).unwrap_or_default();
    let (notation, _) = written((bindings, facts, types), text, (declaration, elsewhere), ty);
    Some(Hovered {
        span,
        notation,
        declaration,
    })
}

/// The call the byte `at` of a file is between the parentheses of, the innermost
/// one, with what it calls: `None` outside every call, and for a call of what has
/// no type or is no function.
#[must_use]
pub fn call_at(
    (source, tree, bindings): (&SourceFile, &SyntaxTree, &Bindings),
    facts: &Facts,
    types: &mut Types,
    at: usize,
    elsewhere: Elsewhere<'_>,
) -> Option<Signed> {
    let (call, callee) = call_around(tree.root(), at)?;
    let mut judge = Typer::new(source, tree, bindings, facts, types);
    let ty = judge.called_type(&callee)?;
    drop(judge);
    // What is called is known by its last name: `o.m(…)` calls `m`.
    let last = match callee {
        Element::Token(name) => Some(name.token().span),
        Element::Node(node) => node.tokens().last().map(|last| last.span),
    };
    let name = last
        .and_then(|last| source.slice(&last))
        .unwrap_or_default();
    let declaration = match callee {
        Element::Token(name) => declared_by(bindings, name.token().span.byte_start),
        Element::Node(_) => None,
    };
    let (label, parameters) = written((bindings, facts, types), name, (declaration, elsewhere), ty);
    let commas = call.children().filter(|child| {
        let before = element_span_of(child).byte_start < at;
        before && punct(Some(child)) == Some(Punct::Comma)
    });
    let rest = matches!(types.get(ty), Type::Function(function) if function.rest.is_some());
    let commas = commas.count();
    // What is passed after the last parameter is passed for the rest.
    let last = parameters.len().saturating_sub(1);
    let active = if rest { commas.min(last) } else { commas };
    matches!(types.get(ty), Type::Function(_)).then_some(Signed {
        label,
        parameters,
        active,
        declaration,
    })
}
