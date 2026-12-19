//! The `@example` blocks as tests (US-147, SPEC.md §13.7): each module that has
//! examples gets a test file beside a copy of it, the copies run on the runtime the
//! tests run on, and what came of each example is recorded in the documentation.
//! The sources are not touched: the copy is in a directory of its own under the
//! temporary one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use sjs_bind::ModuleGraph;
use sjs_diag::{Code, Diagnostic, Severity, Span};
use sjs_docs::{Docs, ExampleFile, ExampleTest, Status};

use crate::lsp::Editor;
use crate::report::checked_program;
use sjs_test::{detect, run_tests, write_copy, Event};

/// How long an example may run, in milliseconds: as long as a test.
const TIMEOUT_MS: u64 = 5000;

/// How many times the examples were run: no two runs share a directory.
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// What came of an example, from what the host said of its test: nothing when the
/// host said nothing of it.
fn status_of(events: &[Event], path: &str, name: &str) -> Option<Status> {
    let of_test = |file: &String, test: &String| file == path && test == name;
    events.iter().find_map(|event| match event {
        Event::Pass { file, name, .. } if of_test(file, name) => Some(Status::Passed),
        Event::Fail {
            file,
            name,
            message,
            ..
        } if of_test(file, name) => Some(Status::Failed(message.clone())),
        Event::Timeout { file, name } if of_test(file, name) => {
            Some(Status::Failed(String::from("took longer than a test may")))
        }
        // A module that threw before its examples were declared failed them all.
        Event::Done { file, error, .. } if file == path && !error.is_empty() => {
            Some(Status::Failed(error.clone()))
        }
        _ => None,
    })
}

/// What the checker finds of the examples of the program at `roots` (SPEC.md
/// §13.7), each at its `@example`: the test file of each module's examples is
/// checked with the program, as a file beside the module that is in no directory,
/// and an error in an example, or one that an example brings about (a call of the
/// module's with what it does not take is found where the function is, and says
/// where it was passed: the example is at odds with the module when it passes
/// what the module itself nowhere does), is a finding of the example. What the module has wrong
/// apart from its examples is found where it is, by the check of the program.
pub(crate) fn typed_findings(
    base: &Path,
    roots: &[PathBuf],
    graph: &ModuleGraph,
) -> Vec<Diagnostic> {
    let files: Vec<ExampleFile> = sjs_docs::example_files(graph);
    let beside = files
        .iter()
        .map(|file| (base.join(&file.path), file.text.clone()));
    let beside: BTreeMap<PathBuf, String> = beside.collect();
    let all: Vec<PathBuf> = roots.iter().chain(beside.keys()).cloned().collect();
    // Nothing to check with no example; and roots that loaded load again.
    let checked =
        (!files.is_empty()).then(|| checked_program(&Editor { open: &beside }, base, &all, false));
    let found = checked.and_then(Result::ok);
    let found = found.map(|(document, _)| document.diagnostics);
    let found = found.unwrap_or_default();
    let within = |span: &Span, test: &ExampleTest| {
        test.code.0 <= span.byte_start && span.byte_end <= test.code.1
    };
    let mut told = Vec::new();
    for file in &files {
        // An example that asserts nothing is E301 already, where it is written; and
        // that its test is `async` and awaits nothing is how the test is made.
        let errors = found.iter().filter(|finding| {
            finding.path == file.path
                && finding.severity() == Severity::Error
                && !matches!(finding.code, Code::E301 | Code::E303)
        });
        for finding in errors {
            let here = |related: &&sjs_diag::Related| related.path == file.path;
            let in_test = |span: &Span| file.tests.iter().any(|test| within(span, test));
            // What the module itself passes is what it takes: an example is at odds
            // with the module when it passes what the module nowhere does.
            let own = finding.related.iter().filter(here);
            let own: BTreeSet<&str> = own
                .filter(|related| !in_test(&related.span))
                .map(|related| related.note.as_str())
                .collect();
            for test in &file.tests {
                let passed = finding.related.iter().filter(here);
                let mut passed = passed.filter(|related| {
                    within(&related.span, test) && !own.contains(related.note.as_str())
                });
                let passed = passed.next();
                if !(within(&finding.span, test) || passed.is_some()) {
                    continue;
                }
                let how = passed.map(|related| format!(" ({})", related.note));
                let message = format!(
                    "this example does not pass the checker: {}{}",
                    finding.message,
                    how.unwrap_or_default()
                );
                told.push(Diagnostic::new(
                    finding.code,
                    &file.module,
                    test.at,
                    message,
                ));
            }
        }
    }
    told
}

