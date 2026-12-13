//! STORIES.md US-162: `sjs lsp` against a scripted client, over a program on disk
//! (SPEC.md §13.9). What is published is what `sjs lint` finds, with each open
//! document as the editor has it; a style finding's replacement is a code action
//! that changes that finding and nothing else; nothing is written to disk.

use sjs_bind::Disk;
use sjs_cli::lsp::serve_program;
use sjs_cli::report::checked_program;
use sjs_diag::Json;
use sjs_lsp::{read_message, Inbox};
use sjs_testkit::fs::TempDir;
use sjs_testkit::process::run_with_stdin;
use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsString;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

const SJS: &str = env!("CARGO_BIN_EXE_sjs");

const INDEX: &str = "import { area } from \"./area.js\"\nimport { helper } from \"./helper.js\"\n\n/** The total. */\nexport const total = helper(area()) ;\n";
const HELPER: &str = "/**\n * One more.\n *\n * @param value A number.\n * @returns The next.\n */\nexport const helper = (value) => value + 1\n";
const AREA: &str = "/**\n * Area.\n *\n * @returns What it gives.\n */\nexport function area() {\n  const sides = { width: 2, height: 3 }\n  const scale = [1, 2]\n  return sides.width * sides.height * scale.length\n}\n";

/// A program on disk: an error (E150) and a style finding (S002) in the index, two
/// findings no tool applies (S020) in `area.js`, and nothing in `helper.js`.
fn project() -> (TempDir, PathBuf) {
    let dir = TempDir::new("us162").expect("a temporary directory");
    for (name, text) in [
        ("src/index.js", INDEX),
        ("src/helper.js", HELPER),
        ("src/area.js", AREA),
    ] {
        dir.write(name, text).expect("a file");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    (dir, base)
}

/// A client that says one thing a turn: nothing arrives while the server works.
struct Script(VecDeque<String>);

impl Inbox for Script {
    fn next(&mut self) -> io::Result<Option<String>> {
        Ok(self.0.pop_front())
    }

    fn arrived(&mut self) -> io::Result<Option<String>> {
        Ok(None)
    }
}

fn request(id: i64, method: &str, params: Json) -> String {
    let members = vec![
        ("jsonrpc", Json::text("2.0")),
        ("id", Json::Int(id)),
        ("method", Json::text(method)),
        ("params", params),
    ];
    Json::map(members).write()
}

fn notice(method: &str, params: Json) -> String {
    let members = vec![
        ("jsonrpc", Json::text("2.0")),
        ("method", Json::text(method)),
        ("params", params),
    ];
    Json::map(members).write()
}

fn uri(base: &Path, name: &str) -> String {
    format!("file://{}/{name}", base.display())
}

fn initialize(base: &Path) -> String {
    let params = Json::map(vec![("rootUri", Json::text(&uri(base, "")))]);
    request(1, "initialize", params)
}

fn did_open(base: &Path, name: &str, text: &str) -> String {
    let document = Json::map(vec![
        ("uri", Json::text(&uri(base, name))),
        ("version", Json::Int(1)),
        ("text", Json::text(text)),
    ]);
    notice(
        "textDocument/didOpen",
        Json::map(vec![("textDocument", document)]),
    )
}

fn did_change(base: &Path, name: &str, text: &str) -> String {
    let document = Json::map(vec![
        ("uri", Json::text(&uri(base, name))),
        ("version", Json::Int(2)),
    ]);
    let change = Json::map(vec![("text", Json::text(text))]);
    let params = vec![
        ("textDocument", document),
        ("contentChanges", Json::List(vec![change])),
    ];
    notice("textDocument/didChange", Json::map(params))
}

fn did_close(base: &Path, name: &str) -> String {
    let document = Json::map(vec![("uri", Json::text(&uri(base, name)))]);
    notice(
        "textDocument/didClose",
        Json::map(vec![("textDocument", document)]),
    )
}

fn code_action(id: i64, base: &Path, name: &str, line: i64) -> String {
    let place = |character: i64| {
        Json::map(vec![
            ("line", Json::Int(line)),
            ("character", Json::Int(character)),
        ])
    };
    let range = Json::map(vec![("start", place(0)), ("end", place(200))]);
    let document = Json::map(vec![("uri", Json::text(&uri(base, name)))]);
    let params = vec![("textDocument", document), ("range", range)];
    request(id, "textDocument/codeAction", Json::map(params))
}

fn ending() -> [String; 2] {
    [
        request(99, "shutdown", Json::Null),
        notice("exit", Json::Null),
    ]
}

/// The messages of a stream of them.
fn messages(out: Vec<u8>) -> Vec<Json> {
    let mut out = Cursor::new(out);
    let mut sent = Vec::new();
    while let Some(body) = read_message(&mut out).expect("framed") {
        sent.push(Json::read(&body).expect("JSON"));
    }
    sent
}

/// Runs a session under `cwd`: whether it ended cleanly, and what the server sent.
fn session(cwd: &Path, said: &[String]) -> (bool, Vec<Json>) {
    let mut inbox = Script(said.iter().cloned().collect());
    let mut out = Vec::new();
    let clean = serve_program(cwd, &mut inbox, &mut out).expect("served");
    (clean, messages(out))
}

fn int(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(number)) => *number,
        other => panic!("no number: {other:?}"),
    }
}

