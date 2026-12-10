//! STORIES.md US-145: coverage instrumentation (SPEC.md §10.5). The copies run on
//! `node`, `deno` and `bun`, which are to be on the PATH.

use sjs_diag::SourceFile;
use sjs_test::{
    counts, coverage, instrument, parse_line, run_tests, write_copy, Counter, CounterKind, Event,
    Instrumented, Kind, ModuleCoverage, Ratio, Runtime, Version, MARKER,
};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot;
use std::path::{Path, PathBuf};

/// A module whose statements, branches and functions are counted by hand below.
const COUNTED: &str = "export const pick = (value) => (value > 0 ? \"up\" : \"down\")\n\nexport function grade(score) {\n  if (score > 90) {\n    return \"a\"\n  } else if (score > 50) {\n    return \"b\"\n  }\n  return score?.missing ?? \"c\"\n}\n\nexport function* count(to) {\n  for (let at = 0; at < to; at += 1) {\n    yield at\n  }\n}\n\nexport class Box {\n  size = 1\n\n  static made = 0\n\n  grow(by) {\n    switch (by) {\n      case 1: {\n        this.size += 1\n        break\n      }\n      default: {\n        this.size += by\n      }\n    }\n    return this.size > 2 && by > 0\n  }\n}\n\nexport const never = () => {\n  while (false) {\n    pick(0)\n  }\n}\n";
const COUNTED_TEST: &str = "import { Box, count, grade, pick } from \"./counted.js\"\n\nit(\"picks\", () => {\n  expect(pick(1)).toBe(\"up\")\n})\n\nit(\"grades\", () => {\n  expect(grade(95)).toBe(\"a\")\n  expect(grade(60)).toBe(\"b\")\n})\n\nit(\"counts\", () => {\n  expect([...count(2)]).toEqual([0, 1])\n})\n\nit(\"grows\", () => {\n  expect(new Box().grow(1)).toBe(false)\n})\n";
const FULL: &str = "export const double = (value) => value * 2\n\nexport const READY = await Promise.resolve(double(2))\n";
const NONE: &str = "export function unused(value) {\n  if (value) {\n    return value?.key\n  }\n  return [value].map((each) => each ?? 0)\n}\n";
const OTHER_TEST: &str = "import { double, READY } from \"./deep/full.js\"\nimport { unused } from \"./none.js\"\n\ndescribe(\"the rest\", () => {\n  it(\"awaits at the top\", () => {\n    expect(READY).toBe(4)\n    expect(typeof unused).toBe(\"function\")\n  })\n\n  it(\"fails where it says\", () => {\n    expect(double(2))\n      .toBe(5)\n  })\n\n  it(\"throws in a module\", () => {\n    double(1n)\n  })\n})\n";

fn runtime(kind: Kind) -> Runtime {
    Runtime {
        kind,
        path: PathBuf::from(kind.name()),
        version: Version {
            major: 0,
            minor: 0,
            patch: 0,
        },
    }
}

/// A module, instrumented under its name.
fn counting(name: &str, text: &str) -> Instrumented {
    let source = SourceFile::new(name, text.as_bytes().to_vec()).expect("a source");
    let (tree, found) = sjs_syntax::parse(&source);
    assert!(!found.has_errors(), "{name} is in the grammar");
    instrument(&source, &tree, name)
}

const PROJECT: [(&str, &str); 5] = [
    ("counted.js", COUNTED),
    ("counted.test.js", COUNTED_TEST),
    ("deep/full.js", FULL),
    ("none.js", NONE),
    ("other.test.js", OTHER_TEST),
];

/// The project in a directory: as it is, or with its modules instrumented.
fn project(counted: bool) -> (TempDir, Vec<PathBuf>) {
    let dir = TempDir::new("us145").expect("a temporary directory");
    let files = PROJECT.map(|(name, text)| {
        let copy = !counted || name.ends_with(".test.js");
        let text = if copy {
            text.to_owned()
        } else {
            counting(name, text).text
        };
        (name.to_owned(), text)
    });
    let root = std::fs::canonicalize(dir.path()).expect("the project");
    write_copy(&root, &files).expect("written");
    let tests = ["counted.test.js", "other.test.js"].map(|name| root.join(name));
    (dir, tests.to_vec())
}

