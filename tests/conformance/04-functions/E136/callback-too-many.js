// expect: E136 arity-mismatch @6:36
// `each` passes its callback one argument: nothing is ever passed for `index`.
const each = (f) => f("a")

/** The lengths. */
export const lengths = each((item, index) => item.length + index)
