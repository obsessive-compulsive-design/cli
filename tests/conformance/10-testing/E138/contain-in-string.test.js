// expect: E138 type-mismatch @6:29
// A string contains strings.
it(
  "holds",
  () => {
    expect("abc").toContain(1)
  },
)
