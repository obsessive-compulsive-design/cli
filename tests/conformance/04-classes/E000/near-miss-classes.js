// Every permitted class form: no diagnostic.
import { ns } from "./names.js"

/**
 * A a.
 *
 * @field x The x.
 * @field count The count.
 */
class A extends ns.B {
  static count = 0
  static #registry
  static async *h() {
    yield await Promise.resolve(1)
  }
  static s() {
    return super.s
  }
  static {
    A.count = 1
  }
  x
  #y = 1
  constructor(x) {
    super()
    this.x = x
  }
  get y() {
    return this.#y
  }
  set y(v) {
    this.#y = v
  }
  m(a) {
    return super.m(a)
  }
  async n() {
    await this.m(1)
  }
  *g() {
    yield 1
  }
  [Symbol.iterator]() {
    return this.g()
  }
  #p() {}
}

export { A }
