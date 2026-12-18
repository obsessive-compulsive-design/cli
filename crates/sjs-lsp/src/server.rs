//! The server: what it answers, what it keeps of the editor's documents, and what
//! it publishes of the program's findings.
//!
//! Its life is the protocol's: nothing but `initialize` is answered before
//! `initialize`, `shutdown` ends the work, and `exit` ends the server, cleanly
//! when `shutdown` came first. In between, the editor says which documents it
//! holds open and what their text is (whole, at each change); the program is
//! checked again with them, and what is found is published file by file. A style
//! finding that has a replacement is offered as a code action when the editor asks
//! for the actions of a range: one action a finding, which replaces what the
//! finding marks and nothing else. The canonical layout of a document is one edit
//! of the whole of it, when the editor asks for the document to be formatted.
//! Nothing is ever applied here, and nothing is written anywhere but to the client.

use crate::text::{offset, position};
use crate::uri::{path_of, uri_of};
use crate::wire::{write_message, Inbox};
use sjs_diag::{Diagnostic, Json, Severity};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What was found in one file of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The file as the findings name it.
    pub name: String,
    /// Where it is.
    pub path: PathBuf,
    /// Its text as it was checked, when it is text.
    pub text: Option<String>,
    /// What was found in it.
    pub findings: Vec<Diagnostic>,
}

/// The program the server serves.
pub trait Workspace {
    /// Checks the program under `root`, when the editor named one, with each open
    /// document as the editor has it, by its path: what is found, file by file. A
    /// file nothing is found in need not be there.
    ///
    /// # Errors
    ///
    /// Why the program cannot be checked: the editor is shown it.
    fn check(
        &mut self,
        root: Option<&Path>,
        open: &BTreeMap<PathBuf, String>,
    ) -> Result<Vec<Checked>, String>;

    /// The name at a byte of a file, or just before it, as the last check had the
    /// file: `None` where there is none to show.
    fn hover(&mut self, path: &Path, at: usize) -> Option<Hover>;

    /// The call a byte of a file is between the parentheses of, as the last check
    /// had the file: `None` outside every call that is known.
    fn signature(&mut self, path: &Path, at: usize) -> Option<Signature>;

    /// Where what is at a byte of a file is declared.
    fn definition(&mut self, path: &Path, at: usize) -> Vec<Location>;

    /// Every use of what is at a byte of a file, in the whole program; with where
    /// it is declared, when `declaring`.
    fn references(&mut self, path: &Path, at: usize, declaring: bool) -> Vec<Location>;

    /// The symbols of a file: what it declares.
    fn symbols(&mut self, path: &Path) -> Vec<Symbol>;

    /// The symbols of the program whose name has `query` in it: its modules and
    /// what they export.
    fn program_symbols(&mut self, query: &str) -> Vec<Symbol>;

    /// The canonical layout (SPEC.md §9) of a file whose text is `text`: `None`
    /// for a file that is not laid out, or that cannot be laid out safely as it is.
    fn layout(&mut self, path: &Path, text: &str) -> Option<String>;
}

/// What is shown of a name (STORIES.md US-163).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    /// The bytes of the name in its file: from, and to.
    pub span: (usize, usize),
    /// The name with its inferred type, in the notation of SPEC.md §13.7.
    pub notation: String,
    /// The summary of its doc comment: nothing, when it has none.
    pub summary: String,
}

/// What is shown of a call while its arguments are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// What is called, with its inferred type.
    pub label: String,
    /// The summary of its doc comment: nothing, when it has none.
    pub summary: String,
    /// Each parameter as the label has it, with what its doc comment says of it.
    pub parameters: Vec<(String, String)>,
    /// Which parameter is being written, from 0.
    pub active: usize,
}

/// A range of a document: where it starts and where it ends, each a line and a
/// character.
pub type Range = ((u32, u32), (u32, u32));

/// A stretch of a file of the program (STORIES.md US-164).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The file.
    pub path: PathBuf,
    /// The stretch: a whole file is its start.
    pub range: Range,
}

/// A symbol of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// Its name.
    pub name: String,
    /// What kind of thing it is, as the protocol numbers them.
    pub kind: i64,
    /// What it is in: the module of an export.
    pub container: String,
    /// Where it is.
    pub at: Location,
}

