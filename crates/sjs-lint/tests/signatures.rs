//! STORIES.md US-134: a signature wider than its use (S021, SPEC.md §8.5).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{infer_bindings, Facts, Site};
use sjs_lint::check_signatures;
use sjs_syntax::parse;
use sjs_types::{TypeId, Types};

const NONE: [&str; 0] = [];

/// What takes a number or a string, and what takes an `int32`.
const HEAD: &str = "const format = (value) => `<${value}>`\nconst count = (value) => value + 1\nconsole.log(format(1.5), format(\"word\"), count(1), count(2))\n";

/// `CODE @line:column text -- message` of each finding, the lines counted after what
/// the file starts with; `elsewhere` are types other modules pass for the parameter
/// named `value` of the function named `show`.
fn told_with(body: &str, elsewhere: &[TypeId]) -> Vec<String> {
    let text = format!("{HEAD}{body}");
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let mut given = Facts::default();
    let mut declared = bindings.declarations.iter().enumerate();
    let shown = declared.rfind(|(_, declared)| declared.name == "value");
    let sites = elsewhere.iter().map(|&ty| Site {
        path: "other.js".to_owned(),
        span: source.span(0, 1).expect("a span"),
        ty,
    });
    let sites: Vec<Site> = sites.collect();
    if let Some((parameter, _)) = shown.filter(|_| !sites.is_empty()) {
        given.external_sites.insert(parameter, sites);
    }
    let facts = infer_bindings(&source, &tree, &bindings, &given, &mut types);
    let found = check_signatures(&source, &bindings, &facts, &mut types);
    assert!(found
        .iter()
        .all(|found| found.path == "a.js" && found.replacement.is_none()));
    assert!(found.iter().all(|found| found.code.is_hand_edit()));
    found
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {} -- {}",
                d.code,
                d.span.start.line - 3,
                d.span.start.column,
                source.slice(&d.span).unwrap_or_default(),
                d.message
            )
        })
        .collect()
}

fn told(body: &str) -> Vec<String> {
    told_with(body, &[])
}

#[test]
fn a_parameter_that_takes_more_than_any_call_passes_is_s021() {
    assert_eq!(
        told("export const show = (value) => format(value)\nexport const TWO = show(2)\n"),
        ["S021 @1:22 value -- `value` of `show` takes a `number | string`, and every call passes a `int32`: the signature is wider than any call uses (SPEC.md §8.5)"]
    );
    assert_eq!(
        told("export function show(value) {\n  return format(value)\n}\nexport const BOTH = [show(\"a\"), show(\"b\")]\n"),
        ["S021 @1:22 value -- `value` of `show` takes a `number | string`, and every call passes a `string`: the signature is wider than any call uses (SPEC.md §8.5)"],
        "a literal is its primitive: a signature is not narrowed to the values written"
    );
    assert_eq!(
        told("function show(value) {\n  return format(value)\n}\nconsole.log(show(2))\nexport { show }\n").len(),
        1,
        "exported in a list"
    );
}

#[test]
fn a_signature_as_wide_as_its_calls_is_fine() {
    assert_eq!(
        told("export const show = (value) => format(value)\nexport const BOTH = [show(2.5), show(\"a\")]\n"),
        NONE
    );
    assert_eq!(
        told(
            "export const next = (value) => count(value)\nexport const TWO = [next(1), next(5)]\n"
        ),
        NONE,
        "the calls pass an `int32`, which is what is taken"
    );
    assert_eq!(
        told("export const show = (value) => format(value)\n"),
        NONE,
        "with no call there is nothing to be wider than"
    );
    assert_eq!(
        told("const show = (value) => format(value)\nconsole.log(show(2))\n"),
        NONE,
        "what is not exported is its module's own"
    );
    assert_eq!(
        told("export const double = (value) => value * 2\nexport const same = (value) => value\nexport const OUT = [double(1), same(\"a\")]\n"),
        NONE,
        "what the calls alone give a type, and what is generic"
    );
    assert_eq!(
        told("export const pair = (value, other) => [format(value), other]\nexport const OUT = pair(2, \"a\")\n"),
        NONE,
        "a generic function is as wide as it is meant to be"
    );
}

#[test]
fn the_calls_of_other_modules_count() {
    let body = "export const show = (value) => format(value)\nexport const TWO = show(2)\n";
    assert_eq!(
        told_with(body, &[TypeId::STRING, TypeId::NUMBER]),
        NONE,
        "they pass a string and a number"
    );
    assert_eq!(
        told_with(body, &[TypeId::INT32]).len(),
        1,
        "they pass what this module passes"
    );
    assert_eq!(
        told_with("export const show = (value) => format(value)\n", &[TypeId::STRING]),
        ["S021 @1:22 value -- `value` of `show` takes a `number | string`, and every call passes a `string`: the signature is wider than any call uses (SPEC.md §8.5)"],
        "called from elsewhere alone"
    );
}

#[test]
fn classes_are_told_by_name() {
    let body = "class Cat {\n  name() {\n    return \"cat\"\n  }\n}\nclass Dog {\n  name() {\n    return \"dog\"\n  }\n}\nclass Puppy extends Dog {}\nconst nameOf = (pet) => pet.name()\nconsole.log(nameOf(new Cat()), nameOf(new Dog()))\nexport const show = (value) => nameOf(value)\nexport const NAME = show(new Puppy())\n";
    assert_eq!(
        told(body),
        ["S021 @14:22 value -- `value` of `show` takes a `Cat | Dog`, and every call passes a `Puppy`: the signature is wider than any call uses (SPEC.md §8.5)"]
    );
}
