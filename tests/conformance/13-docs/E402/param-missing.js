// expect: E402 doc-mismatch @8:24
// An exported function says what each parameter is.
/**
 * Doubles a number.
 *
 * @returns Twice the number.
 */
export function double(value) {
  return value * 2
}
