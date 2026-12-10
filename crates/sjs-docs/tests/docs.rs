//! STORIES.md US-154: the documentation of a program and its Markdown (SPEC.md
//! §13.7).

use sjs_bind::{Disk, ModuleGraph};
use sjs_docs::{docs_of, Docs, Entry, Example, ModulePage, Status};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot;
use std::path::PathBuf;

const INDEX: &str = r#"/**
 * Areas of shapes.
 *
 * Everything here is in square units.
 */

import data from "./data.json" with { type: "json" }
import { Circle } from "./shapes/circle.js"
import { clamp, oldClamp } from "./util.js"

/**
 * The area of a circle of a radius, clamped.
 *
 * The radius is clamped first, so the area is never more than that of the
 * largest circle.
 *
 * @param radius The radius.
 * @returns The area.
 * @throws RangeError When the radius is negative.
 * @see ./util.js#clamp
 * @see ./missing.js#nothing
 * @since 1.2
 * @example
 * ```js
 * expect(area(0)).toBe(0)
 * ```
 * @example
 * ```js
 * expect(area(1)).toBe(3)
 * ```
 * @example
 * ```js
 * const fence = "a ``` b"
 * expect(fence.length).toBe(7)
 * ```
 */
export const area = (radius) => {
  if (radius < 0) {
    throw new RangeError("negative")
  }
  return new Circle(clamp(radius)).area()
}

/** The area the old way. */
export const oldArea = (radius) => oldClamp(radius) * 2

/** Doubles: a helper nobody outside sees. */
const double = (value) => value * 2

/** Twice the area. */
export const twice = (radius) => double(area(radius))

export const bare = area(1)
"#;
const CIRCLE: &str = r"/**
 * A circle.
 *
 * @field radius How far its edge is from its middle.
 */
export class Circle {
  radius = 0

  constructor(radius) {
    this.radius = radius
  }

  area() {
    return Math.PI * this.radius * this.radius
  }
}
";
const UTIL: &str = r"/** The most a side may be. */
const MAX = 100

/**
 * A number no more than the most.
 *
 * @param value The number.
 * @returns The number, or the most.
 */
const clampTo = (value) => (value > MAX ? MAX : value)

/**
 * The old way to clamp.
 *
 * @deprecated Use `clamp`.
 * @param value The number.
 * @returns The number, or the most.
 */
export const oldClamp = (value) => clampTo(value)

export { clampTo as clamp }
";

/// The documentation of a program on disk, from its roots.
fn documented(files: &[(&str, &str)], roots: &[&str]) -> Docs {
    let dir = TempDir::new("us154").expect("a temporary directory");
    for (path, text) in files {
        dir.write(path, text).expect("a file");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let roots: Vec<PathBuf> = roots.iter().map(|root| base.join(root)).collect();
    let (graph, _) = ModuleGraph::load(&Disk, &base, &roots).expect("the program loads");
    let (links, _) = graph.link();
    docs_of(&graph, &links, &roots)
}

fn program() -> Docs {
    documented(
        &[
            ("src/index.js", INDEX),
            ("src/shapes/circle.js", CIRCLE),
            ("src/util.js", UTIL),
            ("src/data.json", "{ \"scale\": 2 }\n"),
        ],
        &["src/index.js"],
    )
}

/// The files, one after another, each under its name.
fn pages(docs: &Docs) -> String {
    let files = docs.to_markdown();
    let pages = files
        .iter()
        .map(|(name, text)| format!("==> {name} <==\n{text}"));
    pages.collect::<Vec<String>>().join("\n")
}

fn page<'a>(docs: &'a Docs, path: &str) -> &'a ModulePage {
    let found = docs.modules.iter().find(|module| module.path == path);
    found.expect("the module")
}

fn export<'a>(docs: &'a Docs, path: &str, name: &str) -> &'a Entry {
    let exports = page(docs, path).exports.iter();
    exports
        .into_iter()
        .find(|entry| entry.name == name)
        .expect("the export")
}

