//! How things are named (SPEC.md §8.3):
//!
//! - E150: a class is `PascalCase`; a `const` of the module whose type is a primitive
//!   or a literal of one is `UPPER_SNAKE`; every other binding, function, parameter,
//!   field and method is `camelCase`. A `#private` name is judged after its `#`, and
//!   a name kept with a leading `_` after that.
//! - E151: what is exactly a boolean, or a function that gives one, starts with `is`,
//!   `has`, `can` or `should` and an upper case letter or a digit (`IS_`, `HAS_`,
//!   `CAN_`, `SHOULD_` for a constant), and nothing else does.
//! - E152: a file is lower case words joined by `-`, with `.test` before `.js` for a
//!   test; a module whose only export is a class is named by that class.
//!
//! An import is named where it is declared, and what has no type is asked for its
//! case alone.

use sjs_bind::{Bindings, DeclKind};
use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_infer::Facts;
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree, TokenKind};
use sjs_types::{ClassId, Literal, Printer, Type, TypeId, Types};

/// The words a boolean starts with.
const PREFIXES: [&str; 4] = ["is", "has", "can", "should"];

/// Whether a name is `camelCase`: `^[a-z][A-Za-z0-9]*$`.
#[must_use]
pub fn is_camel_case(name: &str) -> bool {
    let first = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase());
    first && name.chars().all(|letter| letter.is_ascii_alphanumeric())
}

/// Whether a name is `PascalCase`: `^[A-Z][A-Za-z0-9]*$`.
#[must_use]
pub fn is_pascal_case(name: &str) -> bool {
    let first = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_uppercase());
    first && name.chars().all(|letter| letter.is_ascii_alphanumeric())
}

/// Whether a name is `UPPER_SNAKE`: `^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$`.
#[must_use]
pub fn is_upper_snake(name: &str) -> bool {
    let word = |word: &str| {
        let letters = word
            .chars()
            .all(|l| l.is_ascii_uppercase() || l.is_ascii_digit());
        letters && !word.is_empty()
    };
    let first = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_uppercase());
    first && name.split('_').all(word)
}

/// Whether a name starts as the name of a boolean does: with `is`, `has`, `can` or
/// `should` and then an upper case letter or a digit; in `UPPER_SNAKE`, with one of
/// them and `_`.
#[must_use]
pub fn reads_as_boolean(name: &str) -> bool {
    PREFIXES.iter().any(|prefix| {
        let rest = name.strip_prefix(prefix);
        let next = rest.and_then(|rest| rest.chars().next());
        let shouted = name.strip_prefix(prefix.to_uppercase().as_str());
        next.is_some_and(|next| next.is_ascii_uppercase() || next.is_ascii_digit())
            || shouted.is_some_and(|rest| rest.starts_with('_'))
    })
}

/// The name of a class in kebab-case: lower case, a `-` before each capital that
/// starts a word, a run of capitals split before its last (`HTTPClient` is
/// `http-client`).
#[must_use]
pub fn kebab_case(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut kebab = String::new();
    for (at, letter) in letters.iter().enumerate() {
        let before = at.checked_sub(1).map(|before| letters[before]);
        let after = letters.get(at + 1);
        let lower = |letter: &char| letter.is_ascii_lowercase();
        // A capital starts a word after what is no capital, and before a small letter.
        let after_word = before.is_some_and(|before| !before.is_ascii_uppercase());
        let ends_run = before.is_some() && after.is_some_and(lower);
        if letter.is_ascii_uppercase() && (after_word || ends_run) {
            kebab.push('-');
        }
        kebab.push(letter.to_ascii_lowercase());
    }
    kebab
}

/// Whether a file is named as a module is: `^[a-z0-9]+(-[a-z0-9]+)*(\.test)?\.js$`.
#[must_use]
pub fn is_module_name(file: &str) -> bool {
    let stem = file.strip_suffix(".js");
    let stem = stem.map(|stem| stem.strip_suffix(".test").unwrap_or(stem));
    let word = |word: &str| {
        let letters = word
            .chars()
            .all(|l| l.is_ascii_lowercase() || l.is_ascii_digit());
        letters && !word.is_empty()
    };
    stem.is_some_and(|stem| stem.split('-').all(word))
}

fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

/// How a name is to be written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Case {
    Camel,
    Pascal,
    Upper,
    /// Of a constant of the module that has no type: either of the two.
    CamelOrUpper,
}

struct Judge<'a> {
    source: &'a SourceFile,
    facts: &'a Facts,
    types: &'a Types,
    found: Vec<Diagnostic>,
}

impl Judge<'_> {
    fn report(&mut self, code: Code, span: Span, message: String) {
        let path = self.source.path();
        self.found.push(Diagnostic::new(code, path, span, message));
    }

    fn members(&self, ty: TypeId) -> Vec<TypeId> {
        match self.types.get(ty) {
            Type::Union(members) => members.clone(),
            _ => vec![ty],
        }
    }

    /// Whether every value of a type is of a primitive type.
    fn is_primitive(&self, ty: TypeId) -> bool {
        let primitive = |member: &TypeId| {
            matches!(
                self.types.get(*member),
                Type::Number
                    | Type::Int32
                    | Type::BigInt
                    | Type::String
                    | Type::Boolean
                    | Type::Literal(_)
            )
        };
        self.members(ty).iter().all(primitive)
    }

    /// Whether a type is exactly `boolean`: `true`, `false`, or either.
    fn is_boolean(&self, ty: TypeId) -> bool {
        let boolean = |member: &TypeId| {
            matches!(
                self.types.get(*member),
                Type::Boolean | Type::Literal(Literal::Boolean(_))
            )
        };
        self.members(ty).iter().all(boolean)
    }

    /// Judges a name: how it is written (E150), and whether it reads as a boolean
    /// when it is one and only then (E151). `ty` is the type of the value, or what a
    /// function gives.
    fn name(&mut self, written: &str, at: Span, (what, case): (&str, Case), ty: Option<TypeId>) {
        // A private name after its `#`, a name that is kept after its `_`.
        let name = written.strip_prefix('#').unwrap_or(written);
        let name = name.strip_prefix('_').unwrap_or(name);
        if name.is_empty() {
            return;
        }
        let (fits, how) = match case {
            Case::Camel => (is_camel_case(name), "camelCase, `^[a-z][A-Za-z0-9]*$`"),
            Case::Pascal => (is_pascal_case(name), "PascalCase, `^[A-Z][A-Za-z0-9]*$`"),
            Case::Upper => (
                is_upper_snake(name),
                "UPPER_SNAKE, `^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$`",
            ),
            Case::CamelOrUpper => (
                is_camel_case(name) || is_upper_snake(name),
                "camelCase, or UPPER_SNAKE for a primitive",
            ),
        };
        if !fits {
            let message = format!("`{written}` is {what}: its name is in {how} (SPEC.md §8.3)");
            self.report(Code::E150, at, message);
        }
        // What a function gives is what its name says.
        let given = ty.map(|ty| match self.types.get(ty) {
            Type::Function(function) => function.returns,
            _ => ty,
        });
        // What a type parameter stands for is not known to be a boolean, or not one.
        let open = |ty: &TypeId| matches!(self.types.get(*ty), Type::Var(_));
        let given = given.filter(|given| !self.members(*given).iter().any(open));
        let Some(given) = given.filter(|_| case != Case::Pascal) else {
            return;
        };
        let reads = reads_as_boolean(name);
        if self.is_boolean(given) && !reads {
            let message = format!(
                "`{written}` is a boolean: the name of one starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)"
            );
            self.report(Code::E151, at, message);
        }
        if !self.is_boolean(given) && reads {
            let class = |class: ClassId| {
                self.facts
                    .class_names
                    .get(&class)
                    .cloned()
                    .unwrap_or_default()
            };
            let message = format!(
                "`{written}` reads as a boolean and is a `{}`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
                Printer::new(self.types, &class).print(given)
            );
            self.report(Code::E151, at, message);
        }
    }

    /// Judges the members of a class: each a field, a method or an accessor.
    fn class(&mut self, class: Option<ClassId>, body: NodeRef<'_>) {
        for member in nodes(body) {
            let names = member.children().filter_map(|child| match child {
                Element::Token(token)
                    if matches!(
                        token.token().kind,
                        TokenKind::Ident | TokenKind::PrivateName(_)
                    ) =>
                {
                    Some(token.token().span)
                }
                _ => None,
            });
            let Some(at) = names.last() else {
                continue;
            };
            let name = self.source.slice(&at).unwrap_or_default();
            let shape = class.and_then(|class| self.facts.classes.get(&class));
            let fields = class.and_then(|class| self.facts.fields.get(&class));
            let ty = match member.kind() {
                NodeKind::ClassField => fields.and_then(|fields| fields.get(name).copied()),
                NodeKind::ClassMethod => {
                    shape.and_then(|shape| shape.signatures.get(name).copied())
                }
                _ => shape.and_then(|shape| shape.getters.get(name).copied().flatten()),
            };
            if name != "constructor" {
                self.name(name, at, ("a member of a class", Case::Camel), ty);
            }
        }
    }
}

