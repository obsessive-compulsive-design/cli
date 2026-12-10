//! Findings as text (SPEC.md §13.3), for a person to read:
//!
//! ```text
//! src/shape.js:12:3: E103 non-exhaustive: `kind` may be "square", which no case covers
//!     switch (shape.kind) {
//!             ^^^^^^^^^^
//!     signature: area(a: Shape): number
//!     related: src/shape.js:3:9: declared here
//! ```
//!
//! The excerpt is the line the finding starts on, with a caret under each character
//! of its span on that line (and `...` when the span goes on); a tab before the span
//! is a tab in the caret line, so the two stay aligned whatever a tab is wide. A
//! style finding shows its `current:` and `replacement:` text, and `(hand edit)` when
//! no tool applies it. A file that is not text has no line to show: its finding gives
//! the bytes. There is no colour.

use crate::{Diagnostic, Diagnostics, SourceFile, Span};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The inferred signature of an export, for the findings inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The file of the export.
    pub path: String,
    /// The bytes of its declaration: from, and up to.
    pub range: (usize, usize),
    /// The signature, in the notation of SPEC.md §13.7.
    pub text: String,
}

const INDENT: &str = "    ";

/// The line a span starts on, with a caret under what the span covers of it.
fn excerpt(source: &SourceFile, span: &Span) -> Option<String> {
    let line = source.line(span.start.line)?;
    let start = span.start.column.saturating_sub(1) as usize;
    let length = line.text.chars().count();
    let goes_on = span.end.line != span.start.line;
    let end = if goes_on {
        length
    } else {
        span.end.column.saturating_sub(1) as usize
    };
    // A tab stays a tab, so that the caret is under its character.
    let before = line.text.chars().map(Some).chain(std::iter::repeat(None));
    let pad: String = before
        .take(start)
        .map(|written| written.filter(|&c| c == '\t').unwrap_or(' '))
        .collect();
    let carets = "^".repeat(end.saturating_sub(start).max(1));
    let more = if goes_on { "..." } else { "" };
    Some(format!(
        "{INDENT}{}\n{INDENT}{pad}{carets}{more}\n",
        line.text
    ))
}

/// One finding: its line, its excerpt, and what else it carries.
#[must_use]
pub fn render_one(
    found: &Diagnostic,
    sources: &BTreeMap<String, SourceFile>,
    signatures: &[Signature],
) -> String {
    let start = found.span.start;
    let mut text = format!(
        "{}:{}:{}: {} {}: {}\n",
        found.path,
        start.line,
        start.column,
        found.code.as_str(),
        found.code.name(),
        found.message
    );
    let shown = sources
        .get(&found.path)
        .and_then(|source| excerpt(source, &found.span));
    // What is no text has no line: the bytes say where.
    let bytes = format!(
        "{INDENT}bytes {}..{}\n",
        found.span.byte_start, found.span.byte_end
    );
    text.push_str(&shown.unwrap_or(bytes));
    let by_hand = if found.is_hand_edit() {
        " (hand edit)"
    } else {
        ""
    };
    match (&found.current, &found.replacement) {
        (Some(current), Some(replacement)) => {
            writeln!(text, "{INDENT}current: {current:?}").ok();
            writeln!(text, "{INDENT}replacement: {replacement:?}{by_hand}").ok();
        }
        _ if found.is_hand_edit() => {
            writeln!(text, "{INDENT}{}", by_hand.trim()).ok();
        }
        _ => {}
    }
    let at = found.span.byte_start;
    let around = signatures.iter().find(|signature| {
        signature.path == found.path && signature.range.0 <= at && at < signature.range.1
    });
    if let Some(signature) = around {
        writeln!(text, "{INDENT}signature: {}", signature.text).ok();
    }
    for related in &found.related {
        let start = related.span.start;
        writeln!(
            text,
            "{INDENT}related: {}:{}:{}: {}",
            related.path, start.line, start.column, related.note
        )
        .ok();
    }
    text
}

/// How many findings there are: `2 errors, 1 style finding`.
#[must_use]
pub fn summary(diagnostics: &Diagnostics) -> String {
    let counted = |count: usize, what: &str| {
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {what}{plural}")
    };
    format!(
        "{}, {}\n",
        counted(diagnostics.error_count(), "error"),
        counted(diagnostics.style_count(), "style finding")
    )
}

/// Every finding in reporting order, a blank line after each, and the count; or,
/// when `quiet`, the count alone.
#[must_use]
pub fn render(
    diagnostics: &Diagnostics,
    sources: &BTreeMap<String, SourceFile>,
    signatures: &[Signature],
    quiet: bool,
) -> String {
    let mut text = String::new();
    for found in diagnostics.iter().filter(|_| !quiet) {
        text.push_str(&render_one(found, sources, signatures));
        text.push('\n');
    }
    text.push_str(&summary(diagnostics));
    text
}

