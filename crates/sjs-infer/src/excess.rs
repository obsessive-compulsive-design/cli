//! Excess properties (SPEC.md §3.3). An object literal passed directly to a parameter
//! that the function only ever reads keys of may not carry a key the function never
//! reads, and one put into an array of shapes may not carry a key nothing reads by
//! name: either is E101, with the nearest key that is read as the likely typo.
//!
//! A receiver that uses the whole value (passes it on, returns it, spreads it, asks
//! its keys) reads every key, and so does a generic parameter; a file that asks the
//! keys of anything (`Object.keys`, `entries`, `values`, `JSON.stringify`) may read
//! any key of what is in an array.

use crate::expressions::{nodes, Typer};
use crate::mutation::arguments;
use sjs_diag::{Code, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, TokenKind};
use std::collections::BTreeSet;

/// How many single changes turn one key into another.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (at, from) in a.chars().enumerate() {
        let mut next = vec![at + 1];
        for (to_at, to) in b.iter().enumerate() {
            let changed = row[to_at] + usize::from(from != *to);
            next.push(changed.min(row[to_at + 1] + 1).min(next[to_at] + 1));
        }
        row = next;
    }
    row[b.len()]
}

/// The keys an object literal spells outright, each with where it is written.
fn spelled(literal: NodeRef<'_>, text: &dyn Fn(&Span) -> String) -> Vec<(String, Span)> {
    let properties = nodes(literal).filter(|part| part.kind() == NodeKind::Property);
    properties
        .filter_map(|property| match property.children().next() {
            Some(Element::Token(key)) if key.token().kind == TokenKind::Ident => {
                Some((text(&key.token().span), key.token().span))
            }
            _ => None,
        })
        .collect()
}

