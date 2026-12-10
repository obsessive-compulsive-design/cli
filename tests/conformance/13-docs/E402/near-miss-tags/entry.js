/**
 * The shapes of the drawing: this comment is the module's, and the one after the blank line
 * documents the first declaration.
 *
 * @see ./lib.js#MAX_SIZE
 * @since the first release
 */

/**
 * The area of a rectangle.
 *
 * @param options The rectangle.
 * @param options.width Across.
 * @param options.height Up.
 * @param scale By how much each side is scaled.
 * @param rest More scales, each applied in turn.
 * @returns The area, scaled.
 * @throws RangeError When a side is negative.
 * @example
 * ```js
 * expect(area({ width: 2, height: 3 }, 1)).toBe(6)
 * ```
 * @see ./lib.js#MAX_SIZE
 * @since 1.2
 */
export function area({ width, height }, scale, ...rest) {
  check(width)
  check(height)
  return rest.reduce((size, by) => size * by, width * height * scale * scale)
}

/**
 * Refuses a negative side: it throws for the function that calls it.
 *
 * @param side The side.
 */
const check = (side) => {
  if (side < 0) {
    throw new RangeError("negative")
  }
}

/**
 * Writes an area.
 *
 * @param size The area.
 * @deprecated Write it where it is used.
 */
export function show(size) {
  console.log(size)
}

/** Says less than it might: what is not exported need not say all. */
function half(size) {
  return size / 2
}

/** Half of the area of the unit square, scaled by two. */
export const SMALL = half(area({ width: 1, height: 1 }, 2))
