//! Doc comments (SPEC.md §13.7): a `/** */` block right above a declaration, or at the
//! top of a file before any code. Its text is prose, and tags that start a line:
//!
//! - E401: a tag the language does not have.
//! - E402: a tag that does not match what it documents. `@param` names a parameter
//!   (`options` for a pattern, `options.key` for a key of it), `@returns` is there
//!   only when a value is given, `@throws` names a class the body may throw, `@field`
//!   a public field, `@see` an export of a module. An exported function has a
//!   `@param` for each parameter and a `@returns` when it gives a value; an exported
//!   class a `@field` for each public field.
//! - E403: an example in which `*/` ends the comment.
//! - E301: an `@example` that asserts nothing: an example is a test.
//! - S030: a call of what is `@deprecated`.

use crate::structure::is_documented;
use sjs_bind::Bindings;
use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_infer::Facts;
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree, TokenKind, Trivia, TriviaKind};
use sjs_types::{Type, TypeId, Types};
use std::collections::{BTreeMap, BTreeSet};

/// The tags of a doc comment.
pub const TAGS: [&str; 8] = [
    "param",
    "returns",
    "throws",
    "field",
    "example",
    "see",
    "deprecated",
    "since",
];

/// A tag of a doc comment: `@name text`, with the fenced block that follows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The name, without its `@`.
    pub name: String,
    /// What follows the name, on its line and the lines after it.
    pub text: String,
    /// The code of the fenced block after it, when there is one.
    pub code: Option<String>,
    /// Where `@name` is written.
    pub at: Span,
}

/// A doc comment, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    /// The first paragraph.
    pub summary: String,
    /// The paragraphs after it, before the tags.
    pub description: String,
    /// The tags, in order.
    pub tags: Vec<Tag>,
    /// Whether a fenced block is still open where the comment ends.
    pub unclosed: bool,
    /// Where the comment is.
    pub span: Span,
}

impl Doc {
    /// The tags named `name`.
    pub fn tagged<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Tag> {
        self.tags.iter().filter(move |tag| tag.name == name)
    }
}

/// Reads a doc comment: the `*` that leads each line is no part of its text.
#[must_use]
pub fn read_doc(source: &SourceFile, comment: &Trivia) -> Doc {
    let whole = source.slice(&comment.span).unwrap_or_default();
    let inner = whole.strip_prefix("/**").unwrap_or(whole);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    let mut doc = Doc {
        summary: String::new(),
        description: String::new(),
        tags: Vec::new(),
        unclosed: false,
        span: comment.span,
    };
    let mut offset = comment.span.byte_start + "/**".len();
    let mut paragraphs = 0;
    for line in inner.split_inclusive('\n') {
        let unstarred = line.trim_start();
        let unstarred = unstarred.strip_prefix('*').unwrap_or(unstarred);
        let text = unstarred.strip_prefix(' ').unwrap_or(unstarred).trim_end();
        let start = offset + (line.len() - line.trim_start().len());
        let start = start
            + (line.trim_start().len() - line.trim_start().trim_start_matches(['*', ' ']).len());
        offset += line.len();
        let fence = text.trim_start().starts_with("```");
        if fence {
            doc.unclosed = !doc.unclosed;
            if let Some(tag) = doc.tags.last_mut().filter(|_| doc.unclosed) {
                tag.code = Some(String::new());
            }
            continue;
        }
        let tag = doc.tags.last_mut();
        if doc.unclosed {
            let code = tag.and_then(|tag| tag.code.as_mut());
            if let Some(code) = code {
                code.push_str(text);
                code.push('\n');
            }
        } else if let Some(named) = text.strip_prefix('@') {
            let name: String = named.chars().take_while(|l| !l.is_whitespace()).collect();
            let at = source.span(start, start + 1 + name.len());
            doc.tags.push(Tag {
                text: named[name.len()..].trim().to_owned(),
                name,
                code: None,
                at: at.unwrap_or(comment.span),
            });
        } else if let Some(tag) = tag {
            let joined = format!("{} {}", tag.text, text.trim());
            joined.trim().clone_into(&mut tag.text);
        } else if text.is_empty() {
            paragraphs += usize::from(!doc.summary.is_empty());
        } else {
            let part = if paragraphs == 0 {
                &mut doc.summary
            } else {
                &mut doc.description
            };
            let joined = format!("{part} {text}");
            joined.trim().clone_into(part);
        }
    }
    doc
}

fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

/// A node and every node inside it.
fn within(node: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        let inner: Vec<NodeRef<'_>> = nodes(node).collect();
        pending.extend(inner.into_iter().rev());
        found.push(node);
    }
    found
}

fn is_function(node: NodeRef<'_>) -> bool {
    matches!(
        node.kind(),
        NodeKind::FunctionDecl
            | NodeKind::FunctionExpr
            | NodeKind::ArrowFunction
            | NodeKind::ClassMethod
            | NodeKind::ClassAccessor
    )
}

/// The spans of the names a node is given directly: its identifiers, in order.
fn idents(node: NodeRef<'_>) -> Vec<Span> {
    let names = node.children().filter_map(|child| match child {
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
    names.collect()
}

/// What a module exports, as another module sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exports {
    /// The names it exports.
    pub names: BTreeSet<String>,
    /// Those of them that are `@deprecated`.
    pub deprecated: BTreeSet<String>,
}

/// The module `specifier` names from the module at `from`: the path, with its `.`
/// and `..` taken out.
#[must_use]
pub fn resolve(from: &str, specifier: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    parts.join("/")
}

/// What a doc comment documents.
#[derive(Clone, Copy)]
struct Documented<'t> {
    /// The declaration, without its `export`.
    declaration: NodeRef<'t>,
    /// The function it is, when it is one.
    function: Option<NodeRef<'t>>,
    /// Where it is named.
    name: Span,
    exported: bool,
}

/// A file with its doc comments, each with what it documents.
struct Module<'a, 't> {
    source: &'a SourceFile,
    /// Each doc comment: with what it is right above, or none for one that floats
    /// or is the comment of the module.
    docs: Vec<(Doc, Option<Documented<'t>>)>,
    /// What the module exports: each name, with the name it has in the module when
    /// it is declared there.
    exported: Vec<(String, Option<String>)>,
    /// The functions at the top of the module, by name.
    functions: BTreeMap<String, NodeRef<'t>>,
}

impl<'a, 't> Module<'a, 't> {
    fn text(&self, span: &Span) -> &'a str {
        self.source.slice(span).unwrap_or_default()
    }

    fn read(source: &'a SourceFile, tree: &'t SyntaxTree) -> Self {
        let mut module = Self {
            source,
            docs: Vec::new(),
            exported: Vec::new(),
            functions: BTreeMap::new(),
        };
        // What a doc comment may be above, by where it starts: the outermost first.
        let mut targets: BTreeMap<usize, NodeRef<'t>> = BTreeMap::new();
        for node in within(tree.root()) {
            let documents = matches!(
                node.kind(),
                NodeKind::ExportDecl
                    | NodeKind::FunctionDecl
                    | NodeKind::ConstDecl
                    | NodeKind::LetDecl
                    | NodeKind::ClassDecl
                    | NodeKind::ClassMethod
                    | NodeKind::ClassAccessor
                    | NodeKind::ClassField
            );
            if documents {
                targets.entry(node.span().byte_start).or_insert(node);
            }
        }
        let mut local = BTreeSet::new();
        for statement in nodes(tree.root()) {
            let from = statement.children().any(|child| match child {
                Element::Token(word) => module.text(&word.token().span) == "from",
                Element::Node(_) => false,
            });
            let specifiers = nodes(statement)
                .flat_map(nodes)
                .filter(|part| part.kind() == NodeKind::ExportSpecifier);
            for specifier in specifiers {
                let names = idents(specifier);
                let inner = names.first().map(|name| module.text(name).to_owned());
                let outer = names.last().map(|name| module.text(name).to_owned());
                local.extend(inner.clone().filter(|_| !from));
                module
                    .exported
                    .extend(outer.map(|outer| (outer, inner.filter(|_| !from))));
            }
        }

        for token in tree.tokens() {
            let comments = token
                .leading
                .iter()
                .enumerate()
                .filter(|(_, trivia)| matches!(trivia.kind, TriviaKind::DocComment { .. }));
            let comments: Vec<(usize, &Trivia)> = comments.collect();
            for (place, (_, comment)) in comments.iter().enumerate() {
                let last = place + 1 == comments.len();
                let target = targets.get(&token.span.byte_start).copied();
                let target = target.filter(|_| last && is_documented(token));
                let documented = target.map(|target| {
                    let exported = target.kind() == NodeKind::ExportDecl;
                    let inner = nodes(target).next().filter(|_| exported);
                    let declaration = inner.unwrap_or(target);
                    let value = nodes(declaration)
                        .filter(|part| part.kind() == NodeKind::Initializer)
                        .flat_map(nodes)
                        .find(|value| value.kind() == NodeKind::ArrowFunction);
                    let own = Some(declaration).filter(|own| is_function(*own));
                    let names = idents(declaration);
                    let name = names.last().copied().unwrap_or(declaration.span());
                    let listed = local.contains(module.text(&name));
                    Documented {
                        declaration,
                        function: own.or(value),
                        name,
                        exported: exported || listed,
                    }
                });
                module.docs.push((read_doc(source, comment), documented));
            }
        }
        module.top(tree);
        module
    }

