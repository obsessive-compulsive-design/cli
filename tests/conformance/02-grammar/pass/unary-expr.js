// UnaryExpr: `!`, `-`, `+`, `~`, `typeof` and `await`, nested.
import { f } from "./names.js"

const p = Promise.resolve(1)

const IS_A = !true

const B = -1

const C = +B

const D = ~B

const E = typeof typeof D

const G = await p

f(IS_A, C, E, G)