/// A finding as it was published.
struct Published {
    range: Range,
    /// The finding as the protocol has it.
    shown: Json,
    /// What a code action for it is called and puts in its place, for a style
    /// finding a tool may apply.
    fix: Option<(String, String)>,
}

/// A document the editor holds open.
struct Document {
    /// The URI the editor knows it by.
    uri: String,
    version: Option<Json>,
    text: String,
}

/// Where the server is in its life.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Life {
    /// Before `initialize`.
    Waiting,
    /// At work.
    Serving,
    /// After `shutdown`.
    Done,
}

struct Server<'a> {
    workspace: &'a mut dyn Workspace,
    life: Life,
    root: Option<PathBuf>,
    open: BTreeMap<PathBuf, Document>,
    /// Whether something changed that the program was not checked with yet.
    stale: bool,
    /// A message that arrived and waits to be answered.
    held: Option<String>,
    /// What was last published of each file that has findings.
    published: BTreeMap<PathBuf, Vec<Published>>,
}

fn number(value: u32) -> Json {
    Json::Int(i64::from(value))
}

fn place((line, character): (u32, u32)) -> Json {
    Json::map(vec![
        ("line", number(line)),
        ("character", number(character)),
    ])
}

fn range_of((start, end): Range) -> Json {
    Json::map(vec![("start", place(start)), ("end", place(end))])
}

/// A place the editor sent.
fn place_in(value: Option<&Json>) -> (u32, u32) {
    let part = |key: &str| match value.and_then(|value| value.get(key)) {
        Some(Json::Int(count)) => u32::try_from(*count).unwrap_or(u32::MAX),
        _ => 0,
    };
    (part("line"), part("character"))
}

/// The range a finding marks: in the text, when there is one, else by the line
/// and the column the finding has.
fn marked(found: &Diagnostic, text: Option<&str>) -> Range {
    let at =
        |place: sjs_diag::Position| (place.line.saturating_sub(1), place.column.saturating_sub(1));
    let by_place = (at(found.span.start), at(found.span.end));
    text.map_or(by_place, |text| {
        (
            position(text, found.span.byte_start),
            position(text, found.span.byte_end),
        )
    })
}

/// The member of the parameters of a message at each key in turn.
fn member<'j>(params: &'j Json, keys: &[&str]) -> Option<&'j Json> {
    keys.iter().try_fold(params, |value, key| value.get(key))
}

/// The path of the document a message is about.
fn document_of(params: &Json) -> Option<(String, PathBuf)> {
    let uri = member(params, &["textDocument", "uri"])?.as_text()?;
    Some((uri.to_owned(), path_of(uri)?))
}

