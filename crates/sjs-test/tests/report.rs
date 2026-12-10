//! STORIES.md US-144: the reporters and the exit code (SPEC.md §10.4).

use sjs_test::{
    exit_code, render, results, run_tests, Event, FileResult, Kind, Outcome, Reporter, Runtime,
    TestResult, Version,
};
use sjs_testkit::fs::TempDir;
use sjs_testkit::snapshot;
use std::path::{Path, PathBuf};

fn runtime() -> Runtime {
    Runtime {
        kind: Kind::Node,
        path: PathBuf::from("node"),
        version: Version {
            major: 24,
            minor: 1,
            patch: 0,
        },
    }
}

/// A file of the project, or a path that is whole already.
fn path_of(file: &str) -> String {
    if file.starts_with('/') {
        return file.to_owned();
    }
    format!("/project/{file}")
}

const WHEN: &str = "2026-12-10T08:00:00Z";

fn start(file: &str, name: &str) -> Event {
    Event::Start {
        file: path_of(file),
        name: name.to_owned(),
    }
}

fn pass(file: &str, name: &str, duration_ms: i64) -> Event {
    Event::Pass {
        file: path_of(file),
        name: name.to_owned(),
        duration_ms,
    }
}

fn fail(file: &str, name: &str, message: &str, at: (i64, i64)) -> Event {
    Event::Fail {
        file: path_of(file),
        name: name.to_owned(),
        message: message.to_owned(),
        line: at.0,
        column: at.1,
    }
}

fn skip(file: &str, name: &str) -> Event {
    Event::Skip {
        file: path_of(file),
        name: name.to_owned(),
    }
}

fn timeout(file: &str, name: &str) -> Event {
    Event::Timeout {
        file: path_of(file),
        name: name.to_owned(),
    }
}

fn done(file: &str, error: &str) -> Event {
    Event::Done {
        file: path_of(file),
        tests: 0,
        failed: 0,
        error: error.to_owned(),
    }
}

/// A run of six files, told out of order as files run at once: one that passes,
/// one with every kind of result, one that threw at its top, one that was stopped,
/// one with no tests and one outside the project.
fn suite() -> Vec<Event> {
    vec![
        start("src/math.test.js", "adds"),
        start("src/all.test.js", "suite passes"),
        Event::Output("said by a test".to_owned()),
        pass("src/all.test.js", "suite passes", 12),
        pass("src/math.test.js", "adds", 1500),
        start("src/all.test.js", "suite fails # 1 <b> & \"co\""),
        fail(
            "src/all.test.js",
            "suite fails # 1 <b> & \"co\"",
            "expected 2 to be 3",
            (7, 5),
        ),
        done("src/top.test.js", "at the top (line 2)"),
        skip("src/all.test.js", "suite waits"),
        start("src/math.test.js", "multiplies"),
        pass("src/math.test.js", "multiplies", 2),
        done("src/math.test.js", ""),
        start("src/all.test.js", "two\nlines \\ and a\ttab"),
        fail(
            "src/all.test.js",
            "two\nlines \\ and a\ttab",
            "no key\nat all \u{1}",
            (23, 0),
        ),
        start("src/all.test.js", "thrown from nowhere"),
        fail("src/all.test.js", "thrown from nowhere", "lost", (0, 0)),
        start("src/all.test.js", "hangs"),
        timeout("src/all.test.js", "hangs"),
        done("src/all.test.js", ""),
        done("src/empty.test.js", ""),
        timeout("src/spins.test.js", ""),
        done(
            "src/spins.test.js",
            "stopped: nothing was heard for 10100 ms",
        ),
        start("/elsewhere/out.test.js", "is outside"),
        pass("/elsewhere/out.test.js", "is outside", 0),
        done("/elsewhere/out.test.js", ""),
    ]
}

fn told() -> Vec<FileResult> {
    results(&suite(), Path::new("/project"))
}

