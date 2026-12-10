//! STORIES.md US-132: how a module is built (SPEC.md §8.4).

use sjs_diag::SourceFile;
use sjs_lint::{check_structure, is_documented, names_an_issue};
use sjs_syntax::parse;

const NONE: [&str; 0] = [];

/// `CODE @line:column text -- message` of each finding.
fn told(text: &str) -> Vec<String> {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let found = check_structure(&source, &tree);
    assert!(found.iter().all(|found| found.path == "a.js"));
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

/// The findings without their messages.
fn found(text: &str) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(" -- ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told(text).into_iter().map(cut).collect()
}

/// The findings of one code.
fn of(code: &str, text: &str) -> Vec<String> {
    let all = found(text);
    all.into_iter()
        .filter(|found| found.starts_with(code))
        .collect()
}

#[test]
fn a_todo_names_an_issue_by_its_number_or_a_link() {
    for comment in [
        "// TODO(#12)",
        "// TODO #7 later",
        "// TODO see https://x.y/z",
        "/* http://a.b TODO */",
        "// #1",
    ] {
        assert!(names_an_issue(comment), "{comment}");
    }
    for comment in [
        "// TODO",
        "// TODO 12",
        "// TODO #",
        "// TODO #a1",
        "// TODO see x.y/z",
        "// TODO ftp://a.b",
        "// TODO https:/a",
        "// #",
    ] {
        assert!(!names_an_issue(comment), "{comment}");
    }
}

#[test]
fn a_doc_comment_is_right_above_what_it_documents() {
    let documented = |text: &str| {
        let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source");
        let (tree, _) = parse(&source);
        let first = &tree.tokens()[0];
        is_documented(first)
    };
    assert!(documented("/** a */\nconst a = 1\n"));
    assert!(documented("/** a */ const a = 1\n"));
    assert!(documented("/**\n * a\n */\n  const a = 1\n"));
    assert!(documented("// before\n\n/** a */\nconst a = 1\n"));
    assert!(documented("/** first */\n\n/** second */\nconst a = 1\n"));
    assert!(!documented("const a = 1\n"));
    assert!(!documented("\n\n  const a = 1\n"));
    assert!(!documented("/** a */\n\nconst a = 1\n"));
    assert!(!documented("/** a */\n  \n  const a = 1\n"));
    assert!(!documented("/** a */\n// b\nconst a = 1\n"));
    assert!(!documented("/** a */\n/* b */\nconst a = 1\n"));
    assert!(!documented("/* a */\nconst a = 1\n"));
    assert!(!documented("// a\nconst a = 1\n"));
    assert!(!documented("/**/\nconst a = 1\n"));
}

#[test]
fn an_exported_declaration_without_a_doc_comment_is_e162() {
    assert_eq!(
        told("export const A = 1\n"),
        ["E162 @1:14 A -- `A` is exported without a doc comment: write a `/** … */` block on the lines right above its declaration, with no blank line between (SPEC.md §8.4)"]
    );
    assert_eq!(
        found("export let a = 1\nexport function f() {}\nexport async function* g() {}\nexport class C {}\nexport const { b, c } = a\nexport const [d] = a\n"),
        [
            "E162 @1:12 a",
            "E162 @2:17 f",
            "E162 @3:24 g",
            "E162 @4:14 C",
            "E162 @5:8 const { b, c } = a",
            "E162 @6:8 const [d] = a",
            "E160 @1:12 a",
            "E160 @2:17 f",
            "E160 @3:24 g",
            "E160 @5:8 const { b, c } = a",
            "E160 @6:8 const [d] = a"
        ],
        "each kind of declaration; a pattern at the declaration"
    );
    assert_eq!(
        found("/** a */\nexport const A = 1\n\n/**\n * f\n */\nexport function f() {}\n\n// a note\n/** g */\nexport const g = () => 1\n"),
        NONE
    );
    assert_eq!(
        found("/** a */\n\nexport const A = 1\n/** b */\n// between\nexport const B = 2\n/* c */\nexport const C = 3\n"),
        ["E162 @3:14 A", "E162 @6:14 B", "E162 @8:14 C"]
    );
    assert_eq!(
        found("const a = 1\nfunction f() {}\nclass C {}\nlet b = a\nb += 1\nf(new C())\n"),
        NONE,
        "what is not exported needs none"
    );
}

#[test]
fn a_name_in_a_list_is_documented_where_it_is_declared() {
    assert_eq!(
        found("/** a */\nconst a = 1\nconst b = 2\nfunction f() {}\n/** g */\nfunction g() {}\nexport { a, b as c, f, g }\n"),
        ["E162 @3:7 b", "E162 @4:10 f"]
    );
    assert_eq!(
        found("const a = 1\nexport { a, a as b }\nexport { a as c }\n"),
        ["E162 @1:7 a"],
        "once, however often it is exported"
    );
    assert_eq!(
        found("import { a } from \"./a.js\"\nimport * as ns from \"./n.js\"\nexport { a, ns }\nexport { b, c as d } from \"./b.js\"\nexport * as all from \"./c.js\"\nexport * from \"./d.js\"\nexport { missing }\n"),
        NONE,
        "what comes from another module is documented there"
    );
    assert_eq!(
        found("const from = 1\nexport { from }\nfunction f() {\n  const a = 1\n  return a\n}\nif (from) {\n  const b = 2\n  f(b)\n}\nexport { f as a, b }\n"),
        ["E162 @1:7 from", "E162 @3:10 f"],
        "by the name in the module, at its top; a name `from` is a name"
    );
    assert_eq!(
        found("const b = 1\nexport { a } from \"./a.js\"\nexport { b as a }\nconst a = 2\n"),
        ["E162 @1:7 b"],
        "a name exported from elsewhere is not the one declared here"
    );
}

#[test]
fn a_class_is_exported_alone() {
    let doc = "/** d */\n";
    assert_eq!(found(&format!("{doc}export class A {{}}\n")), NONE);
    assert_eq!(
        found(&format!(
            "{doc}export const A = 1\n{doc}export function f() {{}}\n{doc}export let b = 2\n"
        )),
        NONE,
        "functions and constants, as many as there are"
    );
    assert_eq!(
        told(&format!("{doc}export class A {{}}\n{doc}export const B = 1\n{doc}export class C {{}}\n")),
        [
            "E160 @4:14 B -- `B` is exported beside a class: a module that exports a class exports nothing else; give it a module of its own (SPEC.md §8.4)",
            "E160 @6:14 C -- `C` is exported beside a class: a module exports at most one class; give it a module of its own (SPEC.md §8.4)"
        ]
    );
    assert_eq!(
        of("E160", &format!("{doc}export const B = 1\n{doc}export class A {{}}\n{doc}export function f() {{}}\n")),
        ["E160 @2:14 B", "E160 @6:17 f"],
        "whatever comes first, the class is the one that stays"
    );
    assert_eq!(
        of(
            "E160",
            &format!("{doc}class A {{}}\n{doc}const b = 1\nexport {{ A, b }}\n")
        ),
        ["E160 @5:13 b"]
    );
    assert_eq!(
        of(
            "E160",
            &format!("{doc}class A {{}}\n{doc}class B {{}}\nexport {{ B as C, A }}\n")
        ),
        ["E160 @5:18 A"]
    );
    assert_eq!(
        of("E160", &format!("{doc}export class A {{}}\nexport {{ b }} from \"./b.js\"\nexport * as ns from \"./n.js\"\n")),
        ["E160 @3:10 b"],
        "what is exported from elsewhere is something else; `export *` is E161 alone"
    );
    assert_eq!(
        of(
            "E160",
            &format!("{doc}export class A {{\n  m() {{\n    return 2 * 3\n  }}\n}}\n")
        ),
        NONE,
        "a `*` in what is declared is no `export *`"
    );
    assert_eq!(
        of(
            "E160",
            &format!("{doc}class A {{}}\n{doc}export const made = [new A(), 2 * 3]\n")
        ),
        NONE,
        "a class that is not exported is no export"
    );
    assert_eq!(
        of(
            "E160",
            "import { A } from \"./a.js\"\nexport { A }\nexport { b } from \"./b.js\"\n"
        ),
        NONE,
        "what an import is, its module says"
    );
}

#[test]
fn a_todo_without_an_issue_is_e163() {
    assert_eq!(
        told("// TODO make this faster\nconst a = 1\n"),
        ["E163 @1:4 TODO -- this `TODO` names no issue: write the number of one, `#12`, or a link to where the work is kept (SPEC.md §8.4)"]
    );
    assert_eq!(
        found("const a = 1 // TODO 12\n/* later: TODO */\n/**\n * A doc.\n *\n * TODO twice TODO\n */\nconst b = 2\n"),
        ["E163 @1:16 TODO", "E163 @2:11 TODO", "E163 @6:4 TODO"],
        "each kind of comment, once for each"
    );
    assert_eq!(
        found("// TODO(#12)\n// TODO see https://example.com/1\n// todo: later\n// Todo and tODO\n/* TODO http://a.b */\nconst TODO = \"TODO\"\nconst a = `TODO ${TODO}`\n"),
        NONE,
        "with an issue or a link; in another case; and only in a comment"
    );
    assert_eq!(
        found("// TODO first\n// see #12\nconst a = 1\n"),
        ["E163 @1:4 TODO"],
        "each comment for itself"
    );
    assert_eq!(
        found("// é TODO\n"),
        ["E163 @1:6 TODO"],
        "after what is no ASCII"
    );
}