    /// Reads the declarations at the top of the module: the functions, by name, and
    /// what is exported where it is declared.
    fn top(&mut self, tree: &'t SyntaxTree) {
        // Every function at the top, documented or not: a call is followed by name.
        for statement in nodes(tree.root()) {
            let inner = nodes(statement)
                .next()
                .filter(|_| statement.kind() == NodeKind::ExportDecl);
            let declaration = inner.unwrap_or(statement);
            let value = nodes(declaration)
                .filter(|part| part.kind() == NodeKind::Initializer)
                .flat_map(nodes)
                .find(|value| value.kind() == NodeKind::ArrowFunction);
            let own = Some(declaration).filter(|own| own.kind() == NodeKind::FunctionDecl);
            let name = idents(declaration)
                .last()
                .map(|name| self.text(name).to_owned());
            self.functions.extend(name.zip(own.or(value)));
            // What is exported where it is declared: a list has no name of its own.
            if inner.is_some_and(|inner| inner.kind() != NodeKind::NamedExports) {
                let name = idents(declaration)
                    .last()
                    .map(|name| self.text(name).to_owned());
                self.exported
                    .extend(name.map(|name| (name.clone(), Some(name))));
            }
        }
    }

    /// The names of the module that are `@deprecated` where they are declared.
    fn deprecated(&self) -> BTreeMap<&'a str, Span> {
        let marked = self.docs.iter().filter_map(|(doc, documented)| {
            let documented = documented.as_ref()?;
            doc.tagged("deprecated").next()?;
            Some((self.text(&documented.name), documented.name))
        });
        marked.collect()
    }
}

/// What a module exports, and which of its exports are `@deprecated`.
#[must_use]
pub fn exports_of(source: &SourceFile, tree: &SyntaxTree) -> Exports {
    let module = Module::read(source, tree);
    let deprecated = module.deprecated();
    let mut exports = Exports::default();
    for (outer, inner) in &module.exported {
        let marked = inner
            .as_ref()
            .is_some_and(|inner| deprecated.contains_key(inner.as_str()));
        exports.names.insert(outer.clone());
        exports.deprecated.extend(marked.then(|| outer.clone()));
    }
    exports
}

/// A declaration at the top of a module that has a doc comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// Its name in the module.
    pub name: String,
    /// Whether the module exports it.
    pub exported: bool,
    /// Its comment.
    pub doc: Doc,
}

/// The doc comments of a module, as documentation reads them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Documentation {
    /// The comment of the module: one at the top of the file that is above no
    /// declaration.
    pub module: Option<Doc>,
    /// The documented declarations at the top of the module, in order.
    pub declared: Vec<Declared>,
    /// What the module exports: each name, with the name it has in the module when
    /// it is declared there.
    pub exports: Vec<(String, Option<String>)>,
}