impl Server<'_> {
    fn answer(out: &mut dyn Write, id: Json, result: Json) -> io::Result<()> {
        let members = vec![
            ("jsonrpc", Json::text("2.0")),
            ("id", id),
            ("result", result),
        ];
        write_message(out, &Json::map(members))
    }

    fn refuse(out: &mut dyn Write, id: Json, code: i64, message: &str) -> io::Result<()> {
        let error = Json::map(vec![
            ("code", Json::Int(code)),
            ("message", Json::text(message)),
        ]);
        let members = vec![("jsonrpc", Json::text("2.0")), ("id", id), ("error", error)];
        write_message(out, &Json::map(members))
    }

    fn notify(out: &mut dyn Write, method: &str, params: Json) -> io::Result<()> {
        let members = vec![
            ("jsonrpc", Json::text("2.0")),
            ("method", Json::text(method)),
            ("params", params),
        ];
        write_message(out, &Json::map(members))
    }

    /// What a message tells the server, when telling is all it does: what the
    /// editor did with a document, which is taken in at once. Anything else is
    /// answered, and is answered of the program as it is checked.
    fn told_by(body: &str) -> Option<(String, Json)> {
        let message = Json::read(body).ok()?;
        let method = message.get("method")?.as_text()?;
        let tells = method != "exit" && message.get("id").is_none();
        let params = message.get("params").cloned().unwrap_or(Json::Null);
        tells.then(|| (method.to_owned(), params))
    }

    /// Takes in one message. Returns whether the server is to end, and if so
    /// whether it ends cleanly.
    fn take(&mut self, body: &str, out: &mut dyn Write) -> io::Result<Option<bool>> {
        let message = match Json::read(body) {
            Ok(message) => message,
            Err(why) => {
                let said = format!("a message that is not JSON: {why}");
                Self::refuse(out, Json::Null, -32700, &said)?;
                return Ok(None);
            }
        };
        let params = message.get("params").cloned().unwrap_or(Json::Null);
        let id = message.get("id").cloned();
        match (message.get("method").and_then(Json::as_text), id) {
            // An answer to something: nothing was asked.
            (None, _) => {}
            (Some("exit"), _) => return Ok(Some(self.life == Life::Done)),
            (Some(method), Some(id)) => self.asked(method, id, &params, out)?,
            (Some(method), None) => self.told(method, &params),
        }
        Ok(None)
    }

    /// Answers a request.
    fn asked(
        &mut self,
        method: &str,
        id: Json,
        params: &Json,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        match (self.life, method) {
            (Life::Waiting, "initialize") => {
                let named = ["rootUri", "rootPath"].iter();
                let mut named = named.filter_map(|key| params.get(key)?.as_text());
                let folders = member(params, &["workspaceFolders"]).and_then(Json::as_list);
                let folder = folders.and_then(|folders| folders.first()?.get("uri")?.as_text());
                let root = named.next().or(folder);
                // A root is a URI, or a path as it is.
                self.root = root.map(|root| path_of(root).unwrap_or(PathBuf::from(root)));
                self.life = Life::Serving;
                Self::answer(out, id, capabilities())
            }
            (Life::Waiting, _) => Self::refuse(out, id, -32002, "the server is not initialized"),
            (Life::Done, _) => Self::refuse(out, id, -32600, "the server is shut down"),
            (Life::Serving, "initialize") => {
                Self::refuse(out, id, -32600, "the server is initialized already")
            }
            (Life::Serving, "shutdown") => {
                self.life = Life::Done;
                Self::answer(out, id, Json::Null)
            }
            (Life::Serving, "textDocument/codeAction") => {
                Self::answer(out, id, Json::List(self.actions(params)))
            }
            (Life::Serving, "textDocument/definition") => {
                let found = self
                    .asked_at(params)
                    .map(|(path, _, at)| self.workspace.definition(&path, at));
                let found = found.unwrap_or_default();
                let places = found.iter().map(|place| self.located(place));
                Self::answer(out, id, Json::List(places.collect()))
            }
            (Life::Serving, "textDocument/references") => {
                let declaring = member(params, &["context", "includeDeclaration"]);
                let declaring = declaring.and_then(Json::as_bool).unwrap_or(false);
                let found = self
                    .asked_at(params)
                    .map(|(path, _, at)| self.workspace.references(&path, at, declaring));
                let found = found.unwrap_or_default();
                let places = found.iter().map(|place| self.located(place));
                Self::answer(out, id, Json::List(places.collect()))
            }
            (Life::Serving, "textDocument/documentSymbol") => {
                let found = document_of(params).map(|(_, path)| self.workspace.symbols(&path));
                let found = found.unwrap_or_default();
                let symbols = found.iter().map(|symbol| self.symbol(symbol));
                Self::answer(out, id, Json::List(symbols.collect()))
            }
            (Life::Serving, "workspace/symbol") => {
                let query = params
                    .get("query")
                    .and_then(Json::as_text)
                    .unwrap_or_default();
                let found = self.workspace.program_symbols(query);
                let symbols = found.iter().map(|symbol| self.symbol(symbol));
                Self::answer(out, id, Json::List(symbols.collect()))
            }
            (Life::Serving, "textDocument/formatting") => {
                let edits = self.laid_out(params).map_or(Json::Null, Json::List);
                Self::answer(out, id, edits)
            }
            (Life::Serving, "textDocument/hover") => {
                let shown = self.hovered(params).unwrap_or(Json::Null);
                Self::answer(out, id, shown)
            }
            (Life::Serving, "textDocument/signatureHelp") => {
                let shown = self.signed(params).unwrap_or(Json::Null);
                Self::answer(out, id, shown)
            }
            (Life::Serving, _) => {
                let said = format!("`{method}` is not served");
                Self::refuse(out, id, -32601, &said)
            }
        }
    }

    /// Takes in a notification: what the editor does with its documents.
    fn told(&mut self, method: &str, params: &Json) {
        if self.life != Life::Serving {
            return;
        }
        let document = document_of(params);
        let version = member(params, &["textDocument", "version"]).cloned();
        match (method, document) {
            ("initialized" | "textDocument/didSave", _) => self.stale = true,
            ("textDocument/didOpen", Some((uri, path))) => {
                let text = member(params, &["textDocument", "text"]).and_then(Json::as_text);
                let text = text.unwrap_or_default().to_owned();
                let document = Document { uri, version, text };
                self.open.insert(path, document);
                self.stale = true;
            }
            ("textDocument/didChange", Some((_, path))) => {
                // The whole text, each time: the last one sent is the text.
                let changes = params.get("contentChanges").and_then(Json::as_list);
                let mut whole = changes.into_iter().flatten().filter_map(|change| {
                    let text = change.get("text")?.as_text()?;
                    change.get("range").is_none().then_some(text)
                });
                if let Some((text, document)) = whole.next_back().zip(self.open.get_mut(&path)) {
                    text.clone_into(&mut document.text);
                    document.version = version;
                    self.stale = true;
                }
            }
            ("textDocument/didClose", Some((_, path))) => {
                self.open.remove(&path);
                self.stale = true;
            }
            _ => {}
        }
    }

    /// A stretch of a file, as the protocol has it.
    fn located(&self, place: &Location) -> Json {
        Json::map(vec![
            ("uri", Json::text(&self.uri_at(&place.path))),
            ("range", range_of(place.range)),
        ])
    }

    /// A symbol, as the protocol has it.
    fn symbol(&self, symbol: &Symbol) -> Json {
        Json::map(vec![
            ("name", Json::text(&symbol.name)),
            ("kind", Json::Int(symbol.kind)),
            ("containerName", Json::text(&symbol.container)),
            ("location", self.located(&symbol.at)),
        ])
    }

    /// The open document a request names, and the byte of it the request is at.
    fn asked_at(&self, params: &Json) -> Option<(PathBuf, String, usize)> {
        let (_, path) = document_of(params)?;
        let text = self.open.get(&path)?.text.clone();
        let at = offset(&text, place_in(params.get("position")));
        Some((path, text, at))
    }

    /// What is shown of the name at a place: its type in a block of its own, and
    /// the summary of its doc comment after it.
    fn hovered(&mut self, params: &Json) -> Option<Json> {
        let (path, text, at) = self.asked_at(params)?;
        let found = self.workspace.hover(&path, at)?;
        let range = (position(&text, found.span.0), position(&text, found.span.1));
        let mut value = format!("```\n{}\n```", found.notation);
        if !found.summary.is_empty() {
            value.push_str("\n\n");
            value.push_str(&found.summary);
        }
        let contents = Json::map(vec![
            ("kind", Json::text("markdown")),
            ("value", Json::text(&value)),
        ]);
        Some(Json::map(vec![
            ("contents", contents),
            ("range", range_of(range)),
        ]))
    }

    /// What is shown of the call a place is in: what is called, its parameters,
    /// and which of them is being written.
    fn signed(&mut self, params: &Json) -> Option<Json> {
        let (path, _, at) = self.asked_at(params)?;
        let found = self.workspace.signature(&path, at)?;
        let said = |prose: &str| {
            Json::map(vec![
                ("kind", Json::text("markdown")),
                ("value", Json::text(prose)),
            ])
        };
        let parameters = found.parameters.iter().map(|(label, prose)| {
            Json::map(vec![
                ("label", Json::text(label)),
                ("documentation", said(prose)),
            ])
        });
        let signature = Json::map(vec![
            ("label", Json::text(&found.label)),
            ("documentation", said(&found.summary)),
            ("parameters", Json::List(parameters.collect())),
        ]);
        let active = i64::try_from(found.active).unwrap_or(i64::MAX);
        Some(Json::map(vec![
            ("signatures", Json::List(vec![signature])),
            ("activeSignature", Json::Int(0)),
            ("activeParameter", Json::Int(active)),
        ]))
    }

    /// What makes an open document its canonical layout: one edit, which replaces
    /// the whole of it, and none when it is laid out already. `None` for a
    /// document that is not open, or that cannot be laid out.
    fn laid_out(&mut self, params: &Json) -> Option<Vec<Json>> {
        let (_, path) = document_of(params)?;
        let text = self.open.get(&path)?.text.clone();
        let canonical = self.workspace.layout(&path, &text)?;
        let whole = ((0, 0), position(&text, text.len()));
        let edit = Json::map(vec![
            ("range", range_of(whole)),
            ("newText", Json::text(&canonical)),
        ]);
        Some((canonical != text).then_some(edit).into_iter().collect())
    }

    /// The code actions of a range of a document: one for each style finding in
    /// it, or touching it, that a tool may apply.
    fn actions(&self, params: &Json) -> Vec<Json> {
        let Some((uri, path)) = document_of(params) else {
            return Vec::new();
        };
        let asked = params.get("range");
        let from = place_in(asked.and_then(|range| range.get("start")));
        let to = place_in(asked.and_then(|range| range.get("end")));
        let published = self.published.get(&path).map_or(&[][..], Vec::as_slice);
        let within = published.iter().filter(|found| {
            let (start, end) = found.range;
            start <= to && from <= end
        });
        let fixes = within.filter_map(|found| Some((found, found.fix.as_ref()?)));
        let action = |(found, (title, replacement)): (&Published, &(String, String))| {
            let edit = Json::map(vec![
                ("range", range_of(found.range)),
                ("newText", Json::text(replacement)),
            ]);
            let changes = Json::map(vec![(uri.as_str(), Json::List(vec![edit]))]);
            Json::map(vec![
                ("title", Json::text(title)),
                ("kind", Json::text("quickfix")),
                ("diagnostics", Json::List(vec![found.shown.clone()])),
                ("edit", Json::map(vec![("changes", changes)])),
            ])
        };
        fixes.map(action).collect()
    }

    /// Publishes what was found: for each file, when it is not what was last
    /// published of it; and nothing, for a file that had findings and has none.
    fn publish(&mut self, files: &[Checked], out: &mut dyn Write) -> io::Result<()> {
        let paths: BTreeMap<&str, &Path> = files
            .iter()
            .map(|file| (file.name.as_str(), file.path.as_path()))
            .collect();
        let mut found: BTreeMap<PathBuf, Vec<Published>> = BTreeMap::new();
        for file in files {
            let text = file.text.as_deref();
            let shown = file.findings.iter().map(|finding| {
                let range = marked(finding, text);
                let related = finding.related.iter().map(|related| {
                    // Where it is, when it is in a file something was found in.
                    let known = paths.get(related.path.as_str());
                    let other =
                        known.map_or(PathBuf::from(&related.path), |path| path.to_path_buf());
                    let place = |at: sjs_diag::Position| {
                        (at.line.saturating_sub(1), at.column.saturating_sub(1))
                    };
                    let range = (place(related.span.start), place(related.span.end));
                    let location = Json::map(vec![
                        ("uri", Json::text(&self.uri_at(&other))),
                        ("range", range_of(range)),
                    ]);
                    Json::map(vec![
                        ("location", location),
                        ("message", Json::text(&related.note)),
                    ])
                });
                let severity = match finding.severity() {
                    Severity::Error => 1,
                    Severity::Style => 2,
                };
                let shown = Json::map(vec![
                    ("range", range_of(range)),
                    ("severity", Json::Int(severity)),
                    ("code", Json::text(&finding.code.to_string())),
                    ("source", Json::text("sjs")),
                    ("message", Json::text(&finding.message)),
                    ("relatedInformation", Json::List(related.collect())),
                ]);
                let fix = finding
                    .replacement
                    .clone()
                    .filter(|_| !finding.is_hand_edit());
                let title = format!("{}: {}", finding.code, finding.message);
                Published {
                    range,
                    shown,
                    fix: fix.map(|replacement| (title, replacement)),
                }
            });
            found.entry(file.path.clone()).or_default().extend(shown);
        }
        // What had findings and has none is told so.
        for path in self.published.keys() {
            found.entry(path.clone()).or_default();
        }
        for (path, shown) in &found {
            let list = |shown: &[Published]| -> Vec<Json> {
                shown.iter().map(|found| found.shown.clone()).collect()
            };
            let before = self.published.get(path).map(|before| list(before));
            let now = list(shown);
            if before.as_ref() == Some(&now) || (before.is_none() && now.is_empty()) {
                continue;
            }
            let mut params = vec![("uri", Json::text(&self.uri_at(path)))];
            let version = self.open.get(path).and_then(|open| open.version.clone());
            params.extend(version.map(|version| ("version", version)));
            params.push(("diagnostics", Json::List(now)));
            Self::notify(out, "textDocument/publishDiagnostics", Json::map(params))?;
        }
        found.retain(|_, shown| !shown.is_empty());
        self.published = found;
        Ok(())
    }

    /// The URI of a file: the one the editor opened it by, when it is open.
    fn uri_at(&self, path: &Path) -> String {
        let open = self.open.get(path).map(|open| open.uri.clone());
        open.unwrap_or_else(|| uri_of(path))
    }

    /// Takes in what has arrived, as far as it only tells of documents: the
    /// first message that is to be answered waits, held, for the program to be
    /// checked with what was told before it.
    fn hear(&mut self, inbox: &mut dyn Inbox) -> io::Result<()> {
        while self.held.is_none() {
            let Some(body) = inbox.arrived()? else {
                break;
            };
            match Self::told_by(&body) {
                Some((method, params)) => self.told(&method, &params),
                None => self.held = Some(body),
            }
        }
        Ok(())
    }

    /// Checks the program with what the editor has now, and publishes what is
    /// found. What has arrived of the documents is taken in first, so that many
    /// changes are one check; and when a change arrives while the program is
    /// checked, what was found is of a text that is no more: nothing is published
    /// of it, and the program is checked again, once for all that arrived.
    fn settle(&mut self, inbox: &mut dyn Inbox, out: &mut dyn Write) -> io::Result<()> {
        self.hear(inbox)?;
        while self.stale {
            self.stale = false;
            let open = self.open.iter();
            let open: BTreeMap<PathBuf, String> = open
                .map(|(path, document)| (path.clone(), document.text.clone()))
                .collect();
            let checked = self.workspace.check(self.root.as_deref(), &open);
            self.hear(inbox)?;
            match checked {
                Ok(_) if self.stale => {}
                Ok(files) => self.publish(&files, out)?,
                Err(why) => {
                    let params = vec![("type", Json::Int(1)), ("message", Json::text(&why))];
                    Self::notify(out, "window/showMessage", Json::map(params))?;
                }
            }
        }
        Ok(())
    }
}

