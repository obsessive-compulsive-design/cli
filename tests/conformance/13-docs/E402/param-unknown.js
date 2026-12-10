// expect: E402 doc-mismatch @7:4
// `@param` names a parameter of the function.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @param factor By how much.
 * @returns Twice the number.
 */
export function double(value) {
  return value * 2
}