#[test]
fn the_results_of_a_run_are_its_files_by_path_with_their_tests_in_order() {
    let files = told();
    let named: Vec<(&str, usize, bool, Option<&str>)> = files
        .iter()
        .map(|file| {
            (
                file.file.as_str(),
                file.tests.len(),
                file.failed(),
                file.error.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            ("/elsewhere/out.test.js", 1, false, None),
            ("src/all.test.js", 6, true, None),
            ("src/empty.test.js", 0, false, None),
            ("src/math.test.js", 2, false, None),
            (
                "src/spins.test.js",
                0,
                true,
                Some("stopped: nothing was heard for 10100 ms")
            ),
            ("src/top.test.js", 0, true, Some("at the top (line 2)")),
        ],
        "a path is from the base when it is under it, and whole when it is not"
    );
    assert_eq!(
        files[3].tests,
        [
            TestResult {
                name: "adds".to_owned(),
                outcome: Outcome::Passed,
                duration_ms: 1500
            },
            TestResult {
                name: "multiplies".to_owned(),
                outcome: Outcome::Passed,
                duration_ms: 2
            }
        ]
    );
    let outcomes: Vec<&Outcome> = files[1].tests.iter().map(|test| &test.outcome).collect();
    assert_eq!(
        outcomes,
        [
            &Outcome::Passed,
            &Outcome::Failed {
                message: "expected 2 to be 3".to_owned(),
                line: 7,
                column: 5
            },
            &Outcome::Skipped,
            &Outcome::Failed {
                message: "no key\nat all \u{1}".to_owned(),
                line: 23,
                column: 0
            },
            &Outcome::Failed {
                message: "lost".to_owned(),
                line: 0,
                column: 0
            },
            &Outcome::TimedOut,
        ]
    );
    assert_eq!(exit_code(&files), 3, "the files that failed");
    let unfinished = results(
        &[start("a.test.js", "one"), pass("a.test.js", "one", 1)],
        Path::new("/other"),
    );
    assert_eq!(
        (
            unfinished[0].file.as_str(),
            unfinished[0].error.as_deref(),
            exit_code(&unfinished)
        ),
        (
            "/project/a.test.js",
            Some("the host ended before the file was done"),
            1
        )
    );
    assert_eq!(results(&[], Path::new("/project")), Vec::new());
    assert_eq!(exit_code(&[]), 0);
}

#[test]
fn tap_is_a_point_for_each_test_with_what_failed_in_yaml() {
    let text = render(Reporter::Tap, &told(), &runtime(), WHEN);
    snapshot!("report.tap", &text);
    assert!(
        text.starts_with("TAP version 14\n1..11\nok 1 - /elsewhere/out.test.js: is outside\nok 2 - src/all.test.js: suite passes\nnot ok 3 - src/all.test.js: suite fails \\# 1 <b> & \"co\"\n  ---\n  message: \"expected 2 to be 3\"\n  at: \"src/all.test.js:7:5\"\n  ...\nok 4 - src/all.test.js: suite waits # SKIP\nnot ok 5 - src/all.test.js: two\\nlines \\\\ and a\ttab\n  ---\n  message: \"no key\\nat all \\u0001\"\n  at: \"src/all.test.js:23\"\n  ...\nnot ok 6 - src/all.test.js: thrown from nowhere\n  ---\n  message: \"lost\"\n  at: \"src/all.test.js\"\n  ...\nnot ok 7 - src/all.test.js: hangs\n  ---\n  message: \"took longer than a test may\"\n  at: \"src/all.test.js\"\n  ...\nok 8 - src/math.test.js: adds\n"),
        "{text}"
    );
    assert!(
        text.ends_with("not ok 10 - src/spins.test.js\n  ---\n  message: \"stopped: nothing was heard for 10100 ms\"\n  ...\nnot ok 11 - src/top.test.js\n  ---\n  message: \"at the top (line 2)\"\n  ...\n# src/empty.test.js: no tests\n# tests: 9, passed: 4, failed: 4, skipped: 1\n# files: 6, failed: 3\n# runtime: node 24.1.0\n"),
        "{text}"
    );
    for line in text.lines().filter(|line| line.contains("ok ")) {
        assert_eq!(
            line.matches(" # ").count(),
            usize::from(line.ends_with(" # SKIP")),
            "{line}"
        );
    }
    assert_eq!(
        render(Reporter::Tap, &[], &runtime(), WHEN),
        "TAP version 14\n1..0\n# tests: 0, passed: 0, failed: 0, skipped: 0\n# files: 0, failed: 0\n# runtime: node 24.1.0\n"
    );
    let odd = results(
        &[done("a # b\r.test.js", ""), done("c # d.test.js", "left")],
        Path::new("/project"),
    );
    assert_eq!(
        render(Reporter::Tap, &odd, &runtime(), WHEN),
        "TAP version 14\n1..1\nnot ok 1 - c \\# d.test.js\n  ---\n  message: \"left\"\n  ...\n# a \\# b\\r.test.js: no tests\n# tests: 0, passed: 0, failed: 0, skipped: 0\n# files: 2, failed: 1\n# runtime: node 24.1.0\n"
    );
}

#[test]
fn dots_is_a_mark_for_each_test_then_what_failed_and_what_was_skipped() {
    let text = render(Reporter::Dots, &told(), &runtime(), WHEN);
    snapshot!("report.dots", &text);
    assert_eq!(
        text,
        ".\u{2e}FsFFF..EE\n\nsrc/all.test.js:7:5: suite fails # 1 <b> & \"co\": expected 2 to be 3\nsrc/all.test.js:23: two\nlines \\ and a\ttab: no key\nat all \u{1}\nsrc/all.test.js: thrown from nowhere: lost\nsrc/all.test.js: hangs: took longer than a test may\nsrc/spins.test.js: stopped: nothing was heard for 10100 ms\nsrc/top.test.js: at the top (line 2)\nskipped: src/all.test.js: suite waits\nsrc/empty.test.js: no tests\n9 tests: 4 passed, 4 failed, 1 skipped; 6 files, 3 failed; node 24.1.0\n"
    );
    assert_eq!(
        render(Reporter::Dots, &[], &runtime(), WHEN),
        "\n\n0 tests: 0 passed, 0 failed, 0 skipped; 0 files, 0 failed; node 24.1.0\n"
    );
}

#[test]
fn junit_is_a_suite_for_each_file_at_the_time_it_is_given() {
    let text = render(Reporter::Junit, &told(), &runtime(), WHEN);
    snapshot!("report.junit", &text);
    assert_eq!(
        sjs_testkit::html::well_formed(
            &text
                .replace("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n", "")
                .replace("system-err", "systemerr")
        ),
        Ok(())
    );
    assert!(
        text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"sjs test\" tests=\"9\" failures=\"4\" errors=\"2\" skipped=\"1\" time=\"1.514\">\n  <testsuite name=\"/elsewhere/out.test.js\" tests=\"1\" failures=\"0\" errors=\"0\" skipped=\"0\" time=\"0.000\" timestamp=\"2026-12-10T08:00:00Z\">\n    <properties>\n      <property name=\"runtime\" value=\"node 24.1.0\"></property>\n    </properties>\n    <testcase name=\"is outside\" classname=\"/elsewhere/out.test.js\" time=\"0.000\"></testcase>\n  </testsuite>\n  <testsuite name=\"src/all.test.js\" tests=\"6\" failures=\"4\" errors=\"0\" skipped=\"1\" time=\"0.012\" timestamp=\"2026-12-10T08:00:00Z\">\n"),
        "{text}"
    );
    assert!(
        text.contains("    <testcase name=\"suite fails # 1 &lt;b&gt; &amp; &quot;co&quot;\" classname=\"src/all.test.js\" time=\"0.000\">\n      <failure message=\"expected 2 to be 3\">src/all.test.js:7:5</failure>\n    </testcase>\n    <testcase name=\"suite waits\" classname=\"src/all.test.js\" time=\"0.000\">\n      <skipped></skipped>\n    </testcase>\n    <testcase name=\"two&#10;lines \\ and a&#9;tab\" classname=\"src/all.test.js\" time=\"0.000\">\n      <failure message=\"no key&#10;at all \u{fffd}\">src/all.test.js:23</failure>\n"),
        "{text}"
    );
    assert!(
        text.contains("  <testsuite name=\"src/math.test.js\" tests=\"2\" failures=\"0\" errors=\"0\" skipped=\"0\" time=\"1.502\" timestamp=\"2026-12-10T08:00:00Z\">") && text.contains("<testcase name=\"adds\" classname=\"src/math.test.js\" time=\"1.500\"></testcase>"),
        "{text}"
    );
    assert!(
        text.ends_with("  <testsuite name=\"src/top.test.js\" tests=\"0\" failures=\"0\" errors=\"1\" skipped=\"0\" time=\"0.000\" timestamp=\"2026-12-10T08:00:00Z\">\n    <properties>\n      <property name=\"runtime\" value=\"node 24.1.0\"></property>\n    </properties>\n    <system-err>at the top (line 2)</system-err>\n  </testsuite>\n</testsuites>\n"),
        "{text}"
    );
    let other = render(Reporter::Junit, &told(), &runtime(), "<then> & \"now\"\r");
    assert!(
        other.contains("timestamp=\"&lt;then&gt; &amp; &quot;now&quot;&#13;\""),
        "{other}"
    );
    assert_eq!(
        render(Reporter::Junit, &[], &runtime(), WHEN),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"sjs test\" tests=\"0\" failures=\"0\" errors=\"0\" skipped=\"0\" time=\"0.000\">\n</testsuites>\n"
    );
}

