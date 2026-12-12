//! Property reads and writes (SPEC.md §3.2, §4.6): `o.k`, `o?.k`, `o[k]`, `o.k = v`.
//! A read needs the key on every member of the receiver's type (E137) and gives the
//! union of what the members hold; `?.` on a receiver that is never nullish is E121;
//! a write needs the key there already (E129) and a value the key takes (E138); a
//! method is called, not read (E138). A member of a class instance is looked for in
//! its class and then in the classes that one extends; a key with a getter and no
//! setter is not written (E138).

use crate::builtins::ARRAY_METHODS;
use crate::classes::statics_of;
use crate::collections::methods_of;
use crate::expressions::{element_span_of, punct, ClassFacts, Others, Typer};
use crate::primitives::{
    is_numeric, is_string, NUMBER_METHODS, REMOVED_STRING_METHODS, STRING_METHODS,
};
use crate::removed::REMOVED_OF_FUNCTION;
use crate::typed_arrays::{ambient_class, element_of};
use sjs_diag::{Code, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, Punct};
use sjs_types::{Assignability, Builtin, ClassId, Literal, Printer, Property, Type, TypeId, VarId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What a member of a receiver's type holds at a key.
enum Held {
    /// A value of this type.
    Value(TypeId),
    /// Nothing: the key is not there.
    Missing,
    /// A method, which is called and not read: its type, when that is known.
    Method(Option<TypeId>),
    /// Not known yet: a type a later pass gives members.
    Unknown,
}

/// What a computed read gives from one member, or why it gives nothing.
enum Indexed {
    Value(TypeId),
    /// An element of an array or of a tuple, when the place is in it.
    Element(TypeId),
    /// This key is not there.
    Missing(String),
    /// The key is no literal of the member's keys, nor a place of it.
    Unreadable,
    Unknown,
}

/// Where a key of a class instance is declared.
pub(crate) enum Owner {
    /// In this class, whose type parameters are these there.
    At(ClassId, BTreeMap<VarId, TypeId>),
    /// Nowhere.
    Missing,
    /// Not known: a class nothing is known of is on the way.
    Unknown,
}

fn is_member(node: NodeRef<'_>) -> bool {
    matches!(node.kind(), NodeKind::MemberExpr | NodeKind::IndexExpr)
}

impl Typer<'_> {
    /// Whether a value of the type `from` may go where a `to` is taken (§3.3).
    pub(crate) fn assignable(&self, from: TypeId, to: TypeId) -> bool {
        let superclass = |class: ClassId| self.facts.superclass.get(&class).copied();
        Assignability::new(self.types, &superclass).assignable(from, to)
    }

    pub(crate) fn print_type(&self, id: TypeId) -> String {
        self.print(id)
    }

    pub(crate) fn members_of(&self, id: TypeId) -> Vec<TypeId> {
        self.members(id)
    }

    fn print(&self, id: TypeId) -> String {
        let name = |class: ClassId| self.class_name(class);
        Printer::new(self.types, &name).print(id)
    }

    fn members(&self, id: TypeId) -> Vec<TypeId> {
        match self.types.get(id) {
            Type::Union(members) => members.clone(),
            _ => vec![id],
        }
    }

    /// What `member` holds at `key`.
    fn held(&mut self, member: TypeId, key: &str) -> Held {
        match self.types.get(member).clone() {
            Type::Object(properties) => {
                let property = properties.iter().find(|property| property.key == key);
                property.map_or(Held::Missing, |property| Held::Value(property.ty))
            }
            // A place of a typed array holds an element.
            Type::Class(class, _) if element_of(class).is_some() && key.parse::<f64>().is_ok() => {
                Held::Value(element_of(class).unwrap_or(TypeId::NUMBER))
            }
            Type::Class(class, arguments) => match self.owner(class, &arguments, key) {
                // What the class has beyond what it lists is not known here.
                Owner::Missing if self.others_of(member) == Others::Unseen => Held::Unknown,
                Owner::Missing => Held::Missing,
                Owner::Unknown => Held::Unknown,
                Owner::At(owner, bound) => {
                    let shape = self.facts.classes.get(&owner);
                    let fields = self.facts.fields.get(&owner);
                    let field = fields.and_then(|fields| fields.get(key)).copied();
                    let getter = shape.and_then(|shape| shape.getters.get(key));
                    let signature = shape.and_then(|shape| shape.signatures.get(key)).copied();
                    let methods = self.facts.methods.get(&owner);
                    let method = methods.is_some_and(|methods| methods.contains(key));
                    match field.or(getter.copied().flatten()) {
                        Some(ty) => Held::Value(self.substituted(ty, &bound)),
                        None if method => {
                            let signature = signature.map(|ty| self.substituted(ty, &bound));
                            Held::Method(signature)
                        }
                        // Declared, with no type yet.
                        None => Held::Unknown,
                    }
                }
            },
            Type::Array { .. }
            | Type::Tuple(_)
            | Type::String
            | Type::Literal(Literal::String(_))
                if key == "length" =>
            {
                Held::Value(TypeId::INT32)
            }
            // A keyed collection has its methods, and but for a `WeakMap` its size.
            Type::Builtin(kind, _) if key == "size" && kind != Builtin::WeakMap => {
                Held::Value(TypeId::INT32)
            }
            Type::Builtin(kind, _) => {
                if methods_of(kind).contains(&key) {
                    Held::Method(None)
                } else {
                    Held::Missing
                }
            }
            // The methods of a string and of a number are called, by the built-ins;
            // they have no other key.
            ty if is_string(&ty) => {
                if STRING_METHODS.contains(&key) {
                    Held::Method(None)
                } else {
                    Held::Missing
                }
            }
            ty if is_numeric(&ty) => {
                if NUMBER_METHODS.contains(&key) {
                    Held::Method(None)
                } else {
                    Held::Missing
                }
            }
            // The methods of an array are called, by the built-ins; it has no other key.
            Type::Array { .. } | Type::Tuple(_) if ARRAY_METHODS.contains(&key) => {
                Held::Method(None)
            }
            // A place is read by an index, not here.
            Type::Array { .. } | Type::Tuple(_) if key.parse::<f64>().is_err() => Held::Missing,
            Type::Dictionary(value) => Held::Value(self.types.union([value, TypeId::UNDEFINED])),
            Type::Unknown | Type::Undefined | Type::Null => Held::Missing,
            _ => Held::Unknown,
        }
    }

    /// Where `key` is declared for an instance of `class` with the type arguments
    /// `arguments`: in the class or in the classes it extends, the nearest first.
    pub(crate) fn owner(&mut self, class: ClassId, arguments: &[TypeId], key: &str) -> Owner {
        let mut at = class;
        let mut arguments = arguments.to_vec();
        let mut seen = Vec::new();
        while !seen.contains(&at) {
            seen.push(at);
            let shape = self.facts.classes.get(&at);
            let params = shape.map(|shape| shape.params.clone());
            let params = params.unwrap_or_default().into_iter();
            let bound: BTreeMap<VarId, TypeId> = params.zip(arguments).collect();
            let fields = self.facts.fields.get(&at);
            let methods = self.facts.methods.get(&at);
            let declared = fields.is_some_and(|fields| fields.contains_key(key))
                || methods.is_some_and(|methods| methods.contains(key))
                || shape.is_some_and(|shape| shape.declared.contains(key));
            if declared {
                return Owner::At(at, bound);
            }
            if fields.is_none() {
                return Owner::Unknown;
            }
            let Some(base) = self.facts.superclass.get(&at).copied() else {
                break;
            };
            // What the class extended is given for its type parameters.
            let passed = shape.map_or(Some(Vec::new()), |shape| shape.base_arguments.clone());
            let Some(passed) = passed else {
                return Owner::Unknown;
            };
            arguments = Vec::new();
            for ty in passed {
                arguments.push(self.substituted(ty, &bound));
            }
            at = base;
        }
        Owner::Missing
    }

    /// What `member` takes at `key` when it is written: what its setter takes, when
    /// it has one; `None` when it has a getter alone, and is not written.
    fn taking(&mut self, member: TypeId, key: &str) -> Option<Held> {
        if let Type::Class(class, arguments) = self.types.get(member).clone() {
            if let Owner::At(owner, bound) = self.owner(class, &arguments, key) {
                let shape = self.facts.classes.get(&owner);
                let setter = shape.and_then(|shape| shape.setters.get(key)).copied();
                let got = shape.is_some_and(|shape| shape.getters.contains_key(key));
                match (setter, got) {
                    (Some(Some(taken)), _) => {
                        return Some(Held::Value(self.substituted(taken, &bound)))
                    }
                    (Some(None), _) => return Some(Held::Unknown),
                    (None, true) => return None,
                    (None, false) => {}
                }
            }
        }
        Some(self.held(member, key))
    }

    /// What is read from a value of the type `from` at `key`, when it holds a value
    /// there.
    pub(crate) fn read(&mut self, from: TypeId, key: &str) -> Option<TypeId> {
        match self.held(from, key) {
            Held::Value(ty) => Some(ty),
            _ => None,
        }
    }

    /// What is known of the class a type is an instance of.
    fn shape_of(&self, instance: TypeId) -> Option<&ClassFacts> {
        match self.types.get(instance) {
            Type::Class(class, _) => self.facts.classes.get(class).map(Arc::as_ref),
            _ => None,
        }
    }

    /// What a value of the type `instance` is taken to have beyond what its class
    /// declares.
    fn others_of(&self, instance: TypeId) -> Others {
        let shape = self.shape_of(instance);
        shape.map_or(Others::Missing, |shape| shape.others)
    }

    /// Whether the language removes the member `key` from values of the type
    /// `instance`.
    fn removes(&self, instance: TypeId, key: &str) -> bool {
        let shape = self.shape_of(instance);
        let removed = shape.is_some_and(|shape| shape.removed.contains(key));
        removed || self.others_of(instance) == Others::Removed
    }

    /// What is said of the member `key` when the language removes it from values of
    /// the type `instance`: of a string and of a function with what is written in
    /// its stead.
    fn removal(&mut self, instance: TypeId, key: &str) -> Option<String> {
        let (table, section): (&[(&str, &str)], &str) = match self.types.get(instance) {
            Type::Function(_) => (&REMOVED_OF_FUNCTION, "§12"),
            ty if is_string(ty) => (&REMOVED_STRING_METHODS, "§6.1"),
            _ => (&[], ""),
        };
        let instead = table.iter().find(|(removed, _)| *removed == key);
        if let Some((_, instead)) = instead {
            return Some(format!(
                "`{key}` is removed: write {instead} (SPEC.md {section})"
            ));
        }
        let missing = matches!(self.held(instance, key), Held::Missing);
        let gone = missing && self.removes(instance, key);
        gone.then(|| {
            format!(
                "`{key}` is removed from `{}` (SPEC.md §6.1)",
                self.print(instance)
            )
        })
    }

    /// Whether a value of the type `instance` has a method `name`.
    pub(crate) fn has_method(&mut self, instance: TypeId, name: &str) -> bool {
        matches!(self.held(instance, name), Held::Method(_))
    }

    /// What the `length` of a value of the type `instance` is, when it has one.
    pub(crate) fn length_of(&mut self, instance: TypeId) -> Option<TypeId> {
        match self.held(instance, "length") {
            Held::Value(ty) => Some(ty),
            _ => None,
        }
    }

    /// Whether `element` is a name of the ambient library: one the file does not
    /// declare.
    pub(crate) fn is_global(&self, element: &Element<'_>) -> bool {
        let reference = self.references.get(&element_span_of(element).byte_start);
        reference.is_some_and(|&at| self.bindings.references[at].declaration.is_none())
    }

    /// Whether a value of the type `instance` is known to have nothing at `key`.
    pub(crate) fn lacks(&mut self, instance: TypeId, key: &str) -> bool {
        matches!(self.held(instance, key), Held::Missing)
    }

    /// The type of the method `name` of a value of the type `instance`, when it has
    /// that method and its type is known.
    pub(crate) fn method_of(&mut self, instance: TypeId, name: &str) -> Option<TypeId> {
        match self.held(instance, name) {
            Held::Method(signature) => signature,
            _ => None,
        }
    }

    /// A type that takes any number where it takes an `int32`: `int32` is inferred,
    /// never asked for.
    pub(crate) fn any_number(&mut self, taken: TypeId) -> TypeId {
        let members = self.members(taken);
        let wider = members.into_iter().map(|member| {
            if member == TypeId::INT32 {
                TypeId::NUMBER
            } else {
                member
            }
        });
        self.types.union(wider)
    }

    /// The class a name names, when `element` is the name of one.
    fn named_class(&self, element: &Element<'_>) -> Option<ClassId> {
        let Element::Token(name) = element else {
            return None;
        };
        let reference = self.references.get(&name.token().span.byte_start);
        let declared = reference.and_then(|&at| self.bindings.references[at].declaration);
        // A class of the ambient library that has static members is named by a
        // global.
        let text = self.source.slice(&name.token().span).unwrap_or_default();
        let ambient = reference.filter(|_| declared.is_none());
        let ambient = ambient.and_then(|_| ambient_class(text));
        let ambient = ambient.filter(|class| self.facts.classes.contains_key(&statics_of(*class)));
        let own = declared.and_then(|declared| self.facts.class_of.get(&declared).copied());
        own.or(ambient)
    }

    /// The keys a type names, when it is a literal or a union of literals.
    fn keys(&self, id: TypeId) -> Option<Vec<String>> {
        let key = |member: &TypeId| match self.types.get(*member) {
            Type::Literal(Literal::String(value)) => Some(value.clone()),
            Type::Literal(Literal::Number(value)) => Some(value.text()),
            Type::Literal(Literal::BigInt(value)) => Some(value.decimal()),
            Type::Literal(Literal::Boolean(value)) => Some(value.to_string()),
            _ => None,
        };
        self.members(id).iter().map(key).collect()
    }

    /// What `member[key]` gives, for a key of type `key`.
    fn indexed(&mut self, member: TypeId, key: TypeId) -> Indexed {
        let wide = self.widened(key);
        let is_number = [TypeId::NUMBER, TypeId::INT32].contains(&wide);
        let or_absent = |typer: &mut Self, ty: TypeId| {
            Indexed::Value(typer.types.union([ty, TypeId::UNDEFINED]))
        };
        match self.types.get(member).clone() {
            Type::Class(class, _) if element_of(class).is_some() && is_number => {
                or_absent(self, element_of(class).unwrap_or(TypeId::NUMBER))
            }
            Type::Object(_) | Type::Class(..) => {
                let Some(keys) = self.keys(key) else {
                    return Indexed::Unreadable;
                };
                let mut values = Vec::new();
                for key in keys {
                    match self.held(member, &key) {
                        Held::Value(ty) => values.push(ty),
                        Held::Missing => return Indexed::Missing(key),
                        Held::Method(_) | Held::Unknown => return Indexed::Unknown,
                    }
                }
                Indexed::Value(self.types.union(values))
            }
            Type::Tuple(elements) if is_number => {
                // A literal place in range is that element; any other may be absent.
                let places = self.keys(key).unwrap_or_default();
                let exact: Option<Vec<TypeId>> = places
                    .iter()
                    .map(|place| {
                        place
                            .parse::<usize>()
                            .ok()
                            .and_then(|at| elements.get(at).copied())
                    })
                    .collect();
                if let Some(exact) = exact.filter(|exact| !exact.is_empty()) {
                    Indexed::Value(self.types.union(exact))
                } else {
                    Indexed::Element(self.types.union(elements))
                }
            }
            Type::Array { element, .. } if is_number => Indexed::Element(element),
            Type::String | Type::Literal(Literal::String(_)) if is_number => {
                or_absent(self, TypeId::STRING)
            }
            Type::Dictionary(value) if wide == TypeId::STRING => or_absent(self, value),
            Type::Tuple(_)
            | Type::Array { .. }
            | Type::String
            | Type::Literal(Literal::String(_))
            | Type::Dictionary(_)
            | Type::Unknown
            | Type::Undefined
            | Type::Null => Indexed::Unreadable,
            _ => Indexed::Unknown,
        }
    }

    /// The type of what a member access reads from, without `undefined` and `null`
    /// when it is read by `?.`, and whether a `?.` so far may have found nothing.
    /// E121 for a `?.` on a receiver that is never nullish.
    pub(crate) fn receiver(&mut self, node: NodeRef<'_>, first: bool) -> Option<(TypeId, bool)> {
        let children: Vec<Element<'_>> = node.children().collect();
        // What a call is being typed from reads from the same thing each time
        // it is asked: it is typed once for the call.
        let span = node.span();
        let reached = self.reached.last();
        let reached = reached.filter(|(at, _)| *at == (span.byte_start, span.byte_end));
        let (receiver, short) = match reached {
            Some((_, reached)) => *reached,
            None => self.reach(node),
        }?;
        if punct(children.get(1)) != Some(Punct::QuestionDot) {
            return Some((receiver, short));
        }
        let present = self.present(receiver);
        if present == receiver {
            let message = format!(
                "`?.` on a `{}`, which is never `undefined` or `null`: write `.` (SPEC.md §8.1)",
                self.print(receiver)
            );
            self.report(first, Code::E121, element_span_of(&children[1]), message);
        }
        // Only a receiver that may be absent ends the chain early.
        Some((present, short || present != receiver))
    }

    /// The type of what a member access reads from, as it is written: before its
    /// `?.` is counted in.
    pub(crate) fn reach(&mut self, node: NodeRef<'_>) -> Option<(TypeId, bool)> {
        node.children().next().and_then(|child| match child {
            Element::Node(inner) if is_member(inner) => self.chain(inner),
            // A class by name: what its static members are members of.
            other => {
                let class = self.named_class(&other);
                let side = class.map(|class| self.instance(statics_of(class)));
                side.or_else(|| self.type_of(other)).map(|ty| (ty, false))
            }
        })
    }

    /// The key of `o.key`, and where it is written: a private name with its `#`.
    pub(crate) fn key_of(&self, node: NodeRef<'_>) -> (String, Span) {
        let key = node.tokens().last();
        let span = key.map_or(node.span(), |key| key.span);
        let text = self.source.slice(&span).unwrap_or_default();
        (text.to_owned(), span)
    }

    /// The type a member access gives, before a `?.` earlier in its chain is counted
    /// in, and whether one may have found nothing: then the whole chain is
    /// `undefined`, which the end of the chain adds, so `a?.b.c` reads `c` from `b`.
    pub(crate) fn chain(&mut self, node: NodeRef<'_>) -> Option<(TypeId, bool)> {
        let first = self.first_time(node);
        let (receiver, short) = self.receiver(node, first)?;
        let members = self.members(receiver);
        let mut values = Vec::new();
        let mut known = true;
        if node.kind() == NodeKind::MemberExpr {
            let (key, span) = self.key_of(node);
            // What is removed from one value this may be is removed, whatever the
            // others have.
            let removal = members
                .iter()
                .find_map(|&member| self.removal(member, &key));
            if let Some(message) = removal {
                self.report(first, Code::E133, span, message);
                return None;
            }
            for member in members {
                match self.held(member, &key) {
                    Held::Value(ty) => values.push(ty),
                    Held::Unknown => known = false,
                    Held::Missing => {
                        let message = format!(
                            "`{key}` is not a key of `{}`: every value this may be must have it (SPEC.md §3.2)",
                            self.print(member)
                        );
                        // Of a name: with what says what the name is.
                        let read = node.children().next();
                        let name = read.filter(|read| matches!(read, Element::Token(_)));
                        let operands: Vec<Element<'_>> = name.into_iter().collect();
                        self.report_about(first, Code::E137, span, message, &operands);
                        return None;
                    }
                    Held::Method(signature) => {
                        // A method is read only to be called on the spot.
                        let parent = node
                            .parent()
                            .filter(|parent| parent.kind() == NodeKind::CallExpr);
                        let called = parent
                            .is_some_and(|call| call.span().byte_start == node.span().byte_start);
                        if !called {
                            let message = format!(
                                "the method `{key}` is read as a value: call it, or wrap the call in an arrow (SPEC.md §12)"
                            );
                            self.report(first, Code::E138, span, message);
                            return None;
                        }
                        known &= signature.is_some();
                        values.extend(signature);
                    }
                }
            }
        } else {
            let children: Vec<Element<'_>> = node.children().collect();
            let written = children.iter().rev().nth(1).copied();
            let key = written.and_then(|written| self.type_of(written))?;
            let at = written.as_ref().map_or(node.span(), element_span_of);
            let mut elements = Vec::new();
            for member in members.iter().copied() {
                if let Indexed::Element(ty) = self.indexed(member, key) {
                    elements.push(ty);
                }
            }
            // A place not shown to be in the array may hold nothing (US-115).
            if !elements.is_empty() && !self.dense_read(node) {
                values.push(TypeId::UNDEFINED);
            }
            values.extend(elements);
            for member in members {
                let why = match self.indexed(member, key) {
                    Indexed::Value(ty) => {
                        values.push(ty);
                        continue;
                    }
                    Indexed::Element(_) => continue,
                    Indexed::Unknown => {
                        known = false;
                        continue;
                    }
                    Indexed::Missing(key) => format!(
                        "`{key}` is not a key of `{}`: every key this may be must be one (SPEC.md §4.6)",
                        self.print(member)
                    ),
                    Indexed::Unreadable => format!(
                        "a `{}` is not read by a `{}`: a computed read takes a literal of the keys, or a number for an array (SPEC.md §4.6)",
                        self.print(member),
                        self.print(key)
                    ),
                };
                self.report(first, Code::E137, at, why);
                return None;
            }
        }
        let read = known.then(|| self.types.union(values))?;
        Some((self.narrowed(&Element::Node(node), read), short))
    }

    /// `Object.keys(shape)` of a shape of these properties: an array of its keys,
    /// each a literal; `Object.entries(shape)`: an array of `[key, value]` tuples.
    pub(crate) fn keys_of(&mut self, properties: Vec<Property>, entries: bool) -> TypeId {
        let mut elements = Vec::new();
        for Property { key, ty, .. } in properties {
            let key = self.types.literal(Literal::String(key));
            let entry = if entries {
                self.types.intern(Type::Tuple(vec![key, ty]))
            } else {
                key
            };
            elements.push(entry);
        }
        let element = self.types.union(elements);
        self.types.intern(Type::Array {
            element,
            mutated: false,
        })
    }

    /// Judges `target = value` and the like, where `target` is `o.k` or `o[k]`: the
    /// key must be there on every member (E129), and for `=` the value must be one
    /// the key takes (E138; a key that holds an `int32` takes any number).
    fn write(&mut self, target: NodeRef<'_>, value: Option<Element<'_>>) {
        let first = self.first_time(target);
        let Some((receiver, _)) = self.receiver(target, first) else {
            return;
        };
        let children: Vec<Element<'_>> = target.children().collect();
        let (keys, span) = if target.kind() == NodeKind::MemberExpr {
            let (key, span) = self.key_of(target);
            (Some(vec![key]), Some(span))
        } else {
            let written = children.iter().rev().nth(1).copied();
            let key = written.and_then(|written| self.type_of(written));
            (
                key.and_then(|key| self.keys(key)),
                written.as_ref().map(element_span_of),
            )
        };
        let (Some(keys), Some(span)) = (keys, span) else {
            return;
        };
        // The length of an array is what is in it (SPEC.md §4.6).
        let sized = self
            .members(receiver)
            .into_iter()
            .any(|member| matches!(self.types.get(member), Type::Array { .. } | Type::Tuple(_)));
        if sized && keys == ["length"] {
            let message =
                "assigning `length` is removed: use `splice` or `toSpliced` (SPEC.md §4.6)";
            self.report(first, Code::E133, span, message.to_owned());
            return;
        }
        let mut takes = Vec::new();
        for member in self.members(receiver) {
            for key in &keys {
                let shape = self.shape_of(member);
                if shape.is_some_and(|shape| shape.unwritten.contains(key)) {
                    let message = format!(
                        "assigning `{key}` of a `{}` is removed (SPEC.md §6.1)",
                        self.print(member)
                    );
                    self.report(first, Code::E133, span, message);
                    return;
                }
                match self.taking(member, key) {
                    Some(Held::Value(ty)) => takes.push(ty),
                    None => {
                        let message = format!(
                            "`{key}` has a getter and no setter: it is read, not written (SPEC.md §4.5)"
                        );
                        self.report(first, Code::E138, span, message);
                        return;
                    }
                    Some(Held::Missing) => {
                        let message = format!(
                            "`{key}` is not a key of `{}`: a key is not added after the object is made (SPEC.md §3.2)",
                            self.print(member)
                        );
                        self.report(first, Code::E129, span, message);
                        return;
                    }
                    Some(Held::Method(_) | Held::Unknown) => return,
                }
            }
        }
        let Some((value, given)) = value.and_then(|value| Some((value, self.type_of(value)?)))
        else {
            return;
        };
        for taken in takes {
            let wider = self.any_number(taken);
            if !self.assignable(given, wider) {
                let message = format!(
                    "a `{}` is assigned to `{}`, which holds a `{}` (SPEC.md §3.2)",
                    self.print(given),
                    keys.join("` or `"),
                    self.print(taken)
                );
                self.report(first, Code::E138, element_span_of(&value), message);
                return;
            }
        }
    }

    /// Judges `node` when it reads or writes a member: a write when it is the target
    /// of an assignment or of `++`/`--`, a read anywhere else.
    pub(crate) fn member_access(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let writes = matches!(
            node.kind(),
            NodeKind::AssignExpr | NodeKind::UpdateExpr | NodeKind::ForUpdate
        );
        let target = children.iter().find_map(|child| match child {
            Element::Node(target) if writes && is_member(*target) => Some(*target),
            _ => None,
        });
        // The target is what comes before the operator, or all there is with `++`.
        let operator = children
            .iter()
            .position(|child| punct(Some(child)).is_some());
        let target = target.filter(|target| {
            let first = children
                .first()
                .is_some_and(|first| element_span_of(first) == target.span());
            first || children.len() == 2
        });
        if let Some(target) = target {
            let plain = operator.and_then(|at| punct(children.get(at))) == Some(Punct::Eq);
            let value = children.last().copied().filter(|_| plain);
            self.write(target, value);
        } else if is_member(node) {
            self.chain(node);
        }
    }
}
