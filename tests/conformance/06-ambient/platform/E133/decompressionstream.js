// expect: E133 removed-global-or-member @8:42
// expect: E133 removed-global-or-member @11:42
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const decompressionStream = new DecompressionStream("gzip")

/** Use 1. */
export const use1 = [decompressionStream.notKept]

/** Use 2. */
export const use2 = [DecompressionStream.notKept]
