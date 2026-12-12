//! STORIES.md US-160: a typing that remembers gives what one that does not gives.
//! Every file of the conformance suite, the matcher module and a generated program
//! are typed both ways, and the facts and the types that come of each are held
//! against each other, to the last id.

use sjs_bind::{bind, Disk, ModuleGraph};
use sjs_diag::SourceFile;
use sjs_infer::{infer_bindings_with, infer_program_with, Facts, Memory};
use sjs_testkit::corpus::generated;
use sjs_testkit::fs::TempDir;
use sjs_types::{TypeId, Types};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Every `.js` file under a directory.
fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("a directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "js") {
            found.push(path);
        }
    }
}

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::canonicalize(root).expect("the repository")
}

/// A file typed on its own with this memory: its facts as text, and how many
/// types were interned.
fn alone(source: &SourceFile, memory: &mut Memory) -> (String, usize) {
    let (tree, _) = sjs_syntax::parse(source);
    let (bindings, _) = bind(source, &tree);
    let mut types = Types::new();
    let file = (source, &tree, &bindings);
    let facts = infer_bindings_with(file, &Facts::default(), &mut types, memory);
    // A second typing of the file, from what the first found: what a later round
    // of a program does.
    let again = infer_bindings_with(file, &facts, &mut types, memory);
    (format!("{facts:?}\n{again:?}"), types.count())
}

/// A program typed with this memory for each module: every module's facts as
/// text, and how many types were interned.
fn program(base: &Path, roots: &[PathBuf], remember: fn() -> Memory) -> (String, usize) {
    let (graph, _) = ModuleGraph::load(&Disk, base, roots).expect("the program loads");
    let (links, _) = graph.link();
    let mut types = Types::new();
    let inferred = infer_program_with(&graph, &links, &mut types, remember);
    let told = inferred
        .iter()
        .map(|(path, module)| format!("{}: {:?}\n", path.display(), module.facts));
    (told.collect(), types.count())
}

#[test]
fn every_fixture_is_typed_the_same_with_and_without_a_memory() {
    let mut files = Vec::new();
    sources(&root().join("tests/conformance"), &mut files);
    sources(&root().join("runtime"), &mut files);
    assert!(files.len() > 1000, "the conformance suite is there");
    for path in files {
        let bytes = std::fs::read(&path).expect("a file");
        let Ok(source) = SourceFile::new(path.to_string_lossy(), bytes) else {
            continue;
        };
        let remembered = alone(&source, &mut Memory::default());
        let worked_out = alone(&source, &mut Memory::forgetful());
        assert!(remembered == worked_out, "{}", path.display());
    }
}

