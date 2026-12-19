//! The findings of a run as text (SPEC.md §13.3, US-135): what `sjs-diag` renders,
//! with what only a run knows: the text of each file, for the excerpts, and the
//! inferred signature of each export, for the findings inside it.

use crate::pipeline::{check_file, check_files_typed, check_loaded, exports_in, InputFile};
use sjs_bind::{Content, Host, LoadError, ModuleGraph};
use sjs_diag::{Diagnostics, ReportDocument, ReportExport, ReportModule, Signature, SourceFile};
use sjs_syntax::{Element, NodeRef};
use sjs_types::{ClassId, Printer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The signature of each export of each file the grammar accepts: `name(a: T): R`
/// for a function, `name: T` for anything else that has a type.
#[must_use]
pub fn signatures(files: &[InputFile]) -> Vec<Signature> {
    let mut found = Vec::new();
    for file in files {
        let Ok(source) = SourceFile::new(file.path.clone(), file.bytes.clone()) else {
            continue;
        };
        let (tree, _) = sjs_syntax::parse(&source);
        let (bindings, _) = sjs_bind::bind(&source, &tree);
        let mut types = sjs_types::Types::new();
        let facts = sjs_infer::infer_bindings(
            &source,
            &tree,
            &bindings,
            &sjs_infer::Facts::default(),
            &mut types,
        );
        let class = |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
        let printer = Printer::new(&types, &class);
        let statements: Vec<NodeRef<'_>> = tree
            .root()
            .children()
            .filter_map(|child| match child {
                Element::Node(statement) => Some(statement),
                Element::Token(_) => None,
            })
            .collect();
        for (at, declared) in bindings.declarations.iter().enumerate() {
            let listed = bindings
                .references
                .iter()
                .any(|named| named.export && named.declaration == Some(at));
            let ty = facts.declarations.get(&at).copied();
            let ty = ty.filter(|_| declared.exported || listed);
            // The statement that declares it: a finding anywhere in it is in the export.
            let around = statements.iter().find(|statement| {
                let span = statement.span();
                span.byte_start <= declared.span.byte_start
                    && declared.span.byte_end <= span.byte_end
            });
            if let Some((ty, around)) = ty.zip(around) {
                let shown = printer.print(ty);
                let function = shown.starts_with('(') || shown.starts_with('<');
                let gap = if function { "" } else { ": " };
                found.push(Signature {
                    path: file.path.clone(),
                    range: (around.span().byte_start, around.span().byte_end),
                    text: format!("{}{gap}{shown}", declared.name),
                });
            }
        }
    }
    found
}

/// The findings of a run over `files` as text: each with its excerpt, and the count
/// after them; the count alone when `quiet`.
#[must_use]
pub fn render_report(files: &[InputFile], diagnostics: &Diagnostics, quiet: bool) -> String {
    let read = |file: &InputFile| {
        let source = SourceFile::new(file.path.clone(), file.bytes.clone()).ok();
        source.map(|source| (file.path.clone(), source))
    };
    let sources: BTreeMap<String, SourceFile> = files.iter().filter_map(read).collect();
    sjs_diag::render(diagnostics, &sources, &signatures(files), quiet)
}

/// The report of the program at `roots` (SPEC.md §7): what every pass finds of it,
/// the signature of each export, the globals each module touches and the modules
/// that are impure. Files are named relative to `base`, the project's directory.
///
/// # Errors
///
/// A root that cannot be loaded.
pub fn program_report(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    ci: bool,
) -> Result<ReportDocument, LoadError> {
    checked_program(host, base, roots, ci).map(|(document, _)| document)
}

/// [`program_report`], with the files of the program that are text: what the
/// findings are shown against.
///
/// # Errors
///
/// A root that cannot be loaded.
pub fn checked_program(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    ci: bool,
) -> Result<(ReportDocument, Vec<InputFile>), LoadError> {
    built_program(host, base, roots, ci).map(|built| (built.document, built.files))
}

/// What a check of a program keeps for the next check of it (STORIES.md US-162):
/// the program as it was loaded and linked, and what its inference keeps
/// (US-161), for the program and for the program with its tests.
#[derive(Default)]
pub struct Kept {
    types: sjs_types::Types,
    program: Going,
    tested: Going,
    /// The program with its tests and with the modules nothing reaches, loaded
    /// and linked: where the names of all of them lead (STORIES.md US-164).
    wide: Wide,
    checks: Checks,
}

/// What the passes over one file found of it, and what they found it of.
struct Seen {
    bytes: Vec<u8>,
    /// The types the program gave it.
    facts: Option<sjs_infer::Facts>,
    /// What it exports.
    exports: sjs_lint::Exports,
    found: Diagnostics,
}

/// What the last check found in each file of a program, for the next check to
/// go on from: what the passes find of a file ([`check_file`]) depends on its
/// text, on the types the program gives it and on what every file exports. So a
/// file whose text is as it was, that the inference did not type again, whose
/// types are what they were (but for classes it cannot come to,
/// [`sjs_infer::same_within_reach`]), in a program that exports what it did, has
/// the findings it had. That it was not typed again is not enough: the inference
/// may come by other types for it that it kept from a round before.
#[derive(Default)]
struct Checks {
    /// What every file exported.
    exports: BTreeMap<String, sjs_lint::Exports>,
    files: BTreeMap<String, Seen>,
}

impl Checks {
    /// What the passes find of `files`: of each, what they found the last time
    /// when that still holds, and else what they find now. `retyped` names the
    /// files the inference typed again, and `facts` has the types of each.
    fn again(
        &mut self,
        files: &[InputFile],
        facts: &BTreeMap<String, sjs_infer::Facts>,
        retyped: &BTreeSet<&str>,
        types: &mut sjs_types::Types,
    ) -> Diagnostics {
        let mut before = std::mem::take(&mut self.files);
        // What was found of each file, when it was found of the text it has now.
        let seen = files.iter().map(|file| {
            let seen = before.remove(&file.path);
            seen.filter(|seen| seen.bytes == file.bytes)
        });
        let seen: Vec<Option<Seen>> = seen.collect();
        // Every file is a script of the program, and so text: it exports something,
        // or nothing.
        let exported = files.iter().zip(&seen).map(|(file, seen)| {
            let exports = match seen {
                Some(seen) => seen.exports.clone(),
                None => exports_in(file).unwrap_or_default(),
            };
            (file.path.clone(), exports)
        });
        let exports: BTreeMap<String, sjs_lint::Exports> = exported.collect();
        let settled = exports == self.exports;
        let mut found = Diagnostics::new();
        for (file, seen) in files.iter().zip(seen) {
            let given = facts.get(&file.path);
            let typed_as = |seen: &Seen| match (&seen.facts, given) {
                (Some(was), Some(now)) => sjs_infer::same_within_reach(was, now, types),
                (was, now) => was.is_none() && now.is_none(),
            };
            let holds = seen
                .filter(|seen| settled && !retyped.contains(file.path.as_str()) && typed_as(seen));
            let seen = holds.unwrap_or_else(|| Seen {
                bytes: file.bytes.clone(),
                facts: given.cloned(),
                exports: exports.get(&file.path).cloned().unwrap_or_default(),
                found: check_file(file, false, given, types, &exports),
            });
            found.extend(seen.found.iter().cloned());
            self.files.insert(file.path.clone(), seen);
        }
        self.exports = exports;
        found
    }
}

/// A program as it was last loaded and linked.
#[derive(Default)]
struct Wide {
    graph: Option<ModuleGraph>,
    links: sjs_bind::Links,
}

impl Wide {
    /// Loads and links the program at `roots` again, going on from the time
    /// before. One that cannot be loaded is no program until it can.
    fn again(&mut self, host: &dyn Host, base: &Path, roots: &[PathBuf]) {
        let loaded = match self.graph.take() {
            Some(earlier) => earlier.reload(host, base, roots),
            None => ModuleGraph::load(host, base, roots),
        };
        let loaded: Vec<_> = loaded.into_iter().collect();
        for (graph, _) in loaded {
            self.links = graph.link_again(std::mem::take(&mut self.links)).0;
            self.graph = Some(graph);
        }
    }
}

/// A program as it was last loaded, linked and inferred.
#[derive(Default)]
struct Going {
    graph: Option<ModuleGraph>,
    links: sjs_bind::Links,
    session: sjs_infer::Session,
    /// The types of its modules, as they were last inferred.
    inferred: Inferred,
}

/// A script of a program that was checked, with what the program knows of it:
/// what an editor is told of a place in it from (STORIES.md US-163).
pub(crate) struct Known<'a> {
    pub graph: &'a ModuleGraph,
    pub links: &'a sjs_bind::Links,
    pub module: &'a sjs_bind::Module,
    pub source: &'a SourceFile,
    pub tree: &'a sjs_syntax::SyntaxTree,
    pub inferred: &'a sjs_infer::ModuleTypes,
    /// The types of every module of its program.
    pub program: &'a Inferred,
}

