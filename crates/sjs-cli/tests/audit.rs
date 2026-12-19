//! The final conformance audit (STORIES.md US-165, SPEC.md §11.3): every story is
//! merged; every code has a fixture that triggers it, a near miss that does not,
//! and a fixture on each side of every boundary the spec names for it; every
//! example of `SPEC.md` is a fixture; every mutant that survives is explained; and
//! CI asserts the acceptance criteria.

use sjs_diag::Code;
use sjs_testkit::conformance::{discover, expectations_of};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = workspace_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// The lines of a table that are no comment and not empty.
fn rows(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
}

/// The codes each fixture expects, by the name of the fixture.
fn expected() -> BTreeMap<String, BTreeSet<String>> {
    let fixtures = discover(&workspace_root().join("tests/conformance")).expect("readable");
    let mut found = BTreeMap::new();
    for fixture in &fixtures {
        let expectations = expectations_of(fixture).unwrap_or_default();
        let codes: BTreeSet<String> = expectations.into_iter().map(|e| e.code).collect();
        found.insert(fixture.name.clone(), codes);
    }
    found
}

#[test]
fn every_story_is_merged() {
    let stories = read("STORIES.md");
    let lines: Vec<&str> = stories.lines().collect();
    let headed = lines
        .windows(2)
        .filter(|pair| pair[0].starts_with("#### US-"));
    let open: Vec<&str> = headed
        .filter(|pair| !pair[1].contains("**Status: complete**"))
        .map(|pair| pair[0])
        .collect();
    assert_eq!(open, [""; 0], "stories that are not marked complete");
    // The table of US-007 names a story for every code, and each is one of them.
    let table = read("tests/conformance/codes.txt");
    for row in rows(&table) {
        let story = row.split_whitespace().nth(1).expect("a story");
        let heading = format!("#### {story} ");
        assert!(stories.contains(&heading), "{row}: no such story");
    }
}

#[test]
fn every_code_has_a_trigger_a_near_miss_and_a_fixture_on_each_side_of_its_boundaries() {
    let expected = expected();
    let boundaries = read("tests/conformance/boundaries.txt");
    let boundaries: Vec<Vec<&str>> = rows(&boundaries)
        .map(|row| row.splitn(4, ' ').collect())
        .collect();
    let mut wrong = Vec::new();
    for row in &boundaries {
        let [code, at, past, what] = row.as_slice() else {
            panic!("boundaries.txt: {row:?} is no `CODE at past what`");
        };
        assert!(
            !what.trim().is_empty(),
            "boundaries.txt: {code} says no boundary"
        );
        match (expected.get(*at), expected.get(*past)) {
            (Some(at_it), Some(past_it)) => {
                if at_it.contains(*code) {
                    wrong.push(format!(
                        "{code}: {at} is at the boundary and expects {code}"
                    ));
                }
                if !past_it.contains(*code) {
                    wrong.push(format!(
                        "{code}: {past} is past the boundary and expects no {code}"
                    ));
                }
            }
            _ => wrong.push(format!("{code}: {at} or {past} is no fixture")),
        }
    }
    for code in Code::ALL {
        let code = code.as_str();
        let triggers = expected.values().any(|codes| codes.contains(code));
        if !triggers {
            wrong.push(format!("{code}: no fixture expects it"));
        }
        // A near miss is a fixture of the code's own directory that is named one
        // and does not expect the code, or the fixture at a boundary of the code.
        let in_its_directory = |name: &str| name.split('/').any(|part| part == code);
        let named = expected.iter().any(|(name, codes)| {
            let file = name.rsplit('/').next().unwrap_or_default();
            in_its_directory(name) && file.starts_with("near-miss") && !codes.contains(code)
        });
        let at_a_boundary = boundaries.iter().any(|row| row[0] == code);
        if !named && !at_a_boundary {
            wrong.push(format!(
                "{code}: no near-miss fixture in a directory named {code}"
            ));
        }
    }
    assert_eq!(wrong, [""; 0]);
    // The limits of §8.2 are each a boundary.
    for limit in ["E140", "E141", "E142", "E143", "E144", "E145"] {
        assert!(boundaries.iter().any(|row| row[0] == limit), "{limit}");
    }
}

/// An example of the spec: the name its fixture has, and its lines.
type Example = (String, Vec<String>);

