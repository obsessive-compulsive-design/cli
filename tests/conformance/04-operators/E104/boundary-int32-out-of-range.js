// expect: E104 bitwise-on-double @5:32
// expect: E104 bitwise-on-double @8:35
// One past the last `int32` and one before the first: each is a double.
/** Past the last. */
export const PAST = 2147483648 | 0

/** Before the first. */
export const BEFORE = -2147483649 | 0
