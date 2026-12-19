//! STORIES.md US-120: shape stability and excess properties (SPEC.md §3.3, §4.5).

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

fn found(text: &str) -> Vec<String> {
    checked(text).found
}

const AREA: &str = "function area(shape) {\n  return shape.width * shape.height\n}\n";

#[test]
fn a_literal_carries_no_key_its_parameter_never_reads() {
    let c = checked(&format!("{AREA}export const a = area({{ width: 1, height: 2 }})\nexport const b = area({{ width: 1, heigth: 2, height: 3 }})\n"));
    assert_eq!(c.found, ["E101 @5:35"]);
    assert_eq!(
        c.messages,
        ["`heigth` is never read by the parameter `shape` of `area`: a literal carries no key its receiver does not read; the nearest key that is read is `height` (SPEC.md §3.3)"]
    );
    // An arrow by name, a second parameter, a key written and a shorthand.
    assert_eq!(
        found("const move = (label, point) => {\n  point.x += 1\n  return `${label}${point.y}`\n}\nconst z = 3\nexport const m = move(\"a\", { x: 1, y: 2, z })\n"),
        ["E101 @6:42"]
    );
    // The nearest key is the one fewest changes away; a key that is no plain name
    // is not judged.
    let c = checked("function box(shape) {\n  return shape.width * shape.height * shape.depth\n}\nconst key = \"depth\"\nexport const all = [\n  box({ width: 1, height: 2, depth: 3, widht: 4 }),\n  box({ width: 1, height: 2, depth: 3, hieght: 4 }),\n  box({ width: 1, height: 2, depth: 3, dept: 4 }),\n  box({ width: 1, height: 2, depth: 3, eight: 4 }),\n  box({ width: 1, height: 2, depth: 3, wide: 4 }),\n  box({ width: 1, height: 2, depth: 3, deepth: 4 }),\n  box({ width: 1, \"height\": 2, [key]: 3, 4: 5 }),\n]\n");
    let nearest: Vec<&str> = c
        .messages
        .iter()
        .filter_map(|message| message.split("is read is `").nth(1))
        .filter_map(|rest| rest.split('`').next())
        .collect();
    assert_eq!(
        nearest,
        ["width", "height", "depth", "height", "width", "depth"]
    );
    // Not a value passed by name: only a literal is written for one receiver.
    assert_eq!(
        found(&format!("{AREA}const wide = Object.freeze({{ width: 1, height: 2, depth: 3 }})\nexport const a = area(wide)\n")),
        [""; 0]
    );
}

#[test]
fn excess_is_judged_for_each_receiver() {
    assert_eq!(
        found("function both(first, second) {\n  return first.x + second.y\n}\nexport const e = both({ x: 1, y: 2 }, { x: 1, y: 2 })\n"),
        ["E101 @4:31", "E101 @4:41"],
        "the same shape at two parameters: each is told the key it never reads"
    );
}

#[test]
fn a_receiver_that_uses_the_whole_value_reads_every_key() {
    assert_eq!(
        found("function keep(value) {\n  return value\n}\nfunction listed(o) {\n  return Object.keys(o).length + o.a\n}\nfunction spread(o) {\n  return { ...o, a: o.a }\n}\nfunction computed(o) {\n  const key = \"zz\"\n  return o[key] + o.a\n}\nfunction unused(o) {\n  return 1\n}\nfunction taken({ a }) {\n  return a\n}\nexport const all = [keep({ any: 1 }), listed({ a: 1, zz: 2 }), spread({ a: 1, zz: 2 }), computed({ a: 1, zz: 2 }), unused({ zz: 1 }), taken({ a: 1 })]\n"),
        [""; 0],
        "a generic parameter, one whose keys are asked, one spread, one read by a computed key; one never read is not judged"
    );
    // A pattern reads the keys it takes: no other, unless it takes the rest, and
    // a pattern of an array takes no key.
    assert_eq!(
        found("const taken = ({ a, b: named = 2 }) => a + named\nconst rest = ({ a, ...others }) => [a, others]\nconst listed = ([first]) => first\nexport const all = [taken({ a: 1, zz: 2 }), taken({ a: 1, b: 3 }), rest({ a: 1, zz: 2 }), listed([{ zz: 1 }])]\n"),
        ["E101 @4:35"]
    );
    // What is no function of the file by name is not judged.
    assert_eq!(
        found("const tools = { area: (shape) => shape.width }\nexport const a = tools.area({ width: 1, zz: 2 })\nexport const b = later({ zz: 1 })\nexport const c = Math.max({ zz: 1 })\n")
            .iter()
            .filter(|found| found.starts_with("E101"))
            .count(),
        0
    );
}

