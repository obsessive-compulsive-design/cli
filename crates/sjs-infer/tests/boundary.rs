//! STORIES.md US-121: boundary narrowing of `unknown` (SPEC.md §6.3).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{check_expressions, infer_bindings, Facts};
use sjs_syntax::parse;
use sjs_types::{ClassId, Printer, Types};

const NONE: [&str; 0] = [];

struct Checked {
    /// `name: type` of each declaration that has a type.
    types: Vec<(String, String)>,
    /// `CODE @line:column text` of each finding.
    found: Vec<String>,
    /// The message of each finding.
    messages: Vec<String>,
}

impl Checked {
    /// The type of the declaration `name`: `?` for one that has none.
    fn of(&self, name: &str) -> &str {
        let found = self.types.iter().find(|(declared, _)| declared == name);
        found.map_or("?", |(_, ty)| ty.as_str())
    }
}

/// A file that starts with an `x` that may be anything.
fn checked(body: &str) -> Checked {
    let text = format!("const x = JSON.parse(\"1\")\n{body}");
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    let name = |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
    let printer = Printer::new(&types, &name);
    let declared = facts.declarations.iter();
    let types = declared
        .filter_map(|(&at, &ty)| {
            Some((
                bindings.declarations.get(at)?.name.clone(),
                printer.print(ty),
            ))
        })
        .collect();
    let mut found: Vec<String> = diagnostics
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
    found.sort();
    let messages = diagnostics.iter().map(|d| d.message.clone()).collect();
    Checked {
        types,
        found,
        messages,
    }
}

fn found(body: &str) -> Vec<String> {
    checked(body).found
}

/// The types of the names given, in a file with no finding.
fn types(body: &str, names: &[&str]) -> Vec<String> {
    let c = checked(body);
    assert_eq!(c.found, NONE, "{body}");
    names.iter().map(|name| c.of(name).to_owned()).collect()
}

#[test]
fn an_object_that_may_be_anything_is_a_dictionary_of_what_may_be_anything() {
    let body = "const a = typeof x === \"object\" ? x : 0\nconst b = typeof x === \"object\" && x !== null ? x : 0\nconst c = typeof x === \"object\" && x !== null ? x.k : 0\nconst d = typeof x === \"object\" && x !== null ? Object.keys(x) : [\"\"]\nconst e = typeof x === \"object\" && x !== null && typeof x.k === \"string\" ? x.k : \"\"\n";
    assert_eq!(
        types(body, &["a", "b", "c", "d", "e"]),
        [
            "0 | { [key: string]: unknown } | null",
            "0 | { [key: string]: unknown }",
            "unknown",
            "readonly string[]",
            "string"
        ],
        "a key of it is read, and is `unknown` in its turn"
    );
}

#[test]
fn has_own_adds_the_key_and_its_false_branch_does_not() {
    let body = "const a = typeof x === \"object\" && x !== null && Object.hasOwn(x, \"k\") ? x : 0\nconst b = typeof x === \"object\" && x !== null && !Object.hasOwn(x, \"k\") ? x : 0\nconst c = typeof x === \"object\" && x !== null && Object.hasOwn(x, \"k\") && Object.hasOwn(x, \"j\") ? x : 0\nconst d = Object.hasOwn(x, \"k\") && typeof x.k === \"string\" ? x.k : \"\"\nconst e = Object.hasOwn(x, \"k\") && typeof x.k === \"object\" && x.k !== null && Object.hasOwn(x.k, \"j\") && typeof x.k.j === \"number\" ? x.k.j : 0\n";
    assert_eq!(
        types(body, &["a", "b", "c", "d", "e"]),
        [
            "0 | { k: unknown }",
            "0 | { [key: string]: unknown }",
            "0 | { j: unknown, k: unknown }",
            "string",
            "number"
        ],
        "the key is `unknown` until it is told apart; a key in a key the same"
    );
    // A dictionary of what is known keeps its values: only one of `unknown` is a
    // shape in the making.
    let body = "const made = Object.fromEntries([[\"a\", 1]])\nconst a = Object.hasOwn(made, \"a\") ? made : 0\n";
    assert_eq!(
        types(body, &["a"]),
        ["0 | { [key: string]: int32 | string }"]
    );
}

#[test]
fn is_array_leaves_an_array_of_what_may_be_anything() {
    let body = "const a = Array.isArray(x) ? x : [1]\nconst b = typeof x === \"object\" && x !== null && Array.isArray(x) ? x : [1]\nconst c = typeof x === \"object\" && x !== null && !Array.isArray(x) ? x : 0\nconst d = Array.isArray(x) ? x.length : 0\nconst texts = [\"\"]\nif (Array.isArray(x)) {\n  for (const item of x) {\n    if (typeof item === \"string\") {\n      texts.push(item)\n    }\n  }\n}\n";
    assert_eq!(
        types(body, &["a", "b", "c", "d", "item", "texts"]),
        [
            "readonly int32[] | readonly unknown[]",
            "readonly int32[] | readonly unknown[]",
            "0 | { [key: string]: unknown }",
            "int32",
            "unknown",
            "string[]"
        ],
        "an object may be an array; each element is told apart in the loop"
    );
    assert_eq!(
        found("if (Array.isArray(x)) {\n  for (const item of x) {\n    console.log(item.length)\n  }\n}\n"),
        ["E138 @4:17 item"],
        "an element is an `unknown` like another"
    );
}

