// expect: E133 removed-global-or-member @8:27
// expect: E133 removed-global-or-member @11:27
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const file = new File(["a"], "a.txt")

/** Use 1. */
export const use1 = [file.notKept]

/** Use 2. */
export const use2 = [File.notKept]
