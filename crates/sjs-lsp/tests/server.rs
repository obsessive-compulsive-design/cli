//! STORIES.md US-162: the server against a scripted client. The program is a
//! stand-in whose findings are written in the text: `E!` is an error, `S!` a style
//! finding whose replacement is `ok`, `H!` a style finding no tool applies.

use sjs_diag::{Code, Diagnostic, Json, SourceFile};
use sjs_lsp::{read_message, serve, Checked, Hover, Inbox, Location, Signature, Symbol, Workspace};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What arrives while the program is checked: shared by the client and the program.
type Arriving = Rc<RefCell<VecDeque<String>>>;

/// A client that says what it was scripted to say, until the time it is asked
/// that it fails at, when it has one: every asking counts, waited or not.
struct Script {
    waited: VecDeque<String>,
    arriving: Arriving,
    fails_at: Option<usize>,
    asked: usize,
}

impl Script {
    fn turn(&mut self) -> io::Result<()> {
        self.asked += 1;
        if self.fails_at == Some(self.asked) {
            return Err(io::Error::other("the client broke"));
        }
        Ok(())
    }
}

impl Inbox for Script {
    fn next(&mut self) -> io::Result<Option<String>> {
        self.turn()?;
        Ok(self.waited.pop_front())
    }

    fn arrived(&mut self) -> io::Result<Option<String>> {
        self.turn()?;
        Ok(self.arriving.borrow_mut().pop_front())
    }
}

/// An output that takes so many bytes and then fails.
struct Short {
    left: usize,
}

impl io::Write for Short {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("the client is not listening"));
        }
        let taken = bytes.len().min(self.left);
        self.left -= taken;
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Every check the program was asked for: the root, and the open documents.
type Checks = Rc<RefCell<Vec<(Option<PathBuf>, BTreeMap<PathBuf, String>)>>>;

/// A program whose findings are written in its open documents.
struct Fake {
    checks: Checks,
    arriving: Arriving,
    /// What arrives during each check, in turn.
    during: VecDeque<Vec<String>>,
}

/// The findings written in a text.
fn written(name: &str, text: &str) -> Vec<Diagnostic> {
    let source = SourceFile::new(name, text.as_bytes().to_vec()).expect("text");
    let mut found = Vec::new();
    for (mark, code) in [("E!", Code::E100), ("S!", Code::S005), ("H!", Code::S020)] {
        for (at, _) in text.match_indices(mark) {
            let span = source.span(at, at + mark.len()).expect("a span");
            let finding = Diagnostic::new(code, name, span, format!("`{mark}` is written"));
            let finding = match code {
                Code::E100 => {
                    let first = source.span(0, 1).expect("a span");
                    finding.with_related("other.js", first, "see the other")
                }
                _ => finding.with_fix(mark, "ok").expect("a fix"),
            };
            found.push(finding);
        }
    }
    found.sort();
    found
}

impl Workspace for Fake {
    fn check(
        &mut self,
        root: Option<&Path>,
        open: &BTreeMap<PathBuf, String>,
    ) -> Result<Vec<Checked>, String> {
        let mut checks = self.checks.borrow_mut();
        checks.push((root.map(Path::to_path_buf), open.clone()));
        let during = self.during.pop_front().unwrap_or_default();
        self.arriving.borrow_mut().extend(during);
        if open.values().any(|text| text.contains("FAIL")) {
            return Err(String::from("the program cannot be loaded"));
        }
        let mut files: Vec<Checked> = Vec::new();
        for (path, text) in open {
            let name = path.file_name().expect("a name").to_string_lossy();
            files.push(Checked {
                name: name.to_string(),
                path: path.clone(),
                text: (!text.contains("NOTEXT")).then(|| text.clone()),
                findings: written(&name, text),
            });
        }
        // A file that is not open, and has a finding as long as `a.js` is open.
        if open.keys().any(|path| path.ends_with("a.js")) {
            let source = SourceFile::new("other.js", b"x\ny E!\n".to_vec()).expect("text");
            let span = source.span(4, 6).expect("a span");
            files.push(Checked {
                name: String::from("other.js"),
                path: PathBuf::from("/work/other.js"),
                text: Some(source.text().to_owned()),
                findings: vec![Diagnostic::new(Code::E101, "other.js", span, "elsewhere")],
            });
        }
        Ok(files)
    }

    fn hover(&mut self, path: &Path, at: usize) -> Option<Hover> {
        // The word at the place, of the text the program was last checked with.
        let checks = self.checks.borrow();
        let text = checks.last()?.1.get(path)?;
        let word = |letter: char| letter.is_alphanumeric();
        let from = text[..at]
            .rfind(|letter| !word(letter))
            .map_or(0, |before| before + 1);
        let to = text[at..]
            .find(|letter| !word(letter))
            .map_or(text.len(), |after| at + after);
        let name = &text[from..to];
        let summary = if name.starts_with('d') {
            "Documented."
        } else {
            ""
        };
        (!name.is_empty()).then(|| Hover {
            span: (from, to),
            notation: format!("{name}: {}", name.len()),
            summary: summary.to_owned(),
        })
    }

    fn signature(&mut self, path: &Path, at: usize) -> Option<Signature> {
        let checks = self.checks.borrow();
        let text = checks.last()?.1.get(path)?;
        let open = text[..at].rfind('(')?;
        Some(Signature {
            label: String::from("call(a: A, b: B): R"),
            summary: String::from("Calls."),
            parameters: vec![
                (String::from("a: A"), String::from("The first.")),
                (String::from("b: B"), String::new()),
            ],
            active: text[open..at].matches(',').count(),
        })
    }

    fn definition(&mut self, path: &Path, at: usize) -> Vec<Location> {
        // The first line of the file the place is in, as far as the place.
        let at = u32::try_from(at).expect("a small place");
        vec![Location {
            path: path.to_path_buf(),
            range: ((0, 0), (0, at)),
        }]
    }

