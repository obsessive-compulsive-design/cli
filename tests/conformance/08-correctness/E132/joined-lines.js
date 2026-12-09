// expect: E132 commented-out-code @4:3
// Consecutive `//` lines are one comment: together they are an `if` statement.
export function clamp(value) {
  // if (value > 10) {
  //   return 10
  // }
  return value
}
