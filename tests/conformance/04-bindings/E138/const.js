// expect: E138 type-mismatch @5:1
// A `const` is given its value once.
const LIMIT = 1

LIMIT = 2

export { LIMIT as limit }
