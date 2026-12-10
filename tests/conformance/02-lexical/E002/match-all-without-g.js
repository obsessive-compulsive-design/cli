// expect: E002 regex-flags @10:25
// expect: E002 regex-flags @17:40
// `matchAll` and `replaceAll` throw when their regex has no `g` flag: a `y` is not
// one, and the flags of a regex go with it through a parameter.
const FRUIT = `${"banana"}s`

const sticky = /a/yv

function all(pattern) {
  return FRUIT.matchAll(pattern)
}

/** The found. */
export const found = all(sticky)

/** The hidden. */
export const HIDDEN = FRUIT.replaceAll(/a/v, "*")
