//! STORIES.md US-163: what is at a place of a file, for an editor: a name with
//! its type where it is read, and the call a place is inside of.

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{call_at, hover_at, infer_bindings, Facts};
use sjs_syntax::parse;
use sjs_types::Types;

/// The text without its `|`, and where the `|` was.
fn placed(marked: &str) -> (String, usize) {
    let at = marked.find('|').expect("a place");
    (marked.replacen('|', "", 1), at)
}

/// What hovering at the `|` of a text shows, with the name it is shown for.
fn hover(marked: &str) -> Option<(String, String)> {
    let (text, at) = placed(marked);
    let source = SourceFile::new("a.js", text.into_bytes()).expect("text");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let found = hover_at((&source, &tree, &bindings), &facts, &mut types, at, &|_| {
        None
    })?;
    let name = source.slice(&found.span).expect("a name").to_owned();
    let declared = found
        .declaration
        .map(|at| bindings.declarations[at].name.clone());
    assert!(
        declared.iter().all(|declared| *declared == name),
        "{declared:?} {name}"
    );
    Some((name, found.notation))
}

fn shown(marked: &str) -> String {
    hover(marked).map_or("-".to_owned(), |(_, notation)| notation)
}

/// The call the `|` of a text is in: its label, its parameters, the active one.
fn call(marked: &str) -> Option<(String, Vec<String>, usize)> {
    let (text, at) = placed(marked);
    let source = SourceFile::new("a.js", text.into_bytes()).expect("text");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let found = call_at((&source, &tree, &bindings), &facts, &mut types, at, &|_| {
        None
    })?;
    Some((found.label, found.parameters, found.active))
}

const KIND: &str = "const kind = (value) => {\n  if (typeof value === \"number\") {\n    return value > 0\n  }\n  return value.length > 0\n}\nexport const a = [kind(1), kind(\"a\")]\n";
const BOX: &str = "class Box {\n  value = 0\n  constructor(value) {\n    this.value = value\n  }\n  map(change) {\n    return new Box(change(this.value))\n  }\n}\nexport const b = new Box(1).map((v) => v + 1)\n";
const GREET: &str =
    "const greet = (name, loud) => loud ? name : \"\"\nexport const a = greet(\"a\", true)\n";

/// A text with a `|` put before the first `to` in it... after `before` of it.
fn mark(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1)
}

#[test]
fn a_name_is_shown_with_its_type_where_it_is_read_and_where_it_is_declared() {
    let text = "const count = 1\nexport const more = count + 1\n";
    assert_eq!(shown(&mark(text, "= count", "= cou|nt")), "count: 1");
    assert_eq!(
        shown(&mark(text, "const count", "const cou|nt")),
        "count: 1"
    );
    assert_eq!(
        shown(&mark(text, "const count", "const |count")),
        "count: 1",
        "at its start"
    );
    assert_eq!(
        shown(&mark(text, "const count", "const count|")),
        "count: 1",
        "at its end"
    );
    let found = hover(&mark(text, "more", "mo|re")).expect("a name");
    assert_eq!(found, ("more".to_owned(), "more: number".to_owned()));
    // Where there is no name, nothing is shown: an operator, a space, a keyword,
    // the end of the text.
    for nothing in [
        mark(text, "count + 1", "count |+ 1"),
        mark(text, "= 1\n", " |= 1\n"),
        mark(text, "export", "ex|port"),
        format!("{text}|"),
    ] {
        assert_eq!(hover(&nothing), None, "{nothing}");
    }
    // A name that has no type has nothing to show; an import that is not known
    // neither.
    let untyped = "const f = (x) => x.y\nexport const g = f\n";
    assert_eq!(hover(&mark(untyped, "= f\n", "= |f\n")), None);
    assert_eq!(hover(&mark(untyped, "x.y", "|x.y")), None);
    let far = "import { far } from \"./far.js\"\nexport const a = far(1)\n";
    assert_eq!(hover(&mark(far, "far(1)", "fa|r(1)")), None);
}

#[test]
fn a_narrowed_binding_has_its_narrowed_type_at_each_place() {
    assert_eq!(
        shown(&mark(KIND, "return value >", "return val|ue >")),
        "value: int32"
    );
    assert_eq!(
        shown(&mark(KIND, "return value.length", "return valu|e.length")),
        "value: string"
    );
    assert_eq!(
        shown(&mark(KIND, "(value) =>", "(val|ue) =>")),
        "value: int32 | string",
        "where it is declared, it is all it may be"
    );
    assert_eq!(
        shown(&mark(KIND, "typeof value", "typeof valu|e")),
        "value: int32 | string",
        "and where it is tested"
    );
    assert_eq!(
        shown(&mark(KIND, "value.length", "value.len|gth")),
        "length: int32"
    );
}

