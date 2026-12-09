//! STORIES.md US-124: the test API of a test file (SPEC.md §10.2).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{check_expressions, infer_bindings, Facts};
use sjs_syntax::parse;
use sjs_types::Types;

const NONE: [&str; 0] = [];

const HEAD: &str = "const flag = Math.random() < 0.5\nconst maybe = flag ? 1 : undefined\nconst mixed = flag ? 2 : \"two\"\nconst list = [1, 2]\nconst text = [\"a\"].join(\"\")\nconst p = Promise.resolve(1)\nconst fail = () => {\n  throw new TypeError(\"no\")\n}\nconst host = /a/v.exec(text)\nconst raw = JSON.parse(text)\n";

/// `CODE @line:column text: message` of each finding of a file named `path`, the
/// lines counted from the end of what it starts with.
fn told_in(path: &str, body: &str) -> Vec<String> {
    let text = format!("{HEAD}{body}");
    let source = SourceFile::new(path, text.as_bytes().to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    diagnostics
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {} -- {}",
                d.code,
                d.span.start.line - 11,
                d.span.start.column,
                source.slice(&d.span).unwrap_or_default(),
                d.message
            )
        })
        .collect()
}

/// The findings without their messages.
fn found(body: &str) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(" -- ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told_in("a.test.js", body).into_iter().map(cut).collect()
}

/// The finding of one assertion, in a test.
fn of(assertion: &str) -> Vec<String> {
    found(&format!("it(\"a\", () => {{\n{assertion}\n}})\n"))
}

#[test]
fn every_matcher_takes_the_subject_it_is_for() {
    for assertion in [
        "expect(text).toBe(\"ab\")",
        "expect(list).toEqual([1, 2])",
        "expect({ a: 1 }).toStrictEqual({ a: 1 })",
        "expect(maybe).toBeUndefined()",
        "expect(maybe).toBeDefined()",
        "expect(raw).toBeUndefined()",
        "expect(host).toBeNull()",
        "expect(raw).toBeNull()",
        "expect(flag).toBeTruthy()",
        "expect(1 > 2).toBeFalsy()",
        "expect(2).toBeGreaterThan(1)",
        "expect(1.5).toBeLessThan(2)",
        "expect(2n).toBeGreaterThanOrEqual(2n)",
        "expect(list.length).toBeLessThanOrEqual(2)",
        "expect(0.1 + 0.2).toBeCloseTo(0.3)",
        "expect(0.1 + 0.2).toBeCloseTo(0.3, 5)",
        "expect(list).toContain(1)",
        "expect([1, \"a\"]).toContain(\"a\")",
        "expect(text).toContain(\"a\")",
        "expect(flag ? list : text).toHaveLength(2)",
        "expect({ length: 2 }).toHaveLength(2)",
        "expect(text).toMatch(/a/v)",
        "expect(new TypeError(\"x\")).toBeInstanceOf(Error)",
        "expect(raw).toBeInstanceOf(Error)",
        "expect(fail).toThrow(TypeError)",
        "expect(fail).toThrow()",
        "expect(() => fail()).toThrow(Error)",
        "expect(text).not.toBe(\"c\")",
        "expect(maybe).not.toBe(1)",
        "expect(maybe).toBe(undefined)",
        "expect(raw).toBe(1)",
        "expect(mixed).toBe(flag ? 2 : \"two\")",
        "expect(unknownName).toBe(1)",
        "expect(list).toBe(unknownName)",
        "expect(2).toBeGreaterThan(unknownName)",
        "expect(list).toContain(unknownName)",
        "expect(list).toHaveLength(unknownName)",
    ] {
        assert_eq!(of(assertion), NONE, "{assertion}");
    }
}

