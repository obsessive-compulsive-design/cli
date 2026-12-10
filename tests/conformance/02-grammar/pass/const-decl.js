// ConstDecl: a name, an object pattern and an array pattern, each initialised.
import { f } from "./names.js"

const o = Object.freeze({ a: 1, b: 2 })

const xs = Object.freeze([1, 2])

const A = 1

const { b: B, c = 3 } = o

const [D, ...e] = xs

f(A, B, c, D, e)
