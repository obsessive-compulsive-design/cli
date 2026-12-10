//! STORIES.md US-160: the program the benchmarks infer is one the checker accepts,
//! and one that exercises generics and narrowing, not only declarations.

use sjs_cli::{run_in, EXIT_OK};
use sjs_testkit::corpus::generated;
use sjs_testkit::fs::TempDir;
use std::ffi::OsString;

#[test]
fn the_generated_program_is_checked_without_a_finding() {
    let dir = TempDir::new("us160").expect("a temporary directory");
    for (name, text) in generated(600) {
        dir.write(&name, &text).expect("a module");
    }
    let args = ["lint", "index.js", "--signatures"]
        .map(OsString::from)
        .to_vec();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_in(args, dir.path(), &mut out, &mut err);
    let out = String::from_utf8(out).expect("UTF-8");
    assert_eq!((code, err.len()), (EXIT_OK, 0), "{out}");
    assert!(out.starts_with("0 errors, 0 style findings\n"), "{out}");
    for signature in [
        "m3.js: same3<T>(value: T): T\n",
        "m3.js: pair3<T, U>(left: T, right: U): { left: T, right: U }\n",
        "m3.js: kind3(value: int32 | string): string\n",
        "m3.js: size3(held: string | Box3<int32>): int32\n",
        "m3.js: pick3(value: int32 | undefined): number\n",
    ] {
        assert!(out.contains(signature), "{signature}: {out}");
    }
}
