// Two names that may hold the same value are still two names: comparing them compares
// what they hold. No diagnostic.
/**
 * Whether two numbers are in order.
 *
 * @param low The lower.
 * @param high The higher.
 * @returns Whether they are.
 */
export function isOrdered(low, high) {
  return low < high
}

/** In order. */
export const IS_ORDERED = isOrdered(1, 2)
