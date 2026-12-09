// expect: E138 type-mismatch @6:12
// An object without a `length` has none to assert.
it(
  "holds",
  () => {
    expect({ size: 2 }).toHaveLength(2)
  },
)