#[test]
fn json_is_the_same_results_as_a_document() {
    let text = render(Reporter::Json, &told(), &runtime(), WHEN);
    snapshot!("report.json", &text);
    let document = sjs_diag::Json::read(&text).expect("JSON");
    let text_of = |json: &sjs_diag::Json, key: &str| {
        let value = json.get(key).and_then(sjs_diag::Json::as_text);
        value.map(str::to_owned)
    };
    assert_eq!(
        text_of(&document, "runtime").as_deref(),
        Some("node 24.1.0")
    );
    assert_eq!(
        document.get("summary").map(sjs_diag::Json::write).as_deref(),
        Some("{\n  \"files\": 6,\n  \"failedFiles\": 3,\n  \"tests\": 9,\n  \"passed\": 4,\n  \"failed\": 4,\n  \"skipped\": 1\n}\n")
    );
    let files = document
        .get("files")
        .and_then(sjs_diag::Json::as_list)
        .expect("files");
    assert_eq!(files.len(), 6);
    assert_eq!(
        files[1].get("tests").and_then(sjs_diag::Json::as_list).expect("tests")[1].write(),
        "{\n  \"name\": \"suite fails # 1 <b> & \\\"co\\\"\",\n  \"status\": \"fail\",\n  \"duration\": 0,\n  \"message\": \"expected 2 to be 3\",\n  \"line\": 7,\n  \"column\": 5\n}\n"
    );
    let statuses: Vec<Option<String>> = files[1]
        .get("tests")
        .and_then(sjs_diag::Json::as_list)
        .expect("tests")
        .iter()
        .map(|test| text_of(test, "status"))
        .collect();
    let statuses: Vec<&str> = statuses.iter().flatten().map(String::as_str).collect();
    assert_eq!(
        statuses,
        ["pass", "fail", "skip", "fail", "fail", "timeout"]
    );
    assert_eq!(
        files[3].write(),
        "{\n  \"file\": \"src/math.test.js\",\n  \"failed\": false,\n  \"error\": null,\n  \"tests\": [\n    {\n      \"name\": \"adds\",\n      \"status\": \"pass\",\n      \"duration\": 1500\n    },\n    {\n      \"name\": \"multiplies\",\n      \"status\": \"pass\",\n      \"duration\": 2\n    }\n  ]\n}\n"
    );
    assert_eq!(
        files[5].write(),
        "{\n  \"file\": \"src/top.test.js\",\n  \"failed\": true,\n  \"error\": \"at the top (line 2)\",\n  \"tests\": []\n}\n"
    );
}

