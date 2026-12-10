//! The documentation as a site (`sjs docs --format html`): a page for each module
//! and an index, each one file that needs no other, its style within it. The
//! index has a search box over the names and the summaries of the exports: the
//! box is its script's, and the page without the script lists everything all the
//! same. The pages are named as those of the Markdown are, by the path of the
//! module.

use crate::model::{Docs, Entry, ModulePage, Status};
use sjs_lint::resolve;
use sjs_map::{html_escaped as escaped, page_depth, page_file, page_href};
use std::collections::BTreeSet;

/// The style of every page.
const STYLE: &str = include_str!("site.css");

/// The script of the index: the search box.
const SCRIPT: &str = include_str!("site.js");

/// Prose as HTML holds it: escaped, and what stands between two backticks as code.
fn prose(text: &str) -> String {
    let mut out = String::new();
    for (nth, part) in text.split('`').enumerate() {
        let part = escaped(part);
        if nth % 2 == 1 {
            out.push_str(&["<code>", part.as_str(), "</code>"].concat());
        } else {
            out.push_str(&part);
        }
    }
    out
}

/// A paragraph, or nothing when there is nothing to say.
fn paragraph(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("<p>{}</p>\n", prose(text))
}

/// Code as it is written.
fn block(code: &str) -> String {
    format!("<pre><code>{}</code></pre>\n", escaped(code.trim_end()))
}

/// A titled list of names with their prose, or nothing when there are none.
fn pairs(title: &str, list: &[(String, String)]) -> String {
    if list.is_empty() {
        return String::new();
    }
    let item = |(name, said): &(String, String)| {
        format!(
            "<dt><code>{}</code></dt>\n<dd>{}</dd>\n",
            escaped(name),
            prose(said)
        )
    };
    let items: String = list.iter().map(item).collect();
    format!("<h3>{title}</h3>\n<dl>\n{items}</dl>\n")
}

/// A page: what is common to them all around its title, its body and its script.
fn page(title: &str, body: &str, script: &str) -> String {
    let script = if script.is_empty() {
        String::new()
    } else {
        format!("<script>\n{script}</script>\n")
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n{body}{script}</body>\n</html>\n",
        escaped(title)
    )
}

/// A link to the page of a module, from a page `depth` directories down.
fn link(to: &str, depth: usize) -> String {
    format!(
        "<a href=\"{}.html\">{}</a>",
        page_href(to, depth),
        escaped(to)
    )
}

/// A list of links to modules, or that there are none.
fn linked(paths: &[String], depth: usize) -> String {
    if paths.is_empty() {
        return String::from("<p class=\"soft\">None.</p>\n");
    }
    let item = |path: &String| format!("<li>{}</li>\n", link(path, depth));
    let items: String = paths.iter().map(item).collect();
    format!("<ul>\n{items}</ul>\n")
}

impl Docs {
    /// What `@see` names from the module at `from`, as a link to it on the page
    /// of its module when the documentation has it.
    fn see_also(&self, from: &str, target: &str, depth: usize) -> String {
        let (specifier, name) = target.split_once('#').unwrap_or((target, ""));
        let path = resolve(from, specifier);
        let text = format!("<code>{}</code>", escaped(target));
        let known = self.modules.iter().any(|module| module.path == path);
        if !known {
            return format!("<li>{text}</li>\n");
        }
        format!(
            "<li><a href=\"{}.html#{}\">{text}</a></li>\n",
            page_href(&path, depth),
            escaped(name)
        )
    }