/// The findings last published of each file, by its URI: each as
/// `code line:character`, lines and characters from 0.
fn published(sent: &[Json]) -> BTreeMap<String, Vec<String>> {
    let mut last = BTreeMap::new();
    for message in sent {
        if message.get("method").and_then(Json::as_text) != Some("textDocument/publishDiagnostics")
        {
            continue;
        }
        let params = message.get("params").expect("params");
        let uri = params.get("uri").and_then(Json::as_text).expect("a uri");
        let found = params
            .get("diagnostics")
            .and_then(Json::as_list)
            .expect("a list");
        let found = found.iter().map(|found| {
            let start = found.get("range").and_then(|range| range.get("start"));
            format!(
                "{} {}:{}",
                found.get("code").and_then(Json::as_text).expect("a code"),
                int(start.and_then(|start| start.get("line"))),
                int(start.and_then(|start| start.get("character")))
            )
        });
        let found: Vec<String> = found.collect();
        // A file that has no findings any more is as one nothing was said of.
        last.remove(uri);
        if !found.is_empty() {
            last.insert(uri.to_owned(), found);
        }
    }
    last
}

/// What `sjs lint` finds of the program on disk, as [`published`] has it.
fn linted(base: &Path) -> BTreeMap<String, Vec<String>> {
    let roots = [base.join("src/index.js")];
    let (document, _) = checked_program(&Disk, base, &roots, false).expect("it loads");
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for finding in &document.diagnostics {
        let at = finding.span.start;
        let shown = format!("{} {}:{}", finding.code, at.line - 1, at.column - 1);
        found
            .entry(uri(base, &finding.path))
            .or_default()
            .push(shown);
    }
    found
}

/// Every file under a directory with its text, and every directory.
fn tree(directory: &Path, found: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
    for entry in std::fs::read_dir(directory).expect("a directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            tree(&path, found);
            found.insert(path, None);
        } else {
            let text = std::fs::read(&path).expect("a file");
            found.insert(path, Some(text));
        }
    }
}

fn snapshot(base: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    tree(base, &mut found);
    found
}

