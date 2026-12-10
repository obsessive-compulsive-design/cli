// expect: E107 block-shadow @6:9
// In the block `limit` would mean something else than around it.
const limit = Object.freeze([1])

{
  const limit = Object.freeze([2])
  console.log(limit)
}

/** The kept. */
export const kept = limit
