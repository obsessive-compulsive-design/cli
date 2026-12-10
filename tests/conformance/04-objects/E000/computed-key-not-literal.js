// expect: E000 syntax @6:23
// `key` is a `let`: which key it names is not known when the literal is made.
let key = "size"

/** The box. */
export const box = { [key]: 1 }

key = "width"
