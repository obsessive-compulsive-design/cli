// expect: E102 ambiguous-truthiness @9:22
// expect: E102 ambiguous-truthiness @12:22
// expect: E102 ambiguous-truthiness @15:22
// expect: E102 ambiguous-truthiness @18:22
// expect: E102 ambiguous-truthiness @21:22
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 ? 1 : 2]

/** Use 2. */
export const use2 = [1 ? 1 : 2]

/** Use 3. */
export const use3 = [2n ? 1 : 2]

/** Use 4. */
export const use4 = ["a" ? 1 : 2]

/** Use 5. */
export const use5 = [undefined ? 1 : 2]
