// expect: E401 unknown-doc-tag @7:4
// The tag is `@returns`.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @return Twice the number.
 * @returns Twice the number.
 */
export function double(value) {
  return value * 2
}
