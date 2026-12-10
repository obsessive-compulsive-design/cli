//! Signatures wider than their use (SPEC.md §8.5, §10.6). S021: a parameter of an
//! exported function whose type the body says, by passing it on to a function that
//! takes that type, where every call of the export passes something narrower. The
//! finding shows both types and has no replacement: narrowing a signature changes
//! what compiles, so it is a hand edit.
//!
//! A parameter the calls alone give a type is never wider than they are; a generic
//! function is as wide as it is meant to be; and with no call there is nothing to
//! be wider than.

use sjs_bind::Bindings;
use sjs_diag::{Code, Diagnostic, SourceFile};
use sjs_infer::Facts;
use sjs_types::{Assignability, ClassId, Printer, Type, Types};

/// S021 for each parameter of an exported function that takes more than any call
/// passes: `facts` are those of the whole program, with the calls of other modules.
#[must_use]
pub fn check_signatures(
    source: &SourceFile,
    bindings: &Bindings,
    facts: &Facts,
    types: &mut Types,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (&function, parameters) in &facts.parameters {
        // A method of a class is no declaration of the file, and no export.
        let Some(declared) = bindings.declarations.get(function) else {
            continue;
        };
        let generic = facts.declarations.get(&function).is_some_and(|ty| {
            matches!(types.get(*ty), Type::Function(function) if !function.type_params.is_empty())
        });
        // Exported where it is declared, or in a list.
        let mut listed = bindings.references.iter();
        let listed = listed.any(|named| named.export && named.declaration == Some(function));
        if !(declared.exported || listed) || generic {
            continue;
        }
        for &parameter in parameters.iter().flatten() {
            let sites = facts.sites.get(&parameter);
            let taken = facts.declarations.get(&parameter).copied();
            let taken = taken.filter(|_| facts.pinned.contains(&parameter));
            let Some((taken, sites)) = taken.zip(sites.filter(|sites| !sites.is_empty())) else {
                continue;
            };
            // What the calls pass: each as inference took it, a literal as its
            // primitive already.
            let passed = types.union(sites.iter().map(|site| site.ty));
            let superclass = |class: ClassId| facts.superclass.get(&class).copied();
            let fits = Assignability::new(types, &superclass);
            if fits.assignable(passed, taken) && !fits.assignable(taken, passed) {
                let class =
                    |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
                let printer = Printer::new(types, &class);
                let message = format!(
                    "`{}` of `{}` takes a `{}`, and every call passes a `{}`: the signature is wider than any call uses (SPEC.md §8.5)",
                    bindings.declarations[parameter].name,
                    declared.name,
                    printer.print(taken),
                    printer.print(passed)
                );
                let at = bindings.declarations[parameter].span;
                found.push(Diagnostic::new(Code::S021, source.path(), at, message));
            }
        }
    }
    found
}
