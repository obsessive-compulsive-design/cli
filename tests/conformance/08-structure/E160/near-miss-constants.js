// A module of constants and functions alone exports as many as it has: no diagnostic.
/** The least. */
export const LOW = 1

/** The most. */
export const HIGH = 9

/**
 * Whether a number is between the two.
 *
 * @param value The number.
 * @returns Whether it is.
 */
export const isWithin = (value) => value >= LOW && value <= HIGH
