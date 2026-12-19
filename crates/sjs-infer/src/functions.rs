//! Function signatures (SPEC.md §3.2, §4.4): a parameter is the union of what is
//! passed for it at every call of the function by name, with its default; the return
//! is the union of what the body returns, `undefined` when it returns nothing and
//! `never` when it only throws. A call is typed by what it calls, and judged: a count
//! of arguments the function does not take (E136), a callee that is no function or a
//! `new` of what is no class (E139), a body that returns a value on some paths only
//! (E111).

use crate::conditions::leaves;
use crate::expressions::{element_span_of, nodes, punct, Facts, Typer};
use crate::generics::{uses_in, Called, Says};
use crate::mutation::arguments;
use sjs_bind::{Bindings, DeclKind};
use sjs_diag::{Code, SourceFile, Span};
use sjs_syntax::{Element, Keyword, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind};
use sjs_types::{ClassId, Function, Param, Type, TypeId, VarId};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One call site of a parameter: where the argument is, and its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The file of the call: one name for every site of a file.
    pub path: Arc<str>,
    /// The argument.
    pub span: Span,
    /// Its type.
    pub ty: TypeId,
}

/// An argument passed to an imported function: for the module that declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passed {
    /// The declaration of the import called.
    pub callee: usize,
    /// The place of the argument.
    pub position: usize,
    /// How many calls away from the import what is called is: none for the
    /// import itself, one for the function it returns (`made()(…)`), and so on.
    pub depth: usize,
    /// Which of those calls were waited for ([`Lead::waited`]).
    pub waited: usize,
    /// The export called, when the import is a namespace: `ns.make(…)`.
    pub member: Option<String>,
    /// The call site.
    pub site: Site,
}

/// A parameter of a function, as it is written.
#[derive(Clone)]
pub(crate) struct Parameter<'t> {
    /// Its declaration, when it is a plain name.
    pub declaration: Option<usize>,
    /// What stands for it among the declarations, when it is a pattern
    /// ([`patterns_of`]).
    pub pattern: Option<usize>,
    /// The names an object pattern takes by key: each key with the declaration
    /// of the name.
    pub leaves: Vec<(String, usize)>,
    pub default: Option<Element<'t>>,
    pub rest: bool,
}

/// A function declared by name: `function f() {}`, `const f = () => …`.
#[derive(Clone)]
pub(crate) struct Declared<'t> {
    /// The declaration of its name.
    pub name: usize,
    pub parameters: Vec<Parameter<'t>>,
    /// The block of its body, or the expression an arrow gives.
    pub body: Element<'t>,
    pub flavor: Flavor,
    /// The function itself: the declaration, or the arrow.
    pub node: NodeRef<'t>,
    /// Whether its parameters may be type parameters: not for a `let`, which may come
    /// to hold another function.
    pub generalizes: bool,
    /// Whether it is exported, or named as a value: whether it may be called from
    /// where the calls are not seen.
    pub exported: bool,
    /// The class it is a method of, when it is one that is not static: the type
    /// parameters of the class are no type parameters of its own.
    pub class: Option<ClassId>,
}

/// What a function is, beyond a function.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flavor {
    Plain,
    /// `async`: it returns a promise.
    Async,
    /// `function*`.
    Generator,
    /// `async function*`.
    AsyncGenerator,
}

impl Flavor {
    /// What a function is that is a generator or not, `async` or not.
    fn of(generator: bool, asynchronous: bool) -> Self {
        match (generator, asynchronous) {
            (true, false) => Self::Generator,
            (true, true) => Self::AsyncGenerator,
            (false, true) => Self::Async,
            (false, false) => Self::Plain,
        }
    }
}

/// What a round finds of one parameter.
pub(crate) struct Typed {
    /// The declaration of the parameter.
    pub declaration: usize,
    /// Its type so far; of its elements, for a rest parameter.
    pub ty: Option<TypeId>,
    /// Whether every call that passes something for it has a type.
    pub complete: bool,
    /// Its call sites.
    pub sites: Vec<Site>,
    /// Whether nothing says what it is (the body treats it opaquely, nothing calls
    /// the function, and the function is not exported: E112), or only that it is
    /// ordered.
    pub says: Says,
}

/// A call of a name, or of what stands for a method.
#[derive(Clone)]
pub(crate) struct Call<'t> {
    pub callee: usize,
    pub passed: Vec<Element<'t>>,
}

/// A call of what calls of an import give: `made()(…)`, or `handle(…)` where
/// `const handle = made()`. For the module that declares the import.
#[derive(Clone)]
pub(crate) struct Beyond<'t> {
    /// The declaration of the import.
    pub callee: usize,
    /// How many calls away from it what is called is: one at least.
    pub depth: usize,
    /// Which of those calls were waited for ([`Lead::waited`]).
    pub waited: usize,
    /// The export called, when the import is a namespace: `ns.make(…)`.
    pub member: Option<String>,
    pub passed: Vec<Element<'t>>,
}

/// The functions of a file and its calls, as [`declared_in`] finds them.
pub(crate) struct Found<'t> {
    pub functions: Vec<Declared<'t>>,
    pub calls: Vec<Call<'t>>,
    pub beyond: Vec<Beyond<'t>>,
    /// The functions each function gives, when all it returns are functions the
    /// file declares by name: a call of what it gives is a call of each.
    pub returned: Returned,
    /// The names that are what a call gives.
    pub given: Given,
    /// The functions that are `async`: what one gives is had by waiting for it.
    pub promised: BTreeSet<usize>,
    /// The parameters of the arrow each function gives where it is written
    /// (`() => (x) => …`), when all it returns is that one arrow: the declaration
    /// of each that is a plain name.
    pub arrows: Arrows,
    /// What is passed at each call of what a function of the file gives, when
    /// the function returns no function by name.
    pub gave: BTreeMap<usize, Vec<Vec<Element<'t>>>>,
}

pub(crate) fn is_function(node: NodeRef<'_>) -> bool {
    matches!(
        node.kind(),
        NodeKind::FunctionDecl
            | NodeKind::FunctionExpr
            | NodeKind::ArrowFunction
            | NodeKind::ClassMethod
            | NodeKind::ClassAccessor
    )
}

/// The `return`s of a body that are its own: not those of a function inside it.
/// Each with its value, if it has one.
pub(crate) fn returns_of(body: NodeRef<'_>) -> Vec<(NodeRef<'_>, Option<Element<'_>>)> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if node.kind() == NodeKind::ReturnStmt {
            let value = node
                .children()
                .nth(1)
                .filter(|value| punct(Some(value)).is_none());
            found.push((node, value));
        }
        pending.extend(nodes(node).filter(|inner| !is_function(*inner)));
    }
    found.sort_by_key(|(node, _)| node.span().byte_start);
    found
}

