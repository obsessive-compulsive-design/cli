//! STORIES.md US-148: `sjs test` (SPEC.md §10, §13.5). The tests run on the runtime
//! found on the PATH of this process: `node`, `deno` or `bun`.

// Some of these tests are of file modes and links that Unix alone has: what only
// they use is unused elsewhere.
#![cfg_attr(not(unix), allow(unused_imports, dead_code))]

use sjs_cli::{run_in_env, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK, EXIT_USAGE};
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;
use std::io::Write;

const INDEX: &str = "/**\n * One more than a number.\n *\n * @param value The number.\n * @returns The next.\n * @example\n * ```js\n * expect(next(1)).toBe(2)\n * ```\n */\nexport const next = (value) => (value > 100 ? value : value + 1)\n";
const PASSING: &str = "import { next } from \"./index.js\"\n\ndescribe(\n  \"next\",\n  () => {\n    it(\n      \"adds one\",\n      () => {\n        expect(next(1)).toBe(2)\n      },\n    )\n  },\n)\n";
const FAILING: &str = "import { next } from \"./index.js\"\n\nit(\n  \"is wrong on purpose\",\n  () => {\n    expect(next(2)).toBe(4)\n  },\n)\n";

/// A project: `src/index.js`, a test file that passes, and the files given.
fn project(others: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new("us148").expect("a temporary directory");
    dir.write("src/index.js", INDEX).expect("the root");
    dir.write("src/index.test.js", PASSING)
        .expect("a test file");
    for (name, text) in others {
        dir.write(name, text).expect("a file");
    }
    dir
}

/// The environment of a run: the PATH of this process, a fixed time, and what is
/// given, which comes first.
fn vars(others: &[(&str, &str)]) -> Vec<(String, String)> {
    let path = std::env::var("PATH").expect("a PATH");
    let mut vars: Vec<(String, String)> = others
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    vars.push(("PATH".to_owned(), path));
    vars.push(("SOURCE_DATE_EPOCH".to_owned(), "1796889600".to_owned()));
    vars
}

/// The exit code of `sjs` with these arguments in the project, and what it printed,
/// the version of the runtime left out.
fn sjs_with(dir: &TempDir, list: &[&str], vars: &[(String, String)]) -> (u8, String, String) {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in_env(args, dir.path(), vars, &mut out, &mut err);
    let text = |bytes: Vec<u8>| {
        let text = String::from_utf8(bytes).expect("UTF-8");
        let mut lines: Vec<String> = Vec::new();
        for line in text.lines() {
            let named = ["node ", "deno ", "bun "]
                .iter()
                .find_map(|name| line.rfind(name));
            let runtime = named.filter(|_| line.contains("runtime") || line.contains("failed; "));
            lines.push(runtime.map_or(line.to_owned(), |at| format!("{}RUNTIME", &line[..at])));
        }
        lines.join("\n")
    };
    (code, text(out), text(err))
}

fn sjs(dir: &TempDir, list: &[&str]) -> (u8, String, String) {
    sjs_with(dir, list, &vars(&[]))
}

const SUMMARY: &str = "# src/index.js: lines 100.00% (1/1), branches 50.00% (1/2), functions 100.00% (1/1)\n# all files: lines 100.00% (1/1), branches 50.00% (1/2), functions 100.00% (1/1)";

