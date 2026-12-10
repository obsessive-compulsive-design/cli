// A nested function may reuse an outer name: as a parameter, in its body, in a method.
// A global such as `fetch` is no binding, and blocks side by side share nothing.
const SIZE = 1

/**
 * Scale.
 *
 * @param size The size.
 * @returns What it gives.
 */
export const scale = (size) => {
  const kept = size
  return [kept, (kept) => kept]
}

/** A box. */
class Box {
  grow(size) {
    const scale = size
    return scale
  }
}

{
  const fetch = SIZE
  console.log(fetch)
}

{
  const fetch = 2
  console.log(fetch)
}

console.log(new Box())
