// expect: E105 no-overlap @6:25
// An array is never a text.
it(
  "holds",
  () => {
    expect([1]).toEqual("a")
  },
)
