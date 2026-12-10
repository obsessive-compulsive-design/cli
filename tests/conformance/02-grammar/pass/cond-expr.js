// CondExpr: a conditional, nested to the right and in each branch.
import { f } from "./names.js"

const IS_A = f() === 0

const B = IS_A ? 1 : 2

const C = IS_A ? B === 1 ? 3 : 4 : 5

const D = (IS_A ? IS_A : B === 2) ? 8 : 9

f(C, D)
