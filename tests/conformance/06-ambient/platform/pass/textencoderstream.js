// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const textEncoderStream = new TextEncoderStream()

/** Use 1. */
export const use1 = [new TextEncoderStream()]

/** Use 2. */
export const use2 = [textEncoderStream.encoding]

/** Use 3. */
export const use3 = [textEncoderStream.readable]

/** Use 4. */
export const use4 = [textEncoderStream.writable]
