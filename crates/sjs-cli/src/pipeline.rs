//! The passes of SPEC.md §11, applied to a set of files, producing diagnostics.
//!
//! Each story that lands a pass extends [`check_files`]; the conformance harness
//! (`tests/conformance.rs`) runs every fixture through it, so a fixture can only expect
//! what the pipeline can already find. Today that is US-004 (UTF-8 and BOM validation)
//! the parser (US-010 to US-033: E000 for what the grammar rejects, E001 and E002, S001,
//! S002 and S012, E201, E202 and E205) and the formatter's S005 (US-041), S007 and S008
//! (US-042), S004 and S011 (US-043), S010 (US-044), S003 (US-045), S006 (US-046), S009
//! (US-047), and the S006, S007 and S008 of every other change the layout makes
//! (US-048). [`check_graph`] is the module graph's pass over a program on disk
//! (US-060: E205 for a path that names no module; US-061: E203 for an import cycle; US-062: E207 for an unreachable module;
//! US-067: E206 for a name a module does not export, E137 for a namespace's computed key).

use sjs_bind::{Content, Host, LoadError, ModuleGraph};
use sjs_diag::{Code, Diagnostics, SourceFile};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A file of the program as the harness or a command hands it over: the path the
/// reporter prints and the raw bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputFile {
    /// Path as printed in diagnostics (relative to the root's directory).
    pub path: String,
    /// Raw bytes; validation happens inside.
    pub bytes: Vec<u8>,
}

/// Runs every pass that exists over `files` and collects their findings, as a local
/// run has them: without what only `--ci` refuses.
#[must_use]
pub fn check_files(files: &[InputFile]) -> Diagnostics {
    check_files_with(files, false)
}

/// Runs every pass that exists over `files` and collects their findings: under `ci`,
/// with E302 for a focused test and E304 for a skip that does not say why.
#[must_use]
pub fn check_files_with(files: &[InputFile], ci: bool) -> Diagnostics {
    check_files_typed(files, ci, &BTreeMap::new(), &mut sjs_types::Types::new())
}

/// [`check_files_with`], where the types of a file are those the whole program gives
/// it: `program` holds, by path, what [`sjs_infer::infer_program`] found of each
/// module, in `shared`. An import then has the type of what it names, and a parameter
/// what every module passes for it. A file `program` does not hold is inferred alone.
#[must_use]
pub fn check_files_typed(
    files: &[InputFile],
    ci: bool,
    program: &BTreeMap<String, sjs_infer::Facts>,
    shared: &mut sjs_types::Types,
) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    // What each file exports, for the doc comments of the others (US-133): a `@see`
    // names an export, and a call of what another module deprecates is S030.
    let exported = files
        .iter()
        .filter_map(|file| Some((file.path.clone(), exports_in(file)?)));
    let exports: BTreeMap<String, sjs_lint::Exports> = exported.collect();
    for file in files {
        let whole = program.get(&file.path);
        diagnostics.extend(
            check_file(file, ci, whole, shared, &exports)
                .iter()
                .cloned(),
        );
    }
    diagnostics
}

/// What a file exports, as the doc comments of the other files see it: `None` for
/// a file that is no text.
#[must_use]
pub fn exports_in(file: &InputFile) -> Option<sjs_lint::Exports> {
    let source = SourceFile::new(file.path.clone(), file.bytes.clone()).ok()?;
    let (tree, _) = sjs_syntax::parse(&source);
    Some(sjs_lint::exports_of(&source, &tree))
}

