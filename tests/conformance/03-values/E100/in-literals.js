// expect: E100 null-produced @5:22
// expect: E100 null-produced @8:25
// In an array and in an object it is made all the same.
/** The list. */
export const list = [null]

/** The box. */
export const box = { a: null }
