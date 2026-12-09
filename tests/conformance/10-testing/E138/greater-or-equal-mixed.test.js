// expect: E138 type-mismatch @6:39
// A bigint is compared with a bigint.
it(
  "holds",
  () => {
    expect(2n).toBeGreaterThanOrEqual(1)
  },
)
