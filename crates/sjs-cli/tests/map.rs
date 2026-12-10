//! STORIES.md US-150 to US-153: `sjs map --format json`, `dot`, `md` and `html`
//! (SPEC.md §13.6).

use sjs_cli::{run_in, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK};
use sjs_map::Map;
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;
use std::fs;

const ONE: &str = "/** One. */\nexport const ONE = 1\n";
const INDEX: &str = "import { ONE } from \"./one.js\"\n\n/**\n * One more than a number.\n *\n * @param value The number.\n * @returns The next.\n */\nexport const next = (value) => value + ONE\n\n/** Two. */\nexport const TWO = next(1)\n";

/// A project with `src/index.js` and the files given.
fn project(index: &str, others: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new("map").expect("a temporary directory");
    dir.write("src/index.js", index).expect("the root");
    for (path, bytes) in others {
        let written = dir.write(path, "").expect("a file");
        fs::write(written, bytes).expect("its bytes");
    }
    dir
}

/// The exit code of `sjs` with these arguments in the project, and what it printed.
fn sjs(dir: &TempDir, list: &[&str]) -> (u8, String, String) {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in(args, dir.path(), &mut out, &mut err);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
    (code, text(out), text(err))
}

fn written(dir: &TempDir, path: &str) -> Map {
    let text = fs::read_to_string(dir.path().join(path)).expect("the map");
    Map::from_json(&text).expect("a map")
}

