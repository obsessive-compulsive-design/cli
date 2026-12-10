// expect: S005 redundant-parentheses @6:11 "((a))" -> "(a)"
// expect: S005 redundant-parentheses @6:12 "(a)" -> "a"
import { a } from "./names.js"

/** The b. */
const b = ((a))

export { b }
