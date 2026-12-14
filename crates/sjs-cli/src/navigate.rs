//! Where the names of a program lead (STORIES.md US-164, SPEC.md §13.9): the
//! definition of what is at a place, every use of it, and the symbols of a file
//! and of the program.
//!
//! What is at a place is one of three things: a declaration, which an import
//! leads to through every re-export; a module, which a namespace import, a JSON
//! default import and a path name; or a global of the ambient library, which is
//! declared nowhere and used wherever its name is. A name in the example of a doc
//! comment is a name of the module's scope: that is where an example runs.

use sjs_bind::{Bindings, Bound, DeclKind, Links, Module, ModuleGraph};
use sjs_diag::{SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree, TokenKind, TokenRef, TriviaKind};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A stretch of a file: the bytes from and to. A whole file is its first byte.
pub(crate) type Place = (PathBuf, (usize, usize));

/// What a name leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    /// A declaration: its module, and where its name is written.
    Declared(PathBuf, Span),
    /// A module, as a whole.
    Whole(PathBuf),
    /// A global of the ambient library, by its name.
    Global(String),
}

/// A module that is linked: its text, its tree and its names.
struct Read<'a> {
    module: &'a Module,
    source: &'a SourceFile,
    tree: &'a SyntaxTree,
    names: &'a Bindings,
}

/// The module at `path`, when it is a script that is linked.
fn read<'a>(graph: &'a ModuleGraph, links: &'a Links, path: &Path) -> Option<Read<'a>> {
    let module = graph.get(path)?;
    let (source, tree) = crate::report::script_of(module)?;
    let names = links.names(path)?;
    Some(Read {
        module,
        source,
        tree,
        names,
    })
}

/// Every module of a program that is a script and is linked.
fn scripts<'a>(graph: &'a ModuleGraph, links: &'a Links) -> impl Iterator<Item = Read<'a>> {
    graph
        .modules()
        .filter_map(|module| read(graph, links, &module.path))
}

