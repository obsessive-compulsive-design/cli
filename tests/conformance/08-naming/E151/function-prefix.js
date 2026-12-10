// expect: E151 boolean-name @9:17
// A function that gives a number is no `has`.
/**
 * Has items.
 *
 * @param list The list.
 * @returns What it gives.
 */
export function hasItems(list) {
  return list.length
}

/** The size. */
export const SIZE = hasItems([1, 2])
