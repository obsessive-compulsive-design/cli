// The methods of an array are typed from what it holds, callbacks included; `at`
// may find nothing; a dictionary is made by `Object.fromEntries`: no diagnostic.
const sizes = Object.freeze([10, 9, 1])

export const TOTAL = sizes
  .filter((size) => size > 1)
  .map((size, place) => size * place)
  .reduce((sum, size) => sum + size, 0)

export const LAST_OR_NONE = (sizes.at(-1) ?? 0) + 1

export const found = [sizes.indexOf(9), sizes.indexOf(9.5)]

export const FLAT = [[1], [2, 3]].flat().join(",")

const shape = Object.freeze({ low: 1, high: 2 })

export const byKey = Object.fromEntries(Object.entries(shape))

export const keys = Object.keys(shape).map((key) => `${key}!`)
