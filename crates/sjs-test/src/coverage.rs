//! What the counters of the instrumented modules say (SPEC.md §10.5): the counts
//! the hosts sent, added up, and for a module how much of it ran.

use crate::instrument::{Counter, CounterKind};
use crate::protocol::Event;
use sjs_diag::Span;
use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

/// The counts of every module, by the name it was instrumented under: what each
/// test file counted, added up.
#[must_use]
pub fn counts(events: &[Event]) -> BTreeMap<String, Vec<u64>> {
    let mut all: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for event in events {
        let Event::Coverage { modules, .. } = event else {
            continue;
        };
        for (name, counted) in modules {
            let sum = all.entry(name.clone()).or_default();
            sum.resize(sum.len().max(counted.len()), 0);
            for (total, count) in sum.iter_mut().zip(counted) {
                *total += count;
            }
        }
    }
    all
}

/// How many of something ran, of how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    /// How many ran.
    pub covered: usize,
    /// How many there are.
    pub total: usize,
}

impl Ratio {
    /// The share that ran, of a hundred: a hundred when there is nothing to run.
    #[must_use]
    pub fn percent(self) -> f64 {
        if self.total == 0 {
            return 100.0;
        }
        let share = |count: usize| f64::from(u32::try_from(count).unwrap_or(u32::MAX));
        share(self.covered) * 100.0 / share(self.total)
    }
}

/// How much of a module ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleCoverage {
    /// Its statements.
    pub statements: Ratio,
    /// The ways its branches can go.
    pub branches: Ratio,
    /// Its functions.
    pub functions: Ratio,
    /// Its lines: those a statement begins on.
    pub lines: Ratio,
    /// The lines no statement ran on, in order.
    pub uncovered_lines: Vec<u32>,
    /// Where a branch never went, in the order of the counters.
    pub uncovered_branches: Vec<Span>,
}

/// How much of a module ran, from its counters and its counts. A count that is
/// missing is none: a module no test loaded has run nothing.
#[must_use]
pub fn coverage(counters: &[Counter], counted: &[u64]) -> ModuleCoverage {
    let ran = |at: usize| counted.get(at).is_some_and(|count| *count > 0);
    let of = |kind: CounterKind| {
        let of_kind = counters.iter().enumerate();
        let of_kind = of_kind.filter(move |(_, counter)| counter.kind == kind);
        let all: Vec<(usize, &Counter)> = of_kind.collect();
        Ratio {
            covered: all.iter().filter(|(at, _)| ran(*at)).count(),
            total: all.len(),
        }
    };
    let mut lines: BTreeMap<u32, bool> = BTreeMap::new();
    let mut uncovered_branches = Vec::new();
    for (at, counter) in counters.iter().enumerate() {
        if counter.kind == CounterKind::Statement {
            *lines.entry(counter.span.start.line).or_default() |= ran(at);
        }
        if counter.kind == CounterKind::Branch && !ran(at) {
            uncovered_branches.push(counter.span);
        }
    }
    let uncovered = lines.iter().filter(|(_, ran)| !**ran);
    let uncovered_lines: Vec<u32> = uncovered.map(|(line, _)| *line).collect();
    ModuleCoverage {
        statements: of(CounterKind::Statement),
        branches: of(CounterKind::Branch),
        functions: of(CounterKind::Function),
        lines: Ratio {
            covered: lines.len() - uncovered_lines.len(),
            total: lines.len(),
        },
        uncovered_lines,
        uncovered_branches,
    }
}

/// Writes files under `dir`, each by its path from it, with the directories it is
/// in: the copy of a project that a run with coverage runs, away from the sources.
///
/// # Errors
///
/// A directory cannot be made, or a file cannot be written.
pub fn write_copy(dir: &Path, files: &[(String, String)]) -> io::Result<()> {
    for (name, text) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap_or(dir))?;
        fs::write(path, text)?;
    }
    Ok(())
}