#[test]
fn what_a_matcher_asks_of_its_subject_is_e138() {
    for (assertion, at) in [
        ("expect(maybe).toBe(1)", "8 maybe"),
        ("expect(mixed).toEqual(2)", "8 mixed"),
        ("expect(mixed).toStrictEqual(\"two\")", "8 mixed"),
        ("expect(5).toBeUndefined()", "8 5"),
        ("expect(5).toBeDefined()", "8 5"),
        ("expect(5).toBeNull()", "8 5"),
        ("expect(maybe).toBeNull()", "8 maybe"),
        ("expect(host).toBeUndefined()", "8 host"),
        ("expect(text).toBeGreaterThan(1)", "8 text"),
        ("expect(mixed).toBeLessThan(1)", "8 mixed"),
        ("expect(raw).toBeGreaterThanOrEqual(1)", "8 raw"),
        (
            "expect(flag ? 1 : 2n).toBeLessThanOrEqual(1)",
            "8 flag ? 1 : 2n",
        ),
        ("expect(2).toBeGreaterThan(text)", "27 text"),
        ("expect(2n).toBeLessThan(1)", "25 1"),
        ("expect(2).toBeLessThan(1n)", "24 1n"),
        ("expect(text).toBeCloseTo(1)", "8 text"),
        ("expect(2n).toBeCloseTo(2n)", "8 2n"),
        ("expect(1.5).toBeCloseTo(text)", "25 text"),
        ("expect(1.5).toBeCloseTo(1.5, text)", "30 text"),
        ("expect(5).toContain(5)", "8 5"),
        ("expect(flag ? list : 5).toContain(1)", "8 flag ? list : 5"),
        ("expect(list).toContain(text)", "24 text"),
        ("expect([1, 2]).toContain(\"a\")", "26 \"a\""),
        ("expect(text).toContain(1)", "24 1"),
        ("expect({ size: 2 }).toHaveLength(2)", "8 { size: 2 }"),
        (
            "expect({ length: text }).toHaveLength(2)",
            "8 { length: text }",
        ),
        (
            "expect(flag ? list : 5).toHaveLength(2)",
            "8 flag ? list : 5",
        ),
        ("expect(list).toHaveLength(text)", "27 text"),
        ("expect(text).toMatch(text)", "22 text"),
        ("expect(text).toMatch(host)", "22 host"),
        ("expect(text).toMatch((/a/v))", "22 (/a/v)"),
        ("expect(5).toMatch(/5/v)", "8 5"),
        ("expect(text).toBeInstanceOf(text)", "29 text"),
        ("expect(1).toThrow()", "8 1"),
        (
            "expect(flag ? fail : 1).toThrow(Error)",
            "8 flag ? fail : 1",
        ),
        ("expect(fail).toThrow(text)", "22 text"),
        ("expect(fail).toThrow(fail)", "22 fail"),
    ] {
        assert_eq!(of(assertion), [format!("E138 @2:{at}")], "{assertion}");
    }
}

#[test]
fn to_throw_calls_its_subject_with_nothing() {
    assert_eq!(
        found("const parse = (from = \"\") => {\n  throw new TypeError(from)\n}\nexpect(parse).toThrow(TypeError)\nexpect(() => parse(\"a\")).toThrow(TypeError)\n"),
        ["E138 @4:8 parse"],
        "a parameter with a default is a parameter"
    );
    assert_eq!(
        found("const count = (...rest) => rest.length\nconsole.log(count(1))\nexpect(count).toThrow()\n"),
        ["E138 @3:8 count"],
        "and so is a rest"
    );
}

#[test]
fn types_that_share_no_value_are_e105_and_truth_of_no_boolean_is_e102() {
    for (assertion, at) in [
        ("expect(text).toBe(1)", "E105 @2:19 1"),
        ("expect(list).toEqual(text)", "E105 @2:22 text"),
        ("expect(1).toStrictEqual(undefined)", "E105 @2:25 undefined"),
        ("expect(text).not.toBe(1)", "E105 @2:23 1"),
        ("expect(text).toBeTruthy()", "E102 @2:8 text"),
        ("expect(0).toBeFalsy()", "E102 @2:8 0"),
        (
            "expect(flag ? flag : 1).toBeTruthy()",
            "E102 @2:8 flag ? flag : 1",
        ),
        ("expect(raw).toBeTruthy()", "E102 @2:8 raw"),
    ] {
        assert_eq!(of(assertion), [at], "{assertion}");
    }
}

