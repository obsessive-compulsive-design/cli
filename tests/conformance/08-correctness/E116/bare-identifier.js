// expect: E116 unused-expression @5:1
// A name on a line of its own reads the value and drops it.
const count = Math.random()

count

export const kept = count
