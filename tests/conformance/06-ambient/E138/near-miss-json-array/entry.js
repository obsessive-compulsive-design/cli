// A JSON module whose file is an array, told to be one, and each element told to be a
// string: no diagnostic.
import names from "./data.json" with { type: "json" }

/**
 * Texts.
 *
 * @returns What it gives.
 */
export function texts() {
  const found = [""]
  if (!Array.isArray(names)) {
    return found
  }
  for (const name of names) {
    if (typeof name === "string") {
      found.push(name)
    }
  }
  return found
}
