// expect: S030 deprecated-call @25:21
// A call of what is deprecated is flagged where it is called.
/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 * @deprecated Use `twice`.
 */
export function double(value) {
  return value * 2
}

/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 */
export function twice(value) {
  return value + value
}

/** Four, the old way and the new. */
export const FOUR = double(2) === twice(2) ? 4 : 0