#[cfg(test)]
mod tests {
    use super::{render, render_one, summary, Signature};
    use crate::{Code, Diagnostic, Diagnostics, Position, SourceFile, Span};
    use std::collections::BTreeMap;

    fn sources(files: &[(&str, &str)]) -> BTreeMap<String, SourceFile> {
        let read = |(path, text): &(&str, &str)| {
            let source = SourceFile::new(*path, text.as_bytes().to_vec()).expect("text");
            ((*path).to_owned(), source)
        };
        files.iter().map(read).collect()
    }

    /// A finding of `code` over the bytes `from..to` of the file `a.js`.
    fn finding(
        known: &BTreeMap<String, SourceFile>,
        code: Code,
        from: usize,
        to: usize,
    ) -> Diagnostic {
        let span = known["a.js"].span(from, to).expect("a span");
        Diagnostic::new(code, "a.js", span, "what is wrong")
    }

    #[test]
    fn a_finding_is_its_line_and_an_excerpt_with_carets() {
        let known = sources(&[("a.js", "const a = 1\nconst total = a + b\n")]);
        let found = finding(&known, Code::E103, 30, 31);
        assert_eq!(
            render_one(&found, &known, &[]),
            "a.js:2:19: E103 non-exhaustive: what is wrong\n    const total = a + b\n                      ^\n"
        );
        let wide = finding(&known, Code::E138, 18, 23);
        assert_eq!(
            render_one(&wide, &known, &[]),
            "a.js:2:7: E138 type-mismatch: what is wrong\n    const total = a + b\n          ^^^^^\n"
        );
        let first = finding(&known, Code::E000, 0, 5);
        assert_eq!(
            render_one(&first, &known, &[]),
            "a.js:1:1: E000 syntax: what is wrong\n    const a = 1\n    ^^^^^\n"
        );
    }

    #[test]
    fn a_span_over_lines_shows_its_first_and_says_it_goes_on() {
        let known = sources(&[("a.js", "f(\n  1,\n)\n")]);
        let found = finding(&known, Code::E136, 0, 9);
        assert_eq!(
            render_one(&found, &known, &[]),
            "a.js:1:1: E136 arity-mismatch: what is wrong\n    f(\n    ^^...\n"
        );
        let inner = finding(&known, Code::E136, 1, 9);
        assert!(render_one(&inner, &known, &[]).ends_with("    f(\n     ^...\n"));
    }

    #[test]
    fn a_tab_before_the_span_is_a_tab_under_it() {
        let known = sources(&[("a.js", "\tif (\u{e9}) {\n\t\tb\tc\n")]);
        let found = finding(&known, Code::E116, 15, 16);
        assert_eq!(
            render_one(&found, &known, &[]),
            "a.js:2:5: E116 unused-expression: what is wrong\n    \t\tb\tc\n    \t\t \t^\n",
            "a tab for a tab and a space for anything else: aligned by character"
        );
        let accented = finding(&known, Code::E116, 5, 7);
        assert!(render_one(&accented, &known, &[]).ends_with("    \tif (\u{e9}) {\n    \t    ^\n"));
    }

    #[test]
    fn an_empty_span_and_one_at_the_end_of_a_line_have_one_caret() {
        let known = sources(&[("a.js", "ab\n")]);
        let empty = finding(&known, Code::E000, 1, 1);
        assert!(render_one(&empty, &known, &[]).ends_with("    ab\n     ^\n"));
        let end = finding(&known, Code::E000, 3, 3);
        assert_eq!(
            render_one(&end, &known, &[]),
            "a.js:2:1: E000 syntax: what is wrong\n    \n    ^\n"
        );
        let past = Span::new(Position::new(1, 9), Position::new(1, 10), 0, 0);
        let beyond = Diagnostic::new(Code::E000, "a.js", past, "m");
        assert!(render_one(&beyond, &known, &[]).ends_with("    ab\n            ^\n"));
    }

    #[test]
    fn a_file_that_is_no_text_gives_its_bytes() {
        let bad = SourceFile::new("bad.js", b"ab\xFFcd".to_vec()).expect_err("no UTF-8");
        assert_eq!(
            render_one(&bad, &BTreeMap::new(), &[]),
            "bad.js:1:3: E000 syntax: invalid UTF-8 at byte 2: the subset is UTF-8\n    bytes 2..3\n"
        );
        let known = sources(&[("a.js", "a\n")]);
        let gone = Span::new(Position::new(7, 1), Position::new(7, 2), 40, 41);
        let lost = Diagnostic::new(Code::E000, "a.js", gone, "m");
        assert!(
            render_one(&lost, &known, &[]).ends_with("    bytes 40..41\n"),
            "nor has a line the file does not have"
        );
    }

