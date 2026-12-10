//! The map as Markdown (`sjs map --format md`): a file for each module, with a
//! table of its exports and the lists of what it imports and of what imports it,
//! and an index of them all by depth. A file is named by the path of its module,
//! directories and all, so two modules never share one and a run after a change
//! rewrites the same files.

use crate::model::Map;
use std::collections::BTreeSet;

/// The name of the index among the files.
const INDEX: &str = "index.md";

/// Text as Markdown shows it: a character that would mean something to Markdown,
/// as `|` ends the cell of a table, is escaped.
fn shown(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if "\\`*_{}[]<>|#~".contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

/// The names in the path of a module that name something: nothing that would lead
/// out of where the files are written.
fn names(path: &str) -> Vec<&str> {
    let names = path.split('/');
    names
        .filter(|name| !["", ".", ".."].contains(name))
        .collect()
}

/// The file of a module among the files: its path, and `.md`.
#[must_use]
pub fn file_of(path: &str) -> String {
    format!("{}.md", names(path).join("/"))
}

/// How many directories down the file of a module is among the files.
#[must_use]
pub fn depth_of(path: &str) -> usize {
    names(path).len().saturating_sub(1)
}

/// A name of a path as a link holds it: every byte but a letter, a digit and
/// `-._~` as `%` and its two hexadecimal digits.
fn encoded(name: &str) -> String {
    let byte = |byte: u8| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            String::from(char::from(byte))
        } else {
            format!("%{byte:02X}")
        }
    };
    name.bytes().map(byte).collect()
}

/// Where the file of the module at `to` is from a file `depth` directories down,
/// as a link holds it: without what the file ends in, `.md` or another.
#[must_use]
pub fn href(to: &str, depth: usize) -> String {
    let parts: Vec<String> = names(to).into_iter().map(encoded).collect();
    format!("{}{}", "../".repeat(depth), parts.join("/"))
}

/// A link to the file of the module at `to`, from a file `depth` directories down.
#[must_use]
pub fn link(to: &str, depth: usize) -> String {
    format!("[{}]({}.md)", shown(to), href(to, depth))
}

/// A list of links, or that there are none.
fn listed(paths: &[&String], depth: usize) -> String {
    if paths.is_empty() {
        return String::from("None.\n");
    }
    let items = paths
        .iter()
        .map(|path| format!("- {}\n", link(path, depth)));
    items.collect()
}

impl Map {
    /// The map as Markdown: each file by its name, `/` between its directories,
    /// with its text. The first is the index, the others are the modules by path.
    #[must_use]
    pub fn to_markdown(&self) -> Vec<(String, String)> {
        let mut index = vec![String::from("# Modules\n")];
        let depths: BTreeSet<usize> = self.dependencies.iter().map(|m| m.depth).collect();
        for depth in depths {
            let here = self.dependencies.iter().filter(|m| m.depth == depth);
            let paths: Vec<&String> = here.map(|module| &module.path).collect();
            index.push(format!("\n## Depth {depth}\n\n{}", listed(&paths, 0)));
        }
        let mut files = vec![(String::from(INDEX), index.concat())];
        for (module, wired) in self.modules.iter().zip(&self.dependencies) {
            let depth = depth_of(&module.path);
            let effects = if module.pure {
                "Pure: it only declares."
            } else {
                "It has top-level effects."
            };
            let mut text = vec![format!(
                "# {}\n\n[All modules]({}{INDEX}). Depth {}. {effects}\n",
                shown(&module.path),
                "../".repeat(depth),
                wired.depth
            )];
            if !module.globals.is_empty() {
                let globals: Vec<String> = module.globals.iter().map(|g| shown(g)).collect();
                text.push(format!("\nGlobals: {}.\n", globals.join(", ")));
            }
            text.push(String::from(if module.exports.is_empty() {
                "\n## Exports\n\nNone.\n"
            } else {
                "\n## Exports\n\n| Name | Signature |\n| --- | --- |\n"
            }));
            for export in &module.exports {
                let (name, signature) = (shown(&export.name), shown(&export.signature));
                text.push(format!("| {name} | {signature} |\n"));
            }
            let imports: Vec<&String> = wired.imports.iter().collect();
            let others = self.dependencies.iter();
            let importers: Vec<&String> = others
                .filter(|other| other.imports.contains(&module.path))
                .map(|other| &other.path)
                .collect();
            text.push(format!(
                "\n## Imports\n\n{}\n## Imported by\n\n{}",
                listed(&imports, depth),
                listed(&importers, depth)
            ));
            files.push((file_of(&module.path), text.concat()));
        }
        files
    }
}
