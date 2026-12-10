// expect: E116 unused-expression @5:1
// A read whose value nothing takes.
const COUNT = Math.random()

Math.PI

export const KEPT = COUNT
