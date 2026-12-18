// What is deprecated is declared and not called, and what is called is not
// deprecated: no diagnostic.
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

/** Four. */
export const FOUR = twice(2)
