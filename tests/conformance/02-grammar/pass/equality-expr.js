// EqualityExpr: `===` and `!==`, chained with relational operands.
import { a, f } from "./names.js"

const IS_B = a === 1

const IS_C = a !== 2

const IS_D = a < 2 === IS_B

f(IS_C, IS_D)
