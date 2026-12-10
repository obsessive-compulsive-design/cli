// `super()` first, then `this`; a class without `extends` calls none: no diagnostic.
import { Base } from "./base.js"

/** A derived. */
class Derived extends Base {
  constructor(size) {
    super()
    this.size = size
  }
}

/**
 * A plain.
 *
 * @field size The size.
 */
class Plain {
  size
  constructor(size) {
    this.size = size
  }
}

/** One of each. */
export const made = [new Derived(1), new Plain(1)]
