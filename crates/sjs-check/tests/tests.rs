//! STORIES.md US-124: what a test file says of its tests (E301, and under `--ci` E302
//! and E304).

use sjs_bind::bind;
use sjs_check::check_tests;
use sjs_diag::SourceFile;
use sjs_syntax::parse;

const NONE: [&str; 0] = [];

/// `CODE @line:column text` of each finding of a file named `path`.
fn found_in(path: &str, text: &str, ci: bool) -> Vec<String> {
    let source = SourceFile::new(path, text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let found = check_tests(&source, &tree, &bindings, ci);
    assert!(found.iter().all(|found| found.path == path));
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {}",
                d.code,
                d.span.start.line,
                d.span.start.column,
                source.slice(&d.span).unwrap_or_default()
            )
        })
        .collect()
}

fn found(text: &str) -> Vec<String> {
    found_in("a.test.js", text, false)
}

fn under_ci(text: &str) -> Vec<String> {
    found_in("a.test.js", text, true)
}

#[test]
fn a_test_that_reaches_no_expect_is_e301() {
    assert_eq!(found("it(\"a\", () => {\n  f(1)\n})\n"), ["E301 @1:1 it"]);
    assert_eq!(found("it(\"a\", () => {})\n"), ["E301 @1:1 it"]);
    assert_eq!(
        found("it.skip(\"a\", () => {})\nit.only(\"b\", () => {})\n"),
        ["E301 @1:1 it.skip", "E301 @2:1 it.only"]
    );
    assert_eq!(
        found("describe(\"a\", () => {\n  describe(\"b\", () => {\n    it(\"c\", () => {\n      f()\n    })\n    it(\"d\", () => {\n      expect(1).toBe(1)\n    })\n  })\n})\n"),
        ["E301 @3:5 it"],
        "in a group, in a group"
    );
    assert_eq!(
        found("function body() {\n  f()\n}\nit(\"a\", body)\n"),
        ["E301 @4:1 it"],
        "a body by name is the function of the file"
    );
}

#[test]
fn an_expect_in_the_body_or_in_a_callback_is_reached() {
    assert_eq!(
        found("it(\"a\", () => {\n  expect(1).toBe(1)\n})\nit(\"b\", async () => {\n  await expect(p).resolves.toBe(1)\n})\nit(\"c\", () => {\n  if (a) {\n    for (const b of c) {\n      expect(b).toBe(1)\n    }\n  }\n})\n"),
        NONE
    );
    assert_eq!(
        found("it(\"a\", () => {\n  list.forEach((item) => {\n    expect(item).toBe(1)\n  })\n})\nit(\"b\", () => {\n  run(1, () => expect(1).toBe(1))\n})\n"),
        NONE,
        "a function that is passed on is run"
    );
    assert_eq!(
        found("it(\"a\", () => {\n  const check = () => {\n    expect(1).toBe(1)\n  }\n  f(typeof check)\n})\nit(\"b\", () => {\n  function check() {\n    expect(1).toBe(1)\n  }\n  class C {\n    m() {\n      expect(1).toBe(1)\n    }\n  }\n  return () => expect(1).toBe(1)\n})\n"),
        ["E301 @1:1 it", "E301 @7:1 it"],
        "one that is only written is not"
    );
    assert_eq!(
        found("const expect = (a) => a\nit(\"a\", () => {\n  expect(1)\n})\n"),
        ["E301 @2:1 it"],
        "only the global asserts"
    );
}

#[test]
fn a_helper_of_the_file_is_followed() {
    assert_eq!(
        found("const check = (a) => {\n  expect(a).toBe(1)\n}\nfunction other(a) {\n  check(a)\n}\nit(\"a\", () => {\n  check(1)\n})\nit(\"b\", () => {\n  other(1)\n})\nit(\"c\", check)\nit(\"d\", () => {\n  const local = () => {\n    expect(1).toBe(1)\n  }\n  local()\n})\n"),
        NONE
    );
    assert_eq!(
        found("const idle = (a) => a\nconst value = 1\nfunction again(a) {\n  again(a)\n  idle(a)\n  value()\n  o.check(a)\n}\nit(\"a\", () => {\n  idle(1)\n})\nit(\"b\", () => {\n  again(1)\n})\n"),
        ["E301 @9:1 it", "E301 @12:1 it"],
        "one that asserts nothing, and one that calls itself"
    );
    assert_eq!(
        found("const check = (a) => {\n  expect(a).toBe(1)\n}\nit(\"a\", () => {\n  o.check(1)\n  check\n})\n"),
        ["E301 @4:1 it"],
        "a helper is called by its name"
    );
}

