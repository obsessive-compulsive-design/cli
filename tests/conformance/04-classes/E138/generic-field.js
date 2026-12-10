// expect: E138 type-mismatch @21:13
// `Box` is generic in what it is made with: this one holds a number.
/**
 * A box.
 *
 * @field value The value.
 */
class Box {
  value
  constructor(value) {
    this.value = value
  }
}

/** The box. */
export const box = new Box(1)

/** The text. */
export const text = new Box("a")

box.value = "b"
