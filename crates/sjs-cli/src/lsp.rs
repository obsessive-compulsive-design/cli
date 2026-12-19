//! `sjs lsp` (US-162, SPEC.md §13.9): the language server on stdin and stdout.
//!
//! The protocol is `sjs-lsp`'s; what is served is the program as `sjs lint` checks
//! it, every pass, with each document the editor holds open as the editor has it
//! and every other file as it is on disk. The program is the default root
//! (`src/index.js` under the root the editor names, or under the working
//! directory) when there is one, and each open document: a file is checked while
//! it is open, whatever reaches it. Each check goes on from the one before
//! (US-161): a file that is as it was is not parsed, linked or inferred again.
//! A document is formatted as `sjs format` lays it out, as one edit the editor
//! applies. Nothing is written but the answers.

use crate::exit::Outcome;
use crate::navigate;
use crate::report::{checked_again, script_of, Kept, Known};
use sjs_bind::{Bound, DeclKind};
use sjs_bind::{Disk, Files, Host, LoadError, Remembered, Stamp};
use sjs_diag::Span;
use sjs_lint::{documentation, Doc};
use sjs_lsp::text::position;
use sjs_lsp::{serve, Checked, Hover, Inbox, Location, Piped, Signature, Symbol, Workspace};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The disk, with the documents the editor holds open as the editor has them.
pub(crate) struct Editor<'a> {
    pub(crate) open: &'a BTreeMap<PathBuf, String>,
}

impl Host for Editor<'_> {
    fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        // A document that is not saved yet is where the editor says it is.
        let unsaved = self.open.get_key_value(path).map(|(path, _)| path.clone());
        Disk.canonical(path).or_else(|error| unsaved.ok_or(error))
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let open = self.open.get(path);
        open.map_or_else(|| Disk.read(path), |text| Ok(text.as_bytes().to_vec()))
    }

    fn names(&self, dir: &Path) -> io::Result<Vec<OsString>> {
        Disk.names(dir)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.open.contains_key(path) || Disk.is_file(path)
    }

    fn stamp(&self, path: &Path) -> Option<Stamp> {
        // A document the editor holds is as the editor has it, whatever the disk
        // says of its file.
        let on_disk = !self.open.contains_key(path);
        on_disk.then(|| Disk.stamp(path)).flatten()
    }
}

/// Why a program cannot be checked: a root of it cannot be read.
fn unloaded(failed: &LoadError) -> String {
    crate::lint::unloaded(failed).to_string()
}

/// The program an editor works on, checked again and again.
pub struct Program {
    /// Where the program is when the editor names no root.
    cwd: PathBuf,
    kept: Kept,
    names: Names,
    /// The files of the program as they were last read from the disk.
    files: RefCell<Files>,
}

/// How the editor names the files of the program. The program is checked by
/// where its files are on disk, links followed, and the editor may have reached
/// them by a link: what it is told of a file names the file as the editor does.
#[derive(Default)]
struct Names {
    /// Each open document: where it is, and the path the editor opened it by.
    open: BTreeMap<PathBuf, PathBuf>,
    /// The root of the program: where it is, and as it was named.
    root: (PathBuf, PathBuf),
}

impl Names {
    /// A file as the editor names it: by the path it opened it by, or else under
    /// the root as the root was named; as it is, for a file that is under neither.
    fn of(&self, path: &Path) -> PathBuf {
        let (base, named) = &self.root;
        let under = path.strip_prefix(base).ok().map(|rest| named.join(rest));
        let open = self.open.get(path).cloned();
        open.or(under).unwrap_or(path.to_path_buf())
    }
}

impl Program {
    /// The program under `cwd`, unless the editor names another root.
    #[must_use]
    pub fn new(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            kept: Kept::default(),
            names: Names::default(),
            files: RefCell::default(),
        }
    }
}