/// The block directly inside a clause.
fn block_of(part: NodeRef<'_>) -> Option<NodeRef<'_>> {
    nodes(part).find(|inner| inner.kind() == NodeKind::Block)
}

pub(crate) fn is_spread(element: &Element<'_>) -> bool {
    matches!(element, Element::Node(node) if node.kind() == NodeKind::SpreadElement)
}

/// Whether a part of an object pattern takes one name by a key: `key`, `key:
/// name`, with a default or without, and no pattern inside it.
fn names_one(part: NodeRef<'_>) -> bool {
    let plain = nodes(part).all(|inner| inner.kind() == NodeKind::Initializer);
    part.kind() == NodeKind::PatternProperty && plain
}

impl Typer<'_> {
    /// Whether a block never runs off its end: its last statement returns or throws,
    /// on every path.
    pub(crate) fn ends(&mut self, block: NodeRef<'_>) -> bool {
        // The last statement that runs: a function declared after it is hoisted.
        let statements =
            nodes(block).filter(|statement| statement.kind() != NodeKind::FunctionDecl);
        let Some(last) = statements.last() else {
            return false;
        };
        match last.kind() {
            NodeKind::SwitchStmt => {
                // Every case, with a `default` among them or every value named.
                let clauses: Vec<NodeRef<'_>> = nodes(last)
                    .filter(|part| part.kind() == NodeKind::CaseClause)
                    .collect();
                let is_default = |clause: &NodeRef<'_>| {
                    clause
                        .tokens()
                        .iter()
                        .any(|token| token.kind == TokenKind::Keyword(Keyword::Default))
                };
                let mut all_end = clauses.iter().any(is_default) || self.switch_exhausts(last);
                for body in clauses.iter().filter_map(|clause| block_of(*clause)) {
                    all_end = all_end && self.ends(body);
                }
                all_end
            }
            NodeKind::ReturnStmt | NodeKind::ThrowStmt => true,
            // `while (true)` is left only by a `break` of its own.
            NodeKind::WhileStmt => {
                let forever = matches!(
                    last.children().nth(2),
                    Some(Element::Token(test)) if test.token().kind == TokenKind::Bool(true)
                );
                forever && !leaves(last, false, false)
            }
            NodeKind::Block => self.ends(last),
            // Each branch, with an `else` among them or every value tested for.
            NodeKind::IfStmt => self.ends_statement(last) || self.chain_exhausts(last),
            NodeKind::TryStmt => {
                let finally = nodes(last).find(|part| part.kind() == NodeKind::FinallyClause);
                let catch = nodes(last).find(|part| part.kind() == NodeKind::CatchClause);
                let tried = nodes(last).find(|part| part.kind() == NodeKind::Block);
                let handled = catch
                    .and_then(block_of)
                    .is_none_or(|block| self.ends(block));
                let closed = finally
                    .and_then(block_of)
                    .is_some_and(|block| self.ends(block));
                closed || (tried.is_some_and(|block| self.ends(block)) && handled)
            }
            _ => false,
        }
    }

    /// [`Typer::ends`] for an `if`: it has an `else`, and each branch ends.
    fn ends_statement(&mut self, statement: NodeRef<'_>) -> bool {
        let branches = nodes(statement)
            .filter(|part| matches!(part.kind(), NodeKind::Block | NodeKind::IfStmt));
        let mut all_end = statement.children().any(|part| {
            matches!(&part, Element::Token(token) if token.token().kind == TokenKind::Keyword(Keyword::Else))
        });
        for branch in branches {
            all_end = all_end
                && if branch.kind() == NodeKind::Block {
                    self.ends(branch)
                } else {
                    self.ends_statement(branch)
                };
        }
        all_end
    }
}

impl Parameter<'_> {
    /// What its type and its call sites are kept by: its declaration, or what
    /// stands for it.
    pub(crate) fn key(&self) -> Option<usize> {
        self.declaration.or(self.pattern)
    }
}

/// What stands among the declarations for each parameter that is a pattern
/// (`({ a, b }) => …`), by where the pattern begins: an index past the last of
/// them, in the order of the text. It holds what is passed for the parameter,
/// which the names of the pattern take their types from.
pub(crate) fn patterns_of(tree: &SyntaxTree, bindings: &Bindings) -> BTreeMap<usize, usize> {
    let first = bindings.declarations.len();
    let slots = patterns_in(tree).into_iter().enumerate();
    slots
        .map(|(at, pattern)| (pattern.span().byte_start, first + at))
        .collect()
}

/// The parameters of a file that are patterns, in the order of the text.
fn patterns_in(tree: &SyntaxTree) -> Vec<NodeRef<'_>> {
    let mut patterns = Vec::new();
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        pending.extend(nodes(node));
        let pattern = nodes(node)
            .next()
            .filter(|_| node.kind() == NodeKind::Param);
        patterns.extend(pattern.filter(|pattern| pattern.kind() != NodeKind::Initializer));
    }
    patterns.sort_by_key(|pattern| pattern.span().byte_start);
    patterns
}

/// The keys each parameter of a file that is a pattern takes, in the order of
/// the text: none for a pattern of an array, or one that takes the rest of the
/// keys, which may be any.
pub(crate) fn pattern_keys(
    source: &SourceFile,
    tree: &SyntaxTree,
) -> Vec<Option<BTreeSet<String>>> {
    let keys = |pattern: NodeRef<'_>| -> Option<BTreeSet<String>> {
        let parts = nodes(pattern).filter(|_| pattern.kind() == NodeKind::ObjectPattern);
        let mut keys = Some(BTreeSet::new());
        for part in parts {
            let first = part.tokens().first().map(|key| key.span);
            let key = first.and_then(|span| source.slice(&span));
            let key = key.filter(|_| part.kind() == NodeKind::PatternProperty);
            keys = keys.zip(key).map(|(mut keys, key)| {
                keys.insert(key.to_owned());
                keys
            });
        }
        keys.filter(|keys| !keys.is_empty())
    };
    patterns_in(tree).into_iter().map(keys).collect()
}

/// The parameters of a function, as they are written: `declared_at` has the
/// declaration of each name by where it begins, and `patterns` what stands for
/// each pattern.
pub(crate) fn parameters_of<'t>(
    source: &SourceFile,
    function: NodeRef<'t>,
    declared_at: &BTreeMap<usize, usize>,
    patterns: &BTreeMap<usize, usize>,
) -> Vec<Parameter<'t>> {
    // The names an object pattern takes outright: `{ key }` and `{ key: name }`.
    let leaves = |element: Option<&Element<'t>>| -> Vec<(String, usize)> {
        let pattern = match element {
            Some(Element::Node(pattern)) if pattern.kind() == NodeKind::ObjectPattern => *pattern,
            _ => return Vec::new(),
        };
        let taken = nodes(pattern).filter(|part| names_one(*part)).map(|part| {
            let tokens = part.tokens();
            let key = tokens.first().and_then(|key| source.slice(&key.span));
            // The name it declares is the first of its names that is declared.
            let named = tokens.iter().filter(|token| token.kind == TokenKind::Ident);
            let mut bound = named.filter_map(|name| declared_at.get(&name.span.byte_start));
            let name = bound.next().copied().unwrap_or_default();
            (key.unwrap_or_default().to_owned(), name)
        });
        taken.collect()
    };
    let declares = |element: Option<&Element<'t>>| match element {
        Some(Element::Token(name)) => declared_at.get(&name.token().span.byte_start).copied(),
        _ => None,
    };
    let stands = |element: Option<&Element<'t>>| match element {
        Some(Element::Node(pattern)) => patterns.get(&pattern.span().byte_start).copied(),
        _ => None,
    };
    let list = nodes(function).find(|part| part.kind() == NodeKind::Params);
    let listed = list.into_iter().flat_map(nodes);
    listed
        .map(|parameter| {
            let inside: Vec<Element<'t>> = parameter.children().collect();
            let rest = parameter.kind() == NodeKind::RestParam;
            let name = if rest { inside.last() } else { inside.first() };
            let value = nodes(parameter).find(|inner| inner.kind() == NodeKind::Initializer);
            Parameter {
                declaration: declares(name),
                pattern: stands(name),
                leaves: leaves(name),
                default: value.and_then(|value| value.children().last()),
                rest,
            }
        })
        .collect()
}

/// The place of each thing among its like, by where it starts.
pub(crate) fn places(starts: impl Iterator<Item = usize>) -> BTreeMap<usize, usize> {
    starts.enumerate().map(|(at, start)| (start, at)).collect()
}

/// The functions a file declares by name and the calls of names in it. A call of
/// what a function gives (`made()(…)`, or `handle(…)` where `const handle =
/// made()`) is a call of the function that one returns, when it returns one by
/// name; of what an import gives, it is kept for the module of the import.
pub(crate) fn declared_in<'t>(
    source: &SourceFile,
    tree: &'t SyntaxTree,
    bindings: &Bindings,
    patterns: &BTreeMap<usize, usize>,
) -> Found<'t> {
    let declarations = bindings.declarations.iter();
    let references = bindings.references.iter();
    let reader = Reader {
        source,
        bindings,
        patterns,
        declared_at: places(declarations.map(|d| d.span.byte_start)),
        referenced_at: places(references.map(|r| r.span.byte_start)),
        members: RefCell::new(Vec::new()),
    };
    let walked = reader.walk(tree);
    reader.lead(walked)
}

/// A file as [`declared_in`] reads it.
struct Reader<'a> {
    source: &'a SourceFile,
    bindings: &'a Bindings,
    patterns: &'a BTreeMap<usize, usize>,
    declared_at: BTreeMap<usize, usize>,
    referenced_at: BTreeMap<usize, usize>,
    /// The members that are called: `box.make`, each a name of its own.
    members: RefCell<Vec<(usize, String)>>,
}

/// What a walk of a file finds, before the calls are followed.
struct Walked<'t> {
    functions: Vec<Declared<'t>>,
    calls: Vec<Call<'t>>,
    /// The objects that a `const` is written as.
    objects: BTreeMap<usize, NodeRef<'t>>,
    /// The names that are what a call gives, and the calls of what calls give.
    given: Given,
    indirect: Vec<(Lead, Vec<Element<'t>>)>,
}

