// expect: E138 type-mismatch @6:30
// A length is a number.
it(
  "holds",
  () => {
    expect([1]).toHaveLength("1")
  },
)
