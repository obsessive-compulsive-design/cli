// expect: E138 type-mismatch @6:21
// What `JSON.parse` gives may be anything: nothing is read from it before it is told apart.
const data = JSON.parse("{}")

/** The name. */
export const name = data.name
