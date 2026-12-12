//! STORIES.md US-161: a program on disk, inferred from nothing and inferred going
//! on from the time before, each as text: what the tests of the session and the
//! benchmark of a re-check hold against each other.

use sjs_bind::{Disk, Links, ModuleGraph};
use sjs_infer::{infer_program, infer_program_again, ModuleTypes, Session};
use sjs_testkit::fs::TempDir;
use sjs_types::{ClassId, Printer, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

/// A program on disk.
pub struct World {
    dir: TempDir,
    base: PathBuf,
}

impl World {
    pub fn new(files: &[(String, String)]) -> Self {
        let dir = TempDir::new("us161").expect("a temporary directory");
        for (name, text) in files {
            dir.write(name, text).expect("a module");
        }
        let base = std::fs::canonicalize(dir.path()).expect("the program");
        Self { dir, base }
    }

    fn roots(&self) -> [PathBuf; 1] {
        [self.base.join("index.js")]
    }

    /// Writes a file, or deletes it.
    pub fn put(&self, name: &str, text: Option<&str>) {
        match text {
            Some(text) => drop(self.dir.write(name, text).expect("a module")),
            None => std::fs::remove_file(self.base.join(name)).expect("a file to delete"),
        }
    }

    /// The program inferred from nothing, as text.
    pub fn cold(&self) -> String {
        let (graph, _) = ModuleGraph::load(&Disk, &self.base, &self.roots()).expect("it loads");
        let (links, _) = graph.link();
        let mut types = Types::new();
        let modules = infer_program(&graph, &links, &mut types);
        rendered(&graph, &modules, &types)
    }
}

/// Everything inference found, as text: for each module, each declaration with its
/// type, what each function returns and takes, what is mutated, and the fields and
/// methods of its classes.
fn rendered(
    graph: &ModuleGraph,
    modules: &BTreeMap<PathBuf, ModuleTypes>,
    types: &Types,
) -> String {
    let mut out = String::new();
    for (path, module) in modules {
        let facts = &module.facts;
        let name = |class: ClassId| {
            let named = facts.class_names.get(&class).cloned();
            named.unwrap_or_else(|| format!("#{}", class.0))
        };
        let printer = Printer::new(types, &name);
        let file = graph.get(path).map_or("?", |module| module.name.as_str());
        let _ = writeln!(out, "== {file}");
        for (at, declaration) in module.bindings.declarations.iter().enumerate() {
            let print = |ty: Option<&sjs_types::TypeId>| ty.map(|&ty| printer.print(ty));
            let _ = writeln!(
                out,
                "{}: {:?} returns {:?} rest {:?} arity {:?} mutated {} filled {}",
                declaration.name,
                print(facts.declarations.get(&at)),
                print(facts.returns.get(&at)),
                print(facts.rest.get(&at)),
                facts.arity.get(&at),
                facts.mutated.contains(&at),
                facts.filled.contains(&at),
            );
            let sites = facts.sites.get(&at).map(|sites| {
                let each = sites.iter();
                each.map(|site| {
                    format!(
                        "{}@{} {}",
                        site.path,
                        site.span.byte_start,
                        printer.print(site.ty)
                    )
                })
                .collect::<Vec<_>>()
            });
            let _ = writeln!(out, "  sites {sites:?}");
            if let Some(class) = facts.class_of.get(&at) {
                let fields = facts.fields.get(class).map(|fields| {
                    let each = fields.iter();
                    each.map(|(key, &ty)| format!("{key}: {}", printer.print(ty)))
                        .collect::<Vec<_>>()
                });
                let shape = facts.classes.get(class).map(|shape| {
                    let each = shape.signatures.iter();
                    each.map(|(key, &ty)| format!("{key}{}", printer.print(ty)))
                        .collect::<Vec<_>>()
                });
                let _ = writeln!(out, "  class {} {fields:?} {shape:?}", name(*class));
            }
        }
        let passed = facts.passed.iter().map(|passed| {
            format!(
                "{}.{} {}",
                passed.callee,
                passed.position,
                printer.print(passed.site.ty)
            )
        });
        let _ = writeln!(out, "  passes {:?}", passed.collect::<Vec<_>>());
    }
    out
}

/// An inference that goes on from the one before.
pub struct Warm {
    graph: Option<ModuleGraph>,
    links: Links,
    types: Types,
    session: Session,
}

impl Warm {
    pub fn new(session: Session) -> Self {
        Self {
            graph: None,
            links: Links::default(),
            types: Types::new(),
            session,
        }
    }

    /// The program as it is now, inferred going on from the last time, as text.
    pub fn again(&mut self, world: &World) -> String {
        let roots = world.roots();
        let loaded = match self.graph.take() {
            Some(graph) => graph.reload(&Disk, &world.base, &roots),
            None => ModuleGraph::load(&Disk, &world.base, &roots),
        };
        let (graph, _) = loaded.expect("it loads");
        let (links, _) = graph.link_again(std::mem::take(&mut self.links));
        let modules = infer_program_again(&graph, &links, &mut self.types, &mut self.session);
        let text = rendered(&graph, &modules, &self.types);
        self.graph = Some(graph);
        self.links = links;
        text
    }

    /// The files the last inference typed, each once.
    pub fn typed(&self) -> BTreeSet<String> {
        let graph = self.graph.as_ref().expect("an inference");
        let typed = self.session.typed().iter();
        typed
            .map(|path| graph.get(path).expect("a module").name.clone())
            .collect()
    }
}
