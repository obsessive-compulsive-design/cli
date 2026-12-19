//! `sjs test` (US-148, SPEC.md §10, §13.5): the program and its test files are
//! checked as one, and any E-code ends the run there with exit 1. Otherwise a copy
//! of the program is run on the runtime that is found: each test file in a worker
//! of its own, the `@example` blocks of each module with them, and, unless
//! `--no-coverage` says otherwise, the modules instrumented so that what ran is
//! counted. The run is told as `--reporter` asks, the coverage report is written
//! under `--out`, and the exit code is how many files failed. `--ci` turns on the
//! rules for focused and skipped tests and holds each module to the thresholds.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use sjs_bind::{Content, Disk, ModuleGraph};
use sjs_test::{
    counts, coverage_files, coverage_summary, detect, exit_code, instrument, results,
    run_tests_heard, shortfalls, write_copy, CoveredModule, FileResult, Telling,
};

use crate::build::{put, From};
use crate::exit::Outcome;
use crate::lint::{printed, unloaded};
use crate::options::{CommandOptions, Options, Reporter};
use crate::report::built_loaded;

/// How long a test may run, in milliseconds (SPEC.md §10.4).
const TIMEOUT_MS: u64 = 5000;

/// How many times a program was run: no two runs share a directory.
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// What `sjs test` was asked: coverage, `--ci`, the reporter and the thresholds.
type Asked = (bool, bool, Reporter, Option<u8>, Option<u8>);

/// What the options ask of a run: of any other command's, what `sjs test` asks when
/// nothing is said.
fn asked(specific: &CommandOptions) -> Asked {
    match specific {
        CommandOptions::Test {
            coverage,
            ci,
            reporter,
            coverage_lines,
            coverage_branches,
        } => (
            *coverage,
            *ci,
            *reporter,
            *coverage_lines,
            *coverage_branches,
        ),
        _ => (true, false, Reporter::Tap, None, None),
    }
}

/// Seconds since 1970 as `2026-12-10T08:00:00Z`: the days are counted into years
/// of the calendar by its 400-year cycle.
fn timestamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // From the first of March of year 0: a leap day is then the last of its year.
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The value of a variable of the environment.
fn variable<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let found = vars.iter().find(|(key, _)| key == name);
    found.map(|(_, value)| value.as_str())
}

/// When the run began: `SOURCE_DATE_EPOCH` when the environment has it, so that a
/// report can be the same twice, and the clock otherwise.
fn began(vars: &[(String, String)]) -> String {
    let fixed = variable(vars, "SOURCE_DATE_EPOCH").and_then(|seconds| seconds.parse().ok());
    let now = || {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0, |since| since.as_secs())
    };
    timestamp(fixed.unwrap_or_else(now))
}

/// The copy of a program that is run: its files, the test files among them, and
/// the modules that count what runs of them.
struct Copy {
    files: Vec<(String, String)>,
    tests: Vec<String>,
    covered: Vec<CoveredModule>,
}

/// The copy of the program in `graph`: each module under its name, instrumented
/// when coverage is on and it is no test file, and beside each module that has
/// examples the test file of its examples.
fn copy_of(graph: &ModuleGraph, coverage: bool) -> Copy {
    let mut copy = Copy {
        files: Vec::new(),
        tests: Vec::new(),
        covered: Vec::new(),
    };
    let mut texts: BTreeMap<&str, (usize, String)> = BTreeMap::new();
    for module in graph.modules() {
        let name = module.name.clone();
        let Content::Script { source, tree, .. } = &module.content else {
            let text = fs::read_to_string(&module.path).unwrap_or_default();
            copy.files.push((name, text));
            continue;
        };
        let is_test = name.ends_with(".test.js");
        let mut text = source.text().to_owned();
        if is_test {
            copy.tests.push(name.clone());
        } else if coverage {
            let counting = instrument(source, tree, &name);
            copy.covered.push(CoveredModule {
                name: name.clone(),
                text,
                counters: counting.counters,
                counts: Vec::new(),
            });
            text = counting.text;
        }
        texts.insert(&module.name, (source.text().len(), text.clone()));
        copy.files.push((name, text));
    }
    for examples in sjs_docs::example_files(graph) {
        // The file is the module and then its examples: the module is the copy.
        let (length, module) = texts
            .get(examples.module.as_str())
            .cloned()
            .unwrap_or_default();
        let text = format!("{module}{}", &examples.text[length..]);
        copy.tests.push(examples.path.clone());
        copy.files.push((examples.path, text));
    }
    copy
}