#[test]
fn every_finding_of_the_program_is_published_as_sjs_lint_has_it() {
    let (_dir, base) = project();
    let mut said = vec![initialize(&base), notice("initialized", Json::Null)];
    said.extend(ending());
    let (clean, sent) = session(&base, &said);
    assert!(clean);
    let found = published(&sent);
    assert_eq!(found, linted(&base));
    assert_eq!(
        found[&uri(&base, "src/index.js")],
        ["E150 4:13", "S002 4:36"]
    );
    assert_eq!(
        found[&uri(&base, "src/area.js")],
        ["S020 6:16", "S020 7:16"]
    );
    assert_eq!(
        found.len(),
        2,
        "nothing is said of a file nothing is found in"
    );
    // An error is an error and a style finding a warning, each with where the
    // rule is.
    let index = sent.iter().find(|message| {
        let params = message.get("params");
        params.and_then(|params| params.get("uri"))
            == Some(&Json::text(&uri(&base, "src/index.js")))
    });
    let shown = index.and_then(|message| message.get("params")?.get("diagnostics")?.as_list());
    let shown = shown.expect("the findings of the index");
    assert_eq!(shown[0].get("severity"), Some(&Json::Int(1)));
    assert_eq!(shown[1].get("severity"), Some(&Json::Int(2)));
    let message = shown[1]
        .get("message")
        .and_then(Json::as_text)
        .expect("a message");
    assert!(message.contains("SPEC.md §9.2"), "{message}");
}

#[test]
fn an_open_document_is_checked_as_the_editor_has_it_and_the_disk_is_left_alone() {
    let (_dir, base) = project();
    let before = snapshot(&base);
    let renamed = INDEX.replace("total", "TOTAL");
    let said = [initialize(&base), did_open(&base, "src/index.js", &renamed)];
    let (_, sent) = session(&base, &said);
    assert_eq!(
        published(&sent)[&uri(&base, "src/index.js")],
        ["S002 4:36"],
        "the name is as the editor has it"
    );
    assert_eq!(snapshot(&base), before, "and as it was on disk");

    // Closed, the file is the file on disk again.
    let mut said = said.to_vec();
    said.push(did_close(&base, "src/index.js"));
    let (_, sent) = session(&base, &said);
    assert_eq!(published(&sent), linted(&base));

    // A document that is not saved anywhere yet is checked too, and one that is
    // no script is not a program.
    let said = [
        initialize(&base),
        did_open(&base, "notes.txt", "E150 ;"),
        did_open(&base, "src/new.js", "/** One. */\nexport const ONE = 1 ;\n"),
    ];
    let (_, sent) = session(&base, &said);
    let found = published(&sent);
    assert_eq!(found[&uri(&base, "src/new.js")], ["S002 1:21"]);
    assert!(!found.contains_key(&uri(&base, "notes.txt")));
    assert_eq!(snapshot(&base), before);
}

#[test]
fn a_style_finding_is_a_code_action_that_changes_that_finding_and_nothing_else() {
    let (_dir, base) = project();
    let said = [
        initialize(&base),
        did_open(&base, "src/index.js", INDEX),
        code_action(2, &base, "src/index.js", 4),
        code_action(3, &base, "src/area.js", 6),
        code_action(4, &base, "src/index.js", 0),
    ];
    let (_, sent) = session(&base, &said);
    let answer = |id: i64| {
        let answered = sent
            .iter()
            .find(|message| message.get("id") == Some(&Json::Int(id)));
        let actions = answered.and_then(|answered| answered.get("result")?.as_list());
        actions.expect("a list of actions").to_vec()
    };
    assert_eq!(answer(3), [], "S020 is shown, and no tool applies it");
    assert_eq!(answer(4), [], "nothing is found on the first line");
    let actions = answer(2);
    assert_eq!(
        actions.len(),
        1,
        "the style finding, not the error: {actions:?}"
    );
    let title = actions[0]
        .get("title")
        .and_then(Json::as_text)
        .expect("a title");
    assert!(title.starts_with("S002: a semicolon"), "{title}");
    let changes = actions[0].get("edit").and_then(|edit| edit.get("changes"));
    let Some(Json::Map(changes)) = changes else {
        panic!("no changes: {actions:?}");
    };
    assert_eq!(changes[0].0, uri(&base, "src/index.js"));
    let edits = changes[0].1.as_list().expect("edits");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].get("newText"), Some(&Json::text("")));
    let range = edits[0].get("range").expect("a range");
    let at = |end: &str, part: &str| int(range.get(end).and_then(|end| end.get(part)));
    assert_eq!(
        (
            at("start", "line"),
            at("start", "character"),
            at("end", "line"),
            at("end", "character")
        ),
        (4, 36, 4, 37)
    );

    // The editor applies it, and says so: the finding is gone, the error is not.
    let applied = INDEX.replace(" ;\n", " \n");
    let mut said = said.to_vec();
    said.push(did_change(&base, "src/index.js", &applied));
    let (_, sent) = session(&base, &said);
    let found = &published(&sent)[&uri(&base, "src/index.js")];
    assert!(found.contains(&"E150 4:13".to_owned()), "{found:?}");
    assert!(
        !found.iter().any(|found| found.starts_with("S002")),
        "{found:?}"
    );
    // Nothing was applied by the server: the file is as it was.
    assert_eq!(
        std::fs::read_to_string(base.join("src/index.js")).expect("a file"),
        INDEX
    );
}