/// The name or the string a place is in, or just after.
fn token_at(node: NodeRef<'_>, at: usize) -> Option<TokenRef<'_>> {
    let mut found = None;
    for child in node.children() {
        let span = match child {
            Element::Token(token) => token.token().span,
            Element::Node(inner) => inner.span(),
        };
        if !(span.byte_start..=span.byte_end).contains(&at) {
            continue;
        }
        let inner = match child {
            Element::Token(token) => {
                let kind = &token.token().kind;
                let named = matches!(kind, TokenKind::Ident | TokenKind::String(_));
                named.then_some(token)
            }
            Element::Node(inner) => token_at(inner, at),
        };
        found = inner.or(found);
    }
    found
}

/// Whether a letter is one a name is written with.
fn of_a_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

/// The names written in the examples of the doc comments of a file, each with
/// where it is: the words inside the fenced blocks, but for the keys of members.
fn example_names(source: &SourceFile, tree: &SyntaxTree) -> Vec<(String, (usize, usize))> {
    let mut found = Vec::new();
    let comments = tree.tokens().iter().flat_map(|token| &token.leading);
    let comments = comments.filter(|trivia| matches!(trivia.kind, TriviaKind::DocComment { .. }));
    for comment in comments {
        let text = source.slice(&comment.span).unwrap_or_default();
        let mut inside = false;
        let mut start = comment.span.byte_start;
        for line in text.split_inclusive('\n') {
            let fence = line.trim_start_matches([' ', '\t', '*']).starts_with("```");
            if inside && !fence {
                let mut word: Option<usize> = None;
                let letters = line.char_indices().chain([(line.len(), ' ')]);
                for (at, letter) in letters {
                    match (word, of_a_name(letter)) {
                        (None, true) => word = Some(at),
                        (Some(from), false) => {
                            let name = &line[from..at];
                            let key = line[..from].ends_with('.');
                            let number = name.starts_with(|first: char| first.is_ascii_digit());
                            if !key && !number {
                                found.push((name.to_owned(), (start + from, start + at)));
                            }
                            word = None;
                        }
                        _ => {}
                    }
                }
            }
            inside = inside != fence;
            start += line.len();
        }
    }
    found
}

/// Whether a name is a global of the ambient library.
fn is_global(name: &str) -> bool {
    sjs_bind::ambient::Table::shipped().global(name).is_some()
}

/// What a name is bound to, as where it leads: a declaration, or a module.
fn of_bound(bound: Bound) -> Target {
    match bound {
        Bound::Declaration { module, span } => Target::Declared(module, span),
        Bound::Namespace(module) | Bound::Json(module) => Target::Whole(module),
    }
}

/// What a declaration of a module is: itself, or for an import what it is bound
/// to, through every re-export.
fn declared(links: &Links, file: &Read<'_>, declaration: usize) -> Target {
    let found = &file.names.declarations[declaration];
    let here = Target::Declared(file.module.path.clone(), found.span);
    if found.kind != DeclKind::Import {
        return here;
    }
    // An import that is bound to nothing is all there is of it.
    let bound = links.import(&file.module.path, &found.name);
    bound.map_or(here, of_bound)
}

/// What a name of the module's scope is: a declaration of the module, else a
/// global, else nothing.
fn named(links: &Links, file: &Read<'_>, name: &str) -> Option<Target> {
    let declaration = file.names.lookup(0, name);
    let found = declaration.map(|declaration| declared(links, file, declaration));
    found.or_else(|| is_global(name).then(|| Target::Global(name.to_owned())))
}

/// What the export `name` of the module at `module` is.
fn exported(links: &Links, module: &Path, name: &str) -> Option<Target> {
    links.export(module, name).map(of_bound)
}

/// The module the path of an import or an export declaration names.
fn path_target(file: &Read<'_>, declaration: NodeRef<'_>) -> Option<PathBuf> {
    let strings = declaration.tokens().iter();
    let mut strings = strings.filter(|token| matches!(token.kind, TokenKind::String(_)));
    let path = strings.next()?.span;
    let imports = file.module.imports.iter();
    let mut imports = imports.filter(|import| import.span == path);
    imports.next()?.target.clone()
}

/// The names a file asks other modules for: the first name of each entry of the
/// list of an import or an export, with the declaration it is in.
fn asked_names<'a>(file: &Read<'a>) -> Vec<(NodeRef<'a>, Span)> {
    let nodes = |node: NodeRef<'a>| {
        node.children().filter_map(|child| match child {
            Element::Node(inner) => Some(inner),
            Element::Token(_) => None,
        })
    };
    let mut found = Vec::new();
    for declaration in nodes(file.tree.root()) {
        let lists = nodes(declaration)
            .filter(|list| matches!(list.kind(), NodeKind::NamedImports | NodeKind::NamedExports));
        for entry in lists.flat_map(nodes) {
            let first = entry.tokens().first().map(|first| first.span);
            found.extend(first.map(|first| (declaration, first)));
        }
    }
    found
}

