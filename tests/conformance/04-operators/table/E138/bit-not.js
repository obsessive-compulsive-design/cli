// expect: E138 type-mismatch @7:23
// expect: E138 type-mismatch @10:23
// expect: E138 type-mismatch @13:23
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [~"a"]

/** Use 2. */
export const use2 = [~true]

/** Use 3. */
export const use3 = [~undefined]
