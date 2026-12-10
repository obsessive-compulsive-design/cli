//! STORIES.md US-138: `sjs build` (SPEC.md §7, §13.2).

use sjs_cli::{run_in, EXIT_ERRORS, EXIT_INTERNAL, EXIT_OK, EXIT_USAGE};
use sjs_diag::{ReportDocument, TypesDocument};
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

const ONE: &str = "/** One. */\nexport const ONE = 1\n";
const INDEX: &str =
    "import { ONE } from \"./lib/one.js\"\n\n/** Two. */\nexport const TWO = ONE + 1\n";

/// A project with `src/index.js` and the files given.
fn project(index: &str, others: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new("build").expect("a temporary directory");
    dir.write("src/index.js", index).expect("the root");
    for (path, text) in others {
        dir.write(path, text).expect("a file");
    }
    dir
}

/// The exit code of `sjs` with these arguments in the project, and what it printed.
fn sjs(dir: &TempDir, list: &[&str]) -> (u8, String, String) {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in(args, dir.path(), &mut out, &mut err);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
    (code, text(out), text(err))
}

/// The files beneath a directory, by path, with `/`.
fn names(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path.strip_prefix(dir).expect("beneath").to_string_lossy();
                found.push(name.replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_clean_program_is_copied_byte_for_byte_with_its_report_and_its_types() {
    let dir = project(INDEX, &[("src/lib/one.js", ONE)]);
    assert_eq!(
        sjs(&dir, &["build"]),
        (
            EXIT_OK,
            "0 errors, 0 style findings\n".to_owned(),
            String::new()
        )
    );
    let dist = dir.path().join("dist");
    assert_eq!(
        names(&dist),
        [
            "report.json",
            "src/index.js",
            "src/lib/one.js",
            "types.json"
        ],
        "at the same paths"
    );
    for copied in ["src/index.js", "src/lib/one.js"] {
        assert_eq!(
            fs::read(dist.join(copied)).expect("the copy"),
            fs::read(dir.path().join(copied)).expect("the source"),
            "{copied}: a diff between a source and its copy is empty"
        );
    }
    let report = fs::read_to_string(dist.join("report.json")).expect("the report");
    let report = ReportDocument::from_json(&report).expect("a report");
    assert_eq!((report.diagnostics.len(), report.modules.len()), (0, 2));
    let types = fs::read_to_string(dist.join("types.json")).expect("the types");
    let types = TypesDocument::from_json(&types).expect("the types");
    let paths: Vec<&str> = types
        .modules
        .iter()
        .map(|module| module.path.as_str())
        .collect();
    assert_eq!(paths, ["src/index.js", "src/lib/one.js"]);
    let left: Vec<String> = names(dir.path())
        .into_iter()
        .filter(|name| name.contains(".tmp"))
        .collect();
    assert_eq!(left, [""; 0], "no temporary directory is left");
}

#[test]
fn an_error_leaves_the_report_alone_in_place_of_the_last_build() {
    let dir = project(INDEX, &[("src/lib/one.js", ONE)]);
    assert_eq!(sjs(&dir, &["build"]).0, EXIT_OK);
    fs::write(
        dir.path().join("src/lib/one.js"),
        "/** One. */\nexport const ONE = 1\nvar x = 2\n",
    )
    .expect("a change");
    let (code, out, err) = sjs(&dir, &["build"]);
    assert_eq!((code, err.as_str()), (EXIT_ERRORS, ""));
    assert!(
        out.starts_with("src/lib/one.js:3:1: E000 syntax: "),
        "{out}"
    );
    assert_eq!(
        names(&dir.path().join("dist")),
        ["report.json"],
        "no partial output"
    );
    let report = fs::read_to_string(dir.path().join("dist/report.json")).expect("the report");
    assert!(report.contains("\"code\": \"E000\""));
}

#[test]
fn json_prints_the_report_that_is_written() {
    let dir = project(INDEX, &[("src/lib/one.js", ONE)]);
    let (code, out, _) = sjs(&dir, &["build", "--json", "--out", "built"]);
    assert_eq!(code, EXIT_OK);
    let written = fs::read_to_string(dir.path().join("built/report.json")).expect("the report");
    assert_eq!(out, written, "the same document, and nothing else");
    assert!(
        !dir.path().join("dist").exists(),
        "`--out` names where it goes"
    );
    assert_eq!(
        sjs(&dir, &["build", "--quiet", "--out", "built"]).1,
        "0 errors, 0 style findings\n"
    );
}

#[test]
fn out_may_be_inside_the_source_tree_and_never_where_a_source_is() {
    let dir = project(INDEX, &[("src/lib/one.js", ONE)]);
    assert_eq!(sjs(&dir, &["build", "--out", "src/out"]).0, EXIT_OK);
    assert_eq!(
        names(&dir.path().join("src/out")),
        [
            "report.json",
            "src/index.js",
            "src/lib/one.js",
            "types.json"
        ]
    );
    for out in ["src", "src/lib", "."] {
        let (code, printed, err) = sjs(&dir, &["build", "--out", out]);
        assert_eq!((code, printed.as_str()), (EXIT_USAGE, ""), "{out}");
        assert!(
            err.starts_with("sjs build: --out ") && err.contains(" holds the source src/"),
            "{err}"
        );
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("src/lib/one.js")).expect("the source"),
        ONE
    );
}

#[test]
fn a_source_is_copied_as_it_is_whatever_the_style_findings() {
    let crlf = "/** One. */\r\nexport const ONE = 1\r\n";
    let dir = project(INDEX, &[("src/lib/one.js", crlf)]);
    let (code, out, _) = sjs(&dir, &["build"]);
    assert_eq!(code, EXIT_OK, "a style finding never fails a build");
    assert!(out.contains("src/lib/one.js:1:12: S008 layout: "), "{out}");
    assert_eq!(
        fs::read(dir.path().join("dist/src/lib/one.js")).expect("the copy"),
        crlf.as_bytes(),
        "nothing is rewritten"
    );
}

#[test]
fn a_json_module_is_copied() {
    let index = "import data from \"./data.json\" with { type: \"json\" }\n\n/** What the file holds. */\nexport const held = [data]\n";
    let dir = project(index, &[("src/data.json", "{ \"a\": [1, 2] }\n")]);
    assert_eq!(sjs(&dir, &["build"]).0, EXIT_OK);
    assert_eq!(
        fs::read_to_string(dir.path().join("dist/src/data.json")).expect("the copy"),
        "{ \"a\": [1, 2] }\n"
    );
}

#[cfg(unix)]
#[test]
fn a_mode_is_kept_and_a_link_is_copied_as_the_file_it_names() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(
        "import { ONE } from \"./one.js\"\n\n/** Two. */\nexport const TWO = ONE + 1\n",
        &[("elsewhere/real.js", ONE)],
    );
    std::os::unix::fs::symlink(
        dir.path().join("elsewhere/real.js"),
        dir.path().join("src/one.js"),
    )
    .expect("a link");
    let root = dir.path().join("src/index.js");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o750)).expect("a mode");
    let (code, _, err) = sjs(&dir, &["build"]);
    assert_eq!(code, EXIT_OK, "{err}");
    let dist = dir.path().join("dist");
    let copied: Vec<String> = names(&dist)
        .into_iter()
        .filter(|name| !name.ends_with("json"))
        .collect();
    assert_eq!(copied.len(), 2, "{copied:?}");
    let mode = |path: &Path| fs::metadata(path).expect("a file").permissions().mode() & 0o777;
    assert_eq!(mode(&dist.join("src/index.js")), 0o750);
    for copy in copied {
        let copy = dist.join(copy);
        assert!(!fs::symlink_metadata(&copy)
            .expect("a file")
            .file_type()
            .is_symlink());
        let text = fs::read_to_string(&copy).expect("text");
        assert!(text == ONE || text.contains("TWO"), "{text}");
    }
}

