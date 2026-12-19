//! The types of literal and primitive expressions (SPEC.md §3.1, §4.1).

use crate::classes::{member_sites, MemberSite};
use crate::functions::{Passed, Site};
use crate::generics::KeptUses;
use crate::narrowing::{Narrowing, Read};
use crate::primitives::is_primitive_static;
use crate::promises::consumes;
use crate::tables::ByClass;
use crate::typed_arrays::ambient_class;
use sjs_bind::Bindings;
use sjs_diag::{Code, Diagnostic, Diagnostics, SourceFile, Span};
use sjs_syntax::{Element, Keyword, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind};
use sjs_types::{ClassId, Integer, Literal, Number, Printer, Property, Type, TypeId, Types, VarId};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

/// A table that is shared until it is written: a copy of it costs nothing, and the
/// first change to a copy makes that copy its own. The tables of the classes are
/// copied for every round of inference and changed by few.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shared<T>(Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<K: Ord + Clone, V: Clone> Shared<BTreeMap<K, V>> {
    /// Adds a table to this one. A table that holds nothing yet becomes the other
    /// without a copy: the two are one until either is written.
    pub(crate) fn join(&mut self, other: &Self) {
        if self.0.is_empty() {
            self.0 = Arc::clone(&other.0);
        } else {
            let entries = other.0.iter();
            Arc::make_mut(&mut self.0)
                .extend(entries.map(|(key, value)| (key.clone(), value.clone())));
        }
    }

    /// Whether the two are one table: nothing was copied to make either.
    #[must_use]
    pub fn is_one_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

/// What a class is taken to have beyond the members it is known to declare.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Others {
    /// Nothing: a key it does not declare is missing (E137).
    #[default]
    Missing,
    /// Nothing the language keeps: a key it does not declare is removed (E133).
    Removed,
    /// What is not known here: a key it does not declare is not judged.
    Unseen,
}

/// What is known of a class beyond its fields and the names of its methods.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassFacts {
    /// The names of the members it declares itself, typed yet or not.
    pub declared: BTreeSet<String>,
    /// The types of its methods, by name.
    pub signatures: BTreeMap<String, TypeId>,
    /// What each of its getters gives, when that is known.
    pub getters: BTreeMap<String, Option<TypeId>>,
    /// What each of its setters takes, when that is known.
    pub setters: BTreeMap<String, Option<TypeId>>,
    /// Its type parameters.
    pub params: Vec<VarId>,
    /// What the class it extends is given for its type parameters, in terms of the
    /// class's own; `None` when that cannot be told.
    pub base_arguments: Option<Vec<TypeId>>,
    /// The type of its constructor, which is the type of the class as a value.
    pub constructor: Option<TypeId>,
    /// What its `then` method passes on, when it has one: what an `await` of an
    /// instance gives.
    pub resolves: Option<TypeId>,
    /// The members the language removes from it: a read of one is E133.
    pub removed: BTreeSet<String>,
    /// The fields that are read and never assigned: an assignment to one is E133.
    pub unwritten: BTreeSet<String>,
    /// What it is taken to have beyond what it declares.
    pub others: Others,
}

/// What is known of a file's names before its expressions are typed. Later passes
/// fill it in; an empty one knows nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// The type of a declaration, by its index in [`Bindings::declarations`].
    pub declarations: BTreeMap<usize, TypeId>,
    /// What the `toString()` of a class returns, for the classes that have one.
    pub to_string: Shared<BTreeMap<ClassId, TypeId>>,
    /// The types of the public fields of a class, by name.
    pub fields: ByClass<Arc<BTreeMap<String, TypeId>>>,
    /// The names of the methods and accessors' functions of a class: members that are
    /// called, not read.
    pub methods: ByClass<Arc<BTreeSet<String>>>,
    /// The class a class extends.
    pub superclass: ByClass<ClassId>,
    /// The declarations whose value the program mutates. Given to
    /// [`crate::infer_bindings`], the ones mutated from other files; returned by it,
    /// all of them.
    pub mutated: BTreeSet<usize>,
    /// The declarations something is put into: `push`, `set`, `add`, `name[i] = v`.
    pub filled: BTreeSet<usize>,
    /// What each function declared by name returns, by the declaration of its name.
    pub returns: BTreeMap<usize, TypeId>,
    /// How many arguments each function declared by name takes: at least, and at
    /// most unless it has a rest.
    pub arity: BTreeMap<usize, (usize, Option<usize>)>,
    /// The parameters of each function declared by name, in order: the declaration
    /// of each that is a plain name.
    pub parameters: BTreeMap<usize, Vec<Option<usize>>>,
    /// What stands for each parameter that is a pattern (`({ a, b }) => …`), by
    /// its function and its place: an index past the last declaration, which its
    /// type and its call sites are kept by as those of a name are by its
    /// declaration.
    pub patterned: BTreeMap<(usize, usize), usize>,
    /// The function each function declared by name gives, when all it returns is
    /// one function the file declares by name: a call of what it gives is a call
    /// of that one, wherever it is written.
    pub returned: crate::functions::Returned,
    /// The names that are what a call gives: each with the names it is given a
    /// call of, and how many calls away from each the value is.
    pub given: crate::functions::Given,
    /// The parameters of the arrow each function gives where it is written
    /// (`() => (x) => …`), when all it returns is that one arrow: the
    /// declaration of each that is a plain name. A call of what the function
    /// gives is a call site of these, when the arrow's own body cannot say what
    /// they are.
    pub arrows: crate::functions::Arrows,
    /// The functions that are `async`: what one gives is had by waiting for it.
    pub promised: BTreeSet<usize>,
    /// What a function passes to each function it takes by a key of a parameter
    /// that is a pattern, when it calls it: by the function, how many calls away
    /// from it the one that takes the pattern is (none in the file that declares
    /// it), the place of the parameter and the key; for each place of such a
    /// call, what is passed there. An arrow written for that key in a call of
    /// the function takes its parameters from this when its body cannot say.
    pub asked: BTreeMap<(usize, usize, usize, String), Vec<TypeId>>,
    /// The type of the elements of each rest parameter, by its declaration.
    pub rest: BTreeMap<usize, TypeId>,
    /// The call sites of each parameter, by its declaration: those of this file and
    /// those of [`Facts::external_sites`].
    pub sites: BTreeMap<usize, Arc<Vec<Site>>>,
    /// Given to [`crate::infer_bindings`]: the call sites of this file's parameters
    /// in other files.
    pub external_sites: BTreeMap<usize, Vec<Site>>,
    /// The arguments this file passes to functions it imports.
    pub passed: Vec<Passed>,
    /// The parameters nothing says anything of (E112): the body treats each
    /// opaquely, nothing calls its function, and the function is not exported.
    pub unconstrained: BTreeSet<usize>,
    /// The parameters that are a number, a bigint or a string for being ordered,
    /// with no call to say which.
    pub ordered: BTreeSet<usize>,
    /// The parameters that are what the functions they are passed to take.
    pub pinned: BTreeSet<usize>,
    /// The parameters that are functions for being only called: what each takes is
    /// what it is passed, and says nothing of that.
    pub called: BTreeSet<usize>,
    /// The names of the classes, for findings.
    pub class_names: ByClass<String>,
    /// The class each declaration names: a class, or an import of one. The class
    /// after it is its static side, which holds its static members.
    pub class_of: BTreeMap<usize, ClassId>,
    /// What is known of each class beyond its fields and the names of its methods.
    pub classes: ByClass<Arc<ClassFacts>>,
    /// The types of the globals of the ambient library that are no class: its
    /// functions and its namespaces, by name.
    pub globals: Shared<BTreeMap<String, TypeId>>,
}

