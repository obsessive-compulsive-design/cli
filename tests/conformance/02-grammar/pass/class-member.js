// ClassMember: a field, a method, an accessor and a static block.
/**
 * A a.
 *
 * @field x The x.
 * @field count The count.
 */
class A {
  static count = 1
  static {
    A.count = 0
  }
  x = 1
  get y() {
    return this.x
  }
  m() {
    return this.x
  }
}

export { A }
