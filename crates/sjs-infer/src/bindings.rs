//! The types of bindings (SPEC.md §3.2): a `const` has the type of its value; a `let`
//! the union of every value assigned to it, without their literals; a name a pattern
//! declares, what the pattern takes from the value it is given.

use crate::classes::{classes_in, set_down, Class};
use crate::expressions::{element_span_of, nodes, punct, Facts, Prepared, Typer};
use crate::functions::{
    declared_in, patterns_of, returned_in, Beyond, Call, Declared, Passed, Site,
};
use crate::generics::Says;
use crate::memory::{Came, Layout, Memory, Outcome};
use crate::mutation::{arguments, settled, uses_of, Fill};
use crate::typed_arrays::{add_ambient_classes, AMBIENT_CLASSES};
use sjs_bind::{Bindings, DeclKind};
use sjs_diag::SourceFile;
use sjs_syntax::{Element, NodeKind, NodeRef, Punct, SyntaxTree, TokenKind};
use sjs_types::{Builtin, ClassId, Property, Type, TypeId, Types};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

/// How many times the types of the bindings are worked out anew from one another
/// before a binding whose type still changes is given up on (`let x = 1; x = [x]`).
const ROUNDS: usize = 8;

/// One step from a value into what a pattern takes from it.
#[derive(Clone)]
enum Step<'t> {
    /// `{ key }`, with its default.
    Key(String, Option<Element<'t>>),
    /// The element at a place of `[…]`, with its default.
    Index(usize, Option<Element<'t>>),
    /// `{ …rest }`, after these keys.
    RestOfKeys(Vec<String>),
    /// `[ …rest ]`, from this place.
    RestFrom(usize),
    /// What iterating the value gives: the binding of a `for…of`, of a `for await`
    /// when the flag is set.
    Each(bool),
}

/// What a pattern takes from.
#[derive(Clone, Copy)]
enum Origin<'t> {
    /// A value that is written.
    Value(Element<'t>),
    /// What is passed for a parameter that is a pattern: by what stands for the
    /// parameter among the declarations.
    Passed(usize),
}

/// Something a binding is given.
enum Given<'t> {
    /// What it is declared with, through the pattern that declares it.
    Declared(Origin<'t>, Vec<Step<'t>>),
    /// `name = value`.
    Assigned(Element<'t>),
    /// `name ??= value`.
    Defaulted(Element<'t>),
    /// `name += value` and the like; whether it is `+=`.
    Combined(bool, Element<'t>),
    /// `name++`, `name--`.
    Stepped,
    /// `name += 1` or `name++` as the update of `for (let name = …; name < bound;
    /// …)`: one more, and still less than the bound.
    Counted(Element<'t>),
}

struct Collector<'a, 't> {
    source: &'a SourceFile,
    bindings: &'a Bindings,
    /// The declaration of each declared name, by where the name begins.
    declared_at: BTreeMap<usize, usize>,
    /// The reference each name is, by where the name begins.
    referenced_at: BTreeMap<usize, usize>,
    given: BTreeMap<usize, Vec<Given<'t>>>,
    /// The writes that are accounted for, by where the name begins.
    handled: BTreeSet<usize>,
    /// What stands for each parameter that is a pattern, by where it begins.
    patterns: &'a BTreeMap<usize, usize>,
}

fn value_of(node: NodeRef<'_>) -> Option<Element<'_>> {
    let initializer = nodes(node).find(|inner| inner.kind() == NodeKind::Initializer);
    initializer.and_then(|initializer| initializer.children().last())
}

impl<'t> Collector<'_, 't> {
    /// Records what `target`, a name or a pattern, takes from `value` by `path`.
    fn declare(&mut self, target: Element<'t>, value: Origin<'t>, path: &[Step<'t>]) {
        let pattern = match target {
            Element::Token(token) => {
                let declaration = self.declared_at.get(&token.token().span.byte_start);
                declaration.copied().into_iter().for_each(|at| {
                    let given = Given::Declared(value, path.to_vec());
                    self.given.entry(at).or_default().push(given);
                });
                return;
            }
            Element::Node(pattern) => pattern,
        };
        let step = |step: Step<'t>| {
            let mut longer = path.to_vec();
            longer.push(step);
            longer
        };
        let mut keys: Vec<String> = Vec::new();
        let mut place = 0;
        for child in pattern.children() {
            let part = match child {
                Element::Token(_) => {
                    place += usize::from(punct(Some(&child)) == Some(Punct::Comma));
                    continue;
                }
                Element::Node(part) => part,
            };
            let inside: Vec<Element<'t>> = part.children().collect();
            let default = value_of(part);
            // What the part binds: the last thing in it but its default.
            let bound = inside
                .iter()
                .rev()
                .find(|inner| !matches!(inner, Element::Node(node) if node.kind() == NodeKind::Initializer));
            // The key of a property is its first token.
            let key = part.tokens().first().map(|key| key.span);
            let key = key
                .and_then(|span| self.source.slice(&span))
                .unwrap_or_default();
            let next = match (pattern.kind(), part.kind()) {
                (NodeKind::ObjectPattern, NodeKind::PatternProperty) => {
                    keys.push(key.to_owned());
                    Step::Key(key.to_owned(), default)
                }
                (NodeKind::ObjectPattern, _) => Step::RestOfKeys(keys.clone()),
                (_, NodeKind::PatternElement) => Step::Index(place, default),
                _ => Step::RestFrom(place),
            };
            let path = step(next);
            bound
                .copied()
                .into_iter()
                .for_each(|bound| self.declare(bound, value, &path));
        }
    }

    /// Finds every declaration with a value and every assignment to a name.
    /// The bound of the loop `node` is the update of, when the loop counts up to
    /// one: `for (let i = …; i < bound; i += 1)`, or `i++`, or `++i`.
    fn counted(&self, node: NodeRef<'t>, children: &[Element<'t>]) -> Option<Element<'t>> {
        let spelled = |element: &Element<'t>| {
            let span = match element {
                Element::Node(node) => node.span(),
                Element::Token(token) => token.token().span,
            };
            self.source.slice(&span).unwrap_or_default()
        };
        let written: Vec<&str> = children.iter().map(spelled).collect();
        let name = match written.as_slice() {
            [name, "+=", "1"] | [name, "++"] | ["++", name] => *name,
            _ => return None,
        };
        let parent = node
            .parent()
            .filter(|_| node.kind() == NodeKind::ForUpdate)?;
        let mut parts = nodes(parent);
        // What it declares, then its test.
        let declares = parts.next().is_some_and(|start| {
            start.kind() == NodeKind::LetDecl
                && start.children().nth(1).as_ref().map(spelled) == Some(name)
        });
        let test = parts.next();
        let compared: Vec<Element<'t>> = test.into_iter().flat_map(NodeRef::children).collect();
        match compared.as_slice() {
            [index, less, bound]
                if declares && spelled(index) == name && punct(Some(less)) == Some(Punct::Lt) =>
            {
                Some(*bound)
            }
            _ => None,
        }
    }

    fn collect(&mut self, root: NodeRef<'t>) {
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            pending.extend(nodes(node));
            let children: Vec<Element<'t>> = node.children().collect();
            let name = |child: &Element<'t>| match child {
                Element::Token(name) if name.token().kind == TokenKind::Ident => {
                    Some(name.token().span.byte_start)
                }
                _ => None,
            };
            // The name written: the target of `name = …`, the one name of `name++`.
            let written = match (node.kind(), children.as_slice()) {
                (NodeKind::UpdateExpr | NodeKind::ForUpdate, [one, other]) => {
                    name(one).or(name(other))
                }
                _ => children.first().and_then(name),
            };
            let declared = |start: usize| {
                let reference = self.referenced_at.get(&start);
                reference.and_then(|&at| self.bindings.references[at].declaration)
            };
            let declaration = written.and_then(declared);
            match node.kind() {
                NodeKind::ConstDecl | NodeKind::LetDecl => {
                    let bound = children.get(1).copied();
                    if let Some((bound, value)) = bound.zip(value_of(node)) {
                        self.declare(bound, Origin::Value(value), &[]);
                    }
                }
                NodeKind::Param => {
                    // The names of a pattern take from what is passed for it.
                    let bound = children.first().copied();
                    let start = bound
                        .as_ref()
                        .map(|bound| element_span_of(bound).byte_start);
                    let slot = start.and_then(|start| self.patterns.get(&start).copied());
                    if let Some((bound, slot)) = bound.zip(slot) {
                        self.declare(bound, Origin::Passed(slot), &[]);
                    }
                }
                NodeKind::ForOfStmt => {
                    // The iterable is what comes before the `)` and the body.
                    let iterable = children.iter().rev().nth(2).copied();
                    // What is declared comes first.
                    let declaration = nodes(node).next();
                    let bound = declaration.and_then(|declaration| declaration.children().nth(1));
                    let awaited = children.iter().any(|child| match child {
                        Element::Token(word) => {
                            self.source.slice(&word.token().span) == Some("await")
                        }
                        Element::Node(_) => false,
                    });
                    let each = [Step::Each(awaited)];
                    let declared = bound.zip(iterable).into_iter();
                    declared.for_each(|(bound, iterable)| {
                        self.declare(bound, Origin::Value(iterable), &each);
                    });
                }
                NodeKind::AssignExpr | NodeKind::UpdateExpr | NodeKind::ForUpdate => {
                    let value = children.last().copied();
                    let operator = children.iter().find_map(|child| punct(Some(child)));
                    let given = match operator {
                        Some(Punct::Eq) => value.map(Given::Assigned),
                        Some(Punct::QuestionQuestionEq) => value.map(Given::Defaulted),
                        Some(Punct::PlusPlus | Punct::MinusMinus) => Some(Given::Stepped),
                        operator => {
                            let plus = operator == Some(Punct::PlusEq);
                            value.map(|value| Given::Combined(plus, value))
                        }
                    };
                    let given = match self.counted(node, &children) {
                        Some(bound) => Some(Given::Counted(bound)),
                        None => given,
                    };
                    if let Some(((at, given), start)) = declaration.zip(given).zip(written) {
                        self.given.entry(at).or_default().push(given);
                        self.handled.insert(start);
                    }
                }
                _ => {}
            }
        }
    }
}