#[test]
fn what_is_no_part_of_the_api_is_e204_and_a_wrong_count_e136() {
    for (assertion, at) in [
        ("expect(1).toMatchSnapshot()", "E204 @2:11 toMatchSnapshot"),
        (
            "expect(fail).toHaveBeenCalled()",
            "E204 @2:14 toHaveBeenCalled",
        ),
        (
            "expect(1).not.toMatchObject({})",
            "E204 @2:15 toMatchObject",
        ),
        ("expect(1).never.toBe(1)", "E204 @2:11 never"),
        ("expect(1).not.only.toBe(text)", "E204 @2:15 only"),
        ("expect(1).toBe()", "E136 @2:1 expect(1).toBe()"),
        ("expect(1).toBe(1, 2)", "E136 @2:1 expect(1).toBe(1, 2)"),
        (
            "expect(maybe).toBeUndefined(1)",
            "E136 @2:1 expect(maybe).toBeUndefined(1)",
        ),
        (
            "expect(1.5).toBeCloseTo()",
            "E136 @2:1 expect(1.5).toBeCloseTo()",
        ),
        (
            "expect(1.5).toBeCloseTo(1, 2, 3)",
            "E136 @2:1 expect(1.5).toBeCloseTo(1, 2, 3)",
        ),
        (
            "expect(fail).toThrow(Error, 1)",
            "E136 @2:1 expect(fail).toThrow(Error, 1)",
        ),
        ("expect().toBeUndefined()", "E136 @2:1 expect()"),
        ("expect(1, 2).toBe(1)", "E136 @2:1 expect(1, 2)"),
    ] {
        assert_eq!(of(assertion), [at], "{assertion}");
    }
}

#[test]
fn an_assertion_is_of_the_narrowed_subject() {
    assert_eq!(
        found("it(\"a\", () => {\n  if (maybe !== undefined) {\n    expect(maybe).toBe(1)\n  }\n  if (typeof mixed === \"string\") {\n    expect(mixed).toHaveLength(3)\n    expect(mixed).toBe(2)\n  }\n  expect(mixed).toHaveLength(3)\n})\n"),
        ["E105 @7:24 2", "E138 @9:10 mixed"],
        "what the test of it leaves, there and nowhere else"
    );
}

#[test]
fn resolves_and_rejects_are_for_a_promise_and_give_one() {
    assert_eq!(
        found("it(\"a\", async () => {\n  await expect(p).resolves.toBe(1)\n  await expect(p).resolves.not.toBe(2)\n  await expect(p).rejects.toThrow(TypeError)\n  await expect(p).rejects.toThrow()\n  await expect(p).rejects.toBeInstanceOf(Error)\n  await expect(p).rejects.toBe(text)\n  await expect(Promise.resolve(p)).resolves.toBe(1)\n  return expect(p).resolves.toBe(1)\n})\n"),
        NONE
    );
    assert_eq!(
        found("it(\"a\", async () => {\n  await expect(p).resolves.toBe(text)\n  await expect(1).resolves.toBe(1)\n  await expect(flag ? p : 1).rejects.toThrow()\n  await expect(p).rejects.toThrow(text)\n  await expect(p).rejects.toBeGreaterThan(1)\n  await expect(p).resolves.nope()\n  await expect(p).resolves.toBe()\n})\n"),
        [
            "E105 @2:33 text",
            "E138 @3:16 1",
            "E138 @4:16 flag ? p : 1",
            "E138 @5:35 text",
            "E138 @6:16 p",
            "E204 @7:28 nope",
            "E136 @8:9 expect(p).resolves.toBe()"
        ],
        "what it resolves to is the subject; what it rejects with may be anything"
    );
    assert_eq!(
        found("it(\"a\", async () => {\n  expect(p).resolves.toBe(1)\n  await expect(1).toBe(1)\n  await p\n})\n"),
        ["E113 @2:3 expect(p).resolves.toBe(1)", "E119 @3:9 expect(1).toBe(1)"],
        "an assertion on a promise is awaited, and no other is"
    );
}

