// expect: E132 commented-out-code @10:3
// A statement that was commented out, not removed.
/**
 * Double.
 *
 * @param value The value.
 * @returns What it gives.
 */
export function double(value) {
  // return twice(value)
  return value * 2
}