#[test]
fn the_exit_code_is_the_files_that_failed_and_255_at_the_most() {
    let failing = |count: usize| -> Vec<Event> {
        let files = (0..count).map(|at| done(&format!("f{at}.test.js"), "left"));
        files.chain([done("ok.test.js", "")]).collect()
    };
    let code = |count: usize| exit_code(&results(&failing(count), Path::new("/project")));
    assert_eq!(
        [code(0), code(1), code(254), code(255), code(256), code(300)],
        [0, 1, 254, 255, 255, 255]
    );
    let one_test = results(
        &[
            start("a.test.js", "x"),
            timeout("a.test.js", "x"),
            done("a.test.js", ""),
            skip("b.test.js", "y"),
            done("b.test.js", ""),
        ],
        Path::new("/project"),
    );
    assert_eq!(
        exit_code(&one_test),
        1,
        "a test that took too long fails its file, a skip does not"
    );
}

#[test]
fn only_narrows_the_run_and_the_rest_is_told_as_skipped() {
    let dir = TempDir::new("us144").expect("a temporary directory");
    let file = dir
        .write(
            "focus.test.js",
            "it(\"is left\", () => {\n  expect(1).toBe(2)\n})\n\nit.only(\"is run\", () => {\n  expect(1).toBe(1)\n})\n\ndescribe.only(\"suite\", () => {\n  it(\"is run too\", () => {\n    expect(2).toBe(3)\n  })\n})\n",
        )
        .expect("a test file");
    let base = std::fs::canonicalize(dir.path()).expect("the project");
    let file = std::fs::canonicalize(file).expect("the file");
    let node = Runtime {
        version: Version {
            major: 0,
            minor: 0,
            patch: 0,
        },
        ..runtime()
    };
    let run = run_tests(&node, &base, &[file], 300).expect("node runs");
    let files = results(&run.events, &base);
    assert_eq!(
        render(Reporter::Tap, &files, &node, WHEN),
        "TAP version 14\n1..3\nok 1 - focus.test.js: is left # SKIP\nok 2 - focus.test.js: is run\nnot ok 3 - focus.test.js: suite is run too\n  ---\n  message: \"expected 2 to be 3\"\n  at: \"focus.test.js:11:5\"\n  ...\n# tests: 3, passed: 1, failed: 1, skipped: 1\n# files: 1, failed: 1\n# runtime: node 0.0.0\n",
        "{}",
        run.stderr
    );
    assert_eq!(exit_code(&files), 1);
}