impl Reader<'_> {
    fn declares(&self, element: Option<&Element<'_>>) -> Option<usize> {
        match element {
            Some(Element::Token(name)) => {
                let start = name.token().span.byte_start;
                self.declared_at.get(&start).copied()
            }
            _ => None,
        }
    }

    fn word(&self, node: NodeRef<'_>, text: &str) -> bool {
        let first = node.tokens().first().map(|token| token.span);
        first.and_then(|span| self.source.slice(&span)) == Some(text)
    }

    fn parameters<'t>(&self, function: NodeRef<'t>) -> Vec<Parameter<'t>> {
        parameters_of(self.source, function, &self.declared_at, self.patterns)
    }

    /// What stands for the member `key` of the name `object`.
    fn member(&self, object: usize, key: &str) -> usize {
        let mut members = self.members.borrow_mut();
        let known = members.iter().position(|(o, k)| *o == object && k == key);
        let at = known.unwrap_or(members.len());
        if known.is_none() {
            members.push((object, key.to_owned()));
        }
        MEMBERS + at
    }

    fn named(&self, element: &Element<'_>) -> Option<Lead> {
        let refs = (&self.referenced_at, self.bindings);
        named_by(element, refs, self.source, &|object, key| {
            Some(self.member(object, key))
        })
    }

    fn walk<'t>(&self, tree: &'t SyntaxTree) -> Walked<'t> {
        let bindings = self.bindings;
        let declares = |element: Option<&Element<'t>>| self.declares(element);
        let named = |element: &Element<'t>| self.named(element);
        let mut functions = Vec::new();
        let mut calls = Vec::new();
        let mut objects: BTreeMap<usize, NodeRef<'t>> = BTreeMap::new();
        let mut given = Given::new();
        let mut indirect: Vec<(Lead, Vec<Element<'t>>)> = Vec::new();
        let mut pending = vec![tree.root()];
        while let Some(node) = pending.pop() {
            pending.extend(nodes(node));
            let children: Vec<Element<'t>> = node.children().collect();
            if let Some((name, made)) = alias_of(node, &children, &declares, &named) {
                given.entry(name).or_default().push(made);
            }
            match node.kind() {
                NodeKind::FunctionDecl => {
                    let name = children.iter().find_map(|child| declares(Some(child)));
                    let body = children.last().copied();
                    let generator = children
                        .iter()
                        .any(|child| punct(Some(child)) == Some(Punct::Star));
                    functions.extend(name.zip(body).map(|(name, body)| Declared {
                        name,
                        parameters: self.parameters(node),
                        body,
                        flavor: Flavor::of(generator, self.word(node, "async")),
                        node,
                        generalizes: true,
                        exported: in_sight_of_others(bindings, name),
                        class: None,
                    }));
                }
                NodeKind::ConstDecl | NodeKind::LetDecl => {
                    let value = nodes(node).find(|part| part.kind() == NodeKind::Initializer);
                    let arrow = value.and_then(|value| {
                        nodes(value).find(|part| part.kind() == NodeKind::ArrowFunction)
                    });
                    let name = declares(children.get(1));
                    let literal = value.and_then(|value| nodes(value).next());
                    let literal = literal.filter(|literal| literal.kind() == NodeKind::ObjectLit);
                    let constant = name.filter(|_| node.kind() == NodeKind::ConstDecl);
                    objects.extend(constant.zip(literal));
                    let body = arrow.and_then(|arrow| arrow.children().last());
                    functions.extend(name.zip(arrow).zip(body).map(|((name, arrow), body)| {
                        Declared {
                            name,
                            parameters: self.parameters(arrow),
                            body,
                            flavor: Flavor::of(false, self.word(arrow, "async")),
                            node: arrow,
                            generalizes: node.kind() == NodeKind::ConstDecl,
                            exported: in_sight_of_others(bindings, name),
                            class: None,
                        }
                    }));
                }
                NodeKind::CallExpr => {
                    let callee = match children.first() {
                        Some(Element::Token(name)) => {
                            self.referenced_at.get(&name.token().span.byte_start)
                        }
                        _ => None,
                    };
                    let callee = callee.and_then(|&at| bindings.references[at].declaration);
                    calls.extend(callee.map(|callee| Call {
                        callee,
                        passed: arguments(&children),
                    }));
                    let target = children.first().and_then(named);
                    indirect.extend(target.map(|target| (target, arguments(&children))));
                }
                _ => {}
            }
        }
        Walked {
            functions,
            calls,
            objects,
            given,
            indirect,
        }
    }

    /// Follows the calls a walk found to what they call.
    fn lead<'t>(&self, walked: Walked<'t>) -> Found<'t> {
        let Walked {
            functions,
            mut calls,
            objects,
            mut given,
            indirect,
        } = walked;
        let named = |element: &Element<'t>| self.named(element);
        let parameters = |function: NodeRef<'t>| self.parameters(function);
        let mut returned = returned_by(&functions, &named);
        let waits = functions.iter().filter(|f| f.flavor == Flavor::Async);
        let mut promised: BTreeSet<usize> = waits.map(|function| function.name).collect();
        let mut arrows = arrows_of(&functions, &parameters);
        // A member of an object that a `const` is written as is what is written
        // for its key: a name, or an arrow, which gives what it returns.
        let called = self.members.borrow().clone();
        let own: BTreeSet<usize> = functions.iter().map(|function| function.name).collect();
        for (at, (object, key)) in called.iter().enumerate() {
            let written = objects.get(object).and_then(|literal| {
                let mut parts = nodes(*literal).filter(|part| part.kind() == NodeKind::Property);
                let part = parts.find(|part| {
                    let first = part.tokens().first().map(|first| first.span);
                    first.and_then(|span| self.source.slice(&span)) == Some(key.as_str())
                });
                part.and_then(|part| part.children().last())
            });
            let pseudo = MEMBERS + at;
            match written {
                Some(Element::Node(arrow)) if arrow.kind() == NodeKind::ArrowFunction => {
                    let values = arrow.children().last().map(values_at).unwrap_or_default();
                    let onward = gives_of(values.clone(), &own, &named);
                    returned.extend(onward.map(|onward| (pseudo, onward)));
                    promised.extend(self.word(arrow, "async").then_some(pseudo));
                    arrows_under(pseudo, values, &parameters, &mut arrows);
                }
                Some(name) => {
                    let lead = named(&name).filter(|lead| lead.depth == 0);
                    given.extend(lead.map(|lead| (pseudo, vec![lead])));
                }
                None => {}
            }
        }
        let members = self.members.borrow().clone();
        let mut gave = BTreeMap::new();
        let leads = (&given, &returned, &promised);
        let ends = (&mut calls, &mut gave);
        let beyond = followed((self.bindings, &members), leads, indirect, ends);
        Found {
            functions,
            calls,
            beyond,
            returned,
            given,
            promised,
            arrows,
            gave,
        }
    }
}

