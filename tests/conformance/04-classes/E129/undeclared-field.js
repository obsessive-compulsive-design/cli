// expect: E129 shape-change @11:10
// `height` is not a field of `UndeclaredField`: the shape of an instance is its class.
/**
 * A undeclared field.
 *
 * @field width The width.
 */
export class UndeclaredField {
  width = 0
  grow() {
    this.height = 1
  }
}
