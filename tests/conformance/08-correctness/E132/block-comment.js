// expect: E132 commented-out-code @4:3
// A block comment, the `*` that leads each line stripped.
export function clamp(value) {
  /*
   * console.log(value)
   * report(value)
   */
  return value
}
