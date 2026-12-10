// expect: E402 doc-mismatch @8:4
// `@throws` names a class the body throws, itself or through what it calls.
/**
 * The root of a number.
 *
 * @param value The number.
 * @returns Its root.
 * @throws TypeError When the number is negative.
 */
export function root(value) {
  if (value < 0) {
    throw new RangeError("negative")
  }
  return Math.sqrt(value)
}
