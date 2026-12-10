// expect: E138 type-mismatch @6:28
// `String(value)` may call a `toString` of the program's: it is a use like another.
const data = JSON.parse("{}")

/** The text. */
export const text = String(data)
