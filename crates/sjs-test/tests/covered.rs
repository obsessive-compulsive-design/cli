//! STORIES.md US-146: the coverage report and the thresholds (SPEC.md §10.5).

use sjs_diag::SourceFile;
use sjs_test::{
    coverage_files, coverage_summary, instrument, shortfalls, CounterKind, CoveredModule, Ratio,
};
use sjs_testkit::snapshot;

const GRADES: &str = "export const pick = (value) => (value > 0 ? \"up\" : \"d<o>wn & \u{e9}\")\n\nexport function grade(score) {\n  if (score > 90) {\n    return \"a\"\n  }\n  return score ?? [\n    \"c\",\n  ]\n}\n";
const FULL: &str = "export const double = (value) => value * 2\n";
const NONE: &str = "export const unused = (value) => {\n  return value ? 1 : 2\n}\n";

/// A module with its counters, each of which ran `ran` times but for those `idle`
/// says did not.
fn module(
    name: &str,
    text: &str,
    ran: u64,
    idle: fn(CounterKind, u32, u32) -> bool,
) -> CoveredModule {
    let source = SourceFile::new(name, text.as_bytes().to_vec()).expect("a source");
    let (tree, _) = sjs_syntax::parse(&source);
    let counters = instrument(&source, &tree, name).counters;
    let counts = counters.iter().map(|counter| {
        let at = counter.span.start;
        u64::from(!idle(counter.kind, at.line, at.column)) * ran
    });
    CoveredModule {
        name: name.to_owned(),
        text: text.to_owned(),
        counts: counts.collect(),
        counters,
    }
}

/// Three modules: one of which some ran, one that ran whole, and one no test loaded.
fn modules() -> Vec<CoveredModule> {
    let partly = module("src/grades.js", GRADES, 3, |kind, line, column| {
        (kind == CounterKind::Statement && line == 5)
            || (kind == CounterKind::Branch && [(1, 52), (6, 4), (7, 19)].contains(&(line, column)))
    });
    let full = module("src/deep/a b/full.js", FULL, 1, |_, _, _| false);
    let none = CoveredModule {
        counts: Vec::new(),
        ..module("none.js", NONE, 1, |_, _, _| false)
    };
    vec![partly, full, none]
}

#[test]
fn the_summary_is_a_line_for_each_module_and_one_for_them_all() {
    assert_eq!(
        coverage_summary(&modules()),
        "# src/grades.js: lines 75.00% (3/4), branches 50.00% (3/6), functions 100.00% (2/2)\n# src/deep/a b/full.js: lines 100.00% (1/1), branches 100.00% (0/0), functions 100.00% (1/1)\n# none.js: lines 0.00% (0/2), branches 0.00% (0/2), functions 0.00% (0/1)\n# all files: lines 57.14% (4/7), branches 37.50% (3/8), functions 75.00% (3/4)\n"
    );
    assert_eq!(
        coverage_summary(&[]),
        "# all files: lines 100.00% (0/0), branches 100.00% (0/0), functions 100.00% (0/0)\n"
    );
}

