// expect: E138 type-mismatch @6:12
// `toContain` is for arrays and strings.
it(
  "holds",
  () => {
    expect(5).toContain(5)
  },
)