#[test]
fn a_generic_function_is_shown_as_the_call_it_is_named_in_has_it() {
    let text = "const same = (value) => value\nexport const a = same(1)\nexport const b = same(\"x\")\nexport const other = same\n";
    assert_eq!(
        shown(&mark(text, "same(1)", "sa|me(1)")),
        "same(value: int32): int32"
    );
    assert_eq!(
        shown(&mark(text, "same(\"x\")", "sa|me(\"x\")")),
        "same(value: string): string"
    );
    assert_eq!(
        shown(&mark(text, "const same", "const sa|me")),
        "same<T>(value: T): T",
        "where it is declared, it is generic"
    );
    assert_eq!(
        shown(&mark(text, "other = same", "other = sa|me")),
        "same<T>(value: T): T",
        "and where it is named and not called"
    );
    // A class that is made, and a method that is called, are as they are there.
    assert_eq!(
        shown(&mark(BOX, "new Box(1)", "new Bo|x(1)")),
        "Box(value: int32): Box<int32>"
    );
    assert_eq!(
        shown(&mark(BOX, "class Box", "class Bo|x")),
        "Box<T>(value: T): Box<T>"
    );
    assert_eq!(
        shown(&mark(BOX, ".map((v)", ".ma|p((v)")),
        "map(a: (a: int32): number): Box<number>"
    );
    assert_eq!(
        shown(&mark(BOX, "this.value))", "this.val|ue))")),
        "value: int32 | T"
    );
    // Passed to a call, it is not what that call calls: it is as it is declared.
    let passed = "const same = (value) => value\nconst apply = (f, x) => f(x)\nexport const a = apply(same, 1)\n";
    assert_eq!(
        shown(&mark(passed, "apply(same", "apply(sa|me")),
        "same<T>(value: T): T"
    );
    // A rest parameter is what the call passes for it too; and what is called
    // and is no function is what it is.
    let rest =
        "const all = (first, ...parts) => [first, parts]\nexport const a = all(1, \"a\", \"b\")\n";
    assert_eq!(
        shown(&mark(rest, "= all", "= al|l")),
        "all(first: int32, ...rest: string[]): readonly (int32 | readonly string[])[]"
    );
    let number = "const n = 1\nexport const a = n(1)\n";
    assert_eq!(shown(&mark(number, "= n(", "= n|(")), "n: 1");
    assert_eq!(
        shown(&mark(BOX, "change(this", "chan|ge(this")),
        "change(a: int32 | T): U",
        "a parameter that is called"
    );
}

#[test]
fn a_call_is_shown_with_what_it_takes_and_which_argument_is_being_written() {
    let label = "greet<T>(name: T, loud: boolean): string | T";
    let parameters = vec!["name: T".to_owned(), "loud: boolean".to_owned()];
    let found = call(&mark(GREET, "greet(\"a\"", "greet(|\"a\"")).expect("a call");
    assert_eq!(found, (label.to_owned(), parameters.clone(), 0));
    let found = call(&mark(GREET, ", true", ",| true")).expect("a call");
    assert_eq!(
        found,
        (label.to_owned(), parameters.clone(), 1),
        "after the comma"
    );
    let found = call(&mark(GREET, "\"a\",", "\"a\"|,")).expect("a call");
    assert_eq!(found.2, 0, "before it");
    let found = call(&mark(GREET, "true)", "true|)")).expect("a call");
    assert_eq!(found.2, 1, "up to the parenthesis that closes it");
    // Outside the parentheses there is no call.
    assert_eq!(call(&mark(GREET, "true)", "true)|")), None);
    assert_eq!(call(&mark(GREET, "greet(\"a\"", "greet|(\"a\"")), None);
    assert_eq!(call(&mark(GREET, "export", "|export")), None);

    // The innermost call is the one.
    let nested = "const same = (value) => value\nconst two = (a, b) => [a, b]\nexport const a = two(1, same(2))\n";
    let inner = call(&mark(nested, "same(2)", "same(|2)")).expect("a call");
    assert_eq!(inner.0, "same<T>(value: T): T");
    let outer = call(&mark(nested, "same(2))", "same(2)|)")).expect("a call");
    assert_eq!(
        (outer.0.as_str(), outer.2),
        ("two<T, U>(a: T, b: U): readonly (T | U)[]", 1)
    );
    let outer = call(&mark(nested, ", same", ", sa|me")).expect("a call");
    assert_eq!(
        outer.2, 1,
        "in the name of the inner one, the outer one is being written"
    );

    // What is passed after the last parameter is passed for the rest.
    let rest =
        "const sum = (first, ...parts) => parts.length + first\nexport const a = sum(1, 2, 3, 4)\n";
    let found = call(&mark(rest, "3, 4", "3, |4")).expect("a call");
    assert_eq!(found.0, "sum(first: int32, ...rest: int32[]): number");
    assert_eq!((found.1.len(), found.2), (2, 1));
    assert_eq!(call(&mark(rest, "sum(1", "sum(|1")).expect("a call").2, 0);

    // A class that is made, a method, and a parameter that is called.
    let made = call(&mark(BOX, "new Box(1)", "new Box(|1)")).expect("a call");
    assert_eq!(made.0, "Box<T>(value: T): Box<T>");
    let method = call(&mark(BOX, ".map((v)", ".map(|(v)")).expect("a call");
    assert_eq!(method.0, "map<U>(a: (a: int32): U): Box<U>");
    assert_eq!(method.1, ["a: (a: int32): U"]);
    let callback = call(&mark(BOX, "change(this", "change(|this")).expect("a call");
    assert_eq!(callback.0, "change(a: int32 | T): U");

    // What is called is no function, or has no type.
    assert_eq!(call("const n = 1\nexport const a = n(|1)\n"), None);
    assert_eq!(call("export const a = unknownThing(|1)\n"), None);
    assert_eq!(
        call("export const a = [1].map(|(v) => v)\n"),
        None,
        "a method of the language's own"
    );
}