/// The examples of a spec: each block fenced as `js`, named by the number of the
/// section it is in and its place among the examples of that section, from 1.
fn examples(spec: &str) -> Vec<Example> {
    let mut found: Vec<Example> = Vec::new();
    let mut section = String::from("0");
    let mut count = 0;
    let mut open: Option<Vec<String>> = None;
    for line in spec.lines() {
        match &mut open {
            Some(lines) if line.trim_end() == "```" => {
                count += 1;
                found.push((format!("{section}-{count}"), std::mem::take(lines)));
                open = None;
            }
            Some(lines) => lines.push(line.to_owned()),
            None if line.trim_end() == "```js" => open = Some(Vec::new()),
            None => {
                let heading = line.trim_start_matches('#');
                let number = heading.split_whitespace().next().unwrap_or_default();
                let numbered = number.starts_with(|first: char| first.is_ascii_digit());
                if line.starts_with('#') && numbered {
                    number.trim_end_matches('.').clone_into(&mut section);
                    count = 0;
                }
            }
        }
    }
    found
}

/// The codes a text names: `E` or `S` and three digits, as a word.
fn codes_named(text: &str) -> BTreeSet<String> {
    let words = text.split(|letter: char| !letter.is_ascii_alphanumeric());
    let named = words.filter(|word| {
        let digits = word.strip_prefix(['E', 'S']).unwrap_or_default();
        digits.len() == 3 && digits.bytes().all(|digit| digit.is_ascii_digit())
    });
    named.map(str::to_owned).collect()
}

/// What is wrong between the examples of a spec and the fixtures under
/// `tests/conformance/spec/`, each by its name with what it holds: an example
/// without a fixture, a fixture that is not its example line for line, a fixture
/// that does not expect exactly the codes its example names, and a fixture no
/// example is left for.
fn unmatched(spec: &str, fixtures: &BTreeMap<String, String>) -> Vec<String> {
    let mut wrong = Vec::new();
    let examples = examples(spec);
    for (name, lines) in &examples {
        let Some(fixture) = fixtures.get(name) else {
            wrong.push(format!(
                "§{name}: no fixture tests/conformance/spec/{name}.js"
            ));
            continue;
        };
        let body = fixture
            .lines()
            .filter(|line| !line.starts_with("// expect:"));
        if !body.eq(lines.iter().map(String::as_str)) {
            wrong.push(format!(
                "§{name}: the fixture is not the example, line for line"
            ));
        }
        let expects = fixture
            .lines()
            .filter(|line| line.starts_with("// expect:"));
        let expects: BTreeSet<String> = expects.flat_map(codes_named).collect();
        let names = codes_named(&lines.join("\n"));
        if expects != names {
            wrong.push(format!(
                "§{name}: the example names {names:?} and the fixture expects {expects:?}"
            ));
        }
    }
    let known: BTreeSet<&String> = examples.iter().map(|(name, _)| name).collect();
    let stale = fixtures.keys().filter(|name| !known.contains(name));
    wrong
        .extend(stale.map(|name| format!("spec/{name}.js: no example of the spec is left for it")));
    wrong
}

#[test]
fn every_example_of_the_spec_is_a_fixture_that_expects_what_it_names() {
    let spec = read("SPEC.md");
    let directory = workspace_root().join("tests/conformance/spec");
    let mut fixtures = BTreeMap::new();
    for entry in std::fs::read_dir(&directory).into_iter().flatten() {
        let path = entry.expect("an entry").path();
        let name = path
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        fixtures.insert(name, std::fs::read_to_string(&path).expect("a fixture"));
    }
    assert_eq!(unmatched(&spec, &fixtures), [""; 0]);
    // The grammar and the listing of the test API are fenced and are no programs.
    assert_eq!(
        spec.matches("\n```\n").count() % 2,
        0,
        "every fence is closed"
    );
}

