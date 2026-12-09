// expect: E138 type-mismatch @8:12
// `found` may be `undefined`: the assertion is of what it is once that is told apart (§10.4).
const found = [1, 2].find((n) => n > 1)

it(
  "holds",
  () => {
    expect(found).toBe(2)
  },
)