#[test]
fn every_program_is_typed_the_same_with_and_without_a_memory() {
    let runtime = root().join("runtime");
    let names = [
        "matchers.js",
        "equal.test.js",
        "matchers.test.js",
        "registry.test.js",
        "show.test.js",
    ];
    let roots: Vec<PathBuf> = names.iter().map(|name| runtime.join(name)).collect();
    let remembered = program(&runtime, &roots, Memory::default);
    assert!(
        remembered == program(&runtime, &roots, Memory::forgetful),
        "the matcher module"
    );

    let dir = TempDir::new("us160").expect("a temporary directory");
    for (name, text) in generated(3000) {
        dir.write(&name, &text).expect("a module");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the program");
    let roots = [base.join("index.js")];
    let remembered = program(&base, &roots, Memory::default);
    assert!(
        remembered == program(&base, &roots, Memory::forgetful),
        "the generated program"
    );
    assert!(
        remembered.1 > 500 && remembered.0.contains("m7.js"),
        "it was typed"
    );

    // The fixtures that are programs: a directory with an `entry.js`.
    let mut files = Vec::new();
    sources(&root().join("tests/conformance"), &mut files);
    let entries = files.iter().filter(|path| path.ends_with("entry.js"));
    let mut programs = 0;
    for entry in entries {
        let base = entry.parent().expect("its directory");
        let roots = [entry.clone()];
        let remembered = program(base, &roots, Memory::default);
        assert!(
            remembered == program(base, &roots, Memory::forgetful),
            "{}",
            entry.display()
        );
        programs += 1;
    }
    assert!(
        programs > 20,
        "the directory fixtures are there: {programs}"
    );
}

/// A file typed twice with this memory: what was recalled and worked out after
/// the first typing, and after the second.
fn counted(text: &str, memory: &mut Memory) -> [(usize, usize); 2] {
    let source = SourceFile::new("counted.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = sjs_syntax::parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let file = (&source, &tree, &bindings);
    let facts = infer_bindings_with(file, &Facts::default(), &mut types, memory);
    let first = memory.counted();
    let _ = infer_bindings_with(file, &facts, &mut types, memory);
    [first, memory.counted()]
}

const COUNTED: &str = "\
const one = 1;
const two = one + 1;
function twice(n) { return n * 2; }
const four = twice(two);
class Box {
  #held;
  constructor(held) { this.#held = held; }
  get() { return this.#held; }
}
const box = new Box(four);
const got = box.get();
let grown = [];
grown.push(got);
";

#[test]
fn a_memory_recalls_what_is_typed_from_what_it_was_typed_from_before() {
    let remembered = counted(COUNTED, &mut Memory::default());
    let worked_out = counted(COUNTED, &mut Memory::forgetful());
    // Nothing is recalled by one that forgets; one that remembers types the same
    // pieces, and works out only those whose reading changed.
    assert_eq!(worked_out, [(0, 108), (0, 126)]);
    assert_eq!(remembered, [(41, 67), (51, 75)]);
}

/// A module typed twice with this memory from what a program gave it: as it was
/// given, and with every field of the program's first class a string. Returns
/// what `got` came to be each time, and all that came of the two, as text.
fn retyped(
    file: (&SourceFile, &sjs_syntax::SyntaxTree, &sjs_bind::Bindings),
    given: &Facts,
    types: &mut Types,
    memory: &mut Memory,
) -> ([Option<TypeId>; 2], String) {
    let first = infer_bindings_with(file, given, types, memory);
    let mut changed = given.clone();
    let own = sjs_types::ClassId(0);
    let strings = given.fields.get(&own).map(|fields| {
        let strings = fields.keys().map(|key| (key.clone(), TypeId::STRING));
        Arc::new(strings.collect())
    });
    changed.fields.extend(strings.map(|strings| (own, strings)));
    let second = infer_bindings_with(file, &changed, types, memory);
    let got = |facts: &Facts| facts.declarations.get(&2).copied();
    (
        [got(&first), got(&second)],
        format!("{first:?}\n{second:?}"),
    )
}

#[test]
fn a_memory_recalls_nothing_read_of_a_class_that_changed_elsewhere() {
    let dir = TempDir::new("us160-class").expect("a temporary directory");
    let class = "export class Box { held = 1; }\n";
    let make = "export function make() { return new Box(); }\n";
    dir.write("box.js", &format!("{class}{make}"))
        .expect("a module");
    // The class is not named here: it is come to by what `box` is.
    let main =
        "import { make } from './box.js';\nconst box = make();\nexport const got = box.held;\n";
    dir.write("main.js", main).expect("a module");
    let base = std::fs::canonicalize(dir.path()).expect("the program");
    let path = base.join("main.js");
    let (graph, _) =
        ModuleGraph::load(&Disk, &base, std::slice::from_ref(&path)).expect("it loads");
    let (links, _) = graph.link();
    let mut types = Types::new();
    let inferred = infer_program_with(&graph, &links, &mut types, Memory::default);
    // What the module is given: what it imports, and the classes of the program.
    let mut given = inferred[&path].facts.clone();
    given.declarations.retain(|at, _| *at == 0);

    let source =
        SourceFile::new(path.to_string_lossy(), main.as_bytes().to_vec()).expect("a source");
    let (tree, _) = sjs_syntax::parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let file = (&source, &tree, &bindings);
    let mut memory = Memory::default();
    let remembered = retyped(file, &given, &mut types, &mut memory);
    let worked_out = retyped(file, &given, &mut types, &mut Memory::forgetful());
    assert!(
        remembered == worked_out,
        "{}\n{}",
        remembered.1,
        worked_out.1
    );
    let read = [Some(TypeId::INT32), Some(TypeId::STRING)];
    assert_eq!(remembered.0, read, "the field is read anew");
    // What does not read the class is recalled the second time.
    assert_eq!(memory.counted(), (2, 10));
}