#[test]
fn a_group_a_test_and_a_hook_take_a_name_and_a_body() {
    assert_eq!(
        found("describe(\"a\", () => {\n  it(\"b\", () => {\n    expect(1).toBe(1)\n  })\n  it.skip(text, fail)\n  describe.only(`c ${text}`, () => {})\n})\nbeforeEach(() => {})\nafterEach(fail)\nbeforeAll(async () => {\n  await p\n})\nafterAll(unknownName)\nit(\"d\", unknownName)\nit(unknownName, () => {})\n"),
        NONE
    );
    assert_eq!(
        found("it(\"a\")\nit()\ndescribe(\"a\", () => {}, 1)\nbeforeEach()\nafterAll(fail, 1)\nit.only(\"b\")\n"),
        [
            "E136 @1:1 it(\"a\")",
            "E136 @2:1 it()",
            "E136 @3:1 describe(\"a\", () => {}, 1)",
            "E136 @4:1 beforeEach()",
            "E136 @5:1 afterAll(fail, 1)",
            "E136 @6:1 it.only(\"b\")"
        ]
    );
    assert_eq!(
        found("it(1, () => {})\ndescribe(mixed, () => {})\nit(\"a\", (done) => {})\nit(\"b\", 1)\nit(\"c\", (a = 1) => a)\nbeforeEach(text)\nafterEach((...all) => all)\nit.skip(\"d\", (done) => {})\nbeforeAll(flag ? fail : 1)\n"),
        [
            "E138 @1:4 1",
            "E138 @2:10 mixed",
            "E138 @3:9 (done) => {}",
            "E138 @4:9 1",
            "E138 @5:9 (a = 1) => a",
            "E138 @6:12 text",
            "E138 @7:11 (...all) => all",
            "E138 @8:14 (done) => {}",
            "E138 @9:11 flag ? fail : 1"
        ]
    );
}

#[test]
fn only_a_call_of_the_name_is_a_test() {
    assert_eq!(
        found("it(\"a\", fail)(\"b\")\n"),
        ["E139 @1:1 it(\"a\", fail)"],
        "what a test gives is not `it`"
    );
}

#[test]
fn the_findings_say_what_is_asked() {
    let told = |body: &str| told_in("a.test.js", body);
    assert_eq!(
        told("expect(maybe).toBe(1)\nexpect(text).toBe(1)\nexpect(5).toBeNull()\nexpect(5).toBeDefined()\n"),
        [
            "E138 @1:8 maybe -- `maybe` may be a `undefined`, which is never a `int32`: tell it apart before the assertion (SPEC.md §10.4)",
            "E105 @2:19 1 -- a `string` and a `1` share no value: `toBe` never holds (SPEC.md §4.1)",
            "E138 @3:8 5 -- `5` is a `5`, which is never `null`: `toBeNull` says nothing of it (SPEC.md §10.2)",
            "E138 @4:8 5 -- `5` is a `5`, which is never `undefined`: `toBeDefined` says nothing of it (SPEC.md §10.2)"
        ]
    );
    assert_eq!(
        told("expect(2n).toBeLessThan(1)\nexpect(2).toBeLessThan(text)\nexpect(1.5).toBeCloseTo(1, 2, 3)\nexpect(1).toBe()\nit(\"a\")\nbeforeEach()\n"),
        [
            "E138 @1:25 1 -- `toBeLessThan` on a bigint takes a bigint: this is a `1` (SPEC.md §10.2)",
            "E138 @2:24 text -- `toBeLessThan` on a number takes a number: this is a `string` (SPEC.md §10.2)",
            "E136 @3:1 expect(1.5).toBeCloseTo(1, 2, 3) -- `toBeCloseTo` takes 1 to 2 argument(s) and is passed 3 (SPEC.md §10.2)",
            "E136 @4:1 expect(1).toBe() -- `toBe` takes 1 argument(s) and is passed 0 (SPEC.md §10.2)",
            "E136 @5:1 it(\"a\") -- `it` takes a name and a body and is passed 1 argument(s) (SPEC.md §10.2)",
            "E136 @6:1 beforeEach() -- `beforeEach` takes a body and is passed 0 argument(s) (SPEC.md §10.2)"
        ]
    );
}

