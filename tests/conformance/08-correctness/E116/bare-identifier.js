// expect: E116 unused-expression @5:1
// A name on a line of its own reads the value and drops it.
const COUNT = Math.random()

COUNT

/** The kept. */
export const KEPT = COUNT
