//! STORIES.md US-118: errors and the result-object pattern (SPEC.md §3.6).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{check_expressions, infer_bindings, Facts};
use sjs_syntax::parse;
use sjs_types::{ClassId, Printer, Types};

struct Checked {
    /// `name: type` of each declaration that has a type.
    types: Vec<(String, String)>,
    /// `CODE @line:column` of each finding.
    found: Vec<String>,
    messages: Vec<String>,
}

impl Checked {
    /// The type of the declaration `name`: `?` for one that has none.
    fn of(&self, name: &str) -> &str {
        let found = self.types.iter().find(|(declared, _)| declared == name);
        found.map_or("?", |(_, ty)| ty.as_str())
    }
}

fn checked(text: &str) -> Checked {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    let name = |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
    let printer = Printer::new(&types, &name);
    let declared = facts.declarations.iter();
    // What the ambient library declares is no declaration of the file.
    let types = declared
        .filter_map(|(&at, &ty)| {
            Some((
                bindings.declarations.get(at)?.name.clone(),
                printer.print(ty),
            ))
        })
        .collect();
    let found = diagnostics
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{}",
                d.code, d.span.start.line, d.span.start.column
            )
        })
        .collect();
    let messages = diagnostics.iter().map(|d| d.message.clone()).collect();
    Checked {
        types,
        found,
        messages,
    }
}

const NONE: [&str; 0] = [];

fn found(text: &str) -> Vec<String> {
    checked(text).found
}

#[test]
fn only_an_error_is_thrown() {
    assert_eq!(
        found("class Failure extends Error {\n  code = 1\n}\nclass Deeper extends Failure {}\nfunction f(n) {\n  if (n === 0) {\n    throw new Error(\"none\")\n  }\n  if (n === 1) {\n    throw new Failure(\"one\")\n  }\n  if (n === 2) {\n    throw new Deeper(\"two\")\n  }\n  if (n === 3) {\n    throw new TypeError(\"three\")\n  }\n  const either = n === 4 ? new Failure(\"four\") : new RangeError(\"more\")\n  throw either\n}\nf(5)\n"),
        NONE
    );
    let c = checked("class Plain {\n  message = \"no\"\n}\nfunction f(n) {\n  if (n === 0) {\n    throw \"text\"\n  }\n  if (n === 1) {\n    throw new Plain()\n  }\n  if (n === 2) {\n    throw { message: \"shape\" }\n  }\n  if (n === 3) {\n    throw n\n  }\n  const either = n === 4 ? new Error(\"four\") : undefined\n  throw either\n}\nf(5)\n");
    assert_eq!(
        c.found,
        [
            "E130 @6:11",
            "E130 @9:11",
            "E130 @12:11",
            "E130 @15:11",
            "E130 @18:9"
        ]
    );
    assert_eq!(
        [&c.messages[1], &c.messages[4]],
        [
            "a `Plain` is thrown: only an `Error`, or an instance of a class that extends it, is (SPEC.md §3.6)",
            "a `undefined` is thrown: only an `Error`, or an instance of a class that extends it, is (SPEC.md §3.6)"
        ]
    );
    // What has no type yet, and what may be anything, are not judged.
    assert_eq!(
        found("import { made } from \"./made.js\"\nfunction f(n) {\n  if (n === 0) {\n    throw made()\n  }\n  throw JSON.parse(\"1\")\n}\nf(1)\n"),
        NONE
    );
}

#[test]
fn what_is_caught_may_be_anything() {
    let c = checked("function f(run) {\n  try {\n    run()\n  } catch (e) {\n    const whole = e\n    if (e instanceof Error) {\n      const told = e\n      return e.message\n    }\n    if (typeof e === \"string\") {\n      return e.toUpperCase()\n    }\n    throw e\n  }\n  return \"\"\n}\nexport const r = f(() => 1)\n");
    assert_eq!(c.found, NONE);
    assert_eq!(
        [c.of("whole"), c.of("told"), c.of("f")],
        ["unknown", "Error", "(a: (): int32): string"],
        "thrown on as it was caught; an `Error` once it is told to be one"
    );
}

#[test]
fn what_is_caught_is_told_before_it_is_read() {
    let c = checked("function f(run) {\n  try {\n    run()\n  } catch (e) {\n    run(e.message)\n    run(e[0])\n    e()\n    run(e?.code)\n    run(e, `${typeof e}`)\n    const copy = e\n    run(copy.message)\n    e(1 + \"a\")\n  }\n  return \"\"\n}\nexport const r = f(() => 1)\n");
    assert_eq!(
        c.found,
        [
            "E131 @5:9",
            "E131 @6:9",
            "E131 @7:5",
            "E131 @8:9",
            "E137 @11:14",
            "E131 @12:5",
            "E138 @12:9"
        ],
        "one finding for each; a copy is an `unknown` like another, and what a call is passed is judged for itself"
    );
    assert_eq!(
        [&c.messages[0], &c.messages[2]],
        [
            "`e` is read from before anything says what was caught: test it first, `e instanceof Error` (SPEC.md §3.6)",
            "`e` is called before anything says what was caught: test it first, `e instanceof Error` (SPEC.md §3.6)"
        ]
    );
    // Once narrowed it is judged as what it is.
    assert_eq!(
        found("const raw = JSON.parse(\"1\")\nfunction f(run) {\n  try {\n    run(raw.message)\n  } catch (e) {\n    if (typeof e === \"string\") {\n      throw e\n    }\n    if (e instanceof Error) {\n      return e.nope\n    }\n  }\n  return \"\"\n}\nexport const r = f(() => 1)\n"),
        ["E137 @4:13", "E130 @7:13", "E137 @10:16"],
        "another `unknown` is E137 as before; a string is no `Error` to throw"
    );
    // In a loop, what is caught anew is told anew.
    assert_eq!(
        found("function f(run) {\n  while (run()) {\n    try {\n      run()\n    } catch (e) {\n      run(e.message)\n      if (!(e instanceof Error)) {\n        continue\n      }\n      run(e.message)\n    }\n  }\n}\nf(() => true)\n"),
        ["E131 @6:11"]
    );
}

#[test]
fn a_result_is_told_apart_by_its_ok() {
    let head = "const flag = Math.random() < 0.5\nfunction parse(text) {\n  if (text === \"\") {\n    return { ok: false, error: \"empty\" }\n  }\n  return { ok: true, value: text.length }\n}\n";
    let c = checked(&format!("{head}function size() {{\n  const result = parse(flag ? \"a\" : \"\")\n  switch (result.ok) {{\n    case true: {{\n      return result.value\n    }}\n    case false: {{\n      return result.error.length\n    }}\n  }}\n}}\nexport const r = size()\n"));
    assert_eq!(c.found, NONE);
    assert_eq!(c.of("size"), "(): int32");
    assert_eq!(
        found(&format!("{head}function size() {{\n  const result = parse(flag ? \"a\" : \"\")\n  switch (result.ok) {{\n    case true: {{\n      return result.value\n    }}\n  }}\n  return result.value\n}}\nexport const r = size()\n")),
        ["E103 @10:11", "E137 @15:17"],
        "the failure is not dealt with, and has no value"
    );
}
