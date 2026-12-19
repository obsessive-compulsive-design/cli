//! `sjs lint` (US-137, SPEC.md §13.3): every pass over the program at the roots, and
//! what they find on stdout: each finding with its excerpt and the count after them,
//! or with `--json` the document of `report.json` and nothing else. `--signatures`
//! appends the inferred signature of every export, a line each, by path and then by
//! name: in the JSON they are there already. `--by-code` prints one entry per code in
//! place of each finding, the code with the most findings first: what a codebase
//! that was not written for the subset is to change, and how much of it; a file
//! that nothing reaches is then checked too. `--watch` goes on, and checks again
//! whenever a file changes. Nothing is written but stdout, and the exit code says
//! whether any finding is an error.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sjs_bind::{Disk, Files, Host, LoadError, Remembered, Stamp};
use sjs_diag::{Diagnostics, ReportDocument};

use crate::exit::Outcome;
use crate::options::{CommandOptions, Options};
use crate::pipeline::InputFile;
use crate::report::{checked_again, checked_program, render_report, CheckedFile, Kept};

/// A root that cannot be read any more: the file system's failure, not a finding.
pub(crate) fn unloaded(failed: &LoadError) -> io::Error {
    let message = format!("{}: {}", failed.path.display(), failed.error);
    io::Error::new(failed.error.kind(), message)
}

/// `count` of a thing, as it is said: `1 file`, `2 files`.
fn counted(count: usize, thing: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {thing}{plural}")
}

/// The findings a code at a time: for each code, how many findings it has in how
/// many files, whether `sjs format --write` applies them, and the first of them.
/// The code with the most findings is first, and of two with as many the one that
/// sorts first.
fn by_code(diagnostics: &Diagnostics) -> String {
    let mut groups: BTreeMap<sjs_diag::Code, Vec<&sjs_diag::Diagnostic>> = BTreeMap::new();
    for found in diagnostics.iter() {
        groups.entry(found.code).or_default().push(found);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, found)| std::cmp::Reverse(found.len()));
    let mut text = String::new();
    for (code, found) in groups {
        let files: BTreeSet<&str> = found.iter().map(|found| found.path.as_str()).collect();
        // The formatter applies style findings alone, and of them those a tool may.
        let style = code.severity() == sjs_diag::Severity::Style;
        let applied = style
            && found
                .iter()
                .any(|found| found.replacement.is_some() && !found.is_hand_edit());
        let by_tool = if applied {
            ", applied by `sjs format --write`"
        } else {
            ""
        };
        let _ = writeln!(
            text,
            "{} {}: {} in {}{by_tool}",
            code.as_str(),
            code.name(),
            counted(found.len(), "finding"),
            counted(files.len(), "file"),
        );
        for first in found.iter().take(1) {
            let at = first.span.start;
            let _ = writeln!(
                text,
                "    first: {}:{}:{}: {}",
                first.path, at.line, at.column, first.message
            );
        }
        text.push('\n');
    }
    text
}

/// What a run prints of its report, as `options` ask, and whether any finding is an
/// error.
pub(crate) fn printed(
    options: &Options,
    document: &ReportDocument,
    files: &[InputFile],
) -> (String, bool) {
    let mut diagnostics = Diagnostics::new();
    diagnostics.extend(document.diagnostics.iter().cloned());
    let (listed, grouped) = match options.specific {
        CommandOptions::Lint {
            signatures,
            by_code,
            ..
        } => (signatures, by_code),
        _ => (false, false),
    };
    let mut text = if options.json {
        document.to_json()
    } else if grouped {
        // Each code once, and then the count, as a quiet run has it.
        let codes = (!options.quiet).then(|| by_code(&diagnostics));
        codes.unwrap_or_default() + &render_report(files, &diagnostics, true)
    } else {
        render_report(files, &diagnostics, options.quiet)
    };
    if listed && !options.json {
        let mut lines = Vec::new();
        for module in &document.modules {
            for export in &module.exports {
                lines.push((&module.path, &export.name, &export.signature));
            }
        }
        lines.sort();
        for (path, _, signature) in lines {
            writeln!(text, "{path}: {signature}").ok();
        }
    }
    (text, diagnostics.has_errors())
}

/// The roots of a run: the entries, and the tests `sjs test` would run, so that
/// what is wrong in a test is found before it is run.
fn roots_of(options: &Options) -> Vec<PathBuf> {
    let roots = options.entries.iter().chain(&options.test_files);
    roots.cloned().collect()
}