/// What a run said but for how long anything took and what was counted: each
/// event of a file under the name of the file.
fn told(events: &[Event], root: &Path) -> Vec<String> {
    let root = format!(
        "{}/",
        std::fs::canonicalize(root).expect("the root").display()
    );
    let mut lines: Vec<String> = events
        .iter()
        .filter(|event| !matches!(event, Event::Coverage { .. }))
        .map(|event| match event {
            Event::Pass { file, name, .. } => format!("{file} pass {name}"),
            other => format!("{other:?}"),
        })
        .map(|line| line.replace(&root, ""))
        .collect();
    lines.sort();
    lines
}

#[test]
fn the_instrumented_copy_gives_the_results_of_the_module_on_every_host() {
    let (plain, plain_tests) = project(false);
    let (copy, copy_tests) = project(true);
    for kind in Kind::ALL {
        let before = run_tests(&runtime(kind), plain.path(), &plain_tests, 300).expect("it runs");
        let after = run_tests(&runtime(kind), copy.path(), &copy_tests, 300).expect("it runs");
        let lines = told(&before.events, plain.path());
        assert_eq!(
            lines,
            told(&after.events, copy.path()),
            "{kind:?}: {}",
            after.stderr
        );
        assert_eq!(lines.len(), 16, "{kind:?}: {lines:#?}");
        assert!(
            lines.contains(
                &"Fail { file: \"other.test.js\", name: \"the rest fails where it says\", message: \"expected 4 to be 5\", line: 11, column: 5 }"
                    .to_owned()
            ),
            "{kind:?}: a failure is where it was: {lines:#?}"
        );
        assert_eq!(
            counts(&before.events).len(),
            0,
            "nothing counts in the modules as they are"
        );
        let counted = counts(&after.events);
        let names: Vec<&String> = counted.keys().collect();
        assert_eq!(names, ["counted.js", "deep/full.js", "none.js"], "{kind:?}");
    }
}

/// How much of a module of the project ran when its tests ran on Node.
fn measured(name: &str, text: &str) -> ModuleCoverage {
    let (copy, tests) = project(true);
    let run = run_tests(&runtime(Kind::Node), copy.path(), &tests, 300).expect("node runs");
    let counted = counts(&run.events);
    let module = counted.get(name).expect("the module was loaded");
    coverage(&counting(name, text).counters, module)
}

#[test]
fn what_is_counted_is_what_a_hand_count_gives() {
    let counted = measured("counted.js", COUNTED);
    // By hand: 18 statements (a function declared is none), of which line 9 (neither
    // grade reaches it), line 30 (the default), and lines 38 and 39 (never called)
    // did not run.
    assert_eq!(
        counted.statements,
        Ratio {
            covered: 14,
            total: 18
        }
    );
    assert_eq!(
        counted.lines,
        Ratio {
            covered: 14,
            total: 18
        }
    );
    assert_eq!(counted.uncovered_lines, [9, 30, 38, 39]);
    // pick, grade, count, grow and never: never was not called.
    assert_eq!(
        counted.functions,
        Ratio {
            covered: 4,
            total: 5
        }
    );
    // `?:` 2 (1 ran); the first `if` 2 (2); the `else if` 2 (1: it was never
    // false); `?.` 2 and `??` 2 (0); the loop 1 (1); the cases 2 (1); `&&` 2 (1:
    // its left was false); the `while` 1 (0).
    assert_eq!(
        counted.branches,
        Ratio {
            covered: 7,
            total: 16
        }
    );
    let places: Vec<(u32, u32)> = counted
        .uncovered_branches
        .iter()
        .map(|span| (span.start.line, span.start.column))
        .collect();
    assert_eq!(
        places,
        [
            (1, 52),
            (8, 4),
            (9, 10),
            (9, 28),
            (9, 10),
            (9, 10),
            (29, 16),
            (33, 29),
            (38, 17)
        ],
        "where a branch never went"
    );
    assert_eq!(
        counted.statements.percent().to_string(),
        "77.77777777777777"
    );
    assert_eq!(counted.branches.percent().to_string(), "43.75");
    assert_eq!(counted.functions.percent().to_string(), "80");
}

