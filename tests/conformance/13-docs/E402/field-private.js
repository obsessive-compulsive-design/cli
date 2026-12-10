// expect: E402 doc-mismatch @7:4
// A `#private` field is no part of what a class shows.
/**
 * A counter.
 *
 * @field count How many.
 * @field #step By how much.
 */
export class FieldPrivate {
  count = 0

  #step = 1

  bump() {
    this.count += this.#step
  }
}