/// The name a declaration or an assignment gives what a call gives, with the
/// name called and how many calls away from it the value is: `const made =
/// make()`, `made = make()`.
fn alias_of<'t>(
    node: NodeRef<'t>,
    children: &[Element<'t>],
    declares: &dyn Fn(Option<&Element<'t>>) -> Option<usize>,
    named: &dyn Fn(&Element<'t>) -> Option<Lead>,
) -> Option<(usize, Lead)> {
    let (name, value) = match node.kind() {
        NodeKind::ConstDecl | NodeKind::LetDecl => {
            let value = nodes(node).find(|part| part.kind() == NodeKind::Initializer);
            let value = value.and_then(|value| value.children().last());
            (declares(children.get(1)), value)
        }
        NodeKind::AssignExpr if punct(children.get(1)) == Some(Punct::Eq) => {
            let assigned = children.first().and_then(named);
            let name = assigned.filter(|assigned| assigned.depth == 0);
            (name.map(|name| name.name), children.last().copied())
        }
        _ => (None, None),
    };
    let made = value.and_then(|value| named(&value));
    name.zip(made.filter(|made| made.depth > 0))
}

/// The parameters of the arrows each of `functions` gives where they are
/// written, when all it returns is one arrow, and all that one returns is
/// another, and so on (`(a) => (b) => (c) => …`): by the function and how many
/// arrows deep, what the type and the call sites of each parameter are kept by
/// ([`Parameter::key`]).
fn arrows_of<'t>(
    functions: &[Declared<'t>],
    parameters: &dyn Fn(NodeRef<'t>) -> Vec<Parameter<'t>>,
) -> Arrows {
    let mut arrows = BTreeMap::new();
    for function in functions {
        let values = values_at(function.body);
        arrows_under(function.name, values, parameters, &mut arrows);
    }
    arrows
}

/// [`arrows_of`], of what gives `values` and is kept by `name`.
fn arrows_under<'t>(
    name: usize,
    mut values: Vec<Option<Element<'t>>>,
    parameters: &dyn Fn(NodeRef<'t>) -> Vec<Parameter<'t>>,
    arrows: &mut Arrows,
) {
    for level in 1..=DEPTH {
        let arrow = match values.as_slice() {
            [Some(Element::Node(arrow))] if arrow.kind() == NodeKind::ArrowFunction => *arrow,
            _ => break,
        };
        let listed = parameters(arrow).iter().map(Parameter::key).collect();
        arrows.insert((name, level), listed);
        values = arrow.children().last().map(values_at).unwrap_or_default();
    }
}

/// The parameters of the arrows the functions of a file give where they are
/// written ([`arrows_of`]).
pub type Arrows = BTreeMap<(usize, usize), Vec<Option<usize>>>;

/// Whether a function is exported, or named as a value: then what calls it is
/// not all in sight.
fn in_sight_of_others(bindings: &Bindings, name: usize) -> bool {
    let escapes = bindings
        .references
        .iter()
        .any(|r| !r.call && r.declaration == Some(name));
    bindings.declarations[name].exported || escapes
}

/// What an expression calls: a name, and how many calls away from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lead {
    /// The declaration of the name.
    pub name: usize,
    /// How many calls away from the name: none for `f`, one for `f()`.
    pub depth: usize,
    /// Which of those calls were waited for, a bit for each, the call of the
    /// name itself first: `await f()` is one call away, and waited for.
    pub waited: usize,
}

/// The names that are what a call gives: each with every name it is given a
/// call of, and how many calls away from that name the value is. A `const` has
/// one; a `let` one for each such value it is assigned.
pub type Given = BTreeMap<usize, Vec<Lead>>;

/// The functions each function gives ([`Found::returned`]).
pub type Returned = BTreeMap<usize, Vec<usize>>;

/// How many calls away from a name what is called is followed at most.
const DEPTH: usize = 8;

/// Where the members that are called are numbered from, among the names: past
/// every declaration and what stands for one.
pub(crate) const MEMBERS: usize = usize::MAX / 2;

/// The name an expression calls, and how many calls away from it: `f` is `f`
/// itself, `f()` what it gives, and `await f()` what that comes to.
pub(crate) fn named_by(
    element: &Element<'_>,
    (referenced_at, bindings): (&BTreeMap<usize, usize>, &Bindings),
    source: &SourceFile,
    member: &dyn Fn(usize, &str) -> Option<usize>,
) -> Option<Lead> {
    // From the outside in: whether each step is a wait, and not a call.
    let mut steps = Vec::new();
    let mut key = None;
    let mut inner = *element;
    while let Element::Node(node) = inner {
        let inside: Vec<Element<'_>> = node.children().collect();
        let (next, waits) = match (node.kind(), inside.as_slice()) {
            (NodeKind::AwaitExpr, [.., value]) => (*value, Some(true)),
            (NodeKind::CallExpr, [callee, ..]) => (*callee, Some(false)),
            (NodeKind::ParenExpr, [_, value, _]) => (*value, None),
            // A member of a name is a name of its own: `box.make`.
            (NodeKind::MemberExpr, [object @ Element::Token(_), ..]) => {
                key = node
                    .tokens()
                    .last()
                    .filter(|key| key.kind == TokenKind::Ident);
                key?;
                (*object, None)
            }
            _ => return None,
        };
        steps.extend(waits);
        inner = next;
    }
    let (mut depth, mut waited) = (0, 0);
    for waits in steps.into_iter().rev() {
        if waits {
            // What the call before it gave is waited for: a name alone is not.
            let bit = u32::try_from(depth)
                .ok()
                .and_then(|by| 1_usize.checked_shl(by));
            waited |= bit.unwrap_or_default() >> 1;
        } else {
            depth += 1;
        }
    }
    let reference = referenced_at.get(&element_span_of(&inner).byte_start);
    let name = reference.and_then(|&at| bindings.references[at].declaration)?;
    let name = match key.and_then(|key| source.slice(&key.span)) {
        Some(key) => member(name, key)?,
        None => name,
    };
    let depth = depth.min(DEPTH + 1);
    Some(Lead {
        name,
        depth,
        waited,
    })
}

/// What leads on from a name: the names that are what a call gives, the
/// functions that return functions by name, and those of them that are `async`.
pub(crate) type Leads<'a> = (&'a Given, &'a Returned, &'a BTreeSet<usize>);

/// Where a call of what `lead` is leads: through the names that are what a call
/// gives and the functions that return functions by name, an `async` one only
/// where what it gives was waited for. Each end is a name, how many calls away
/// from it what is called still is, and whether a function's return was
/// followed to come to it.
pub(crate) fn reached((given, returned, promised): Leads<'_>, lead: Lead) -> Vec<(Lead, bool)> {
    let mut ends = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![(lead, false)];
    while let Some((lead, through)) = pending.pop() {
        if lead.depth > DEPTH || !seen.insert(lead) {
            continue;
        }
        let onward = returned.get(&lead.name).filter(|_| lead.depth > 0);
        if let Some(from) = given.get(&lead.name) {
            // The calls of the name it is given come first.
            let each = from.iter().map(|from| Lead {
                name: from.name,
                depth: lead.depth + from.depth,
                waited: from.waited | (lead.waited << from.depth),
            });
            // A member that is a function by name is that function: a call of
            // it is no call of a name outright.
            let through = through || lead.name >= MEMBERS;
            pending.extend(each.map(|lead| (lead, through)));
        } else if let Some(onward) = onward {
            let had = lead.waited & 1 == 1 || !promised.contains(&lead.name);
            let each = onward.iter().filter(|_| had).map(|next| Lead {
                name: *next,
                depth: lead.depth - 1,
                waited: lead.waited >> 1,
            });
            pending.extend(each.map(|lead| (lead, true)));
        } else {
            ends.push((lead, through));
        }
    }
    ends.sort_unstable();
    ends
}

/// Follows each call of `indirect`, of a name and so many calls away from it, to
/// what it calls ([`reached`]). A call of a function of the file is added to
/// `calls`; one of what an import gives is returned.
fn followed<'t>(
    (bindings, members): (&Bindings, &[(usize, String)]),
    leads: Leads<'_>,
    indirect: Vec<(Lead, Vec<Element<'t>>)>,
    (calls, gave): (
        &mut Vec<Call<'t>>,
        &mut BTreeMap<usize, Vec<Vec<Element<'t>>>>,
    ),
) -> Vec<Beyond<'t>> {
    let mut beyond = Vec::new();
    for (lead, passed) in indirect {
        for (end, through) in reached(leads, lead) {
            // A member is of a name: of a namespace that is imported, it is an
            // export of that module.
            let member = end.name.checked_sub(MEMBERS).map(|at| &members[at]);
            let callee = member.map_or(end.name, |(object, _)| *object);
            let member = member.map(|(_, key)| key.clone());
            let imported = bindings.declarations[callee].kind == DeclKind::Import;
            // A name called outright is among the calls already.
            if end.depth == 0 && through {
                let passed = passed.clone();
                calls.push(Call { callee, passed });
            } else if imported && (end.depth > 0 || member.is_some()) {
                beyond.push(Beyond {
                    callee,
                    depth: end.depth,
                    waited: end.waited,
                    member,
                    passed: passed.clone(),
                });
            } else if end.depth > 0 {
                // What a function of the file gives where it is written.
                gave.entry(callee).or_default().push(passed.clone());
            }
        }
    }
    beyond
}

/// What a function returns: the value of each `return` of its body, or the
/// expression an arrow gives.
fn values_of<'t>(function: &Declared<'t>) -> Vec<Option<Element<'t>>> {
    values_at(function.body)
}