/// Runs the examples of the program and records what came of each in `docs`. The
/// runtime is found in the environment `vars` has, as it is for `sjs test`. Nothing
/// is run, and every example stays as it was, when no runtime is found, when the
/// program has no example to run, or when a module of it is outside the directory
/// its paths are from, where a copy cannot hold it.
pub fn run_examples(graph: &ModuleGraph, docs: &mut Docs, vars: &[(String, String)]) {
    let files: Vec<ExampleFile> = sjs_docs::example_files(graph);
    let inside = |name: &str| !name.starts_with('/') && name.split('/').all(|part| part != "..");
    let held = graph.modules().all(|module| inside(&module.name));
    let (Some(runtime), true, false) = (detect(vars).runtime, held, files.is_empty()) else {
        return;
    };
    let modules = graph.modules().map(|module| {
        let text = fs::read_to_string(&module.path).unwrap_or_default();
        (module.name.clone(), text)
    });
    let tests = files
        .iter()
        .map(|file| (file.path.clone(), file.text.clone()));
    let project: Vec<(String, String)> = modules.chain(tests).collect();
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("sjs-examples-{}-{run}", process::id()));
    let paths: Vec<PathBuf> = files.iter().map(|file| dir.join(&file.path)).collect();
    let ran =
        write_copy(&dir, &project).and_then(|()| run_tests(&runtime, &dir, &paths, TIMEOUT_MS));
    fs::remove_dir_all(&dir).ok();
    let events = ran.map(|ran| ran.events).unwrap_or_default();
    for (file, path) in files.iter().zip(&paths) {
        let path = path.to_string_lossy();
        for test in &file.tests {
            if let Some(status) = status_of(&events, &path, &test.name) {
                docs.record(&file.module, &test.local, test.index, &status);
            }
        }
    }
}

/// The environment, as far as it is text.
pub(crate) fn environment() -> Vec<(String, String)> {
    let text = env::vars_os()
        .filter_map(|(name, value)| name.into_string().ok().zip(value.into_string().ok()));
    text.collect()
}

#[cfg(test)]
mod tests {
    use super::{environment, status_of};
    use sjs_docs::Status;
    use sjs_test::Event;

    fn file() -> String {
        "/copy/a.examples.test.js".to_owned()
    }

    #[test]
    fn an_example_is_told_by_what_the_host_said_of_its_test() {
        let name = || "add example 1".to_owned();
        let other = || "add example 2".to_owned();
        let events = [
            Event::Output("said".to_owned()),
            Event::Start {
                file: file(),
                name: name(),
            },
            Event::Pass {
                file: "/copy/b.examples.test.js".to_owned(),
                name: name(),
                duration_ms: 1,
            },
            Event::Fail {
                file: file(),
                name: other(),
                message: "expected 1 to be 2".to_owned(),
                line: 3,
                column: 1,
            },
            Event::Pass {
                file: file(),
                name: name(),
                duration_ms: 1,
            },
            Event::Timeout {
                file: file(),
                name: "hangs example 1".to_owned(),
            },
            Event::Done {
                file: file(),
                tests: 3,
                failed: 2,
                error: String::new(),
            },
        ];
        let told = |name: &str| status_of(&events, &file(), name);
        assert_eq!(told("add example 1"), Some(Status::Passed));
        assert_eq!(
            told("add example 2"),
            Some(Status::Failed("expected 1 to be 2".to_owned()))
        );
        assert_eq!(
            told("hangs example 1"),
            Some(Status::Failed("took longer than a test may".to_owned()))
        );
        assert_eq!(
            told("never declared"),
            None,
            "a file that is done has said all it had to"
        );
        assert_eq!(
            status_of(&events, "/copy/b.examples.test.js", "add example 1"),
            Some(Status::Passed),
            "a test is of its file"
        );
        assert_eq!(
            status_of(&events, "/copy/c.examples.test.js", "add example 1"),
            None
        );
        let thrown = [Event::Done {
            file: file(),
            tests: 0,
            failed: 0,
            error: "at the top (line 2)".to_owned(),
        }];
        assert_eq!(
            status_of(&thrown, &file(), "add example 1"),
            Some(Status::Failed("at the top (line 2)".to_owned())),
            "a module that threw failed every example of it"
        );
        assert_eq!(
            status_of(&thrown, "/copy/b.examples.test.js", "add example 1"),
            None
        );
    }

    #[test]
    fn the_environment_is_read_as_text() {
        let vars = environment();
        assert!(vars
            .iter()
            .any(|(name, value)| name == "PATH" && !value.is_empty()));
    }
}