    fn references(&mut self, path: &Path, at: usize, declaring: bool) -> Vec<Location> {
        // In another file, and in this one when where it is declared is asked for.
        let at = u32::try_from(at).expect("a small place");
        let mut found = vec![Location {
            path: PathBuf::from("/work/other file.js"),
            range: ((1, at), (1, at + 1)),
        }];
        found.extend(declaring.then(|| Location {
            path: path.to_path_buf(),
            range: ((0, 0), (0, 1)),
        }));
        found
    }

    fn symbols(&mut self, path: &Path) -> Vec<Symbol> {
        vec![Symbol {
            name: String::from("declared"),
            kind: 12,
            container: String::from("a.js"),
            at: Location {
                path: path.to_path_buf(),
                range: ((2, 6), (2, 14)),
            },
        }]
    }

    fn program_symbols(&mut self, query: &str) -> Vec<Symbol> {
        vec![Symbol {
            name: format!("found {query}"),
            kind: 2,
            container: String::new(),
            at: Location {
                path: PathBuf::from("/work/src/index.js"),
                range: ((0, 0), (0, 0)),
            },
        }]
    }

    fn layout(&mut self, _: &Path, text: &str) -> Option<String> {
        // What is laid out has each `S!` put right, unless an error is in the way.
        (!text.contains("E!")).then(|| text.replace("S!", "ok"))
    }
}

/// A request, as its body.
fn request(id: i64, method: &str, params: Json) -> String {
    let members = vec![
        ("jsonrpc", Json::text("2.0")),
        ("id", Json::Int(id)),
        ("method", Json::text(method)),
        ("params", params),
    ];
    Json::map(members).write()
}

/// A notification, as its body.
fn notice(method: &str, params: Json) -> String {
    let members = vec![
        ("jsonrpc", Json::text("2.0")),
        ("method", Json::text(method)),
        ("params", params),
    ];
    Json::map(members).write()
}

fn initialize(id: i64) -> String {
    let params = Json::map(vec![("rootUri", Json::text("file:///work"))]);
    request(id, "initialize", params)
}

fn document(name: &str, version: i64) -> Json {
    Json::map(vec![
        ("uri", Json::text(&format!("file:///work/{name}"))),
        ("version", Json::Int(version)),
    ])
}

fn did_open(name: &str, text: &str) -> String {
    let document = Json::map(vec![
        ("uri", Json::text(&format!("file:///work/{name}"))),
        ("version", Json::Int(1)),
        ("text", Json::text(text)),
    ]);
    notice(
        "textDocument/didOpen",
        Json::map(vec![("textDocument", document)]),
    )
}

fn did_change(name: &str, version: i64, text: &str) -> String {
    let change = Json::map(vec![("text", Json::text(text))]);
    let params = vec![
        ("textDocument", document(name, version)),
        ("contentChanges", Json::List(vec![change])),
    ];
    notice("textDocument/didChange", Json::map(params))
}

fn did(what: &str, name: &str) -> String {
    let params = vec![("textDocument", document(name, 1))];
    notice(&format!("textDocument/{what}"), Json::map(params))
}

fn place(line: i64, character: i64) -> Json {
    Json::map(vec![
        ("line", Json::Int(line)),
        ("character", Json::Int(character)),
    ])
}

fn code_action(id: i64, name: &str, from: (i64, i64), to: (i64, i64)) -> String {
    let range = Json::map(vec![
        ("start", place(from.0, from.1)),
        ("end", place(to.0, to.1)),
    ]);
    let params = vec![("textDocument", document(name, 1)), ("range", range)];
    request(id, "textDocument/codeAction", Json::map(params))
}

/// What a session came to.
struct Session {
    /// Whether it ended cleanly.
    clean: bool,
    /// Every message the server sent.
    sent: Vec<Json>,
    checks: Vec<(Option<PathBuf>, BTreeMap<PathBuf, String>)>,
}

/// Runs a session: what the client says, one message a turn, and what arrives
/// during each check of the program.
fn session(said: &[String], during: &[&[String]]) -> Session {
    session_with(said, &[], during)
}

/// [`session`], with what has arrived already when the first message is taken.
fn session_with(said: &[String], already: &[String], during: &[&[String]]) -> Session {
    let arriving: Arriving = Rc::new(RefCell::new(already.iter().cloned().collect()));
    let checks: Checks = Rc::new(RefCell::new(Vec::new()));
    let mut inbox = Script {
        waited: said.iter().cloned().collect(),
        arriving: Rc::clone(&arriving),
        fails_at: None,
        asked: 0,
    };
    let mut fake = Fake {
        checks: Rc::clone(&checks),
        arriving,
        during: during.iter().map(|arrive| arrive.to_vec()).collect(),
    };
    let mut out = Vec::new();
    let clean = serve(&mut inbox, &mut out, &mut fake).expect("served");
    let mut out = Cursor::new(out);
    let mut sent = Vec::new();
    while let Some(body) = read_message(&mut out).expect("framed") {
        sent.push(Json::read(&body).expect("JSON"));
    }
    let checks = checks.borrow().clone();
    Session {
        clean,
        sent,
        checks,
    }
}

fn int(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(number)) => *number,
        other => panic!("no number: {other:?}"),
    }
}

/// The error code a message refuses with, and what it answers.
fn refused(message: &Json) -> (Json, i64) {
    let id = message.get("id").expect("an id").clone();
    (
        id,
        int(message.get("error").and_then(|error| error.get("code"))),
    )
}

impl Session {
    /// Each publication: the file, its version, and each finding as
    /// `code line:character-line:character severity`.
    fn published(&self) -> Vec<(String, Option<i64>, Vec<String>)> {
        let published = self.sent.iter().filter(|message| {
            message.get("method").and_then(Json::as_text) == Some("textDocument/publishDiagnostics")
        });
        let shown = published.map(|message| {
            let params = message.get("params").expect("params");
            let uri = params.get("uri").and_then(Json::as_text).expect("a uri");
            let version = params.get("version").map(|version| int(Some(version)));
            let found = params
                .get("diagnostics")
                .and_then(Json::as_list)
                .expect("a list");
            let found = found.iter().map(|found| {
                let code = found.get("code").and_then(Json::as_text).expect("a code");
                let range = found.get("range").expect("a range");
                let at = |end: &str, part: &str| int(range.get(end).and_then(|end| end.get(part)));
                format!(
                    "{code} {}:{}-{}:{} {}",
                    at("start", "line"),
                    at("start", "character"),
                    at("end", "line"),
                    at("end", "character"),
                    int(found.get("severity"))
                )
            });
            (
                uri.trim_start_matches("file:///work/").to_owned(),
                version,
                found.collect(),
            )
        });
        shown.collect()
    }

