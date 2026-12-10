// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const textEncoder = new TextEncoder()

const uint8Array = new Uint8Array(1)

/** Use 1. */
export const use1 = [new TextEncoder()]

/** Use 2. */
export const use2 = [textEncoder.encoding]

/** Use 3. */
export const use3 = [textEncoder.encode()]

/** Use 4. */
export const use4 = [textEncoder.encodeInto("a", uint8Array)]