#[test]
fn the_documentation_of_a_program_is_what_its_comments_and_inference_say() {
    let docs = program();
    let paths: Vec<(&str, usize)> = docs
        .modules
        .iter()
        .map(|module| (module.path.as_str(), module.depth))
        .collect();
    assert_eq!(
        paths,
        [
            ("src/data.json", 1),
            ("src/index.js", 0),
            ("src/shapes/circle.js", 1),
            ("src/util.js", 1)
        ]
    );
    let index = page(&docs, "src/index.js");
    assert_eq!(index.summary, "Areas of shapes.");
    assert_eq!(index.description, "Everything here is in square units.");
    assert_eq!(
        index.imports,
        ["src/data.json", "src/shapes/circle.js", "src/util.js"]
    );
    assert_eq!(page(&docs, "src/util.js").importers, ["src/index.js"]);
    assert_eq!(page(&docs, "src/data.json").summary, "");
    let area = export(&docs, "src/index.js", "area");
    assert_eq!(area.signature, "area(radius: int32): number");
    assert_eq!(area.summary, "The area of a circle of a radius, clamped.");
    assert_eq!(
        area.description,
        "The radius is clamped first, so the area is never more than that of the largest circle."
    );
    assert_eq!(
        area.params,
        [("radius".to_owned(), "The radius.".to_owned())]
    );
    assert_eq!(area.returns.as_deref(), Some("The area."));
    assert_eq!(
        area.throws,
        [(
            "RangeError".to_owned(),
            "When the radius is negative.".to_owned()
        )]
    );
    assert_eq!(area.see, ["./util.js#clamp", "./missing.js#nothing"]);
    assert_eq!(area.since.as_deref(), Some("1.2"));
    assert_eq!(area.deprecated, None);
    let examples: Vec<(&str, &Status)> = area
        .examples
        .iter()
        .map(|example| (example.code.as_str(), &example.status))
        .collect();
    assert_eq!(
        examples,
        [
            ("expect(area(0)).toBe(0)\n", &Status::NotRun),
            ("expect(area(1)).toBe(3)\n", &Status::NotRun),
            (
                "const fence = \"a ``` b\"\nexpect(fence.length).toBe(7)\n",
                &Status::NotRun
            ),
        ]
    );
}

#[test]
fn an_export_has_the_comment_of_what_it_names_and_the_rest_is_internal() {
    let docs = program();
    let index = page(&docs, "src/index.js");
    let bare = export(&docs, "src/index.js", "bare");
    assert_eq!(
        *bare,
        Entry {
            name: "bare".to_owned(),
            signature: "bare: number".to_owned(),
            ..Entry::default()
        },
        "an export nothing is said of has its signature"
    );
    let internal: Vec<(&str, &str, &str)> = index
        .internal
        .iter()
        .map(|entry| {
            (
                entry.name.as_str(),
                entry.signature.as_str(),
                entry.summary.as_str(),
            )
        })
        .collect();
    assert_eq!(
        internal,
        [("double", "", "Doubles: a helper nobody outside sees.")]
    );
    let clamp = export(&docs, "src/util.js", "clamp");
    assert_eq!(
        (clamp.signature.as_str(), clamp.summary.as_str()),
        (
            "clamp(value: int32): int32",
            "A number no more than the most."
        ),
        "an export under another name has the comment of what it names"
    );
    assert_eq!(
        export(&docs, "src/util.js", "oldClamp")
            .deprecated
            .as_deref(),
        Some("Use `clamp`.")
    );
    let hidden: Vec<&str> = page(&docs, "src/util.js")
        .internal
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        hidden,
        ["MAX"],
        "what is exported in a list is not internal"
    );
    let circle = export(&docs, "src/shapes/circle.js", "Circle");
    assert_eq!(
        circle.fields,
        [(
            "radius".to_owned(),
            "How far its edge is from its middle.".to_owned()
        )]
    );
    assert_eq!(program(), docs, "a second run reads the same");
}