/// The text and the tree of a module that is a script.
pub(crate) fn script_of(
    module: &sjs_bind::Module,
) -> Option<(&SourceFile, &sjs_syntax::SyntaxTree)> {
    match &module.content {
        Content::Script { source, tree, .. } => Some((source, tree)),
        _ => None,
    }
}

impl Kept {
    /// The program with its tests and what nothing reaches, as the last check
    /// loaded and linked it: none before the first check, or when it could not
    /// be loaded.
    pub(crate) fn wide(&self) -> Option<(&ModuleGraph, &sjs_bind::Links)> {
        self.wide
            .graph
            .as_ref()
            .map(|graph| (graph, &self.wide.links))
    }

    /// The script at `path` as the last check had it, in the program or among its
    /// tests, with the types its types are in: `None` for a file that is no
    /// script of the program, and for one that has no types.
    pub(crate) fn known(&mut self, path: &Path) -> Option<(Known<'_>, &mut sjs_types::Types)> {
        let Kept {
            types,
            program,
            tested,
            ..
        } = self;
        let programs = [&*program, &*tested].into_iter();
        let mut found = programs.filter_map(|going| {
            let graph = going.graph.as_ref()?;
            let module = graph.get(path)?;
            let (source, tree) = script_of(module)?;
            Some(Known {
                graph,
                links: &going.links,
                module,
                source,
                tree,
                inferred: going.inferred.get(path)?,
                program: &going.inferred,
            })
        });
        found.next().map(|known| (known, types))
    }
}

