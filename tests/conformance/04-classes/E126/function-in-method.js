// expect: E126 this-outside-class @15:14
// A `function` declared in a method does not have the method's `this`.
/**
 * A function in method.
 *
 * @field count The count.
 */
export class FunctionInMethod {
  count = 0

  step() {
    return next

    function next() {
      return this.count + 1
    }
  }
}