#[test]
fn the_report_is_an_index_a_page_for_each_module_and_a_document() {
    let files = coverage_files(&modules());
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "index.html",
            "coverage.json",
            "src/grades.js.html",
            "src/deep/a b/full.js.html",
            "none.js.html"
        ]
    );
    let all: Vec<String> = files
        .iter()
        .map(|(name, text)| format!("==> {name} <==\n{text}"))
        .collect();
    snapshot!("coverage.report", &all.join("\n"));
    for (name, page) in files.iter().filter(|(name, _)| name != "coverage.json") {
        assert_eq!(sjs_testkit::html::well_formed(page), Ok(()), "{name}");
        for outside in ["http", "src=", "<link", "<script"] {
            assert!(
                !page.contains(outside),
                "{name}: `{outside}` would need another file"
            );
        }
    }
    let index = &files[0].1;
    assert!(
        index.contains("<h1>Coverage</h1>\n<table>\n<tr><th>Module</th><th>Lines</th><th>Branches</th><th>Functions</th><th>Statements</th></tr>\n<tr><td><a href=\"src/grades.js.html\">src/grades.js</a></td><td>75.00% (3/4)</td><td>50.00% (3/6)</td><td>100.00% (2/2)</td><td>75.00% (3/4)</td></tr>\n<tr><td><a href=\"src/deep/a%20b/full.js.html\">src/deep/a b/full.js</a></td><td>100.00% (1/1)</td><td>100.00% (0/0)</td><td>100.00% (1/1)</td><td>100.00% (1/1)</td></tr>\n<tr><td><a href=\"none.js.html\">none.js</a></td><td>0.00% (0/2)</td><td>0.00% (0/2)</td><td>0.00% (0/1)</td><td>0.00% (0/2)</td></tr>\n<tr><td>All files</td><td>57.14% (4/7)</td><td>37.50% (3/8)</td><td>75.00% (3/4)</td><td>57.14% (4/7)</td></tr>\n</table>\n"),
        "a module no test loaded is there with nothing: {index}"
    );
    let empty = coverage_files(&[]);
    assert_eq!(empty.len(), 2);
    assert!(empty[0]
        .1
        .contains("<tr><td>All files</td><td>100.00% (0/0)</td>"));
}

#[test]
fn the_page_of_a_module_marks_what_did_not_run() {
    let files = coverage_files(&modules());
    let page = &files[2].1;
    assert!(
        page.contains("<title>src/grades.js</title>") && page.contains("<body>\n<p><a href=\"../index.html\">All files</a></p>\n<h1>src/grades.js</h1>\n<p class=\"soft\">Lines 75.00% (3/4), branches 50.00% (3/6), functions 100.00% (2/2), statements 75.00% (3/4).</p>\n<table class=\"source\">\n<tr><td class=\"at\">1</td><td class=\"hits\">3x</td><td>export const pick = (value) =&gt; (value &gt; 0 ? &quot;up&quot; : <mark>&quot;d&lt;o&gt;wn &amp; \u{e9}&quot;</mark>)</td></tr>\n<tr><td class=\"at\">2</td><td class=\"hits\"></td><td></td></tr>\n<tr><td class=\"at\">3</td><td class=\"hits\"></td><td>export function grade(score) {</td></tr>\n<tr><td class=\"at\">4</td><td class=\"hits\">3x</td><td>  if (score &gt; 90) {</td></tr>\n<tr class=\"miss\"><td class=\"at\">5</td><td class=\"hits\">0x</td><td>    return &quot;a&quot;</td></tr>\n<tr><td class=\"at\">6</td><td class=\"hits\"></td><td>  <mark>}</mark></td></tr>\n<tr><td class=\"at\">7</td><td class=\"hits\">3x</td><td>  return score ?? <mark>[</mark></td></tr>\n<tr><td class=\"at\">8</td><td class=\"hits\"></td><td>    &quot;c&quot;,</td></tr>\n<tr><td class=\"at\">9</td><td class=\"hits\"></td><td>  ]</td></tr>\n<tr><td class=\"at\">10</td><td class=\"hits\"></td><td>}</td></tr>\n</table>\n"),
        "a line that did not run, a branch to its end, an `else` that is not written, and a branch that goes on to other lines: {page}"
    );
    assert!(
        files[3].1.contains("<p><a href=\"../../../index.html\">All files</a></p>\n<h1>src/deep/a b/full.js</h1>") && files[3].1.contains("<tr><td class=\"at\">1</td><td class=\"hits\">1x</td><td>export const double = (value) =&gt; value * 2</td></tr>"),
        "{}",
        files[3].1
    );
    assert!(
        files[4].1.contains("<p><a href=\"index.html\">All files</a></p>") && files[4].1.contains("<tr class=\"miss\"><td class=\"at\">1</td><td class=\"hits\">0x</td><td>export const unused = (value) =&gt; {</td></tr>\n<tr class=\"miss\"><td class=\"at\">2</td><td class=\"hits\">0x</td><td>  return value ? <mark>1</mark> : <mark>2</mark></td></tr>"),
        "{}",
        files[4].1
    );
}

