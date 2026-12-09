// expect: E138 type-mismatch @4:3
// The name of a test is a string.
it(
  1,
  () => {
    expect(1).toBe(1)
  },
)