impl Typer<'_> {
    /// The keys a parameter is read by, when every use of it reads a key.
    fn keys_read(&self, parameter: usize) -> Option<BTreeSet<String>> {
        let uses = self.bindings.references.iter();
        let uses = uses.filter(|reference| reference.declaration == Some(parameter));
        let keys: Option<BTreeSet<String>> = uses
            .map(|reference| reference.member.as_ref().and_then(|(key, _)| key.clone()))
            .collect();
        keys.filter(|keys| !keys.is_empty())
    }

    /// The keys the parameter at `place` of `function` takes, when it is a pattern
    /// of an object that takes no rest.
    fn keys_taken(&self, function: usize, place: usize) -> Option<BTreeSet<String>> {
        let slot = self.facts.patterned.get(&(function, place))?;
        let all = self
            .pattern_keys
            .get_or_init(|| crate::functions::pattern_keys(self.source, self.tree));
        let at = slot.saturating_sub(self.bindings.declarations.len());
        all.get(at).cloned().flatten()
    }

    /// The keys read by name anywhere in the file; `None` when something asks the
    /// keys of a value, so that any key may be read.
    fn keys_named(&mut self, from: NodeRef<'_>) -> Option<BTreeSet<String>> {
        let root = std::iter::successors(Some(from), |node| node.parent()).last();
        let mut keys = BTreeSet::new();
        let mut pending: Vec<NodeRef<'_>> = root.into_iter().collect();
        let asks = [
            "Object.keys",
            "Object.entries",
            "Object.values",
            "JSON.stringify",
        ];
        while let Some(node) = pending.pop() {
            pending.extend(nodes(node));
            let text = self.source.slice(&node.span()).unwrap_or_default();
            if node.kind() == NodeKind::MemberExpr && asks.contains(&text) {
                return None;
            }
            let reads = matches!(
                node.kind(),
                NodeKind::MemberExpr | NodeKind::PatternProperty
            );
            let key = node
                .tokens()
                .iter()
                .rev()
                .find(|token| token.kind == TokenKind::Ident);
            let key = key
                .filter(|_| reads)
                .and_then(|key| self.source.slice(&key.span));
            keys.extend(key.map(str::to_owned));
            // In a pattern, the key is what comes first.
            let first = node
                .tokens()
                .first()
                .filter(|_| node.kind() == NodeKind::PatternProperty);
            let first = first.and_then(|key| self.source.slice(&key.span));
            keys.extend(first.map(str::to_owned));
        }
        Some(keys)
    }

    fn refuse_keys(&mut self, literal: NodeRef<'_>, read: &BTreeSet<String>, by: &str) {
        let source = self.source;
        let text = |span: &Span| source.slice(span).unwrap_or_default().to_owned();
        for (key, at) in spelled(literal, &text) {
            if read.contains(&key) {
                continue;
            }
            let nearest = read
                .iter()
                .min_by_key(|known| (distance(&key, known), (*known).clone()));
            let nearest = nearest.map_or(String::new(), |nearest| {
                format!("; the nearest key that is read is `{nearest}`")
            });
            let message = format!(
                "`{key}` is never read by {by}: a literal carries no key its receiver does not read{nearest} (SPEC.md §3.3)"
            );
            self.report(true, Code::E101, at, message);
        }
    }

    /// E101 for a key of an object literal that what it is given to never reads: a
    /// parameter of a function called by name, or an array it is pushed into.
    pub(crate) fn excess_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        if node.kind() != NodeKind::CallExpr {
            return;
        }
        let literals = arguments(children).into_iter().enumerate();
        let literals: Vec<(usize, NodeRef<'_>)> = literals
            .filter_map(|(place, argument)| match argument {
                // Only an object literal has properties to spell.
                Element::Node(literal) => Some((place, literal)),
                Element::Token(_) => None,
            })
            .collect();
        // A call has what is called first.
        match &children[0] {
            // `f({ … })`.
            Element::Token(callee) => {
                let start = callee.token().span.byte_start;
                let reference = self.references.get(&start);
                let function = reference.and_then(|&at| self.bindings.references[at].declaration);
                let parameters = function.and_then(|function| self.facts.parameters.get(&function));
                let parameters = parameters.cloned().unwrap_or_default();
                let name = self.source.slice(&callee.token().span).unwrap_or_default();
                for (place, literal) in literals {
                    let parameter = parameters.get(place).copied().flatten();
                    let read = parameter
                        .and_then(|parameter| Some((self.keys_read(parameter)?, parameter)));
                    if let Some((read, parameter)) = read {
                        let by = format!(
                            "the parameter `{}` of `{name}`",
                            self.bindings.declarations[parameter].name
                        );
                        self.refuse_keys(literal, &read, &by);
                    }
                    // A pattern reads the keys it names.
                    let function = function.unwrap_or_default();
                    if let Some(read) = self.keys_taken(function, place) {
                        let by = format!("the parameter `options` of `{name}`");
                        self.refuse_keys(literal, &read, &by);
                    }
                }
            }
            // `shapes.push({ … })`.
            Element::Node(callee) => {
                let (method, _) = self.key_of(*callee);
                let on = callee.children().next();
                // What an exported array holds is read where this file does not see.
                let named = on.as_ref().and_then(|on| {
                    let start = crate::expressions::element_span_of(on).byte_start;
                    let reference = self.references.get(&start);
                    reference.and_then(|&at| self.bindings.references[at].declaration)
                });
                let hidden = named.is_none_or(|named| self.is_exported(named));
                let listed = !hidden
                    && on.and_then(|on| self.type_of(on)).is_some_and(|ty| {
                        let members = self.members_of(ty);
                        members.iter().all(|member| {
                            matches!(self.types.get(*member), sjs_types::Type::Array { .. })
                        })
                    });
                if !listed || !["push", "unshift"].contains(&method.as_str()) || literals.is_empty()
                {
                    return;
                }
                if let Some(read) = self.keys_named(node) {
                    let text = self.source.slice(&callee.span()).unwrap_or_default();
                    let array = text.split('.').next().unwrap_or_default();
                    let by = format!("anything that reads what `{array}` holds");
                    for (_, literal) in literals {
                        self.refuse_keys(literal, &read, &by);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::distance;

    #[test]
    fn the_distance_of_two_keys_is_the_fewest_single_changes() {
        let cases = [
            ("", "", 0),
            ("a", "a", 0),
            ("", "abc", 3),
            ("abc", "", 3),
            ("abc", "abcd", 1),
            ("abcd", "abc", 1),
            ("abc", "xbc", 1),
            ("ab", "ba", 2),
            ("heigth", "height", 2),
            ("kitten", "sitting", 3),
            ("flaw", "lawn", 2),
            ("width", "depth", 3),
        ];
        for (a, b, expected) in cases {
            assert_eq!(distance(a, b), expected, "{a} {b}");
            assert_eq!(distance(b, a), expected, "{b} {a}");
        }
    }
}