#[test]
fn a_module_that_ran_whole_is_a_hundred_and_one_that_never_ran_is_none() {
    let full = measured("deep/full.js", FULL);
    assert_eq!(
        (full.statements, full.functions, full.branches, full.lines),
        (
            Ratio {
                covered: 2,
                total: 2
            },
            Ratio {
                covered: 1,
                total: 1
            },
            Ratio {
                covered: 0,
                total: 0
            },
            Ratio {
                covered: 2,
                total: 2
            }
        ),
        "a module that awaits at its top"
    );
    assert_eq!(
        [
            full.statements.percent(),
            full.branches.percent(),
            full.functions.percent()
        ],
        [100.0, 100.0, 100.0],
        "nothing to run is all of it"
    );
    assert_eq!(
        (full.uncovered_lines, full.uncovered_branches),
        (Vec::new(), Vec::new())
    );
    let none = measured("none.js", NONE);
    assert_eq!(
        (none.statements, none.functions, none.branches, none.lines),
        (
            Ratio {
                covered: 0,
                total: 3
            },
            Ratio {
                covered: 0,
                total: 2
            },
            Ratio {
                covered: 0,
                total: 6
            },
            Ratio {
                covered: 0,
                total: 3
            }
        )
    );
    assert_eq!(none.statements.percent().to_string(), "0");
    assert_eq!(none.uncovered_lines, [2, 3, 5]);
    let unloaded = coverage(&counting("none.js", NONE).counters, &[]);
    assert_eq!(unloaded, none, "a module no test loaded has run nothing");
}

#[test]
fn the_copy_counts_within_the_lines_of_the_module() {
    let text = "import { a } from \"./a.js\"\n\nexport { a }\n\nexport const pick = (value) => value ?? a\n\nexport function grade(score) {\n  if (score > 1) {\n    return 1\n  } else if (score < 0 && score !== 2 && a) {\n    return 2\n  } else {\n    score.x?.()\n  }\n  ;\n  {\n    a?.()\n  }\n  return score?.y ?? (score ? 1 : a?.[0].z)\n}\n\nclass Shape {\n  name = \"s\"\n\n  bare\n\n  static {\n    Shape.made = 1\n  }\n\n  get size() {\n    return 1\n  }\n\n  async *each() {\n    for (const part of [1]) {\n      yield part\n    }\n    while (a) {\n      break\n    }\n    try {\n      a()\n    } catch {\n      a()\n    }\n  }\n}\n\nexport const made = () => ({ shape: new Shape() })\n";
    let copy = counting("src/a \"b\".js", text);
    snapshot!("instrumented.js", &copy.text);
    assert_eq!(
        copy.text.lines().count(),
        text.lines().count(),
        "line for line"
    );
    assert!(
        copy.text.starts_with(
            "const $c=((globalThis.$sjs??={})[\"src/a \\\"b\\\".js\"]??=new Array(47).fill(0));const $n=(i,v)=>{$c[v==null?i:i+1]++;return v};import { a } from \"./a.js\"\n\nexport { a }\n\n$c[0]++;export const pick = (value) => ($c[3]++,($c[4]++,value) ?? ($c[5]++,a))\n\nexport function grade(score) {$c[6]++;\n  $c[7]++;if (score > 1) {$c[10]++;\n    $c[12]++;return 1\n  } else {$c[11]++;if (($c[16]++,score < 0) && ($c[17]++,score !== 2) && ($c[15]++,a)) {$c[13]++;\n    $c[18]++;return 2\n  } else {$c[14]++;\n    $c[19]++;score.x?.()\n  }}\n  ;\n  $c[8]++;{\n    $c[20]++;$n(21,a)?.()\n  }\n  $c[9]++;return ($c[23]++,$n(25,score)?.y) ?? ($c[24]++,(score ? ($c[27]++,1) : ($c[28]++,$n(29,a)?.[0].z)))\n}\n"
        ),
        "an `else if` is put in a block, each operand of a chain is counted once, and a call read off an object is left alone: {}",
        copy.text
    );
    assert!(
        copy.text.contains(
            "  name = ($c[31]++,\"s\")\n\n  bare\n\n  static {$c[32]++;\n    $c[33]++;Shape.made = 1\n  }\n\n  get size() {$c[34]++;\n    $c[35]++;return 1\n  }\n\n  async *each() {$c[36]++;\n    $c[37]++;for (const part of [1]) {$c[40]++;\n      $c[41]++;yield part\n    }\n    $c[38]++;while (a) {$c[42]++;\n"
        ),
        "the initializer of a field, a static block, an accessor, a generator and its loops: {}",
        copy.text
    );
    assert!(
        copy.text
            .ends_with("$c[2]++;export const made = () => ($c[46]++,({ shape: new Shape() }))\n"),
        "{}",
        copy.text
    );
    let kinds = |kind: CounterKind| copy.counters.iter().filter(|c| c.kind == kind).count();
    assert_eq!(
        [
            kinds(CounterKind::Statement),
            kinds(CounterKind::Branch),
            kinds(CounterKind::Function)
        ],
        [20, 21, 6]
    );
    let first: Vec<(CounterKind, u32, u32, u32)> = copy.counters[..5]
        .iter()
        .map(|c| {
            (
                c.kind,
                c.span.start.line,
                c.span.start.column,
                c.span.end.column,
            )
        })
        .collect();
    assert_eq!(
        first,
        [
            (CounterKind::Statement, 5, 1, 42),
            (CounterKind::Statement, 22, 1, 2),
            (CounterKind::Statement, 50, 1, 51),
            (CounterKind::Function, 5, 21, 42),
            (CounterKind::Branch, 5, 32, 37),
        ]
    );
    let empty = counting("empty.js", "");
    assert_eq!(
        (empty.text.as_str(), empty.counters.len()),
        (
            "const $c=((globalThis.$sjs??={})[\"empty.js\"]??=new Array(0).fill(0));const $n=(i,v)=>{$c[v==null?i:i+1]++;return v};",
            0
        )
    );
}