/// What came of each test file that was run, by name: one the host said nothing
/// of has failed.
fn told(events: &[sjs_test::Event], dir: &Path, tests: &[String]) -> Vec<FileResult> {
    let mut files = results(events, dir);
    let said: BTreeSet<String> = files.iter().map(|file| file.file.clone()).collect();
    for test in tests.iter().filter(|test| !said.contains(*test)) {
        files.push(FileResult {
            file: test.clone(),
            tests: Vec::new(),
            error: Some(String::from("the host said nothing of the file")),
        });
    }
    files.sort_by(|one, other| one.file.cmp(&other.file));
    files
}

/// Runs the tests of a copy of the program written to `dir`, on a runtime, and
/// tells the run as it goes (`ran`: the runtime, when the run began, and the
/// reporter): a file is told when it is done and every file before it is, by name,
/// so the files run side by side and are told in one order all the same. What the
/// host said, and what came of each test file.
fn told_as_it_goes(
    ran: (&sjs_test::Runtime, &str, sjs_test::Reporter),
    dir: &Path,
    copy: &Copy,
    stdout: &mut dyn Write,
) -> io::Result<(Vec<sjs_test::Event>, Vec<FileResult>)> {
    let (runtime, timestamp, reporter) = ran;
    let paths: Vec<PathBuf> = copy.tests.iter().map(|test| dir.join(test)).collect();
    let (mut telling, first) = Telling::begin(reporter);
    stdout.write_all(first.as_bytes())?;
    let mut order = copy.tests.clone();
    order.sort();
    let mut heard: Vec<sjs_test::Event> = Vec::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut said = 0;
    let mut tell = |event: &sjs_test::Event| -> io::Result<()> {
        heard.push(event.clone());
        if !matches!(event, sjs_test::Event::Done { .. }) {
            return Ok(());
        }
        let ended = results(std::slice::from_ref(event), dir);
        done.extend(ended.into_iter().map(|file| file.file));
        let known = results(&heard, dir);
        let mut ready = String::new();
        while let Some(name) = order.get(said).filter(|name| done.contains(*name)) {
            for file in known.iter().filter(|file| file.file == *name) {
                ready.push_str(&telling.file(file));
            }
            said += 1;
        }
        stdout
            .write_all(ready.as_bytes())
            .and_then(|()| stdout.flush())
    };
    let run = write_copy(dir, &copy.files)
        .and_then(|()| run_tests_heard(runtime, dir, &paths, TIMEOUT_MS, &mut tell));
    fs::remove_dir_all(dir).ok();
    let events = run?.events;
    let files = told(&events, dir, &copy.tests);
    // What was not told as the run went: a file the host did not end.
    let already: BTreeSet<&String> = order.iter().take(said).collect();
    let mut rest = String::new();
    for file in files.iter().filter(|file| !already.contains(&file.file)) {
        rest.push_str(&telling.file(file));
    }
    rest.push_str(&telling.end(&files, runtime, timestamp));
    stdout.write_all(rest.as_bytes())?;
    Ok((events, files))
}

