// expect: E138 type-mismatch @6:28
// A number is compared with a number.
it(
  "holds",
  () => {
    expect(2).toBeLessThan("3")
  },
)
