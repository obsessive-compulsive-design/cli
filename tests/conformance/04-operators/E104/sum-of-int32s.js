// expect: E104 bitwise-on-double @12:21
// A length is an `int32`, and twice a length may be more than one holds: the product
// is a number, which `&` does not take.
/**
 * Is even.
 *
 * @param values The values.
 * @returns What it gives.
 */
export function isEven(values) {
  const count = values.length
  return (count * 2 & 1) === 0
}

/** The is even. */
export const IS_EVEN = isEven([1, 2])
