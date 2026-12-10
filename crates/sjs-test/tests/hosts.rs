//! STORIES.md US-141 and US-143: the hosts of Node, Deno and Bun and what they say
//! (SPEC.md §10.1, §10.4). These run `node`, `deno` and `bun`, which are to be on
//! the PATH.

use sjs_test::{
    host_of, materialise, parse_line, run_host, run_tests, summary, Event, FileSummary, Kind,
    Runtime, Version, MARKER, RUNTIME,
};
use sjs_testkit::fs::TempDir;
use std::path::{Path, PathBuf};

const SAMPLE: &str = "globalThis.shared = (globalThis.shared ?? 0) + 1\nconsole.log(\"said by a test file\")\n\ndescribe(\"sample\", () => {\n  it(\"adds\", () => {\n    expect(1 + 1).toBe(2)\n    expect(1 + 1)\n      .toBe(3)\n  })\n\n  it.skip(\"waits\", () => {})\n\n  it(\"holds\", async () => {\n    await expect(Promise.resolve([1])).resolves.toEqual([2])\n  })\n\n  it(\"is alone\", () => {\n    expect(globalThis.shared).toBe(1)\n  })\n\n  it(\"throws\", () => {\n    const text = \"no key\"\n    throw new TypeError(text)\n  })\n\n  it(\"hangs\", () => new Promise(() => {}))\n\n  it(\"goes on\", () => {\n    expect([1]).toHaveLength(1)\n  })\n})\n";
const OTHER: &str = "import { ONE } from \"./one.js\"\n\nglobalThis.shared = (globalThis.shared ?? 0) + ONE\n\nit(\"is alone too\", () => {\n  expect(globalThis.shared).toBe(1)\n})\n\nit(\"fails in a module\", () => {\n  expect(ONE).toBe(2)\n})\n";
const SPINS: &str = "it(\"passes first\", () => {})\n\nit(\"spins\", () => {\n  while (true) {}\n})\n\nit(\"is never reached\", () => {})\n";

/// A runtime by the name of its program, wherever the PATH has it.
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

/// Each event as a line: its kind, the name of its file and what it says, but not
/// how long anything took.
fn told(events: &[Event]) -> Vec<String> {
    let short = |file: &String| {
        let name = Path::new(file).file_name().expect("a file name");
        name.to_str().expect("UTF-8").to_owned()
    };
    let line = |event: &Event| match event {
        Event::Start { file, name } => format!("{} start {name}", short(file)),
        Event::Pass { file, name, .. } => format!("{} pass {name}", short(file)),
        Event::Fail {
            file,
            name,
            message,
            line,
            column,
        } => format!("{} fail {name} @{line}:{column} {message}", short(file)),
        Event::Skip { file, name } => format!("{} skip {name}", short(file)),
        Event::Timeout { file, name } => format!("{} timeout {name}", short(file)),
        Event::Done {
            file,
            tests,
            failed,
            error,
        } => format!("{} done {tests} {failed} {error}", short(file)),
        Event::Coverage { file, modules } => format!("{} coverage {}", short(file), modules.len()),
        Event::Output(text) => format!("output {text}"),
    };
    events.iter().map(line).collect()
}

/// The lines of one file among them.
fn of(lines: &[String], file: &str) -> Vec<String> {
    let of_file = lines.iter().filter(|line| line.starts_with(file));
    of_file.cloned().collect()
}

/// A project of test files, and their paths.
fn project(files: &[(&str, &str)]) -> (TempDir, Vec<PathBuf>) {
    let dir = TempDir::new("us141").expect("a temporary directory");
    let written = files.iter().map(|(name, text)| {
        let path = dir.write(name, text).expect("a file");
        std::fs::canonicalize(path).expect("the file")
    });
    let tests: Vec<PathBuf> = written.collect();
    let tests = tests.into_iter().filter(|path| {
        let name = path.to_str().expect("UTF-8");
        name.ends_with(".test.js")
    });
    (dir, tests.collect())
}

