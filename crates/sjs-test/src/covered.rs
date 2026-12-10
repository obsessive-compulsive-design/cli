//! The coverage report (SPEC.md §10.5): `index.html` with a row for each module, a
//! page for each module with its source and what did not run marked in it,
//! `coverage.json` for tools, a summary in text, and the thresholds, which are of
//! each module on its own so that none hides in the sum.

use crate::coverage::{coverage, ModuleCoverage, Ratio};
use crate::instrument::{Counter, CounterKind};
use sjs_diag::Json;
use std::collections::BTreeMap;

/// The style of every page.
const STYLE: &str = include_str!("covered.css");

/// A module with what ran of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoveredModule {
    /// The module, as it was instrumented.
    pub name: String,
    /// Its source.
    pub text: String,
    /// Its counters.
    pub counters: Vec<Counter>,
    /// Their counts: none for a module no test loaded.
    pub counts: Vec<u64>,
}

impl CoveredModule {
    /// How much of the module ran.
    #[must_use]
    pub fn coverage(&self) -> ModuleCoverage {
        coverage(&self.counters, &self.counts)
    }
}

/// A share as it is printed: `77.78% (14/18)`.
fn share(ratio: Ratio) -> String {
    format!(
        "{:.2}% ({}/{})",
        ratio.percent(),
        ratio.covered,
        ratio.total
    )
}

fn sum(ratios: impl Iterator<Item = Ratio>) -> Ratio {
    let none = Ratio {
        covered: 0,
        total: 0,
    };
    ratios.fold(none, |all, one| Ratio {
        covered: all.covered + one.covered,
        total: all.total + one.total,
    })
}

/// The lines, the branches, the functions and the statements of all the modules.
fn totals(modules: &[CoveredModule]) -> [Ratio; 4] {
    let all: Vec<ModuleCoverage> = modules.iter().map(CoveredModule::coverage).collect();
    [
        sum(all.iter().map(|one| one.lines)),
        sum(all.iter().map(|one| one.branches)),
        sum(all.iter().map(|one| one.functions)),
        sum(all.iter().map(|one| one.statements)),
    ]
}

/// The summary of a run with coverage, for after its report: a line for each module
/// and one for them all, each a comment to TAP.
#[must_use]
pub fn coverage_summary(modules: &[CoveredModule]) -> String {
    let line = |name: &str, [lines, branches, functions, _]: [Ratio; 4]| {
        format!(
            "# {name}: lines {}, branches {}, functions {}\n",
            share(lines),
            share(branches),
            share(functions)
        )
    };
    let each = modules.iter().map(|module| {
        let one = module.coverage();
        let ratios = [one.lines, one.branches, one.functions, one.statements];
        line(&module.name, ratios)
    });
    let mut out: Vec<String> = each.collect();
    out.push(line("all files", totals(modules)));
    out.concat()
}

/// A module that ran less than it must.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortfall {
    /// The module.
    pub name: String,
    /// What fell short: `lines` or `branches`.
    pub what: &'static str,
    /// How much ran.
    pub ran: Ratio,
    /// How much must, of a hundred.
    pub threshold: u8,
}

impl Shortfall {
    /// What is said of it: `src/a.js: lines 77.78% (14/18) is below 90%`.
    #[must_use]
    pub fn message(&self) -> String {
        format!(
            "{}: {} {} is below {}%",
            self.name,
            self.what,
            share(self.ran),
            self.threshold
        )
    }
}

/// The modules that ran less than the thresholds ask, each on its own: `lines` and
/// `branches` are of a hundred, and one that is not given asks nothing.
#[must_use]
pub fn shortfalls(
    modules: &[CoveredModule],
    lines: Option<u8>,
    branches: Option<u8>,
) -> Vec<Shortfall> {
    let mut found = Vec::new();
    for module in modules {
        let ran = module.coverage();
        for (what, ran, threshold) in [
            ("lines", ran.lines, lines),
            ("branches", ran.branches, branches),
        ] {
            let Some(threshold) = threshold else {
                continue;
            };
            if ran.covered * 100 < usize::from(threshold) * ran.total {
                found.push(Shortfall {
                    name: module.name.clone(),
                    what,
                    ran,
                    threshold,
                });
            }
        }
    }
    found
}

/// Text as HTML holds it.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

/// Where the page of a module is from a page `depth` directories down, as a link
/// holds it.
fn href(name: &str, depth: usize) -> String {
    let encoded = |part: &str| {
        let byte = |byte: u8| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                String::from(char::from(byte))
            } else {
                format!("%{byte:02X}")
            }
        };
        part.bytes().map(byte).collect::<String>()
    };
    let parts: Vec<String> = parts_of(name).into_iter().map(encoded).collect();
    format!("{}{}.html", "../".repeat(depth), parts.join("/"))
}

/// The names in the path of a module that name something.
fn parts_of(name: &str) -> Vec<&str> {
    let parts = name.split('/');
    parts
        .filter(|part| !["", ".", ".."].contains(part))
        .collect()
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escaped(title)
    )
}

fn cells(ratios: [Ratio; 4]) -> String {
    let cell = |ratio: &Ratio| format!("<td>{}</td>", share(*ratio));
    ratios.iter().map(cell).collect()
}

fn index(modules: &[CoveredModule]) -> String {
    let row = |module: &CoveredModule| {
        let one = module.coverage();
        format!(
            "<tr><td><a href=\"{}\">{}</a></td>{}</tr>\n",
            href(&module.name, 0),
            escaped(&module.name),
            cells([one.lines, one.branches, one.functions, one.statements])
        )
    };
    let rows: String = modules.iter().map(row).collect();
    page(
        "Coverage",
        &format!(
            "<h1>Coverage</h1>\n<table>\n<tr><th>Module</th><th>Lines</th><th>Branches</th><th>Functions</th><th>Statements</th></tr>\n{rows}<tr><td>All files</td>{}</tr>\n</table>\n",
            cells(totals(modules))
        ),
    )
}