/// What a file is to its typers before anything is typed: its names, its calls and
/// its conditions, read off the text. It is the same for every typer of the file,
/// and a file that is typed many times over is read once.
pub struct Prepared<'a> {
    source: &'a SourceFile,
    path: Arc<str>,
    tree: &'a SyntaxTree,
    uses: KeptUses,
    bindings: &'a Bindings,
    references: Rc<BTreeMap<usize, usize>>,
    json: Rc<BTreeSet<usize>>,
    called: Rc<BTreeMap<usize, Vec<NodeRef<'a>>>>,
    consumed: Rc<BTreeSet<usize>>,
    member_sites: Rc<Vec<MemberSite<'a>>>,
    pattern_keys: Rc<OnceCell<Vec<Option<BTreeSet<String>>>>>,
    read: Rc<Read<'a>>,
}

/// What a member access reads from, by where the access begins and ends: its
/// type and whether a `?.` before it may have found nothing, when it has a type.
pub(crate) type Reached = ((usize, usize), Option<(TypeId, bool)>);

/// Types the expressions of one file.
pub struct Typer<'a> {
    pub(crate) source: &'a SourceFile,
    /// The path of the file, as each call site in it is told by.
    pub(crate) path: Arc<str>,
    /// The tree of the file.
    pub(crate) tree: &'a SyntaxTree,
    /// How the functions of the file use their parameters, as far as was asked.
    pub(crate) uses: KeptUses,
    pub(crate) bindings: &'a Bindings,
    pub(crate) facts: &'a Facts,
    pub(crate) types: &'a mut Types,
    /// The reference each name is, by where the name begins.
    pub(crate) references: Rc<BTreeMap<usize, usize>>,
    /// The declarations that are default imports: the one such form is a JSON module.
    json: Rc<BTreeSet<usize>>,
    /// The expressions already judged, by where each begins and ends.
    pub(crate) judged: BTreeSet<(usize, usize)>,
    /// What the callee of each call being typed reads from, by where the callee
    /// begins and ends: the innermost call last.
    pub(crate) reached: Vec<Reached>,
    /// The types of the parameters of the arrows typed as values, by declaration.
    pub(crate) locals: BTreeMap<usize, TypeId>,
    /// Those of them that are a number, a bigint or a string for being ordered.
    pub(crate) loose: BTreeSet<usize>,
    /// The calls of each declaration by name.
    pub(crate) called: Rc<BTreeMap<usize, Vec<NodeRef<'a>>>>,
    /// The declarations used somewhere as a promise is: awaited, returned, passed on
    /// or stored.
    pub(crate) consumed: Rc<BTreeSet<usize>>,
    /// Where a method may be called or a setter assigned to: each call and each
    /// assignment whose target is a member.
    pub(crate) member_sites: Rc<Vec<MemberSite<'a>>>,
    /// The keys each parameter that is a pattern takes, in the order of the text:
    /// read when first asked for ([`crate::functions::pattern_keys`]).
    pub(crate) pattern_keys: Rc<OnceCell<Vec<Option<BTreeSet<String>>>>>,
    /// Whether an object literal is being typed as a call site has it: an arrow
    /// in it that has no type yet is `never`, so that the rest is told
    /// ([`Typer::site_type`]).
    partly: bool,
    /// The arrows typed as values, by where each begins: `None` for one that has no
    /// type, or that is being typed.
    pub(crate) arrows: BTreeMap<usize, Option<TypeId>>,
    /// Where the parameters that are typed by what their arrow is expected to be
    /// take their types from, by declaration: each place, with a note.
    pub(crate) origins: BTreeMap<usize, Vec<(Span, String)>>,
    /// What the conditions of the file tell of its names, and where.
    pub(crate) narrowing: Narrowing<'a>,
    /// The uses of an `unknown` refused (E138).
    pub(crate) open: Vec<crate::boundary::Opened>,
    diagnostics: Diagnostics,
}

/// What stands for the type of an arrow that has none yet, in what a call site
/// is told as ([`Typer::site_type`]): a type variable no function makes.
pub(crate) const UNTOLD: sjs_types::VarId = sjs_types::VarId(u32::MAX);

pub(crate) fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

fn element_span(element: &Element<'_>) -> Span {
    match element {
        Element::Node(node) => node.span(),
        Element::Token(token) => token.token().span,
    }
}