#[test]
fn a_helper_of_the_checks_is_a_predicate() {
    let body = "const isUser = (v) => typeof v === \"object\" && v !== null && Object.hasOwn(v, \"name\") && typeof v.name === \"string\"\nconst a = isUser(x) ? x : 0\nconst b = isUser(x) ? x.name : \"\"\nconst c = isUser(x) ? 0 : x\n";
    assert_eq!(
        types(body, &["isUser", "a", "b", "c"]),
        [
            "(a: unknown): boolean",
            "0 | { name: unknown }",
            "string",
            "unknown"
        ]
    );
}

#[test]
fn an_unknown_is_told_apart_compared_stored_and_passed_on() {
    let body = "const a = typeof x\nconst b = x === 1 || x !== \"a\"\nconst c = x instanceof Error ? x.message : \"\"\nconst d = [x]\nconst e = { x, k: x }\nlet g = x\ng = x\nconst h = Math.random() < 0.5 ? x : 1\nconst i = undefined ?? x\nconst j = (x)\nconst keep = (v) => v\nconst k = keep(x)\nconst same = (v, w) => v === w\nconst l = same(1, x)\nconst rest = (...all) => all.length\nconst m = rest(1, x)\nconst n = new Map([[\"a\", 1]])\nconst seen = [1]\nconst o = Array.isArray(x) || Object.hasOwn(x, \"k\") || Number.isNaN(x) || Object.is(x, 1)\nconst p = JSON.stringify(x)\nconst q = structuredClone(x)\nconst r = Promise.resolve(x)\nconsole.log(x, x)\nconst give = () => x\nfunction back() {\n  return x\n}\nexport const out = [a, b, c, d, e, g, h, i, j, k, l, m, n.size, seen.length, o, p, q, r, give, back]\n";
    assert_eq!(found(body), NONE);
    assert_eq!(
        found("switch (x) {\n  case 1: {\n    console.log(1)\n    break\n  }\n  default: {\n    console.log(2)\n  }\n}\n"),
        NONE,
        "a `switch` compares"
    );
    assert_eq!(
        found("const box = { held: [1] }\nbox.held.push(2)\nconst m = new Map([[\"a\", x]])\nm.set(\"b\", x)\nconst list = [x]\nlist.push(x)\nexport const out = [box, m, list]\n"),
        NONE,
        "what a collection of `unknown` is given is stored"
    );
}

#[test]
fn any_other_use_of_an_unknown_is_e138() {
    for (body, at) in [
        ("const a = x.k\n", "2:11 x"),
        ("const a = x?.k\n", "2:11 x"),
        ("const a = x[0]\n", "2:11 x"),
        ("x.k = 1\n", "2:1 x"),
        ("x[0] = 1\n", "2:1 x"),
        ("const a = x()\n", "2:11 x"),
        ("const a = x(x)\n", "2:11 x"),
        ("const a = x.k()\n", "2:11 x"),
        ("const a = new x()\n", "2:15 x"),
        ("const a = x + 1\n", "2:11 x"),
        ("const a = 1 + x\n", "2:15 x"),
        ("const a = x < 1\n", "2:11 x"),
        ("const a = -x\n", "2:12 x"),
        ("const a = !x\n", "2:12 x"),
        ("const a = x ? 1 : 2\n", "2:11 x"),
        ("const a = x ?? 1\n", "2:11 x"),
        ("const a = true && x\n", "2:19 x"),
        ("const a = 1 instanceof x\n", "2:24 x"),
        ("const a = `${x}`\n", "2:14 x"),
        ("const a = [...x]\n", "2:15 x"),
        ("const a = { ...x }\n", "2:16 x"),
        ("const { k } = x\n", "2:15 x"),
        ("const [k] = x\n", "2:13 x"),
        ("const a = { [x]: 1 }\n", "2:14 x"),
        ("const o = { k: 1 }\nconst a = o[x]\n", "3:13 x"),
        ("for (const item of x) {\n  console.log(item)\n}\n", "2:20 x"),
        ("if (x) {\n  console.log(1)\n}\n", "2:5 x"),
        ("while (x) {\n  break\n}\n", "2:8 x"),
        ("do {\n  console.log(1)\n} while (x)\n", "4:10 x"),
        ("for (let i = 0; x; i += 1) {\n  break\n}\n", "2:17 x"),
        ("class A extends x {}\n", "2:17 x"),
        ("let n = 1\nn += x\n", "3:6 x"),
        ("function* g() {\n  yield* x\n}\n", "3:10 x"),
        ("const f = async () => await x\n", "2:29 x"),
        ("const a = String(x)\n", "2:18 x"),
        ("const a = Number(x)\n", "2:18 x"),
        ("const a = Boolean(x)\n", "2:19 x"),
        ("const a = BigInt(x)\n", "2:18 x"),
        ("const a = Math.abs(x)\n", "2:20 x"),
        ("const a = Math.max(1, x)\n", "2:23 x"),
        ("const a = Object.keys(x)\n", "2:23 x"),
        ("const a = Array.from(x)\n", "2:22 x"),
        ("const a = new Error(x)\n", "2:21 x"),
        ("const a = new Date(x)\n", "2:20 x"),
        ("const a = new Set(x)\n", "2:19 x"),
        ("const a = \"a\".concat(x)\n", "2:22 x"),
        ("const s = \"a\"\nconst a = s.padEnd(x)\n", "3:20 x"),
        ("const a = tag`a`\nconst b = x`a`\n", "3:11 x"),
        ("const a = x.k.j\n", "2:11 x"),
        ("const a = Object.hasOwn(x, \"k\") ? x.k.j : 0\n", "2:35 x.k"),
        ("const a = typeof x === \"object\" && x !== null ? x.k.j : 0\n", "2:49 x.k"),
        ("const a = typeof x === \"object\" && x !== null && !Object.hasOwn(x, \"k\") ? x.k.j : 0\n", "2:75 x.k"),
    ] {
        assert_eq!(found(body), [format!("E138 @{at}")], "{body}");
    }
}

