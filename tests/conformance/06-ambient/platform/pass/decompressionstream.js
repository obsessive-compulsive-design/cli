// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const decompressionStream = new DecompressionStream("gzip")

/** Use 1. */
export const use1 = [new DecompressionStream("a")]

/** Use 2. */
export const use2 = [decompressionStream.readable]

/** Use 3. */
export const use3 = [decompressionStream.writable]
