// A block with two statements, a bare `return`, or a comment: no diagnostic.
import { a, g } from "./names.js"

/**
 * F.
 *
 * @returns What it gives.
 */
const f = () => {
  g()
  return a
}

/** H. */
const h = () => {
  return
}

/**
 * I.
 *
 * @returns What it gives.
 */
const i = () => {
  // why
  return a
}

export { f, h, i }
