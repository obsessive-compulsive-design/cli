//! Frozen values (SPEC.md §3.4). `Object.freeze(x)` freezes what `x` holds: from
//! there on along the control flow, and for a binding it is given to, a write to a
//! key or a place of it, a method that mutates it and a call that passes it to a
//! parameter the function mutates are E122. A class an instance of which is frozen
//! assigns no field outside its constructor. The freeze is shallow: what a key
//! holds is written to as before.
//!
//! A `const` given an object or an array literal that the program never mutates and
//! never freezes is S020: a candidate for `Object.freeze`, which the finding shows
//! and no tool applies.

use crate::expressions::{element_span_of, punct, Facts, Typer};
use crate::mutation::{arguments, MUTATING};
use crate::narrowing::{owner_of, range_of, Flow, Range};
use sjs_bind::{running, Bindings, ENTRY};
use sjs_diag::{Code, Diagnostic, Diagnostics, SourceFile, Span};
use sjs_syntax::{Element, Keyword, NodeKind, NodeRef, SyntaxTree, TokenKind};
use sjs_types::{ClassId, Type, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The methods that change the array they are called on, which a frozen one refuses.
const RESHAPING: [&str; 9] = [
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];

/// What a file freezes and writes to, wherever.
struct Told {
    /// The declaration of each declared name, by where the name begins.
    declared_at: BTreeMap<usize, usize>,
    /// The declarations frozen somewhere: passed to `Object.freeze`, or given what
    /// it returns.
    ever: BTreeSet<usize>,
    /// The declarations written through: a key or a place of what they hold, however
    /// deep, or a mutating method on it.
    written: BTreeSet<usize>,
    /// The classes an instance of which is frozen.
    classes: BTreeSet<ClassId>,
}

/// The frozen declarations at each node of a graph; `None` where control does not
/// come.
type Reached = Vec<Option<BTreeSet<usize>>>;

/// What is known of what a file freezes, worked out when it is first asked.
#[derive(Default)]
pub(crate) struct Frozen {
    told: Option<Rc<Told>>,
    flows: BTreeMap<Range, Rc<Reached>>,
}

/// What a binding is given.
#[derive(Clone, Copy)]
enum Source {
    /// What `Object.freeze` returns.
    Frozen,
    /// What another binding holds.
    Name(usize),
    Other,
}

/// What a node does to what is frozen.
#[derive(Clone, Copy)]
enum Effect {
    Freeze(usize),
    Bind(usize, Source),
}

/// What is frozen once the effects of each node have gone along every edge.
fn spread(flow: &Flow, effects: &[Vec<Effect>], reached: Reached) -> Reached {
    let mut next = reached.clone();
    for at in 0..next.len() {
        let Some(mut frozen) = next[at].clone() else {
            continue;
        };
        for effect in &effects[at] {
            match *effect {
                Effect::Freeze(name) | Effect::Bind(name, Source::Frozen) => {
                    frozen.insert(name);
                }
                Effect::Bind(name, Source::Name(other)) if frozen.contains(&other) => {
                    frozen.insert(name);
                }
                Effect::Bind(name, _) => {
                    frozen.remove(&name);
                }
            }
        }
        for &(to, _) in &flow.leaving[at] {
            let meeting = next[to].get_or_insert_with(BTreeSet::new);
            meeting.extend(frozen.iter().copied());
        }
    }
    if next == reached {
        reached
    } else {
        spread(flow, effects, next)
    }
}

impl Typer<'_> {
    /// The declaration a name refers to, when `element` is a name.
    fn named(&self, element: &Element<'_>) -> Option<usize> {
        let Element::Token(name) = element else {
            return None;
        };
        let reference = self.references.get(&name.token().span.byte_start);
        reference.and_then(|&at| self.bindings.references[at].declaration)
    }

    /// What `Object.freeze(x)` is passed, when `node` is that call.
    pub(crate) fn freezes<'t>(&self, node: NodeRef<'t>) -> Option<Element<'t>> {
        let parts: Vec<Element<'t>> = node.children().collect();
        let callee = parts
            .first()
            .filter(|_| node.kind() == NodeKind::CallExpr)?;
        let text = self.source.slice(&element_span_of(callee));
        let is_freeze = text == Some("Object.freeze") && self.is_global(callee);
        arguments(&parts).first().copied().filter(|_| is_freeze)
    }

    /// What `target = value` or `const target = value` gives its target.
    fn source_of(&self, value: Option<&Element<'_>>) -> Source {
        let frozen = matches!(value, Some(Element::Node(call)) if self.freezes(*call).is_some());
        let name = value.and_then(|name| self.named(name));
        if frozen {
            Source::Frozen
        } else {
            name.map_or(Source::Other, Source::Name)
        }
    }

    /// The binding a node gives a value to, with the value: `const name = value`,
    /// `let name = value`, `name = value`.
    fn given_by<'t>(&self, node: NodeRef<'t>, told: &Told) -> Option<(usize, Option<Element<'t>>)> {
        let parts: Vec<Element<'t>> = node.children().collect();
        match (node.kind(), parts.as_slice()) {
            (
                NodeKind::ConstDecl | NodeKind::LetDecl,
                [_, Element::Token(name), Element::Node(given)],
            ) => {
                let declared = told.declared_at.get(&name.token().span.byte_start);
                declared.map(|&declared| (declared, given.children().last()))
            }
            // Only `=` gives an object to a name: any other assignment works on
            // numbers and texts, which nothing freezes.
            (NodeKind::AssignExpr, [target, _, value]) => {
                self.named(target).map(|target| (target, Some(*value)))
            }
            _ => None,
        }
    }

    /// What the file freezes and writes to, read once.
    fn frozen_told(&mut self, from: NodeRef<'_>) -> Rc<Told> {
        if let Some(told) = &self.narrowing.frozen.told {
            return Rc::clone(told);
        }
        let declarations = self.bindings.declarations.iter().enumerate();
        let mut told = Told {
            declared_at: declarations
                .map(|(at, declared)| (declared.span.byte_start, at))
                .collect(),
            ever: BTreeSet::new(),
            written: BTreeSet::new(),
            classes: BTreeSet::new(),
        };
        let root = std::iter::successors(Some(from), |node| node.parent()).last();
        let mut pending: Vec<NodeRef<'_>> = root.into_iter().collect();
        while let Some(node) = pending.pop() {
            let parts: Vec<Element<'_>> = node.children().collect();
            pending.extend(parts.iter().filter_map(|part| match part {
                Element::Node(inner) => Some(*inner),
                Element::Token(_) => None,
            }));
            if let Some(frozen) = self.freezes(node) {
                told.ever.extend(self.named(&frozen));
                let ty = self.type_of(frozen);
                let members = ty.map(|ty| self.members_of(ty)).unwrap_or_default();
                told.classes.extend(members.iter().filter_map(
                    |member| match self.types.get(*member) {
                        Type::Class(class, _) => Some(*class),
                        _ => None,
                    },
                ));
            }
            let given = self.given_by(node, &told);
            let frozen =
                given.filter(|(_, value)| matches!(self.source_of(value.as_ref()), Source::Frozen));
            told.ever.extend(frozen.map(|(target, _)| target));
            // What a mutating method is called on, however deep: a write through
            // what a key holds. And what is assigned into, a pattern's places too
            // (`[o.a] = v`).
            let through = match (node.kind(), parts.first()) {
                (NodeKind::AssignExpr, Some(Element::Node(place))) => Some(*place),
                (NodeKind::CallExpr, Some(Element::Node(callee))) => {
                    let method = callee.tokens().last().map(|method| method.span);
                    let method = method.and_then(|span| self.source.slice(&span));
                    let mutates = callee.kind() == NodeKind::MemberExpr
                        && method.is_some_and(|method| MUTATING.contains(&method));
                    mutates.then_some(*callee)
                }
                _ => None,
            };
            let root = through.and_then(|place| self.names_of().root(place));
            told.written.extend(root);
        }
        let told = Rc::new(told);
        self.narrowing.frozen.told = Some(Rc::clone(&told));
        told
    }

    /// Whether the binding `name` holds a frozen value at `node`, on some way there.
    fn frozen_at(&mut self, node: NodeRef<'_>, name: usize) -> bool {
        let told = self.frozen_told(node);
        let Some((owner, body)) = owner_of(node) else {
            return false;
        };
        let flow = self.flow_of(owner, body);
        let reached = self.frozen_in(owner, &flow, &told);
        let held = flow.cfg.nodes_holding(range_of(node));
        let mut reaching = held.iter().filter_map(|at| reached[*at].as_ref());
        reaching.any(|frozen| frozen.contains(&name))
    }

    /// What is frozen at each node of the function `owner`.
    fn frozen_in(&mut self, owner: NodeRef<'_>, flow: &Flow, told: &Told) -> Rc<Reached> {
        let key = range_of(owner);
        if let Some(reached) = self.narrowing.frozen.flows.get(&key) {
            return Rc::clone(reached);
        }
        let mut effects: Vec<Vec<(usize, Effect)>> = vec![Vec::new(); flow.cfg.nodes.len()];
        for inner in running(owner) {
            let frozen = self.freezes(inner).and_then(|frozen| self.named(&frozen));
            let given = self.given_by(inner, told);
            let bind =
                given.map(|(target, value)| Effect::Bind(target, self.source_of(value.as_ref())));
            let done = frozen.map(Effect::Freeze).into_iter().chain(bind);
            let (_, end) = range_of(inner);
            for effect in done {
                for at in flow.cfg.nodes_holding(range_of(inner)) {
                    effects[at].push((end, effect));
                }
            }
        }
        // In the order they happen: what is inside first.
        let effects: Vec<Vec<Effect>> = effects
            .into_iter()
            .map(|mut effects| {
                effects.sort_by_key(|(end, _)| *end);
                effects.into_iter().map(|(_, effect)| effect).collect()
            })
            .collect();
        // A function may run once anything is frozen: what is declared
        // outside it and frozen anywhere is frozen in it.
        let outside = told.ever.iter().copied().filter(|&name| {
            let at = self.bindings.declarations[name].span.byte_start;
            owner.kind() != NodeKind::Module && !(key.0..key.1).contains(&at)
        });
        let mut start: Reached = vec![None; flow.cfg.nodes.len()];
        start[ENTRY] = Some(outside.collect());
        let reached = Rc::new(spread(flow, &effects, start));
        self.narrowing.frozen.flows.insert(key, Rc::clone(&reached));
        reached
    }

    fn refuse_write(&mut self, at: Span, name: &str, how: &str) {
        let message = format!(
            "`{name}` is frozen, and {how}: a frozen value is not written to (SPEC.md §3.4)"
        );
        self.report(true, Code::E122, at, message);
    }

    /// E122 for a write to a frozen value: an assignment to a key or a place of
    /// it, a method that changes it, a call that passes it to a parameter the
    /// function mutates, and an assignment to a field of a frozen class's instance.
    pub(crate) fn frozen_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let target = match children.first() {
            Some(first) if punct(Some(first)).is_some() => children.get(1),
            first => first,
        };
        match (node.kind(), target) {
            // `x.key = v`, `x[i] = v`, `this.key = v`.
            (
                NodeKind::AssignExpr | NodeKind::UpdateExpr | NodeKind::ForUpdate,
                Some(Element::Node(place)),
            ) => {
                let on = place.children().next();
                let member = matches!(place.kind(), NodeKind::MemberExpr | NodeKind::IndexExpr);
                let name = on.as_ref().filter(|_| member).and_then(|on| self.named(on));
                let text = on.as_ref().map(element_span_of);
                let text = text
                    .and_then(|span| self.source.slice(&span))
                    .unwrap_or_default();
                if name.is_some_and(|name| self.frozen_at(node, name)) {
                    self.refuse_write(place.span(), text, "this writes to it");
                }
                let is_this = matches!(&on, Some(Element::Token(this)) if this.token().kind == TokenKind::Keyword(Keyword::This));
                if is_this {
                    self.frozen_field(node, *place);
                }
            }
            // `x.push(v)`.
            (NodeKind::CallExpr, Some(Element::Node(callee))) => {
                let on = callee.children().next();
                let method = self.key_of(*callee);
                let name = on.as_ref().and_then(|on| self.named(on));
                let listed = on.and_then(|on| self.type_of(on)).is_some_and(|ty| {
                    let members = self.members_of(ty);
                    members.iter().all(|member| {
                        matches!(self.types.get(*member), Type::Array { .. } | Type::Tuple(_))
                    })
                });
                let reshapes = listed && RESHAPING.contains(&method.0.as_str());
                if reshapes && name.is_some_and(|name| self.frozen_at(node, name)) {
                    let how = format!("`{}` changes it", method.0);
                    let text = self.source.slice(&callee.span()).unwrap_or_default();
                    let text = text.split('.').next().unwrap_or_default().to_owned();
                    self.refuse_write(method.1, &text, &how);
                }
            }
            // `mutate(x)`.
            (NodeKind::CallExpr, Some(callee @ Element::Token(_))) => {
                let function = self.named(callee);
                let parameters = function.and_then(|function| self.facts.parameters.get(&function));
                let parameters = parameters.cloned().unwrap_or_default();
                for (passed, parameter) in arguments(children).iter().zip(parameters) {
                    let mutated =
                        parameter.is_some_and(|parameter| self.facts.mutated.contains(&parameter));
                    let name = self.named(passed).filter(|_| mutated);
                    if name.is_some_and(|name| self.frozen_at(node, name)) {
                        let span = element_span_of(passed);
                        let text = self.source.slice(&span).unwrap_or_default().to_owned();
                        self.refuse_write(span, &text, "the function it is passed to mutates it");
                    }
                }
            }
            _ => {}
        }
    }

    /// E122 for `this.key = v` in a method of a class an instance of which is
    /// frozen: its constructor aside, which runs before any freeze.
    fn frozen_field(&mut self, node: NodeRef<'_>, place: NodeRef<'_>) {
        let told = self.frozen_told(node);
        let mut around = std::iter::successors(Some(node), |node| node.parent());
        let method = around
            .find(|node| matches!(node.kind(), NodeKind::ClassMethod | NodeKind::ClassAccessor));
        let word = method.and_then(|method| method.tokens().first().map(|word| word.span));
        let constructs = word.and_then(|span| self.source.slice(&span)) == Some("constructor");
        let class = self
            .side_of(node)
            .filter(|_| method.is_some() && !constructs);
        if class.is_some_and(|class| told.classes.contains(&class)) {
            let message = "an instance of this class is frozen, and this writes to a field of it: a frozen value is not written to (SPEC.md §3.4)";
            self.report(true, Code::E122, place.span(), message.to_owned());
        }
    }

    /// Whether a declaration is exported: where it is declared, or in a list. What
    /// another module does with it is not seen from this one.
    pub(crate) fn is_exported(&self, declared: usize) -> bool {
        let mut uses = self.bindings.references.iter();
        let listed =
            uses.any(|reference| reference.export && reference.declaration == Some(declared));
        self.bindings.declarations[declared].exported || listed
    }

    /// S020 for a `const` given an object or an array literal that is never mutated
    /// and never frozen.
    fn candidate_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let (NodeKind::ConstDecl, [_, Element::Token(name), Element::Node(given)]) =
            (node.kind(), children)
        else {
            return;
        };
        let literal = given.children().last().and_then(|value| match value {
            Element::Node(value)
                if matches!(value.kind(), NodeKind::ObjectLit | NodeKind::ArrayLit) =>
            {
                Some(value)
            }
            _ => None,
        });
        let told = self.frozen_told(node);
        let declared = told.declared_at.get(&name.token().span.byte_start).copied();
        let Some((literal, declared)) = literal.zip(declared) else {
            return;
        };
        let exported = self.is_exported(declared);
        let touched = exported
            || self.facts.mutated.contains(&declared)
            || told.written.contains(&declared)
            || told.ever.contains(&declared);
        if touched {
            return;
        }
        let span = literal.span();
        let current = self.source.slice(&span).unwrap_or_default();
        let text = self.source.slice(&name.token().span).unwrap_or_default();
        let message = format!(
            "`{text}` is never mutated and never frozen: `Object.freeze(…)` would say so and hold the program to it (SPEC.md §3.4)"
        );
        let found = Diagnostic::new(Code::S020, self.source.path(), span, message);
        let fixed = found
            .clone()
            .with_fix(current, format!("Object.freeze({current})"));
        self.push(fixed.unwrap_or(found));
    }
}

/// S020 for each `const` of a file given an object or an array literal that the
/// program never mutates and never freezes: a style finding of its own, which no
/// tool applies (SPEC.md §8.5). `facts` are those [`crate::infer_bindings`] gave.
pub fn freeze_candidates(
    source: &SourceFile,
    tree: &SyntaxTree,
    bindings: &Bindings,
    facts: &Facts,
    types: &mut Types,
) -> Diagnostics {
    let mut judge = Typer::new(source, tree, bindings, facts, types);
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let children: Vec<Element<'_>> = node.children().collect();
        pending.extend(children.iter().filter_map(|child| match child {
            Element::Node(inner) => Some(*inner),
            Element::Token(_) => None,
        }));
        judge.candidate_rule(node, &children);
    }
    // What typing the file finds besides is `check_expressions`'s to report.
    let mut found = judge.finish();
    found.retain(|found| found.code == Code::S020);
    found
}