#[test]
fn the_tests_and_the_examples_run_and_what_ran_is_counted() {
    let dir = project(&[]);
    let (code, out, err) = sjs(&dir, &["test"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (
            EXIT_OK,
            format!("TAP version 14\nok 1 - src/index.examples.test.js: next example 1\nok 2 - src/index.test.js: next adds one\n1..2\n# tests: 2, passed: 2, failed: 0, skipped: 0\n# files: 2, failed: 0\n# runtime: RUNTIME\n{SUMMARY}").as_str(),
            ""
        )
    );
    let read = |path: &str| std::fs::read_to_string(dir.path().join(path)).expect("a file");
    assert!(read("coverage/index.html").contains("<td>50.00% (1/2)</td>"));
    assert!(read("coverage/coverage.json").contains("\"file\": \"src/index.js\""));
    assert!(read("coverage/src/index.js.html").contains("<mark>value</mark> : value + 1"));
    assert_eq!(read("src/index.js"), INDEX, "the sources are as they were");
    let reads = "import data from \"./data.json\" with { type: \"json\" }\n\nit(\n  \"reads what is beside it\",\n  () => {\n    expect(data).toEqual({ a: [1] })\n  },\n)\n";
    let with_data = project(&[
        ("src/data.test.js", reads),
        ("src/data.json", "{ \"a\": [1] }\n"),
    ]);
    let (code, told, _) = sjs(&with_data, &["test", "--no-coverage"]);
    assert_eq!(
        code, EXIT_OK,
        "what is no script is copied as it is: {told}"
    );
    assert!(
        told.contains("ok 1 - src/data.test.js: reads what is beside it"),
        "{told}"
    );
    assert!(
        !dir.path().join("src/index.examples.test.js").exists(),
        "and nothing is beside them"
    );
    let (code, elsewhere, _) = sjs(&dir, &["test", "--out", "reports/cov"]);
    assert_eq!(
        (code, elsewhere),
        (EXIT_OK, out),
        "`--out` names where the report goes"
    );
    assert!(dir.path().join("reports/cov/src/index.js.html").exists());
}

#[test]
fn the_exit_code_is_the_files_that_failed() {
    let dir = project(&[
        ("src/wrong.test.js", FAILING),
        ("src/worse.test.js", FAILING),
    ]);
    let (code, out, err) = sjs(&dir, &["test", "--no-coverage"]);
    assert_eq!((code, err.as_str()), (2, ""), "{out}");
    assert!(
        out.contains("not ok 4 - src/wrong.test.js: is wrong on purpose\n  ---\n  message: \"expected 3 to be 4\"\n  at: \"src/wrong.test.js:6:5\"\n  ..."),
        "a failure is where its `expect` is in the source: {out}"
    );
    assert!(out.ends_with("# tests: 4, passed: 2, failed: 2, skipped: 0\n# files: 4, failed: 2\n# runtime: RUNTIME"), "{out}");
    assert!(
        !dir.path().join("coverage").exists(),
        "`--no-coverage` counts nothing"
    );
}

#[test]
fn an_e_code_anywhere_ends_the_run_before_any_test() {
    let broken = "import { next } from \"./index.js\"\n\nit(\n  \"adds a text\",\n  () => {\n    expect(next(\"1\")).toBe(2)\n  },\n)\n";
    let dir = project(&[("src/broken.test.js", broken)]);
    let (code, out, err) = sjs(&dir, &["test"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""), "{out}");
    assert!(
        out.contains("src/index.js:11:") || out.contains("src/broken.test.js:"),
        "{out}"
    );
    assert!(
        out.contains(" E1") && !out.contains("TAP version"),
        "the program is checked as one: {out}"
    );
    assert!(!dir.path().join("coverage").exists(), "nothing ran");
    let uncompiled = INDEX.replace("expect(next(1)).toBe(2)", "expect(next(1).toBe(2)");
    let dir = project(&[("src/index.js", uncompiled.as_str())]);
    let (code, out, _) = sjs(&dir, &["test"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(
        out.contains("this example does not compile") && !out.contains("TAP version"),
        "{out}"
    );
}

#[test]
fn ci_holds_to_the_rules_for_tests_and_to_the_thresholds() {
    let dir = project(&[]);
    let plain = sjs(&dir, &["test"]);
    assert_eq!(
        sjs(&dir, &["test", "--ci"]),
        plain,
        "with nothing skipped or focused it changes nothing"
    );
    let asked = [
        "test",
        "--coverage-branches",
        "51",
        "--coverage-lines",
        "100",
    ];
    assert_eq!(
        sjs(&dir, &asked),
        plain,
        "a threshold is held to under `--ci` only"
    );
    let (code, out, _) = sjs(
        &dir,
        &[
            "test",
            "--ci",
            "--coverage-branches",
            "51",
            "--coverage-lines",
            "100",
        ],
    );
    assert_eq!(
        code, 1,
        "a module below its threshold is a file that failed: {out}"
    );
    assert!(
        out.ends_with(&format!(
            "{SUMMARY}\n# below its threshold: src/index.js: branches 50.00% (1/2) is below 51%"
        )),
        "{out}"
    );
    let (code, out, _) = sjs(
        &dir,
        &[
            "test",
            "--ci",
            "--coverage-branches",
            "50",
            "--coverage-lines",
            "100",
        ],
    );
    assert_eq!(
        (code, out),
        (EXIT_OK, plain.1.clone()),
        "just enough is enough"
    );
    let (code, out, _) = sjs(
        &dir,
        &[
            "test",
            "--ci",
            "--coverage-branches",
            "100",
            "--coverage-lines",
            "0",
            "--no-coverage",
        ],
    );
    assert_eq!(
        code, EXIT_OK,
        "nothing is counted, so nothing is held to: {out}"
    );
    let focused = PASSING.replace("    it(\n", "    it.only(\n");
    let dir = project(&[("src/index.test.js", focused.as_str())]);
    assert_eq!(sjs(&dir, &["test"]).0, EXIT_OK, "a focused test runs");
    let (code, out, _) = sjs(&dir, &["test", "--ci"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(
        out.contains("E302") && !out.contains("TAP version"),
        "and is refused under `--ci`: {out}"
    );
}

#[test]
fn the_run_is_told_as_the_reporter_asks() {
    let dir = project(&[("src/wrong.test.js", FAILING)]);
    let (code, out, err) = sjs(&dir, &["test", "--reporter", "dots"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (
            1,
            format!("..F\n\nsrc/wrong.test.js:6:5: is wrong on purpose: expected 3 to be 4\n3 tests: 2 passed, 1 failed, 0 skipped; 3 files, 1 failed; RUNTIME\n{SUMMARY}").as_str(),
            ""
        )
    );
    let (code, out, err) = sjs(&dir, &["test", "--reporter=junit"]);
    assert_eq!(code, 1);
    assert!(
        out.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"sjs test\" tests=\"3\" failures=\"1\" errors=\"0\" skipped=\"0\"") && out.ends_with("</testsuites>"),
        "{out}"
    );
    assert!(
        out.contains("timestamp=\"2026-12-10T08:00:00Z\""),
        "the time is the environment's: {out}"
    );
    assert_eq!(err, SUMMARY, "the summary is beside a document, not in it");
    let (code, out, err) = sjs(&dir, &["test", "--reporter", "json", "--no-coverage"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(
        out.starts_with("{\n  \"runtime\": \"") && out.contains("\"failedFiles\": 1,"),
        "{out}"
    );
    let (code, _, err) = sjs(&dir, &["test", "--reporter", "bogus"]);
    assert_eq!(code, EXIT_USAGE);
    assert!(
        err.starts_with("sjs: sjs test: --reporter got \"bogus\""),
        "{err}"
    );
}

/// A directory with a `node` that says a version and nothing else.
#[cfg(unix)]
fn fake_node(dir: &TempDir, version: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let script = format!("#!/bin/sh\necho {version}\n");
    let path = dir
        .write(&format!("bin-{version}/node"), &script)
        .expect("a program");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("a mode");
    path.parent()
        .expect("its directory")
        .to_str()
        .expect("UTF-8")
        .to_owned()
}

#[cfg(unix)]
#[test]
fn without_a_runtime_or_with_a_module_outside_the_directory_it_is_a_usage_error() {
    let dir = project(&[]);
    let old = fake_node(&dir, "v20.1.0");
    let (code, out, err) = sjs_with(&dir, &["test"], &[("PATH".to_owned(), old)]);
    assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
    assert!(
        err.starts_with("sjs test: node 20.1.0 at ") && err.contains(" is older than node 24: skipped\nsjs test: the tests run on node 24 or newer, deno 2 or newer, or bun, found on the PATH, and on a copy of the program, whose modules are all under "),
        "{err}"
    );
    assert!(!dir.path().join("coverage").exists());
    let outside =
        "import { next } from \"../../src/index.js\"\n\n/** Two. */\nexport const TWO = next(1)\n";
    let dir = project(&[("deep/in/index.js", outside)]);
    let inner = dir.path().join("deep/in");
    let args = vec![OsString::from("test"), OsString::from("index.js")];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in_env(args, &inner, &vars(&[]), &mut out, &mut err);
    assert_eq!(
        (code, out.len()),
        (EXIT_USAGE, 0),
        "{}",
        String::from_utf8_lossy(&err)
    );
}

#[cfg(unix)]
#[test]
fn a_runtime_that_says_nothing_fails_every_file() {
    let dir = project(&[]);
    let mute = fake_node(&dir, "v24.0.0");
    let (code, out, _) = sjs_with(
        &dir,
        &["test", "--no-coverage"],
        &[("PATH".to_owned(), mute)],
    );
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("not ok 1 - src/index.examples.test.js\n  ---\n  message: \"the host said nothing of the file\"\n  ...\nnot ok 2 - src/index.test.js\n"),
        "{out}"
    );
}

/// A stream that takes so many writes and then fails.
struct Fails(usize);

impl Write for Fails {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.0 == 0 {
            return Err(std::io::Error::other("closed"));
        }
        self.0 -= 1;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A stream that fails at the write that holds a text.
struct Refuses(&'static str);

impl Write for Refuses {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if String::from_utf8_lossy(bytes).contains(self.0) {
            return Err(std::io::Error::other("closed"));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_end_of_the_run_and_the_summary_may_not_fail_unseen() {
    // Which write is which depends on the order the files end in: each is
    // refused by what it holds, whatever its number.
    let dir = project(&[]);
    let env = vars(&[]);
    for held in ["1..", "# all files"] {
        let args = vec![OsString::from("test")];
        let code = run_in_env(args, dir.path(), &env, &mut Refuses(held), &mut Fails(9));
        assert_eq!(code, EXIT_INTERNAL, "{held}");
    }
    assert!(Refuses("x").flush().is_ok());
}

#[cfg(unix)]
#[test]
fn what_cannot_be_read_written_or_printed_is_an_internal_failure() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(&[("taken", "a file")]);
    let code = |list: &[&str], vars: &[(String, String)], out: usize, err: usize| {
        let args: Vec<OsString> = list.iter().map(OsString::from).collect();
        run_in_env(args, dir.path(), vars, &mut Fails(out), &mut Fails(err))
    };
    let env = vars(&[]);
    assert_eq!(code(&["test"], &env, 9, 9), EXIT_OK);
    assert_eq!(code(&["test"], &env, 0, 9), EXIT_INTERNAL, "the report");
    // The run is told in parts: what begins it, each file as it is done, what ends
    // it, and the summary of the coverage. None may fail unseen.
    let parts = (0..9).take_while(|writes| code(&["test"], &env, *writes, 9) == EXIT_INTERNAL);
    assert!(parts.count() >= 4, "each part of the report");
    assert_eq!(
        code(&["test", "--reporter", "json"], &env, 9, 0),
        EXIT_INTERNAL,
        "the summary beside it"
    );
    assert_eq!(
        code(&["test", "--out", "taken"], &env, 9, 9),
        EXIT_INTERNAL,
        "the coverage report"
    );
    let nowhere = vars(&[("TMPDIR", dir.path().join("taken").to_str().expect("UTF-8"))]);
    assert_eq!(code(&["test"], &nowhere, 9, 9), EXIT_INTERNAL, "the copy");
    let old = vec![("PATH".to_owned(), fake_node(&dir, "v20.1.0"))];
    assert_eq!(
        code(&["test"], &old, 9, 0),
        EXIT_INTERNAL,
        "a note of the search"
    );
    assert_eq!(
        code(&["test"], &old, 9, 1),
        EXIT_INTERNAL,
        "what is asked of the PATH"
    );
    let broken = project(&[("src/broken.test.js", "it(\"is cut short\", () => {\n")]);
    let args = || vec![OsString::from("test")];
    assert_eq!(
        run_in_env(args(), broken.path(), &env, &mut Fails(0), &mut Fails(9)),
        EXIT_INTERNAL,
        "the findings"
    );
    let root = dir.path().join("src/index.js");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o000)).expect("permissions");
    let unread = code(&["test"], &env, 9, 9);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o644)).expect("permissions");
    assert_eq!(unread, EXIT_INTERNAL, "a root that cannot be read any more");
    assert!(Fails(1).flush().is_ok());
}
