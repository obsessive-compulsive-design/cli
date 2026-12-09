//! The test API of a `.test.js` file (SPEC.md §10.2): `describe`, `it` and the hooks
//! take a name and a body that takes nothing; `expect(actual)` is followed by `.not`,
//! `.resolves` or `.rejects` and one matcher, and every matcher is judged against the
//! type `actual` has where the assertion stands, narrowed as a read there is (§10.4).
//!
//! A matcher the list does not have is E204. What a matcher asks of its subject or of
//! what it is passed is E138, but for `toBeTruthy` and `toBeFalsy` on what is no
//! boolean (E102) and `toBe`, `toEqual` and `toStrictEqual` between two types that
//! share no value (E105). An assertion gives `undefined`, and after `.resolves` or
//! `.rejects` a promise of it, which is awaited like another.

use crate::expressions::{element_span_of, nodes, Typer};
use crate::mutation::arguments;
use crate::primitives::is_string;
use sjs_diag::{Code, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, TokenKind};
use sjs_types::{Literal, Type, TypeId};

/// What a matcher asks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// The subject is what it is passed.
    Same,
    /// The subject may be `undefined`.
    Absent,
    /// The subject may be `null`.
    Null,
    /// The subject is a boolean.
    Truth,
    /// The subject and what it is passed are numbers, or bigints.
    Ordered,
    /// The subject and what it is passed are numbers.
    Close,
    /// The subject is an array or a string that may hold what it is passed.
    Contains,
    /// The subject has a length.
    Length,
    /// The subject is a string, and it is passed a regex literal.
    Matches,
    /// It is passed a class.
    Instance,
    /// The subject is a function that takes nothing.
    Throws,
}

/// The matchers: each with what it asks, and the least and the most it is passed.
const MATCHERS: [(&str, Asks, usize, usize); 18] = [
    ("toBe", Asks::Same, 1, 1),
    ("toEqual", Asks::Same, 1, 1),
    ("toStrictEqual", Asks::Same, 1, 1),
    ("toBeUndefined", Asks::Absent, 0, 0),
    ("toBeDefined", Asks::Absent, 0, 0),
    ("toBeNull", Asks::Null, 0, 0),
    ("toBeTruthy", Asks::Truth, 0, 0),
    ("toBeFalsy", Asks::Truth, 0, 0),
    ("toBeGreaterThan", Asks::Ordered, 1, 1),
    ("toBeLessThan", Asks::Ordered, 1, 1),
    ("toBeGreaterThanOrEqual", Asks::Ordered, 1, 1),
    ("toBeLessThanOrEqual", Asks::Ordered, 1, 1),
    ("toBeCloseTo", Asks::Close, 1, 2),
    ("toContain", Asks::Contains, 1, 1),
    ("toHaveLength", Asks::Length, 1, 1),
    ("toMatch", Asks::Matches, 1, 1),
    ("toBeInstanceOf", Asks::Instance, 1, 1),
    ("toThrow", Asks::Throws, 0, 1),
];

/// What comes between `expect(…)` and its matcher.
const MODIFIERS: [&str; 3] = ["not", "resolves", "rejects"];

/// The functions that take a name and a body, and the hooks, which take a body.
const GROUPS: [&str; 2] = ["describe", "it"];
const HOOKS: [&str; 4] = ["beforeEach", "afterEach", "beforeAll", "afterAll"];

/// An assertion: `expect(actual)`, what follows it, and its matcher.
struct Assertion<'t> {
    /// What `expect` is passed.
    actual: Vec<Element<'t>>,
    /// Where `expect(…)` is written.
    made: Span,
    /// The names between it and the matcher, the last first.
    between: Vec<(String, Span)>,
    /// The matcher, and where it is named.
    matcher: (String, Span),
}

/// A finding about an assertion.
type Refusal = (Code, Span, String);

impl<'a> Typer<'a> {
    /// Whether the file is a test file: only there are the test globals.
    fn is_test_file(&self) -> bool {
        self.source.path().ends_with(".test.js")
    }

