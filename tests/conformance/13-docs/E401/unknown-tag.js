// expect: E401 unknown-doc-tag @8:4
// `@author` is no tag of the language: version control says who wrote what.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 * @author someone
 */
export function double(value) {
  return value * 2
}
