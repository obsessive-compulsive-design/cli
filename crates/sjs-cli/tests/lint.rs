//! STORIES.md US-137: `sjs lint` (SPEC.md §13.3).

use sjs_bind::Disk;
use sjs_cli::report::program_report;
use sjs_cli::{run_in, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK};
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;

const CLEAN: &str = "/**\n * Doubles a number.\n *\n * @param value The number.\n * @returns Twice the number.\n */\nexport const double = (value) => value * 2\n\n/** Four. */\nexport const FOUR = double(2)\n";

/// A project with `src/index.js` and the files given beside it.
fn project(index: &str, others: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new("lint").expect("a temporary directory");
    dir.write("src/index.js", index).expect("the root");
    for (path, text) in others {
        dir.write(path, text).expect("a file");
    }
    dir
}

/// The exit code of `sjs` with these arguments in the project, and what it printed.
fn sjs(dir: &TempDir, list: &[&str]) -> (u8, String, String) {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in(args, dir.path(), &mut out, &mut err);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
    (code, text(out), text(err))
}

#[test]
fn a_clean_program_exits_zero_and_says_so() {
    let dir = project(CLEAN, &[]);
    assert_eq!(
        sjs(&dir, &["lint"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    assert_eq!(
        sjs(&dir, &["lint", "src/index.js"]).0,
        EXIT_OK,
        "the root by name"
    );
}

#[test]
fn findings_are_printed_and_an_error_exits_one() {
    let dir = project("/** One. */\nexport const ONE = 1;\n", &[]);
    assert_eq!(
        sjs(&dir, &["lint"]),
        (
            EXIT_OK,
            "src/index.js:2:21: S002 semicolon: a semicolon: the canonical style omits them, and E001 keeps the file unambiguous without them (SPEC.md §9.2)\n    export const ONE = 1;\n                        ^\n    current: \";\"\n    replacement: \"\"\n    signature: ONE: 1\n\n0 errors, 1 style finding\n".to_owned(),
            String::new()
        ),
        "a style finding never fails the run"
    );
    let dir = project("import { helper } from \"./helper.js\"\n\n/** One, and a wrong sum. */\nexport const ONE = helper(1) + \"a\";\n", &[("src/helper.js", "export const helper = (value) => value * 2\n")]);
    let (code, out, err) = sjs(&dir, &["lint"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""));
    let heads: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("src/"))
        .collect();
    let heads: Vec<String> = heads
        .iter()
        .map(|line| line.split(": ").take(2).collect::<Vec<_>>().join(": "))
        .collect();
    assert_eq!(
        heads,
        [
            "src/helper.js:1:14: E162 missing-doc-comment",
            "src/index.js:4:30: E138 type-mismatch",
            "src/index.js:4:35: S002 semicolon"
        ],
        "every pass over every module, an import with the type of what it names: {out}"
    );
    assert!(out.ends_with("\n2 errors, 1 style finding\n"), "{out}");
    assert_eq!(
        sjs(&dir, &["lint", "--quiet"]),
        (
            EXIT_ERRORS,
            "2 errors, 1 style finding\n".to_owned(),
            String::new()
        ),
        "the count alone"
    );
}

#[test]
fn json_is_the_report_and_nothing_else() {
    let dir = project(
        "import { helper } from \"./helper.js\"\n\n/** One. */\nexport const ONE = helper(1);\n",
        &[("src/helper.js", CLEAN)],
    );
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let report = program_report(&Disk, &base, &[base.join("src/index.js")], false);
    let report = report.expect("the program loads").to_json();
    assert!(report.contains("\"path\": \"src/index.js\"") && report.contains("\"code\": \"E206\""));
    for flags in [
        &["--json"][..],
        &["--json", "--signatures"][..],
        &["--quiet", "--json"][..],
    ] {
        let args: Vec<&str> = ["lint"].iter().chain(flags).copied().collect();
        assert_eq!(
            sjs(&dir, &args),
            (EXIT_ERRORS, report.clone(), String::new()),
            "{flags:?}: the signatures are in the document, and JSON wins over quiet"
        );
    }
}

#[test]
fn signatures_are_a_line_for_each_export_by_path_and_then_by_name() {
    let helper = "/**\n * Adds one.\n *\n * @param value The number.\n * @returns One more.\n */\nexport const next = (value) => value + 1\n\n/** A limit. */\nexport const LIMIT = 10\n";
    let index = "import { LIMIT, next } from \"./a/helper.js\"\n\n/** The limit, and one more. */\nexport const pair = [LIMIT, next(LIMIT)]\n\n/** Zero. */\nexport const ZERO = 0\n";
    let dir = project(index, &[("src/a/helper.js", helper)]);
    let signatures = "src/a/helper.js: LIMIT: 10\nsrc/a/helper.js: next(value: int32): number\nsrc/index.js: ZERO: 0\nsrc/index.js: pair: [10, number]\n";
    assert_eq!(
        sjs(&dir, &["lint", "--signatures"]),
        (
            EXIT_OK,
            format!("0 errors, 0 style findings\n{signatures}"),
            String::new()
        )
    );
    assert_eq!(
        sjs(&dir, &["lint", "--signatures", "--quiet"]).1,
        format!("0 errors, 0 style findings\n{signatures}")
    );
    assert!(
        !sjs(&dir, &["lint"]).1.contains("LIMIT: 10"),
        "only when asked"
    );
}

#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_read_any_more_is_an_internal_failure() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(CLEAN, &[]);
    let root = dir.path().join("src/index.js");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o000)).expect("permissions");
    let (code, out, err) = sjs(&dir, &["lint"]);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o644)).expect("permissions");
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
    assert!(
        err.starts_with("sjs: internal failure: ") && err.contains("src/index.js: "),
        "{err}"
    );
}

