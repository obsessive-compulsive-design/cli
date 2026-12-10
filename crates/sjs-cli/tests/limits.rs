//! STORIES.md US-130: the fixtures under `tests/conformance/08-limits` are generated
//! from the limits of `sjs_lint`, three per measure: one under the limit, one at it
//! and one over it. This test fails when they differ from what is generated, and
//! `SJS_UPDATE_SNAPSHOTS=1` writes them anew. The conformance harness then holds the
//! compiler to each of them.

use sjs_lint::{CLASS_MEMBERS, COMPLEXITY, FILE_LINES, FUNCTION_LINES, NESTING, PARAMETERS};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot::Mode;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/08-limits")
}

const NOTE: &str = "// Generated from the limits of sjs-lint, not written by hand:\n// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits\n";

/// A measure: its code with its name, its limit, and the module that measures
/// `count`, with the line and the column in it of what is over the limit.
struct Measure {
    name: &'static str,
    code: &'static str,
    limit: usize,
    module: fn(usize) -> (String, usize, usize),
}

/// The doc comment of a function that gives a value: an exported declaration has one
/// (SPEC.md §8.4).
const GIVES: &str = "/**\n * Counts.\n *\n * @returns The count.\n */\n";

/// A function with `count` lines of code between its braces.
fn long_function(count: usize) -> (String, usize, usize) {
    let steps = "  total += 1\n".repeat(count - 2);
    let text =
        format!("{GIVES}export function tally() {{\n  let total = 0\n{steps}  return total\n}}\n");
    (text, GIVES.lines().count() + 1, 17)
}

/// A function of the complexity `count`: one `if` after another.
fn branching_function(count: usize) -> (String, usize, usize) {
    let mut text = format!(
        "const VALUE = Math.random()\n\n{GIVES}export function grade() {{\n  let total = 0\n"
    );
    for at in 1..count {
        writeln!(text, "  if (VALUE > {at}) {{\n    total += 1\n  }}").expect("a string");
    }
    text.push_str("  return total\n}\n");
    (text, GIVES.lines().count() + 3, 17)
}

/// A function with `count` blocks one in another.
fn nested_function(count: usize) -> (String, usize, usize) {
    let mut text = format!(
        "const VALUE = Math.random()\n\n{GIVES}export function sift() {{\n  let total = 0\n"
    );
    for at in 1..=count {
        writeln!(text, "{}if (VALUE > {at}) {{", "  ".repeat(at)).expect("a string");
    }
    writeln!(text, "{}total += 1", "  ".repeat(count + 1)).expect("a string");
    for at in (1..=count).rev() {
        writeln!(text, "{}}}", "  ".repeat(at)).expect("a string");
    }
    text.push_str("  return total\n}\n");
    (text, GIVES.lines().count() + 3, 17)
}

/// A function of `count` parameters.
fn wide_function(count: usize) -> (String, usize, usize) {
    let names: Vec<String> = (1..=count).map(|at| format!("part{at}")).collect();
    let passed: Vec<String> = (1..=count).map(|at| at.to_string()).collect();
    let told: Vec<String> = names
        .iter()
        .map(|name| format!(" * @param {name} A part.\n"))
        .collect();
    let text = format!(
        "/**\n * Adds its parts.\n *\n{} * @returns The sum.\n */\nexport const sum = ({}) => {}\n\n/** The sum of some. */\nexport const TOTAL = sum({})\n",
        told.concat(),
        names.join(", "),
        names.join(" + "),
        passed.join(", ")
    );
    (text, count + 6, 14)
}

/// A file of `count` lines, the lines of what comes before it counted in.
fn long_file(count: usize) -> (String, usize, usize) {
    let head = 2 + usize::from(count > FILE_LINES);
    let mut text = String::new();
    for at in head + 1..count - 1 {
        writeln!(text, "// line {at} of the file").expect("a string");
    }
    text.push_str("/** The last line. */\nexport const VALUE = 1\n");
    (text, count - head, 1)
}

/// A class of `count` members.
fn wide_class(count: usize) -> (String, usize, usize) {
    let mut text = "class Wide {\n".to_owned();
    for at in 1..=count {
        writeln!(text, "  field{at} = {at}").expect("a string");
    }
    // A module that exports a class alone is named by it (SPEC.md §8.3).
    text.push_str("}\n\n/** One of them. */\nexport const wide = new Wide()\n");
    (text, 1, 7)
}

