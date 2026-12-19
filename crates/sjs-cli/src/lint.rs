//! `sjs lint` (US-137, SPEC.md §13.3): every pass over the program at the roots, and
//! what they find on stdout: each finding with its excerpt and the count after them,
//! or with `--json` the document of `report.json` and nothing else. `--signatures`
//! appends the inferred signature of every export, a line each, by path and then by
//! name: in the JSON they are there already. `--by-code` prints one entry per code in
//! place of each finding, the code with the most findings first: what a codebase
//! that was not written for the subset is to change, and how much of it. Nothing is
//! written but stdout, and the exit code says whether any finding is an error.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use sjs_bind::{Disk, LoadError};
use sjs_diag::{Diagnostics, ReportDocument};

use crate::exit::Outcome;
use crate::options::{CommandOptions, Options};
use crate::pipeline::InputFile;
use crate::report::{checked_program, render_report};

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

/// Runs `sjs lint` over the roots of `options`, paths printed relative to `cwd`.
pub(crate) fn run(options: &Options, cwd: &Path, stdout: &mut dyn Write) -> io::Result<Outcome> {
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let (document, files) = checked_program(&Disk, &base, &options.entries, false)
        .map_err(|failed| unloaded(&failed))?;
    let (text, errors) = printed(options, &document, &files);
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}
