//! STORIES.md US-136: `report.json`. The report of every fixture program is what the
//! schema says, is read back as it was written, and is the same bytes on a second
//! run.

use sjs_bind::Disk;
use sjs_cli::report::program_report;
use sjs_diag::{Json, ReportDocument};
use sjs_testkit::conformance::discover;
use sjs_testkit::fs::TempDir;
use std::path::{Path, PathBuf};

const SCHEMA: &str = include_str!("../../../schema/report.schema.json");

/// What of `value` is not as `schema` says: the part of JSON Schema the schema is
/// written in (`type`, `const`, `enum`, `required`, `properties`,
/// `additionalProperties: false`, `items` and `$ref` into `$defs`).
fn invalid(root: &Json, schema: &Json, value: &Json, at: &str, found: &mut Vec<String>) {
    if let Some(reference) = schema.get("$ref").and_then(Json::as_text) {
        let name = reference.trim_start_matches("#/$defs/");
        let definition = root.get("$defs").and_then(|defs| defs.get(name));
        let definition = definition.unwrap_or_else(|| panic!("no definition `{name}`"));
        return invalid(root, definition, value, at, found);
    }
    let kind = match value {
        Json::Null => "null",
        Json::Bool(_) => "boolean",
        Json::Int(_) => "integer",
        Json::Text(_) => "string",
        Json::List(_) => "array",
        Json::Map(_) => "object",
    };
    let allowed: Vec<&str> = match schema.get("type") {
        Some(Json::Text(one)) => vec![one.as_str()],
        Some(Json::List(several)) => several.iter().filter_map(Json::as_text).collect(),
        _ => vec![kind],
    };
    if !allowed.contains(&kind) {
        found.push(format!("{at}: a {kind}, not one of {allowed:?}"));
    }
    if schema.get("const").is_some_and(|only| only != value) {
        found.push(format!("{at}: not the constant"));
    }
    if let Some(Json::List(options)) = schema.get("enum") {
        if !options.contains(value) {
            found.push(format!("{at}: none of the values listed"));
        }
    }
    if let Json::Map(members) = value {
        let properties = schema.get("properties");
        for required in schema
            .get("required")
            .and_then(Json::as_list)
            .unwrap_or(&[])
        {
            let key = required.as_text().unwrap_or_default();
            if value.get(key).is_none() {
                found.push(format!("{at}: `{key}` is required"));
            }
        }
        for (key, member) in members {
            match properties.and_then(|properties| properties.get(key)) {
                Some(described) => invalid(root, described, member, &format!("{at}.{key}"), found),
                None => found.push(format!("{at}: `{key}` is not described")),
            }
        }
    }
    if let (Json::List(items), Some(described)) = (value, schema.get("items")) {
        for (place, item) in items.iter().enumerate() {
            invalid(root, described, item, &format!("{at}[{place}]"), found);
        }
    }
}

/// What of a report is not as the schema says.
fn against_schema(written: &str) -> Vec<String> {
    let schema = Json::read(SCHEMA).expect("the schema is JSON");
    let report = Json::read(written).expect("the report is JSON");
    let mut found = Vec::new();
    invalid(&schema, &schema, &report, "report", &mut found);
    found
}

fn report(base: &Path, roots: &[PathBuf]) -> ReportDocument {
    program_report(&Disk, base, roots, false).expect("the program loads")
}

/// A program on disk, and its report.
fn program(files: &[(&str, &[u8])], roots: &[&str]) -> ReportDocument {
    let dir = TempDir::new("us136").expect("a temporary directory");
    for (path, bytes) in files {
        let written = dir.write(path, "").expect("a file");
        std::fs::write(written, bytes).expect("its bytes");
    }
    let roots: Vec<PathBuf> = roots.iter().map(|root| dir.path().join(root)).collect();
    report(dir.path(), &roots)
}

#[test]
fn the_validator_refuses_what_the_schema_does_not_describe() {
    let good = ReportDocument::default().to_json();
    assert_eq!(against_schema(&good), [""; 0]);
    for (from, to, what) in [
        (
            "\"version\": 1",
            "\"version\": 2",
            "report.version: not the constant",
        ),
        (
            "\"errors\": 0",
            "\"errors\": \"0\"",
            "report.errors: a string, not one of [\"integer\"]",
        ),
        (
            "\"impure\": []",
            "\"impure\": [1]",
            "report.impure[0]: a integer, not one of [\"object\"]",
        ),
        (
            "\"impure\": []",
            "\"other\": []",
            "report: `impure` is required",
        ),
        (
            "\"modules\": []",
            "\"modules\": [{\"path\": \"a\", \"exports\": [], \"globals\": [], \"more\": 1}]",
            "report.modules[0]: `more` is not described",
        ),
    ] {
        let found = against_schema(&good.replacen(from, to, 1));
        assert!(found.contains(&what.to_owned()), "{what}: {found:?}");
    }
    let styled = "\"diagnostics\": [{\"path\": \"a\", \"span\": {\"start\": {\"line\": 1, \"column\": 1, \"byte\": 0}, \"end\": {\"line\": 1, \"column\": 1, \"byte\": 0}}, \"code\": \"E000\", \"name\": \"syntax\", \"severity\": \"fatal\", \"message\": \"m\", \"current\": 1, \"replacement\": null, \"handEdit\": false, \"related\": []}]";
    assert_eq!(
        against_schema(&good.replacen("\"diagnostics\": []", styled, 1)),
        [
            "report.diagnostics[0].severity: none of the values listed",
            "report.diagnostics[0].current: a integer, not one of [\"string\", \"null\"]"
        ]
    );
}

