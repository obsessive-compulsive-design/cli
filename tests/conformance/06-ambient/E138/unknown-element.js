// expect: E138 type-mismatch @16:16
// Each element of an `unknown[]` is `unknown` in its turn.
/**
 * Lengths.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function lengths(text) {
  const data = JSON.parse(text)
  const found = [0]
  if (!Array.isArray(data)) {
    return found
  }
  for (const item of data) {
    found.push(item.length)
  }
  return found
}
