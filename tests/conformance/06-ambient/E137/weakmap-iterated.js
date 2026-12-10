// expect: E137 missing-property @10:21
// A `WeakMap` cannot be iterated: its keys may be gone at any time.
const key = Object.freeze({ id: 1 })

const seen = new WeakMap([[key, 1]])

/** The found. */
const found = [0]

for (const entry of seen) {
  found.push(entry.length)
}

export { found }
