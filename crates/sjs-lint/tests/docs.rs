//! STORIES.md US-133: doc comments (SPEC.md §13.7).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{infer_bindings, Facts};
use sjs_lint::{
    check_docs, documentation, exports_of, read_doc, resolve, unclosed_examples, Exports, Known,
};
use sjs_syntax::{parse, TriviaKind};
use sjs_types::Types;
use std::collections::BTreeMap;

const NONE: [&str; 0] = [];

/// A tag as a test reads it: its name, its text, its code, where it is and what is
/// written there.
type Read<'a> = (&'a str, &'a str, Option<&'a str>, (u32, u32), &'a str);

fn source(path: &str, text: &str) -> SourceFile {
    SourceFile::new(path, text.as_bytes().to_vec()).expect("a source")
}

/// `CODE @line:column text -- message` of each finding of `entry.js`, which may name
/// the modules given.
fn told_with(text: &str, others: &[(&str, &str)]) -> Vec<String> {
    let exports: BTreeMap<String, Exports> = others
        .iter()
        .map(|(path, text)| {
            let source = source(path, text);
            let (tree, _) = parse(&source);
            ((*path).to_owned(), exports_of(&source, &tree))
        })
        .collect();
    let source = source("entry.js", text);
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let known = Known {
        bindings: &bindings,
        facts: &facts,
        types: &types,
        exports: &exports,
    };
    let found = check_docs(&source, &tree, &known);
    assert!(found.iter().all(|found| found.path == "entry.js"));
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {} -- {}",
                d.code,
                d.span.start.line,
                d.span.start.column,
                source.slice(&d.span).unwrap_or_default(),
                d.message
            )
        })
        .collect()
}

fn told(text: &str) -> Vec<String> {
    told_with(text, &[])
}

/// The findings without their messages.
fn found(text: &str) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(" -- ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told(text).into_iter().map(cut).collect()
}

fn found_with(text: &str, others: &[(&str, &str)]) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(" -- ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told_with(text, others).into_iter().map(cut).collect()
}

/// A doc comment of the lines given, above `below`.
fn doc(lines: &[&str], below: &str) -> String {
    let body: Vec<String> = lines.iter().map(|line| format!(" * {line}\n")).collect();
    format!("/**\n{} */\n{below}\n", body.concat())
}