#[cfg(unix)]
#[test]
fn a_root_that_cannot_be_read_and_an_output_that_cannot_be_written_are_internal_failures() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(
        INDEX,
        &[("src/lib/one.js", ONE), ("dist/old.txt", "the last build")],
    );
    let root = dir.path().join("src/index.js");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).expect("permissions");
    let (code, out, err) = sjs(&dir, &["build"]);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o644)).expect("permissions");
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
    assert_eq!(
        names(&dir.path().join("dist")),
        ["old.txt"],
        "the last build is as it was"
    );
    // A directory nothing can be made in.
    fs::create_dir(dir.path().join("locked")).expect("a directory");
    fs::set_permissions(dir.path().join("locked"), fs::Permissions::from_mode(0o555))
        .expect("permissions");
    let (code, out, err) = sjs(&dir, &["build", "--out", "locked/dist"]);
    fs::set_permissions(dir.path().join("locked"), fs::Permissions::from_mode(0o755))
        .expect("permissions");
    assert_eq!((code, out.as_str()), (EXIT_INTERNAL, ""), "{err}");
    assert!(err.starts_with("sjs: internal failure: "), "{err}");
}

/// A stream that is closed: every write fails.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("stream is closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn what_cannot_be_printed_is_an_internal_failure() {
    use std::io::Write as _;
    let dir = project(INDEX, &[("src/lib/one.js", ONE)]);
    let mut err = Vec::new();
    let code = run_in(
        vec![OsString::from("build")],
        dir.path(),
        &mut Closed,
        &mut err,
    );
    assert_eq!(code, EXIT_INTERNAL);
    let mut out = Vec::new();
    let args = ["build", "--out", "src"]
        .iter()
        .map(OsString::from)
        .collect();
    assert_eq!(
        run_in(args, dir.path(), &mut out, &mut Closed),
        EXIT_INTERNAL
    );
    assert!(Closed.flush().is_ok());
}