#[test]
fn a_document_the_grammar_rejects_has_its_finding_and_the_other_files_have_theirs() {
    let (_dir, base) = project();
    let said = [
        initialize(&base),
        did_open(&base, "src/helper.js", "export const = (value) => ;\n"),
    ];
    let (_, sent) = session(&base, &said);
    let found = published(&sent);
    let broken = &found[&uri(&base, "src/helper.js")];
    assert!(
        broken.iter().any(|found| found.starts_with("E000")),
        "{broken:?}"
    );
    assert_eq!(
        found[&uri(&base, "src/area.js")],
        ["S020 6:16", "S020 7:16"]
    );
    let index = &found[&uri(&base, "src/index.js")];
    assert!(index.contains(&"S002 4:36".to_owned()), "{index:?}");

    // As it was again, everything is as it was.
    let mut said = said.to_vec();
    said.push(did_change(&base, "src/helper.js", HELPER));
    let (_, sent) = session(&base, &said);
    assert_eq!(published(&sent), linted(&base));
}

#[test]
fn nothing_is_written_to_a_tree_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, base) = project();
    let before = snapshot(&base);
    let lock = |mode: u32| {
        for (path, text) in &before {
            let mode = if text.is_some() { mode & 0o666 } else { mode };
            let allowed = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(path, allowed).expect("permissions");
        }
        let allowed = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&base, allowed).expect("permissions");
    };
    lock(0o555);
    let mut said = vec![
        initialize(&base),
        notice("initialized", Json::Null),
        did_open(&base, "src/index.js", &INDEX.replace("total", "TOTAL")),
        code_action(2, &base, "src/index.js", 4),
        did_change(&base, "src/index.js", &INDEX.replace(" ;", "")),
        notice(
            "textDocument/didSave",
            Json::map(vec![(
                "textDocument",
                Json::map(vec![("uri", Json::text(&uri(&base, "src/index.js")))]),
            )]),
        ),
        did_close(&base, "src/index.js"),
    ];
    said.extend(ending());
    let (clean, sent) = session(&base, &said);
    let after = snapshot(&base);
    lock(0o755);
    assert!(clean);
    assert_eq!(after, before, "the tree is as it was");
    assert_eq!(
        published(&sent),
        linted(&base),
        "and was served all the same"
    );
}

#[test]
fn without_a_root_the_program_is_under_the_working_directory_or_the_open_documents() {
    let (_dir, base) = project();
    let rootless = request(1, "initialize", Json::Null);
    let (_, sent) = session(
        &base,
        &[rootless.clone(), notice("initialized", Json::Null)],
    );
    assert_eq!(published(&sent), linted(&base));

    // No default root: nothing to check, until a document is open.
    let empty = TempDir::new("us162-empty").expect("a temporary directory");
    let place = std::fs::canonicalize(empty.path()).expect("the directory");
    let (_, sent) = session(
        &place,
        &[rootless.clone(), notice("initialized", Json::Null)],
    );
    assert_eq!(published(&sent), BTreeMap::new());
    empty
        .write("one.js", "/** One. */\nexport const ONE = 1\n")
        .expect("a file");
    let said = [
        rootless,
        did_open(&place, "one.js", "/** One. */\nexport const one = 1\n"),
    ];
    let (_, sent) = session(&place, &said);
    assert_eq!(published(&sent)[&uri(&place, "one.js")], ["E150 1:13"]);
}