#[test]
fn counts_of_the_test_files_are_added_up() {
    let coverage = |file: &str, modules: &[(&str, &[u64])]| Event::Coverage {
        file: file.to_owned(),
        modules: modules
            .iter()
            .map(|(name, counted)| ((*name).to_owned(), counted.to_vec()))
            .collect(),
    };
    let events = [
        coverage("a.test.js", &[("m.js", &[1, 0, 2]), ("n.js", &[5])]),
        Event::Output("x".to_owned()),
        coverage("b.test.js", &[("m.js", &[0, 3, 4, 7])]),
        coverage("c.test.js", &[("m.js", &[1])]),
    ];
    let all = counts(&events);
    let listed: Vec<(&str, &[u64])> = all
        .iter()
        .map(|(name, counted)| (name.as_str(), counted.as_slice()))
        .collect();
    assert_eq!(listed, [("m.js", &[2, 3, 6, 7][..]), ("n.js", &[5][..])]);
    let files = sjs_test::results(&events, Path::new("/project"));
    let named: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    assert_eq!(
        named,
        ["a.test.js", "b.test.js", "c.test.js"],
        "a file that counted is a file of the run"
    );
    let statement = |line: u32| {
        let source = SourceFile::new("x.js", vec![b'\n'; 9]).expect("a source");
        let start = usize::try_from(line).expect("a line") - 1;
        Counter {
            kind: CounterKind::Statement,
            span: source.span(start, start).expect("a span"),
        }
    };
    let two_on_a_line = [statement(1), statement(1), statement(2), statement(3)];
    let measured = sjs_test::coverage(&two_on_a_line, &[0, 4, 0]);
    assert_eq!(
        measured.statements,
        Ratio {
            covered: 1,
            total: 4
        }
    );
    assert_eq!(
        (measured.lines, measured.uncovered_lines),
        (
            Ratio {
                covered: 1,
                total: 3
            },
            vec![2, 3]
        ),
        "a line ran when a statement on it did"
    );
    assert_eq!(
        Ratio {
            covered: 1,
            total: 3
        }
        .percent()
        .to_string(),
        "33.333333333333336"
    );
    assert_eq!(
        Ratio {
            covered: 0,
            total: 0
        }
        .percent()
        .to_string(),
        "100"
    );
}

#[test]
fn the_host_tells_what_was_counted_in_a_line_of_the_protocol() {
    let line = format!(
        "{MARKER}{{\"event\":\"coverage\",\"modules\":{{\"src/a.js\":[1,0,12],\"b.js\":[],\"odd.js\":[-1,\"x\",2],\"no.js\":7}},\"file\":\"a.test.js\"}}"
    );
    assert_eq!(
        parse_line(&line),
        Event::Coverage {
            file: "a.test.js".to_owned(),
            modules: vec![
                ("src/a.js".to_owned(), vec![1, 0, 12]),
                ("b.js".to_owned(), Vec::new()),
                ("odd.js".to_owned(), vec![0, 0, 2]),
                ("no.js".to_owned(), Vec::new()),
            ]
        }
    );
    for bare in [
        "{\"event\":\"coverage\"}",
        "{\"event\":\"coverage\",\"modules\":[1]}",
    ] {
        assert_eq!(
            parse_line(&format!("{MARKER}{bare}")),
            Event::Coverage {
                file: String::new(),
                modules: Vec::new()
            }
        );
    }
}

