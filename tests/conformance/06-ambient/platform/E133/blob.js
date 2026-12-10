// expect: E133 removed-global-or-member @8:27
// expect: E133 removed-global-or-member @11:27
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const blob = new Blob(["a"])

/** Use 1. */
export const use1 = [blob.notKept]

/** Use 2. */
export const use2 = [Blob.notKept]
