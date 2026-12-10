// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const uint8Array = new Uint8Array(1)

/** Use 1. */
export const use1 = [crypto.subtle]

/** Use 2. */
export const use2 = [crypto.randomUUID()]

/** Use 3. */
export const use3 = [crypto.getRandomValues(uint8Array)]
