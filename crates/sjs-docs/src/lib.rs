//! Reference documentation (`sjs docs`, SPEC.md §13.7): what the doc comments say
//! of a program, beside what inference says of it. A comment carries only prose:
//! every signature is the inferred one, so the documentation cannot disagree with
//! the code.
//!
//! US-154 gives the documentation of a program ([`docs_of`]) and its Markdown
//! ([`Docs::to_markdown`]): a file for each module and an index.

mod markdown;
mod model;

pub use model::{docs_of, Docs, Entry, Example, ModulePage, Status};
