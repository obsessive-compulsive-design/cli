//! STORIES.md US-117: what depends on the flags of a regex, and what a match is
//! (SPEC.md §2, §6.1).

use sjs_bind::bind;
use sjs_diag::SourceFile;
use sjs_infer::{check_expressions, infer_bindings, Facts};
use sjs_syntax::parse;
use sjs_types::{ClassId, Printer, Types};

struct Checked {
    /// `name: type` of each declaration that has a type.
    types: Vec<(String, String)>,
    /// `CODE @line:column` of each finding.
    found: Vec<String>,
    messages: Vec<String>,
}

impl Checked {
    /// The type of the declaration `name`: `?` for one that has none.
    fn of(&self, name: &str) -> &str {
        let found = self.types.iter().find(|(declared, _)| declared == name);
        found.map_or("?", |(_, ty)| ty.as_str())
    }
}

fn checked(text: &str) -> Checked {
    let source = SourceFile::new("a.js", text.as_bytes().to_vec()).expect("utf-8");
    let (tree, _) = parse(&source);
    let (bindings, _) = bind(&source, &tree);
    let mut types = Types::new();
    let facts = infer_bindings(&source, &tree, &bindings, &Facts::default(), &mut types);
    let diagnostics = check_expressions(&source, &tree, &bindings, &facts, &mut types);
    let name = |class: ClassId| facts.class_names.get(&class).cloned().unwrap_or_default();
    let printer = Printer::new(&types, &name);
    let declared = facts.declarations.iter();
    // What the ambient library declares is no declaration of the file.
    let types = declared
        .filter_map(|(&at, &ty)| {
            Some((
                bindings.declarations.get(at)?.name.clone(),
                printer.print(ty),
            ))
        })
        .collect();
    let found = diagnostics
        .iter()
        .map(|d| {
            format!(
                "{:?} @{}:{}",
                d.code, d.span.start.line, d.span.start.column
            )
        })
        .collect();
    let messages = diagnostics.iter().map(|d| d.message.clone()).collect();
    Checked {
        types,
        found,
        messages,
    }
}

const NONE: [&str; 0] = [];

/// A text, and a regex of each kind: none of the flags that matter, `g`, and `y`.
const HEAD: &str = "const text = `${Math.random()}`\nconst plain = /(a)(?<name>b)?/v\nconst every = /a/gv\nconst sticky = /a/yv\n";

fn found(body: &str) -> Vec<String> {
    checked(&format!("{HEAD}{body}")).found
}

#[test]
fn every_match_is_asked_of_a_regex_with_g() {
    let c = checked(&format!("{HEAD}const a = text.matchAll(plain)\nconst b = text.replaceAll(plain, \"x\")\nconst d = text.matchAll(sticky)\nconst e = text.matchAll(/b/iv)\n"));
    assert_eq!(
        c.found,
        ["E002 @5:25", "E002 @6:27", "E002 @7:25", "E002 @8:25"]
    );
    assert_eq!(
        [&c.messages[0], &c.messages[2]],
        [
            "`matchAll` takes a regex with the `g` flag, and this one has `v`: it throws without it (SPEC.md §2)",
            "`matchAll` takes a regex with the `g` flag, and this one has `yv`: it throws without it (SPEC.md §2)"
        ]
    );
    assert_eq!(
        found("const a = text.matchAll(every)\nconst b = text.replaceAll(every, \"x\")\nconst d = text.replaceAll(\"a\", \"x\")\nconst e = text.split(every)\nconst g = text.replace(plain, \"x\")\nconst h = text.match(plain)\nconst i = plain.test(text)\nconst j = text.search(sticky)\n"),
        NONE,
        "what takes any regex, and a text for a pattern"
    );
    // One regex used both ways: the use that needs the flag is the one refused.
    assert_eq!(
        found("const both = /a/v\nconst a = both.test(text)\nconst b = text.matchAll(both)\n"),
        ["E002 @7:25"]
    );
}

#[test]
fn the_flags_of_a_regex_go_where_it_goes() {
    assert_eq!(
        found("function all(pattern) {\n  return text.matchAll(pattern)\n}\nexport const r = all(plain)\n"),
        ["E002 @6:24"],
        "through a parameter"
    );
    assert_eq!(
        found("function all(pattern) {\n  return text.matchAll(pattern)\n}\nexport const r = all(every)\n"),
        NONE
    );
    assert_eq!(
        found("const flag = Math.random() < 0.5\nconst either = flag ? every : plain\nconst a = text.matchAll(either)\nconst b = (flag ? every : sticky).lastIndex\n"),
        ["E002 @7:25"],
        "one of two that lacks it"
    );
    // What is no regex, and a `matchAll` that is no string's, are not judged.
    assert_eq!(
        found("class Finder {\n  matchAll(pattern) {\n    return pattern\n  }\n  lastIndex = 0\n}\nconst finder = new Finder()\nconst a = finder.matchAll(plain)\nconst b = finder.lastIndex\nconst d = text.matchAll(later())\nconst e = text.matchAll()\n"),
        NONE
    );
}

#[test]
fn last_index_is_read_of_a_regex_that_moves_it() {
    let c = checked(&format!("{HEAD}const a = plain.lastIndex\nconst b = every.lastIndex\nconst d = sticky.lastIndex\nconst e = plain.flags\nconst g = later().lastIndex\n"));
    assert_eq!(c.found, ["E002 @5:17"]);
    assert_eq!(
        c.messages,
        ["`lastIndex` is read of a regex with the flags `v`: only `g` and `y` move it (SPEC.md §2)"]
    );
    assert_eq!([c.of("a"), c.of("b")], ["int32", "int32"]);
    // Read where it is assigned to something, and first in what it is part of.
    assert_eq!(
        found("let n = 0\nn = plain.lastIndex\nconst s = plain.lastIndex + 1\n"),
        ["E002 @6:11", "E002 @7:17"]
    );
}

#[test]
fn a_match_is_told_from_null_before_it_is_read() {
    let c = checked(&format!(
        "{HEAD}const m = plain.exec(text)\nconst a = m.groups\nconst b = m[0]\n"
    ));
    assert_eq!(c.found, ["E137 @6:13", "E137 @7:13"]);
    let c = checked(&format!("{HEAD}const m = plain.exec(text)\nfunction f() {{\n  if (m === null) {{\n    return \"\"\n  }}\n  const whole = m[0]\n  const first = m[1]\n  const second = m[2]\n  const named = m.groups.name\n  const at = m.index\n  return whole\n}}\nexport const r = f()\n"));
    assert_eq!(c.found, NONE);
    assert_eq!(
        ["whole", "first", "second", "named", "at"].map(|name| c.of(name).to_owned()),
        [
            "string",
            "string | undefined",
            "string | undefined",
            "string | undefined",
            "int32"
        ],
        "the whole match is there; a group may have matched nothing"
    );
    // A group the regex does not have.
    assert_eq!(
        found("const m = plain.exec(text)\nconst a = m === null ? \"\" : m[3]\n"),
        ["E137 @6:31"]
    );
}
