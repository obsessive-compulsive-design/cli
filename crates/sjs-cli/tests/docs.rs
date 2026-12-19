//! STORIES.md US-154 and US-155: `sjs docs --format md` and `--format html`
//! (SPEC.md §13.7).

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
        "# src/index.js\n\n[Index](../index.md). Depth 0.\n\nCounting.\n\n## Exports\n\n### `TWO`\n\n```text\nTWO: number\n```\n\nTwo.\n\n### `next`\n\n```text\nnext(value: int32): number\n```\n\nOne more than a number.\n\n**Parameters**\n\n- `value`: The number.\n\n**Returns** The next.\n\n**Example** (passed)\n\n```js\nexpect(next(1)).toBe(2)\n```\n\n## Imports\n\n- [src/one.js](../src/one.js.md)\n\n## Imported by\n\nNone.\n"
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
fn html_is_the_default_and_writes_a_page_for_each_module_and_an_index() {
    let dir = project(INDEX);
    assert_eq!(
        sjs(&dir, &["docs"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let read = |path: &str| fs::read_to_string(dir.path().join(path)).expect("a page");
    for path in [
        "docs/index.html",
        "docs/src/index.js.html",
        "docs/src/one.js.html",
    ] {
        assert_eq!(
            sjs_testkit::html::well_formed(&read(path)),
            Ok(()),
            "{path}"
        );
    }
    assert!(
        read("docs/index.html").contains("<li data-search=\"next one more than a number.\"><a href=\"src/index.js.html#next\"><code>next</code></a>: One more than a number.</li>"),
        "{}",
        read("docs/index.html")
    );
    assert!(
        read("docs/src/index.js.html")
            .contains("<pre><code>next(value: int32): number</code></pre>"),
        "{}",
        read("docs/src/index.js.html")
    );
    assert!(
        !dir.path().join("docs/index.md").exists(),
        "one format a run"
    );
    assert_eq!(
        sjs(&dir, &["docs", "--format", "html", "--out", "site"]).0,
        EXIT_OK
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("site/index.html")).expect("the index"),
        read("docs/index.html")
    );
}

#[test]
fn an_example_that_does_not_compile_fails_the_build_of_the_documentation() {
    let dir = project(&INDEX.replace("expect(next(1)).toBe(2)", "expect(next(1).toBe(2)"));
    for format in ["html", "md"] {
        let (code, out, err) = sjs(&dir, &["docs", "--format", format]);
        assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""), "{out}");
        assert!(
            out.contains("src/index.js:12:4: E000 syntax: this example does not compile: "),
            "at its `@example`: {out}"
        );
        assert!(out.ends_with("1 error, 0 style findings\n"), "{out}");
    }
    let page = fs::read_to_string(dir.path().join("docs/src/index.js.html")).expect("a page");
    assert!(
        page.contains("<h3>Example <span class=\"failed\">(failed)</span></h3>\n<pre><code>expect(next(1).toBe(2)</code></pre>\n<pre><code>does not compile: "),
        "the page is written, and says so: {page}"
    );
}

