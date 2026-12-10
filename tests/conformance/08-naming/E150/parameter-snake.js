// expect: E150 naming-case @9:24
// A parameter is in camelCase.
/**
 * Double.
 *
 * @param the_value The the value.
 * @returns What it gives.
 */
export const double = (the_value) => the_value * 2

/** The four. */
export const FOUR = double(2)
