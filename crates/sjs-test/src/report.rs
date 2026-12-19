//! What a run of test files is told as (SPEC.md §10.4): TAP 14, dots, `JUnit` XML or
//! JSON, each from the same results, each naming the runtime, each listing what was
//! skipped. The exit code is how many files failed, 255 at the most.

use crate::detect::Runtime;
use crate::protocol::Event;
use sjs_diag::Json;
use std::collections::BTreeMap;
use std::path::Path;

/// How a run is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reporter {
    /// TAP 14.
    Tap,
    /// A character for each test, then what failed and what was skipped.
    Dots,
    /// `JUnit` XML.
    Junit,
    /// JSON.
    Json,
}

/// What came of a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It passed.
    Passed,
    /// It failed.
    Failed {
        /// What was expected, or what was thrown.
        message: String,
        /// The line it failed at: 0 when the test file was nowhere in it.
        line: i64,
        /// The column: 0 when only the line is known.
        column: i64,
    },
    /// It was skipped.
    Skipped,
    /// It took longer than a test may.
    TimedOut,
}

/// A test of a file, with what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    /// The test, under the names of its suites.
    pub name: String,
    /// What came of it.
    pub outcome: Outcome,
    /// How long it took, in milliseconds: 0 for one that did not pass.
    pub duration_ms: i64,
}

/// A test file, with what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    /// The file, from the directory the run was told from.
    pub file: String,
    /// Its tests, in the order they were declared.
    pub tests: Vec<TestResult>,
    /// Why the file itself failed, when it did.
    pub error: Option<String>,
}

impl TestResult {
    fn failed(&self) -> bool {
        matches!(self.outcome, Outcome::Failed { .. } | Outcome::TimedOut)
    }

    /// What is said of a test that did not pass, and where: nothing for one that
    /// did, or was skipped.
    fn failure(&self, file: &str) -> Option<(String, String)> {
        match &self.outcome {
            Outcome::Failed {
                message,
                line,
                column,
            } => {
                let at = match (line, column) {
                    (0, _) => file.to_owned(),
                    (line, 0) => format!("{file}:{line}"),
                    (line, column) => format!("{file}:{line}:{column}"),
                };
                Some((message.clone(), at))
            }
            Outcome::TimedOut => Some(("took longer than a test may".to_owned(), file.to_owned())),
            _ => None,
        }
    }
}

impl FileResult {
    /// Whether the file failed: a test of it did, or the file itself.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.error.is_some() || self.tests.iter().any(TestResult::failed)
    }
}

/// The file an event is of.
fn file_of(event: &Event) -> Option<&String> {
    match event {
        Event::Start { file, .. }
        | Event::Pass { file, .. }
        | Event::Fail { file, .. }
        | Event::Skip { file, .. }
        | Event::Timeout { file, .. }
        | Event::Coverage { file, .. }
        | Event::Done { file, .. } => Some(file),
        Event::Output(_) => None,
    }
}

/// The test an event ends, when it ends one.
fn test_of(event: &Event) -> Option<TestResult> {
    let (name, outcome, duration_ms) = match event {
        Event::Pass {
            name, duration_ms, ..
        } => (name, Outcome::Passed, *duration_ms),
        Event::Fail {
            name,
            message,
            line,
            column,
            ..
        } => {
            let failed = Outcome::Failed {
                message: message.clone(),
                line: *line,
                column: *column,
            };
            (name, failed, 0)
        }
        Event::Skip { name, .. } => (name, Outcome::Skipped, 0),
        // A file that was stopped before any test began has no test that timed out.
        Event::Timeout { name, .. } if !name.is_empty() => (name, Outcome::TimedOut, 0),
        _ => return None,
    };
    Some(TestResult {
        name: name.clone(),
        outcome,
        duration_ms,
    })
}

