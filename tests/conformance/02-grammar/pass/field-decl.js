// FieldDecl: public and private, with and without an initializer, static or not.
/**
 * A a.
 *
 * @field x The x.
 * @field y The y.
 * @field s The s.
 * @field t The t.
 */
class A {
  static s
  static t = 3
  static #u = 4
  x
  y = 1
  #z
  #w = 2
  constructor() {
    this.x = 1
    this.#z = 2
  }
}

export { A }