/// What a step takes from a value of type `from`. Of what is `passed` for a
/// parameter, a key that is not there is `undefined` when it has a default: a
/// call may leave out what the function has a default for.
fn taken(typer: &mut Typer<'_>, from: TypeId, step: &Step<'_>, passed: bool) -> Option<TypeId> {
    if let Step::Each(awaited) = step {
        return typer.item_of(from, *awaited);
    }
    // Of a value that is one of several, what the step takes from each.
    if let Type::Union(members) = typer.types().get(from).clone() {
        let each = members
            .into_iter()
            .map(|member| taken(typer, member, step, passed));
        let each: Option<Vec<TypeId>> = each.collect();
        return each.map(|each| typer.types_mut().union(each));
    }
    let (found, default) = match (typer.types().get(from).clone(), step) {
        (Type::Object(properties), Step::Key(key, default)) => {
            let property = properties.iter().find(|property| &property.key == key);
            let missing = default.filter(|_| passed).map(|_| TypeId::UNDEFINED);
            (property.map(|property| property.ty).or(missing), default)
        }
        (Type::Class(..), Step::Key(key, default)) => (typer.read(from, key), default),
        (Type::Dictionary(value), Step::Key(_, default)) => (
            Some(typer.types_mut().union([value, TypeId::UNDEFINED])),
            default,
        ),
        (Type::Tuple(elements), Step::Index(place, default)) => (
            Some(elements.get(*place).copied().unwrap_or(TypeId::UNDEFINED)),
            default,
        ),
        (Type::Array { element, .. }, Step::Index(_, default)) => (
            Some(typer.types_mut().union([element, TypeId::UNDEFINED])),
            default,
        ),
        (Type::Object(properties), Step::RestOfKeys(keys)) => {
            let rest: Vec<Property> = properties
                .into_iter()
                .filter(|property| !keys.contains(&property.key))
                .collect();
            return Some(typer.types_mut().intern(Type::Object(rest)));
        }
        (Type::Tuple(elements), Step::RestFrom(place)) => {
            let rest: Vec<TypeId> = elements.into_iter().skip(*place).collect();
            return Some(typer.types_mut().intern(Type::Tuple(rest)));
        }
        (Type::Array { element, .. }, Step::RestFrom(_)) => {
            let rest = Type::Array {
                element,
                mutated: false,
            };
            return Some(typer.types_mut().intern(rest));
        }
        _ => return None,
    };
    let found = found?;
    // A default stands in for `undefined` only: where none can come, it is dead.
    let present = typer.present(found);
    match default {
        Some(default) if present != found => {
            let default = typer.type_of(*default)?;
            Some(typer.types_mut().union([present, default]))
        }
        _ => Some(found),
    }
}

