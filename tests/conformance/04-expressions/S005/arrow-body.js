// expect: S005 redundant-parentheses @10:17 "(a + b)" -> "a + b"
// An expression body is an assignment expression already.
import { a, b } from "./names.js"

/**
 * F.
 *
 * @returns What it gives.
 */
const f = () => (a + b)

export { f }
