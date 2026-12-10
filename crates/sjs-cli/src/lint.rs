//! `sjs lint` (US-137, SPEC.md §13.3): every pass over the program at the roots, and
//! what they find on stdout: each finding with its excerpt and the count after them,
//! or with `--json` the document of `report.json` and nothing else. `--signatures`
//! appends the inferred signature of every export, a line each, by path and then by
//! name: in the JSON they are there already. Nothing is written but stdout, and the
//! exit code says whether any finding is an error.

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

/// What a run prints of its report, as `options` ask, and whether any finding is an
/// error.
pub(crate) fn printed(
    options: &Options,
    document: &ReportDocument,
    files: &[InputFile],
) -> (String, bool) {
    let mut diagnostics = Diagnostics::new();
    diagnostics.extend(document.diagnostics.iter().cloned());
    let mut text = if options.json {
        document.to_json()
    } else {
        render_report(files, &diagnostics, options.quiet)
    };
    let listed = options.specific == CommandOptions::Lint { signatures: true };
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
