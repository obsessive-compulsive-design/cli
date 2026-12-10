//! The hosts: the files of `runtime/` as they were when this was built, where they
//! are written to run, and the run itself on Node, Deno or Bun.

use crate::detect::{Kind, Runtime};
use crate::protocol::{parse_line, Event};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, io, process};

/// The matcher module and its hosts: each file by its name, with its text.
pub const RUNTIME: [(&str, &str); 9] = [
    (
        "assertion-error.js",
        include_str!("../../../runtime/assertion-error.js"),
    ),
    ("equal.js", include_str!("../../../runtime/equal.js")),
    ("host-bun.js", include_str!("../../../runtime/host-bun.js")),
    (
        "host-deno.js",
        include_str!("../../../runtime/host-deno.js"),
    ),
    (
        "host-node.js",
        include_str!("../../../runtime/host-node.js"),
    ),
    ("host.js", include_str!("../../../runtime/host.js")),
    ("matchers.js", include_str!("../../../runtime/matchers.js")),
    ("registry.js", include_str!("../../../runtime/registry.js")),
    ("show.js", include_str!("../../../runtime/show.js")),
];

/// The host of a runtime among the files.
#[must_use]
pub const fn host_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Node => "host-node.js",
        Kind::Deno => "host-deno.js",
        Kind::Bun => "host-bun.js",
    }
}

/// Writes the matcher module and its hosts into `dir`, which is made when it is
/// not there.
///
/// # Errors
///
/// The directory cannot be made, or a file cannot be written.
pub fn materialise(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for (name, text) in RUNTIME {
        fs::write(dir.join(name), text)?;
    }
    Ok(())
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

/// Runs test files on a runtime under its host in `dir`, where [`materialise`]
/// wrote it: each file in a worker of its own, all at once, a test failing after
/// `timeout_ms`. Deno is allowed to read `dir` and `root`, the project the test
/// files and what they import are in, and nothing else.
///
/// # Errors
///
/// The runtime cannot be run.
pub fn run_host(
    runtime: &Runtime,
    dir: &Path,
    root: &Path,
    files: &[PathBuf],
    timeout_ms: u64,
) -> io::Result<Run> {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let (dir, root) = (real(dir), real(root));
    let mut command = Command::new(&runtime.path);
    match runtime.kind {
        Kind::Node => &mut command,
        // Bun keeps what it transpiles, and `bun test` would then be given a test
        // file without the globals of its own runner: nothing is kept of this run.
        Kind::Bun => command
            .env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", "0")
            .arg("run"),
        Kind::Deno => {
            let allowed = format!("--allow-read={},{}", dir.display(), root.display());
            command.args(["run", "--no-prompt", "--no-config", "--no-lock", &allowed])
        }
    };
    command.arg(dir.join(host_of(runtime.kind)));
    command.arg(timeout_ms.to_string()).args(files);
    let output = command.output()?;
    let printed = String::from_utf8_lossy(&output.stdout);
    Ok(Run {
        events: printed.lines().map(parse_line).collect(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// How many times [`run_tests`] was called: no two runs share a directory.
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// Runs test files on a runtime: the hosts are written to a directory of their own
/// under the temporary one, which is removed when the run is over.
///
/// # Errors
///
/// The hosts cannot be written, or the runtime cannot be run.
pub fn run_tests(
    runtime: &Runtime,
    root: &Path,
    files: &[PathBuf],
    timeout_ms: u64,
) -> io::Result<Run> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("sjs-test-{}-{run}", process::id()));
    let ran = materialise(&dir).and_then(|()| run_host(runtime, &dir, root, files, timeout_ms));
    fs::remove_dir_all(&dir).ok();
    ran
}
