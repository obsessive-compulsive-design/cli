//! The check of a program that goes on from the check before
//! ([`sjs_cli::report::checked_again`], which `sjs lsp` runs at each change): what
//! it finds is what a check from nothing finds, after every edit, though the
//! passes are run again only over the files whose text or types are another.

use sjs_bind::Disk;
use sjs_cli::report::{checked_again, CheckedFile, Kept};
use sjs_diag::{Code, Diagnostics};
use sjs_testkit::corpus::generated;
use sjs_testkit::edits::edit_one;
use sjs_testkit::fs::TempDir;
use sjs_testkit::prng::Rng;
use std::path::{Path, PathBuf};

/// A program on disk, and what is kept of its checks.
struct Checked {
    dir: TempDir,
    base: PathBuf,
    kept: Kept,
}

impl Checked {
    fn new(files: &[(String, String)]) -> Self {
        let dir = TempDir::new("recheck").expect("a temporary directory");
        for (name, text) in files {
            dir.write(name, text).expect("a file");
        }
        let base = std::fs::canonicalize(dir.path()).expect("the program");
        Self {
            dir,
            base,
            kept: Kept::default(),
        }
    }

    fn put(&self, name: &str, text: Option<&str>) {
        match text {
            Some(text) => drop(self.dir.write(name, text).expect("a file")),
            None => std::fs::remove_file(self.base.join(name)).expect("a file to delete"),
        }
    }

    fn check(base: &Path, kept: &mut Kept) -> (Diagnostics, Vec<CheckedFile>) {
        let roots = [base.join("index.js")];
        checked_again(&Disk, base, &roots, kept).expect("it loads")
    }

    /// What the check that goes on finds, held against a check from nothing.
    fn again(&mut self) -> Diagnostics {
        let warm = Self::check(&self.base, &mut self.kept);
        let cold = Self::check(&self.base, &mut Kept::default());
        assert_eq!(warm.1, cold.1, "the files of the program");
        let listed = |found: &Diagnostics| -> Vec<String> {
            let each = found.iter();
            each.map(|d| format!("{}:{} {} {}", d.path, d.span.byte_start, d.code, d.message))
                .collect()
        };
        assert_eq!(listed(&warm.0), listed(&cold.0));
        assert_eq!(warm.0, cold.0);
        warm.0
    }
}