#[test]
fn the_document_has_every_module_and_their_sum() {
    let files = coverage_files(&modules());
    let document = sjs_diag::Json::read(&files[1].1).expect("JSON");
    assert_eq!(
        document.get("total").map(sjs_diag::Json::write).as_deref(),
        Some("{\n  \"lines\": {\n    \"covered\": 4,\n    \"total\": 7,\n    \"percent\": \"57.14\"\n  },\n  \"branches\": {\n    \"covered\": 3,\n    \"total\": 8,\n    \"percent\": \"37.50\"\n  },\n  \"functions\": {\n    \"covered\": 3,\n    \"total\": 4,\n    \"percent\": \"75.00\"\n  },\n  \"statements\": {\n    \"covered\": 4,\n    \"total\": 7,\n    \"percent\": \"57.14\"\n  }\n}\n")
    );
    let listed = document
        .get("files")
        .and_then(sjs_diag::Json::as_list)
        .expect("files");
    assert_eq!(listed.len(), 3);
    let first = listed[0].write();
    assert!(
        first.starts_with("{\n  \"file\": \"src/grades.js\",\n  \"lines\": {\n    \"covered\": 3,\n    \"total\": 4,\n    \"percent\": \"75.00\"\n  },\n  \"branches\": {\n    \"covered\": 3,\n    \"total\": 6,\n    \"percent\": \"50.00\"\n  },\n"),
        "{first}"
    );
    assert!(
        first.ends_with("  \"uncoveredLines\": [\n    5\n  ],\n  \"uncoveredBranches\": [\n    {\n      \"line\": 1,\n      \"column\": 52\n    },\n    {\n      \"line\": 6,\n      \"column\": 4\n    },\n    {\n      \"line\": 7,\n      \"column\": 19\n    }\n  ]\n}\n"),
        "{first}"
    );
    assert!(listed[1]
        .write()
        .contains("\"uncoveredLines\": [],\n  \"uncoveredBranches\": []\n"));
    assert!(listed[2]
        .write()
        .contains("\"uncoveredLines\": [\n    1,\n    2\n  ]"));
}

#[test]
fn a_threshold_is_of_each_module_on_its_own() {
    let modules = modules();
    let told = |lines: Option<u8>, branches: Option<u8>| -> Vec<String> {
        let found = shortfalls(&modules, lines, branches);
        found.iter().map(sjs_test::Shortfall::message).collect()
    };
    assert_eq!(told(None, None), Vec::<String>::new(), "nothing is asked");
    assert_eq!(
        told(Some(0), Some(0)),
        Vec::<String>::new(),
        "none of nothing is enough"
    );
    assert_eq!(
        told(Some(75), Some(50)),
        [
            "none.js: lines 0.00% (0/2) is below 75%",
            "none.js: branches 0.00% (0/2) is below 50%"
        ],
        "just enough is enough, and a module no test loaded cannot hide in the sum"
    );
    assert_eq!(
        told(Some(76), None),
        [
            "src/grades.js: lines 75.00% (3/4) is below 76%",
            "none.js: lines 0.00% (0/2) is below 76%"
        ]
    );
    assert_eq!(
        told(None, Some(51)),
        [
            "src/grades.js: branches 50.00% (3/6) is below 51%",
            "none.js: branches 0.00% (0/2) is below 51%"
        ]
    );
    assert_eq!(
        told(Some(100), Some(100)),
        [
            "src/grades.js: lines 75.00% (3/4) is below 100%",
            "src/grades.js: branches 50.00% (3/6) is below 100%",
            "none.js: lines 0.00% (0/2) is below 100%",
            "none.js: branches 0.00% (0/2) is below 100%"
        ],
        "a module that ran whole, and has no branch, is at a hundred"
    );
    let first = &shortfalls(&modules, Some(100), None)[0];
    assert_eq!(
        (first.name.as_str(), first.what, first.ran, first.threshold),
        (
            "src/grades.js",
            "lines",
            Ratio {
                covered: 3,
                total: 4
            },
            100
        )
    );
    assert_eq!(shortfalls(&[], Some(100), Some(100)), Vec::new());
}