    /// A declaration: its signature, what its comment says and its examples.
    fn declaration(&self, module: &ModulePage, entry: &Entry, depth: usize) -> String {
        let name = escaped(&entry.name);
        let mut out = vec![format!(
            "<section id=\"{name}\">\n<h2><code>{name}</code></h2>\n"
        )];
        if !entry.signature.is_empty() {
            out.push(block(&entry.signature));
        }
        if let Some(why) = &entry.deprecated {
            out.push(format!(
                "<p class=\"deprecated\"><strong>Deprecated.</strong> {}</p>\n",
                prose(why)
            ));
        }
        out.push(paragraph(&entry.summary));
        out.push(paragraph(&entry.description));
        out.push(pairs("Parameters", &entry.params));
        if let Some(returns) = &entry.returns {
            out.push(format!("<h3>Returns</h3>\n{}", paragraph(returns)));
        }
        out.push(pairs("Throws", &entry.throws));
        out.push(pairs("Fields", &entry.fields));
        if !entry.see.is_empty() {
            let see = entry.see.iter();
            let items: String = see
                .map(|to| self.see_also(&module.path, to, depth))
                .collect();
            out.push(format!("<h3>See</h3>\n<ul>\n{items}</ul>\n"));
        }
        if let Some(since) = &entry.since {
            out.push(format!("<h3>Since</h3>\n{}", paragraph(since)));
        }
        for example in &entry.examples {
            let (class, status, failure) = match &example.status {
                Status::NotRun => ("soft", "not run", String::new()),
                Status::Passed => ("passed", "passed", String::new()),
                Status::Failed(said) => ("failed", "failed", block(said)),
            };
            out.push(format!(
                "<h3>Example <span class=\"{class}\">({status})</span></h3>\n{}{failure}",
                block(&example.code)
            ));
        }
        out.push(String::from("</section>\n"));
        out.concat()
    }

    /// The page of a module: its comment, its exports, what it imports and what
    /// imports it, and what it documents but does not export, folded away.
    fn module_page(&self, module: &ModulePage) -> String {
        let depth = page_depth(&module.path);
        let mut out = vec![format!(
            "<p><a href=\"{}index.html\">Index</a></p>\n<h1>{}</h1>\n<p class=\"soft\">Depth {}.</p>\n{}{}",
            "../".repeat(depth),
            escaped(&module.path),
            module.depth,
            paragraph(&module.summary),
            paragraph(&module.description)
        )];
        if module.exports.is_empty() {
            out.push(String::from("<p class=\"soft\">No exports.</p>\n"));
        }
        for entry in &module.exports {
            out.push(self.declaration(module, entry, depth));
        }
        out.push(format!(
            "<h2>Imports</h2>\n{}<h2>Imported by</h2>\n{}",
            linked(&module.imports, depth),
            linked(&module.importers, depth)
        ));
        if !module.internal.is_empty() {
            out.push(String::from("<details>\n<summary>Internal</summary>\n"));
            for entry in &module.internal {
                out.push(self.declaration(module, entry, depth));
            }
            out.push(String::from("</details>\n"));
        }
        page(&module.path, &out.concat(), "")
    }

    /// The index: the modules by depth, each with the summary of every export, and
    /// the search box its script shows.
    fn index_page(&self) -> String {
        let mut out = vec![String::from(
            "<h1>Documentation</h1>\n<p id=\"finder\" hidden><label>Search the exports <input type=\"search\" id=\"search\"></label></p>\n",
        )];
        let depths: BTreeSet<usize> = self.modules.iter().map(|module| module.depth).collect();
        for depth in depths {
            out.push(format!("<h2>Depth {depth}</h2>\n"));
            for module in self.modules.iter().filter(|module| module.depth == depth) {
                let item = |entry: &Entry| {
                    let marked = entry.deprecated.as_ref().map_or("", |_| " (deprecated)");
                    let colon = if entry.summary.is_empty() { "" } else { ": " };
                    let sought = format!("{} {}", entry.name, entry.summary).to_lowercase();
                    format!(
                        "<li data-search=\"{}\"><a href=\"{}.html#{name}\"><code>{name}</code></a>{marked}{colon}{}</li>\n",
                        escaped(&sought),
                        page_href(&module.path, 0),
                        prose(&entry.summary),
                        name = escaped(&entry.name)
                    )
                };
                let items: String = module.exports.iter().map(item).collect();
                out.push(format!(
                    "<section class=\"module\">\n<h3>{}</h3>\n{}<ul>\n{items}</ul>\n</section>\n",
                    link(&module.path, 0),
                    paragraph(&module.summary)
                ));
            }
        }
        page("Documentation", &out.concat(), SCRIPT)
    }

    /// The documentation as a site: each page by its name, `/` between its
    /// directories, with its text. The first is `index.html`; the others are the
    /// modules, by path.
    #[must_use]
    pub fn to_html(&self) -> Vec<(String, String)> {
        let mut files = vec![(String::from("index.html"), self.index_page())];
        for module in &self.modules {
            let name = page_file(&module.path);
            let name = name.strip_suffix(".md").unwrap_or(&name);
            files.push((format!("{name}.html"), self.module_page(module)));
        }
        files
    }
}
