//! STORIES.md US-119: frozen values and the candidates for a freeze (SPEC.md §3.4).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{check_expressions, freeze_candidates, infer_bindings, Facts};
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
    let mut diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    let candidates = freeze_candidates(&source, &tree, &bindings, &facts, &mut types);
    assert!(candidates
        .iter()
        .all(|found| found.is_hand_edit() && found.replacement.is_some()));
    diagnostics.extend(candidates.iter().cloned());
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

const HEAD: &str = "const flag = Math.random() < 0.5\n";

fn after(body: &str) -> Vec<String> {
    found(&format!("{HEAD}{body}"))
}

#[test]
fn a_frozen_value_is_not_written_to() {
    let c = checked("const o = Object.freeze({ a: 1 })\no.a = 2\no[\"a\"] = 3\no.a += 1\no.a++\n++o.a\nconst xs = Object.freeze([1, 2])\nxs.push(3)\nxs[0] = 4\nconst ys = xs.map((x) => x)\nconst total = o.a + xs.length + ys.length\nconst kept = Object.freeze({ a: 1 })\nconst pair = Object.freeze([1, 2])\n");
    assert_eq!(
        c.found,
        [
            "E122 @2:1",
            "E122 @3:1",
            "E122 @4:1",
            "E122 @5:1",
            "E122 @6:3",
            "E122 @8:4",
            "E122 @9:1"
        ]
    );
    assert_eq!(
        [&c.messages[0], &c.messages[5]],
        [
            "`o` is frozen, and this writes to it: a frozen value is not written to (SPEC.md §3.4)",
            "`xs` is frozen, and `push` changes it: a frozen value is not written to (SPEC.md §3.4)"
        ]
    );
    assert_eq!(
        [c.of("kept"), c.of("pair")],
        ["{ a: 1 }", "[1, 2]"],
        "what `Object.freeze` returns is what it is passed, held as that is"
    );
}

#[test]
fn a_value_is_frozen_from_where_it_is_frozen() {
    assert_eq!(
        after("const late = { a: 1 }\nlate.a = 2\nObject.freeze(late)\nlate.a = 3\nconst maybe = [1]\nif (flag) {\n  Object.freeze(maybe)\n}\nmaybe.push(2)\nconst looped = { a: 1 }\nwhile (looped.a < 9) {\n  looped.a += 1\n  Object.freeze(looped)\n}\n"),
        ["E122 @5:1", "E122 @10:7", "E122 @13:3"],
        "on some way there: past a branch, and round a loop"
    );
    // A binding given a frozen value holds one; given another, it does not.
    assert_eq!(
        after("const o = Object.freeze({ a: 1 })\nconst alias = o\nalias.a = 2\nlet held = o\nheld.a = 3\nheld = { a: 4 }\nheld.a = 5\nheld = Object.freeze({ a: 6 })\nheld.a = 7\nlet other = { a: 8 }\nother = held\nother.a = 9\nconst free = { a: 1 }\nfree.a = 0\nconst same = free\nsame.a = 2\n"),
        ["E122 @4:1", "E122 @6:1", "E122 @10:1", "E122 @13:1"]
    );
}

#[test]
fn a_freeze_is_shallow_and_a_copy_is_free() {
    assert_eq!(
        after("const o = Object.freeze({ a: 1, inner: { x: 1 }, items: [1] })\nconst copy = { ...o }\ncopy.a = 2\nconst list = Object.freeze([1])\nconst more = [...list]\nmore.push(2)\no.inner.x = 2\no.items.push(2)\nconst m = Object.freeze(new Map())\nm.set(1, 2)\nconst s = Object.freeze({ push: (v) => v })\ns.push(1)\n"),
        [""; 0],
        "what a key holds is written to; a `Map` is not kept by a freeze; `push` of what is no array changes nothing"
    );
    // `Object.isFrozen` says nothing, and a `freeze` that is not `Object`'s is none.
    assert_eq!(
        after("const o = { a: 1 }\nconst lib = { freeze: (v) => v }\nlib.freeze(o)\nif (Object.isFrozen(o)) {\n  o.a = 2\n}\no.a = 3\nObject.freeze()\n"),
        ["S020 @3:13"]
    );
}

#[test]
fn a_frozen_value_is_not_passed_to_what_mutates_it() {
    let c = checked("function bump(target, by) {\n  target.a += by\n}\nfunction read(target) {\n  return target.a\n}\nconst o = Object.freeze({ a: 1 })\nconst free = { a: 1 }\nbump(o, 1)\nbump(free, 1)\nconst seen = read(o)\nbump({ a: seen }, 1)\nseen.toFixed(0)\n");
    assert_eq!(c.found, ["E122 @9:6"]);
    assert_eq!(
        c.messages,
        ["`o` is frozen, and the function it is passed to mutates it: a frozen value is not written to (SPEC.md §3.4)"]
    );
}

#[test]
fn a_function_sees_what_is_frozen_outside_it() {
    assert_eq!(
        after("const o = Object.freeze({ a: 1 })\nconst late = { a: 1 }\nfunction f() {\n  o.a = 2\n  late.a = 3\n  const own = { a: 1 }\n  own.a = 4\n  Object.freeze(own)\n  const inner = Object.freeze({ a: 1 })\n  inner.a = 5\n  return () => {\n    inner.a = 6\n  }\n}\nlate.a = 7\nObject.freeze(late)\nf()\n"),
        ["E122 @5:3", "E122 @6:3", "E122 @11:3", "E122 @13:5"],
        "what is frozen anywhere may be frozen when the function runs"
    );
}