/// What holds a value: how the binding it is given to is declared and used.
struct Holder<'a, 't> {
    /// Whether it is a `const`.
    constant: bool,
    /// Whether the program mutates what it holds.
    mutated: bool,
    /// What is put into the collection it holds.
    fills: &'a [Fill<'t>],
}

/// An empty collection, which takes its type from what is put into it.
enum Empty {
    Array,
    Map,
    Set,
    WeakMap,
}

/// Which empty collection `value` is, if it is one: `[]`, `new Map()`, `new Set()`.
pub(crate) fn empty_collection(typer: &Typer<'_>, value: &Element<'_>) -> Option<&'static str> {
    let Element::Node(node) = value else {
        return None;
    };
    let children: Vec<Element<'_>> = node.children().collect();
    let has_parts = children.iter().any(|child| punct(Some(child)).is_none());
    match (node.kind(), children.get(1)) {
        (NodeKind::ArrayLit, _) => (!has_parts).then_some("[]"),
        (NodeKind::NewExpr, Some(Element::Token(class))) => {
            // `Map` and `Set` of the ambient library, not names the file declares.
            let reference = typer.references.get(&class.token().span.byte_start);
            let global =
                reference.is_some_and(|&at| typer.bindings.references[at].declaration.is_none());
            let name = typer.source.slice(&class.token().span).unwrap_or_default();
            let empty = arguments(&children).is_empty() && global;
            match name {
                "Map" if empty => Some("new Map()"),
                "Set" if empty => Some("new Set()"),
                "WeakMap" if empty => Some("new WeakMap()"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The type of a value where a binding holds it. An empty collection is typed by
/// what is put into it; an array literal is a tuple for a `const` nothing mutates and
/// else an array, mutated or not as its binding is; any other array is mutated when
/// its binding is.
fn held(typer: &mut Typer<'_>, value: Element<'_>, holder: &Holder<'_, '_>) -> Option<TypeId> {
    // What `Object.freeze` returns is what it is passed, held as that is.
    let frozen = match value {
        Element::Node(call) => typer.freezes(call),
        Element::Token(_) => None,
    };
    held_as_written(typer, frozen.unwrap_or(value), holder)
}

/// [`held`] for a value as it is written.
fn held_as_written(
    typer: &mut Typer<'_>,
    value: Element<'_>,
    holder: &Holder<'_, '_>,
) -> Option<TypeId> {
    let empty = empty_collection(typer, &value).map(|empty| match empty {
        "[]" => Empty::Array,
        "new Map()" => Empty::Map,
        "new WeakMap()" => Empty::WeakMap,
        _ => Empty::Set,
    });
    let all = |typer: &mut Typer<'_>, elements: Vec<Element<'_>>| -> Option<TypeId> {
        let mut found = Vec::new();
        for element in elements {
            let ty = typer.type_of(element)?;
            found.push(typer.loosened(ty));
        }
        // Nothing put in: no type.
        (!found.is_empty()).then(|| typer.types_mut().union(found))
    };
    if let Some(empty) = empty {
        let mut elements = Vec::new();
        let (mut keys, mut values, mut members) = (Vec::new(), Vec::new(), Vec::new());
        for fill in holder.fills {
            match fill {
                Fill::Elements(filled) => elements.extend(filled.iter().copied()),
                Fill::Entry(key, value) => {
                    keys.push(*key);
                    values.push(*value);
                }
                Fill::Member(member) => members.push(*member),
            }
        }
        let ty = match empty {
            Empty::Array => Type::Array {
                element: all(typer, elements)?,
                mutated: true,
            },
            Empty::Map => Type::Builtin(Builtin::Map, vec![all(typer, keys)?, all(typer, values)?]),
            Empty::WeakMap => Type::Builtin(
                Builtin::WeakMap,
                vec![all(typer, keys)?, all(typer, values)?],
            ),
            Empty::Set => Type::Builtin(Builtin::Set, vec![all(typer, members)?]),
        };
        return Some(typer.types_mut().intern(ty));
    }
    // A function declared by name is typed from its calls, not as a value.
    if matches!(value, Element::Node(node) if node.kind() == NodeKind::ArrowFunction) {
        return None;
    }
    let literal = match value {
        Element::Node(node) if node.kind() == NodeKind::ArrayLit => Some(node),
        _ => None,
    };
    let elements: Option<Vec<Element<'_>>> = literal.map(|literal| {
        literal
            .children()
            .filter(|child| punct(Some(child)).is_none())
            .collect()
    });
    let spreads = |element: &Element<'_>| matches!(element, Element::Node(node) if node.kind() == NodeKind::SpreadElement);
    let Some(elements) = elements.filter(|elements| !elements.iter().any(spreads)) else {
        let ty = typer.type_of(value)?;
        // A collection made with something in it holds what is put into it too.
        if let Type::Builtin(kind, held) = typer.types().get(ty).clone() {
            let mut wider = vec![held.clone(); 1];
            for fill in holder.fills {
                let put: Vec<Element<'_>> = match fill {
                    Fill::Entry(key, value) => vec![*key, *value],
                    Fill::Member(member) => vec![*member],
                    Fill::Elements(_) => Vec::new(),
                };
                let mut given = Vec::new();
                for put in put.iter().take(held.len()) {
                    let ty = typer.type_of(*put)?;
                    given.push(typer.loosened(ty));
                }
                wider.push(given);
            }
            let places = 0..held.len();
            let held = places.map(|place| {
                let at = wider.iter().filter_map(|given| given.get(place).copied());
                typer.types_mut().union(at)
            });
            let held = held.collect();
            return Some(typer.types_mut().intern(Type::Builtin(kind, held)));
        }
        return Some(if holder.mutated {
            as_mutated(typer, ty)
        } else {
            ty
        });
    };
    let mut found = Vec::new();
    for element in elements {
        found.push(typer.type_of(element)?);
    }
    let ty = if holder.constant && !holder.mutated {
        Type::Tuple(found)
    } else {
        let element = typer.types_mut().union(found);
        Type::Array {
            element: typer.widened(element),
            mutated: holder.mutated,
        }
    };
    Some(typer.types_mut().intern(ty))
}

/// A type whose arrays are mutated ones.
fn as_mutated(typer: &mut Typer<'_>, id: TypeId) -> TypeId {
    let members: Vec<TypeId> = match typer.types().get(id) {
        Type::Union(members) => members.clone(),
        _ => vec![id],
    };
    let mut mutated = Vec::new();
    for member in members {
        let ty = match typer.types().get(member).clone() {
            Type::Array { element, .. } => typer.types_mut().intern(Type::Array {
                element,
                mutated: true,
            }),
            _ => member,
        };
        mutated.push(ty);
    }
    typer.types_mut().union(mutated)
}

/// The type one thing gives a binding whose type so far is `own`.
fn contributed(
    typer: &mut Typer<'_>,
    given: &Given<'_>,
    holder: &Holder<'_, '_>,
    own: Option<TypeId>,
) -> Option<TypeId> {
    // A `let` and an object written into hold no literal types.
    let loose = !holder.constant || holder.mutated;
    match given {
        Given::Declared(Origin::Value(value), path) if path.is_empty() => {
            let ty = held(typer, *value, holder);
            ty.map(|ty| if loose { typer.loosened(ty) } else { ty })
        }
        Given::Declared(value, path) => {
            // What a pattern takes from is a value of its own, nothing's to mutate.
            let apart = Holder {
                constant: true,
                mutated: false,
                fills: &[],
            };
            let (mut ty, passed) = match value {
                Origin::Value(value) => (held(typer, *value, &apart), false),
                Origin::Passed(slot) => (typer.facts.declarations.get(slot).copied(), true),
            };
            for step in path {
                ty = ty.and_then(|from| taken(typer, from, step, passed));
            }
            // An arrow of no type yet, in what a call passes, says nothing.
            let ty = ty.and_then(|ty| typer.told_of(ty));
            // What a pattern takes is no literal any more.
            let ty = ty.map(|ty| typer.widened(ty));
            ty.map(|ty| if loose { typer.loosened(ty) } else { ty })
        }
        Given::Assigned(value) => {
            let assigned = Holder {
                constant: false,
                mutated: holder.mutated,
                fills: holder.fills,
            };
            held(typer, *value, &assigned).map(|ty| typer.loosened(ty))
        }
        Given::Defaulted(value) => {
            let value = typer.type_of(*value).map(|ty| typer.loosened(ty));
            let present = own.map(|own| typer.present(own));
            present
                .zip(value)
                .map(|(present, value)| typer.types_mut().union([present, value]))
        }
        Given::Combined(plus, value) => {
            let value = typer.type_of(*value);
            own.zip(value)
                .and_then(|(own, value)| typer.arithmetic(*plus, own, value))
        }
        Given::Stepped => own.and_then(|own| typer.arithmetic(false, own, own)),
        // What is less than an `int32` is within its range when it is one more: an
        // `int32` if it began as one.
        // It always has a type, so that what it is combined with has one to work
        // from: a number, until the bound is known to be an `int32`.
        Given::Counted(bound) => {
            let bound = typer.type_of(*bound).map(|bound| typer.widened(bound));
            Some(if bound == Some(TypeId::INT32) {
                TypeId::INT32
            } else {
                TypeId::NUMBER
            })
        }
    }
}

/// A type whose shapes hold `undefined` too at each of `keys`.
fn emptied(typer: &mut Typer<'_>, id: TypeId, keys: &BTreeSet<String>) -> TypeId {
    let mut members = Vec::new();
    for member in typer.members_of(id) {
        let ty = match typer.types().get(member).clone() {
            Type::Object(properties) => {
                let mut wider = Vec::new();
                for property in properties {
                    let clears = keys.contains(&property.key);
                    let ty = if clears {
                        typer.types_mut().union([property.ty, TypeId::UNDEFINED])
                    } else {
                        property.ty
                    };
                    // What is written to holds no literal type already.
                    wider.push(Property { ty, ..property });
                }
                typer.types_mut().intern(Type::Object(wider))
            }
            _ => member,
        };
        members.push(ty);
    }
    typer.types_mut().union(members)
}

/// What every binding of the file is given.
fn collected<'a, 't>(
    source: &'a SourceFile,
    tree: &'t SyntaxTree,
    bindings: &'a Bindings,
    patterns: &'a BTreeMap<usize, usize>,
) -> Collector<'a, 't> {
    let spans = |starts: Vec<usize>| -> BTreeMap<usize, usize> {
        starts
            .into_iter()
            .enumerate()
            .map(|(at, start)| (start, at))
            .collect()
    };
    let mut collector = Collector {
        source,
        bindings,
        declared_at: spans(
            bindings
                .declarations
                .iter()
                .map(|d| d.span.byte_start)
                .collect(),
        ),
        referenced_at: spans(
            bindings
                .references
                .iter()
                .map(|r| r.span.byte_start)
                .collect(),
        ),
        given: BTreeMap::new(),
        handled: BTreeSet::new(),
        patterns,
    };
    collector.collect(tree.root());
    collector
}

/// Works out one function for a round: its parameters from their call sites, what it
/// returns, and its type once both are known, from `known` into `next`.
fn typed_function(
    judge: &mut Typer<'_>,
    function: &Declared<'_>,
    calls: &[Call<'_>],
    (known, unknown): (&Facts, &BTreeSet<usize>),
    (next, partial): (&mut Facts, &mut BTreeSet<usize>),
) {
    for typed in judge.parameter_types(function, calls, known) {
        let parameter = typed.declaration;
        next.sites.insert(parameter, Arc::new(typed.sites));
        if unknown.contains(&parameter) {
            continue;
        }
        match typed.says {
            Says::Nothing => next.unconstrained.extend([parameter]),
            Says::AnyOrder => next.ordered.extend([parameter]),
            Says::Pinned => next.pinned.extend([parameter]),
            Says::Called => next.called.extend([parameter]),
            Says::Typed => {}
        }
        // From the calls that have a type so far: one that has none yet may be a
        // call of the function by itself, which the next round types.
        let is_rest = function
            .parameters
            .iter()
            .any(|p| p.rest && p.declaration == Some(parameter));
        let held = typed.ty.map(|ty| {
            if is_rest {
                next.rest.insert(parameter, ty);
                let rest = Type::Array {
                    element: ty,
                    mutated: false,
                };
                judge.types_mut().intern(rest)
            } else {
                ty
            }
        });
        next.declarations.extend(held.map(|held| (parameter, held)));
        if !typed.complete {
            partial.insert(parameter);
        }
    }
    for ((place, key), given) in judge.asked_by(function) {
        next.asked.insert((function.name, 0, place, key), given);
    }
    // A pattern of an arrow it gives is what the calls of what it gives pass.
    next.declarations.extend(judge.arrow_patterns(function));
    // How many arguments it takes is plain from how it is written.
    let (ty, arity) = judge.signature(function, known, calls);
    next.arity.insert(function.name, arity);
    if unknown.contains(&function.name) {
        return;
    }
    // A body of no type yet keeps what it was taken to return, for the rounds to go
    // on; if it has none in the end, the function is given up on.
    let returned = judge.returned(function);
    if returned.is_none() {
        partial.insert(function.name);
    }
    let returned = returned.or(known.returns.get(&function.name).copied());
    next.returns
        .extend(returned.map(|returned| (function.name, returned)));
    next.declarations.extend(ty.map(|ty| (function.name, ty)));
}

/// What a file's declarations are typed from.
struct Inputs<'a, 't> {
    /// The file as its typers read it: read once for all the rounds.
    prepared: &'a Prepared<'t>,
    /// Its statements, and what a typing of each may read.
    layout: &'a Layout,
    bindings: &'a Bindings,
    facts: &'a Facts,
    given: &'a BTreeMap<usize, &'a Vec<Given<'t>>>,
    followed: &'a [usize],
    mutated: &'a BTreeSet<usize>,
    fills: &'a BTreeMap<usize, Vec<Fill<'t>>>,
    /// The keys of what each declaration holds that are assigned `undefined`.
    cleared: &'a BTreeMap<usize, BTreeSet<String>>,
    functions: &'a [Declared<'t>],
    calls: &'a [Call<'t>],
    /// What is passed at each call of what a function gives.
    gave: &'a BTreeMap<usize, Vec<Vec<Element<'t>>>>,
    classes: &'a [Class<'t>],
    /// What stands for each method and setter among the declarations.
    keys: &'a BTreeMap<(ClassId, String), usize>,
    /// One past the last of the declarations and of what stands for members.
    extent: usize,
}

