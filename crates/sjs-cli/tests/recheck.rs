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
