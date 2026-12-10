// expect: E138 type-mismatch @17:29
// `half` takes a number, so `halved` does too: a string is none.
const half = (n) => n / 2

/** The two. */
export const TWO = half(4)

/**
 * Halved.
 *
 * @param x The x.
 * @returns What it gives.
 */
export const halved = (x) => half(x)

/** The wrong. */
export const WRONG = halved("s")