#[test]
fn what_cannot_be_written_or_printed_is_an_internal_failure() {
    use std::io::Write as _;
    let dir = project(INDEX);
    let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
    let mut sink = Vec::new();
    for list in [&["docs"][..], &["docs", "--format", "md"][..]] {
        assert_eq!(
            run_in(args(list), dir.path(), &mut Closed, &mut sink),
            EXIT_INTERNAL
        );
    }
    dir.write("taken", "a file").expect("a file");
    let (code, out, err) = sjs(&dir, &["docs", "--out", "taken"]);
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

#[test]
fn an_example_is_checked_against_its_module_and_what_is_wrong_is_found_at_the_example() {
    // The second example passes a text where the module passes numbers; the third
    // expects a text of what is a number; the fourth is of a function no code of
    // the module calls, two ways that do not agree. The first and the last are right.
    let index = "/**\n * One more than a number.\n *\n * @param value The number.\n * @returns The next.\n * @example\n * ```js\n * expect(next(1)).toBe(2)\n * ```\n * @example\n * ```js\n * expect(next(\"one\")).toBe(2)\n * ```\n */\nexport const next = (value) => value + 1\n\n/**\n * Twice a number.\n *\n * @param value The number.\n * @returns Its double.\n * @example\n * ```js\n * expect(twice(2)).toBe(\"four\")\n * ```\n */\nexport const twice = (value) => value * 2\n\n/**\n * A number, less one.\n *\n * @param value The number.\n * @returns The one before.\n * @example\n * ```js\n * expect(before(2)).toBe(1)\n * expect(before(\"two\")).toBe(1)\n * ```\n */\nexport const before = (value) => value - 1\n\n/**\n * Two and four.\n *\n * @example\n * ```js\n * expect(pair.length).toBe(2)\n * ```\n */\nexport const pair = Object.freeze([next(1), twice(2)])\n";
    let dir = project(index);
    fs::remove_file(dir.path().join("src/one.js")).expect("removed");
    let (code, out, _) = sjs(&dir, &["docs", "--format", "md"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    let found: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("src/index.js:"))
        .collect();
    let said = |line: &str, code: &str, what: &str| {
        let found = found.iter().any(|found| {
            found.starts_with(&format!("src/index.js:{line}: {code} "))
                && found.contains("this example does not pass the checker: ")
                && found.contains(what)
        });
        assert!(found, "{line} {code} {what}: {out}");
    };
    said("10:4", "E138", "(passed a `string` here)");
    said("22:4", "E105", "`toBe` never holds");
    said("34:4", "E138", "`-` takes two numbers or two bigints");
    assert_eq!(
        found.len(),
        3,
        "the examples that are right say nothing: {out}"
    );
    // `sjs test` finds the same, and runs nothing.
    let (code, tested, _) = sjs(&dir, &["test"]);
    assert_eq!(code, EXIT_ERRORS);
    assert!(!tested.contains("TAP version"), "{tested}");
    for line in &found {
        assert!(tested.contains(line), "{line}: {tested}");
    }
}

#[test]
fn dts_writes_what_each_module_exports_as_typescript_reads_it() {
    let counter = "/**\n * A count that goes up.\n *\n * @field count How many.\n */\nexport class Counter {\n  count = 0\n\n  /**\n   * One more.\n   *\n   * @returns The count.\n   */\n  up() {\n    this.count += 1\n    return this.count\n  }\n}\n";
    // A function, one that takes what a host passes, a constant, a value of an
    // ambient class, a function nothing calls, which is generic, and one that
    // inference has no type for.
    let index = "import { Counter } from \"./counter.js\"\n\n/**\n * The longer of two texts.\n *\n * @param left One.\n * @param right The other.\n * @returns The longer, or the first.\n */\nexport const longer = (left, right) => (right.length > left.length ? right : left)\n\n/**\n * Says the time.\n *\n * @param log Where to say it.\n * @param now The time.\n * @returns The count of what was said.\n */\nexport const say = (log, now) => {\n  log(`at ${String(now())}`)\n  return new Counter().up()\n}\n\n/**\n * A text as bytes.\n *\n * @param text The text.\n * @returns Its bytes.\n */\nexport const bytes = (text) => new TextEncoder().encode(text)\n\n/**\n * Nothing calls this.\n *\n * @param value Anything.\n * @returns The same.\n */\nexport const same = (value) => value\n\n/**\n * A counter, and what it counts by.\n *\n * @param options What to count with.\n * @param options.step How much at a time.\n * @returns Both.\n */\nexport const counting = ({ step }) => ({ counter: new Counter(), step })\n\n/** The longer of two. */\nexport const LONGER = longer(\"a\", \"bc\")\n\n/** Two bytes. */\nexport const pair = bytes(\"ab\")\n";
    let dir = project(index);
    fs::remove_file(dir.path().join("src/one.js")).expect("removed");
    dir.write("src/counter.js", counter).expect("a file");
    dir.write("src/data.json", "{ \"depth\": 1 }\n")
        .expect("a file");
    let out = dir.path().to_string_lossy().into_owned();
    let (code, said, err) = sjs(&dir, &["docs", "--format", "dts", "--out", &out]);
    assert_eq!((code, err.as_str()), (EXIT_OK, ""), "{said}");
    let read = |name: &str| fs::read_to_string(dir.path().join(name)).expect("a file");
    assert_eq!(
        read("src/index.d.ts"),
        "// Written by `sjs docs --format dts` from the types inferred of src/index.js.\nexport declare const LONGER: string\nexport declare function bytes(text: string): Uint8Array\n// Not inferred.\nexport declare const counting: any\nexport declare function longer(left: string, right: string): string\nexport declare const pair: Uint8Array\nexport declare function same<T>(value: T): T\nexport declare function say<T, U>(log: (a: string) => T, now: () => U): number\n",
        "beside its module, when the project is where they are written"
    );
    assert_eq!(
        read("src/counter.d.ts"),
        "// Written by `sjs docs --format dts` from the types inferred of src/counter.js.\nexport declare class Counter {\n  constructor(...given: any[])\n  [member: string]: any\n}\n"
    );
    // Nothing else is written, and no source is touched.
    assert_eq!(read("src/index.js"), index);
    assert!(!dir.path().join("index.html").exists());
    assert!(!dir.path().join("src/data.d.ts").exists(), "a script alone");
}
