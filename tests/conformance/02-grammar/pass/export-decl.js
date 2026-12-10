// ExportDecl: each declaration, a list, and a re-export from a path.
/** The a. */
export const A = 1

/** The b. */
export let b = 2

/** F. */
export function f() {}

export { A as d, b as e }

export { x } from "./x.js"

b += A
