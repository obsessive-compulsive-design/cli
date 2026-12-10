//! The map as a page (`sjs map --format html`): one file that needs no other,
//! its style and its script within it. The dependencies are drawn by depth, each
//! module a box that leads to its exports and their signatures; the types and the
//! calls are tabs beside them. Where everything is drawn is arithmetic on the map
//! alone, so two runs over one program write the same bytes.

use crate::model::{Map, Member};
use std::collections::BTreeMap;

/// The style of the page.
const STYLE: &str = include_str!("page.css");

/// The script of the page: the tabs, and the tab of what a link leads to.
const SCRIPT: &str = include_str!("page.js");

/// How many modules of one depth stand side by side before the next row.
const COLUMNS: usize = 6;
/// The width and the height of the box of a module.
const BOX: (usize, usize) = (200, 32);
/// The room between two boxes, across and down.
const GAP: (usize, usize) = (16, 12);
/// The room around the drawing.
const MARGIN: usize = 16;
/// The room the name of a depth takes above its modules.
const HEADING: usize = 28;
/// The room below the modules of a depth, where the edges cross.
const BETWEEN: usize = 40;
/// The most characters of a path a box holds.
const LETTERS: usize = 26;

/// Text as HTML holds it, between tags or within the quotes of an attribute.
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// The end of a path, as much as a box holds: the name of the file says the most.
fn short(path: &str) -> String {
    let letters: Vec<char> = path.chars().collect();
    if letters.len() <= LETTERS {
        return path.to_owned();
    }
    let kept: String = letters[letters.len() + 1 - LETTERS..].iter().collect();
    format!("…{kept}")
}

/// The members of a class as a table, or nothing when it has none.
fn members(title: &str, list: &[Member]) -> String {
    if list.is_empty() {
        return String::new();
    }
    let row = |member: &Member| {
        format!(
            "<tr><td>{}</td><td><code>{}</code></td></tr>\n",
            escaped(&member.name),
            escaped(&member.ty)
        )
    };
    let rows: String = list.iter().map(row).collect();
    format!("<h3>{title}</h3>\n<table>\n{rows}</table>\n")
}

/// The page as it is written: the modules by path, and what is drawn of them.
struct Page<'a> {
    map: &'a Map,
    /// Where each module is among the modules.
    places: BTreeMap<&'a str, usize>,
}