#[test]
fn a_file_is_run_test_by_test_the_same_on_every_host() {
    let (dir, files) = project(&[("sample.test.js", SAMPLE)]);
    for kind in Kind::ALL {
        let run = run_tests(&runtime(kind), dir.path(), &files, 300).expect("the runtime runs");
        assert_eq!(
            told(&run.events),
            [
                "output said by a test file",
                "sample.test.js start sample adds",
                "sample.test.js fail sample adds @7:5 expected 2 to be 3",
                "sample.test.js skip sample waits",
                "sample.test.js start sample holds",
                "sample.test.js fail sample holds @14:11 expected [1] to equal [2]",
                "sample.test.js start sample is alone",
                "sample.test.js pass sample is alone",
                "sample.test.js start sample throws",
                "sample.test.js fail sample throws @23:0 no key",
                "sample.test.js start sample hangs",
                "sample.test.js timeout sample hangs",
                "sample.test.js start sample goes on",
                "sample.test.js pass sample goes on",
                "sample.test.js done 7 4 ",
            ],
            "{kind:?}: {}",
            run.stderr
        );
        assert_eq!(
            summary(&run.events),
            [FileSummary {
                file: files[0].to_str().expect("UTF-8").to_owned(),
                passed: 2,
                failed: 4,
                skipped: 1,
                error: None,
                note: None,
            }],
            "{kind:?}"
        );
        assert!(!summary(&run.events)[0].passed());
    }
}

#[test]
fn files_run_apart_on_every_host_and_one_that_fails_does_not_fail_the_others() {
    let (dir, files) = project(&[
        ("sample.test.js", SAMPLE),
        ("other.test.js", OTHER),
        ("one.js", "export const ONE = 1\n"),
        (
            "throws.test.js",
            "const top = 1\nthrow new RangeError(`at the top ${top}`)\n",
        ),
        ("empty.test.js", "export const NOTHING = 0\n"),
        ("spins.test.js", SPINS),
        (
            "passes.test.js",
            "it(\"passes\", () => {\n  expect(1).toBe(1)\n})\n",
        ),
    ]);
    for kind in Kind::ALL {
        let run = run_tests(&runtime(kind), dir.path(), &files, 300).expect("the runtime runs");
        let lines = told(&run.events);
        assert_eq!(
            of(&lines, "other.test.js"),
            [
                "other.test.js start is alone too",
                "other.test.js pass is alone too",
                "other.test.js start fails in a module",
                "other.test.js fail fails in a module @10:3 expected 1 to be 2",
                "other.test.js done 2 1 ",
            ],
            "{kind:?}: a module is its own in each file: {lines:#?} {}",
            run.stderr
        );
        assert!(
            lines.contains(&"sample.test.js pass sample is alone".to_owned()),
            "{kind:?}"
        );
        assert_eq!(
            of(&lines, "throws.test.js"),
            ["throws.test.js done 0 0 at the top 1 (line 2)"],
            "{kind:?}"
        );
        assert_eq!(
            of(&lines, "empty.test.js"),
            ["empty.test.js done 0 0 "],
            "{kind:?}"
        );
        assert_eq!(
            of(&lines, "spins.test.js"),
            [
                "spins.test.js start passes first",
                "spins.test.js pass passes first",
                "spins.test.js start spins",
                "spins.test.js timeout spins",
                "spins.test.js done 2 1 stopped: nothing was heard for 700 ms",
            ],
            "{kind:?}: a worker in a loop is stopped"
        );
        let done = summary(&run.events);
        let by_name = |name: &str| {
            let found = done.iter().find(|file| file.file.ends_with(name));
            found.expect("the file").clone()
        };
        assert_eq!(done.len(), 6, "{kind:?}: every file is done once");
        let passes = by_name("passes.test.js");
        assert_eq!(
            (passes.passed, passes.failed, passes.passed()),
            (1, 0, true)
        );
        let empty = by_name("empty.test.js");
        assert_eq!(empty.note.as_deref(), Some("no tests"));
        assert!(empty.passed(), "a file with no tests passes, with a note");
        let throws = by_name("throws.test.js");
        assert_eq!(throws.error.as_deref(), Some("at the top 1 (line 2)"));
        assert!(!throws.passed() && throws.note.is_none());
        let spins = by_name("spins.test.js");
        assert_eq!((spins.passed, spins.failed, spins.skipped), (1, 1, 0));
        assert!(!spins.passed());
        assert!(!by_name("other.test.js").passed());
    }
}

