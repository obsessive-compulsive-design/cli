//! STORIES.md US-150, US-151 and US-152: the map of a program, its JSON, its graphs
//! for Graphviz and its Markdown (SPEC.md §13.6).

use sjs_bind::{Disk, ModuleGraph};
use sjs_map::{map_of, Map};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot;
use std::path::PathBuf;

const INDEX: &str = "import data from \"./data.json\" with { type: \"json\" }\nimport { Circle, origin } from \"./shapes.js\"\nimport { clamp, isSmall } from \"./util.js\"\n\n/**\n * The area of a circle of a radius, clamped.\n *\n * @param radius The radius.\n * @returns The area.\n */\nexport const area = (radius) => new Circle(clamp(radius)).area()\n\n/**\n * Whether the area of a circle is small.\n *\n * @param radius The radius.\n * @returns Whether it is.\n */\nexport function isSmallArea(radius) {\n  return isSmall(area(radius))\n}\n\n/** Where everything starts, and what the file holds. */\nexport const start = [origin, data]\n\nconsole.log(area(1), fetch)\n";
const SHAPES: &str = "import { clamp } from \"./util.js\"\n\n/**\n * A shape.\n *\n * @field name What it is called.\n */\nclass Shape {\n  name = \"shape\"\n\n  describe() {\n    return this.name\n  }\n}\n\n/**\n * A circle.\n *\n * @field radius How far its edge is from its middle.\n */\nexport class Circle extends Shape {\n  radius = 0\n\n  #drawn = 0\n\n  constructor(radius) {\n    super()\n    this.radius = clamp(radius)\n  }\n\n  area() {\n    this.#drawn += 1\n    return Math.PI * this.radius * this.radius\n  }\n}\n\n/** The middle of the drawing. */\nexport const origin = Object.freeze({ x: 0, y: 0 })\n\n/**\n * A point moved across.\n *\n * @param by How far.\n * @returns The point.\n */\nexport const moved = (by) => ({ x: by, y: 0 })\n";
const UTIL: &str = "/** The most a side may be. */\nexport const MAX = 100\n\n/**\n * A number no more than the most.\n *\n * @param value The number.\n * @returns The number, or the most.\n */\nexport const clamp = (value) => (value > MAX ? MAX : value)\n\n/**\n * Whether a number is small: by halves, until it is.\n *\n * @param value The number.\n * @returns Whether it is.\n */\nexport function isSmall(value) {\n  return value < 1 || (value < 4 && isSmall(value / 2))\n}\n\n/**\n * Counts down, by way of another.\n *\n * @param value From where.\n * @returns Zero.\n */\nexport function down(value) {\n  return value > 0 ? other(value) : 0\n}\n\n/**\n * Counts down, by way of the first.\n *\n * @param value From where.\n * @returns Zero.\n */\nexport function other(value) {\n  return down(value - 1)\n}\n\n/** One point. */\nexport const corner = { x: 1, y: 1 }\n\n/** Another, with a name. */\nexport const named = { x: 1, y: 1, name: \"n\" }\n";

