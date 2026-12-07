// expect: E000 syntax @5:31
// `in` is removed: `Object.hasOwn` asks whether what may be anything has a key.
const data = JSON.parse("{}")

export const hasName = "name" in data
