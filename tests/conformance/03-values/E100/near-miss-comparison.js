// The right operand of `===` and `!==` narrows a host value: no diagnostic.
/**
 * Is null.
 *
 * @param value The value.
 * @returns What it gives.
 */
export const isNull = (value) => value === null

/**
 * Is set.
 *
 * @param value The value.
 * @returns What it gives.
 */
export const isSet = (value) => value !== null