/// A stream of messages, framed.
fn stream(said: &[String]) -> Vec<u8> {
    let framed = said
        .iter()
        .map(|body| format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    framed.collect::<String>().into_bytes()
}

/// Runs `sjs lsp` in this process with `input` on standard input.
fn served(cwd: &Path, input: Vec<u8>) -> (u8, Vec<Json>, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = vec![OsString::from("lsp")];
    let input = Box::new(Cursor::new(input));
    let code = sjs_cli::run_on(args, cwd, &[], input, &mut out, &mut err);
    (code, messages(out), String::from_utf8(err).expect("text"))
}

#[test]
fn the_command_serves_standard_input_and_exits_zero_on_a_clean_shutdown() {
    let (_dir, base) = project();
    let mut said = vec![
        initialize(&base),
        notice("initialized", Json::Null),
        did_open(&base, "src/index.js", &INDEX.replace("total", "TOTAL")),
        did_close(&base, "src/index.js"),
    ];
    said.extend(ending());
    let (code, sent, err) = served(&base, stream(&said));
    assert_eq!((code, err.as_str()), (sjs_cli::EXIT_OK, ""));
    // However the messages arrived, what is last said of each file is what is so.
    assert_eq!(published(&sent), linted(&base));
    assert_eq!(
        sent.last().and_then(|last| last.get("id")),
        Some(&Json::Int(99))
    );

    let (code, sent, err) = served(&base, stream(&said[..2]));
    assert_eq!(
        code,
        sjs_cli::EXIT_INTERNAL,
        "the client is gone without `exit`"
    );
    assert_eq!(
        err,
        "sjs lsp: the client left without `shutdown` and `exit`\n"
    );
    assert_eq!(published(&sent), linted(&base));

    let (code, sent, err) = served(&base, b"Content-Length: one\r\n\r\n".to_vec());
    assert_eq!(code, sjs_cli::EXIT_INTERNAL);
    assert_eq!(sent, []);
    assert_eq!(
        err,
        "sjs: internal failure: a `Content-Length` that is no count\n"
    );
}

#[test]
fn the_binary_serves_a_client_on_its_standard_input() {
    let (_dir, base) = project();
    let mut said = vec![initialize(&base), notice("initialized", Json::Null)];
    said.extend(ending());
    let out = run_with_stdin(SJS, &["lsp"], Some(&base), Some(&stream(&said))).expect("sjs runs");
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(out.stderr, "");
    assert_eq!(published(&messages(out.stdout.into_bytes())), linted(&base));
}

#[test]
fn a_file_that_is_no_text_a_json_module_and_the_tests_beside_are_as_sjs_lint_has_them() {
    let (dir, base) = project();
    std::fs::write(base.join("src/bad.js"), [0xFF, 0xFE]).expect("a file");
    dir.write("src/data.json", "{ \"depth\": 1 }\n")
        .expect("a file");
    let test = "import { helper } from \"./helper.js\"\n\ntest(\"adds\", () => {\n  expect(helper(1)).toBe(2)\n})\n";
    dir.write("src/helper.test.js", test).expect("a file");
    let index = format!(
        "import {{ gone }} from \"./bad.js\"\nimport data from \"./data.json\" with {{ type: \"json\" }}\n{INDEX}"
    );
    dir.write("src/index.js", &index).expect("a file");
    let said = [initialize(&base), notice("initialized", Json::Null)];
    let (_, sent) = session(&base, &said);
    let found = published(&sent);
    assert_eq!(found, linted(&base));
    assert_eq!(
        found[&uri(&base, "src/bad.js")],
        ["E000 0:0"],
        "placed by its line"
    );

    // A test that is open is checked like any other document.
    let mut said = said.to_vec();
    said.push(did_open(
        &base,
        "src/helper.test.js",
        &test.replace("(2)\n", "(2) ;\n"),
    ));
    let (_, sent) = session(&base, &said);
    let found = published(&sent);
    let test = &found[&uri(&base, "src/helper.test.js")];
    assert!(test.contains(&"S002 3:28".to_owned()), "{test:?}");
}

#[test]
fn a_root_that_cannot_be_read_is_shown_to_the_editor_and_served_once_it_can() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, base) = project();
    let index = base.join("src/index.js");
    let allow = |mode: u32| {
        std::fs::set_permissions(&index, std::fs::Permissions::from_mode(mode))
            .expect("permissions");
    };
    allow(0o000);
    // Whoever may read everything cannot be kept from a file: nothing to see.
    if std::fs::read(&index).is_ok() {
        allow(0o644);
        return;
    }
    let said = [
        initialize(&base),
        did_open(&base, "src/helper.js", HELPER),
        // Nothing is known of a program that could not be loaded.
        asked(
            2,
            "textDocument/hover",
            &base,
            "src/helper.js",
            HELPER,
            "export const hel",
        ),
    ];
    let (_, sent) = session(&base, &said);
    allow(0o644);
    assert_eq!(published(&sent), BTreeMap::new());
    assert_eq!(result(&sent, 2), Json::Null);
    let shown = sent.iter().find(|message| {
        message.get("method").and_then(Json::as_text) == Some("window/showMessage")
    });
    let message = shown.and_then(|shown| shown.get("params")?.get("message")?.as_text());
    let message = message.expect("a message");
    assert!(
        message.starts_with(&index.display().to_string()),
        "{message}"
    );

    // The next check starts over, and finds what there is.
    let mut said = said.to_vec();
    said.push(did_change(&base, "src/helper.js", HELPER));
    let (_, sent) = session(&base, &said);
    assert_eq!(published(&sent), linted(&base));
}

