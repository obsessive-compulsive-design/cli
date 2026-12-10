// expect: E133 removed-global-or-member @8:40
// expect: E133 removed-global-or-member @11:40
// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const compressionStream = new CompressionStream("gzip")

/** Use 1. */
export const use1 = [compressionStream.notKept]

/** Use 2. */
export const use2 = [CompressionStream.notKept]
