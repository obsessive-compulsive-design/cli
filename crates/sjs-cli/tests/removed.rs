//! STORIES.md US-122: the fixtures under `tests/conformance/06-ambient/members` are
//! generated from the checker's own tables of the members it removes from values of
//! the built-in types (`sjs_infer::removed_members`), one use per member, so tables and
//! fixtures cannot drift: this test fails when they differ, and
//! `SJS_UPDATE_SNAPSHOTS=1` writes them anew. The conformance harness then holds the
//! compiler to each of them.

use sjs_infer::{removed_members, Removed, Use};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot::Mode;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/06-ambient/members")
}

/// A built-in type: a value of it, and a use of a member it keeps.
struct Kind {
    on: &'static str,
    subject: &'static str,
    kept: &'static str,
}

const KINDS: [Kind; 6] = [
    Kind {
        on: "string",
        subject: "\"text\"",
        kept: "subject.slice(1)",
    },
    Kind {
        on: "function",
        subject: "() => 1",
        kept: "subject()",
    },
    Kind {
        on: "Date",
        subject: "new Date(0)",
        kept: "subject.getTime()",
    },
    Kind {
        on: "RegExp",
        subject: "/a/v",
        kept: "subject.test(\"a\")",
    },
    Kind {
        on: "array",
        subject: "[2, 1]",
        kept: "subject.push(3)",
    },
    Kind {
        on: "Promise",
        subject: "Promise.resolve(1)",
        kept: "await subject",
    },
];

const HEAD: &str = "// Generated from the checker's tables of removed members, not written by hand:\n// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed\n";

/// The slug of a code, as an `// expect:` line writes it.
fn slug(removed: &Removed) -> &'static str {
    match removed.how {
        Use::Called if removed.on == "Promise" => "E128 then-chain",
        Use::Called | Use::Assigned => "E133 removed-global-or-member",
    }
}

/// A fixture as its kind spells it: a string is a primitive, and a constant of the
/// module that is one is named in upper case (SPEC.md §8.3).
fn spelled(on: &str, text: &str) -> String {
    if on == "string" {
        text.replace("subject", "SUBJECT")
    } else {
        text.to_owned()
    }
}

/// The fixture of the removed members of a kind, by the code they are refused with.
fn refused(kind: &Kind, members: &[&Removed]) -> String {
    let mut head = String::new();
    let mut body = format!("const subject = {}\n", kind.subject);
    for (at, removed) in members.iter().enumerate() {
        // A use that is exported has its doc comment above it (SPEC.md §8.4).
        let doc = match removed.how {
            Use::Called => format!("/** Use {}. */\n", at + 1),
            Use::Assigned => String::new(),
        };
        let row = members.len() + 5 + (2 + doc.lines().count()) * at + doc.lines().count();
        let (before, after) = match removed.how {
            // In an array: a binding is named by what it holds (SPEC.md §8.3).
            Use::Called => (format!("export const use{} = [subject.", at + 1), "()]"),
            Use::Assigned => ("subject.".to_owned(), " = 0"),
        };
        let column = before.len() + 1;
        writeln!(head, "// expect: {} @{row}:{column}", slug(removed)).expect("a string");
        writeln!(body, "\n{doc}{before}{}{after}", removed.member).expect("a string");
    }
    format!("{head}{HEAD}{body}")
}

/// The fixtures of the list: path beneath the directory, and text.
fn generated(all: &[Removed]) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for kind in &KINDS {
        let own: Vec<&Removed> = all.iter().filter(|removed| removed.on == kind.on).collect();
        let pass = format!(
            "{HEAD}const subject = {}\n\n/** Use 1. */\nexport const use1 = [{}]\n",
            kind.subject, kind.kept
        );
        // A file is named in lower case (SPEC.md §8.3).
        let file = kind.on.to_lowercase();
        files.insert(format!("pass/{file}.js"), spelled(kind.on, &pass));
        // Each use is refused whether or not another is: one fixture per way of use.
        for (name, how) in [("", Use::Called), ("-assigned", Use::Assigned)] {
            let used: Vec<&Removed> = own.iter().copied().filter(|r| r.how == how).collect();
            let code = used.first().map(|removed| &slug(removed)[..4]);
            if let Some(code) = code {
                let path = format!("{code}/{file}{name}.js");
                files.insert(path, spelled(kind.on, &refused(kind, &used)));
            }
        }
    }
    files
}