/// The declaration a node is part of that names a path, when it is part of one.
fn naming_path(mut node: NodeRef<'_>) -> Option<NodeRef<'_>> {
    loop {
        let kind = node.kind();
        if matches!(
            kind,
            NodeKind::ImportDecl | NodeKind::ExportDecl | NodeKind::ImportCall
        ) {
            return Some(node);
        }
        node = node.parent()?;
    }
}

/// What is at the byte `at` of a file.
fn target_at(links: &Links, file: &Read<'_>, at: usize) -> Option<Target> {
    let Some(token) = token_at(file.tree.root(), at) else {
        // No name of the code: one of an example, when the place is in one.
        let names = example_names(file.source, file.tree).into_iter();
        let mut names = names.filter(|(_, (from, to))| (*from..=*to).contains(&at));
        return named(links, file, &names.next()?.0);
    };
    let span = token.token().span;
    let around = naming_path(token.parent());
    if matches!(token.token().kind, TokenKind::String(_)) {
        // A path names its module.
        return path_target(file, around?).map(Target::Whole);
    }
    let text = file.source.slice(&span).unwrap_or_default();
    let references = file.names.references.iter();
    let mut used = references.filter(|reference| reference.span.byte_start == span.byte_start);
    if let Some(reference) = used.next() {
        let found = reference.declaration.map(|at| declared(links, file, at));
        return found.or_else(|| is_global(text).then(|| Target::Global(text.to_owned())));
    }
    let declarations = file.names.declarations.iter();
    let mut declares = declarations
        .enumerate()
        .filter(|(_, found)| found.span == span);
    if let Some((declaration, _)) = declares.next() {
        return Some(declared(links, file, declaration));
    }
    // The key of a namespace: what the module exports by that name.
    let keyed = file.names.references.iter().find(|reference| {
        reference
            .member
            .as_ref()
            .is_some_and(|(_, key)| *key == span)
    });
    if let Some(reference) = keyed {
        let whole = reference.declaration.map(|at| declared(links, file, at));
        return match whole {
            Some(Target::Whole(module)) => exported(links, &module, text),
            _ => None,
        };
    }
    // A name of the list of an import or an export that names a path: what the
    // module at the path exports by it.
    let module = path_target(file, around?)?;
    exported(links, &module, text)
}

/// What the script at `path` has at its byte `at`.
fn target_in(graph: &ModuleGraph, links: &Links, path: &Path, at: usize) -> Option<Target> {
    let file = read(graph, links, path)?;
    target_at(links, &file, at)
}

/// Where what is at a place is declared: nowhere, for a global and for what is
/// no name.
pub(crate) fn definition(graph: &ModuleGraph, links: &Links, path: &Path, at: usize) -> Vec<Place> {
    let place = target_in(graph, links, path, at).and_then(|target| match target {
        Target::Declared(module, span) => Some((module, (span.byte_start, span.byte_end))),
        Target::Whole(module) => Some((module, (0, 0))),
        Target::Global(_) => None,
    });
    place.into_iter().collect()
}

/// Every use of what is at a place, in every module of the program, in order:
/// each name that is it, each import of it, each key of a namespace that is it,
/// each name of an example that is it; and where it is declared, when `declaring`.
pub(crate) fn references(
    graph: &ModuleGraph,
    links: &Links,
    (path, at): (&Path, usize),
    declaring: bool,
) -> Vec<Place> {
    let Some(target) = target_in(graph, links, path, at) else {
        return Vec::new();
    };
    let mut found: BTreeSet<Place> = BTreeSet::new();
    for file in scripts(graph, links) {
        let here = &file.module.path;
        let mut add = |span: (usize, usize)| found.insert((here.clone(), span));
        for reference in &file.names.references {
            let whole = reference.declaration.map(|at| declared(links, &file, at));
            let global = || Some(Target::Global(reference.name.clone()));
            let is = whole
                .clone()
                .or_else(|| global().filter(|_| is_global(&reference.name)));
            if is.as_ref() == Some(&target) {
                add((reference.span.byte_start, reference.span.byte_end));
            }
            // The key of a namespace is what the module exports by it.
            let key = reference.member.as_ref().and_then(|(key, span)| {
                let module = match &whole {
                    Some(Target::Whole(module)) => Some(module),
                    _ => None,
                };
                let named = exported(links, module?, key.as_deref()?);
                (named.as_ref() == Some(&target)).then_some(*span)
            });
            if let Some(key) = key {
                add((key.byte_start, key.byte_end));
            }
        }
        for (declaration, found) in file.names.declarations.iter().enumerate() {
            let import = found.kind == DeclKind::Import;
            if import && declared(links, &file, declaration) == target {
                add((found.span.byte_start, found.span.byte_end));
            }
        }
        // A name asked of another module, in the list of an import or an export
        // that names it: what that module exports by the name.
        for (name, span) in asked_names(&file) {
            let module = path_target(&file, name);
            let text = file.source.slice(&span).unwrap_or_default();
            let named = module.and_then(|module| exported(links, &module, text));
            if named.as_ref() == Some(&target) {
                add((span.byte_start, span.byte_end));
            }
        }
        for (name, span) in example_names(file.source, file.tree) {
            if named(links, &file, &name).as_ref() == Some(&target) {
                add(span);
            }
        }
    }
    if let Target::Declared(module, span) = &target {
        // An import of it is a use; its own name is where it is declared.
        let own = (module.clone(), (span.byte_start, span.byte_end));
        found.remove(&own);
        if declaring {
            found.insert(own);
        }
    }
    found.into_iter().collect()
}

/// A symbol: its name, what kind of thing it is (as the protocol numbers them),
/// what it is in, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Symbol {
    pub name: String,
    pub kind: i64,
    pub container: String,
    pub place: Place,
}