/// Reads the doc comments of a module for its documentation.
#[must_use]
pub fn documentation(source: &SourceFile, tree: &SyntaxTree) -> Documentation {
    let module = Module::read(source, tree);
    // The comments before the first token come first among the comments.
    let first = tree.tokens().first();
    let leading = first.map_or(0, |token| {
        let comments = token.leading.iter();
        comments
            .filter(|trivia| matches!(trivia.kind, TriviaKind::DocComment { .. }))
            .count()
    });
    let mut above = module.docs.iter().take(leading);
    let comment = above.find(|(_, documented)| documented.is_none());
    let mut top = BTreeSet::new();
    for statement in nodes(tree.root()) {
        top.insert(statement.span().byte_start);
        top.extend(nodes(statement).next().map(|inner| inner.span().byte_start));
    }
    let declared = module.docs.iter().filter_map(|(doc, documented)| {
        let documented = documented.as_ref()?;
        let at = documented.declaration.span().byte_start;
        top.contains(&at).then(|| Declared {
            name: module.text(&documented.name).to_owned(),
            exported: documented.exported,
            doc: doc.clone(),
        })
    });
    Documentation {
        module: comment.map(|(doc, _)| doc.clone()),
        declared: declared.collect(),
        exports: module.exported.clone(),
    }
}

/// E403 for each doc comment that ends inside a fenced block: an example in which
/// `*/` ended the comment. At the `*/`.
#[must_use]
pub fn unclosed_examples(source: &SourceFile, tree: &SyntaxTree) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let comments = tree.tokens().iter().flat_map(|token| &token.leading);
    for comment in comments.filter(|trivia| matches!(trivia.kind, TriviaKind::DocComment { .. })) {
        if read_doc(source, comment).unclosed {
            let end = comment.span.byte_end;
            let at = source.span(end - 2, end).unwrap_or(comment.span);
            let message = "`*/` ends the comment here, inside an example: the rest of the example would be code; write the example without `*/` (SPEC.md §13.7)";
            found.push(Diagnostic::new(Code::E403, source.path(), at, message));
        }
    }
    found
}

/// What the checks of a file read: its types, and the exports of the modules it
/// names.
pub struct Known<'a> {
    /// The names of the file.
    pub bindings: &'a Bindings,
    /// The types of its declarations.
    pub facts: &'a Facts,
    /// The types they are interned in.
    pub types: &'a Types,
    /// What each module that is known exports, by its path.
    pub exports: &'a BTreeMap<String, Exports>,
}

struct Judge<'a, 't> {
    module: Module<'a, 't>,
    known: &'a Known<'a>,
    found: Vec<Diagnostic>,
}

impl<'a, 't> Judge<'a, 't> {
    fn report(&mut self, code: Code, span: Span, message: String) {
        let path = self.module.source.path();
        self.found.push(Diagnostic::new(code, path, span, message));
    }

