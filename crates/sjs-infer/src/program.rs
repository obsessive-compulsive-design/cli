//! Types across modules (SPEC.md §3.2): a module's imports have the types of what
//! they are bound to, so each module is inferred after the modules it imports.

use crate::bindings::{infer_reading, Reading};
use crate::expressions::Facts;
use crate::functions::{Passed, Site};
use crate::memory::{class_row, classes_in, ClassRow, Memory};
use crate::mutation::{settled, Mutations};
use crate::tables::ByClass;
use crate::typed_arrays::is_ambient;
use sjs_bind::{Bindings, Bound, Content, DeclKind, Links, Module, ModuleGraph};
use sjs_diag::SourceFile;
use sjs_syntax::SyntaxTree;
use sjs_types::{ClassId, Property, Type, TypeId, Types};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What inference knows of one module.
#[derive(Debug, Clone)]
pub struct ModuleTypes {
    /// Its scopes, declarations and references.
    pub bindings: Bindings,
    /// The types of its declarations.
    pub facts: Facts,
}

/// How many times the modules are inferred from one another at most.
const ROUNDS: usize = 8;

/// A module as a round has it: its names where they are, and what the round
/// found of them.
struct Round<'a> {
    bindings: &'a Bindings,
    facts: Facts,
}

struct Program<'a> {
    links: &'a Links,
    modules: BTreeMap<PathBuf, Round<'a>>,
    /// The namespaces being given a shape: one that holds itself has none.
    shaping: BTreeSet<PathBuf>,
}

impl Program<'_> {
    /// The type of what an import or an export is bound to, when it is known.
    fn type_of(&mut self, bound: &Bound, types: &mut Types) -> Option<TypeId> {
        match bound {
            Bound::Json(_) => Some(TypeId::UNKNOWN),
            Bound::Declaration { module, span } => {
                let module = self.modules.get(module)?;
                let mut declarations = module.bindings.declarations.iter();
                let at = declarations.position(|declaration| declaration.span == *span);
                at.and_then(|at| module.facts.declarations.get(&at).copied())
            }
            Bound::Namespace(module) => self.namespace(module, types),
        }
    }

    /// The shape of a module's exports: a key for each, with the type of what it is
    /// bound to. `None` until every export has a type.
    fn namespace(&mut self, module: &Path, types: &mut Types) -> Option<TypeId> {
        if !self.modules.contains_key(module) || !self.shaping.insert(module.to_path_buf()) {
            return None;
        }
        let links = self.links;
        let mut properties = Some(Vec::new());
        for name in links.exports(module) {
            let bound = links.export(module, name);
            let ty = bound.and_then(|bound| self.type_of(&bound, types));
            let property = ty.map(|ty| Property {
                key: name.to_owned(),
                ty,
                literal: matches!(types.get(ty), Type::Literal(_)),
            });
            properties = properties.zip(property).map(|(mut properties, property)| {
                properties.push(property);
                properties
            });
        }
        self.shaping.remove(module);
        properties.map(|properties| types.intern(Type::Object(properties)))
    }
}

/// A module the grammar accepts, with its text, its tree and its names.
type Scanned<'a> = (&'a Module, &'a SourceFile, &'a SyntaxTree, &'a Bindings);

/// The modules that are linked, which are those the grammar accepts, in the order
/// they are inferred in: each with its names as they were resolved to link it.
fn accepted<'a>(graph: &'a ModuleGraph, links: &'a Links) -> Vec<Scanned<'a>> {
    let mut scanned = Vec::new();
    for module in graph.evaluation_order() {
        let Content::Script { source, tree, .. } = &module.content else {
            continue;
        };
        let names = links.names(&module.path);
        scanned.extend(names.map(|bindings| (module, source, tree, bindings)));
    }
    scanned
}

/// How many calls away from an import what it gives is followed at most.
const DEPTH: usize = 8;

/// The functions of a module that are `depth` calls away from `function`: itself,
/// the functions it returns by name, those they return, and so on.
/// An `async` one gives them where the call of it was waited for: `waited` has
/// a bit for each call, the first first.
fn given_by(facts: &Facts, function: usize, (depth, waited): (usize, usize)) -> Vec<usize> {
    let mut functions = vec![function];
    for step in 0..depth {
        let had = (waited >> step) & 1 == 1;
        let gives = functions
            .iter()
            .filter(|function| had || !facts.promised.contains(function))
            .filter_map(|function| facts.returned.get(function));
        functions = gives.flatten().copied().collect();
    }
    functions
}

