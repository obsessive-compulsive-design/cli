// What may be anything is told apart, compared, stored and passed where anything is
// taken; a helper of the checks is a predicate: no diagnostic.
const isObject = (value) => typeof value === "object" && value !== null

const hasName = (value) => isObject(value) && Object.hasOwn(value, "name")

const isUser = (value) => hasName(value) && typeof value.name === "string"

/**
 * Describe.
 *
 * @param text The text.
 * @returns What it gives.
 */
export function describe(text) {
  const data = JSON.parse(text)
  console.log(data)
  if (data === undefined || data === 1) {
    return "nothing"
  }
  if (isUser(data)) {
    return data.name
  }
  if (typeof data !== "object" || data === null) {
    return typeof data
  }
  if (!Object.hasOwn(data, "id")) {
    return Object.keys(data).join(",")
  }
  return typeof data.id === "number" ? data.id.toFixed(0) : JSON.stringify([data])
}