    /// The parameters of a function: each name, with `options` for a pattern, and
    /// the keys the patterns take.
    fn parameters(&self, function: NodeRef<'t>) -> (Vec<(&'a str, Span)>, BTreeSet<&'a str>) {
        let mut names = Vec::new();
        let mut keys = BTreeSet::new();
        let lists = nodes(function).filter(|part| part.kind() == NodeKind::Params);
        for parameter in lists.flat_map(nodes) {
            let ident = idents(parameter).first().copied();
            let name = ident.map_or("options", |name| self.module.text(&name));
            names.push((name, ident.unwrap_or(parameter.span())));
            let properties = nodes(parameter)
                .flat_map(nodes)
                .filter(|part| part.kind() == NodeKind::PatternProperty);
            for property in properties {
                let key = property
                    .tokens()
                    .first()
                    .map(|key| self.module.text(&key.span));
                keys.extend(key);
            }
        }
        (names, keys)
    }

    /// Whether a function gives a value: by its type when it has one, else by
    /// whether it returns one.
    fn gives(&self, documented: &Documented<'t>, function: NodeRef<'t>) -> bool {
        let declarations = self.known.bindings.declarations.iter();
        let mut declarations = declarations.enumerate();
        let declared = declarations
            .find(|(_, declared)| declared.span.byte_start == documented.name.byte_start);
        let ty = declared.and_then(|(at, _)| self.known.facts.declarations.get(&at).copied());
        if let Some(Type::Function(typed)) = ty.map(|ty| self.known.types.get(ty)) {
            let returns = typed.returns;
            let nothing = match self.known.types.get(returns) {
                Type::Promise(inner) => *inner == TypeId::UNDEFINED,
                _ => returns == TypeId::UNDEFINED,
            };
            return !nothing;
        }
        let body = function.children().last();
        let block = matches!(body, Some(Element::Node(body)) if body.kind() == NodeKind::Block);
        let own = own_nodes(function);
        let returns = own
            .iter()
            .any(|node| node.kind() == NodeKind::ReturnStmt && node.children().count() > 1);
        returns || (function.kind() == NodeKind::ArrowFunction && !block)
    }

    /// The classes a function may throw: with `throw new C`, in it or in a function
    /// of the module it calls; and whether it calls what the module does not hold.
    fn thrown(
        &self,
        function: NodeRef<'t>,
        seen: &mut BTreeSet<usize>,
    ) -> (BTreeSet<&'a str>, bool) {
        let mut classes = BTreeSet::new();
        let mut open = false;
        if !seen.insert(function.span().byte_start) {
            return (classes, open);
        }
        for node in own_nodes(function) {
            let parts: Vec<Element<'t>> = node.children().collect();
            match (node.kind(), parts.as_slice()) {
                (NodeKind::NewExpr, [_, Element::Token(class), ..]) => {
                    let thrown = node
                        .parent()
                        .is_some_and(|parent| parent.kind() == NodeKind::ThrowStmt);
                    classes.extend(thrown.then(|| self.module.text(&class.token().span)));
                }
                (NodeKind::CallExpr, [Element::Token(callee), ..]) => {
                    let name = self.module.text(&callee.token().span);
                    match self.module.functions.get(name) {
                        Some(helper) => {
                            let (more, further) = self.thrown(*helper, seen);
                            classes.extend(more);
                            open |= further;
                        }
                        None => open = true,
                    }
                }
                _ => {}
            }
        }
        (classes, open)
    }

    /// Judges the tags of a doc comment that are the same wherever it is: E401 for
    /// one the language does not have, an `@example` and a `@see`.
    fn anywhere(&mut self, doc: &Doc) {
        let path = self.module.source.path();
        for tag in &doc.tags {
            let name = tag.name.as_str();
            if !TAGS.contains(&name) {
                let message = format!(
                    "`@{name}` is no tag of a doc comment: the tags are `@param`, `@returns`, `@throws`, `@field`, `@example`, `@see`, `@deprecated` and `@since` (SPEC.md §13.7)"
                );
                self.report(Code::E401, tag.at, message);
            }
            match (name, &tag.code) {
                ("example", None) => {
                    let message =
                        "an `@example` is a fenced `js` block after the tag (SPEC.md §13.7)";
                    self.report(Code::E402, tag.at, message.to_owned());
                }
                ("example", Some(code)) if !code.contains("expect(") => {
                    let message = "this example asserts nothing: an example is a test, and has an `expect(…)` (SPEC.md §13.7)";
                    self.report(Code::E301, tag.at, message.to_owned());
                }
                ("see", _) => {
                    let target = tag.text.split_whitespace().next().unwrap_or_default();
                    let parts = target.split_once('#');
                    let relative = |module: &str| {
                        (module.starts_with("./") || module.starts_with("../"))
                            && module.strip_suffix(".js").is_some()
                    };
                    let parts =
                        parts.filter(|(module, export)| relative(module) && !export.is_empty());
                    let Some((module, export)) = parts else {
                        let message = format!(
                            "`@see {target}` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)"
                        );
                        self.report(Code::E402, tag.at, message);
                        continue;
                    };
                    let exports = self.known.exports.get(&resolve(path, module));
                    if exports.is_some_and(|exports| !exports.names.contains(export)) {
                        let message = format!(
                            "`@see {target}`: `{module}` exports no `{export}` (SPEC.md §13.7)"
                        );
                        self.report(Code::E402, tag.at, message);
                    }
                }
                _ => {}
            }
        }
    }

    /// Judges the tags of a doc comment against the function it documents.
    fn function(&mut self, doc: &Doc, documented: &Documented<'t>, function: NodeRef<'t>) {
        let (names, keys) = self.parameters(function);
        let patterned = names.iter().any(|(name, _)| *name == "options");
        let mut told = BTreeSet::new();
        for tag in doc.tagged("param") {
            let name = tag.text.split_whitespace().next().unwrap_or_default();
            let (whole, key) = name
                .split_once('.')
                .map_or((name, None), |(whole, key)| (whole, Some(key)));
            let fits = match key {
                None => names.iter().any(|(known, _)| *known == name),
                Some(key) => whole == "options" && patterned && keys.contains(key),
            };
            told.insert(whole.to_owned());
            if !fits {
                let message = format!(
                    "`@param {name}` names no parameter of `{}`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)",
                    self.module.text(&documented.name)
                );
                self.report(Code::E402, tag.at, message);
            }
        }
        let top = !matches!(
            function.kind(),
            NodeKind::ClassMethod | NodeKind::ClassAccessor
        );
        let asked = documented.exported && top;
        for (name, at) in names
            .iter()
            .filter(|(name, _)| asked && !told.contains(*name))
        {
            let message = format!(
                "the parameter `{name}` has no `@param`: an exported function says what each takes (SPEC.md §13.7)"
            );
            self.report(Code::E402, *at, message);
        }
        let gives = self.gives(documented, function);
        let returns = doc.tagged("returns").next();
        if let Some(tag) = returns.filter(|_| !gives) {
            let message = format!(
                "`@returns` on `{}`, which gives no value (SPEC.md §13.7)",
                self.module.text(&documented.name)
            );
            self.report(Code::E402, tag.at, message);
        }
        if asked && gives && returns.is_none() {
            let message = format!(
                "`{}` gives a value and has no `@returns`: an exported function says what it gives (SPEC.md §13.7)",
                self.module.text(&documented.name)
            );
            self.report(Code::E402, documented.name, message);
        }
        let (thrown, open) = self.thrown(function, &mut BTreeSet::new());
        for tag in doc.tagged("throws") {
            let class = tag.text.split_whitespace().next().unwrap_or_default();
            if !thrown.contains(class) && !open {
                let message = format!(
                    "`@throws {class}`: nothing `{}` runs has a `throw new {class}` (SPEC.md §13.7)",
                    self.module.text(&documented.name)
                );
                self.report(Code::E402, tag.at, message);
            }
        }
    }

    /// Judges the `@field` tags of a doc comment against the class it documents.
    fn class(&mut self, doc: &Doc, documented: &Documented<'t>) {
        let bodies =
            nodes(documented.declaration).filter(|part| part.kind() == NodeKind::ClassBody);
        let fields = bodies
            .flat_map(nodes)
            .filter(|member| member.kind() == NodeKind::ClassField);
        let fields = fields.filter_map(|field| idents(field).last().copied());
        let fields: Vec<(&str, Span)> = fields.map(|at| (self.module.text(&at), at)).collect();
        let public = |name: &str| !name.starts_with('#');
        let mut told = BTreeSet::new();
        for tag in doc.tagged("field") {
            let name = tag.text.split_whitespace().next().unwrap_or_default();
            told.insert(name.to_owned());
            if !public(name) || !fields.iter().any(|(field, _)| *field == name) {
                let message = format!(
                    "`@field {name}` names no public field of `{}` (SPEC.md §13.7)",
                    self.module.text(&documented.name)
                );
                self.report(Code::E402, tag.at, message);
            }
        }
        let lacking = fields
            .iter()
            .filter(|(name, _)| documented.exported && public(name) && !told.contains(*name));
        for (name, at) in lacking {
            let message = format!(
                "the field `{name}` has no `@field`: an exported class says what each public field is (SPEC.md §13.7)"
            );
            self.report(Code::E402, *at, message);
        }
    }

    /// S030 for each call of what is `@deprecated`: a name of the module, or one it
    /// imports from a module that says so.
    fn deprecated_calls(&mut self, tree: &'t SyntaxTree) {
        let bindings = self.known.bindings;
        let path = self.module.source.path();
        let marked = self.module.deprecated();
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        let mut called: BTreeSet<usize> = BTreeSet::new();
        let declared = |at: &Span| {
            let mut declarations = bindings.declarations.iter();
            declarations.position(|declared| declared.span.byte_start == at.byte_start)
        };
        gone.extend(marked.values().filter_map(declared));
        for node in within(tree.root()) {
            let parts: Vec<Element<'t>> = node.children().collect();
            let target = match node.kind() {
                NodeKind::CallExpr => parts.first(),
                NodeKind::NewExpr => parts.get(1),
                _ => None,
            };
            called.extend(target.map(|target| match target {
                Element::Token(name) => name.token().span.byte_start,
                Element::Node(inner) => inner.span().byte_end,
            }));
            if node.kind() == NodeKind::ImportDecl {
                let from = node
                    .tokens()
                    .last()
                    .map(|path| self.module.text(&path.span));
                let from = from.unwrap_or_default().trim_matches(['"', '\'']);
                let exports = self.known.exports.get(&resolve(path, from));
                let specifiers = nodes(node)
                    .flat_map(nodes)
                    .filter(|part| part.kind() == NodeKind::ImportSpecifier);
                for specifier in specifiers {
                    let names = idents(specifier);
                    let taken = names.first().map(|name| self.module.text(name));
                    let marked = taken
                        .zip(exports)
                        .is_some_and(|(taken, exports)| exports.deprecated.contains(taken));
                    let local = names.last().and_then(declared);
                    gone.extend(local.filter(|_| marked));
                }
            }
        }
        for reference in &bindings.references {
            let deprecated = reference
                .declaration
                .is_some_and(|declared| gone.contains(&declared));
            if deprecated && called.contains(&reference.span.byte_start) {
                let message = format!(
                    "`{}` is deprecated: its doc comment says what to call in its stead (SPEC.md §13.7)",
                    reference.name
                );
                self.report(Code::S030, reference.span, message);
            }
        }
    }
}

