//! The documentation of a program, and how it is read off its doc comments and
//! its map.

use sjs_bind::{Content, Links, ModuleGraph};
use sjs_diag::{Code, Diagnostic, SourceFile, Span};
use sjs_lint::{documentation, Doc, Documentation};
use sjs_map::map_of;
use sjs_syntax::{Element, NodeKind};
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
    /// Its name in its module: the same but for an export under another name.
    pub local: String,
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

/// Why an example does not compile, when it does not: the rule, and what the
/// parser says of it, with where in the example.
fn failure(code: &str) -> Option<(Code, String)> {
    let source = match SourceFile::new("example.js", code.as_bytes().to_vec()) {
        Ok(source) => source,
        Err(found) => return Some((found.code, found.message)),
    };
    let (tree, found) = sjs_syntax::parse(&source);
    let apart = tree.root().children().any(|child| match child {
        Element::Node(node) => {
            matches!(node.kind(), NodeKind::ImportDecl | NodeKind::ExportDecl)
        }
        Element::Token(_) => false,
    });
    if apart {
        let why = "an example imports and exports nothing: it is in the scope of its module";
        return Some((Code::E402, why.to_owned()));
    }
    let first = found.iter().next()?;
    let at = first.span.start;
    let said = format!(
        "{} (line {}, column {} of the example)",
        first.message, at.line, at.column
    );
    Some((first.code, said))
}

/// A finding for each example of the documented declarations and of the comment
/// of each module that does not compile, at its `@example`: the documentation of
/// a program with one is not built (SPEC.md §13.7).
#[must_use]
pub fn example_findings(graph: &ModuleGraph) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for module in graph.modules() {
        let Content::Script { source, tree, .. } = &module.content else {
            continue;
        };
        let said = documentation(source, tree);
        let docs = said.declared.iter().map(|declared| &declared.doc);
        for tag in docs.flat_map(|doc| doc.tagged("example")) {
            let code = tag.code.as_deref().unwrap_or_default();
            if let Some((rule, why)) = failure(code) {
                let message = format!("this example does not compile: {why}");
                found.push(Diagnostic::new(rule, &module.name, tag.at, message));
            }
        }
    }
    found
}

/// An entry by a name and a signature, with what its comment says.
fn entry((name, local): (&str, &str), signature: &str, doc: Option<&Doc>) -> Entry {
    let mut entry = Entry {
        name: name.to_owned(),
        local: local.to_owned(),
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
    let examples = doc.tagged("example").map(|tag| {
        let code = tag.code.clone().unwrap_or_default();
        let failed = failure(&code).map(|(_, why)| format!("does not compile: {why}"));
        Example {
            status: failed.map_or(Status::NotRun, Status::Failed),
            code,
        }
    });
    entry.examples = examples.collect();
    entry
}

/// The documentation of the program at `roots`: the modules of its map, each with
/// what its doc comments say. No example has been run: one that does not compile
/// is [`Status::Failed`], and every other [`Status::NotRun`] until whoever runs
/// them says otherwise.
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
            let names = (export.name.as_str(), local.unwrap_or(&export.name));
            entry(names, &export.signature, local.and_then(of))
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
                .map(|declared| {
                    let names = (declared.name.as_str(), declared.name.as_str());
                    entry(names, "", Some(&declared.doc))
                })
                .collect(),
        });
    }
    Docs { modules }
}

/// An example as a test of its module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleTest {
    /// The declaration it is an example of, by its name in the module.
    pub local: String,
    /// Which of the declaration's examples it is, from 0.
    pub index: usize,
    /// The name of its test.
    pub name: String,
    /// Where its `@example` is written, in the module.
    pub at: Span,
    /// The bytes of its test in the text of the file: from, and to.
    pub code: (usize, usize),
}

/// The examples of a module as a test file (SPEC.md §13.7): the module itself, so
/// that everything it declares is in scope, exported or not, and after it a test
/// for each example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleFile {
    /// The module.
    pub module: String,
    /// Where the test file goes: beside the module, so that what the module
    /// imports is where it looks for it.
    pub path: String,
    /// Its text.
    pub text: String,
    /// Its tests, in order.
    pub tests: Vec<ExampleTest>,
}

/// The test file of each module that has an example to run: one that does not
/// compile is no test, and has failed already.
#[must_use]
pub fn example_files(graph: &ModuleGraph) -> Vec<ExampleFile> {
    let mut files = Vec::new();
    for module in graph.modules() {
        let Content::Script { source, tree, .. } = &module.content else {
            continue;
        };
        let mut tests = Vec::new();
        let mut text = vec![format!("{}\n", source.text())];
        for declared in documentation(source, tree).declared {
            for (index, tag) in declared.doc.tagged("example").enumerate() {
                let code = tag.code.as_deref().unwrap_or_default();
                if failure(code).is_some() || code.trim().is_empty() {
                    continue;
                }
                let name = format!("{} example {}", declared.name, index + 1);
                let from: usize = text.iter().map(String::len).sum();
                text.push(format!("\nit({name:?}, async () => {{\n{code}}})\n"));
                let to: usize = text.iter().map(String::len).sum();
                tests.push(ExampleTest {
                    local: declared.name.clone(),
                    index,
                    name,
                    at: tag.at,
                    code: (from, to),
                });
            }
        }
        let stem = module.name.strip_suffix(".js").unwrap_or(&module.name);
        if !tests.is_empty() {
            files.push(ExampleFile {
                module: module.name.clone(),
                path: format!("{stem}.examples.test.js"),
                text: text.concat(),
                tests,
            });
        }
    }
    files
}

impl Docs {
    /// Records what came of running an example: that of the declaration named
    /// `local` in `module`, the `index`th of its examples.
    pub fn record(&mut self, module: &str, local: &str, index: usize, status: &Status) {
        let pages = self.modules.iter_mut().filter(|page| page.path == module);
        let entries = pages.flat_map(|page| page.exports.iter_mut().chain(&mut page.internal));
        for entry in entries.filter(|entry| entry.local == local) {
            for example in entry.examples.iter_mut().skip(index).take(1) {
                example.status = status.clone();
            }
        }
    }
}
