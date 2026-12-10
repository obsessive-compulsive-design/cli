// expect: E151 boolean-name @9:17
// A function that gives a boolean is named as one.
/**
 * Small.
 *
 * @param size The size.
 * @returns What it gives.
 */
export function small(size) {
  return size < 10
}

/** The is small. */
export const IS_SMALL = small(2)
