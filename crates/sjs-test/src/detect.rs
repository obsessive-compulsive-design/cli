//! Which JavaScript runtime the tests run on (SPEC.md §10.1): the one that launched
//! `sjs` when it was started through a runtime's package runner, and otherwise the
//! first of `node`, `deno` and `bun` on the `PATH` that is new enough.

use std::fmt;
use std::path::PathBuf;
use std::process::Command;

/// A JavaScript runtime the tests can run on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Node.
    Node,
    /// Deno.
    Deno,
    /// Bun.
    Bun,
}

impl Kind {
    /// The three, in the order they are looked for.
    pub const ALL: [Kind; 3] = [Kind::Node, Kind::Deno, Kind::Bun];

    /// The name of its program.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Kind::Node => "node",
            Kind::Deno => "deno",
            Kind::Bun => "bun",
        }
    }

    /// The oldest major version the tests run on: Node 24, Deno 2, and any Bun.
    #[must_use]
    pub const fn minimum(self) -> u64 {
        match self {
            Kind::Node => 24,
            Kind::Deno => 2,
            Kind::Bun => 1,
        }
    }
}

/// The version of a runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// The major version.
    pub major: u64,
    /// The minor version.
    pub minor: u64,
    /// The patch.
    pub patch: u64,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A word as a version: three whole numbers with dots between, a `v` before them
/// or not, and what follows a `-` or a `+` left aside.
fn version_in(word: &str) -> Option<Version> {
    let numbers = word.strip_prefix('v').unwrap_or(word);
    let numbers = numbers.split(['-', '+']).next().unwrap_or(numbers);
    let parts: Vec<Option<u64>> = numbers.split('.').map(|part| part.parse().ok()).collect();
    match parts[..] {
        [Some(major), Some(minor), Some(patch)] => Some(Version {
            major,
            minor,
            patch,
        }),
        _ => None,
    }
}

/// The version in what a runtime prints for `--version`: the first word of the
/// first line that is one (`v24.1.0`, `deno 2.1.4 (stable)`, `1.1.38`).
#[must_use]
pub fn parse_version(printed: &str) -> Option<Version> {
    let first = printed.lines().next().unwrap_or_default();
    first.split_whitespace().find_map(version_in)
}

/// A runtime that was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    /// Which it is.
    pub kind: Kind,
    /// Where its program is.
    pub path: PathBuf,
    /// Its version, as it says.
    pub version: Version,
}

impl fmt::Display for Runtime {
    /// As the summary of a run names it: `node 24.1.0`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind.name(), self.version)
    }
}

/// What looking for a runtime gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// The runtime to use: none when none was found, which is a usage error.
    pub runtime: Option<Runtime>,
    /// What is worth saying of the search: each runtime that was passed over for
    /// its age, and a launcher that could not be used.
    pub notes: Vec<String>,
}

/// The runtime whose package runner launched `sjs`, by what it leaves in the
/// environment: `npm_config_user_agent`, whose first word names it (`bun/…`,
/// `deno/…`, and Node for `npm/…` and every other); then a variable `DENO` or
/// `DENO_…`; then a variable `BUN` or `BUN_…`, but for `BUN_INSTALL`, which says
/// where Bun is installed and is there whether or not Bun launched anything.
#[must_use]
pub fn launcher(vars: &[(String, String)]) -> Option<Kind> {
    let agent = vars
        .iter()
        .find(|(name, _)| name == "npm_config_user_agent");
    if let Some((_, agent)) = agent.filter(|(_, agent)| !agent.is_empty()) {
        return Some(match agent.split('/').next() {
            Some("bun") => Kind::Bun,
            Some("deno") => Kind::Deno,
            _ => Kind::Node,
        });
    }
    let named = |word: &str, but: &str| {
        let prefix = format!("{word}_");
        let mut names = vars.iter().map(|(name, _)| name);
        names.any(|name| name == word || (name.starts_with(&prefix) && name != but))
    };
    if named("DENO", "") {
        return Some(Kind::Deno);
    }
    named("BUN", "BUN_INSTALL").then_some(Kind::Bun)
}

/// The first program of a runtime in these directories that says a version, and
/// one that is new enough. One that is too old is passed over with a note; one
/// that cannot be run, or says no version, is as if it were not there.
fn search(kind: Kind, dirs: &[PathBuf], notes: &mut Vec<String>) -> Option<Runtime> {
    for dir in dirs {
        let path = dir.join(kind.name());
        let said = Command::new(&path).arg("--version").output().ok();
        let said = said.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        let Some(version) = said.as_deref().and_then(parse_version) else {
            continue;
        };
        if version.major < kind.minimum() {
            notes.push(format!(
                "{} {version} at {} is older than {} {}: skipped",
                kind.name(),
                path.display(),
                kind.name(),
                kind.minimum()
            ));
            continue;
        }
        return Some(Runtime {
            kind,
            path,
            version,
        });
    }
    None
}

/// Finds the runtime to run the tests on, from the environment as `vars` has it:
/// the one that launched `sjs` ([`launcher`]) when it is on the `PATH` and new
/// enough, and otherwise the first of `node` (24 or newer), `deno` (2 or newer)
/// and `bun` there.
#[must_use]
pub fn detect(vars: &[(String, String)]) -> Detection {
    let path = vars.iter().find(|(name, _)| name == "PATH");
    let dirs: Vec<PathBuf> = path
        .map(|(_, path)| std::env::split_paths(path).collect())
        .unwrap_or_default();
    let launched = launcher(vars);
    let others = Kind::ALL.into_iter().filter(|kind| Some(*kind) != launched);
    let mut notes = Vec::new();
    for kind in launched.into_iter().chain(others) {
        let found = search(kind, &dirs, &mut notes);
        if found.is_some() {
            return Detection {
                runtime: found,
                notes,
            };
        }
        if Some(kind) == launched {
            notes.push(format!(
                "sjs was launched by {}, and no {} {} or newer is on the PATH: looking for another",
                kind.name(),
                kind.name(),
                kind.minimum()
            ));
        }
    }
    Detection {
        runtime: None,
        notes,
    }
}
