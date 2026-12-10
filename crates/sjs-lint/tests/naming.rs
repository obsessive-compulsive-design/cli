//! STORIES.md US-131: how things are named (SPEC.md §8.3).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{infer_bindings, Facts};
use sjs_lint::{
    check_naming, is_camel_case, is_module_name, is_pascal_case, is_upper_snake, kebab_case,
    reads_as_boolean,
};
use sjs_syntax::parse;
use sjs_types::Types;

const NONE: [&str; 0] = [];

/// `CODE @line:column text -- message` of each finding of a file named `path`.
fn told_in(path: &str, text: &str) -> Vec<String> {
    let source = SourceFile::new(path, text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let found = check_naming(&source, &tree, &bindings, &facts, &types);
    assert!(found.iter().all(|found| found.path == path));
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

/// The findings of `a.js`, without their messages.
fn found(text: &str) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(" -- ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told_in("a.js", text).into_iter().map(cut).collect()
}

#[test]
fn the_cases_are_what_their_patterns_say() {
    for name in ["a", "max", "maxSize", "parseURL", "a1", "isNaN2", "x2y"] {
        assert!(is_camel_case(name), "{name}");
    }
    for name in ["", "Max", "max_size", "MAX", "1a", "a-b", "$a", "é"] {
        assert!(!is_camel_case(name), "{name}");
    }
    for name in ["A", "Widget", "HTTPClient", "A1", "MAX"] {
        assert!(is_pascal_case(name), "{name}");
    }
    for name in ["", "widget", "My_Class", "1A", "A-B"] {
        assert!(!is_pascal_case(name), "{name}");
    }
    for name in ["A", "MAX", "MAX_SIZE", "A1", "A_1", "URL_2_RE", "A1B2"] {
        assert!(is_upper_snake(name), "{name}");
    }
    for name in [
        "",
        "max",
        "Max",
        "MAX_",
        "_MAX",
        "MAX__SIZE",
        "1A",
        "MAX_size",
        "MAX-SIZE",
    ] {
        assert!(!is_upper_snake(name), "{name}");
    }
}

#[test]
fn a_boolean_reads_as_one() {
    for name in [
        "isReady",
        "hasName",
        "canRun",
        "shouldStop",
        "isNaN2",
        "is2",
        "IS_READY",
        "HAS_1",
        "CAN_RUN",
        "SHOULD_STOP",
    ] {
        assert!(reads_as_boolean(name), "{name}");
    }
    for name in [
        "ready", "is", "island", "hash", "cannot", "shoulder", "isready", "IS", "ISREADY",
        "Is_Ready", "Has_", "wasReady", "",
    ] {
        assert!(!reads_as_boolean(name), "{name}");
    }
}

#[test]
fn a_class_is_its_file_in_kebab_case() {
    for (class, file) in [
        ("Widget", "widget"),
        ("MyModule", "my-module"),
        ("HTTPClient", "http-client"),
        ("XMLHTTPRequest", "xmlhttp-request"),
        ("A", "a"),
        ("AB", "ab"),
        ("ABc", "a-bc"),
        ("Point2D", "point2-d"),
        ("Vec3", "vec3"),
        ("ParseURL", "parse-url"),
        ("lower", "lower"),
        ("aB", "a-b"),
    ] {
        assert_eq!(kebab_case(class), file, "{class}");
    }
}

#[test]
fn a_module_is_named_in_lower_case_words() {
    for file in [
        "a.js",
        "my-module.js",
        "my-module.test.js",
        "a1-b2.js",
        "2.js",
        "http-client.js",
    ] {
        assert!(is_module_name(file), "{file}");
    }
    for file in [
        "MyModule.js",
        "my_module.js",
        "my-module.ts",
        "my-module",
        ".js",
        ".hidden.js",
        "-a.js",
        "a-.js",
        "a--b.js",
        "a.spec.js",
        "a.test.test.js",
        ".test.js",
        "a.JS",
        "é.js",
    ] {
        assert!(!is_module_name(file), "{file}");
    }
}

#[test]
fn a_constant_of_the_module_that_is_a_primitive_is_upper_snake() {
    assert_eq!(
        found("const MAX = 1\nconst MAX_SIZE = 1.5\nconst NAME = \"a\"\nconst BIG = 1n\nconst EITHER = Math.random() < 0.5 ? 1 : \"one\"\nconst TEXT = [NAME].join(\"\")\nexport const OUT = [MAX, MAX_SIZE, BIG, EITHER, TEXT].length\n"),
        NONE
    );
    assert_eq!(
        found("const max = 1\nconst Max = 1.5\nconst maxSize = \"a\"\nconst max_size = 1n\nconst either = Math.random() < 0.5 ? 1 : \"one\"\n"),
        [
            "E150 @1:7 max",
            "E150 @2:7 Max",
            "E150 @3:7 maxSize",
            "E150 @4:7 max_size",
            "E150 @5:7 either"
        ]
    );
    assert_eq!(
        found("const CONFIG = {}\nconst URL_RE = /x/v\nconst LIST = [1]\nconst MAYBE = [1].at(0)\nconst MAKE = () => 1\nlet COUNT = 0\nCOUNT += 1\n"),
        [
            "E150 @1:7 CONFIG",
            "E150 @2:7 URL_RE",
            "E150 @3:7 LIST",
            "E150 @4:7 MAYBE",
            "E150 @5:7 MAKE",
            "E150 @6:5 COUNT"
        ],
        "an object, a regex, an array, what may be `undefined`, a function and a `let` are camelCase"
    );
    assert_eq!(
        found("function f() {\n  const MAX = 1\n  const max = 1\n  return MAX + max\n}\nif (f() > 1) {\n  const LIMIT = 2\n  console.log(LIMIT)\n}\n"),
        ["E150 @2:9 MAX", "E150 @7:9 LIMIT"],
        "only a constant of the module is one"
    );
    assert_eq!(
        found("const known = unknownName\nconst KNOWN = unknownName\nconst Known = unknownName\nconst { a, B } = unknownName\n"),
        ["E150 @3:7 Known"],
        "what has no type is either"
    );
}

#[test]
fn everything_else_is_camel_case_and_a_class_pascal_case() {
    assert_eq!(
        found("const config = { A: 1, \"B-c\": 2 }\nfunction parseURL(text, { deep }, ...rest) {\n  let count = 0\n  try {\n    count += 1\n  } catch (error) {\n    console.log(error)\n  }\n  return [text, deep, rest, count]\n}\nclass HTTPClient {\n  baseUrl = \"\"\n  #retryCount = 0\n  static made = 0\n  get size() {\n    return this.#retryCount\n  }\n  send() {}\n  constructor() {}\n  *[Symbol.iterator]() {}\n}\nconst client = new HTTPClient()\nexport const out = [config, parseURL, client]\n"),
        NONE,
        "the keys of an object are no names of the program"
    );
    assert_eq!(
        found("function Parse_URL(Text, { Deep }, ...Rest) {\n  let Count = 0\n  try {\n    Count += 1\n  } catch (Error_) {\n    console.log(Error_)\n  }\n  return [Text, Deep, Rest, Count]\n}\nclass http_client {\n  BaseUrl = \"\"\n  #Retry_count = 0\n  static MADE = 0\n  get Size() {\n    return 1\n  }\n  Send() {}\n}\nclass widget {}\n"),
        [
            "E150 @1:10 Parse_URL",
            "E150 @1:20 Text",
            "E150 @1:28 Deep",
            "E150 @1:39 Rest",
            "E150 @2:7 Count",
            "E150 @5:12 Error_",
            "E150 @10:7 http_client",
            "E150 @19:7 widget",
            "E150 @11:3 BaseUrl",
            "E150 @12:3 #Retry_count",
            "E150 @13:10 MADE",
            "E150 @14:7 Size",
            "E150 @17:3 Send"
        ]
    );
    assert_eq!(
        found("import { MAX, Widget, snake_case as Other } from \"./x.js\"\nimport * as NS from \"./y.js\"\nconst _ = 1\nconst _unused = [2]\nconst _Unused = [3]\nconst _SPARE = 4\nfunction f(_skipped, _) {\n  return [MAX, Widget, Other, NS]\n}\nexport const out = f\n"),
        ["E150 @5:7 _Unused"],
        "an import is named where it is declared; a name kept with `_` is judged after it"
    );
}

#[test]
fn the_messages_say_the_case() {
    assert_eq!(
        told_in("a.js", "const max = 1\nconst LIST = [1]\nclass widget {\n  Size = 1\n}\nfunction F(A) {\n  return A\n}\nconst Known = unknownName\n"),
        [
            "E150 @1:7 max -- `max` is a constant of the module that is a primitive: its name is in UPPER_SNAKE, `^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$` (SPEC.md §8.3)",
            "E150 @2:7 LIST -- `LIST` is a binding: its name is in camelCase, `^[a-z][A-Za-z0-9]*$` (SPEC.md §8.3)",
            "E150 @3:7 widget -- `widget` is a class: its name is in PascalCase, `^[A-Z][A-Za-z0-9]*$` (SPEC.md §8.3)",
            "E150 @6:10 F -- `F` is a function: its name is in camelCase, `^[a-z][A-Za-z0-9]*$` (SPEC.md §8.3)",
            "E150 @6:12 A -- `A` is a parameter: its name is in camelCase, `^[a-z][A-Za-z0-9]*$` (SPEC.md §8.3)",
            "E150 @9:7 Known -- `Known` is a constant of the module: its name is in camelCase, or UPPER_SNAKE for a primitive (SPEC.md §8.3)",
            "E150 @4:3 Size -- `Size` is a member of a class: its name is in camelCase, `^[a-z][A-Za-z0-9]*$` (SPEC.md §8.3)"
        ]
    );
}

#[test]
fn what_is_exactly_a_boolean_reads_as_one_and_nothing_else_does() {
    assert_eq!(
        found("const IS_READY = true\nconst HAS_MORE = Math.random() < 0.5\nfunction f(isDeep, text) {\n  let canGo = isDeep\n  canGo = text === \"a\"\n  return canGo ? 1 : 2\n}\nconst isSmall = (n) => n < 1\nfunction hasAny(list) {\n  return list.length > 0\n}\nexport const OUT = [f(IS_READY, \"a\"), isSmall(1), hasAny([HAS_MORE])].length\n"),
        NONE
    );
    assert_eq!(
        told_in("a.js", "const READY = true\nfunction f(deep) {\n  const small = deep === true\n  return small\n}\nconst flip = (isOn) => !isOn\nexport const OUT = [f(READY), flip(true)].length\n"),
        [
            "E151 @1:7 READY -- `READY` is a boolean: the name of one starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @2:10 f -- `f` is a boolean: the name of one starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @3:9 small -- `small` is a boolean: the name of one starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @6:7 flip -- `flip` is a boolean: the name of one starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)"
        ],
        "a function that gives a boolean is named as one"
    );
    assert_eq!(
        told_in("a.js", "const IS_READY = 1\nconst hasItems = [1]\nfunction canCount(shouldAdd) {\n  return shouldAdd + 1\n}\nexport const OUT = canCount(IS_READY) + hasItems.length\n"),
        [
            "E151 @1:7 IS_READY -- `IS_READY` reads as a boolean and is a `1`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @2:7 hasItems -- `hasItems` reads as a boolean and is a `[1]`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @3:10 canCount -- `canCount` reads as a boolean and is a `number`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)",
            "E151 @3:19 shouldAdd -- `shouldAdd` reads as a boolean and is a `int32`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)"
        ]
    );
    assert_eq!(
        found("const isSame = (isLeft, right) => isLeft === right\nconst keep = (isKept) => isKept\nexport const out = [isSame, keep]\n"),
        NONE,
        "what a type parameter stands for is not asked"
    );
    assert_eq!(
        found("const maybe = [true].at(0)\nconst isMaybe = [true].at(0)\nconst isUnknown = unknownName\nconst unknown = unknownName\nfunction isNaN2(isOther) {\n  return isOther\n}\nconst island = 1\nexport const out = [maybe, isMaybe, isUnknown, unknown, isNaN2, island]\n"),
        ["E151 @2:7 isMaybe", "E150 @8:7 island"],
        "`boolean | undefined` is no boolean, and what has no type is not asked"
    );
}

#[test]
fn a_finding_names_the_class_of_what_is_no_boolean() {
    assert_eq!(
        told_in("a.js", "class Door {}\nexport const isDoor = new Door()\n"),
        ["E151 @2:14 isDoor -- `isDoor` reads as a boolean and is a `Door`: only a boolean starts with `is`, `has`, `can` or `should` (SPEC.md §8.3)"]
    );
}

#[test]
fn a_member_of_a_class_is_named_by_what_it_holds() {
    assert_eq!(
        found("class Door {\n  isOpen = false\n  #hasLock = true\n  width = 1\n  isWide() {\n    return this.width > 1\n  }\n  get canOpen() {\n    return this.#hasLock\n  }\n  label() {\n    return \"door\"\n  }\n}\nexport const door = new Door()\n"),
        NONE
    );
    assert_eq!(
        found("class Door {\n  open = false\n  #lock = true\n  isWidth = 1\n  wide() {\n    return this.isWidth > 1\n  }\n  get openable() {\n    return this.#lock\n  }\n  hasLabel() {\n    return \"door\"\n  }\n  set canWidth(value) {\n    console.log(value)\n  }\n}\nexport const door = new Door()\n"),
        [
            "E151 @2:3 open",
            "E151 @3:3 #lock",
            "E151 @4:3 isWidth",
            "E151 @5:3 wide",
            "E151 @8:7 openable",
            "E151 @11:3 hasLabel"
        ],
        "a field, a private one, a method and a getter; a setter gives nothing"
    );
    assert_eq!(
        found("class A {\n  isOne = 1\n}\nclass B {\n  isTwo = true\n  one = true\n}\nexport const out = [new A(), new B()]\n"),
        ["E151 @2:3 isOne", "E151 @6:3 one"],
        "each class by its own members"
    );
}

#[test]
fn a_file_is_named_as_a_module_and_by_its_only_class() {
    let text = "export const A = 1\n";
    for path in [
        "my-module.js",
        "my-module.test.js",
        "src/deep/a.js",
        "src\\deep\\a.js",
        "Dir/Name_/a.js",
    ] {
        assert_eq!(told_in(path, text), NONE, "{path}");
    }
    assert_eq!(
        told_in("src/MyModule.js", text),
        ["E152 @1:1 export -- `MyModule.js` is no name of a module: lower case words joined by `-`, with `.test` before `.js` for a test (SPEC.md §8.3)"]
    );
    assert_eq!(
        told_in("my_module.js", "// a note\n\nconst a = unknownName\n").len(),
        1
    );
    assert_eq!(told_in("my_module.js", ""), ["E152 @1:1  -- `my_module.js` is no name of a module: lower case words joined by `-`, with `.test` before `.js` for a test (SPEC.md §8.3)"]);
    let class = "export class Widget {}\n";
    assert_eq!(told_in("widget.js", class), NONE);
    assert_eq!(
        told_in("widgets.js", class),
        ["E152 @1:1 export -- `widgets.js` exports the class `Widget` and nothing else: a module is named by its class, `widget.js` (SPEC.md §8.3)"]
    );
    assert_eq!(
        told_in("http-client.js", "export class HTTPClient {}\n"),
        NONE
    );
    assert_eq!(
        told_in("xmlhttp-request.js", "export class XMLHTTPRequest {}\n"),
        NONE
    );
    assert_eq!(
        told_in("h-t-t-p-client.js", "export class HTTPClient {}\n").len(),
        1
    );
    assert_eq!(
        told_in(
            "widgets.js",
            "export class Widget {}\nexport const SIZE = 1\n"
        ),
        NONE,
        "a class and something else"
    );
    assert_eq!(
        told_in(
            "widgets.js",
            "class Widget {}\nexport const widget = new Widget()\n"
        ),
        NONE,
        "a class that is not exported"
    );
    assert_eq!(
        told_in(
            "widgets.js",
            "export const widget = 1\nexport function f() {}\nclass Widget {}\nexport { Widget }\n"
        )
        .iter()
        .filter(|told| told.starts_with("E152"))
        .count(),
        0,
        "only `export class` alone names the file"
    );
    assert_eq!(
        told_in("Widget.js", class),
        ["E152 @1:1 export -- `Widget.js` is no name of a module: lower case words joined by `-`, with `.test` before `.js` for a test (SPEC.md §8.3)"],
        "one finding for a file"
    );
}
