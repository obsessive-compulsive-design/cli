// expect: E150 naming-case @4:3
// A field is in camelCase.
class Point {
  X = 0
}

/** The origin. */
export const origin = new Point()
