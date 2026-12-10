//! The findings of a run as text (SPEC.md §13.3, US-135): what `sjs-diag` renders,
//! with what only a run knows: the text of each file, for the excerpts, and the
//! inferred signature of each export, for the findings inside it.

use crate::pipeline::{check_files_typed, check_loaded, InputFile};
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
        document: report,
        files,
        types: document.to_json(),
        modules: placed.collect(),
    }
}
