// expect: E125 template-non-string @5:25
// `sizes` is an array, whatever name it goes by.
const sizes = Object.freeze([1, 2])

export const label = `${sizes} items`
