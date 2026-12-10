// expect: E000 syntax @8:5
// `this` is used before `super()` has been called.
import { Base } from "./base.js"

/** A this before super. */
export class ThisBeforeSuper extends Base {
  constructor(size) {
    this.size = size
    super()
  }
}
