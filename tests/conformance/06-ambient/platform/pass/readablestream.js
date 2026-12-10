// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const readableStream = new ReadableStream()

const writableStream = new WritableStream()

/** Use 1. */
export const use1 = [new ReadableStream()]

/** Use 2. */
export const use2 = [readableStream.locked]

/** Use 3. */
export const use3 = [readableStream.cancel()]

/** Use 4. */
export const use4 = [readableStream.getReader()]

/** Use 5. */
export const use5 = [readableStream.pipeThrough(1)]

/** Use 6. */
export const use6 = [readableStream.pipeTo(writableStream)]

/** Use 7. */
export const use7 = [readableStream.tee()]

/** Use 8. */
export const use8 = [readableStream.values()]

/** Use 9. */
export const use9 = [Array.fromAsync(readableStream)]
