// expect: E116 unused-expression @5:1
// A sum whose value nothing takes.
const count = Math.random()

count + 1

export const kept = count