/// What a pass types from: what the pass before knew, and what is given up on.
type Before<'a> = (&'a Facts, &'a BTreeSet<usize>);

/// The calls a pass knows of, and the member sites each function is called from.
type Called<'t> = (Vec<Call<'t>>, BTreeMap<usize, BTreeSet<usize>>);

/// Types the declarations a pass follows into `next`, each recalled when what it
/// is typed from is what it was typed from before.
fn declared_pass(
    inputs: &Inputs<'_, '_>,
    (known, unknown): Before<'_>,
    round: usize,
    judge: &mut Typer<'_>,
    memory: &mut Memory,
    next: &mut Facts,
) {
    let bindings = inputs.bindings;
    let layout = inputs.layout;
    for &at in inputs.followed.iter().filter(|at| !unknown.contains(at)) {
        // A binding that is only ever what it is declared with is typed from
        // its own statement; any other from the statements that name it too.
        let steady = inputs.given[&at]
            .iter()
            .all(|given| matches!(given, Given::Declared(..)));
        let plain = steady && !inputs.fills.contains_key(&at) && !inputs.cleared.contains_key(&at);
        let reads = memory.reads((0, at), &[], || {
            let mut statements = layout.statements_of(at);
            statements.retain(|statement| !plain || Some(*statement) == layout.home_of(at));
            let mut reads = BTreeSet::new();
            layout.read_from(&statements, &mut reads);
            reads
        });
        // Whether it is the first round says nothing of a binding that is only
        // ever what it is declared with: that is what it is in every round.
        let late = if steady { 0 } else { round.min(1) };
        let also = vec![late];
        let key = memory.key(judge.types(), known, &reads, &also);
        let Came(ty) = memory.declared(at, &key).unwrap_or_else(|| {
            let holder = Holder {
                constant: bindings.declarations[at].kind == DeclKind::Const,
                mutated: inputs.mutated.contains(&at),
                fills: inputs.fills.get(&at).map_or(&[][..], Vec::as_slice),
            };
            let own = known.declarations.get(&at).copied();
            // In the first round a binding is what it is declared with.
            let counted = inputs.given[&at]
                .iter()
                .filter(|given| round > 0 || matches!(given, Given::Declared(..)));
            let (declared, written): (Vec<&Given<'_>>, Vec<&Given<'_>>) =
                counted.partition(|given| matches!(given, Given::Declared(..)));
            let begun: Option<Vec<TypeId>> = declared
                .into_iter()
                .map(|given| contributed(judge, given, &holder, own))
                .collect();
            let parts = begun.and_then(|mut parts| {
                // A binding that had no type the round before, for what it is
                // combined with having none yet, begins again from what it is
                // declared with: else it would never have one.
                let again = Some(&parts).filter(|parts| !parts.is_empty());
                let again = again.map(|parts| judge.types_mut().union(parts.clone()));
                let own = own.or(again);
                let rest: Option<Vec<TypeId>> = written
                    .into_iter()
                    .map(|given| contributed(judge, given, &holder, own))
                    .collect();
                rest.map(|rest| {
                    parts.extend(rest);
                    parts
                })
            });
            // A binding given something of no type yet has none yet either.
            let ty = Came(parts.map(|parts| judge.types_mut().union(parts)));
            memory.keep_declared(at, key, ty);
            ty
        });
        next.declarations.extend(ty.map(|ty| (at, ty)));
    }
}

