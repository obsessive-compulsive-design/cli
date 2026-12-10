// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const transformStream = new TransformStream()

/** Use 1. */
export const use1 = [new TransformStream()]

/** Use 2. */
export const use2 = [transformStream.readable]

/** Use 3. */
export const use3 = [transformStream.writable]
