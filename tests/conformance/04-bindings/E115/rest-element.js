// expect: E115 unused-binding @9:33
// A rest element is a binding like the names before it.
/**
 * Head.
 *
 * @param options The options.
 * @returns What it gives.
 */
export const head = ([first, ...others]) => first
