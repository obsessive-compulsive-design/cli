//! `sjs docs` (US-154, US-155, SPEC.md §13.7): the reference documentation of the program
//! at the roots, from its doc comments and from inference. `--format md` writes a
//! Markdown file for each module and an `index.md` into `--out`; `--format html`
//! (US-155), the default, a page for each module and an `index.html`. An example
//! that does not compile is a finding, so the build of the documentation fails.
//! The examples that compile are run (US-147), when a runtime is found to run them
//! on, and each is told with what came of it. The program is checked as `sjs lint` checks it, the findings
//! are printed as it prints them, and the exit code says whether any is an error:
//! a comment that names a parameter the function does not have is one. The
//! documentation is written either way.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use sjs_bind::{Disk, ModuleGraph};

use crate::build::{put, From};
use crate::examples::run_examples;
use crate::exit::Outcome;
use crate::lint::{printed, unloaded};
use crate::options::{CommandOptions, DocsFormat, Options};
use crate::report::built_loaded;

/// Runs `sjs docs` over the roots of `options`, paths printed relative to `cwd`.
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    vars: &[(String, String)],
    stdout: &mut dyn Write,
) -> io::Result<Outcome> {
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let (graph, loaded) =
        ModuleGraph::load(&Disk, &base, &options.entries).map_err(|failed| unloaded(&failed))?;
    let mut found = loaded;
    found.extend(sjs_docs::example_findings(&graph));
    found.extend(crate::examples::typed_findings(
        &base,
        &options.entries,
        &graph,
    ));
    let built = built_loaded(&Disk, &base, &options.entries, false, &graph, found);
    let (links, _) = graph.link();
    let mut docs = sjs_docs::docs_of(&graph, &links, &options.entries);
    run_examples(&graph, &mut docs, vars);
    let out = options.out.clone().unwrap_or(base.join("docs"));
    let written = match options.specific {
        CommandOptions::Docs {
            format: DocsFormat::Md,
        } => docs.to_markdown(),
        // What each module exports, for its hosts: `src/index.d.ts` of
        // `src/index.js`, which is beside it when `--out` is the project.
        CommandOptions::Docs {
            format: DocsFormat::Dts,
        } => {
            let named = built.declarations.iter().map(|(module, text)| {
                let stem = module.strip_suffix(".js").unwrap_or(module);
                (format!("{stem}.d.ts"), text.clone())
            });
            named.collect()
        }
        _ => docs.to_html(),
    };
    for (name, text) in written {
        put(&out.join(name), &From::Text(&text))?;
    }
    let (text, errors) = printed(options, &built.document, &built.files);
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}