fn owned(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let each = files.iter();
    each.map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

fn codes(found: &Diagnostics, path: &str) -> Vec<Code> {
    let there = found.iter().filter(|found| found.path == path);
    there.map(|found| found.code).collect()
}

#[test]
fn every_edit_is_found_as_a_check_from_nothing_finds_it() {
    let files = generated(500);
    let mut program = Checked::new(&files);
    program.again();
    let mut now: Vec<Option<String>> = files.iter().map(|(_, text)| Some(text.clone())).collect();
    let mut rng = Rng::from_seed(165);
    for _ in 0..40 {
        let at = edit_one(&mut rng, &files, &mut now);
        program.put(&files[at].0, now[at].as_deref());
        program.again();
        // And nothing edited: what was found stands.
        program.again();
    }
}

const OLD: &str = "/**\n * Doubles a number.\n *\n * @param value The number.\n * @returns Twice the number.\n */\nexport function double(value) {\n  return value * 2\n}\n";
const USES: &str =
    "import { double } from \"./lib.js\"\n\n/** Four. */\nexport const FOUR = double(2)\n";

#[test]
fn what_another_file_says_of_its_exports_is_found_in_a_file_that_is_as_it_was() {
    let mut program = Checked::new(&owned(&[("index.js", USES), ("lib.js", OLD)]));
    assert_eq!(codes(&program.again(), "index.js"), []);
    // The export is deprecated: its call in the other file is S030, though that
    // file is as it was, and so are its types.
    let deprecated = OLD.replace(" */", " * @deprecated Use `twice`.\n */");
    program.put("lib.js", Some(&deprecated));
    assert_eq!(codes(&program.again(), "index.js"), [Code::S030]);
    program.put("lib.js", Some(OLD));
    assert_eq!(codes(&program.again(), "index.js"), []);
}

#[test]
fn a_type_that_changes_in_one_file_is_found_in_the_files_it_reaches() {
    let lib = "/**\n * A count.\n *\n * @returns How many.\n */\nexport const count = () => 1\n";
    let index =
        "import { count } from \"./lib.js\"\n\n/** One more. */\nexport const MORE = count() + 1\n";
    let mut program = Checked::new(&owned(&[("index.js", index), ("lib.js", lib)]));
    let first = program.again();
    assert_eq!(codes(&first, "index.js"), []);
    // A text where a number was: adding one to it is an error in the other file.
    program.put("lib.js", Some(&lib.replace("=> 1", "=> \"one\"")));
    let second = program.again();
    assert_ne!(codes(&second, "index.js"), [], "{second:?}");
    // A class more in one file is nothing to the other, and is found where it is.
    let class = format!("{lib}class Spare {{\n  kept = 2\n}}\n");
    program.put("lib.js", Some(&class));
    let third = program.again();
    assert_eq!(codes(&third, "index.js"), []);
    assert!(codes(&third, "lib.js").contains(&Code::E115), "{third:?}");
    program.put("lib.js", Some(lib));
    assert_eq!(program.again(), first);
}

#[test]
fn types_kept_from_a_round_before_are_found_in_a_file_that_is_not_typed_again() {
    let lib = "import { ONE } from \"./one.js\"\n\n/**\n * One more than a number.\n *\n * @param value The number.\n * @returns The number after it.\n */\nexport const next = (value) => value + ONE\n";
    let one = "/** One. */\nexport const ONE = 1\n";
    let calls =
        "import { next } from \"./lib.js\"\n\n/** A word. */\nexport const WORD = next(\"one\")\n";
    let mut program = Checked::new(&owned(&[
        ("index.js", calls),
        ("lib.js", lib),
        ("one.js", one),
    ]));
    // The other file passes a text: adding one to it is an error in this one,
    // which is typed twice, before the call is known and after.
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    // The call is gone: the file is as it was typed first, which the inference
    // kept, so it is not typed again. Its types are another all the same, and
    // what was found of it does not hold.
    program.put("index.js", Some(&calls.replace("next(\"one\")", "\"one\"")));
    assert_eq!(codes(&program.again(), "lib.js"), []);
    program.put("index.js", Some(calls));
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
}

#[test]
fn what_is_passed_for_a_pattern_and_to_what_a_function_gives_is_found_again() {
    let lib = "/**\n * Makes what adds a step.\n *\n * @param options How.\n * @param options.step The step.\n * @returns What adds it.\n */\nexport const make = ({ step }) => {\n  const inner = ({ start }) => start + step\n  return inner\n}\n";
    let index = "import { make } from \"./lib.js\"\n\nconst made = make({ step: 2 })\n\n/** Five. */\nexport const FIVE = made({ start: 3 })\n";
    let mut program = Checked::new(&owned(&[("index.js", index), ("lib.js", lib)]));
    assert_eq!(codes(&program.again(), "lib.js"), []);
    // A text for the start: the sum inside the function the factory gives is an
    // error, in a file that is as it was.
    program.put("index.js", Some(&index.replace("start: 3", "start: \"x\"")));
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    // And for the step, which the pattern of the factory takes.
    program.put("index.js", Some(&index.replace("step: 2", "step: \"y\"")));
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    program.put("index.js", Some(index));
    assert_eq!(codes(&program.again(), "lib.js"), []);
}

#[test]
fn what_a_function_passes_to_its_stand_ins_is_found_again() {
    let lib = "/**\n * Makes what keeps a value.\n *\n * @param options How.\n * @param options.keep Keeps it.\n * @returns What keeps a start.\n */\nexport const make = ({ keep }) => {\n  const inner = ({ start }) => {\n    keep(start)\n    return start\n  }\n  return inner\n}\n\n/**\n * Adds a step.\n *\n * @param step The step.\n * @returns What adds it.\n */\nexport const adder = (step) => (start) => start + step\n";
    let index = "import { adder, make } from \"./lib.js\"\n\nconst seen = [0]\nconst made = make(\n  {\n    keep: (item) => {\n      seen.push(item)\n    },\n  },\n)\n\n/** One. */\nexport const ONE = made({ start: 1 }) + adder(2)(3)\n";
    let mut program = Checked::new(&owned(&[("index.js", index), ("lib.js", lib)]));
    let first = program.again();
    // A text where the stand-in was passed a number: what it is typed as is
    // another, in a file that is as it was, and so is what is found of it.
    program.put("index.js", Some(&index.replace("start: 1", "start: \"x\"")));
    assert_ne!(program.again(), first);
    // And for the arrow a function gives where it is written.
    program.put(
        "index.js",
        Some(&index.replace("adder(2)(3)", "adder(2)(\"y\")")),
    );
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    program.put("index.js", Some(index));
    assert_eq!(program.again(), first);
}

#[test]
fn what_is_passed_through_a_namespace_and_arrows_deep_is_found_again() {
    let lib = "/**\n * Adds in three steps.\n *\n * @param first The first.\n * @returns What takes the second.\n */\nexport const curry = (first) => ({ second }) => (third) => first + second + third\n";
    let index = "import * as lib from \"./lib.js\"\n\n/** Six. */\nexport const SIX = lib.curry(1)({ second: 2 })(3)\n";
    let mut program = Checked::new(&owned(&[("index.js", index), ("lib.js", lib)]));
    let first = program.again();
    assert_eq!(codes(&first, "lib.js"), []);
    // A text for the pattern two arrows deep, and then for the last arrow: the
    // sum is an error in a file that is as it was.
    program.put(
        "index.js",
        Some(&index.replace("second: 2", "second: \"x\"")),
    );
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    program.put("index.js", Some(&index.replace("(3)", "(\"y\")")));
    assert_eq!(codes(&program.again(), "lib.js"), [Code::E138]);
    program.put("index.js", Some(index));
    assert_eq!(program.again(), first);
}
