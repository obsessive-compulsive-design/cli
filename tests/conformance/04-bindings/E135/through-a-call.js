// expect: E135 use-before-declaration @4:22
// A declaration is hoisted, so `total` may be called here, but it reads `rate` too early.
/** The early. */
export const EARLY = total()

const RATE = 2

function total() {
  return RATE
}

/** The later. */
export const LATER = total()
