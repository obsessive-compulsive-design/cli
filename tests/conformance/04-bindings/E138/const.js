// expect: E138 type-mismatch @6:1
// A `const` is given its value once.
/** The limit. */
const LIMIT = 1

LIMIT = 2

export { LIMIT as limit }