impl Workspace for Program {
    fn check(
        &mut self,
        root: Option<&Path>,
        open: &BTreeMap<PathBuf, String>,
    ) -> Result<Vec<Checked>, String> {
        let given = root.unwrap_or(&self.cwd);
        let base = Disk.canonical(given).unwrap_or(given.to_path_buf());
        // The editor's documents by where they are, as the disk has it.
        let placed = open.iter().map(|(path, text)| {
            let placed = Disk.canonical(path).unwrap_or(path.clone());
            ((placed.clone(), path.clone()), (placed, text.clone()))
        });
        let (opened, open): (BTreeMap<PathBuf, PathBuf>, BTreeMap<PathBuf, String>) =
            placed.unzip();
        self.names = Names {
            open: opened,
            root: (base.clone(), given.to_path_buf()),
        };
        let editor = &self.names;
        let documents = Editor { open: &open };
        // A file that is as it was on the disk is not read again.
        let host = Remembered::new(&documents, &self.files);
        let index = base.join("src").join("index.js");
        let mut roots: Vec<PathBuf> = Vec::new();
        roots.extend(Some(index).filter(|index| host.is_file(index)));
        let scripts = open
            .keys()
            .filter(|path| path.extension().is_some_and(|kind| kind == "js"));
        roots.extend(scripts.cloned());
        if roots.is_empty() {
            return Ok(Vec::new());
        }
        let checked = checked_again(&host, &base, &roots, &mut self.kept);
        let (found, files) = checked.map_err(|failed| unloaded(&failed))?;
        let mut by_file: BTreeMap<String, Checked> = BTreeMap::new();
        for finding in found.iter() {
            let named = files.iter().find(|(name, ..)| *name == finding.path);
            let file = by_file
                .entry(finding.path.clone())
                .or_insert_with(|| Checked {
                    name: finding.path.clone(),
                    path: editor
                        .of(&named.map_or(base.join(&finding.path), |(_, path, _)| path.clone())),
                    text: named.and_then(|(.., text)| text.clone()),
                    findings: Vec::new(),
                });
            file.findings.push(finding.clone());
        }
        Ok(by_file.into_values().collect())
    }

    fn hover(&mut self, path: &Path, at: usize) -> Option<Hover> {
        let path = Disk.canonical(path).unwrap_or(path.to_path_buf());
        let (known, types) = self.kept.known(&path)?;
        let (bindings, facts) = (&known.inferred.bindings, &known.inferred.facts);
        let file = (known.source, known.tree, bindings);
        let elsewhere = |declaration: usize| named_elsewhere(&known, declaration);
        let found = sjs_infer::hover_at(file, facts, types, at, &elsewhere)?;
        let doc = found
            .declaration
            .and_then(|declaration| doc_of(&known, declaration));
        Some(Hover {
            span: (found.span.byte_start, found.span.byte_end),
            notation: found.notation,
            summary: doc.map(|doc| doc.summary).unwrap_or_default(),
        })
    }

    fn signature(&mut self, path: &Path, at: usize) -> Option<Signature> {
        let path = Disk.canonical(path).unwrap_or(path.to_path_buf());
        let (known, types) = self.kept.known(&path)?;
        let (bindings, facts) = (&known.inferred.bindings, &known.inferred.facts);
        let file = (known.source, known.tree, bindings);
        let elsewhere = |declaration: usize| named_elsewhere(&known, declaration);
        let found = sjs_infer::call_at(file, facts, types, at, &elsewhere)?;
        let doc = found
            .declaration
            .and_then(|declaration| doc_of(&known, declaration));
        // What the comment says of each parameter: `@param name prose`.
        let said = |parameter: &str| -> String {
            let name = parameter.trim_start_matches("...");
            let name = name.split(['?', ':']).next().unwrap_or_default();
            let tags = doc.iter().flat_map(|doc| doc.tagged("param"));
            let mut prose = tags.filter_map(|tag| {
                // A parameter that is only named is said nothing of.
                let said = tag.text.split_once(char::is_whitespace);
                let (named, prose) = said.unwrap_or((tag.text.as_str(), ""));
                (named == name).then(|| prose.trim().to_owned())
            });
            prose.next().unwrap_or_default()
        };
        let parameters = found.parameters.iter();
        let parameters = parameters.map(|parameter| (parameter.clone(), said(parameter)));
        Some(Signature {
            label: found.label,
            parameters: parameters.collect(),
            active: found.active,
            summary: doc
                .as_ref()
                .map(|doc| doc.summary.clone())
                .unwrap_or_default(),
        })
    }

    fn definition(&mut self, path: &Path, at: usize) -> Vec<Location> {
        let path = Disk.canonical(path).unwrap_or(path.to_path_buf());
        let wide = self.kept.wide();
        let found = wide.map(|(graph, links)| navigate::definition(graph, links, &path, at));
        let found = found.unwrap_or_default();
        found.iter().map(|place| self.located(place)).collect()
    }

    fn references(&mut self, path: &Path, at: usize, declaring: bool) -> Vec<Location> {
        let path = Disk.canonical(path).unwrap_or(path.to_path_buf());
        let wide = self.kept.wide();
        let found =
            wide.map(|(graph, links)| navigate::references(graph, links, (&path, at), declaring));
        let found = found.unwrap_or_default();
        found.iter().map(|place| self.located(place)).collect()
    }

    fn symbols(&mut self, path: &Path) -> Vec<Symbol> {
        let path = Disk.canonical(path).unwrap_or(path.to_path_buf());
        let wide = self.kept.wide();
        let found = wide.map(|(graph, links)| navigate::document_symbols(graph, links, &path));
        let found = found.unwrap_or_default();
        found
            .into_iter()
            .map(|symbol| self.symbol(symbol))
            .collect()
    }

