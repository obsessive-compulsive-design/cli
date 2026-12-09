// expect: E138 type-mismatch @6:40
// `toBeInstanceOf` takes a class.
it(
  "holds",
  () => {
    expect(new Date(0)).toBeInstanceOf("Date")
  },
)