const MEASURES: [Measure; 6] = [
    Measure {
        name: "function-length",
        code: "E140 function-length",
        limit: FUNCTION_LINES,
        module: long_function,
    },
    Measure {
        name: "complexity",
        code: "E141 cyclomatic-complexity",
        limit: COMPLEXITY,
        module: branching_function,
    },
    Measure {
        name: "nesting-depth",
        code: "E142 nesting-depth",
        limit: NESTING,
        module: nested_function,
    },
    Measure {
        name: "parameters",
        code: "E143 parameter-count",
        limit: PARAMETERS,
        module: wide_function,
    },
    Measure {
        name: "file-length",
        code: "E144 file-length",
        limit: FILE_LINES,
        module: long_file,
    },
    Measure {
        name: "class-members",
        code: "E145 class-members",
        limit: CLASS_MEMBERS,
        module: wide_class,
    },
];

/// The fixtures of the limits: path beneath the directory, and text.
fn generated() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for measure in &MEASURES {
        for count in measure.limit - 1..=measure.limit + 1 {
            let (module, line, column) = (measure.module)(count);
            let over = count > measure.limit;
            let directory = if over { &measure.code[..4] } else { "pass" };
            let expect = if over {
                format!("// expect: {} @{}:{column}\n", measure.code, line + 3)
            } else {
                String::new()
            };
            let path = format!("{directory}/{}-{count}.js", measure.name);
            files.insert(path, format!("{expect}{NOTE}{module}"));
        }
    }
    files
}

/// The files beneath `directory`, one level down: path and text.
fn on_disk(directory: &Path) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let entries = |path: &Path| fs::read_dir(path).into_iter().flatten().flatten();
    for group in entries(directory) {
        for file in entries(&group.path()) {
            let path = format!(
                "{}/{}",
                group.file_name().to_string_lossy(),
                file.file_name().to_string_lossy()
            );
            files.insert(path, fs::read_to_string(file.path()).expect("a fixture"));
        }
    }
    files
}

/// Makes the files beneath `directory` exactly `files`.
fn write(directory: &Path, files: &BTreeMap<String, String>) {
    for stale in on_disk(directory)
        .keys()
        .filter(|path| !files.contains_key(*path))
    {
        fs::remove_file(directory.join(stale)).expect("a stale fixture is removed");
    }
    for (path, text) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().expect("a directory")).expect("the directory");
        fs::write(path, text).expect("the fixture");
    }
}

#[test]
fn the_fixtures_of_the_limits_are_the_ones_on_disk() {
    let files = generated();
    let scratch = TempDir::new("us130").expect("a temporary directory");
    scratch.write("pass/stale.js", "").expect("a stale file");
    let update = Mode::from_env() == Mode::Update;
    let targets = [scratch.path().to_path_buf(), fixtures()];
    for target in targets.iter().take(1 + usize::from(update)) {
        write(target, &files);
    }
    assert!(on_disk(scratch.path()) == files, "writing is exact");
    let stored = on_disk(&fixtures());
    let differing: Vec<&String> = files
        .iter()
        .filter(|(path, text)| stored.get(*path) != Some(*text))
        .map(|(path, _)| path)
        .chain(stored.keys().filter(|path| !files.contains_key(*path)))
        .collect();
    assert!(
        differing.is_empty(),
        "the fixtures differ from the limits; regenerate them with SJS_UPDATE_SNAPSHOTS=1: {differing:?}"
    );
}

#[test]
fn each_measure_has_a_fixture_under_at_and_over_its_limit() {
    let files = generated();
    assert_eq!(files.len(), 18, "three for each of six measures");
    let lines = |path: &str| files.get(path).map_or(0, |text| text.lines().count());
    assert_eq!(lines("pass/file-length-599.js"), 599);
    assert_eq!(lines("pass/file-length-600.js"), 600);
    assert_eq!(lines("E144/file-length-601.js"), 601);
    let text = |path: &str| files.get(path).cloned().unwrap_or_default();
    assert!(text("E144/file-length-601.js").starts_with("// expect: E144 file-length @601:1\n"));
    assert!(
        text("E140/function-length-61.js").starts_with("// expect: E140 function-length @9:17\n")
    );
    assert_eq!(
        text("E140/function-length-61.js")
            .matches("total += 1\n")
            .count(),
        59
    );
    assert_eq!(text("pass/complexity-12.js").matches("if (").count(), 11);
    assert_eq!(text("E141/complexity-13.js").matches("if (").count(), 12);
    assert_eq!(text("E142/nesting-depth-5.js").matches("if (").count(), 5);
    assert!(text("E143/parameters-5.js").contains("(part1, part2, part3, part4, part5) =>"));
    assert_eq!(
        text("pass/class-members-20.js").matches("  field").count(),
        20
    );
    assert!(text("E145/class-members-21.js").starts_with("// expect: E145 class-members @4:7\n"));
    assert!(!text("pass/parameters-4.js").contains("expect:"));
}
