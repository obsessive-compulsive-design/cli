import { sum } from "./entry.js"

export const isSum = (a, b, total) => {
  expect(sum(a, b)).toBe(total)
}

it(
  "adds nothing",
  () => {
    isSum(0, 0, 0)
  },
)
