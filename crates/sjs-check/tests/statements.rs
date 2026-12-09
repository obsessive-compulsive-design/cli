//! STORIES.md US-123: statements that do nothing (E116) and comments that are code
//! (E132).

use sjs_check::check_statements;
use sjs_diag::SourceFile;
use sjs_syntax::parse;

const NONE: [&str; 0] = [];

/// `CODE @line:column-line:column` of each finding, in the order given.
fn found(text: &str) -> Vec<String> {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let found = check_statements(&source, &tree);
    assert!(found.iter().all(|found| found.path == "a.js"));
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{}-{}:{}",
                d.code, d.span.start.line, d.span.start.column, d.span.end.line, d.span.end.column
            )
        })
        .collect()
}

/// The message of each finding.
fn messages(text: &str) -> Vec<String> {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let found = check_statements(&source, &tree);
    found.iter().map(|d| d.message.clone()).collect()
}

#[test]
fn an_expression_that_does_nothing_is_e116() {
    for text in [
        "a\n",
        "1\n",
        "a.b\n",
        "a[0]\n",
        "a === b\n",
        "a + 1\n",
        "!a\n",
        "a ? b : c\n",
        "a?.b\n",
        "a?.b.c\n",
        "typeof a\n",
        "this\n",
    ] {
        let end = text.len();
        assert_eq!(found(text), [format!("E116 @1:1-1:{end}")], "{text}");
    }
    // What starts a line ambiguously is refused by the grammar first (E001); the
    // statement is one that does nothing all the same.
    for text in [
        "() => a\n",
        "[a]\n",
        "({ a })\n",
        "`a`\n",
        "(a)\n",
        "((a))\n",
    ] {
        let end = text.len();
        assert_eq!(found(text), [format!("E116 @1:1-1:{end}")], "{text}");
    }
    assert_eq!(
        found("function f(a) {\n  if (a) {\n    a.b\n  }\n  return () => {\n    a\n  }\n}\n"),
        ["E116 @3:5-3:8", "E116 @6:5-6:6"],
        "wherever the statement is"
    );
}

#[test]
fn what_may_do_something_is_no_e116() {
    assert_eq!(
        found("f()\na.b()\nf?.()\na?.b()\nnew C()\nnew C\na = 1\na += 1\na.b = 1\n[a, b] = [b, a]\n(f())\n(a = 1)\ni++\n--i\nimport(\"./x.js\")\n"),
        NONE
    );
    assert_eq!(
        found("async function* g(p) {\n  await p\n  yield\n  yield p\n  yield* p\n}\n"),
        NONE
    );
    assert_eq!(
        found("const a = 1\nlet b = a\nexport const c = b\nif (a) {\n  b = 2\n}\nreturn a\n"),
        NONE,
        "only an expression statement is asked"
    );
}

#[test]
fn a_directive_and_an_empty_pattern_say_why() {
    assert_eq!(
        messages("\"use strict\"\na\n\"a\" + b\n"),
        [
            "a string on a line of its own does nothing: a module is strict without `\"use strict\"`; remove it (SPEC.md §8.1)",
            "this statement does nothing: only a call, a `new`, an assignment, an `await` or a `yield` has an effect; remove it, or use its value (SPEC.md §8.1)",
            "this statement does nothing: only a call, a `new`, an assignment, an `await` or a `yield` has an effect; remove it, or use its value (SPEC.md §8.1)"
        ]
    );
    assert_eq!(
        found("const {} = a\nconst [] = b\nconst { c: {} } = d\nconst f = ({}) => 1\n"),
        [
            "E116 @1:7-1:9",
            "E116 @2:7-2:9",
            "E116 @3:12-3:14",
            "E116 @4:12-4:14"
        ]
    );
    assert_eq!(
        messages("const {} = a\n"),
        ["an empty pattern takes nothing from the value: remove the declaration, or name what it takes (SPEC.md §8.1)"]
    );
    assert_eq!(
        found("const { a } = b\nconst [c] = d\nconst { e: [g] } = h\n[i, j] = [j, i]\nconst k = {}\nconst l = []\n"),
        NONE,
        "a pattern that names something, and a literal that is empty"
    );
}

