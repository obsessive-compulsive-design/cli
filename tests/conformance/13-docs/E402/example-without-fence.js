// expect: E402 doc-mismatch @8:4
// An example is a fenced block, which is compiled and run.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 * @example double(2) is 4
 */
export function double(value) {
  return value * 2
}
