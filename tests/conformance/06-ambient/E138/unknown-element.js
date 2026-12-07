// expect: E138 type-mismatch @10:16
// Each element of an `unknown[]` is `unknown` in its turn.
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
