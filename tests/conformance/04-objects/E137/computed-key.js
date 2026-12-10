// expect: E137 missing-property @8:25
// `key` is a `let`: which key it names is not known, so the read is not either.
const box = Object.freeze({ width: 1, height: 2 })

let key = "width"

/** The side. */
export const side = box[key]

key = "height"
