// Every permitted function form: no diagnostic.
function f(a, b = 1, ...c) {
  return [a, b, c]
}

async function g(x) {
  return await x
}

/**
 * H.
 *
 * @returns What it gives.
 */
function* h() {
  yield 1
}

/**
 * I.
 *
 * @returns What it gives.
 */
async function* i() {
  yield await Promise.resolve(1)
}

/**
 * J.
 *
 * @param a The a.
 * @returns What it gives.
 */
const j = (a) => a

/**
 * K.
 *
 * @param a The a.
 * @param options The options.
 * @param c The c.
 * @returns What it gives.
 */
const k = async (a, { b }, ...c) => {
  await Promise.resolve(g(b))
  return [a, c]
}

/**
 * L.
 *
 * @returns What it gives.
 */
const l = () => ({})

/** The m. */
const m = f((n) => n, 2)

await g(1)

export { h, i, j, k, l, m }
