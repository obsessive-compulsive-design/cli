// ExportDecl: each declaration, a list, and a re-export from a path.
export const A = 1

export let b = 2

export function f() {}

export class C {}

export { A as d, b as e }

export { x } from "./x.js"

b += A