#[test]
fn a_client_that_is_gone_is_exit_seventy_even_when_that_cannot_be_said() {
    struct Closed;
    impl io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let (_dir, base) = project();
    let mut out = Vec::new();
    let args = vec![OsString::from("lsp")];
    let input = Box::new(io::empty());
    let code = sjs_cli::run_on(args, &base, &[], input, &mut out, &mut Closed);
    assert_eq!(code, sjs_cli::EXIT_INTERNAL);
    assert_eq!(out, b"");
}

const SIZES: &str = "import * as all from \"./helper.js\"\nimport data from \"./data.json\" with { type: \"json\" }\nimport { helper } from \"./helper.js\"\n\n/**\n * The size of a thing.\n *\n * Longer prose that is no summary.\n *\n * @param held A number, or a text.\n * @param more What to add.\n * @returns Its size.\n */\nexport const size = (held, more) => {\n  if (typeof held === \"number\") {\n    return helper(held) + more\n  }\n  return held.length + more\n}\n\nconst same = (value) => value\n\n/** The sizes. */\nexport const SIZES = [size(1, 2), size(\"ab\", 3), all.helper(2), data, same(1), same(\"a\")]\n";

/// A request about the place in a text where `before` ends: the line and the
/// character of it, each from 0.
fn asked(id: i64, method: &str, base: &Path, name: &str, text: &str, before: &str) -> String {
    let at = text.find(before).expect("the place") + before.len();
    let line = text[..at].matches('\n').count();
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let place = Json::map(vec![
        ("line", Json::Int(i64::try_from(line).expect("a line"))),
        (
            "character",
            Json::Int(i64::try_from(at - start).expect("a column")),
        ),
    ]);
    let document = Json::map(vec![("uri", Json::text(&uri(base, name)))]);
    let params = vec![("textDocument", document), ("position", place)];
    request(id, method, Json::map(params))
}

/// What the request `id` was answered with.
fn result(sent: &[Json], id: i64) -> Json {
    let answered = sent
        .iter()
        .find(|message| message.get("id") == Some(&Json::Int(id)));
    answered
        .and_then(|answered| answered.get("result"))
        .expect("an answer")
        .clone()
}

