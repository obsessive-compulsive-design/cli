// expect: E100 null-produced @9:34
// `null` is compared against, on the right: `value === null`.
/**
 * Is null.
 *
 * @param value The value.
 * @returns What it gives.
 */
export const isNull = (value) => null === value