/// What came of each file, by its path from `base`: a file the host said something
/// of and never said was done has failed.
#[must_use]
pub fn results(events: &[Event], base: &Path) -> Vec<FileResult> {
    let mut files: BTreeMap<&String, (Vec<TestResult>, Option<&String>)> = BTreeMap::new();
    for event in events {
        let Some(file) = file_of(event) else {
            continue;
        };
        let (tests, done) = files.entry(file).or_default();
        tests.extend(test_of(event));
        if let Event::Done { error, .. } = event {
            *done = Some(error);
        }
    }
    let prefix = format!("{}/", base.display());
    let named = files.into_iter().map(|(file, (tests, done))| {
        let unfinished = String::from("the host ended before the file was done");
        let error = done.map_or(unfinished, Clone::clone);
        FileResult {
            file: file.strip_prefix(&prefix).unwrap_or(file).to_owned(),
            tests,
            error: Some(error).filter(|error| !error.is_empty()),
        }
    });
    named.collect()
}

/// The exit code of `sjs test`: how many files failed, 255 at the most.
#[must_use]
pub fn exit_code(files: &[FileResult]) -> u8 {
    let failed = files.iter().filter(|file| file.failed()).count();
    u8::try_from(failed).unwrap_or(u8::MAX)
}

/// The counts of a run.
struct Totals {
    files: usize,
    failed_files: usize,
    tests: usize,
    passed: usize,
    failed: usize,
    skipped: usize,
}

fn totals(files: &[FileResult]) -> Totals {
    let tests = || files.iter().flat_map(|file| &file.tests);
    let count = |is: fn(&TestResult) -> bool| tests().filter(|test| is(test)).count();
    Totals {
        files: files.len(),
        failed_files: files.iter().filter(|file| file.failed()).count(),
        tests: tests().count(),
        passed: count(|test| test.outcome == Outcome::Passed),
        failed: count(TestResult::failed),
        skipped: count(|test| test.outcome == Outcome::Skipped),
    }
}

/// A string as JSON writes it, which is how YAML reads it too.
fn quoted(text: &str) -> String {
    Json::text(text).write().trim_end().to_owned()
}

/// A description as TAP holds it: a `#` would begin a directive, and a line ends a
/// test point.
fn described(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '#' => out.push_str("\\#"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// The test points of a file as TAP has them, each with `{n}` where its number is
/// to be: one for each test, and one for a file that failed apart from its tests.
fn tap_points(file: &FileResult) -> Vec<String> {
    let mut points = Vec::new();
    for test in &file.tests {
        let name = described(&format!("{}: {}", file.file, test.name));
        points.push(match (&test.outcome, test.failure(&file.file)) {
            (_, Some((message, at))) => format!(
                "not ok {{n}} - {name}\n  ---\n  message: {}\n  at: {}\n  ...\n",
                quoted(&message),
                quoted(&at)
            ),
            (Outcome::Skipped, _) => format!("ok {{n}} - {name} # SKIP\n"),
            _ => format!("ok {{n}} - {name}\n"),
        });
    }
    if let Some(error) = &file.error {
        points.push(format!(
            "not ok {{n}} - {}\n  ---\n  message: {}\n  ...\n",
            described(&file.file),
            quoted(error)
        ));
    }
    points
}

/// What ends a TAP stream of `points` test points: the plan, which is known when
/// the last file is (TAP has it first or last), a note for each file that has no
/// test, and the counts.
fn tap_end(files: &[FileResult], points: usize, runtime: &Runtime) -> String {
    let empty = |file: &&FileResult| file.error.is_none() && file.tests.is_empty();
    let notes = files.iter().filter(empty);
    let notes = notes.map(|file| format!("# {}: no tests\n", described(&file.file)));
    let count = totals(files);
    format!(
        "1..{points}\n{}# tests: {}, passed: {}, failed: {}, skipped: {}\n# files: {}, failed: {}\n# runtime: {runtime}\n",
        notes.collect::<String>(),
        count.tests,
        count.passed,
        count.failed,
        count.skipped,
        count.files,
        count.failed_files
    )
}

/// The marks of a file as the dots have them: one for each test, and an `E` for a
/// file that failed apart from its tests.
fn dots_marks(file: &FileResult) -> String {
    let marks = file.tests.iter().map(|test| match test.outcome {
        Outcome::Passed => '.',
        Outcome::Skipped => 's',
        _ => 'F',
    });
    marks.chain(file.error.iter().map(|_| 'E')).collect()
}

/// What follows the marks: each failure, each test that was skipped, each file
/// that has no test, and the counts.
fn dots_end(files: &[FileResult], runtime: &Runtime) -> String {
    let mut failures = Vec::new();
    let mut skipped = Vec::new();
    for file in files {
        for test in &file.tests {
            if let Some((message, at)) = test.failure(&file.file) {
                failures.push(format!("{at}: {}: {message}\n", test.name));
            }
            if test.outcome == Outcome::Skipped {
                skipped.push(format!("skipped: {}: {}\n", file.file, test.name));
            }
        }
        if let Some(error) = &file.error {
            failures.push(format!("{}: {error}\n", file.file));
        } else if file.tests.is_empty() {
            skipped.push(format!("{}: no tests\n", file.file));
        }
    }
    let count = totals(files);
    format!(
        "\n\n{}{}{} tests: {} passed, {} failed, {} skipped; {} files, {} failed; {runtime}\n",
        failures.concat(),
        skipped.concat(),
        count.tests,
        count.passed,
        count.failed,
        count.skipped,
        count.files,
        count.failed_files
    )
}

/// Text as XML holds it, between tags or within the quotes of an attribute: what
/// XML may not hold at all is the replacement character.
fn xml(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            other if other.is_control() => out.push('\u{fffd}'),
            other => out.push(other),
        }
    }
    out
}

