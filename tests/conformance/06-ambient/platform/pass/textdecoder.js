// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const textDecoder = new TextDecoder()

/** Use 1. */
export const use1 = [new TextDecoder()]

/** Use 2. */
export const use2 = [textDecoder.encoding]

/** Use 3. */
export const use3 = [textDecoder.fatal]

/** Use 4. */
export const use4 = [textDecoder.ignoreBOM]

/** Use 5. */
export const use5 = [textDecoder.decode()]