#[test]
fn a_file_that_leaves_the_process_fails_on_node() {
    let (dir, files) = project(&[("leaves.test.js", "process.exit(0)\n")]);
    let run = run_tests(&runtime(Kind::Node), dir.path(), &files, 300).expect("node runs");
    assert_eq!(
        told(&run.events),
        ["leaves.test.js done 0 0 the file left before its tests were done"]
    );
}

#[test]
fn deno_may_read_the_project_and_nothing_else() {
    let (dir, files) = project(&[
        (
            "in/reads.test.js",
            "it(\"reads the project\", () => {\n  expect(Deno.readTextFileSync(new URL(\"./note.txt\", import.meta.url))).toBe(\"here\")\n})\n\nit(\"reads nothing outside it\", () => {\n  expect(() => Deno.readTextFileSync(new URL(\"../out/note.txt\", import.meta.url))).toThrow(\"read access\")\n})\n\nit(\"asks for nothing else\", () => {\n  expect(() => Deno.env.get(\"HOME\")).toThrow(\"env access\")\n})\n",
        ),
        ("in/note.txt", "here"),
        ("out/note.txt", "there"),
    ]);
    let root = dir.path().join("in");
    let run = run_tests(&runtime(Kind::Deno), &root, &files, 300).expect("deno runs");
    assert_eq!(
        told(&run.events),
        [
            "reads.test.js start reads the project",
            "reads.test.js pass reads the project",
            "reads.test.js start reads nothing outside it",
            "reads.test.js pass reads nothing outside it",
            "reads.test.js start asks for nothing else",
            "reads.test.js pass asks for nothing else",
            "reads.test.js done 3 0 ",
        ],
        "{}",
        run.stderr
    );
}

#[test]
fn the_matcher_module_passes_its_own_tests_on_every_host() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let root = std::fs::canonicalize(root).expect("the runtime");
    let names = ["equal", "matchers", "registry", "show"];
    let files = names.map(|name| root.join(format!("{name}.test.js")));
    for kind in Kind::ALL {
        let run = run_tests(&runtime(kind), &root, &files, 5000).expect("the runtime runs");
        let done = summary(&run.events);
        assert_eq!(done.len(), 4, "{kind:?}: {}", run.stderr);
        for file in &done {
            assert!(
                file.passed() && file.skipped == 0,
                "{kind:?}: {file:?}: {:#?}",
                told(&run.events)
            );
        }
        assert_eq!(
            done.iter().map(|file| file.passed).sum::<usize>(),
            38,
            "{kind:?}"
        );
    }
}

#[test]
fn the_runtime_is_built_in_as_it_is_in_the_repository() {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let mut modules: Vec<String> = std::fs::read_dir(&runtime)
        .expect("the runtime")
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.to_str().expect("UTF-8").to_owned())
        .filter(|name| !name.ends_with(".test.js"))
        .collect();
    modules.sort();
    let built: Vec<&str> = RUNTIME.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        built, modules,
        "every module of `runtime/` is built in, by name"
    );
    let dir = TempDir::new("us141").expect("a temporary directory");
    materialise(&dir.path().join("deep/er")).expect("written");
    for (name, text) in RUNTIME {
        let on_disk = std::fs::read_to_string(runtime.join(name)).expect("a module");
        assert_eq!(text, on_disk, "{name}");
        let written = std::fs::read_to_string(dir.path().join("deep/er").join(name));
        assert_eq!(written.expect("written"), on_disk, "{name}");
    }
    assert_eq!(
        Kind::ALL.map(host_of),
        ["host-node.js", "host-deno.js", "host-bun.js"]
    );
    for host in Kind::ALL.map(host_of) {
        assert!(built.contains(&host), "{host}");
    }
}