/// The types of the modules of a program, by where each is.
pub(crate) type Inferred = BTreeMap<PathBuf, sjs_infer::ModuleTypes>;

impl Going {
    /// Loads, links and infers the program at `roots` again, going on from the
    /// time before: the program, what loading and linking it found, and its types.
    fn again(
        &mut self,
        host: &dyn Host,
        base: &Path,
        roots: &[PathBuf],
        types: &mut sjs_types::Types,
    ) -> Result<(&ModuleGraph, Diagnostics, &Inferred, &[PathBuf]), LoadError> {
        let loaded = match self.graph.take() {
            Some(earlier) => earlier.reload(host, base, roots),
            None => ModuleGraph::load(host, base, roots),
        };
        let (graph, mut diagnostics) = loaded?;
        let (links, linked) = graph.link_again(std::mem::take(&mut self.links));
        diagnostics.extend(linked.iter().cloned());
        self.inferred = sjs_infer::infer_program_again(&graph, &links, types, &mut self.session);
        self.links = links;
        let retyped = self.session.typed();
        Ok((
            self.graph.insert(graph),
            diagnostics,
            &self.inferred,
            retyped,
        ))
    }
}

/// A file of a program that was checked: its name in the findings, where it is,
/// and its text when it is text.
pub type CheckedFile = (String, PathBuf, Option<String>);

