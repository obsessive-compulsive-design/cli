// expect: E101 excess-property @10:39
// `area` reads `width` and `height`: a literal passed to it with `heigth` carries a key
// it never reads, which the finding takes for `height` misspelt.
function area(shape) {
  return shape.width * shape.height
}

export const small = area({ width: 1, height: 2 })

export const large = area({ width: 3, heigth: 4, height: 5 })
