// expect: E138 type-mismatch @6:31
// Nor does a string.
const LABEL = "size"

/** The box. */
export const box = { size: 1, ...LABEL }