#[test]
fn a_literal_put_into_an_array_carries_no_key_nothing_reads() {
    let c = checked("const shapes = [{ id: 1 }]\nshapes.push({ id: 2, idd: 3 })\nshapes.unshift({ id: 4 })\nexport const ids = shapes.map((shape) => shape.id)\n");
    assert_eq!(c.found, ["E101 @2:22"]);
    assert_eq!(
        c.messages,
        ["`idd` is never read by anything that reads what `shapes` holds: a literal carries no key its receiver does not read; the nearest key that is read is `id` (SPEC.md §3.3)"]
    );
    // A key read by a pattern is read; so is every key once any value's keys are
    // asked; and what an exported array holds is read elsewhere.
    assert_eq!(
        found("const shapes = [{ id: 1, tag: \"a\" }]\nshapes.push({ id: 2, tag: \"b\" })\nexport const tags = shapes.map(({ tag }) => tag)\nexport const ids = shapes.map((shape) => shape.id)\n"),
        [""; 0]
    );
    assert_eq!(
        found("const shapes = [{ id: 1 }]\nshapes.push({ id: 2, extra: 3 })\nexport const keys = shapes.map((shape) => Object.keys(shape).length + shape.id)\n"),
        [""; 0]
    );
    assert_eq!(
        found("export const shapes = [{ id: 1 }]\nshapes.push({ id: 2, extra: 3 })\nexport const ids = shapes.map((shape) => shape.id)\n"),
        [""; 0]
    );
    // Not what is no array, nor another method.
    assert_eq!(
        found("const seen = new Set([{ id: 1 }])\nseen.add({ id: 2, extra: 3 })\nconst shapes = [{ id: 1 }]\nexport const at = shapes.indexOf({ id: 2, extra: 3 })\nexport const ids = [...seen].map((shape) => shape.id)\nshapes.push(1)\n")
            .iter()
            .filter(|found| found.starts_with("E101"))
            .count(),
        0
    );
}

#[test]
fn a_key_is_not_added_and_is_emptied_with_undefined() {
    let c = checked("const o = { a: 1, b: \"s\" }\no.c = 2\no.a = undefined\nconst seen = o.a\nfunction reset(target) {\n  target.b = undefined\n  return target.b\n}\nexport const r = reset({ b: \"t\" })\nclass P {\n  x = 1\n  m() {\n    this.y = 2\n  }\n}\nconst p = new P()\np.z = 3\np.x = undefined\n");
    assert_eq!(
        c.found,
        ["E129 @2:3", "E129 @13:10", "E129 @17:3", "E138 @18:7"],
        "a field of a class holds `undefined` when the class says so"
    );
    assert_eq!(
        [c.of("o"), c.of("seen"), c.of("r")],
        [
            "{ a: int32 | undefined, b: string }",
            "int32 | undefined",
            "string | undefined"
        ],
        "a key assigned `undefined` holds it or what it held: the shape stays"
    );
    // Only `undefined`, only by `=`, only a key of the name itself.
    assert_eq!(
        found("const o = { a: 1, inner: { b: 2 } }\no.a = \"s\"\no.inner.b = undefined\nconst u = undefined\no.a = u\n"),
        ["E138 @2:7", "E138 @3:13", "E138 @5:7"]
    );
}