/// What [`checked_program`] finds of the program at `roots`, a local run's, going
/// on from what `kept` holds of the check before: a file that is as it was is not
/// parsed, linked or inferred again, and what the passes found of it holds while
/// its types do. With the findings, every file of the program.
///
/// # Errors
///
/// A root that cannot be loaded.
pub fn checked_again(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    kept: &mut Kept,
) -> Result<(Diagnostics, Vec<CheckedFile>), LoadError> {
    let Kept {
        types,
        program,
        tested,
        wide,
        checks,
    } = kept;
    let (graph, mut diagnostics, inferred, retyped) = program.again(host, base, roots, types)?;
    diagnostics.extend(graph.import_cycles().iter().cloned());
    let unreached = graph.unreachable(host);
    diagnostics.extend(unreached.iter().cloned());
    // A file that is no text is no script: what is wrong with it is its finding.
    let invalid = graph.modules().filter_map(|module| match &module.content {
        Content::Invalid(found) => Some(found.clone()),
        _ => None,
    });
    diagnostics.extend(invalid);
    let text_of = |module: &sjs_bind::Module| match &module.content {
        Content::Script { source, .. } => Some(source.text().to_owned()),
        _ => None,
    };
    let scripts = graph.modules().filter_map(|module| {
        let text = text_of(module)?;
        Some((module, text))
    });
    let scripts: Vec<_> = scripts.collect();
    let files: Vec<InputFile> = scripts
        .iter()
        .map(|(module, text)| InputFile {
            path: module.name.clone(),
            bytes: text.as_bytes().to_vec(),
        })
        .collect();
    let facts = scripts.iter().filter_map(|(module, _)| {
        let known = inferred.get(&module.path)?;
        Some((module.name.clone(), known.facts.clone()))
    });
    let facts: BTreeMap<String, sjs_infer::Facts> = facts.collect();
    let retyped = retyped.iter().filter_map(|path| graph.get(path));
    let retyped: BTreeSet<&str> = retyped.map(|module| module.name.as_str()).collect();
    let found = checks.again(&files, &facts, &retyped, types);
    diagnostics.extend(found.iter().cloned());
    let listed =
        |module: &sjs_bind::Module| (module.name.clone(), module.path.clone(), text_of(module));
    let mut files: BTreeMap<PathBuf, CheckedFile> = graph
        .modules()
        .map(|module| (module.path.clone(), listed(module)))
        .collect();
    // S021, of the program with its tests, whose calls count like any other.
    let entries: Vec<PathBuf> = roots
        .iter()
        .cloned()
        .chain(graph.test_files(host))
        .collect();
    // Where names lead is asked of all there is: the tests, and what nothing
    // reaches, each a root of its own.
    let orphans = unreached.iter().map(|found| base.join(&found.path));
    let all: Vec<PathBuf> = entries.iter().cloned().chain(orphans).collect();
    wide.again(host, base, &all);
    // The roots loaded once already: with the tests beside them they load again.
    let with_tests = tested.again(host, base, &entries, types);
    let with_tests: Vec<_> = with_tests.into_iter().collect();
    for (graph, _, inferred, _) in with_tests {
        for module in graph.modules() {
            let known = inferred.get(&module.path);
            if let (Content::Script { source, .. }, Some(known)) = (&module.content, known) {
                diagnostics.extend(sjs_lint::check_signatures(
                    source,
                    &known.bindings,
                    &known.facts,
                    types,
                ));
            }
            files
                .entry(module.path.clone())
                .or_insert_with(|| listed(module));
        }
    }
    Ok((diagnostics, files.into_values().collect()))
}

