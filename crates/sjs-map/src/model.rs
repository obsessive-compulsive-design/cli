//! The layers of the map, and how they are read off a program.

use sjs_bind::ambient::Table;
use sjs_bind::{Bindings, Bound, Content, DeclKind, Links, ModuleGraph};
use sjs_infer::{infer_program, types_document, ModuleTypes};
use sjs_syntax::{Element, NodeKind, NodeRef};
use sjs_types::{ClassId, Printer, Type, TypeId, Types};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// An export of a module, with its inferred signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// The name it is exported by.
    pub name: String,
    /// Its signature in the notation of SPEC.md §13.7.
    pub signature: String,
}

/// A module of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleEntry {
    /// The module, as diagnostics name it.
    pub path: String,
    /// Whether evaluating it does nothing but declare.
    pub pure: bool,
    /// Its exports, by name.
    pub exports: Vec<Export>,
    /// The ambient globals it names.
    pub globals: Vec<String>,
}

/// What a module imports, and how far it is from the roots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The module.
    pub path: String,
    /// How many imports the shortest way to it from a root has.
    pub depth: usize,
    /// The modules it imports, by path.
    pub imports: Vec<String>,
}

/// A field or a method of a class, with its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Its name.
    pub name: String,
    /// Its type, in the notation.
    pub ty: String,
}

/// A class of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassEntry {
    /// The module that declares it.
    pub module: String,
    /// Its name.
    pub name: String,
    /// The classes it extends, the nearest first.
    pub extends: Vec<String>,
    /// Its fields, by name.
    pub fields: Vec<Member>,
    /// Its methods, by name.
    pub methods: Vec<Member>,
}

/// A shape two or more exports share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    /// Its keys: `{ x, y }`.
    pub name: String,
    /// The shape, in the notation.
    pub ty: String,
    /// The exports it is in the type of, each `path#name`.
    pub exports: Vec<String>,
}

/// What an exported function reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// The module that declares the function.
    pub module: String,
    /// The function.
    pub name: String,
    /// The exported functions it calls, itself or through what it calls: each
    /// `path#name`.
    pub reaches: Vec<String>,
}

/// The map: its four layers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Map {
    /// The modules, by path.
    pub modules: Vec<ModuleEntry>,
    /// The dependencies of each module, by path.
    pub dependencies: Vec<Dependency>,
    /// The classes, by module and then by name.
    pub classes: Vec<ClassEntry>,
    /// The shapes that are shared, by name.
    pub shapes: Vec<Shape>,
    /// The reach of each exported function, by module and then by name.
    pub calls: Vec<Reach>,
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
        pending.extend(nodes(node));
        found.push(node);
    }
    found
}

/// The declarations of a file that are exported: where they are declared, or in a
/// list.
fn exported(bindings: &Bindings) -> BTreeSet<usize> {
    let listed = bindings.references.iter().filter(|named| named.export);
    let listed = listed.filter_map(|named| named.declaration);
    let declared = bindings.declarations.iter().enumerate();
    let declared = declared.filter(|(_, declared)| declared.exported);
    listed.chain(declared.map(|(at, _)| at)).collect()
}

/// The shapes in a type: of itself, of what a function takes and gives, of what an
/// array or a promise holds, of each member of a union, and of the keys of a shape.
fn shapes_in(types: &Types, ty: TypeId, found: &mut BTreeMap<TypeId, Vec<String>>) {
    let inner: Vec<TypeId> = match types.get(ty) {
        Type::Object(properties) => {
            // A shape with its keys: one already found is not gone into again.
            let keys = properties.iter().map(|property| property.key.clone());
            if found.insert(ty, keys.collect()).is_some() {
                return;
            }
            properties.iter().map(|property| property.ty).collect()
        }
        Type::Function(function) => {
            let taken = function.params.iter().map(|param| param.ty);
            taken
                .chain(function.rest)
                .chain([function.returns])
                .collect()
        }
        Type::Array { element, .. } | Type::Promise(element) => vec![*element],
        Type::Tuple(members) | Type::Union(members) => members.clone(),
        _ => Vec::new(),
    };
    for part in inner {
        shapes_in(types, part, found);
    }
}

/// A module the grammar accepts, with what inference found of it.
struct Read<'a> {
    path: &'a Path,
    name: &'a str,
    tree: &'a sjs_syntax::SyntaxTree,
    known: &'a ModuleTypes,
}