/// The calls of the file with those of its methods, found by what their receivers
/// are so far.
fn member_pass<'t>(
    inputs: &Inputs<'_, 't>,
    known: &Facts,
    judge: &mut Typer<'_>,
    memory: &mut Memory,
) -> Called<'t> {
    let layout = inputs.layout;
    let mut calls = inputs.calls.to_vec();
    let mut called_from: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (index, site) in inputs.prepared.member_sites().iter().enumerate() {
        let reads = memory.reads((1, index), &[], || {
            let target = site.target.span();
            let mut reads = BTreeSet::new();
            layout.read_within((target.byte_start, target.byte_end), &mut reads);
            reads
        });
        let key = memory.key(judge.types(), known, &reads, &[]);
        let callees = memory.member(index, &key).unwrap_or_else(|| {
            let callees = Rc::new(judge.member_call(index, inputs.keys));
            memory.keep_member(index, key, Rc::clone(&callees));
            callees
        });
        // A call of what the call gives is a call of what the method returns:
        // `box.make()(1)`.
        let call = site.target.parent();
        let outer = call.and_then(|call| {
            let outer = call.parent().filter(|o| o.kind() == NodeKind::CallExpr)?;
            let first = nodes(outer).next().filter(|first| first.id() == call.id());
            first.map(|_| arguments(&outer.children().collect::<Vec<_>>()))
        });
        for &callee in callees.iter() {
            called_from.entry(callee).or_default().insert(index);
            calls.push(Call {
                callee,
                passed: site.passed.clone(),
            });
            let gives = inputs.facts.returned.get(&callee).zip(outer.as_ref());
            for (given, passed) in gives
                .into_iter()
                .flat_map(|(gives, passed)| gives.iter().map(move |given| (*given, passed)))
            {
                called_from.entry(given).or_default().insert(index);
                calls.push(Call {
                    callee: given,
                    passed: passed.clone(),
                });
            }
        }
    }
    (calls, called_from)
}

