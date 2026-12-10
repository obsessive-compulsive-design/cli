// Every permitted export form: no diagnostic.
import { a } from "./a.js"

/** The b. */
export const B = 1

/** The c. */
export let c = 2

c += 1

/** D. */
export function d() {}

/** E. */
export async function e() {
  await Promise.resolve(1)
}

export { a, B as g }

export { h } from "./h.js"