/// A line of source with the branches that were not taken marked: `marked` says of
/// each character whether it is in one.
fn marked_line(line: &str, marked: &[bool]) -> String {
    let mut out = String::new();
    let mut open = false;
    for (at, character) in line.chars().enumerate() {
        let now = marked.get(at).copied().unwrap_or(false);
        if now != open {
            out.push_str(if now { "<mark>" } else { "</mark>" });
            open = now;
        }
        out.push_str(&escaped(&character.to_string()));
    }
    if open {
        out.push_str("</mark>");
    }
    out
}

/// The page of a module: its source, a row a line, with how often each line ran,
/// the lines that did not run marked, and where a branch was not taken marked
/// within its line. A branch is marked on the line it begins on, to that line's
/// end at the most; one that is nowhere in the text (an `else` that is not
/// written) is marked on what is before it.
fn source_page(module: &CoveredModule) -> String {
    let one = module.coverage();
    let depth = parts_of(&module.name).len().saturating_sub(1);
    let mut hits: BTreeMap<u32, u64> = BTreeMap::new();
    let ran = |at: usize| module.counts.get(at).copied().unwrap_or(0);
    let mut marks: BTreeMap<u32, Vec<(usize, usize)>> = BTreeMap::new();
    for (at, counter) in module.counters.iter().enumerate() {
        let line = counter.span.start.line;
        if counter.kind == CounterKind::Statement {
            let most = hits.entry(line).or_default();
            *most = (*most).max(ran(at));
        }
        if counter.kind == CounterKind::Branch && ran(at) == 0 {
            let from = counter.span.start.column as usize - 1;
            let ends_here = counter.span.end.line == line;
            let to = if ends_here {
                counter.span.end.column as usize - 1
            } else {
                usize::MAX
            };
            let range = if from == to {
                (from.saturating_sub(1), from)
            } else {
                (from, to)
            };
            marks.entry(line).or_default().push(range);
        }
    }
    let mut rows = Vec::new();
    for (index, text) in module.text.lines().enumerate() {
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let ranges = marks.get(&line).map_or(&[][..], Vec::as_slice);
        let marked: Vec<bool> = (0..text.chars().count())
            .map(|at| ranges.iter().any(|(from, to)| *from <= at && at < *to))
            .collect();
        let count = hits.get(&line);
        let class = if count == Some(&0) {
            " class=\"miss\""
        } else {
            ""
        };
        rows.push(format!(
            "<tr{class}><td class=\"at\">{line}</td><td class=\"hits\">{}</td><td>{}</td></tr>\n",
            count.map_or(String::new(), |count| format!("{count}x")),
            marked_line(text, &marked)
        ));
    }
    page(
        &module.name,
        &format!(
            "<p><a href=\"{}index.html\">All files</a></p>\n<h1>{}</h1>\n<p class=\"soft\">Lines {}, branches {}, functions {}, statements {}.</p>\n<table class=\"source\">\n{}</table>\n",
            "../".repeat(depth),
            escaped(&module.name),
            share(one.lines),
            share(one.branches),
            share(one.functions),
            share(one.statements),
            rows.concat()
        ),
    )
}

fn whole(count: usize) -> Json {
    Json::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

fn ratios_json(names: [Ratio; 4]) -> Vec<(&'static str, Json)> {
    let ratio = |ratio: Ratio| {
        Json::map(vec![
            ("covered", whole(ratio.covered)),
            ("total", whole(ratio.total)),
            ("percent", Json::text(&format!("{:.2}", ratio.percent()))),
        ])
    };
    let [lines, branches, functions, statements] = names;
    vec![
        ("lines", ratio(lines)),
        ("branches", ratio(branches)),
        ("functions", ratio(functions)),
        ("statements", ratio(statements)),
    ]
}

fn json(modules: &[CoveredModule]) -> String {
    let file = |module: &CoveredModule| {
        let one = module.coverage();
        let mut members = vec![("file", Json::text(&module.name))];
        members.extend(ratios_json([
            one.lines,
            one.branches,
            one.functions,
            one.statements,
        ]));
        let lines = one.uncovered_lines.iter();
        let lines = lines.map(|line| Json::Int(i64::from(*line)));
        members.push(("uncoveredLines", Json::List(lines.collect())));
        let branches = one.uncovered_branches.iter().map(|span| {
            Json::map(vec![
                ("line", Json::Int(i64::from(span.start.line))),
                ("column", Json::Int(i64::from(span.start.column))),
            ])
        });
        members.push(("uncoveredBranches", Json::List(branches.collect())));
        Json::map(members)
    };
    let document = Json::map(vec![
        ("total", Json::map(ratios_json(totals(modules)))),
        ("files", Json::List(modules.iter().map(file).collect())),
    ]);
    document.write()
}

/// The files of the coverage report, each by its name from `--out`, `/` between its
/// directories: `index.html`, `coverage.json`, and a page for each module under its
/// path.
#[must_use]
pub fn coverage_files(modules: &[CoveredModule]) -> Vec<(String, String)> {
    let mut files = vec![
        (String::from("index.html"), index(modules)),
        (String::from("coverage.json"), json(modules)),
    ];
    for module in modules {
        let name = format!("{}.html", parts_of(&module.name).join("/"));
        files.push((name, source_page(module)));
    }
    files
}