/// A program that was checked, with what a build writes of it.
#[derive(Debug, Clone)]
pub struct Built {
    /// Its report.
    pub document: ReportDocument,
    /// Its files that are text, as the findings name them.
    pub files: Vec<InputFile>,
    /// Its `types.json`.
    pub types: String,
    /// Every module, a JSON module too: where it is, and its path in the project.
    pub modules: Vec<(PathBuf, String)>,
    /// A declaration file for each script, by the path of the script: what it
    /// exports, as TypeScript reads it ([`sjs_infer::declarations`]).
    pub declarations: Vec<(String, String)>,
}

/// [`checked_program`], with the `types.json` of the program and where each of its
/// modules is.
///
/// # Errors
///
/// A root that cannot be loaded.
pub fn built_program(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    ci: bool,
) -> Result<Built, LoadError> {
    let (graph, diagnostics) = ModuleGraph::load(host, base, roots)?;
    Ok(built_loaded(host, base, roots, ci, &graph, diagnostics))
}

/// [`built_program`] of a program that is loaded already, with what loading it
/// found.
#[must_use]
pub fn built_loaded(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    ci: bool,
    graph: &ModuleGraph,
    mut diagnostics: Diagnostics,
) -> Built {
    diagnostics.extend(check_loaded(host, base, roots, graph));
    let scripts = graph.modules().filter_map(|module| match &module.content {
        Content::Script { source, .. } => Some((module, source)),
        _ => None,
    });
    let scripts: Vec<_> = scripts.collect();
    let files: Vec<InputFile> = scripts
        .iter()
        .map(|(module, source)| InputFile {
            path: module.name.clone(),
            bytes: source.text().as_bytes().to_vec(),
        })
        .collect();
    // Every pass over each file, with the types the whole program gives it: an
    // import has the type of what it names.
    let (links, _) = graph.link();
    let mut types = sjs_types::Types::new();
    let inferred = sjs_infer::infer_program(graph, &links, &mut types);
    let facts = scripts.iter().filter_map(|(module, _)| {
        let known = inferred.get(&module.path)?;
        Some((module.name.clone(), known.facts.clone()))
    });
    let facts: BTreeMap<String, sjs_infer::Facts> = facts.collect();
    diagnostics.extend(check_files_typed(&files, ci, &facts, &mut types));
    // A file that is no text is no script: what is wrong with it is its finding.
    let invalid = graph.modules().filter_map(|module| match &module.content {
        Content::Invalid(found) => Some(found.clone()),
        _ => None,
    });
    diagnostics.extend(invalid);
    let document = sjs_infer::types_document(graph, &links, &inferred, &mut types);
    let mut modules = Vec::new();
    for (module, source) in &scripts {
        let (tree, _) = sjs_syntax::parse(source);
        let (bindings, _) = sjs_bind::bind(source, &tree);
        let ambient = sjs_bind::ambient::Table::shipped();
        let named = bindings.references.iter();
        let named = named.filter(|named| named.declaration.is_none());
        let globals: BTreeSet<String> = named
            .filter(|named| ambient.global(&named.name).is_some())
            .map(|named| named.name.clone())
            .collect();
        let exports = document
            .modules
            .iter()
            .filter(|typed| typed.path == module.name);
        let exports = exports
            .flat_map(|typed| &typed.exports)
            .map(|export| ReportExport {
                name: export.name.clone(),
                signature: export.notation.clone(),
            });
        modules.push(ReportModule {
            path: module.name.clone(),
            exports: exports.collect(),
            globals: globals.into_iter().collect(),
        });
    }
    let order = graph.evaluation_order();
    let impure = order
        .iter()
        .filter_map(|module| Some((module.name.clone(), module.impure()?)));
    let report = ReportDocument {
        diagnostics: diagnostics.into_iter().collect(),
        modules,
        impure: impure.collect(),
    };
    let placed = graph
        .modules()
        .map(|module| (module.path.clone(), module.name.clone()));
    Built {
        declarations: sjs_infer::declarations(graph, &links, &inferred, &types),
        document: report,
        files,
        types: document.to_json(),
        modules: placed.collect(),
    }
}
