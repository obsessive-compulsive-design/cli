// expect: E138 type-mismatch @6:12
// `toBeCloseTo` is for a number.
it(
  "holds",
  () => {
    expect("x").toBeCloseTo(1)
  },
)
