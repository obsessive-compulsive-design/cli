// FunctionDecl: plain, async, generator and async generator, with every parameter form.
function f(a, b = 1, ...rest) {
  return [a, b, rest]
}

async function g() {
  await Promise.resolve(f(1))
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
 * K.
 *
 * @returns What it gives.
 */
async function* k() {
  yield await g()
}

export { h, k }