/// What a hover showed: its text.
fn hovered(sent: &[Json], id: i64) -> Option<String> {
    let shown = result(sent, id);
    let value = shown
        .get("contents")
        .and_then(|contents| contents.get("value"));
    value.and_then(Json::as_text).map(str::to_owned)
}

/// A program whose index has a function that narrows, a generic one, and imports
/// of every kind.
fn sized() -> (TempDir, PathBuf) {
    let (dir, base) = project();
    dir.write("src/index.js", SIZES).expect("a file");
    dir.write("src/data.json", "{ \"depth\": 1 }\n")
        .expect("a file");
    (dir, base)
}

#[test]
fn hover_shows_the_type_of_a_name_where_it_is_and_the_summary_of_its_comment() {
    let (_dir, base) = sized();
    let hover = |id: i64, before: &str| {
        asked(
            id,
            "textDocument/hover",
            &base,
            "src/index.js",
            SIZES,
            before,
        )
    };
    let said = [
        initialize(&base),
        did_open(&base, "src/index.js", SIZES),
        // Narrowed: a number inside the test, a text after it.
        hover(2, "return helper(he"),
        hover(3, "}\n  return he"),
        hover(4, "(he"),
        // Generic: as each call has it, and as it is declared.
        hover(5, "data, sa"),
        hover(6, "same(1), sa"),
        hover(7, "const sa"),
        // Documented: here, and where it is imported from.
        hover(8, "[si"),
        hover(9, "return hel"),
        hover(10, "export const SIZ"),
        // A namespace, a member of it, and a JSON module.
        hover(11, "3), al"),
        hover(12, "all.hel"),
        hover(13, "2), da"),
        // No name; and a document that is not open.
        hover(14, "export const size ="),
        asked(
            15,
            "textDocument/hover",
            &base,
            "src/helper.js",
            HELPER,
            "export const hel",
        ),
    ];
    let (_, sent) = session(&base, &said);
    let shown = |id: i64| hovered(&sent, id).unwrap_or_else(|| "-".to_owned());
    assert_eq!(shown(2), "```\nheld: int32\n```");
    assert_eq!(shown(3), "```\nheld: string\n```");
    assert_eq!(shown(4), "```\nheld: int32 | string\n```");
    assert_eq!(shown(5), "```\nsame(value: int32): int32\n```");
    assert_eq!(shown(6), "```\nsame(value: string): string\n```");
    assert_eq!(shown(7), "```\nsame<T>(value: T): T\n```");
    assert_eq!(
        shown(8),
        "```\nsize(held: int32 | string, more: int32): number\n```\n\nThe size of a thing.",
        "the first paragraph of its comment, and no more"
    );
    assert_eq!(
        shown(9),
        "```\nhelper(value: int32): number\n```\n\nOne more.",
        "the comment and the names of the module it is imported from"
    );
    assert_eq!(
        shown(10),
        "```\nSIZES: [number, number, number, unknown, int32, string]\n```\n\nThe sizes."
    );
    assert!(
        shown(11).starts_with("```\nall: { helper: "),
        "{}",
        shown(11)
    );
    assert_eq!(shown(12), "```\nhelper(a: int32): number\n```");
    assert_eq!(shown(13), "```\ndata: unknown\n```");
    assert_eq!(shown(14), "-");
    assert_eq!(shown(15), "-");
    // The range is the name's.
    let range = result(&sent, 2);
    let range = range.get("range").expect("a range");
    let at = |end: &str, part: &str| int(range.get(end).and_then(|end| end.get(part)));
    assert_eq!(
        (
            at("start", "line"),
            at("start", "character"),
            at("end", "character")
        ),
        (15, 18, 22)
    );
}