#[test]
fn the_value_of_a_field_is_not_judged() {
    // It runs when an instance is made, which nothing here says when.
    assert_eq!(
        after("const o = Object.freeze({ a: 1 })\nclass K {\n  field = (o.a = 2)\n}\nexport const k = new K()\n"),
        [""; 0]
    );
}

#[test]
fn a_parameter_is_frozen_from_where_the_function_freezes_it() {
    assert_eq!(
        after("function seal(target) {\n  target.a = 1\n  Object.freeze(target)\n  target.a = 2\n}\nseal({ a: 0 })\n"),
        ["E122 @5:3"]
    );
}

#[test]
fn a_class_an_instance_of_which_is_frozen_assigns_no_field_in_a_method() {
    let class = "class P {\n  x = 0\n  constructor() {\n    this.x = 1\n  }\n  move() {\n    this.x += 1\n  }\n  set to(v) {\n    this.x = v\n  }\n  get twice() {\n    return this.x * 2\n  }\n  reset(target) {\n    target.x = 0\n  }\n  static made = 0\n  static count() {\n    this.made += 1\n  }\n}\n";
    let c = checked(&format!(
        "{class}const p = Object.freeze(new P())\nconst t = p.twice\n"
    ));
    assert_eq!(c.found, ["E122 @7:5", "E122 @10:5"]);
    assert_eq!(
        c.messages[0],
        "an instance of this class is frozen, and this writes to a field of it: a frozen value is not written to (SPEC.md §3.4)"
    );
    assert_eq!(
        found(&format!("{class}const p = new P()\np.move()\n")),
        [""; 0]
    );
}

#[test]
fn a_const_literal_never_mutated_and_never_frozen_is_a_candidate() {
    let c = checked(
        "const shape = { x: 1 }\nconst list = [1, 2]\nconst total = shape.x + list.length\n",
    );
    assert_eq!(c.found, ["S020 @1:15", "S020 @2:14"]);
    assert_eq!(
        c.messages[0],
        "`shape` is never mutated and never frozen: `Object.freeze(…)` would say so and hold the program to it (SPEC.md §3.4)"
    );
    let source = SourceFile::new("a.js", b"const shape = { x: 1 }\n".to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let candidates = freeze_candidates(&source, &tree, &bindings, &facts, &mut types);
    let fixes: Vec<_> = candidates
        .iter()
        .map(|found| {
            (
                found.current.clone(),
                found.replacement.clone(),
                found.is_hand_edit(),
            )
        })
        .collect();
    assert_eq!(
        fixes,
        [(
            Some("{ x: 1 }".to_owned()),
            Some("Object.freeze({ x: 1 })".to_owned()),
            true
        )]
    );
}

#[test]
fn what_is_mutated_frozen_or_exported_is_no_candidate() {
    assert_eq!(
        after("function bump(target) {\n  target.a += 1\n}\nconst each = (list, visit) => visit(list)\nconst written = { a: 1 }\nwritten.a = 2\nconst pushed = [1]\npushed.push(2)\nconst nested = { items: [1], inner: { x: 1 } }\nnested.items.push(2)\nconst deep = { inner: { x: 1 } }\ndeep.inner.x = 2\nconst pre = { a: 1 }\n++pre.a\nconst spread = { a: 1 }\nif (flag) {\n  pre.a = 0\n}\n[spread.a] = [2]\nconst passed = { a: 1 }\nbump(passed)\nconst either = { a: 1 }\nconst or = { a: 1 }\nbump(flag ? either : (or))\nconst absent = flag ? { a: 1 } : undefined\nconst spare = { a: 1 }\nbump(absent ?? spare)\nconst apply = (item, visit) => visit(item)\nconst handed = { a: 1 }\napply(handed, (it) => {\n  it.a = 2\n})\nconst named = { a: 1 }\neach(named, bump)\nconst frozen = Object.freeze({ a: 1 })\nconst later = { a: 1 }\nObject.freeze(later)\nexport const shown = { a: 1 }\nconst listed = { a: 1 }\nexport { listed }\nlet held = { a: 1 }\nheld = { a: 2 }\nconst text = \"a\"\nconst [first] = [1]\n"),
        [""; 0],
        "a write through what a key holds counts; so does a parameter that is mutated, through a choice and through a callback"
    );
    // What only reads them leaves them candidates.
    assert_eq!(
        after("function read(target) {\n  return target.a\n}\nconst each = (list, visit) => visit(list)\nconst a = { a: 1 }\nconst b = [1]\nconst n = read(a) + each(b, (list) => list.length)\nconst named = { add: 1, set: 2 }\nconst m = named.add + named.set\nconst apply = (item, visit) => visit(item)\nconst changed = { a: 1 }\napply(changed, (it) => {\n  it.a = 2\n})\n"),
        ["S020 @6:11", "S020 @7:11", "S020 @9:15"],
        "a key named as a mutating method is, read, no mutation"
    );
}