/// Types the functions of the file into `next`, each recalled when what it is
/// typed from is what it was typed from before.
fn function_pass(
    inputs: &Inputs<'_, '_>,
    (known, unknown): Before<'_>,
    judge: &mut Typer<'_>,
    memory: &mut Memory,
    (calls, called_from): &Called<'_>,
    (next, partial): (&mut Facts, &mut BTreeSet<usize>),
) {
    let layout = inputs.layout;
    let mut scratch = Facts::default();
    for (index, function) in inputs.functions.iter().enumerate() {
        // What a function is typed from is its own statement and what it is
        // passed wherever it is called, by its name or as a member.
        let members_calling = called_from.get(&function.name);
        let also: Vec<usize> = members_calling.into_iter().flatten().copied().collect();
        let reads = memory.reads((2, index), &also, || {
            let own = layout.statement_of(function.node.span().byte_start);
            let mut reads = BTreeSet::new();
            layout.read_from(&BTreeSet::from([own]), &mut reads);
            let passed = calls.iter().filter(|call| call.callee == function.name);
            let passed = passed.map(|call| &call.passed);
            // And at the calls of what it gives, which say what an arrow it
            // returns takes.
            let further = inputs.gave.get(&function.name).into_iter().flatten();
            for argument in passed.chain(further).flatten() {
                let span = element_span_of(argument);
                layout.read_within((span.byte_start, span.byte_end), &mut reads);
            }
            reads
        });
        let key = memory.key(judge.types(), known, &reads, &also);
        let outcome = memory.function(index, &key).unwrap_or_else(|| {
            let mut own = BTreeSet::new();
            typed_function(
                judge,
                function,
                calls,
                (known, unknown),
                (&mut scratch, &mut own),
            );
            let outcome = Rc::new(Outcome::taken(&mut scratch, &mut own));
            memory.keep_function(index, key, Rc::clone(&outcome));
            outcome
        });
        outcome.added(next, partial);
    }
}

/// Types every declaration but the `unknown` ones, round after round until nothing
/// changes: each from what the round before knew. Returns what is known, and the
/// declarations to give up on: a parameter some call of which has no type, and what
/// still changed in the last round (a type that grows without end).
fn rounds(
    inputs: &Inputs<'_, '_>,
    unknown: &BTreeSet<usize>,
    types: &mut Types,
    memory: &mut Memory,
) -> (Facts, BTreeSet<usize>) {
    let bindings = inputs.bindings;
    // Enough rounds for a chain of declarations each known from the next: a
    // function takes two, one for what it returns and one for its type.
    let chain = bindings.declarations.len() + inputs.functions.len();
    let last = chain.max(ROUNDS);
    let mut known = inputs.facts.clone();
    // What is mutated says which narrowings a call undoes.
    known.mutated.clone_from(inputs.mutated);
    // A function that calls itself returns, to begin with, nothing at all.
    let names = inputs
        .functions
        .iter()
        .map(|function| (function.name, TypeId::NEVER));
    known
        .returns
        .extend(names.filter(|(name, _)| !unknown.contains(name)));
    let mut dropped = BTreeSet::new();
    for round in 0..=last {
        let mut next = inputs.facts.clone();
        next.mutated.clone_from(inputs.mutated);
        let mut partial = BTreeSet::new();
        let mut judge = Typer::prepared(inputs.prepared, &known, types);
        // What stands for the members of the classes comes after the declarations.
        let members = inputs.bindings.declarations.len();
        memory.look(judge.types(), (&known, unknown), (members, inputs.extent));
        let before = (&known, unknown);
        declared_pass(inputs, before, round, &mut judge, memory, &mut next);
        let called = member_pass(inputs, &known, &mut judge, memory);
        let into = (&mut next, &mut partial);
        function_pass(inputs, before, &mut judge, memory, &called, into);
        // A key that is assigned `undefined` holds it, or what it held (US-120).
        for (&at, keys) in inputs.cleared {
            let held = next.declarations.get(&at).copied();
            let emptied = held.map(|held| emptied(&mut judge, held, keys));
            next.declarations
                .extend(emptied.map(|emptied| (at, emptied)));
        }
        let found = judge.classes(inputs.classes, (&known, unknown), (&mut next, &mut partial));
        let all = 0..inputs.extent;
        let mut changed: Vec<usize> = all
            .filter(|at| {
                next.declarations.get(at) != known.declarations.get(at)
                    || next.returns.get(at) != known.returns.get(at)
            })
            .collect();
        // A class changes with what is known of it beyond its type.
        let reshaped =
            |class: &&Class<'_>| found.classes.get(&class.id) != known.classes.get(&class.id);
        let reshaped = inputs.classes.iter().filter(reshaped);
        changed.extend(reshaped.map(|class| class.declaration));
        // The tables of the classes go on from the round before, and are written
        // where they are: the classes of the file are worked out anew, no other
        // changes, and a table is copied once at most, when a class first does.
        std::mem::swap(&mut next.fields, &mut known.fields);
        std::mem::swap(&mut next.methods, &mut known.methods);
        std::mem::swap(&mut next.classes, &mut known.classes);
        std::mem::swap(&mut next.class_names, &mut known.class_names);
        std::mem::swap(&mut next.superclass, &mut known.superclass);
        set_down(&found, &mut next);
        known = next;
        if changed.is_empty() || round == last {
            // Still changing in the last round: a type that grows without end.
            dropped = partial;
            dropped.extend(changed);
            break;
        }
    }
    (known, dropped)
}

