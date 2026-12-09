// expect: E138 type-mismatch @6:12
// `toMatch` is for a string.
it(
  "holds",
  () => {
    expect(5).toMatch(/5/v)
  },
)
