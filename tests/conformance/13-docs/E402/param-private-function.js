// expect: E402 doc-mismatch @6:4
// A function that is not exported need say nothing, but what it says is right.
/**
 * Doubles a number.
 *
 * @param factor By how much.
 */
function double(value) {
  return value * 2
}

/** Four. */
export const FOUR = double(2)
