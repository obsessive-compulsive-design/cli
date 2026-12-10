// expect: E116 unused-expression @5:1
// A sum whose value nothing takes.
const COUNT = Math.random()

COUNT + 1

/** The kept. */
export const KEPT = COUNT
