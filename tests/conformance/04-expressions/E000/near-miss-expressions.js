// Every permitted expression form: no diagnostic.
/** The i. */
let i = 0

let a = 1

let b = 2

const IS_C = a < b === b > a

const IS_D = (a ?? b) || IS_C

const e = a ?? (b || IS_C)

/** The f. */
const F = (-2) ** 2 + 2 ** -2

/** The g. */
const G = typeof typeof a

/** The h. */
const h = a ? b : IS_C ? IS_D : e

/** The k. */
const K = new Map([[1, 2]]).size

/** The m. */
const m = a & b | a ^ ~b << 1 >> 1 >>> 1

i += 1

i -= 1

i *= 2

i ??= 3

i **= 2

const o = { a, b: 1, "c": 2, [a]: 3 }

/** The is r. */
const IS_R = /a+/v.test("aa")

/** The t. */
const T = `${a} and ${`${b}`}`

/** The n. */
const N = await Promise.resolve(1)

/** The p. */
const p = o?.a.b

/** The q. */
const q = o?.[0]?.()

/** The s. */
const s = String.raw`${a}\n`

/** The u. */
const U = new Map([[1, 2]]).size + new Set([1]).size

/** The w. */
const w = await import("./w.js")

/** The y. */
const y = o.delete(1)

/** Gen. */
function* gen() {
  yield 1
  yield* gen()
  const _v = yield a
  yield
}

/**
 * Run.
 *
 * @returns What it gives.
 */
async function run() {
  await run()
}

[a, b] = [b, a]

export {
  i,
  F as f,
  G as g,
  h,
  K as k,
  m,
  IS_R as r,
  T as t,
  N as n,
  p,
  q,
  s,
  U as u,
  w,
  y,
  gen,
  run,
}