/// The files beneath `directory`, one level down: path and text.
fn on_disk(directory: &Path) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let entries = |path: &Path| fs::read_dir(path).into_iter().flatten().flatten();
    for group in entries(directory) {
        for file in entries(&group.path()) {
            let path = format!(
                "{}/{}",
                group.file_name().to_string_lossy(),
                file.file_name().to_string_lossy()
            );
            files.insert(path, fs::read_to_string(file.path()).expect("a fixture"));
        }
    }
    files
}

/// Makes the files beneath `directory` exactly `files`.
fn write(directory: &Path, files: &BTreeMap<String, String>) {
    for stale in on_disk(directory)
        .keys()
        .filter(|path| !files.contains_key(*path))
    {
        fs::remove_file(directory.join(stale)).expect("a stale fixture is removed");
    }
    for (path, text) in files {
        let path = directory.join(path);
        fs::create_dir_all(path.parent().expect("a directory")).expect("the directory");
        fs::write(path, text).expect("the fixture");
    }
}

#[test]
fn the_fixtures_of_the_removed_members_are_the_ones_on_disk() {
    let files = generated(&removed_members());
    let scratch = TempDir::new("us122").expect("a temporary directory");
    scratch.write("pass/stale.js", "").expect("a stale file");
    let update = Mode::from_env() == Mode::Update;
    let targets = [scratch.path().to_path_buf(), fixtures()];
    for target in targets.iter().take(1 + usize::from(update)) {
        write(target, &files);
    }
    assert!(on_disk(scratch.path()) == files, "writing is exact");
    let stored = on_disk(&fixtures());
    let differing: Vec<&String> = files
        .iter()
        .filter(|(path, text)| stored.get(*path) != Some(*text))
        .map(|(path, _)| path)
        .chain(stored.keys().filter(|path| !files.contains_key(*path)))
        .collect();
    assert!(
        differing.is_empty(),
        "the fixtures differ from the checker's tables; regenerate them with SJS_UPDATE_SNAPSHOTS=1: {differing:?}"
    );
}

#[test]
fn every_removed_member_is_in_a_fixture() {
    let all = removed_members();
    let files = generated(&all);
    for removed in &all {
        assert!(
            KINDS.iter().any(|kind| kind.on == removed.on),
            "{}: a type with no value to try it on",
            removed.on
        );
        let used = match removed.how {
            Use::Called => format!("subject.{}()]\n", removed.member),
            Use::Assigned => format!("\nsubject.{} = 0\n", removed.member),
        };
        let used = spelled(removed.on, &used);
        let holding = files.values().filter(|text| text.contains(&used)).count();
        assert_eq!(holding, 1, "{}.{}", removed.on, removed.member);
    }
    let text = |path: &str| files.get(path).cloned().unwrap_or_default();
    assert!(text("E133/string.js").starts_with("// expect: E133 removed-global-or-member @22:30\n"));
    assert!(text("E133/string.js").contains("\nexport const use1 = [SUBJECT.substr()]\n"));
    assert_eq!(
        text("E133/array-assigned.js"),
        format!("// expect: E133 removed-global-or-member @6:9\n{HEAD}const subject = [2, 1]\n\nsubject.length = 0\n")
    );
    assert!(text("E133/regexp-assigned.js").contains("subject.lastIndex = 0\n"));
    assert!(text("E128/promise.js").contains("use3 = [subject.finally()]\n"));
    assert!(text("E133/function.js").contains("use3 = [subject.bind()]\n"));
    assert!(text("pass/date.js").ends_with("export const use1 = [subject.getTime()]\n"));
    assert_eq!(files.len(), 14, "six kept, six called, two assigned");
}
