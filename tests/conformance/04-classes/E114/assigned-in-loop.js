// expect: E114 uninitialized-field @10:3
// The loop may run no round at all: on that path the constructor never assigns
// `last`.
/**
 * A assigned in loop.
 *
 * @field last The last.
 */
export class AssignedInLoop {
  last
  constructor(points) {
    for (const point of points) {
      this.last = point
    }
  }
}