#[test]
fn a_comment_that_is_code_is_e132() {
    assert_eq!(found("// return f(x)\n"), ["E132 @1:1-1:15"]);
    assert_eq!(found("// const x = 1\n"), ["E132 @1:1-1:15"]);
    assert_eq!(found("//f(x)\n"), ["E132 @1:1-1:7"]);
    assert_eq!(
        found("// import { a } from \"./a.js\"\n// export const x = [a]\n"),
        ["E132 @1:1-2:24"],
        "what only the top of a module takes"
    );
    assert_eq!(
        found("function f(a) {\n  // if (a) {\n  //   return 1\n  // }\n  return a\n}\n"),
        ["E132 @2:3-4:7"],
        "consecutive lines are one comment"
    );
    assert_eq!(
        found("// await f(x)\n// yield x[0]\n"),
        ["E132 @1:1-2:14"],
        "what only a function takes"
    );
    assert_eq!(
        messages("// x = 1\n"),
        ["this comment is code: remove it, for version control keeps what was written; a comment says why, in prose (SPEC.md §8.1)"]
    );
}

#[test]
fn a_block_comment_is_read_without_its_stars() {
    assert_eq!(found("/* f(x) */\n"), ["E132 @1:1-1:11"]);
    assert_eq!(
        found("/*\n * f(x)\n * g(y)\n */\nconst a = 1\n"),
        ["E132 @1:1-4:4"]
    );
    assert_eq!(
        found("/*\n  const a = {\n    b: 1,\n  }\n*/\n"),
        ["E132 @1:1-5:3"],
        "lines that no `*` leads"
    );
    assert_eq!(
        found("/**\n * f(x)\n */\nconst a = 1\n/** x = 1 */\nconst b = 2\n"),
        NONE,
        "a doc comment documents"
    );
    assert_eq!(found("/* see f(x) */\n/**/\n/* * */\n"), NONE);
}

#[test]
fn prose_is_never_code() {
    for text in [
        "// return x\n",
        "// see foo()\n",
        "// https://example.com/a?b=1\n",
        "// TODO: fix x = 1\n",
        "// (see above)\n",
        "// [draft]\n",
        "// a === b\n",
        "// x\n",
        "// the value (a number) is kept\n",
        "// f(x) is called first, then g(x)\n",
        "//\n",
        "// =\n",
        "// {\n",
        "// }\n",
    ] {
        assert_eq!(found(text), NONE, "{text}");
    }
    assert_eq!(
        found("// f(x)\n// and then the rest\n"),
        NONE,
        "the lines are judged together"
    );
}

#[test]
fn which_lines_are_one_comment() {
    assert_eq!(
        found("// f(x)\n\n// and then the rest\n"),
        ["E132 @1:1-1:8"],
        "a blank line parts them"
    );
    assert_eq!(
        found("// note\n\n// f(x)\n// g(y)\n\n// note\n"),
        ["E132 @3:1-4:8"]
    );
    assert_eq!(
        found("const a = 1 // f(a)\n// and the rest\nconst b = 2\n"),
        ["E132 @1:13-1:20"],
        "a comment after code stands alone"
    );
    assert_eq!(
        found("const a = 1 // the first\n// f(a)\nconst b = 2\n"),
        ["E132 @2:1-2:8"]
    );
    assert_eq!(
        found("// f(a)\n/* note */\n// g(a)\n/** doc */\n// h(a)\nconst b = 2\n// i(a)\n"),
        [
            "E132 @1:1-1:8",
            "E132 @3:1-3:8",
            "E132 @5:1-5:8",
            "E132 @7:1-7:8"
        ],
        "a block comment and a doc comment part them, and the end of the file ends one"
    );
    assert_eq!(
        found("// if (a) {\nf()\n// }\n"),
        NONE,
        "code between them parts them"
    );
    assert_eq!(
        found("const a = 1\n// f(a)\n// g(a)\n"),
        ["E132 @2:1-3:8"],
        "the line after code begins a comment of its own"
    );
}