    /// The answer to the request `id`.
    fn answer(&self, id: i64) -> &Json {
        let answered = self
            .sent
            .iter()
            .find(|message| message.get("id") == Some(&Json::Int(id)));
        answered.expect("an answer")
    }

    /// The code actions the request `id` was answered with: each as its title,
    /// its range and what it puts there.
    fn actions(&self, id: i64) -> Vec<String> {
        let actions = self
            .answer(id)
            .get("result")
            .and_then(Json::as_list)
            .expect("a list");
        let shown = actions.iter().map(|action| {
            assert_eq!(action.get("kind").and_then(Json::as_text), Some("quickfix"));
            let fixed = action
                .get("diagnostics")
                .and_then(Json::as_list)
                .expect("its finding");
            assert_eq!(fixed.len(), 1, "one finding an action");
            let changes = action.get("edit").and_then(|edit| edit.get("changes"));
            let Some(Json::Map(changes)) = changes else {
                panic!("no changes: {action:?}");
            };
            assert_eq!(changes.len(), 1, "one file an action");
            let edits = changes[0].1.as_list().expect("edits");
            assert_eq!(edits.len(), 1, "one edit an action");
            let range = edits[0].get("range").expect("a range");
            assert_eq!(Some(range), fixed[0].get("range"), "where the finding is");
            let at = |end: &str, part: &str| int(range.get(end).and_then(|end| end.get(part)));
            format!(
                "{} @ {} {}:{}-{}:{} -> {}",
                action
                    .get("title")
                    .and_then(Json::as_text)
                    .expect("a title"),
                changes[0].0,
                at("start", "line"),
                at("start", "character"),
                at("end", "line"),
                at("end", "character"),
                edits[0]
                    .get("newText")
                    .and_then(Json::as_text)
                    .expect("text")
            )
        });
        shown.collect()
    }
}

fn opens(texts: &[(&str, &str)]) -> BTreeMap<PathBuf, String> {
    let open = texts.iter();
    open.map(|(name, text)| (PathBuf::from(format!("/work/{name}")), (*text).to_owned()))
        .collect()
}

#[test]
fn the_life_of_a_server_is_initialize_shutdown_and_exit() {
    let said = [
        request(1, "textDocument/codeAction", Json::Null),
        did_open("a.js", "E!"),
        initialize(2),
        initialize(3),
        request(4, "workspace/unheardOf", Json::Null),
        notice("$/setTrace", Json::Null),
        String::from("{ not JSON"),
        Json::map(vec![("id", Json::Int(9)), ("result", Json::Null)]).write(),
        request(5, "shutdown", Json::Null),
        request(6, "textDocument/codeAction", Json::Null),
        did_open("a.js", "E!"),
        notice("exit", Json::Null),
        request(7, "never", Json::Null),
    ];
    let ran = session(&said, &[]);
    assert!(ran.clean, "`shutdown`, then `exit`");
    assert_eq!(
        refused(&ran.sent[0]),
        (Json::Int(1), -32002),
        "not initialized"
    );
    let does = ran.answer(2).get("result").expect("a result");
    let does = does.get("capabilities").expect("what it does");
    let sync = does
        .get("textDocumentSync")
        .expect("how documents are told");
    assert_eq!(sync.get("openClose"), Some(&Json::Bool(true)));
    assert_eq!(
        sync.get("change"),
        Some(&Json::Int(1)),
        "the whole text each time"
    );
    assert_eq!(sync.get("save"), Some(&Json::Bool(true)));
    assert_eq!(does.get("codeActionProvider"), Some(&Json::Bool(true)));
    let name = ran
        .answer(2)
        .get("result")
        .and_then(|result| result.get("serverInfo"));
    assert_eq!(
        name.and_then(|server| server.get("name")),
        Some(&Json::text("sjs"))
    );
    assert_eq!(ran.answer(2).get("jsonrpc"), Some(&Json::text("2.0")));
    assert_eq!(
        refused(ran.answer(3)),
        (Json::Int(3), -32600),
        "initialized already"
    );
    assert_eq!(refused(ran.answer(4)), (Json::Int(4), -32601), "not served");
    let said = ran
        .answer(4)
        .get("error")
        .and_then(|error| error.get("message"));
    assert_eq!(
        said,
        Some(&Json::text("`workspace/unheardOf` is not served"))
    );
    assert_eq!(refused(&ran.sent[4]), (Json::Null, -32700), "not JSON");
    assert_eq!(ran.answer(5).get("result"), Some(&Json::Null));
    assert_eq!(refused(ran.answer(6)), (Json::Int(6), -32600), "shut down");
    assert_eq!(
        ran.sent.len(),
        7,
        "nothing after `exit`, and nothing unasked: {:?}",
        ran.sent
    );
    // A document opened before `initialize` or after `shutdown` is not one.
    assert_eq!(ran.checks, []);
    assert_eq!(ran.published(), []);
}

#[test]
fn a_client_that_leaves_without_shutdown_is_no_clean_end() {
    assert!(!session(&[initialize(1), notice("exit", Json::Null)], &[]).clean);
    assert!(!session(&[notice("exit", Json::Null)], &[]).clean);
    assert!(!session(&[initialize(1), request(2, "shutdown", Json::Null)], &[]).clean);
    assert!(!session(&[], &[]).clean, "gone before it came");
    let exit = Json::map(vec![("id", Json::Int(3)), ("method", Json::text("exit"))]).write();
    let ran = session(
        &[initialize(1), request(2, "shutdown", Json::Null), exit],
        &[],
    );
    assert!(ran.clean, "`exit` is `exit` with an id too");
    assert_eq!(ran.sent.len(), 2);
}