/// A function and what is in it, down to the functions in it and no further.
fn own_nodes(function: NodeRef<'_>) -> Vec<NodeRef<'_>> {
    let mut found = Vec::new();
    let mut pending: Vec<NodeRef<'_>> = nodes(function).collect();
    while let Some(node) = pending.pop() {
        if !is_function(node) {
            pending.extend(nodes(node));
            found.push(node);
        }
    }
    found
}

/// E401 and E402 for the tags of each doc comment, E301 for an example that asserts
/// nothing, and S030 for each call of what is deprecated.
#[must_use]
pub fn check_docs<'a>(
    source: &'a SourceFile,
    tree: &'a SyntaxTree,
    known: &'a Known<'a>,
) -> Vec<Diagnostic> {
    let module = Module::read(source, tree);
    let docs = module.docs.clone();
    let mut judge = Judge {
        module,
        known,
        found: Vec::new(),
    };
    for (doc, documented) in &docs {
        judge.anywhere(doc);
        let function = documented.and_then(|documented| documented.function);
        let class =
            documented.filter(|documented| documented.declaration.kind() == NodeKind::ClassDecl);
        // What a tag is of: a function, a class, or nothing that has it.
        let of_function = ["param", "returns", "throws"];
        for tag in &doc.tags {
            let name = tag.name.as_str();
            let stray = (of_function.contains(&name) && function.is_none())
                || (name == "field" && class.is_none());
            if stray {
                let what = if name == "field" {
                    "a class"
                } else {
                    "a function"
                };
                let message = format!(
                    "`@{name}` is a tag of {what}: this comment documents none (SPEC.md §13.7)"
                );
                judge.report(Code::E402, tag.at, message);
            }
        }
        if let Some((documented, function)) = documented.as_ref().zip(function) {
            judge.function(doc, documented, function);
        }
        if let Some(class) = &class {
            judge.class(doc, class);
        }
    }
    judge.deprecated_calls(tree);
    judge.found
}
