// expect: E138 type-mismatch @14:10
// Where `Object.hasOwn` is false the key is not there: what is read is `unknown` still.
/**
 * Name of.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function nameOf(text) {
  const data = JSON.parse(text)
  if (typeof data !== "object" || data === null || Object.hasOwn(data, "name")) {
    return ""
  }
  return data.name.toUpperCase()
}
