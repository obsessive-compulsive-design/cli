//! STORIES.md US-154: `sjs docs --format md` (SPEC.md §13.7).

use sjs_cli::{run_in, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK};
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;
use std::fs;

const ONE: &str = "/** One. */\nexport const ONE = 1\n";
const INDEX: &str = "/**\n * Counting.\n */\n\nimport { ONE } from \"./one.js\"\n\n/**\n * One more than a number.\n *\n * @param value The number.\n * @returns The next.\n * @example\n * ```js\n * expect(next(1)).toBe(2)\n * ```\n */\nexport const next = (value) => value + ONE\n\n/** Two. */\nexport const TWO = next(1)\n";

/// A project with `src/index.js` and `src/one.js`.
fn project(index: &str) -> TempDir {
    let dir = TempDir::new("docs").expect("a temporary directory");
    dir.write("src/index.js", index).expect("the root");
    dir.write("src/one.js", ONE).expect("a module");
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
fn md_writes_a_file_for_each_module_and_an_index() {
    let dir = project(INDEX);
    assert_eq!(
        sjs(&dir, &["docs", "--format", "md"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let read = |path: &str| fs::read_to_string(dir.path().join(path)).expect("a page");
    assert_eq!(
        read("docs/index.md"),
        "# Documentation\n\n## Depth 0\n\n### [src/index.js](src/index.js.md)\n\nCounting.\n\n- `TWO`: Two.\n- `next`: One more than a number.\n\n## Depth 1\n\n### [src/one.js](src/one.js.md)\n\n- `ONE`: One.\n"
    );
    assert_eq!(
        read("docs/src/index.js.md"),
        "# src/index.js\n\n[Index](../index.md). Depth 0.\n\nCounting.\n\n## Exports\n\n### `TWO`\n\n```text\nTWO: number\n```\n\nTwo.\n\n### `next`\n\n```text\nnext(value: int32): number\n```\n\nOne more than a number.\n\n**Parameters**\n\n- `value`: The number.\n\n**Returns** The next.\n\n**Example** (not run)\n\n```js\nexpect(next(1)).toBe(2)\n```\n\n## Imports\n\n- [src/one.js](../src/one.js.md)\n\n## Imported by\n\nNone.\n"
    );
    assert!(read("docs/src/one.js.md").starts_with("# src/one.js\n"));
    assert_eq!(
        sjs(&dir, &["docs", "--format=md", "--out", "site/api"]).0,
        EXIT_OK
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("site/api/index.md")).expect("the index"),
        read("docs/index.md"),
        "`--out` names where it goes"
    );
}

#[test]
fn a_comment_that_is_wrong_is_a_finding_and_the_documentation_is_still_written() {
    let dir = project(&INDEX.replace("@param value", "@param amount"));
    let (code, out, err) = sjs(&dir, &["docs", "--format", "md"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""), "{out}");
    assert!(
        out.contains("src/index.js:10:4: E402 doc-mismatch"),
        "what `sjs lint` finds is found: {out}"
    );
    assert!(dir.path().join("docs/src/index.js.md").exists(), "{out}");
    let (_, json, _) = sjs(&dir, &["docs", "--format", "md", "--json"]);
    assert!(json.starts_with('{') && json.contains("\"E402\""), "{json}");
}

/// A stream that is closed: every write fails.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn html_names_its_story_and_failures_are_internal() {
    use std::io::Write as _;
    let dir = project(INDEX);
    for flags in [&["docs"][..], &["docs", "--format", "html"][..]] {
        assert_eq!(
            sjs(&dir, flags),
            (
                EXIT_INTERNAL,
                String::new(),
                "sjs docs: --format html is not implemented yet (STORIES.md US-155)\n".to_owned()
            )
        );
    }
    assert!(!dir.path().join("docs").exists(), "nothing is written");
    let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
    let mut sink = Vec::new();
    assert_eq!(
        run_in(args(&["docs"]), dir.path(), &mut sink, &mut Closed),
        EXIT_INTERNAL
    );
    assert_eq!(
        run_in(
            args(&["docs", "--format", "md"]),
            dir.path(),
            &mut Closed,
            &mut sink
        ),
        EXIT_INTERNAL
    );
    dir.write("taken", "a file").expect("a file");
    let (code, out, err) = sjs(&dir, &["docs", "--format", "md", "--out", "taken"]);
    assert_eq!(
        (code, out.as_str()),
        (EXIT_INTERNAL, ""),
        "a file where the directory goes: {err}"
    );
    assert!(Closed.flush().is_ok());
}

#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_read_any_more_is_an_internal_failure() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(INDEX);
    let root = dir.path().join("src/index.js");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).expect("permissions");
    let (code, out, err) = sjs(&dir, &["docs", "--format", "md"]);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o644)).expect("permissions");
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
}
