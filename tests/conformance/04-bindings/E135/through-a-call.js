// expect: E135 use-before-declaration @3:22
// A declaration is hoisted, so `total` may be called here, but it reads `rate` too early.
export const EARLY = total()

const RATE = 2

function total() {
  return RATE
}

export const LATER = total()