/// What every pass finds of one file ([`check_files_typed`]): with the types the
/// whole program gives it, when it was inferred whole (`whole`, in `shared`), and
/// with what every file of the program exports. What is found depends on nothing
/// else: the same file, types and exports are the same findings.
#[must_use]
pub fn check_file(
    file: &InputFile,
    ci: bool,
    whole: Option<&sjs_infer::Facts>,
    shared: &mut sjs_types::Types,
    exports: &BTreeMap<String, sjs_lint::Exports>,
) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    match SourceFile::new(file.path.clone(), file.bytes.clone()) {
        Err(diagnostic) => diagnostics.push(*diagnostic),
        Ok(source) => {
            let (tree, found) = sjs_syntax::parse(&source);
            // An example in which `*/` ends its comment (E403): what follows is
            // the rest of the example, read as code, and says nothing more.
            let unclosed = sjs_lint::unclosed_examples(&source, &tree);
            if let Some(first) = unclosed.first() {
                let end = first.span.byte_start;
                let before = found
                    .iter()
                    .filter(|d| d.span.byte_start.cmp(&end) == Ordering::Less);
                diagnostics.extend(before.cloned());
                diagnostics.extend(unclosed);
                return diagnostics;
            }
            diagnostics.extend(found.iter().cloned());
            // The formatter's S-codes (US-041 to US-048): its passes' findings and
            // one for every other change its layout makes.
            let formatter = sjs_format::Formatter::new(&source, &tree);
            diagnostics.extend(formatter.report(&found).findings);
            // The binder's findings (US-063: E000 for a name declared twice, E135
            // for a use before its declaration), for a file the grammar accepts:
            // the names of a tree that was recovered are a guess.
            let rejected = found
                .iter()
                .any(|d| matches!(d.code, Code::E000 | Code::E001 | Code::E002));
            if !rejected {
                let (bindings, bound) = sjs_bind::bind(&source, &tree);
                diagnostics.extend(bound.iter().cloned());
                // What the flow of control shows (US-110): E117 for code that is
                // never reached, E108 for a `case` that runs on into the next,
                // E109 for a `return` in a `finally`, E114 for a field a path
                // through the constructor leaves unassigned.
                diagnostics.extend(sjs_check::check_flow(&source, &tree));
                // What a statement and a comment say of themselves (US-123): E116
                // for a statement that does nothing, E132 for a comment that is
                // code.
                diagnostics.extend(sjs_check::check_statements(&source, &tree));
                // What a test file says of its tests (US-124): E301 for a test
                // that asserts nothing, E302 and E304 under `--ci`.
                diagnostics.extend(sjs_check::check_tests(&source, &tree, &bindings, ci));
                // The limits of size and complexity (US-130): E140 to E145.
                diagnostics.extend(sjs_lint::check_limits(&source, &tree));
                // How a module is built (US-132): E160, E162 and E163.
                diagnostics.extend(sjs_lint::check_structure(&source, &tree));
                // What the expressions say of themselves (US-083): E100 for a
                // `null` the program writes, E125 for a template filled with what
                // is no text.
                let mut own = sjs_types::Types::new();
                // The types of the `const` and `let` bindings (US-084): those of
                // the program when it was inferred whole, else of the file alone.
                let (facts, types) = if let Some(facts) = whole {
                    (facts.clone(), &mut *shared)
                } else {
                    let alone = sjs_infer::Facts::default();
                    let facts =
                        sjs_infer::infer_bindings(&source, &tree, &bindings, &alone, &mut own);
                    (facts, &mut own)
                };
                let found_typed =
                    sjs_infer::check_expressions(&source, &tree, &bindings, &facts, types);
                diagnostics.extend(found_typed.iter().cloned());
                // The style finding of what is never mutated and never frozen
                // (US-119): S020, which no tool applies.
                let candidates =
                    sjs_infer::freeze_candidates(&source, &tree, &bindings, &facts, types);
                diagnostics.extend(candidates.iter().cloned());
                // How things are named (US-131): E150, E151 and E152.
                diagnostics.extend(sjs_lint::check_naming(
                    &source, &tree, &bindings, &facts, types,
                ));
                // What the doc comments say (US-133): E401, E402, E301 for an
                // example that asserts nothing, S030 for a deprecated call.
                let known = sjs_lint::Known {
                    bindings: &bindings,
                    facts: &facts,
                    types,
                    exports,
                };
                diagnostics.extend(sjs_lint::check_docs(&source, &tree, &known));
            }
        }
    }
    diagnostics
}

/// What the module graph of the program at `roots` finds: E205 for each path that names
/// no module (US-060), E203 for each import cycle (US-061) and E207 for each `.js` file
/// beneath `<base>/src` the roots do not reach (US-062), E206 for each name asked of a
/// module that does not export it and E137 for a namespace read by a computed key
/// (US-067). Files are named relative to `base`, the project's directory.
///
/// # Errors
///
/// A root that cannot be loaded.
pub fn check_graph(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
) -> Result<Diagnostics, LoadError> {
    ModuleGraph::load(host, base, roots).map(|(graph, mut diagnostics)| {
        diagnostics.extend(check_loaded(host, base, roots, &graph));
        diagnostics
    })
}

/// What [`check_graph`] finds of a graph that is loaded, beyond what loading it found.
#[must_use]
pub fn check_loaded(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    graph: &ModuleGraph,
) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    diagnostics.extend(graph.import_cycles().iter().cloned());
    diagnostics.extend(graph.unreachable(host).iter().cloned());
    diagnostics.extend(graph.link().1.iter().cloned());
    diagnostics.extend(narrowable(host, base, roots, graph));
    diagnostics
}

