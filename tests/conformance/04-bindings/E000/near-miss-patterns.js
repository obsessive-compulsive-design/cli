// Every pattern form: no diagnostic.
import { k, p } from "./names.js"

const A = 1

/** The b. */
const B = A + 1

const { c, d: e, f = 1, g: [h, i = h], ...j } = k

const [l, m = l, { n }, ...o] = p

export { B as b, c, e, f, i, j, m, n, o }