impl Page<'_> {
    /// A link to a module, or its path alone when the map has no such module.
    fn module(&self, path: &str) -> String {
        let text = escaped(path);
        let found = self.places.get(path);
        found.map_or(text.clone(), |at| format!("<a href=\"#m{at}\">{text}</a>"))
    }

    /// A link to the module of `path#name`, the whole of it as the text.
    fn export(&self, export: &str) -> String {
        let path = export.rsplit_once('#').map_or(export, |(path, _)| path);
        let text = format!("<code>{}</code>", escaped(export));
        let found = self.places.get(path);
        found.map_or(text.clone(), |at| format!("<a href=\"#m{at}\">{text}</a>"))
    }

    /// A list of what `link` makes of each item, or that there are none.
    fn list(&self, items: &[String], link: fn(&Self, &str) -> String) -> String {
        if items.is_empty() {
            return String::from("<p class=\"soft\">None.</p>\n");
        }
        let item = |item: &String| format!("<li>{}</li>\n", link(self, item));
        let listed: String = items.iter().map(item).collect();
        format!("<ul>\n{listed}</ul>\n")
    }

    /// The drawing of the dependencies: the modules of a depth in rows under its
    /// name, the depths one under another, and a line for each import.
    fn graph(&self) -> String {
        let wired = &self.map.dependencies;
        let mut corners: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let mut boxes = Vec::new();
        let mut top = MARGIN;
        let depths: std::collections::BTreeSet<usize> = wired.iter().map(|m| m.depth).collect();
        for depth in depths {
            boxes.push(format!(
                "<text class=\"depth\" x=\"{MARGIN}\" y=\"{}\">Depth {depth}</text>\n",
                top + 16
            ));
            top += HEADING;
            let here = wired.iter().enumerate().filter(|(_, m)| m.depth == depth);
            let here: Vec<usize> = here.map(|(at, _)| at).collect();
            for (nth, at) in here.iter().enumerate() {
                let x = MARGIN + (nth % COLUMNS) * (BOX.0 + GAP.0);
                let y = top + (nth / COLUMNS) * (BOX.1 + GAP.1);
                let path = &wired[*at].path;
                corners.insert(path.as_str(), (x, y));
                boxes.push(format!(
                    "<a href=\"#m{at}\"><title>{}</title><rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" rx=\"4\"></rect><text x=\"{}\" y=\"{}\">{}</text></a>\n",
                    escaped(path),
                    BOX.0,
                    BOX.1,
                    x + 8,
                    y + 20,
                    escaped(&short(path))
                ));
            }
            top += here.len().div_ceil(COLUMNS) * (BOX.1 + GAP.1) + BETWEEN;
        }
        let mut lines = Vec::new();
        for module in wired {
            let imported = module.imports.iter();
            let (x1, y1) = corners[module.path.as_str()];
            for (x2, y2) in imported.filter_map(|path| corners.get(path.as_str())) {
                lines.push(format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"></line>\n",
                    x1 + BOX.0 / 2,
                    y1 + BOX.1,
                    x2 + BOX.0 / 2,
                    y2
                ));
            }
        }
        let width = 2 * MARGIN + COLUMNS * (BOX.0 + GAP.0) - GAP.0;
        format!(
            "<div class=\"graph\">\n<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"The modules by depth\" width=\"{width}\" height=\"{top}\" viewBox=\"0 0 {width} {top}\">\n{}{}</svg>\n</div>\n",
            lines.concat(),
            boxes.concat()
        )
    }

    /// What a box of the drawing leads to: a module, its exports and their
    /// signatures, what it imports and what imports it.
    fn modules(&self) -> String {
        let mut out = Vec::new();
        let pairs = self.map.modules.iter().zip(&self.map.dependencies);
        for (at, (module, wired)) in pairs.enumerate() {
            let effects = if module.pure {
                "Pure: it only declares."
            } else {
                "It has top-level effects."
            };
            out.push(format!(
                "<article class=\"module\" id=\"m{at}\">\n<h2>{}</h2>\n<p>Depth {}. {effects}</p>\n",
                escaped(&module.path),
                wired.depth
            ));
            if !module.globals.is_empty() {
                out.push(format!(
                    "<p>Globals: {}.</p>\n",
                    escaped(&module.globals.join(", "))
                ));
            }
            out.push(String::from("<h3>Exports</h3>\n"));
            let row = |export: &crate::model::Export| {
                format!(
                    "<tr><td>{}</td><td><code>{}</code></td></tr>\n",
                    escaped(&export.name),
                    escaped(&export.signature)
                )
            };
            let rows: String = module.exports.iter().map(row).collect();
            out.push(if rows.is_empty() {
                String::from("<p class=\"soft\">None.</p>\n")
            } else {
                format!("<table>\n<tr><th>Name</th><th>Signature</th></tr>\n{rows}</table>\n")
            });
            let others = self.map.dependencies.iter();
            let importers: Vec<String> = others
                .filter(|other| other.imports.contains(&module.path))
                .map(|other| other.path.clone())
                .collect();
            out.push(format!(
                "<h3>Imports</h3>\n{}<h3>Imported by</h3>\n{}</article>\n",
                self.list(&wired.imports, Self::module),
                self.list(&importers, Self::module)
            ));
        }
        out.concat()
    }

    /// The types: each class with what it extends, its fields and its methods,
    /// and each shape with the exports that share it.
    fn types(&self) -> String {
        let mut out = vec![String::from("<h2>Classes</h2>\n")];
        if self.map.classes.is_empty() {
            out.push(String::from("<p class=\"soft\">None.</p>\n"));
        }
        for class in &self.map.classes {
            let chain: Vec<String> = class.extends.iter().map(|name| escaped(name)).collect();
            let extends = if chain.is_empty() {
                String::new()
            } else {
                format!(" extends {}", chain.join(" extends "))
            };
            out.push(format!(
                "<article>\n<h3><code>{}</code>{extends}</h3>\n<p>In {}.</p>\n{}{}</article>\n",
                escaped(&class.name),
                self.module(&class.module),
                members("Fields", &class.fields),
                members("Methods", &class.methods)
            ));
        }
        out.push(String::from("<h2>Shared shapes</h2>\n"));
        if self.map.shapes.is_empty() {
            out.push(String::from("<p class=\"soft\">None.</p>\n"));
        }
        for shape in &self.map.shapes {
            out.push(format!(
                "<article>\n<h3><code>{}</code></h3>\n<p><code>{}</code></p>\n{}</article>\n",
                escaped(&shape.name),
                escaped(&shape.ty),
                self.list(&shape.exports, Self::export)
            ));
        }
        out.concat()
    }

    /// The calls: each exported function with the exported functions it reaches.
    fn calls(&self) -> String {
        let mut out = vec![String::from(
            "<h2>What each exported function reaches</h2>\n",
        )];
        if self.map.calls.is_empty() {
            out.push(String::from("<p class=\"soft\">None.</p>\n"));
        }
        for reach in &self.map.calls {
            let name = format!("{}#{}", reach.module, reach.name);
            out.push(format!(
                "<article>\n<h3>{}</h3>\n{}</article>\n",
                self.export(&name),
                self.list(&reach.reaches, Self::export)
            ));
        }
        out.concat()
    }
}

impl Map {
    /// The map as one page of HTML that needs nothing but itself.
    #[must_use]
    pub fn to_html(&self) -> String {
        let places = self.modules.iter().enumerate();
        let page = Page {
            map: self,
            places: places.map(|(at, m)| (m.path.as_str(), at)).collect(),
        };
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Map</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n<h1>Map</h1>\n<nav>\n<button type=\"button\" data-tab=\"dependencies\">Dependencies</button>\n<button type=\"button\" data-tab=\"types\">Types</button>\n<button type=\"button\" data-tab=\"calls\">Calls</button>\n</nav>\n<section class=\"tab\" id=\"dependencies\">\n{}{}</section>\n<section class=\"tab\" id=\"types\">\n{}</section>\n<section class=\"tab\" id=\"calls\">\n{}</section>\n<script>\n{SCRIPT}</script>\n</body>\n</html>\n",
            page.graph(),
            page.modules(),
            page.types(),
            page.calls()
        )
    }
}
