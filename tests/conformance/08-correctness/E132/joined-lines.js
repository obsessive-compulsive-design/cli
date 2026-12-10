// expect: E132 commented-out-code @10:3
// Consecutive `//` lines are one comment: together they are an `if` statement.
/**
 * Clamp.
 *
 * @param value The value.
 * @returns What it gives.
 */
export function clamp(value) {
  // if (value > 10) {
  //   return 10
  // }
  return value
}
