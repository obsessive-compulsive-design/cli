// expect: E124 array-index-unchecked @15:14
// expect: E124 array-index-unchecked @18:14
// `<=` lets the length itself through, and the length of another array says nothing
// of this one.
/**
 * Sum.
 *
 * @param values The values.
 * @param others The others.
 * @returns What it gives.
 */
export function sum(values, others) {
  let total = 0
  for (let at = 0; at <= values.length; at += 1) {
    total += values[at]
  }
  for (let at = 0; at < others.length; at += 1) {
    total += values[at]
  }
  return total
}

/** The six. */
export const SIX = sum([1, 2], [3])