/// Milliseconds as the seconds `JUnit` counts in.
fn seconds(ms: i64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

fn junit(files: &[FileResult], runtime: &Runtime, timestamp: &str) -> String {
    let count = totals(files);
    let spent = |tests: &[TestResult]| seconds(tests.iter().map(|test| test.duration_ms).sum());
    let whole: Vec<TestResult> = files.iter().flat_map(|file| file.tests.clone()).collect();
    let mut out = vec![format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"sjs test\" tests=\"{}\" failures=\"{}\" errors=\"{}\" skipped=\"{}\" time=\"{}\">\n",
        count.tests,
        count.failed,
        files.iter().filter(|file| file.error.is_some()).count(),
        count.skipped,
        spent(&whole)
    )];
    for file in files {
        let of_file = totals(std::slice::from_ref(file));
        out.push(format!(
            "  <testsuite name=\"{}\" tests=\"{}\" failures=\"{}\" errors=\"{}\" skipped=\"{}\" time=\"{}\" timestamp=\"{}\">\n    <properties>\n      <property name=\"runtime\" value=\"{}\"></property>\n    </properties>\n",
            xml(&file.file),
            of_file.tests,
            of_file.failed,
            usize::from(file.error.is_some()),
            of_file.skipped,
            spent(&file.tests),
            xml(timestamp),
            xml(&runtime.to_string())
        ));
        for test in &file.tests {
            let inner = match (&test.outcome, test.failure(&file.file)) {
                (_, Some((message, at))) => format!(
                    "\n      <failure message=\"{}\">{}</failure>\n    ",
                    xml(&message),
                    xml(&at)
                ),
                (Outcome::Skipped, _) => String::from("\n      <skipped></skipped>\n    "),
                _ => String::new(),
            };
            out.push(format!(
                "    <testcase name=\"{}\" classname=\"{}\" time=\"{}\">{inner}</testcase>\n",
                xml(&test.name),
                xml(&file.file),
                seconds(test.duration_ms)
            ));
        }
        if let Some(error) = &file.error {
            out.push(format!("    <system-err>{}</system-err>\n", xml(error)));
        }
        out.push(String::from("  </testsuite>\n"));
    }
    out.push(String::from("</testsuites>\n"));
    out.concat()
}

