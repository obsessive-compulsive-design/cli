//! Size limits, naming, structure and doc comments.
//!
//! US-130 gives the limits of size and complexity ([`check_limits`], SPEC.md §8.2):
//! each of E140 to E145 is a measure, a pure function of the tree, and a fixed limit.

mod limits;

pub use limits::{
    check_limits, class_members, complexity, file_lines, function_lines, nesting_depth,
    parameter_count, CLASS_MEMBERS, COMPLEXITY, FILE_LINES, FUNCTION_LINES, NESTING, PARAMETERS,
};
