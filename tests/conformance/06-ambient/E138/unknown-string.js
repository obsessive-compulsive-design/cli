// expect: E138 type-mismatch @5:28
// `String(value)` may call a `toString` of the program's: it is a use like another.
const data = JSON.parse("{}")

export const text = String(data)
