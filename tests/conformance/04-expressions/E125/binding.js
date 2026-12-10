// expect: E125 template-non-string @6:25
// `sizes` is an array, whatever name it goes by.
const sizes = Object.freeze([1, 2])

/** The label. */
export const LABEL = `${sizes} items`