pub(crate) fn element_span_of(element: &Element<'_>) -> Span {
    element_span(element)
}

pub(crate) fn punct(element: Option<&Element<'_>>) -> Option<Punct> {
    match element {
        Some(Element::Token(token)) => match token.token().kind {
            TokenKind::Punct(punct) => Some(punct),
            _ => None,
        },
        _ => None,
    }
}

impl<'a> Prepared<'a> {
    /// Reads the file `source`, whose names `bindings` resolved.
    #[must_use]
    pub fn new(source: &'a SourceFile, tree: &'a SyntaxTree, bindings: &'a Bindings) -> Self {
        let references = bindings.references.iter().enumerate();
        let references: BTreeMap<usize, usize> = references
            .map(|(at, reference)| (reference.span.byte_start, at))
            .collect();
        let mut calls: BTreeMap<usize, Vec<NodeRef<'a>>> = BTreeMap::new();
        let mut consumed = BTreeSet::new();
        let mut pending = vec![tree.root()];
        while let Some(node) = pending.pop() {
            pending.extend(nodes(node));
            for (at, child) in node.children().enumerate() {
                let reference = match child {
                    Element::Token(name) => references.get(&name.token().span.byte_start),
                    Element::Node(_) => None,
                };
                let named = reference.and_then(|&at| bindings.references[at].declaration);
                consumed.extend(named.filter(|_| consumes(node, at)));
            }
            let name = match node.children().next() {
                Some(Element::Token(name)) if node.kind() == NodeKind::CallExpr => {
                    references.get(&name.token().span.byte_start)
                }
                _ => None,
            };
            let named = name.and_then(|&at| bindings.references[at].declaration);
            if let Some(named) = named {
                calls.entry(named).or_default().push(node);
            }
        }
        let imports = nodes(tree.root()).filter(|node| node.kind() == NodeKind::ImportDecl);
        let defaults = imports
            .flat_map(nodes)
            .filter(|clause| clause.kind() == NodeKind::DefaultImport);
        let starts: BTreeSet<usize> = defaults.map(|clause| clause.span().byte_start).collect();
        let declarations = bindings.declarations.iter().enumerate();
        let read = Read::new(source, tree, bindings, &references);
        Self {
            source,
            path: Arc::from(source.path()),
            tree,
            uses: Rc::new(RefCell::new(BTreeMap::new())),
            bindings,
            json: Rc::new(
                declarations
                    .filter(|(_, declaration)| starts.contains(&declaration.span.byte_start))
                    .map(|(at, _)| at)
                    .collect(),
            ),
            references: Rc::new(references),
            called: Rc::new(calls),
            consumed: Rc::new(consumed),
            member_sites: Rc::new(member_sites(tree.root())),
            pattern_keys: Rc::new(OnceCell::new()),
            read: Rc::new(read),
        }
    }
}

impl<'a> Prepared<'a> {
    /// Where a method may be called or a setter assigned to, in the file.
    pub(crate) fn member_sites(&self) -> &[MemberSite<'a>] {
        &self.member_sites
    }
}

impl<'a> Typer<'a> {
    /// A typer of the file `source`, whose names `bindings` resolved.
    pub fn new(
        source: &'a SourceFile,
        tree: &'a SyntaxTree,
        bindings: &'a Bindings,
        facts: &'a Facts,
        types: &'a mut Types,
    ) -> Self {
        Self::prepared(&Prepared::new(source, tree, bindings), facts, types)
    }

    /// A typer of a file that was read already.
    #[must_use]
    pub fn prepared(prepared: &Prepared<'a>, facts: &'a Facts, types: &'a mut Types) -> Self {
        Self {
            source: prepared.source,
            path: Arc::clone(&prepared.path),
            tree: prepared.tree,
            uses: Rc::clone(&prepared.uses),
            bindings: prepared.bindings,
            facts,
            types,
            references: Rc::clone(&prepared.references),
            json: Rc::clone(&prepared.json),
            judged: BTreeSet::new(),
            reached: Vec::new(),
            locals: BTreeMap::new(),
            loose: BTreeSet::new(),
            called: Rc::clone(&prepared.called),
            consumed: Rc::clone(&prepared.consumed),
            member_sites: Rc::clone(&prepared.member_sites),
            pattern_keys: Rc::clone(&prepared.pattern_keys),
            partly: false,
            arrows: BTreeMap::new(),
            origins: BTreeMap::new(),
            narrowing: Narrowing::of(Rc::clone(&prepared.read)),
            open: Vec::new(),
            diagnostics: Diagnostics::new(),
        }
    }

    /// The types the typer interns in.
    pub(crate) fn types(&self) -> &Types {
        self.types
    }

    /// The types the typer interns in, to intern more.
    pub(crate) fn types_mut(&mut self) -> &mut Types {
        self.types
    }

    /// What typing found: E125 for each template filled with what is no text.
    #[must_use]
    pub fn finish(mut self) -> Diagnostics {
        // Of what is read from a caught value that may be anything, E131 is the one
        // finding: not also what the read of an `unknown` is.
        let caught = std::mem::take(&mut self.narrowing.caught);
        // Of a use of an `unknown`, E138 is the one finding: not also what the
        // operator, the read or the call says of it (SPEC.md §6.3).
        let open = std::mem::take(&mut self.open);
        let within = |span: &Span, range: &(usize, usize)| {
            range.0 <= span.byte_start && span.byte_end <= range.1
        };
        self.diagnostics.retain(|found| {
            let replaced = open.iter().any(|used| {
                let beside = used.beside.iter().any(|range| within(&found.span, range));
                within(&found.span, &used.around) && !beside
            });
            let read = caught.iter().any(|range| within(&found.span, range));
            found.code == Code::E131 || !(read || replaced)
        });
        for used in open {
            if !caught.iter().any(|range| within(&used.found.span, range)) {
                self.diagnostics.push(used.found);
            }
        }
        self.diagnostics
    }

