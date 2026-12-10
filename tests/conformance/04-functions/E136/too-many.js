// expect: E136 arity-mismatch @5:20
// A third argument has no parameter to go to.
const add = (a, b) => a + b

export const SUM = add(1, 2, 3)
