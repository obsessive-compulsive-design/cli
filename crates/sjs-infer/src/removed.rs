//! The members the language removes from values of the built-in types (SPEC.md §6.1,
//! §12), in one list: [`removed_members`] reads the tables the checker itself reads,
//! so that fixtures generated from the list hold it to every one of them (US-122).

use crate::ambient::{REMOVED_OF_DATE, REMOVED_OF_REGEXP, UNWRITTEN_OF_REGEXP};
use crate::builtins::SORTS;
use crate::primitives::REMOVED_STRING_METHODS;
use crate::promises::CHAINED;
use sjs_diag::Code;

/// The members of a function that are removed, each with what is written in its
/// stead (SPEC.md §12).
pub(crate) const REMOVED_OF_FUNCTION: [(&str, &str); 4] = [
    ("call", "a call, or an arrow that makes it"),
    ("apply", "a call with the arguments spread"),
    ("bind", "an arrow that makes the call"),
    ("prototype", "a class, which says what its instances have"),
];

/// How a removed member is used where it is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// It is called with no argument: `value.member()`.
    Called,
    /// It is assigned: `value.member = …`.
    Assigned,
}

/// A member removed from the values of a built-in type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The type it is removed from: `string`, `array`, `function`, `Date`, `RegExp`
    /// or `Promise`.
    pub on: &'static str,
    /// The member.
    pub member: &'static str,
    /// The use that is refused.
    pub how: Use,
    /// The code of the finding.
    pub code: Code,
}

/// Every member the checker removes from the values of a built-in type.
#[must_use]
pub fn removed_members() -> Vec<Removed> {
    let called = |on: &'static str, code: Code| {
        move |member: &&'static str| Removed {
            on,
            member,
            how: Use::Called,
            code,
        }
    };
    let strings = REMOVED_STRING_METHODS.iter().map(|(member, _)| member);
    let functions = REMOVED_OF_FUNCTION.iter().map(|(member, _)| member);
    let mut all: Vec<Removed> = strings.map(called("string", Code::E133)).collect();
    all.extend(functions.map(called("function", Code::E133)));
    all.extend(REMOVED_OF_DATE.iter().map(called("Date", Code::E133)));
    all.extend(REMOVED_OF_REGEXP.iter().map(called("RegExp", Code::E133)));
    all.extend(SORTS.iter().map(called("array", Code::E133)));
    all.extend(CHAINED.iter().map(called("Promise", Code::E128)));
    let assigned = [("array", "length")].into_iter();
    let unwritten = UNWRITTEN_OF_REGEXP.iter().map(|member| ("RegExp", *member));
    all.extend(assigned.chain(unwritten).map(|(on, member)| Removed {
        on,
        member,
        how: Use::Assigned,
        code: Code::E133,
    }));
    all
}
