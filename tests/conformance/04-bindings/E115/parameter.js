// expect: E115 unused-binding @10:24
// A parameter before one that is read is unused all the same: name it `_first`.
/**
 * Second.
 *
 * @param first The first.
 * @param other The other.
 * @returns What it gives.
 */
export const second = (first, other) => other
