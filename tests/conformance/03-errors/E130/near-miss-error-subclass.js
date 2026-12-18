// An `Error` is thrown, and so is a class that extends it: no diagnostic.
class Refusal extends Error {
  reason = "no"
}

/**
 * Refuse.
 *
 * @param flag The flag.
 */
export function refuse(flag) {
  if (flag) {
    throw new Refusal("refused")
  }
  throw new Error("refused")
}