/// Records in `known` what the file passes to the functions it imports, for the
/// other files of the program.
fn outgoing(
    (prepared, bindings): (&Prepared<'_>, &Bindings),
    known: &mut Facts,
    types: &mut Types,
    (calls, beyond): (&[Call<'_>], &[Beyond<'_>]),
) {
    let mut passed = Vec::new();
    let facts = known.clone();
    let mut judge = Typer::prepared(prepared, &facts, types);
    let imported = calls
        .iter()
        .filter(|call| bindings.declarations[call.callee].kind == DeclKind::Import);
    let imported = imported.map(|call| (call.callee, (0, 0, None), &call.passed));
    let further = beyond.iter().map(|call| {
        let far = (call.depth, call.waited, call.member.as_ref());
        (call.callee, far, &call.passed)
    });
    for (callee, (depth, waited, member), given) in imported.chain(further) {
        for (position, argument) in given.iter().enumerate() {
            let ty = judge.site_type(*argument).0;
            let ty = ty.map(|ty| judge.loosened(ty));
            passed.extend(ty.map(|ty| Passed {
                callee,
                position,
                depth,
                waited,
                member: member.cloned(),
                site: Site {
                    path: Arc::clone(&judge.path),
                    span: element_span_of(argument),
                    ty,
                },
            }));
        }
    }
    known.passed = passed;
}

/// The type of each `const` and `let` of the file that has a value, added to `facts`:
/// the declarations whose type can be told from the expressions [`Typer`] types and
/// from one another.
#[must_use]
pub fn infer_bindings(
    source: &SourceFile,
    tree: &SyntaxTree,
    bindings: &Bindings,
    facts: &Facts,
    types: &mut Types,
) -> Facts {
    let file = (source, tree, bindings);
    infer_bindings_with(file, facts, types, &mut Memory::default())
}

/// [`infer_bindings`], with what an earlier typing of the same file remembers: a
/// file typed again from facts that are mostly as they were is mostly not typed
/// again. The memory is of one file, and of one interner of types.
#[must_use]
pub fn infer_bindings_with(
    (source, tree, bindings): (&SourceFile, &SyntaxTree, &Bindings),
    facts: &Facts,
    types: &mut Types,
    memory: &mut Memory,
) -> Facts {
    let reading = Reading::new(source, tree, bindings);
    infer_reading(&reading, facts, types, memory)
}

/// A file as every typing of it reads it, whatever is known when it is typed:
/// what its bindings are given, what it does to them, its functions and its calls.
/// A file of a program is typed once a round, and read once for them all.
pub(crate) struct Reading<'a> {
    source: &'a SourceFile,
    tree: &'a SyntaxTree,
    bindings: &'a Bindings,
    prepared: Prepared<'a>,
    given: BTreeMap<usize, Vec<Given<'a>>>,
    /// The bindings that have no type for how they are written.
    unknown: BTreeSet<usize>,
    uses: crate::mutation::Uses<'a>,
    functions: Vec<Declared<'a>>,
    calls: Vec<Call<'a>>,
    /// The calls of what calls of its imports give.
    beyond: Vec<Beyond<'a>>,
    /// The function each of its functions gives, when it returns one by name.
    returned: crate::functions::Returned,
    /// The names that are what a call gives.
    aliases: crate::functions::Given,
    /// The parameters of the arrow each function gives where it is written.
    arrows: crate::functions::Arrows,
    /// The functions that are `async`.
    promised: BTreeSet<usize>,
    /// What is passed at each call of what a function gives.
    gave: BTreeMap<usize, Vec<Vec<Element<'a>>>>,
    /// What stands for each parameter that is a pattern, by where it begins.
    patterns: BTreeMap<usize, usize>,
    /// Its classes, with every function and call of the file: found when it is
    /// first typed, by the classes its declarations are then said to name. Every
    /// typing of one reading is to say the same of them.
    classed: OnceCell<crate::classes::Collected<'a>>,
}

impl<'a> Reading<'a> {
    /// Reads the file `source`, whose names `bindings` resolved.
    pub(crate) fn new(
        source: &'a SourceFile,
        tree: &'a SyntaxTree,
        bindings: &'a Bindings,
    ) -> Self {
        let patterns = patterns_of(tree, bindings);
        let collector = collected(source, tree, bindings, &patterns);
        // A binding written in a way that is not followed here has no type yet.
        let unfollowed = bindings.references.iter().filter(|reference| {
            reference.write && !collector.handled.contains(&reference.span.byte_start)
        });
        let mut unknown: BTreeSet<usize> = unfollowed
            .filter_map(|reference| reference.declaration)
            .collect();
        // So has one that is assigned without a value it is declared with (a loop's).
        let undeclared = collector.given.iter().filter(|(_, given)| {
            !given
                .iter()
                .any(|given| matches!(given, Given::Declared(..)))
        });
        unknown.extend(undeclared.map(|(at, _)| *at));
        let found = declared_in(source, tree, bindings, &patterns);
        let given = collector.given;
        Self {
            source,
            tree,
            bindings,
            prepared: Prepared::new(source, tree, bindings),
            given,
            unknown,
            patterns,
            uses: uses_of(source, tree, bindings),
            functions: found.functions,
            calls: found.calls,
            beyond: found.beyond,
            returned: found.returned,
            aliases: found.given,
            arrows: found.arrows,
            promised: found.promised,
            gave: found.gave,
            classed: OnceCell::new(),
        }
    }
}