/// E150 and E151 for each name that is not written as what it names is, and E152 for
/// a file that is not named as its module is.
#[must_use]
pub fn check_naming(
    source: &SourceFile,
    tree: &SyntaxTree,
    bindings: &Bindings,
    facts: &Facts,
    types: &Types,
) -> Vec<Diagnostic> {
    let mut judge = Judge {
        source,
        facts,
        types,
        found: Vec::new(),
    };
    for (at, declared) in bindings.declarations.iter().enumerate() {
        let ty = facts.declarations.get(&at).copied();
        let constant = declared.kind == DeclKind::Const && declared.scope == 0;
        let how = match (declared.kind, ty) {
            (DeclKind::Import, _) => continue,
            (DeclKind::Class, _) => ("a class", Case::Pascal),
            (_, Some(ty)) if constant && judge.is_primitive(ty) => {
                ("a constant of the module that is a primitive", Case::Upper)
            }
            (_, None) if constant => ("a constant of the module", Case::CamelOrUpper),
            (DeclKind::Function, _) => ("a function", Case::Camel),
            (DeclKind::Param, _) => ("a parameter", Case::Camel),
            _ => ("a binding", Case::Camel),
        };
        judge.name(&declared.name, declared.span, how, ty);
    }
    let mut pending = vec![tree.root()];
    let mut exported = Vec::new();
    while let Some(node) = pending.pop() {
        let inner: Vec<NodeRef<'_>> = nodes(node).collect();
        pending.extend(inner.iter().rev());
        if node.kind() == NodeKind::ClassBody {
            let holder = node.parent().map_or(0, |class| class.span().byte_start);
            let named = bindings.declarations.iter().position(|declared| {
                declared.kind == DeclKind::Class && declared.span.byte_start >= holder
            });
            let class = named.and_then(|named| facts.class_of.get(&named).copied());
            judge.class(class, node);
        }
        if node.kind() == NodeKind::ExportDecl {
            exported.push(inner.first().copied());
        }
    }
    // The file: its name, and the class it is named by when that is all it exports.
    let path = source.path();
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let start = tree.tokens().first().map(|token| token.span);
    let only = match exported.as_slice() {
        [Some(class)] if class.kind() == NodeKind::ClassDecl => class.tokens().get(1),
        _ => None,
    };
    let class = only.and_then(|name| source.slice(&name.span));
    let expected = class.map(|class| format!("{}.js", kebab_case(class)));
    let message = match expected {
        _ if !is_module_name(file) => Some(format!(
            "`{file}` is no name of a module: lower case words joined by `-`, with `.test` before `.js` for a test (SPEC.md §8.3)"
        )),
        Some(expected) if expected != file => Some(format!(
            "`{file}` exports the class `{}` and nothing else: a module is named by its class, `{expected}` (SPEC.md §8.3)",
            class.unwrap_or_default()
        )),
        _ => None,
    };
    if let Some((message, at)) = message.zip(start) {
        judge.report(Code::E152, at, message);
    }
    judge.found
}
