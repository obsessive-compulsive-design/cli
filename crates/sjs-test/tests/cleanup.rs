//! STORIES.md US-141: a run leaves nothing behind. Alone in its file, so that no
//! other test of this process is in the middle of a run.

use sjs_test::{run_tests, Kind, Runtime, Version};
use std::path::{Path, PathBuf};

#[test]
fn a_run_removes_the_directory_it_wrote_the_host_to() {
    let version = Version {
        major: 0,
        minor: 0,
        patch: 0,
    };
    let runtime = |program: &str| Runtime {
        kind: Kind::Node,
        path: PathBuf::from(program),
        version,
    };
    let ran = run_tests(&runtime("node"), Path::new("."), &[], 100).expect("node runs");
    assert!(ran.events.is_empty(), "{ran:?}");
    assert!(run_tests(
        &runtime("no-such-runtime-as-this"),
        Path::new("."),
        &[],
        100
    )
    .is_err());
    let mine = format!("sjs-test-{}-", std::process::id());
    let left: Vec<_> = std::fs::read_dir(std::env::temp_dir())
        .expect("the temporary directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&mine))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}
