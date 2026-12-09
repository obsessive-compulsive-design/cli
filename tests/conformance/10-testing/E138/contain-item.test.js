// expect: E138 type-mismatch @6:30
// An array of numbers holds no text.
it(
  "holds",
  () => {
    expect([1, 2]).toContain("a")
  },
)
