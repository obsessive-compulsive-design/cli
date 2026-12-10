// NullishExpr: `??` alone, and parenthesised beside `||` and `&&`.
import { a, f } from "./names.js"

const b = a ?? 1

const IS_C = (a ?? b) || false

const d = a ?? (b && IS_C)

f(d)
