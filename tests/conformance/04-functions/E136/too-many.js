// expect: E136 arity-mismatch @6:20
// A third argument has no parameter to go to.
const add = (a, b) => a + b

/** The sum. */
export const SUM = add(1, 2, 3)
