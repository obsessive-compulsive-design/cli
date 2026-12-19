//! STORIES.md US-147: `@example` blocks as tests (SPEC.md §13.7). The examples run
//! on the runtime `sjs test` would find: `node`, `deno` or `bun` on the PATH.

// Some of these tests are of file modes and links that Unix alone has: what only
// they use is unused elsewhere.
#![cfg_attr(not(unix), allow(unused_imports, dead_code))]

use sjs_bind::{Disk, ModuleGraph};
use sjs_cli::{run_examples, run_in, EXIT_ERRORS};
use sjs_docs::{docs_of, Docs, Status};
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;
use std::path::PathBuf;

const INDEX: &str = "import { ONE } from \"./deep/one.js\"\n\nconst hidden = 2\n\n/**\n * Adds.\n *\n * @param left One.\n * @param right Another.\n * @returns The sum.\n * @example\n * ```js\n * expect(add(ONE, hidden)).toBe(3)\n * ```\n * @example\n * ```js\n * expect(add(1, 1)).toBe(3)\n * ```\n * @example\n * ```js\n * const sum = await Promise.resolve(add(2, 2))\n * expect(sum).toBe(4)\n * ```\n */\nexport const add = (left, right) => left + right\n\n/**\n * Doubles.\n *\n * @example\n * ```js\n * expect(double(hidden)).toBe(4)\n * ```\n */\nconst double = (value) => add(value, value)\n\n/** Four. */\nexport const FOUR = double(2)\n";
const ONE: &str = "/**\n * One.\n *\n * @example\n * ```js\n * expect(ONE).toBe(1)\n * ```\n */\nexport const ONE = 1\n";

/// The environment of this process: where the runtimes are.
fn vars() -> Vec<(String, String)> {
    std::env::vars().collect()
}

/// A project, its graph from `src/index.js`, and its documentation.
fn project(files: &[(&str, &str)], root: &str) -> (TempDir, ModuleGraph, Docs) {
    let dir = TempDir::new("us147").expect("a temporary directory");
    for (name, text) in files {
        dir.write(name, text).expect("a file");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let roots = [base.join(root)];
    let (graph, _) = ModuleGraph::load(&Disk, &base.join("src"), &roots).expect("it loads");
    let (links, _) = graph.link();
    let docs = docs_of(&graph, &links, &roots);
    (dir, graph, docs)
}

/// The statuses of the examples of an entry of a module.
fn statuses(docs: &Docs, path: &str, name: &str) -> Vec<Status> {
    let page = docs
        .modules
        .iter()
        .find(|page| page.path == path)
        .expect("the module");
    let all = page.exports.iter().chain(&page.internal);
    let entry = all
        .into_iter()
        .find(|entry| entry.name == name)
        .expect("the entry");
    entry
        .examples
        .iter()
        .map(|example| example.status.clone())
        .collect()
}

#[test]
fn each_example_runs_in_the_scope_of_its_module_on_its_own() {
    let (_dir, graph, mut docs) = project(
        &[("src/index.js", INDEX), ("src/deep/one.js", ONE)],
        "src/index.js",
    );
    run_examples(&graph, &mut docs, &vars());
    assert_eq!(
        statuses(&docs, "index.js", "add"),
        [
            Status::Passed,
            Status::Failed("expected 2 to be 3".to_owned()),
            Status::Passed
        ],
        "what is not exported is in scope, and one example failing does not fail the next"
    );
    assert_eq!(statuses(&docs, "index.js", "double"), [Status::Passed]);
    assert_eq!(statuses(&docs, "deep/one.js", "ONE"), [Status::Passed]);
}

#[test]
fn a_module_that_throws_fails_its_examples_and_nothing_is_run_without_a_runtime() {
    let thrown = INDEX.replace("const hidden = 2\n", "const hidden = [].missing.key\n");
    let files = [("src/index.js", thrown.as_str()), ("src/deep/one.js", ONE)];
    let (_dir, graph, mut docs) = project(&files, "src/index.js");
    let untouched = docs.clone();
    run_examples(
        &graph,
        &mut docs,
        &[("PATH".to_owned(), "/no-such-directory".to_owned())],
    );
    assert_eq!(docs, untouched, "no runtime: every example is as it was");
    assert_eq!(statuses(&docs, "index.js", "double"), [Status::NotRun]);
    run_examples(&graph, &mut docs, &vars());
    let failed = statuses(&docs, "index.js", "add");
    assert!(
        failed
            .iter()
            .all(|status| matches!(status, Status::Failed(why) if why.ends_with("(line 3)"))),
        "{failed:?}"
    );
    assert_eq!(
        statuses(&docs, "deep/one.js", "ONE"),
        [Status::Passed],
        "a file is its own"
    );
}

#[test]
fn a_program_without_examples_or_outside_its_directory_runs_nothing() {
    let bare = [("src/index.js", "/** One. */\nexport const ONE = 1\n")];
    let (_dir, graph, mut docs) = project(&bare, "src/index.js");
    let untouched = docs.clone();
    run_examples(&graph, &mut docs, &vars());
    assert_eq!(docs, untouched);
    let outside = [
        (
            "src/index.js",
            "import { ONE } from \"../out/one.js\"\n\n/** Two. */\nexport const TWO = ONE + 1\n",
        ),
        ("out/one.js", ONE),
    ];
    let (_dir, graph, mut docs) = project(&outside, "src/index.js");
    let names: Vec<&str> = graph.modules().map(|module| module.name.as_str()).collect();
    assert!(names.iter().any(|name| name.starts_with('/')), "{names:?}");
    run_examples(&graph, &mut docs, &vars());
    let page = docs
        .modules
        .iter()
        .find(|page| page.path.ends_with("one.js"))
        .expect("the module");
    assert_eq!(
        page.exports[0].examples[0].status,
        Status::NotRun,
        "a copy cannot hold a module outside the directory"
    );
}

#[cfg(unix)]
#[test]
fn a_runtime_that_runs_nothing_leaves_every_example_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, graph, mut docs) = project(
        &[("src/index.js", INDEX), ("src/deep/one.js", ONE)],
        "src/index.js",
    );
    let fake = dir
        .write("bin/node", "#!/bin/sh\necho v24.0.0\n")
        .expect("a program");
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).expect("a mode");
    let bin: PathBuf = fake.parent().expect("its directory").to_path_buf();
    let untouched = docs.clone();
    let path = bin.to_str().expect("UTF-8").to_owned();
    run_examples(&graph, &mut docs, &[("PATH".to_owned(), path)]);
    assert_eq!(docs, untouched);
}

