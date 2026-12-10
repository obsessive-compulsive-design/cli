//! The map for Graphviz (`sjs map --format dot`): the dependencies, the modules of
//! one depth in one cluster, and the classes, each with its fields and methods and
//! an edge to what it extends. A node is named by its place in the map and carries
//! its path or its name as a label, so nothing a path holds needs to be an
//! identifier of the DOT language.

use crate::model::{ClassEntry, Map, Member};
use std::collections::{BTreeMap, BTreeSet};

/// A label: a string of the DOT language holding `text`. A quote would end the
/// string and a backslash would start an escape of the label, so both are escaped,
/// and so is each of `structure`, the characters that shape the label of a record.
fn label(text: &str, structure: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character == '"' || character == '\\' || structure.contains(character) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

/// The characters that divide the label of a record into its fields and ports.
const RECORD: &str = "{}|<>";

/// The members of a class as the lines of one field of its record.
fn lines(members: &[Member]) -> String {
    let line = |member: &Member| {
        // A method that has a signature is written as a call: `area(): number`.
        let between = if member.ty.starts_with('(') { "" } else { ": " };
        let text = format!("{}{between}{}", member.name, member.ty);
        format!("{}\\l", label(&text, RECORD))
    };
    members.iter().map(line).collect()
}

impl Map {
    /// The class a class extends, by its name: one of its own module before one of
    /// a module that its module imports.
    fn parent(&self, class: &ClassEntry, name: &str) -> Option<usize> {
        let imports = self.dependencies.iter();
        let imported: Vec<&String> = imports
            .filter(|module| module.path == class.module)
            .flat_map(|module| &module.imports)
            .collect();
        let named = |module: &String| {
            let mut classes = self.classes.iter();
            classes.position(|other| other.module == *module && other.name == name)
        };
        named(&class.module).or_else(|| imported.into_iter().find_map(named))
    }
}

impl Map {
    /// The dependencies as a graph of the DOT language: a node for each module, in
    /// a cluster with the others of its depth, and an edge for each import.
    #[must_use]
    pub fn dependencies_dot(&self) -> String {
        let mut out = vec![String::from(
            "digraph dependencies {\n  node [shape=box];\n",
        )];
        let depths: BTreeSet<usize> = self.dependencies.iter().map(|m| m.depth).collect();
        let nodes: BTreeMap<&str, usize> = (self.dependencies.iter().enumerate())
            .map(|(at, module)| (module.path.as_str(), at))
            .collect();
        for depth in depths {
            out.push(format!(
                "  subgraph cluster_depth_{depth} {{\n    label=\"depth {depth}\";\n"
            ));
            for (path, at) in &nodes {
                if self.dependencies[*at].depth == depth {
                    let name = label(path, "");
                    out.push(format!("    m{at} [label=\"{name}\"];\n"));
                }
            }
            out.push(String::from("  }\n"));
        }
        for (at, module) in self.dependencies.iter().enumerate() {
            let imported = module.imports.iter();
            for to in imported.filter_map(|path| nodes.get(path.as_str())) {
                out.push(format!("  m{at} -> m{to};\n"));
            }
        }
        out.push(String::from("}\n"));
        out.concat()
    }

    /// The classes as a graph of the DOT language: a record for each class with
    /// its fields and its methods, in a cluster with the others of its module, and
    /// an edge to the class it extends. A class that is none of the program's, as
    /// `Error` is, is a plain node.
    #[must_use]
    pub fn classes_dot(&self) -> String {
        let mut out = vec![String::from(
            "digraph classes {\n  rankdir=BT;\n  node [shape=record];\n",
        )];
        let modules: BTreeSet<&str> = self.classes.iter().map(|c| c.module.as_str()).collect();
        for (cluster, module) in modules.iter().enumerate() {
            let name = label(module, "");
            out.push(format!(
                "  subgraph cluster_{cluster} {{\n    label=\"{name}\";\n"
            ));
            for (at, class) in self.classes.iter().enumerate() {
                if class.module == *module {
                    out.push(format!(
                        "    c{at} [label=\"{{{}|{}|{}}}\"];\n",
                        label(&class.name, RECORD),
                        lines(&class.fields),
                        lines(&class.methods)
                    ));
                }
            }
            out.push(String::from("  }\n"));
        }
        let mut outside: Vec<&str> = Vec::new();
        let mut edges = Vec::new();
        for (at, class) in self.classes.iter().enumerate() {
            let Some(name) = class.extends.first() else {
                continue;
            };
            if let Some(to) = self.parent(class, name) {
                edges.push(format!("  c{at} -> c{to};\n"));
                continue;
            }
            let known = outside.iter().position(|other| other == name);
            let to = known.unwrap_or(outside.len());
            if to == outside.len() {
                outside.push(name);
                let name = label(name, "");
                out.push(format!("  x{to} [shape=box, label=\"{name}\"];\n"));
            }
            edges.push(format!("  c{at} -> x{to};\n"));
        }
        out.extend(edges);
        out.push(String::from("}\n"));
        out.concat()
    }
}