#[test]
fn what_the_file_does_not_hold_is_not_judged() {
    assert_eq!(
        found("import { body } from \"./body.js\"\nimport { isOne } from \"./shared.test.js\"\nimport { isTwo } from './other.test.js'\nit(\"a\", body)\nit(\"b\", () => {\n  isOne(1)\n})\nit(\"c\", () => {\n  isTwo(2)\n})\nit(\"d\", make())\nit(\"e\")\nit()\n"),
        NONE,
        "a body that is imported or made, and a helper of another test file"
    );
    assert_eq!(
        found("import { add } from \"./add.js\"\nimport { text } from \"./test.js.txt.js\"\nit(\"a\", () => {\n  add(1, 2)\n  text()\n})\n"),
        ["E301 @3:1 it"],
        "what is imported from the code under test asserts nothing"
    );
    assert_eq!(
        found("import { isOne } from \"./shared.test.js\"\nconst own = () => 1\nit(\"a\", () => {\n  own()\n})\nit(\"b\", () => {\n  isOne(own())\n})\n"),
        ["E301 @3:1 it"],
        "only what the import declares is trusted"
    );
    assert_eq!(
        found_in(
            "a.js",
            "it(\"a\", () => {})\nit.only(\"b\", () => {})\n",
            true
        ),
        NONE,
        "only a test file is asked"
    );
    assert_eq!(
        found("it(\"a\", () => {\n  expect(1).toBe(1)\n})(\"b\", () => {})\n"),
        NONE,
        "what a test gives is not `it`"
    );
    assert_eq!(
        found("const it = (a, b) => b\nit(\"a\", () => {})\ndescribe(\"b\", () => {})\nbeforeEach(() => {})\no.it(\"c\", () => {})\n"),
        NONE,
        "only the global `it` is a test"
    );
}

#[test]
fn a_focused_test_is_e302_under_ci() {
    let text = "it.only(\"a\", () => {\n  expect(1).toBe(1)\n})\ndescribe.only(\"b\", () => {})\n";
    assert_eq!(under_ci(text), ["E302 @1:4 only", "E302 @4:10 only"]);
    assert_eq!(found(text), NONE, "a local run may be narrowed");
    assert_eq!(
        under_ci("const run = it.only\nconst o = { only: 1 }\nconsole.log(o.only, run, it.each, expect.only, it)\n"),
        ["E302 @1:16 only"],
        "wherever it is read, and of `it` and `describe` alone"
    );
}

#[test]
fn a_skip_without_a_reason_is_e304_under_ci() {
    let text = "const a = 1\n\nit.skip(\"a\", () => {\n  expect(a).toBe(1)\n})\n\ndescribe.skip(\"b\", () => {})\n";
    assert_eq!(under_ci(text), ["E304 @3:4 skip", "E304 @7:10 skip"]);
    assert_eq!(found(text), NONE);
    assert_eq!(
        under_ci("const a = 1\n// the service is down\nit.skip(\"a\", () => {\n  expect(a).toBe(1)\n})\n\ndescribe.skip(\"b\", () => {}) // flaky\n"),
        NONE,
        "on the line before, or on its own"
    );
    assert_eq!(
        under_ci("// far above\nconst a = 1\nit.skip(\"a\", () => {\n  expect(a).toBe(1)\n})\n// after\n\n/* a block */\nit.skip(\"b\", () => {\n  expect(a).toBe(1)\n})\n"),
        ["E304 @3:4 skip", "E304 @9:4 skip"],
        "two lines before is too far, the line after says nothing, and a block comment is none"
    );
    assert_eq!(
        under_ci("const a = 1\n// why\nit\n  .skip(\"a\", () => {\n    expect(a).toBe(1)\n  })\n"),
        NONE,
        "the line is the one `it` is on"
    );
}
