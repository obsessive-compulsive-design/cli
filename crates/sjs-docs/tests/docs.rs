//! STORIES.md US-154 and US-155: the documentation of a program, its Markdown and
//! its site (SPEC.md §13.7).

use sjs_bind::{Disk, ModuleGraph};
use sjs_docs::{
    docs_of, example_files, example_findings, Docs, Entry, Example, ModulePage, Status,
};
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
            local: "bare".to_owned(),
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

/// The program, with one example that passed and one that failed.
fn run_program() -> Docs {
    let mut docs = program();
    let area = docs.modules[1]
        .exports
        .iter_mut()
        .find(|entry| entry.name == "area")
        .expect("the export");
    area.examples[0].status = Status::Passed;
    area.examples[1].status = Status::Failed("expected 3.14 to be 3".to_owned());
    docs
}

/// The pages, one after another, each under its name.
fn site(docs: &Docs) -> String {
    let files = docs.to_html();
    let pages = files
        .iter()
        .map(|(name, text)| format!("==> {name} <==\n{text}"));
    pages.collect::<Vec<String>>().join("\n")
}

/// A page without its scripts.
fn unscripted(page: &str) -> String {
    let mut parts = page.split("<script>");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(part.split_once("</script>").expect("a script ends").1);
    }
    out
}

#[test]
fn the_site_is_an_index_and_a_page_for_each_module_each_needing_no_other_file() {
    let docs = run_program();
    snapshot!("docs.html", &site(&docs));
    let files = docs.to_html();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.html",
            "src/data.json.html",
            "src/index.js.html",
            "src/shapes/circle.js.html",
            "src/util.js.html"
        ]
    );
    for (name, page) in &files {
        assert_eq!(sjs_testkit::html::well_formed(page), Ok(()), "{name}");
        assert!(page.starts_with("<!DOCTYPE html>\n") && page.contains("<style>\n:root {"));
        for outside in ["http", "src=", "<link", "@import", "url("] {
            assert!(
                !page.contains(outside),
                "{name}: `{outside}` would need another file"
            );
        }
        assert_eq!(
            page.matches("<script>").count(),
            usize::from(name == "index.html"),
            "only the index has a script: {name}"
        );
    }
    let page = &files[2].1;
    assert!(
        page.contains("<title>src/index.js</title>") && page.contains("<body>\n<p><a href=\"../index.html\">Index</a></p>\n<h1>src/index.js</h1>\n<p class=\"soft\">Depth 0.</p>\n<p>Areas of shapes.</p>\n<p>Everything here is in square units.</p>\n<section id=\"area\">\n<h2><code>area</code></h2>\n<pre><code>area(radius: int32): number</code></pre>\n<p>The area of a circle of a radius, clamped.</p>\n<p>The radius is clamped first, so the area is never more than that of the largest circle.</p>\n<h3>Parameters</h3>\n<dl>\n<dt><code>radius</code></dt>\n<dd>The radius.</dd>\n</dl>\n<h3>Returns</h3>\n<p>The area.</p>\n<h3>Throws</h3>\n<dl>\n<dt><code>RangeError</code></dt>\n<dd>When the radius is negative.</dd>\n</dl>\n<h3>See</h3>\n<ul>\n<li><a href=\"../src/util.js.html#clamp\"><code>./util.js#clamp</code></a></li>\n<li><code>./missing.js#nothing</code></li>\n</ul>\n<h3>Since</h3>\n<p>1.2</p>\n<h3>Example <span class=\"passed\">(passed)</span></h3>\n<pre><code>expect(area(0)).toBe(0)</code></pre>\n<h3>Example <span class=\"failed\">(failed)</span></h3>\n<pre><code>expect(area(1)).toBe(3)</code></pre>\n<pre><code>expected 3.14 to be 3</code></pre>\n<h3>Example <span class=\"soft\">(not run)</span></h3>\n<pre><code>const fence = &quot;a ``` b&quot;\nexpect(fence.length).toBe(7)</code></pre>\n</section>\n<section id=\"bare\">\n<h2><code>bare</code></h2>\n<pre><code>bare: number</code></pre>\n</section>\n"),
        "{page}"
    );
    assert!(
        page.ends_with("<h2>Imports</h2>\n<ul>\n<li><a href=\"../src/data.json.html\">src/data.json</a></li>\n<li><a href=\"../src/shapes/circle.js.html\">src/shapes/circle.js</a></li>\n<li><a href=\"../src/util.js.html\">src/util.js</a></li>\n</ul>\n<h2>Imported by</h2>\n<p class=\"soft\">None.</p>\n<details>\n<summary>Internal</summary>\n<section id=\"double\">\n<h2><code>double</code></h2>\n<p>Doubles: a helper nobody outside sees.</p>\n</section>\n</details>\n</body>\n</html>\n"),
        "{page}"
    );
    assert!(
        files[1].1.contains("<h1>src/data.json</h1>\n<p class=\"soft\">Depth 1.</p>\n<p class=\"soft\">No exports.</p>\n<h2>Imports</h2>\n<p class=\"soft\">None.</p>\n<h2>Imported by</h2>\n<ul>\n"),
        "{}",
        files[1].1
    );
    assert!(
        files[3]
            .1
            .contains("<p><a href=\"../../index.html\">Index</a></p>")
            && files[3]
                .1
                .contains("<h3>Fields</h3>\n<dl>\n<dt><code>radius</code></dt>"),
        "{}",
        files[3].1
    );
    assert!(
        files[4].1.contains("<p class=\"deprecated\"><strong>Deprecated.</strong> Use <code>clamp</code>.</p>\n<p>The old way to clamp.</p>"),
        "{}",
        files[4].1
    );
    assert_eq!(docs.to_html(), files, "a second run writes the same");
}

