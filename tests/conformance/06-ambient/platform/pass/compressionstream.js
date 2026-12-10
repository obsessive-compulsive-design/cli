// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const compressionStream = new CompressionStream("gzip")

/** Use 1. */
export const use1 = [new CompressionStream("a")]

/** Use 2. */
export const use2 = [compressionStream.readable]

/** Use 3. */
export const use3 = [compressionStream.writable]
