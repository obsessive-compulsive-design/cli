// expect: E132 commented-out-code @10:3
// A block comment, the `*` that leads each line stripped.
/**
 * Clamp.
 *
 * @param value The value.
 * @returns What it gives.
 */
export function clamp(value) {
  /*
   * console.log(value)
   * report(value)
   */
  return value
}
