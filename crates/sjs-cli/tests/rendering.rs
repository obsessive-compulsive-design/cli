//! STORIES.md US-135: the findings of a run as text, one snapshot per family of
//! codes (`SJS_UPDATE_SNAPSHOTS=1` writes them anew).

use sjs_cli::pipeline::{check_files_with, InputFile};
use sjs_cli::report::{render_report, signatures};
use sjs_testkit::snapshot;

fn file(path: &str, text: &str) -> InputFile {
    InputFile {
        path: path.to_owned(),
        bytes: text.as_bytes().to_vec(),
    }
}

/// What a run over the files reports, as text.
fn reported(files: &[InputFile], quiet: bool) -> String {
    let diagnostics = check_files_with(files, true);
    render_report(files, &diagnostics, quiet)
}

#[test]
fn syntax_findings() {
    let files = [
        file("a.js", "/** The a. */\nexport const A = 1;\nvar b = 2\n"),
        InputFile {
            path: "bad.js".to_owned(),
            bytes: b"const a = \xFF\n".to_vec(),
        },
    ];
    snapshot!("report-syntax", &reported(&files, false));
}

#[test]
fn type_findings() {
    let text = "/**\n * Adds one.\n *\n * @param value The number.\n * @returns One more.\n */\nexport const next = (value) => {\n\tconst sum = value + \"a\"\n\treturn sum\n}\n\n/** Two. */\nexport const TWO = next(\n  1,\n  2,\n)\n";
    snapshot!("report-types", &reported(&[file("a.js", text)], false));
}

#[test]
fn naming_and_structure_findings() {
    let text =
        "// TODO tidy this\nexport const limit = 10\n\n/** A widget. */\nexport class widget {}\n";
    snapshot!(
        "report-lint",
        &reported(&[file("My_Module.js", text)], false)
    );
}

#[test]
fn test_file_findings() {
    let text = "it.only(\n  \"adds\",\n  () => {\n    console.log(1 + 1)\n  },\n)\n";
    snapshot!("report-tests", &reported(&[file("a.test.js", text)], false));
}

#[test]
fn doc_comment_and_style_findings() {
    let text = "/**\n * Doubles a number.\n *\n * @param value The number.\n * @returns Twice the number.\n * @deprecated Add it to itself.\n * @author someone\n */\nexport const double = (value) => value * 2\n\n/** A list. */\nconst list = [1, 2]\n\n/** Four, and the list. */\nexport const out = [double(2), list]\n";
    snapshot!("report-docs", &reported(&[file("a.js", text)], false));
}

#[test]
fn quiet_prints_the_count_alone() {
    let files = [file(
        "a.js",
        "/** The a. */\nexport const A = 1;\nvar b = 2\n",
    )];
    let quiet = reported(&files, true);
    assert!(quiet.ends_with(" style finding\n") || quiet.ends_with(" style findings\n"));
    assert_eq!(quiet.lines().count(), 1, "{quiet}");
    assert!(reported(&files, false).ends_with(&quiet));
}

#[test]
fn each_export_has_its_signature_over_the_statement_that_declares_it() {
    let text = "/** A. */\nexport const A = 1\nconst hidden = 2\nfunction f(a) {\n  return a\n}\nclass C {}\nconst made = new C()\nlet count = hidden\ncount += {}\nexport { f, made as m, count }\nexport const g = (a = 1) => a + f(a)\n";
    let files = [
        file("a.js", text),
        InputFile {
            path: "bad.js".to_owned(),
            bytes: b"\xFF".to_vec(),
        },
        file("b.js", "export const B = \"b\"\n"),
    ];
    let found: Vec<String> = signatures(&files)
        .iter()
        .map(|s| format!("{} {}..{} {}", s.path, s.range.0, s.range.1, s.text))
        .collect();
    assert_eq!(
        found,
        [
            "a.js 10..28 A: 1",
            "a.js 46..74 f<T>(a: T): T",
            "a.js 86..106 made: C",
            "a.js 169..205 g(a: int32): number",
            "b.js 0..20 B: \"b\""
        ],
        "by the name it is declared with; what has no type and what is not exported have none"
    );
}
