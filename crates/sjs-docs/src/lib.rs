//! Reference documentation (`sjs docs`, SPEC.md §13.7): what the doc comments say
//! of a program, beside what inference says of it. A comment carries only prose:
//! every signature is the inferred one, so the documentation cannot disagree with
//! the code.
//!
//! US-154 gives the documentation of a program ([`docs_of`]) and its Markdown
//! ([`Docs::to_markdown`]): a file for each module and an index. US-155 gives it as
//! a site of pages that need no other file ([`Docs::to_html`]), the index with a
//! search box, and says which examples do not compile ([`example_findings`]). US-147
//! makes the examples of a module a test file ([`example_files`]) and records what
//! came of running them ([`Docs::record`]).

mod html;
mod markdown;
mod model;

pub use model::{
    docs_of, example_files, example_findings, Docs, Entry, Example, ExampleFile, ExampleTest,
    ModulePage, Status,
};
