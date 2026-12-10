// expect: E151 boolean-name @9:24
// A parameter that is a boolean reads as one.
/**
 * Toggle.
 *
 * @param on The on.
 * @returns What it gives.
 */
export const toggle = (on = false) => on ? 0 : 1

/** The one. */
export const ONE = toggle()
