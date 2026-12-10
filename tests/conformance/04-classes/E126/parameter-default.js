// expect: E126 this-outside-class @11:16
// A parameter's default may not refer to `this`, in a method either.
/**
 * A parameter default.
 *
 * @field count The count.
 */
export class ParameterDefault {
  count = 0

  add(amount = this.count) {
    this.count += amount
  }
}
