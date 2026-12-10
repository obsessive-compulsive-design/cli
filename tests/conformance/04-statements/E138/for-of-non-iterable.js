// expect: E138 type-mismatch @8:21
// A shape is not iterable: it has no `[Symbol.iterator]`.
const limits = Object.freeze({ low: 1, high: 2 })

/** The seen. */
const seen = [0]

for (const limit of limits) {
  seen.push(limit)
}

export { seen }
