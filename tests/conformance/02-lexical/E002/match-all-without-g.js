// expect: E002 regex-flags @10:25
// expect: E002 regex-flags @15:40
// `matchAll` and `replaceAll` throw when their regex has no `g` flag: a `y` is not
// one, and the flags of a regex go with it through a parameter.
const fruit = `${"banana"}s`

const sticky = /a/yv

function all(pattern) {
  return fruit.matchAll(pattern)
}

export const found = all(sticky)

export const hidden = fruit.replaceAll(/a/v, "*")
