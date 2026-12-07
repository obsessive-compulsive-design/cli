// expect: E138 type-mismatch @8:10
// Where `Object.hasOwn` is false the key is not there: what is read is `unknown` still.
export function nameOf(text) {
  const data = JSON.parse(text)
  if (typeof data !== "object" || data === null || Object.hasOwn(data, "name")) {
    return ""
  }
  return data.name.toUpperCase()
}