/// [`values_of`], of a body.
fn values_at(body: Element<'_>) -> Vec<Option<Element<'_>>> {
    match body {
        Element::Node(block) if block.kind() == NodeKind::Block => {
            let returns = returns_of(block).into_iter();
            returns.map(|(_, value)| value).collect()
        }
        expression => vec![Some(expression)],
    }
}

/// [`returned_by`], of every function of a file, those of its classes among
/// them: a method gives the functions it returns by name as any function does.
pub(crate) fn returned_in(
    functions: &[Declared<'_>],
    bindings: &Bindings,
    source: &SourceFile,
) -> Returned {
    let references = bindings.references.iter();
    let referenced_at = places(references.map(|r| r.span.byte_start));
    let names = (&referenced_at, bindings);
    returned_by(functions, &|element| {
        named_by(element, names, source, &|_, _| None)
    })
}

/// The functions each of `functions` gives, when all it returns are functions
/// among them, by name: `named` says what an expression names. An `async`
/// function gives them once it is waited for.
fn returned_by<'t>(
    functions: &[Declared<'t>],
    named: &dyn Fn(&Element<'t>) -> Option<Lead>,
) -> Returned {
    let own: BTreeSet<usize> = functions.iter().map(|function| function.name).collect();
    let mut returned = BTreeMap::new();
    let plain = |function: &&Declared<'t>| matches!(function.flavor, Flavor::Plain | Flavor::Async);
    for function in functions.iter().filter(plain) {
        let gives = gives_of(values_of(function), &own, named);
        returned.extend(gives.map(|gives| (function.name, gives)));
    }
    returned
}

/// The functions among `own` that `values`, what a function returns, are by
/// name, when they all are: either side of `a ? b : c` is what it may give.
fn gives_of<'t>(
    mut pending: Vec<Option<Element<'t>>>,
    own: &BTreeSet<usize>,
    named: &dyn Fn(&Element<'t>) -> Option<Lead>,
) -> Option<Vec<usize>> {
    let mut values = Vec::new();
    while let Some(value) = pending.pop() {
        let inside: Vec<Element<'t>> = match value {
            Some(Element::Node(node)) => node.children().collect(),
            _ => Vec::new(),
        };
        let kind = match value {
            Some(Element::Node(node)) => Some(node.kind()),
            _ => None,
        };
        match (kind, inside.as_slice()) {
            (Some(NodeKind::ParenExpr), [_, inner, _]) => pending.push(Some(*inner)),
            (Some(NodeKind::CondExpr), [_, _, then, _, other]) => {
                pending.extend([Some(*then), Some(*other)]);
            }
            _ => values.push(value),
        }
    }
    let gives = values.iter().map(|value| {
        let name = value.as_ref().and_then(named);
        name.filter(|lead| lead.depth == 0 && own.contains(&lead.name))
    });
    let gives: Option<BTreeSet<usize>> = gives.map(|lead| lead.map(|lead| lead.name)).collect();
    let gives = gives.filter(|gives| !gives.is_empty());
    gives.map(|gives| gives.into_iter().collect())
}

impl Typer<'_> {
    /// What a function's body returns, when it can be told: the union of its `return`
    /// values without their literals, `undefined` for a body that returns none, `never`
    /// for one that only throws; a promise of that for an `async` function; for a
    /// generator, a generator of what it yields that returns that.
    pub(crate) fn returned(&mut self, function: &Declared<'_>) -> Option<TypeId> {
        self.returned_from(function.body, function.flavor)
    }

    /// [`Typer::returned`], of a body.
    pub(crate) fn returned_from(&mut self, body: Element<'_>, flavor: Flavor) -> Option<TypeId> {
        let ty = match body {
            Element::Node(block) if block.kind() == NodeKind::Block => {
                let mut types = Vec::new();
                let returns = returns_of(block);
                for (_, value) in &returns {
                    let ty = match value {
                        Some(value) => self.type_of(*value)?,
                        None => TypeId::UNDEFINED,
                    };
                    types.push(self.widened(ty));
                }
                // Off the end of the body it returns nothing.
                if !self.ends(block) {
                    types.push(TypeId::UNDEFINED);
                }
                self.types.union(types)
            }
            expression => {
                let ty = self.type_of(expression)?;
                self.widened(ty)
            }
        };
        match flavor {
            Flavor::Plain => Some(ty),
            Flavor::Async => {
                // A promise returned is waited for: what comes of it is what it gives.
                let settled = self.awaited(ty);
                Some(self.types.intern(Type::Promise(settled)))
            }
            Flavor::Generator | Flavor::AsyncGenerator => {
                let asynchronous = flavor == Flavor::AsyncGenerator;
                let yields = self.yields(body, asynchronous)?;
                Some(self.types.intern(Type::Generator {
                    yields,
                    returns: ty,
                    asynchronous,
                }))
            }
        }
    }

    /// The sites of each parameter of `function` in this file, with what `known` has
    /// of sites elsewhere: the type each parameter has from them and from its default.
    /// The type is of the calls that have one, `None` when none has (for a rest
    /// parameter it is the type of its elements); the flag says whether every call
    /// has one.
    pub(crate) fn parameter_types(
        &mut self,
        function: &Declared<'_>,
        calls: &[Call<'_>],
        known: &Facts,
    ) -> Vec<Typed> {
        let mut typed = Vec::new();
        // The type parameters that are taken: those of the class of a method, and
        // those the parameters before have made.
        let shape = function.class.and_then(|class| known.classes.get(&class));
        let mut taken: Vec<VarId> = shape.map(|shape| shape.params.clone()).unwrap_or_default();
        for (place, parameter) in function.parameters.iter().enumerate() {
            let Some(declaration) = parameter.key() else {
                continue;
            };
            let mut sites: Vec<Site> = known
                .external_sites
                .get(&declaration)
                .cloned()
                .unwrap_or_default();
            let mut all_known = true;
            let own = calls.iter().filter(|call| call.callee == function.name);
            for call in own {
                // With a spread, which argument is which is not known.
                let spreads = call.passed.iter().any(is_spread);
                let taken: Vec<&Element<'_>> = if parameter.rest {
                    call.passed.iter().skip(place).collect()
                } else {
                    call.passed.get(place).into_iter().collect()
                };
                all_known &= !spreads;
                // A parameter that is what this one is says nothing of this one.
                let says = |argument: &&Element<'_>| {
                    let start = element_span_of(argument).byte_start;
                    let reference = self.references.get(&start);
                    let named = reference.and_then(|&at| self.bindings.references[at].declaration);
                    !named.is_some_and(|named| known.pinned.contains(&named))
                };
                let taken: Vec<&Element<'_>> = taken.into_iter().filter(says).collect();
                for argument in taken.into_iter().filter(|_| !spreads) {
                    let (ty, whole) = self.site_type(*argument);
                    let ty = ty.map(|ty| self.loosened(ty));
                    all_known &= whole;
                    sites.extend(ty.map(|ty| Site {
                        path: Arc::clone(&self.path),
                        span: element_span_of(argument),
                        ty,
                    }));
                }
            }
            // In the order of the text, whatever order the calls were found in.
            sites.sort_by(|a, b| (&a.path, a.span.byte_start).cmp(&(&b.path, b.span.byte_start)));
            let default = parameter
                .default
                .map(|default| self.type_of(default).map(|ty| self.loosened(ty)));
            all_known &= default != Some(None);
            let mut given: Vec<TypeId> = sites.iter().map(|site| site.ty).collect();
            given.extend(default.flatten());
            let called = calls.iter().any(|call| call.callee == function.name)
                || known.external_sites.contains_key(&declaration);
            // A rest nothing is passed for holds nothing; a parameter nothing is
            // passed for has no type.
            let empty_rest = parameter.rest && called;
            let from_calls = (!given.is_empty() || empty_rest).then(|| self.types.union(given));
            let variable = self.fresh_variable(function.node, &taken);
            let (ty, complete, says) = self.generalized(
                function,
                parameter,
                variable,
                (from_calls, all_known),
                !called,
            );
            let mut variables = Vec::new();
            if let Some(ty) = ty {
                self.variables(ty, &mut variables);
            }
            taken.extend(variables.contains(&variable).then_some(variable));
            typed.push(Typed {
                declaration,
                ty,
                complete,
                sites,
                says,
            });
        }
        typed
    }

    /// Whether a type holds what stands for an arrow of no type yet, anywhere in
    /// it: what a call site with such an arrow is ([`Typer::site_type`]).
    fn holds_untold(&self, ty: TypeId) -> bool {
        let mut variables = Vec::new();
        self.variables(ty, &mut variables);
        variables.contains(&crate::expressions::UNTOLD)
    }

    /// What `function` passes to each function it takes by a key of a parameter
    /// that is a pattern, at the calls of it by name: by the place of the
    /// parameter and the key, what is passed at each place. Nothing for one some
    /// call of which passes what has no type yet, or spreads.
    pub(crate) fn asked_by(
        &mut self,
        function: &Declared<'_>,
    ) -> Vec<((usize, String), Vec<TypeId>)> {
        let mut asked = Vec::new();
        let plain = function
            .parameters
            .iter()
            .filter(|parameter| !parameter.rest);
        for (place, parameter) in plain.enumerate() {
            for (key, leaf) in &parameter.leaves {
                let calls = self.called.get(leaf).cloned().unwrap_or_default();
                let given = self.passed_at(&calls).filter(|_| !calls.is_empty());
                asked.extend(given.map(|given| ((place, key.clone()), given)));
                // And to the functions it takes by key from what those calls give:
                // `const { set } = useState(0)`, then `set(1)`.
                // Every call of each, together: one key may be taken more than once.
                let mut inner: BTreeMap<String, Vec<NodeRef<'_>>> = BTreeMap::new();
                for (taken, name) in calls.iter().flat_map(|call| self.taken_from(*call)) {
                    let calls = self.called.get(&name).cloned().unwrap_or_default();
                    inner.entry(taken).or_default().extend(calls);
                }
                for (taken, calls) in inner {
                    let given = self.passed_at(&calls).filter(|_| !calls.is_empty());
                    let key = format!("{key}.{taken}");
                    asked.extend(given.map(|given| ((place, key), given)));
                }
            }
        }
        asked
    }

    /// The declaration of the name that begins at `start`.
    fn declared(&self, start: usize) -> Option<usize> {
        let mut declarations = self.bindings.declarations.iter();
        declarations.position(|declared| declared.span.byte_start == start)
    }

    /// The names a pattern takes by key from what `call` gives, when that is what
    /// a `const` is declared with: each key with the declaration of its name.
    fn taken_from(&self, call: NodeRef<'_>) -> Vec<(String, usize)> {
        let value = call.parent().filter(|v| v.kind() == NodeKind::Initializer);
        let declaration = value.and_then(NodeRef::parent);
        let pattern = declaration.and_then(|declaration| nodes(declaration).next());
        let pattern = pattern.filter(|pattern| pattern.kind() == NodeKind::ObjectPattern);
        let parts = pattern.into_iter().flat_map(nodes);
        let taken = parts.filter(|part| names_one(*part)).map(|part| {
            let tokens = part.tokens();
            let key = tokens.first().and_then(|key| self.source.slice(&key.span));
            // The name it declares is the first of its names that is declared.
            let named = tokens.iter().filter(|token| token.kind == TokenKind::Ident);
            let mut bound = named.filter_map(|name| self.declared(name.span.byte_start));
            let name = bound.next().unwrap_or_default();
            (key.unwrap_or_default().to_owned(), name)
        });
        taken.collect()
    }

    /// What `calls` pass at each place, when every argument of each has a type.
    fn passed_at(&mut self, calls: &[NodeRef<'_>]) -> Option<Vec<TypeId>> {
        let mut places: Vec<Vec<TypeId>> = Vec::new();
        for call in calls {
            let children: Vec<Element<'_>> = call.children().collect();
            let passed = arguments(&children);
            if passed.iter().any(is_spread) {
                return None;
            }
            for (place, argument) in passed.iter().enumerate() {
                let ty = self.type_of(*argument)?;
                if places.len() <= place {
                    places.push(Vec::new());
                }
                let ty = self.loosened(ty);
                places[place].push(ty);
            }
        }
        let places = places.into_iter();
        Some(places.map(|place| self.types.union(place)).collect())
    }

    /// What an arrow written for a key of an object literal that is passed to a
    /// function takes at `place`, by what that function says it passes to what
    /// it takes by that key ([`Facts::asked`]).
    pub(crate) fn asked_at(&mut self, arrow: NodeRef<'_>, place: usize) -> Option<TypeId> {
        let source = self.source;
        let key_of = |property: NodeRef<'_>| {
            let key = property.tokens().first().map(|key| key.span);
            let key = key.and_then(|span| source.slice(&span));
            key.unwrap_or_default().to_owned()
        };
        let property = arrow.parent().filter(|p| p.kind() == NodeKind::Property)?;
        let mut literal = property.parent();
        let mut key = key_of(property);
        // The literal may be what an arrow gives that is itself written for a key
        // of what the function is passed: `useState: (first) => ({ set: … })`.
        let above = literal.and_then(NodeRef::parent);
        let around = std::iter::successors(above, |inner| inner.parent());
        let wraps = [NodeKind::ParenExpr, NodeKind::ReturnStmt, NodeKind::Block];
        let mut around = around.skip_while(|inner| wraps.contains(&inner.kind()));
        let giver = around.next();
        let giver = giver.filter(|giver| giver.kind() == NodeKind::ArrowFunction);
        let outer = giver.and_then(NodeRef::parent);
        if let Some(outer) = outer.filter(|outer| outer.kind() == NodeKind::Property) {
            literal = outer.parent();
            key = format!("{}.{key}", key_of(outer));
        }
        let call = literal.and_then(NodeRef::parent);
        let call = call.filter(|call| call.kind() == NodeKind::CallExpr)?;
        let written = literal.map(NodeRef::span);
        let children: Vec<Element<'_>> = call.children().collect();
        let passed = arguments(&children);
        let at = passed
            .iter()
            .position(|argument| Some(element_span_of(argument)) == written);
        let at = at.unwrap_or_default();
        let names = (&*self.references, self.bindings);
        let lead = named_by(&children[0], names, self.source, &|_, _| None)?;
        let facts = self.facts;
        let leads = (&facts.given, &facts.returned, &facts.promised);
        let mut told = Vec::new();
        for (end, _) in reached(leads, lead) {
            let there = facts.asked.get(&(end.name, end.depth, at, key.clone()));
            told.extend(there.and_then(|there| there.get(place)));
        }
        (!told.is_empty()).then(|| self.types.union(told))
    }

    /// The function declared by name that gives `arrow` where it is written, and
    /// how many arrows deep: one for `const make = () => (x) => …`, two for the
    /// arrow that one gives, and so on.
    pub(crate) fn giver_of(&self, arrow: NodeRef<'_>) -> Option<(usize, usize)> {
        let wraps = [NodeKind::ParenExpr, NodeKind::ReturnStmt, NodeKind::Block];
        let mut inner = arrow;
        let mut level = 1;
        loop {
            // What gives it: the arrow is its body, or what it returns.
            let around = std::iter::successors(inner.parent(), |above| above.parent());
            let mut around = around.skip_while(|above| wraps.contains(&above.kind()));
            let giver = around.next().filter(|giver| is_function(*giver))?;
            // It has a name: `const name = (…) => …`, `function name(…) {…}`.
            let holder = giver.parent().filter(|h| h.kind() == NodeKind::Initializer);
            let declared = Some(giver).filter(|giver| giver.kind() == NodeKind::FunctionDecl);
            if let Some(owner) = holder.and_then(NodeRef::parent).or(declared) {
                let names = owner.tokens().iter();
                let names = names.filter(|token| token.kind == TokenKind::Ident);
                let mut names = names.filter_map(|name| self.declared(name.span.byte_start));
                return Some((names.next().unwrap_or_default(), level));
            }
            inner = giver;
            level += 1;
        }
    }

    /// What is passed at `place` for a parameter of the arrow that the function
    /// `giver` gives where it is written, `level` arrows deep: at the calls of
    /// what that function gives, in this file (`make()(1)`, or `made(1)` where
    /// `const made = make()`) and, by `key`, in the others. Nothing while one of
    /// them has no type.
    pub(crate) fn given_sites(
        &mut self,
        (giver, level): (usize, usize),
        place: usize,
        key: usize,
    ) -> Option<TypeId> {
        let facts = self.facts;
        let leads = (&facts.given, &facts.returned, &facts.promised);
        // Every call of a name, and every call of what such a call gives, that
        // leads to the function so many calls away.
        let mut calls: Vec<NodeRef<'_>> = Vec::new();
        for (name, called) in self.called.iter() {
            for call in called {
                let mut call = *call;
                for depth in 0..=DEPTH {
                    let lead = Lead {
                        name: *name,
                        depth,
                        waited: 0,
                    };
                    let ends = reached(leads, lead);
                    let there = |(end, _): &(Lead, bool)| end.name == giver && end.depth == level;
                    calls.extend(ends.iter().any(there).then_some(call));
                    let outer = call.parent().filter(|o| o.kind() == NodeKind::CallExpr);
                    let outer = outer
                        .filter(|outer| nodes(*outer).next().map(NodeRef::id) == Some(call.id()));
                    let Some(outer) = outer else {
                        break;
                    };
                    call = outer;
                }
            }
        }
        let external = facts.external_sites.get(&key);
        let mut told: Vec<TypeId> = external.into_iter().flatten().map(|site| site.ty).collect();
        for call in calls {
            let children: Vec<Element<'_>> = call.children().collect();
            let passed = arguments(&children);
            if let Some(argument) = passed.get(place).filter(|_| !passed.iter().any(is_spread)) {
                let ty = self.type_of(*argument)?;
                told.push(self.loosened(ty));
            }
        }
        (!told.is_empty()).then(|| self.types.union(told))
    }

    /// What `function` is passed for each parameter that is a pattern of the
    /// arrows it gives where they are written: by what stands for the parameter.
    pub(crate) fn arrow_patterns(&mut self, function: &Declared<'_>) -> Vec<(usize, TypeId)> {
        let first = self.bindings.declarations.len();
        let mut typed = Vec::new();
        for level in 1..=DEPTH {
            let Some(listed) = self.facts.arrows.get(&(function.name, level)) else {
                break;
            };
            let slots = listed.iter().enumerate();
            // What stands for a pattern is past the declarations.
            let slots = slots.map(|(place, key)| (place, key.unwrap_or_default()));
            let slots: Vec<(usize, usize)> = slots.filter(|(_, key)| *key >= first).collect();
            for (place, slot) in slots {
                let ty = self.given_sites((function.name, level), place, slot);
                typed.extend(ty.map(|ty| (slot, ty)));
            }
        }
        typed
    }

    /// The type of a parameter by how the body uses it, when that says more than the
    /// calls do: its type, whether it is complete, and whether nothing at all says
    /// what it is. Opaque, it is what the functions it is passed to take, or a type
    /// parameter; read by place only, an array of a type parameter; ordered only and
    /// never passed, a number, bigint or string. Else what the calls pass.
    fn generalized(
        &mut self,
        function: &Declared<'_>,
        parameter: &Parameter<'_>,
        variable: VarId,
        from_calls: (Option<TypeId>, bool),
        uncalled: bool,
    ) -> (Option<TypeId>, bool, Says) {
        let calls = (from_calls.0, from_calls.1, Says::Typed);
        // A pattern is what is passed for it: its names are read, not it.
        let Some(declaration) = parameter.declaration else {
            return calls;
        };
        let uses = uses_in(self, function.node, declaration);
        if parameter.rest || parameter.default.is_some() || self.escapes(function.node, &uses) {
            return calls;
        }
        if uses.opaque() {
            // Not until the functions it is passed to say what they take.
            let Some(pins) = self.pinned(declaration, &uses) else {
                return (None, false, Says::Typed);
            };
            return match (pins.is_empty(), uncalled && !function.exported) {
                (false, _) => {
                    let pinned = self.types.union(pins);
                    let (ty, says) = self.passed_on(pinned, variable);
                    (Some(ty), true, says)
                }
                (true, true) => (None, true, Says::Nothing),
                (true, false) if function.generalizes => {
                    let variable = self.types.intern(Type::Var(variable));
                    (Some(variable), true, Says::Typed)
                }
                (true, false) => calls,
            };
        }
        // Only called, and what it gives only passed on: a function that may give
        // anything, which each call of this one says.
        if let Some(given) = uses.only_called().filter(|_| function.generalizes) {
            let of = (function.node, declaration);
            match self.called_as(of, (&uses.called, given), variable) {
                Called::As(ty) => return (Some(ty), true, Says::Called),
                Called::NotYet => return (None, false, Says::Typed),
                Called::Otherwise => {}
            }
        }
        if function.generalizes && uses.indexed && !uses.is_ordered() && !uses.constrained {
            let element = self.types.intern(Type::Var(variable));
            let array = Type::Array {
                element,
                mutated: false,
            };
            return (Some(self.types.intern(array)), true, Says::Typed);
        }
        if uncalled && uses.is_ordered() && !uses.indexed && !uses.constrained {
            let (ty, any) = self.ordered_as(&uses);
            let says = if any { Says::AnyOrder } else { Says::Typed };
            return (Some(ty), true, says);
        }
        calls
    }

    /// What a parameter is that is what the functions it is passed to take, `pinned`:
    /// that, or, when that is a function that may give anything, such a function
    /// of this one, which gives the type variable `variable`.
    fn passed_on(&mut self, pinned: TypeId, variable: VarId) -> (TypeId, Says) {
        let mut variables = Vec::new();
        self.variables(pinned, &mut variables);
        let says = if variables.is_empty() {
            Says::Pinned
        } else {
            Says::Called
        };
        // Its one type variable is this function's own; with more, they stay as
        // the function it is passed to names them.
        let own = self.types.intern(Type::Var(variable));
        let alone = variables.len() == 1;
        let renamed = variables.into_iter().filter(|_| alone);
        let bound: BTreeMap<VarId, TypeId> = renamed.map(|only| (only, own)).collect();
        (self.substituted(pinned, &bound), says)
    }

    /// The type of a function whose parameters and return are known, and how many
    /// arguments it takes: at least those without a default, at most all, or any
    /// number with a rest.
    pub(crate) fn signature(
        &mut self,
        function: &Declared<'_>,
        known: &Facts,
        calls: &[Call<'_>],
    ) -> (Option<TypeId>, (usize, Option<usize>)) {
        let plain = || {
            function
                .parameters
                .iter()
                .filter(|parameter| !parameter.rest)
        };
        let required = plain()
            .take_while(|parameter| parameter.default.is_none())
            .count();
        let has_rest = function.parameters.iter().any(|parameter| parameter.rest);
        let arity = (required, (!has_rest).then(|| plain().count()));
        let returns = known.returns.get(&function.name).copied();
        let mut of = |parameter: &Parameter<'_>| {
            let key = parameter.key();
            let ty = key.and_then(|key| known.declarations.get(&key).copied())?;
            // A call that passes an arrow of no type yet says nothing here.
            let members = self.members_of(ty);
            let whole: Vec<TypeId> = members
                .into_iter()
                .filter(|member| !self.holds_untold(*member))
                .collect();
            (!whole.is_empty()).then(|| self.types.union(whole))
        };
        let mut params = Vec::new();
        for (place, parameter) in plain().enumerate() {
            let Some(ty) = of(parameter) else {
                return (None, arity);
            };
            // Optional: it has a default, and some call leaves it out.
            let omitted = calls
                .iter()
                .any(|call| call.callee == function.name && call.passed.len() <= place);
            params.push(Param {
                ty,
                optional: parameter.default.is_some() && omitted,
            });
        }
        let rest = function.parameters.iter().find(|parameter| parameter.rest);
        let rest_element = rest.map(|rest| {
            let declaration = rest.declaration;
            declaration.and_then(|declaration| known.rest.get(&declaration).copied())
        });
        // Its type parameters: the type variables of its parameters that are not
        // those of its class.
        let mut type_params = Vec::new();
        for param in &params {
            self.variables(param.ty, &mut type_params);
        }
        let shape = function.class.and_then(|class| known.classes.get(&class));
        type_params.retain(|param| !shape.is_some_and(|shape| shape.params.contains(param)));
        let ty = returns
            .filter(|_| rest_element != Some(None))
            .map(|returns| {
                self.types.intern(Type::Function(Function {
                    type_params,
                    params,
                    rest: rest_element.flatten(),
                    returns,
                }))
            });
        (ty, arity)
    }

    /// A function passed where `function` takes one it calls is to take no more
    /// than it is given there (E136): it may take less, as any callback may.
    fn called_rule(
        &mut self,
        first: bool,
        declaration: Option<usize>,
        function: &Function,
        passed: &[Element<'_>],
    ) {
        let parameters =
            declaration.and_then(|declaration| self.facts.parameters.get(&declaration));
        let parameters = parameters.cloned().unwrap_or_default();
        let each = parameters.iter().zip(&function.params).zip(passed);
        for ((parameter, param), argument) in each {
            let called = parameter.is_some_and(|parameter| self.facts.called.contains(&parameter));
            let taken = self.types.function(param.ty).filter(|_| called);
            let taken = taken.map(|taken| taken.params.len());
            let given = self.type_of(*argument);
            let needed = given
                .and_then(|given| self.types.function(given))
                .map(|given| {
                    let required = given.params.iter().take_while(|param| !param.optional);
                    required.count()
                });
            let short = taken.zip(needed).filter(|(taken, needed)| needed > taken);
            if let Some((taken, needed)) = short {
                let name = self.source.slice(&element_span_of(argument));
                let message = format!(
                    "`{}` takes {needed} argument(s) and is passed {taken} (SPEC.md §4.4)",
                    name.unwrap_or_default()
                );
                self.report(first, Code::E136, element_span_of(argument), message);
            }
        }
    }

    /// What is passed for a parameter that is what another function takes is to be
    /// that (E138): the calls do not say what such a parameter is.
    fn fitted(
        &mut self,
        first: bool,
        name: &str,
        declaration: Option<usize>,
        passed: &[Element<'_>],
    ) {
        let parameters =
            declaration.and_then(|declaration| self.facts.parameters.get(&declaration));
        let parameters = parameters.cloned().unwrap_or_default();
        for (parameter, argument) in parameters.iter().zip(passed) {
            let pinned = parameter.filter(|parameter| self.facts.pinned.contains(parameter));
            let taken = pinned.and_then(|pinned| self.facts.declarations.get(&pinned).copied());
            let given = self.type_of(*argument).map(|ty| self.loosened(ty));
            let unfit = taken
                .zip(given)
                .filter(|&(taken, given)| !self.assignable(given, taken));
            if let Some((taken, given)) = unfit {
                let message = format!(
                    "a `{}` is passed where `{name}` takes a `{}` (SPEC.md §4.4)",
                    self.print_type(given),
                    self.print_type(taken)
                );
                self.report(first, Code::E138, element_span_of(argument), message);
            }
        }
    }

    /// Judges what a call calls as a class or as none: `new` on what is no class, a
    /// class called without `new` (E139). Whether the call has no type for that, or
    /// for making what has no type yet.
    fn misused(
        &mut self,
        first: bool,
        made: bool,
        callee: &Element<'_>,
        callee_type: Option<TypeId>,
        declaration: Option<usize>,
    ) -> bool {
        let at = element_span_of(callee);
        let name = self.source.slice(&at).unwrap_or_default();
        let kind = declaration.map(|declaration| self.bindings.declarations[declaration].kind);
        let is_class =
            declaration.is_some_and(|declaration| self.facts.class_of.contains_key(&declaration));
        // A class is made, or what holds one: a function that gives an instance. A
        // function declared is no class, whatever it gives.
        let holds = callee_type.is_some_and(|ty| self.is_class(ty));
        let no_class = kind == Some(DeclKind::Function) || (callee_type.is_some() && !holds);
        if made && no_class {
            let message = format!("`new` on `{name}`, which is no class (SPEC.md §4.4)");
            self.report(first, Code::E139, at, message);
        }
        if !made && is_class {
            let message = format!(
                "`{name}` is a class, and is called: an instance is made with `new` (SPEC.md §4.5)"
            );
            self.report(first, Code::E139, at, message);
        }
        if made {
            no_class || callee_type.is_none()
        } else {
            is_class
        }
    }

    /// The type of a call, and what is wrong with it: a callee that is no function
    /// (E139), a count of arguments it does not take (E136), an argument it does
    /// not take (E138).
    pub(crate) fn call(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) -> Option<TypeId> {
        let first = self.first_time(node);
        let passed = arguments(children);
        // What is called comes first, or after `new`.
        let made = node.kind() == NodeKind::NewExpr;
        let callee = children.get(usize::from(made)).copied();
        let callee = callee.unwrap_or(children[0]);
        let name = self
            .source
            .slice(&element_span_of(&callee))
            .unwrap_or_default()
            .to_owned();
        let declaration = match callee {
            Element::Token(name) => self.references.get(&name.token().span.byte_start).copied(),
            Element::Node(_) => None,
        };
        let declaration = declaration.and_then(|at| self.bindings.references[at].declaration);
        let callee_type = self.called_type(&callee);
        let members = callee_type
            .map(|ty| self.members_of(ty))
            .unwrap_or_default();
        let functions: Vec<Function> = members
            .iter()
            .filter_map(|&member| match self.types.get(member) {
                Type::Function(function) => Some(function.clone()),
                _ => None,
            })
            .collect();
        let kind = declaration.map(|declaration| self.bindings.declarations[declaration].kind);
        if self.misused(first, made, &callee, callee_type, declaration) {
            return None;
        }
        if let Some(ty) = callee_type.filter(|_| functions.len() < members.len()) {
            let message = format!(
                "`{name}` is called, and is a `{}`: only a function is called (SPEC.md §4.4)",
                self.print_type(ty)
            );
            self.report(first, Code::E139, element_span_of(&callee), message);
            return None;
        }
        // How many arguments it takes: as it is declared, or as its type says.
        let declared =
            declaration.and_then(|declaration| self.facts.arity.get(&declaration).copied());
        // A parameter is each function passed for it: one of them may take less
        // than the parameter is given (a callback need not name all it is passed).
        let callback = kind == Some(DeclKind::Param);
        let by_type = functions
            .first()
            .filter(|_| functions.len() == 1)
            .map(|function| {
                let required = function
                    .params
                    .iter()
                    .take_while(|param| !param.optional)
                    .count();
                let most = function.rest.is_none().then_some(function.params.len());
                (required, most.filter(|_| !callback))
            });
        let spread = passed.iter().any(is_spread);
        if let Some((least, most)) = declared.or(by_type).filter(|_| !spread) {
            let count = passed.len();
            if count < least || most.is_some_and(|most| count > most) {
                let takes = match most {
                    Some(most) if most == least => format!("{least}"),
                    Some(most) => format!("{least} to {most}"),
                    None => format!("{least} or more"),
                };
                let message = format!(
                    "`{name}` takes {takes} argument(s) and is passed {count} (SPEC.md §4.4)"
                );
                self.report(first, Code::E136, node.span(), message);
            }
        }
        self.fitted(first, &name, declaration.filter(|_| !spread), &passed);
        if let [function] = functions.as_slice() {
            if !spread {
                self.taken_rule(first, &callee, function, &passed);
                self.called_rule(first, declaration, function, &passed);
            }
        }
        // A generic function gives what it returns for what this call passes.
        if functions
            .iter()
            .any(|function| !function.type_params.is_empty())
        {
            let given: Vec<Option<TypeId>> = passed
                .iter()
                .map(|argument| self.type_of(*argument))
                .collect();
            let each: Option<Vec<TypeId>> = functions
                .iter()
                .map(|function| self.instantiated(function, &given))
                .collect();
            let each = each.filter(|_| !spread);
            return each.map(|each| self.types.union(each));
        }
        let returned =
            declaration.and_then(|declaration| self.facts.returns.get(&declaration).copied());
        returned.or_else(|| {
            let returns: Vec<TypeId> = functions.iter().map(|function| function.returns).collect();
            (!returns.is_empty()).then(|| self.types.union(returns))
        })
    }

    /// E111 for a function that returns a value on some paths and nothing on others:
    /// at the `return` without a value, or at the first one with a value when the
    /// body may run off its end.
    pub(crate) fn mixed_returns(&mut self, function: NodeRef<'_>) {
        let body = nodes(function)
            .last()
            .filter(|body| body.kind() == NodeKind::Block);
        let Some(body) = body.filter(|_| is_function(function)) else {
            return;
        };
        let first = self.first_time(body);
        let returns = returns_of(body);
        let valued = returns.iter().find(|(_, value)| value.is_some());
        let bare = returns.iter().find(|(_, value)| value.is_none());
        let at = match (valued, bare) {
            (Some(_), Some((bare, _))) => Some(bare.span()),
            (Some((valued, _)), None) if !self.ends(body) => Some(valued.span()),
            _ => None,
        };
        if let Some(at) = at {
            let message = "this function returns a value on some paths and nothing on others: return a value on every path, or on none (SPEC.md §4.3)";
            self.report(first, Code::E111, at, message.to_owned());
        }
    }
}