/// A stream that is closed: every write fails.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("stream is closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_report_that_cannot_be_written_is_an_internal_failure() {
    use std::io::Write as _;
    let dir = project(CLEAN, &[]);
    let mut err = Vec::new();
    let code = run_in(
        vec![OsString::from("lint")],
        dir.path(),
        &mut Closed,
        &mut err,
    );
    assert_eq!(code, EXIT_INTERNAL);
    assert!(String::from_utf8_lossy(&err).contains("stream is closed"));
    assert!(Closed.flush().is_ok());
}

#[test]
fn by_code_is_an_entry_for_each_code_with_the_most_findings_first() {
    // What was not written for the subset: `var`, `==`, semicolons, CommonJS; and a
    // file that nothing imports.
    let index = "var total = 0;\nfunction add(a, b) {\n  if (a == null) return b;\n  total = total + a;\n  return a + b;\n}\nmodule.exports = { add: add };\n";
    let other = "export const twice = (value) => value * 2;\n";
    let dir = project(index, &[("src/other.js", other)]);
    let (code, out, err) = sjs(&dir, &["lint", "--by-code"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""));
    let entries: Vec<&str> = out.split("\n\n").collect();
    let heads: Vec<&str> = entries
        .iter()
        .filter_map(|entry| entry.lines().next())
        .collect();
    assert_eq!(
        heads,
        [
            "S002 semicolon: 6 findings in 2 files, applied by `sjs format --write`",
            "E000 syntax: 3 findings in 1 file",
            "E162 missing-doc-comment: 1 finding in 1 file",
            "E207 unreachable-module: 1 finding in 1 file",
            "5 errors, 6 style findings",
        ],
        "the file nothing reaches is said to be so, and is checked all the same: {out}"
    );
    assert!(
        entries[1]
            .ends_with("\n    first: src/index.js:1:1: `var` is removed; use `const` or `let`"),
        "the first finding of the code, where it is: {out}"
    );
    // Without the flag the file is unreached and no more, and each finding is told.
    let plain = sjs(&dir, &["lint"]).1;
    assert!(plain.ends_with("\n4 errors, 5 style findings\n"), "{plain}");
    assert!(!plain.contains("E162"), "{plain}");
    assert_eq!(
        sjs(&dir, &["lint", "--by-code", "--quiet"]).1,
        "5 errors, 6 style findings\n"
    );
    // The JSON is the report, with or without it.
    assert_eq!(
        sjs(&dir, &["lint", "--by-code", "--json"]).1,
        sjs(&dir, &["lint", "--json"]).1
    );
    // Nothing unreached: one check is all.
    let whole = sjs(&dir, &["lint", "--by-code", "src/index.js", "src/other.js"]).1;
    assert!(whole.ends_with("\n4 errors, 6 style findings\n"), "{whole}");
}

