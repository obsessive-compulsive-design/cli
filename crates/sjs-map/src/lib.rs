//! The architectural map of a program (`sjs map`, SPEC.md §13.6): what the binder and
//! inference say of it, and nothing that running it would.
//!
//! US-150 gives the four layers ([`map_of`]) and the map as JSON ([`Map::to_json`],
//! read back by [`Map::from_json`]):
//!
//! US-151 gives the dependencies and the classes for Graphviz
//! ([`Map::dependencies_dot`], [`Map::classes_dot`]).
//!
//! US-152 gives it as Markdown, a file a module and an index ([`Map::to_markdown`]).
//!
//! US-153 gives it as one page of HTML that needs no other file ([`Map::to_html`]).
//!
//! The layers:
//!
//! 1. the modules: each file with its exports and their signatures, whether it is
//!    pure, and the ambient globals it names;
//! 2. the dependencies: what each module imports, and its depth from the roots, the
//!    shortest way counting;
//! 3. the types: each class with its fields, its methods and what it extends, and
//!    each shape two or more exports share, named by its keys;
//! 4. the calls: for each exported function, the exported functions it reaches.

mod dot;
mod html;
mod json;
mod markdown;
mod model;

pub use html::escaped as html_escaped;
pub use json::MAP_VERSION;
pub use markdown::{
    depth_of as page_depth, file_of as page_file, href as page_href, link as page_link,
};
pub use model::{map_of, ClassEntry, Dependency, Export, Map, Member, ModuleEntry, Reach, Shape};
