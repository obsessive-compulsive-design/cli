//! STORIES.md US-140: the matcher module in Strict JS (`runtime/`, SPEC.md §10.1,
//! §10.2). It is checked as any program is, with no finding, and its own tests pass
//! when it runs them itself: a host outside the subset, here a few lines for Node,
//! attaches its names to the global object and gives it what the language cannot
//! reach. The host of `sjs test` is US-141's; this one is the test's own.

use sjs_cli::{run_in, EXIT_OK};
use sjs_testkit::fs::TempDir;
use sjs_testkit::process::run;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The test files of the module.
const TESTS: [&str; 4] = [
    "equal.test.js",
    "matchers.test.js",
    "registry.test.js",
    "show.test.js",
];

/// The host: it makes the test API, attaches it, loads the test files it is given
/// and prints what came of each test, a line each.
const HOST: &str = r#"import { pathToFileURL } from "node:url"

const [root, ...files] = process.argv.slice(2)
const { createRuntime } = await import(pathToFileURL(`${root}/matchers.js`).href)
const runtime = createRuntime({
  prototypeOf: (value) => Object.getPrototypeOf(value),
  isInstance: (value, type) => typeof type === "function" && value instanceof type,
  startTimer: (call, ms) => setTimeout(call, ms),
  stopTimer: (timer) => clearTimeout(timer),
  now: () => performance.now(),
})
Object.assign(globalThis, {
  describe: Object.assign(runtime.describe, {
    skip: runtime.describeSkip,
    only: runtime.describeOnly,
  }),
  it: Object.assign(runtime.it, { skip: runtime.itSkip, only: runtime.itOnly }),
  beforeAll: runtime.beforeAll,
  afterAll: runtime.afterAll,
  beforeEach: runtime.beforeEach,
  afterEach: runtime.afterEach,
  expect: runtime.expect,
})
for (const file of files) {
  await import(pathToFileURL(`${root}/${file}`).href)
}
for (const result of await runtime.run()) {
  const why = result.failure instanceof Error ? `: ${result.failure.message}` : ""
  console.log(`${result.status} ${result.name}${why}`)
}
"#;

/// Where the module is: `runtime/` at the root of the repository.
fn runtime() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::canonicalize(root.join("runtime")).expect("the runtime")
}

/// What the host prints when it runs these test files of `from`.
fn hosted(from: &Path, files: &[&str]) -> String {
    let dir = TempDir::new("us140").expect("a temporary directory");
    let host = dir.write("host.mjs", HOST).expect("the host");
    let mut args = vec![
        host.to_str().expect("a path"),
        from.to_str().expect("a path"),
    ];
    args.extend(files);
    let out = run("node", &args, None).expect("`node` is on the PATH: the module runs on it");
    assert_eq!(out.status, Some(0), "{}{}", out.stdout, out.stderr);
    out.stdout
}

#[test]
fn the_module_and_its_tests_are_strict_js_with_no_finding() {
    let root = runtime();
    let mut args = vec![OsString::from("lint"), OsString::from("matchers.js")];
    args.extend(TESTS.map(OsString::from));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in(args, &root, &mut out, &mut err);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
    assert_eq!(
        (code, text(out), text(err)),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
}

#[test]
fn the_module_passes_its_own_tests_when_it_runs_them() {
    let printed = hosted(&runtime(), &TESTS);
    let lines: Vec<&str> = printed.lines().collect();
    let failed: Vec<&&str> = lines
        .iter()
        .filter(|line| !line.starts_with("pass "))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(lines.len(), 38, "every test ran: {printed}");
    for name in [
        "pass toBe is ===",
        "pass the comparisons toBeCloseTo",
        "pass resolves and rejects rejects judges what a promise rejects with",
        "pass isEqual on instances of classes ends on a value that holds itself",
        "pass the timeout fails a test that takes longer, and leaves what it waits for",
        "pass show stops three levels down, so what holds itself still prints",
    ] {
        assert!(lines.contains(&name), "{name}: {printed}");
    }
}

#[test]
fn a_test_that_fails_under_the_module_is_told_with_what_was_expected() {
    let dir = TempDir::new("us140").expect("a temporary directory");
    for name in [
        "matchers.js",
        "registry.js",
        "equal.js",
        "show.js",
        "assertion-error.js",
    ] {
        let text = std::fs::read_to_string(runtime().join(name)).expect("a module");
        dir.write(name, &text).expect("a copy");
    }
    dir.write(
        "sample.test.js",
        "describe(\"sample\", () => {\n  it(\"adds\", () => {\n    expect(1 + 1).toBe(3)\n  })\n\n  it.skip(\"waits\", () => {\n    expect(1).toBe(1)\n  })\n\n  it(\"holds\", async () => {\n    await expect(Promise.resolve([1])).resolves.toEqual([1])\n  })\n})\n",
    )
    .expect("a test file");
    let root = std::fs::canonicalize(dir.path()).expect("the copy");
    assert_eq!(
        hosted(&root, &["sample.test.js"]),
        "fail sample adds: expected 2 to be 3\nskip sample waits\npass sample holds\n"
    );
}
