// expect: E138 type-mismatch @10:20
// An async generator is iterated with `for await`.
async function* ticks() {
  yield await Promise.resolve(1)
}

/** The seen. */
const seen = [0]

for (const tick of ticks()) {
  seen.push(tick)
}

export { seen }
