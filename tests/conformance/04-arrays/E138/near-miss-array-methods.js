// The methods of an array are typed from what it holds, callbacks included; `at`
// may find nothing; a dictionary is made by `Object.fromEntries`: no diagnostic.
const sizes = Object.freeze([10, 9, 1])

/** The total. */
export const TOTAL = sizes
  .filter((size) => size > 1)
  .map((size, place) => size * place)
  .reduce((sum, size) => sum + size, 0)

/** The last or none. */
export const LAST_OR_NONE = (sizes.at(-1) ?? 0) + 1

/** The found. */
export const found = [sizes.indexOf(9), sizes.indexOf(9.5)]

/** The flat. */
export const FLAT = [[1], [2, 3]].flat().join(",")

const shape = Object.freeze({ low: 1, high: 2 })

/** The by key. */
export const byKey = Object.fromEntries(Object.entries(shape))

/** The keys. */
export const keys = Object.keys(shape).map((key) => `${key}!`)