#[test]
fn the_findings_of_the_program_are_published_file_by_file_as_they_change() {
    let said = [
        initialize(1),
        notice("initialized", Json::Null),
        did_open("a.js", "ok\né𝄞 E! S!\nH!"),
        did_open("b.js", "fine"),
        did_change("a.js", 2, "ok\né𝄞 E! S!\nH!"),
        did_change("a.js", 3, "S!"),
        did_change("b.js", 2, "E!E!"),
        did_change("a.js", 4, "fine"),
        did("didSave", "a.js"),
        did("didClose", "b.js"),
    ];
    let ran = session(&said, &[]);
    let a = "ok\né𝄞 E! S!\nH!";
    assert_eq!(
        ran.checks,
        [
            (Some(PathBuf::from("/work")), opens(&[])),
            (Some(PathBuf::from("/work")), opens(&[("a.js", a)])),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", a), ("b.js", "fine")])
            ),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", a), ("b.js", "fine")])
            ),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", "S!"), ("b.js", "fine")])
            ),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", "S!"), ("b.js", "E!E!")])
            ),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", "fine"), ("b.js", "E!E!")])
            ),
            (
                Some(PathBuf::from("/work")),
                opens(&[("a.js", "fine"), ("b.js", "E!E!")])
            ),
            (Some(PathBuf::from("/work")), opens(&[("a.js", "fine")])),
        ],
        "once for each thing the editor did"
    );
    let found = |found: &[&str]| {
        found
            .iter()
            .map(|found| (*found).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ran.published(),
        [
            // Places are lines from 0 and UTF-16 units: `é` is one, `𝄞` two.
            (
                "a.js".to_owned(),
                Some(1),
                found(&["E100 1:4-1:6 1", "S005 1:7-1:9 2", "S020 2:0-2:2 2"])
            ),
            ("other.js".to_owned(), None, found(&["E101 1:2-1:4 1"])),
            // The same text again is the same findings: nothing is said. Then
            // only what changed is.
            ("a.js".to_owned(), Some(3), found(&["S005 0:0-0:2 2"])),
            (
                "b.js".to_owned(),
                Some(2),
                found(&["E100 0:0-0:2 1", "E100 0:2-0:4 1"])
            ),
            // What has no findings any more is told so, once.
            ("a.js".to_owned(), Some(4), found(&[])),
            ("b.js".to_owned(), None, found(&[])),
        ]
    );
    // A finding says what it is, and where what explains it is.
    let first = &ran.sent[1];
    let shown = first
        .get("params")
        .and_then(|params| params.get("diagnostics"));
    let shown = &shown.and_then(Json::as_list).expect("findings")[0];
    assert_eq!(shown.get("source"), Some(&Json::text("sjs")));
    assert_eq!(shown.get("message"), Some(&Json::text("`E!` is written")));
    let related = shown
        .get("relatedInformation")
        .and_then(Json::as_list)
        .expect("related");
    assert_eq!(
        related[0].get("message"),
        Some(&Json::text("see the other"))
    );
    let location = related[0].get("location").expect("where");
    assert_eq!(
        location.get("uri"),
        Some(&Json::text("file:///work/other.js"))
    );
    let start = location.get("range").and_then(|range| range.get("start"));
    assert_eq!(start, Some(&place(0, 0)));
    assert_eq!(
        location.get("range").and_then(|range| range.get("end")),
        Some(&place(0, 1))
    );
}

#[test]
fn the_root_is_what_the_editor_names_and_a_change_is_the_whole_text_of_an_open_document() {
    let root = |params: Json| {
        let said = [
            request(1, "initialize", params),
            notice("initialized", Json::Null),
        ];
        session(&said, &[]).checks[0].0.clone()
    };
    assert_eq!(root(Json::Null), None);
    assert_eq!(
        root(Json::map(vec![("rootPath", Json::text("/by/path"))])),
        Some(PathBuf::from("/by/path"))
    );
    let both = vec![
        ("rootPath", Json::text("/by/path")),
        ("rootUri", Json::text("file:///by/uri")),
    ];
    assert_eq!(root(Json::map(both)), Some(PathBuf::from("/by/uri")));
    let folder = Json::map(vec![("uri", Json::text("file:///a%20folder"))]);
    let other = Json::map(vec![("uri", Json::text("file:///another"))]);
    let folders = vec![("workspaceFolders", Json::List(vec![folder, other]))];
    assert_eq!(root(Json::map(folders)), Some(PathBuf::from("/a folder")));
    let unnamed = vec![("workspaceFolders", Json::List(vec![Json::map(Vec::new())]))];
    assert_eq!(root(Json::map(unnamed)), None, "a folder without a URI");
    let numbered = Json::map(vec![("uri", Json::Int(5))]);
    let numbered = vec![("workspaceFolders", Json::List(vec![numbered]))];
    assert_eq!(root(Json::map(numbered)), None, "a URI that is no text");
    let none = vec![
        ("rootUri", Json::Null),
        ("workspaceFolders", Json::List(Vec::new())),
    ];
    assert_eq!(root(Json::map(none)), None);

    let ranged = Json::map(vec![("range", Json::Null), ("text", Json::text("E!"))]);
    let whole = Json::map(vec![("text", Json::text("S!"))]);
    let changed = |changes: Vec<Json>| {
        let params = vec![
            ("textDocument", document("a.js", 2)),
            ("contentChanges", Json::List(changes)),
        ];
        notice("textDocument/didChange", Json::map(params))
    };
    let said = [
        initialize(1),
        did_open("a.js", "fine"),
        // A document whose URI is no text, or names no file.
        notice(
            "textDocument/didOpen",
            Json::map(vec![(
                "textDocument",
                Json::map(vec![("uri", Json::Int(5))]),
            )]),
        ),
        notice(
            "textDocument/didOpen",
            Json::map(vec![(
                "textDocument",
                Json::map(vec![("uri", Json::text("https://example.com/a.js"))]),
            )]),
        ),
        changed(vec![Json::map(Vec::new())]),
        // Not open; no text; no changes; a part of the text; no document.
        did_change("b.js", 2, "E!"),
        changed(vec![Json::map(vec![("text", Json::Null)])]),
        changed(Vec::new()),
        changed(vec![ranged.clone()]),
        notice("textDocument/didChange", Json::Null),
        notice("textDocument/didOpen", Json::Null),
        notice("textDocument/didClose", Json::Null),
        // The last whole text of several.
        changed(vec![
            Json::map(vec![("text", Json::text("E!"))]),
            whole,
            ranged,
        ]),
        notice(
            "textDocument/didOpen",
            Json::map(vec![("textDocument", document("c.js", 1))]),
        ),
    ];
    let ran = session(&said, &[]);
    assert_eq!(
        ran.checks
            .iter()
            .map(|(_, open)| open.clone())
            .collect::<Vec<_>>(),
        [
            opens(&[("a.js", "fine")]),
            opens(&[("a.js", "S!")]),
            opens(&[("a.js", "S!"), ("c.js", "")]),
        ],
        "what changes nothing is no reason to check"
    );
    assert_eq!(ran.published()[1].1, Some(2), "the version of the change");
}

