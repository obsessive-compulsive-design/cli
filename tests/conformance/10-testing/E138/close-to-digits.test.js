// expect: E138 type-mismatch @6:34
// The digits are a number.
it(
  "holds",
  () => {
    expect(1.5).toBeCloseTo(1.5, "2")
  },
)
