// Every pair of parentheses ES2025 needs, or that the subset keeps, and a pair inside
// a template literal, which is copied as written: no diagnostic.
import { b, c, d, p, s } from "./names.js"

({ r: p.x } = s)

/** The is a. */
const IS_A = (b ?? c) || d

/** The e. */
const e = (b || c) ?? d

/** The g. */
const G = (-1) ** 2

/** The h. */
const h = (await p).x

/** The i. */
const I = (() => 1)()

/** The j. */
const J = typeof (b + c)

/** The k. */
const k = -(-b)

/** The l. */
const l = (b + c) * d

/** The m. */
const m = b + (c + d)

/** The n. */
const n = (b ** c) ** d

/** The o. */
const o = (b?.c).d

/**
 * Q.
 *
 * @returns What it gives.
 */
const q = () => ({})

/** The t. */
const T = `${(b)}`

export { IS_A as a, e, G as g, h, I as i, J as j, k, l, m, n, o, q, T as t }
