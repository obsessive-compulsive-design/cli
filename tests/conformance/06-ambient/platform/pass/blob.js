// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const blob = new Blob(["a"])

/** Use 1. */
export const use1 = [new Blob()]

/** Use 2. */
export const use2 = [blob.size]

/** Use 3. */
export const use3 = [blob.type]

/** Use 4. */
export const use4 = [blob.slice()]

/** Use 5. */
export const use5 = [blob.stream()]

/** Use 6. */
export const use6 = [blob.text()]

/** Use 7. */
export const use7 = [blob.arrayBuffer()]

/** Use 8. */
export const use8 = [blob.bytes()]