#[test]
fn signature_help_shows_what_a_call_takes_and_which_argument_is_being_written() {
    let (_dir, base) = sized();
    let help = |id: i64, before: &str| {
        asked(
            id,
            "textDocument/signatureHelp",
            &base,
            "src/index.js",
            SIZES,
            before,
        )
    };
    let said = [
        initialize(&base),
        did_open(&base, "src/index.js", SIZES),
        help(2, "[size("),
        help(3, "[size(1,"),
        help(4, "return helper("),
        help(5, "all.helper("),
        help(6, "export const SIZES"),
    ];
    let (_, sent) = session(&base, &said);
    let shown = |id: i64| {
        let help = result(&sent, id);
        let signature = &help
            .get("signatures")
            .and_then(Json::as_list)
            .expect("signatures")[0];
        let prose = |of: &Json| {
            let said = of.get("documentation").and_then(|said| said.get("value"));
            said.and_then(Json::as_text).expect("prose").to_owned()
        };
        let label = signature
            .get("label")
            .and_then(Json::as_text)
            .expect("a label");
        let parameters = signature
            .get("parameters")
            .and_then(Json::as_list)
            .expect("parameters");
        let parameters = parameters.iter().map(|parameter| {
            let label = parameter
                .get("label")
                .and_then(Json::as_text)
                .expect("a label");
            format!("{label} -- {}", prose(parameter))
        });
        (
            format!("{label} -- {}", prose(signature)),
            parameters.collect::<Vec<_>>(),
            int(help.get("activeParameter")),
        )
    };
    let size = "size(held: int32 | string, more: int32): number -- The size of a thing.";
    let takes = [
        "held: int32 | string -- A number, or a text.",
        "more: int32 -- What to add.",
    ];
    assert_eq!(
        shown(2),
        (size.to_owned(), takes.map(str::to_owned).to_vec(), 0)
    );
    assert_eq!(shown(3).2, 1, "after the comma");
    assert_eq!(
        shown(4),
        (
            "helper(value: int32): number -- One more.".to_owned(),
            vec!["value: int32 -- A number.".to_owned()],
            0
        ),
        "an import is as the module that declares it has it"
    );
    assert_eq!(
        shown(5),
        (
            "helper(a: int32): number -- ".to_owned(),
            vec!["a: int32 -- ".to_owned()],
            0
        ),
        "a member has no comment that is known"
    );
    assert_eq!(result(&sent, 6), Json::Null, "outside every call");
}

#[test]
fn nothing_is_shown_of_what_is_not_checked_is_no_script_or_has_no_types() {
    let (_dir, base) = sized();
    let broken = "export const = (value) => ;\nexport const one = 1\n";
    let said = [
        initialize(&base),
        // Asked before the program was ever checked.
        asked(
            2,
            "textDocument/hover",
            &base,
            "src/index.js",
            SIZES,
            "const sa",
        ),
        did_open(&base, "src/index.js", SIZES),
        did_open(&base, "src/data.json", "{ \"depth\": 1 }\n"),
        did_open(&base, "notes.txt", "same"),
        did_open(&base, "src/helper.js", broken),
        asked(
            3,
            "textDocument/hover",
            &base,
            "src/data.json",
            "{ \"depth\": 1 }\n",
            "dep",
        ),
        asked(4, "textDocument/hover", &base, "notes.txt", "same", "sa"),
        asked(
            5,
            "textDocument/hover",
            &base,
            "src/helper.js",
            broken,
            "export const on",
        ),
        asked(
            6,
            "textDocument/signatureHelp",
            &base,
            "src/helper.js",
            broken,
            "(value",
        ),
        asked(
            7,
            "textDocument/signatureHelp",
            &base,
            "notes.txt",
            "same",
            "sa",
        ),
        // What is imported from a module the grammar rejects has no type.
        asked(
            8,
            "textDocument/hover",
            &base,
            "src/index.js",
            SIZES,
            "return hel",
        ),
        asked(
            9,
            "textDocument/hover",
            &base,
            "src/index.js",
            SIZES,
            "const sa",
        ),
    ];
    let (_, sent) = session(&base, &said);
    for id in 2..=8 {
        assert_eq!(result(&sent, id), Json::Null, "{id}");
    }
    assert_eq!(
        hovered(&sent, 9).as_deref(),
        Some("```\nsame<T>(value: T): T\n```")
    );
}
