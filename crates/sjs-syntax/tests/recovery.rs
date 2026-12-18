//! STORIES.md US-165: what the parser says of a text it recovers from, held where the
//! parser is. Each was held by the conformance suite of another crate alone.

use sjs_diag::SourceFile;
use sjs_syntax::parse;

/// Each finding as `line:column` and how its message begins.
fn found(text: &str) -> Vec<String> {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("text");
    let (_, diagnostics) = parse(&source);
    let each = diagnostics.iter().map(|found| {
        let start = found.span.start;
        let message: String = found.message.chars().take(40).collect();
        format!("{}:{} {message}", start.line, start.column)
    });
    each.collect()
}

#[test]
fn what_continues_a_statement_that_is_not_there_is_named() {
    for word in ["else", "case", "default", "catch", "finally", ")", "]", ":"] {
        let first = found(&format!("{word}\n")).into_iter().next();
        let expected = format!("expected a statement, not `{word}`: it continues");
        let expected: String = expected.chars().take(40).collect();
        assert_eq!(first, Some(format!("1:1 {expected}")), "{word}");
    }
}

#[test]
fn an_arrow_whose_parameters_are_wrong_has_no_body_read_for_it() {
    assert_eq!(
        found("f((a => b) => c)\n"),
        [
            "1:6 expected `,` or `)` in the argument list",
            "1:6 expected `,` or `)` in the parameter lis",
        ]
    );
}

#[test]
fn new_takes_no_optional_chain_for_its_class() {
    assert_eq!(
        found("new this?.c()\n"),
        [
            "1:1 `new` always takes an argument list: `ne",
            "1:5 `new` names a class: `new A()` or `new n",
        ],
        "the `?.` is of what `new` gives: it has no argument list"
    );
}

#[test]
fn what_was_found_before_a_regex_is_kept_when_the_regex_is_read_again() {
    // The `/` is read as division first, and then again as the start of a regex.
    assert_eq!(
        found("const a = 010\nconst b = /x/v\n"),
        ["1:11 `010` is a legacy octal literal; write `"]
    );
}
