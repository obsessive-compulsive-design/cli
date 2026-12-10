//! STORIES.md US-142: which runtime the tests run on (SPEC.md §10.1). The `PATH`
//! is a fake one: directories of scripts that say a version.
#![cfg(unix)]

use sjs_test::{detect, launcher, parse_version, Detection, Kind, Runtime, Version};
use sjs_testkit::fs::TempDir;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// A directory with programs that each print what they are given to.
fn bin(dir: &TempDir, name: &str, programs: &[(&str, &str)]) -> PathBuf {
    for (program, prints) in programs {
        let script = format!("#!/bin/sh\necho \"{prints}\"\n");
        let path = dir
            .write(&format!("{name}/{program}"), &script)
            .expect("a program");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("a mode");
    }
    dir.path().join(name)
}

/// The environment: a `PATH` of these directories, and these variables.
fn vars(dirs: &[&PathBuf], others: &[(&str, &str)]) -> Vec<(String, String)> {
    let path = std::env::join_paths(dirs).expect("a PATH");
    let mut vars = vec![("PATH".to_owned(), path.to_str().expect("UTF-8").to_owned())];
    vars.extend(
        others
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    vars
}

fn version(major: u64, minor: u64, patch: u64) -> Version {
    Version {
        major,
        minor,
        patch,
    }
}

/// What was found, as `kind version @ directory`, with the notes.
fn told(found: &Detection, dir: &TempDir) -> (String, Vec<String>) {
    let root = dir.path().to_str().expect("UTF-8");
    let runtime = found.runtime.as_ref().map_or("none".to_owned(), |runtime| {
        let at = runtime.path.to_str().expect("UTF-8").replace(root, "");
        format!("{runtime} @ {at}")
    });
    let notes = found.notes.iter().map(|note| note.replace(root, ""));
    (runtime, notes.collect())
}

#[test]
fn the_first_of_node_deno_and_bun_on_the_path_is_used() {
    let dir = TempDir::new("us142").expect("a temporary directory");
    let all = bin(
        &dir,
        "all",
        &[
            ("node", "v24.0.0"),
            (
                "deno",
                "deno 2.1.4 (stable, release, aarch64-apple-darwin)\nv8 13.0.245.12",
            ),
            ("bun", "1.1.38"),
        ],
    );
    let later = bin(&dir, "later", &[("node", "v25.1.0"), ("bun", "1.0.0")]);
    let found = detect(&vars(&[&all, &later], &[]));
    assert_eq!(
        found,
        Detection {
            runtime: Some(Runtime {
                kind: Kind::Node,
                path: all.join("node"),
                version: version(24, 0, 0)
            }),
            notes: Vec::new()
        }
    );
    assert_eq!(found.runtime.expect("found").to_string(), "node 24.0.0");
    let no_node = bin(
        &dir,
        "no-node",
        &[("deno", "deno 2.0.0"), ("bun", "1.1.38")],
    );
    assert_eq!(
        told(&detect(&vars(&[&no_node, &all], &[])), &dir),
        ("node 24.0.0 @ /all/node".to_owned(), Vec::new()),
        "node anywhere on the PATH comes before deno"
    );
    assert_eq!(
        told(&detect(&vars(&[&no_node], &[])), &dir).0,
        "deno 2.0.0 @ /no-node/deno"
    );
    let only_bun = bin(&dir, "only-bun", &[("bun", "1.1.38")]);
    assert_eq!(
        told(&detect(&vars(&[&only_bun], &[])), &dir).0,
        "bun 1.1.38 @ /only-bun/bun"
    );
    assert_eq!(
        told(&detect(&vars(&[&later, &all], &[])), &dir).0,
        "node 25.1.0 @ /later/node",
        "the first on the PATH, not the newest"
    );
}

#[test]
fn a_runtime_that_is_too_old_is_passed_over_with_a_note() {
    let dir = TempDir::new("us142").expect("a temporary directory");
    let old = bin(&dir, "old", &[("node", "v23.9.9"), ("deno", "deno 1.46.3")]);
    let new = bin(&dir, "new", &[("node", "v24.13.1")]);
    assert_eq!(
        told(&detect(&vars(&[&old, &new], &[])), &dir),
        (
            "node 24.13.1 @ /new/node".to_owned(),
            vec!["node 23.9.9 at /old/node is older than node 24: skipped".to_owned()]
        ),
        "the search goes on down the PATH"
    );
    let bun = bin(&dir, "bun", &[("bun", "0.8.1")]);
    let newer = bin(&dir, "newer", &[("deno", "deno 2.0.0")]);
    assert_eq!(
        told(&detect(&vars(&[&old, &bun, &newer], &[])), &dir),
        (
            "deno 2.0.0 @ /newer/deno".to_owned(),
            vec![
                "node 23.9.9 at /old/node is older than node 24: skipped".to_owned(),
                "deno 1.46.3 at /old/deno is older than deno 2: skipped".to_owned()
            ]
        ),
        "and on to the next runtime"
    );
    assert_eq!(
        told(&detect(&vars(&[&old, &bun], &[])), &dir),
        (
            "none".to_owned(),
            vec![
                "node 23.9.9 at /old/node is older than node 24: skipped".to_owned(),
                "deno 1.46.3 at /old/deno is older than deno 2: skipped".to_owned(),
                "bun 0.8.1 at /bun/bun is older than bun 1: skipped".to_owned()
            ]
        ),
        "none that is new enough is none"
    );
}

#[test]
fn what_says_no_version_or_cannot_be_run_is_as_if_it_were_not_there() {
    let dir = TempDir::new("us142").expect("a temporary directory");
    let odd = bin(
        &dir,
        "odd",
        &[("node", "node: version twenty-four"), ("deno", "24")],
    );
    let good = bin(&dir, "good", &[("node", "v24.2.0")]);
    assert_eq!(
        told(&detect(&vars(&[&odd, &good], &[])), &dir),
        ("node 24.2.0 @ /good/node".to_owned(), Vec::new())
    );
    assert_eq!(
        told(&detect(&vars(&[&odd], &[])), &dir),
        ("none".to_owned(), Vec::new())
    );
    std::fs::create_dir_all(dir.path().join("named/node")).expect("a directory named node");
    let named = dir.path().join("named");
    assert_eq!(
        told(&detect(&vars(&[&named, &good], &[])), &dir).0,
        "node 24.2.0 @ /good/node",
        "a directory named node is no node"
    );
    let plain = dir
        .write("plain/node", "#!/bin/sh\necho v24.0.0\n")
        .expect("a file");
    let plain = plain.parent().expect("its directory").to_path_buf();
    assert_eq!(
        told(&detect(&vars(&[&plain], &[])), &dir).0,
        "none",
        "a file that may not be run is no node"
    );
    let missing = dir.path().join("no-such-directory");
    assert_eq!(told(&detect(&vars(&[&missing], &[])), &dir).0, "none");
    assert_eq!(
        detect(&[("HOME".to_owned(), "/home".to_owned())]),
        Detection {
            runtime: None,
            notes: Vec::new()
        },
        "no PATH is an empty one"
    );
}

#[test]
fn the_runtime_that_launched_sjs_comes_first() {
    let dir = TempDir::new("us142").expect("a temporary directory");
    let all = bin(
        &dir,
        "all",
        &[
            ("node", "v24.0.0"),
            ("deno", "deno 2.1.4"),
            ("bun", "1.1.38"),
        ],
    );
    let agent = |agent: &str| vars(&[&all], &[("npm_config_user_agent", agent)]);
    let by = |vars: &[(String, String)]| told(&detect(vars), &dir).0;
    assert_eq!(
        by(&agent("npm/10.9.0 node/v24.0.0 darwin arm64")),
        "node 24.0.0 @ /all/node"
    );
    assert_eq!(
        by(&agent("bun/1.1.38 npm/? node/v22.6.0 darwin arm64")),
        "bun 1.1.38 @ /all/bun"
    );
    assert_eq!(
        by(&agent("deno/2.1.4 npm/? deno/2.1.4 macos aarch64")),
        "deno 2.1.4 @ /all/deno"
    );
    assert_eq!(
        by(&agent("pnpm/9.0.0 npm/? node/v24.0.0")),
        "node 24.0.0 @ /all/node"
    );
    assert_eq!(
        by(&agent("")),
        "node 24.0.0 @ /all/node",
        "an empty one says nothing"
    );
    assert_eq!(
        by(&vars(&[&all], &[("DENO_VERSION", "2.1.4")])),
        "deno 2.1.4 @ /all/deno"
    );
    assert_eq!(
        by(&vars(&[&all], &[("BUN_VERSION", "1.1.38")])),
        "bun 1.1.38 @ /all/bun"
    );
    assert_eq!(
        by(&vars(
            &[&all],
            &[
                ("BUN", "1"),
                ("DENO", "1"),
                ("npm_config_user_agent", "npm/10")
            ]
        )),
        "node 24.0.0 @ /all/node",
        "the user agent is asked first"
    );
    assert_eq!(
        by(&vars(&[&all], &[("BUN", "1"), ("DENO", "1")])),
        "deno 2.1.4 @ /all/deno",
        "then Deno"
    );
    let old = bin(&dir, "old", &[("bun", "0.9.0"), ("node", "v24.5.0")]);
    assert_eq!(
        told(&detect(&vars(&[&old], &[("BUN_VERSION", "0.9.0")])), &dir),
        (
            "node 24.5.0 @ /old/node".to_owned(),
            vec![
                "bun 0.9.0 at /old/bun is older than bun 1: skipped".to_owned(),
                "sjs was launched by bun, and no bun 1 or newer is on the PATH: looking for another"
                    .to_owned()
            ]
        )
    );
    let none = dir.path().join("none");
    assert_eq!(
        told(&detect(&vars(&[&none], &[("npm_config_user_agent", "npm/10")])), &dir),
        (
            "none".to_owned(),
            vec![
                "sjs was launched by node, and no node 24 or newer is on the PATH: looking for another"
                    .to_owned()
            ]
        )
    );
}

#[test]
fn the_launcher_is_read_off_the_environment() {
    let env = |pairs: &[(&str, &str)]| vars(&[], pairs);
    assert_eq!(launcher(&env(&[])), None);
    assert_eq!(
        launcher(&env(&[("npm_config_user_agent", "yarn/4.0.0")])),
        Some(Kind::Node)
    );
    assert_eq!(
        launcher(&env(&[("npm_config_user_agent", "bun")])),
        Some(Kind::Bun)
    );
    assert_eq!(
        launcher(&env(&[("npm_config_user_agent", "deno/2")])),
        Some(Kind::Deno)
    );
    assert_eq!(
        launcher(&env(&[("npm_config_user_agent", "bunny/1")])),
        Some(Kind::Node)
    );
    assert_eq!(launcher(&env(&[("DENO", "")])), Some(Kind::Deno));
    assert_eq!(launcher(&env(&[("DENO_DIR", "/cache")])), Some(Kind::Deno));
    assert_eq!(launcher(&env(&[("DENOTE", "x"), ("BUNDLE", "x")])), None);
    assert_eq!(launcher(&env(&[("BUN", "")])), Some(Kind::Bun));
    assert_eq!(launcher(&env(&[("BUN_ENV", "x")])), Some(Kind::Bun));
    assert_eq!(
        launcher(&env(&[("BUN_INSTALL", "/home/me/.bun")])),
        None,
        "where Bun is installed says nothing of what launched sjs"
    );
    assert_eq!(launcher(&env(&[("DENO_INSTALL", "/x")])), Some(Kind::Deno));
    assert_eq!(launcher(&env(&[("deno", "x"), ("bun_env", "x")])), None);
}

#[test]
fn a_version_is_three_numbers_in_the_first_line() {
    assert_eq!(parse_version("v24.13.1\n"), Some(version(24, 13, 1)));
    assert_eq!(parse_version("1.1.38"), Some(version(1, 1, 38)));
    assert_eq!(
        parse_version("deno 2.1.4 (stable, release, aarch64-apple-darwin)\nv8 13.0.245.12-rusty"),
        Some(version(2, 1, 4))
    );
    assert_eq!(
        parse_version("v25.0.0-nightly20251010abcdef"),
        Some(version(25, 0, 0))
    );
    assert_eq!(parse_version("1.2.3+build.5"), Some(version(1, 2, 3)));
    for odd in [
        "",
        "\nv24.0.0",
        "24",
        "v24.1",
        "24.1.0.2",
        "v24.x.0",
        "twenty",
        "v-1.0.0",
        "vv1.2.3",
    ] {
        assert_eq!(parse_version(odd), None, "{odd:?}");
    }
    assert!(version(24, 0, 0) > version(23, 99, 99) && version(2, 1, 0) > version(2, 0, 9));
    assert_eq!(version(24, 1, 2).to_string(), "24.1.2");
    assert_eq!(Kind::ALL.map(Kind::name), ["node", "deno", "bun"]);
    assert_eq!(Kind::ALL.map(Kind::minimum), [24, 2, 1]);
}
