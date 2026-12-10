// expect: E137 missing-property @8:28
// `shape` may be `undefined`, which has no `width`.
let shape = undefined

shape = { width: 1 }

/** The width. */
export const width = shape.width
