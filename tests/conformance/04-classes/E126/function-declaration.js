// expect: E126 this-outside-class @9:10
// A `function` has no `this`: what it needs is a parameter.
/**
 * Name.
 *
 * @returns What it gives.
 */
export function name() {
  return this.name
}
