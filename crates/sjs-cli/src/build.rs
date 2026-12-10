//! `sjs build` (US-138, SPEC.md §7, §13.2): the full check, and then the program as
//! it is: every module copied byte for byte to `--out` at its path in the project,
//! with `report.json` and `types.json` beside them. Nothing is rewritten, so a diff
//! between a source and its copy is empty.
//!
//! When any finding is an error, `--out` holds `report.json` alone. Either way the
//! directory is written whole under a temporary name beside `--out` and renamed into
//! place: a build that fails on the way leaves what was there before as it was.

use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use sjs_bind::Disk;

use crate::exit::Outcome;
use crate::lint::{printed, unloaded};
use crate::options::Options;
use crate::report::{built_program, Built};

/// What a file of the output is made of.
pub(crate) enum From<'a> {
    /// This text.
    Text(&'a str),
    /// The bytes of this file, with its mode.
    Copy(&'a Path),
}

/// Writes one file of the output, with the directories it is in: a copy is the bytes
/// of what the path names (of the file a link points at), with its permissions.
pub(crate) fn put(to: &Path, from: &From<'_>) -> io::Result<()> {
    let holder = to.parent().unwrap_or(to);
    fs::create_dir_all(holder).and_then(|()| match from {
        From::Text(text) => fs::write(to, text),
        From::Copy(source) => fs::read(source)
            .and_then(|bytes| fs::write(to, bytes))
            .and_then(|()| fs::metadata(source))
            .and_then(|metadata| fs::set_permissions(to, metadata.permissions())),
    })
}

/// A path of the project inside the output: its names, and nothing that would lead
/// out of it.
fn inside(name: &str) -> PathBuf {
    let parts = Path::new(name).components().filter_map(|part| match part {
        Component::Normal(part) => Some(part),
        _ => None,
    });
    parts.collect()
}

/// Writes the output of a build into `temp`: the report, and when nothing is an
/// error the types and a copy of every module.
pub(crate) fn write_tree(
    temp: &Path,
    built: &Built,
    errors: bool,
    put: &dyn Fn(&Path, &From<'_>) -> io::Result<()>,
) -> io::Result<()> {
    let report = built.document.to_json();
    put(&temp.join("report.json"), &From::Text(&report))?;
    if errors {
        return Ok(());
    }
    put(&temp.join("types.json"), &From::Text(&built.types))?;
    built
        .modules
        .iter()
        .try_for_each(|(source, name)| put(&temp.join(inside(name)), &From::Copy(source)))
}

/// Puts `temp` in the place of `out`: what was there is removed first.
fn replace(temp: &Path, out: &Path) -> io::Result<()> {
    let cleared = if out.symlink_metadata().is_ok() {
        fs::remove_dir_all(out)
    } else {
        Ok(())
    };
    cleared.and_then(|()| fs::rename(temp, out))
}

/// Builds `built` into `out`, through a directory beside it that is renamed over it;
/// on any failure that directory is removed and `out` is as it was.
pub(crate) fn build_into(
    out: &Path,
    built: &Built,
    errors: bool,
    put: &dyn Fn(&Path, &From<'_>) -> io::Result<()>,
) -> io::Result<()> {
    let name = out.file_name().unwrap_or_default().to_string_lossy();
    let temp = out.with_file_name(format!(".{name}.sjs-{}.tmp", std::process::id()));
    let holder = out.parent().unwrap_or(out);
    // What an earlier build that was killed left behind is in the way.
    let stale = if temp.symlink_metadata().is_ok() {
        fs::remove_dir_all(&temp)
    } else {
        Ok(())
    };
    let made = stale
        .and_then(|()| fs::create_dir_all(holder))
        .and_then(|()| fs::create_dir(&temp))
        .and_then(|()| write_tree(&temp, built, errors, put))
        .and_then(|()| replace(&temp, out));
    if made.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    made
}

/// Runs `sjs build` over the roots of `options`, paths printed relative to `cwd`.
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let built =
        built_program(&Disk, &base, &options.entries, false).map_err(|failed| unloaded(&failed))?;
    let out = options.out.clone().unwrap_or(base.join("dist"));
    // The output replaces what `--out` names: that is never where a source is.
    let resolved = fs::canonicalize(&out).unwrap_or(out.clone());
    let source = built
        .modules
        .iter()
        .find(|(path, _)| path.starts_with(&resolved));
    if let Some((_, name)) = source {
        writeln!(
            stderr,
            "sjs build: --out {} holds the source {name}: the output would replace it",
            out.display()
        )?;
        return Ok(Outcome::Usage);
    }
    let (text, errors) = printed(options, &built.document, &built.files);
    build_into(&out, &built, errors, &put)?;
    stdout.write_all(text.as_bytes())?;
    Ok(Outcome::Checked { errors })
}

#[cfg(test)]
mod tests {
    use super::{build_into, inside, put, From};
    use crate::report::built_program;
    use sjs_bind::Disk;
    use sjs_testkit::fs::TempDir;
    use std::cell::Cell;
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    const CLEAN: &str = "/** One. */\nexport const ONE = 1\n";

    /// The files beneath a directory, each with its text, by path.
    fn tree(dir: &Path) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(at) = pending.pop() {
            for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let name = path.strip_prefix(dir).expect("beneath").to_string_lossy();
                    let text = fs::read_to_string(&path).expect("text");
                    found.push((name.into_owned(), text));
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn a_path_of_the_project_stays_inside_the_output() {
        assert_eq!(inside("src/a.js"), PathBuf::from("src/a.js"));
        assert_eq!(inside("/abs/a.js"), PathBuf::from("abs/a.js"));
        assert_eq!(inside("../../up/./a.js"), PathBuf::from("up/a.js"));
        assert_eq!(inside(""), PathBuf::new());
    }

    #[test]
    fn a_build_that_fails_at_any_file_leaves_what_was_there() {
        let dir = TempDir::new("build").expect("a temporary directory");
        let root = dir
            .write(
                "src/index.js",
                "import { ONE } from \"./one.js\"\n\n/** Two. */\nexport const TWO = ONE + 1\n",
            )
            .expect("the root");
        dir.write("src/one.js", CLEAN).expect("a module");
        dir.write("dist/old.txt", "the last build")
            .expect("the last build");
        let base = fs::canonicalize(dir.path()).expect("the project");
        let built = built_program(
            &Disk,
            &base,
            &[fs::canonicalize(root).expect("the root")],
            false,
        )
        .expect("loads");
        assert_eq!(built.modules.len(), 2);
        let out = base.join("dist");
        let temp = base.join(format!(".dist.sjs-{}.tmp", std::process::id()));
        // The report, the types and two modules: four files, each of which may fail.
        for failing in 1..=4 {
            let calls = Cell::new(0);
            let flaky = |to: &Path, from: &From<'_>| -> io::Result<()> {
                calls.set(calls.get() + 1);
                if calls.get() == failing {
                    return Err(io::Error::other("the disk is full"));
                }
                put(to, from)
            };
            let failed = build_into(&out, &built, false, &flaky);
            assert_eq!(
                failed.map_err(|error| error.to_string()),
                Err("the disk is full".to_owned()),
                "{failing}"
            );
            assert_eq!(calls.get(), failing, "nothing is written after the failure");
            assert_eq!(
                tree(&out),
                [("old.txt".to_owned(), "the last build".to_owned())],
                "{failing}"
            );
            assert!(
                !temp.exists(),
                "{failing}: the temporary directory is removed"
            );
        }
        // What a build that was killed left behind is no obstacle.
        fs::create_dir_all(temp.join("stale")).expect("a stale directory");
        build_into(&out, &built, false, &put).expect("the build");
        let names: Vec<String> = tree(&out).into_iter().map(|(name, _)| name).collect();
        assert_eq!(
            names,
            ["report.json", "src/index.js", "src/one.js", "types.json"]
        );
        assert!(!temp.exists());
        // With an error the report is all there is, and it replaces the last build.
        build_into(&out, &built, true, &put).expect("the build");
        let names: Vec<String> = tree(&out).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["report.json"]);
    }

    #[test]
    fn what_is_in_the_way_and_is_no_directory_fails_the_build_and_stays() {
        let dir = TempDir::new("build").expect("a temporary directory");
        let root = dir.write("index.js", CLEAN).expect("the root");
        let base = fs::canonicalize(dir.path()).expect("the project");
        let root = fs::canonicalize(root).expect("the root");
        let built = built_program(&Disk, &base, &[root], false).expect("loads");
        // A file where the temporary directory goes.
        let temp = base.join(format!(".dist.sjs-{}.tmp", std::process::id()));
        fs::write(&temp, "in the way").expect("a file");
        let out = base.join("dist");
        assert!(build_into(&out, &built, false, &put).is_err());
        assert!(!out.exists());
        fs::remove_file(&temp).expect("the file is still there");
        // A file where the output goes.
        fs::write(&out, "a file").expect("a file");
        assert!(build_into(&out, &built, false, &put).is_err());
        assert_eq!(fs::read_to_string(&out).expect("the file"), "a file");
        assert!(!temp.exists(), "the temporary directory is removed");
    }
}
