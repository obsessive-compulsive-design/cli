// expect: E150 naming-case @10:9
// A constant in a function is no constant of the module.
/**
 * Area.
 *
 * @param width The width.
 * @returns What it gives.
 */
export function area(width) {
  const HEIGHT = 2
  return width * HEIGHT
}

/** The area. */
export const AREA = area(3)
