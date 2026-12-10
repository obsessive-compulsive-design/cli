// expect: E138 type-mismatch @5:31
// Nor does a string.
const LABEL = "size"

export const box = { size: 1, ...LABEL }