    /// A type without its literals: each literal as its primitive.
    pub(crate) fn widened(&mut self, id: TypeId) -> TypeId {
        let members: Vec<TypeId> = match self.types.get(id) {
            Type::Union(members) => members.clone(),
            // One type alone needs no union made of it.
            Type::Literal(literal) => return literal.primitive(),
            _ => return id,
        };
        let widened: Vec<TypeId> = members
            .iter()
            .map(|&member| match self.types.get(member) {
                Type::Literal(literal) => literal.primitive(),
                _ => member,
            })
            .collect();
        self.types.union(widened)
    }

    /// The type of the name at `start`: of its declaration when that is known, of the
    /// global when it is one whose type is plain.
    fn name(&self, start: usize, text: &str) -> Option<TypeId> {
        let reference = self.references.get(&start);
        let declaration = reference.and_then(|&at| self.bindings.references[at].declaration);
        let local = declaration.and_then(|declaration| self.locals.get(&declaration).copied());
        match (declaration, text) {
            _ if local.is_some() => local,
            (Some(declaration), _) if self.json.contains(&declaration) => Some(TypeId::UNKNOWN),
            // What a `catch` binds may be anything at all (SPEC.md §3.6).
            (Some(declaration), _)
                if self.bindings.declarations[declaration].kind == sjs_bind::DeclKind::Catch =>
            {
                Some(TypeId::UNKNOWN)
            }
            (Some(declaration), _) => self.facts.declarations.get(&declaration).copied(),
            (None, "undefined") => Some(TypeId::UNDEFINED),
            (None, "NaN" | "Infinity") => Some(TypeId::NUMBER),
            // A class of the ambient library is its constructor, as any class is.
            (None, _) => {
                let global = reference.and_then(|_| self.facts.globals.get(text));
                let class = reference.and_then(|_| ambient_class(text));
                let shape = class.and_then(|class| self.facts.classes.get(&class));
                global
                    .copied()
                    .or(shape.and_then(|shape| shape.constructor))
            }
        }
    }

    /// The type of an expression, when it can be told yet; `None` for one a later pass
    /// types.
    pub fn type_of(&mut self, expression: Element<'_>) -> Option<TypeId> {
        match expression {
            Element::Node(node) => self.node(node),
            Element::Token(token) => {
                let span = token.token().span;
                match &token.token().kind {
                    // An integer past 2⁵³ is not the value the double holds.
                    TokenKind::Number(number) if number.exceeds_safe_integer => {
                        Some(TypeId::NUMBER)
                    }
                    TokenKind::Number(number) => Some(
                        self.types
                            .literal(Literal::Number(Number::new(number.value))),
                    ),
                    TokenKind::BigInt(digits) => Integer::parse(digits)
                        .map(|integer| self.types.literal(Literal::BigInt(integer))),
                    TokenKind::String(value) => {
                        Some(self.types.literal(Literal::String(value.to_string())))
                    }
                    TokenKind::Template(template) => Some(
                        self.types
                            .literal(Literal::String(template.cooked.to_string())),
                    ),
                    TokenKind::Bool(value) => Some(self.types.literal(Literal::Boolean(*value))),
                    TokenKind::Null => Some(TypeId::NULL),
                    TokenKind::Regex(regex) => Some(self.regex_type(regex)),
                    TokenKind::Keyword(Keyword::This) => {
                        let side = self.side_of(token.parent());
                        side.map(|side| self.instance(side))
                    }
                    TokenKind::Keyword(Keyword::Super) => self.base_of(token.parent()),
                    TokenKind::Ident => {
                        let text = self.source.slice(&span).unwrap_or_default();
                        // A parameter of an arrow is told when the arrow is typed.
                        if self.name(span.byte_start, text).is_none() {
                            let around =
                                std::iter::successors(Some(token.parent()), |n| n.parent());
                            let mut arrows = around.filter(|n| n.kind() == NodeKind::ArrowFunction);
                            if let Some(arrow) = arrows.next() {
                                self.arrow(arrow);
                            }
                        }
                        let declared = self.name(span.byte_start, text)?;
                        Some(self.narrowed(&expression, declared))
                    }
                    _ => None,
                }
            }
        }
    }

    fn node(&mut self, node: NodeRef<'_>) -> Option<TypeId> {
        let children: Vec<Element<'_>> = node.children().collect();
        match node.kind() {
            NodeKind::ParenExpr => {
                let inside = children.get(1).copied();
                inside.and_then(|inside| self.type_of(inside))
            }
            NodeKind::TemplateLit => {
                self.template(node.span().byte_start, &children);
                Some(TypeId::STRING)
            }
            NodeKind::UnaryExpr => self.unary(node, &children),
            NodeKind::BinaryExpr => self.binary(node, &children),
            NodeKind::CondExpr => self.conditional(node, &children),
            NodeKind::ObjectLit => self.object(node),
            NodeKind::ArrayLit => {
                let elements: Vec<Element<'_>> = children
                    .iter()
                    .copied()
                    .filter(|child| punct(Some(child)).is_none())
                    .collect();
                let mut types = Vec::new();
                for element in &elements {
                    let ty = match element {
                        // A spread holds what iterating what it spreads gives.
                        Element::Node(spread) if spread.kind() == NodeKind::SpreadElement => {
                            let spread = spread.children().last();
                            let spread = spread.and_then(|spread| self.type_of(spread))?;
                            self.item_of(spread, false)?
                        }
                        _ => self.type_of(*element)?,
                    };
                    types.push(ty);
                }
                let element = self.types.union(types);
                // An empty literal takes its type from what is put in it (E110).
                let element = (!elements.is_empty()).then_some(self.widened(element))?;
                Some(self.types.intern(Type::Array {
                    element,
                    mutated: false,
                }))
            }
            NodeKind::CallExpr => self.called(node, &children),
            NodeKind::ArrowFunction => self.arrow(node),
            NodeKind::NewExpr => match self.collection_made(&children) {
                Some(made) => Some(made),
                None => self.call(node, &children),
            },
            NodeKind::MemberExpr | NodeKind::IndexExpr => {
                if let Some(constant) = self.constant(node, &children) {
                    return Some(constant);
                }
                let (ty, short) = self.chain(node)?;
                // Past a `?.` that found nothing, the whole chain is `undefined`.
                Some(if short {
                    self.types.union([ty, TypeId::UNDEFINED])
                } else {
                    ty
                })
            }
            NodeKind::OptionalChain => {
                let inside = children.first().copied();
                inside.and_then(|inside| self.type_of(inside))
            }
            NodeKind::AwaitExpr => self.await_of(node, &children),
            _ => None,
        }
    }

