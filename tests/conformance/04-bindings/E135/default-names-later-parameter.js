// expect: E135 use-before-declaration @10:31
// Defaults run left to right: `width` has none yet when `height` takes its default.
/**
 * Area.
 *
 * @param height The height.
 * @param width The width.
 * @returns What it gives.
 */
export const area = (height = width, width = 1) => height * width
