// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const writableStreamWriter = new WritableStream().getWriter()

/** Use 1. */
export const use1 = [writableStreamWriter.closed]

/** Use 2. */
export const use2 = [writableStreamWriter.desiredSize]

/** Use 3. */
export const use3 = [writableStreamWriter.ready]

/** Use 4. */
export const use4 = [writableStreamWriter.abort()]

/** Use 5. */
export const use5 = [writableStreamWriter.close()]

/** Use 6. */
export const use6 = [writableStreamWriter.releaseLock()]

/** Use 7. */
export const use7 = [writableStreamWriter.write()]
