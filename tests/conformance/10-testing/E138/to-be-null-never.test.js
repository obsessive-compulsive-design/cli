// expect: E138 type-mismatch @6:12
// `toBeNull` is for what the host gives, typed to include `null`.
it(
  "holds",
  () => {
    expect(5).toBeNull()
  },
)