/// Tells a module that imports `function` of the module `home` as `import` what
/// that function, and the functions it gives, pass to what they take by the keys
/// of their patterns ([`Facts::asked`]): `asked` is the importing module's.
fn asked_elsewhere(
    (home, function, import): (Option<&Facts>, usize, usize),
    asked: &mut BTreeMap<(usize, usize, usize, String), Vec<TypeId>>,
) {
    // A module that says nothing is most of them.
    let Some(home) = home.filter(|home| !home.asked.is_empty()) else {
        return;
    };
    for depth in 0..=DEPTH {
        for function in given_by(home, function, (depth, usize::MAX)) {
            let from = (function, 0, 0, String::new());
            let to = (function, 1, 0, String::new());
            for ((_, _, place, key), types) in home.asked.range(from..to) {
                let told = (import, depth, *place, key.clone());
                asked.entry(told).or_insert_with(|| types.clone());
            }
        }
    }
}

/// Where a declaration of a module is declared: the place of the module, and
/// the declaration there.
type Canonical<'a> = &'a dyn Fn(usize, usize) -> (usize, usize);

/// Where an export of the namespace a declaration of a module is, is declared.
type Exported<'a> = &'a dyn Fn(usize, usize, &str) -> Option<(usize, usize)>;

/// The call sites each module's parameters have in the other modules, as the round
/// before found them: for the module at each place of `paths`, by parameter.
fn sites_elsewhere(
    paths: &[&Path],
    previous: &BTreeMap<PathBuf, Round<'_>>,
    (canonical, exported): (Canonical<'_>, Exported<'_>),
) -> Vec<BTreeMap<usize, Vec<Site>>> {
    let mut external: Vec<BTreeMap<usize, Vec<Site>>> = vec![BTreeMap::new(); paths.len()];
    for (at, path) in paths.iter().enumerate() {
        let passed = previous.get(*path).map(|inferred| &inferred.facts.passed);
        for passed in passed.into_iter().flatten() {
            // An export of a namespace is where the module of it declares it.
            let called = match &passed.member {
                Some(name) => exported(at, passed.callee, name),
                None => Some(canonical(at, passed.callee)),
            };
            let Some((home, function)) = called else {
                continue;
            };
            let declared = previous.get(paths[home]);
            let facts = declared.map(|inferred| &inferred.facts);
            // What is called may be what the import gives: each function it returns.
            let calls = (passed.depth, passed.waited);
            let functions = facts.map(|facts| given_by(facts, function, calls));
            for function in functions.unwrap_or_default() {
                let parameters = facts.and_then(|facts| facts.parameters.get(&function));
                let named =
                    parameters.and_then(|list| list.get(passed.position).copied().flatten());
                // A pattern has no declaration: what stands for it has its sites.
                let place = (function, passed.position);
                let slot = facts.and_then(|facts| facts.patterned.get(&place));
                let parameter = named.or(slot.copied());
                if let Some(parameter) = parameter {
                    external[home]
                        .entry(parameter)
                        .or_default()
                        .push(passed.site.clone());
                }
            }
            // Or an arrow a function gives where it is written, so many deep.
            for level in 1..=passed.depth {
                let before = (passed.depth - level, passed.waited);
                let givers = facts.map(|facts| given_by(facts, function, before));
                for giver in givers.unwrap_or_default() {
                    let listed = facts.and_then(|facts| facts.arrows.get(&(giver, level)));
                    let parameter =
                        listed.and_then(|list| list.get(passed.position).copied().flatten());
                    if let Some(parameter) = parameter {
                        external[home]
                            .entry(parameter)
                            .or_default()
                            .push(passed.site.clone());
                    }
                }
            }
        }
    }
    external
}

