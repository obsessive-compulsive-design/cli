// expect: E124 array-index-unchecked @12:10
// Nothing shows that `at` is a place of `values`: what is read may be `undefined`,
// and it is used as a number.
/**
 * Twice.
 *
 * @param values The values.
 * @param at The at.
 * @returns What it gives.
 */
export function twice(values, at) {
  return values[at] * 2
}

/** The four. */
export const FOUR = twice([1, 2], 1)