#[test]
fn the_index_lists_everything_with_or_without_its_script() {
    let docs = run_program();
    let files = docs.to_html();
    let index = &files[0].1;
    assert!(
        index.contains("<h1>Documentation</h1>\n<p id=\"finder\" hidden><label>Search the exports <input type=\"search\" id=\"search\"></label></p>\n<h2>Depth 0</h2>\n<section class=\"module\">\n<h3><a href=\"src/index.js.html\">src/index.js</a></h3>\n<p>Areas of shapes.</p>\n<ul>\n<li data-search=\"area the area of a circle of a radius, clamped.\"><a href=\"src/index.js.html#area\"><code>area</code></a>: The area of a circle of a radius, clamped.</li>\n<li data-search=\"bare \"><a href=\"src/index.js.html#bare\"><code>bare</code></a></li>\n"),
        "{index}"
    );
    assert!(
        index.contains("<h2>Depth 1</h2>\n<section class=\"module\">\n<h3><a href=\"src/data.json.html\">src/data.json</a></h3>\n<ul>\n</ul>\n</section>\n"),
        "{index}"
    );
    assert!(
        index.contains("<li data-search=\"oldclamp the old way to clamp.\"><a href=\"src/util.js.html#oldClamp\"><code>oldClamp</code></a> (deprecated): The old way to clamp.</li>"),
        "what is sought is in lower case: {index}"
    );
    assert!(index.contains("<script>\nconst finder = document.getElementById(\"finder\");"));
    let plain = unscripted(index);
    assert!(!plain.contains("script"), "{plain}");
    assert_eq!(sjs_testkit::html::well_formed(&plain), Ok(()));
    for module in &docs.modules {
        assert!(
            plain.contains(&format!(">{}</a></h3>", module.path)),
            "{}",
            module.path
        );
        for entry in &module.exports {
            let listed = format!("<code>{}</code></a>", entry.name);
            assert!(plain.contains(&listed), "{} is listed", entry.name);
            assert!(
                plain.contains(&entry.summary),
                "with its summary: {}",
                entry.summary
            );
        }
    }
    let empty = Docs::default().to_html();
    assert_eq!(empty.len(), 1);
    assert_eq!(sjs_testkit::html::well_formed(&empty[0].1), Ok(()));
}

