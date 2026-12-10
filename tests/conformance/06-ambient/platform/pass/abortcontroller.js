// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const abortController = new AbortController()

/** Use 1. */
export const use1 = [new AbortController()]

/** Use 2. */
export const use2 = [abortController.signal]

/** Use 3. */
export const use3 = [abortController.abort()]