/// What the server says it does.
fn capabilities() -> Json {
    let sync = Json::map(vec![
        ("openClose", Json::Bool(true)),
        // The whole text of a document at each change.
        ("change", Json::Int(1)),
        ("save", Json::Bool(true)),
    ]);
    let after = vec![Json::text("("), Json::text(",")];
    let help = Json::map(vec![("triggerCharacters", Json::List(after))]);
    let does = Json::map(vec![
        ("textDocumentSync", sync),
        ("codeActionProvider", Json::Bool(true)),
        ("documentFormattingProvider", Json::Bool(true)),
        ("hoverProvider", Json::Bool(true)),
        ("definitionProvider", Json::Bool(true)),
        ("referencesProvider", Json::Bool(true)),
        ("documentSymbolProvider", Json::Bool(true)),
        ("workspaceSymbolProvider", Json::Bool(true)),
        ("signatureHelpProvider", help),
    ]);
    let server = Json::map(vec![("name", Json::text("sjs"))]);
    Json::map(vec![("capabilities", does), ("serverInfo", server)])
}

/// Serves a client until it says `exit` or is gone: the messages of `inbox`
/// answered on `out`, the program checked by `workspace`. Returns whether the
/// client said `shutdown` and then `exit`, which is the clean end.
///
/// # Errors
///
/// What the client sent is no message, or it cannot be written to.
pub fn serve(
    inbox: &mut dyn Inbox,
    out: &mut dyn Write,
    workspace: &mut dyn Workspace,
) -> io::Result<bool> {
    let mut server = Server {
        workspace,
        life: Life::Waiting,
        root: None,
        open: BTreeMap::new(),
        stale: false,
        held: None,
        published: BTreeMap::new(),
    };
    loop {
        // What was held to be answered comes before what has not arrived yet.
        let Some(body) = server
            .held
            .take()
            .map_or_else(|| inbox.next(), |held| Ok(Some(held)))?
        else {
            return Ok(false);
        };
        if let Some(clean) = server.take(&body, out)? {
            return Ok(clean);
        }
        server.settle(inbox, out)?;
    }
}
