// expect: E133 removed-global-or-member @8:37
// expect: E133 removed-global-or-member @11:37
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const writableStream = new WritableStream()

/** Use 1. */
export const use1 = [writableStream.notKept]

/** Use 2. */
export const use2 = [WritableStream.notKept]