#[test]
fn names_and_prose_are_escaped_on_every_page() {
    let odd = "<b>\"a\" & 'b'</b>";
    let pair = || vec![(odd.to_owned(), format!("{odd} `{odd}` after `open"))];
    let entry = Entry {
        name: odd.to_owned(),
        local: odd.to_owned(),
        signature: odd.to_owned(),
        summary: format!("Sum `x < 1` {odd}"),
        description: odd.to_owned(),
        deprecated: Some(odd.to_owned()),
        since: Some(odd.to_owned()),
        params: pair(),
        returns: Some(odd.to_owned()),
        throws: pair(),
        fields: pair(),
        see: vec![format!("./a b.js#{odd}"), "bare".to_owned()],
        examples: vec![Example {
            code: format!("{odd}\n\n"),
            status: Status::Failed(odd.to_owned()),
        }],
    };
    let docs = Docs {
        modules: vec![
            ModulePage {
                path: "dir/a b.js".to_owned(),
                summary: odd.to_owned(),
                description: odd.to_owned(),
                depth: 0,
                imports: vec![odd.to_owned()],
                importers: vec![odd.to_owned()],
                exports: vec![entry.clone()],
                internal: vec![entry],
            },
            ModulePage {
                path: odd.to_owned(),
                ..ModulePage::default()
            },
        ],
    };
    snapshot!("escaped.html", &site(&docs));
    let files = docs.to_html();
    let shown = "&lt;b&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/b&gt;";
    assert_eq!(files[1].0, "dir/a b.js.html");
    for (name, page) in &files {
        assert_eq!(sjs_testkit::html::well_formed(page), Ok(()), "{name}");
        assert!(!page.contains("<b>"), "{name}: {page}");
    }
    let page = &files[1].1;
    assert!(
        page.contains(&format!("<dt><code>{shown}</code></dt>\n<dd>{shown} <code>{shown}</code> after <code>open</code></dd>")),
        "what stands between backticks is code, and a backtick alone opens code to the end: {page}"
    );
    assert!(
        page.contains(&format!(
            "<p>Sum <code>x &lt; 1</code> {shown}</p>\n<p>{shown}</p>"
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!("<li><a href=\"../dir/a%20b.js.html#{shown}\"><code>./a b.js#{shown}</code></a></li>\n<li><code>bare</code></li>")),
        "{page}"
    );
    assert!(
        page.contains(&format!("<span class=\"failed\">(failed)</span></h3>\n<pre><code>{shown}</code></pre>\n<pre><code>{shown}</code></pre>")),
        "{page}"
    );
    assert!(page.contains("<title>dir/a b.js</title>"), "{page}");
    assert!(
        files[0].1.contains(&format!("<li data-search=\"{shown} sum `x &lt; 1` {shown}\"><a href=\"dir/a%20b.js.html#{shown}\"><code>{shown}</code></a> (deprecated): Sum <code>x &lt; 1</code> {shown}</li>")),
        "{}",
        files[0].1
    );
}

#[test]
fn an_example_that_does_not_compile_has_failed_and_is_a_finding() {
    let text = "/**\n * Adds.\n *\n * @param left One.\n * @param right Another.\n * @returns The sum.\n * @example\n * ```js\n * expect(add(1, 2)).toBe(3)\n * ```\n * @example\n * ```js\n * const ok = 1\n * expect(add(1, 2).toBe(3)\n * ```\n * @example\n */\nexport const add = (left, right) => left + right\n\n/**\n * Hidden.\n *\n * @example\n * ```js\n * \u{feff}expect(1).toBe(1)\n * ```\n */\nconst hidden = 1\n\n/** Three. */\nexport const THREE = add(hidden, 2)\n";
    let dir = TempDir::new("us155").expect("a temporary directory");
    dir.write("index.js", text).expect("a file");
    dir.write("data.json", "{}\n").expect("a file");
    dir.write(
        "root.js",
        "import data from \"./data.json\" with { type: \"json\" }\nimport { THREE } from \"./index.js\"\n\n/** Both. */\nexport const both = [data, THREE]\n",
    )
    .expect("a file");
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let roots = [base.join("root.js")];
    let (graph, _) = ModuleGraph::load(&Disk, &base, &roots).expect("the program loads");
    let (links, _) = graph.link();
    let docs = docs_of(&graph, &links, &roots);
    let add = export(&docs, "index.js", "add");
    assert_eq!(add.examples[0].status, Status::NotRun);
    let Status::Failed(said) = &add.examples[1].status else {
        panic!("the second example does not compile: {:?}", add.examples[1]);
    };
    assert!(
        said.starts_with("does not compile: ")
            && said.ends_with(" (line 3, column 1 of the example)"),
        "{said}"
    );
    assert_eq!(
        add.examples[2].status,
        Status::NotRun,
        "no code is no failure"
    );
    let hidden = &page(&docs, "index.js").internal[0];
    assert!(
        matches!(&hidden.examples[0].status, Status::Failed(said) if said == "does not compile: byte-order mark: the subset is UTF-8 without a BOM"),
        "{:?}",
        hidden.examples
    );
    let found: Vec<String> = example_findings(&graph)
        .iter()
        .map(|found| {
            let at = found.span.start;
            let message: String = found.message.chars().take(31).collect();
            format!(
                "{} {}:{}:{} {message}",
                found.code.as_str(),
                found.path,
                at.line,
                at.column
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            "E000 index.js:11:4 this example does not compile: ",
            "E000 index.js:23:4 this example does not compile: "
        ],
        "each at its `@example`"
    );
    assert!(example_findings(&graph)[0]
        .message
        .ends_with(&said["does not compile: ".len()..]));
}

/// US-147: a program whose modules have examples: the text of its `src/index.js`,
/// its graph and its roots.
fn exampled() -> (TempDir, String, ModuleGraph, Vec<PathBuf>) {
    let index = "import { ONE } from \"./deep/one.js\"\n\nconst hidden = 2\n\n/**\n * Adds.\n *\n * @param left One.\n * @param right Another.\n * @returns The sum.\n * @example\n * ```js\n * expect(add(ONE, hidden)).toBe(3)\n * ```\n * @example\n * ```js\n * expect(add(1, 2).toBe(3)\n * ```\n * @example\n * ```js\n * import { x } from \"./x.js\"\n * expect(x).toBe(1)\n * ```\n * @example\n * @example\n * ```js\n * const sum = add(2, 2)\n * expect(sum).toBe(4)\n * ```\n */\nexport const add = (left, right) => left + right\n\n/**\n * Doubles.\n *\n * @example\n * ```js\n * expect(double(2)).toBe(4)\n * ```\n */\nconst double = (value) => add(value, value)\n\n/** Four. */\nexport const FOUR = double(2)\n\nexport { double as twice }\n";
    let dir = TempDir::new("us147").expect("a temporary directory");
    dir.write("src/index.js", index).expect("a file");
    dir.write(
        "src/deep/one.js",
        "/**\n * One.\n *\n * @example\n * ```js\n * expect(ONE).toBe(1)\n * ```\n */\nexport const ONE = 1\n",
    )
    .expect("a file");
    dir.write("src/bare.js", "/** Bare. */\nexport const BARE = 0\n")
        .expect("a file");
    dir.write("src/data.json", "{}\n").expect("a file");
    dir.write(
        "src/root.js",
        "import data from \"./data.json\" with { type: \"json\" }\nimport { BARE } from \"./bare.js\"\nimport { FOUR } from \"./index.js\"\n\n/** All. */\nexport const all = [data, BARE, FOUR]\n",
    )
    .expect("a file");
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let roots = vec![base.join("src/root.js")];
    let (graph, _) = ModuleGraph::load(&Disk, &base, &roots).expect("the program loads");
    (dir, index.to_owned(), graph, roots)
}

#[test]
fn the_examples_of_a_module_are_a_test_file_beside_it_with_the_module_in_scope() {
    let (_dir, index, graph, _) = exampled();
    let files = example_files(&graph);
    let paths: Vec<(&str, &str)> = files
        .iter()
        .map(|file| (file.module.as_str(), file.path.as_str()))
        .collect();
    assert_eq!(
        paths,
        [
            ("src/deep/one.js", "src/deep/one.examples.test.js"),
            ("src/index.js", "src/index.examples.test.js")
        ],
        "a module with no example to run has no file"
    );
    let tests: Vec<(&str, usize, &str)> = files[1]
        .tests
        .iter()
        .map(|test| (test.local.as_str(), test.index, test.name.as_str()))
        .collect();
    assert_eq!(
        tests,
        [
            ("add", 0, "add example 1"),
            ("add", 4, "add example 5"),
            ("double", 0, "double example 1"),
        ],
        "one that does not compile, one that imports and one with no code are no tests"
    );
    // Each test is where its text is in the file, and knows where its example is.
    for test in &files[1].tests {
        let (from, to) = test.code;
        let own = format!("\nit({:?}, async () => {{\n", test.name);
        assert!(files[1].text[from..to].starts_with(&own), "{test:?}");
        assert!(files[1].text[from..to].ends_with("})\n"), "{test:?}");
        let written = &index[test.at.byte_start..test.at.byte_end];
        assert_eq!(written, "@example", "{test:?}");
    }
    assert_eq!(
        files[1].text,
        format!("{index}\n\nit(\"add example 1\", async () => {{\nexpect(add(ONE, hidden)).toBe(3)\n}})\n\nit(\"add example 5\", async () => {{\nconst sum = add(2, 2)\nexpect(sum).toBe(4)\n}})\n\nit(\"double example 1\", async () => {{\nexpect(double(2)).toBe(4)\n}})\n")
    );
    let found: Vec<String> = example_findings(&graph)
        .iter()
        .map(|found| {
            format!(
                "{} {}:{} {}",
                found.code.as_str(),
                found.path,
                found.span.start.line,
                found.message
            )
        })
        .collect();
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(
        found[1],
        "E402 src/index.js:19 this example does not compile: an example imports and exports nothing: it is in the scope of its module"
    );
}

#[test]
fn what_came_of_an_example_is_recorded_by_its_name_in_the_module() {
    let (_dir, _, graph, roots) = exampled();
    let (links, _) = graph.link();
    let mut docs = docs_of(&graph, &links, &roots);
    let statuses = |docs: &Docs, path: &str, name: &str| -> Vec<Status> {
        let page = page(docs, path);
        let all = page.exports.iter().chain(&page.internal);
        let entry = all
            .into_iter()
            .find(|entry| entry.name == name)
            .expect("the entry");
        entry
            .examples
            .iter()
            .map(|example| example.status.clone())
            .collect()
    };
    let failed = Status::Failed("expected 4 to be 5".to_owned());
    docs.record("src/index.js", "add", 0, &Status::Passed);
    docs.record("src/index.js", "add", 4, &failed);
    docs.record("src/index.js", "add", 9, &Status::Passed);
    docs.record("src/index.js", "double", 0, &Status::Passed);
    docs.record("src/index.js", "ONE", 0, &Status::Passed);
    docs.record("src/missing.js", "add", 0, &failed);
    let of_add = statuses(&docs, "src/index.js", "add");
    assert_eq!(of_add[0], Status::Passed);
    assert!(matches!(&of_add[1], Status::Failed(why) if why.starts_with("does not compile: ")));
    assert!(
        matches!(&of_add[2], Status::Failed(why) if why.contains("imports and exports nothing"))
    );
    assert_eq!((&of_add[3], &of_add[4]), (&Status::NotRun, &failed));
    assert_eq!(
        statuses(&docs, "src/index.js", "twice"),
        [Status::Passed],
        "an export under another name is recorded by its name in the module"
    );
    assert_eq!(statuses(&docs, "src/deep/one.js", "ONE"), [Status::NotRun]);
    assert_eq!(export(&docs, "src/index.js", "twice").local, "double");
    assert_eq!(export(&docs, "src/index.js", "add").local, "add");
}
