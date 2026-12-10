// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const abortSignal = new AbortController().signal

/** Use 1. */
export const use1 = [AbortSignal.abort()]

/** Use 2. */
export const use2 = [AbortSignal.timeout(1)]

/** Use 3. */
export const use3 = [AbortSignal.any([abortSignal])]

/** Use 4. */
export const use4 = [abortSignal.aborted]

/** Use 5. */
export const use5 = [abortSignal.reason]

/** Use 6. */
export const use6 = [abortSignal.throwIfAborted()]