    #[test]
    fn a_style_finding_shows_what_is_written_and_what_would_be() {
        let known = sources(&[("a.js", "const a = 1;\n")]);
        let fixed = finding(&known, Code::S002, 11, 12)
            .with_fix(";", "")
            .expect("a fix");
        assert_eq!(
            render_one(&fixed, &known, &[]),
            "a.js:1:12: S002 semicolon: what is wrong\n    const a = 1;\n               ^\n    current: \";\"\n    replacement: \"\"\n"
        );
        let lines = finding(&known, Code::S008, 0, 5)
            .with_fix("a\tb", "a\nb")
            .expect("a fix");
        assert!(render_one(&lines, &known, &[])
            .ends_with("    current: \"a\\tb\"\n    replacement: \"a\\nb\"\n"));
        let frozen = finding(&known, Code::S020, 10, 11)
            .with_fix("1", "Object.freeze(1)")
            .expect("a fix");
        assert!(render_one(&frozen, &known, &[])
            .ends_with("    current: \"1\"\n    replacement: \"Object.freeze(1)\" (hand edit)\n"));
        for code in [Code::S021, Code::S030] {
            let by_hand = finding(&known, code, 6, 7);
            assert!(
                render_one(&by_hand, &known, &[]).ends_with("          ^\n    (hand edit)\n"),
                "{code:?}"
            );
        }
        let plain = finding(&known, Code::E138, 6, 7);
        assert!(render_one(&plain, &known, &[]).ends_with("          ^\n"));
    }

    #[test]
    fn a_finding_in_an_export_shows_its_signature_and_its_related_places() {
        let known = sources(&[
            ("a.js", "export const f = (a) => a\nf(1)\n"),
            ("b.js", "f(2)\n"),
        ]);
        let signatures = [
            Signature {
                path: "b.js".to_owned(),
                range: (0, 99),
                text: "other(): int32".to_owned(),
            },
            Signature {
                path: "a.js".to_owned(),
                range: (7, 25),
                text: "f<T>(a: T): T".to_owned(),
            },
        ];
        let inside = finding(&known, Code::E138, 24, 25);
        assert!(
            render_one(&inside, &known, &signatures).ends_with("^\n    signature: f<T>(a: T): T\n")
        );
        let first = finding(&known, Code::E138, 7, 8);
        assert!(render_one(&first, &known, &signatures).contains("signature: f<T>"));
        for (from, to) in [(6, 7), (25, 26), (26, 27)] {
            let outside = finding(&known, Code::E138, from, to);
            assert!(
                !render_one(&outside, &known, &signatures).contains("signature"),
                "{from}"
            );
        }
        let other = known["b.js"].span(2, 3).expect("a span");
        let related = finding(&known, Code::E138, 24, 25)
            .with_related("b.js", other, "passed a `2` here")
            .with_related(
                "a.js",
                known["a.js"].span(28, 29).expect("a span"),
                "and a `1` here",
            );
        assert!(render_one(&related, &known, &signatures).ends_with(
            "    signature: f<T>(a: T): T\n    related: b.js:1:3: passed a `2` here\n    related: a.js:2:3: and a `1` here\n"
        ));
    }

    #[test]
    fn the_findings_are_in_reporting_order_with_the_count_after() {
        let known = sources(&[("a.js", "ab\ncd\n"), ("b.js", "ef\n")]);
        let mut all = Diagnostics::new();
        assert_eq!(summary(&all), "0 errors, 0 style findings\n");
        assert_eq!(
            render(&all, &known, &[], false),
            "0 errors, 0 style findings\n"
        );
        let late = Diagnostic::new(
            Code::S002,
            "b.js",
            known["b.js"].span(0, 1).expect("a span"),
            "third",
        );
        all.push(late);
        all.push(finding(&known, Code::E138, 3, 4).with_related(
            "b.js",
            known["b.js"].span(1, 2).expect("a span"),
            "n",
        ));
        assert_eq!(summary(&all), "1 error, 1 style finding\n");
        all.push(finding(&known, Code::E000, 0, 1));
        all.push(finding(&known, Code::S008, 4, 5));
        assert_eq!(
            render(&all, &known, &[], false),
            "a.js:1:1: E000 syntax: what is wrong\n    ab\n    ^\n\na.js:2:1: E138 type-mismatch: what is wrong\n    cd\n    ^\n    related: b.js:1:2: n\n\na.js:2:2: S008 layout: what is wrong\n    cd\n     ^\n\nb.js:1:1: S002 semicolon: third\n    ef\n    ^\n\n2 errors, 2 style findings\n"
        );
        assert_eq!(
            render(&all, &known, &[], true),
            "2 errors, 2 style findings\n",
            "quiet"
        );
        assert!(
            !render(&all, &known, &[], false).contains('\u{1b}'),
            "no colour"
        );
    }
}
