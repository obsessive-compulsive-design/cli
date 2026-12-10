// expect: E122 write-to-frozen @10:5
// An instance of `Counter` is frozen: a method of the class that assigns a field
// throws on it. The constructor runs before any freeze.
class Counter {
  count = 0
  constructor(start) {
    this.count = start
  }
  step() {
    this.count += 1
  }
}

/** The fixed. */
export const fixed = Object.freeze(new Counter(1))
