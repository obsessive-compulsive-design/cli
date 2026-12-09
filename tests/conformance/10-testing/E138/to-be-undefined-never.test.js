// expect: E138 type-mismatch @6:12
// A number is never `undefined`.
it(
  "holds",
  () => {
    expect(5).toBeUndefined()
  },
)
