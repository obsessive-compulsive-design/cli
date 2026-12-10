// expect: E101 excess-property @10:36
// expect: E101 excess-property @10:46
// The same shape at two parameters: `from` reads `x` and never `y`, `to` reads `y` and
// never `x`, and each is told.
function across(from, to) {
  return to.y - from.x
}

/** The span. */
export const SPAN = across({ x: 1, y: 2 }, { x: 3, y: 4 })
