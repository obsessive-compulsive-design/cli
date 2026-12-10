// expect: E137 missing-property @12:30
// `count` is a static member, and `total` is none.
/** A counter. */
class Counter {
  static count = 0
  static bump() {
    return Counter.count + 1
  }
}

/** The total. */
export const total = Counter.total
