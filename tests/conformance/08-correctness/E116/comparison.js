// expect: E116 unused-expression @5:1
// A comparison whose answer nothing takes.
const count = Math.random()

count === 1

export const kept = count
