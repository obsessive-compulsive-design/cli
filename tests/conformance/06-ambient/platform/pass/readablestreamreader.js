// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const readableStreamReader = new ReadableStream().getReader()

/** Use 1. */
export const use1 = [readableStreamReader.closed]

/** Use 2. */
export const use2 = [readableStreamReader.cancel()]

/** Use 3. */
export const use3 = [readableStreamReader.read()]

/** Use 4. */
export const use4 = [readableStreamReader.releaseLock()]
