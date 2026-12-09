// expect: E138 type-mismatch @6:12
// The comparisons are for numbers.
it(
  "holds",
  () => {
    expect("a").toBeGreaterThan(1)
  },
)