#[test]
fn the_report_of_every_fixture_program_is_as_the_schema_says_and_the_same_twice() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance");
    let fixtures = discover(&root).expect("the fixtures");
    let mut programs = 0;
    for fixture in &fixtures {
        let base = root.join(&fixture.name);
        if !base.is_dir() {
            continue;
        }
        let roots = [base.join(&fixture.root)];
        let first = report(&base, &roots);
        let written = first.to_json();
        assert_eq!(against_schema(&written), [""; 0], "{}", fixture.name);
        assert_eq!(
            ReportDocument::from_json(&written).as_ref(),
            Ok(&first),
            "{}: read back as written",
            fixture.name
        );
        assert_eq!(
            report(&base, &roots).to_json(),
            written,
            "{}: a second run",
            fixture.name
        );
        let paths = first.diagnostics.iter().map(|found| &found.path);
        let paths = paths.chain(first.modules.iter().map(|module| &module.path));
        for path in paths {
            assert!(
                !path.contains('\\') && !path.starts_with('/'),
                "{}: {path}",
                fixture.name
            );
        }
        programs += 1;
    }
    assert!(programs > 30, "{programs} fixture programs");
}

#[test]
fn a_report_says_the_findings_the_signatures_the_globals_and_what_is_impure() {
    let entry = "import { helper } from \"./lib/helper.js\"\n\n/**\n * Doubles a number.\n *\n * @param value The number.\n * @returns Twice the number.\n */\nexport const double = (value) => value * 2\n\n/** Four, with a little help. */\nexport const FOUR = double(2) + helper(0)\n\nconsole.log(FOUR, fetch, Math.PI);\n";
    let helper = "/**\n * Gives back a number.\n *\n * @param value The number.\n * @returns The same.\n */\nexport const helper = (value) => value\n";
    let files: [(&str, &[u8]); 2] = [
        ("src/entry.js", entry.as_bytes()),
        ("src/lib/helper.js", helper.as_bytes()),
    ];
    let found = program(&files, &["src/entry.js"]);
    let listed: Vec<String> = found
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {} @{}:{}",
                d.path,
                d.code.as_str(),
                d.span.start.line,
                d.span.start.column
            )
        })
        .collect();
    assert_eq!(
        listed,
        ["src/entry.js S002 @14:34"],
        "relative to the project, with `/`"
    );
    let modules: Vec<String> = found
        .modules
        .iter()
        .map(|module| {
            let exports: Vec<&str> = module
                .exports
                .iter()
                .map(|e| e.signature.as_str())
                .collect();
            format!(
                "{} [{}] [{}]",
                module.path,
                exports.join("; "),
                module.globals.join(", ")
            )
        })
        .collect();
    assert_eq!(
        modules,
        [
            "src/entry.js [FOUR: number; double(value: int32): number] [Math, console, fetch]",
            "src/lib/helper.js [helper<T>(value: T): T] []"
        ],
        "each export by name, each global once"
    );
    let impure: Vec<String> = found
        .impure
        .iter()
        .map(|(path, first)| format!("{path} @{}:{}", first.start.line, first.start.column))
        .collect();
    assert_eq!(
        impure,
        ["src/entry.js @12:21"],
        "where it first does something"
    );
    assert_eq!(against_schema(&found.to_json()), [""; 0]);
}

#[test]
fn an_empty_program_and_one_the_grammar_rejects_have_a_report() {
    let empty = program(&[("entry.js", b"")], &["entry.js"]);
    assert_eq!(
        empty.to_json(),
        "{\n  \"version\": 1,\n  \"errors\": 0,\n  \"styleFindings\": 0,\n  \"diagnostics\": [],\n  \"modules\": [\n    {\n      \"path\": \"entry.js\",\n      \"exports\": [],\n      \"globals\": []\n    }\n  ],\n  \"impure\": []\n}\n"
    );
    let files: [(&str, &[u8]); 3] = [
        ("entry.js", b"import { A } from \"./a.js\"\nimport { B } from \"./bad.js\"\nvar x = A + B\nconsole.log(x)\n"),
        ("a.js", b"/** One. */\nexport const A = 1\n"),
        ("bad.js", b"export const B = \xFF\n"),
    ];
    let rejected = program(&files, &["entry.js"]);
    let codes: Vec<String> = rejected
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.path, d.code.as_str()))
        .collect();
    assert_eq!(
        codes,
        ["bad.js E000", "entry.js E000"],
        "a file that is no text, and a `var`"
    );
    let paths: Vec<&str> = rejected
        .modules
        .iter()
        .map(|module| module.path.as_str())
        .collect();
    assert_eq!(paths, ["a.js", "entry.js"], "the modules that are text");
    assert_eq!(rejected.modules[1].globals, ["console"]);
    assert_eq!(against_schema(&rejected.to_json()), [""; 0]);
    assert!(program_report(
        &Disk,
        Path::new("/nowhere"),
        &[PathBuf::from("/nowhere/x.js")],
        false
    )
    .is_err());
}
