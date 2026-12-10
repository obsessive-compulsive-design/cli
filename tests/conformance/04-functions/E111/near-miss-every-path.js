// A value on every path, by `else`, by `switch` with a `default`, or by throwing:
// no diagnostic.
/**
 * Label.
 *
 * @param found The found.
 * @returns What it gives.
 */
export function label(found) {
  if (found) {
    return "found"
  } else {
    return "missing"
  }
}

/**
 * Name.
 *
 * @param kind The kind.
 * @returns What it gives.
 */
export function name(kind) {
  switch (kind) {
    case 1: {
      return "one"
    }
    default: {
      throw new Error("unknown kind")
    }
  }
}

/**
 * Log.
 *
 * @param text The text.
 */
export function log(text) {
  if (text === "") {
    return
  }
  console.log(text)
}
