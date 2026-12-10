// A rename, a chain of depth 5, an import exported again, an exported `let`, a
// namespace read by the names it has: no diagnostic.
import { A as a, deep, r as s } from "./lib.js"
import * as ns from "./lib.js"

/** The count. */
export let count = ns.A + ns["r"]

count += s + deep

export { a as b }