#[test]
fn a_style_finding_a_tool_may_apply_is_a_code_action_for_the_range_it_is_in() {
    let text = "x\n  S! E! H!  S!\nS!";
    let asked = [
        code_action(10, "a.js", (1, 0), (1, 20)),
        // Touching a finding at either end counts; a place short of it does not.
        code_action(11, "a.js", (1, 4), (1, 4)),
        code_action(12, "a.js", (1, 2), (1, 2)),
        code_action(13, "a.js", (1, 1), (1, 1)),
        code_action(14, "a.js", (1, 5), (1, 5)),
        code_action(15, "a.js", (0, 0), (0, 1)),
        code_action(16, "a.js", (0, 0), (9, 0)),
        code_action(17, "a.js", (1, 3), (1, 3)),
        code_action(18, "a.js", (1, 13), (2, 0)),
        // Another document, one that is not open, and no document at all.
        code_action(19, "b.js", (0, 0), (9, 0)),
        code_action(20, "nothing.js", (0, 0), (9, 0)),
        request(21, "textDocument/codeAction", Json::Null),
        request(
            22,
            "textDocument/codeAction",
            Json::map(vec![("textDocument", document("a.js", 1))]),
        ),
    ];
    let mut said = vec![
        initialize(1),
        did_open("a.js", text),
        did_open("b.js", "E! H!"),
    ];
    said.extend(asked);
    let ran = session(&said, &[]);
    let first = "S005: `S!` is written @ file:///work/a.js 1:2-1:4 -> ok";
    let second = "S005: `S!` is written @ file:///work/a.js 1:12-1:14 -> ok";
    let third = "S005: `S!` is written @ file:///work/a.js 2:0-2:2 -> ok";
    assert_eq!(
        ran.actions(10),
        [first, second],
        "not the error, not the one by hand"
    );
    assert_eq!(ran.actions(11), [first]);
    assert_eq!(ran.actions(12), [first]);
    assert_eq!(ran.actions(13), [""; 0]);
    assert_eq!(ran.actions(14), [""; 0]);
    assert_eq!(ran.actions(15), [""; 0]);
    assert_eq!(ran.actions(16), [first, second, third]);
    assert_eq!(ran.actions(17), [first]);
    assert_eq!(ran.actions(18), [second, third]);
    assert_eq!(
        ran.actions(19),
        [""; 0],
        "an error and a finding by hand have none"
    );
    assert_eq!(ran.actions(20), [""; 0]);
    assert_eq!(ran.actions(21), [""; 0]);
    assert_eq!(
        ran.actions(22),
        [""; 0],
        "no range is the start of the text"
    );
    // Asking changes nothing: the program is checked for the documents alone.
    assert_eq!(ran.checks.len(), 2);
    assert_eq!(ran.published().len(), 3);
}

