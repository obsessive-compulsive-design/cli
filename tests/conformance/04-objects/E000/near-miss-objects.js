// Every permitted literal form: no diagnostic.
const K = "key"

const base = Object.freeze({ z: 0 })

const o = Object.freeze({ a: 1, b: 2, "c-d": 3, [K]: 4, ...base })

const p = Object.freeze({ a: 1, ...o, a: 2 })

/** The q. */
const q = { async: 1, get: 2, set: 3 }

/** The r. */
const r = { ["__proto__"]: p }

/** The t. */
const t = {}

const u = Object.freeze([0])

/** The v. */
const v = [1, ...u, ...u]

/** The w. */
const w = { a: 1, b: { a: 2 } }

export { q, r, t, v, w }
