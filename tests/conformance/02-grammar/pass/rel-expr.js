// RelExpr: `<`, `>`, `<=`, `>=` and `instanceof`.
import { f } from "./names.js"

class A {}

const a = new A()

const N = 1

const r = Object.freeze([N < 2, N > 0, N <= 1, N >= 1, a instanceof A])

f(r)
