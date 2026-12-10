import { show } from "./entry.js"

it(
  "writes a number",
  () => {
    expect(show(3)).toBe("<3>")
  },
)
