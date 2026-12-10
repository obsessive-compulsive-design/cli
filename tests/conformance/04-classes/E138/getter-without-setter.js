// expect: E138 type-mismatch @18:8
// `area` has a getter and no setter: it is read, not written.
/**
 * A square.
 *
 * @field side The side.
 */
class Square {
  side = 2
  get area() {
    return this.side * this.side
  }
}

/** The square. */
export const square = new Square()

square.area = 9