/// Runs `sjs test` over the roots and the test files of `options`, paths printed
/// relative to `cwd`, with the runtime found in the environment `vars` has.
pub(crate) fn run(
    options: &Options,
    cwd: &Path,
    vars: &[(String, String)],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> io::Result<Outcome> {
    let (coverage, ci, reporter, lines, branches) = asked(&options.specific);
    let base = fs::canonicalize(cwd).unwrap_or(cwd.to_path_buf());
    let roots: Vec<PathBuf> = options
        .entries
        .iter()
        .chain(&options.test_files)
        .cloned()
        .collect();
    let (graph, loaded) =
        ModuleGraph::load(&Disk, &base, &roots).map_err(|failed| unloaded(&failed))?;
    let mut found = loaded;
    found.extend(sjs_docs::example_findings(&graph));
    found.extend(crate::examples::typed_findings(&base, &roots, &graph));
    let built = built_loaded(&Disk, &base, &roots, ci, &graph, found);
    let (text, errors) = printed(options, &built.document, &built.files);
    if errors {
        stdout.write_all(text.as_bytes())?;
        return Ok(Outcome::Checked { errors });
    }
    let detection = detect(vars);
    for note in &detection.notes {
        stderr.write_all(format!("sjs test: {note}\n").as_bytes())?;
    }
    let inside = |name: &str| !name.starts_with('/') && name.split('/').all(|part| part != "..");
    let held = graph.modules().all(|module| inside(&module.name));
    let (Some(runtime), true) = (detection.runtime, held) else {
        let asked = format!(
            "sjs test: the tests run on node 24 or newer, deno 2 or newer, or bun, found on the PATH, and on a copy of the program, whose modules are all under {}: one or the other is not so",
            base.display()
        );
        stderr.write_all(format!("{asked}\n").as_bytes())?;
        return Ok(Outcome::Usage);
    };
    let mut copy = copy_of(&graph, coverage);
    let temporary = variable(vars, "TMPDIR").map_or_else(env::temp_dir, PathBuf::from);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = temporary.join(format!("sjs-test-run-{}-{run}", process::id()));
    let reporter = match reporter {
        Reporter::Tap => sjs_test::Reporter::Tap,
        Reporter::Dots => sjs_test::Reporter::Dots,
        Reporter::Junit => sjs_test::Reporter::Junit,
        Reporter::Json => sjs_test::Reporter::Json,
    };
    let began = began(vars);
    let ran = (&runtime, began.as_str(), reporter);
    let (events, files) = told_as_it_goes(ran, &dir, &copy, stdout)?;
    let mut failed = usize::from(exit_code(&files));
    if coverage {
        let mut counted = counts(&events);
        for module in &mut copy.covered {
            module.counts = counted.remove(&module.name).unwrap_or_default();
        }
        let out = options.out.clone().unwrap_or(base.join("coverage"));
        for (name, text) in coverage_files(&copy.covered) {
            put(&out.join(name), &From::Text(&text))?;
        }
        let (lines, branches) = if ci { (lines, branches) } else { (None, None) };
        let short = shortfalls(&copy.covered, lines, branches);
        let below: BTreeSet<&str> = short.iter().map(|short| short.name.as_str()).collect();
        failed += below.len();
        let said = short
            .iter()
            .map(|short| format!("# below its threshold: {}\n", short.message()));
        let summary = format!(
            "{}{}",
            coverage_summary(&copy.covered),
            said.collect::<String>()
        );
        // A comment to TAP and a line after the dots; beside a document, not in it.
        if matches!(reporter, sjs_test::Reporter::Tap | sjs_test::Reporter::Dots) {
            stdout.write_all(summary.as_bytes())?;
        } else {
            stderr.write_all(summary.as_bytes())?;
        }
    }
    Ok(Outcome::FailedFiles(failed))
}

#[cfg(test)]
mod tests {
    use super::{asked, began, timestamp};
    use crate::options::{CommandOptions, Reporter};

    #[test]
    fn a_time_is_written_as_the_calendar_has_it() {
        for (seconds, written) in [
            (0, "1970-01-01T00:00:00Z"),
            (59, "1970-01-01T00:00:59Z"),
            (86_399, "1970-01-01T23:59:59Z"),
            (86_400, "1970-01-02T00:00:00Z"),
            (5_097_600, "1970-03-01T00:00:00Z"),
            (68_169_600, "1972-02-29T00:00:00Z"),
            (68_256_000, "1972-03-01T00:00:00Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (978_307_199, "2000-12-31T23:59:59Z"),
            (1_796_889_600, "2026-12-10T08:00:00Z"),
            (1_767_225_599, "2025-12-31T23:59:59Z"),
            (4_107_456_000, "2100-02-28T00:00:00Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
            (13_569_465_600, "2400-01-01T00:00:00Z"),
            (13_574_563_200, "2400-02-29T00:00:00Z"),
            (253_402_300_799, "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(timestamp(seconds), written, "{seconds}");
        }
    }

    #[test]
    fn a_run_began_when_the_environment_says_or_now() {
        let fixed = |seconds: &str| vec![("SOURCE_DATE_EPOCH".to_owned(), seconds.to_owned())];
        assert_eq!(began(&fixed("86400")), "1970-01-02T00:00:00Z");
        let now = began(&[]);
        assert!(
            now.as_str() > "2026-01-01" && now.len() == 20 && now.ends_with('Z'),
            "{now}"
        );
        assert_eq!(
            began(&fixed("soon")).len(),
            20,
            "what is no number is not asked"
        );
    }

    #[test]
    fn what_is_asked_is_what_the_options_of_the_command_say() {
        let options = CommandOptions::Test {
            coverage: false,
            ci: true,
            reporter: Reporter::Junit,
            coverage_lines: Some(90),
            coverage_branches: Some(80),
        };
        assert_eq!(
            asked(&options),
            (false, true, Reporter::Junit, Some(90), Some(80))
        );
        assert_eq!(
            asked(&CommandOptions::Lsp),
            (true, false, Reporter::Tap, None, None)
        );
    }
}