/// What is mutated, program-wide: each as the module and declaration `canonical`
/// gives for it, so that a binding is one binding wherever it is imported.
fn mutated_anywhere(
    uses: &[&Mutations],
    canonical: &dyn Fn(usize, usize) -> (usize, usize),
) -> BTreeSet<(usize, usize)> {
    let mut outright = BTreeSet::new();
    let mut calls = Vec::new();
    for (at, used) in uses.iter().enumerate() {
        outright.extend(
            used.direct
                .iter()
                .map(|&declaration| canonical(at, declaration)),
        );
        calls.extend(used.calls.iter().map(|&(argument, callee, place)| {
            (canonical(at, argument), canonical(at, callee), place)
        }));
    }
    let parameter = |(at, callee): (usize, usize), place: usize| -> Vec<(usize, usize)> {
        let taking = uses[at].taking(callee, place);
        taking.into_iter().map(|taken| (at, taken)).collect()
    };
    settled(outright, &calls, &parameter)
}

/// Copies what is known of the classes from one module's facts into another's: a
/// class is one class wherever it is imported.
fn share_classes(from: &Facts, to: &mut Facts) {
    to.fields.clone_from(&from.fields);
    to.methods.clone_from(&from.methods);
    to.superclass.clone_from(&from.superclass);
    to.class_names.clone_from(&from.class_names);
    to.classes.clone_from(&from.classes);
    to.globals.clone_from(&from.globals);
}

/// Infers every module of the program, each after the modules it imports
/// ([`ModuleGraph::evaluation_order`]): an imported name has the type of the
/// declaration it is bound to, a namespace import the shape of its module's exports
/// (once each has a type), a JSON import `unknown`. A module the grammar rejects is
/// left out, and so what is imported from it has no type; nor has what modules that
/// import one another take from each other. What is mutated is settled program-wide
/// first: a binding mutated in any module, or passed in any module to a parameter its
/// function mutates, is mutated wherever it is imported. A function's parameters
/// are what every module passes for them: the modules are inferred in rounds, each
/// with the call sites the round before found in the others, until nothing changes.
/// A class is one class in every module: an import of it names it, and what is known
/// of the classes goes from each module to those inferred after it.
pub fn infer_program(
    graph: &ModuleGraph,
    links: &Links,
    types: &mut Types,
) -> BTreeMap<PathBuf, ModuleTypes> {
    infer_program_with(graph, links, types, Memory::default)
}

/// What a round is held against the round before by: the type of each declaration
/// and what each function returns, module by module.
fn told<'a>(modules: &'a BTreeMap<PathBuf, Round<'_>>) -> impl Iterator<Item = Told<'a>> {
    let facts = modules.values().map(|inferred| &inferred.facts);
    facts.map(|facts| (&facts.declarations, &facts.returns, &facts.passed))
}

/// What a round is held against the round before by, of one module: the types
/// of its declarations, what its functions return, and what it passes to the
/// functions it imports (which may change with what those say they pass,
/// [`Facts::asked`], while the types of the module stay).
type Told<'a> = (
    &'a BTreeMap<usize, TypeId>,
    &'a BTreeMap<usize, TypeId>,
    &'a Vec<Passed>,
);

/// What each import of each module is bound to: for the module at each place, by
/// declaration, and nothing for a declaration that is no import.
fn bound_of(scanned: &[Scanned<'_>], links: &Links) -> Vec<Vec<Option<Bound>>> {
    let bound = |(module, _, _, bindings): &Scanned<'_>| {
        let declarations = bindings.declarations.iter();
        let imports = declarations.map(|declared| {
            let imported = Some(declared).filter(|declared| declared.kind == DeclKind::Import);
            imported.and_then(|declared| links.import(&module.path, &declared.name))
        });
        imports.collect()
    };
    scanned.iter().map(bound).collect()
}

