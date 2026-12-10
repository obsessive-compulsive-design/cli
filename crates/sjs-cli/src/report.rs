//! The findings of a run as text (SPEC.md §13.3, US-135): what `sjs-diag` renders,
//! with what only a run knows: the text of each file, for the excerpts, and the
//! inferred signature of each export, for the findings inside it.

use crate::pipeline::InputFile;
use sjs_diag::{Diagnostics, Signature, SourceFile};
use sjs_syntax::{Element, NodeRef};
use sjs_types::{ClassId, Printer};
use std::collections::BTreeMap;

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