/// The protocol's number for a module, a class, a function, a variable and a
/// constant.
const MODULE: i64 = 2;
const CLASS: i64 = 5;
const FUNCTION: i64 = 12;
const VARIABLE: i64 = 13;
const CONSTANT: i64 = 14;

/// The kind of a declaration: a `const` that holds a function is a function.
fn kind_of(file: &Read<'_>, declaration: usize) -> i64 {
    let found = &file.names.declarations[declaration];
    let rest = file
        .source
        .text()
        .get(found.span.byte_end..)
        .unwrap_or_default();
    let value = rest.trim_start().strip_prefix('=').map(str::trim_start);
    // An arrow is written `(…) =>`, `name =>` or `async …`.
    let arrow = value.is_some_and(|value| {
        let head = value.split('\n').next().unwrap_or_default();
        head.contains("=>") || value.starts_with("async ")
    });
    match found.kind {
        DeclKind::Class => CLASS,
        DeclKind::Function => FUNCTION,
        DeclKind::Const if arrow => FUNCTION,
        DeclKind::Const => CONSTANT,
        DeclKind::Import | DeclKind::Let | DeclKind::Param | DeclKind::Catch => VARIABLE,
    }
}

/// The symbols of a file: what it declares at its top, in order, imports apart.
pub(crate) fn document_symbols(graph: &ModuleGraph, links: &Links, path: &Path) -> Vec<Symbol> {
    let file = read(graph, links, path);
    let symbols = file.iter().flat_map(|file| {
        let declarations = file.names.declarations.iter().enumerate();
        let own =
            declarations.filter(|(_, found)| found.scope == 0 && found.kind != DeclKind::Import);
        own.map(|(declaration, found)| Symbol {
            name: found.name.clone(),
            kind: kind_of(file, declaration),
            container: file.module.name.clone(),
            place: (
                file.module.path.clone(),
                (found.span.byte_start, found.span.byte_end),
            ),
        })
    });
    symbols.collect()
}

/// The symbols of a program whose name has `query` in it, whatever the case of
/// either: each module, and each export of each with the module it is declared in.
pub(crate) fn workspace_symbols(graph: &ModuleGraph, links: &Links, query: &str) -> Vec<Symbol> {
    let query = query.to_lowercase();
    let mut found = Vec::new();
    for module in graph.modules() {
        found.push(Symbol {
            name: module.name.clone(),
            kind: MODULE,
            container: String::new(),
            place: (module.path.clone(), (0, 0)),
        });
        for name in links.exports(&module.path) {
            let home = match exported(links, &module.path, name) {
                Some(Target::Declared(home, span)) => read(graph, links, &home).zip(Some(span)),
                _ => None,
            };
            let symbol = home.and_then(|(file, span)| {
                let declarations = file.names.declarations.iter();
                let declaration = declarations
                    .into_iter()
                    .position(|found| found.span == span);
                declaration.map(|declaration| Symbol {
                    name: name.to_owned(),
                    kind: kind_of(&file, declaration),
                    container: module.name.clone(),
                    place: (file.module.path.clone(), (span.byte_start, span.byte_end)),
                })
            });
            found.extend(symbol);
        }
    }
    found.retain(|symbol| symbol.name.to_lowercase().contains(&query));
    found
}