    /// The type of a call: of a built-in by its name, of a method of a built-in
    /// value, or of what a name or an expression gives.
    fn called(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) -> Option<TypeId> {
        // A call of the test API, in a test file (SPEC.md §10.2).
        if let Some(tested) = self.tested(node, children) {
            return Some(tested);
        }
        // `JSON.parse(…)`, of the global `JSON`: anything at all.
        let callee = children.first().map(element_span);
        let text = callee
            .and_then(|span| self.source.slice(&span))
            .unwrap_or_default();
        let reference = callee.and_then(|span| self.references.get(&span.byte_start));
        let global =
            reference.is_some_and(|&at| self.bindings.references[at].declaration.is_none());
        match (global, text) {
            (true, name) if name.starts_with("Object.") => {
                self.object_call(&name["Object.".len()..], children)
            }
            (true, "Map.groupBy") => self.grouped(children),
            (true, name) if name.starts_with("Intl.") => self.intl_static(&name["Intl.".len()..]),
            (true, name) if self.typed_static(name).is_some() => self.typed_static(name),
            (true, name) if name.starts_with("Promise.") => {
                self.promise_call(&name["Promise.".len()..], node, children)
            }
            (true, name) if name.starts_with("Array.") => {
                self.array_static(&name["Array.".len()..], children)
            }
            (true, "Iterator.from") => {
                let argument = children.get(2).copied().filter(|_| children.len() == 4);
                let argument = argument.and_then(|argument| self.type_of(argument));
                let item = argument.and_then(|iterable| self.item_of(iterable, false))?;
                // What is taken out of a tuple is no literal any more.
                let item = self.widened(item);
                Some(self.iterator(item, false))
            }
            (true, name) if is_primitive_static(name) => {
                self.primitive_static(name, node, children)
            }
            _ => {
                // A method is told apart by what it is a method of, which is
                // asked for each kind of method there is: it is typed once.
                let open = self.reached.len();
                if let Element::Node(target) = children[0] {
                    if matches!(target.kind(), NodeKind::MemberExpr) {
                        let span = target.span();
                        let reached = self.reach(target);
                        self.reached
                            .push(((span.byte_start, span.byte_end), reached));
                    }
                }
                let ty = self.method_or_function(node, children);
                self.reached.truncate(open);
                ty
            }
        }
    }

    /// The type of a call of a method of the language's own, or of any other
    /// function.
    fn method_or_function(
        &mut self,
        node: NodeRef<'_>,
        children: &[Element<'_>],
    ) -> Option<TypeId> {
        if let Some(helped) = self.helped(&children[0]) {
            return self.helper_call(&helped, children);
        }
        if let Some(spoken) = self.spoken(&children[0]) {
            return self.spoken_call(&spoken);
        }
        if let Some(keyed) = self.keyed(&children[0]) {
            return self.keyed_call(&keyed, node, children);
        }
        if let Some(found) = self.exec_call(&children[0]) {
            return Some(found);
        }
        match self.listed(&children[0]) {
            Some(listed) => self.array_call(&listed, node, children),
            None => self.call(node, children),
        }
    }

    /// The type of an arithmetic operation on two types: `number` for numbers (an
    /// `int32` may leave its range), `bigint` for bigints, and for `+` on strings
    /// `string`; `None` for operands the checker judges.
    pub(crate) fn arithmetic(&mut self, plus: bool, left: TypeId, right: TypeId) -> Option<TypeId> {
        let (left, right) = (self.widened(left), self.widened(right));
        let within =
            |sides: [TypeId; 2], kinds: &[TypeId]| sides.iter().all(|side| kinds.contains(side));
        let sides = [left, right];
        if within(sides, &[TypeId::NUMBER, TypeId::INT32]) {
            Some(TypeId::NUMBER)
        } else if within(sides, &[TypeId::BIGINT]) {
            Some(TypeId::BIGINT)
        } else {
            (plus && within(sides, &[TypeId::STRING])).then_some(TypeId::STRING)
        }
    }

    /// Whether this is the first time `node` is judged: its findings are made once.
    pub(crate) fn first_time(&mut self, node: NodeRef<'_>) -> bool {
        let span = node.span();
        self.judged.insert((span.byte_start, span.byte_end))
    }

    /// Pushes a finding, when it is the first time its expression is typed.
    pub(crate) fn report(&mut self, first: bool, code: Code, span: Span, message: String) {
        if first {
            let found = Diagnostic::new(code, self.source.path(), span, message);
            self.diagnostics.push(found);
        }
    }

    /// Notes each name `node` uses of which nothing is left: one that is read where
    /// every value it may be has been told apart and dealt with.
    fn spent_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        for child in children {
            let Element::Token(name) = child else {
                continue;
            };
            let span = name.token().span;
            let reference = self.references.get(&span.byte_start);
            let read = reference.filter(|&&at| !self.bindings.references[at].write);
            let text = self.source.slice(&span).unwrap_or_default();
            let declared = read.and_then(|_| self.name(span.byte_start, text));
            let Some(declared) = declared.filter(|&declared| declared != TypeId::NEVER) else {
                continue;
            };
            if self.narrowed(child, declared) == TypeId::NEVER {
                // The block it is in: what is not reached there is one finding.
                let mut around = std::iter::successors(Some(node), |node| node.parent());
                let block =
                    around.find(|node| matches!(node.kind(), NodeKind::Block | NodeKind::Module));
                let block = block.map_or(span, NodeRef::span);
                self.narrowing
                    .spent
                    .push(((block.byte_start, block.byte_end), span));
            }
        }
    }

