// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const writableStream = new WritableStream()

/** Use 1. */
export const use1 = [new WritableStream()]

/** Use 2. */
export const use2 = [writableStream.locked]

/** Use 3. */
export const use3 = [writableStream.abort()]

/** Use 4. */
export const use4 = [writableStream.close()]

/** Use 5. */
export const use5 = [writableStream.getWriter()]
