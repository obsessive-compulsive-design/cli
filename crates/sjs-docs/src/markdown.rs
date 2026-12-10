//! The documentation as Markdown (`sjs docs --format md`): a file for each module
//! and an index, to be committed and read where the repository is browsed. The
//! files are named as those of the map are, by the path of the module. Prose is
//! written as the comment has it: a doc comment is Markdown already.

use crate::model::{Docs, Entry, ModulePage, Status};
use sjs_lint::resolve;
use sjs_map::{page_depth, page_file, page_link};
use std::collections::BTreeSet;

/// Code within a fence that nothing in the code ends: one backtick longer than
/// the longest run of them in it, and three at the least.
fn fenced(language: &str, code: &str) -> String {
    let runs = code.split(|character| character != '`');
    let longest = runs.map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{}\n{fence}\n", code.trim_end())
}

/// A paragraph, or nothing when there is nothing to say.
fn paragraph(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("\n{text}\n")
}

/// A titled list of names with their prose, or nothing when there are none.
fn pairs(title: &str, list: &[(String, String)]) -> String {
    if list.is_empty() {
        return String::new();
    }
    let item = |(name, prose): &(String, String)| format!("- `{name}`: {prose}\n");
    let items: String = list.iter().map(item).collect();
    format!("\n**{title}**\n\n{items}")
}

/// A list of links to modules, or that there are none.
fn linked(paths: &[String], depth: usize) -> String {
    if paths.is_empty() {
        return String::from("None.\n");
    }
    let items = paths
        .iter()
        .map(|path| format!("- {}\n", page_link(path, depth)));
    items.collect()
}

impl Docs {
    /// What `@see` names from the module at `from`, as a link to its module when
    /// the documentation has it.
    fn see(&self, from: &str, target: &str, depth: usize) -> String {
        let specifier = target.split('#').next().unwrap_or(target);
        let path = resolve(from, specifier);
        let known = self.modules.iter().any(|module| module.path == path);
        if !known {
            return format!("- `{target}`\n");
        }
        let link = page_link(&path, depth);
        let file = link.rsplit_once("](").map_or("", |(_, file)| file);
        format!("- [`{target}`]({file}\n")
    }

    /// A declaration: its signature, what its comment says and its examples.
    fn entry(&self, module: &ModulePage, entry: &Entry, depth: usize) -> String {
        let mut out = vec![format!("\n### `{}`\n", entry.name)];
        if !entry.signature.is_empty() {
            out.push(format!("\n{}", fenced("text", &entry.signature)));
        }
        if let Some(why) = &entry.deprecated {
            out.push(format!("\n> **Deprecated.** {why}\n"));
        }
        out.push(paragraph(&entry.summary));
        out.push(paragraph(&entry.description));
        out.push(pairs("Parameters", &entry.params));
        if let Some(returns) = &entry.returns {
            out.push(format!("\n**Returns** {returns}\n"));
        }
        out.push(pairs("Throws", &entry.throws));
        out.push(pairs("Fields", &entry.fields));
        if !entry.see.is_empty() {
            let see = entry.see.iter();
            let items: String = see.map(|to| self.see(&module.path, to, depth)).collect();
            out.push(format!("\n**See**\n\n{items}"));
        }
        if let Some(since) = &entry.since {
            out.push(format!("\n**Since** {since}\n"));
        }
        for example in &entry.examples {
            let (status, failure) = match &example.status {
                Status::NotRun => ("not run", String::new()),
                Status::Passed => ("passed", String::new()),
                Status::Failed(said) => ("failed", format!("\n{}", fenced("text", said))),
            };
            out.push(format!(
                "\n**Example** ({status})\n\n{}{failure}",
                fenced("js", &example.code)
            ));
        }
        out.concat()
    }

    /// The file of a module: its comment, its exports, what it imports and what
    /// imports it, and what it documents but does not export, folded away.
    fn page(&self, module: &ModulePage) -> String {
        let depth = page_depth(&module.path);
        let mut out = vec![format!(
            "# {}\n\n[Index]({}index.md). Depth {}.\n{}{}\n## Exports\n",
            module.path,
            "../".repeat(depth),
            module.depth,
            paragraph(&module.summary),
            paragraph(&module.description)
        )];
        if module.exports.is_empty() {
            out.push(String::from("\nNone.\n"));
        }
        for entry in &module.exports {
            out.push(self.entry(module, entry, depth));
        }
        out.push(format!(
            "\n## Imports\n\n{}\n## Imported by\n\n{}",
            linked(&module.imports, depth),
            linked(&module.importers, depth)
        ));
        if !module.internal.is_empty() {
            out.push(String::from("\n<details>\n<summary>Internal</summary>\n"));
            for entry in &module.internal {
                out.push(self.entry(module, entry, depth));
            }
            out.push(String::from("\n</details>\n"));
        }
        out.concat()
    }

    /// The documentation as Markdown: each file by its name, `/` between its
    /// directories, with its text. The first is the index, with the modules by
    /// depth and the summary of every export; the others are the modules, by path.
    #[must_use]
    pub fn to_markdown(&self) -> Vec<(String, String)> {
        let mut index = vec![String::from("# Documentation\n")];
        let depths: BTreeSet<usize> = self.modules.iter().map(|module| module.depth).collect();
        for depth in depths {
            index.push(format!("\n## Depth {depth}\n"));
            for module in self.modules.iter().filter(|module| module.depth == depth) {
                index.push(format!(
                    "\n### {}\n{}",
                    page_link(&module.path, 0),
                    paragraph(&module.summary)
                ));
                let line = |entry: &Entry| {
                    let marked = entry.deprecated.as_ref().map_or("", |_| " (deprecated)");
                    let summary = &entry.summary;
                    let colon = if summary.is_empty() { "" } else { ": " };
                    format!("- `{}`{marked}{colon}{summary}\n", entry.name)
                };
                let lines: String = module.exports.iter().map(line).collect();
                if !lines.is_empty() {
                    index.push(format!("\n{lines}"));
                }
            }
        }
        let mut files = vec![(String::from("index.md"), index.concat())];
        for module in &self.modules {
            files.push((page_file(&module.path), self.page(module)));
        }
        files
    }
}