#[test]
fn a_copy_is_written_with_its_directories_or_not_at_all() {
    let dir = TempDir::new("us145").expect("a temporary directory");
    let file = |name: &str| (name.to_owned(), format!("// {name}\n"));
    write_copy(dir.path(), &[file("a.js"), file("deep/er/b.js")]).expect("written");
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).expect("a file");
    assert_eq!(
        (read("a.js"), read("deep/er/b.js")),
        ("// a.js\n".to_owned(), "// deep/er/b.js\n".to_owned())
    );
    assert!(
        write_copy(dir.path(), &[file("a.js/under.js")]).is_err(),
        "a file is no directory"
    );
    assert!(
        write_copy(dir.path(), &[file("deep")]).is_err(),
        "a directory is no file"
    );
    write_copy(dir.path(), &[]).expect("nothing to write");
}

/// A module as it is copied, whatever the parser says of it.
fn copied(text: &str) -> String {
    let source = SourceFile::new("m.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = sjs_syntax::parse(&source);
    let copy = instrument(&source, &tree, "m.js").text;
    let prelude = copy.find("return v};").expect("the prelude") + "return v};".len();
    copy[prelude..].to_owned()
}

#[test]
fn what_ends_at_a_byte_is_closed_before_what_begins_there() {
    assert_eq!(
        copied("if (a) {\n  b()\n}c()\n"),
        "$c[0]++;if (a) {$c[2]++;\n  $c[4]++;b()\n} else {$c[3]++}$c[1]++;c()\n",
        "an `else` that is written in ends the `if` before the next statement is counted"
    );
    assert_eq!(
        copied("const f = (a) => (a ? 1 : a || 2)\n"),
        "$c[0]++;const f = (a) => ($c[1]++,(a ? ($c[2]++,1) : ($c[3]++,($c[4]++,a) || ($c[5]++,2))))\n",
        "the last to begin is the first to end"
    );
    assert_eq!(
        copied("if (a) {\n} else if (b) {\n}\n"),
        "$c[0]++;if (a) {$c[1]++;\n} else {$c[2]++;if (b) {$c[3]++;\n} else {$c[4]++}}\n"
    );
}

#[test]
fn a_question_dot_is_counted_on_what_is_before_it() {
    assert_eq!(copied("a?.b\n"), "$c[0]++;$n(1,a)?.b\n");
    assert_eq!(copied("(a)?.b\n"), "$c[0]++;$n(1,(a))?.b\n");
    assert_eq!(copied("a.b?.c\n"), "$c[0]++;$n(1,a.b)?.c\n");
    assert_eq!(copied("a()?.[0]\n"), "$c[0]++;$n(1,a())?.[0]\n");
    assert_eq!(copied("a?.()\n"), "$c[0]++;$n(1,a)?.()\n");
    assert_eq!(copied("a()?.()\n"), "$c[0]++;$n(1,a())?.()\n");
    assert_eq!(copied("(a.b)?.()\n"), "$c[0]++;$n(1,(a.b))?.()\n");
    assert_eq!(
        copied("a.b?.()\n"),
        "$c[0]++;a.b?.()\n",
        "the call is made on `a`"
    );
    assert_eq!(
        copied("a[0]?.()\n"),
        "$c[0]++;a[0]?.()\n",
        "and here on `a` too"
    );
    assert_eq!(copied("a.b\n"), "$c[0]++;a.b\n");
    assert_eq!(copied("a[0]\na()\n"), "$c[0]++;a[0]\n$c[1]++;a()\n");
    assert_eq!(copied("a?.b?.c\n"), "$c[0]++;$n(1,$n(3,a)?.b)?.c\n");
}

#[test]
fn a_module_the_grammar_rejects_is_copied_with_what_can_be_counted() {
    assert_eq!(copied("if (a) b()\n"), "$c[0]++;if (a) b()\n");
    assert_eq!(copied("while (a) b()\n"), "$c[0]++;while (a) b()\n");
    assert_eq!(copied("function f()\n"), "function f()\n");
    assert_eq!(copied("const g = () =>"), "$c[0]++;const g = () =>");
    assert_eq!(copied("class A { m() }\n"), "$c[0]++;class A { m() }\n");
    assert_eq!(copied("class A { x = }\n"), "$c[0]++;class A { x = }\n");
}