#[test]
fn what_cannot_be_written_or_run_is_an_error() {
    let dir = TempDir::new("us141").expect("a temporary directory");
    let file = dir.write("taken", "a file").expect("a file");
    assert!(
        materialise(&file.join("under")).is_err(),
        "a file is no directory"
    );
    std::fs::create_dir_all(dir.path().join("half/matchers.js")).expect("in the way");
    assert!(
        materialise(&dir.path().join("half")).is_err(),
        "a directory is no file"
    );
    let hosts = dir.path().join("whole");
    materialise(&hosts).expect("written");
    let gone = Runtime {
        path: PathBuf::from("no-such-runtime-as-this"),
        ..runtime(Kind::Node)
    };
    assert!(run_host(&gone, &hosts, dir.path(), &[], 100).is_err());
    assert!(run_tests(&gone, dir.path(), &[], 100).is_err());
    for kind in Kind::ALL {
        let nothing = run_host(&runtime(kind), &hosts, dir.path(), &[], 100).expect("it runs");
        assert_eq!(
            (nothing.events, nothing.stderr.as_str()),
            (Vec::new(), ""),
            "{kind:?}: no file is no event"
        );
    }
    let nowhere = dir.path().join("no-such-directory");
    let broken = run_host(&runtime(Kind::Node), &nowhere, dir.path(), &[], 100).expect("node");
    assert!(broken.events.is_empty() && broken.stderr.contains("host-node.js"));
}

#[test]
fn a_line_is_an_event_of_the_protocol_or_what_a_test_printed() {
    let line = |json: &str| parse_line(&format!("{MARKER}{json}"));
    let (file, name) = ("a.test.js".to_owned(), "adds \"up\"".to_owned());
    assert_eq!(
        line("{\"event\":\"start\",\"name\":\"adds \\\"up\\\"\",\"file\":\"a.test.js\"}"),
        Event::Start {
            file: file.clone(),
            name: name.clone()
        }
    );
    assert_eq!(
        line("{\"event\":\"pass\",\"name\":\"adds \\\"up\\\"\",\"duration\":12,\"file\":\"a.test.js\"}"),
        Event::Pass {
            file: file.clone(),
            name: name.clone(),
            duration_ms: 12
        }
    );
    assert_eq!(
        line("{\"event\":\"fail\",\"name\":\"x\",\"message\":\"expected 1 to be 2\",\"line\":3,\"column\":5,\"file\":\"a.test.js\"}"),
        Event::Fail {
            file: file.clone(),
            name: "x".to_owned(),
            message: "expected 1 to be 2".to_owned(),
            line: 3,
            column: 5
        }
    );
    assert_eq!(
        line("{\"event\":\"skip\",\"name\":\"x\",\"file\":\"a.test.js\"}"),
        Event::Skip {
            file: file.clone(),
            name: "x".to_owned()
        }
    );
    assert_eq!(
        line("{\"event\":\"timeout\",\"name\":\"x\",\"file\":\"a.test.js\"}"),
        Event::Timeout {
            file: file.clone(),
            name: "x".to_owned()
        }
    );
    assert_eq!(
        line("{\"event\":\"done\",\"tests\":4,\"failed\":1,\"error\":\"left\",\"file\":\"a.test.js\"}"),
        Event::Done {
            file: file.clone(),
            tests: 4,
            failed: 1,
            error: "left".to_owned()
        }
    );
    assert_eq!(
        line("{\"event\":\"pass\",\"name\":7,\"duration\":\"long\"}"),
        Event::Pass {
            file: String::new(),
            name: String::new(),
            duration_ms: 0
        },
        "what is missing or of another kind is empty"
    );
    for printed in [
        "said by a test".to_owned(),
        String::new(),
        "{\"event\":\"pass\"}".to_owned(),
        format!("{MARKER}not JSON"),
        format!("{MARKER}{{\"event\":\"dance\"}}"),
        format!("{MARKER}{{\"name\":\"x\"}}"),
        format!(" {MARKER}{{\"event\":\"skip\"}}"),
    ] {
        assert_eq!(parse_line(&printed), Event::Output(printed.clone()));
    }
    assert_eq!(MARKER, "\u{1e}sjs ");
    assert_eq!(
        summary(&[Event::Output("x".to_owned()), Event::Skip { file, name }]),
        Vec::new(),
        "a file that is not done has no summary"
    );
}
