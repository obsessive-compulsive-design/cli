//! The Node host: the files of `runtime/` as they were when this was built, where
//! they are written to run, and the run itself.

use crate::protocol::{parse_line, Event};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, io, process};

/// The host among the files.
const HOST: &str = "host-node.js";

/// The matcher module and its host: each file by its name, with its text.
pub const RUNTIME: [(&str, &str); 6] = [
    (HOST, include_str!("../../../runtime/host-node.js")),
    (
        "assertion-error.js",
        include_str!("../../../runtime/assertion-error.js"),
    ),
    ("equal.js", include_str!("../../../runtime/equal.js")),
    ("matchers.js", include_str!("../../../runtime/matchers.js")),
    ("registry.js", include_str!("../../../runtime/registry.js")),
    ("show.js", include_str!("../../../runtime/show.js")),
];

/// Writes the matcher module and its host into `dir`, which is made when it is not
/// there, and gives where the host is.
///
/// # Errors
///
/// The directory cannot be made, or a file cannot be written.
pub fn materialise(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    for (name, text) in RUNTIME {
        fs::write(dir.join(name), text)?;
    }
    Ok(dir.join(HOST))
}

/// What a run of test files gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// What the host said, in order.
    pub events: Vec<Event>,
    /// What was written to the standard error: what the tests wrote there, and what
    /// the runtime said of a host it could not run.
    pub stderr: String,
}

/// Runs test files on Node under the host at `host`: each in a worker of its own,
/// all at once, a test failing after `timeout_ms`.
///
/// # Errors
///
/// `node` cannot be run.
pub fn run_node(node: &str, host: &Path, files: &[PathBuf], timeout_ms: u64) -> io::Result<Run> {
    let mut command = Command::new(node);
    command.arg(host).arg(timeout_ms.to_string()).args(files);
    let output = command.output()?;
    let printed = String::from_utf8_lossy(&output.stdout);
    Ok(Run {
        events: printed.lines().map(parse_line).collect(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// How many times [`run_tests`] was called: no two runs share a directory.
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// Runs test files on Node: the host is written to a directory of its own under
/// the temporary one, which is removed when the run is over.
///
/// # Errors
///
/// The host cannot be written, or `node` cannot be run.
pub fn run_tests(node: &str, files: &[PathBuf], timeout_ms: u64) -> io::Result<Run> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("sjs-test-{}-{run}", process::id()));
    let ran = materialise(&dir).and_then(|host| run_node(node, &host, files, timeout_ms));
    fs::remove_dir_all(&dir).ok();
    ran
}
