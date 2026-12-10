// expect: E129 shape-change @6:10
// `height` is not a field of `UndeclaredField`: the shape of an instance is its class.
export class UndeclaredField {
  width = 0
  grow() {
    this.height = 1
  }
}
