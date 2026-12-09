// expect: E138 type-mismatch @8:12
// `toEqual` is judged like `toBe`: a text is never a number.
const found = Math.random() < 0.5 ? 2 : "two"

it(
  "holds",
  () => {
    expect(found).toEqual(2)
  },
)
