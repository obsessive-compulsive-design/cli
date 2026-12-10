// Every permitted literal form: no diagnostic.
const K = "key"

const base = Object.freeze({ z: 0 })

const o = Object.freeze({ a: 1, b: 2, "c-d": 3, [K]: 4, ...base })

const p = Object.freeze({ a: 1, ...o, a: 2 })

const q = { async: 1, get: 2, set: 3 }

const r = { ["__proto__"]: p }

const t = {}

const u = Object.freeze([0])

const v = [1, ...u, ...u]

const w = { a: 1, b: { a: 2 } }

export { q, r, t, v, w }