#[test]
fn edits_that_arrive_together_or_while_the_program_is_checked_are_one_check() {
    // Three changes are there when the first is taken: one check, of the last.
    let said = [
        initialize(1),
        did_open("a.js", "E!"),
        did_change("a.js", 2, "E! E!"),
    ];
    let already = [did_change("a.js", 3, "S!"), did_change("a.js", 4, "fine")];
    let ran = session_with(&said[..2], &[], &[]);
    assert_eq!(ran.checks.len(), 1);
    let ran = session_with(&said, &[], &[&[], &already]);
    // The second check is of a text that is no more when it is done: nothing is
    // published of it, and both changes are checked together.
    assert_eq!(
        ran.checks
            .iter()
            .map(|(_, open)| open.clone())
            .collect::<Vec<_>>(),
        [
            opens(&[("a.js", "E!")]),
            opens(&[("a.js", "E! E!")]),
            opens(&[("a.js", "fine")]),
        ]
    );
    let versions: Vec<Option<i64>> = ran
        .published()
        .iter()
        .map(|(_, version, _)| *version)
        .collect();
    assert_eq!(versions, [Some(1), None, Some(4)], "{:?}", ran.published());
    assert_eq!(ran.published()[2].2, [""; 0]);

    // What is there before the check begins is taken in first.
    let ran = session_with(
        &[initialize(1)],
        &[did_open("a.js", "E!"), did_change("a.js", 2, "S!")],
        &[],
    );
    assert_eq!(ran.checks.len(), 1, "{:?}", ran.checks);
    assert_eq!(ran.checks[0].1, opens(&[("a.js", "S!")]));
    assert_eq!(ran.published()[0].2, ["S005 0:0-0:2 2"]);

    // What arrives during a check and changes no document does not undo it,
    // and is answered once what was found is published.
    let asks = [code_action(7, "a.js", (0, 0), (0, 0))];
    let ran = session(&[initialize(1), did_open("a.js", "S!")], &[&asks]);
    assert_eq!(ran.checks.len(), 1);
    assert_eq!(ran.published().len(), 2);
    let fix = "S005: `S!` is written @ file:///work/a.js 0:0-0:2 -> ok";
    assert_eq!(ran.actions(7), [fix], "of the program as it was checked");
    assert!(ran.sent[1].get("method").is_some() && ran.sent[3].get("id").is_some());

    // What is asked waits for the program to be checked with what was told
    // before it, and no longer: each answer is of the text it was asked of.
    let already = [
        did_open("a.js", "S!"),
        code_action(8, "a.js", (0, 0), (0, 0)),
        did_change("a.js", 2, "fine"),
        code_action(9, "a.js", (0, 0), (0, 0)),
        Json::map(vec![("id", Json::Int(5)), ("result", Json::Null)]).write(),
        Json::map(vec![("method", Json::Int(5))]).write(),
        String::from("{ not JSON"),
    ];
    let ran = session_with(&[initialize(1)], &already, &[]);
    assert_eq!(ran.checks.len(), 2);
    assert_eq!(ran.actions(8), [fix]);
    assert_eq!(ran.actions(9), [""; 0]);
    assert_eq!(
        refused(ran.sent.last().expect("an answer")),
        (Json::Null, -32700)
    );

    // The end may arrive at any time: what was found by then is said first.
    let ends = [
        request(2, "shutdown", Json::Null),
        notice("exit", Json::Null),
    ];
    let ran = session(&[initialize(1), did_open("a.js", "E!")], &[&ends]);
    assert!(ran.clean);
    assert_eq!(ran.published().len(), 2);
    assert_eq!(ran.sent.len(), 4, "and nothing is said after `exit`");
    let ran = session_with(&[initialize(1)], &[notice("exit", Json::Null)], &[]);
    assert!(!ran.clean);
    let ran = session_with(&[initialize(1)], &ends, &[]);
    assert!(ran.clean);
    let ran = session_with(&[initialize(1), did_open("a.js", "E!")], &ends, &[]);
    assert!(ran.clean);
    assert_eq!(
        ran.checks.len(),
        0,
        "the client is gone before anything is checked"
    );
}

#[test]
fn a_program_that_cannot_be_checked_is_shown_and_a_file_that_is_no_text_is_placed_by_line() {
    let said = [
        initialize(1),
        did_open("a.js", "E!"),
        did_change("a.js", 2, "FAIL"),
        did_change("a.js", 3, "x\nNOTEXT  S!"),
        code_action(4, "a.js", (1, 8), (1, 8)),
    ];
    let ran = session(&said, &[]);
    let shown = &ran.sent[3];
    assert_eq!(shown.get("method"), Some(&Json::text("window/showMessage")));
    let params = shown.get("params").expect("params");
    assert_eq!(params.get("type"), Some(&Json::Int(1)));
    assert_eq!(
        params.get("message"),
        Some(&Json::text("the program cannot be loaded"))
    );
    // What was published stays as it was until the program is checked again.
    assert_eq!(
        ran.published()[2],
        (
            "a.js".to_owned(),
            Some(3),
            vec!["S005 1:8-1:10 2".to_owned()]
        ),
        "by the line and the column of the finding, each from 0"
    );
    assert_eq!(ran.actions(4).len(), 1);
}

/// Runs a session whose client fails at its `fails_at`-th asking, or whose output
/// takes `room` bytes: how it ended, and how many times the client was asked.
fn broken(
    said: &[String],
    during: &[&[String]],
    fails_at: Option<usize>,
    room: usize,
) -> (io::Result<bool>, usize) {
    let arriving: Arriving = Rc::new(RefCell::new(VecDeque::new()));
    let mut inbox = Script {
        waited: said.iter().cloned().collect(),
        arriving: Rc::clone(&arriving),
        fails_at,
        asked: 0,
    };
    let mut fake = Fake {
        checks: Rc::new(RefCell::new(Vec::new())),
        arriving,
        during: during.iter().map(|arrive| arrive.to_vec()).collect(),
    };
    let mut out = Short { left: room };
    let ended = serve(&mut inbox, &mut out, &mut fake);
    (ended, inbox.asked)
}

#[test]
fn a_client_that_breaks_or_stops_listening_ends_the_server_with_the_error() {
    // Everything the server ever says and asks: answers, refusals, findings, a
    // program that cannot be checked, and messages that arrive during checks.
    let said = [
        request(1, "nothing", Json::Null),
        initialize(2),
        String::from("{ not JSON"),
        did_open("a.js", "E! S!"),
        code_action(3, "a.js", (0, 0), (0, 9)),
        did_change("a.js", 2, "FAIL"),
        did_change("a.js", 3, "fine"),
        request(4, "shutdown", Json::Null),
        notice("exit", Json::Null),
    ];
    let arrive = [
        did_change("a.js", 5, "S!"),
        code_action(6, "a.js", (0, 0), (0, 9)),
    ];
    let during: [&[String]; 1] = [&arrive];
    let (ended, asked) = broken(&said, &during, None, usize::MAX);
    assert!(ended.expect("served"), "a client that works ends cleanly");
    let mut whole = Vec::new();
    {
        let arriving: Arriving = Rc::new(RefCell::new(VecDeque::new()));
        let mut inbox = Script {
            waited: said.iter().cloned().collect(),
            arriving: Rc::clone(&arriving),
            fails_at: None,
            asked: 0,
        };
        let mut fake = Fake {
            checks: Rc::new(RefCell::new(Vec::new())),
            arriving,
            during: during.iter().map(|arrive| arrive.to_vec()).collect(),
        };
        serve(&mut inbox, &mut whole, &mut fake).expect("served");
    }
    // Wherever the output stops taking bytes, the server ends with that.
    for room in 0..whole.len() {
        let (ended, _) = broken(&said, &during, None, room);
        let failed = ended.expect_err("the output failed");
        assert_eq!(failed.to_string(), "the client is not listening", "{room}");
    }
    assert!(broken(&said, &during, None, whole.len())
        .0
        .expect("just enough room"));
    // Whenever the client fails to say what is next, the server ends with that.
    for fails_at in 1..=asked {
        let (ended, _) = broken(&said, &during, Some(fails_at), usize::MAX);
        let failed = ended.expect_err("the client failed");
        assert_eq!(failed.to_string(), "the client broke", "{fails_at}");
    }
}

