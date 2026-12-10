//! Size limits, naming, structure and doc comments.
//!
//! US-130 gives the limits of size and complexity ([`check_limits`], SPEC.md §8.2):
//! each of E140 to E145 is a measure, a pure function of the tree, and a fixed limit.

mod docs;
mod limits;
mod naming;
mod signatures;
mod structure;

pub use docs::{
    check_docs, documentation, exports_of, read_doc, resolve, unclosed_examples, Declared, Doc,
    Documentation, Exports, Known, Tag, TAGS,
};
pub use limits::{
    check_limits, class_members, complexity, file_lines, function_lines, nesting_depth,
    parameter_count, CLASS_MEMBERS, COMPLEXITY, FILE_LINES, FUNCTION_LINES, NESTING, PARAMETERS,
};
pub use naming::{
    check_naming, is_camel_case, is_module_name, is_pascal_case, is_upper_snake, kebab_case,
    reads_as_boolean,
};
pub use signatures::check_signatures;
pub use structure::{check_structure, is_documented, names_an_issue};