fn whole(count: usize) -> Json {
    Json::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

fn json(files: &[FileResult], runtime: &Runtime) -> String {
    let test = |test: &TestResult| {
        let status = match test.outcome {
            Outcome::Passed => "pass",
            Outcome::Failed { .. } => "fail",
            Outcome::Skipped => "skip",
            Outcome::TimedOut => "timeout",
        };
        let mut members = vec![
            ("name", Json::text(&test.name)),
            ("status", Json::text(status)),
            ("duration", Json::Int(test.duration_ms)),
        ];
        if let Outcome::Failed {
            message,
            line,
            column,
        } = &test.outcome
        {
            members.push(("message", Json::text(message)));
            members.push(("line", Json::Int(*line)));
            members.push(("column", Json::Int(*column)));
        }
        Json::map(members)
    };
    let file = |file: &FileResult| {
        Json::map(vec![
            ("file", Json::text(&file.file)),
            ("failed", Json::Bool(file.failed())),
            (
                "error",
                file.error.as_deref().map_or(Json::Null, Json::text),
            ),
            ("tests", Json::List(file.tests.iter().map(test).collect())),
        ])
    };
    let count = totals(files);
    let document = Json::map(vec![
        ("runtime", Json::text(&runtime.to_string())),
        (
            "summary",
            Json::map(vec![
                ("files", whole(count.files)),
                ("failedFiles", whole(count.failed_files)),
                ("tests", whole(count.tests)),
                ("passed", whole(count.passed)),
                ("failed", whole(count.failed)),
                ("skipped", whole(count.skipped)),
            ]),
        ),
        ("files", Json::List(files.iter().map(file).collect())),
    ]);
    document.write()
}

/// A run as a reporter tells it while it goes on: what is said before any file
/// ([`Telling::begin`]), of each file as it is known, in the order of the files
/// ([`Telling::file`]), and when all are ([`Telling::end`]). TAP and the dots are
/// told file by file; a document (`JUnit`, JSON) is told whole, at the end. What is
/// told in all is what [`render`] gives.
#[derive(Debug)]
pub struct Telling {
    reporter: Reporter,
    /// How many test points were told.
    points: usize,
}

impl Telling {
    /// A run that begins, and what is said before its first file.
    #[must_use]
    pub fn begin(reporter: Reporter) -> (Self, String) {
        let head = match reporter {
            Reporter::Tap => "TAP version 14\n",
            _ => "",
        };
        let telling = Self {
            reporter,
            points: 0,
        };
        (telling, head.to_owned())
    }

    /// What is said of a file, which is the next of the run.
    pub fn file(&mut self, file: &FileResult) -> String {
        match self.reporter {
            Reporter::Tap => {
                let mut told = String::new();
                for point in tap_points(file) {
                    self.points += 1;
                    told.push_str(&point.replacen("{n}", &self.points.to_string(), 1));
                }
                told
            }
            Reporter::Dots => dots_marks(file),
            Reporter::Junit | Reporter::Json => String::new(),
        }
    }

    /// What is said when every file was told: `files` are all of them, in the
    /// order they were told in. `timestamp` is when the run began, as the caller's
    /// clock has it: only `JUnit` says it.
    #[must_use]
    pub fn end(&self, files: &[FileResult], runtime: &Runtime, timestamp: &str) -> String {
        match self.reporter {
            Reporter::Tap => tap_end(files, self.points, runtime),
            Reporter::Dots => dots_end(files, runtime),
            Reporter::Junit => junit(files, runtime, timestamp),
            Reporter::Json => json(files, runtime),
        }
    }
}

/// Tells a run as a reporter does, all at once. `timestamp` is when the run began,
/// as the caller's clock has it: only `JUnit` says it.
#[must_use]
pub fn render(
    reporter: Reporter,
    files: &[FileResult],
    runtime: &Runtime,
    timestamp: &str,
) -> String {
    let (mut telling, mut told) = Telling::begin(reporter);
    for file in files {
        told.push_str(&telling.file(file));
    }
    told + &telling.end(files, runtime, timestamp)
}