#[test]
fn the_audit_of_the_examples_fails_for_an_example_without_its_fixture() {
    let spec = "# Spec\n\n## 3. Values\n\n```\nGrammar = \"no example\" ;\n```\n\n### 3.2 Inference\n\n```js\n/** One. */\nexport const ONE = 1\n```\n\nProse.\n\n```js\nconst nothing = null // E100\n```\n\n## 4. Next\n\n```js\nexport const TWO = 2\n```\n";
    let named: Vec<String> = examples(spec).into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        named,
        ["3.2-1", "3.2-2", "4-1"],
        "by section, then by place"
    );
    let none = BTreeMap::new();
    assert_eq!(
        unmatched(spec, &none),
        [
            "§3.2-1: no fixture tests/conformance/spec/3.2-1.js",
            "§3.2-2: no fixture tests/conformance/spec/3.2-2.js",
            "§4-1: no fixture tests/conformance/spec/4-1.js",
        ],
        "an example the spec gains is a failure until it has a fixture"
    );
    let fixture = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let all = BTreeMap::from([
        fixture("3.2-1", "/** One. */\nexport const ONE = 1\n"),
        fixture(
            "3.2-2",
            "// expect: E100 null-produced @2:17\nconst nothing = null // E100\n",
        ),
        fixture("4-1", "export const TWO = 2\n"),
    ]);
    assert_eq!(unmatched(spec, &all), [""; 0]);

    // A fixture that drifted from its example, one that expects what the example
    // does not name, one that does not expect what it names, and one left over.
    let drifted = BTreeMap::from([
        fixture("3.2-1", "/** One. */\nexport const ONE = 11\n"),
        fixture("3.2-2", "const nothing = null // E100\n"),
        fixture(
            "4-1",
            "// expect: S002 semicolon @2:1\nexport const TWO = 2\n",
        ),
        fixture("9-1", "export const GONE = 0\n"),
    ]);
    assert_eq!(
        unmatched(spec, &drifted),
        [
            "§3.2-1: the fixture is not the example, line for line",
            "§3.2-2: the example names {\"E100\"} and the fixture expects {}",
            "§4-1: the example names {} and the fixture expects {\"S002\"}",
            "spec/9-1.js: no example of the spec is left for it",
        ]
    );
    assert_eq!(
        codes_named("E100, S002; E10 E1000 X123 e100 (E207)"),
        BTreeSet::from(["E100".to_owned(), "E207".to_owned(), "S002".to_owned(),])
    );
}

/// A mutant as it is known whatever line it is on: its file, and what it does.
fn mutant(line: &str) -> Option<(String, String)> {
    let (file, rest) = line.split_once(':')?;
    let mut parts = rest.splitn(3, ':');
    let (row, column) = (parts.next()?, parts.next()?);
    let what = parts.next()?.trim();
    let placed = [row, column].iter().all(|part| part.parse::<u32>().is_ok());
    placed.then(|| (file.to_owned(), what.to_owned()))
}

#[test]
fn every_mutant_that_survives_is_explained() {
    // `scripts/mutants.sh` runs every mutant of the workspace and fails for one
    // that survives and is not in this list. Here the list is held to its form:
    // each mutant as `cargo mutants` names it, of a file that is there, followed
    // by the reason it is no fault, indented.
    let listed = read("tests/audit/survivors.txt");
    let mut explained = 0;
    let mut last: Option<String> = None;
    for line in rows(&listed) {
        if line.starts_with(' ') {
            assert!(last.take().is_some(), "a reason without a mutant: {line}");
            assert!(line.trim().len() > 20, "no reason to speak of: {line}");
            explained += 1;
            continue;
        }
        assert_eq!(last, None, "a mutant without a reason");
        let (file, what) = mutant(line).unwrap_or_else(|| panic!("no mutant: {line}"));
        assert!(workspace_root().join(&file).is_file(), "{file} is no file");
        assert!(
            what.starts_with("replace ") || what.starts_with("delete "),
            "{line}"
        );
        last = Some(line.to_owned());
    }
    assert_eq!(last, None, "a mutant without a reason");
    let mutants = rows(&listed).filter(|line| !line.starts_with(' ')).count();
    assert_eq!(explained, mutants);
    let script = read("scripts/mutants.sh");
    assert!(
        script.contains("cargo mutants --workspace"),
        "every mutant is run"
    );
    assert!(
        script.contains("tests/audit/survivors.txt"),
        "against this list"
    );
    assert_eq!(
        mutant("crates/a/src/b.rs:12:5: replace f -> bool with true"),
        Some((
            "crates/a/src/b.rs".to_owned(),
            "replace f -> bool with true".to_owned()
        ))
    );
    assert_eq!(mutant("crates/a/src/b.rs: replace"), None);
    assert_eq!(mutant("crates/a/src/b.rs:x:5: replace"), None);
    assert_eq!(mutant("no mutant"), None);
}