/// The map of a program on disk, from its roots.
fn mapped(files: &[(&str, &str)], roots: &[&str]) -> Map {
    let dir = TempDir::new("us150").expect("a temporary directory");
    for (path, text) in files {
        dir.write(path, text).expect("a file");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let roots: Vec<PathBuf> = roots.iter().map(|root| base.join(root)).collect();
    let (graph, _) = ModuleGraph::load(&Disk, &base, &roots).expect("the program loads");
    let (links, _) = graph.link();
    map_of(&graph, &links, &roots)
}

fn program() -> Map {
    mapped(
        &[
            ("src/index.js", INDEX),
            ("src/shapes.js", SHAPES),
            ("src/util.js", UTIL),
            ("src/data.json", "{ \"a\": 1 }\n"),
        ],
        &["src/index.js"],
    )
}

#[test]
fn the_map_of_a_program_is_its_four_layers() {
    let map = program();
    let written = map.to_json();
    snapshot!("map", &written);
    assert_eq!(
        Map::from_json(&written),
        Ok(map.clone()),
        "read back as written"
    );
    assert_eq!(
        program().to_json(),
        written,
        "a second run writes the same bytes"
    );
}

#[test]
fn a_module_is_as_deep_as_the_shortest_way_to_it() {
    let map = program();
    let depths: Vec<String> = map
        .dependencies
        .iter()
        .map(|module| {
            format!(
                "{} {} [{}]",
                module.path,
                module.depth,
                module.imports.join(", ")
            )
        })
        .collect();
    assert_eq!(
        depths,
        [
            "src/data.json 1 []",
            "src/index.js 0 [src/data.json, src/shapes.js, src/util.js]",
            "src/shapes.js 1 [src/util.js]",
            "src/util.js 1 []"
        ],
        "`util.js` is one import from the root, and two by way of `shapes.js`"
    );
    let chain = mapped(
        &[
            ("a.js", "import { B } from \"./b.js\"\nexport const A = B\n"),
            ("b.js", "import { C } from \"./c.js\"\nimport { C as again } from \"./c.js\"\nexport const B = C + again\n"),
            ("c.js", "export const C = 1\n"),
        ],
        &["a.js", "c.js"],
    );
    let depths: Vec<(&str, usize)> = chain
        .dependencies
        .iter()
        .map(|m| (m.path.as_str(), m.depth))
        .collect();
    assert_eq!(
        depths,
        [("a.js", 0), ("b.js", 1), ("c.js", 0)],
        "a root is at 0, whatever imports it"
    );
    assert_eq!(
        chain.dependencies[1].imports,
        ["c.js"],
        "a module imported twice is named once"
    );
}

#[test]
fn a_module_says_its_exports_whether_it_is_pure_and_the_globals_it_names() {
    let map = program();
    let modules: Vec<String> = map
        .modules
        .iter()
        .map(|module| {
            let exports: Vec<&str> = module
                .exports
                .iter()
                .map(|e| e.signature.as_str())
                .collect();
            format!(
                "{} pure={} [{}] [{}]",
                module.path,
                module.pure,
                exports.join("; "),
                module.globals.join(", ")
            )
        })
        .collect();
    assert_eq!(
        modules,
        [
            "src/data.json pure=true [] []",
            "src/index.js pure=false [area(radius: number): number; isSmallArea(radius: number): boolean; start: [{ x: 0, y: 0 }, unknown]] [console, fetch]",
            "src/shapes.js pure=false [Circle(radius: number): Circle; moved<T>(by: T): { y: 0, x: T }; origin: { x: 0, y: 0 }] [Math, Object]",
            "src/util.js pure=true [MAX: 100; clamp(value: number): number; corner: { x: 1, y: 1 }; down: unknown; isSmall(value: number): boolean; named: { name: \"n\", x: 1, y: 1 }; other: unknown] []"
        ]
    );
}

#[test]
fn a_class_has_its_members_and_what_it_extends() {
    let map = program();
    let classes: Vec<String> = map
        .classes
        .iter()
        .map(|class| {
            let members = |list: &[sjs_map::Member]| {
                let all: Vec<String> = list
                    .iter()
                    .map(|m| format!("{}: {}", m.name, m.ty))
                    .collect();
                all.join("; ")
            };
            format!(
                "{}#{} extends [{}] fields [{}] methods [{}]",
                class.module,
                class.name,
                class.extends.join(", "),
                members(&class.fields),
                members(&class.methods)
            )
        })
        .collect();
    assert_eq!(
        classes,
        [
            "src/shapes.js#Circle extends [Shape] fields [#drawn: int32; radius: number] methods [area: (): number]",
            "src/shapes.js#Shape extends [] fields [name: string] methods [describe: (): string]"
        ],
        "where it is declared, and not where it is imported"
    );
    let errors = mapped(
        &[(
            "a.js",
            "class Mine extends RangeError {}\nexport const made = new Mine(\"m\")\n",
        )],
        &["a.js"],
    );
    assert_eq!(
        errors.classes[0].extends,
        ["RangeError", "Error"],
        "the whole chain, the nearest first"
    );
}

#[test]
fn a_shape_is_listed_when_two_exports_share_it() {
    let map = program();
    let shapes: Vec<String> = map
        .shapes
        .iter()
        .map(|shape| {
            format!(
                "{} = {} in [{}]",
                shape.name,
                shape.ty,
                shape.exports.join(", ")
            )
        })
        .collect();
    assert_eq!(
        shapes,
        ["{ x, y } = { x: 0, y: 0 } in [src/index.js#start, src/shapes.js#origin]"],
        "in a tuple and by itself; a shape of one export is not shared"
    );
    let shared = mapped(
        &[("a.js", "export const one = { k: 1 }\nexport const two = { k: 1 }\nexport const give = () => [{ k: 1 }]\nexport const take = (p = { k: 1 }) => p\nconst hidden = { k: 1 }\nexport const deep = { inner: { k: 1 }, also: Promise.resolve({ k: 1 }) }\nexport const alone = { j: hidden }\n")],
        &["a.js"],
    );
    let shapes: Vec<String> = shared
        .shapes
        .iter()
        .map(|s| format!("{} {}", s.name, s.exports.len()))
        .collect();
    assert_eq!(shapes, ["{ k } 5"], "what a function gives, an array, a promise and a key hold it too; what one export alone has is not listed: {:?}", shared.shapes);
}

#[test]
fn an_exported_function_reaches_what_it_calls_through_what_it_calls() {
    let map = program();
    let calls: Vec<String> = map
        .calls
        .iter()
        .map(|reach| {
            format!(
                "{}#{} -> [{}]",
                reach.module,
                reach.name,
                reach.reaches.join(", ")
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            "src/index.js#area -> [src/util.js#clamp]",
            "src/index.js#isSmallArea -> [src/index.js#area, src/util.js#clamp, src/util.js#isSmall]",
            "src/shapes.js#moved -> []",
            "src/util.js#clamp -> []",
            "src/util.js#down -> [src/util.js#down, src/util.js#other]",
            "src/util.js#isSmall -> [src/util.js#isSmall]",
            "src/util.js#other -> [src/util.js#down, src/util.js#other]"
        ],
        "through an import; a function that calls itself reaches itself, and two that call each other both"
    );
    let through = mapped(
        &[
            ("a.js", "import { shown } from \"./b.js\"\nimport * as ns from \"./b.js\"\nconst hidden = (v) => shown(v)\nexport const top = (v) => {\n  const inner = () => hidden(v)\n  return [inner(), ns.shown(v), v.shown(), missing(v)]\n}\nexport const value = 1\nexport { hidden as open }\n"),
            ("b.js", "export const shown = (v) => v\nexport const SHOWN = shown(1)\n"),
        ],
        &["a.js"],
    );
    let calls: Vec<String> = through
        .calls
        .iter()
        .map(|reach| {
            format!(
                "{}#{} -> [{}]",
                reach.module,
                reach.name,
                reach.reaches.join(", ")
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            "a.js#hidden -> [b.js#shown]",
            "a.js#top -> [a.js#hidden, b.js#shown]",
            "b.js#shown -> []"
        ],
        "through a function that is not exported, by name alone; exported in a list is exported"
    );
}

#[test]
fn a_program_the_grammar_rejects_and_an_empty_one_have_a_map() {
    let empty = mapped(&[("a.js", "")], &["a.js"]);
    assert_eq!(
        empty.to_json(),
        "{\n  \"version\": 1,\n  \"modules\": [\n    {\n      \"path\": \"a.js\",\n      \"pure\": true,\n      \"exports\": [],\n      \"globals\": []\n    }\n  ],\n  \"dependencies\": [\n    {\n      \"path\": \"a.js\",\n      \"depth\": 0,\n      \"imports\": []\n    }\n  ],\n  \"types\": {\n    \"classes\": [],\n    \"shapes\": []\n  },\n  \"calls\": []\n}\n"
    );
    let rejected = mapped(
        &[("a.js", "import { B } from \"./b.js\"\nimport { gone } from \"./gone.js\"\nexport const A = B\n"), ("b.js", "export const B = 1\nvar x = console\n")],
        &["a.js"],
    );
    let paths: Vec<(&str, usize)> = rejected
        .modules
        .iter()
        .map(|m| (m.path.as_str(), m.exports.len()))
        .collect();
    assert_eq!(
        paths,
        [("a.js", 1), ("b.js", 1)],
        "listed, its exports unknown"
    );
    assert_eq!(
        rejected.modules[1].globals, [""; 0],
        "what the grammar rejects is not read further"
    );
    assert_eq!(
        rejected.dependencies[0].imports,
        ["b.js"],
        "a path that names no module is no dependency"
    );
}

#[test]
fn what_is_no_map_is_refused_with_what_is_wrong() {
    let written = program().to_json();
    assert!(Map::from_json("{").is_err());
    assert_eq!(
        Map::from_json(&written.replacen("\"version\": 1", "\"version\": 3", 1)),
        Err("not version 1 of the map".to_owned())
    );
    for key in [
        "modules",
        "path",
        "pure",
        "exports",
        "name",
        "signature",
        "globals",
        "dependencies",
        "depth",
        "imports",
        "types",
        "classes",
        "module",
        "extends",
        "fields",
        "type",
        "methods",
        "shapes",
        "calls",
        "reaches",
    ] {
        let wanted = format!("\"{key}\": ");
        let places: Vec<usize> = written.match_indices(&wanted).map(|(at, _)| at).collect();
        assert!(!places.is_empty(), "{key}");
        for place in places {
            let mut broken = written.clone();
            broken.replace_range(place..place + wanted.len(), &format!("\"x{key}\": "));
            assert_eq!(
                Map::from_json(&broken),
                Err(format!("`{key}` is missing or of another kind")),
                "{key} at {place}"
            );
        }
    }
    for (from, to, key) in [
        ("\"depth\": 0", "\"depth\": -1", "depth"),
        ("\"depth\": 0", "\"depth\": \"0\"", "depth"),
        ("\"console\"", "1", "globals"),
        ("\"pure\": true", "\"pure\": 1", "pure"),
    ] {
        assert_eq!(
            Map::from_json(&written.replacen(from, to, 1)),
            Err(format!("`{key}` is missing or of another kind")),
            "{to}"
        );
    }
}

#[test]
fn shapes_are_found_in_unions_named_with_their_classes_and_listed_by_name() {
    let shared = mapped(
        &[("a.js", "class Pin {}\nconst flag = Math.random() < 0.5\nexport const either = flag ? { k: 1 } : 1\nexport const one = { k: 1 }\nexport const held = { pin: new Pin() }\nexport const again = [held]\nexport const first = { a: 1 }\nexport const second = [{ a: 1 }]\n")],
        &["a.js"],
    );
    let shapes: Vec<String> = shared
        .shapes
        .iter()
        .map(|shape| format!("{} = {} in {}", shape.name, shape.ty, shape.exports.len()))
        .collect();
    assert_eq!(
        shapes,
        [
            "{ a } = { a: 1 } in 2",
            "{ k } = { k: 1 } in 2",
            "{ pin } = { pin: Pin } in 2"
        ]
    );
}

#[test]
fn only_a_function_at_the_top_of_a_module_is_reached_and_only_an_exported_one_listed() {
    let through = mapped(
        &[
            ("a.js", "import data from \"./data.json\" with { type: \"json\" }\nimport * as ns from \"./b.js\"\nimport { shown, made } from \"./b.js\"\nimport { lost } from \"./bad.js\"\nconst quiet = () => shown(1)\nexport const handler = made\nexport const go = () => [handler(), quiet(), data(), ns(), lost(), made()]\n"),
            ("b.js", "export const shown = (v) => v\nconst pick = () => shown\nexport const made = pick()\n"),
            ("bad.js", "export const lost = () => 1\nvar x = 2\n"),
            ("data.json", "[1]\n"),
        ],
        &["a.js"],
    );
    let calls: Vec<String> = through
        .calls
        .iter()
        .map(|reach| {
            format!(
                "{}#{} -> [{}]",
                reach.module,
                reach.name,
                reach.reaches.join(", ")
            )
        })
        .collect();
    assert_eq!(
        calls,
        ["a.js#go -> [b.js#shown]", "b.js#shown -> []"],
        "through `quiet`, which is not exported; `handler` and `made` are exported and no functions of the text; what a rejected module, a JSON module and a namespace are is not followed"
    );
}

#[test]
fn a_global_is_a_name_of_the_ambient_table_that_the_module_does_not_declare() {
    let named = mapped(
        &[(
            "a.js",
            "const fetch = () => 1\nexport const out = [fetch(), mystery, console, console]\n",
        )],
        &["a.js"],
    );
    assert_eq!(
        named.modules[0].globals,
        ["console"],
        "once; not what is declared, nor what is unknown"
    );
}

/// Checks a graph against the grammar of the DOT language as far as these graphs
/// use it: `digraph name { … }` of statements that are an attribute, a node or
/// `node` with a list of attributes, an edge, or a subgraph of the same; every one
/// ends in `;` but a subgraph. `dot -Tsvg` has the last word, in CI.
fn assert_parses(graph: &str) {
    let mut tokens: Vec<String> = Vec::new();
    let mut rest = graph.chars().peekable();
    while let Some(first) = rest.next() {
        if first.is_whitespace() {
            continue;
        }
        let mut token = String::from(first);
        if first == '"' {
            loop {
                let next = rest.next().expect("a string ends in a quote");
                token.push(next);
                if next == '\\' {
                    token.push(rest.next().expect("an escape escapes something"));
                } else if next == '"' {
                    break;
                }
            }
        } else if first == '-' {
            token.push(rest.next().expect("an arrow"));
        } else if first.is_alphanumeric() {
            while let Some(next) = rest.next_if(|next| next.is_alphanumeric() || *next == '_') {
                token.push(next);
            }
        }
        tokens.push(token);
    }
    let name = |token: &String| token.starts_with(|c: char| c.is_alphanumeric() || c == '"');
    assert_eq!(tokens[0], "digraph", "{graph}");
    assert!(name(&tokens[1]) && tokens[2] == "{", "{graph}");
    let (mut at, mut depth) = (3, 1);
    while depth > 0 {
        let token = tokens.get(at).expect("every `{` has its `}`").as_str();
        at += 1;
        if token == "}" {
            depth -= 1;
        } else if token == "subgraph" {
            assert!(name(&tokens[at]) && tokens[at + 1] == "{", "{graph}");
            at += 2;
            depth += 1;
        } else {
            assert!(
                name(&tokens[at - 1]),
                "`{token}` starts a statement: {graph}"
            );
            if tokens[at] == "=" || tokens[at] == "->" {
                assert!(name(&tokens[at + 1]), "{graph}");
                at += 2;
            }
            if tokens[at] == "[" {
                while tokens[at] != "]" {
                    let pair = name(&tokens[at + 1]) && tokens[at + 2] == "=";
                    assert!(pair && name(&tokens[at + 3]), "{graph}");
                    at += 4;
                    assert!(tokens[at] == "," || tokens[at] == "]", "{graph}");
                }
                at += 1;
            }
            assert_eq!(tokens[at], ";", "{graph}");
            at += 1;
        }
    }
    assert_eq!(at, tokens.len(), "nothing follows the graph: {graph}");
}

#[test]
fn the_graphs_of_a_program_are_its_dependencies_and_its_classes() {
    let map = program();
    let (dependencies, classes) = (map.dependencies_dot(), map.classes_dot());
    snapshot!("dependencies.dot", &dependencies);
    snapshot!("classes.dot", &classes);
    assert_parses(&dependencies);
    assert_parses(&classes);
    assert!(
        dependencies.contains("  subgraph cluster_depth_1 {\n    label=\"depth 1\";\n    m0 [label=\"src/data.json\"];\n    m2 [label=\"src/shapes.js\"];\n    m3 [label=\"src/util.js\"];\n  }\n"),
        "the modules of one depth are one cluster: {dependencies}"
    );
    assert!(dependencies.contains("  m1 -> m0;\n  m1 -> m2;\n  m1 -> m3;\n  m2 -> m3;\n"));
}

#[test]
fn an_empty_program_is_two_empty_graphs() {
    let map = Map::default();
    let (dependencies, classes) = (map.dependencies_dot(), map.classes_dot());
    snapshot!("empty-dependencies.dot", &dependencies);
    snapshot!("empty-classes.dot", &classes);
    assert_eq!(
        dependencies,
        "digraph dependencies {\n  node [shape=box];\n}\n"
    );
    assert_parses(&dependencies);
    assert_parses(&classes);
}

#[test]
fn what_a_path_or_a_type_holds_is_quoted() {
    let map = mapped(
        &[
            (
                "src/a \"b\" \\c/in dex.js",
                "import { Base } from \"../base.js\"\n\n/**\n * One.\n *\n * @field at Where.\n * @field tags What.\n */\nexport class One extends Base {\n  at = { x: 0 }\n\n  tags = [\"a\", 1]\n\n  pick(first) {\n    return first ? this.at : this.tags\n  }\n}\n",
            ),
            (
                "src/a \"b\" \\c/other.js",
                "/** Unused. */\nexport class Base {}\n\n/** Local. */\nclass Mine extends Base {}\n\n/** Failed. */\nclass Failed extends Error {}\n\n/** Worse. */\nclass Worse extends Error {}\n\n/** All. */\nexport const all = [Mine, Failed, Worse]\n",
            ),
            ("src/base.js", "/** The base. */\nexport class Base {}\n"),
        ],
        &["src/a \"b\" \\c/in dex.js", "src/a \"b\" \\c/other.js"],
    );
    let (dependencies, classes) = (map.dependencies_dot(), map.classes_dot());
    snapshot!("quoted-dependencies.dot", &dependencies);
    snapshot!("quoted-classes.dot", &classes);
    assert_parses(&dependencies);
    assert_parses(&classes);
    assert!(
        dependencies.contains("m0 [label=\"src/a \\\"b\\\" \\\\c/in dex.js\"];"),
        "{dependencies}"
    );
    let names: Vec<(&str, &str)> = map
        .classes
        .iter()
        .map(|class| (class.module.as_str(), class.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("src/a \"b\" \\c/in dex.js", "One"),
            ("src/a \"b\" \\c/other.js", "Base"),
            ("src/a \"b\" \\c/other.js", "Failed"),
            ("src/a \"b\" \\c/other.js", "Mine"),
            ("src/a \"b\" \\c/other.js", "Worse"),
            ("src/base.js", "Base"),
        ]
    );
    assert!(
        classes.contains("  c0 -> c5;\n  c2 -> x0;\n  c3 -> c1;\n  c4 -> x0;\n}\n"),
        "a class of its own module first, then one of another, then a node of its own: {classes}"
    );
    assert_eq!(classes.matches("[shape=box, label=\"Error\"]").count(), 1);
    assert!(
        classes.contains("c0 [label=\"{One|at: \\{ x: int32 \\}\\ltags: readonly (int32 \\| string)[]\\l|pick: unknown\\l}"),
        "{classes}"
    );
}

/// The files of the map as Markdown, one after another, each under its name.
fn pages(map: &Map) -> String {
    let files = map.to_markdown();
    let pages = files
        .iter()
        .map(|(name, text)| format!("==> {name} <==\n{text}"));
    pages.collect::<Vec<String>>().join("\n")
}

#[test]
fn the_markdown_of_a_program_is_an_index_and_a_file_for_each_module() {
    let map = program();
    snapshot!("map.md", &pages(&map));
    let files = map.to_markdown();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.md",
            "src/data.json.md",
            "src/index.js.md",
            "src/shapes.js.md",
            "src/util.js.md"
        ]
    );
    assert_eq!(
        files[0].1,
        "# Modules\n\n## Depth 0\n\n- [src/index.js](src/index.js.md)\n\n## Depth 1\n\n- [src/data.json](src/data.json.md)\n- [src/shapes.js](src/shapes.js.md)\n- [src/util.js](src/util.js.md)\n"
    );
    assert_eq!(
        files[3].1,
        "# src/shapes.js\n\n[All modules](../index.md). Depth 1. It has top-level effects.\n\nGlobals: Math, Object.\n\n## Exports\n\n| Name | Signature |\n| --- | --- |\n| Circle | Circle(radius: number): Circle |\n| moved | moved\\<T\\>(by: T): \\{ y: 0, x: T \\} |\n| origin | origin: \\{ x: 0, y: 0 \\} |\n\n## Imports\n\n- [src/util.js](../src/util.js.md)\n\n## Imported by\n\n- [src/index.js](../src/index.js.md)\n"
    );
    assert_eq!(
        files[1].1,
        "# src/data.json\n\n[All modules](../index.md). Depth 1. Pure: it only declares.\n\n## Exports\n\nNone.\n\n## Imports\n\nNone.\n\n## Imported by\n\n- [src/index.js](../src/index.js.md)\n"
    );
    assert_eq!(map.to_markdown(), files, "a second run writes the same");
    assert_eq!(
        Map::default().to_markdown(),
        [("index.md".to_owned(), "# Modules\n".to_owned())]
    );
}

#[test]
fn modules_that_differ_only_by_directory_have_files_of_their_own() {
    let util = "/** One or the other. */\nexport const pick = (first) => (first ? 1 : \"a|b\")\n";
    let map = mapped(
        &[
            (
                "index.js",
                "import { pick as near } from \"./a/util.js\"\nimport { pick as far } from \"./b c/deep/util.js\"\n\n/** Both. */\nexport const both = [near(true), far(false)]\n",
            ),
            ("a/util.js", util),
            ("b c/deep/util.js", "import { pick } from \"../../a/util.js\"\n\nexport { pick }\n"),
        ],
        &["index.js"],
    );
    snapshot!("directories.md", &pages(&map));
    let files = map.to_markdown();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.md",
            "a/util.js.md",
            "b c/deep/util.js.md",
            "index.js.md"
        ]
    );
    assert!(
        files[0]
            .1
            .contains("- [b c/deep/util.js](b%20c/deep/util.js.md)\n"),
        "{}",
        files[0].1
    );
    assert!(
        files[1].1.contains("## Imported by\n\n- [b c/deep/util.js](../b%20c/deep/util.js.md)\n- [index.js](../index.js.md)\n"),
        "{}",
        files[1].1
    );
    assert!(
        files[2]
            .1
            .starts_with("# b c/deep/util.js\n\n[All modules](../../index.md). Depth 1."),
        "{}",
        files[2].1
    );
    assert!(
        files[2]
            .1
            .contains("## Imports\n\n- [a/util.js](../../a/util.js.md)\n"),
        "{}",
        files[2].1
    );
    assert!(
        files[3]
            .1
            .starts_with("# index.js\n\n[All modules](index.md). Depth 0."),
        "{}",
        files[3].1
    );
    assert!(
        files[1].1.contains("\\|"),
        "a `|` would end the cell: {}",
        files[1].1
    );
    let odd = Map {
        modules: vec![sjs_map::ModuleEntry {
            path: "../up/./a_b/é.js".to_owned(),
            pure: true,
            exports: Vec::new(),
            globals: Vec::new(),
        }],
        dependencies: vec![sjs_map::Dependency {
            path: "../up/./a_b/é.js".to_owned(),
            depth: 0,
            imports: Vec::new(),
        }],
        ..Map::default()
    };
    let files = odd.to_markdown();
    assert_eq!(
        files[1].0, "up/a_b/é.js.md",
        "nothing leads out of the output"
    );
    assert_eq!(
        files[0].1,
        "# Modules\n\n## Depth 0\n\n- [../up/./a\\_b/é.js](up/a_b/%C3%A9.js.md)\n"
    );
    assert!(
        files[1].1.contains("[All modules](../../index.md)"),
        "{}",
        files[1].1
    );
}