#[test]
fn the_tests_beside_the_program_are_checked_as_sjs_test_checks_them() {
    let index = "/** One. */\nexport const ONE = 1\n";
    // One is not a text: `sjs test` would refuse to run this.
    let test = "import { ONE } from \"./index.js\"\n\ndescribe(\"one\", () => {\n  it(\"is one\", () => {\n    expect(ONE).toBe(\"one\")\n  })\n})\n";
    let dir = project(index, &[("src/index.test.js", test)]);
    let (code, out, _) = sjs(&dir, &["lint"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(out.contains("src/index.test.js:5:22: E105 "), "{out}");
    // A build is of the program: its tests are no part of what is built.
    assert_eq!(sjs(&dir, &["build", "--quiet"]).0, EXIT_OK);
}

/// What a watched run printed so far, which the run and the test both hold.
#[derive(Clone, Default)]
struct Printed(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Printed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the output").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Printed {
    /// Waits for the run to have printed `text` so many times, and gives all of it.
    fn until(&self, text: &str, times: usize) -> String {
        let printed = || {
            let bytes = self.0.lock().expect("the output").clone();
            String::from_utf8(bytes).expect("UTF-8")
        };
        for _ in 0..600 {
            let all = printed();
            if all.matches(text).count() >= times {
                return all;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!(
            "the run did not print {text:?} {times} times: {}",
            printed()
        );
    }
}

/// A standard input that is open until what feeds it is dropped.
struct Open(std::sync::mpsc::Receiver<u8>);

impl std::io::Read for Open {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let heard = self.0.recv().ok();
        for (slot, byte) in into.iter_mut().zip(heard) {
            *slot = byte;
        }
        Ok(usize::from(heard.is_some()))
    }
}

#[test]
fn watch_checks_again_when_a_file_changes_and_ends_with_its_input() {
    let index = "import { next } from \"./next.js\"\n\n/** Two. */\nexport const TWO = next(1)\n";
    let next = "/**\n * The next number.\n *\n * @param value A number.\n * @returns One more.\n */\nexport const next = (value) => value + 1\n";
    let dir = project(index, &[("src/next.js", next)]);
    // A directory beneath `src`, and a link in it that leads back to `src`: every
    // file is looked at, and each directory once.
    dir.write("src/deep/notes.txt", "notes\n").expect("a file");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("src"), dir.path().join("src/deep/back"))
        .expect("a link");
    let cwd = dir.path().to_path_buf();
    let printed = Printed::default();
    let (keys, input) = std::sync::mpsc::channel();
    let run = {
        let mut out = printed.clone();
        std::thread::spawn(move || {
            let args = vec![OsString::from("lint"), OsString::from("--watch")];
            let input = Box::new(Open(input));
            sjs_cli::run_on(args, &cwd, &[], input, &mut out, &mut Vec::new())
        })
    };
    printed.until("0 errors, 0 style findings\n", 1);
    // A key is no end, and nothing is checked again for it.
    keys.send(b'\n').expect("the run listens");
    // A mistake in the file the root imports: found, with where it was passed.
    dir.write("src/next.js", &next.replace("value + 1", "value + \"1\""))
        .expect("a file");
    let second = printed.until("1 error, 0 style findings\n", 1);
    assert!(second.contains("src/next.js:7:"), "{second}");
    // A file more beneath `src`, which nothing reaches.
    dir.write("src/spare.js", "/** Spare. */\nexport const spare = 0\n")
        .expect("a file");
    let third = printed.until("2 errors, 0 style findings\n", 1);
    assert!(third.contains("src/spare.js:1:1: E207 "), "{third}");
    // Put right, and the input ends: the run ends with what it last found.
    std::fs::remove_file(dir.path().join("src/spare.js")).expect("removed");
    dir.write("src/next.js", next).expect("a file");
    let last = printed.until("0 errors, 0 style findings\n", 2);
    assert!(last.ends_with("\n\n0 errors, 0 style findings\n"), "{last}");
    drop(keys);
    assert_eq!(run.join().expect("the run ends"), EXIT_OK);
}

#[test]
fn watch_ends_at_once_when_nothing_is_on_its_input_and_says_whether_it_found_errors() {
    let dir = project("var one = 1\n", &[]);
    let (code, out, _) = sjs(&dir, &["lint", "--watch", "--quiet"]);
    assert_eq!(
        (code, out.as_str()),
        (EXIT_ERRORS, "1 error, 0 style findings\n")
    );
}

#[test]
fn watch_ends_as_an_internal_failure_when_the_root_is_gone_or_nothing_can_be_printed() {
    use std::io::Write as _;
    let dir = project(CLEAN, &[]);
    let cwd = dir.path().to_path_buf();
    let printed = Printed::default();
    let (keys, input) = std::sync::mpsc::channel::<u8>();
    let run = {
        let mut out = printed.clone();
        std::thread::spawn(move || {
            let args = vec![OsString::from("lint"), OsString::from("--watch")];
            let mut err = Vec::new();
            let code = sjs_cli::run_on(args, &cwd, &[], Box::new(Open(input)), &mut out, &mut err);
            (code, String::from_utf8_lossy(&err).into_owned())
        })
    };
    printed.until("0 errors, 0 style findings\n", 1);
    std::fs::remove_file(dir.path().join("src/index.js")).expect("removed");
    let (code, err) = run.join().expect("the run ends");
    assert_eq!(code, EXIT_INTERNAL, "{err}");
    assert!(err.contains("index.js"), "{err}");
    drop(keys);
    // What is found cannot be printed.
    let other = project(CLEAN, &[]);
    let args = vec![OsString::from("lint"), OsString::from("--watch")];
    let code = run_in(args, other.path(), &mut Closed, &mut Vec::new());
    assert_eq!(code, EXIT_INTERNAL);
    assert!(Closed.flush().is_ok());
}
