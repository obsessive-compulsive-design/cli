// expect: E138 type-mismatch @6:36
// `sizes` holds numbers: a string is never found in it.
const sizes = Object.freeze([10, 9, 1])

/** The place. */
export const PLACE = sizes.indexOf("9")