/// Where each declaration of each module is declared: an import of a declaration
/// in the module that declares it, any other where it is. A binding is one binding
/// wherever it is imported.
fn homes_of(scanned: &[Scanned<'_>], bound: &[Vec<Option<Bound>>]) -> Vec<Vec<(usize, usize)>> {
    let place_of: BTreeMap<&Path, usize> = scanned
        .iter()
        .enumerate()
        .map(|(at, (module, ..))| (module.path.as_path(), at))
        .collect();
    let home = |at: usize, declaration: usize| -> (usize, usize) {
        let Some(Bound::Declaration { module, span }) = &bound[at][declaration] else {
            return (at, declaration);
        };
        let home = place_of.get(module.as_path()).copied();
        let found = home.and_then(|home| {
            let declarations = &scanned[home].3.declarations;
            let index = declarations.iter().position(|d| d.span == *span);
            index.map(|index| (home, index))
        });
        found.unwrap_or((at, declaration))
    };
    let all = scanned.iter().enumerate();
    all.map(|(at, (.., bindings))| {
        let declarations = 0..bindings.declarations.len();
        declarations
            .map(|declaration| home(at, declaration))
            .collect()
    })
    .collect()
}

/// Where each of the modules is, in order.
fn paths_of<'a>(scanned: &[Scanned<'a>]) -> Vec<&'a Path> {
    let modules = scanned.iter();
    modules.map(|scanned| scanned.0.path.as_path()).collect()
}

