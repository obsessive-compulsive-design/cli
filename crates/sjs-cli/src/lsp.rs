//! `sjs lsp` (US-162, SPEC.md §13.9): the language server on stdin and stdout.
//!
//! The protocol is `sjs-lsp`'s; what is served is the program as `sjs lint` checks
//! it, every pass, with each document the editor holds open as the editor has it
//! and every other file as it is on disk. The program is the default root
//! (`src/index.js` under the root the editor names, or under the working
//! directory) when there is one, and each open document: a file is checked while
//! it is open, whatever reaches it. Each check goes on from the one before
//! (US-161): a file that is as it was is not parsed, linked or inferred again.
//! Nothing is written but the answers.

use crate::exit::Outcome;
use crate::report::{checked_again, Kept};
use sjs_bind::{Disk, Host, LoadError};
use sjs_lsp::{serve, Checked, Inbox, Piped, Workspace};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The disk, with the documents the editor holds open as the editor has them.
struct Editor<'a> {
    open: &'a BTreeMap<PathBuf, String>,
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
}

impl Program {
    /// The program under `cwd`, unless the editor names another root.
    #[must_use]
    pub fn new(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            kept: Kept::default(),
        }
    }
}

impl Workspace for Program {
    fn check(
        &mut self,
        root: Option<&Path>,
        open: &BTreeMap<PathBuf, String>,
    ) -> Result<Vec<Checked>, String> {
        let base = root.unwrap_or(&self.cwd);
        let base = Disk.canonical(base).unwrap_or(base.to_path_buf());
        // The editor's documents by where they are, as the disk has it.
        let placed = open.iter().map(|(path, text)| {
            let path = Disk.canonical(path).unwrap_or(path.clone());
            (path, text.clone())
        });
        let open: BTreeMap<PathBuf, String> = placed.collect();
        let host = Editor { open: &open };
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
                    path: named.map_or(base.join(&finding.path), |(_, path, _)| path.clone()),
                    text: named.and_then(|(.., text)| text.clone()),
                    findings: Vec::new(),
                });
            file.findings.push(finding.clone());
        }
        Ok(by_file.into_values().collect())
    }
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