#[test]
fn the_markdown_is_an_index_and_a_file_for_each_module() {
    let mut docs = program();
    let area = docs.modules[1]
        .exports
        .iter_mut()
        .find(|entry| entry.name == "area")
        .expect("the export");
    area.examples[0].status = Status::Passed;
    area.examples[1].status =
        Status::Failed("expected 3.141592653589793 to be 3\n  at src/index.js:28".to_owned());
    snapshot!("docs.md", &pages(&docs));
    let files = docs.to_markdown();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.md",
            "src/data.json.md",
            "src/index.js.md",
            "src/shapes/circle.js.md",
            "src/util.js.md"
        ]
    );
    assert_eq!(
        files[0].1,
        "# Documentation\n\n## Depth 0\n\n### [src/index.js](src/index.js.md)\n\nAreas of shapes.\n\n- `area`: The area of a circle of a radius, clamped.\n- `bare`\n- `oldArea`: The area the old way.\n- `twice`: Twice the area.\n\n## Depth 1\n\n### [src/data.json](src/data.json.md)\n\n### [src/shapes/circle.js](src/shapes/circle.js.md)\n\n- `Circle`: A circle.\n\n### [src/util.js](src/util.js.md)\n\n- `clamp`: A number no more than the most.\n- `oldClamp` (deprecated): The old way to clamp.\n"
    );
    let index = &files[2].1;
    assert!(
        index.starts_with("# src/index.js\n\n[Index](../index.md). Depth 0.\n\nAreas of shapes.\n\nEverything here is in square units.\n\n## Exports\n\n### `area`\n\n```text\narea(radius: int32): number\n```\n\nThe area of a circle of a radius, clamped.\n\nThe radius is clamped first, so the area is never more than that of the largest circle.\n\n**Parameters**\n\n- `radius`: The radius.\n\n**Returns** The area.\n\n**Throws**\n\n- `RangeError`: When the radius is negative.\n\n**See**\n\n- [`./util.js#clamp`](../src/util.js.md)\n- `./missing.js#nothing`\n\n**Since** 1.2\n\n**Example** (passed)\n\n```js\nexpect(area(0)).toBe(0)\n```\n\n**Example** (failed)\n\n```js\nexpect(area(1)).toBe(3)\n```\n\n```text\nexpected 3.141592653589793 to be 3\n  at src/index.js:28\n```\n\n**Example** (not run)\n\n````js\nconst fence = \"a ``` b\"\nexpect(fence.length).toBe(7)\n````\n\n### `bare`\n\n```text\nbare: number\n```\n\n### `oldArea`\n"),
        "{index}"
    );
    assert!(
        index.ends_with("\n## Imports\n\n- [src/data.json](../src/data.json.md)\n- [src/shapes/circle.js](../src/shapes/circle.js.md)\n- [src/util.js](../src/util.js.md)\n\n## Imported by\n\nNone.\n\n<details>\n<summary>Internal</summary>\n\n### `double`\n\nDoubles: a helper nobody outside sees.\n\n</details>\n"),
        "what is not exported is folded away, and has no signature: {index}"
    );
    assert_eq!(
        files[1].1,
        "# src/data.json\n\n[Index](../index.md). Depth 1.\n\n## Exports\n\nNone.\n\n## Imports\n\nNone.\n\n## Imported by\n\n- [src/index.js](../src/index.js.md)\n"
    );
    assert!(
        files[3].1.starts_with("# src/shapes/circle.js\n\n[Index](../../index.md). Depth 1.\n\n## Exports\n\n### `Circle`\n\n```text\nCircle(radius: int32): Circle\n```\n\nA circle.\n\n**Fields**\n\n- `radius`: How far its edge is from its middle.\n\n## Imports\n"),
        "{}",
        files[3].1
    );
    assert!(
        files[4].1.contains("### `oldClamp`\n\n```text\noldClamp(value: int32): int32\n```\n\n> **Deprecated.** Use `clamp`.\n\nThe old way to clamp.\n\n**Parameters**"),
        "{}",
        files[4].1
    );
    assert_eq!(docs.to_markdown(), files, "a second run writes the same");
    assert_eq!(
        Docs::default().to_markdown(),
        [("index.md".to_owned(), "# Documentation\n".to_owned())]
    );
}

#[test]
fn a_tag_is_a_name_and_its_prose_and_an_example_may_have_no_code() {
    let docs = documented(
        &[(
            "index.js",
            "/**\n * Adds.\n *\n * @param left\n * @param right   The other,\n *   on two lines.\n * @returns The sum.\n * @example\n */\nexport const add = (left, right) => left + right\n",
        )],
        &["index.js"],
    );
    let add = export(&docs, "index.js", "add");
    assert_eq!(
        add.params,
        [
            ("left".to_owned(), String::new()),
            ("right".to_owned(), "The other, on two lines.".to_owned())
        ]
    );
    assert_eq!(
        add.examples,
        [Example {
            code: String::new(),
            status: Status::NotRun
        }]
    );
    let files = docs.to_markdown();
    assert!(
        files[1]
            .1
            .starts_with("# index.js\n\n[Index](index.md). Depth 0.\n\n## Exports\n"),
        "{}",
        files[1].1
    );
    assert!(
        files[1]
            .1
            .contains("**Example** (not run)\n\n```js\n\n```\n"),
        "{}",
        files[1].1
    );
}
