// A frozen value is read and copied, and the copy is written to; what a key of it
// holds is written to, for the freeze is shallow; a `const` that is written to, passed
// to what mutates it or written through a nested list is no candidate: no diagnostic.
function raise(limits) {
  limits.high += 1
}

/**
 * Settle.
 *
 * @returns What it gives.
 */
export function settle() {
  const base = Object.freeze({ low: 0, high: 5, tags: ["a"] })
  const copy = { ...base }
  copy.low = 1
  base.tags.push("b")
  const loose = { low: 0, high: 5 }
  raise(loose)
  const nested = { tags: ["c"] }
  nested.tags.push("d")
  return copy.low + loose.high + nested.tags.length
}
