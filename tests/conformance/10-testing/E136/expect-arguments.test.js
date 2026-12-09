// expect: E136 arity-mismatch @6:5
// `expect` takes the one value the assertion is about.
it(
  "holds",
  () => {
    expect(1, 2).toBe(1)
  },
)