/// S021 for each exported function that takes more than any call passes (US-134):
/// of the program with its tests, whose calls count like any other.
fn narrowable(
    host: &dyn Host,
    base: &Path,
    roots: &[PathBuf],
    graph: &ModuleGraph,
) -> Vec<sjs_diag::Diagnostic> {
    let mut found = Vec::new();
    let mut entries = roots.to_vec();
    entries.extend(graph.test_files(host));
    // The roots loaded once already: with the tests beside them they load again.
    let tested: Vec<_> = ModuleGraph::load(host, base, &entries)
        .into_iter()
        .collect();
    for (program, _) in tested {
        let (links, _) = program.link();
        let mut types = sjs_types::Types::new();
        let inferred = sjs_infer::infer_program(&program, &links, &mut types);
        for module in program.modules() {
            let known = inferred.get(&module.path);
            if let (Content::Script { source, .. }, Some(known)) = (&module.content, known) {
                found.extend(sjs_lint::check_signatures(
                    source,
                    &known.bindings,
                    &known.facts,
                    &mut types,
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::Code;
    use super::{check_files, check_graph, InputFile};
    use sjs_bind::Disk;
    use sjs_diag::Position;
    use sjs_testkit::fs::TempDir;

    #[test]
    fn the_graph_of_a_program_on_disk_reports_its_unresolved_imports() {
        let dir = TempDir::new("pipeline").expect("temp dir");
        let entry = dir
            .write("entry.js", "import { a } from \"./a.js\"\n")
            .expect("write");
        let found = check_graph(&Disk, dir.path(), std::slice::from_ref(&entry)).expect("loads");
        let found: Vec<_> = found
            .iter()
            .map(|d| (d.path.as_str(), d.code, d.span.start))
            .collect();
        assert_eq!(found, [("entry.js", Code::E205, Position::new(1, 19))]);
        dir.write("a.js", "export const a = 1\n").expect("write");
        assert!(check_graph(&Disk, dir.path(), &[entry])
            .expect("loads")
            .is_empty());
        dir.write("a.js", "export { a } from \"./entry.js\"\n")
            .expect("write");
        let root = [dir.path().join("entry.js")];
        let found = check_graph(&Disk, dir.path(), &root).expect("loads");
        let found: Vec<_> = found
            .iter()
            .map(|d| (d.path.as_str(), d.code, d.span.start))
            .collect();
        assert_eq!(
            found,
            [
                ("a.js", Code::E206, Position::new(1, 10)),
                ("entry.js", Code::E203, Position::new(1, 19))
            ]
        );
        dir.write("src/orphan.js", "").expect("write");
        let found = check_graph(&Disk, dir.path(), &root).expect("loads");
        let found: Vec<_> = found
            .iter()
            .map(|d| (d.path.as_str(), d.code, d.span.start))
            .collect();
        assert_eq!(
            found,
            [
                ("a.js", Code::E206, Position::new(1, 10)),
                ("entry.js", Code::E203, Position::new(1, 19)),
                ("src/orphan.js", Code::E207, Position::new(1, 1))
            ]
        );
        let gone = dir.path().join("gone.js");
        let error =
            check_graph(&Disk, dir.path(), std::slice::from_ref(&gone)).expect_err("no root");
        assert_eq!(error.path, gone);
    }

    fn file(path: &str, bytes: &[u8]) -> InputFile {
        InputFile {
            path: path.to_owned(),
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn an_example_that_ends_its_comment_hides_what_follows_it_and_nothing_before() {
        let text =
            "var x = 1\n/**\n * @example\n * ```js\n * f(\"*/\")\n * ```\n */\nconst a = 1\n";
        let diagnostics = check_files(&[file("a.js", text.as_bytes())]);
        let found: Vec<(Code, Position)> =
            diagnostics.iter().map(|d| (d.code, d.span.start)).collect();
        assert_eq!(
            found,
            [
                (Code::E000, Position::new(1, 1)),
                (Code::E403, Position::new(5, 7))
            ],
            "the `var` before it is refused; what the rest of the example reads as is not"
        );
    }

    #[test]
    fn valid_files_produce_nothing() {
        let diagnostics = check_files(&[
            file("a.js", b"/** a */\nexport const A = 1\n"),
            file("b.js", "// \u{e9}\n".as_bytes()),
        ]);
        assert!(diagnostics.is_empty());
        assert!(check_files(&[]).is_empty());
    }

    #[test]
    fn each_invalid_file_reports_its_own_e000() {
        let diagnostics = check_files(&[
            file("bom.js", b"\xEF\xBB\xBFx"),
            file("ok.js", b"/** a */\nexport const A = 1\n"),
            file("bad.js", b"a\xFF"),
        ]);
        let found: Vec<(&str, Code, Position)> = diagnostics
            .iter()
            .map(|d| (d.path.as_str(), d.code, d.span.start))
            .collect();
        assert_eq!(
            found,
            [
                ("bad.js", Code::E000, Position::new(1, 2)),
                ("bom.js", Code::E000, Position::new(1, 1)),
            ]
        );
    }
}