    /// E117 for the first use, in each block, of a name nothing is left of.
    fn spent_report(&mut self) {
        let mut spent = std::mem::take(&mut self.narrowing.spent);
        spent.sort_by_key(|(_, span)| span.byte_start);
        let mut blocks = BTreeSet::new();
        for (block, span) in spent {
            if blocks.insert(block) {
                let message = format!(
                    "`{}` is never reached here: every value it may be has been dealt with (SPEC.md §3.5)",
                    self.source.slice(&span).unwrap_or_default()
                );
                self.report(true, Code::E117, span, message);
            }
        }
    }

    /// Pushes a finding made elsewhere.
    pub(crate) fn push(&mut self, found: Diagnostic) {
        self.diagnostics.push(found);
    }

    /// Pushes a finding with related locations in this file.
    pub(crate) fn report_related(
        &mut self,
        code: Code,
        span: Span,
        message: String,
        related: &[(Span, String)],
    ) {
        let mut found = Diagnostic::new(code, self.source.path(), span, message);
        for (span, note) in related {
            found = found.with_related(self.source.path(), *span, note.clone());
        }
        self.diagnostics.push(found);
    }

    /// Pushes a finding about operands, the first time: when an operand is a
    /// parameter, each call that gave it a part of its type is a related location,
    /// or what its arrow is expected to be.
    pub(crate) fn report_about(
        &mut self,
        first: bool,
        code: Code,
        span: Span,
        message: String,
        operands: &[Element<'_>],
    ) {
        if !first {
            return;
        }
        let mut found = Diagnostic::new(code, self.source.path(), span, message);
        for operand in operands {
            let start = element_span(operand).byte_start;
            let reference = self.references.get(&start);
            let declaration = reference.and_then(|&at| self.bindings.references[at].declaration);
            let sites = declaration.and_then(|declaration| self.facts.sites.get(&declaration));
            for site in sites.into_iter().flat_map(|sites| sites.iter()) {
                let name = |class: ClassId| self.class_name(class);
                let note = format!(
                    "passed a `{}` here",
                    Printer::new(self.types, &name).print(site.ty)
                );
                found = found.with_related(&*site.path, site.span, note);
            }
            let origins = declaration.and_then(|declaration| self.origins.get(&declaration));
            for (span, note) in origins.into_iter().flatten() {
                found = found.with_related(self.source.path(), *span, note.clone());
            }
        }
        self.diagnostics.push(found);
    }

    /// The type of an object literal (SPEC.md §4.6): its exact shape, a key with a
    /// literal value retaining it. A spread merges what it spreads, later keys
    /// winning: a shape key by key, a class instance by its public fields, `undefined`
    /// nothing, a union each member in turn (so the literal is a union of shapes);
    /// anything else is E138. A computed key is the literal its expression is (E000
    /// when the expression is known to be none), and E134 when the key is spelled
    /// already, as a key spelled outright after a computed one is. `None` while a
    /// part of it has no type yet.
    /// A type without what stands for an arrow of no type yet: what is left of
    /// a union, and nothing of that alone.
    pub(crate) fn told_of(&mut self, ty: TypeId) -> Option<TypeId> {
        let untold = self.types.intern(Type::Var(UNTOLD));
        let members = self.members_of(ty);
        let told: Vec<TypeId> = members.into_iter().filter(|m| *m != untold).collect();
        (!told.is_empty()).then(|| self.types.union(told))
    }

    /// The type of an argument as a call site has it, and whether it is all
    /// known. An object literal with an arrow that has no type yet is told but
    /// for that arrow, which is a type of its own for now ([`UNTOLD`]): the function called may be what
    /// says what such an arrow takes ([`Facts::asked`]), and it is told of the
    /// rest first.
    pub(crate) fn site_type(&mut self, argument: Element<'_>) -> (Option<TypeId>, bool) {
        if let Some(ty) = self.type_of(argument) {
            return (Some(ty), true);
        }
        let literal = match argument {
            Element::Node(literal) if literal.kind() == NodeKind::ObjectLit => literal,
            _ => return (None, false),
        };
        // The arrows in it are typed again for this, those in what they give too,
        // and what comes of that is kept from every other typing of them.
        let kept = self.arrows.clone();
        self.arrows.retain(|_, typed| typed.is_some());
        self.partly = true;
        let ty = self.object(literal);
        self.partly = false;
        self.arrows = kept;
        (ty, false)
    }

    fn object(&mut self, node: NodeRef<'_>) -> Option<TypeId> {
        let first = self.first_time(node);
        // Each shape the literal may be: more than one after a union is spread.
        let mut shapes: Vec<Vec<Property>> = vec![Vec::new()];
        // The keys spelled since the start or the last spread: whether outright, and
        // whether computed.
        let mut spelled: BTreeMap<String, (bool, bool)> = BTreeMap::new();
        let mut known = true;
        for member in nodes(node) {
            let parts: Vec<Element<'_>> = member.children().collect();
            let value = parts.last().copied();
            let ty = value.and_then(|value| self.type_of(value));
            if member.kind() == NodeKind::SpreadElement {
                spelled.clear();
                let spread = ty.and_then(|ty| self.spread(first, member, ty, &shapes));
                known &= spread.is_some();
                shapes = spread.unwrap_or(shapes);
                continue;
            }
            let computed = parts.len() == 5;
            let key = if computed {
                let written = self.type_of(parts[1]);
                let key = written.and_then(|written| match self.types.get(written) {
                    Type::Literal(Literal::String(value)) => Some(value.clone()),
                    Type::Literal(Literal::Number(value)) => Some(value.text()),
                    Type::Literal(Literal::BigInt(value)) => Some(value.decimal()),
                    Type::Literal(Literal::Boolean(value)) => Some(value.to_string()),
                    _ => None,
                });
                if written.is_some() && key.is_none() {
                    let message = "a computed key must be a literal the checker can tell: a string, number, bigint or boolean literal, or a `const` of one (SPEC.md §4.6)";
                    self.report(
                        first,
                        Code::E000,
                        element_span(&parts[1]),
                        message.to_owned(),
                    );
                }
                key
            } else {
                member.tokens().first().map(|key| match &key.kind {
                    TokenKind::String(value) => value.to_string(),
                    TokenKind::Number(value) => Number::new(value.value).text(),
                    TokenKind::BigInt(digits) => digits.to_string(),
                    _ => self.source.slice(&key.span).unwrap_or_default().to_owned(),
                })
            };
            let Some(key) = key else {
                known = false;
                continue;
            };
            let before = spelled.entry(key.clone()).or_default();
            // A key spelled outright twice is the parser's finding already.
            let repeated = if computed {
                before.0 || before.1
            } else {
                before.1 && !before.0
            };
            *before = (before.0 || !computed, before.1 || computed);
            if repeated {
                let at = if computed {
                    element_span(&parts[1])
                } else {
                    element_span(&parts[0])
                };
                let message =
                    format!("the key `{key}` is spelled twice in this literal (SPEC.md §4.6)");
                self.report(first, Code::E134, at, message);
            }
            // An arrow of a call site that has no type yet is told later.
            let arrow = matches!(value, Some(Element::Node(value)) if value.kind() == NodeKind::ArrowFunction);
            let later = (self.partly && arrow).then(|| self.types.intern(Type::Var(UNTOLD)));
            let Some(ty) = ty.or(later) else {
                known = false;
                continue;
            };
            let literal = matches!(self.types.get(ty), Type::Literal(_));
            for shape in &mut shapes {
                shape.retain(|property| property.key != key);
                shape.push(Property {
                    key: key.clone(),
                    ty,
                    literal,
                });
            }
        }
        let shapes: Vec<TypeId> = shapes
            .into_iter()
            .map(|shape| self.types.intern(Type::Object(shape)))
            .collect();
        known.then(|| self.types.union(shapes))
    }

    /// The shapes after a value of type `ty` is spread into each of `shapes`; `None`
    /// when what it spreads cannot be told, or is nothing that spreads (E138).
    fn spread(
        &mut self,
        first: bool,
        member: NodeRef<'_>,
        ty: TypeId,
        shapes: &[Vec<Property>],
    ) -> Option<Vec<Vec<Property>>> {
        let members: Vec<TypeId> = match self.types.get(ty) {
            Type::Union(members) => members.clone(),
            _ => vec![ty],
        };
        let mut spread: Vec<Vec<Property>> = Vec::new();
        for member_type in members {
            let added: Vec<Property> = match self.types.get(member_type) {
                Type::Undefined => Vec::new(),
                Type::Object(properties) => properties.clone(),
                Type::Class(class, arguments) => {
                    let (class, arguments) = (*class, arguments.clone());
                    let fields = self.facts.fields.get(&class)?.as_ref().clone();
                    let params = self.facts.classes.get(&class);
                    let params = params.map(|shape| shape.params.clone());
                    let params = params.unwrap_or_default().into_iter();
                    let bound: BTreeMap<VarId, TypeId> = params.zip(arguments).collect();
                    // What is private stays where it is.
                    let public = fields.into_iter().filter(|(key, _)| !key.starts_with('#'));
                    let mut spread = Vec::new();
                    for (key, ty) in public {
                        spread.push(Property {
                            key,
                            ty: self.substituted(ty, &bound),
                            literal: false,
                        });
                    }
                    spread
                }
                // A dictionary spreads keys no shape can name.
                Type::Dictionary(_) => return None,
                _ => {
                    let name = |class: ClassId| self.class_name(class);
                    let message = format!(
                        "a `{}` is spread into an object literal: only a shape, a class instance or `undefined` spreads there (SPEC.md §4.6)",
                        Printer::new(self.types, &name).print(ty)
                    );
                    self.report(first, Code::E138, member.span(), message);
                    return None;
                }
            };
            for shape in shapes {
                let mut merged: Vec<Property> = shape
                    .iter()
                    .filter(|property| !added.iter().any(|new| new.key == property.key))
                    .cloned()
                    .collect();
                merged.extend(added.iter().cloned());
                spread.push(merged);
            }
        }
        // A literal that may be one of very many shapes is given up on.
        (spread.len() <= 64).then_some(spread)
    }

    /// The name of a class, for findings.
    pub(crate) fn class_name(&self, class: ClassId) -> String {
        let name = self.facts.class_names.get(&class);
        name.map_or(format!("class #{}", class.0), Clone::clone)
    }

    /// A type as a `let` or a mutated object holds it: without its literals, the
    /// keys of its shapes without theirs.
    pub(crate) fn loosened(&mut self, id: TypeId) -> TypeId {
        let members: Vec<TypeId> = match self.types.get(id) {
            Type::Union(members) => members.clone(),
            Type::Object(_) => vec![id],
            // One type alone that holds nothing needs no union made of it.
            Type::Literal(literal) => return literal.primitive(),
            _ => return id,
        };
        let mut loosened = Vec::new();
        for member in members {
            let ty = match self.types.get(member).clone() {
                Type::Literal(literal) => literal.primitive(),
                Type::Object(properties) => {
                    let mut wider = Vec::new();
                    for property in properties {
                        wider.push(Property {
                            ty: self.loosened(property.ty),
                            literal: false,
                            key: property.key,
                        });
                    }
                    self.types.intern(Type::Object(wider))
                }
                _ => member,
            };
            loosened.push(ty);
        }
        self.types.union(loosened)
    }

    /// A type without `undefined` and `null`: what `??` lets through from its left.
    pub(crate) fn present(&mut self, id: TypeId) -> TypeId {
        let members: Vec<TypeId> = match self.types.get(id) {
            Type::Union(members) => members.clone(),
            _ => vec![id],
        };
        let nullish = [TypeId::UNDEFINED, TypeId::NULL];
        self.types.union(
            members
                .into_iter()
                .filter(|member| !nullish.contains(member)),
        )
    }

    /// Whether a value of this type may fill a template: a string, a number, a bigint,
    /// a boolean, a union of those, or an instance of a class whose `toString()` is
    /// seen to return a string.
    fn is_text(&mut self, id: TypeId) -> bool {
        match self.types.get(id).clone() {
            Type::String
            | Type::Number
            | Type::Int32
            | Type::BigInt
            | Type::Boolean
            | Type::Literal(_) => true,
            Type::Union(members) => members.iter().all(|&member| self.is_text(member)),
            Type::Class(class, _) => {
                let is_string = |typer: &Self, ty: TypeId| {
                    matches!(
                        typer.types.get(ty),
                        Type::String | Type::Literal(Literal::String(_))
                    )
                };
                let told = self.facts.to_string.get(&class).copied();
                let method = self.method_of(id, "toString");
                let gives = method.is_some_and(|method| {
                    matches!(self.types.get(method), Type::Function(function) if is_string(self, function.returns))
                });
                told.is_some_and(|told| is_string(self, told)) || gives
            }
            _ => false,
        }
    }

    /// Types what fills a template; E125 for what is no text.
    fn template(&mut self, start: usize, children: &[Element<'_>]) {
        // Once: a template inside another is reached from both.
        if !self.judged.insert((start, start)) {
            return;
        }
        let is_piece = |child: &Element<'_>| matches!(child, Element::Token(token) if matches!(token.token().kind, TokenKind::Template(_)));
        for filling in children.iter().filter(|child| !is_piece(child)) {
            let ty = self.type_of(*filling);
            let Some(ty) = ty.filter(|&ty| !self.is_text(ty)) else {
                continue;
            };
            let span = match filling {
                Element::Node(node) => node.span(),
                Element::Token(token) => token.token().span,
            };
            let name = |class: ClassId| self.class_name(class);
            let message = format!(
                "a template is filled with a `{}`: it takes a string, a number, a bigint or a boolean, or an object whose `toString()` returns a string (SPEC.md §4.1)",
                Printer::new(self.types, &name).print(ty)
            );
            let found = Diagnostic::new(Code::E125, self.source.path(), span, message);
            self.diagnostics.push(found);
        }
    }
}

/// E100 for each `null` that is not the right operand of `===` or `!==`, and E125 for
/// each template filled with a value that is no text, as far as the types of the
/// expressions can be told from `facts`.
pub fn check_expressions(
    source: &SourceFile,
    tree: &SyntaxTree,
    bindings: &Bindings,
    facts: &Facts,
    types: &mut Types,
) -> Diagnostics {
    let mut judge = Typer::new(source, tree, bindings, facts, types);
    let mut found = Diagnostics::new();
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let children: Vec<Element<'_>> = node.children().collect();
        pending.extend(nodes(node));
        if node.kind() == NodeKind::ObjectLit {
            judge.object(node);
        }
        judge.member_access(node, &children);
        judge.empty_untyped(node);
        judge.self_assignment(node, &children);
        judge.mixed_returns(node);
        judge.class_rules(node);
        judge.loop_rule(node, &children);
        judge.test_rule(node, &children);
        judge.switch_rule(node);
        judge.chain_rule(node);
        judge.spent_rule(node, &children);
        judge.promise_rules(node, &children);
        judge.made_rules(node, &children);
        judge.flag_rule(node, &children);
        judge.throw_rule(node, &children);
        judge.frozen_rule(node, &children);
        judge.excess_rule(node, &children);
        judge.caught_rule(node, &children);
        judge.fake_rule(node, &children);
        let operates = matches!(
            node.kind(),
            NodeKind::BinaryExpr
                | NodeKind::UnaryExpr
                | NodeKind::CondExpr
                | NodeKind::CallExpr
                | NodeKind::NewExpr
                | NodeKind::ArrowFunction
                | NodeKind::AwaitExpr
        );
        if operates {
            judge.type_of(Element::Node(node));
        }
        if node.kind() == NodeKind::TemplateLit {
            judge.template(node.span().byte_start, &children);
        }
        let compares = node.kind() == NodeKind::BinaryExpr
            && matches!(
                punct(children.get(1)),
                Some(Punct::EqEqEq | Punct::BangEqEq)
            );
        for (at, child) in children.iter().enumerate() {
            let Element::Token(token) = child else {
                continue;
            };
            // A key named `null` is no `null`: `o.null`, `{ null: 1 }`, a class member.
            let is_key = match node.kind() {
                NodeKind::MemberExpr => at > 0,
                NodeKind::Property => match children.get(at + 1) {
                    // A method: `null() {}`.
                    Some(Element::Node(_)) => true,
                    after => punct(after) == Some(Punct::Colon),
                },
                NodeKind::ClassField | NodeKind::ClassMethod | NodeKind::ClassAccessor => true,
                _ => false,
            };
            let allowed = is_key || (compares && at + 1 == children.len());
            if token.token().kind == TokenKind::Null && !allowed {
                let message = "`null` is written only to the right of `===` or `!==`: the absent value a program makes is `undefined` (SPEC.md §3.1)";
                let span = token.token().span;
                found.push(Diagnostic::new(Code::E100, source.path(), span, message));
            }
        }
    }
    judge.spent_report();
    // What uses an `unknown` is asked last, when every expression has been judged:
    // typing one here is never the first time it is typed.
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let children: Vec<Element<'_>> = node.children().collect();
        pending.extend(nodes(node));
        judge.boundary_rule(node, &children);
    }
    for &parameter in &facts.unconstrained {
        let declared = &bindings.declarations[parameter];
        let message = format!(
            "nothing says what `{}` is: the body does nothing with it that tells, and nothing calls the function (SPEC.md §4.4)",
            declared.name
        );
        found.push(Diagnostic::new(
            Code::E112,
            source.path(),
            declared.span,
            message,
        ));
    }
    found.extend(judge.finish().iter().cloned());
    found
}