impl<'a> Reading<'a> {
    /// The classes of the file, by the classes `class_of` says its declarations
    /// name, with every function and call of the file put with theirs.
    fn with_classes(&self, class_of: &BTreeMap<usize, ClassId>) -> crate::classes::Collected<'a> {
        let (source, tree, bindings) = (self.source, self.tree, self.bindings);
        let mut collected = classes_in(source, tree, bindings, class_of, &self.patterns);
        let of_classes = std::mem::replace(&mut collected.functions, self.functions.clone());
        collected.functions.extend(of_classes);
        let of_classes = std::mem::replace(&mut collected.calls, self.calls.clone());
        collected.calls.extend(of_classes);
        // What a member that is an object's gives is told by the file already.
        collected.returned = returned_in(&collected.functions, bindings, source);
        let members = self.returned.iter();
        let members = members.map(|(name, gives)| (*name, gives.clone()));
        collected.returned.extend(members);
        collected
    }

    /// What the file does to its bindings.
    pub(crate) fn uses(&self) -> &crate::mutation::Uses<'a> {
        &self.uses
    }
}

/// What stands for each parameter of `functions` that is a pattern, by its
/// function and its place.
fn patterned(functions: &[Declared<'_>]) -> BTreeMap<(usize, usize), usize> {
    let each = functions.iter().flat_map(|function| {
        let plain = function
            .parameters
            .iter()
            .filter(|parameter| !parameter.rest);
        let slots = plain
            .enumerate()
            .filter_map(|(place, parameter)| Some((place, parameter.pattern?)));
        slots.map(|(place, slot)| ((function.name, place), slot))
    });
    each.collect()
}

/// [`infer_bindings_with`], of a file that was read already.
pub(crate) fn infer_reading(
    reading: &Reading<'_>,
    facts: &Facts,
    types: &mut Types,
    memory: &mut Memory,
) -> Facts {
    let (tree, bindings) = (reading.tree, reading.bindings);
    let (uses, prepared) = (&reading.uses, &reading.prepared);
    // What the file mutates, with what `facts` says is mutated from elsewhere.
    let outright: BTreeSet<usize> = uses.direct.union(&facts.mutated).copied().collect();
    let parameter = |callee: usize, place: usize| uses.taking(callee, place);
    let mutated = settled(outright, &uses.calls, &parameter);
    let mut unknown = reading.unknown.clone();
    // What `facts` holds already is not worked out again.
    let given = reading.given.iter();
    let given: BTreeMap<usize, &Vec<Given<'_>>> = given
        .filter(|(at, _)| !facts.declarations.contains_key(at))
        .map(|(at, given)| (*at, given))
        .collect();
    let followed: Vec<usize> = given
        .keys()
        .copied()
        .filter(|at| !unknown.contains(at))
        .collect();
    // The classes of the file: each a class of its own, with its static side after
    // it, past every class `facts` knows already.
    let mut facts = facts.clone();
    // The classes of the ambient library, unless a module inferred before told them.
    if !facts.classes.contains_key(&ClassId(AMBIENT_CLASSES)) {
        add_ambient_classes(&mut facts, types);
    }
    let known = facts.fields.keys();
    let known = known.chain(facts.methods.keys());
    let known = known.chain(facts.to_string.keys());
    let known = known.chain(facts.class_names.keys());
    let known = known.chain(facts.classes.keys());
    let known = known.chain(facts.superclass.keys());
    let known = known.chain(facts.superclass.values());
    let known = known.chain(facts.class_of.values());
    // The classes of the ambient library have ids of their own, past all these.
    let last = known.filter(|class| class.0 < AMBIENT_CLASSES).max();
    let mut free = last.map_or(0, |last| last.0 + 2);
    for (at, declaration) in bindings.declarations.iter().enumerate() {
        if declaration.kind == DeclKind::Class && !facts.class_of.contains_key(&at) {
            facts.class_of.insert(at, ClassId(free));
            free += 2;
        }
    }
    let collected = reading
        .classed
        .get_or_init(|| reading.with_classes(&facts.class_of));
    let (functions, calls) = (&collected.functions, &collected.calls);
    // The parameters of the file's functions: for one passed on to another, and for
    // the other files of the program.
    let listed = |function: &Declared<'_>| -> Vec<Option<usize>> {
        let plain = function
            .parameters
            .iter()
            .filter(|parameter| !parameter.rest);
        plain.map(|parameter| parameter.declaration).collect()
    };
    facts.parameters = functions
        .iter()
        .map(|function| (function.name, listed(function)))
        .collect();
    facts.patterned = patterned(functions);
    facts.returned.clone_from(&collected.returned);
    facts.given.clone_from(&reading.aliases);
    facts.arrows.clone_from(&reading.arrows);
    facts.promised.clone_from(&reading.promised);
    let facts = &facts;
    let layout = memory.layout(tree.root(), bindings, &reading.patterns);
    let inputs = Inputs {
        prepared,
        layout: &layout,
        bindings,
        facts,
        given: &given,
        followed: &followed,
        mutated: &mutated,
        fills: &uses.fills,
        cleared: &uses.cleared,
        functions,
        calls,
        gave: &reading.gave,
        classes: &collected.classes,
        keys: &collected.keys,
        extent: collected.extent,
    };
    // What cannot be settled is given up on, and the rest is settled again without
    // it, so that nothing is typed from a type that was dropped.
    let mut known = loop {
        let (settled, dropped) = rounds(&inputs, &unknown, types, memory);
        let before = unknown.len();
        unknown.extend(dropped);
        if unknown.len() == before {
            break settled;
        }
    };
    outgoing(
        (prepared, bindings),
        &mut known,
        types,
        (calls, &reading.beyond),
    );
    for at in unknown {
        known.declarations.remove(&at);
    }
    known.filled = uses.fills.keys().copied().collect();
    known.mutated = mutated;
    known
}