fn at(id: i64, method: &str, name: &str, line: i64, character: i64) -> String {
    let params = vec![
        ("textDocument", document(name, 1)),
        ("position", place(line, character)),
    ];
    request(id, method, Json::map(params))
}

#[test]
fn a_name_is_shown_with_its_type_and_a_call_with_what_it_takes() {
    let text = "é𝄞 = doc\nword(one, two";
    let said = [
        initialize(1),
        did_open("a.js", text),
        at(2, "textDocument/hover", "a.js", 0, 7),
        at(3, "textDocument/hover", "a.js", 1, 2),
        at(4, "textDocument/hover", "a.js", 0, 4),
        at(5, "textDocument/hover", "b.js", 0, 0),
        request(6, "textDocument/hover", Json::Null),
        at(7, "textDocument/signatureHelp", "a.js", 1, 5),
        at(8, "textDocument/signatureHelp", "a.js", 1, 12),
        at(9, "textDocument/signatureHelp", "a.js", 0, 3),
        at(10, "textDocument/signatureHelp", "b.js", 0, 0),
        at(11, "textDocument/hover", "a.js", 9, 9),
    ];
    let ran = session(&said, &[]);
    let does = ran
        .answer(1)
        .get("result")
        .and_then(|result| result.get("capabilities"));
    let does = does.expect("what it does");
    assert_eq!(does.get("hoverProvider"), Some(&Json::Bool(true)));
    let help = does
        .get("signatureHelpProvider")
        .and_then(|help| help.get("triggerCharacters"));
    assert_eq!(
        help,
        Some(&Json::List(vec![Json::text("("), Json::text(",")]))
    );

    // The type in a block of its own, then the summary; the range is the name's,
    // in UTF-16 units: `é` is one and `𝄞` two.
    let shown = ran.answer(2).get("result").expect("a result");
    let contents = shown.get("contents").expect("contents");
    assert_eq!(contents.get("kind"), Some(&Json::text("markdown")));
    assert_eq!(
        contents.get("value"),
        Some(&Json::text("```\ndoc: 3\n```\n\nDocumented."))
    );
    let range = shown.get("range").expect("a range");
    assert_eq!(range.get("start"), Some(&place(0, 6)));
    assert_eq!(range.get("end"), Some(&place(0, 9)));
    // Nothing follows the type of what has no doc comment.
    let shown = ran.answer(3).get("result").expect("a result");
    let value = shown
        .get("contents")
        .and_then(|contents| contents.get("value"));
    assert_eq!(value, Some(&Json::text("```\nword: 4\n```")));
    assert_eq!(
        shown.get("range").and_then(|range| range.get("start")),
        Some(&place(1, 0))
    );
    assert_eq!(
        shown.get("range").and_then(|range| range.get("end")),
        Some(&place(1, 4))
    );
    // No name there; a document that is not open; no document.
    for id in [4, 5, 6] {
        assert_eq!(ran.answer(id).get("result"), Some(&Json::Null), "{id}");
    }
    // Past the end of the text is its end.
    let shown = ran.answer(11).get("result").expect("a result");
    let value = shown
        .get("contents")
        .and_then(|contents| contents.get("value"));
    assert_eq!(value, Some(&Json::text("```\ntwo: 3\n```")));

    let shown = ran.answer(7).get("result").expect("a result");
    assert_eq!(shown.get("activeSignature"), Some(&Json::Int(0)));
    assert_eq!(shown.get("activeParameter"), Some(&Json::Int(0)));
    let signatures = shown
        .get("signatures")
        .and_then(Json::as_list)
        .expect("signatures");
    assert_eq!(signatures.len(), 1);
    assert_eq!(
        signatures[0].get("label"),
        Some(&Json::text("call(a: A, b: B): R"))
    );
    let prose = |of: &Json| {
        of.get("documentation")
            .and_then(|said| said.get("value"))
            .cloned()
    };
    assert_eq!(prose(&signatures[0]), Some(Json::text("Calls.")));
    let parameters = signatures[0]
        .get("parameters")
        .and_then(Json::as_list)
        .expect("parameters");
    assert_eq!(parameters[0].get("label"), Some(&Json::text("a: A")));
    assert_eq!(prose(&parameters[0]), Some(Json::text("The first.")));
    assert_eq!(parameters[1].get("label"), Some(&Json::text("b: B")));
    assert_eq!(prose(&parameters[1]), Some(Json::text("")));
    let shown = ran.answer(8).get("result").expect("a result");
    assert_eq!(
        shown.get("activeParameter"),
        Some(&Json::Int(1)),
        "after the comma"
    );
    for id in [9, 10] {
        assert_eq!(ran.answer(id).get("result"), Some(&Json::Null), "{id}");
    }
    // Asking is no reason to check the program.
    assert_eq!(ran.checks.len(), 1);
}

