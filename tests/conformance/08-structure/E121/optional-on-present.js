// expect: E121 constant-condition @6:25
// `box` is never `undefined` or `null`: `?.` asks a question with one answer.
const box = Object.freeze({ width: 1 })

/** The width. */
export const WIDTH = box?.width
