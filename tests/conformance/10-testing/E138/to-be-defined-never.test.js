// expect: E138 type-mismatch @6:12
// A number is never `undefined`: that it is defined says nothing.
it(
  "holds",
  () => {
    expect(5).toBeDefined()
  },
)