    fn program_symbols(&mut self, query: &str) -> Vec<Symbol> {
        let wide = self.kept.wide();
        let found = wide.map(|(graph, links)| navigate::workspace_symbols(graph, links, query));
        let found = found.unwrap_or_default();
        found
            .into_iter()
            .map(|symbol| self.symbol(symbol))
            .collect()
    }

    fn layout(&mut self, path: &Path, text: &str) -> Option<String> {
        // What `sjs format` lays out: a script the parser has no E000 or E001 for.
        let script = path.extension().is_some_and(|kind| kind == "js");
        let name = path.to_string_lossy();
        let laid = script.then(|| crate::format::canonical_of(&name, text.as_bytes().to_vec()));
        laid.and_then(Result::ok).map(|(_, canonical)| canonical)
    }
}

impl Program {
    /// A stretch of a file of the program as the protocol counts it: lines and
    /// characters, by the text of the file when it is one.
    fn located(&self, (path, (from, to)): &navigate::Place) -> Location {
        let wide = self.kept.wide();
        let module = wide.and_then(|(graph, _)| graph.get(path));
        let text = module.and_then(script_of).map(|(source, _)| source.text());
        let text = text.unwrap_or_default();
        Location {
            path: self.names.of(path),
            range: (position(text, *from), position(text, *to)),
        }
    }

    fn symbol(&self, symbol: navigate::Symbol) -> Symbol {
        Symbol {
            at: self.located(&symbol.place),
            name: symbol.name,
            kind: symbol.kind,
            container: symbol.container,
        }
    }
}

/// Where a declaration of a module is declared: in the module, or for an import
/// in the module it is imported from.
fn home_of(known: &Known<'_>, declaration: usize) -> Option<(PathBuf, Span)> {
    let declared = known.inferred.bindings.declarations.get(declaration);
    declared.and_then(|declared| {
        if declared.kind == DeclKind::Import {
            let bound = known.links.import(&known.module.path, &declared.name);
            bound.and_then(|bound| match bound {
                Bound::Declaration { module, span } => Some((module, span)),
                Bound::Namespace(_) | Bound::Json(_) => None,
            })
        } else {
            Some((known.module.path.clone(), declared.span))
        }
    })
}

/// The names of the parameters of a function a module imports, as the module
/// that declares it names them.
fn named_elsewhere(known: &Known<'_>, declaration: usize) -> Option<Vec<String>> {
    let home = home_of(known, declaration);
    let found = home.and_then(|(path, span)| known.program.get(&path).map(|home| (home, span)));
    found.and_then(|(home, span)| {
        let declarations = &home.bindings.declarations;
        let at = declarations
            .iter()
            .position(|declared| declared.span == span);
        let parameters = at.and_then(|at| home.facts.parameters.get(&at));
        parameters.map(|parameters| {
            let names = parameters.iter();
            names
                .map(|parameter| {
                    parameter
                        .map_or("options", |at| declarations[at].name.as_str())
                        .to_owned()
                })
                .collect()
        })
    })
}

/// The doc comment of a declaration of a module, read where it is declared.
fn doc_of(known: &Known<'_>, declaration: usize) -> Option<Doc> {
    let read = home_of(known, declaration).and_then(|(path, span)| {
        let script = known.graph.get(&path).and_then(script_of);
        script.map(|(source, tree)| {
            let name = source.slice(&span).unwrap_or_default().to_owned();
            (name, documentation(source, tree))
        })
    });
    read.and_then(|(name, documentation)| {
        let mut documented = documentation.declared.into_iter();
        let found = documented.find(|documented| documented.name == name);
        found.map(|documented| documented.doc)
    })
}

/// Serves the messages of `inbox` on `stdout`, for the program under `cwd`.
/// Returns whether the client ended the session as the protocol has it.
///
/// # Errors
///
/// What the client sent is no message, or `stdout` cannot be written.
pub fn serve_program(
    cwd: &Path,
    inbox: &mut dyn Inbox,
    stdout: &mut dyn Write,
) -> io::Result<bool> {
    serve(inbox, stdout, &mut Program::new(cwd))
}

/// Runs `sjs lsp`: the client is on `input` and `stdout`.
pub(crate) fn run(
    cwd: &Path,
    input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    if serve_program(cwd, &mut Piped::new(input), stdout)? {
        return Ok(Outcome::Clean);
    }
    writeln!(
        stderr,
        "sjs lsp: the client left without `shutdown` and `exit`"
    )?;
    Ok(Outcome::Internal)
}

#[cfg(test)]
mod tests {
    use super::unloaded;
    use sjs_bind::LoadError;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn a_root_that_cannot_be_read_is_said_with_its_path() {
        let failed = LoadError {
            path: PathBuf::from("/work/src/index.js"),
            error: io::Error::new(io::ErrorKind::PermissionDenied, "denied"),
        };
        assert_eq!(unloaded(&failed), "/work/src/index.js: denied");
    }
}