#[test]
fn the_finding_says_what_tells_an_unknown_apart() {
    let c = checked("const a = 1 instanceof x\n");
    assert!(c.messages[0].starts_with("`x` is `unknown`, and is used"));
    let c = checked("const a = x.name\n");
    assert_eq!(
        c.messages,
        ["`x` is `unknown`, and is used before anything says what it is: tell it apart first, with `typeof`, `Array.isArray`, `Object.hasOwn`, `instanceof` or `===`; until then it is only stored, compared, or passed where anything is taken (SPEC.md §6.3)"]
    );
}

#[test]
fn what_else_the_expression_holds_keeps_its_findings() {
    assert_eq!(
        found("const o = { k: 1 }\nconst a = x + o.j\nconst b = `${o.j}${x}${o.j}`\n"),
        [
            "E137 @3:17 j",
            "E137 @4:16 j",
            "E137 @4:26 j",
            "E138 @3:11 x",
            "E138 @4:20 x"
        ],
        "one finding for the `unknown`, and each of the others"
    );
    assert_eq!(
        found("const o = { k: 1 }\nconst a = x(o.j)\nconst b = x[o.j]\nconst c = Math.max(x, o.j)\nif (x) {\n  console.log(o.j)\n}\n"),
        [
            "E137 @3:15 j",
            "E137 @5:25 j",
            "E137 @7:17 j",
            "E138 @3:11 x",
            "E138 @4:11 x",
            "E138 @5:20 x",
            "E138 @6:5 x"
        ],
        "a read is one finding whatever its key is"
    );
}

#[test]
fn what_is_caught_keeps_its_own_finding() {
    assert_eq!(
        found("try {\n  console.log(1)\n} catch (e) {\n  console.log(e.message)\n  console.log(String(e))\n  console.log(e)\n}\n"),
        ["E131 @5:15 e", "E138 @6:22 e"],
        "a read of what is caught is E131, and that alone; any other use E138"
    );
}

#[test]
fn a_function_of_the_library_takes_an_unknown_only_where_it_takes_anything() {
    // By its type where it has one, by its name where it has none.
    assert_eq!(
        found("const m = new Map([[\"a\", 1]])\nconst a = m.get(x)\nconst b = [x].includes(x)\nconst c = [1].indexOf(x)\nconst o = { run: (v) => v }\nconst d = o.run(x)\nconst e = Array.of(x)\nconst g = Object.freeze(x)\nconst h = [Number.isFinite(x), Number.isInteger(x), Number.isSafeInteger(x), JSON.isRawJSON(x)]\nconsole.error(x)\n"),
        ["E138 @3:17 x", "E138 @5:23 x"],
        "a key of a `Map` of strings is a string, and what an array of numbers is searched for a number"
    );
    assert_eq!(
        found("const m = new Map([[x, 1]])\nm.set(x, 2)\nconst run = () => 1\nsetTimeout(run, 0, x)\nconst size = (first, second) => second.length\nconst n = size(x, \"s\")\nexport const out = [m]\n"),
        NONE,
        "each argument by its own place; a rest of anything takes anything"
    );
    assert_eq!(
        found("const s = \"ab\"\nconst a = s[0](x)\n"),
        ["E139 @3:11 s[0]"],
        "only a method of a text is told by the text"
    );
    assert_eq!(
        found("const console = { log: (v = 1) => v }\nconst Math = { abs: (v) => v }\nconst a = Math.abs(x)\n"),
        NONE,
        "what the file declares is no function of the library"
    );
}