    fn slice(&self, span: &Span) -> &'a str {
        self.source.slice(span).unwrap_or_default()
    }

    /// The function of the test API a call calls: `describe`, `it`, one of them
    /// `.skip` or `.only`, or a hook.
    pub(crate) fn test_function(&self, call: NodeRef<'_>) -> Option<&'static str> {
        let callee = call.children().next().filter(|_| self.is_test_file())?;
        let start = match callee {
            Element::Node(member) if member.kind() == NodeKind::MemberExpr => {
                member.children().next().unwrap_or(callee)
            }
            other => other,
        };
        let name = self.slice(&element_span_of(&start));
        let bare = matches!(callee, Element::Token(_));
        let known = GROUPS.into_iter().chain(HOOKS.into_iter().filter(|_| bare));
        let known = known.filter(|_| call.kind() == NodeKind::CallExpr);
        known
            .into_iter()
            .find(|known| *known == name && self.is_global(&start))
    }

    /// The assertion a call is, when what it calls is a matcher of an `expect(…)`.
    fn assertion<'t>(&self, callee: &Element<'t>) -> Option<Assertion<'t>> {
        let mut names = Vec::new();
        let mut at = *callee;
        loop {
            let Element::Node(node) = at else {
                return None;
            };
            let first = node.children().next().unwrap_or(at);
            match node.kind() {
                NodeKind::MemberExpr => {
                    let (key, span) = self.key_of(node);
                    names.push((key, span));
                    at = first;
                }
                NodeKind::CallExpr if !names.is_empty() => {
                    let expects =
                        self.is_global(&first) && self.slice(&element_span_of(&first)) == "expect";
                    let children: Vec<Element<'t>> = node.children().collect();
                    let matcher = names.remove(0);
                    return expects.then(|| Assertion {
                        actual: arguments(&children),
                        made: node.span(),
                        between: names,
                        matcher,
                    });
                }
                _ => return None,
            }
        }
    }

    /// The members of a type that are not what `kept` keeps.
    fn strays(&self, ty: TypeId, kept: impl Fn(&Type) -> bool) -> Option<TypeId> {
        let members = self.members_of(ty);
        members
            .into_iter()
            .find(|member| !kept(self.types().get(*member)))
    }

    /// Whether a body takes nothing: a function written there by its parameters,
    /// anything else by its type.
    fn takes_nothing(&mut self, body: &Element<'_>) -> bool {
        if let Element::Node(written) = body {
            let lists = nodes(*written).filter(|part| part.kind() == NodeKind::Params);
            if lists.flat_map(nodes).next().is_some() {
                return false;
            }
        }
        let ty = self.type_of(*body);
        ty.is_none_or(|ty| self.strays(ty, takes_none).is_none())
    }

    /// Judges a call of `describe`, `it` or a hook: how many it is passed (E136), a
    /// name that is a string and a body that takes nothing (E138).
    fn suite(&mut self, first: bool, name: &str, node: NodeRef<'_>, passed: &[Element<'_>]) {
        let named = GROUPS.contains(&name);
        let takes = 1 + usize::from(named);
        if passed.len() != takes {
            let what = if named { "a name and a body" } else { "a body" };
            let message = format!(
                "`{name}` takes {what} and is passed {} argument(s) (SPEC.md §10.2)",
                passed.len()
            );
            self.report(first, Code::E136, node.span(), message);
            return;
        }
        let title = passed.first().filter(|_| named);
        let title = title.and_then(|title| Some((title, self.type_of(*title)?)));
        if let Some((title, ty)) = title.filter(|(_, ty)| self.strays(*ty, is_string).is_some()) {
            let message = format!(
                "the name of a `{name}` is a string: this is a `{}` (SPEC.md §10.2)",
                self.print_type(ty)
            );
            self.report(first, Code::E138, element_span_of(title), message);
        }
        let body = passed[takes - 1];
        if !self.takes_nothing(&body) {
            let message =
                format!("the body of a `{name}` is a function that takes nothing (SPEC.md §10.2)");
            self.report(first, Code::E138, element_span_of(&body), message);
        }
    }

    /// What a matcher refuses of its subject, or of what it is passed.
    #[allow(clippy::too_many_lines)]
    fn refused(
        &mut self,
        (name, asks): (&str, Asks),
        (subject, actual): (TypeId, Span),
        passed: &[Element<'_>],
        (negated, rejected): (bool, bool),
    ) -> Option<Refusal> {
        let shown = self.print_type(subject);
        let about = self.slice(&actual);
        let given = passed.first().copied();
        let given_type = given.and_then(|given| self.type_of(given));
        let given_at = given.as_ref().map_or(actual, element_span_of);
        let given_shown = given_type.map(|ty| self.print_type(ty)).unwrap_or_default();
        let open = |ty: &Type| matches!(ty, Type::Unknown | Type::Var(_));
        match asks {
            Asks::Same => {
                let expected = given_type?;
                if !self.overlap(subject, expected) {
                    let message = format!(
                        "a `{shown}` and a `{given_shown}` share no value: `{name}` never holds (SPEC.md §4.1)"
                    );
                    return Some((Code::E105, given_at, message));
                }
                // `undefined` is asked for by name; what is denied is anything.
                let absent = expected == TypeId::UNDEFINED;
                let wide = self.widened(expected);
                let members = self.members_of(subject);
                let stray = members.into_iter().find(|member| !self.overlap(*member, wide));
                let stray = stray.filter(|_| !absent && !negated)?;
                let message = format!(
                    "`{about}` may be a `{}`, which is never a `{}`: tell it apart before the assertion (SPEC.md §10.4)",
                    self.print_type(stray),
                    self.print_type(wide)
                );
                Some((Code::E138, actual, message))
            }
            Asks::Absent | Asks::Null => {
                let (sought, word) = if asks == Asks::Null {
                    (TypeId::NULL, "null")
                } else {
                    (TypeId::UNDEFINED, "undefined")
                };
                let members = self.members_of(subject);
                let may = members.contains(&sought)
                    || self.strays(subject, |ty| !open(ty)).is_some();
                (!may).then(|| {
                    let message = format!(
                        "`{about}` is a `{shown}`, which is never `{word}`: `{name}` says nothing of it (SPEC.md §10.2)"
                    );
                    (Code::E138, actual, message)
                })
            }
            Asks::Truth => self.strays(subject, is_boolean).map(|_| {
                let message = format!(
                    "`{name}` is for a boolean, and `{about}` is a `{shown}`: compare it with the value it is to be (SPEC.md §10.2)"
                );
                (Code::E102, actual, message)
            }),
            Asks::Ordered | Asks::Close => {
                let bigints = asks == Asks::Ordered && self.strays(subject, is_bigint).is_none();
                let kind: fn(&Type) -> bool = if bigints { is_bigint } else { is_number };
                let word = if bigints { "bigint" } else { "number" };
                if self.strays(subject, kind).is_some() {
                    let message = format!(
                        "`{name}` compares numbers, and `{about}` is a `{shown}` (SPEC.md §10.2)"
                    );
                    return Some((Code::E138, actual, message));
                }
                let unfit = passed.iter().find_map(|given| {
                    let ty = self.type_of(*given)?;
                    self.strays(ty, kind).map(|_| (*given, ty))
                });
                unfit.map(|(given, ty)| {
                    let message = format!(
                        "`{name}` on a {word} takes a {word}: this is a `{}` (SPEC.md §10.2)",
                        self.print_type(ty)
                    );
                    (Code::E138, element_span_of(&given), message)
                })
            }
            Asks::Contains => {
                let item = given_type?;
                let item = self.widened(item);
                for member in self.members_of(subject) {
                    let held = match self.types().get(member).clone() {
                        Type::Array { element, .. } => Some(element),
                        Type::Tuple(elements) => Some(self.types_mut().union(elements)),
                        ty if is_string(&ty) => Some(TypeId::STRING),
                        _ => None,
                    };
                    let Some(held) = held else {
                        let message = format!(
                            "`{name}` is for an array or a string, and `{about}` is a `{shown}` (SPEC.md §10.2)"
                        );
                        return Some((Code::E138, actual, message));
                    };
                    if !self.overlap(held, item) {
                        let message = format!(
                            "a `{}` holds no `{given_shown}`: `{name}` never holds (SPEC.md §10.2)",
                            self.print_type(member)
                        );
                        return Some((Code::E138, given_at, message));
                    }
                }
                None
            }
            Asks::Length => {
                let members = self.members_of(subject);
                let sized = |typer: &mut Self, member: TypeId| {
                    let length = typer.length_of(member);
                    length.is_some_and(|length| typer.strays(length, is_number).is_none())
                };
                if members.into_iter().any(|member| !sized(self, member)) {
                    let message = format!(
                        "`{name}` is for what has a `length`, and `{about}` is a `{shown}` (SPEC.md §10.2)"
                    );
                    return Some((Code::E138, actual, message));
                }
                let ty = given_type?;
                self.strays(ty, is_number).map(|_| {
                    let message = format!(
                        "a length is a number: this is a `{given_shown}` (SPEC.md §10.2)"
                    );
                    (Code::E138, given_at, message)
                })
            }
            Asks::Matches => {
                let literal = matches!(given, Some(Element::Token(token)) if matches!(token.token().kind, TokenKind::Regex(_)));
                if !literal {
                    let message = format!(
                        "`{name}` takes a regex literal, whose pattern and flags are checked (SPEC.md §10.2)"
                    );
                    return Some((Code::E138, given_at, message));
                }
                self.strays(subject, is_string).map(|_| {
                    let message = format!(
                        "`{name}` is for a string, and `{about}` is a `{shown}` (SPEC.md §10.2)"
                    );
                    (Code::E138, actual, message)
                })
            }
            Asks::Instance | Asks::Throws => {
                let function = self.strays(subject, takes_none).is_none();
                if asks == Asks::Throws && !rejected && !function {
                    let message = format!(
                        "`{name}` calls its subject with nothing: `{about}` is a `{shown}`, and is to be a function that takes nothing; wrap the call in an arrow (SPEC.md §10.2)"
                    );
                    return Some((Code::E138, actual, message));
                }
                let class = given_type.filter(|ty| !self.is_class(*ty))?;
                let message = format!(
                    "`{name}` takes a class: this is a `{}` (SPEC.md §10.2)",
                    self.print_type(class)
                );
                Some((Code::E138, given_at, message))
            }
        }
    }

    /// The type of a call of the test API, with what is wrong with it; `None` for
    /// any other call.
    pub(crate) fn tested(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) -> Option<TypeId> {
        let passed = arguments(children);
        if let Some(name) = self.test_function(node) {
            let first = self.first_time(node);
            self.suite(first, name, node, &passed);
            return Some(TypeId::UNDEFINED);
        }
        let assertion = self
            .assertion(&children[0])
            .filter(|_| self.is_test_file())?;
        let first = self.first_time(node);
        let (name, at) = (assertion.matcher.0.as_str(), assertion.matcher.1);
        let mut waits = false;
        let mut flags = (false, false);
        let actual = assertion.actual.first().copied();
        let mut subject = actual.and_then(|actual| self.type_of(actual));
        if assertion.actual.len() != 1 {
            let message = format!(
                "`expect` takes the one value the assertion is about and is passed {} (SPEC.md §10.2)",
                assertion.actual.len()
            );
            self.report(first, Code::E136, assertion.made, message);
        }
        let actual = actual.as_ref().map_or(assertion.made, element_span_of);
        for (between, span) in assertion.between.iter().rev() {
            if !MODIFIERS.contains(&between.as_str()) {
                let message = format!(
                    "`{between}` is nothing of the test API: `expect(…)` is followed by `.not`, `.resolves` or `.rejects` and a matcher (SPEC.md §10.2)"
                );
                self.report(first, Code::E204, *span, message);
                return Some(TypeId::UNDEFINED);
            }
            if between == "not" {
                flags.0 = true;
                continue;
            }
            waits = true;
            flags.1 = between == "rejects";
            let stray = subject.and_then(|subject| self.strays(subject, is_promise));
            if let Some(subject) = subject.filter(|_| stray.is_some()) {
                let message = format!(
                    "`.{between}` is for a promise, and `{}` is a `{}` (SPEC.md §10.2)",
                    self.slice(&actual),
                    self.print_type(subject)
                );
                self.report(first, Code::E138, actual, message);
                // The assertion is awaited as it would be.
                return Some(self.types_mut().intern(Type::Promise(TypeId::UNDEFINED)));
            }
            // What a promise rejects with may be anything.
            let settled = subject.map(|subject| self.awaited(subject));
            subject = if flags.1 {
                Some(TypeId::UNKNOWN)
            } else {
                settled
            };
        }
        let given = if waits {
            self.types_mut().intern(Type::Promise(TypeId::UNDEFINED))
        } else {
            TypeId::UNDEFINED
        };
        let Some(&(_, asks, least, most)) = MATCHERS.iter().find(|matcher| matcher.0 == name)
        else {
            let message = format!(
                "`{name}` is no matcher of the test API: the matchers are those every runner has (SPEC.md §10.2)"
            );
            self.report(first, Code::E204, at, message);
            return Some(given);
        };
        if passed.len() < least || passed.len() > most {
            let takes = if least == most {
                format!("{least}")
            } else {
                format!("{least} to {most}")
            };
            let message = format!(
                "`{name}` takes {takes} argument(s) and is passed {} (SPEC.md §10.2)",
                passed.len()
            );
            self.report(first, Code::E136, node.span(), message);
            return Some(given);
        }
        let refusal = subject
            .and_then(|subject| self.refused((name, asks), (subject, actual), &passed, flags));
        if let Some((code, span, message)) = refusal {
            self.report(first, code, span, message);
        }
        Some(given)
    }

    /// E138 for a global a test file assigns what the global is not (SPEC.md §10.3).
    pub(crate) fn fake_rule(&mut self, node: NodeRef<'_>, children: &[Element<'_>]) {
        let [target, _, value] = children else {
            return;
        };
        let name = self.slice(&element_span_of(target));
        // Outside a test file no global is assigned at all: the binder says so.
        let assigns = node.kind() == NodeKind::AssignExpr && self.is_global(target);
        let assigns = assigns && self.is_test_file();
        let taken = self.facts.globals.get(name).copied().filter(|_| assigns);
        let given = taken.and_then(|taken| Some((taken, self.type_of(*value)?)));
        if let Some((taken, given)) =
            given.filter(|(taken, given)| !self.assignable(*given, *taken))
        {
            let message = format!(
                "a `{}` is put in the place of `{name}`, which is a `{}`: a fake is what the global is (SPEC.md §10.3)",
                self.print_type(given),
                self.print_type(taken)
            );
            self.report(true, Code::E138, element_span_of(value), message);
        }
    }
}

fn is_boolean(ty: &Type) -> bool {
    matches!(ty, Type::Boolean | Type::Literal(Literal::Boolean(_)))
}

fn is_number(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Number | Type::Int32 | Type::Literal(Literal::Number(_))
    )
}

fn is_bigint(ty: &Type) -> bool {
    matches!(ty, Type::BigInt | Type::Literal(Literal::BigInt(_)))
}

fn is_promise(ty: &Type) -> bool {
    matches!(ty, Type::Promise(_))
}

/// Whether a type is a function that takes nothing.
fn takes_none(ty: &Type) -> bool {
    matches!(ty, Type::Function(function) if function.params.is_empty() && function.rest.is_none())
}