#[test]
fn ci_asserts_the_acceptance_criteria() {
    let ci = read(".github/workflows/ci.yml");
    // `dist/` is byte-identical to the checked sources: a test of `sjs build`.
    assert!(ci.contains("cargo test --workspace --all-targets"));
    let build = read("crates/sjs-cli/tests/build.rs");
    assert!(build
        .contains("fn a_clean_program_is_copied_byte_for_byte_with_its_report_and_its_types()"));
    // The four runners give one set of results.
    assert!(ci.contains("node scripts/portability.mjs"));
    let portability = read("scripts/portability.mjs");
    for runner in ["sjs test", "Jest", "Vitest", "Bun"] {
        assert!(portability.contains(runner), "{runner}");
    }
    // The throughput, and the re-check of a one-file edit.
    assert!(ci.contains("cargo bench -p sjs-cli"));
    assert!(read("benches/throughput.rs").contains("const FLOOR: u64 = 100_000;"));
    let recheck = read("benches/incremental.rs");
    assert!(recheck.contains("const CEILING: Duration = Duration::from_millis(100);"));
    let benches = read("crates/sjs-cli/Cargo.toml");
    assert!(
        benches.contains("name = \"throughput\"") && benches.contains("name = \"incremental\"")
    );
    // Every fixture, and this audit, run with the tests.
    assert!(workspace_root()
        .join("crates/sjs-cli/tests/conformance.rs")
        .is_file());
}

#[test]
fn the_host_boundary_is_written_down_from_the_ports() {
    let written = read("docs/host-boundary.md");
    assert!(written.contains("SPEC.md §5.2"));
    // Each host file of the port that is in the repository is told of.
    for host in ["host.js", "host-node.js", "host-deno.js", "host-bun.js"] {
        assert!(
            workspace_root().join("runtime").join(host).is_file(),
            "{host}"
        );
        assert!(written.contains(host), "{host} is not told of");
    }
}

#[test]
fn the_ports_pass_the_checker_and_leave_react_to_their_hosts() {
    use sjs_bind::Disk;
    for port in ["counter", "stopwatch"] {
        let base = workspace_root().join("ports").join(port);
        let base = std::fs::canonicalize(&base).expect("the port");
        // The component and its tests are a program the checker finds nothing in.
        let roots = [base.join("src/index.js"), base.join("src/index.test.js")];
        let (document, files) =
            sjs_cli::report::checked_program(&Disk, &base, &roots, false).expect("it loads");
        assert_eq!(document.diagnostics, [], "{port}");
        assert_eq!(files.len(), 2, "{port}: the host is no part of the program");
        // The component uses the hooks and the fragment its host gives it, and
        // names nothing of React itself.
        let module = read(&format!("ports/{port}/src/index.js"));
        for used in ["useState(", "useEffect(", "fragment,"] {
            assert!(module.contains(used), "{port}: {used}");
        }
        assert!(
            !module.contains("import "),
            "{port}: the module imports nothing"
        );
        // The host is beside `src`, imports React from a CDN, and passes it on.
        let host = read(&format!("ports/{port}/host.js"));
        assert!(
            host.contains("import React from \"https://esm.sh/react@19\""),
            "{port}"
        );
        for passed in [
            "React.useState",
            "React.useEffect",
            "React.Fragment",
            "./src/index.js",
        ] {
            assert!(host.contains(passed), "{port}: {passed}");
        }
        let written = read("docs/host-boundary.md");
        assert!(written.contains(&format!("ports/{port}")) || written.contains("`ports/`"));
    }
}

#[test]
fn the_framing_of_the_editors_client_is_a_port_that_is_in_use() {
    use sjs_bind::Disk;
    let base = workspace_root().join("editors/vscode/framing");
    let base = std::fs::canonicalize(&base).expect("the port");
    // The module and its tests are a program the checker finds nothing in.
    let roots = [base.join("src/index.js"), base.join("src/index.test.js")];
    let (document, files) =
        sjs_cli::report::checked_program(&Disk, &base, &roots, false).expect("it loads");
    assert_eq!(document.diagnostics, []);
    assert_eq!(files.len(), 2);
    // Its host loads it, and keeps what is node's: the module names none of it.
    let host = read("editors/vscode/client.js");
    assert!(host.contains("import('./framing/src/index.js')"));
    let module = read("editors/vscode/framing/src/index.js");
    for platform in ["Buffer", "require(", "process", "JSON."] {
        assert!(!module.contains(platform), "{platform} is the host's");
    }
    // The package the editor installs has the module in it.
    assert!(read("editors/vscode/package.sh").contains("framing/src/index.js"));
    assert!(read("docs/host-boundary.md").contains("editors/vscode/framing/src/index.js"));
}
