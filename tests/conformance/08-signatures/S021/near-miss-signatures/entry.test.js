import { show } from "./entry.js"

it(
  "writes a word",
  () => {
    expect(show("word")).toBe("<word>")
  },
)
