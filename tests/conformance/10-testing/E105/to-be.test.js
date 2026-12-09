// expect: E105 no-overlap @6:22
// A text and a number share no value.
it(
  "holds",
  () => {
    expect("a").toBe(1)
  },
)
