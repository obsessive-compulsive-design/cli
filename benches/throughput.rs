//! STORIES.md US-160: how many lines a second, on one core, the compiler infers
//! (SPEC.md §11.3), over a generated program of 50 000 lines and over the
//! self-hosted corpus: the matcher module with its tests, the host shims and every
//! conformance fixture.
//!
//! `cargo bench -p sjs-cli` infers the program once unmeasured, then measures, prints, and fails when a throughput is below
//! 100 000 lines a second or more than a tenth below `benches/baseline.txt`.
//! `SJS_BENCH_UPDATE=1` stores what was measured as the new baseline. Run without
//! `--bench`, as `cargo test --all-targets` runs it, it measures a small program
//! once and holds it to nothing: that the benchmark runs is all that is asked.

use sjs_bind::{bind, Disk, ModuleGraph};
use sjs_diag::SourceFile;
use sjs_infer::{infer_bindings, infer_program, Facts};
use sjs_testkit::bench::{gate, read_baseline, throughput, time, write_baseline};
use sjs_testkit::corpus::generated;
use sjs_testkit::fs::TempDir;
use sjs_types::Types;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::{Path, PathBuf};

/// The throughput the specification asks for, in lines a second on one core.
const FLOOR: u64 = 100_000;

/// Infers the program at these roots as the compiler does: loaded, linked, and
/// every module with what the others pass it.
fn infer(base: &Path, roots: &[PathBuf]) {
    let (graph, _) = ModuleGraph::load(&Disk, base, roots).expect("the program loads");
    let (links, _) = graph.link();
    let mut types = Types::new();
    black_box(infer_program(&graph, &links, &mut types).len());
}

/// Infers a file on its own: a conformance fixture is a program of one file.
fn infer_alone(name: &str, text: &str) {
    let Ok(source) = SourceFile::new(name, text.as_bytes().to_vec()) else {
        return;
    };
    let (tree, _) = sjs_syntax::parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    black_box(facts.declarations.len());
}

/// Every `.js` file under a directory, with its text.
fn sources(directory: &Path, found: &mut Vec<(String, String)>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("a directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "js") {
            let text = std::fs::read(&path).expect("a file");
            let name = path.to_string_lossy().into_owned();
            found.push((name, String::from_utf8_lossy(&text).into_owned()));
        }
    }
}

fn lines_of(files: &[(String, String)]) -> usize {
    files.iter().map(|(_, text)| text.lines().count()).sum()
}

fn main() {
    let benching = std::env::args().any(|argument| argument == "--bench");
    let (size, runs) = if benching { (50_000, 3) } else { (500, 1) };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = std::fs::canonicalize(root).expect("the repository");

    let program = generated(size);
    let dir = TempDir::new("us160").expect("a temporary directory");
    for (name, text) in &program {
        dir.write(name, text).expect("a module");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the program");
    let generated_roots = [base.join("index.js")];
    // Once before the clock runs: the first inference of a process pays for the
    // memory every later one finds ready, which is no part of the throughput.
    if benching {
        infer(&base, &generated_roots);
    }
    let generated_run = time("generated", runs, || infer(&base, &generated_roots));

    let runtime = root.join("runtime");
    let mut matcher = Vec::new();
    sources(&runtime, &mut matcher);
    let (shims, module): (Vec<_>, Vec<_>) = matcher
        .into_iter()
        .partition(|(name, _)| name.contains("/host"));
    let runtime_roots: Vec<PathBuf> = module
        .iter()
        .filter(|(name, _)| name.ends_with("matchers.js") || name.ends_with(".test.js"))
        .map(|(name, _)| PathBuf::from(name))
        .collect();
    let mut alone = shims;
    sources(&root.join("tests/conformance"), &mut alone);
    if !benching {
        alone.truncate(40);
    }
    let corpus_lines = lines_of(&module) + lines_of(&alone);
    let corpus_run = time("corpus", runs, || {
        infer(&runtime, &runtime_roots);
        for (name, text) in &alone {
            infer_alone(name, text);
        }
    });

    let measured = BTreeMap::from([
        (
            "generated".to_owned(),
            throughput(lines_of(&program), &generated_run),
        ),
        ("corpus".to_owned(), throughput(corpus_lines, &corpus_run)),
    ]);
    println!("{generated_run}\n{corpus_run}");
    for (name, figure) in &measured {
        println!("{name}: {figure} lines/s on one core");
    }
    if !benching {
        return;
    }
    let stored = root.join("benches/baseline.txt");
    if std::env::var_os("SJS_BENCH_UPDATE").is_some() {
        std::fs::write(&stored, write_baseline(&measured)).expect("the baseline is written");
        println!("stored as the baseline");
    }
    let baseline = read_baseline(&std::fs::read_to_string(&stored).unwrap_or_default());
    let mut wrong = Vec::new();
    for (name, figure) in &measured {
        wrong.extend(gate(name, *figure, FLOOR, baseline.get(name).copied()));
    }
    for line in &wrong {
        println!("FAILED {line}");
    }
    if !wrong.is_empty() {
        std::process::exit(1);
    }
}
