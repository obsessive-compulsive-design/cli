// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const file = new File(["a"], "a.txt")

/** Use 1. */
export const use1 = [new File([1], "a")]

/** Use 2. */
export const use2 = [file.name]

/** Use 3. */
export const use3 = [file.lastModified]
