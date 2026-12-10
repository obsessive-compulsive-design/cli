//! `sjs docs` (US-154, SPEC.md §13.7): the reference documentation of the program
//! at the roots, from its doc comments and from inference. `--format md` writes a
//! Markdown file for each module and an `index.md` into `--out`; `--format html`
//! has its own story. The program is checked as `sjs lint` checks it, the findings
//! are printed as it prints them, and the exit code says whether any is an error:
//! a comment that names a parameter the function does not have is one. The
//! documentation is written either way.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use sjs_bind::{Disk, ModuleGraph};

use crate::build::{put, From};
use crate::exit::Outcome;
use crate::lint::{printed, unloaded};
use crate::options::{CommandOptions, DocsFormat, Options};
use crate::report::built_loaded;

/// Runs `sjs docs` over the roots of `options`, paths printed relative to `cwd`.
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    let markdown = CommandOptions::Docs {
        format: DocsFormat::Md,
    };
    if options.specific != markdown {
        writeln!(
            stderr,
            "sjs docs: --format html is not implemented yet (STORIES.md US-155)"
        )?;
        return Ok(Outcome::Internal);
    }
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let (graph, loaded) =
        ModuleGraph::load(&Disk, &base, &options.entries).map_err(|failed| unloaded(&failed))?;
    let built = built_loaded(&Disk, &base, &options.entries, false, &graph, loaded);
    let (links, _) = graph.link();
    let docs = sjs_docs::docs_of(&graph, &links, &options.entries);
    let out = options.out.clone().unwrap_or(base.join("docs"));
    for (name, text) in docs.to_markdown() {
        put(&out.join(name), &From::Text(&text))?;
    }
    let (text, errors) = printed(options, &built.document, &built.files);
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}
