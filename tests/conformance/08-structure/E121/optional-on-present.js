// expect: E121 constant-condition @5:25
// `box` is never `undefined` or `null`: `?.` asks a question with one answer.
const box = Object.freeze({ width: 1 })

export const WIDTH = box?.width
