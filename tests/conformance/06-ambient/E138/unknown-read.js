// expect: E138 type-mismatch @5:21
// What `JSON.parse` gives may be anything: nothing is read from it before it is told apart.
const data = JSON.parse("{}")

export const name = data.name
