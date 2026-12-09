//! STORIES.md US-122: the members removed from values of the built-in types
//! (SPEC.md §6.1, §12).

use sjs_bind::bind;
use sjs_diag::{Code, SourceFile};
use sjs_infer::{check_expressions, infer_bindings, removed_members, Facts, Removed, Use};
use sjs_syntax::parse;
use sjs_types::Types;

const NONE: [&str; 0] = [];

const HEAD: &str = "const flag = Math.random() < 0.5\nconst text = flag ? \"a\" : \"b\"\nconst date = new Date(0)\nconst re = /a/v\nconst list = [1, 2]\nconst run = () => 1\nconst cut = { substr: (from) => from, getFullYear: () => 1 }\n";

/// `CODE @line:column text: message` of each finding of a file that starts with
/// a value of each built-in type.
fn told(body: &str) -> Vec<String> {
    let text = format!("{HEAD}{body}");
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    diagnostics
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{} {}: {}",
                d.code,
                d.span.start.line,
                d.span.start.column,
                source.slice(&d.span).unwrap_or_default(),
                d.message
            )
        })
        .collect()
}

/// The findings without their messages.
fn found(body: &str) -> Vec<String> {
    let cut = |told: String| {
        told.split_once(": ")
            .map_or(String::new(), |(at, _)| at.to_owned())
    };
    told(body).into_iter().map(cut).collect()
}

#[test]
fn the_list_is_every_member_the_checker_removes() {
    let all = removed_members();
    let of = |on: &str, how: Use| -> Vec<&str> {
        let own = all.iter().filter(|r| r.on == on && r.how == how);
        own.map(|removed| removed.member).collect()
    };
    assert_eq!(of("string", Use::Called).len(), 16);
    assert_eq!(
        of("string", Use::Called)[..3],
        ["substr", "charCodeAt", "localeCompare"]
    );
    assert_eq!(
        of("function", Use::Called),
        ["call", "apply", "bind", "prototype"]
    );
    assert_eq!(of("Date", Use::Called).len(), 27);
    assert_eq!(of("RegExp", Use::Called), ["compile"]);
    assert_eq!(of("RegExp", Use::Assigned), ["lastIndex"]);
    assert_eq!(of("array", Use::Called), ["sort", "toSorted"]);
    assert_eq!(of("array", Use::Assigned), ["length"]);
    assert_eq!(of("Promise", Use::Called), ["then", "catch", "finally"]);
    assert_eq!(all.len(), 55);
    let chained = |removed: &&Removed| removed.code == Code::E128;
    assert_eq!(all.iter().filter(chained).count(), 3);
    assert!(all
        .iter()
        .all(|r| (r.code == Code::E128) == (r.on == "Promise")));
    assert!(all
        .iter()
        .all(|r| [Code::E128, Code::E133].contains(&r.code)));
}

#[test]
fn every_member_of_the_list_is_refused_where_it_is_used() {
    for removed in removed_members() {
        let subject = match removed.on {
            "string" => "text",
            "function" => "run",
            "Date" => "date",
            "RegExp" => "re",
            "array" => "list",
            _ => "Promise.resolve(1)",
        };
        let body = match removed.how {
            Use::Called => format!("const a = {subject}.{}()\n", removed.member),
            Use::Assigned => format!("{subject}.{} = 0\n", removed.member),
        };
        let column = body.find(removed.member).unwrap_or_default() + 1;
        let expected = format!("{:?} @8:{column} {}", removed.code, removed.member);
        assert_eq!(found(&body), [expected], "{body}");
    }
}

#[test]
fn a_removed_member_is_removed_called_or_not() {
    assert_eq!(
        told("const a = text.substr\nconst b = text.big()\n"),
        [
            "E133 @8:16 substr: `substr` is removed: write `slice` or `substring` (SPEC.md §6.1)",
            "E133 @9:16 big: `big` is removed: write a template (SPEC.md §6.1)"
        ]
    );
    assert_eq!(
        told("const a = run.bind(undefined)\nconst b = run.prototype\n"),
        [
            "E133 @8:15 bind: `bind` is removed: write an arrow that makes the call (SPEC.md §12)",
            "E133 @9:15 prototype: `prototype` is removed: write a class, which says what its instances have (SPEC.md §12)"
        ]
    );
    assert_eq!(
        told("const a = date.getYear\n"),
        ["E133 @8:16 getYear: `getYear` is removed from `Date` (SPEC.md §6.1)"]
    );
}

#[test]
fn what_one_member_of_a_union_removes_is_removed() {
    assert_eq!(
        found("const a = flag ? text : cut\nconst b = a.substr(1)\nconst c = flag ? cut : text\nconst d = c.substr(1)\n"),
        ["E133 @9:13 substr", "E133 @11:13 substr"],
        "whichever comes first"
    );
    assert_eq!(
        found("const a = flag ? 1 : date\nconst b = a.getFullYear()\nconst c = flag ? cut : date\nconst d = c.getFullYear()\nconst e = flag ? date : re\nconst g = e.compile()\n"),
        [
            "E133 @9:13 getFullYear",
            "E133 @11:13 getFullYear",
            "E133 @13:13 compile"
        ],
        "not E137 for the member that never had it"
    );
    assert_eq!(
        found("const a = flag ? text : list\na.length = 0\nconst b = flag ? [1] : [\"b\"]\nconst c = b.toSorted()\n"),
        ["E133 @9:3 length", "E133 @11:13 toSorted"]
    );
}

#[test]
fn what_is_kept_and_what_only_looks_removed_is_fine() {
    assert_eq!(
        found("const a = cut.substr(1) + cut.getFullYear()\nconst b = text.slice(1)\nconst c = date.getTime() + run()\nconst d = flag ? text : [text]\nconst e = [d.at(0), d.length]\nconst g = { call: 1, bind: 2 }\nconst h = g.call + g.bind\nconst i = [\"b\", \"a\"].toSorted()\nexport const out = [a, b, c, e, h, i, re.test(text), list.length]\n"),
        NONE,
        "a key of a shape is no member of a built-in type"
    );
    assert_eq!(
        found("const a = text.nope\nconst b = run.nope\n"),
        ["E137 @8:16 nope"],
        "what a string never had is missing, not removed"
    );
}
