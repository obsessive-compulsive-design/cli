// expect: E117 unreachable-code @12:3
// Nothing runs after the `return`: the two statements are one stretch, reported once.
/**
 * Double.
 *
 * @param value The value.
 * @returns What it gives.
 */
export function double(value) {
  let result = value * 2
  return result
  result += 1
  return result
}
