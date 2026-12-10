//! What a host says while it runs test files: a line of JSON for each event, after
//! a marker that sets it apart from what the tests themselves print.

use sjs_diag::Json;

/// What begins a line of the protocol: a record separator, which no test prints by
/// chance, and `sjs`.
pub const MARKER: &str = "\u{1e}sjs ";

/// What a host says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A test begins.
    Start {
        /// The test file.
        file: String,
        /// The test, under the names of its suites.
        name: String,
    },
    /// A test passed.
    Pass {
        /// The test file.
        file: String,
        /// The test.
        name: String,
        /// How long it took, in milliseconds.
        duration_ms: i64,
    },
    /// A test failed.
    Fail {
        /// The test file.
        file: String,
        /// The test.
        name: String,
        /// What was expected, or what was thrown.
        message: String,
        /// The line of the `expect` that failed, or of where the test file was when
        /// something else was thrown: 0 when the test file was nowhere in it.
        line: i64,
        /// Its column.
        column: i64,
    },
    /// A test was skipped.
    Skip {
        /// The test file.
        file: String,
        /// The test.
        name: String,
    },
    /// A test took longer than it may, or the file said nothing for so long that it
    /// was stopped: then the test is the one that was running, or none.
    Timeout {
        /// The test file.
        file: String,
        /// The test.
        name: String,
    },
    /// A file is done.
    Done {
        /// The test file.
        file: String,
        /// How many tests it has.
        tests: i64,
        /// How many of them failed.
        failed: i64,
        /// Why the file itself failed: it threw before its tests ran, it left, or
        /// it was stopped. Empty when it did not.
        error: String,
    },
    /// What the instrumented modules counted while a file ran (SPEC.md §10.5).
    Coverage {
        /// The test file.
        file: String,
        /// Each module by the name it was instrumented under, with its counts in
        /// the order of its counters.
        modules: Vec<(String, Vec<u64>)>,
    },
    /// A line that is not of the protocol: what a test printed.
    Output(String),
}

/// Reads a line a host printed. A line that is not of the protocol is what a test
/// printed.
#[must_use]
pub fn parse_line(line: &str) -> Event {
    let said = line.strip_prefix(MARKER).map(Json::read);
    let Some(Ok(json)) = said else {
        return Event::Output(line.to_owned());
    };
    let text = |key: &str| {
        let value = json.get(key).and_then(Json::as_text);
        value.unwrap_or_default().to_owned()
    };
    let whole = |key: &str| match json.get(key) {
        Some(Json::Int(whole)) => *whole,
        _ => 0,
    };
    let (file, name) = (text("file"), text("name"));
    match text("event").as_str() {
        "start" => Event::Start { file, name },
        "pass" => Event::Pass {
            file,
            name,
            duration_ms: whole("duration"),
        },
        "fail" => Event::Fail {
            file,
            name,
            message: text("message"),
            line: whole("line"),
            column: whole("column"),
        },
        "skip" => Event::Skip { file, name },
        "timeout" => Event::Timeout { file, name },
        "coverage" => {
            let counted = |counts: &Json| {
                let counts = counts.as_list().unwrap_or_default().iter();
                counts
                    .map(|count| match count {
                        Json::Int(count) => u64::try_from(*count).unwrap_or(0),
                        _ => 0,
                    })
                    .collect()
            };
            let modules = match json.get("modules") {
                Some(Json::Map(modules)) => modules.as_slice(),
                _ => &[],
            };
            let modules = modules.iter();
            Event::Coverage {
                file,
                modules: modules
                    .map(|(name, counts)| (name.clone(), counted(counts)))
                    .collect(),
            }
        }
        "done" => Event::Done {
            file,
            tests: whole("tests"),
            failed: whole("failed"),
            error: text("error"),
        },
        _ => Event::Output(line.to_owned()),
    }
}

/// What came of a test file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSummary {
    /// The test file.
    pub file: String,
    /// How many of its tests passed.
    pub passed: usize,
    /// How many failed, those that took too long among them.
    pub failed: usize,
    /// How many were skipped.
    pub skipped: usize,
    /// Why the file itself failed, when it did.
    pub error: Option<String>,
    /// What is worth a word though nothing failed: a file with no tests passes.
    pub note: Option<String>,
}

impl FileSummary {
    /// Whether the file passed: no test of it failed, and it did not fail itself.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.failed == 0 && self.error.is_none()
    }
}

/// What came of each file that is done, in the order they were done.
#[must_use]
pub fn summary(events: &[Event]) -> Vec<FileSummary> {
    let mut files = Vec::new();
    for event in events {
        let Event::Done {
            file, tests, error, ..
        } = event
        else {
            continue;
        };
        let count = |is: fn(&Event) -> Option<&String>| {
            let of_file = events.iter().filter_map(is);
            of_file.filter(|of| *of == file).count()
        };
        let failed = count(|event| match event {
            Event::Fail { file, .. } | Event::Timeout { file, .. } => Some(file),
            _ => None,
        });
        let empty = *tests == 0 && error.is_empty();
        files.push(FileSummary {
            file: file.clone(),
            passed: count(|event| match event {
                Event::Pass { file, .. } => Some(file),
                _ => None,
            }),
            failed,
            skipped: count(|event| match event {
                Event::Skip { file, .. } => Some(file),
                _ => None,
            }),
            error: Some(error.clone()).filter(|error| !error.is_empty()),
            note: empty.then(|| String::from("no tests")),
        });
    }
    files
}