/// Where the export `name` of the module a namespace is of is declared: the
/// place of its module among `scanned`, and its declaration there. `None` for
/// what is no namespace, or has no such export.
fn export_of(
    scanned: &[Scanned<'_>],
    links: &Links,
    bound: &[Option<Bound>],
    (declaration, name): (usize, &str),
) -> Option<(usize, usize)> {
    let Some(Bound::Namespace(of)) = &bound[declaration] else {
        return None;
    };
    let Some(Bound::Declaration { module, span }) = links.export(of, name) else {
        return None;
    };
    let declared = scanned
        .iter()
        .enumerate()
        .find_map(|(home, (scanned, .., bindings))| {
            let mut declarations = bindings.declarations.iter();
            let found = declarations.position(|declared| declared.span == span);
            found
                .filter(|_| scanned.path == module)
                .map(|index| (home, index))
        });
    declared
}

/// The classes a session has numbered: each by the module it is in, its name,
/// and how many classes of that name the module declares before it.
#[derive(Default)]
struct Numbered {
    classes: BTreeMap<(PathBuf, String, usize), ClassId>,
    /// The first number no class was given.
    free: u32,
}

/// The classes of the program: each a class of its own, with its static side
/// after it. A class keeps the number it was first given, as long as its module
/// declares it: one that is new takes a number no class had, so a class more or
/// less in a module is nothing to the classes of the others.
fn classes_of(scanned: &[Scanned<'_>], numbered: &mut Numbered) -> Vec<BTreeMap<usize, ClassId>> {
    let mut before = std::mem::take(&mut numbered.classes);
    let mut class_of = Vec::new();
    for (module, .., bindings) in scanned {
        let mut classes = BTreeMap::new();
        let mut named: BTreeMap<&str, usize> = BTreeMap::new();
        for (index, declaration) in bindings.declarations.iter().enumerate() {
            if declaration.kind == DeclKind::Class {
                let nth = named.entry(declaration.name.as_str()).or_default();
                let key = (module.path.clone(), declaration.name.clone(), *nth);
                *nth += 1;
                let class = before.remove(&key).unwrap_or(ClassId(numbered.free));
                numbered.free = numbered.free.max(class.0 + 2);
                classes.insert(index, class);
                numbered.classes.insert(key, class);
            }
        }
        class_of.push(classes);
    }
    class_of
}

/// [`infer_program`], with the memory each module is typed with: one that
/// remembers, as `infer_program` gives, or one that does not, to hold the two
/// against each other.
pub fn infer_program_with(
    graph: &ModuleGraph,
    links: &Links,
    types: &mut Types,
    remember: fn() -> Memory,
) -> BTreeMap<PathBuf, ModuleTypes> {
    infer_program_again(graph, links, types, &mut Session::with(remember))
}

/// A typing of a module in a round: what it was typed from, and what came of it.
struct Step {
    given: Facts,
    found: Facts,
    /// Whether the inference under way came by it.
    met: bool,
    /// The classes the module could come to from what it was typed from, each as
    /// it was known then: worked out when it is first asked for.
    reach: OnceCell<BTreeMap<ClassId, ClassRow>>,
}

/// The classes a module can come to from what it is typed from: those its
/// declarations name or are of, each with its static side, the class each
/// extends, and the classes their members are of; each with what is known of it.
/// A class of the ambient library is not among them: it is the same for every
/// typing.
fn within_reach(given: &Facts, types: &Types) -> BTreeMap<ClassId, ClassRow> {
    let mut classed = BTreeMap::new();
    let mut pending: Vec<ClassId> = given.class_of.values().copied().collect();
    let passed = given.external_sites.values().flatten();
    let known = given.declarations.values().chain(given.returns.values());
    let known: Vec<TypeId> = known.copied().chain(passed.map(|site| site.ty)).collect();
    for ty in known {
        pending.extend(classes_in(types, ty, &mut classed).iter());
    }
    let mut rows = BTreeMap::new();
    while let Some(class) = pending.pop() {
        // A class and its static side are one apart, the static side after: both
        // neighbours are taken, whichever of the two this is.
        let before = ClassId(class.0.saturating_sub(1));
        let after = ClassId(class.0.saturating_add(1));
        let sides = [before, class, after].into_iter();
        let fresh: Vec<ClassId> = sides
            .filter(|side| !is_ambient(*side) && !rows.contains_key(side))
            .collect();
        for side in fresh {
            let (row, of) = class_row(given, side);
            pending.extend(row.3);
            for ty in of {
                pending.extend(classes_in(types, ty, &mut classed).iter());
            }
            rows.insert(side, row);
        }
    }
    rows
}

/// Whether a module that was typed from `was` is typed from the same in `now`,
/// as far as it can tell: the two differ in the tables of the classes alone, and
/// every class within the module's reach (`reach`, as it was) is known as it was.
/// A class more, or less, or another, that the module cannot come to is nothing
/// to its typing.
fn as_good(was: &Facts, reach: &BTreeMap<ClassId, ClassRow>, now: &Facts) -> bool {
    let mut like = was.clone();
    like.fields.clone_from(&now.fields);
    like.methods.clone_from(&now.methods);
    like.superclass.clone_from(&now.superclass);
    like.class_names.clone_from(&now.class_names);
    like.classes.clone_from(&now.classes);
    like == *now
        && reach
            .iter()
            .all(|(class, row)| class_row(now, *class).0 == *row)
}

/// Whether a module whose types were `was` has the same types in `now`, as far
/// as anything read of the module can tell: the two are the same, or differ only
/// in what is known of classes the module cannot come to ([`Session`] types a
/// module from the same, so, and what comes of it then has the tables of the
/// classes as they are now).
#[must_use]
pub fn same_within_reach(was: &Facts, now: &Facts, types: &Types) -> bool {
    was == now || as_good(was, &within_reach(was, types), now)
}

/// A table of the classes as a typing leaves it that is given `now` and wrote
/// what `found` holds beyond `was`.
fn written<V: Clone + PartialEq>(
    found: &ByClass<V>,
    was: &ByClass<V>,
    now: &ByClass<V>,
) -> ByClass<V> {
    let mut next = now.clone();
    // What it wrote is of classes within its reach, which `now` has as `was` had
    // them: it is written over that, as the typing wrote it.
    let wrote = found.beyond(was);
    next.extend(wrote.map(|(class, held)| (*class, held.clone())));
    next
}

/// What comes of typing a module from `now`, when `found` came of typing it from
/// `was` and the two are [`as_good`] as each other: the same, in the tables of
/// the classes as they are now, with what the typing itself wrote in them.
fn carried(found: &Facts, was: &Facts, now: &Facts) -> Facts {
    let mut next = found.clone();
    next.fields = written(&found.fields, &was.fields, &now.fields);
    next.methods = written(&found.methods, &was.methods, &now.methods);
    next.superclass = written(&found.superclass, &was.superclass, &now.superclass);
    next.class_names = written(&found.class_names, &was.class_names, &now.class_names);
    next.classes = written(&found.classes, &was.classes, &now.classes);
    next
}

/// What is kept of a module from one inference of its program to the next: its
/// summary, by the text it is of.
struct Kept {
    /// The hash of the text all of this is of.
    hash: u64,
    /// What the typing of its pieces remembers.
    memory: Memory,
    /// The mutations it performs, once they were read.
    mutations: Option<Mutations>,
    /// Its typings in the rounds of the last inference.
    steps: Vec<Step>,
}

impl Kept {
    /// The typing of the module that was from `facts`, or from the same but for
    /// classes the module cannot come to: which it is, and whether it was from
    /// `facts` to the letter.
    fn met(&self, facts: &Facts, types: &Types) -> Option<(usize, bool)> {
        let same = self.steps.iter().position(|step| step.given == *facts);
        let near = || {
            self.steps.iter().position(|step| {
                let reach = step.reach.get_or_init(|| within_reach(&step.given, types));
                as_good(&step.given, reach, facts)
            })
        };
        same.map(|at| (at, true))
            .or_else(|| near().map(|at| (at, false)))
    }

    /// What came of the typing `at`, as it comes of typing the module from
    /// `facts`, which the typing is from now on.
    fn again(&mut self, (at, same): (usize, bool), facts: Facts) -> Facts {
        let step = &mut self.steps[at];
        if !same {
            step.found = carried(&step.found, &step.given, &facts);
        }
        step.met = true;
        step.given = facts;
        step.found.clone()
    }
}

/// What an inference of a program keeps for the next one of it (SPEC.md §11.1,
/// STORIES.md US-161): for each module, by a hash of its text, what it was typed
/// from in each round and what came of it. A module is typed again only when its
/// text changed or what it is typed from did: what it imports, what the other
/// modules pass it, what is mutated, the classes (which keep their numbers from
/// one inference to the next). So after an edit of one file,
/// that file is typed again, and then each module that is given something else
/// for it, until none is.
pub struct Session {
    remember: fn() -> Memory,
    modules: BTreeMap<PathBuf, Kept>,
    typed: Vec<PathBuf>,
    numbered: Numbered,
}

impl Default for Session {
    fn default() -> Self {
        Self::with(Memory::default)
    }
}

impl Session {
    /// A session whose modules are typed with the memory `remember` gives.
    #[must_use]
    pub fn with(remember: fn() -> Memory) -> Self {
        Self {
            remember,
            modules: BTreeMap::new(),
            typed: Vec::new(),
            numbered: Numbered::default(),
        }
    }

    /// What is kept of each of the modules, when it is of the text the module has
    /// now, for an inference to go on from: nothing is typed yet.
    fn taken(&mut self, scanned: &[Scanned<'_>], links: &Links) -> Vec<Kept> {
        let mut kept: Vec<Kept> = Vec::new();
        for (module, ..) in scanned {
            let hash = links.content(&module.path).unwrap_or_default();
            let earlier = self.modules.remove(&module.path);
            let earlier = earlier.filter(|earlier| earlier.hash == hash);
            let mut earlier = earlier.unwrap_or_else(|| Kept {
                hash,
                memory: (self.remember)(),
                mutations: None,
                steps: Vec::new(),
            });
            for step in &mut earlier.steps {
                step.met = false;
            }
            kept.push(earlier);
        }
        self.typed.clear();
        kept
    }

    /// Keeps what the next inference goes on from: the typings the last one came
    /// by, of the modules the program has now.
    fn keep(&mut self, scanned: &[Scanned<'_>], mut kept: Vec<Kept>) {
        for kept in &mut kept {
            kept.steps.retain(|step| step.met);
        }
        let paths = scanned.iter().map(|(module, ..)| module.path.clone());
        self.modules = paths.zip(kept).collect();
    }

    /// The modules the last inference typed, each once for each round it was typed
    /// in, in the order they were typed: the others were as they were kept.
    #[must_use]
    pub fn typed(&self) -> &[PathBuf] {
        &self.typed
    }
}

/// [`infer_program`], going on from what `session` keeps of an earlier inference
/// of the program: the result is that of `infer_program`, and only the modules
/// that are typed from something else than they were are typed. The types must be
/// those every inference of the session was given.
pub fn infer_program_again(
    graph: &ModuleGraph,
    links: &Links,
    types: &mut Types,
    session: &mut Session,
) -> BTreeMap<PathBuf, ModuleTypes> {
    let mut program = Program {
        links,
        modules: BTreeMap::new(),
        shaping: BTreeSet::new(),
    };
    let scanned = accepted(graph, links);
    // What is mutated, program-wide: a binding is one binding wherever it is imported.
    let bound = bound_of(&scanned, links);
    let homes = homes_of(&scanned, &bound);
    let canonical = |at: usize, declaration: usize| -> (usize, usize) { homes[at][declaration] };
    let exported =
        |at: usize, of: usize, name: &str| export_of(&scanned, links, &bound[at], (of, name));
    let mut kept = session.taken(&scanned, links);
    // Each module as its typings read it: read when it is first typed, and once
    // for all the rounds.
    let readings: Vec<OnceCell<Reading<'_>>> = scanned.iter().map(|_| OnceCell::new()).collect();
    let read = |at: usize| -> &Reading<'_> {
        let (_, source, tree, bindings) = scanned[at];
        readings[at].get_or_init(|| Reading::new(source, tree, bindings))
    };
    for (at, kept) in kept.iter_mut().enumerate() {
        let mutations = &mut kept.mutations;
        mutations.get_or_insert_with(|| read(at).uses().mutations.clone());
    }
    let none = Mutations::default();
    let uses: Vec<&Mutations> = kept
        .iter()
        .map(|kept| kept.mutations.as_ref().unwrap_or(&none))
        .collect();
    let mutated = mutated_anywhere(&uses, &canonical);
    let class_of = classes_of(&scanned, &mut session.numbered);
    let mut shared = Facts::default();
    // A parameter is what every module passes for it, and what a module passes
    // depends on the others: the modules are inferred until nothing changes.
    let mut previous: BTreeMap<PathBuf, Round<'_>> = BTreeMap::new();
    let paths = paths_of(&scanned);
    for _ in 0..ROUNDS {
        let mut external = sites_elsewhere(&paths, &previous, (&canonical, &exported));
        for (at, (module, .., bindings)) in scanned.iter().enumerate() {
            let mut facts = Facts::default();
            let declarations = 0..bindings.declarations.len();
            facts.mutated = declarations
                .filter(|&declaration| mutated.contains(&canonical(at, declaration)))
                .collect();
            facts.external_sites = std::mem::take(&mut external[at]);
            facts.class_of.clone_from(&class_of[at]);
            share_classes(&shared, &mut facts);
            for (index, declaration) in bindings.declarations.iter().enumerate() {
                if declaration.kind != DeclKind::Import {
                    continue;
                }
                let bound = bound[at][index].as_ref();
                let ty = bound.and_then(|bound| program.type_of(bound, types));
                facts.declarations.extend(ty.map(|ty| (index, ty)));
                // A function imported is called as it is declared.
                let (home, function) = canonical(at, index);
                let class = class_of[home].get(&function);
                facts.class_of.extend(class.map(|&class| (index, class)));
                let declared = program.modules.get(&scanned[home].0.path);
                let returns = declared.and_then(|inferred| inferred.facts.returns.get(&function));
                let arity = declared.and_then(|inferred| inferred.facts.arity.get(&function));
                facts
                    .returns
                    .extend(returns.map(|&returns| (index, returns)));
                facts.arity.extend(arity.map(|&arity| (index, arity)));
                let told = (declared.map(|declared| &declared.facts), function, index);
                asked_elsewhere(told, &mut facts.asked);
            }
            // Typed from this before: what came of it then comes of it now.
            let kept = &mut kept[at];
            let facts = if let Some(met) = kept.met(&facts, types) {
                kept.again(met, facts)
            } else {
                let found = infer_reading(read(at), &facts, types, &mut kept.memory);
                session.typed.push(module.path.clone());
                kept.steps.push(Step {
                    given: facts,
                    found: found.clone(),
                    met: true,
                    reach: OnceCell::new(),
                });
                found
            };
            share_classes(&facts, &mut shared);
            let inferred = Round { bindings, facts };
            program.modules.insert(module.path.clone(), inferred);
        }
        let settled = told(&program.modules).eq(told(&previous));
        // The round is kept as it is, not copied: the next begins with nothing.
        previous = std::mem::take(&mut program.modules);
        if settled {
            break;
        }
    }
    // The names of each module go with what the last round found of them.
    let mut found: BTreeMap<PathBuf, Facts> = previous
        .into_iter()
        .map(|(path, round)| (path, round.facts))
        .collect();
    let modules = scanned.iter().map(|(module, .., bindings)| {
        let facts = found.remove(&module.path).unwrap_or_default();
        let bindings = (*bindings).clone();
        (module.path.clone(), ModuleTypes { bindings, facts })
    });
    let modules = modules.collect();
    session.keep(&scanned, kept);
    modules
}