#[test]
fn an_async_body_that_never_awaits_is_e303() {
    assert_eq!(
        found("it(\"a\", async () => {\n  expect(1).toBe(1)\n})\nbeforeEach(async () => {})\ndescribe.skip(\"b\", async () => {})\nconst other = async () => 1\nrun(async () => 1)\no.it(\"c\", async () => {})\n"),
        [
            "E303 @1:9 async",
            "E303 @4:12 async",
            "E303 @5:20 async",
            "E118 @6:15 async",
            "E118 @7:5 async",
            "E118 @8:11 async"
        ],
        "of a test, a hook and a group; any other function is E118 as before"
    );
    let told = told_in("a.test.js", "it(\"a\", async () => {})\n");
    assert_eq!(
        told,
        ["E303 @1:9 async -- this `async` body of a `it` never awaits: the runner waits for a promise nothing is in; drop `async`, or `await` what the test makes (SPEC.md §8.1)"]
    );
}

#[test]
fn a_fake_of_a_global_is_what_the_global_is() {
    assert_eq!(
        found("const real = fetch\nconst fake = () => Promise.resolve(new Response(\"x\"))\nfetch = fake\nfetch = real\nlet own = 1\nown = text\nunknownName = 1\nfetch = unknownName\nfetch += 1\nconsole.log(own)\n")
            .iter()
            .filter(|found| !found.starts_with("E138 @9") && !found.starts_with("E138 @6"))
            .collect::<Vec<_>>(),
        NONE
    );
    assert_eq!(
        found("console.log(fetch === 1)\n"),
        ["E105 @1:19 ==="],
        "only an assignment puts a fake in its place"
    );
    assert_eq!(
        told_in("a.test.js", "fetch = 1\nfetch = () => 1\n"),
        [
            "E138 @1:9 1 -- a `1` is put in the place of `fetch`, which is a `(a: string | Request | URL, b?: unknown): Promise<Response>`: a fake is what the global is (SPEC.md §10.3)",
            "E138 @2:9 () => 1 -- a `(): int32` is put in the place of `fetch`, which is a `(a: string | Request | URL, b?: unknown): Promise<Response>`: a fake is what the global is (SPEC.md §10.3)"
        ]
    );
}

#[test]
fn only_a_test_file_has_the_api() {
    let body = "it(1, (done) => {})\nexpect(5).toBeNull()\nexpect(1).nope()\nit(\"a\", async () => {})\nfetch = 1\n";
    let told = told_in("a.js", body);
    assert_eq!(
        told.iter().map(|told| &told[..4]).collect::<Vec<_>>(),
        ["E118"],
        "elsewhere the names are no globals, which the binder says"
    );
    assert_eq!(
        found("const expect = (a) => ({ toBe: (b) => a === b, nope: () => a })\nconst it = (a, b) => [a, b]\nconst x = expect(1).nope()\nconst y = it(1, 2)\nconst o = { expect, it }\nconst z = o.expect(1).nope()\nconsole.log(x, y, z, expect(1).toBe(text), o.it(1, 2))\n"),
        NONE,
        "what the file declares is its own"
    );
}
