// Every pair of parentheses ES2025 needs, or that the subset keeps, and a pair inside
// a template literal, which is copied as written: no diagnostic.
import { b, c, d, p, s } from "./names.js"

({ r: p.x } = s)

const IS_A = (b ?? c) || d

const e = (b || c) ?? d

const G = (-1) ** 2

const h = (await p).x

const I = (() => 1)()

const J = typeof (b + c)

const k = -(-b)

const l = (b + c) * d

const m = b + (c + d)

const n = (b ** c) ** d

const o = (b?.c).d

const q = () => ({})

const T = `${(b)}`

export { IS_A as a, e, G as g, h, I as i, J as j, k, l, m, n, o, q, T as t }
