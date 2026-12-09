// expect: E138 type-mismatch @6:12
// What is called is passed, not what a call gave.
it(
  "holds",
  () => {
    expect(1).toThrow()
  },
)
