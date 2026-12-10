/**
 * A point of the drawing.
 *
 * @field x Across.
 * @field y Up.
 * @since 1.0
 */
export class Point {
  x = 0

  y = 0

  #moves = 0

  /**
   * Moves the point.
   *
   * @param dx How far across.
   * @returns How often it has moved.
   */
  move(dx) {
    this.x += dx
    this.#moves += 1
    return this.#moves
  }
}
