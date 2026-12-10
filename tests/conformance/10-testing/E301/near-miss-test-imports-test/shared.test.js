import { sum } from "./entry.js"

export const sumValue = (a, b, total) => {
  expect(sum(a, b)).toBe(total)
}

it(
  "adds nothing",
  () => {
    sumValue(0, 0, 0)
  },
)
