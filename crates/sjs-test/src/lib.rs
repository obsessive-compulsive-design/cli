//! The test runner (`sjs test`, SPEC.md §10): the hosts that run test files on a
//! JavaScript runtime, and what they say of each test.
//!
//! US-141 gives the Node host and US-143 those of Deno and Bun. The matcher module
//! of `runtime/` and its hosts are built into this crate ([`RUNTIME`]) and written
//! out where they are to run ([`materialise`]); [`run_host`] runs test files under
//! the host of a runtime, a
//! worker for each file, and reads what the host says ([`Event`], [`parse_line`]);
//! [`summary`] says what came of each file. US-142 finds the runtime to run on
//! ([`detect`]), and US-144 tells a run as TAP, dots, `JUnit` or JSON ([`results`],
//! [`render`]) and gives its exit code ([`exit_code`]). US-145 makes the copy of a
//! module that counts what runs ([`instrument`]), gathers the counts ([`counts`]) and
//! says how much of a module ran ([`coverage`]). US-146 writes the coverage report
//! ([`coverage_files`], [`coverage_summary`]) and holds each module to the thresholds
//! ([`shortfalls`]).

mod coverage;
mod covered;
mod detect;
mod hosts;
mod instrument;
mod protocol;
mod report;

pub use coverage::{counts, coverage, write_copy, ModuleCoverage, Ratio};
pub use covered::{coverage_files, coverage_summary, shortfalls, CoveredModule, Shortfall};
pub use detect::{detect, launcher, parse_version, Detection, Kind, Runtime, Version};
pub use hosts::{
    host_of, materialise, run_host, run_host_heard, run_tests, run_tests_heard, Run, RUNTIME,
};
pub use instrument::{instrument, Counter, CounterKind, Instrumented};
pub use protocol::{parse_line, summary, Event, FileSummary, MARKER};
pub use report::{exit_code, render, results, FileResult, Outcome, Reporter, Telling, TestResult};
