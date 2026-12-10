// expect: E114 uninitialized-field @10:3
// `total` has no initializer and only a method assigns it: until `add` runs it holds
// nothing.
/**
 * A assigned in method.
 *
 * @field total The total.
 */
export class AssignedInMethod {
  total
  add(amount) {
    this.total = amount
  }
}
