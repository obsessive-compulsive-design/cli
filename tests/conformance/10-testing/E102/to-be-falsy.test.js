// expect: E102 ambiguous-truthiness @6:12
// `toBeFalsy` is for a boolean.
it(
  "holds",
  () => {
    expect(0).toBeFalsy()
  },
)
