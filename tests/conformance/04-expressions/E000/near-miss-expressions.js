// Every permitted expression form: no diagnostic.
let i = 0

let a = 1

let b = 2

const IS_C = a < b === b > a

const IS_D = (a ?? b) || IS_C

const e = a ?? (b || IS_C)

const F = (-2) ** 2 + 2 ** -2

const G = typeof typeof a

const h = a ? b : IS_C ? IS_D : e

const K = new Map([[1, 2]]).size

const m = a & b | a ^ ~b << 1 >> 1 >>> 1

i += 1

i -= 1

i *= 2

i ??= 3

i **= 2

const o = { a, b: 1, "c": 2, [a]: 3 }

const IS_R = /a+/v.test("aa")

const T = `${a} and ${`${b}`}`

const N = await Promise.resolve(1)

const p = o?.a.b

const q = o?.[0]?.()

const s = String.raw`${a}\n`

const U = new Map([[1, 2]]).size + new Set([1]).size

const w = await import("./w.js")

const y = o.delete(1)

function* gen() {
  yield 1
  yield* gen()
  const _v = yield a
  yield
}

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
