// expect: E138 type-mismatch @4:22
// An array does not spread into an object literal.
/** The box. */
export const box = { ...[1] }
