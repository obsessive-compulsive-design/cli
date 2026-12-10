// expect: E150 naming-case @10:3
// A `#private` name is judged after its `#`.
class Counter {
  count = 0

  bump() {
    this.#Add_one()
  }

  #Add_one() {
    this.count += 1
  }
}

/** The counter. */
export const counter = new Counter()
