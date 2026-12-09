//! STORIES.md US-130: the limits of size and complexity (SPEC.md §8.2).

use sjs_diag::SourceFile;
use sjs_lint::{
    check_limits, class_members, complexity, file_lines, function_lines, nesting_depth,
    parameter_count,
};
use sjs_syntax::{parse, NodeKind, NodeRef, SyntaxTree};

const NONE: [&str; 0] = [];

fn source(text: &str) -> SourceFile {
    SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source")
}

/// Every node of a tree, as the text has them.
fn all(tree: &SyntaxTree) -> Vec<NodeRef<'_>> {
    let mut found = Vec::new();
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let inner: Vec<NodeRef<'_>> = node
            .children()
            .filter_map(|child| match child {
                sjs_syntax::Element::Node(inner) => Some(inner),
                sjs_syntax::Element::Token(_) => None,
            })
            .collect();
        pending.extend(inner.into_iter().rev());
        found.push(node);
    }
    found
}

/// What `measure` gives of each node of the kinds given, in the order of the text.
fn measured(text: &str, kinds: &[NodeKind], measure: fn(NodeRef<'_>) -> usize) -> Vec<usize> {
    let source = source(text);
    let (tree, _) = parse(&source);
    let nodes = all(&tree);
    let of_kind = nodes.iter().filter(|node| kinds.contains(&node.kind()));
    of_kind.map(|node| measure(*node)).collect()
}

const FUNCTIONS: [NodeKind; 4] = [
    NodeKind::FunctionDecl,
    NodeKind::ArrowFunction,
    NodeKind::ClassMethod,
    NodeKind::ClassAccessor,
];

/// `CODE @line:column text: message` of each finding.
fn told(text: &str) -> Vec<String> {
    let source = source(text);
    let (tree, _) = parse(&source);
    let found = check_limits(&source, &tree);
    assert!(found.iter().all(|found| found.path == "a.js"));
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {}: {}",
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
        told.split_once(": ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told(text).into_iter().map(cut).collect()
}

#[test]
fn the_lines_of_a_function_are_those_with_code_between_its_braces() {
    let lines = |text: &str| measured(text, &FUNCTIONS, function_lines);
    assert_eq!(lines("function f() {}\n"), [0]);
    assert_eq!(lines("function f() {\n}\n"), [0]);
    assert_eq!(lines("function f() { return 1 }\n"), [1]);
    assert_eq!(lines("function f() {\n  return 1\n}\n"), [1]);
    assert_eq!(
        lines("function f() {\n  const a = 1\n\n  // a note\n  /* another\n     note */\n  return a // why\n}\n"),
        [2],
        "a blank line and a line that is only a comment are no lines of code"
    );
    assert_eq!(
        lines("function f(\n  a,\n  b,\n) {\n  return a\n}\n"),
        [1],
        "the parameters are not between the braces"
    );
    assert_eq!(
        lines("function f() {\n  return g(\n    1,\n    2,\n  )\n}\n"),
        [4],
        "a statement over lines is each of them"
    );
    assert_eq!(
        lines("function f() {\n  return `a\nb\nc`\n}\n"),
        [3],
        "and so is a template over lines"
    );
    assert_eq!(
        lines("function f() {\n  const g = () => {\n    return 1\n  }\n  return g\n}\n"),
        [4, 1],
        "the lines of a function inside are lines of the one around it"
    );
    assert_eq!(
        lines("const f = () => 1\nconst g = () => h(\n  1,\n  2,\n)\nconst i = () => ({\n  a: 1,\n})\n"),
        [1, 4, 3],
        "what an arrow gives is its body"
    );
    assert_eq!(
        lines("class A {\n  m() {\n    return 1\n  }\n  get a() {\n    const b = 1\n    return b\n  }\n}\n"),
        [1, 2]
    );
}

#[test]
fn the_complexity_is_one_and_one_for_each_branch() {
    let of = |text: &str| measured(text, &FUNCTIONS, complexity);
    assert_eq!(of("function f() {}\n"), [1]);
    assert_eq!(of("const f = () => 1\n"), [1]);
    for (text, expected) in [
        ("if (a) {\n  b()\n}", 2),
        ("if (a) {\n  b()\n} else {\n  c()\n}", 2),
        ("if (a) {\n  b()\n} else if (c) {\n  d()\n} else {\n  e()\n}", 3),
        ("for (let i = 0; i < 1; i += 1) {\n  b()\n}", 2),
        ("for (const a of b) {\n  c()\n}", 2),
        ("while (a) {\n  b()\n}", 2),
        ("try {\n  a()\n} catch {\n  b()\n} finally {\n  c()\n}", 2),
        ("try {\n  a()\n} finally {\n  c()\n}", 1),
        ("return a && b", 2),
        ("return a || b", 2),
        ("return a ?? b", 2),
        ("a ??= b", 2),
        ("return a ? b : c", 2),
        ("return a?.b", 2),
        ("return a?.[0]", 2),
        ("return a?.()", 2),
        ("return a?.b?.c && (d || e) ? f : g ?? h", 7),
        ("return a + b * c - d", 1),
        ("a &&= b\na ||= c\na += d", 1),
        ("switch (a) {\n  default: {\n    b()\n  }\n}", 1),
        ("switch (a) {\n  case 1:\n  case 2: {\n    b()\n    break\n  }\n  case 3: {\n    break\n  }\n  default: {\n    c()\n  }\n}", 4),
    ] {
        let wrapped = format!("function f() {{\n{text}\n}}\n");
        assert_eq!(of(&wrapped), [expected], "{text}");
    }
    assert_eq!(
        of("function f() {\n  if (a) {\n    b()\n  }\n  const g = () => (c ? d : e && h)\n  class C {\n    m() {\n      while (i) {\n        j()\n      }\n    }\n    k = l ?? m\n  }\n  return g\n}\n"),
        [3, 3, 2],
        "a function inside counts its own; what is in a class and in no function of it counts where the class is"
    );
    let cases: Vec<String> = (1..=12)
        .map(|at| format!("    case {at}: {{\n      return {at}\n    }}\n"))
        .collect();
    let cases = cases.concat();
    assert_eq!(
        of(&format!(
            "function f(a) {{\n  switch (a) {{\n{cases}  }}\n  return 0\n}}\n"
        )),
        [13],
        "a `switch` of 12 cases"
    );
}

#[test]
fn the_depth_is_of_blocks_in_the_body() {
    let of = |text: &str| measured(text, &FUNCTIONS, nesting_depth);
    assert_eq!(of("function f() {}\n"), [0]);
    assert_eq!(
        of("const f = () => 1\nconst g = () => [1].map((a) => a)\n"),
        [0, 0, 0]
    );
    assert_eq!(of("function f() {\n  if (a) {\n    b()\n  }\n}\n"), [1]);
    assert_eq!(
        of("function f() {\n  if (a) {\n    b()\n  } else if (c) {\n    d()\n  } else {\n    e()\n  }\n  {\n    g()\n  }\n}\n"),
        [1],
        "an `else if` is no deeper than its `if`"
    );
    assert_eq!(
        of("function f() {\n  if (a) {\n    for (const b of c) {\n      while (d) {\n        try {\n          e()\n        } catch {\n          g()\n        }\n      }\n    }\n  }\n  if (h) {\n    i()\n  }\n}\n"),
        [4],
        "the deepest of them"
    );
    assert_eq!(
        of("function f() {\n  switch (a) {\n    case 1: {\n      if (b) {\n        c()\n      }\n      break\n    }\n  }\n}\n"),
        [2],
        "the block of a `case` is a block"
    );
    assert_eq!(
        of("function f() {\n  if (a) {\n    const g = () => {\n      if (b) {\n        if (c) {\n          d()\n        }\n      }\n    }\n    g()\n  }\n}\n"),
        [1, 2],
        "a function inside starts again"
    );
    assert_eq!(
        of("class A {\n  m() {\n    if (a) {\n      b()\n    }\n  }\n}\nfunction f() {\n  class B {\n    static {\n      if (c) {\n        d()\n      }\n    }\n  }\n}\n"),
        [1, 2],
        "a static block is a block of where its class is"
    );
}

#[test]
fn a_rest_and_a_pattern_are_one_parameter_each() {
    let of = |text: &str| measured(text, &FUNCTIONS, parameter_count);
    assert_eq!(
        of("function f() {}\nfunction g(a) {}\nfunction h(a, b, c) {}\n"),
        [0, 1, 3]
    );
    assert_eq!(
        of("const f = (a, { b, c, d }, [e, g], ...rest) => a\nconst h = (a = 1, { b } = {}) => a\n"),
        [4, 2]
    );
    assert_eq!(
        of("class A {\n  constructor(a, b) {}\n  set c(d) {}\n  m(e, g, h) {}\n}\n"),
        [2, 1, 3]
    );
    assert_eq!(
        of("const f = (a) => (b, c) => (d, e, g) => a\n"),
        [1, 2, 3],
        "each function its own"
    );
}

#[test]
fn the_lines_of_a_file_count_blank_and_comment_lines() {
    let of = |text: &str| file_lines(&source(text));
    assert_eq!(of(""), 0);
    assert_eq!(of("a"), 1);
    assert_eq!(of("a\n"), 1);
    assert_eq!(of("a\nb"), 2);
    assert_eq!(of("a\nb\n"), 2);
    assert_eq!(of("\n"), 1);
    assert_eq!(of("\n\n// a\n\n"), 4);
    assert_eq!(of("a\r\nb\r\n"), 2);
    assert_eq!(of("a\rb\u{2028}c\u{2029}d"), 4);
    let lines = "a()\n".repeat(600);
    assert_eq!(of(&lines), 600);
    assert_eq!(of(lines.trim_end()), 600, "with no final newline");
    assert_eq!(of(&format!("{lines}\n")), 601, "a blank line is a line");
}

#[test]
fn the_members_of_a_class_are_all_that_its_body_holds() {
    let of = |text: &str| measured(text, &[NodeKind::ClassDecl], class_members);
    assert_eq!(of("class A {}\n"), [0]);
    assert_eq!(
        of("class A {\n  a = 1\n  #b = 2\n  static c = 3\n  static #d = 4\n  static {\n    f()\n  }\n  constructor() {}\n  m() {}\n  #n() {}\n  static o() {}\n  get p() {\n    return 1\n  }\n  set p(v) {}\n  *[Symbol.iterator]() {}\n}\n"),
        [12]
    );
    assert_eq!(
        of("class A {\n  a = 1\n  m() {\n    class B {\n      b = 1\n      c = 2\n    }\n    return B\n  }\n}\n"),
        [2, 2],
        "a class inside is measured for itself"
    );
    assert_eq!(
        measured(
            "function f() {}\nconst a = { b: 1 }\n",
            &[NodeKind::FunctionDecl, NodeKind::ObjectLit],
            class_members
        ),
        [0, 0],
        "what is no class has none"
    );
}

/// A function of `count` lines of code, with a comment before each.
fn long(name: &str, count: usize) -> String {
    let steps = "  // a step\n  total += 1\n".repeat(count - 2);
    format!("function {name}() {{\n  let total = 0\n{steps}  return total\n}}\n")
}

#[test]
fn a_function_over_60_lines_is_e140() {
    assert_eq!(found(&long("f", 60)), NONE, "60 lines, and 58 of comment");
    assert_eq!(
        told(&long("f", 61)),
        ["E140 @1:10 f: `f` has 61, and the limit is 60, lines of code between its braces: split it into functions that each do one thing (SPEC.md §8.2)"]
    );
    let inner = "    total += 1\n".repeat(59);
    let text = format!("function outer() {{\n  let total = 0\n  const inner = () => {{\n{inner}  }}\n  inner()\n  return total\n}}\n");
    assert_eq!(
        found(&text),
        ["E140 @1:10 outer"],
        "the 59 lines of the function inside are lines of the one around it: 64"
    );
    let body = "  1,\n".repeat(61);
    assert_eq!(
        found(&format!("const list = () => [\n{body}]\n")),
        ["E140 @1:7 list"],
        "what an arrow gives is its body"
    );
}

#[test]
fn a_function_too_complex_too_deep_or_too_wide_says_by_how_much() {
    let ifs = |count: usize| "  if (a) {\n    b()\n  }\n".repeat(count);
    assert_eq!(found(&format!("function f() {{\n{}}}\n", ifs(11))), NONE);
    assert_eq!(
        told(&format!("function f() {{\n{}}}\n", ifs(12))),
        ["E141 @1:10 f: `f` has 13, and the limit is 12, for its cyclomatic complexity (1, and one for each branch): give a branch a function of its own (SPEC.md §8.2)"]
    );
    let deep = |count: usize| format!("{}a(){}", "if (b) {\n".repeat(count), "\n}".repeat(count));
    assert_eq!(found(&format!("function f() {{\n{}\n}}\n", deep(4))), NONE);
    assert_eq!(
        told(&format!("class A {{\n  m() {{\n{}\n  }}\n}}\n", deep(5))),
        ["E142 @2:3 m: `m` has 5, and the limit is 4, blocks one in another: return early, or give the inner block a function of its own (SPEC.md §8.2)"]
    );
    assert_eq!(
        found("const f = (a, b, c, d) => a\nfunction g(a, { b, c }, [d], ...e) {}\n"),
        NONE
    );
    assert_eq!(
        told("const f = (a, b, c, d, e) => a\n"),
        ["E143 @1:7 f: `f` has 5, and the limit is 4, parameters: pass an object of options for the rest (SPEC.md §8.2)"]
    );
}

#[test]
fn a_finding_is_at_the_name_or_at_the_start() {
    let wide = "(a, b, c, d, e) => a";
    assert_eq!(
        found(&format!("run({wide})\nclass A {{\n  m = {wide}\n  static n = 1\n  get p() {{\n    return {wide}\n  }}\n  #q(a, b, c, d, e) {{}}\n  async *r(a, b, c, d, e) {{}}\n}}\nlet s = 1\ns = {wide}\nexport const t = async {wide}\nconst u = [{wide}]\n")),
        [
            "E143 @1:5 (",
            "E143 @3:3 m",
            "E143 @6:12 (",
            "E143 @8:3 #q",
            "E143 @9:10 r",
            "E143 @12:5 (",
            "E143 @13:14 t",
            "E143 @14:12 ("
        ],
        "the name of the function, or of what it is the value of"
    );
    assert_eq!(
        found("const { length } = (a, b, c, d, e) => a\n"),
        ["E143 @1:20 ("],
        "a pattern is no name"
    );
    assert_eq!(
        told("run((a, b, c, d, e) => a)\n"),
        ["E143 @1:5 (: `this function` has 5, and the limit is 4, parameters: pass an object of options for the rest (SPEC.md §8.2)"]
    );
    assert_eq!(
        found("function f(a, b, c, d, e) {\n  if (a) {\n    if (b) {\n      if (c) {\n        if (d) {\n          if (e) {\n            f()\n          }\n        }\n      }\n    }\n  }\n}\n"),
        ["E142 @1:10 f", "E143 @1:10 f"],
        "each limit for itself"
    );
}

#[test]
fn a_file_over_600_lines_is_e144_where_it_goes_past() {
    let lines = "a()\n".repeat(600);
    assert_eq!(
        found(&lines),
        NONE,
        "the end of the file is on line 601, and the file has 600"
    );
    assert_eq!(found(lines.trim_end()), NONE);
    assert_eq!(
        told(&format!("{lines}b()\nc()\n")),
        ["E144 @601:1 b: this file has 602, and the limit is 600, lines: split the module (SPEC.md §8.2)"]
    );
    assert_eq!(
        found(&format!("{lines}// a note\n// another")),
        ["E144 @602:11 "],
        "at the end of the file, when only comments are past the limit"
    );
    assert_eq!(found(&format!("{lines}\n")), ["E144 @602:1 "]);
}

#[test]
fn a_class_over_20_members_is_e145() {
    let fields = |count: usize| {
        (1..=count)
            .map(|at| format!("  f{at} = {at}\n"))
            .collect::<Vec<String>>()
            .concat()
    };
    assert_eq!(found(&format!("class A {{\n{}}}\n", fields(20))), NONE);
    assert_eq!(
        told(&format!("export class Wide {{\n{}  static {{\n    f()\n  }}\n}}\n", fields(20))),
        ["E145 @1:14 Wide: `Wide` has 21, and the limit is 20, members: split what it does between classes (SPEC.md §8.2)"],
        "20 fields and a static block"
    );
    assert_eq!(
        found(&format!(
            "const a = {{\n{}}}\n",
            (1..=30)
                .map(|at| format!("  k{at}: {at},\n"))
                .collect::<Vec<String>>()
                .concat()
        )),
        NONE,
        "an object is no class"
    );
}
