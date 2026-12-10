// Each exported declaration with its doc comment right above it, a list of names
// documented where they are declared, and what comes from another module documented
// there: no diagnostic.
import { other } from "./other.js"

/** The most there may be. */
export const LIMIT = 10

/**
 * Doubles a number.
 *
 * @param value The number.
 * @returns Twice the number.
 */
export function double(value) {
  return value * 2
}

/** How many were made. */
export let count = 0

count += double(LIMIT)

/** The first of a pair. */
const first = Object.freeze([1])

// A comment of another kind above the doc comment is no matter.
/** The second of a pair. */
const second = Object.freeze([2])

export { first, other, second }

export { more } from "./more.js"