/// Runs `sjs lint` over the roots of `options`, paths printed relative to `cwd`.
/// With `--watch` it goes on until `input` ends ([`watch`]).
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
) -> io::Result<Outcome> {
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let roots = roots_of(options);
    let grouped = matches!(options.specific, CommandOptions::Lint { by_code: true, .. });
    if matches!(options.specific, CommandOptions::Lint { watch: true, .. }) {
        return watch(options, &base, &roots, input, stdout);
    }
    let check = |roots: &[PathBuf]| {
        checked_program(&Disk, &base, roots, false).map_err(|failed| unloaded(&failed))
    };
    let checked = check(&roots).and_then(|(document, files)| {
        // A code at a time is asked of a codebase as it is: a file that nothing
        // reaches is said to be so, and is checked all the same, as a root of
        // its own.
        let is_apart = |found: &&sjs_diag::Diagnostic| found.code == sjs_diag::Code::E207;
        let apart = document.diagnostics.iter().filter(is_apart);
        let apart: Vec<_> = apart.cloned().collect();
        if !grouped || options.json || apart.is_empty() {
            return Ok((document, files));
        }
        let more = apart.iter().map(|found| base.join(&found.path));
        let all: Vec<PathBuf> = roots.iter().cloned().chain(more).collect();
        check(&all).map(|(mut document, files)| {
            document.diagnostics.extend(apart);
            (document, files)
        })
    });
    let (document, files) = checked?;
    let (text, errors) = printed(options, &document, &files);
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}

/// How often the files of a watched program are looked at.
const LOOK: Duration = Duration::from_millis(100);

/// Every file beneath `dir`, through the directories beneath it, each directory once.
fn beneath(dir: &Path, seen: &mut BTreeSet<PathBuf>, found: &mut Vec<PathBuf>) {
    let place = Disk.canonical(dir).unwrap_or(dir.to_path_buf());
    if !seen.insert(place) {
        return;
    }
    for name in Disk.names(dir).into_iter().flatten() {
        let path = dir.join(name);
        if Disk.is_file(&path) {
            found.push(path);
        } else {
            beneath(&path, seen, found);
        }
    }
}

/// What tells that a program is to be checked again: the stamp of each of its
/// files, and of every file beneath `src`, where a file more is a file of it or
/// one that nothing reaches.
fn stamps(base: &Path, files: &[CheckedFile]) -> BTreeMap<PathBuf, Option<Stamp>> {
    let mut paths: Vec<PathBuf> = files.iter().map(|(_, path, _)| path.clone()).collect();
    beneath(&base.join("src"), &mut BTreeSet::new(), &mut paths);
    paths
        .into_iter()
        .map(|path| {
            let stamp = Disk.stamp(&path);
            (path, stamp)
        })
        .collect()
}

/// `sjs lint --watch` (SPEC.md §11.1): checks the program, prints what is found, and
/// checks it again whenever a file of it, or beneath `src`, is another, going on
/// from the check before: a file that is as it was is not read, parsed or inferred
/// again. It ends when `input` does (the end of standard input, or the terminal's
/// end-of-file key), with what the last check found.
fn watch(
    options: &Options,
    base: &Path,
    roots: &[PathBuf],
    mut input: Box<dyn Read + Send>,
    stdout: &mut dyn Write,
) -> io::Result<Outcome> {
    let ended = Arc::new(AtomicBool::new(false));
    let end = Arc::clone(&ended);
    std::thread::spawn(move || {
        let mut heard = [0; 64];
        while input.read(&mut heard).is_ok_and(|count| count > 0) {}
        end.store(true, Ordering::Relaxed);
    });
    let mut kept = Kept::default();
    let read = RefCell::new(Files::default());
    // What was found before stands apart from what is found now, by a line.
    let mut apart = "";
    loop {
        let host = Remembered::new(&Disk, &read);
        let checked = checked_again(&host, base, roots, &mut kept);
        let (found, files) = checked.map_err(|failed| unloaded(&failed))?;
        // A file that is no text has no line to show.
        let texts = files.iter().map(|(name, _, text)| InputFile {
            path: name.clone(),
            bytes: text.clone().unwrap_or_default().into_bytes(),
        });
        let texts: Vec<InputFile> = texts.collect();
        let text = format!("{apart}{}", render_report(&texts, &found, options.quiet));
        apart = "\n";
        stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush())?;
        let checked = stamps(base, &files);
        while stamps(base, &files) == checked {
            if ended.load(Ordering::Relaxed) {
                let errors = found.has_errors();
                return Ok(Outcome::Checked { errors });
            }
            std::thread::sleep(LOOK);
        }
    }
}
