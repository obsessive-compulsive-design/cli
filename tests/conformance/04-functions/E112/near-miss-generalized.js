// Exported, called, or told by the body what it is: no diagnostic.
/**
 * Same.
 *
 * @param x The x.
 * @returns What it gives.
 */
export const same = (x) => x

const wrap = (item) => [item]

/** The wrapped. */
export const wrapped = wrap(1)

/** The words. */
export const words = wrap("a")

const size = (text) => text.length

/** The sizes. */
export const sizes = [size("abc")]

/**
 * First.
 *
 * @param items The items.
 * @returns What it gives.
 */
export const first = (items) => items[0]

/**
 * Smaller.
 *
 * @param a The a.
 * @param b The b.
 * @returns What it gives.
 */
export const smaller = (a, b) => a < b ? a : b

/**
 * Kept.
 *
 * @param value The value.
 * @returns What it gives.
 */
const kept = (value) => value

export { kept }
