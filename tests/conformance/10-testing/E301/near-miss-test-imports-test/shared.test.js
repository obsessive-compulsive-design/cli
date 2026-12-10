import { sum } from "./entry.js"

/**
 * Sum value.
 *
 * @param a The a.
 * @param b The b.
 * @param total The total.
 */
export const sumValue = (a, b, total) => {
  expect(sum(a, b)).toBe(total)
}

it(
  "adds nothing",
  () => {
    sumValue(0, 0, 0)
  },
)
