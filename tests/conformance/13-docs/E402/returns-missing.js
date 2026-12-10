// expect: E402 doc-mismatch @8:17
// An exported function that gives a value says what it gives.
/**
 * Doubles a number.
 *
 * @param value The number.
 */
export function double(value) {
  return value * 2
}
