//! `sjs map` (US-150, SPEC.md §13.6): the architectural map of the program at the
//! roots, from the parser, the binder and inference, and nothing that runs.
//! `--format json` writes it to `map.json` in `--out`, `--format dot` (US-151) the
//! graphs of the dependencies and of the classes to `dependencies.dot` and
//! `classes.dot`; the other formats have their own stories. What those passes find is printed as `sjs lint` prints it, and the
//! exit code says whether any of it is an error. The map is written either way: a
//! program with a finding still has modules and dependencies to show.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use sjs_bind::{Content, Disk, ModuleGraph};
use sjs_diag::ReportDocument;

use crate::exit::Outcome;
use crate::lint::{printed, unloaded};
use crate::options::{CommandOptions, MapFormat, Options};
use crate::pipeline::InputFile;

/// Runs `sjs map` over the roots of `options`, paths printed relative to `cwd`.
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    let story = match options.specific {
        CommandOptions::Map {
            format: MapFormat::Json | MapFormat::Dot,
        } => None,
        CommandOptions::Map {
            format: MapFormat::Md,
        } => Some(("md", "US-152")),
        _ => Some(("html", "US-153")),
    };
    let json = CommandOptions::Map {
        format: MapFormat::Json,
    };
    if let Some((format, story)) = story {
        writeln!(
            stderr,
            "sjs map: --format {format} is not implemented yet (STORIES.md {story})"
        )?;
        return Ok(Outcome::Internal);
    }
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let (graph, mut diagnostics) =
        ModuleGraph::load(&Disk, &base, &options.entries).map_err(|failed| unloaded(&failed))?;
    let (links, linked) = graph.link();
    diagnostics.extend(linked.iter().cloned());
    diagnostics.extend(graph.import_cycles().iter().cloned());
    // What the parser, the binder and inference find of each module.
    let mut types = sjs_types::Types::new();
    let inferred = sjs_infer::infer_program(&graph, &links, &mut types);
    let mut files = Vec::new();
    let known: BTreeMap<&Path, _> = inferred
        .iter()
        .map(|(path, known)| (path.as_path(), known))
        .collect();
    for module in graph.modules() {
        match &module.content {
            Content::Script {
                source,
                tree,
                parsed,
            } => {
                files.push(InputFile {
                    path: module.name.clone(),
                    bytes: source.text().as_bytes().to_vec(),
                });
                diagnostics.extend(parsed.iter().cloned());
                if let Some(known) = known.get(module.path.as_path()) {
                    let (_, bound) = sjs_bind::bind(source, tree);
                    diagnostics.extend(bound.iter().cloned());
                    let inferred_findings = sjs_infer::check_expressions(
                        source,
                        tree,
                        &known.bindings,
                        &known.facts,
                        &mut types,
                    );
                    diagnostics.extend(inferred_findings.iter().cloned());
                }
            }
            Content::Invalid(found) => diagnostics.push(found.clone()),
            Content::Json => {}
        }
    }
    let map = sjs_map::map_of(&graph, &links, &options.entries);
    let out = options.out.clone().unwrap_or(base.join("map"));
    let written = if options.specific == json {
        vec![("map.json", map.to_json())]
    } else {
        vec![
            ("dependencies.dot", map.dependencies_dot()),
            ("classes.dot", map.classes_dot()),
        ]
    };
    fs::create_dir_all(&out)?;
    for (name, text) in written {
        fs::write(out.join(name), text)?;
    }
    let document = ReportDocument {
        diagnostics: diagnostics.into_iter().collect(),
        modules: Vec::new(),
        impure: Vec::new(),
    };
    let (text, errors) = printed(options, &document, &files);
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}
