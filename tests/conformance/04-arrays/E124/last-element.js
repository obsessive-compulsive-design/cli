// expect: E124 array-index-unchecked @11:10
// An empty array has no last element: the finding says to read it with `at(-1)` and
// compare it with `undefined`.
/**
 * Last.
 *
 * @param values The values.
 * @returns What it gives.
 */
export function last(values) {
  return values[values.length - 1] + 1
}

/** The three. */
export const THREE = last([1, 2])
