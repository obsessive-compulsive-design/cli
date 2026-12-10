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
//! [`render`]) and gives its exit code ([`exit_code`]).

mod detect;
mod hosts;
mod protocol;
mod report;

pub use detect::{detect, launcher, parse_version, Detection, Kind, Runtime, Version};
pub use hosts::{host_of, materialise, run_host, run_tests, Run, RUNTIME};
pub use protocol::{parse_line, summary, Event, FileSummary, MARKER};
pub use report::{exit_code, render, results, FileResult, Outcome, Reporter, TestResult};
