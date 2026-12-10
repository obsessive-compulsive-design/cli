//! The documentation of a program, and how it is read off its doc comments and
//! its map.

use sjs_bind::{Content, Links, ModuleGraph};
use sjs_lint::{documentation, Doc, Documentation};
use sjs_map::map_of;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Whether an example passed when it was run as a test.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Status {
    /// Nothing ran it.
    #[default]
    NotRun,
    /// It ran, and what it expected held.
    Passed,
    /// It did not compile, or what it expected did not hold: with what was said.
    Failed(String),
}

/// An `@example` of a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    /// Its code.
    pub code: String,
    /// What came of running it: whoever runs the examples says.
    pub status: Status,
}

/// A declaration, as its documentation has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    /// Its name: the one it is exported by, when it is exported.
    pub name: String,
    /// Its inferred signature, in the notation: empty for what is not exported.
    pub signature: String,
    /// The first paragraph of its comment.
    pub summary: String,
    /// The paragraphs after it.
    pub description: String,
    /// What `@deprecated` says, when it is deprecated.
    pub deprecated: Option<String>,
    /// What `@since` says.
    pub since: Option<String>,
    /// Each `@param`: the name, and the prose.
    pub params: Vec<(String, String)>,
    /// What `@returns` says.
    pub returns: Option<String>,
    /// Each `@throws`: the class, and the prose.
    pub throws: Vec<(String, String)>,
    /// Each `@field`: the name, and the prose.
    pub fields: Vec<(String, String)>,
    /// Each `@see`: `./module.js#name`.
    pub see: Vec<String>,
    /// Its examples, in order.
    pub examples: Vec<Example>,
}

/// A module, as its documentation has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModulePage {
    /// The module, as diagnostics name it.
    pub path: String,
    /// The first paragraph of the comment of the module.
    pub summary: String,
    /// The paragraphs after it.
    pub description: String,
    /// How many imports the shortest way to it from a root has.
    pub depth: usize,
    /// The modules it imports, by path.
    pub imports: Vec<String>,
    /// The modules that import it, by path.
    pub importers: Vec<String>,
    /// Its exports, by name.
    pub exports: Vec<Entry>,
    /// Its documented declarations that are not exported, in order.
    pub internal: Vec<Entry>,
}

/// The documentation of a program: its modules, by path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Docs {
    /// The modules.
    pub modules: Vec<ModulePage>,
}

/// A name and the prose after it: `name prose`.
fn named(text: &str) -> (String, String) {
    let (name, prose) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    (name.to_owned(), prose.trim().to_owned())
}

/// An entry by a name and a signature, with what its comment says.
fn entry(name: &str, signature: &str, doc: Option<&Doc>) -> Entry {
    let mut entry = Entry {
        name: name.to_owned(),
        signature: signature.to_owned(),
        ..Entry::default()
    };
    let Some(doc) = doc else {
        return entry;
    };
    entry.summary.clone_from(&doc.summary);
    entry.description.clone_from(&doc.description);
    let said = |name| doc.tagged(name).map(|tag| tag.text.clone());
    let pairs = |name| doc.tagged(name).map(|tag| named(&tag.text)).collect();
    entry.deprecated = said("deprecated").next();
    entry.since = said("since").next();
    entry.returns = said("returns").next();
    entry.see = said("see").collect();
    entry.params = pairs("param");
    entry.throws = pairs("throws");
    entry.fields = pairs("field");
    let examples = doc.tagged("example").map(|tag| Example {
        code: tag.code.clone().unwrap_or_default(),
        status: Status::NotRun,
    });
    entry.examples = examples.collect();
    entry
}

/// The documentation of the program at `roots`: the modules of its map, each with
/// what its doc comments say. No example has been run: each is [`Status::NotRun`]
/// until whoever runs them says otherwise.
#[must_use]
pub fn docs_of(graph: &ModuleGraph, links: &Links, roots: &[PathBuf]) -> Docs {
    let map = map_of(graph, links, roots);
    let mut read: BTreeMap<&str, Documentation> = BTreeMap::new();
    for module in graph.modules() {
        if let Content::Script { source, tree, .. } = &module.content {
            read.insert(&module.name, documentation(source, tree));
        }
    }
    let mut modules = Vec::new();
    for (module, wired) in map.modules.iter().zip(&map.dependencies) {
        let said = read.remove(module.path.as_str()).unwrap_or_default();
        let comment = said.module.as_ref();
        let of = |local: &str| {
            let declared = said.declared.iter();
            let mut named = declared.filter(|declared| declared.name == local);
            named.next().map(|declared| &declared.doc)
        };
        let exports = module.exports.iter().map(|export| {
            let listed = said.exports.iter().find(|(outer, _)| *outer == export.name);
            let local = listed.and_then(|(_, inner)| inner.as_deref());
            entry(&export.name, &export.signature, local.and_then(of))
        });
        let hidden = said.declared.iter().filter(|declared| !declared.exported);
        let importers = map.dependencies.iter();
        modules.push(ModulePage {
            path: module.path.clone(),
            summary: comment.map(|doc| doc.summary.clone()).unwrap_or_default(),
            description: comment
                .map(|doc| doc.description.clone())
                .unwrap_or_default(),
            depth: wired.depth,
            imports: wired.imports.clone(),
            importers: importers
                .filter(|other| other.imports.contains(&module.path))
                .map(|other| other.path.clone())
                .collect(),
            exports: exports.collect(),
            internal: hidden
                .map(|declared| entry(&declared.name, "", Some(&declared.doc)))
                .collect(),
        });
    }
    Docs { modules }
}