#[test]
fn json_writes_the_map_and_exits_zero_on_a_clean_program() {
    let dir = project(INDEX, &[("src/one.js", ONE.as_bytes())]);
    assert_eq!(
        sjs(&dir, &["map", "--format", "json"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let map = written(&dir, "map/map.json");
    let paths: Vec<(&str, usize)> = map
        .dependencies
        .iter()
        .map(|m| (m.path.as_str(), m.depth))
        .collect();
    assert_eq!(paths, [("src/index.js", 0), ("src/one.js", 1)]);
    assert_eq!(
        map.modules[0].exports[1].signature,
        "next(value: int32): number"
    );
    assert_eq!(map.calls.len(), 1);
    assert_eq!(
        sjs(&dir, &["map", "--format=json", "--out", "elsewhere/deep"]).0,
        EXIT_OK
    );
    assert_eq!(
        written(&dir, "elsewhere/deep/map.json"),
        map,
        "`--out` names where it goes"
    );
}

#[test]
fn what_the_parser_the_binder_and_inference_find_is_printed_and_the_map_is_still_written() {
    let index = "import data from \"./data.json\" with { type: \"json\" }\nimport { ONE } from \"./one.js\"\nimport { gone } from \"./one.js\"\nimport { BAD } from \"./bad.js\"\n\nexport const sum = ONE + \"a\"\nexport const twice = [undeclared, gone, BAD, data];\n";
    let dir = project(
        index,
        &[
            ("src/one.js", b"export const ONE = 1\nvar x = 2\n"),
            ("src/bad.js", b"export const BAD = \xFF\n"),
            ("src/data.json", b"[1]\n"),
        ],
    );
    let (code, out, err) = sjs(&dir, &["map", "--format", "json"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""));
    let heads: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("src/"))
        .collect();
    let heads: Vec<String> = heads
        .iter()
        .map(|line| line.split(": ").take(2).collect::<Vec<_>>().join(": "))
        .collect();
    assert_eq!(
        heads,
        [
            "src/bad.js:1:20: E000 syntax",
            "src/index.js:7:23: E204 unknown-global",
            "src/index.js:7:51: S002 semicolon",
            "src/one.js:2:1: E000 syntax"
        ],
        "the passes `map` runs, and no other: no finding for a missing doc comment: {out}"
    );
    let map = written(&dir, "map/map.json");
    let paths: Vec<&str> = map
        .modules
        .iter()
        .map(|module| module.path.as_str())
        .collect();
    assert_eq!(
        paths,
        ["src/bad.js", "src/data.json", "src/index.js", "src/one.js"]
    );
    assert_eq!(
        sjs(&dir, &["map", "--format", "json", "--quiet"]).1,
        "3 errors, 1 style finding\n"
    );
    let (_, json, _) = sjs(&dir, &["map", "--format", "json", "--json"]);
    assert!(
        json.starts_with("{\n  \"version\": 1,\n  \"errors\": 3,"),
        "{json}"
    );
}

#[test]
fn a_type_error_across_modules_is_a_finding_of_inference() {
    let dir = project(
        "import { ONE } from \"./one.js\"\n\nexport const sum = ONE + \"a\"\n",
        &[("src/one.js", ONE.as_bytes())],
    );
    let (code, out, _) = sjs(&dir, &["map", "--format", "json"]);
    assert_eq!(code, EXIT_ERRORS);
    assert!(
        out.starts_with("src/index.js:3:24: E138 type-mismatch: "),
        "{out}"
    );
}

#[test]
fn html_is_the_default_and_writes_one_page() {
    let dir = project(INDEX, &[("src/one.js", ONE.as_bytes())]);
    assert_eq!(
        sjs(&dir, &["map"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let page = fs::read_to_string(dir.path().join("map/index.html")).expect("the page");
    assert_eq!(sjs_testkit::html::well_formed(&page), Ok(()));
    assert!(page.starts_with("<!DOCTYPE html>\n"), "{page}");
    assert!(
        page.contains("<tr><td>next</td><td><code>next(value: int32): number</code></td></tr>"),
        "{page}"
    );
    let names: Vec<_> = fs::read_dir(dir.path().join("map"))
        .expect("the output")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(names, ["index.html"], "one page and nothing beside it");
    assert_eq!(
        sjs(&dir, &["map", "--format", "html", "--out", "site"]).0,
        EXIT_OK
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("site/index.html")).expect("the page"),
        page
    );
    let bad = project("export const one = 1 +\n", &[]);
    let (code, out, _) = sjs(&bad, &["map"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(bad.path().join("map/index.html").exists(), "{out}");
}

/// A stream that is closed: every write fails.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("stream is closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn what_cannot_be_read_written_or_printed_is_an_internal_failure() {
    use std::io::Write as _;
    let dir = project(
        INDEX,
        &[("src/one.js", ONE.as_bytes()), ("taken", b"a file")],
    );
    let (code, out, err) = sjs(&dir, &["map", "--format", "json", "--out", "taken"]);
    assert_eq!(
        (code, out.as_str()),
        (EXIT_INTERNAL, ""),
        "a file where the directory goes: {err}"
    );
    let args = || {
        ["map", "--format", "json"]
            .iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
    };
    let mut sink = Vec::new();
    assert_eq!(
        run_in(args(), dir.path(), &mut Closed, &mut sink),
        EXIT_INTERNAL
    );
    assert_eq!(
        run_in(
            vec![OsString::from("map")],
            dir.path(),
            &mut Closed,
            &mut sink
        ),
        EXIT_INTERNAL
    );
    assert!(Closed.flush().is_ok());
}

#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_read_any_more_is_an_internal_failure() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(INDEX, &[("src/one.js", ONE.as_bytes())]);
    let root = dir.path().join("src/index.js");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).expect("permissions");
    let (code, out, err) = sjs(&dir, &["map", "--format", "json"]);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o644)).expect("permissions");
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
}

#[test]
fn dot_writes_the_two_graphs_and_exits_as_json_does() {
    let dir = project(INDEX, &[("src/one.js", ONE.as_bytes())]);
    assert_eq!(
        sjs(&dir, &["map", "--format", "dot"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let read = |path: &str| fs::read_to_string(dir.path().join(path)).expect("a graph");
    assert_eq!(
        read("map/dependencies.dot"),
        "digraph dependencies {\n  node [shape=box];\n  subgraph cluster_depth_0 {\n    label=\"depth 0\";\n    m0 [label=\"src/index.js\"];\n  }\n  subgraph cluster_depth_1 {\n    label=\"depth 1\";\n    m1 [label=\"src/one.js\"];\n  }\n  m0 -> m1;\n}\n"
    );
    assert_eq!(
        read("map/classes.dot"),
        "digraph classes {\n  rankdir=BT;\n  node [shape=record];\n}\n"
    );
    assert!(
        !dir.path().join("map/map.json").exists(),
        "one format a run"
    );
    let bad = project("export const one = 1 +\n", &[]);
    let (code, out, _) = sjs(&bad, &["map", "--format=dot", "--out", "graphs"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(bad.path().join("graphs/classes.dot").exists(), "{out}");
    fs::remove_dir_all(bad.path().join("graphs")).expect("removed");
    fs::create_dir_all(bad.path().join("graphs/dependencies.dot")).expect("in the way");
    let (code, out, err) = sjs(&bad, &["map", "--format=dot", "--out", "graphs"]);
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
}

#[test]
fn md_writes_a_file_for_each_module_and_an_index() {
    let dir = project(INDEX, &[("src/one.js", ONE.as_bytes())]);
    assert_eq!(
        sjs(&dir, &["map", "--format", "md"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let read = |path: &str| fs::read_to_string(dir.path().join(path)).expect("a page");
    assert_eq!(
        read("map/index.md"),
        "# Modules\n\n## Depth 0\n\n- [src/index.js](src/index.js.md)\n\n## Depth 1\n\n- [src/one.js](src/one.js.md)\n"
    );
    assert_eq!(
        read("map/src/one.js.md"),
        "# src/one.js\n\n[All modules](../index.md). Depth 1. Pure: it only declares.\n\n## Exports\n\n| Name | Signature |\n| --- | --- |\n| ONE | ONE: 1 |\n\n## Imports\n\nNone.\n\n## Imported by\n\n- [src/index.js](../src/index.js.md)\n"
    );
    assert!(read("map/src/index.js.md").contains("| next | next(value: int32): number |"));
    let bad = project("export const one = 1 +\n", &[]);
    fs::create_dir_all(bad.path().join("pages/src/index.js.md")).expect("in the way");
    let (code, out, err) = sjs(&bad, &["map", "--format=md", "--out", "pages"]);
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
    assert!(bad.path().join("pages/index.md").exists());
    let (code, out, _) = sjs(&bad, &["map", "--format=md", "--out", "other"]);
    assert_eq!(code, EXIT_ERRORS, "{out}");
    assert!(bad.path().join("other/src/index.js.md").exists(), "{out}");
}