#[test]
fn a_doc_comment_is_read_into_its_summary_its_description_and_its_tags() {
    let text = "/**\n * The summary,\n * on two lines.\n *\n * The description.\n *\n * More of it.\n *\n * @param a  The first,\n *   on two lines.\n * @returns Something.\n * @example\n * ```js\n * expect(f(1)).toBe(1)\n *\n *   f(2)\n * ```\n * @since 1.0\n */\nconst a = 1\n";
    let source = source("a.js", text);
    let (tree, _) = parse(&source);
    let comment = &tree.tokens()[0].leading[0];
    assert!(matches!(comment.kind, TriviaKind::DocComment { .. }));
    let doc = read_doc(&source, comment);
    assert_eq!(doc.summary, "The summary, on two lines.");
    assert_eq!(doc.description, "The description. More of it.");
    assert!(!doc.unclosed);
    assert_eq!(doc.span, comment.span);
    let tags: Vec<Read<'_>> = doc
        .tags
        .iter()
        .map(|tag| {
            (
                tag.name.as_str(),
                tag.text.as_str(),
                tag.code.as_deref(),
                (tag.at.start.line, tag.at.start.column),
                source.slice(&tag.at).unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        tags,
        [
            (
                "param",
                "a  The first, on two lines.",
                None,
                (9, 4),
                "@param"
            ),
            ("returns", "Something.", None, (11, 4), "@returns"),
            (
                "example",
                "",
                Some("expect(f(1)).toBe(1)\n\n  f(2)\n"),
                (12, 4),
                "@example"
            ),
            ("since", "1.0", None, (18, 4), "@since")
        ]
    );
    assert_eq!(doc.tagged("param").count(), 1);
    assert_eq!(doc.tagged("see").count(), 0);
}

#[test]
fn a_doc_comment_on_one_line_or_without_stars_is_read_the_same() {
    let read = |text: &str| {
        let source = source("a.js", text);
        let (tree, _) = parse(&source);
        let doc = read_doc(&source, &tree.tokens()[0].leading[0]);
        let tags: Vec<String> = doc
            .tags
            .iter()
            .map(|tag| format!("{}={}@{}", tag.name, tag.text, tag.at.start.column))
            .collect();
        (doc.summary, doc.description, tags.join(","), doc.unclosed)
    };
    let nothing = String::new();
    assert_eq!(
        read("/** One line. */\nconst a = 1\n"),
        (
            "One line.".to_owned(),
            nothing.clone(),
            nothing.clone(),
            false
        )
    );
    assert_eq!(
        read("/** @since 2 */\nconst a = 1\n"),
        (
            nothing.clone(),
            nothing.clone(),
            "since=2@5".to_owned(),
            false
        )
    );
    assert_eq!(
        read("/***/\nconst a = 1\n"),
        (nothing.clone(), nothing.clone(), nothing.clone(), false)
    );
    assert_eq!(
        read("/**\n  No stars.\n\n  More.\n  @see ./a.js#b\n*/\nconst a = 1\n"),
        (
            "No stars.".to_owned(),
            "More.".to_owned(),
            "see=./a.js#b@3".to_owned(),
            false
        )
    );
    assert_eq!(
        read("/**\n *\n *\n * After blank lines.\n *\n *\n * Then this.\n */\nconst a = 1\n"),
        (
            "After blank lines.".to_owned(),
            "Then this.".to_owned(),
            nothing.clone(),
            false
        )
    );
    assert_eq!(
        read("/**\n * A summary.\n * ```\n * @param in a fence is no tag\n * ```\n * @deprecated\n */\nconst a = 1\n"),
        ("A summary.".to_owned(), nothing.clone(), "deprecated=@4".to_owned(), false),
        "a fence before any tag is prose that is not kept"
    );
    assert!(
        read("/**\n * @example\n * ```js\n * f(\"*/\nconst a = 1\n").3,
        "a comment that ends in a fence"
    );
}

#[test]
fn a_specifier_is_resolved_from_the_module_that_names_it() {
    assert_eq!(resolve("entry.js", "./lib.js"), "lib.js");
    assert_eq!(resolve("src/a/entry.js", "./lib.js"), "src/a/lib.js");
    assert_eq!(resolve("src/a/entry.js", "../lib.js"), "src/lib.js");
    assert_eq!(
        resolve("src/a/entry.js", "../../b/./c/lib.js"),
        "b/c/lib.js"
    );
    assert_eq!(resolve("entry.js", "./a//b.js"), "a/b.js");
    assert_eq!(
        resolve("entry.js", "../lib.js"),
        "lib.js",
        "no further up than the top"
    );
}

#[test]
fn a_module_exports_its_names_and_says_which_are_deprecated() {
    let of = |text: &str| {
        let source = source("a.js", text);
        let (tree, _) = parse(&source);
        let exports = exports_of(&source, &tree);
        let join = |names: &std::collections::BTreeSet<String>| {
            names.iter().cloned().collect::<Vec<_>>().join(",")
        };
        (join(&exports.names), join(&exports.deprecated))
    };
    assert_eq!(of(""), (String::new(), String::new()));
    assert_eq!(
        of("/** @deprecated */\nexport const A = 1\n/** fine */\nexport function f() {}\nexport class C {}\nexport let l = 2\nconst hidden = 3\n"),
        ("A,C,f,l".to_owned(), "A".to_owned())
    );
    assert_eq!(
        of("/** @deprecated */\nconst a = 1\n/** @deprecated */\nfunction f() {}\nconst b = 2\nexport { a, f as g, b as c }\nexport { a as again }\n"),
        ("a,again,c,g".to_owned(), "a,again,g".to_owned()),
        "a name of a list is deprecated where it is declared, by the name it is exported as"
    );
    assert_eq!(
        of("/** @deprecated */\nconst a = 1\nexport { a as b } from \"./x.js\"\nimport { c } from \"./y.js\"\nexport { c }\n"),
        ("b,c".to_owned(), String::new()),
        "what comes from another module is deprecated there"
    );
    assert_eq!(
        of("/** @deprecated */\n\nexport const A = 1\n/** @deprecated */\n// between\nexport const B = 2\n"),
        ("A,B".to_owned(), String::new()),
        "a comment that floats marks nothing"
    );
}

#[test]
fn an_example_that_ends_its_comment_is_e403_at_the_end() {
    let of = |text: &str| {
        let source = source("a.js", text);
        let (tree, _) = parse(&source);
        let found = unclosed_examples(&source, &tree);
        let places: Vec<String> = found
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
            .collect();
        (places, found.first().map(|d| d.message.clone()))
    };
    let (places, message) = of(
        "/**\n * @example\n * ```js\n * expect(f(\"**/*.js\")).toBe(1)\n * ```\n */\nconst a = 1\n",
    );
    assert_eq!(places, ["E403 @4:15 */"]);
    assert_eq!(
        message.as_deref(),
        Some("`*/` ends the comment here, inside an example: the rest of the example would be code; write the example without `*/` (SPEC.md §13.7)")
    );
    assert_eq!(
        of("/**\n * @example\n * ```js\n * expect(1).toBe(1)\n * ```\n */\nconst a = 1\n/* ``` */\n// ```\nconst b = 2\n").0,
        NONE,
        "a fence that is closed, and a comment that is no doc comment"
    );
    assert_eq!(
        of("/** ``` */\nconst a = 1\n/**\n * ```\n * one\n * ```\n * ```\n */\nconst b = 2\n").0,
        ["E403 @1:9 */", "E403 @8:2 */"]
    );
}

#[test]
fn a_tag_the_language_does_not_have_is_e401() {
    assert_eq!(
        told(&doc(&["A constant.", "", "@author someone"], "const a = 1")),
        ["E401 @4:4 @author -- `@author` is no tag of a doc comment: the tags are `@param`, `@returns`, `@throws`, `@field`, `@example`, `@see`, `@deprecated` and `@since` (SPEC.md §13.7)"]
    );
    assert_eq!(
        found("/** @return x */\n\n/** @type {number} */\nconst a = 1\nfunction f() {\n  /** @private */\n  return a\n}\n"),
        ["E401 @1:5 @return", "E401 @3:5 @type", "E401 @6:7 @private"],
        "in any doc comment, wherever it is"
    );
    assert_eq!(
        found("/** @since 1 @deprecated mail a@b.c */\nconst a = 1\n/* @author x */\n// @author y\nconst b = `@author`\n"),
        NONE,
        "a tag starts a line of a doc comment"
    );
}

#[test]
fn a_param_names_a_parameter() {
    let function = "export function f(a, { b, c: d }, [e], g = 1, ...rest) {}";
    assert_eq!(
        found(&doc(
            &[
                "F.",
                "",
                "@param a A.",
                "@param options O.",
                "@param options.b B.",
                "@param options.c C.",
                "@param g G.",
                "@param rest R."
            ],
            function
        )),
        NONE
    );
    assert_eq!(
        told(&doc(&["F.", "", "@param a A.", "@param options O.", "@param g G.", "@param rest R.", "@param x X.", "@param options.d D.", "@param options.b.deep E.", "@param a.b F.", "@param"], function)),
        [
            "E402 @8:4 @param -- `@param x` names no parameter of `f`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)",
            "E402 @9:4 @param -- `@param options.d` names no parameter of `f`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)",
            "E402 @10:4 @param -- `@param options.b.deep` names no parameter of `f`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)",
            "E402 @11:4 @param -- `@param a.b` names no parameter of `f`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)",
            "E402 @12:4 @param -- `@param ` names no parameter of `f`: a parameter by its name, a pattern as `options`, a key of it as `options.key` (SPEC.md §13.7)"
        ]
    );
    assert_eq!(
        found(&doc(&["F.", "", "@param options.b B."], "function f(a) {}")),
        ["E402 @4:4 @param"],
        "a key of `options` needs a pattern"
    );
}

#[test]
fn an_exported_function_says_what_each_parameter_is() {
    assert_eq!(
        told(&doc(&["F.", "", "@param g G."], "export function f(a, { b }, g, ...rest) {}")),
        [
            "E402 @6:19 a -- the parameter `a` has no `@param`: an exported function says what each takes (SPEC.md §13.7)",
            "E402 @6:22 { b } -- the parameter `options` has no `@param`: an exported function says what each takes (SPEC.md §13.7)",
            "E402 @6:35 rest -- the parameter `rest` has no `@param`: an exported function says what each takes (SPEC.md §13.7)"
        ]
    );
    assert_eq!(
        found(&doc(
            &["F."],
            "export const f = (a) => {\n  console.log(a)\n}"
        )),
        ["E402 @4:19 a"],
        "an arrow that a constant holds"
    );
    assert_eq!(
        found(&format!(
            "{}export {{ f }}\n",
            doc(&["F."], "function f(a) {}")
        )),
        ["E402 @4:12 a"],
        "exported in a list"
    );
    assert_eq!(
        found(&doc(
            &["F.", "", "@param options.b B."],
            "export function f({ b }) {}"
        )),
        NONE,
        "a key of `options` says `options`"
    );
    assert_eq!(
        found(&format!(
            "{}{}",
            doc(&["F."], "function f(a) {}"),
            doc(&["G."], "const g = (a) => {\n  f(a)\n}")
        )),
        NONE,
        "what is not exported need not say"
    );
    assert_eq!(
        found(
            "/** A. */\nexport class A {\n  /** M. */\n  m(a) {}\n  /** S. */\n  set s(v) {}\n}\n"
        ),
        NONE,
        "nor a method of a class"
    );
    assert_eq!(
        found("/** A. */\nexport class A {\n  /**\n   * M.\n   *\n   * @param b B.\n   */\n  m(a) {}\n}\n"),
        ["E402 @6:6 @param"],
        "but what it says is right"
    );
}

#[test]
fn returns_is_there_when_a_value_is_given() {
    assert_eq!(
        told(&doc(&["F."], "export function f() {\n  return 1\n}")),
        ["E402 @4:17 f -- `f` gives a value and has no `@returns`: an exported function says what it gives (SPEC.md §13.7)"]
    );
    assert_eq!(
        told(&doc(
            &["F.", "", "@returns Nothing."],
            "export function f() {}"
        )),
        ["E402 @4:4 @returns -- `@returns` on `f`, which gives no value (SPEC.md §13.7)"]
    );
    for gives in [
        "export function f() {\n  return 1\n}",
        "export const f = () => 1",
        "export const f = async () => 1",
        "export async function f() {\n  await f()\n  return \"a\"\n}",
        "export function f(a) {\n  if (a) {\n    return a\n  }\n  return unknownName\n}",
        "export function* f() {\n  yield 1\n}",
    ] {
        let lines: &[&str] = if gives.contains("(a)") {
            &["F.", "", "@param a A.", "@returns R."]
        } else {
            &["F.", "", "@returns R."]
        };
        assert_eq!(found(&doc(lines, gives)), NONE, "{gives}");
    }
    for gives_none in [
        "export function f() {}",
        "export function f() {\n  return\n}",
        "export const f = () => {\n  console.log(1)\n}",
        "export async function f() {\n  await f()\n}",
        "export const f = async () => {\n  await f()\n}",
        "export function f() {\n  const g = () => 1\n  console.log(g)\n}",
        "export const f = () => console.log(1)",
    ] {
        assert_eq!(found(&doc(&["F."], gives_none)), NONE, "{gives_none}");
        assert_eq!(
            found(&doc(&["F.", "", "@returns R."], gives_none)),
            ["E402 @4:4 @returns"],
            "{gives_none}"
        );
    }
    assert_eq!(
        found(&doc(&["F."], "function f() {\n  return 1\n}")),
        NONE,
        "what is not exported need not say"
    );
    assert_eq!(
        found("/** A. */\nexport class A {\n  /**\n   * M.\n   *\n   * @returns R.\n   */\n  m() {}\n  /** N. */\n  n() {\n    return 1\n  }\n  /**\n   * G.\n   *\n   * @returns R.\n   */\n  get g() {\n    return this.n()\n  }\n  /**\n   * A.\n   *\n   * @returns R.\n   */\n  a = () => 1\n}\n"),
        ["E402 @26:3 a", "E402 @6:6 @returns"],
        "a method by whether it returns; a field that holds an arrow is one, and a public field"
    );
}

#[test]
fn throws_names_a_class_the_body_may_throw() {
    let thrower = "const check = (a) => {\n  if (a) {\n    throw new RangeError(\"a\")\n  }\n}\nfunction deeper(a) {\n  check(a)\n  deeper(a)\n}\n";
    assert_eq!(
        found(&format!(
            "{thrower}{}",
            doc(
                &["F.", "", "@throws TypeError T.", "@throws RangeError R."],
                "function f(a) {\n  if (a) {\n    throw new TypeError(\"a\")\n  }\n  deeper(a)\n}"
            )
        )),
        NONE,
        "itself, and through an arrow a constant holds, however deep"
    );
    assert_eq!(
        told(&doc(&["F.", "", "@throws TypeError T.", "@throws"], "function f(a) {\n  const g = () => {\n    throw new TypeError(\"a\")\n  }\n  const made = new TypeError(\"b\")\n  return [g, made, a]\n}")),
        [
            "E402 @4:4 @throws -- `@throws TypeError`: nothing `f` runs has a `throw new TypeError` (SPEC.md §13.7)",
            "E402 @5:4 @throws -- `@throws `: nothing `f` runs has a `throw new ` (SPEC.md §13.7)"
        ],
        "a function inside is not run, and a `new` is no `throw`"
    );
    assert_eq!(
        found(&format!(
            "{thrower}{}",
            doc(
                &["F.", "", "@throws TypeError T."],
                "function f(a) {\n  check(a)\n  throw a\n}"
            )
        )),
        ["E402 @13:4 @throws"],
        "what the functions it calls throw, and no other"
    );
    assert_eq!(
        found(&format!(
            "import {{ other }} from \"./o.js\"\n{}",
            doc(
                &["F.", "", "@throws TypeError T."],
                "function f(a) {\n  other(a)\n}"
            )
        )),
        NONE,
        "what the module does not hold may throw anything"
    );
    assert_eq!(
        found(&doc(
            &["F.", "", "@throws TypeError T."],
            "function f(a) {\n  a.b()\n  [a].map((c) => c)\n  new Map()\n}"
        )),
        ["E402 @4:4 @throws"],
        "a method is no function of the module"
    );
}

#[test]
fn a_field_names_a_public_field_and_an_exported_class_says_each() {
    let class =
        "export class A {\n  x = 0\n  static s = 1\n  #p = 2\n  m() {\n    return this.#p\n  }\n}";
    assert_eq!(
        found(&doc(&["A.", "", "@field x X.", "@field s S."], class)),
        NONE
    );
    assert_eq!(
        told(&doc(&["A.", "", "@field x X.", "@field #p P.", "@field m M.", "@field"], class)),
        [
            "E402 @5:4 @field -- `@field #p` names no public field of `A` (SPEC.md §13.7)",
            "E402 @6:4 @field -- `@field m` names no public field of `A` (SPEC.md §13.7)",
            "E402 @7:4 @field -- `@field ` names no public field of `A` (SPEC.md §13.7)",
            "E402 @11:10 s -- the field `s` has no `@field`: an exported class says what each public field is (SPEC.md §13.7)"
        ]
    );
    assert_eq!(
        found(&doc(&["A.", "", "@field y Y."], "class A {\n  x = 0\n}")),
        ["E402 @4:4 @field"],
        "a class that is not exported need not say, but what it says is right"
    );
    assert_eq!(found(&doc(&["A."], "class A {\n  x = 0\n}")), NONE);
    assert_eq!(
        found(&format!(
            "{}export {{ A }}\n",
            doc(&["A."], "class A {\n  x = 0\n}")
        )),
        ["E402 @5:3 x"],
        "exported in a list"
    );
}

#[test]
fn a_tag_of_a_function_or_of_a_class_is_on_one() {
    assert_eq!(
        told(&doc(&["A.", "", "@param a A.", "@returns R.", "@throws T", "@field f F.", "@since 1", "@deprecated"], "export const A = 1")),
        [
            "E402 @4:4 @param -- `@param` is a tag of a function: this comment documents none (SPEC.md §13.7)",
            "E402 @5:4 @returns -- `@returns` is a tag of a function: this comment documents none (SPEC.md §13.7)",
            "E402 @6:4 @throws -- `@throws` is a tag of a function: this comment documents none (SPEC.md §13.7)",
            "E402 @7:4 @field -- `@field` is a tag of a class: this comment documents none (SPEC.md §13.7)"
        ]
    );
    assert_eq!(
        found(&doc(
            &["A.", "", "@param a A.", "@returns R.", "@field x X."],
            "class A {\n  x = 0\n}"
        )),
        ["E402 @4:4 @param", "E402 @5:4 @returns"]
    );
    assert_eq!(
        found(&doc(&["F.", "", "@field x X."], "function f() {}")),
        ["E402 @4:4 @field"]
    );
    assert_eq!(
        found(
            "/**\n * The module.\n *\n * @param a A.\n * @since 1\n */\n\n/** A. */\nconst a = 1\n"
        ),
        ["E402 @4:4 @param"],
        "the comment of a module documents no function"
    );
    assert_eq!(
        found("/**\n * F.\n *\n * @param a A.\n */\n\nfunction f(a) {}\nif (f) {\n  /**\n   * G.\n   *\n   * @returns R.\n   */\n  f(1)\n}\n"),
        ["E402 @4:4 @param", "E402 @12:6 @returns"],
        "nor one that floats"
    );
}

#[test]
fn an_example_is_a_fenced_block_that_asserts() {
    assert_eq!(
        found(&doc(
            &["A.", "", "@example", "```js", "expect(A).toBe(1)", "```"],
            "const A = 1"
        )),
        NONE
    );
    assert_eq!(
        told(&doc(&["A.", "", "@example", "```js", "console.log(A)", "```", "@example A is 1"], "const A = 1")),
        [
            "E301 @4:4 @example -- this example asserts nothing: an example is a test, and has an `expect(…)` (SPEC.md §13.7)",
            "E402 @8:4 @example -- an `@example` is a fenced `js` block after the tag (SPEC.md §13.7)"
        ]
    );
    assert_eq!(
        found(
            "/**\n * The module.\n *\n * @example\n * ```js\n * f()\n * ```\n */\n\nconst a = 1\n"
        ),
        ["E301 @4:4 @example"],
        "wherever the comment is"
    );
}

#[test]
fn a_see_names_an_export_of_a_module() {
    let lib = [
        (
            "lib.js",
            "/** A. */\nexport const A = 1\nconst b = 2\nexport { b as c }\n",
        ),
        ("deep/more.js", "export const M = 1\n"),
    ];
    assert_eq!(
        found_with(
            &doc(
                &[
                    "X.",
                    "",
                    "@see ./lib.js#A",
                    "@see ./lib.js#c  and more words",
                    "@see ./deep/more.js#M",
                    "@see ./deep/../lib.js#A",
                    "@see ./unknown.js#whatever",
                    "@see ../outside.js#x"
                ],
                "const x = 1"
            ),
            &lib
        ),
        NONE,
        "what a module that is not known exports is not asked"
    );
    assert_eq!(
        told_with(&doc(&["X.", "", "@see ./lib.js#b", "@see ./lib.js", "@see lib.js#A", "@see ./lib#A", "@see ./lib.js#", "@see", "@see https://example.com/a.js#b"], "const x = 1"), &lib),
        [
            "E402 @4:4 @see -- `@see ./lib.js#b`: `./lib.js` exports no `b` (SPEC.md §13.7)",
            "E402 @5:4 @see -- `@see ./lib.js` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)",
            "E402 @6:4 @see -- `@see lib.js#A` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)",
            "E402 @7:4 @see -- `@see ./lib#A` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)",
            "E402 @8:4 @see -- `@see ./lib.js#` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)",
            "E402 @9:4 @see -- `@see ` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)",
            "E402 @10:4 @see -- `@see https://example.com/a.js#b` names no export: it is written `@see ./module.js#name` (SPEC.md §13.7)"
        ]
    );
}

#[test]
fn a_call_of_what_is_deprecated_is_s030() {
    let text = "/** @deprecated */\nconst old = () => 1\n/** @deprecated */\nfunction older() {}\n/** @deprecated */\nclass Old {}\n/** Fine. */\nconst fine = () => 2\nconst a = [old(), older(), new Old(), fine(), old, Old]\nconst b = new Old\nconsole.log(a, b, old.length, (old)(), o.old())\n";
    assert_eq!(
        told(text),
        [
            "S030 @9:12 old -- `old` is deprecated: its doc comment says what to call in its stead (SPEC.md §13.7)",
            "S030 @9:19 older -- `older` is deprecated: its doc comment says what to call in its stead (SPEC.md §13.7)",
            "S030 @9:32 Old -- `Old` is deprecated: its doc comment says what to call in its stead (SPEC.md §13.7)",
            "S030 @10:15 Old -- `Old` is deprecated: its doc comment says what to call in its stead (SPEC.md §13.7)"
        ],
        "a call and a `new` by the name; a read is no call"
    );
    let lib = [("lib.js", "/** @deprecated */\nexport const old = () => 1\n/** Fine. */\nexport const fine = () => 2\n/** @deprecated */\nconst inner = () => 3\nexport { inner as outer }\n")];
    assert_eq!(
        found_with("import { old, fine, outer as mine, old as again } from \"./lib.js\"\nimport { old as other } from \"./unknown.js\"\nimport * as ns from \"./lib.js\"\nconsole.log(old(), fine(), mine(), again(), other(), ns.old())\n", &lib),
        ["S030 @4:13 old", "S030 @4:28 mine", "S030 @4:36 again"],
        "what a module that is known deprecates, by the name it is imported as"
    );
    assert_eq!(
        found("/** @deprecated */\n\nconst floats = () => 1\nfloats()\nfunction f(old) {\n  return old()\n}\n"),
        NONE,
        "a comment that floats marks nothing"
    );
}

#[test]
fn throws_follows_the_functions_of_the_module_and_no_further() {
    assert_eq!(
        found(&format!(
            "function quiet() {{}}\n{}",
            doc(
                &["F.", "", "@throws TypeError T."],
                "function f() {\n  quiet()\n}"
            )
        )),
        ["E402 @5:4 @throws"],
        "a function of the module that throws nothing"
    );
    assert_eq!(
        found(&format!(
            "import {{ other }} from \"./o.js\"\nconst through = () => other()\n{}",
            doc(
                &["F.", "", "@throws TypeError T."],
                "function f() {\n  through()\n}"
            )
        )),
        NONE,
        "what a function it calls calls may throw anything"
    );
}

#[test]
fn a_bare_return_gives_no_value() {
    assert_eq!(
        found("/** A. */\nclass A {\n  /**\n   * B.\n   *\n   * @returns R.\n   */\n  b() {\n    return\n  }\n  /**\n   * C.\n   *\n   * @returns R.\n   */\n  c() {\n    return 1\n  }\n}\n"),
        ["E402 @6:6 @returns"]
    );
}

/// US-154: what documentation reads of a module.
#[test]
fn the_documentation_of_a_module_is_its_comment_and_its_documented_declarations() {
    let text = "/**\n * The module.\n *\n * More of it.\n */\n\n/** A floating one. */\n\n/** One. */\nexport const ONE = 1\n\n/** Hidden. */\nconst helper = () => ONE\n\nconst bare = 2\n\n/**\n * A class.\n */\nexport class Thing {\n  /** A method. */\n  go() {\n    /** Inside. */\n    const inner = 1\n    return inner\n  }\n}\n\n/** Listed. */\nconst listed = helper() + bare\n\n/** Floats lower down. */\n\nexport { listed as shown }\nexport { other } from \"./other.js\"\n";
    let source = source("entry.js", text);
    let (tree, _) = parse(&source);
    let read = documentation(&source, &tree);
    let module = read.module.expect("the comment of the module");
    assert_eq!(
        (module.summary.as_str(), module.description.as_str()),
        ("The module.", "More of it.")
    );
    let declared: Vec<(&str, bool, &str)> = read
        .declared
        .iter()
        .map(|d| (d.name.as_str(), d.exported, d.doc.summary.as_str()))
        .collect();
    assert_eq!(
        declared,
        [
            ("ONE", true, "One."),
            ("helper", false, "Hidden."),
            ("Thing", true, "A class."),
            ("listed", true, "Listed."),
        ],
        "a method and what is inside a function are no declarations of the module"
    );
    let exports: Vec<(&str, Option<&str>)> = read
        .exports
        .iter()
        .map(|(outer, inner)| (outer.as_str(), inner.as_deref()))
        .collect();
    assert_eq!(
        exports,
        [
            ("shown", Some("listed")),
            ("other", None),
            ("ONE", Some("ONE")),
            ("Thing", Some("Thing")),
        ]
    );

    let only = "/** One. */\nexport const ONE = 1\n\n/** Floats. */\n\n/** Two. */\nexport const TWO = 2\n";
    let source = self::source("entry.js", only);
    let (tree, _) = parse(&source);
    let read = documentation(&source, &tree);
    assert_eq!(
        read.module, None,
        "a comment above a declaration is its own, and one lower down is no module's"
    );
    assert_eq!(read.declared.len(), 2);

    let two = "/** The module. */\n/** One. */\nexport const ONE = 1\n";
    let source = self::source("entry.js", two);
    let (tree, _) = parse(&source);
    let read = documentation(&source, &tree);
    assert_eq!(
        read.module.map(|doc| doc.summary),
        Some("The module.".to_owned())
    );

    let empty = self::source("entry.js", "");
    let (tree, _) = parse(&empty);
    assert_eq!(
        documentation(&empty, &tree),
        sjs_lint::Documentation::default()
    );
}