#[test]
fn sjs_docs_tells_what_came_of_each_example() {
    let dir = TempDir::new("us147").expect("a temporary directory");
    dir.write("src/index.js", INDEX).expect("a file");
    dir.write("src/deep/one.js", ONE).expect("a file");
    let run = |list: &[&str]| {
        let args: Vec<OsString> = list.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_in(args, dir.path(), &mut out, &mut err);
        (code, String::from_utf8(out).expect("UTF-8"))
    };
    let (code, out) = run(&["docs", "--format", "md"]);
    let page = std::fs::read_to_string(dir.path().join("docs/src/index.js.md")).expect("a page");
    assert!(
        page.contains("**Example** (passed)\n\n```js\nexpect(add(ONE, hidden)).toBe(3)\n```\n\n**Example** (failed)\n\n```js\nexpect(add(1, 1)).toBe(3)\n```\n\n```text\nexpected 2 to be 3\n```\n\n**Example** (passed)\n"),
        "{page}"
    );
    assert!(
        page.contains("### `double`\n\nDoubles.\n\n**Example** (passed)\n"),
        "an example of what is not exported runs too: {page}"
    );
    assert!(
        !out.contains("expected 2 to be 3") && code != sjs_cli::EXIT_INTERNAL,
        "an example that fails when it runs is told on its page, and is no finding: {out}"
    );
    let broken = INDEX.replace("expect(add(1, 1)).toBe(3)", "expect(add(1, 1).toBe(3)");
    dir.write("src/index.js", &broken).expect("a file");
    let (code, out) = run(&["docs", "--format", "md"]);
    assert!(
        code == EXIT_ERRORS && out.contains("this example does not compile"),
        "an example that does not compile fails the build: {out}"
    );
    let page = std::fs::read_to_string(dir.path().join("docs/src/index.js.md")).expect("a page");
    assert!(
        page.contains("**Example** (passed)\n\n```js\nexpect(add(ONE, hidden)).toBe(3)\n```\n\n**Example** (failed)\n\n```js\nexpect(add(1, 1).toBe(3)\n```\n\n```text\ndoes not compile: "),
        "the others still run: {page}"
    );
}