#[test]
#[allow(clippy::too_many_lines)]
fn where_a_name_leads_and_the_symbols_of_a_file_and_of_the_program_are_answered() {
    let includes = |id: i64, declared: Json| {
        let params = vec![
            ("textDocument", document("a.js", 1)),
            ("position", place(1, 2)),
            ("context", Json::map(vec![("includeDeclaration", declared)])),
        ];
        request(id, "textDocument/references", Json::map(params))
    };
    let symbols = |id: i64, name: &str| {
        let params = vec![("textDocument", document(name, 1))];
        request(id, "textDocument/documentSymbol", Json::map(params))
    };
    let said = [
        initialize(1),
        did_open("a.js", "é𝄞\nname"),
        at(2, "textDocument/definition", "a.js", 1, 2),
        at(3, "textDocument/definition", "b.js", 0, 0),
        request(4, "textDocument/definition", Json::Null),
        at(5, "textDocument/references", "a.js", 1, 2),
        includes(6, Json::Bool(true)),
        includes(7, Json::Bool(false)),
        includes(8, Json::Null),
        at(9, "textDocument/references", "b.js", 0, 0),
        symbols(10, "a.js"),
        symbols(11, "closed.js"),
        request(12, "textDocument/documentSymbol", Json::Null),
        request(
            13,
            "workspace/symbol",
            Json::map(vec![("query", Json::text("ind"))]),
        ),
        request(14, "workspace/symbol", Json::Null),
    ];
    let ran = session(&said, &[]);
    let does = ran
        .answer(1)
        .get("result")
        .and_then(|result| result.get("capabilities"));
    let does = does.expect("what it does");
    for served in [
        "definitionProvider",
        "referencesProvider",
        "documentSymbolProvider",
        "workspaceSymbolProvider",
    ] {
        assert_eq!(does.get(served), Some(&Json::Bool(true)), "{served}");
    }
    // Each place as `uri line:character-line:character`.
    let places = |id: i64| -> Vec<String> {
        let found = ran
            .answer(id)
            .get("result")
            .and_then(Json::as_list)
            .expect("a list");
        let shown = found.iter().map(|found| {
            let found = found.get("location").unwrap_or(found);
            let range = found.get("range").expect("a range");
            let at = |end: &str, part: &str| int(range.get(end).and_then(|end| end.get(part)));
            format!(
                "{} {}:{}-{}:{}",
                found.get("uri").and_then(Json::as_text).expect("a uri"),
                at("start", "line"),
                at("start", "character"),
                at("end", "line"),
                at("end", "character")
            )
        });
        shown.collect()
    };
    // The place asked is a byte of the text: line 1, character 2 is byte 9.
    assert_eq!(places(2), ["file:///work/a.js 0:0-0:9"]);
    assert_eq!(places(3), [""; 0], "a document that is not open");
    assert_eq!(places(4), [""; 0], "no document");
    assert_eq!(places(5), ["file:///work/other%20file.js 1:9-1:10"]);
    assert_eq!(
        places(6),
        [
            "file:///work/other%20file.js 1:9-1:10",
            "file:///work/a.js 0:0-0:1"
        ],
        "with where it is declared, when that is asked for"
    );
    assert_eq!(places(7).len(), 1);
    assert_eq!(places(8).len(), 1, "what is no flag is not asking");
    assert_eq!(places(9), [""; 0]);
    // A symbol has a name, a kind, what it is in, and where it is; the symbols of
    // a file are of any file, open or not.
    assert_eq!(places(10), ["file:///work/a.js 2:6-2:14"]);
    let symbol = &ran
        .answer(10)
        .get("result")
        .and_then(Json::as_list)
        .expect("symbols")[0];
    assert_eq!(symbol.get("name"), Some(&Json::text("declared")));
    assert_eq!(symbol.get("kind"), Some(&Json::Int(12)));
    assert_eq!(symbol.get("containerName"), Some(&Json::text("a.js")));
    assert_eq!(places(11), ["file:///work/closed.js 2:6-2:14"]);
    assert_eq!(places(12), [""; 0]);
    assert_eq!(places(13), ["file:///work/src/index.js 0:0-0:0"]);
    let symbol = &ran
        .answer(13)
        .get("result")
        .and_then(Json::as_list)
        .expect("symbols")[0];
    assert_eq!(symbol.get("name"), Some(&Json::text("found ind")));
    assert_eq!(symbol.get("kind"), Some(&Json::Int(2)));
    let symbol = &ran
        .answer(14)
        .get("result")
        .and_then(Json::as_list)
        .expect("symbols")[0];
    assert_eq!(
        symbol.get("name"),
        Some(&Json::text("found ")),
        "no query is every symbol"
    );
    assert_eq!(
        ran.checks.len(),
        1,
        "asking is no reason to check the program"
    );
}

#[test]
fn a_document_is_formatted_by_one_edit_of_the_whole_of_it_when_the_editor_asks() {
    let formatting = |id: i64, name: &str| {
        let params = vec![("textDocument", document(name, 1))];
        request(id, "textDocument/formatting", Json::map(params))
    };
    let said = [
        initialize(1),
        did_open("a.js", "é𝄞 S!\nS! end"),
        did_open("laid.js", "ok\n"),
        did_open("wrong.js", "S! E!"),
        formatting(2, "a.js"),
        formatting(3, "laid.js"),
        formatting(4, "wrong.js"),
        formatting(5, "closed.js"),
        request(6, "textDocument/formatting", Json::Null),
    ];
    let ran = session(&said, &[]);
    let does = ran
        .answer(1)
        .get("result")
        .and_then(|result| result.get("capabilities"));
    let does = does.expect("capabilities");
    assert_eq!(
        does.get("documentFormattingProvider"),
        Some(&Json::Bool(true))
    );
    let result = |id: i64| ran.answer(id).get("result").expect("an answer").clone();
    let edits = result(2);
    let edits = edits.as_list().expect("edits");
    assert_eq!(edits.len(), 1, "one edit: {edits:?}");
    assert_eq!(edits[0].get("newText"), Some(&Json::text("é𝄞 ok\nok end")));
    let range = edits[0].get("range").expect("a range");
    let end = |key: &str| int(range.get("end").and_then(|end| end.get(key)));
    let start = |key: &str| int(range.get("start").and_then(|start| start.get(key)));
    assert_eq!((start("line"), start("character")), (0, 0));
    assert_eq!(
        (end("line"), end("character")),
        (1, 6),
        "the end of the text, as the protocol counts it"
    );
    assert_eq!(
        result(3),
        Json::List(Vec::new()),
        "nothing to change in what is laid out"
    );
    assert_eq!(result(4), Json::Null, "what cannot be laid out is left");
    assert_eq!(result(5), Json::Null, "a document that is not open");
    assert_eq!(result(6), Json::Null, "no document");
    assert_eq!(
        ran.checks.len(),
        3,
        "asking is no reason to check the program"
    );
}
