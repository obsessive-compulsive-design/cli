// expect: E138 type-mismatch @6:13
// `width` holds a number.
/** The box. */
export const box = { width: 1 }

box.width = "wide"
