// expect: E301 test-no-assert @8:4
// An example is a test: one that asserts nothing shows nothing.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 * @example
 * ```js
 * double(2)
 * ```
 */
export function double(value) {
  return value * 2
}