/// The classes of the modules: each with its members, in the notation.
fn classes_of(read: &[Read<'_>], types: &Types) -> Vec<ClassEntry> {
    let mut classes = Vec::new();
    for module in read {
        let facts = &module.known.facts;
        let named = |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
        let printer = Printer::new(types, &named);
        for (&declared, &class) in &facts.class_of {
            let declaration = module.known.bindings.declarations.get(declared);
            let Some(declaration) = declaration.filter(|d| d.kind == DeclKind::Class) else {
                continue;
            };
            let above = |class: &ClassId| facts.superclass.get(class).copied();
            let chain = std::iter::successors(above(&class), above).take(64);
            let fields = facts.fields.get(&class);
            let fields = fields.iter().flat_map(|fields| fields.iter());
            let shape = facts.classes.get(&class);
            let methods = facts.methods.get(&class);
            let methods = methods.iter().flat_map(|methods| methods.iter());
            classes.push(ClassEntry {
                module: module.name.to_owned(),
                name: declaration.name.clone(),
                extends: chain.map(named).collect(),
                fields: fields
                    .map(|(name, ty)| Member {
                        name: name.clone(),
                        ty: printer.print(*ty),
                    })
                    .collect(),
                methods: methods
                    .map(|name| {
                        let signature = shape.and_then(|shape| shape.signatures.get(name));
                        let shown = signature.map(|ty| printer.print(*ty));
                        Member {
                            name: name.clone(),
                            ty: shown.unwrap_or("unknown".to_owned()),
                        }
                    })
                    .collect(),
            });
        }
    }
    classes.sort_by(|a, b| (&a.module, &a.name).cmp(&(&b.module, &b.name)));
    classes
}

/// The shapes two or more exports have in their types.
fn shared_shapes(read: &[Read<'_>], types: &Types) -> Vec<Shape> {
    // Each shape: its keys, and the exports that have it in their types.
    let mut holders: BTreeMap<TypeId, (Vec<String>, BTreeSet<String>)> = BTreeMap::new();
    let mut classes: BTreeMap<ClassId, String> = BTreeMap::new();
    for module in read {
        let names = module.known.facts.class_names.iter();
        classes.extend(names.map(|(class, name)| (*class, name.clone())));
        for declared in exported(&module.known.bindings) {
            let name = &module.known.bindings.declarations[declared].name;
            let mut found = BTreeMap::new();
            if let Some(&ty) = module.known.facts.declarations.get(&declared) {
                shapes_in(types, ty, &mut found);
            }
            for (shape, keys) in found {
                let export = format!("{}#{name}", module.name);
                let holder = holders.entry(shape).or_insert((keys, BTreeSet::new()));
                holder.1.insert(export);
            }
        }
    }
    let named = |class: ClassId| classes.get(&class).cloned().unwrap_or_default();
    let printer = Printer::new(types, &named);
    let mut shapes = Vec::new();
    for (shape, (keys, exports)) in holders {
        if exports.len() > 1 {
            shapes.push(Shape {
                name: format!("{{ {} }}", keys.join(", ")),
                ty: printer.print(shape),
                exports: exports.into_iter().collect(),
            });
        }
    }
    shapes.sort_by(|a, b| (&a.name, &a.ty).cmp(&(&b.name, &b.ty)));
    shapes
}

/// A function at the top of a module: the module, and its declaration.
type Function = (usize, usize);

/// The functions at the top of the modules, each with what it calls by name: an
/// import is the function it names, in the module that declares it.
fn call_graph(read: &[Read<'_>], links: &Links) -> BTreeMap<Function, Vec<Function>> {
    let place: BTreeMap<&Path, usize> = read
        .iter()
        .enumerate()
        .map(|(at, m)| (m.path, at))
        .collect();
    let declared_at = |module: usize, start: usize| {
        let mut declarations = read[module].known.bindings.declarations.iter();
        declarations.position(|declared| declared.span.byte_start == start)
    };
    // The functions, each with the names it calls.
    let mut calls: BTreeMap<Function, Vec<Function>> = BTreeMap::new();
    for (at, module) in read.iter().enumerate() {
        let bindings = &module.known.bindings;
        let resolved: BTreeMap<usize, Option<usize>> = bindings
            .references
            .iter()
            .map(|named| (named.span.byte_start, named.declaration))
            .collect();
        // The declarations at the top of the module, by where each is named.
        let declarations = bindings.declarations.iter().enumerate();
        let top: BTreeMap<usize, usize> = declarations
            .filter(|(_, declared)| declared.scope == 0)
            .map(|(index, declared)| (declared.span.byte_start, index))
            .collect();
        for statement in nodes(module.tree.root()) {
            let inner = nodes(statement)
                .next()
                .filter(|_| statement.kind() == NodeKind::ExportDecl);
            let declaration = inner.unwrap_or(statement);
            let value = nodes(declaration)
                .filter(|part| part.kind() == NodeKind::Initializer)
                .flat_map(nodes)
                .find(|value| value.kind() == NodeKind::ArrowFunction);
            let own = Some(declaration).filter(|own| own.kind() == NodeKind::FunctionDecl);
            // The first name the statement declares is what it is named by.
            let me = declaration
                .tokens()
                .iter()
                .find_map(|token| top.get(&token.span.byte_start).copied());
            let Some((me, function)) = me.zip(own.or(value)) else {
                continue;
            };
            let mut targets = Vec::new();
            for node in within(function) {
                let callee = node
                    .children()
                    .next()
                    .filter(|_| node.kind() == NodeKind::CallExpr);
                let Some(Element::Token(callee)) = callee else {
                    continue;
                };
                let local = resolved
                    .get(&callee.token().span.byte_start)
                    .copied()
                    .flatten();
                let Some(local) = local else {
                    continue;
                };
                // An import is the function it names, in the module that declares it.
                let declared = &bindings.declarations[local];
                let imported = Some(declared).filter(|declared| declared.kind == DeclKind::Import);
                let bound = imported.and_then(|declared| links.import(module.path, &declared.name));
                let elsewhere = bound.and_then(|bound| match bound {
                    Bound::Declaration { module, span } => {
                        let home = place.get(module.as_path()).copied();
                        let declared = home.and_then(|home| declared_at(home, span.byte_start));
                        home.zip(declared)
                    }
                    _ => None,
                });
                targets.push(elsewhere.unwrap_or((at, local)));
            }
            calls.insert((at, me), targets);
        }
    }
    calls
}

/// What each exported function reaches: the calls by name of every function at the
/// top of a module, followed through the imports.
fn reaches(read: &[Read<'_>], links: &Links) -> Vec<Reach> {
    let calls = call_graph(read, links);
    let public: Vec<BTreeSet<usize>> = read.iter().map(|m| exported(&m.known.bindings)).collect();
    let label = |(module, declared): Function| {
        let name = &read[module].known.bindings.declarations[declared].name;
        format!("{}#{name}", read[module].name)
    };
    let mut reach = Vec::new();
    for &start in calls
        .keys()
        .filter(|(module, declared)| public[*module].contains(declared))
    {
        let mut seen: BTreeSet<Function> = BTreeSet::new();
        let mut pending: Vec<Function> = calls[&start].clone();
        while let Some(next) = pending.pop() {
            if seen.insert(next) {
                pending.extend(calls.get(&next).into_iter().flatten());
            }
        }
        let reached = seen.into_iter().filter(|(module, declared)| {
            public[*module].contains(declared) && calls.contains_key(&(*module, *declared))
        });
        let mut listed: Vec<String> = reached.map(label).collect();
        listed.sort();
        reach.push(Reach {
            module: read[start.0].name.to_owned(),
            name: read[start.0].known.bindings.declarations[start.1]
                .name
                .clone(),
            reaches: listed,
        });
    }
    reach.sort_by(|a, b| (&a.module, &a.name).cmp(&(&b.module, &b.name)));
    reach
}

/// The map of the program `graph` holds, from `roots`: inferred, then read off.
#[must_use]
pub fn map_of(graph: &ModuleGraph, links: &Links, roots: &[PathBuf]) -> Map {
    let mut types = Types::new();
    let inferred = infer_program(graph, links, &mut types);
    let document = types_document(graph, links, &inferred, &mut types);
    let name_of: BTreeMap<&Path, &str> = graph
        .modules()
        .map(|module| (module.path.as_path(), module.name.as_str()))
        .collect();
    // How far each module is from a root: the shortest way is found first.
    let mut depths: BTreeMap<&Path, usize> = BTreeMap::new();
    let mut pending: VecDeque<(&Path, usize)> =
        roots.iter().map(|root| (root.as_path(), 0)).collect();
    while let Some((path, depth)) = pending.pop_front() {
        let module = graph.get(path).filter(|_| !depths.contains_key(path));
        if let Some(module) = module {
            depths.insert(module.path.as_path(), depth);
            let targets = module
                .imports
                .iter()
                .filter_map(|import| import.target.as_deref());
            pending.extend(targets.map(|target| (target, depth + 1)));
        }
    }
    let ambient = Table::shipped();
    let mut map = Map::default();
    let mut read = Vec::new();
    for module in graph.modules() {
        let known = inferred.get(&module.path);
        let globals: BTreeSet<&str> = known
            .iter()
            .flat_map(|known| &known.bindings.references)
            .filter(|named| named.declaration.is_none() && ambient.global(&named.name).is_some())
            .map(|named| named.name.as_str())
            .collect();
        let exports = document
            .modules
            .iter()
            .filter(|typed| typed.path == module.name);
        let exports = exports
            .flat_map(|typed| &typed.exports)
            .map(|export| Export {
                name: export.name.clone(),
                signature: export.notation.clone(),
            });
        map.modules.push(ModuleEntry {
            path: module.name.clone(),
            pure: module.impure().is_none(),
            exports: exports.collect(),
            globals: globals.into_iter().map(str::to_owned).collect(),
        });
        let targets = module
            .imports
            .iter()
            .filter_map(|import| import.target.as_deref());
        let imports: BTreeSet<&str> = targets
            .filter_map(|target| name_of.get(target).copied())
            .collect();
        map.dependencies.push(Dependency {
            path: module.name.clone(),
            depth: depths
                .get(module.path.as_path())
                .copied()
                .unwrap_or_default(),
            imports: imports.into_iter().map(str::to_owned).collect(),
        });
        if let (Content::Script { tree, .. }, Some(known)) = (&module.content, known) {
            read.push(Read {
                path: &module.path,
                name: &module.name,
                tree,
                known,
            });
        }
    }
    map.modules.sort_by(|a, b| a.path.cmp(&b.path));
    map.dependencies.sort_by(|a, b| a.path.cmp(&b.path));
    map.classes = classes_of(&read, &types);
    map.shapes = shared_shapes(&read, &types);
    map.calls = reaches(&read, links);
    map
}
